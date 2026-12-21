import type {
  AppliedExchange, Callout, Capabilities, CommitCheck, DepartmentDoc, EligibleEntry, EnvelopeMeta, Explanation,
  ImportOptions, ImportPreview, LendRequest, Period, Plan, Profile, Progress, PublishMeta, RepairOptions, RuleIssue,
  RuleKind, RuleType, RunOptions, RunResult, SampleWorkspace, Schedule, Scorecard, ScoringConfig, Snapshot,
} from "./types";

/**
 * The engine API: identical on web (WASM in a worker) and desktop (Tauri commands). Mirrors
 * `crates/scheduler-wasm/src/lib.rs` and `apps/desktop/src-tauri/src/main.rs` — add calls in all three.
 */
export interface EngineApi {
  listSolvers(): Promise<Capabilities[]>;
  listProfiles(): Promise<Profile[]>;
  sampleWorkspace(scale?: number): Promise<SampleWorkspace>;
  defaultRunOptions(): Promise<RunOptions>;
  defaultRepairOptions(): Promise<RepairOptions>;
  generate(snapshot: Snapshot, options: RunOptions, onProgress?: (p: Progress) => void): Promise<RunResult>;
  repair(snapshot: Snapshot, published: Schedule, callout: Callout, options: RepairOptions): Promise<RunResult>;
  score(snapshot: Snapshot, schedule: Schedule, config?: ScoringConfig): Promise<Scorecard>;
  whyNot(snapshot: Snapshot, schedule: Schedule, shift: number, job: number, employee: number): Promise<Explanation | null>;
  plan(snapshot: Snapshot): Promise<Plan>;
  eligible(snapshot: Snapshot, shift: number, job: number): Promise<EligibleEntry[]>;
  validateRules(doc: DepartmentDoc, on: string): Promise<RuleIssue[]>;
  parseRuleKind(typeId: string, params: string): Promise<RuleKind>;
  ruleParamsText(kind: RuleKind): Promise<string>;
  ruleCatalog(): Promise<RuleType[]>;
  effectiveRules(doc: DepartmentDoc, employee: number, on: string): Promise<string[]>;
  importWorkbook(bytes: Uint8Array, base: DepartmentDoc, options: ImportOptions): Promise<ImportPreview>;
  importCsv(sheet: string, text: string, base: DepartmentDoc, options: ImportOptions): Promise<ImportPreview>;
  templateXlsx(): Promise<Uint8Array>;
  departmentXlsx(doc: DepartmentDoc): Promise<Uint8Array>;
  rosterXlsx(doc: DepartmentDoc, period: Period, schedule: Schedule, meta: PublishMeta): Promise<Uint8Array>;
  assignmentsCsv(doc: DepartmentDoc, period: Period, schedule: Schedule): Promise<string>;
  employeeIcs(doc: DepartmentDoc, period: Period, schedule: Schedule, employee: number, version: number): Promise<string>;
  lendFile(doc: DepartmentDoc, req: LendRequest, meta: EnvelopeMeta): Promise<string>;
  applyExchangeFile(doc: DepartmentDoc, bytes: Uint8Array, applied: string[]): Promise<AppliedExchange>;
  rulePackFile(doc: DepartmentDoc, packId: string, version: number, meta: EnvelopeMeta): Promise<string>;
  commitFile(doc: DepartmentDoc, period: Period, schedule: Schedule, version: number, meta: EnvelopeMeta): Promise<string>;
  checkCommitFile(doc: DepartmentDoc, period: Period, home: Schedule, bytes: Uint8Array, applied: string[]): Promise<CommitCheck>;
}
