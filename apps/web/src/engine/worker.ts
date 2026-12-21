/// <reference lib="webworker" />
import * as Comlink from "comlink";
import init, { listSolvers, sampleProblem, solve } from "@staffscheduler/scheduler-wasm";
import type { Problem } from "./types";

const ready = init();

/** Runs the Rust engine (WASM) off the main thread. One worker per concurrent solve. */
const api = {
  async listSolvers() {
    await ready;
    return listSolvers();
  },
  async sampleProblem() {
    await ready;
    return sampleProblem();
  },
  async solve(problem: Problem, solverId: string) {
    await ready;
    return solve(problem, solverId);
  },
};

export type WorkerApi = typeof api;
Comlink.expose(api);
