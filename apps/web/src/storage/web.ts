import * as Comlink from "comlink";
import { pickFile, saveBytes } from "../platform";
import type { SqliteWorkerApi } from "./sqlite-worker";
import type { WorkspaceHost, WorkspaceRef, WorkspaceStore } from "./types";

/** Browser host: workspaces live in OPFS (FR-WS-004). */
export function webHost(): WorkspaceHost {
  const remote = Comlink.wrap<SqliteWorkerApi>(new Worker(new URL("./sqlite-worker.ts", import.meta.url), { type: "module" }));
  let current: string | null = null;
  const ref = (name: string): WorkspaceRef => ({ id: name, label: name });
  return {
    store: remote as unknown as WorkspaceStore,
    async recent() {
      return (await remote.list()).map(ref);
    },
    async create(name) {
      const existing = await remote.list();
      let n = name.trim() || "Workspace";
      for (let i = 2; existing.includes(n); i++) n = `${name} ${i}`;
      await remote.open(n);
      current = n;
      return ref(n);
    },
    async open(r) {
      await remote.open(r.id);
      current = r.id;
    },
    async openFile() {
      const f = await pickFile(".ssched,application/x-sqlite3");
      if (!f) return null;
      const existing = await remote.list();
      let n = f.name.replace(/\.ssched$/i, "");
      for (let i = 2; existing.includes(n); i++) n = `${f.name.replace(/\.ssched$/i, "")} ${i}`;
      await remote.importFile(n, f.bytes);
      current = n;
      return ref(n);
    },
    async exportCurrent() {
      if (!current) return false;
      const bytes = await remote.exportFile(current);
      return saveBytes(`${current}.ssched`, bytes, "application/x-sqlite3");
    },
    async remove(r) {
      if (current === r.id) {
        await remote.close();
        current = null;
      }
      await remote.remove(r.id);
    },
    async close() {
      await remote.close();
      current = null;
    },
  };
}
