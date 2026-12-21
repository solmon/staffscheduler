import type { ReactNode } from "react";

/** Segmented tabs (WAI-ARIA tabs pattern, arrow-key navigation). */
export function Tabs<T extends string>({ value, onChange, items, label }: { value: T; onChange: (v: T) => void; items: { id: T; label: ReactNode }[]; label: string }) {
  const idx = items.findIndex((i) => i.id === value);
  return (
    <div
      role="tablist"
      aria-label={label}
      className="inline-flex gap-1 rounded-2xl bg-surface-secondary p-1"
      onKeyDown={(e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        const next = items[(idx + (e.key === "ArrowRight" ? 1 : items.length - 1)) % items.length];
        if (next) onChange(next.id);
      }}
    >
      {items.map((i) => (
        <button
          key={i.id}
          type="button"
          role="tab"
          aria-selected={i.id === value}
          tabIndex={i.id === value ? 0 : -1}
          onClick={() => onChange(i.id)}
          className={`rounded-xl px-3 py-1.5 text-sm font-medium outline-focus transition ${i.id === value ? "bg-surface text-foreground shadow-sm" : "text-muted hover:text-foreground"}`}
        >
          {i.label}
        </button>
      ))}
    </div>
  );
}
