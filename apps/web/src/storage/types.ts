import type { DepartmentDoc, ScheduleRecord, ScheduleStatus } from "../engine/types";

/*
 * Store row shapes. On the web these are produced by the TypeScript store itself; the desktop
 * store (`crates/scheduler-store`) returns the same shapes. Documents inside are engine types.
 */
export interface DepartmentSummary {
  code: string;
  name: string;
  updated_at: string;
}

export interface ScheduleSummary {
  id: number;
  department: string;
  period_start: string;
  period_end: string;
  status: ScheduleStatus;
  version: number;
  name: string;
  created_at: string;
  composite: number | null;
}

export interface AuditEntry {
  id: number;
  at: string;
  department: string | null;
  action: string;
  detail: Record<string, unknown>;
}

/** Operations on the open workspace (same schema on web and desktop). */
export interface WorkspaceStore {
  listDepartments(): Promise<DepartmentSummary[]>;
  loadDepartment(code: string): Promise<DepartmentDoc>;
  saveDepartment(doc: DepartmentDoc, now: string): Promise<void>;
  deleteDepartment(code: string): Promise<void>;
  listSchedules(department: string): Promise<ScheduleSummary[]>;
  loadSchedule(id: number): Promise<ScheduleRecord>;
  saveSchedule(record: ScheduleRecord): Promise<number>;
  publish(id: number): Promise<ScheduleRecord>;
  deleteSchedule(id: number): Promise<void>;
  audit(at: string, department: string | null, action: string, detail: Record<string, unknown>): Promise<void>;
  auditLog(limit: number): Promise<AuditEntry[]>;
  appliedFiles(): Promise<string[]>;
  markApplied(fileId: string, format: string, at: string): Promise<void>;
  setting<T = unknown>(key: string): Promise<T | null>;
  setSetting(key: string, value: unknown): Promise<void>;
}

export interface WorkspaceRef {
  /** Display name (web) or file path (desktop). */
  id: string;
  label: string;
}

/** Creating, opening and exporting workspaces (platform specific). */
export interface WorkspaceHost {
  /** Workspaces available to reopen (web: browser storage; desktop: recent paths). */
  recent(): Promise<WorkspaceRef[]>;
  create(name: string): Promise<WorkspaceRef | null>;
  open(ref: WorkspaceRef): Promise<void>;
  /** Pick a `.ssched` file and open it. */
  openFile(): Promise<WorkspaceRef | null>;
  /** Download (web) or Save as (desktop). */
  exportCurrent(): Promise<boolean>;
  remove(ref: WorkspaceRef): Promise<void>;
  close(): Promise<void>;
  store: WorkspaceStore;
}
