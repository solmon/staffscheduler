import { OctagonAlert, TriangleAlert } from "lucide-react";
import { ScoreBadge, Spinner } from "../../design-system";
import type { Scorecard } from "../../engine/types";
import { METRIC_HELP, metricValue } from "../../app/format";

/** Live scorecard sidebar (FR-SCO-012: composite always with its breakdown). */
export function ScorePanel({ card, busy }: { card: Scorecard | null; busy: boolean }) {
  if (!card) return <div className="rounded-3xl border border-border bg-surface p-5"><Spinner label="Scoring" /> <span className="text-sm text-muted">Scoring…</span></div>;
  const hard = card.check.violations.filter((v) => v.severity === "Hard");
  const soft = card.check.violations.filter((v) => v.severity === "Soft" && v.code !== "UNFILLED" && v.code !== "BELOW_TARGET");
  return (
    <div className="flex flex-col gap-4 rounded-3xl border border-border bg-surface p-5">
      <div className="flex items-center gap-3">
        <div>
          <p className="text-sm text-muted">Composite score {busy && <Spinner label="Re-scoring" />}</p>
          <ScoreBadge score={card.composite} size="lg" />
        </div>
      </div>
      <ul className="flex flex-col gap-2">
        {card.categories.map((c) => (
          <li key={c.category} className="text-sm">
            <div className="flex justify-between"><span>{c.category}</span><span className="tabular-nums text-muted">{c.score.toFixed(0)}</span></div>
            <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-surface-secondary"><div className="h-full rounded-full bg-accent" style={{ width: `${c.score}%` }} /></div>
          </li>
        ))}
      </ul>
      <details className="text-sm">
        <summary className="cursor-pointer font-medium">All metrics</summary>
        <dl className="mt-2 grid grid-cols-[1fr_auto] gap-x-3 gap-y-1">
          {card.metrics.map((m) => (
            <div key={m.id} className="contents">
              <dt className="truncate text-muted" title={METRIC_HELP[m.id]}>{m.label}</dt>
              <dd className="text-right tabular-nums">{metricValue(m)}</dd>
            </div>
          ))}
        </dl>
      </details>
      {hard.length > 0 && (
        <div>
          <p className="mb-1 flex items-center gap-1 text-sm font-medium text-danger"><OctagonAlert size={14} aria-hidden /> {hard.length} hard breach(es)</p>
          <ul className="max-h-40 overflow-auto text-xs">{hard.slice(0, 30).map((v, i) => <li key={i} className="py-0.5">{v.message}</li>)}</ul>
        </div>
      )}
      {soft.length > 0 && (
        <div>
          <p className="mb-1 flex items-center gap-1 text-sm font-medium"><TriangleAlert size={14} aria-hidden className="text-warning" /> {soft.length} soft issue(s)</p>
          <ul className="max-h-48 overflow-auto text-xs text-muted">{soft.slice(0, 40).map((v, i) => <li key={i} className="py-0.5">{v.message}</li>)}</ul>
        </div>
      )}
    </div>
  );
}
