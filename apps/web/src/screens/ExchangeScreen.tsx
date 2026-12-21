import { useEffect, useState } from "react";
import { FileCheck2, FileDown, FileUp, PackageOpen } from "lucide-react";
import { Button, Notice, NumberField, PageHeader, Section, SelectField, TextField } from "../design-system";
import type { AppliedExchange, CommitCheck, EnvelopeMeta } from "../engine/types";
import type { ScheduleSummary } from "../storage/types";
import { engine } from "../engine/client";
import { list } from "../app/text";
import { nowIso, useApp } from "../app/state";
import { newId, pickFile, saveBytes } from "../platform";

const MAX_BYTES = 10 * 1024 * 1024;
const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

/**
 * Cross-department exchange files (spec 05 § Exchange): lend a person, share a rule pack, send
 * back committed shifts. Files are signed with a checksum and applied at most once.
 */
export function ExchangeScreen() {
  const app = useApp();
  const doc = app.dept!;
  const code = doc.dataset.department.code;
  const emps = doc.dataset.employees.filter((e) => e.active && e.home_department === code);
  const [wsId, setWsId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [applied, setApplied] = useState<AppliedExchange | null>(null);
  const [check, setCheck] = useState<CommitCheck | null>(null);
  const [schedules, setSchedules] = useState<ScheduleSummary[]>([]);
  const [sched, setSched] = useState("");
  const [lend, setLend] = useState({ employee: emps[0]?.number ?? "", target: "", start: app.period.start, end: app.period.end, max_hours: 36, tags: "" });
  const [pack, setPack] = useState({ id: "ORG-PACK", version: 1 });

  useEffect(() => {
    void (async () => {
      let id = await app.store.setting<string>("workspaceId");
      if (!id) { id = newId(); await app.store.setSetting("workspaceId", id); }
      setWsId(id);
    })();
    void app.store.listSchedules(code).then((s) => { setSchedules(s); setSched(String((s.find((x) => x.status === "Published") ?? s[0])?.id ?? "")); });
  }, [app.store, code]);

  const meta = (target?: string): EnvelopeMeta => ({ file_id: newId(), created_at: nowIso(), workspace_id: wsId ?? undefined, target_department: target || undefined });
  const run = async (f: () => Promise<void>) => { setError(null); try { await f(); } catch (e) { setError(msg(e)); } };
  const pick = async () => {
    const f = await pickFile(".json,.sschx");
    if (!f) return null;
    if (f.bytes.length > MAX_BYTES) throw new Error("That file is larger than 10 MB.");
    return f;
  };

  const lendFile = () => run(async () => {
    const m = meta(lend.target.trim());
    const text = await engine().lendFile(doc, { employee_number: lend.employee, loan_id: m.file_id, start: lend.start, end: lend.end, max_hours: lend.max_hours, allowed_tags: list(lend.tags) }, m);
    const name = `lend-${code}-to-${lend.target || "any"}-${lend.start}.json`;
    if (await saveBytes(name, text, "application/json")) await app.audit("exchange.lend", { file: m.file_id, employee: lend.employee, target: lend.target, start: lend.start, end: lend.end });
  });

  const applyFile = () => run(async () => {
    setApplied(null);
    const f = await pick();
    if (!f) return;
    const out = await engine().applyExchangeFile(doc, f.bytes, await app.store.appliedFiles());
    setApplied(out);
  });

  const confirmApply = () => run(async () => {
    if (!applied) return;
    await app.saveDept(applied.doc, `exchange.apply.${applied.format}`, { file: applied.file_id, summary: applied.summary });
    await app.store.markApplied(applied.file_id, applied.format, nowIso());
    setApplied(null);
  });

  const packFile = () => run(async () => {
    const m = meta();
    const text = await engine().rulePackFile(doc, pack.id, pack.version, m);
    const name = `rules-${pack.id}-v${pack.version}.json`;
    if (await saveBytes(name, text, "application/json")) await app.audit("exchange.rulepack", { file: m.file_id, pack: pack.id, version: pack.version });
  });

  const commitFile = () => run(async () => {
    if (!sched) return;
    const r = await app.store.loadSchedule(Number(sched));
    const m = meta();
    const text = await engine().commitFile(doc, r.period, r.schedule, r.version, m);
    const name = `commit-${code}-${r.period.start}-v${r.version}.json`;
    if (await saveBytes(name, text, "application/json")) await app.audit("exchange.commit", { file: m.file_id, schedule: r.id });
  });

  const checkCommit = () => run(async () => {
    setCheck(null);
    const f = await pick();
    if (!f) return;
    const home = app.draft ?? (sched ? await app.store.loadSchedule(Number(sched)) : null);
    const period = home?.period ?? app.period;
    const out = await engine().checkCommitFile(doc, period, home?.schedule ?? { assignments: [] }, f.bytes, await app.store.appliedFiles());
    setCheck(out);
    await app.store.markApplied(out.file_id, "commit", nowIso());
    await app.audit("exchange.commit.check", { file: out.file_id, shifts: out.shifts, conflicts: out.conflicts.length });
  });

  return (
    <div>
      <PageHeader title="Exchange" subtitle="Share people and rules between departments using files. Nothing is sent over the network." />
      {error && <div className="mb-4"><Notice tone="danger" title="That didn't work">{error}</Notice></div>}
      <div className="grid gap-6 lg:grid-cols-2">
        <Section title="Lend a person to another department">
          <div className="grid gap-3 sm:grid-cols-2">
            <SelectField label="Employee" value={lend.employee} onChange={(employee) => setLend({ ...lend, employee })} options={emps.map((e) => ({ value: e.number, label: `${e.number} · ${e.name}` }))} />
            <TextField label="To department (code)" value={lend.target} onChange={(v) => setLend({ ...lend, target: v.trim().toUpperCase() })} hint="Leave blank for any department" />
            <TextField label="From" type="date" value={lend.start} onChange={(start) => start && setLend({ ...lend, start, end: lend.end < start ? start : lend.end })} />
            <TextField label="To" type="date" value={lend.end} onChange={(end) => end && setLend({ ...lend, end })} error={lend.end < lend.start ? "Must be on or after the start." : undefined} />
            <NumberField label="Max hours" value={lend.max_hours} min={1} max={400} onChange={(v) => setLend({ ...lend, max_hours: Math.max(1, v || 1) })} />
            <TextField label="Allowed shift tags" value={lend.tags} onChange={(tags) => setLend({ ...lend, tags })} hint="e.g. Day;Evening — blank allows all" />
          </div>
          <p className="mt-3 text-xs text-muted">The file contains the person's number, name, roles, skills, credentials and unavailable days in this window — never the reason (leave category).</p>
          <div className="mt-3"><Button isDisabled={!lend.employee || lend.end < lend.start || !wsId} onPress={() => void lendFile()}><FileDown size={14} aria-hidden /> Create lend file</Button></div>
        </Section>

        <Section title="Apply a file you received">
          <p className="mb-3 text-sm text-muted">Lend files add a borrowed person for the loan dates. Rule packs add or update organization and facility rules. Each file can be applied once.</p>
          <Button onPress={() => void applyFile()}><FileUp size={14} aria-hidden /> Choose lend or rule-pack file…</Button>
          {applied && (
            <div className="mt-3">
              <Notice tone="info" title={`Ready to apply (${applied.format})`} action={<><Button size="sm" variant="ghost" onPress={() => setApplied(null)}>Cancel</Button><Button size="sm" onPress={() => void confirmApply()}>Apply</Button></>}>{applied.summary}</Notice>
            </div>
          )}
        </Section>

        <Section title="Send back committed shifts">
          <p className="mb-3 text-sm text-muted">After scheduling borrowed people, send their home department the shifts you booked so they can check for conflicts.</p>
          {schedules.length === 0 ? <p className="text-sm text-muted">Save or publish a schedule first.</p> : (
            <div className="grid items-end gap-2 sm:grid-cols-[1fr_auto]">
              <SelectField label="Schedule" value={sched} onChange={setSched} options={schedules.map((s) => ({ value: String(s.id), label: `${s.name} · ${s.period_start} · ${s.status}${s.version ? ` v${s.version}` : ""}` }))} />
              <Button variant="secondary" onPress={() => void commitFile()}><FileDown size={14} aria-hidden /> Create commit file</Button>
            </div>
          )}
          <div className="mt-4">
            <Button variant="secondary" onPress={() => void checkCommit()}><FileCheck2 size={14} aria-hidden /> Check a commit file against our schedule…</Button>
          </div>
          {check && (
            <div className="mt-3">
              <Notice tone={check.conflicts.length ? "warning" : "success"} title={`${check.shifts} shift${check.shifts === 1 ? "" : "s"} booked elsewhere`}>
                {check.conflicts.length === 0 ? "No conflicts with this department's schedule." : <ul className="list-disc pl-5">{check.conflicts.map((c, i) => <li key={i}>{c}</li>)}</ul>}
              </Notice>
            </div>
          )}
        </Section>

        <Section title="Share a rule pack">
          <p className="mb-3 text-sm text-muted">Exports this department's organization and facility rules so other departments can adopt the same policy.</p>
          <div className="grid items-end gap-2 sm:grid-cols-[1fr_120px_auto]">
            <TextField label="Pack id" value={pack.id} onChange={(id) => setPack({ ...pack, id: id.trim().toUpperCase() })} />
            <NumberField label="Version" value={pack.version} min={1} onChange={(v) => setPack({ ...pack, version: Math.max(1, Math.round(v || 1)) })} />
            <Button variant="secondary" isDisabled={!pack.id || !wsId} onPress={() => void packFile()}><PackageOpen size={14} aria-hidden /> Export</Button>
          </div>
        </Section>
      </div>
    </div>
  );
}
