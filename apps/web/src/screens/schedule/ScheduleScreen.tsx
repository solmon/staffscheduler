import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { CalendarRange, Download, Lock, LockOpen, PhoneOff, Redo2, Send, Trash2, Undo2, Wand2 } from "lucide-react";
import { Button, EmptyState, Modal, Notice, PageHeader, ShiftChip, Skeleton, TextField, useToast } from "../../design-system";
import { engine } from "../../engine/client";
import type { Assignment, Plan, Schedule, Scorecard, ShiftInstance } from "../../engine/types";
import { useApp } from "../../app/state";
import { addDays, days, fmtDate, shiftTag } from "../../app/format";
import { saveBytes } from "../../platform";
import { AssignDialog } from "./AssignDialog";
import { CalloutDialog } from "./CalloutDialog";
import { RunDialog } from "./RunDialog";
import { ScorePanel } from "./ScorePanel";

const ROW_H = 44;

/** Workflow 5: grid editor with open gaps, live scorecard, locks, undo, call-out and publish. */
export function ScheduleScreen() {
  const app = useApp();
  const toast = useToast();
  const doc = app.dept!;
  const d = doc.dataset;
  const [plan, setPlan] = useState<Plan | null>(null);
  const [planError, setPlanError] = useState<string | null>(null);
  const [card, setCard] = useState<Scorecard | null>(null);
  const [scoring, setScoring] = useState(false);
  const [runOpen, setRunOpen] = useState(false);
  const [cell, setCell] = useState<Assignment | null>(null);
  const [gapDay, setGapDay] = useState<string | null>(null);
  const [fill, setFill] = useState<{ shift: ShiftInstance; job: number } | null>(null);
  const [callout, setCallout] = useState<{ employee: number; date: string | null } | null>(null);
  const [undo, setUndo] = useState<Schedule[]>([]);
  const [redo, setRedo] = useState<Schedule[]>([]);
  const draft = app.draft && app.draft.period.start === app.period.start && app.draft.period.end === app.period.end ? app.draft : null;
  const schedule = draft?.schedule ?? null;
  const readOnly = draft?.status !== "Draft";

  useEffect(() => {
    setPlan(null);
    setPlanError(null);
    engine().plan(app.snapshot(null)).then(setPlan).catch((e) => setPlanError(String(e?.message ?? e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, app.period]);

  // Live re-scoring (debounced) whenever the schedule changes.
  useEffect(() => {
    if (!schedule) return setCard(null);
    setScoring(true);
    const t = setTimeout(() => {
      engine().score(app.snapshot(schedule), schedule).then((c) => { setCard(c); setScoring(false); }).catch(() => setScoring(false));
    }, 120);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [schedule, doc]);

  const commit = useCallback(async (next: Schedule) => {
    if (!draft || readOnly) return;
    setUndo((u) => [...u.slice(-49), draft.schedule]);
    setRedo([]);
    await app.saveDraft({ ...draft, schedule: next, composite: undefined });
  }, [draft, readOnly, app]);

  // Keep the stored composite in sync with the latest score.
  useEffect(() => {
    if (draft && card && (draft.composite ?? null) !== (card.composite ?? null) && draft.status === "Draft") void app.saveDraft({ ...draft, composite: card.composite ?? undefined });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [card]);

  const dayList = useMemo(() => days(app.period), [app.period]);
  const shiftsById = plan?.shifts ?? [];
  const byEmpDay = useMemo(() => {
    const m = new Map<string, Assignment[]>();
    for (const a of schedule?.assignments ?? []) {
      const s = shiftsById[a.shift];
      if (!s) continue;
      const k = `${a.employee}|${s.date}`;
      m.set(k, [...(m.get(k) ?? []), a]);
    }
    return m;
  }, [schedule, shiftsById]);
  const gapsByDay = useMemo(() => {
    const m = new Map<string, number>();
    for (const u of card?.check.unfilled ?? []) {
      const s = shiftsById[u.shift];
      if (s) m.set(s.date, (m.get(s.date) ?? 0) + u.missing);
    }
    return m;
  }, [card, shiftsById]);
  const hours = useMemo(() => new Map(card?.employees.map((e) => [e.employee, e]) ?? []), [card]);

  const rows = useMemo(() => {
    const emps = d.employees.filter((e) => e.active || (schedule?.assignments.some((a) => a.employee === e.id) ?? false));
    return [...emps].sort((a, b) => a.primary_role.localeCompare(b.primary_role) || a.name.localeCompare(b.name));
  }, [d.employees, schedule]);

  const parent = useRef<HTMLDivElement>(null);
  const virt = useVirtualizer({ count: rows.length, getScrollElement: () => parent.current, estimateSize: () => ROW_H, overscan: 10 });

  const startDraft = async () => {
    await app.newDraft({ assignments: [] }, "Manual draft", undefined);
  };

  const publish = async () => {
    if (!draft) return;
    if (card && card.composite == null && !confirm("This schedule breaks hard rules. Publish anyway?")) return;
    const rec = await app.store.publish(draft.id);
    await app.saveDraft(rec);
    await app.audit("schedule.publish", { id: rec.id, version: rec.version });
    toast(`Published version ${rec.version}. Export the roster for staff from Import & export.`, "success");
  };

  const exportRoster = async () => {
    if (!draft) return;
    const bytes = await engine().rosterXlsx(doc, draft.period, draft.schedule, { version: draft.version, status: draft.status, generated_at: new Date().toISOString() });
    const name = `roster-${d.department.code}-${draft.period.start}${draft.version ? `-v${draft.version}` : ""}.xlsx`;
    if (await saveBytes(name, bytes)) await app.audit("export.roster", { file: name, schedule: draft.id });
  };

  const setHorizon = (weeks: number) => app.setPeriod({ start: app.period.start, end: addDays(app.period.start, weeks * 7 - 1) });

  if (planError) return <Notice tone="danger" title="Can't plan this period">{planError}</Notice>;

  const gridCols = `220px repeat(${dayList.length}, minmax(96px, 1fr)) 72px`;

  return (
    <div>
      <PageHeader
        title="Schedule"
        subtitle={draft ? <>{draft.name} · <b>{draft.status}</b>{draft.version ? ` v${draft.version}` : ""} · all times in {d.department.time_zone}</> : "No schedule for this period yet"}
        actions={<>
          <Button variant="ghost" isIconOnly aria-label="Undo" isDisabled={!undo.length || readOnly} onPress={async () => { const prev = undo.at(-1)!; setUndo(undo.slice(0, -1)); setRedo([...redo, draft!.schedule]); await app.saveDraft({ ...draft!, schedule: prev }); }}><Undo2 size={16} aria-hidden /></Button>
          <Button variant="ghost" isIconOnly aria-label="Redo" isDisabled={!redo.length || readOnly} onPress={async () => { const nxt = redo.at(-1)!; setRedo(redo.slice(0, -1)); setUndo([...undo, draft!.schedule]); await app.saveDraft({ ...draft!, schedule: nxt }); }}><Redo2 size={16} aria-hidden /></Button>
          <Button variant="secondary" onPress={() => setCallout({ employee: rows[0]?.id ?? 0, date: null })} isDisabled={!draft}><PhoneOff size={16} aria-hidden /> Call-out</Button>
          <Button variant="secondary" onPress={() => void exportRoster()} isDisabled={!draft}><Download size={16} aria-hidden /> Roster</Button>
          <Button variant="secondary" onPress={() => void publish()} isDisabled={!draft || draft.status !== "Draft"}><Send size={16} aria-hidden /> Publish</Button>
          <Button onPress={() => setRunOpen(true)}><Wand2 size={16} aria-hidden /> Generate</Button>
        </>}
      />
      <div className="mb-4 flex flex-wrap items-end gap-3">
        <div className="w-44"><TextField label="Start" type="date" value={app.period.start} onChange={(v) => v && app.setPeriod({ start: v, end: app.period.end < v ? addDays(v, 27) : app.period.end })} /></div>
        <div className="w-44"><TextField label="End" type="date" value={app.period.end} onChange={(v) => v && v >= app.period.start && app.setPeriod({ ...app.period, end: v })} /></div>
        {[2, 4, 8].map((w) => <Button key={w} size="sm" variant="ghost" onPress={() => setHorizon(w)}>{w} weeks</Button>)}
        {readOnly && draft && <span className="ml-auto text-sm text-muted">Published schedules are read-only. Use Call-out to repair.</span>}
      </div>

      {!plan ? <Skeleton className="h-96 rounded-3xl" /> : !draft ? (
        <EmptyState icon={<CalendarRange size={26} />} title="Build this period's schedule" body="Generate several scored candidates and pick the best, or start an empty draft and fill it by hand." action={<div className="flex gap-2"><Button onPress={() => setRunOpen(true)}><Wand2 size={16} aria-hidden /> Generate candidates</Button><Button variant="secondary" onPress={() => void startDraft()}>Empty draft</Button></div>} />
      ) : (
        <div className="grid gap-4 xl:grid-cols-[1fr_320px]">
          <div className="min-w-0 overflow-hidden rounded-3xl border border-border bg-surface">
            <div ref={parent} className="max-h-[70dvh] overflow-auto" role="grid" aria-label="Roster" aria-rowcount={rows.length + 2} aria-colcount={dayList.length + 2}>
              <div style={{ minWidth: 220 + dayList.length * 96 + 72 }}>
                <div role="row" className="sticky top-0 z-10 grid border-b border-border bg-surface-secondary text-xs" style={{ gridTemplateColumns: gridCols }}>
                  <div role="columnheader" className="sticky left-0 bg-surface-secondary px-3 py-2 font-medium">Employee</div>
                  {dayList.map((day) => {
                    const wk = d.department.weekend_days.includes(new Date(`${day}T00:00:00Z`).toLocaleDateString("en-US", { weekday: "short", timeZone: "UTC" }) as never);
                    return <div key={day} role="columnheader" className={`px-2 py-2 text-center font-medium ${wk ? "bg-shift-weekend/10" : ""} ${d.holidays.includes(day) ? "underline decoration-dotted" : ""}`}>{fmtDate(day)}</div>;
                  })}
                  <div role="columnheader" className="px-2 py-2 text-right font-medium">Hours</div>
                </div>
                <div role="row" className="sticky top-[33px] z-10 grid border-b border-border bg-surface text-xs" style={{ gridTemplateColumns: gridCols }}>
                  <div role="rowheader" className="sticky left-0 bg-surface px-3 py-1.5 font-medium text-gap">Open gaps</div>
                  {dayList.map((day) => {
                    const n = gapsByDay.get(day) ?? 0;
                    return (
                      <div key={day} role="gridcell" className="px-1 py-1">
                        {n > 0 ? <button type="button" className="w-full rounded-md bg-gap/15 px-1 py-0.5 font-semibold text-gap outline-focus" onClick={() => setGapDay(day)} aria-label={`${n} open slot(s) on ${day}`}>{n} open</button> : <span className="block text-center text-muted">—</span>}
                      </div>
                    );
                  })}
                  <div />
                </div>
                <div style={{ height: virt.getTotalSize(), position: "relative" }}>
                  {virt.getVirtualItems().map((vr) => {
                    const e = rows[vr.index]!;
                    const st = hours.get(e.id);
                    return (
                      <div key={e.id} role="row" className="absolute left-0 grid w-full border-b border-separator text-xs" style={{ top: vr.start, height: ROW_H, gridTemplateColumns: gridCols }}>
                        <div role="rowheader" className="sticky left-0 flex min-w-0 items-center gap-2 bg-surface px-3">
                          <button type="button" className="min-w-0 truncate text-left text-sm font-medium outline-focus hover:underline" title={`${e.name} · ${e.number} · ${e.primary_role} · ${e.employee_type} · FTE ${e.fte}`} onClick={() => setCallout({ employee: e.id, date: null })}>
                            {e.name}
                          </button>
                          <span className="shrink-0 text-[10px] text-muted">{e.primary_role}</span>
                          {e.home_department !== d.department.code && <span className="shrink-0 rounded bg-accent-soft px-1 text-[10px] text-accent-soft-foreground">Borrowed</span>}
                        </div>
                        {dayList.map((day) => {
                          const list = byEmpDay.get(`${e.id}|${day}`) ?? [];
                          const leave = e.leave.find((l) => l.approved && l.start <= day && day <= l.end);
                          return (
                            <div key={day} role="gridcell" className="flex min-w-0 flex-col justify-center gap-0.5 px-1">
                              {list.map((a) => {
                                const s = shiftsById[a.shift]!;
                                return <ShiftChip key={`${a.shift}-${a.job}`} template={s.template} job={d.jobs[a.job]?.code ?? "?"} effort={a.effort_pct} tag={shiftTag(s)} locked={a.locked} onClick={() => setCell(a)} title={`${s.template} ${d.jobs[a.job]?.name ?? ""} · ${a.source}`} />;
                              })}
                              {list.length === 0 && leave && <span className="truncate text-center text-[10px] text-muted" title="On leave">Leave</span>}
                            </div>
                          );
                        })}
                        <div role="gridcell" className="flex items-center justify-end px-2 tabular-nums text-muted" title={st ? `Target ${st.target_hours.toFixed(0)} h` : undefined}>
                          {st ? st.hours.toFixed(0) : "–"}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>
          </div>
          <ScorePanel card={card} busy={scoring} />
        </div>
      )}

      <RunDialog open={runOpen} onClose={() => setRunOpen(false)} />

      <Modal open={!!cell} onClose={() => setCell(null)} title="Assignment" footer={cell && !readOnly ? <>
        <Button variant="danger-soft" onPress={async () => { await commit({ assignments: schedule!.assignments.filter((a) => a !== cell) }); setCell(null); }}><Trash2 size={16} aria-hidden /> Remove</Button>
        <Button variant="secondary" onPress={async () => { await commit({ assignments: schedule!.assignments.map((a) => (a === cell ? { ...a, locked: !a.locked } : a)) }); setCell(null); }}>{cell.locked ? <><LockOpen size={16} aria-hidden /> Unlock</> : <><Lock size={16} aria-hidden /> Lock</>}</Button>
        <Button onPress={() => { const s = shiftsById[cell.shift]; setCallout({ employee: cell.employee, date: s?.date ?? null }); setCell(null); }}><PhoneOff size={16} aria-hidden /> Call-out</Button>
      </> : undefined}>
        {cell && (() => {
          const s = shiftsById[cell.shift]!;
          const e = d.employees.find((x) => x.id === cell.employee);
          const issues = card?.check.violations.filter((v) => v.employee === cell.employee && (v.shift === cell.shift || v.shift == null)) ?? [];
          return (
            <div className="grid gap-2 text-sm">
              <p><b>{e?.name}</b> · {e?.number}</p>
              <p>{fmtDate(s.date)} · {s.template} · {d.jobs[cell.job]?.name} · {cell.effort_pct}% · {(s.paid_minutes * cell.effort_pct / 6000).toFixed(1)} paid h</p>
              <p className="text-muted">Source: {cell.source}{cell.locked ? " · locked" : ""}</p>
              {issues.length > 0 && <Notice tone={issues.some((v) => v.severity === "Hard") ? "danger" : "warning"} title="Rule notes for this person"><ul className="list-disc pl-4">{issues.slice(0, 8).map((v, i) => <li key={i}>{v.message}</li>)}</ul></Notice>}
            </div>
          );
        })()}
      </Modal>

      <Modal open={!!gapDay} onClose={() => setGapDay(null)} title={gapDay ? `Open slots · ${fmtDate(gapDay)}` : "Open slots"}>
        <ul className="divide-y divide-separator">
          {(card?.check.unfilled ?? []).filter((u) => shiftsById[u.shift]?.date === gapDay).map((u) => {
            const s = shiftsById[u.shift]!;
            return (
              <li key={`${u.shift}-${u.job}`} className="flex items-center gap-3 py-2 text-sm">
                <span className="flex-1">{s.template} · {d.jobs[u.job]?.name} · <b>{u.missing}</b> missing</span>
                {!readOnly && <Button size="sm" onPress={() => { setFill({ shift: s, job: u.job }); setGapDay(null); }}>Fill</Button>}
              </li>
            );
          })}
        </ul>
      </Modal>

      {schedule && <AssignDialog slot={fill} schedule={schedule} onClose={() => setFill(null)} onAssign={async (employee) => {
        const job = d.jobs[fill!.job]!;
        await commit({ assignments: [...schedule.assignments, { shift: fill!.shift.id, job: fill!.job, employee, effort_pct: job.effort_pct, locked: false, source: "Manual" }] });
        setFill(null);
      }} />}

      <CalloutDialog employee={callout?.employee ?? null} date={callout?.date ?? null} plan={plan} onClose={() => setCallout(null)} />
    </div>
  );
}
