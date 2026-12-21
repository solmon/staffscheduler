import { useEffect, useState } from "react";
import { CalendarDays, Download, FileSpreadsheet, FileUp } from "lucide-react";
import { Button, DataTable, Notice, PageHeader, Section, SelectField, Spinner, Switch } from "../design-system";
import type { ImportPreview } from "../engine/types";
import type { ScheduleSummary } from "../storage/types";
import { engine } from "../engine/client";
import { useApp } from "../app/state";
import { pickFile, saveBytes } from "../platform";

/** Sheet names from spec 05 § Workbook template (used to label a single CSV file). */
const SHEETS = ["Employees", "EmployeeSkills", "EmployeeCredentials", "Leave", "Preferences", "ShiftTemplates", "Jobs", "Rules", "JobRoles", "JobTitles", "Skills", "Credentials", "Holidays", "Department"] as const;
const MAX_BYTES = 25 * 1024 * 1024;

/** Excel/CSV import with preview (FR-IMP-001…005) and every export (FR-EXP-001…004). */
export function ImportExportScreen() {
  const app = useApp();
  const doc = app.dept!;
  const code = doc.dataset.department.code;
  const [csvSheet, setCsvSheet] = useState<(typeof SHEETS)[number]>("Employees");
  const [deactivate, setDeactivate] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [preview, setPreview] = useState<{ file: string; result: ImportPreview } | null>(null);
  const [schedules, setSchedules] = useState<ScheduleSummary[]>([]);
  const [sched, setSched] = useState("");
  const [emp, setEmp] = useState(String(doc.dataset.employees[0]?.id ?? ""));

  useEffect(() => {
    void app.store.listSchedules(code).then((s) => {
      setSchedules(s);
      setSched(String((s.find((x) => x.status === "Published") ?? s[0])?.id ?? ""));
    });
  }, [app.store, code]);

  const startImport = async () => {
    setError(null);
    const f = await pickFile(".xlsx,.csv");
    if (!f) return;
    if (f.bytes.length > MAX_BYTES) { setError("That file is larger than 25 MB."); return; }
    setBusy(true);
    try {
      const opts = { deactivate_missing: deactivate ? ["Employees", "Rules"] : [] };
      const result = f.name.toLowerCase().endsWith(".csv")
        ? await engine().importCsv(csvSheet, new TextDecoder().decode(f.bytes), doc, opts)
        : await engine().importWorkbook(f.bytes, doc, opts);
      setPreview({ file: f.name, result });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const commit = async () => {
    if (!preview?.result.result) return;
    const counts = Object.fromEntries(preview.result.sheets.map((s) => [s.sheet, { added: s.added, updated: s.updated, deactivated: s.deactivated }]));
    await app.saveDept(preview.result.result, "import", { sheets: counts });
    setPreview(null);
  };

  const exportFile = async (name: string, data: Uint8Array | string, mime: string, action: string, detail: Record<string, unknown> = {}) => {
    if (await saveBytes(name, data, mime)) await app.audit(action, { file: name, ...detail });
  };
  const xlsx = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

  const withSchedule = async (f: (rec: Awaited<ReturnType<typeof app.store.loadSchedule>>) => Promise<void>) => {
    if (!sched) return;
    setError(null);
    try { await f(await app.store.loadSchedule(Number(sched))); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
  };

  return (
    <div>
      <PageHeader title="Import & export" subtitle="Files are read and written on this device only." />
      {error && <div className="mb-4"><Notice tone="danger" title="That didn't work">{error}</Notice></div>}
      <div className="grid gap-6 lg:grid-cols-2">
        <Section title="Import">
          <p className="mb-3 text-sm text-muted">Upload a workbook made from the template, or one CSV sheet. Only sheets present are changed. You will see a preview before anything is saved.</p>
          <div className="grid gap-3 sm:grid-cols-2">
            <SelectField label="CSV files contain" value={csvSheet} onChange={setCsvSheet} options={SHEETS.map((s) => ({ value: s, label: s }))} hint="Ignored for .xlsx workbooks" />
            <div className="self-end"><Switch label="Deactivate employees and rules missing from the file" checked={deactivate} onChange={setDeactivate} /></div>
          </div>
          <div className="mt-4 flex flex-wrap gap-2">
            <Button onPress={() => void startImport()} isDisabled={busy}><FileUp size={14} aria-hidden /> Choose file…</Button>
            <Button variant="secondary" onPress={async () => exportFile("staffscheduler-template.xlsx", await engine().templateXlsx(), xlsx, "export.template")}><Download size={14} aria-hidden /> Blank template</Button>
          </div>
          {busy && <div className="mt-3"><Spinner label="Reading file" /></div>}
        </Section>

        <Section title="Export">
          <div className="space-y-4">
            <div className="flex flex-wrap items-center gap-2">
              <Button variant="secondary" onPress={async () => exportFile(`department-${code}.xlsx`, await engine().departmentXlsx(doc), xlsx, "export.department")}><FileSpreadsheet size={14} aria-hidden /> Department workbook</Button>
              <span className="text-sm text-muted">Everything on the Employees, Demand, Skills and Rules screens.</span>
            </div>
            {schedules.length === 0 ? <p className="text-sm text-muted">Save or publish a schedule to export rosters.</p> : (
              <>
                <SelectField label="Schedule" value={sched} onChange={setSched} options={schedules.map((s) => ({ value: String(s.id), label: `${s.name} · ${s.period_start} → ${s.period_end} · ${s.status}${s.version ? ` v${s.version}` : ""}` }))} />
                <div className="flex flex-wrap gap-2">
                  <Button variant="secondary" onPress={() => void withSchedule(async (r) => exportFile(`roster-${code}-${r.period.start}${r.version ? `-v${r.version}` : ""}.xlsx`, await engine().rosterXlsx(doc, r.period, r.schedule, { version: r.version, status: r.status, generated_at: new Date().toISOString() }), xlsx, "export.roster", { schedule: r.id }))}><FileSpreadsheet size={14} aria-hidden /> Roster (.xlsx)</Button>
                  <Button variant="secondary" onPress={() => void withSchedule(async (r) => exportFile(`assignments-${code}-${r.period.start}.csv`, await engine().assignmentsCsv(doc, r.period, r.schedule), "text/csv", "export.csv", { schedule: r.id }))}><Download size={14} aria-hidden /> Assignments (.csv)</Button>
                </div>
                <div className="grid items-end gap-2 sm:grid-cols-[1fr_auto]">
                  <SelectField label="Calendar file for" value={emp} onChange={setEmp} options={doc.dataset.employees.filter((e) => e.active).map((e) => ({ value: String(e.id), label: `${e.number} · ${e.name}` }))} />
                  <Button variant="secondary" isDisabled={!emp} onPress={() => void withSchedule(async (r) => {
                    const e = doc.dataset.employees.find((x) => x.id === Number(emp));
                    await exportFile(`shifts-${e?.number ?? emp}-${r.period.start}.ics`, await engine().employeeIcs(doc, r.period, r.schedule, Number(emp), r.version), "text/calendar", "export.ics", { schedule: r.id, employee: Number(emp) });
                  })}><CalendarDays size={14} aria-hidden /> Calendar (.ics)</Button>
                </div>
              </>
            )}
          </div>
        </Section>
      </div>

      {preview && (
        <div className="mt-6">
          <Section title={`Preview: ${preview.file}`} actions={<><Button variant="ghost" onPress={() => setPreview(null)}>Discard</Button><Button isDisabled={!preview.result.result} onPress={() => void commit()}>Apply changes</Button></>}>
            {preview.result.errors.length > 0 && (
              <Notice tone="danger" title={`${preview.result.errors.length} error${preview.result.errors.length > 1 ? "s" : ""} — fix the file and import again`}>
                <ul className="mt-1 max-h-60 list-disc overflow-auto pl-5">{preview.result.errors.slice(0, 200).map((e, i) => <li key={i}>{e.sheet}{e.row ? ` row ${e.row}` : ""}{e.column ? ` · ${e.column}` : ""}: {e.message}</li>)}</ul>
              </Notice>
            )}
            {preview.result.warnings.length > 0 && (
              <div className="mt-3"><Notice tone="warning" title="Warnings"><ul className="mt-1 max-h-40 list-disc overflow-auto pl-5">{preview.result.warnings.slice(0, 200).map((e, i) => <li key={i}>{e.sheet}{e.row ? ` row ${e.row}` : ""}: {e.message}</li>)}</ul></Notice></div>
            )}
            <div className="mt-3">
              <DataTable caption="Changes by sheet" rowKey={(s) => s.sheet} rows={preview.result.sheets} columns={[
                { key: "sheet", header: "Sheet", render: (s) => s.sheet },
                { key: "added", header: "Added", render: (s) => s.added },
                { key: "updated", header: "Updated", render: (s) => s.updated },
                { key: "unchanged", header: "Unchanged", render: (s) => s.unchanged },
                { key: "deactivated", header: "Deactivated", render: (s) => s.deactivated },
              ]} />
            </div>
            {preview.result.sheets.some((s) => s.changes.length > 0) && (
              <details className="mt-3 text-sm">
                <summary className="cursor-pointer font-medium">Record changes</summary>
                <ul className="mt-2 max-h-72 overflow-auto">
                  {preview.result.sheets.flatMap((s) => s.changes.map((c, i) => <li key={`${s.sheet}${i}`} className="py-0.5"><span className="text-muted">{s.sheet}</span> · {c.key} · {String(c.kind)}{c.fields.length ? ` (${c.fields.join(", ")})` : ""}</li>))}
                </ul>
              </details>
            )}
          </Section>
        </div>
      )}
    </div>
  );
}
