import { useEffect, useMemo, useState } from "react";
import { Award, Check, Columns3, Wand2 } from "lucide-react";
import { Button, Chip, DataTable, EmptyState, PageHeader, ScoreBadge, Section, SelectField, Tabs, useToast } from "../design-system";
import { engine } from "../engine/client";
import type { Candidate, Metric, Plan } from "../engine/types";
import { useApp } from "../app/state";
import { METRIC_HELP, fmtDate, metricValue } from "../app/format";
import { changeList, describe } from "../app/changes";

const better = (m: Metric, a: number, b: number) => (m.better === "Higher" ? a > b + 1e-9 : a + 1e-9 < b);

/** Compare screen (FR-SCO-020..023, FR-GEN-050). */
export function CompareScreen() {
  const app = useApp();
  const toast = useToast();
  const run = app.run;
  const [tab, setTab] = useState<"metrics" | "diff" | "people" | "unfilled">("metrics");
  const [a, setA] = useState(0);
  const [b, setB] = useState(1);
  const [plan, setPlan] = useState<Plan | null>(null);
  const doc = app.dept!;

  useEffect(() => {
    engine().plan(app.snapshot(null)).then(setPlan).catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, app.period]);

  const best = useMemo(() => {
    const m = new Map<string, number>();
    if (!run) return m;
    for (const metric of run.candidates[0]?.scorecard.metrics ?? []) {
      let bi = 0;
      run.candidates.forEach((c, i) => {
        const v = c.scorecard.metrics.find((x) => x.id === metric.id)?.value;
        const bv = run.candidates[bi]!.scorecard.metrics.find((x) => x.id === metric.id)?.value;
        if (v !== undefined && bv !== undefined && better(metric, v, bv)) bi = i;
      });
      m.set(metric.id, bi);
    }
    return m;
  }, [run]);

  if (!run) return <EmptyState icon={<Columns3 size={26} />} title="No candidates to compare" body="Generate candidates from the Schedule screen." action={<Button onPress={() => app.go("schedule")}><Wand2 size={16} aria-hidden /> Go to Schedule</Button>} />;

  const accept = async (c: Candidate) => {
    await app.newDraft(c.schedule, c.profile_name, c.scorecard.composite ?? undefined);
    await app.audit("run.accept", { profile: c.profile, composite: c.scorecard.composite });
    toast(`${c.profile_name} is now the draft.`, "success");
    app.go("schedule");
  };

  const cands = run.candidates;
  const top = cands.reduce((x, c) => (c.scorecard.raw_composite > x.scorecard.raw_composite ? c : x), cands[0]!);
  const empName = (id: number) => doc.dataset.employees.find((e) => e.id === id)?.name ?? `#${id}`;

  return (
    <div>
      <PageHeader title="Compare candidates" subtitle={`${cands.length} candidates · ${cands[0]?.solver} solver · ${fmtDate(app.period.start)} – ${fmtDate(app.period.end)}`} />
      <div className="mb-6 grid gap-4" style={{ gridTemplateColumns: `repeat(auto-fit, minmax(220px, 1fr))` }}>
        {cands.map((c) => (
          <div key={c.index} className={`flex flex-col gap-3 rounded-3xl border bg-surface p-5 transition hover:-translate-y-0.5 ${c === top ? "border-accent shadow-lg" : "border-border"}`}>
            <div className="flex items-center gap-2">
              <p className="font-semibold">{c.profile_name}</p>
              {c === top && <Award size={16} aria-label="Highest score" className="text-accent" />}
            </div>
            <ScoreBadge score={c.scorecard.composite} size="lg" />
            <div className="flex flex-wrap gap-1">
              {c.dominated && <Chip size="sm" color="warning" variant="soft">Dominated</Chip>}
              <Chip size="sm" variant="soft">{Math.round((1 - c.overlap) * 100)}% different</Chip>
            </div>
            <ul className="text-xs text-muted">
              {c.scorecard.categories.slice(0, 5).map((k) => <li key={k.category} className="flex justify-between"><span>{k.category}</span><span className="tabular-nums">{k.score.toFixed(0)}</span></li>)}
            </ul>
            <Button className="mt-auto" variant={c === top ? "primary" : "secondary"} onPress={() => void accept(c)}><Check size={16} aria-hidden /> Accept</Button>
          </div>
        ))}
      </div>
      <div className="mb-4"><Tabs label="Comparison views" value={tab} onChange={setTab} items={[{ id: "metrics", label: "Metrics" }, { id: "diff", label: "Differences" }, { id: "people", label: "Per employee" }, { id: "unfilled", label: `Unfilled (${run.unfilled.length})` }]} /></div>

      {tab === "metrics" && (
        <div className="overflow-auto rounded-3xl border border-border bg-surface">
          <table className="w-full text-sm">
            <caption className="sr-only">Scorecard metrics by candidate. The best value in each row is marked.</caption>
            <thead className="bg-surface-secondary text-left text-muted">
              <tr><th scope="col" className="px-4 py-2.5 font-medium">Metric</th>{cands.map((c) => <th key={c.index} scope="col" className="px-4 py-2.5 text-right font-medium">{c.profile_name}</th>)}</tr>
            </thead>
            <tbody>
              {cands[0]!.scorecard.metrics.map((m) => (
                <tr key={m.id} className="border-t border-separator">
                  <th scope="row" className="px-4 py-2 text-left font-normal"><span title={METRIC_HELP[m.id]}>{m.label}</span> <span className="text-xs text-muted">{m.better === "Higher" ? "↑" : "↓"}</span></th>
                  {cands.map((c, i) => {
                    const v = c.scorecard.metrics.find((x) => x.id === m.id)!;
                    const isBest = best.get(m.id) === i && cands.length > 1;
                    return <td key={c.index} className={`px-4 py-2 text-right tabular-nums ${isBest ? "bg-success-soft font-semibold text-success-soft-foreground" : ""}`}>{isBest && <Check size={12} aria-label="Best" className="mr-1 inline" />}{metricValue(v)}</td>;
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {tab === "diff" && plan && (
        <Section title="What changes between two candidates" actions={<div className="flex gap-2">
          <div className="w-44"><SelectField label="From" value={String(a)} onChange={(v) => setA(Number(v))} options={cands.map((c, i) => ({ value: String(i), label: c.profile_name }))} /></div>
          <div className="w-44"><SelectField label="To" value={String(b)} onChange={(v) => setB(Number(v))} options={cands.map((c, i) => ({ value: String(i), label: c.profile_name }))} /></div>
        </div>}>
          {cands[a] && cands[b] && (() => {
            const ch = changeList(doc, plan.shifts, cands[a]!.schedule, cands[b]!.schedule);
            return ch.length === 0 ? <p className="text-sm text-muted">No differences.</p> : <ul className="max-h-[50dvh] list-disc overflow-auto pl-5 text-sm">{ch.map((p) => <li key={p.employee} className="py-0.5">{describe(p)}</li>)}</ul>;
          })()}
        </Section>
      )}

      {tab === "people" && (
        <DataTable caption="Per-employee breakdown for the selected candidate" rowKey={(r) => r.employee} rows={(cands[a] ?? top).scorecard.employees.filter((s) => s.shifts > 0 || s.target_hours > 0)} columns={[
          { key: "n", header: "Employee", render: (r) => empName(r.employee) },
          { key: "h", header: "Hours / target", className: "text-right tabular-nums", render: (r) => `${r.hours.toFixed(0)} / ${r.target_hours.toFixed(0)}` },
          { key: "s", header: "Shifts", className: "text-right tabular-nums", render: (r) => r.shifts },
          { key: "w", header: "Weekends", className: "text-right tabular-nums", render: (r) => r.weekends },
          { key: "ni", header: "Nights", className: "text-right tabular-nums", render: (r) => r.nights },
          { key: "r", header: "Min rest", className: "text-right tabular-nums", render: (r) => (r.min_rest_hours == null ? "–" : `${r.min_rest_hours.toFixed(0)} h`) },
          { key: "run", header: "Longest run", className: "text-right tabular-nums", render: (r) => r.longest_run },
          { key: "p", header: "Requests", className: "text-right tabular-nums", render: (r) => (r.requests ? `${r.requests_honored}/${r.requests}` : "–") },
        ]} />
      )}

      {tab === "unfilled" && plan && (
        run.unfilled.length === 0 ? <p className="text-sm text-muted">Every required slot is filled in the best candidate.</p> : (
          <DataTable caption="Why slots stayed unfilled" rowKey={(r) => `${r.shift}-${r.job}`} rows={run.unfilled} columns={[
            { key: "d", header: "Shift", render: (r) => `${fmtDate(plan.shifts[r.shift]?.date ?? "")} ${plan.shifts[r.shift]?.template ?? ""}` },
            { key: "j", header: "Job", render: (r) => doc.dataset.jobs[r.job]?.name ?? "" },
            { key: "m", header: "Missing", className: "text-right", render: (r) => r.missing },
            { key: "why", header: "Why people couldn't take it", render: (r) => <span className="text-xs">{r.reasons.slice(0, 4).map((x) => `${x.code}${x.rule_id ? ` (${x.rule_id})` : ""} × ${x.count}`).join(" · ")}</span> },
          ]} />
        )
      )}
    </div>
  );
}
