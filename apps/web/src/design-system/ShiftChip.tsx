import { Lock } from "lucide-react";

/** Shift/job chip for the roster grid. Tag color plus a text label, never color alone. */
export function ShiftChip({ template, job, effort, tag, locked, warn, onClick, title }: {
  template: string;
  job: string;
  effort: number;
  tag: "day" | "night" | "other";
  locked?: boolean;
  warn?: boolean;
  onClick?: () => void;
  title?: string;
}) {
  const stripe = tag === "night" ? "border-l-shift-night" : tag === "day" ? "border-l-shift-day" : "border-l-shift-weekend";
  return (
    <button
      type="button"
      onClick={onClick}
      title={title}
      className={`flex w-full items-center gap-1 truncate rounded-md border border-border border-l-4 ${stripe} bg-background px-1.5 py-0.5 text-left text-[11px] leading-tight outline-focus hover:bg-surface-hover ${warn ? "ring-1 ring-breach-soft" : ""}`}
    >
      {locked && <Lock size={10} aria-label="Locked" className="shrink-0 text-muted" />}
      <span className="font-semibold">{template}</span>
      <span className="truncate text-muted">{job}</span>
      {effort < 100 && <span className="ml-auto shrink-0 tabular-nums text-muted">{effort}%</span>}
    </button>
  );
}
