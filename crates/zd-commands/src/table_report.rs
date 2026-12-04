//! A table's own report (Build a table plan, workstream 3c-a, decision 0117): one HTML page in the project's reports
//! folder, as the workflow report is (0068), that opens offline, emails as it is and prints. At its head the table: its
//! rows, levels, inputs and steps, and when a run last wrote it; then whether a schedule can map it and its checks, as
//! Build shows them; then each saved chart drawn by the engine as SVG from [`table_chart`], its numbers in a table under
//! it. Saved views are named only: a view can be thousands of rows. Nothing is stored: the page is the table as it
//! stands when it's written.

use std::path::{Path, PathBuf};

use serde::Serialize;
use zd_core::{Body, ObjectId};

use crate::report::{civil, reports_folder};
use crate::table_chart::{ChartView, table_chart};
use crate::table_checks::{CheckOutcome, CheckResult, table_checks};
use crate::table_ready::{ScheduleReady, table_ready};
use crate::{CommandError, Session};

/// What the report shows, worked out now.
#[derive(Debug, Clone, Serialize)]
pub struct TableReport {
    pub table: String,
    /// The project's file name, if it's saved.
    pub project: Option<String>,
    pub made_unix_ms: u64,
    pub utc_offset_minutes: i32,
    pub rows: usize,
    /// Its levels, top down.
    pub levels: Vec<String>,
    /// Its inputs and steps in a planner's words, in order.
    pub inputs: Vec<String>,
    pub steps: Vec<String>,
    /// When a run last wrote it, as the Tables list says.
    pub last_run_unix_ms: Option<u64>,
    pub ready: ScheduleReady,
    pub checks: Vec<CheckResult>,
    pub charts: Vec<ReportChart>,
    /// Its saved views, by name: not drawn (question 3 of the 3c plan).
    pub views: Vec<String>,
}

/// A saved chart worked out, or why it can't be.
#[derive(Debug, Clone, Serialize)]
pub struct ReportChart {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<ChartView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

impl Session {
    /// The report's figures for the table `table`, worked out now.
    pub fn table_report(&self, table: ObjectId, utc_offset_minutes: i32) -> Result<TableReport, CommandError> {
        let project = self.project();
        let o = project.object(table).ok_or_else(|| CommandError::Invalid(format!("no object {table}")))?;
        let Body::Table(t) = &o.body else { return Err(CommandError::Invalid(format!("{} isn't a table", o.name))) };
        let checks = if t.checks.is_empty() { Vec::new() } else { table_checks(project, table).map_err(CommandError::Invalid)? };
        let failing = checks.iter().filter(|c| c.outcome == CheckOutcome::Fails).count();
        let lookup = |id: ObjectId| project.object(id).cloned();
        let charts = t
            .charts
            .iter()
            .map(|c| match table_chart(t, c, &lookup) {
                Ok(view) => ReportChart { name: c.name.clone(), view: Some(view), refused: None },
                Err(e) => ReportChart { name: c.name.clone(), view: None, refused: Some(e) },
            })
            .collect();
        Ok(TableReport {
            table: o.name.clone(),
            project: self.file().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
            made_unix_ms: now_ms(),
            utc_offset_minutes,
            rows: t.rows(),
            levels: t.level_names(),
            inputs: t.inputs.iter().map(|i| i.kind_words().to_string()).collect(),
            steps: t.steps.iter().map(|s| s.kind_words().to_string()).collect(),
            last_run_unix_ms: crate::builtin::last_run(self.log(), table),
            ready: table_ready(t, failing),
            checks,
            charts,
            views: t.views.iter().map(|v| v.name.clone()).collect(),
        })
    }

    /// Writes the table's report as one HTML page into `folder`, or the project's reports folder beside its file:
    /// `<project> reports/<table> table report <date> <time>.html`. Returns where it went.
    pub fn write_table_report(&self, table: ObjectId, utc_offset_minutes: i32, folder: Option<&Path>) -> Result<PathBuf, CommandError> {
        let report = self.table_report(table, utc_offset_minutes)?;
        let folder = match folder {
            Some(f) => f.to_path_buf(),
            None => reports_folder(&self.file().ok_or_else(|| CommandError::Invalid("save the project first: a report goes in a folder beside it".into()))?),
        };
        std::fs::create_dir_all(&folder).map_err(|e| CommandError::Invalid(format!("can't make the reports folder {}: {e}", folder.display())))?;
        let (date, time) = civil(report.made_unix_ms, utc_offset_minutes);
        let stem = format!("{}{TABLE_REPORT}{date} {}", crate::report::file_safe(&report.table), time.replace(':', ""));
        let mut path = folder.join(format!("{stem}.html"));
        let mut n = 2;
        while path.exists() {
            path = folder.join(format!("{stem} {n}.html"));
            n += 1;
        }
        std::fs::write(&path, crate::table_report_html::page(&report)).map_err(|e| CommandError::Invalid(format!("can't write the report {}: {e}", path.display())))?;
        Ok(path)
    }
}

/// What follows a table's name in its reports' file names, so a table's reports are told from a workflow's.
pub const TABLE_REPORT: &str = " table report ";

/// A table's reports beside the project, newest first (workstream 3c-b): listed on Analyse with Open.
pub fn table_reports(project_file: &Path, table: &str) -> Vec<PathBuf> {
    crate::report::reports_named(project_file, &format!("{}{TABLE_REPORT}", crate::report::file_safe(table)))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
