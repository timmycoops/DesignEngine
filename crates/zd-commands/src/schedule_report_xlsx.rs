//! A scenario's report as an Excel workbook (decision 0138, RP3): what [`schedule_report`] worked out, as numbers at full
//! precision, with its sums, ratios and weighted totals as live formulas. Each formula has the engine's own figure stored with it,
//! so a reader that doesn't recalculate shows the same.
//!
//! Every sheet of periods is laid out the one way, so a site's own workbook can link to it: labels in row 3, dates in 4 and 5,
//! years in 6, and the first figure in C8.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rust_xlsxwriter::{Chart, ChartFormat, ChartLegendPosition, ChartLine, ChartSolidFill, ChartType, Color, Format, FormatAlign, FormatBorder, Formula, Image, Table, TableColumn, TableStyle, Workbook, Worksheet, XlsxError};
use serde::Serialize;
use zd_core::ObjectId;

use crate::builtin::{COAL, GanttBar, PRODUCT, PictureAt, PicturesTaken, RampFigures, ReportAsk, ReportCases, ReportCheck, ReportGantt, ReportRow, ReportSection, ReportSheet, ReportTasks, RowMade, RowsOf, ScheduleReportView, SheetOf, WASTE, schedule_report_tasks};
use crate::schedule_report_html::{COALS, GREY, PRODUCTS, PageMade, RATIO_MOST, WASTES, capital, case_said, day, dug_by, is_amount, is_figure, list, months_words, most_standing, no_way_out_words, part_colours, places_of, steepness_words, thousands, unit_words, when};
use crate::report_html::fixed;
use crate::schedule_report_sheet::{ReportFrom, ReportPreview};
use crate::{CommandError, Session};

/// The rows a sheet of Excel holds.
pub const EXCEL_ROWS: usize = 1_048_576;

/// Rows of a sheet as Excel numbers them, from 1.
const LABELS: u32 = 3;
const FROM: u32 = 4;
const TO: u32 = 5;
const YEARS: u32 = 6;
const FIRST: u32 = 8;
/// The first column of figures, C, counted from 0 as the library does.
const C: u16 = 2;
/// The row the tasks' headings are in.
const TASK_HEADS: u32 = 4;

const A3: u8 = 8;

impl Session {
    /// A scenario's report as a workbook, not written anywhere.
    pub fn schedule_report_workbook(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<Vec<u8>, CommandError> {
        self.schedule_report_workbook_in(schedule, ask, utc_offset_minutes, EXCEL_ROWS)
    }

    /// The same with a sheet holding fewer rows than Excel's, so a test can fill one.
    #[doc(hidden)]
    pub fn schedule_report_workbook_in(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32, rows_a_sheet: usize) -> Result<Vec<u8>, CommandError> {
        self.schedule_report_from(schedule).report_and_workbook(ask, utc_offset_minutes, rows_a_sheet).map(|(.., book)| book)
    }

    /// Writes a scenario's report as a workbook into `folder`, or the project's reports folder beside its file, as
    /// `<scenario> <report> <date> <time>.xlsx`, never over another. Returns where it went.
    pub fn write_schedule_workbook(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32, folder: Option<&Path>) -> Result<PathBuf, CommandError> {
        self.schedule_report_from(schedule).write_workbook(ask, utc_offset_minutes, folder)
    }
}

impl ReportFrom {
    /// Writes the report as a workbook into `folder`, or the project's reports folder beside its file.
    pub fn write_workbook(&self, ask: &ReportAsk, utc_offset_minutes: i32, folder: Option<&Path>) -> Result<PathBuf, CommandError> {
        let (view, made, book) = self.report_and_workbook(ask, utc_offset_minutes, EXCEL_ROWS)?;
        self.write_file(&view, &made, folder, "xlsx", &book)
    }

    /// The workbook's sheets as a preview shows them, the first `rows` of each: the cells the file has, kept as they're written.
    pub fn workbook_sheets(&self, ask: &ReportAsk, utc_offset_minutes: i32, rows: u32) -> Result<ReportPreview<Vec<BookSheet>>, CommandError> {
        let (view, made, tasks) = self.for_workbook(ask, utc_offset_minutes)?;
        workbook(&view, &tasks, &made, EXCEL_ROWS, Some(rows)).map(|(_, sheets)| ReportPreview::of(&view, sheets)).map_err(|e| no_workbook(&e))
    }

    fn for_workbook(&self, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<(ScheduleReportView, PageMade, ReportTasks), CommandError> {
        // Neither waits on the other, and each reads every task.
        std::thread::scope(|both| {
            let tasks = both.spawn(|| schedule_report_tasks(self.setups(), self.project(), self.schedule()));
            let figures = self.made(ask, utc_offset_minutes);
            let tasks = tasks.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            let (view, made) = figures?;
            Ok((view, made, tasks.map_err(CommandError::Invalid)?))
        })
    }

    fn report_and_workbook(&self, ask: &ReportAsk, utc_offset_minutes: i32, rows_a_sheet: usize) -> Result<(ScheduleReportView, PageMade, Vec<u8>), CommandError> {
        let (view, made, tasks) = self.for_workbook(ask, utc_offset_minutes)?;
        let book = workbook(&view, &tasks, &made, rows_a_sheet, None).and_then(|(mut book, _)| book.save_to_buffer()).map_err(|e| no_workbook(&e))?;
        Ok((view, made, book))
    }
}

fn no_workbook(e: &XlsxError) -> CommandError {
    CommandError::Invalid(format!("can't make the workbook: {e}"))
}

/// A sheet of the workbook as a preview shows it.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BookSheet {
    pub name: String,
    /// The rows it has in the file, however few are here.
    pub rows: u32,
    /// Each column's width, in Excel's characters.
    pub widths: Vec<f64>,
    pub cells: Vec<BookCell>,
    /// What Excel draws on it, by title.
    pub charts: Vec<String>,
    /// The report's pictures on it.
    pub pictures: Vec<BookPicture>,
}

/// One of the report's pictures, by its place among them: the cell its corner is at, how wide it is in pixels and the rows it covers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BookPicture {
    pub which: usize,
    pub row: u32,
    pub column: u16,
    pub wide: f64,
    pub rows: u32,
}

/// A cell, its row from 1 and its column from 0.
#[derive(Debug, Clone, Serialize)]
pub struct BookCell {
    pub row: u32,
    pub column: u16,
    /// As Excel shows it.
    pub shown: String,
    /// What's in it where that isn't what's shown: its formula, or its number to the last digit.
    pub holds: Option<String>,
    pub look: &'static str,
    pub right: bool,
    /// The colour it's filled with where that's a legend's: `#rrggbb`.
    pub fill: Option<String>,
}

/// How a number is shown.
#[derive(Clone, Copy)]
enum Shows {
    AsItIs,
    Places(usize),
    Day,
    Stamp,
}

/// How a cell looks, in the file and in a preview of it.
#[derive(Clone)]
struct Look {
    /// None is Excel's own.
    format: Option<Format>,
    tone: &'static str,
    right: bool,
    shows: Shows,
    /// Its fill where that's a legend's colour, for the preview: `#rrggbb`.
    fill: Option<String>,
}

impl Look {
    fn new(tone: &'static str, format: Format) -> Look {
        Look { format: Some(format), tone, right: false, shows: Shows::AsItIs, fill: None }
    }

    fn with(self, change: impl FnOnce(Format) -> Format) -> Look {
        Look { format: Some(change(self.format.unwrap_or_default())), ..self }
    }

    fn right(self) -> Look {
        Look { right: true, ..self.with(|f| f.set_align(FormatAlign::Right)) }
    }

    fn bold(self) -> Look {
        Look { tone: "bold", ..self.with(Format::set_bold) }
    }

    /// Filled with a colour, paled so the figure on it reads.
    fn filled(self, colour: [u8; 3]) -> Look {
        let [r, g, b] = colour.map(|c| 255 - ((255 - u32::from(c)) * 11 + 10) / 20);
        let rgb = r << 16 | g << 8 | b;
        Look { fill: Some(format!("#{rgb:06x}")), ..self.with(|f| f.set_background_color(Color::RGB(rgb))) }
    }

    fn places(self, places: usize) -> Look {
        Look { shows: Shows::Places(places), ..self.with(|f| f.set_num_format(number_format(places))) }
    }

    fn dated(self, shows: Shows, format: &str) -> Look {
        Look { shows, ..self.with(|f| f.set_num_format(format)) }
    }

    /// A number as Excel shows it.
    fn number(&self, v: f64) -> String {
        let at = |as_it_is: &str| {
            let first = chrono::NaiveDate::from_ymd_opt(1899, 12, 30).expect("a day").and_time(chrono::NaiveTime::MIN);
            (first + chrono::Duration::seconds((v * 86_400.0).round() as i64)).format(as_it_is).to_string()
        };
        match self.shows {
            Shows::AsItIs => v.to_string(),
            Shows::Places(n) => fixed(v, n),
            Shows::Day => at("%-d %b %y"),
            Shows::Stamp => at("%Y-%m-%d %H:%M"),
        }
    }
}

/// A sheet as it's written, with what a preview shows of it kept beside by the same calls.
struct Page<'a> {
    ws: &'a mut Worksheet,
    kept: BookSheet,
    /// The rows a preview keeps; none is the file itself, with nothing kept.
    upto: Option<u32>,
}

impl Page<'_> {
    fn new(ws: &mut Worksheet, upto: Option<u32>) -> Page<'_> {
        Page { ws, kept: BookSheet::default(), upto }
    }

    fn keep(&mut self, row: u32, column: u16, look: &Look, number: bool, what: impl FnOnce() -> (String, Option<String>)) {
        let Some(upto) = self.upto else { return };
        self.kept.rows = self.kept.rows.max(row);
        if row <= upto {
            let (shown, holds) = what();
            let holds = holds.filter(|h| *h != shown);
            if !shown.is_empty() || holds.is_some() || look.tone == "group" {
                self.kept.cells.push(BookCell { row, column, shown, holds, look: look.tone, right: number || look.right, fill: look.fill.clone() });
            }
        }
    }

    fn widths(&mut self, from: u16, to: u16, width: f64) -> Result<(), XlsxError> {
        self.ws.set_column_range_width(from, to, width)?;
        let each = &mut self.kept.widths;
        each.resize(each.len().max(usize::from(to) + 1), 9.0);
        each[usize::from(from)..=usize::from(to)].fill(width);
        Ok(())
    }
}

/// How the cells of a workbook look.
struct Looks {
    title: Look,
    mut_: Look,
    warn: Look,
    head: Look,
    head_right: Look,
    date: Look,
    stamp: Look,
    group: Look,
    bar: Look,
    bold: Look,
    text: Look,
}

impl Looks {
    fn new() -> Looks {
        let head = Look::new("head", Format::new().set_bold().set_border_bottom(FormatBorder::Thin).set_border_bottom_color(Color::RGB(0xa9adb8)));
        let mut_ = Look::new("quiet", Format::new().set_font_color(Color::RGB(0x5d6570)));
        let text = Look { format: None, tone: "text", right: false, shows: Shows::AsItIs, fill: None };
        Looks {
            title: Look::new("title", Format::new().set_bold().set_font_size(16)),
            warn: Look::new("warn", Format::new().set_bold().set_font_color(Color::RGB(0x8a5200))),
            head_right: head.clone().right(),
            head,
            date: mut_.clone().right().dated(Shows::Day, "d mmm yy"),
            mut_,
            stamp: text.clone().dated(Shows::Stamp, "yyyy-mm-dd hh:mm"),
            group: Look::new("group", Format::new().set_bold().set_background_color(Color::RGB(0xeef0f4))),
            bar: Look::new("bar", Format::new().set_background_color(Color::RGB(0xbdd8f7))).places(1),
            bold: text.clone().bold(),
            text,
        }
    }
}

/// `C`, `AA`, of a column counted from 0.
fn column(c: u16) -> String {
    let (over, last) = (c / 26, char::from(b'A' + (c % 26) as u8));
    if over == 0 { last.to_string() } else { format!("{}{last}", column(over - 1)) }
}

/// A day as Excel counts it.
pub(crate) fn serial(day: chrono::NaiveDate) -> f64 {
    (day - chrono::NaiveDate::from_ymd_opt(1899, 12, 30).expect("a day")).num_days() as f64
}

fn number_format(places: usize) -> String {
    if places == 0 { "#,##0".into() } else { format!("#,##0.{}", "0".repeat(places)) }
}

/// The places a row's figures are shown to, whole: ground to the BCM and the tonne.
fn places(r: &ReportRow) -> usize {
    if is_amount(&r.unit) { 0 } else { places_of(r) }
}

/// A text as a formula has it.
fn quoted(words: &str) -> String {
    format!("\"{}\"", words.replace('"', "\"\""))
}

/// Where a sheet of periods has its rows.
struct Placed<'a> {
    name: &'static str,
    sheet: &'a ReportSheet,
    /// The Excel row of each, by its id.
    at: HashMap<&'a str, u32>,
}

impl<'a> Placed<'a> {
    /// A heading over each group: the first in row 7, so its first row is row 8.
    fn new(name: &'static str, sheet: &'a ReportSheet) -> Placed<'a> {
        let (mut at, mut next, mut group) = (HashMap::new(), FIRST - 1, None);
        for r in &sheet.rows {
            if group != Some(&r.group) {
                group = Some(&r.group);
                next += 1;
            }
            at.insert(r.id.as_str(), next);
            next += 1;
        }
        Placed { name, sheet, at }
    }

    fn last(&self) -> u16 {
        C + self.sheet.labels.len() as u16 - 1
    }

    fn total(&self) -> u16 {
        self.last() + 1
    }

    /// A row's total, as another sheet names it.
    fn total_cell(&self, id: &str) -> Option<String> {
        self.at.get(id).map(|r| format!("'{}'!${}${r}", self.name, column(self.total())))
    }

    /// A row's periods, as another sheet names them.
    fn across(&self, row: u32) -> String {
        format!("'{}'!$C${row}:${}${row}", self.name, column(self.last()))
    }
}

/// Rows added, as a range where they're one under another.
fn sum_of(c: &str, rows: &[u32]) -> String {
    match rows {
        [first, .., last] if rows.windows(2).all(|w| w[1] == w[0] + 1) => format!("=SUM({c}{first}:{c}{last})"),
        _ => format!("=SUM({})", rows.iter().map(|r| format!("{c}{r}")).collect::<Vec<_>>().join(",")),
    }
}

/// One cell over another; empty where there's nothing to divide by.
fn over(of: &str, per: &str, times: f64) -> String {
    let times = if times == 1.0 { String::new() } else { format!("{times}*") };
    format!("=IF({per}=0,\"\",{times}{of}/{per})")
}

/// A formula with the engine's own figure as its result; none is empty words, as the formula gives.
fn put(p: &mut Page<'_>, row: u32, c: u16, formula: &str, result: Option<f64>, look: &Look) -> Result<(), XlsxError> {
    p.keep(row, c, look, true, || (result.map(|v| look.number(v)).unwrap_or_default(), Some(formula.to_string())));
    let f = Formula::new(formula);
    let f = if let Some(v) = result { f.set_result(v.to_string()) } else { f };
    match &look.format {
        Some(format) => p.ws.write_formula_with_format(row - 1, c, f, format)?,
        None => p.ws.write_formula(row - 1, c, f)?,
    };
    Ok(())
}

/// A formula that comes to words.
fn put_words(p: &mut Page<'_>, row: u32, c: u16, formula: &str, result: &str, look: &Look) -> Result<(), XlsxError> {
    p.keep(row, c, look, false, || (result.to_string(), Some(formula.to_string())));
    let f = Formula::new(formula).set_result(result);
    match &look.format {
        Some(format) => p.ws.write_formula_with_format(row - 1, c, f, format)?,
        None => p.ws.write_formula(row - 1, c, f)?,
    };
    Ok(())
}

fn say(p: &mut Page<'_>, row: u32, c: u16, words: &str, look: &Look) -> Result<(), XlsxError> {
    p.keep(row, c, look, false, || (words.to_string(), None));
    match &look.format {
        Some(format) => p.ws.write_string_with_format(row - 1, c, words, format)?,
        None => p.ws.write_string(row - 1, c, words)?,
    };
    Ok(())
}

fn figure(p: &mut Page<'_>, row: u32, c: u16, v: f64, look: &Look) -> Result<(), XlsxError> {
    p.keep(row, c, look, true, || (look.number(v), matches!(look.shows, Shows::Places(_)).then(|| v.to_string())));
    match &look.format {
        Some(format) => p.ws.write_number_with_format(row - 1, c, v, format)?,
        None => p.ws.write_number(row - 1, c, v)?,
    };
    Ok(())
}

/// A sheet's title and what it's of, and how it's printed.
fn begin(p: &mut Page<'_>, name: &str, title: &str, of: &str, old: bool, l: &Looks) -> Result<(), XlsxError> {
    p.kept.name = name.into();
    let ws = &mut *p.ws;
    ws.set_name(name)?;
    // What a formula with no number gives is empty, never the 0 the library would store.
    ws.set_formula_result_default("");
    ws.set_screen_gridlines(false).set_landscape().set_paper_size(A3).set_print_fit_to_pages(1, 0).set_margins(0.4, 0.4, 0.5, 0.5, 0.3, 0.3);
    say(p, 1, 0, title, &l.title)?;
    if old { say(p, 2, 0, &format!("From a run older than its setup. {of}"), &l.warn) } else { say(p, 2, 0, of, &l.mut_) }
}

/// A sheet of the report by period.
fn periods(w: &mut Page<'_>, p: &Placed<'_>, l: &Looks) -> Result<(), XlsxError> {
    let (s, total) = (p.sheet, p.total());
    say(w, LABELS, 0, "Period", &l.head)?;
    say(w, LABELS, 1, "", &l.head)?;
    for (row, words) in [(FROM, "From"), (TO, "To"), (YEARS, "Year")] {
        say(w, row, 0, words, &l.mut_)?;
    }
    let year = l.mut_.clone().right();
    for (k, label) in s.labels.iter().enumerate() {
        let c = C + k as u16;
        say(w, LABELS, c, label, &l.head_right)?;
        for (row, day) in [(FROM, &s.from[k]), (TO, &s.to[k])] {
            if let Ok(day) = day.parse() {
                figure(w, row, c, serial(day), &l.date)?;
            }
        }
        if let Some(y) = &s.years[k] {
            say(w, YEARS, c, y, &year)?;
        }
    }
    say(w, LABELS, total, "Total", &l.head_right)?;

    let mut group = None;
    for r in &s.rows {
        let row = p.at[r.id.as_str()];
        if group != Some(&r.group) {
            group = Some(&r.group);
            for c in 0..=total {
                say(w, row - 1, c, if c == 0 { &r.group } else { "" }, &l.group)?;
            }
        }
        let name = if r.behind { &l.mut_ } else if matches!(r.made, RowMade::Sum { .. }) { &l.bold } else { &l.text };
        say(w, row, 0, &r.name, name)?;
        say(w, row, 1, &unit_words(&r.unit), &l.mut_)?;
        let look = name.clone().places(places(r));
        for (k, v) in r.values.iter().enumerate() {
            let c = C + k as u16;
            match made_here(p, r, c) {
                Some(f) => put(w, row, c, &f, *v, &look)?,
                None => {
                    if let Some(v) = v {
                        figure(w, row, c, *v, &look)?;
                    }
                }
            }
        }
        let bold = look.bold();
        let across = |row: u32| format!("C{row}:{}{row}", column(p.last()));
        let formula = match &r.made {
            RowMade::Adds => Some(format!("=SUM({})", across(row))),
            RowMade::Weighted { by } => {
                let (by, t) = (p.at[by.as_str()], column(total));
                Some(format!("=IF({t}{by}=0,\"\",SUMPRODUCT({},{})/{t}{by})", across(row), across(by)))
            }
            RowMade::Alone => None,
            // A measure's total is its formula on the whole run's totals, which no sum of these makes.
            RowMade::Measured => {
                if let Some(t) = r.total {
                    figure(w, row, total, t, &bold)?;
                }
                None
            }
            RowMade::Sum { .. } | RowMade::Over { .. } => made_here(p, r, total),
        };
        if let Some(f) = formula {
            put(w, row, total, &f, r.total, &bold)?;
        }
    }
    w.widths(0, 0, 34.0)?;
    w.widths(1, 1, 9.0)?;
    w.widths(C, p.last(), 12.0)?;
    w.widths(total, total, 14.0)?;
    w.ws.set_freeze_panes(FIRST - 1 - 1, C)?;
    w.ws.set_repeat_rows(LABELS - 1, YEARS - 1)?;
    w.ws.set_repeat_columns(0, 1)?;
    Ok(())
}

/// A row's formula in a column where it's made from the rows above or below it; none where its figure is its own.
fn made_here(p: &Placed<'_>, r: &ReportRow, c: u16) -> Option<String> {
    let c = column(c);
    match &r.made {
        RowMade::Sum { of } => Some(sum_of(&c, &of.iter().map(|id| p.at[id.as_str()]).collect::<Vec<_>>())),
        RowMade::Over { of, per, times } => Some(over(&format!("{c}{}", p.at[of.as_str()]), &format!("{c}{}", p.at[per.as_str()]), *times)),
        _ => None,
    }
}

/// The front sheet: when it finishes, what to know of it, and the year each year's months add to.
fn summary(w: &mut Page<'_>, v: &ScheduleReportView, monthly: &Placed<'_>, checks: Option<u32>, notes: &[String], l: &Looks) -> Result<(), XlsxError> {
    let s = &v.by_year;
    let apart: Vec<String> = v.checks.iter().filter(|c| !c.ok).map(|c| c.said.clone()).collect();
    let mut warn = Vec::new();
    if !v.changed.is_empty() {
        warn.push(format!("{}. Run it again for figures that match.", capital(&list(&v.changed.iter().map(|c| c.said.clone()).collect::<Vec<_>>()))));
    }
    if !apart.is_empty() {
        warn.push(format!("Checks that don't agree: {}.", list(&apart)));
    }
    say(w, 3, 0, &warn.join(" "), &l.warn)?;
    say(w, 4, 0, "Finishes", &l.text)?;
    say(w, 4, C, &day(&v.end), &l.bold.clone().right())?;
    say(w, 5, 0, "Tasks", &l.text)?;
    figure(w, 5, C, v.tasks as f64, &l.bold.clone().places(0))?;
    if let Some(last) = checks {
        say(w, 6, 0, "Checks that don't agree", &l.text)?;
        put(w, 6, C, &format!("=COUNTIF('Checks'!$H${FIRST}:$H${last},\"NO\")"), Some(apart.len() as f64), &l.bold.clone().places(0))?;
    }

    // What the top of the page says, each product, and whatever a ratio of them is worked out from.
    let products = s.rows.iter().filter(|r| r.id.starts_with("product ")).count();
    let mut ids: Vec<&str> = v.headline.iter().map(|h| h.row.as_str()).chain(s.rows.iter().filter(|r| products > 1 && r.id.starts_with("product ")).map(|r| r.id.as_str())).collect();
    for r in s.rows.iter().filter(|r| v.headline.iter().any(|h| h.row == r.id)) {
        if let RowMade::Over { of, per, .. } = &r.made {
            ids.extend([of.as_str(), per.as_str()]);
        }
    }
    let rows: Vec<&ReportRow> = s.rows.iter().filter(|r| ids.contains(&r.id.as_str())).collect();
    let at: HashMap<&str, u32> = rows.iter().enumerate().map(|(k, r)| (r.id.as_str(), FIRST + k as u32)).collect();
    let total = C + s.labels.len() as u16;
    say(w, FIRST - 1, 0, "By year", &l.head)?;
    say(w, FIRST - 1, 1, "", &l.head)?;
    for (k, y) in s.labels.iter().enumerate() {
        say(w, FIRST - 1, C + k as u16, y, &l.head_right)?;
    }
    say(w, FIRST - 1, total, "Total", &l.head_right)?;
    for r in &rows {
        let row = at[r.id.as_str()];
        let name = if matches!(r.made, RowMade::Sum { .. }) { &l.bold } else { &l.text };
        say(w, row, 0, &r.name, name)?;
        say(w, row, 1, &unit_words(&r.unit), &l.mut_)?;
        let look = name.clone().places(places(r));
        let ratio = |c: u16| match &r.made {
            RowMade::Over { of, per, times } => Some(over(&format!("{}{}", column(c), at[of.as_str()]), &format!("{}{}", column(c), at[per.as_str()]), *times)),
            _ => None,
        };
        if r.made == RowMade::Measured {
            let bold = look.clone().bold();
            for (k, v) in r.values.iter().chain([&r.total]).enumerate() {
                if let Some(v) = v {
                    let own = if k < r.values.len() { &look } else { &bold };
                    figure(w, row, C + k as u16, *v, own)?;
                }
            }
            continue;
        }
        for (k, v) in r.values.iter().enumerate() {
            let c = C + k as u16;
            let f = ratio(c).unwrap_or_else(|| format!("=SUMIFS({},{},{}${})", monthly.across(monthly.at[r.id.as_str()]), monthly.across(YEARS), column(c), FIRST - 1));
            put(w, row, c, &f, *v, &look)?;
        }
        let f = ratio(total).unwrap_or_else(|| format!("=SUM(C{row}:{}{row})", column(total - 1)));
        put(w, row, total, &f, r.total, &look.bold())?;
    }

    let mut row = FIRST + rows.len() as u32 + 1;
    say(w, row, 0, "What to know", &l.head)?;
    for note in notes {
        row += 1;
        say(w, row, 0, note, &l.text)?;
    }
    w.widths(0, 0, 34.0)?;
    w.widths(1, 1, 9.0)?;
    w.widths(C, total, 14.0)?;
    w.ws.set_freeze_panes(FIRST - 1 - 1, C)?;
    Ok(())
}

/// One chart: its rows stacked in these colours, and the highest it's drawn to where a month runs far past the rest.
struct Drawn<'a> {
    title: String,
    rows: Vec<&'a ReportRow>,
    colours: Vec<String>,
    most: Option<f64>,
}

/// Every row its own colour: Excel stacks them all, where the page draws those past the sixth as one.
fn charted(v: &ScheduleReportView, rows: &[&ReportRow], own: &[&str]) -> Vec<String> {
    rows.iter().enumerate().filter_map(|(k, r)| part_colours(v, &[r], own.get(k..=k).unwrap_or(&["#b9bec7"])).pop()).collect()
}

/// Excel's own charts, off the Monthly sheet.
fn charts(w: &mut Page<'_>, v: &ScheduleReportView, monthly: &Placed<'_>, l: &Looks) -> Result<(), XlsxError> {
    let s = monthly.sheet;
    let long = s.labels.len() > 36;
    let (width, down) = (if long { 1260 } else { 620 }, 17);
    let of = |group: &str, kind: &str| s.rows.iter().filter(|r| r.group == group && r.id.starts_with(kind) && r.values.iter().flatten().any(|v| *v != 0.0)).collect::<Vec<_>>();
    let mut drawn: Vec<Drawn<'_>> = Vec::new();
    for (what, kind, colours) in [(WASTE, "done ", &WASTES[..]), (COAL, "done ", &COALS), (PRODUCT, "product ", &PRODUCTS)] {
        let rows = of(what, kind);
        if v.headline.iter().any(|h| h.what == what) {
            drawn.push(Drawn { title: what.into(), colours: charted(v, &rows, colours), rows, most: None });
        } else {
            // In different units they can't be stacked, so each is its own.
            drawn.extend(rows.into_iter().enumerate().map(|(k, r)| Drawn { title: r.name.clone(), rows: vec![r], colours: part_colours(v, &[r], &colours[k % colours.len()..]), most: None }));
        }
    }
    for r in s.rows.iter().filter(|r| is_figure(r)) {
        let most = r.total.map(|t| t * RATIO_MOST).filter(|m| *m > 0.0 && r.values.iter().flatten().any(|v| v > m));
        drawn.push(Drawn { title: r.name.clone(), rows: vec![r], colours: vec![GREY.into()], most });
    }
    for (k, Drawn { title, rows, colours, most }) in drawn.iter().filter(|d| !d.rows.is_empty()).enumerate() {
        let amount = is_amount(&rows[0].unit);
        let unit = if amount { thousands(&rows[0].unit) } else { unit_words(&rows[0].unit) };
        let mut chart = Chart::new(ChartType::ColumnStacked);
        chart.title().set_name(&format!("{title}, {unit}"));
        for (i, r) in rows.iter().enumerate() {
            let colour = colours.get(i).map_or(0xb9bec7, |c| u32::from_str_radix(&c[1..], 16).expect("a colour"));
            let row = monthly.at[r.id.as_str()] - 1;
            chart
                .add_series()
                .set_name((monthly.name, row, 0))
                .set_categories((monthly.name, LABELS - 1, C, LABELS - 1, monthly.last()))
                .set_values((monthly.name, row, C, row, monthly.last()))
                .set_format(ChartFormat::new().set_solid_fill(ChartSolidFill::new().set_color(Color::RGB(colour))))
                .set_gap(30)
                .set_overlap(100);
        }
        if rows.len() > 1 {
            chart.legend().set_position(ChartLegendPosition::Bottom);
        } else {
            chart.legend().set_hidden();
        }
        let each = || rows.iter().flat_map(|r| r.values.iter().flatten());
        chart.y_axis().set_num_format(if amount { "#,##0," } else if each().any(|v| v.abs() >= 1e3) { "#,##0" } else { "0.0" }).set_major_gridlines_line(ChartLine::new().set_color(Color::RGB(0xe3e6ea)));
        if each().all(|v| *v >= 0.0) {
            chart.y_axis().set_min(0);
        }
        if let Some(most) = most {
            chart.y_axis().set_max(*most);
        }
        chart.set_width(width).set_height(300);
        let (across, under) = if long { (0, k as u32) } else { (k as u16 % 2 * 10, k as u32 / 2) };
        let row = 4 + under * down;
        w.ws.insert_chart(row - 1, across, &chart)?;
        w.kept.charts.push(format!("{title}, {unit}"));
        if let Some(most) = most {
            say(w, row + 15, across, &format!("Drawn no higher than {most:.1}, four times the run's. The Monthly sheet has every month's."), &l.mut_)?;
        }
    }
    Ok(())
}

/// Where a sheet of tasks is, for the checks to add up.
struct TaskSheet {
    name: String,
    last: u32,
}

/// A row a task, as a table Excel and Power BI know by name, on to another sheet where one is full.
fn tasks(book: &mut Workbook, t: &ReportTasks, sheets: &[TaskSheet], (of, old): (&str, bool), l: &Looks, upto: Option<u32>) -> Result<Vec<BookSheet>, XlsxError> {
    let mut heads: Vec<String> = Vec::new();
    // A table's headings are each once, whatever their case: a level called Task is `Task 2`.
    let mut head = |words: &str| {
        let taken = |w: &str| heads.iter().any(|h: &String| h.eq_ignore_ascii_case(w));
        let name = if taken(words) { (2..).map(|n| format!("{words} {n}")).find(|w| !taken(w)).expect("one not taken") } else { words.to_string() };
        heads.push(name);
    };
    for w in ["Task", "Process", "Dug", "Of", "Unit"] {
        head(w);
    }
    t.levels.iter().for_each(|w| head(w));
    for w in ["Start", "Finish", "Hours"] {
        head(w);
    }
    for f in &t.fields {
        head(&if f.unit.trim().is_empty() { f.name.clone() } else { format!("{}, {}", f.name, unit_words(&f.unit)) });
    }
    let columns: Vec<TableColumn> = heads.iter().map(|h| TableColumn::new().set_header(h.as_str())).collect();
    let (amount, exact) = (l.text.clone().places(1), l.text.clone().places(2));
    let units: Vec<String> = t.processes.iter().map(|p| unit_words(&p.unit)).collect();
    let at = |hour: f64| stamp(t.first_day, hour);
    let mut kept = Vec::new();
    let mut from = 0;
    for TaskSheet { name, last } in sheets {
        let mut page = Page::new(book.add_worksheet(), upto);
        let w = &mut page;
        begin(w, name, name, of, old, l)?;
        if upto.is_some() {
            for (c, words) in heads.iter().enumerate() {
                say(w, TASK_HEADS, c as u16, words, &l.head)?;
            }
        }
        // A preview's table is only as long as its rows: the library visits every row of one.
        let end = upto.map_or(*last, |n| n.min(*last)).max(TASK_HEADS + 1);
        for r in from..from + (end.min(*last) - TASK_HEADS) as usize {
            let (row, p) = (TASK_HEADS + 1 + (r - from) as u32, t.process[r] as usize);
            figure(w, row, 0, (r + 1) as f64, &l.text)?;
            say(w, row, 1, &t.processes[p].name, &l.text)?;
            figure(w, row, 2, t.done[r], &amount)?;
            say(w, row, 3, &units[p], &l.text)?;
            say(w, row, 4, &t.units[t.unit[r] as usize], &l.text)?;
            let mut c = 5;
            for words in &t.leaves[t.leaf[r] as usize] {
                say(w, row, c, words, &l.text)?;
                c += 1;
            }
            figure(w, row, c, at(t.start[r]), &l.stamp)?;
            figure(w, row, c + 1, at(t.finish[r]), &l.stamp)?;
            figure(w, row, c + 2, t.hours[r], &exact)?;
            for (k, f) in t.fields.iter().enumerate() {
                if let Some(v) = f.each[r] {
                    figure(w, row, c + 3 + k as u16, v, &exact)?;
                }
            }
        }
        from += (last - TASK_HEADS) as usize;
        let table = Table::new().set_name(name.replace(' ', "_")).set_style(TableStyle::Light1).set_banded_rows(false).set_columns(&columns);
        w.ws.add_table(TASK_HEADS - 1, 0, end - 1, heads.len() as u16 - 1, &table)?;
        w.widths(0, heads.len() as u16 - 1, 14.0)?;
        w.widths(5 + t.levels.len() as u16, 6 + t.levels.len() as u16, 17.0)?;
        w.ws.set_freeze_panes(TASK_HEADS, 0)?;
        w.ws.set_repeat_rows(TASK_HEADS - 1, TASK_HEADS - 1)?;
        page.kept.rows = *last;
        kept.push(page.kept);
    }
    Ok(kept)
}

/// An hour of a run as Excel counts days, to the second, as a start a moment short of the minute would show the one before.
fn stamp(first_day: f64, hour: f64) -> f64 {
    first_day + (hour * 3_600.0).round() / 86_400.0
}

/// A deadhead's days, the grey of the page's.
const GREY_CELL: [u8; 3] = [0x8b, 0x93, 0xa0];

/// A row a bar: a unit's work in one place, how long it's there, and the days of each month it's there for, coloured. A
/// deadhead is a row of its own among them, in grey, with nothing dug and no hours worked.
fn gantt(w: &mut Page<'_>, v: &ScheduleReportView, g: &ReportGantt, first_day: f64, l: &Looks) -> Result<(), XlsxError> {
    let levels = g.levels.len() as u16;
    let (from, days) = (1 + levels, 3 + levels);
    let mut c = 0;
    let mut head = |w: &mut Page<'_>, words: &str, right: bool| {
        c += 1;
        say(w, TASK_HEADS, c - 1, words, if right { &l.head_right } else { &l.head })
    };
    head(w, "Unit", false)?;
    for level in &g.levels {
        head(w, level, false)?;
    }
    for words in ["Start", "Finish", "Days", "Tasks", "Hours worked"] {
        head(w, words, true)?;
    }
    for (name, unit) in &g.processes {
        head(w, &format!("{name}, {}", unit_words(unit)), true)?;
    }
    // A month a column, its first day over it; the day after the last is over the column past it.
    let end = stamp(first_day, g.units.iter().flat_map(|u| u.bars.iter().map(|b| b.finish).chain(u.walks.iter().map(|w| w.finish))).fold(0.0, f64::max));
    let first = c + 1;
    let months: Vec<(f64, &str)> = v.by_month.from.iter().zip(&v.by_month.labels).filter_map(|(d, label)| Some((serial(d.parse().ok()?), label.as_str()))).filter(|(d, _)| *d < end).collect();
    let mut edges: Vec<f64> = months.iter().map(|m| m.0).collect();
    edges.extend(v.by_month.to.get(months.len().wrapping_sub(1)).and_then(|d| d.parse().ok()).map(|d| serial(d) + 1.0));
    say(w, LABELS, first - 1, "Days of", &l.mut_)?;
    for (k, day) in edges.iter().enumerate() {
        figure(w, LABELS, first + k as u16, *day, &l.date)?;
    }
    for (k, (_, label)) in months.iter().enumerate() {
        say(w, TASK_HEADS, first + k as u16, label, &l.head_right)?;
    }
    let (whole, places) = (l.text.clone().places(0), l.text.clone().places(1));
    let bars: std::collections::HashMap<&str, Look> = v.colours.places.iter().map(|(p, c)| (p.as_str(), l.bar.clone().filled(*c))).collect();
    let walked = l.bar.clone().filled(GREY_CELL);
    // Each unit's bars and deadheads as they come.
    type Row<'a> = (&'a str, f64, f64, Option<&'a GanttBar>);
    let rows = g.units.iter().flat_map(|u| {
        let mut its: Vec<Row<'_>> = u.bars.iter().map(|b| (u.name.as_str(), b.start, b.finish, Some(b))).chain(u.walks.iter().map(|w| (u.name.as_str(), w.start, w.finish, None))).collect();
        its.sort_by(|a, b| a.1.total_cmp(&b.1));
        its
    });
    let mut row = TASK_HEADS;
    for (unit, start, finish, dug) in rows {
        row += 1;
        say(w, row, 0, unit, &l.text)?;
        match dug {
            Some(b) => b.place.iter().enumerate().try_for_each(|(k, words)| say(w, row, 1 + k as u16, words, &l.text))?,
            None => say(w, row, 1, "Deadhead", &l.mut_)?,
        }
        let (start, finish) = (stamp(first_day, start), stamp(first_day, finish));
        figure(w, row, from, start, &l.stamp)?;
        figure(w, row, from + 1, finish, &l.stamp)?;
        let (s, f) = (column(from), column(from + 1));
        put(w, row, days, &format!("={f}{row}-{s}{row}"), Some(finish - start), &places)?;
        if let Some(b) = dug {
            figure(w, row, days + 1, b.tasks as f64, &whole)?;
            figure(w, row, days + 2, b.hours, &places)?;
            for (k, done) in b.done.iter().enumerate().filter(|(_, d)| **d > 0.0) {
                figure(w, row, days + 3 + k as u16, *done, &whole)?;
            }
        }
        let bar = dug.map_or(&walked, |b| bars.get(b.place[0].as_str()).unwrap_or(&l.bar));
        for (k, edge) in edges.windows(2).enumerate() {
            let there = finish.min(edge[1]) - start.max(edge[0]);
            if there > 0.0 {
                let at = first + k as u16;
                let (a, b) = (column(at), column(at + 1));
                put(w, row, at, &format!("=MAX(0,MIN(${f}{row},{b}${LABELS})-MAX(${s}{row},{a}${LABELS}))"), Some(there), bar)?;
            }
        }
    }
    w.widths(0, levels, 12.0)?;
    w.widths(from, from + 1, 17.0)?;
    w.widths(days, days + 2, 13.0)?;
    if !g.processes.is_empty() {
        w.widths(days + 3, days + 2 + g.processes.len() as u16, 18.0)?;
    }
    w.widths(first - 1, first - 1, 8.0)?;
    w.widths(first, first + edges.len().max(1) as u16 - 1, 9.0)?;
    w.ws.set_freeze_panes(TASK_HEADS, 1 + levels)?;
    w.ws.set_repeat_rows(LABELS - 1, TASK_HEADS - 1)?;
    Ok(())
}

/// A picture's width on its sheet, in pixels, and how many columns on the next one is.
const PICTURE_WIDE: f64 = 640.0;
const PICTURE_COLUMNS: u16 = 10;
/// The colours of the pictures' key in a row, three columns each.
const KEYS_A_ROW: usize = 6;

/// The pit as the app drew it, two across, each under its day and how much is dug.
fn pictures(w: &mut Page<'_>, days: &[PictureAt], taken: &PicturesTaken, l: &Looks) -> Result<(), XlsxError> {
    // The key: a cell of each colour with what it's of beside it, so many a row, each legend's from a row of its own under its name.
    let (mut row, mut across, mut of) = (LABELS, 0, "");
    for look in &taken.key {
        if look.of != of {
            of = &look.of;
            row += u32::from(across > 0);
            say(w, row, 0, of, &l.bold)?;
            (row, across) = (row + 1, 0);
        } else if across == KEYS_A_ROW {
            (row, across) = (row + 1, 0);
        }
        let c = across as u16 * 3;
        across += 1;
        if let Some(rgb) = look.colour.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()) {
            w.ws.write_blank(row - 1, c, &Format::new().set_background_color(Color::RGB(rgb)))?;
            if w.upto.is_some() {
                w.kept.cells.push(BookCell { row, column: c, shown: String::new(), holds: None, look: "text", right: false, fill: Some(look.colour.clone()) });
            }
        }
        say(w, row, c + 1, &look.words, &l.text)?;
    }
    // Left out where one can't be read, so there's one a day.
    let each = taken.of(days).unwrap_or_default();
    row += 2;
    for (pair, (days, files)) in days.chunks(2).zip(each.chunks(2)).enumerate() {
        let mut down = 0;
        for (k, (p, file)) in days.iter().zip(files).enumerate() {
            let c = k as u16 * PICTURE_COLUMNS;
            say(w, row, c, &day(&p.day), &l.bold)?;
            say(w, row, c + 2, &dug_by(p), &l.mut_)?;
            let image = Image::new_from_buffer(file)?;
            let scale = PICTURE_WIDE / image.width();
            let rows = (image.height() * scale / 20.0).ceil() as u32;
            down = down.max(rows);
            let image = image.set_scale_width(scale).set_scale_height(scale).set_alt_text(format!("The pit at the end of {}", day(&p.day)));
            w.ws.insert_image(row, c, &image)?;
            w.kept.pictures.push(BookPicture { which: pair * 2 + k, row: row + 1, column: c, wide: PICTURE_WIDE, rows });
        }
        row += down + 3;
    }
    Ok(())
}

/// Each case against the scenario as it is, how much later worked out from their finishes.
fn cases(w: &mut Page<'_>, c: &ReportCases, l: &Looks) -> Result<(), XlsxError> {
    let mut note = format!("Tonnes, BCM and what they make are of {}.", months_words(c));
    if c.ramped {
        note.push_str(" Coal waiting in ramps is the most at any month's end, and that left under the last ones is the whole run's.");
    }
    if let Some(what) = &c.changed {
        note = format!("The cases were run before {what} changed: run them again for figures that match. {note}");
    }
    say(w, LABELS, 0, &note, if c.changed.is_some() { &l.warn } else { &l.mut_ })?;
    let of = |unit: &Option<String>| unit.as_deref().map(unit_words).unwrap_or_default();
    let heads = ["Case".into(), "Finish".into(), "Days later".into(), format!("Waste, {}", of(&c.waste)), format!("Coal, {}", of(&c.coal)), "Strip ratio".into(), "Product, t".into(), "Worth, $".into(), "Cost, $".into(), "Cost a BCM of waste, $".into(), "Waited for trucks, h".into()];
    let mut heads: Vec<String> = heads.into();
    if c.ramped {
        heads.extend([format!("Coal waiting in ramps, {}", of(&c.coal)), format!("Coal left under the last ramps, {}", of(&c.coal)), "Pieces dug with no way out".into()]);
    }
    // Measures of the table's own take the place of the app's strip ratio.
    let own_ratio = c.own.is_empty();
    if !own_ratio {
        heads.remove(5);
    }
    let across = |k: u16| if own_ratio || k < 5 { k } else { k - 1 };
    let first_own = heads.len() as u16;
    heads.extend(c.own.iter().map(|(name, unit)| if unit.is_empty() { name.clone() } else { format!("{name}, {}", unit_words(unit)) }));
    heads.push("What it changes".to_string());
    for (k, words) in heads.iter().enumerate() {
        say(w, TASK_HEADS, k as u16, words, if k == 0 || k + 1 == heads.len() { &l.head } else { &l.head_right })?;
    }
    let (whole, days, ratio) = (l.text.clone().places(0), l.text.clone().places(1), l.text.clone().places(2));
    let base = TASK_HEADS + 1;
    let ends = |r: &crate::builtin::ReportCase| Some(stamp(serial(r.start.as_ref()?.parse().ok()?), r.finish_hour?));
    for (k, r) in c.rows.iter().enumerate() {
        let row = base + k as u32;
        say(w, row, 0, &r.name, if k == 0 { &l.bold } else { &l.text })?;
        let end = ends(r);
        if let Some(end) = end {
            figure(w, row, 1, end, &l.stamp)?;
        }
        if let Some(m) = &r.measures {
            if m.later.is_some()
                && let Some(apart) = end.zip(ends(&c.rows[0])).map(|(a, b)| a - b)
            {
                put(w, row, 2, &format!("=B{row}-B${base}"), Some(apart), &days)?;
            }
            for (at, v) in [(3, m.waste), (4, m.coal), (6, m.product), (7, m.worth), (8, m.cost), (10, Some(m.waited)), (11, c.ramped.then_some(m.in_ramps)), (12, c.ramped.then_some(m.left)), (13, m.no_way_out)] {
                if let Some(v) = v {
                    figure(w, row, across(at), v, &whole)?;
                }
            }
            if let Some(v) = m.a_bcm {
                figure(w, row, across(9), v, &ratio)?;
            }
            if own_ratio && m.waste.is_some() && m.coal.is_some() {
                put(w, row, 5, &over(&format!("D{row}"), &format!("E{row}"), 1.0), m.ratio, &ratio)?;
            }
            for (k, (name, _)) in c.own.iter().enumerate() {
                if let Some(v) = m.own(name) {
                    figure(w, row, first_own + k as u16, v, if v.abs() < 1_000.0 { &ratio } else { &whole })?;
                }
            }
        }
        say(w, row, heads.len() as u16 - 1, &case_said(r, k == 0), &l.text)?;
    }
    let ramps: &[f64] = if c.ramped { &[24.0, 30.0, 22.0] } else { &[] };
    let fixed = [28.0, 17.0, 11.0, 15.0, 15.0, 11.0, 13.0, 15.0, 15.0, 21.0, 19.0];
    let fixed = fixed.iter().enumerate().filter(|(k, _)| own_ratio || *k != 5).map(|(_, x)| x);
    for (k, &width) in fixed.chain(ramps).chain(&vec![18.0; c.own.len()]).chain(&[90.0]).enumerate() {
        w.widths(k as u16, k as u16, width)?;
    }
    w.ws.set_freeze_panes(TASK_HEADS, 1)?;
    Ok(())
}

/// The rolling ramps, a row a strip of each: when it stands, what's in it for the next strip to let go, and what stays for good.
fn ramps(w: &mut Page<'_>, v: &ScheduleReportView, r: &RampFigures, first_day: f64, l: &Looks) -> Result<(), XlsxError> {
    let mut said: Vec<String> = r.ramps.iter().filter_map(steepness_words).collect();
    said.extend(Some(most_standing(v, r)).filter(|m| !m.is_empty()).map(|m| format!("The most waiting in ramps at a month's end: {}", list(&m))));
    said.push(no_way_out_words(r.no_way_out));
    say(w, LABELS, 0, &format!("{}.", said.join(". ")), &l.mut_)?;
    let mut heads: Vec<String> = ["Ramp", "Strip", "Stands from", "Until", "Stays for good", "Pieces"].map(String::from).into();
    let words = |unit: &str| if unit.is_empty() { String::new() } else { format!(", {}", unit_words(unit)) };
    heads.extend(r.processes.iter().map(|p| format!("{} waiting{}", p.name, words(&p.unit))));
    heads.extend(r.processes.iter().map(|p| format!("{} left{}", p.name, words(&p.unit))));
    for (k, words) in heads.iter().enumerate() {
        say(w, TASK_HEADS, k as u16, words, if k < 2 { &l.head } else { &l.head_right })?;
    }
    let whole = l.text.clone().places(0);
    for (k, s) in r.strips.iter().enumerate() {
        let row = TASK_HEADS + 1 + k as u32;
        say(w, row, 0, &s.ramp, &l.text)?;
        say(w, row, 1, &s.strip, &l.text)?;
        for (c, hour) in [(2, s.from), (3, s.until)] {
            if let Some(hour) = hour {
                figure(w, row, c, stamp(first_day, hour), &l.stamp)?;
            }
        }
        say(w, row, 4, if s.stays { "yes" } else { "no" }, &l.text)?;
        for (c, amount) in std::iter::once(&(s.pieces as f64)).chain(&s.holds).chain(&s.left).enumerate() {
            figure(w, row, 5 + c as u16, *amount, &whole)?;
        }
    }
    w.widths(0, 1, 24.0)?;
    w.widths(2, 3, 17.0)?;
    w.widths(4, heads.len() as u16 - 1, 24.0)?;
    w.ws.set_freeze_panes(TASK_HEADS, 2)?;
    Ok(())
}

/// The sheets a run's tasks take, each as full as it can be.
fn task_sheets(tasks: usize, rows_a_sheet: usize) -> Vec<TaskSheet> {
    let room = rows_a_sheet - TASK_HEADS as usize;
    let name = |n: usize| if n == 0 { "Tasks".to_string() } else { format!("Tasks {}", n + 1) };
    (0..tasks).step_by(room).enumerate().map(|(n, from)| TaskSheet { name: name(n), last: TASK_HEADS + (tasks - from).min(room) as u32 }).collect()
}

/// A check's figures, each a formula of the rows it's of where their sheet is in the workbook.
struct Checked {
    check: ReportCheck,
    got: Option<String>,
    want: Option<String>,
}

fn checked(v: &ScheduleReportView, t: &ReportTasks, sheets: &[Placed<'_>], tasks: &[TaskSheet]) -> Vec<Checked> {
    let rows = |of: &Option<RowsOf>| -> Option<String> {
        let of = of.as_ref()?;
        // The physicals' totals are the Monthly sheet's too, where the report hasn't them.
        let names: &[&str] = match of.sheet {
            SheetOf::Physicals => &["Physicals", "Monthly"],
            SheetOf::Pits => &["By pit"],
            SheetOf::Equipment => &["Equipment"],
            SheetOf::Costs => &["Costs"],
        };
        let p = names.iter().find_map(|n| sheets.iter().find(|p| p.name == *n))?;
        let cells = |ids: &[String]| ids.iter().map(|id| p.total_cell(id)).collect::<Option<Vec<_>>>();
        let (add, less) = (cells(&of.add)?, cells(&of.less)?);
        // Not added one by one: a formula holds 255 of a function's, and a fleet can be more.
        (!add.is_empty()).then(|| format!("={}{}", add.join("+"), less.iter().map(|c| format!("-{c}")).collect::<String>()))
    };
    let mut out: Vec<Checked> = v.checks.iter().map(|c| Checked { got: rows(&c.got_of), want: rows(&c.want_of), check: c.clone() }).collect();
    for (k, p) in t.processes.iter().enumerate() {
        let each = tasks.iter().map(|s| format!("SUMPRODUCT(--('{0}'!$B${1}:$B${2}={3}),'{0}'!$C${1}:$C${2})", s.name, TASK_HEADS + 1, s.last, quoted(&p.name)));
        let added = t.process.iter().zip(&t.done).filter(|(q, _)| **q as usize == k).map(|(_, d)| d).sum();
        out.push(Checked { check: ReportCheck::agree(format!("{}: the tasks here against what was dug", p.name), &p.unit, added, p.done), got: (!tasks.is_empty()).then(|| format!("={}", each.collect::<Vec<_>>().join("+"))), want: None });
    }
    out
}

/// The checks, worked out again by Excel from the sheets they're of, and beside them what the run was made from.
fn checks(w: &mut Page<'_>, v: &ScheduleReportView, all: &[Checked], l: &Looks) -> Result<(), XlsxError> {
    for (c, words) in ["Check", "Unit", "This", "Against", "Apart", "May differ by", "Must be", "Agrees"].iter().enumerate() {
        say(w, FIRST - 1, c as u16, words, if (2..6).contains(&c) { &l.head_right } else { &l.head })?;
    }
    let (amount, within) = (l.text.clone().places(3), l.mut_.clone().places(3));
    for (k, x) in all.iter().enumerate() {
        let (row, c) = (FIRST + k as u32, &x.check);
        say(w, row, 0, &c.said, &l.text)?;
        say(w, row, 1, &unit_words(&c.unit), &l.mut_)?;
        for (at, formula, v) in [(2, &x.got, c.got), (3, &x.want, c.want)] {
            match formula {
                Some(f) => put(w, row, at, f, Some(v), &amount)?,
                None => figure(w, row, at, v, &amount)?,
            }
        }
        put(w, row, 4, &format!("=C{row}-D{row}"), Some(c.got - c.want), &amount)?;
        figure(w, row, 5, c.within, &within)?;
        say(w, row, 6, if c.at_most { "at most" } else { "the same" }, &l.mut_)?;
        let agrees = if c.at_most { format!("E{row}<=F{row}") } else { format!("ABS(E{row})<=F{row}") };
        put_words(w, row, 7, &format!("=IF({agrees},\"yes\",\"NO\")"), if c.ok { "yes" } else { "NO" }, if c.ok { &l.text } else { &l.warn })?;
    }
    say(w, FIRST - 1, 9, "What it ran on", &l.head)?;
    say(w, FIRST - 1, 10, "Table", &l.head)?;
    for (k, r) in v.read.iter().enumerate() {
        say(w, FIRST + k as u32, 9, r.part, &l.text)?;
        say(w, FIRST + k as u32, 10, &r.name, &l.text)?;
    }
    for (c, width) in [62.0, 9.0, 18.0, 18.0, 14.0, 14.0, 10.0, 9.0, 4.0, 20.0, 30.0].into_iter().enumerate() {
        w.widths(c as u16, c as u16, width)?;
    }
    w.ws.set_freeze_panes(FIRST - 1 - 1, 1)?;
    Ok(())
}

/// The workbook: the same sheets in the same order whatever the report's, those it hasn't left out. The Summary, the months its
/// years are added from and the tasks are always there. With `upto`, only what a preview shows is made: that many rows of each.
fn workbook(v: &ScheduleReportView, t: &ReportTasks, made: &PageMade, rows_a_sheet: usize, upto: Option<u32>) -> Result<(Workbook, Vec<BookSheet>), XlsxError> {
    let has = |s: ReportSection| v.sections.contains(&s);
    let mut sheets = Vec::new();
    for (name, sheet, there) in [
        ("Physicals", &v.physicals, has(ReportSection::Physicals)),
        ("Monthly", &v.by_month, true),
        ("By pit", &v.pits, has(ReportSection::ByPit)),
        ("Equipment", &v.equipment, has(ReportSection::Equipment)),
        ("Trucks", &v.trucks, has(ReportSection::Trucks)),
        ("Costs", &v.costs, has(ReportSection::Costs)),
    ] {
        if there {
            sheets.push(Placed::new(name, sheet));
        }
    }
    let monthly = sheets.iter().find(|p| p.name == "Monthly").expect("always there");
    let full = task_sheets(t.unit.len(), rows_a_sheet);
    let all = checked(v, t, &sheets, &full);

    let ran = made.ran_unix_ms.map_or_else(|| "run at a time this project's log doesn't say".into(), |ms| format!("run {}", when(ms, made.utc_offset_minutes)));
    let of = format!("{}: {}, {ran}.", v.scenario, v.report);
    let old = !v.changed.is_empty();
    let mut notes: Vec<String> = v.said.iter().map(|s| format!("{}.", capital(s))).collect();
    let left: Vec<String> = v.left_out.iter().map(|l| format!("{}, as {}", l.words, l.why)).collect();
    if !left.is_empty() {
        notes.push(format!("Left out: {}.", left.join("; ")));
    }
    if let [_, more @ ..] = &full[..]
        && !more.is_empty()
    {
        notes.push(format!("Its tasks go on to {}, as a sheet holds {rows_a_sheet} rows.", list(&more.iter().map(|s| s.name.clone()).collect::<Vec<_>>())));
    }
    notes.push("Each period's figures are the schedule's own. Sums, ratios, totals and years are formulas: a quality's total is weighted by its tonnes, and a ratio's is one total over the other.".into());
    notes.push("A year is its months added, from the Monthly sheet.".into());
    let licensed = zd_io::licence_stamp().map(|s| format!(" {s}.")).unwrap_or_default();
    let project = made.project.as_deref().map(|p| format!(" from {p}")).unwrap_or_default();
    notes.push(format!("Made by Zovlyn Pit Design{project} on {}, by {}, years from {}.{licensed}", when(made.made_unix_ms, made.utc_offset_minutes), v.by, v.year_starts));

    let l = Looks::new();
    let mut book = Workbook::new();
    let mut kept = Vec::new();
    let mut page = Page::new(book.add_worksheet(), upto);
    begin(&mut page, "Summary", &format!("{}: {}", v.scenario, v.report), &format!("{}.", capital(&ran)), old, &l)?;
    let last = has(ReportSection::Checks).then(|| FIRST + all.len() as u32 - 1);
    summary(&mut page, v, monthly, last, &notes, &l)?;
    kept.push(page.kept);
    if has(ReportSection::Charts) {
        let mut page = Page::new(book.add_worksheet(), upto);
        begin(&mut page, "Charts", "Charts by month", &of, old, &l)?;
        charts(&mut page, v, monthly, &l)?;
        kept.push(page.kept);
    }
    for p in &sheets {
        let mut page = Page::new(book.add_worksheet(), upto);
        // A sheet keeps its name whatever its table's levels are called, so another workbook can link to it.
        let title = match p.name {
            "Monthly" => "Physicals by month".into(),
            "By pit" => ReportSection::ByPit.heading(&v.pits_by),
            name => name.to_string(),
        };
        begin(&mut page, p.name, &title, &of, old, &l)?;
        periods(&mut page, p, &l)?;
        kept.push(page.kept);
    }
    for section in [ReportSection::Ramps, ReportSection::Gantt, ReportSection::Pictures, ReportSection::Cases].into_iter().filter(|s| has(*s)) {
        let title = match section {
            ReportSection::Gantt => "What each unit digs, and when",
            ReportSection::Pictures => "The pit as it goes",
            ReportSection::Ramps => "The ramps left standing, strip by strip",
            _ => "What would change the plan",
        };
        let mut page = Page::new(book.add_worksheet(), upto);
        begin(&mut page, section.words(), title, &of, old, &l)?;
        match (section, &v.gantt, &v.cases) {
            (ReportSection::Gantt, Some(g), _) => gantt(&mut page, v, g, t.first_day, &l)?,
            (ReportSection::Ramps, ..) => v.ramps.iter().try_for_each(|r| ramps(&mut page, v, r, t.first_day, &l))?,
            (ReportSection::Cases, _, Some(c)) => cases(&mut page, c, &l)?,
            _ => pictures(&mut page, &v.pictures, &made.pictures, &l)?,
        }
        kept.push(page.kept);
    }
    kept.extend(tasks(&mut book, t, &full, (&of, old), &l, upto)?);
    if has(ReportSection::Checks) {
        let mut page = Page::new(book.add_worksheet(), upto);
        begin(&mut page, "Checks", "Checks, and what it ran on", &of, old, &l)?;
        checks(&mut page, v, &all, &l)?;
        kept.push(page.kept);
    }
    Ok((book, kept))
}
