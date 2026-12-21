import * as Comlink from "comlink";
import { invokeNative, platform } from "../platform";
import type { EngineApi } from "./api";

export type { EngineApi } from "./api";

/** Engine client plus cancellation (terminates the worker on web). */
export interface EngineClient extends EngineApi {
  cancel(): void;
}

function workerClient(): EngineClient {
  let worker: Worker | undefined;
  let remote: Comlink.Remote<EngineApi> | undefined;
  const get = () => {
    if (!remote) {
      worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
      remote = Comlink.wrap<EngineApi>(worker);
    }
    return remote;
  };
  return new Proxy({} as EngineClient, {
    get(_, prop: string) {
      if (prop === "cancel") {
        return () => {
          worker?.terminate();
          worker = undefined;
          remote = undefined;
        };
      }
      if (prop === "then") return undefined;
      return (...args: unknown[]) => {
        const r = get() as unknown as Record<string, (...a: unknown[]) => Promise<unknown>>;
        const mapped = args.map((a) => (typeof a === "function" ? Comlink.proxy(a) : a));
        return r[prop]!(...mapped);
      };
    },
  });
}

const bytes = (b: Uint8Array) => Array.from(b);
const fromBytes = (v: number[]) => new Uint8Array(v);

function nativeClient(): EngineClient {
  const n = invokeNative;
  return {
    cancel: () => undefined,
    listSolvers: () => n("list_solvers"),
    listProfiles: () => n("list_profiles"),
    sampleWorkspace: (scale) => n("sample_workspace", { scale }),
    defaultRunOptions: () => n("default_run_options"),
    defaultRepairOptions: () => n("default_repair_options"),
    generate: (snapshot, options) => n("generate", { snapshot, options }),
    repair: (snapshot, published, callout, options) => n("repair", { snapshot, published, callout, options }),
    score: (snapshot, schedule, config) => n("score", { snapshot, schedule, config }),
    whyNot: (snapshot, schedule, shift, job, employee) => n("why_not", { snapshot, schedule, shift, job, employee }),
    plan: (snapshot) => n("plan", { snapshot }),
    eligible: (snapshot, shift, job) => n("eligible", { snapshot, shift, job }),
    validateRules: (doc, on) => n("validate_rules", { doc, on }),
    parseRuleKind: (typeId, params) => n("parse_rule_kind", { typeId, params }),
    ruleParamsText: (kind) => n("rule_params_text", { kind }),
    ruleCatalog: () => n("rule_catalog", {}),
    effectiveRules: (doc, employee, on) => n("effective_rules", { doc, employee, on }),
    importWorkbook: (b, base, options) => n("import_workbook", { bytes: bytes(b), base, options }),
    importCsv: (sheet, text, base, options) => n("import_csv", { sheet, text, base, options }),
    templateXlsx: async () => fromBytes(await n<number[]>("template_xlsx")),
    departmentXlsx: async (doc) => fromBytes(await n<number[]>("department_xlsx", { doc })),
    rosterXlsx: async (doc, period, schedule, meta) => fromBytes(await n<number[]>("roster_xlsx", { doc, period, schedule, meta })),
    assignmentsCsv: (doc, period, schedule) => n("assignments_csv", { doc, period, schedule }),
    employeeIcs: (doc, period, schedule, employee, version) => n("employee_ics", { doc, period, schedule, employee, version }),
    lendFile: (doc, req, meta) => n("lend_file", { doc, req, meta }),
    applyExchangeFile: (doc, b, applied) => n("apply_exchange_file", { doc, bytes: bytes(b), applied }),
    rulePackFile: (doc, packId, version, meta) => n("rule_pack_file", { doc, packId, version, meta }),
    commitFile: (doc, period, schedule, version, meta) => n("commit_file", { doc, period, schedule, version, meta }),
    checkCommitFile: (doc, period, home, b, applied) => n("check_commit_file", { doc, period, home, bytes: bytes(b), applied }),
  };
}

let client: EngineClient | undefined;

export function engine(): EngineClient {
  client ??= platform === "desktop" ? nativeClient() : workerClient();
  return client;
}

/** Test hook: inject a mocked transport. */
export function setEngine(c: EngineClient | undefined) {
  client = c;
}
