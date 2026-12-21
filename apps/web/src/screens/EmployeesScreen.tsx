import { useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Plus, Trash2, UserRound } from "lucide-react";
import { Button, Chip, EmptyState, NumberField, PageHeader, SearchField, Section, SelectField, Switch, TextField } from "../design-system";
import type { Day, Employee } from "../engine/types";
import { useApp } from "../app/state";

const DAYS: Day[] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/** Employees: searchable virtual list + detail editor (spec 06 main screens). */
export function EmployeesScreen() {
  const app = useApp();
  const doc = app.dept!;
  const d = doc.dataset;
  const [q, setQ] = useState("");
  const [role, setRole] = useState("all");
  const [sel, setSel] = useState<number | null>(d.employees[0]?.id ?? null);

  const list = useMemo(() => d.employees.filter((e) => (role === "all" || e.primary_role === role) && `${e.name} ${e.number}`.toLowerCase().includes(q.toLowerCase())), [d.employees, q, role]);
  const parent = useRef<HTMLDivElement>(null);
  const virt = useVirtualizer({ count: list.length, getScrollElement: () => parent.current, estimateSize: () => 56, overscan: 8 });
  const emp = d.employees.find((e) => e.id === sel) ?? null;

  const update = async (patch: (e: Employee) => void, action = "employee.update") => {
    if (!emp) return;
    const next = structuredClone(doc);
    const e = next.dataset.employees.find((x) => x.id === emp.id)!;
    patch(e);
    await app.saveDept(next, action, { employee: emp.id });
  };

  const add = async () => {
    const next = structuredClone(doc);
    const id = Math.max(0, ...next.dataset.employees.map((e) => e.id)) + 1;
    const role0 = next.dataset.roles[0]?.code ?? "STAFF";
    next.dataset.employees.push({ id, number: `N${String(id).padStart(4, "0")}`, name: "New employee", home_department: next.dataset.department.code, job_title: undefined, primary_role: role0, secondary_roles: [], employee_type: "FT", fte: 1, level: "Staff", skills: [], removed_skills: [], credentials: [], leave: [], unavailable_days: [], preferences: [], float_departments: [], seniority_date: null, active: true });
    await app.saveDept(next, "employee.create", { employee: id });
    setSel(id);
  };

  return (
    <div>
      <PageHeader title="Employees" subtitle={`${d.employees.filter((e) => e.active).length} active of ${d.employees.length}`} actions={<Button onPress={() => void add()}><Plus size={16} aria-hidden /> Add employee</Button>} />
      {d.employees.length === 0 ? (
        <EmptyState icon={<UserRound size={26} />} title="No employees yet" body="Add people one by one, or import them from the Excel template." action={<Button onPress={() => app.go("io")}>Import from Excel</Button>} />
      ) : (
        <div className="grid gap-4 lg:grid-cols-[360px_1fr]">
          <div className="flex flex-col gap-2">
            <div className="flex gap-2">
              <SearchField label="Search employees" value={q} onChange={setQ} />
              <select aria-label="Filter by role" className="rounded-xl border border-border bg-background px-2 text-sm" value={role} onChange={(e) => setRole(e.target.value)}>
                <option value="all">All roles</option>
                {d.roles.map((r) => <option key={r.code} value={r.code}>{r.name}</option>)}
              </select>
            </div>
            <div ref={parent} className="h-[68dvh] overflow-auto rounded-2xl border border-border bg-surface" role="listbox" aria-label="Employees">
              <div style={{ height: virt.getTotalSize(), position: "relative" }}>
                {virt.getVirtualItems().map((v) => {
                  const e = list[v.index]!;
                  return (
                    <button key={e.id} type="button" role="option" aria-selected={sel === e.id} onClick={() => setSel(e.id)} className={`absolute left-0 flex w-full items-center gap-3 border-b border-separator px-3 text-left outline-focus ${sel === e.id ? "bg-accent-soft" : "hover:bg-surface-hover"}`} style={{ top: v.start, height: 56 }}>
                      <span aria-hidden className="grid size-8 shrink-0 place-items-center rounded-full bg-surface-secondary text-xs font-semibold">{e.name.split(" ").map((p) => p[0]).join("").slice(0, 2)}</span>
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-sm font-medium">{e.name}</span>
                        <span className="block truncate text-xs text-muted">{e.number} · {e.primary_role} · {e.employee_type} · FTE {e.fte}</span>
                      </span>
                      {!e.active && <Chip size="sm" variant="soft">Inactive</Chip>}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
          {emp && <EmployeeDetail key={emp.id} emp={emp} update={update} />}
        </div>
      )}
    </div>
  );
}

function EmployeeDetail({ emp, update }: { emp: Employee; update: (f: (e: Employee) => void, action?: string) => Promise<void> }) {
  const app = useApp();
  const d = app.dept!.dataset;
  const [skill, setSkill] = useState(d.skills[0]?.code ?? "");
  const [level, setLevel] = useState(2);
  const [leave, setLeave] = useState({ start: app.period.start, end: app.period.start, category: "PTO", approved: true });
  const [cred, setCred] = useState({ code: d.credentials[0]?.code ?? "", valid_from: app.period.start, valid_to: "" });
  const roles = d.roles.length ? d.roles.map((r) => ({ value: r.code, label: r.name })) : [{ value: emp.primary_role, label: emp.primary_role }];

  return (
    <div className="flex flex-col gap-4">
      <Section title="Profile" actions={<Switch label="Active" checked={emp.active} onChange={(v) => void update((e) => { e.active = v; })} />}>
        <div className="grid gap-4 sm:grid-cols-3">
          <TextField label="Display name" value={emp.name} onChange={(v) => void update((e) => { e.name = v; })} />
          <TextField label="Employee number" value={emp.number} onChange={(v) => void update((e) => { e.number = v; })} />
          <SelectField label="Primary role" value={emp.primary_role} onChange={(v) => void update((e) => { e.primary_role = v; })} options={roles} />
          <SelectField label="Employee type" value={emp.employee_type} onChange={(v) => void update((e) => { e.employee_type = v; })} options={["FT", "PT", "PRN", "CONTRACT", "AGENCY"].map((t) => ({ value: t, label: t }))} />
          <NumberField label="FTE" value={emp.fte} min={0} max={1} step={0.1} onChange={(v) => Number.isFinite(v) && v >= 0 && v <= 1 && void update((e) => { e.fte = v; })} />
          <TextField label="Level" value={emp.level} onChange={(v) => void update((e) => { e.level = v; })} />
          <SelectField label="Job title" value={emp.job_title ?? ""} onChange={(v) => void update((e) => { e.job_title = v || undefined; })} options={[{ value: "", label: "None" }, ...d.titles.map((t) => ({ value: t.code, label: t.name }))]} hint="Titles add default skills." />
        </div>
        <fieldset className="mt-4">
          <legend className="mb-1 text-sm font-medium">Never available on</legend>
          <div className="flex flex-wrap gap-3">{DAYS.map((day) => <Switch key={day} label={day} checked={emp.unavailable_days.includes(day)} onChange={(v) => void update((e) => { e.unavailable_days = v ? [...e.unavailable_days, day] : e.unavailable_days.filter((x) => x !== day); })} />)}</div>
        </fieldset>
      </Section>
      <div className="grid gap-4 xl:grid-cols-2">
        <Section title="Skills">
          <ul className="mb-3 flex flex-wrap gap-2">
            {emp.skills.map((s) => (
              <li key={s.skill} className="inline-flex items-center gap-1 rounded-full bg-surface-secondary py-0.5 pl-3 pr-1 text-sm">
                {s.skill} <span className="text-muted">L{s.level}</span>
                <button type="button" aria-label={`Remove ${s.skill}`} className="rounded-full p-1 outline-focus hover:bg-surface-hover" onClick={() => void update((e) => { e.skills = e.skills.filter((x) => x.skill !== s.skill); })}><Trash2 size={12} aria-hidden /></button>
              </li>
            ))}
            {emp.skills.length === 0 && <li className="text-sm text-muted">No skills.</li>}
          </ul>
          {d.skills.length > 0 && (
            <div className="flex items-end gap-2">
              <div className="flex-1"><SelectField label="Skill" value={skill} onChange={setSkill} options={d.skills.map((s) => ({ value: s.code, label: s.name }))} /></div>
              <div className="w-24"><NumberField label="Level" value={level} min={1} max={d.skills.find((s) => s.code === skill)?.max_level ?? 4} onChange={setLevel} /></div>
              <Button variant="secondary" onPress={() => void update((e) => { e.skills = [...e.skills.filter((x) => x.skill !== skill), { skill, level }]; e.removed_skills = e.removed_skills.filter((x) => x !== skill); }, "employee.skill")}>Set</Button>
            </div>
          )}
        </Section>
        <Section title="Credentials">
          <ul className="mb-3 text-sm">
            {emp.credentials.map((c) => (
              <li key={c.code} className="flex items-center gap-2 py-1">
                <span className="flex-1">{c.code} <span className="text-muted">{c.valid_from} → {c.valid_to ?? "no expiry"}</span></span>
                <Button size="sm" variant="ghost" isIconOnly aria-label={`Remove ${c.code}`} onPress={() => void update((e) => { e.credentials = e.credentials.filter((x) => x.code !== c.code); })}><Trash2 size={14} aria-hidden /></Button>
              </li>
            ))}
          </ul>
          {d.credentials.length > 0 && (
            <div className="grid grid-cols-[1fr_auto_auto_auto] items-end gap-2">
              <SelectField label="Credential" value={cred.code} onChange={(v) => setCred({ ...cred, code: v })} options={d.credentials.map((c) => ({ value: c.code, label: c.name }))} />
              <TextField label="From" type="date" value={cred.valid_from} onChange={(v) => setCred({ ...cred, valid_from: v })} />
              <TextField label="To" type="date" value={cred.valid_to} onChange={(v) => setCred({ ...cred, valid_to: v })} />
              <Button variant="secondary" onPress={() => void update((e) => { e.credentials = [...e.credentials.filter((x) => x.code !== cred.code), { code: cred.code, valid_from: cred.valid_from, valid_to: cred.valid_to || null }]; }, "employee.credential")}>Set</Button>
            </div>
          )}
        </Section>
        <Section title="Leave">
          <p className="mb-2 text-xs text-muted">Record a category only (PTO, Training, Protected). Never medical details.</p>
          <ul className="mb-3 text-sm">
            {emp.leave.filter((l) => l.start > "1900").map((l, i) => (
              <li key={i} className="flex items-center gap-2 py-1">
                <span className="flex-1">{l.start} → {l.end} · {l.category} · {l.approved ? "Approved" : "Pending"}</span>
                <Button size="sm" variant="ghost" isIconOnly aria-label="Remove leave" onPress={() => void update((e) => { e.leave = e.leave.filter((x) => x !== e.leave.find((y) => y.start === l.start && y.end === l.end && y.category === l.category)); }, "employee.leave")}><Trash2 size={14} aria-hidden /></Button>
              </li>
            ))}
          </ul>
          <div className="grid grid-cols-2 items-end gap-2 sm:grid-cols-5">
            <TextField label="From" type="date" value={leave.start} onChange={(v) => setLeave({ ...leave, start: v, end: leave.end < v ? v : leave.end })} />
            <TextField label="To" type="date" value={leave.end} onChange={(v) => setLeave({ ...leave, end: v })} />
            <SelectField label="Category" value={leave.category} onChange={(v) => setLeave({ ...leave, category: v })} options={["PTO", "Training", "Protected", "Other"].map((c) => ({ value: c, label: c }))} />
            <SelectField label="Status" value={leave.approved ? "a" : "p"} onChange={(v) => setLeave({ ...leave, approved: v === "a" })} options={[{ value: "a", label: "Approved" }, { value: "p", label: "Pending" }]} />
            <Button variant="secondary" onPress={() => void update((e) => { e.leave = [...e.leave, { ...leave }]; }, "employee.leave")}>Add</Button>
          </div>
        </Section>
        <Section title="Preferences">
          <ul className="text-sm">
            {emp.preferences.map((p, i) => (
              <li key={i} className="flex items-center gap-2 py-1">
                <span className="flex-1">{"PreferShift" in p.kind ? `Prefers ${p.kind.PreferShift.template}` : "AvoidShift" in p.kind ? `Avoids ${p.kind.AvoidShift.template}` : `Day off ${p.kind.DayOff.date}`} <span className="text-muted">weight {p.weight}</span></span>
                <Button size="sm" variant="ghost" isIconOnly aria-label="Remove preference" onPress={() => void update((e) => { e.preferences = e.preferences.filter((_, k) => k !== i); })}><Trash2 size={14} aria-hidden /></Button>
              </li>
            ))}
            {emp.preferences.length === 0 && <li className="text-muted">No preferences.</li>}
          </ul>
        </Section>
      </div>
    </div>
  );
}
