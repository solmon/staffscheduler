/// <reference lib="webworker" />
/**
 * Web workspace store: official SQLite WASM with the OPFS "SAH pool" VFS (no COOP/COEP headers
 * needed). Applies the same SQL migrations as `crates/scheduler-store` and stores the same JSON
 * documents, so `.ssched` files move between browser and desktop.
 */
import * as Comlink from "comlink";
import sqlite3InitModule, { type Database, type SAHPoolUtil } from "@sqlite.org/sqlite-wasm";
import type { ScheduleRecord } from "../engine/types";
import type { AuditEntry, DepartmentSummary, ScheduleSummary } from "./types";

const migrations = Object.entries(
  import.meta.glob("../../../../crates/scheduler-store/migrations/*.sql", { query: "?raw", import: "default", eager: true }) as Record<string, string>,
)
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([, sql]) => sql);

const MAX_IMPORT_BYTES = 512 * 1024 * 1024;
let pool: SAHPoolUtil | undefined;
let db: Database | undefined;

async function getPool() {
  if (!pool) {
    const sqlite3 = await sqlite3InitModule();
    pool = await sqlite3.installOpfsSAHPoolVfs({ name: "ssched-pool", directory: "/staffscheduler" });
    await pool.reserveMinimumCapacity(24);
  }
  return pool;
}

const path = (name: string) => `/${name.replace(/[^\w .-]/g, "_")}.ssched`;

function need(): Database {
  if (!db) throw new Error("No workspace is open.");
  return db;
}

/** Before upgrading, keep a copy in the pool (hidden from the list) — ADR-0012. */
async function backupBeforeMigrate(d: Database, file: string) {
  const version = Number(d.selectValue("PRAGMA user_version") ?? 0);
  if (version === 0 || version >= migrations.length) return;
  const p = await getPool();
  await p.reserveMinimumCapacity(p.getFileCount() + 4);
  d.exec({ sql: "VACUUM INTO ?", bind: [`${file}.v${version}-${Date.now()}.bak`] });
}

function init(d: Database) {
  d.exec("PRAGMA foreign_keys = ON");
  const integrity = d.selectValue("PRAGMA integrity_check");
  if (integrity !== "ok") throw new Error(`Workspace failed integrity check: ${String(integrity)}`);
  const version = Number(d.selectValue("PRAGMA user_version") ?? 0);
  if (version > migrations.length) throw new Error(`Workspace schema v${version} is newer than this app supports (v${migrations.length}). Please update.`);
  for (let i = version; i < migrations.length; i++) {
    d.exec("BEGIN");
    try {
      d.exec(migrations[i]!);
      d.exec(`PRAGMA user_version = ${i + 1}`);
      d.exec("COMMIT");
    } catch (e) {
      d.exec("ROLLBACK");
      throw e;
    }
  }
}

const api = {
  async list(): Promise<string[]> {
    const p = await getPool();
    return p.getFileNames().filter((f) => f.endsWith(".ssched")).map((f) => f.slice(1, -".ssched".length));
  },
  async open(name: string): Promise<void> {
    const p = await getPool();
    db?.close();
    db = undefined;
    const d = new p.OpfsSAHPoolDb(path(name));
    try {
      await backupBeforeMigrate(d, path(name));
      init(d);
    } catch (e) {
      d.close();
      throw e;
    }
    db = d;
  },
  async close() {
    db?.close();
    db = undefined;
  },
  async importFile(name: string, bytes: Uint8Array): Promise<void> {
    if (bytes.byteLength > MAX_IMPORT_BYTES) throw new Error("File is too large.");
    const header = new TextDecoder().decode(bytes.slice(0, 15));
    if (header !== "SQLite format 3") throw new Error("This is not a workspace file.");
    const p = await getPool();
    await p.importDb(path(name), bytes);
    try {
      await api.open(name);
    } catch (e) {
      p.unlink(path(name));
      throw e;
    }
  },
  async exportFile(name: string): Promise<Uint8Array> {
    const p = await getPool();
    return p.exportFile(path(name));
  },
  async remove(name: string) {
    const p = await getPool();
    p.unlink(path(name));
  },

  // --- WorkspaceStore --------------------------------------------------------------------
  async listDepartments(): Promise<DepartmentSummary[]> {
    return need().selectObjects("SELECT code, name, updated_at FROM departments ORDER BY name") as unknown as DepartmentSummary[];
  },
  async loadDepartment(code: string) {
    const raw = need().selectValue("SELECT doc FROM departments WHERE code = ?", [code]);
    if (typeof raw !== "string") throw new Error(`Department ${code} not found.`);
    return JSON.parse(raw);
  },
  async saveDepartment(doc: { dataset: { department: { code: string; name: string } } }, now: string) {
    const d = doc.dataset.department;
    need().exec({
      sql: "INSERT INTO departments (code, name, doc, updated_at) VALUES (?, ?, ?, ?) ON CONFLICT(code) DO UPDATE SET name = excluded.name, doc = excluded.doc, updated_at = excluded.updated_at",
      bind: [d.code, d.name, JSON.stringify(doc), now],
    });
  },
  async deleteDepartment(code: string) {
    need().exec({ sql: "DELETE FROM departments WHERE code = ?", bind: [code] });
  },
  async listSchedules(department: string): Promise<ScheduleSummary[]> {
    return need().selectObjects(
      "SELECT id, department, period_start, period_end, status, version, name, created_at, composite FROM schedules WHERE department = ? ORDER BY period_start DESC, id DESC",
      [department],
    ) as unknown as ScheduleSummary[];
  },
  async loadSchedule(id: number): Promise<ScheduleRecord> {
    const raw = need().selectValue("SELECT record FROM schedules WHERE id = ?", [id]);
    if (typeof raw !== "string") throw new Error(`Schedule ${id} not found.`);
    return JSON.parse(raw);
  },
  async saveSchedule(rec: ScheduleRecord): Promise<number> {
    const d = need();
    const r = { ...rec };
    if (!r.id) {
      d.exec({
        sql: "INSERT INTO schedules (department, period_start, period_end, status, version, name, created_at, composite, record) VALUES (?, ?, ?, ?, ?, ?, ?, ?, '{}')",
        bind: [r.department, r.period.start, r.period.end, r.status, r.version, r.name, r.created_at, r.composite],
      });
      r.id = Number(d.selectValue("SELECT last_insert_rowid()"));
    }
    d.exec({
      sql: "UPDATE schedules SET department = ?, period_start = ?, period_end = ?, status = ?, version = ?, name = ?, created_at = ?, composite = ?, record = ? WHERE id = ?",
      bind: [r.department, r.period.start, r.period.end, r.status, r.version, r.name, r.created_at, r.composite, JSON.stringify(r), r.id],
    });
    return r.id;
  },
  /** Same versioning rule as the native store (FR-DOM-040). */
  async publish(id: number): Promise<ScheduleRecord> {
    const d = need();
    const rec = await api.loadSchedule(id);
    d.exec("BEGIN");
    try {
      const max = Number(d.selectValue("SELECT MAX(version) FROM schedules WHERE department = ? AND period_start = ?", [rec.department, rec.period.start]) ?? 0);
      const prev = d.selectObjects("SELECT id, record FROM schedules WHERE department = ? AND period_start = ? AND status = 'Published' AND id != ?", [rec.department, rec.period.start, id]);
      for (const p of prev) {
        const old = JSON.parse(String(p.record)) as ScheduleRecord;
        old.status = "Archived";
        d.exec({ sql: "UPDATE schedules SET status = 'Archived', record = ? WHERE id = ?", bind: [JSON.stringify(old), Number(p.id)] });
      }
      rec.status = "Published";
      rec.version = max + 1;
      d.exec({ sql: "UPDATE schedules SET status = 'Published', version = ?, record = ? WHERE id = ?", bind: [rec.version, JSON.stringify(rec), id] });
      d.exec("COMMIT");
    } catch (e) {
      d.exec("ROLLBACK");
      throw e;
    }
    return rec;
  },
  async deleteSchedule(id: number) {
    need().exec({ sql: "DELETE FROM schedules WHERE id = ?", bind: [id] });
  },
  async audit(at: string, department: string | null, action: string, detail: Record<string, unknown>) {
    need().exec({ sql: "INSERT INTO audit (at, department, action, detail) VALUES (?, ?, ?, ?)", bind: [at, department, action, JSON.stringify(detail)] });
  },
  async auditLog(limit: number): Promise<AuditEntry[]> {
    return need()
      .selectObjects("SELECT id, at, department, action, detail FROM audit ORDER BY id DESC LIMIT ?", [limit])
      .map((r) => ({ ...r, detail: JSON.parse(String(r.detail)) })) as unknown as AuditEntry[];
  },
  async appliedFiles(): Promise<string[]> {
    return need().selectValues("SELECT file_id FROM applied_files").map(String);
  },
  async markApplied(fileId: string, format: string, at: string) {
    need().exec({ sql: "INSERT OR IGNORE INTO applied_files VALUES (?, ?, ?)", bind: [fileId, format, at] });
  },
  async setting(key: string) {
    const raw = need().selectValue("SELECT value FROM settings WHERE key = ?", [key]);
    return typeof raw === "string" ? JSON.parse(raw) : null;
  },
  async setSetting(key: string, value: unknown) {
    need().exec({ sql: "INSERT INTO settings VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value", bind: [key, JSON.stringify(value)] });
  },
};

export type SqliteWorkerApi = typeof api;
Comlink.expose(api);
