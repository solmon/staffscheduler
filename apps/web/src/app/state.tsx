import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { engine } from "../engine/client";
import type { DepartmentDoc, Period, RunResult, Schedule, ScheduleRecord, Snapshot } from "../engine/types";
import { workspaceHost, type DepartmentSummary, type WorkspaceHost, type WorkspaceRef, type WorkspaceStore } from "../storage";

export type Screen = "dashboard" | "schedule" | "compare" | "employees" | "demand" | "skills" | "rules" | "io" | "exchange" | "audit" | "settings";

export const nowIso = () => new Date().toISOString();

const iso = (d: Date) => d.toISOString().slice(0, 10);
export function defaultPeriod(weeks = 4): Period {
  const d = new Date();
  const monday = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() + ((8 - d.getUTCDay()) % 7 || 7)));
  const end = new Date(monday.getTime() + (weeks * 7 - 1) * 86_400_000);
  return { start: iso(monday), end: iso(end) };
}

export function emptyDepartment(code: string, name: string, timeZone: string): DepartmentDoc {
  return {
    dataset: {
      department: { code, name, time_zone: timeZone, weekend_days: ["Sat", "Sun"] },
      roles: [], titles: [], skills: [], credentials: [], employees: [], templates: [], jobs: [], holidays: [],
    },
    rules: [],
    history: [],
  };
}

interface AppState {
  host: WorkspaceHost;
  store: WorkspaceStore;
  workspace: WorkspaceRef | null;
  departments: DepartmentSummary[];
  dept: DepartmentDoc | null;
  period: Period;
  draft: ScheduleRecord | null;
  run: RunResult | null;
  screen: Screen;
  loading: boolean;
  error: string | null;
  go: (s: Screen) => void;
  setPeriod: (p: Period) => void;
  setRun: (r: RunResult | null) => void;
  openWorkspace: (ref: WorkspaceRef) => Promise<void>;
  createWorkspace: (name: string) => Promise<void>;
  openFile: () => Promise<void>;
  openSample: () => Promise<void>;
  closeWorkspace: () => Promise<void>;
  selectDepartment: (code: string) => Promise<void>;
  createDepartment: (doc: DepartmentDoc) => Promise<void>;
  deleteDepartment: (code: string) => Promise<void>;
  saveDept: (doc: DepartmentDoc, action?: string, detail?: Record<string, unknown>) => Promise<void>;
  saveDraft: (rec: ScheduleRecord) => Promise<ScheduleRecord>;
  openSchedule: (id: number) => Promise<void>;
  newDraft: (schedule: Schedule, name: string, composite: number | undefined) => Promise<ScheduleRecord>;
  audit: (action: string, detail?: Record<string, unknown>) => Promise<void>;
  snapshot: (schedule?: Schedule | null) => Snapshot;
}

const Ctx = createContext<AppState | null>(null);

export function AppStateProvider({ children, host: injected }: { children: ReactNode; host?: WorkspaceHost }) {
  const host = useMemo(() => injected ?? workspaceHost(), [injected]);
  const store = host.store;
  const [workspace, setWorkspace] = useState<WorkspaceRef | null>(null);
  const [departments, setDepartments] = useState<DepartmentSummary[]>([]);
  const [dept, setDept] = useState<DepartmentDoc | null>(null);
  const [period, setPeriodState] = useState<Period>(defaultPeriod());
  const [draft, setDraft] = useState<ScheduleRecord | null>(null);
  const [run, setRun] = useState<RunResult | null>(null);
  const [screen, setScreen] = useState<Screen>(() => (location.hash.slice(1) as Screen) || "dashboard");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onHash = () => setScreen((location.hash.slice(1) as Screen) || "dashboard");
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);
  const go = useCallback((s: Screen) => {
    location.hash = s;
    setScreen(s);
  }, []);

  const guard = useCallback(async (f: () => Promise<void>) => {
    setLoading(true);
    setError(null);
    try {
      await f();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      throw e;
    } finally {
      setLoading(false);
    }
  }, []);

  const loadDepartment = useCallback(async (code: string) => {
    const doc = await store.loadDepartment(code);
    setDept(doc);
    setRun(null);
    const p = await store.setting<Period>(`period:${code}`);
    setPeriodState(p ?? defaultPeriod());
    const draftId = await store.setting<number>(`draft:${code}`);
    setDraft(draftId ? await store.loadSchedule(draftId).catch(() => null) : null);
    await store.setSetting("lastDepartment", code);
  }, [store]);

  const afterOpen = useCallback(async (ref: WorkspaceRef) => {
    setWorkspace(ref);
    const list = await store.listDepartments();
    setDepartments(list);
    const last = await store.setting<string>("lastDepartment");
    const code = list.find((d) => d.code === last)?.code ?? list[0]?.code;
    if (code) await loadDepartment(code);
    else {
      setDept(null);
      setDraft(null);
    }
  }, [store, loadDepartment]);

  const value: AppState = {
    host, store, workspace, departments, dept, period, draft, run, screen, loading, error,
    go,
    setRun,
    setPeriod: (p) => {
      setPeriodState(p);
      if (dept) void store.setSetting(`period:${dept.dataset.department.code}`, p);
    },
    openWorkspace: (ref) => guard(async () => {
      await host.open(ref);
      await afterOpen(ref);
    }),
    createWorkspace: (name) => guard(async () => {
      const ref = await host.create(name);
      if (ref) await afterOpen(ref);
    }),
    openFile: () => guard(async () => {
      const ref = await host.openFile();
      if (ref) {
        await afterOpen(ref);
        await store.audit(nowIso(), null, "workspace.open-file", {});
      }
    }),
    openSample: () => guard(async () => {
      const ref = await host.create("Sample workspace");
      if (!ref) return;
      const s = await engine().sampleWorkspace(1);
      await store.saveDepartment(s.doc, nowIso());
      await store.setSetting(`period:${s.doc.dataset.department.code}`, s.period);
      await store.audit(nowIso(), s.doc.dataset.department.code, "workspace.sample", {});
      await afterOpen(ref);
      go("dashboard");
    }),
    closeWorkspace: () => guard(async () => {
      await host.close();
      setWorkspace(null);
      setDept(null);
      setDraft(null);
      setRun(null);
      setDepartments([]);
    }),
    selectDepartment: (code) => guard(() => loadDepartment(code)),
    createDepartment: (doc) => guard(async () => {
      await store.saveDepartment(doc, nowIso());
      await store.audit(nowIso(), doc.dataset.department.code, "department.create", {});
      setDepartments(await store.listDepartments());
      await loadDepartment(doc.dataset.department.code);
    }),
    deleteDepartment: (code) => guard(async () => {
      await store.deleteDepartment(code);
      await store.audit(nowIso(), null, "department.delete", { department: code });
      const list = await store.listDepartments();
      setDepartments(list);
      if (dept?.dataset.department.code === code) {
        if (list[0]) await loadDepartment(list[0].code);
        else { setDept(null); setDraft(null); setRun(null); }
      }
    }),
    saveDept: async (doc, action, detail) => {
      setDept(doc);
      await store.saveDepartment(doc, nowIso());
      if (action) await store.audit(nowIso(), doc.dataset.department.code, action, detail ?? {});
      setDepartments(await store.listDepartments());
    },
    saveDraft: async (rec) => {
      const id = await store.saveSchedule(rec);
      const saved = { ...rec, id };
      setDraft(saved);
      await store.setSetting(`draft:${rec.department}`, id);
      return saved;
    },
    openSchedule: async (id) => {
      const rec = await store.loadSchedule(id);
      setDraft(rec);
      setPeriodState(rec.period);
      await store.setSetting(`draft:${rec.department}`, id);
    },
    newDraft: async (schedule, name, composite) => {
      if (!dept) throw new Error("No department selected.");
      const rec: ScheduleRecord = { id: 0, department: dept.dataset.department.code, period, status: "Draft", version: 0, name, created_at: nowIso(), note: "", schedule, composite };
      const id = await store.saveSchedule(rec);
      const saved = { ...rec, id };
      setDraft(saved);
      await store.setSetting(`draft:${rec.department}`, id);
      return saved;
    },
    audit: async (action, detail) => {
      await store.audit(nowIso(), dept?.dataset.department.code ?? null, action, detail ?? {});
    },
    snapshot: (schedule) => {
      if (!dept) throw new Error("No department selected.");
      const locked = (schedule ?? draft?.schedule)?.assignments.filter((a) => a.locked) ?? [];
      return { data: dept.dataset, period, rules: dept.rules, history: dept.history, locked, baseline: undefined };
    },
  };

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useApp(): AppState {
  const c = useContext(Ctx);
  if (!c) throw new Error("useApp must be used inside <AppStateProvider>");
  return c;
}
