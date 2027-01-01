//! What the Report sheet in the app shows and makes (decision 0138, RP4): a scenario's reports, each as its page or its workbook
//! before it's made, and the files made of it. All of it is worked out off the session, which goes on meanwhile.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use zd_core::{ObjectId, Project};
use zd_sched::{ReportBy, YearStart};

use crate::builtin::{PictureAt, ReportAsk, ReportRows, ReportSection, ScheduleReportView, SetupCache, pits_by, reporting_rows, schedule_ran_at, schedule_report, schedule_report_days, schedule_reports, scheduled_levels};
use crate::report::{file_safe, now_ms, reports_folder, reports_named, write_report_file};
use crate::schedule_report_html::{PageMade, page};
use crate::{CommandError, Session};

/// What a scenario's reports are made from: the project as it stood, its file, and when its run was made.
pub struct ReportFrom {
    schedule: ObjectId,
    setups: Arc<SetupCache>,
    project: Arc<Project>,
    file: Option<PathBuf>,
    ran_unix_ms: Option<u64>,
}

impl Session {
    pub fn schedule_report_from(&self, schedule: ObjectId) -> ReportFrom {
        ReportFrom { schedule, setups: self.shared_setups(), project: self.shared(), file: self.file(), ran_unix_ms: schedule_ran_at(self.project(), self.log(), schedule) }
    }
}

/// A report as the sheet lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportListed {
    pub name: String,
    /// Its sections, in order.
    pub sections: Vec<&'static str>,
    pub by: &'static str,
    pub year_starts: &'static str,
    /// Where its pictures of the pit are taken from; empty is the whole pit.
    pub view: String,
    /// The saved look they're in; empty is plain, with what's being dug in its digger's colour.
    pub look: String,
}

/// A scenario's reports, and what one may have.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportsListed {
    /// Whether they're the scenario's own, or the one it has the figures of until it has any.
    pub own: bool,
    pub reports: Vec<ReportListed>,
    pub sections: Vec<&'static str>,
    /// What the section by pit is headed: `By strip` where the table's top level is a strip.
    pub by_pit: String,
    pub by: Vec<&'static str>,
    pub years: Vec<&'static str>,
}

/// A report as it would be made now, as its page or its workbook's sheets.
#[derive(Debug, Clone, Serialize)]
pub struct ReportPreview<T> {
    pub made: T,
    /// The sections asked for that aren't in it, and why.
    pub left_out: Vec<NotThere>,
    /// What has changed since the run, so what to run again for.
    pub changed: Vec<String>,
    /// The colours names were given this time, for the project to keep (0140).
    #[serde(skip)]
    pub settled: crate::builtin::Settled,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotThere {
    pub section: &'static str,
    pub why: String,
}

/// A scenario's reports as the sheet lists them.
pub fn schedule_reports_listed(project: &Project, schedule: ObjectId) -> Result<ReportsListed, String> {
    let mut reports = schedule_reports(project, schedule)?;
    let own = !reports.is_empty();
    if !own {
        reports.push(ReportRows::first());
    }
    let levels = scheduled_levels(project, schedule);
    // Shifts, days and weeks where it's reported by them, or a report is already.
    let ticked = reporting_rows(project, schedule).0;
    let by = ReportBy::ALL.into_iter().filter(|b| b.short().is_none_or(|g| ticked.iter().any(|r| r.grain == g)) || reports.iter().any(|r| r.by == *b));
    let by = by.map(ReportBy::words).collect();
    let listed = |r: ReportRows| ReportListed { sections: r.sections.iter().map(|s| s.words()).collect(), by: r.by.words(), year_starts: r.year.words(), view: r.view, look: r.look, name: r.name };
    Ok(ReportsListed {
        own,
        reports: reports.into_iter().map(listed).collect(),
        sections: ReportSection::ALL.map(ReportSection::words).to_vec(),
        by_pit: ReportSection::ByPit.heading(&pits_by(&levels)),
        by,
        years: [YearStart::January, YearStart::July].map(YearStart::words).to_vec(),
    })
}

/// The files made of a scenario's report beside a project, its pages and workbooks, newest first.
pub fn schedule_report_files(project_file: &Path, scenario: &str, report: &str) -> Vec<PathBuf> {
    reports_named(project_file, &format!("{} ", file_safe(&format!("{scenario} {report}"))), &["html", "xlsx"])
}

impl<T> ReportPreview<T> {
    pub(crate) fn of(view: &ScheduleReportView, made: T) -> Self {
        ReportPreview {
            made,
            left_out: view.left_out.iter().map(|l| NotThere { section: l.section.words(), why: l.why.clone() }).collect(),
            changed: view.changed.iter().map(|c| c.said.clone()).collect(),
            settled: view.colours.settled.clone(),
        }
    }
}

impl ReportFrom {
    pub(crate) fn setups(&self) -> &SetupCache {
        &self.setups
    }

    pub(crate) fn project(&self) -> &Project {
        &self.project
    }

    pub(crate) fn schedule(&self) -> ObjectId {
        self.schedule
    }

    /// A report's figures, and what a page or a workbook says of itself beside them.
    pub(crate) fn made(&self, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<(ScheduleReportView, PageMade), CommandError> {
        let view = schedule_report(&self.setups, &self.project, self.schedule, ask).map_err(CommandError::Invalid)?;
        let made = PageMade {
            project: self.file.as_deref().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
            ran_unix_ms: self.ran_unix_ms,
            made_unix_ms: now_ms(),
            utc_offset_minutes,
            pictures: ask.pictures.clone(),
        };
        Ok((view, made))
    }

    /// The days it wants pictures of the pit at.
    pub fn days(&self, ask: &ReportAsk) -> Result<Vec<PictureAt>, CommandError> {
        schedule_report_days(&self.setups, &self.project, self.schedule, ask).map_err(CommandError::Invalid)
    }

    /// The report as its page: what the file would have.
    pub fn page(&self, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<ReportPreview<String>, CommandError> {
        let (view, made) = self.made(ask, utc_offset_minutes)?;
        Ok(ReportPreview::of(&view, page(&view, &made)))
    }

    /// Writes the report as a page into `folder`, or the project's reports folder beside its file.
    pub fn write_page(&self, ask: &ReportAsk, utc_offset_minutes: i32, folder: Option<&Path>) -> Result<PathBuf, CommandError> {
        let (view, made) = self.made(ask, utc_offset_minutes)?;
        self.write_file(&view, &made, folder, "html", page(&view, &made).as_bytes())
    }

    pub(crate) fn write_file(&self, view: &ScheduleReportView, made: &PageMade, folder: Option<&Path>, kind: &str, contents: &[u8]) -> Result<PathBuf, CommandError> {
        let folder = folder.map(Path::to_path_buf).or_else(|| self.file.as_deref().map(reports_folder));
        write_report_file(folder, &file_safe(&format!("{} {}", view.scenario, view.report)), (made.made_unix_ms, made.utc_offset_minutes), kind, contents)
    }
}
