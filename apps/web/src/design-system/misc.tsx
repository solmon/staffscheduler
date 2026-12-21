import type { ReactNode } from "react";
import { AlertTriangle, CheckCircle2, Info, OctagonAlert } from "lucide-react";

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: ReactNode; actions?: ReactNode }) {
  return (
    <div className="mb-6 flex flex-wrap items-end gap-4">
      <div className="min-w-0">
        <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
        {subtitle && <p className="mt-1 text-sm text-muted">{subtitle}</p>}
      </div>
      {actions && <div className="ml-auto flex flex-wrap items-center gap-2">{actions}</div>}
    </div>
  );
}

export function EmptyState({ icon, title, body, action }: { icon: ReactNode; title: string; body?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center rounded-3xl border border-dashed border-border bg-surface px-6 py-14 text-center">
      <div aria-hidden className="mb-4 grid size-14 place-items-center rounded-2xl bg-gradient-to-br from-brand-from to-brand-to text-white shadow-lg">
        {icon}
      </div>
      <h2 className="text-lg font-semibold">{title}</h2>
      {body && <p className="mt-1 max-w-md text-sm text-muted">{body}</p>}
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}

const tones = {
  info: { cls: "bg-accent-soft text-accent-soft-foreground", Icon: Info },
  success: { cls: "bg-success-soft text-success-soft-foreground", Icon: CheckCircle2 },
  warning: { cls: "bg-warning-soft text-warning-soft-foreground", Icon: AlertTriangle },
  danger: { cls: "bg-danger-soft text-danger-soft-foreground", Icon: OctagonAlert },
} as const;

/** Inline message; icon + text so meaning never relies on color alone. */
export function Notice({ tone = "info", title, children, action }: { tone?: keyof typeof tones; title?: string; children?: ReactNode; action?: ReactNode }) {
  const { cls, Icon } = tones[tone];
  return (
    <div role={tone === "danger" ? "alert" : "status"} className={`flex items-start gap-3 rounded-2xl px-4 py-3 text-sm ${cls}`}>
      <Icon size={18} className="mt-0.5 shrink-0" aria-hidden />
      <div className="min-w-0 flex-1">
        {title && <p className="font-medium">{title}</p>}
        {children && <div className={title ? "mt-0.5 opacity-90" : ""}>{children}</div>}
      </div>
      {action}
    </div>
  );
}

export function ProgressBar({ value, label }: { value: number; label: string }) {
  const pct = Math.max(0, Math.min(100, Math.round(value * 100)));
  return (
    <div role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct} className="h-2 w-full overflow-hidden rounded-full bg-surface-secondary">
      <div className="h-full rounded-full bg-gradient-to-r from-brand-from to-brand-to transition-[width] duration-300" style={{ width: `${pct}%` }} />
    </div>
  );
}

export function Spinner({ label = "Loading" }: { label?: string }) {
  return (
    <span role="status" aria-label={label} className="inline-block size-4 animate-spin rounded-full border-2 border-current border-r-transparent align-[-2px]" />
  );
}

/** Composite score badge: "Invalid" when hard rules break (FR-SCO-003). */
export function ScoreBadge({ score, size = "md" }: { score: number | null | undefined; size?: "md" | "lg" }) {
  const big = size === "lg";
  if (score === null || score === undefined) {
    return <span className={`inline-flex items-center gap-1 rounded-full bg-danger-soft px-2.5 py-0.5 font-semibold text-danger-soft-foreground ${big ? "text-base" : "text-xs"}`}><OctagonAlert size={big ? 16 : 12} aria-hidden /> Invalid</span>;
  }
  const tone = score >= 80 ? "bg-success-soft text-success-soft-foreground" : score >= 60 ? "bg-warning-soft text-warning-soft-foreground" : "bg-danger-soft text-danger-soft-foreground";
  return <span className={`inline-flex items-center rounded-full px-2.5 py-0.5 font-semibold tabular-nums ${tone} ${big ? "text-2xl" : "text-xs"}`}>{score.toFixed(0)}</span>;
}

export function Section({ title, children, actions }: { title: string; children: ReactNode; actions?: ReactNode }) {
  return (
    <section className="rounded-3xl border border-border bg-surface p-5">
      <div className="mb-3 flex items-center gap-2">
        <h2 className="font-semibold">{title}</h2>
        {actions && <div className="ml-auto flex gap-2">{actions}</div>}
      </div>
      {children}
    </section>
  );
}
