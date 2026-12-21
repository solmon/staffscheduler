import { useEffect, useState } from "react";
import { Wand2 } from "lucide-react";
import { Button, Modal, Notice, ProgressBar, SelectField, Switch } from "../../design-system";
import { engine } from "../../engine/client";
import type { Capabilities, Profile, Progress, RunOptions } from "../../engine/types";
import { useApp } from "../../app/state";

const QUALITY = { quick: 15_000, standard: 60_000, thorough: 200_000 } as const;
type Quality = keyof typeof QUALITY;

/** Workflow 4: choose profiles, solver and budget, then generate with progress and cancel. */
export function RunDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const app = useApp();
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [chosen, setChosen] = useState<string[]>(["balanced", "coverage", "fairness", "cost"]);
  const [solvers, setSolvers] = useState<Capabilities[]>([]);
  const [solver, setSolver] = useState("auto");
  const [quality, setQuality] = useState<Quality>("standard");
  const [progress, setProgress] = useState<{ candidate: number; p: Progress | null } | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    engine().listProfiles().then(setProfiles).catch(() => undefined);
    engine().listSolvers().then(setSolvers).catch(() => undefined);
  }, [open]);

  const run = async () => {
    setError(null);
    const selected = profiles.filter((p) => chosen.includes(p.id));
    if (selected.length === 0) return;
    const base = await engine().defaultRunOptions();
    const options: RunOptions = { ...base, solver, profiles: selected, max_iterations: QUALITY[quality], seed: Math.floor(Math.random() * 1e9) };
    setProgress({ candidate: 0, p: null });
    const started = performance.now();
    try {
      const res = await engine().generate(app.snapshot(), options, (p) => setProgress((s) => {
        const c = s && s.p && p.iteration < s.p.iteration ? s.candidate + 1 : s?.candidate ?? 0;
        return { candidate: c, p };
      }));
      app.setRun(res);
      await app.audit("run.generate", { candidates: res.candidates.length, solver: res.candidates[0]?.solver, ms: Math.round(performance.now() - started) });
      onClose();
      app.go("compare");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setProgress(null);
    }
  };

  const cancel = () => {
    engine().cancel();
    setProgress(null);
    setError("Generation cancelled.");
  };

  const n = chosen.length || 1;
  const frac = progress?.p ? (progress.candidate + progress.p.iteration / Math.max(1, progress.p.max_iterations)) / n : 0;

  return (
    <Modal open={open} onClose={progress ? cancel : onClose} title="Generate candidate schedules" size="lg" footer={progress ? <Button variant="danger" onPress={cancel}>Cancel</Button> : <><Button variant="ghost" onPress={onClose}>Close</Button><Button isDisabled={chosen.length === 0} onPress={() => void run()}><Wand2 size={16} aria-hidden /> Generate {chosen.length}</Button></>}>
      {progress ? (
        <div className="flex flex-col gap-3 py-6">
          <p className="font-medium">Building candidate {Math.min(progress.candidate + 1, n)} of {n}…</p>
          <ProgressBar value={frac} label="Generation progress" />
          <p className="text-sm text-muted">Runs on this device. Larger departments take longer.</p>
        </div>
      ) : (
        <div className="grid gap-6">
          {error && <Notice tone="warning">{error}</Notice>}
          <fieldset>
            <legend className="mb-2 text-sm font-medium">Profiles (one candidate each)</legend>
            <div className="grid gap-2 sm:grid-cols-2">
              {profiles.map((p) => (
                <Switch key={p.id} label={p.name} checked={chosen.includes(p.id)} onChange={(v) => setChosen((c) => (v ? [...c, p.id] : c.filter((x) => x !== p.id)))} />
              ))}
            </div>
          </fieldset>
          <div className="grid gap-4 sm:grid-cols-2">
            <SelectField label="Solver" value={solver} onChange={setSolver} options={[{ value: "auto", label: "Auto (best available)" }, ...solvers.map((s) => ({ value: s.id, label: s.name }))]} hint={solvers.find((s) => s.id === solver)?.description} />
            <SelectField label="Search effort" value={quality} onChange={setQuality} options={[{ value: "quick", label: "Quick" }, { value: "standard", label: "Standard" }, { value: "thorough", label: "Thorough" }]} hint="More effort usually means better scores and longer runs." />
          </div>
          <p className="text-sm text-muted">Period {app.period.start} to {app.period.end}. Locked assignments in the current draft are kept.</p>
        </div>
      )}
    </Modal>
  );
}
