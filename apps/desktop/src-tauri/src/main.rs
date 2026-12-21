// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Desktop shell. Commands mirror the web engine client API (apps/web/src/engine) so the React
//! app calls the same interface on both platforms. Commands stay thin: no business logic here.

use scheduler_core::{Problem, Schedule};
use scheduler_engine::{check, Capabilities, Registry};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SolveResult {
    solver_id: String,
    schedule: Schedule,
    hard_violations: usize,
}

#[tauri::command]
fn list_solvers() -> Vec<Capabilities> {
    Registry::default().list()
}

#[tauri::command]
fn sample_problem() -> Problem {
    scheduler_core::sample::demo_problem()
}

/// Runs on Tauri's async runtime thread pool, off the UI thread.
#[tauri::command(async)]
fn solve(problem: Problem, solver_id: String) -> Result<SolveResult, String> {
    let registry = Registry::default();
    let solver = registry.get(&solver_id).map_err(|e| e.to_string())?;
    let schedule = solver.solve(&problem).map_err(|e| e.to_string())?;
    let hard_violations = check(&problem, &schedule).len();
    Ok(SolveResult {
        solver_id: solver.capabilities().id,
        schedule,
        hard_violations,
    })
}

fn main() -> anyhow::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_solvers,
            sample_problem,
            solve
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
