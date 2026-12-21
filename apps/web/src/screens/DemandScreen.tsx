import { useState } from "react";
import { CalendarClock, Pencil, Plus, Trash2 } from "lucide-react";
import { Button, DataTable, EmptyState, Modal, NumberField, PageHeader, Section, SelectField, Switch, TextField } from "../design-system";
import type { DepartmentDoc, Job, ShiftTemplate } from "../engine/types";
import { useApp } from "../app/state";
import { DAYS, anyText, list, parseAny, parseSkills, skillsText } from "../app/text";

/** Shift templates, jobs and a weekly demand preview. */
export function DemandScreen() {
  const app = useApp();
  const doc = app.dept!;
  const d = doc.dataset;
  const [tpl, setTpl] = useState<{ index: number; t: ShiftTemplate } | null>(null);
  const [job, setJob] = useState<{ index: number; j: Job } | null>(null);

  const save = async (f: (n: DepartmentDoc) => void, action: string) => {
    const next = structuredClone(doc);
    f(next);
    await app.saveDept(next, action);
  };

  const slots = (t: ShiftTemplate, day: (typeof DAYS)[number]) =>
    t.days.includes(day) ? d.jobs.filter((j) => j.templates.includes(t.code) && (j.days.length === 0 || j.days.includes(day))).reduce((n, j) => n + j.min_slots, 0) : 0;

  return (
    <div>
      <PageHeader title="Shifts & jobs" subtitle="What needs staffing, when, and by whom." />
      <div className="grid gap-6">
        <Section title="Shift templates" actions={<Button size="sm" onPress={() => setTpl({ index: -1, t: { code: "", name: "", start: "07:00:00", duration_minutes: 480, paid_minutes: 450, days: [...DAYS], tags: ["Day"] } })}><Plus size={14} aria-hidden /> Add</Button>}>
          {d.templates.length === 0 ? <EmptyState icon={<CalendarClock size={26} />} title="No shift templates" body="Add your shift patterns, for example Day 07:00 for 12 h." /> : (
            <DataTable caption="Shift templates" rowKey={(t) => t.code} rows={d.templates} columns={[
              { key: "c", header: "Code", render: (t) => <b>{t.code}</b> },
              { key: "n", header: "Name", render: (t) => t.name },
              { key: "s", header: "Start", render: (t) => t.start.slice(0, 5) },
              { key: "l", header: "Length / paid", render: (t) => `${t.duration_minutes / 60} h / ${t.paid_minutes / 60} h` },
              { key: "d", header: "Days", render: (t) => t.days.join(" ") },
              { key: "t", header: "Tags", render: (t) => t.tags.join(", ") },
              { key: "a", header: "", className: "text-right", render: (t) => <Button size="sm" variant="ghost" isIconOnly aria-label={`Edit ${t.code}`} onPress={() => setTpl({ index: d.templates.indexOf(t), t: structuredClone(t) })}><Pencil size={14} aria-hidden /></Button> },
            ]} />
          )}
        </Section>
        <Section title="Jobs" actions={<Button size="sm" isDisabled={!d.templates.length} onPress={() => setJob({ index: -1, j: { code: "", name: "", templates: d.templates[0] ? [d.templates[0].code] : [], days: [], allowed_roles: d.roles[0] ? [d.roles[0].code] : [], skills_all: [], skills_any: [], skills_preferred: [], credentials: [], effort_pct: 100, min_slots: 1, target_slots: 1, priority: "Standard", combinable: false } })}><Plus size={14} aria-hidden /> Add</Button>}>
          <DataTable caption="Jobs" rowKey={(j) => j.code} rows={d.jobs} columns={[
            { key: "c", header: "Code", render: (j) => <b>{j.code}</b> },
            { key: "n", header: "Name", render: (j) => j.name },
            { key: "t", header: "Shifts", render: (j) => j.templates.join(", ") },
            { key: "r", header: "Roles", render: (j) => j.allowed_roles.join(", ") },
            { key: "s", header: "Skills", render: (j) => [skillsText(j.skills_all), anyText(j.skills_any)].filter(Boolean).join(" + ") || "—" },
            { key: "e", header: "Effort", className: "text-right", render: (j) => `${j.effort_pct}%` },
            { key: "m", header: "Min / target", className: "text-right", render: (j) => `${j.min_slots} / ${j.target_slots}` },
            { key: "p", header: "Priority", render: (j) => j.priority },
            { key: "a", header: "", className: "text-right", render: (j) => <Button size="sm" variant="ghost" isIconOnly aria-label={`Edit ${j.code}`} onPress={() => setJob({ index: d.jobs.indexOf(j), j: structuredClone(j) })}><Pencil size={14} aria-hidden /></Button> },
          ]} />
        </Section>
        {d.templates.length > 0 && (
          <Section title="Weekly demand preview (minimum slots)">
            <DataTable caption="Minimum slots per shift and weekday" rowKey={(t) => t.code} rows={d.templates} columns={[
              { key: "t", header: "Shift", render: (t) => t.code },
              ...DAYS.map((day) => ({ key: day, header: day, className: "text-right tabular-nums", render: (t: ShiftTemplate) => slots(t, day) || "–" })),
            ]} />
          </Section>
        )}
      </div>

      {tpl && <TemplateDialog key={`t${tpl.index}`} value={tpl} onClose={() => setTpl(null)} onSave={async (i, t) => { await save((n) => { if (i < 0) n.dataset.templates.push(t); else n.dataset.templates[i] = t; }, "demand.template"); setTpl(null); }} onDelete={async (i) => { await save((n) => { n.dataset.templates.splice(i, 1); }, "demand.template.delete"); setTpl(null); }} codes={d.templates.map((t) => t.code)} />}
      {job && <JobDialog key={`j${job.index}`} value={job} onClose={() => setJob(null)} onSave={async (i, j) => { await save((n) => { if (i < 0) n.dataset.jobs.push(j); else n.dataset.jobs[i] = j; }, "demand.job"); setJob(null); }} onDelete={async (i) => { await save((n) => { n.dataset.jobs.splice(i, 1); }, "demand.job.delete"); setJob(null); }} />}
    </div>
  );
}

function TemplateDialog({ value, onClose, onSave, onDelete, codes }: { value: { index: number; t: ShiftTemplate }; onClose: () => void; onSave: (i: number, t: ShiftTemplate) => void; onDelete: (i: number) => void; codes: string[] }) {
  const [cur, setT] = useState<ShiftTemplate>(value.t);
  const dup = value.index === -1 && codes.includes(cur.code);
  const ok = cur.code.trim() !== "" && !dup && cur.paid_minutes <= cur.duration_minutes && cur.days.length > 0;
  return (
    <Modal open onClose={onClose} title={value.index === -1 ? "New shift template" : `Edit ${value.t.code}`} footer={<>{value.index >= 0 && <Button variant="danger-soft" onPress={() => onDelete(value.index)}><Trash2 size={14} aria-hidden /> Delete</Button>}<Button variant="ghost" onPress={onClose}>Cancel</Button><Button isDisabled={!ok} onPress={() => onSave(value.index, cur)}>Save</Button></>}>
      <div className="grid gap-4 sm:grid-cols-2">
          <TextField label="Code" value={cur.code} onChange={(v) => setT({ ...cur, code: v.trim() })} error={dup ? "Code already used." : undefined} disabled={value.index >= 0} />
          <TextField label="Name" value={cur.name} onChange={(v) => setT({ ...cur, name: v })} />
          <TextField label="Start time" type="time" value={cur.start.slice(0, 5)} onChange={(v) => setT({ ...cur, start: `${v}:00` })} />
          <NumberField label="Length (hours)" value={cur.duration_minutes / 60} step={0.25} min={0.25} max={24} onChange={(v) => setT({ ...cur, duration_minutes: Math.round(v * 60) })} />
          <NumberField label="Paid hours" value={cur.paid_minutes / 60} step={0.25} min={0} max={24} onChange={(v) => setT({ ...cur, paid_minutes: Math.round(v * 60) })} hint="Length minus unpaid breaks." />
          <TextField label="Tags" value={cur.tags.join(";")} onChange={(v) => setT({ ...cur, tags: list(v) })} hint="e.g. Day, Night, Evening" />
          <fieldset className="sm:col-span-2"><legend className="mb-1 text-sm font-medium">Runs on</legend><div className="flex flex-wrap gap-3">{DAYS.map((day) => <Switch key={day} label={day} checked={cur.days.includes(day)} onChange={(on) => setT({ ...cur, days: on ? [...cur.days, day] : cur.days.filter((x) => x !== day) })} />)}</div></fieldset>
        </div>
    </Modal>
  );
}

function JobDialog({ value, onClose, onSave, onDelete }: { value: { index: number; j: Job }; onClose: () => void; onSave: (i: number, j: Job) => void; onDelete: (i: number) => void }) {
  const app = useApp();
  const d = app.dept!.dataset;
  const [j, setJ] = useState<Job>(value.j);
  const [all, setAll] = useState(skillsText(value.j.skills_all));
  const [any, setAny] = useState(anyText(value.j.skills_any));
  const [pref, setPref] = useState(skillsText(value.j.skills_preferred));
  const pa = parseSkills(all), py = parseAny(any), pp = parseSkills(pref);
  const ok = j.code.trim() !== "" && j.templates.length > 0 && j.allowed_roles.length > 0 && pa && py && pp && j.target_slots >= j.min_slots;
  return (
    <Modal open onClose={onClose} size="lg" title={value.index === -1 ? "New job" : `Edit ${value.j.code}`} footer={<>{value.index >= 0 && <Button variant="danger-soft" onPress={() => onDelete(value.index)}><Trash2 size={14} aria-hidden /> Delete</Button>}<Button variant="ghost" onPress={onClose}>Cancel</Button><Button isDisabled={!ok} onPress={() => onSave(value.index, { ...j, skills_all: pa!, skills_any: py!, skills_preferred: pp! })}>Save</Button></>}>
      <div className="grid gap-4 sm:grid-cols-2">
          <TextField label="Code" value={j.code} onChange={(v) => setJ({ ...j, code: v.trim() })} disabled={value.index >= 0} />
          <TextField label="Name" value={j.name} onChange={(v) => setJ({ ...j, name: v })} />
          <fieldset><legend className="mb-1 text-sm font-medium">Shift templates</legend><div className="flex flex-wrap gap-3">{d.templates.map((t) => <Switch key={t.code} label={t.code} checked={j.templates.includes(t.code)} onChange={(on) => setJ({ ...j, templates: on ? [...j.templates, t.code] : j.templates.filter((x) => x !== t.code) })} />)}</div></fieldset>
          <fieldset><legend className="mb-1 text-sm font-medium">Allowed roles</legend><div className="flex flex-wrap gap-3">{d.roles.map((r) => <Switch key={r.code} label={r.code} checked={j.allowed_roles.includes(r.code)} onChange={(on) => setJ({ ...j, allowed_roles: on ? [...j.allowed_roles, r.code] : j.allowed_roles.filter((x) => x !== r.code) })} />)}</div></fieldset>
          <TextField label="Required skills (all)" value={all} onChange={setAll} hint="SKILL:level;… e.g. TELE:2" error={pa ? undefined : "Use SKILL:level pairs."} />
          <TextField label="Required skills (any of)" value={any} onChange={setAny} hint="Alternatives with |, groups with ; e.g. TELE:2|ICU:2" error={py ? undefined : "Use SKILL:level, | and ;"} />
          <TextField label="Preferred skills" value={pref} onChange={setPref} error={pp ? undefined : "Use SKILL:level pairs."} />
          <TextField label="Credentials" value={j.credentials.join(";")} onChange={(v) => setJ({ ...j, credentials: list(v) })} hint="Codes that must be valid on the day" />
          <SelectField label="Effort per slot" value={String(j.effort_pct)} onChange={(v) => setJ({ ...j, effort_pct: Number(v) })} options={[25, 50, 75, 100].map((e) => ({ value: String(e), label: `${e}% of a shift` }))} />
          <SelectField label="Priority" value={j.priority} onChange={(v) => setJ({ ...j, priority: v })} options={["Critical", "Standard", "Optional"].map((p) => ({ value: p as Job["priority"], label: p }))} />
          <NumberField label="Minimum slots" value={j.min_slots} min={0} onChange={(v) => setJ({ ...j, min_slots: Math.max(0, Math.round(v || 0)) })} />
          <NumberField label="Target slots" value={j.target_slots} min={j.min_slots} onChange={(v) => setJ({ ...j, target_slots: Math.max(0, Math.round(v || 0)) })} error={j.target_slots < j.min_slots ? "Target must be at least the minimum." : undefined} />
          <Switch label="Can share a person's shift with other jobs" checked={j.combinable} onChange={(v) => setJ({ ...j, combinable: v })} />
        </div>
    </Modal>
  );
}
