//! Typed commands for the Zovlyn Pit Design Engine.
//!
//! Every operation is a command with named inputs, typed parameters and outputs, and every run
//! leaves a serialisable record. A command reads the project through [`Inputs`] and returns a
//! changeset; the [`Session`] applies it in one step, logs the run, and does undo and redo.
//! A command reads its inputs and asks for changes: an edit is the object's next revision, in place, or, run with
//! `result` as new, a new object on a layer with the original left as it was (decision 0091); a cut makes new objects.

pub mod builtin;
mod calc_lookups;
mod calc_order;
mod calc_schedule;
mod command;
mod control;
mod note;
mod error;
mod gone;
pub mod modules;
mod registry;
pub mod report;
pub mod reserves_view;
pub mod schedule_report_html;
pub mod schedule_report_sheet;
pub mod schedule_report_xlsx;
pub mod objects_own;
pub mod row_units;
mod setup_numbers;
pub use setup_numbers::NumberView;
pub mod table_calc;
pub mod table_chart;
pub mod table_checks;
pub mod table_ready;
pub mod table_report;
pub mod table_report_html;
pub mod table_grid;
pub mod table_measures;
mod table_periods;
pub mod table_pivot;
mod report_html;
mod result_as;
mod session;
mod table_run;
pub use table_run::{PlannedRun, table_run_steps};
mod spec;
pub mod workflow;
mod workflow_run;

pub use command::{Command, Inputs, Outcome};
pub use control::{Progress, RunControl};
pub use error::CommandError;
pub use gone::{Gone, How};
pub use note::{Code, Measure, Note, Place, Severity};
pub use modules::Module;
pub use registry::Registry;
pub use result_as::ResultAs;
pub use session::{LogEntry, RunDone, RunJob, RunRecord, RunStatus, SaveJob, Session};
pub use spec::{CommandSpec, Field, FieldType};
pub use workflow_run::{StepDone, StepJob, StepOutcome, StepRun, WorkflowRecord, WorkflowRun, WorkflowStatus};
