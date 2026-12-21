import type { ReactNode } from "react";
import { Card } from "@heroui/react";

interface StatCardProps {
  label: string;
  value: ReactNode;
  hint?: string;
  icon: ReactNode;
  tone?: "default" | "success" | "warning" | "danger";
}

const toneClass = {
  default: "bg-accent-soft text-accent-soft-foreground",
  success: "bg-success-soft text-success-soft-foreground",
  warning: "bg-warning-soft text-warning-soft-foreground",
  danger: "bg-danger-soft text-danger-soft-foreground",
} as const;

/** Metric tile for scorecards. Tone is paired with an icon so meaning never relies on color alone. */
export function StatCard({ label, value, hint, icon, tone = "default" }: StatCardProps) {
  return (
    <Card className="transition-transform duration-200 hover:-translate-y-0.5">
      <Card.Content className="flex items-start gap-4">
        <div className={`grid size-11 shrink-0 place-items-center rounded-2xl ${toneClass[tone]}`} aria-hidden>
          {icon}
        </div>
        <div className="min-w-0">
          <p className="text-sm text-muted">{label}</p>
          <p className="text-2xl font-semibold tracking-tight tabular-nums">{value}</p>
          {hint && <p className="mt-0.5 text-xs text-muted">{hint}</p>}
        </div>
      </Card.Content>
    </Card>
  );
}
