import { useEffect, useState, type ReactNode } from "react";
import { CalendarClock, FolderOpen, Plus, Sparkles, Trash2 } from "lucide-react";
import { Button, Card, GradientText, Modal, Notice, Spinner, TextField } from "../design-system";
import { useApp } from "../app/state";
import { platform } from "../platform";
import type { WorkspaceRef } from "../storage";

/** Workflow 0 (FR-WS-002): recent workspaces, New, Open file, Open sample. */
export function StartScreen() {
  const app = useApp();
  const [recent, setRecent] = useState<WorkspaceRef[] | null>(null);
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("My workspace");

  const refresh = () => app.host.recent().then(setRecent).catch(() => setRecent([]));
  useEffect(() => {
    void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const create = async () => {
    setNaming(false);
    await app.createWorkspace(name).catch(() => undefined);
  };

  return (
    <div className="mx-auto max-w-5xl px-6 py-14">
      <div className="mb-10 text-center">
        <div aria-hidden className="mx-auto mb-5 grid size-16 place-items-center rounded-3xl bg-gradient-to-br from-brand-from to-brand-to text-white shadow-xl">
          <CalendarClock size={30} />
        </div>
        <h1 className="text-4xl font-bold tracking-tight">
          Schedules your team <GradientText>can trust</GradientText>
        </h1>
        <p className="mx-auto mt-3 max-w-xl text-muted">Free, local-first staff scheduling. Your data stays on this device. Nothing is uploaded.</p>
      </div>
      {app.error && <div className="mb-6"><Notice tone="danger" title="Couldn't open the workspace">{app.error}</Notice></div>}
      <div className="grid gap-4 sm:grid-cols-3">
        <ActionCard icon={<Plus />} title="New workspace" body="Start empty and add a department." onPress={() => (platform === "desktop" ? void app.createWorkspace("") : setNaming(true))} />
        <ActionCard icon={<FolderOpen />} title="Open file" body="Open a .ssched workspace file." onPress={() => void app.openFile().catch(() => undefined)} />
        <ActionCard icon={<Sparkles />} title="Open sample" body="Explore with a synthetic Med-Surg unit." onPress={() => void app.openSample().catch(() => undefined)} highlight />
      </div>
      <h2 className="mb-3 mt-10 font-semibold">Recent workspaces</h2>
      {recent === null ? (
        <Spinner />
      ) : recent.length === 0 ? (
        <p className="text-sm text-muted">No workspaces yet.</p>
      ) : (
        <ul className="divide-y divide-separator overflow-hidden rounded-2xl border border-border bg-surface">
          {recent.map((r) => (
            <li key={r.id} className="flex items-center gap-3 px-4 py-3">
              <button type="button" className="min-w-0 flex-1 truncate text-left font-medium outline-focus hover:underline" onClick={() => void app.openWorkspace(r).catch(() => undefined)}>
                {r.label}
              </button>
              <Button size="sm" variant="ghost" isIconOnly aria-label={`Remove ${r.label}`} onPress={async () => {
                if (confirm(platform === "desktop" ? `Remove ${r.label} from the recent list?` : `Delete ${r.label} from this browser? Download it first if you need a copy.`)) {
                  await app.host.remove(r);
                  void refresh();
                }
              }}>
                <Trash2 size={16} aria-hidden />
              </Button>
            </li>
          ))}
        </ul>
      )}
      {app.loading && <p className="mt-4 text-sm text-muted"><Spinner /> Working…</p>}
      <Modal open={naming} onClose={() => setNaming(false)} title="New workspace" footer={<><Button variant="ghost" onPress={() => setNaming(false)}>Cancel</Button><Button onPress={() => void create()}>Create</Button></>}>
        <TextField label="Name" value={name} onChange={setName} hint="Stored in this browser's private storage. Download it any time." />
      </Modal>
    </div>
  );
}

function ActionCard({ icon, title, body, onPress, highlight }: { icon: ReactNode; title: string; body: string; onPress: () => void; highlight?: boolean }) {
  return (
    <Card className={`transition-transform duration-200 hover:-translate-y-1 ${highlight ? "ring-2 ring-accent/40" : ""}`}>
      <Card.Content>
        <button type="button" onClick={onPress} className="flex w-full flex-col items-start gap-3 text-left outline-focus">
          <span aria-hidden className="grid size-11 place-items-center rounded-2xl bg-accent-soft text-accent-soft-foreground">{icon}</span>
          <span className="font-semibold">{title}</span>
          <span className="text-sm text-muted">{body}</span>
        </button>
      </Card.Content>
    </Card>
  );
}
