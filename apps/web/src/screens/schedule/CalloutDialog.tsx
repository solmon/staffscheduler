import { useEffect, useState } from "react";
import { PhoneOff, Users } from "lucide-react";
import { Button, Modal, Notice, ProgressBar, ScoreBadge, SelectField, TextField } from "../../design-system";
import { engine } from "../../engine/client";
import type { Candidate, Plan, RunResult } from "../../engine/types";
import { useApp, nowIso } from "../../app/state";
import { changeList, describe } from "../../app/changes";

const CATEGORIES = ["Sick", "Family", "Emergency", "Other"];

/** Call-out (FR-WF-010/011): record the absence, see 2–3 repair options, accept one. */
export function CalloutDialog({ employee, date, plan, onClose }: { employee: number | null; date: string | null; plan: Plan | null; onClose: () => void }) {
  const app = useApp();
  const doc = app.dept!;
  const draft = app.draft;
  const [who, setWho] = useState<number>(employee ?? doc.dataset.employees[0]?.id ?? 0);
  const [start, setStart] = useState(date ?? app.period.start);
  const [end, setEnd] = useState(date ?? app.period.start);
  const [category, setCategory] = useState("Sick");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<RunResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const open = employee !== null;

  useEffect(() => {
    if (employee !== null) {
      setWho(employee);
      setStart(date ?? app.period.start);
      setEnd(date ?? app.period.start);
      setResult(null);
      setError(null);
    }
  }, [employee, date, app.period.start]);

  const repair = async () => {
    if (!draft) return;
    setBusy(true);
    setError(null);
    try {
      const opts = await engine().defaultRepairOptions();
      const res = await engine().repair(app.snapshot(draft.schedule), draft.schedule, { employee: who, start, end, category }, opts);
      setResult(res);
      await app.audit("callout.repair", { employee: who, start, end });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const accept = async (c: Candidate) => {
    if (!draft) return;
    // Record the absence as leave (category only) so future runs respect it.
    const next = structuredClone(doc);
    const e = next.dataset.employees.find((x) => x.id === who);
    e?.leave.push({ start, end, category, approved: true });
    await app.saveDept(next, "callout.record", { employee: who, start, end });
    await app.saveDraft({ ...draft, id: 0, status: "Draft", version: 0, name: `${draft.name} · repair (${c.profile_name})`, created_at: nowIso(), schedule: c.schedule, composite: c.scorecard.composite ?? undefined, note: `Call-out ${start}–${end}` });
    await app.audit("callout.accept", { employee: who, option: c.profile });
    onClose();
  };

  const leaveGap = async () => {
    const next = structuredClone(doc);
    next.dataset.employees.find((x) => x.id === who)?.leave.push({ start, end, category, approved: true });
    await app.saveDept(next, "callout.record", { employee: who, start, end, repaired: false });
    if (draft) {
      const inRange = (s: number) => { const d = plan?.shifts[s]?.date ?? ""; return d >= start && d <= end; };
      await app.saveDraft({ ...draft, schedule: { assignments: draft.schedule.assignments.filter((a) => !(a.employee === who && inRange(a.shift))) } });
    }
    onClose();
  };

  return (
    <Modal open={open} onClose={onClose} size="xl" title="Record call-out">
      {!draft ? <Notice tone="warning">Open or generate a schedule first.</Notice> : (
        <div className="grid gap-5">
          <div className="grid gap-4 sm:grid-cols-4">
            <SelectField label="Employee" value={String(who)} onChange={(v) => setWho(Number(v))} options={doc.dataset.employees.filter((e) => e.active).map((e) => ({ value: String(e.id), label: `${e.name} (${e.number})` }))} />
            <TextField label="From" type="date" value={start} onChange={setStart} />
            <TextField label="To" type="date" value={end} onChange={(v) => setEnd(v < start ? start : v)} />
            <SelectField label="Category" value={category} onChange={setCategory} options={CATEGORIES.map((c) => ({ value: c, label: c }))} hint="A category only. Never record medical details." />
          </div>
          <div className="flex gap-2">
            <Button onPress={() => void repair()} isDisabled={busy}><PhoneOff size={16} aria-hidden /> Find repair options</Button>
            <Button variant="ghost" onPress={() => void leaveGap()} isDisabled={busy}>Leave gaps open</Button>
          </div>
          {busy && <ProgressBar value={0.5} label="Repairing" />}
          {error && <Notice tone="danger">{error}</Notice>}
          {result && plan && (
            <div className="grid gap-4 lg:grid-cols-3">
              {result.candidates.map((c) => {
                const changes = changeList(doc, plan.shifts, draft.schedule, c.schedule);
                const unfilled = c.scorecard.check.unfilled.reduce((n, u) => n + u.missing, 0);
                return (
                  <div key={c.index} className="flex flex-col gap-3 rounded-3xl border border-border bg-surface p-4">
                    <div className="flex items-center gap-2">
                      <p className="font-semibold">{c.profile_name}</p>
                      <span className="ml-auto"><ScoreBadge score={c.scorecard.composite} /></span>
                    </div>
                    <p className="text-sm text-muted"><Users size={14} aria-hidden className="inline" /> {changes.length} people affected · {unfilled} slot(s) still open</p>
                    <ul className="max-h-48 list-disc overflow-auto pl-4 text-sm">
                      {changes.map((p) => <li key={p.employee}>{describe(p)}</li>)}
                    </ul>
                    <Button className="mt-auto" variant={c.index === 0 ? "primary" : "secondary"} onPress={() => void accept(c)}>Accept option</Button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </Modal>
  );
}
