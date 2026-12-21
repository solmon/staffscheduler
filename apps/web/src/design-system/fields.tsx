import { useId, type ReactNode } from "react";

const control =
  "w-full rounded-xl border border-border bg-background px-3 py-2 text-sm text-foreground outline-none transition focus-visible:border-accent focus-visible:ring-2 focus-visible:ring-accent/30 disabled:opacity-50";

function Wrap({ label, hint, error, id, children }: { label: string; hint?: string; error?: string; id: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium">
        {label}
      </label>
      {children}
      {error ? (
        <p id={`${id}-msg`} className="text-xs text-danger" role="alert">
          {error}
        </p>
      ) : hint ? (
        <p id={`${id}-msg`} className="text-xs text-muted">
          {hint}
        </p>
      ) : null}
    </div>
  );
}

export function TextField({ label, value, onChange, hint, error, type = "text", placeholder, disabled, list }: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  hint?: string;
  error?: string;
  type?: "text" | "date" | "time" | "search" | "email";
  placeholder?: string;
  disabled?: boolean;
  list?: string;
}) {
  const id = useId();
  return (
    <Wrap label={label} hint={hint} error={error} id={id}>
      <input id={id} type={type} className={control} value={value} placeholder={placeholder} disabled={disabled} list={list} aria-invalid={!!error} aria-describedby={hint || error ? `${id}-msg` : undefined} onChange={(e) => onChange(e.target.value)} />
    </Wrap>
  );
}

export function NumberField({ label, value, onChange, min, max, step, hint, error, disabled }: {
  label: string;
  value: number;
  onChange: (v: number) => void;
  min?: number;
  max?: number;
  step?: number;
  hint?: string;
  error?: string;
  disabled?: boolean;
}) {
  const id = useId();
  return (
    <Wrap label={label} hint={hint} error={error} id={id}>
      <input id={id} type="number" className={control} value={Number.isFinite(value) ? value : ""} min={min} max={max} step={step} disabled={disabled} onChange={(e) => onChange(e.target.valueAsNumber)} />
    </Wrap>
  );
}

export function SelectField<T extends string>({ label, value, onChange, options, hint, disabled }: {
  label: string;
  value: T;
  onChange: (v: T) => void;
  options: { value: T; label: string }[];
  hint?: string;
  disabled?: boolean;
}) {
  const id = useId();
  return (
    <Wrap label={label} hint={hint} id={id}>
      <select id={id} className={control} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </Wrap>
  );
}

export function TextArea({ label, value, onChange, rows = 4, hint }: { label: string; value: string; onChange: (v: string) => void; rows?: number; hint?: string }) {
  const id = useId();
  return (
    <Wrap label={label} hint={hint} id={id}>
      <textarea id={id} rows={rows} className={control} value={value} onChange={(e) => onChange(e.target.value)} />
    </Wrap>
  );
}

/** Toggle switch with a visible label (state is announced, not color-only). */
export function Switch({ label, checked, onChange, disabled }: { label: string; checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <label className={`inline-flex select-none items-center gap-2 text-sm ${disabled ? "cursor-not-allowed opacity-60" : "cursor-pointer"}`}>
      <input type="checkbox" role="switch" className="peer sr-only" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span aria-hidden className="relative h-5 w-9 shrink-0 rounded-full bg-default ring-1 ring-inset ring-border transition peer-checked:bg-accent peer-focus-visible:ring-2 peer-focus-visible:ring-accent/40 after:absolute after:left-0.5 after:top-0.5 after:size-4 after:rounded-full after:bg-accent-foreground after:shadow after:transition peer-checked:after:translate-x-4" />
      {label}
    </label>
  );
}

/** Search box for lists. */
export function SearchField({ label, value, onChange }: { label: string; value: string; onChange: (v: string) => void }) {
  return (
    <input type="search" aria-label={label} placeholder={`${label}…`} className={`${control} max-w-xs`} value={value} onChange={(e) => onChange(e.target.value)} />
  );
}
