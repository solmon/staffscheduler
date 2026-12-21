// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Desktop shell. Engine commands mirror the WASM API (`crates/scheduler-wasm`) one-to-one, and
//! `ws_*` commands back the workspace store with a `.ssched` file at a user-chosen path. Commands
//! are thin adapters: no business logic here.
//!
//! NOTE: not compiled in the main development environment (needs WebKitGTK); CI builds it.

use chrono::NaiveDate;
use scheduler_core::{EmployeeId, JobId, Period, Schedule, ShiftId};
use scheduler_engine::{
    Callout, Capabilities, Explanation, Profile, Registry, RepairOptions, RunOptions, RunResult,
    SolveEnv, StdClock,
};
use scheduler_io::exchange::{self, CommitPayload, LendPayload, Party, RulePack};
use scheduler_io::{
    DepartmentDoc, ImportOptions, ImportPreview, PublishMeta, ScheduleRecord, Table,
};
use scheduler_rules::{Context, RuleIssue, Snapshot};
use scheduler_scoring::{Scorecard, ScoringConfig};
use scheduler_store::{AuditEntry, DepartmentSummary, ScheduleSummary, Workspace};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

type R<T> = Result<T, String>;

fn e(x: impl std::fmt::Display) -> String {
    x.to_string()
}

// --- Engine (mirrors scheduler-wasm) ----------------------------------------------------------

#[tauri::command]
fn list_solvers() -> Vec<Capabilities> {
    Registry::default().list()
}

#[tauri::command]
fn list_profiles() -> Vec<Profile> {
    Profile::defaults()
}

#[derive(Serialize)]
struct SampleWorkspace {
    doc: DepartmentDoc,
    period: Period,
}

#[tauri::command]
fn sample_workspace(scale: Option<u32>) -> SampleWorkspace {
    let dataset = scheduler_core::sample::generate(scale.unwrap_or(1).clamp(1, 50));
    let rules = scheduler_rules::sample::sample_rules(&dataset.department.code);
    SampleWorkspace {
        doc: DepartmentDoc {
            dataset,
            rules,
            history: vec![],
        },
        period: scheduler_core::sample::sample_period(),
    }
}

#[tauri::command]
fn default_run_options() -> RunOptions {
    RunOptions::default()
}

#[tauri::command]
fn default_repair_options() -> RepairOptions {
    RepairOptions::default()
}

/// Runs on Tauri's async thread pool, off the UI thread.
#[tauri::command(async)]
fn generate(snapshot: Snapshot, options: RunOptions) -> R<RunResult> {
    let clock = StdClock::default();
    let mut env = SolveEnv {
        clock: &clock,
        progress: None,
    };
    scheduler_engine::generate(snapshot, &Registry::default(), &options, &mut env).map_err(e)
}

#[tauri::command(async)]
fn repair(
    snapshot: Snapshot,
    published: Schedule,
    callout: Callout,
    options: RepairOptions,
) -> R<RunResult> {
    let clock = StdClock::default();
    let mut env = SolveEnv {
        clock: &clock,
        progress: None,
    };
    scheduler_engine::repair(
        snapshot,
        &published,
        &callout,
        &Registry::default(),
        &options,
        &mut env,
    )
    .map_err(e)
}

#[tauri::command(async)]
fn score(snapshot: Snapshot, schedule: Schedule, config: Option<ScoringConfig>) -> R<Scorecard> {
    let ctx = Context::new(snapshot).map_err(e)?;
    Ok(scheduler_scoring::score(
        &ctx,
        &schedule,
        &config.unwrap_or_default(),
    ))
}

#[tauri::command(async)]
fn why_not(
    snapshot: Snapshot,
    schedule: Schedule,
    shift: u32,
    job: u32,
    employee: u32,
) -> R<Option<Explanation>> {
    let ctx = Context::new(snapshot).map_err(e)?;
    Ok(scheduler_engine::why_not(
        &ctx,
        &schedule,
        ShiftId(shift),
        JobId(job),
        EmployeeId(employee),
    ))
}

#[derive(Serialize)]
struct Plan {
    shifts: Vec<scheduler_core::ShiftInstance>,
    demand: Vec<scheduler_core::Demand>,
    rule_issues: Vec<RuleIssue>,
}

#[tauri::command(async)]
fn plan(snapshot: Snapshot) -> R<Plan> {
    let ctx = Context::new(snapshot).map_err(e)?;
    Ok(Plan {
        shifts: ctx.shifts,
        demand: ctx.demand,
        rule_issues: ctx.issues,
    })
}

#[derive(Serialize)]
struct EligibleEntry {
    employee: EmployeeId,
    reason: Option<String>,
}

#[tauri::command(async)]
fn eligible(snapshot: Snapshot, shift: u32, job: u32) -> R<Vec<EligibleEntry>> {
    let ctx = Context::new(snapshot).map_err(e)?;
    let Some(&d) = ctx.demand_index.get(&(ShiftId(shift), JobId(job))) else {
        return Ok(vec![]);
    };
    Ok((0..ctx.data.employees.len())
        .map(|i| EligibleEntry {
            employee: ctx.data.employees[i].id,
            reason: ctx.ineligibility(d, i).err().map(|r| r.code().to_string()),
        })
        .collect())
}

#[tauri::command]
fn validate_rules(doc: DepartmentDoc, on: String) -> R<Vec<RuleIssue>> {
    let on: NaiveDate = on.parse().map_err(e)?;
    let mut data = doc.dataset;
    data.resolve_titles();
    Ok(scheduler_rules::validate_rules(&doc.rules, &data, on))
}

#[tauri::command(async)]
fn import_workbook(
    bytes: Vec<u8>,
    base: DepartmentDoc,
    options: ImportOptions,
) -> R<ImportPreview> {
    scheduler_io::import_workbook(&bytes, &base, &options).map_err(e)
}

#[tauri::command(async)]
fn import_csv(
    sheet: String,
    text: String,
    base: DepartmentDoc,
    options: ImportOptions,
) -> R<ImportPreview> {
    let t = Table::from_csv(&sheet, &text).map_err(e)?;
    Ok(scheduler_io::import_tables(&[t], &base, &options))
}

#[tauri::command]
fn template_xlsx() -> R<Vec<u8>> {
    scheduler_io::import::template_xlsx().map_err(e)
}

#[tauri::command(async)]
fn department_xlsx(doc: DepartmentDoc) -> R<Vec<u8>> {
    scheduler_io::import::department_xlsx(&doc).map_err(e)
}

#[tauri::command(async)]
fn roster_xlsx(
    doc: DepartmentDoc,
    period: Period,
    schedule: Schedule,
    meta: PublishMeta,
) -> R<Vec<u8>> {
    scheduler_io::roster_xlsx(&doc, &period, &schedule, &meta).map_err(e)
}

#[tauri::command(async)]
fn assignments_csv(doc: DepartmentDoc, period: Period, schedule: Schedule) -> R<String> {
    scheduler_io::assignments_csv(&doc, &period, &schedule).map_err(e)
}

#[tauri::command(async)]
fn employee_ics(
    doc: DepartmentDoc,
    period: Period,
    schedule: Schedule,
    employee: u32,
    version: u32,
) -> R<String> {
    // Minutes since the Unix epoch. chrono's `clock` feature is off workspace-wide (wasm safety).
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 60) as i64)
        .unwrap_or(0);
    scheduler_io::ics::employee_ics(
        &doc,
        &period,
        &schedule,
        EmployeeId(employee),
        version,
        stamp,
    )
    .map_err(e)
}

#[derive(Deserialize)]
struct EnvelopeMeta {
    file_id: String,
    created_at: String,
    workspace_id: Option<String>,
    target_department: Option<String>,
}

fn party(doc: &DepartmentDoc, m: &EnvelopeMeta) -> (Party, Option<Party>) {
    (
        Party {
            workspace_id: m.workspace_id.clone(),
            department: doc.dataset.department.code.clone(),
        },
        m.target_department.clone().map(|d| Party {
            workspace_id: None,
            department: d,
        }),
    )
}

#[derive(Deserialize)]
struct LendRequest {
    employee_number: String,
    loan_id: String,
    start: NaiveDate,
    end: NaiveDate,
    max_hours: f32,
    allowed_tags: Vec<String>,
}

#[tauri::command]
fn lend_file(doc: DepartmentDoc, req: LendRequest, meta: EnvelopeMeta) -> R<String> {
    let p = exchange::lend_payload(
        &doc,
        &req.employee_number,
        &req.loan_id,
        req.start,
        req.end,
        req.max_hours,
        req.allowed_tags,
    )
    .ok_or("unknown employee")?;
    let (s, t) = party(&doc, &meta);
    serde_json::to_string_pretty(&exchange::seal(
        exchange::LEND,
        &p,
        &meta.file_id,
        &meta.created_at,
        s,
        t,
    ))
    .map_err(e)
}

#[derive(Serialize)]
struct AppliedExchange {
    doc: DepartmentDoc,
    file_id: String,
    format: String,
    summary: String,
}

#[tauri::command]
fn apply_exchange_file(
    mut doc: DepartmentDoc,
    bytes: Vec<u8>,
    applied: Vec<String>,
) -> R<AppliedExchange> {
    let local = doc.dataset.department.code.clone();
    let format = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|v| v.get("format").and_then(|f| f.as_str().map(String::from)))
        .unwrap_or_default();
    match format.as_str() {
        exchange::LEND => {
            let (env, p): (_, LendPayload) =
                exchange::open(&bytes, exchange::LEND, &local, &applied).map_err(e)?;
            exchange::apply_lend(&mut doc, &env.source.department, &p);
            Ok(AppliedExchange {
                summary: format!(
                    "Borrowed {} from {} ({} to {}).",
                    p.employee_number, env.source.department, p.window_start, p.window_end
                ),
                doc,
                file_id: env.file_id,
                format,
            })
        }
        exchange::RULES => {
            let (env, p): (_, RulePack) =
                exchange::open(&bytes, exchange::RULES, &local, &applied).map_err(e)?;
            let (a, u) = exchange::apply_rule_pack(&mut doc, &p);
            Ok(AppliedExchange {
                summary: format!(
                    "Rule pack {} v{}: {a} added, {u} updated.",
                    p.pack_id, p.version
                ),
                doc,
                file_id: env.file_id,
                format,
            })
        }
        other => Err(format!("unsupported exchange file `{other}`")),
    }
}

#[tauri::command]
fn rule_pack_file(
    doc: DepartmentDoc,
    pack_id: String,
    version: u32,
    meta: EnvelopeMeta,
) -> R<String> {
    let rules = doc
        .rules
        .iter()
        .filter(|r| {
            matches!(
                r.scope,
                scheduler_rules::Scope::Organization | scheduler_rules::Scope::Facility(_)
            )
        })
        .cloned()
        .collect();
    let (s, _) = party(&doc, &meta);
    serde_json::to_string_pretty(&exchange::seal(
        exchange::RULES,
        &RulePack {
            pack_id,
            version,
            rules,
        },
        &meta.file_id,
        &meta.created_at,
        s,
        None,
    ))
    .map_err(e)
}

#[tauri::command]
fn commit_file(
    doc: DepartmentDoc,
    period: Period,
    schedule: Schedule,
    version: u32,
    meta: EnvelopeMeta,
) -> R<String> {
    let p = exchange::commit_payload(&doc, &period, &schedule, version).map_err(e)?;
    let (s, t) = party(&doc, &meta);
    serde_json::to_string_pretty(&exchange::seal(
        exchange::COMMIT,
        &p,
        &meta.file_id,
        &meta.created_at,
        s,
        t,
    ))
    .map_err(e)
}

#[derive(Serialize)]
struct CommitCheck {
    file_id: String,
    shifts: usize,
    conflicts: Vec<String>,
}

#[tauri::command]
fn check_commit_file(
    doc: DepartmentDoc,
    period: Period,
    home: Schedule,
    bytes: Vec<u8>,
    applied: Vec<String>,
) -> R<CommitCheck> {
    let (env, p): (_, CommitPayload) = exchange::open(
        &bytes,
        exchange::COMMIT,
        &doc.dataset.department.code,
        &applied,
    )
    .map_err(e)?;
    let conflicts = exchange::commit_conflicts(&doc, &period, &home, &p).map_err(e)?;
    Ok(CommitCheck {
        file_id: env.file_id,
        shifts: p.shifts.len(),
        conflicts,
    })
}

#[tauri::command]
fn parse_rule_kind(type_id: String, params: String) -> R<scheduler_rules::RuleKind> {
    scheduler_io::sheets::parse_kind(&type_id, &params)
}

#[tauri::command]
fn rule_params_text(kind: scheduler_rules::RuleKind) -> String {
    scheduler_io::sheets::params_text(&kind)
}

#[tauri::command]
fn rule_catalog() -> Vec<scheduler_io::sheets::RuleType> {
    scheduler_io::sheets::rule_catalog()
}

#[tauri::command]
fn effective_rules(doc: DepartmentDoc, employee: u32, on: String) -> R<Vec<String>> {
    let on: NaiveDate = on.parse().map_err(e)?;
    let mut data = doc.dataset;
    data.resolve_titles();
    let Some(emp) = data.employees.iter().find(|x| x.id == EmployeeId(employee)) else {
        return Ok(vec![]);
    };
    let mut ids: Vec<String> = scheduler_rules::effective_rules(&doc.rules, emp, &data, on)
        .into_iter()
        .map(|i| doc.rules[i].id.clone())
        .collect();
    ids.extend(
        scheduler_rules::shift_rules(&doc.rules, &data, on)
            .into_iter()
            .map(|i| doc.rules[i].id.clone()),
    );
    Ok(ids)
}

// --- Workspace store (desktop: user-chosen .ssched file) --------------------------------------

#[derive(Default)]
struct Ws(Mutex<Option<(String, Workspace)>>);

fn with_ws<T>(
    ws: &State<Ws>,
    f: impl FnOnce(&mut Workspace) -> scheduler_store::Result<T>,
) -> R<T> {
    let mut g = ws.0.lock().map_err(e)?;
    let (_, w) = g.as_mut().ok_or("no workspace is open")?;
    f(w).map_err(e)
}

fn ssched_path(p: &str) -> R<String> {
    if p.ends_with(".ssched") {
        Ok(p.to_string())
    } else {
        Err("workspace files must end in .ssched".into())
    }
}

#[tauri::command(async)]
fn ws_create(app: AppHandle, ws: State<Ws>) -> R<Option<String>> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Staff Scheduler workspace", &["ssched"])
        .set_file_name("workspace.ssched")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.to_string();
    let path = if path.ends_with(".ssched") {
        path
    } else {
        format!("{path}.ssched")
    };
    let w = Workspace::open(&path).map_err(e)?;
    *ws.0.lock().map_err(e)? = Some((path.clone(), w));
    Ok(Some(path))
}

#[tauri::command(async)]
fn ws_open(app: AppHandle, ws: State<Ws>) -> R<Option<String>> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Staff Scheduler workspace", &["ssched"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    ws_open_path(path.to_string(), ws).map(Some)
}

/// Reopen a recent workspace by path.
#[tauri::command(async)]
fn ws_open_path(path: String, ws: State<Ws>) -> R<String> {
    let path = ssched_path(&path)?;
    if !std::path::Path::new(&path).exists() {
        return Err("workspace file not found".into());
    }
    let w = Workspace::open(&path).map_err(e)?;
    *ws.0.lock().map_err(e)? = Some((path.clone(), w));
    Ok(path)
}

#[tauri::command(async)]
fn ws_save_as(app: AppHandle, ws: State<Ws>) -> R<Option<String>> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Staff Scheduler workspace", &["ssched"])
        .set_file_name("workspace-copy.ssched")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.to_string();
    with_ws(&ws, |w| w.backup_to(&path))?;
    Ok(Some(path))
}

/// Save exported bytes (roster, template, exchange file) where the user chooses.
#[tauri::command(async)]
fn save_bytes(app: AppHandle, file_name: String, bytes: Vec<u8>) -> R<Option<String>> {
    let ext = file_name.rsplit('.').next().unwrap_or("bin").to_string();
    let Some(path) = app
        .dialog()
        .file()
        .add_filter(&ext, &[ext.as_str()])
        .set_file_name(&file_name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.to_string();
    std::fs::write(&path, bytes).map_err(e)?;
    Ok(Some(path))
}

#[tauri::command]
fn ws_list_departments(ws: State<Ws>) -> R<Vec<DepartmentSummary>> {
    with_ws(&ws, |w| w.list_departments())
}
#[tauri::command]
fn ws_load_department(ws: State<Ws>, code: String) -> R<DepartmentDoc> {
    with_ws(&ws, |w| w.load_department(&code))
}
#[tauri::command]
fn ws_save_department(ws: State<Ws>, doc: DepartmentDoc, now: String) -> R<()> {
    with_ws(&ws, |w| w.save_department(&doc, &now))
}
#[tauri::command]
fn ws_delete_department(ws: State<Ws>, code: String) -> R<()> {
    with_ws(&ws, |w| w.delete_department(&code))
}
#[tauri::command]
fn ws_list_schedules(ws: State<Ws>, department: String) -> R<Vec<ScheduleSummary>> {
    with_ws(&ws, |w| w.list_schedules(&department))
}
#[tauri::command]
fn ws_load_schedule(ws: State<Ws>, id: u32) -> R<ScheduleRecord> {
    with_ws(&ws, |w| w.load_schedule(id))
}
#[tauri::command]
fn ws_save_schedule(ws: State<Ws>, record: ScheduleRecord) -> R<u32> {
    with_ws(&ws, |w| w.save_schedule(&record))
}
#[tauri::command]
fn ws_publish(ws: State<Ws>, id: u32) -> R<ScheduleRecord> {
    with_ws(&ws, |w| w.publish(id))
}
#[tauri::command]
fn ws_delete_schedule(ws: State<Ws>, id: u32) -> R<()> {
    with_ws(&ws, |w| w.delete_schedule(id))
}
#[tauri::command]
fn ws_audit(
    ws: State<Ws>,
    at: String,
    department: Option<String>,
    action: String,
    detail: serde_json::Value,
) -> R<()> {
    with_ws(&ws, |w| {
        w.audit(&at, department.as_deref(), &action, &detail)
    })
}
#[tauri::command]
fn ws_audit_log(ws: State<Ws>, limit: u32) -> R<Vec<AuditEntry>> {
    with_ws(&ws, |w| w.audit_log(limit))
}
#[tauri::command]
fn ws_applied_files(ws: State<Ws>) -> R<Vec<String>> {
    with_ws(&ws, |w| w.applied_files())
}
#[tauri::command]
fn ws_mark_applied(ws: State<Ws>, file_id: String, format: String, at: String) -> R<()> {
    with_ws(&ws, |w| w.mark_applied(&file_id, &format, &at))
}
#[tauri::command]
fn ws_setting(ws: State<Ws>, key: String) -> R<Option<serde_json::Value>> {
    with_ws(&ws, |w| w.setting(&key))
}
#[tauri::command]
fn ws_set_setting(ws: State<Ws>, key: String, value: serde_json::Value) -> R<()> {
    with_ws(&ws, |w| w.set_setting(&key, &value))
}

fn main() -> anyhow::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Ws::default())
        .invoke_handler(tauri::generate_handler![
            list_solvers,
            list_profiles,
            sample_workspace,
            default_run_options,
            default_repair_options,
            generate,
            repair,
            score,
            why_not,
            plan,
            eligible,
            validate_rules,
            import_workbook,
            import_csv,
            template_xlsx,
            department_xlsx,
            roster_xlsx,
            assignments_csv,
            employee_ics,
            lend_file,
            apply_exchange_file,
            rule_pack_file,
            commit_file,
            check_commit_file,
            parse_rule_kind,
            rule_params_text,
            effective_rules,
            rule_catalog,
            ws_create,
            ws_open,
            ws_open_path,
            ws_save_as,
            save_bytes,
            ws_list_departments,
            ws_load_department,
            ws_save_department,
            ws_delete_department,
            ws_list_schedules,
            ws_load_schedule,
            ws_save_schedule,
            ws_publish,
            ws_delete_schedule,
            ws_audit,
            ws_audit_log,
            ws_applied_files,
            ws_mark_applied,
            ws_setting,
            ws_set_setting
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
