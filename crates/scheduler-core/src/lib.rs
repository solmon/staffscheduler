//! Domain model for the staff scheduler (spec 01).
//!
//! Compiled natively (engine, store, desktop) and to `wasm32-unknown-unknown` (browser engine
//! workers). Do not add dependencies that need threads, the filesystem, or native code.
//!
//! Types that cross into TypeScript derive `Tsify` under the `wasm` feature so `apps/web` gets
//! generated definitions. `chrono` values serialize as ISO strings and are typed `string` in TS.

#[macro_use]
mod macros;

pub mod calendar;
pub mod eligibility;
pub mod model;
pub mod sample;
pub mod schedule;

pub use calendar::{expand_shifts, CalendarError, ShiftInstance};
pub use eligibility::{eligibility, Ineligible};
pub use model::*;
pub use schedule::*;
