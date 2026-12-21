import { useEffect, useState } from "react";
import { AlertTriangle, CalendarRange, IdCard, Scale, Sparkles, Users, Wand2 } from "lucide-react";
import { Button, Notice, PageHeader, ScoreBadge, Section, StatCard } from "../design-system";
import { engine } from "../engine/client";
import type { RuleIssue } from "../engine/types";
import { useApp } from "../app/state";
import { addDays, fmtDate } from "../app/format";
import type { ScheduleSummary } from "../storage";

/** Home: periods, data warnings (expiring credentials, contradictions), backup reminder. */
export function DashboardScreen() {
  const app = useApp();
  const dept = app.dept!;
  const d = dept.dataset;
  const [issues, setIssues] = useState<RuleIssue[]>([]);
  const [schedules, setSchedules] = useState<ScheduleSummary[]>([]);

  useEffect(() => {
    engine().validateRules(dept, app.period.start).then(setIssues).catch(() => setIssues([]));
    app.store.listSchedules(d.department.code).then(setSchedules).catch(() => setSchedules([]));
  }, [dept, app.period.start, app.store, d.department.code]);

  const active = d.employees.filter((e) => e.active);
  const soon = addDays(app.period.end, 30);
  const expiring = active.flatMap((e) => e.credentials.filter((c) => c.valid_to && c.valid_to <= soon).map((c) => ({ e, c })));
  const blocking = issues.filter((i) => i.blocking);

  return (
    <div>
      <PageHeader
        title={d.department.name}
        subtitle={<>Planning {fmtDate(app.period.start)} – {fmtDate(app.period.end)} · {d.department.time_zone}</>}
        actions={<Button onPress={() => app.go("schedule")}><Wand2 size={16} aria-hidden /> Build schedule</Button>}
      />
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard label="Active employees" value={active.length} hint={`${d.roles.length} roles · ${d.skills.length} skills`} icon={<Users size={20} />} />
        <StatCard label="Jobs" value={d.jobs.length} hint={`${d.templates.length} shift templates`} icon={<CalendarRange size={20} />} />
        <StatCard label="Rules" value={dept.rules.filter((r) => r.enabled).length} hint={blocking.length ? `${blocking.length} blocking issue(s)` : "No contradictions"} tone={blocking.length ? "danger" : "success"} icon={<Scale size={20} />} />
        <StatCard label="Current draft" value={app.draft ? <ScoreBadge score={app.draft.composite} size="lg" /> : "—"} hint={app.draft ? `${app.draft.name} · ${app.draft.status}` : "Generate candidates to start"} icon={<Sparkles size={20} />} />
      </div>
      <div className="mt-6 grid gap-6 lg:grid-cols-2">
        <Section title="Schedules">
          {schedules.length === 0 ? (
            <p className="text-sm text-muted">No schedules yet. Open <b>Schedule</b> and choose <b>Generate</b>.</p>
          ) : (
            <ul className="divide-y divide-separator">
              {schedules.slice(0, 8).map((s) => (
                <li key={s.id} className="flex items-center gap-3 py-2 text-sm">
                  <button type="button" className="min-w-0 flex-1 truncate text-left outline-focus hover:underline" onClick={async () => { await app.openSchedule(s.id); app.go("schedule"); }}>
                    {s.name} · {fmtDate(s.period_start)} – {fmtDate(s.period_end)}
                  </button>
                  <span className="text-xs text-muted">{s.status}{s.version ? ` v${s.version}` : ""}</span>
                  <ScoreBadge score={s.composite} />
                </li>
              ))}
            </ul>
          )}
        </Section>
        <Section title="Needs attention">
          <div className="flex flex-col gap-2">
            {blocking.map((i, k) => <Notice key={k} tone="danger" title="Rule conflict">{i.message}</Notice>)}
            {issues.filter((i) => !i.blocking).map((i, k) => <Notice key={`w${k}`} tone="warning">{i.message}</Notice>)}
            {expiring.length > 0 && (
              <Notice tone="warning" title={`${expiring.length} credential(s) expire before ${fmtDate(soon)}`}>
                <ul className="mt-1 list-disc pl-4">
                  {expiring.slice(0, 5).map(({ e, c }) => <li key={`${e.id}-${c.code}`}><IdCard size={12} aria-hidden className="inline" /> {e.name}: {c.code} ({c.valid_to})</li>)}
                </ul>
              </Notice>
            )}
            <Notice tone="info" title="Back up your workspace">Your data lives only on this device. Download or save a copy regularly from Settings.</Notice>
            {blocking.length === 0 && expiring.length === 0 && issues.length === 0 && <p className="flex items-center gap-2 text-sm text-muted"><AlertTriangle size={14} aria-hidden /> Nothing else needs attention.</p>}
          </div>
        </Section>
      </div>
    </div>
  );
}
