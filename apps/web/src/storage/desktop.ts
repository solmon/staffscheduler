import { invokeNative as n } from "../platform";
import type { WorkspaceHost, WorkspaceRef, WorkspaceStore } from "./types";

const RECENT_KEY = "staffscheduler.recentWorkspaces";

const recentPaths = (): string[] => {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string").slice(0, 8) : [];
  } catch {
    return [];
  }
};
const remember = (p: string) => localStorage.setItem(RECENT_KEY, JSON.stringify([p, ...recentPaths().filter((x) => x !== p)].slice(0, 8)));
const ref = (p: string): WorkspaceRef => ({ id: p, label: p.split(/[\\/]/).pop() ?? p });

/** Desktop host: `.ssched` files at user-chosen paths (FR-WS-003), via native commands. */
export function desktopHost(): WorkspaceHost {
  const store: WorkspaceStore = {
    listDepartments: () => n("ws_list_departments"),
    loadDepartment: (code) => n("ws_load_department", { code }),
    saveDepartment: (doc, now) => n("ws_save_department", { doc, now }),
    deleteDepartment: (code) => n("ws_delete_department", { code }),
    listSchedules: (department) => n("ws_list_schedules", { department }),
    loadSchedule: (id) => n("ws_load_schedule", { id }),
    saveSchedule: (record) => n("ws_save_schedule", { record }),
    publish: (id) => n("ws_publish", { id }),
    deleteSchedule: (id) => n("ws_delete_schedule", { id }),
    audit: (at, department, action, detail) => n("ws_audit", { at, department, action, detail }),
    auditLog: (limit) => n("ws_audit_log", { limit }),
    appliedFiles: () => n("ws_applied_files"),
    markApplied: (fileId, format, at) => n("ws_mark_applied", { fileId, format, at }),
    setting: (key) => n("ws_setting", { key }),
    setSetting: (key, value) => n("ws_set_setting", { key, value }),
  };
  return {
    store,
    async recent() {
      return recentPaths().map(ref);
    },
    async create() {
      const p = await n<string | null>("ws_create");
      if (!p) return null;
      remember(p);
      return ref(p);
    },
    async open(r) {
      await n("ws_open_path", { path: r.id });
      remember(r.id);
    },
    async openFile() {
      const p = await n<string | null>("ws_open");
      if (!p) return null;
      remember(p);
      return ref(p);
    },
    async exportCurrent() {
      return (await n<string | null>("ws_save_as")) !== null;
    },
    async remove(r) {
      localStorage.setItem(RECENT_KEY, JSON.stringify(recentPaths().filter((x) => x !== r.id)));
    },
    async close() {},
  };
}
