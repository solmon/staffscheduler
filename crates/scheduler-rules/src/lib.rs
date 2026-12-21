//! Typed rule catalog (spec 02), scope inheritance and strictness, contradiction checks, and the
//! single evaluator used by every solver backend, the independent checker and scoring.
//!
//! wasm-safe: no threads, filesystem or native code.

pub mod check;
pub mod context;
pub mod eval;
pub mod model;
pub mod resolve;
pub mod sample;

pub use check::{check, evaluate, index_schedule, totals, CheckReport, Violation};
pub use context::{Context, ContextError, HistoryEntry, Snapshot, Targets};
pub use eval::{
    eval_demand, eval_employee, eval_shift, unfilled_weight, Hit, Sink, Slot, Totals, TotalsSink,
    HARD_WEIGHT,
};
pub use model::{Category, Filter, ParamError, Rule, RuleKind, Scope, Severity, Window};
pub use resolve::{applies_to, effective_rules, shift_rules, validate_rules, RuleIssue};

#[cfg(test)]
mod tests;
