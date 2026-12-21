use crate::exchange::*;
use crate::import::{department_xlsx, template_xlsx};
use crate::sheets::{params_text, parse_kind};
use crate::*;
use scheduler_core::sample::{sample_dataset, sample_period};
use scheduler_core::{Assignment, Schedule, Source};
use scheduler_rules::sample::sample_rules;

fn sample_doc() -> DepartmentDoc {
    let dataset = sample_dataset();
    let rules = sample_rules(&dataset.department.code);
    DepartmentDoc {
        dataset,
        rules,
        history: vec![],
    }
}

/// Verifies FR-IMP-002: every catalog rule's params survive text round-trip.
#[test]
fn rule_params_round_trip() {
    for r in sample_rules("X") {
        let text = params_text(&r.kind);
        assert_eq!(
            parse_kind(r.kind.type_id(), &text).unwrap(),
            r.kind,
            "{} `{text}`",
            r.id
        );
    }
    assert!(parse_kind("R-SEQ-01", "hours=abc").is_err());
    assert!(parse_kind("R-NOPE", "").is_err());
    assert_eq!(
        parse_kind("R-HRS-01", "hours=40;window=RollingDays:7").unwrap(),
        scheduler_rules::RuleKind::MaxHours {
            hours: 40.0,
            window: scheduler_rules::Window::RollingDays(7)
        }
    );
}

/// Verifies FR-IMP-005: exporting and re-importing a department reproduces it.
#[test]
fn department_round_trips_through_xlsx() {
    let doc = sample_doc();
    let bytes = department_xlsx(&doc).unwrap();
    let preview =
        import_workbook(&bytes, &DepartmentDoc::default(), &ImportOptions::default()).unwrap();
    assert!(
        preview.errors.is_empty(),
        "{:?}",
        &preview.errors[..preview.errors.len().min(5)]
    );
    let got = preview.result.unwrap();
    assert_eq!(got.dataset.employees.len(), doc.dataset.employees.len());
    for (a, b) in got.dataset.employees.iter().zip(&doc.dataset.employees) {
        assert_eq!(
            (
                &a.number,
                &a.name,
                &a.skills,
                &a.credentials,
                &a.leave,
                &a.preferences,
                a.fte
            ),
            (
                &b.number,
                &b.name,
                &b.skills,
                &b.credentials,
                &b.leave,
                &b.preferences,
                b.fte
            )
        );
    }
    assert_eq!(got.dataset.jobs, doc.dataset.jobs);
    assert_eq!(got.dataset.templates, doc.dataset.templates);
    assert_eq!(got.dataset.department, doc.dataset.department);
    assert_eq!(got.rules, doc.rules);
    // Re-importing onto itself changes nothing.
    let again = import_workbook(&bytes, &got, &ImportOptions::default()).unwrap();
    assert!(
        again.sheets.iter().all(|s| s.added == 0 && s.updated == 0),
        "{:?}",
        again
            .sheets
            .iter()
            .filter(|s| s.updated > 0)
            .map(|s| (&s.sheet, &s.changes[..1.min(s.changes.len())]))
            .collect::<Vec<_>>()
    );
}

#[test]
fn template_is_a_valid_workbook() {
    let bytes = template_xlsx().unwrap();
    let tables = xlsx::read_workbook(&bytes).unwrap();
    assert_eq!(tables[0].name, "README");
    assert!(tables
        .iter()
        .any(|t| t.name == "Rules" && !t.rows.is_empty()));
}

/// Verifies FR-IMP-001/002/007: CSV partial import, errors block the commit.
#[test]
fn csv_import_validates_and_blocks() {
    let base = sample_doc();
    let n = &base.dataset.employees[0].number;
    let ok = Table::from_csv(
        "Leave",
        &format!(
            "employee_number,start,end,category,status\n{n},2027-01-10,2027-01-11,PTO,Pending\n"
        ),
    )
    .unwrap();
    let p = import_tables(&[ok], &base, &ImportOptions::default());
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    assert_eq!(p.sheets[0].added, 1);
    let bad = Table::from_csv("Jobs", "code,name,shift_templates,allowed_roles,effort_pct\nNEW,\"New, job\",NOPE,NURSE,30\nNEW2,x,D12,GHOST,50\n").unwrap();
    let p = import_tables(&[bad], &base, &ImportOptions::default());
    assert!(p.result.is_none());
    let msgs: Vec<&str> = p.errors.iter().map(|e| e.message.as_str()).collect();
    assert!(msgs.iter().any(|m| m.contains("effort_pct")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("GHOST")), "{msgs:?}");
    assert_eq!(
        p.errors
            .iter()
            .find(|e| e.message.contains("effort_pct"))
            .unwrap()
            .row,
        Some(2)
    );
}

#[test]
fn deactivate_missing_employees() {
    let base = sample_doc();
    let n = &base.dataset.employees[0].number;
    let t = Table::from_csv(
        "Employees",
        &format!("employee_number,display_name,primary_role\n{n},Avery Example,NURSE\n"),
    )
    .unwrap();
    let p = import_tables(
        &[t],
        &base,
        &ImportOptions {
            deactivate_missing: vec!["Employees".into()],
        },
    );
    let doc = p.result.unwrap();
    assert_eq!(doc.dataset.employees.iter().filter(|e| e.active).count(), 1);
    assert_eq!(
        p.sheets[0].deactivated as usize,
        base.dataset.employees.iter().filter(|e| e.active).count() - 1
    );
}

#[test]
fn csv_quotes_and_injection() {
    let t = Table::from_csv("X", "a,b\n\"x, \"\"y\"\"\",=SUM(A1)\n").unwrap();
    assert_eq!(t.rows[0], vec!["x, \"y\"", "=SUM(A1)"]);
    assert!(t.to_csv().contains("'=SUM(A1)"));
}

fn one_assignment(doc: &DepartmentDoc) -> Schedule {
    let e = &doc.dataset.employees[0];
    let job = doc
        .dataset
        .jobs
        .iter()
        .position(|j| j.allowed_roles.contains(&e.primary_role))
        .unwrap();
    let shifts = scheduler_core::expand_shifts(&doc.dataset, &sample_period()).unwrap();
    let s = shifts
        .iter()
        .find(|s| doc.dataset.jobs[job].templates.contains(&s.template))
        .unwrap();
    Schedule {
        assignments: vec![Assignment {
            shift: s.id,
            job: scheduler_core::JobId(job as u32),
            employee: e.id,
            effort_pct: doc.dataset.jobs[job].effort_pct,
            locked: false,
            source: Source::Solver,
        }],
    }
}

/// Verifies FR-EXP-001/002: leave shows as Unavailable, header carries version and time.
#[test]
fn roster_and_ics() {
    let mut doc = sample_doc();
    doc.dataset.employees[1].leave = vec![scheduler_core::Leave {
        start: sample_period().start,
        end: sample_period().start,
        category: "Protected".into(),
        approved: true,
    }];
    let sch = one_assignment(&doc);
    let bytes = roster_xlsx(
        &doc,
        &sample_period(),
        &sch,
        &PublishMeta {
            version: 3,
            status: "Published".into(),
            generated_at: "2027-01-02T10:00:00Z".into(),
        },
    )
    .unwrap();
    let tables = xlsx::read_workbook(&bytes).unwrap();
    let all: String = tables
        .iter()
        .flat_map(|t| t.rows.iter().flatten().chain(t.headers.iter()))
        .cloned()
        .collect::<Vec<_>>()
        .join("|");
    assert!(all.contains("Unavailable"));
    assert!(!all.contains("Protected"));
    assert!(all.contains("version 3"));
    let ics = ics::employee_ics(
        &doc,
        &sample_period(),
        &sch,
        doc.dataset.employees[0].id,
        3,
        28_900_000,
    )
    .unwrap();
    assert_eq!(ics.matches("BEGIN:VEVENT").count(), 1);
    assert!(ics.contains("DTSTART:") && ics.ends_with("END:VCALENDAR\r\n"));
    let csv = assignments_csv(&doc, &sample_period(), &sch).unwrap();
    assert_eq!(csv.lines().count(), 2);
}

/// Verifies FR-XCH-001/003/005.
#[test]
fn exchange_lend_and_rule_pack() {
    let home = sample_doc();
    let num = home.dataset.employees[0].number.clone();
    let p = lend_payload(
        &home,
        &num,
        "loan-1",
        sample_period().start,
        sample_period().start + chrono::Duration::days(6),
        36.0,
        vec![],
    )
    .unwrap();
    assert!(p.rules.iter().all(|r| r.id.starts_with("LEND-")));
    let env = seal(
        LEND,
        &p,
        "f-1",
        "2027-01-02T10:00:00Z",
        Party {
            workspace_id: None,
            department: "MS-4W".into(),
        },
        Some(Party {
            workspace_id: None,
            department: "ED".into(),
        }),
    );
    let bytes = serde_json::to_vec(&env).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    for l in &home.dataset.employees[0].leave {
        assert!(!text.contains(&format!("\"{}\"", l.category)) || l.category == "Unavailable");
    }
    assert!(matches!(
        open::<LendPayload>(&bytes, LEND, "OTHER", &[]),
        Err(ExchangeError::WrongTarget(_))
    ));
    assert!(matches!(
        open::<LendPayload>(&bytes, COMMIT, "ED", &[]),
        Err(ExchangeError::WrongFormat { .. })
    ));
    assert!(matches!(
        open::<LendPayload>(&bytes, LEND, "ED", &["f-1".into()]),
        Err(ExchangeError::AlreadyApplied)
    ));
    let tampered = text.replace("\"max_hours\":36.0", "\"max_hours\":80.0");
    assert_ne!(tampered, text);
    assert_eq!(
        open::<LendPayload>(tampered.as_bytes(), LEND, "ED", &[]).unwrap_err(),
        ExchangeError::Checksum
    );
    let (_, got) = open::<LendPayload>(&bytes, LEND, "ED", &[]).unwrap();
    let mut ed = DepartmentDoc::default();
    ed.dataset.department.code = "ED".into();
    apply_lend(&mut ed, "MS-4W", &got);
    apply_lend(&mut ed, "MS-4W", &got);
    assert_eq!(ed.dataset.employees.len(), 1, "same loan replaces");
    assert_eq!(
        ed.rules
            .iter()
            .filter(|r| r.id.ends_with("MAXHOURS"))
            .count(),
        1
    );
    let pack = RulePack {
        pack_id: "org".into(),
        version: 1,
        rules: sample_rules("ED").into_iter().take(2).collect(),
    };
    assert_eq!(apply_rule_pack(&mut ed, &pack), (2, 0));
    assert_eq!(apply_rule_pack(&mut ed, &pack), (0, 2));
}

/// Verifies FR-RUL-001: every catalog rule type round-trips through the sheet params format.
#[test]
fn rule_catalog_round_trips() {
    let cat = crate::sheets::rule_catalog();
    assert_eq!(cat.len(), 24);
    for t in cat {
        assert_eq!(
            parse_kind(&t.type_id, &t.params).unwrap(),
            t.kind,
            "{}",
            t.type_id
        );
        assert!(t.kind.validate().is_ok(), "{}", t.type_id);
    }
}
