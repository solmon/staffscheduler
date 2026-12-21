import { useState, type ReactNode } from "react";
import { Plus, Trash2 } from "lucide-react";
import { Button, NumberField, PageHeader, Section, Switch, TextField } from "../design-system";
import type { DepartmentDoc } from "../engine/types";
import { useApp } from "../app/state";
import { parseSkills, skillsText } from "../app/text";

/** Job roles, job titles (default skills), skill catalog with levels, credentials. */
export function SkillsScreen() {
  const app = useApp();
  const doc = app.dept!;
  const d = doc.dataset;
  const save = (f: (n: DepartmentDoc) => void, action: string) => {
    const next = structuredClone(doc);
    f(next);
    return app.saveDept(next, action);
  };
  const [role, setRole] = useState({ code: "", name: "" });
  const [skill, setSkill] = useState({ code: "", name: "", max_level: 4 });
  const [cred, setCred] = useState({ code: "", name: "", expires: true });
  const [title, setTitle] = useState({ code: "", name: "", default_role: "", skills: "" });
  const titleSkills = parseSkills(title.skills);

  const Row = ({ children, onDelete, label }: { children: ReactNode; onDelete: () => void; label: string }) => (
    <li className="flex items-center gap-2 py-1.5 text-sm"><span className="flex-1">{children}</span><Button size="sm" variant="ghost" isIconOnly aria-label={`Delete ${label}`} onPress={onDelete}><Trash2 size={14} aria-hidden /></Button></li>
  );

  return (
    <div>
      <PageHeader title="Skills & roles" subtitle="Eligibility = role + skills at level + valid credentials." />
      <div className="grid gap-6 lg:grid-cols-2">
        <Section title="Job roles">
          <ul className="divide-y divide-separator">{d.roles.map((r) => <Row key={r.code} label={r.code} onDelete={() => void save((n) => { n.dataset.roles = n.dataset.roles.filter((x) => x.code !== r.code); }, "catalog.role.delete")}><b>{r.code}</b> · {r.name}</Row>)}</ul>
          <div className="mt-3 grid grid-cols-[1fr_1fr_auto] items-end gap-2">
            <TextField label="Code" value={role.code} onChange={(v) => setRole({ ...role, code: v.trim().toUpperCase() })} />
            <TextField label="Name" value={role.name} onChange={(v) => setRole({ ...role, name: v })} />
            <Button variant="secondary" isDisabled={!role.code || d.roles.some((r) => r.code === role.code)} onPress={async () => { await save((n) => { n.dataset.roles.push(role); }, "catalog.role"); setRole({ code: "", name: "" }); }}><Plus size={14} aria-hidden /> Add</Button>
          </div>
        </Section>
        <Section title="Skills">
          <ul className="divide-y divide-separator">{d.skills.map((s) => <Row key={s.code} label={s.code} onDelete={() => void save((n) => { n.dataset.skills = n.dataset.skills.filter((x) => x.code !== s.code); }, "catalog.skill.delete")}><b>{s.code}</b> · {s.name} <span className="text-muted">levels 1–{s.max_level}</span></Row>)}</ul>
          <div className="mt-3 grid grid-cols-[1fr_1fr_90px_auto] items-end gap-2">
            <TextField label="Code" value={skill.code} onChange={(v) => setSkill({ ...skill, code: v.trim().toUpperCase() })} />
            <TextField label="Name" value={skill.name} onChange={(v) => setSkill({ ...skill, name: v })} />
            <NumberField label="Levels" value={skill.max_level} min={1} max={10} onChange={(v) => setSkill({ ...skill, max_level: Math.max(1, Math.min(10, Math.round(v || 1))) })} />
            <Button variant="secondary" isDisabled={!skill.code || d.skills.some((s) => s.code === skill.code)} onPress={async () => { await save((n) => { n.dataset.skills.push(skill); }, "catalog.skill"); setSkill({ code: "", name: "", max_level: 4 }); }}><Plus size={14} aria-hidden /> Add</Button>
          </div>
        </Section>
        <Section title="Credentials">
          <ul className="divide-y divide-separator">{d.credentials.map((c) => <Row key={c.code} label={c.code} onDelete={() => void save((n) => { n.dataset.credentials = n.dataset.credentials.filter((x) => x.code !== c.code); }, "catalog.credential.delete")}><b>{c.code}</b> · {c.name} <span className="text-muted">{c.expires ? "expires" : "no expiry"}</span></Row>)}</ul>
          <div className="mt-3 grid grid-cols-[1fr_1fr_auto_auto] items-end gap-2">
            <TextField label="Code" value={cred.code} onChange={(v) => setCred({ ...cred, code: v.trim().toUpperCase() })} />
            <TextField label="Name" value={cred.name} onChange={(v) => setCred({ ...cred, name: v })} />
            <Switch label="Expires" checked={cred.expires} onChange={(v) => setCred({ ...cred, expires: v })} />
            <Button variant="secondary" isDisabled={!cred.code || d.credentials.some((c) => c.code === cred.code)} onPress={async () => { await save((n) => { n.dataset.credentials.push(cred); }, "catalog.credential"); setCred({ code: "", name: "", expires: true }); }}><Plus size={14} aria-hidden /> Add</Button>
          </div>
        </Section>
        <Section title="Job titles (default skills)">
          <ul className="divide-y divide-separator">{d.titles.map((t) => <Row key={t.code} label={t.code} onDelete={() => void save((n) => { n.dataset.titles = n.dataset.titles.filter((x) => x.code !== t.code); }, "catalog.title.delete")}><b>{t.code}</b> · {t.name} <span className="text-muted">{t.default_role} · {skillsText(t.default_skills) || "no default skills"}</span></Row>)}</ul>
          <div className="mt-3 grid grid-cols-2 items-end gap-2">
            <TextField label="Code" value={title.code} onChange={(v) => setTitle({ ...title, code: v.trim().toUpperCase() })} />
            <TextField label="Name" value={title.name} onChange={(v) => setTitle({ ...title, name: v })} />
            <TextField label="Default role" value={title.default_role} onChange={(v) => setTitle({ ...title, default_role: v.trim().toUpperCase() })} />
            <TextField label="Default skills" value={title.skills} onChange={(v) => setTitle({ ...title, skills: v })} hint="SKILL:level;…" error={titleSkills ? undefined : "Use SKILL:level pairs."} />
            <Button variant="secondary" isDisabled={!title.code || !titleSkills || d.titles.some((t) => t.code === title.code)} onPress={async () => { await save((n) => { n.dataset.titles.push({ code: title.code, name: title.name, default_role: title.default_role, default_skills: titleSkills! }); }, "catalog.title"); setTitle({ code: "", name: "", default_role: "", skills: "" }); }}><Plus size={14} aria-hidden /> Add</Button>
          </div>
        </Section>
      </div>
    </div>
  );
}
