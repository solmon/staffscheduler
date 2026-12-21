import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, CalendarRange, CheckCircle2, Cpu, Sparkles, Users } from "lucide-react";
import { Button, Card, Chip, DataTable, GradientText, Skeleton, StatCard, type Column } from "../design-system";
import { engine } from "../engine/client";
import type { Capabilities, Problem, Shift, SolveResult } from "../engine/types";

type Row = { shift: Shift; assigned: string[]; missing: number };

const fmtDate = (iso: string) =>
  new Date(`${iso}T00:00:00`).toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" });
const isNight = (s: Shift) => s.start >= "19:00";

/** First screen: sample workspace → pick solver → generate → scorecard + roster. */
export function Dashboard() {
  const [problem, setProblem] = useState<Problem>();
  const [solvers, setSolvers] = useState<Capabilities[]>([]);
  const [solverId, setSolverId] = useState("auto");
  const [result, setResult] = useState<SolveResult>();
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    Promise.all([engine().sampleProblem(), engine().listSolvers()])
      .then(([p, s]) => {
        setProblem(p);
        setSolvers(s);
      })
      .catch((e: unknown) => setError(String(e)));
  }, []);

  const generate = async () => {
    if (!problem) return;
    setRunning(true);
    setError(undefined);
    try {
      setResult(await engine().solve(problem, solverId));
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  const rows = useMemo<Row[]>(() => {
    if (!problem || !result) return [];
    const names = new Map(problem.staff.map((s) => [s.id, s.name]));
    const missing = new Map(result.schedule.unfilled.map((u) => [u.shift_id, u.missing]));
    return problem.shifts.map((shift) => ({
      shift,
      assigned: result.schedule.assignments
        .filter((a) => a.shift_id === shift.id)
        .map((a) => names.get(a.staff_id) ?? "?"),
      missing: missing.get(shift.id) ?? 0,
    }));
  }, [problem, result]);

  const required = problem?.shifts.reduce((n, s) => n + s.headcount, 0) ?? 0;
  const filled = result?.schedule.assignments.length ?? 0;
  const coverage = required ? Math.round((filled / required) * 100) : 0;

  const columns: Column<Row>[] = [
    { key: "date", header: "Date", render: (r) => fmtDate(r.shift.date), className: "whitespace-nowrap" },
    {
      key: "shift",
      header: "Shift",
      render: (r) => (
        <span className="inline-flex items-center gap-2 whitespace-nowrap">
          <span aria-hidden className={`size-2.5 rounded-full ${isNight(r.shift) ? "bg-shift-night" : "bg-shift-day"}`} />
          {isNight(r.shift) ? "Night" : "Day"} {r.shift.start.slice(0, 5)}–{r.shift.end.slice(0, 5)}
        </span>
      ),
    },
    {
      key: "needs",
      header: "Needs",
      render: (r) => (
        <div className="flex flex-wrap gap-1">
          {r.shift.allowed_roles.map((role) => (
            <Chip key={role} size="sm" variant="soft">{role}</Chip>
          ))}
          {r.shift.skills_all.map((s) => (
            <Chip key={s.skill} size="sm" variant="tertiary">{s.skill} ≥ {s.level}</Chip>
          ))}
        </div>
      ),
    },
    { key: "who", header: "Assigned", render: (r) => r.assigned.join(", ") || <span className="text-muted">—</span> },
    {
      key: "gap",
      header: "Status",
      render: (r) =>
        r.missing > 0 ? (
          <Chip size="sm" color="danger" variant="soft">
            <AlertTriangle aria-hidden size={12} /> {r.missing} open
          </Chip>
        ) : (
          <Chip size="sm" color="success" variant="soft">
            <CheckCircle2 aria-hidden size={12} /> Filled
          </Chip>
        ),
    },
  ];

  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-8 px-6 py-10">
      <section className="relative overflow-hidden rounded-3xl border border-border bg-surface p-8">
        <div aria-hidden className="pointer-events-none absolute -right-24 -top-24 size-72 rounded-full bg-gradient-to-br from-brand-from to-brand-to opacity-20 blur-3xl" />
        <p className="text-sm font-medium text-muted">Sample workspace · synthetic data</p>
        <h1 className="mt-2 text-4xl font-bold tracking-tight">
          Schedules that are <GradientText>fair, explainable</GradientText> and yours.
        </h1>
        <p className="mt-3 max-w-2xl text-muted">
          Everything runs on this device. Pick a solver and generate a one-week roster for a unit with
          role and skill requirements — then inspect every assignment.
        </p>

        <div className="mt-6 flex flex-wrap items-center gap-3">
          <div role="radiogroup" aria-label="Solver" className="flex flex-wrap gap-2">
            {[{ id: "auto", name: "Auto" }, ...solvers].map((s) => (
              <Button
                key={s.id}
                size="sm"
                variant={solverId === s.id ? "primary" : "tertiary"}
                aria-pressed={solverId === s.id}
                onPress={() => setSolverId(s.id)}
              >
                {s.name}
              </Button>
            ))}
          </div>
          <Button variant="primary" onPress={generate} isDisabled={!problem || running}>
            <Sparkles aria-hidden size={16} /> {running ? "Generating…" : "Generate schedule"}
          </Button>
        </div>
        {error && <p role="alert" className="mt-4 text-sm text-danger">{error}</p>}
      </section>

      <section aria-label="Scorecard" className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {result ? (
          <>
            <StatCard label="Coverage" value={`${coverage}%`} hint={`${filled} of ${required} slots`} icon={<CalendarRange size={20} />} tone={coverage === 100 ? "success" : "warning"} />
            <StatCard label="Open slots" value={result.schedule.unfilled.reduce((n, u) => n + u.missing, 0)} hint="Shown with reasons in the full app" icon={<AlertTriangle size={20} />} tone={result.schedule.unfilled.length ? "danger" : "success"} />
            <StatCard label="Hard-rule breaches" value={result.hardViolations} hint="Verified by the independent checker" icon={<CheckCircle2 size={20} />} tone={result.hardViolations ? "danger" : "success"} />
            <StatCard label="Solver" value={solvers.find((s) => s.id === result.solverId)?.name ?? result.solverId} hint={`${problem?.staff.length ?? 0} staff`} icon={<Cpu size={20} />} />
          </>
        ) : (
          Array.from({ length: 4 }, (_, i) => (
            <Card key={i}>
              <Card.Content className="flex items-center gap-4">
                <Skeleton className="size-11 rounded-2xl" />
                <div className="flex-1 space-y-2">
                  <Skeleton className="h-3 w-1/2 rounded" />
                  <Skeleton className="h-6 w-1/3 rounded" />
                </div>
              </Card.Content>
            </Card>
          ))
        )}
      </section>

      {result ? (
        <DataTable caption="Generated roster" rows={rows} columns={columns} rowKey={(r) => r.shift.id} />
      ) : (
        <Card variant="secondary">
          <Card.Content className="flex flex-col items-center gap-2 py-12 text-center">
            <Users aria-hidden className="text-muted" size={32} />
            <p className="font-medium">No schedule yet</p>
            <p className="text-sm text-muted">Generate one to see the roster, coverage and checks.</p>
          </Card.Content>
        </Card>
      )}
    </div>
  );
}
