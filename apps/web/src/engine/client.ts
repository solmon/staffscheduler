import * as Comlink from "comlink";
import { invokeNative, platform } from "../platform";
import type { Capabilities, Problem, SolveResult } from "./types";
import type { WorkerApi } from "./worker";

/** One engine interface, two transports: WASM workers (web) or native Tauri commands (desktop). */
export interface EngineClient {
  listSolvers(): Promise<Capabilities[]>;
  sampleProblem(): Promise<Problem>;
  solve(problem: Problem, solverId: string): Promise<SolveResult>;
}

function workerClient(): EngineClient {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  return Comlink.wrap<WorkerApi>(worker);
}

function nativeClient(): EngineClient {
  return {
    listSolvers: () => invokeNative("list_solvers"),
    sampleProblem: () => invokeNative("sample_problem"),
    solve: (problem, solverId) => invokeNative("solve", { problem, solverId }),
  };
}

let client: EngineClient | undefined;

export function engine(): EngineClient {
  client ??= platform === "desktop" ? nativeClient() : workerClient();
  return client;
}
