import { useEffect, useMemo, useState } from "react";
import { Pencil, Plus, Trash2, UserSearch } from "lucide-react";
import { Button, Chip, Modal, NumberField, Notice, PageHeader, SearchField, Section, SelectField, Spinner, Switch, TextField } from "../design-system";
import type { Category, DepartmentDoc, Rule, RuleIssue, RuleType, Scope } from "../engine/types";
import { engine } from "../engine/client";
import { useApp } from "../app/state";

const CATEGORIES: Category[] = ["Coverage", "Eligibility", "Workload", "Rest", "Fairness", "Preferences", "Cost"];
const today = () => new Date().toISOString().slice(0, 10);

function scopeText(s: Scope): string {
  return s.level === "Organization" ? "Organization" : `${s.level}: ${s.ref}`;
}

/** Rule editor (spec 02, FR-RUL-001…006): grouped by category, validated by the engine. */
export function RulesScreen() {
  const app = useApp();
  const doc = app.dept!;
  const [catalog, setCatalog] = useState<RuleType[] | null>(null);
  const [params, setParams] = useState<Record<string, string>>({});
  const [issues, setIssues] = useState<RuleIssue[]>([]);
  const [query, setQuery] = useState("");
  const [edit, setEdit] = useState<{ index: number; rule: Rule; params: string } | null>(null);
  const [adding, setAdding] = useState(false);
  const [lookup, setLookup] = useState(false);

  useEffect(() => { void engine().ruleCatalog().then(setCatalog); }, []);
  useEffect(() => {
    let live = true;
    void Promise.all(doc.rules.map(async (r) => [r.id, await engine().ruleParamsText(r.kind)] as const)).then((p) => live && setParams(Object.fromEntries(p)));
    void engine().validateRules(doc, today()).then((v) => live && setIssues(v)).catch(() => live && setIssues([]));
    return () => { live = false; };
  }, [doc]);

  const byKind = useMemo(() => new Map((catalog ?? []).map((t) => [t.name, t])), [catalog]);
  const issueFor = (id: string) => issues.filter((i) => i.rule_ids.includes(id));

  const save = async (f: (n: DepartmentDoc) => void, action: string, detail: Record<string, unknown>) => {
    const next = structuredClone(doc);
    f(next);
    await app.saveDept(next, action, detail);
  };

  if (!catalog) return <Spinner label="Loading rule catalog" />;

  const q = query.trim().toLowerCase();
  const visible = doc.rules.map((r, i) => ({ r, i })).filter(({ r }) => !q || r.id.toLowerCase().includes(q) || r.kind.kind.toLowerCase().includes(q) || (params[r.id] ?? "").toLowerCase().includes(q));

  return (
    <div>
      <PageHeader
        title="Rules"
        subtitle="Hard rules must hold; soft rules are weighed. The most specific scope wins."
        actions={<>
          <Button variant="secondary" onPress={() => setLookup(true)}><UserSearch size={14} aria-hidden /> Rules for a person</Button>
          <Button onPress={() => setAdding(true)}><Plus size={14} aria-hidden /> Add rule</Button>
        </>}
      />
      {issues.length > 0 && (
        <div className="mb-4 space-y-2">
          {issues.map((i, k) => <Notice key={k} tone={i.blocking ? "danger" : "warning"} title={i.blocking ? "Blocks schedule runs" : "Check this"}>{i.message} <span className="text-muted">({i.rule_ids.join(", ")})</span></Notice>)}
        </div>
      )}
      <div className="mb-4 max-w-sm"><SearchField label="Filter rules" value={query} onChange={setQuery} /></div>
      <div className="space-y-6">
        {CATEGORIES.map((cat) => {
          const rows = visible.filter(({ r }) => byKind.get(r.kind.kind)?.category === cat);
          if (rows.length === 0) return null;
          return (
            <Section key={cat} title={`${cat} (${rows.length})`}>
              <ul className="divide-y divide-separator">
                {rows.map(({ r, i }) => {
                  const bad = issueFor(r.id);
                  return (
                    <li key={r.id} className={`flex flex-wrap items-center gap-3 py-2 text-sm ${r.enabled ? "" : "opacity-60"}`}>
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <b className="font-mono text-xs">{r.id}</b>
                          <span>{r.kind.kind}</span>
                          <Chip size="sm" color={r.severity === "Hard" ? "danger" : "default"} variant="soft">{r.severity === "Hard" ? "Hard" : `Soft · ${r.weight}`}</Chip>
                          {r.mandatory && <Chip size="sm" color="warning" variant="soft">Mandatory</Chip>}
                          {bad.length > 0 && <Chip size="sm" color={bad.some((b) => b.blocking) ? "danger" : "warning"} variant="soft">{bad.length} issue{bad.length > 1 ? "s" : ""}</Chip>}
                        </div>
                        <div className="text-muted">{scopeText(r.scope)}{params[r.id] ? ` · ${params[r.id]}` : ""}{r.effective_from || r.effective_to ? ` · ${r.effective_from ?? "…"} → ${r.effective_to ?? "…"}` : ""}</div>
                      </div>
                      <Switch label="Enabled" checked={r.enabled} onChange={(on) => void save((n) => { const t = n.rules[i]; if (t) t.enabled = on; }, on ? "rule.enable" : "rule.disable", { rule: r.id })} />
                      <Button size="sm" variant="ghost" isIconOnly aria-label={`Edit ${r.id}`} onPress={() => setEdit({ index: i, rule: r, params: params[r.id] ?? "" })}><Pencil size={14} aria-hidden /></Button>
                      <Button size="sm" variant="ghost" isIconOnly aria-label={`Delete ${r.id}`} onPress={() => void save((n) => { n.rules.splice(i, 1); }, "rule.delete", { rule: r.id })}><Trash2 size={14} aria-hidden /></Button>
                    </li>
                  );
                })}
              </ul>
            </Section>
          );
        })}
        {visible.length === 0 && <p className="text-sm text-muted">No rules match.</p>}
      </div>

      {adding && <AddRuleDialog catalog={catalog} onClose={() => setAdding(false)} onPick={(t) => { setAdding(false); setEdit({ index: -1, params: t.params, rule: { id: `${doc.dataset.department.code}-${t.name.replace(/[a-z]/g, "")}-${doc.rules.length + 1}`, kind: t.kind, scope: { level: "Department", ref: doc.dataset.department.code }, filter: { role: undefined, skill: undefined, tag: undefined, level: undefined }, severity: t.category === "Preferences" || t.category === "Fairness" ? "Soft" : "Hard", weight: 50, mandatory: false, enabled: true, effective_from: null, effective_to: null } }); }} />}
      {edit && <RuleDialog key={`${edit.index}:${edit.rule.id}`} value={edit} type={byKind.get(edit.rule.kind.kind)} ids={doc.rules.map((r) => r.id)} onClose={() => setEdit(null)} onSave={async (rule) => { await save((n) => { if (edit.index < 0) n.rules.push(rule); else n.rules[edit.index] = rule; }, edit.index < 0 ? "rule.add" : "rule.edit", { rule: rule.id }); setEdit(null); }} />}
      {lookup && <EffectiveDialog doc={doc} onClose={() => setLookup(false)} />}
    </div>
  );
}

function AddRuleDialog({ catalog, onClose, onPick }: { catalog: RuleType[]; onClose: () => void; onPick: (t: RuleType) => void }) {
  return (
    <Modal open onClose={onClose} size="lg" title="Add a rule" footer={<Button variant="ghost" onPress={onClose}>Cancel</Button>}>
      <div className="space-y-4">
        {CATEGORIES.map((cat) => (
          <div key={cat}>
            <h3 className="mb-1 text-sm font-semibold">{cat}</h3>
            <div className="flex flex-wrap gap-2">
              {catalog.filter((t) => t.category === cat).map((t) => (
                <Button key={t.type_id} size="sm" variant="secondary" onPress={() => onPick(t)}>{t.name} <span className="text-muted">{t.type_id}</span></Button>
              ))}
            </div>
          </div>
        ))}
      </div>
    </Modal>
  );
}

function RuleDialog({ value, type, ids, onClose, onSave }: { value: { index: number; rule: Rule; params: string }; type: RuleType | undefined; ids: string[]; onClose: () => void; onSave: (r: Rule) => void }) {
  const [r, setR] = useState<Rule>(value.rule);
  const [params, setParams] = useState(value.params);
  const [error, setError] = useState<string | null>(null);
  const isNew = value.index < 0;
  const dup = isNew && ids.includes(r.id.trim());
  const ref = r.scope.level === "Organization" ? "" : r.scope.ref;
  const canMandate = r.scope.level === "Organization" || r.scope.level === "Facility";

  const submit = async () => {
    setError(null);
    try {
      const kind = await engine().parseRuleKind(type?.type_id ?? "", params);
      onSave({ ...r, id: r.id.trim(), kind, mandatory: canMandate && r.mandatory });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <Modal open onClose={onClose} size="lg" title={isNew ? `New ${type?.name ?? "rule"}` : `Edit ${r.id}`} footer={<><Button variant="ghost" onPress={onClose}>Cancel</Button><Button isDisabled={!r.id.trim() || dup || (r.scope.level !== "Organization" && !ref)} onPress={() => void submit()}>Save</Button></>}>
      <div className="grid gap-4 sm:grid-cols-2">
        <TextField label="Rule id" value={r.id} onChange={(v) => setR({ ...r, id: v })} disabled={!isNew} error={dup ? "Id already used." : undefined} />
        <TextField label="Type" value={`${type?.name ?? r.kind.kind} (${type?.type_id ?? "?"})`} onChange={() => undefined} disabled />
        <div className="sm:col-span-2"><TextField label="Parameters" value={params} onChange={setParams} hint={type?.params ? `key=value;… e.g. ${type.params}` : "This rule type has no parameters."} disabled={!type?.params} error={error ?? undefined} /></div>
        <SelectField label="Applies to" value={r.scope.level} onChange={(level) => setR({ ...r, scope: level === "Organization" ? { level } : { level, ref } })} options={(["Organization", "Facility", "Department", "EmployeeType", "Employee"] as const).map((l) => ({ value: l, label: l === "EmployeeType" ? "Employee type" : l }))} />
        {r.scope.level !== "Organization" ? <TextField label={r.scope.level === "Employee" ? "Employee number" : "Code"} value={ref} onChange={(v) => setR({ ...r, scope: { level: r.scope.level, ref: v.trim() } as Scope })} /> : <div />}
        <TextField label="Only role (optional)" value={r.filter.role ?? ""} onChange={(v) => setR({ ...r, filter: { ...r.filter, role: v.trim() || undefined } })} />
        <TextField label="Only shift tag (optional)" value={r.filter.tag ?? ""} onChange={(v) => setR({ ...r, filter: { ...r.filter, tag: v.trim() || undefined } })} />
        <SelectField label="Strictness" value={r.severity} onChange={(severity) => setR({ ...r, severity })} options={[{ value: "Hard", label: "Hard — must hold" }, { value: "Soft", label: "Soft — weighed" }]} />
        <NumberField label="Weight (soft)" value={r.weight} min={1} max={100} disabled={r.severity === "Hard"} onChange={(v) => setR({ ...r, weight: Math.max(1, Math.min(100, Math.round(v || 1))) })} />
        <TextField label="Effective from" type="date" value={r.effective_from ?? ""} onChange={(v) => setR({ ...r, effective_from: v || null })} />
        <TextField label="Effective to" type="date" value={r.effective_to ?? ""} onChange={(v) => setR({ ...r, effective_to: v || null })} />
        <Switch label="Enabled" checked={r.enabled} onChange={(enabled) => setR({ ...r, enabled })} />
        <Switch label="Mandatory (lower scopes may only tighten)" checked={canMandate && r.mandatory} disabled={!canMandate} onChange={(mandatory) => setR({ ...r, mandatory })} />
      </div>
    </Modal>
  );
}

/** FR-RUL-003: which rules apply to one person after inheritance and overrides. */
function EffectiveDialog({ doc, onClose }: { doc: DepartmentDoc; onClose: () => void }) {
  const emps = doc.dataset.employees.filter((e) => e.active);
  const [emp, setEmp] = useState(String(emps[0]?.id ?? ""));
  const [on, setOn] = useState(today());
  const [ids, setIds] = useState<string[] | null>(null);
  useEffect(() => {
    if (!emp) return;
    let live = true;
    setIds(null);
    void engine().effectiveRules(doc, Number(emp), on).then((v) => live && setIds(v)).catch(() => live && setIds([]));
    return () => { live = false; };
  }, [doc, emp, on]);
  const rules = (ids ?? []).map((id) => doc.rules.find((r) => r.id === id)).filter((r): r is Rule => !!r);
  return (
    <Modal open onClose={onClose} size="lg" title="Rules in force for a person" footer={<Button variant="ghost" onPress={onClose}>Close</Button>}>
      <div className="mb-4 grid gap-4 sm:grid-cols-2">
        <SelectField label="Employee" value={emp} onChange={setEmp} options={emps.map((e) => ({ value: String(e.id), label: `${e.number} · ${e.name}` }))} />
        <TextField label="On date" type="date" value={on} onChange={(v) => v && setOn(v)} />
      </div>
      {ids === null ? <Spinner label="Resolving rules" /> : rules.length === 0 ? <p className="text-sm text-muted">No rules apply.</p> : (
        <ul className="divide-y divide-separator text-sm">
          {rules.map((r) => <li key={r.id} className="flex items-center gap-2 py-1.5"><b className="font-mono text-xs">{r.id}</b><span className="flex-1">{r.kind.kind}</span><span className="text-muted">{scopeText(r.scope)}</span><Chip size="sm" color={r.severity === "Hard" ? "danger" : "default"} variant="soft">{r.severity}</Chip></li>)}
        </ul>
      )}
    </Modal>
  );
}
