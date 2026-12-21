import { useEffect, useState } from "react";
import { Check, Download, LogOut, ShieldCheck, Trash2 } from "lucide-react";
import { Button, Chip, Modal, Notice, PageHeader, Section, SelectField, TextField } from "../design-system";
import type { Capabilities } from "../engine/types";
import { engine } from "../engine/client";
import { useApp } from "../app/state";
import { useTheme } from "../theme/ThemeProvider";
import { ACCENTS, type ThemeMode } from "../theme/mode";
import { platform } from "../platform";

/** Appearance, workspace file, department management and engine information. */
export function SettingsScreen() {
  const app = useApp();
  const theme = useTheme();
  const [solvers, setSolvers] = useState<Capabilities[]>([]);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [typed, setTyped] = useState("");
  const [saved, setSaved] = useState<boolean | null>(null);
  useEffect(() => { void engine().listSolvers().then(setSolvers); }, []);

  return (
    <div>
      <PageHeader title="Settings" />
      <div className="grid gap-6 lg:grid-cols-2">
        <Section title="Appearance">
          <div className="grid gap-4">
            <SelectField<ThemeMode> label="Theme" value={theme.mode} onChange={theme.setMode} options={[{ value: "system", label: "Match my device" }, { value: "light", label: "Light" }, { value: "dark", label: "Dark" }]} />
            <fieldset>
              <legend className="mb-2 text-sm font-medium">Accent color</legend>
              <div className="flex flex-wrap gap-2">
                {ACCENTS.map((a) => (
                  <Button key={a} size="sm" variant={theme.accent === a ? "primary" : "secondary"} aria-pressed={theme.accent === a} onPress={() => theme.setAccent(a)}>
                    {theme.accent === a && <Check size={14} aria-hidden />} {a.charAt(0).toUpperCase() + a.slice(1)}
                  </Button>
                ))}
              </div>
              <p className="mt-2 text-xs text-muted">Saved on this device only.</p>
            </fieldset>
          </div>
        </Section>

        <Section title="Workspace">
          <p className="text-sm">Open: <b>{app.workspace?.label}</b></p>
          <p className="mt-1 text-sm text-muted">{platform === "web" ? "Stored in this browser's private storage. Download a copy to back it up or move it to another computer." : "Saved as a .ssched file on this computer."}</p>
          <div className="mt-3 flex flex-wrap gap-2">
            <Button variant="secondary" onPress={async () => { const ok = await app.host.exportCurrent(); setSaved(ok); if (ok) await app.audit("workspace.export"); }}><Download size={14} aria-hidden /> {platform === "web" ? "Download .ssched" : "Save a copy as…"}</Button>
            <Button variant="ghost" onPress={() => void app.closeWorkspace()}><LogOut size={14} aria-hidden /> Close workspace</Button>
          </div>
          {saved && <p className="mt-2 text-sm text-success">Copy saved.</p>}
          <div className="mt-4"><Notice tone="info" title="Keep the file safe"><span className="inline-flex items-start gap-1"><ShieldCheck size={14} aria-hidden className="mt-0.5 shrink-0" /> Workspace files contain staff names and schedules. Store copies only where your organization allows staff data, such as an encrypted, access-controlled drive.</span></Notice></div>
        </Section>

        <Section title="Departments">
          {app.departments.length === 0 ? <p className="text-sm text-muted">No departments yet.</p> : (
            <ul className="divide-y divide-separator text-sm">
              {app.departments.map((d) => (
                <li key={d.code} className="flex items-center gap-2 py-1.5">
                  <b className="font-mono text-xs">{d.code}</b><span className="flex-1">{d.name}</span>
                  {app.dept?.dataset.department.code === d.code && <Chip size="sm" variant="soft">Current</Chip>}
                  <Button size="sm" variant="ghost" isIconOnly aria-label={`Delete department ${d.code}`} onPress={() => { setConfirm(d.code); setTyped(""); }}><Trash2 size={14} aria-hidden /></Button>
                </li>
              ))}
            </ul>
          )}
        </Section>

        <Section title="Scheduling engines">
          <ul className="space-y-2 text-sm">
            {solvers.map((s) => <li key={s.id}><b>{s.name}</b> <span className="text-muted">· {s.id}</span><div className="text-muted">{s.description}</div></li>)}
          </ul>
          <p className="mt-3 text-xs text-muted">Runs on this device ({platform === "web" ? "WebAssembly in your browser" : "native desktop engine"}). Nothing is uploaded.</p>
        </Section>
      </div>

      {confirm && (
        <Modal open onClose={() => setConfirm(null)} title={`Delete ${confirm}?`} footer={<><Button variant="ghost" onPress={() => setConfirm(null)}>Cancel</Button><Button variant="danger" isDisabled={typed !== confirm} onPress={async () => { const c = confirm; setConfirm(null); await app.deleteDepartment(c); }}>Delete department</Button></>}>
          <p className="mb-3 text-sm">This removes the department's staff, demand, rules and all its schedules from this workspace. It can't be undone — download a copy first if unsure.</p>
          <TextField label={`Type ${confirm} to confirm`} value={typed} onChange={setTyped} />
        </Modal>
      )}
    </div>
  );
}
