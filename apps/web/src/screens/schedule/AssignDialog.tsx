import { useEffect, useMemo, useState } from "react";
import { HelpCircle, UserPlus } from "lucide-react";
import { Button, Modal, Notice, SearchField, Spinner } from "../../design-system";
import { engine } from "../../engine/client";
import type { EligibleEntry, Explanation, Schedule, ShiftInstance } from "../../engine/types";
import { useApp } from "../../app/state";
import { fmtDate } from "../../app/format";

/** Manual fill: who can take this slot, and why not (hard breaches are blocked with a reason). */
export function AssignDialog({ slot, schedule, onAssign, onClose }: {
  slot: { shift: ShiftInstance; job: number } | null;
  schedule: Schedule;
  onAssign: (employee: number) => void;
  onClose: () => void;
}) {
  const app = useApp();
  const [list, setList] = useState<EligibleEntry[] | null>(null);
  const [q, setQ] = useState("");
  const [why, setWhy] = useState<{ employee: number; ex: Explanation | null } | null>(null);
  const d = app.dept!.dataset;

  useEffect(() => {
    setList(null);
    setWhy(null);
    if (slot) engine().eligible(app.snapshot(schedule), slot.shift.id, slot.job).then(setList).catch(() => setList([]));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [slot]);

  const rows = useMemo(() => {
    const busy = new Set(schedule.assignments.filter((a) => a.shift === slot?.shift.id).map((a) => a.employee));
    return (list ?? [])
      .map((x) => ({ ...x, e: d.employees.find((e) => e.id === x.employee)!, busy: busy.has(x.employee) }))
      .filter((x) => x.e && x.e.name.toLowerCase().includes(q.toLowerCase()))
      .sort((a, b) => Number(!!a.reason) - Number(!!b.reason) || Number(a.busy) - Number(b.busy) || a.e.name.localeCompare(b.e.name));
  }, [list, q, d.employees, schedule, slot]);

  const tryAssign = async (employee: number) => {
    if (!slot) return;
    const ex = await engine().whyNot(app.snapshot(schedule), schedule, slot.shift.id, slot.job, employee);
    if (ex?.hard) setWhy({ employee, ex });
    else onAssign(employee);
  };

  const job = slot ? d.jobs[slot.job] : undefined;
  return (
    <Modal open={!!slot} onClose={onClose} size="lg" title={slot ? `Fill ${job?.name ?? ""} · ${slot.shift.template} ${fmtDate(slot.shift.date)}` : "Fill slot"}>
      {!list ? <Spinner /> : (
        <div className="flex flex-col gap-3">
          <SearchField label="Search people" value={q} onChange={setQ} />
          {why && (
            <Notice tone={why.ex?.hard ? "danger" : "info"} title={why.ex?.hard ? "Can't assign: this breaks a hard rule" : "Things to know"}>
              <ul className="list-disc pl-4">{(why.ex?.reasons.length ? why.ex.reasons : ["No issues."]).map((r, i) => <li key={i}>{r}</li>)}</ul>
            </Notice>
          )}
          <ul className="max-h-[50dvh] divide-y divide-separator overflow-auto rounded-2xl border border-border">
            {rows.map((r) => (
              <li key={r.employee} className="flex items-center gap-3 px-3 py-2 text-sm">
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium">{r.e.name} <span className="text-xs font-normal text-muted">{r.e.number} · {r.e.primary_role} · {r.e.employee_type}</span></p>
                  {r.reason && <p className="text-xs text-danger">Not eligible: {r.reason}</p>}
                  {!r.reason && r.busy && <p className="text-xs text-muted">Already on this shift</p>}
                </div>
                <Button size="sm" variant="ghost" isIconOnly aria-label={`Why not ${r.e.name}?`} onPress={async () => setWhy({ employee: r.employee, ex: await engine().whyNot(app.snapshot(schedule), schedule, slot!.shift.id, slot!.job, r.employee) })}>
                  <HelpCircle size={16} aria-hidden />
                </Button>
                <Button size="sm" variant="secondary" isDisabled={!!r.reason} onPress={() => void tryAssign(r.employee)}>
                  <UserPlus size={14} aria-hidden /> Assign
                </Button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </Modal>
  );
}
