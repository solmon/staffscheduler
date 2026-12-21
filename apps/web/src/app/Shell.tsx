import { useState, type ReactNode } from "react";
import {
  ArrowLeftRight, BookOpenCheck, Building2, CalendarClock, CalendarRange, Columns3, FileSpreadsheet, GaugeCircle, History, LogOut,
  Plus, Scale, Settings, ShieldCheck, Sparkles, Users,
} from "lucide-react";
import { Button, Modal, Notice, SelectField, TextField, ThemeToggle } from "../design-system";
import { platform } from "../platform";
import { emptyDepartment, useApp, type Screen } from "./state";

const NAV: { id: Screen; label: string; icon: ReactNode; group: string }[] = [
  { id: "dashboard", label: "Home", icon: <GaugeCircle size={18} />, group: "Plan" },
  { id: "schedule", label: "Schedule", icon: <CalendarRange size={18} />, group: "Plan" },
  { id: "compare", label: "Compare", icon: <Columns3 size={18} />, group: "Plan" },
  { id: "employees", label: "Employees", icon: <Users size={18} />, group: "Data" },
  { id: "demand", label: "Shifts & jobs", icon: <CalendarClock size={18} />, group: "Data" },
  { id: "skills", label: "Skills & roles", icon: <Sparkles size={18} />, group: "Data" },
  { id: "rules", label: "Rules", icon: <Scale size={18} />, group: "Data" },
  { id: "io", label: "Import & export", icon: <FileSpreadsheet size={18} />, group: "Share" },
  { id: "exchange", label: "Exchange", icon: <ArrowLeftRight size={18} />, group: "Share" },
  { id: "audit", label: "Audit log", icon: <History size={18} />, group: "Share" },
  { id: "settings", label: "Settings", icon: <Settings size={18} />, group: "Share" },
];

export function Shell({ children }: { children: ReactNode }) {
  const app = useApp();
  const [newDept, setNewDept] = useState(false);
  const groups = [...new Set(NAV.map((n) => n.group))];
  return (
    <div className="flex min-h-dvh">
      <aside className="sticky top-0 hidden h-dvh w-60 shrink-0 flex-col border-r border-border bg-surface md:flex">
        <div className="flex items-center gap-2.5 px-5 py-4">
          <div aria-hidden className="grid size-9 place-items-center rounded-xl bg-gradient-to-br from-brand-from to-brand-to text-white shadow-md">
            <CalendarClock size={18} />
          </div>
          <div className="min-w-0">
            <p className="font-semibold leading-tight tracking-tight">Staff Scheduler</p>
            <p className="truncate text-xs text-muted" title={app.workspace?.id}>{app.workspace?.label}</p>
          </div>
        </div>
        <nav aria-label="Main" className="flex-1 overflow-auto px-3 pb-4">
          {groups.map((g) => (
            <div key={g} className="mt-3">
              <p className="px-3 pb-1 text-[11px] font-semibold uppercase tracking-wider text-muted">{g}</p>
              {NAV.filter((n) => n.group === g).map((n) => (
                <button
                  key={n.id}
                  type="button"
                  aria-current={app.screen === n.id ? "page" : undefined}
                  onClick={() => app.go(n.id)}
                  className={`flex w-full items-center gap-3 rounded-xl px-3 py-2 text-sm outline-focus transition ${app.screen === n.id ? "bg-accent-soft font-medium text-accent-soft-foreground" : "text-muted hover:bg-surface-hover hover:text-foreground"}`}
                >
                  <span aria-hidden>{n.icon}</span>
                  {n.label}
                </button>
              ))}
            </div>
          ))}
        </nav>
        <div className="border-t border-separator p-3">
          <Button variant="ghost" size="sm" className="w-full justify-start" onPress={() => void app.closeWorkspace()}>
            <LogOut size={16} aria-hidden /> Close workspace
          </Button>
        </div>
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-20 border-b border-border bg-background/80 backdrop-blur">
          <div className="flex items-center gap-3 px-6 py-2.5">
            <Building2 size={18} aria-hidden className="text-muted" />
            {app.departments.length > 0 ? (
              <div className="w-64">
                <label className="sr-only" htmlFor="dept-switch">Department</label>
                <select id="dept-switch" className="w-full rounded-xl border border-border bg-background px-3 py-1.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-accent/30" value={app.dept?.dataset.department.code ?? ""} onChange={(e) => void app.selectDepartment(e.target.value)}>
                  {app.departments.map((d) => (
                    <option key={d.code} value={d.code}>{d.name} ({d.code})</option>
                  ))}
                </select>
              </div>
            ) : (
              <span className="text-sm text-muted">No departments yet</span>
            )}
            <Button size="sm" variant="ghost" isIconOnly aria-label="Add department" onPress={() => setNewDept(true)}>
              <Plus size={16} aria-hidden />
            </Button>
            <span className="ml-2 hidden items-center gap-1 rounded-full bg-success-soft px-2.5 py-0.5 text-xs text-success-soft-foreground lg:inline-flex">
              <ShieldCheck aria-hidden size={12} /> Local-only · {platform === "desktop" ? "Desktop" : "Browser"}
            </span>
            <select aria-label="Go to" className="ml-auto rounded-xl border border-border bg-background px-2 py-1.5 text-sm md:hidden" value={app.screen} onChange={(e) => app.go(e.target.value as Screen)}>
              {NAV.map((n) => <option key={n.id} value={n.id}>{n.label}</option>)}
            </select>
            <div className="md:ml-auto">
              <ThemeToggle />
            </div>
          </div>
        </header>
        <main className="mx-auto w-full max-w-[1600px] flex-1 px-6 py-6">
          {app.error && <div className="mb-4"><Notice tone="danger" title="Something went wrong">{app.error}</Notice></div>}
          {app.dept || app.screen === "settings" || app.screen === "audit" ? children : <NoDepartment onCreate={() => setNewDept(true)} />}
        </main>
      </div>
      <NewDepartmentDialog open={newDept} onClose={() => setNewDept(false)} />
    </div>
  );
}

function NoDepartment({ onCreate }: { onCreate: () => void }) {
  const app = useApp();
  return (
    <div className="mx-auto max-w-xl py-16 text-center">
      <BookOpenCheck size={40} aria-hidden className="mx-auto mb-4 text-muted" />
      <h1 className="text-xl font-semibold">Add your first department</h1>
      <p className="mt-2 text-sm text-muted">Create one by hand, or import the Excel template with your staff, shifts, jobs and rules.</p>
      <div className="mt-6 flex justify-center gap-2">
        <Button onPress={onCreate}><Plus size={16} aria-hidden /> New department</Button>
        <Button variant="secondary" onPress={() => app.go("io")}>Import from Excel</Button>
      </div>
    </div>
  );
}

const ZONES = (() => {
  try {
    return (Intl as unknown as { supportedValuesOf?: (k: string) => string[] }).supportedValuesOf?.("timeZone") ?? ["UTC"];
  } catch {
    return ["UTC"];
  }
})();

function NewDepartmentDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const app = useApp();
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [tz, setTz] = useState(Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC");
  const exists = app.departments.some((d) => d.code === code.trim());
  const valid = /^[A-Za-z0-9_-]{1,20}$/.test(code.trim()) && name.trim().length > 0 && !exists;
  return (
    <Modal open={open} onClose={onClose} title="New department" footer={<><Button variant="ghost" onPress={onClose}>Cancel</Button><Button isDisabled={!valid} onPress={async () => { await app.createDepartment(emptyDepartment(code.trim(), name.trim(), tz)); onClose(); app.go("demand"); }}>Create</Button></>}>
      <div className="grid gap-4">
        <TextField label="Code" value={code} onChange={setCode} hint="Short key used in files, e.g. ED-MAIN" error={exists ? "A department with this code exists." : undefined} />
        <TextField label="Name" value={name} onChange={setName} />
        <SelectField label="Time zone" value={tz} onChange={setTz} options={ZONES.map((z) => ({ value: z, label: z }))} hint="All shift times are shown in this zone." />
      </div>
    </Modal>
  );
}
