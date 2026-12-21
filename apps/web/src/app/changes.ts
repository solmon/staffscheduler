import type { DepartmentDoc, Schedule, Scorecard, ShiftInstance } from "../engine/types";
import { fmtDate } from "./format";

export interface PersonChange {
  employee: number;
  name: string;
  added: string[];
  removed: string[];
  hoursDelta: number;
}

/** Per-person change list between two schedules (FR-WF-011 / spec 05 change list). */
export function changeList(doc: DepartmentDoc, shifts: ShiftInstance[], before: Schedule, after: Schedule, card?: Scorecard): PersonChange[] {
  const key = (a: { shift: number; job: number; employee: number }) => `${a.shift}:${a.job}:${a.employee}`;
  const b = new Set(before.assignments.map(key));
  const a = new Set(after.assignments.map(key));
  const label = (x: { shift: number; job: number }) => {
    const s = shifts[x.shift];
    return `${s?.template ?? "?"} ${doc.dataset.jobs[x.job]?.code ?? "?"} ${s ? fmtDate(s.date, { month: "2-digit", day: "2-digit" }) : ""}`;
  };
  const hours = (x: { shift: number; effort_pct: number }) => ((shifts[x.shift]?.paid_minutes ?? 0) * x.effort_pct) / 6000;
  const out = new Map<number, PersonChange>();
  const get = (e: number) => {
    let c = out.get(e);
    if (!c) {
      c = { employee: e, name: doc.dataset.employees.find((x) => x.id === e)?.name ?? `#${e}`, added: [], removed: [], hoursDelta: 0 };
      out.set(e, c);
    }
    return c;
  };
  for (const x of after.assignments) if (!b.has(key(x))) { const c = get(x.employee); c.added.push(label(x)); c.hoursDelta += hours(x); }
  for (const x of before.assignments) if (!a.has(key(x))) { const c = get(x.employee); c.removed.push(label(x)); c.hoursDelta -= hours(x); }
  void card;
  return [...out.values()].sort((p, q) => p.name.localeCompare(q.name));
}

export function describe(c: PersonChange): string {
  const parts = [];
  if (c.added.length) parts.push(`added ${c.added.join(", ")}`);
  if (c.removed.length) parts.push(`removed ${c.removed.join(", ")}`);
  const h = Math.round(c.hoursDelta * 10) / 10;
  return `${c.name}: ${parts.join("; ")}${h ? ` (${h > 0 ? "+" : ""}${h} h)` : ""}`;
}
