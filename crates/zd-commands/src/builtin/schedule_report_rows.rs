//! A scenario's reports as their table holds them (decision 0138): a row a section, in the order the report has them, with what
//! it's by, the month its years start in, and where its pictures are taken from and in which look said on any of its rows.

use serde::Serialize;
use zd_core::Table;
use zd_sched::{ReportBy, YearStart};

use super::schedule_case_rows::cells;

pub(crate) const REPORT_COLUMNS: [&str; 6] = ["report", "section", "periods", "year starts", "view", "look"];

/// What a scenario's first report is called.
const FIRST: &str = "Mine plan";

/// A section a report may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportSection {
    Summary,
    Physicals,
    Charts,
    ByPit,
    Equipment,
    Trucks,
    Ramps,
    Costs,
    Gantt,
    Pictures,
    Cases,
    Checks,
}

impl ReportSection {
    pub const ALL: [ReportSection; 12] = [
        ReportSection::Summary,
        ReportSection::Physicals,
        ReportSection::Charts,
        ReportSection::ByPit,
        ReportSection::Equipment,
        ReportSection::Trucks,
        ReportSection::Ramps,
        ReportSection::Costs,
        ReportSection::Gantt,
        ReportSection::Pictures,
        ReportSection::Cases,
        ReportSection::Checks,
    ];

    /// As its row says it.
    pub fn words(self) -> &'static str {
        match self {
            ReportSection::Summary => "Summary",
            ReportSection::Physicals => "Physicals",
            ReportSection::Charts => "Charts",
            ReportSection::ByPit => "By pit",
            ReportSection::Equipment => "Equipment",
            ReportSection::Trucks => "Trucks",
            ReportSection::Ramps => "Ramps",
            ReportSection::Costs => "Costs",
            ReportSection::Gantt => "Gantt",
            ReportSection::Pictures => "Pit pictures",
            ReportSection::Cases => "Cases",
            ReportSection::Checks => "Checks",
        }
    }

    /// As a report heads it: by pit goes by the name of the level it's at, in lower case.
    pub fn heading(self, pits_by: &str) -> String {
        match self {
            ReportSection::ByPit => format!("By {pits_by}"),
            _ => self.words().into(),
        }
    }

    fn read(words: &str) -> Option<ReportSection> {
        ReportSection::ALL.into_iter().find(|s| s.words().eq_ignore_ascii_case(words))
    }

    /// Whether a new report has it: all but the pit pictures and the cases, which take the longest and say the least on their own.
    fn at_first(self) -> bool {
        !matches!(self, ReportSection::Pictures | ReportSection::Cases)
    }
}

/// A report: its name, its sections in order, and what it's by.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportRows {
    pub name: String,
    pub sections: Vec<ReportSection>,
    pub by: ReportBy,
    pub year: YearStart,
    /// Where its pictures of the pit are taken from, as the app writes it; empty is the whole pit.
    pub view: String,
    /// The saved look its pictures have the solids in (decision 0140); empty is plain, with what's being dug in its digger's colour.
    pub look: String,
}

impl ReportRows {
    /// The report a scenario starts with, and has the figures of while it has none of its own.
    pub fn first() -> ReportRows {
        ReportRows { name: FIRST.into(), sections: ReportSection::ALL.into_iter().filter(|s| s.at_first()).collect(), by: ReportBy::default(), year: YearStart::default(), view: String::new(), look: String::new() }
    }
}

/// The rows a new reports table is made with.
pub(crate) fn first_rows() -> Vec<Vec<&'static str>> {
    let first = ReportRows::first();
    first.sections.iter().enumerate().map(|(k, s)| vec![FIRST, s.words(), if k == 0 { first.by.words() } else { "" }, if k == 0 { first.year.words() } else { "" }, "", ""]).collect()
}

/// The reports of a table, in the order they first come. A row with no section only says what its report is by.
pub(crate) fn reports_from_table(t: &Table) -> Result<Vec<ReportRows>, String> {
    let mut out: Vec<(ReportRows, [bool; 4])> = Vec::new();
    for (r, row) in cells(t, &REPORT_COLUMNS).into_iter().enumerate().filter(|(_, row)| row.iter().any(|w| !w.is_empty())) {
        let [name, section, by, year, view, look] = row.try_into().expect("a cell a column");
        let n = r + 1;
        if name.is_empty() {
            return Err(format!("reports row {n} doesn't say its report"));
        }
        let at = out.iter().position(|(x, _)| x.name.eq_ignore_ascii_case(&name)).unwrap_or_else(|| {
            out.push((ReportRows { name, sections: Vec::new(), by: ReportBy::default(), year: YearStart::default(), view: String::new(), look: String::new() }, [false; 4]));
            out.len() - 1
        });
        let (report, said) = &mut out[at];
        if !section.is_empty() {
            let all = || ReportSection::ALL.map(ReportSection::words).join(", ");
            let s = ReportSection::read(&section).ok_or_else(|| format!("reports row {n}: a report has no section {section:?}: {}", all()))?;
            if report.sections.contains(&s) {
                return Err(format!("reports row {n}: {} has {} already", report.name, s.words()));
            }
            report.sections.push(s);
        }
        if !by.is_empty() {
            let read = ReportBy::read(&by).ok_or_else(|| format!("reports row {n}: a report isn't by {by:?}: {}", ReportBy::ALL.map(ReportBy::words).join(", ")))?;
            if said[0] && read != report.by {
                return Err(format!("reports row {n}: {} is by {} above, and a report is by one", report.name, report.by.words()));
            }
            (report.by, said[0]) = (read, true);
        }
        if !year.is_empty() {
            let read = YearStart::read(&year).ok_or_else(|| format!("reports row {n}: a year starts in January or July, not {year:?}"))?;
            if said[1] && read != report.year {
                return Err(format!("reports row {n}: {}'s year starts in {} above", report.name, report.year.words()));
            }
            (report.year, said[1]) = (read, true);
        }
        if !view.is_empty() {
            if said[2] && view != report.view {
                return Err(format!("reports row {n}: {}'s pictures are taken from another view above", report.name));
            }
            (report.view, said[2]) = (view, true);
        }
        if !look.is_empty() {
            if said[3] && !look.eq_ignore_ascii_case(&report.look) {
                return Err(format!("reports row {n}: {}'s pictures are in the look {} above, and a report's are in one", report.name, report.look));
            }
            if !said[3] {
                (report.look, said[3]) = (look, true);
            }
        }
    }
    Ok(out.into_iter().map(|(report, _)| report).collect())
}
