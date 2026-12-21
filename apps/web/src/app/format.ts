import type { DepartmentDoc, Metric, ShiftInstance } from "../engine/types";

export const fmtDate = (iso: string, opts: Intl.DateTimeFormatOptions = { weekday: "short", month: "short", day: "numeric" }) =>
  new Date(`${iso}T00:00:00Z`).toLocaleDateString(undefined, { ...opts, timeZone: "UTC" });

export const fmtDateTime = (iso: string) => new Date(iso).toLocaleString();

export function days(period: { start: string; end: string }): string[] {
  const out: string[] = [];
  for (let t = Date.parse(`${period.start}T00:00:00Z`); t <= Date.parse(`${period.end}T00:00:00Z`); t += 86_400_000) out.push(new Date(t).toISOString().slice(0, 10));
  return out;
}

export function addDays(iso: string, n: number): string {
  return new Date(Date.parse(`${iso}T00:00:00Z`) + n * 86_400_000).toISOString().slice(0, 10);
}

export const shiftTag = (s: Pick<ShiftInstance, "tags">): "day" | "night" | "other" =>
  s.tags.includes("Night") ? "night" : s.tags.includes("Day") ? "day" : "other";

export function lookups(doc: DepartmentDoc) {
  const emp = new Map(doc.dataset.employees.map((e) => [e.id, e]));
  return {
    emp,
    empName: (id: number) => emp.get(id)?.name ?? `#${id}`,
    job: (j: number) => doc.dataset.jobs[j],
    template: (code: string) => doc.dataset.templates.find((t) => t.code === code),
  };
}

export function metricValue(m: Metric): string {
  if (m.unit === "%") return `${m.value.toFixed(1)}%`;
  if (m.unit === "J") return m.value.toFixed(3);
  if (m.unit === "×") return `${m.value.toFixed(2)}×`;
  const v = Number.isInteger(m.value) ? m.value.toString() : m.value.toFixed(1);
  return m.unit ? `${v} ${m.unit}` : v;
}

/** Plain-language metric help (FR-SCO-024). */
export const METRIC_HELP: Record<string, string> = {
  "M-COV-1": "Share of required work that is staffed. Aim for 100%.",
  "M-COV-2": "Required slots left empty, weighted by priority. Lower is better.",
  "M-COV-3": "Staffing compared with the target (above minimum).",
  "M-COV-4": "Shifts where someone is booked for less than their full shift.",
  "M-WRK-1": "Most shifts any one person works. The score looks at how evenly shifts are spread.",
  "M-WRK-2": "Average gap between hours worked and each person's FTE target.",
  "M-WRK-3": "Total hours over the weekly overtime threshold.",
  "M-RST-1": "Shortest rest between two shifts for anyone.",
  "M-RST-2": "Rest gaps under 12 hours.",
  "M-RST-3": "Longest run of consecutive working days.",
  "M-FAI-1": "How evenly weekends are shared (1.0 = perfectly even), including history.",
  "M-FAI-2": "How evenly nights are shared.",
  "M-FAI-3": "How evenly holidays are shared.",
  "M-FAI-4": "How evenly hours are shared relative to FTE.",
  "M-PRF-1": "Day-off requests honored.",
  "M-PRF-2": "Preferred and avoided shifts respected.",
  "M-SKL-1": "Slots with a preferred skill filled by someone who has it.",
  "M-SKL-2": "Skill levels well above what a job needs (cost of over-qualification).",
  "M-STB-1": "Assignments changed compared with the published schedule.",
  "M-STB-2": "People whose schedule changed.",
  "M-CST-1": "Labor cost relative to all straight-time hours.",
  "M-VIO-1": "Hard-rule breaches. Must be 0.",
  "M-VIO-2": "Soft-rule breaches.",
};
