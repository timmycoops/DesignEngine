//! The scheduler (decision 0100, amended 6 December: our own schedule first). S1, a thin slice end to end:
//!
//! - [`inputs`]: the three tables a schedule reads besides the reserves table: processes (a process links to a quantity
//!   field), the fleet (a unit's rate an hour on each process it does) and the calendar (operating hours a day from a
//!   date).
//! - [`tasks`]: a task is a process on a leaf, wherever the leaf has that process's quantity; the three orders link them
//!   (the process order on a leaf, down the stack, along the strip for digging).
//! - [`sequence`]: the rule-based sequencer, event driven, deterministic: a free unit takes the first task it can do in
//!   the table's order, and every placement says why it started when it did.
//! - [`calendar`] and [`periods`]: operating hours to dates, the event log, and period tables cut from it.
//!
//! Quantities come from the table and are never worked out again, so what a schedule digs adds back to the table's
//! totals by construction. No UI here, f64 throughout, the same inputs give the same schedule.

pub mod calendar;
pub mod inputs;
pub mod periods;
pub mod sequence;
pub mod tasks;

pub use calendar::{Calendar, Clock};
pub use inputs::{Fleet, Process, Rate};
pub use periods::{PeriodKind, event_log, leaf_table, period_table};
pub use sequence::{Event, Why, sequence};
pub use tasks::{Links, Plan, Task, plan_tasks};
