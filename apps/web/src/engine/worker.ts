/// <reference lib="webworker" />
import * as Comlink from "comlink";
import init, * as w from "@staffscheduler/scheduler-wasm";
import type { EngineApi } from "./api";

const ready = init();

/** Runs the Rust engine (WASM) off the main thread. */
const api: EngineApi = {
  listSolvers: async () => (await ready, w.listSolvers()),
  listProfiles: async () => (await ready, w.listProfiles()),
  sampleWorkspace: async (scale) => (await ready, w.sampleWorkspace(scale)),
  defaultRunOptions: async () => (await ready, w.defaultRunOptions()),
  defaultRepairOptions: async () => (await ready, w.defaultRepairOptions()),
  generate: async (snapshot, options, onProgress) => {
    await ready;
    // Throttle progress messages; the solver calls back every 512 iterations.
    let last = 0;
    return w.generate(snapshot, options, (p) => {
      const now = Date.now();
      if (onProgress && now - last > 150) {
        last = now;
        void onProgress(p);
      }
      return true;
    });
  },
  repair: async (s, p, c, o) => (await ready, w.repair(s, p, c, o)),
  score: async (s, sch, cfg) => (await ready, w.score(s, sch, cfg)),
  whyNot: async (s, sch, shift, job, emp) => (await ready, w.whyNot(s, sch, shift, job, emp)),
  plan: async (s) => (await ready, w.plan(s)),
  eligible: async (s, shift, job) => (await ready, w.eligible(s, shift, job)),
  validateRules: async (d, on) => (await ready, w.validateRules(d, on)),
  parseRuleKind: async (t, p) => (await ready, w.parseRuleKind(t, p)),
  ruleParamsText: async (k) => (await ready, w.ruleParamsText(k)),
  ruleCatalog: async () => (await ready, w.ruleCatalog()),
  effectiveRules: async (d, e, on) => (await ready, w.effectiveRules(d, e, on)),
  importWorkbook: async (b, d, o) => (await ready, w.importWorkbook(b, d, o)),
  importCsv: async (sheet, text, d, o) => (await ready, w.importCsv(sheet, text, d, o)),
  templateXlsx: async () => (await ready, w.templateXlsx()),
  departmentXlsx: async (d) => (await ready, w.departmentXlsx(d)),
  rosterXlsx: async (d, p, s, m) => (await ready, w.rosterXlsx(d, p, s, m)),
  assignmentsCsv: async (d, p, s) => (await ready, w.assignmentsCsv(d, p, s)),
  employeeIcs: async (d, p, s, e, v) => (await ready, w.employeeIcs(d, p, s, e, v)),
  lendFile: async (d, r, m) => (await ready, w.lendFile(d, r, m)),
  applyExchangeFile: async (d, b, a) => (await ready, w.applyExchangeFile(d, b, a)),
  rulePackFile: async (d, id, v, m) => (await ready, w.rulePackFile(d, id, v, m)),
  commitFile: async (d, p, s, v, m) => (await ready, w.commitFile(d, p, s, v, m)),
  checkCommitFile: async (d, p, h, b, a) => (await ready, w.checkCommitFile(d, p, h, b, a)),
};

Comlink.expose(api);
