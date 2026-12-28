//! A scenario's report as an Excel workbook (decision 0138, RP3): what [`schedule_report`] worked out, as numbers at full
//! precision, with its sums, ratios and weighted totals as live formulas. Each formula has the engine's own figure stored with it,
//! so a reader that doesn't recalculate shows the same.
//!
//! Every sheet of periods is laid out the one way, so a site's own workbook can link to it: labels in row 3, dates in 4 and 5,
//! years in 6, and the first figure in C8.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rust_xlsxwriter::{Chart, ChartFormat, ChartLegendPosition, ChartLine, ChartSolidFill, ChartType, Color, Format, FormatAlign, FormatBorder, Formula, Table, TableColumn, TableStyle, Workbook, Worksheet, XlsxError};
use zd_core::ObjectId;

use crate::builtin::{COAL, PRODUCT, ReportAsk, ReportCheck, ReportRow, ReportSection, ReportSheet, ReportTasks, RowMade, RowsOf, ScheduleReportView, SheetOf, WASTE, schedule_report_tasks};
use crate::report::file_safe;
use crate::schedule_report_html::{COALS, GREY, PRODUCTS, PageMade, RATIO_MOST, WASTES, capital, day, is_amount, list, places_of, thousands, unit_words, when};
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
        self.report_and_workbook(schedule, ask, utc_offset_minutes, rows_a_sheet).map(|(.., book)| book)
    }

    /// Writes a scenario's report as a workbook into `folder`, or the project's reports folder beside its file, as
    /// `<scenario> <report> <date> <time>.xlsx`, never over another. Returns where it went.
    pub fn write_schedule_workbook(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32, folder: Option<&Path>) -> Result<PathBuf, CommandError> {
        let (view, made, book) = self.report_and_workbook(schedule, ask, utc_offset_minutes, EXCEL_ROWS)?;
        self.write_report_file(&file_safe(&format!("{} {}", view.scenario, view.report)), (made.made_unix_ms, utc_offset_minutes), folder, "xlsx", &book)
    }

    fn report_and_workbook(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32, rows_a_sheet: usize) -> Result<(ScheduleReportView, PageMade, Vec<u8>), CommandError> {
        let (view, made) = self.report_made(schedule, ask, utc_offset_minutes)?;
        let tasks = schedule_report_tasks(self.project(), schedule).map_err(CommandError::Invalid)?;
        let book = workbook(&view, &tasks, &made, rows_a_sheet).map_err(|e| CommandError::Invalid(format!("can't make the workbook: {e}")))?;
        Ok((view, made, book))
    }
}

/// How the cells of a workbook look.
struct Looks {
    title: Format,
    mut_: Format,
    warn: Format,
    head: Format,
    head_right: Format,
    date: Format,
    stamp: Format,
    group: Format,
    bold: Format,
    text: Format,
}

impl Looks {
    fn new() -> Looks {
        let head = Format::new().set_bold().set_border_bottom(FormatBorder::Thin).set_border_bottom_color(Color::RGB(0xa9adb8));
        Looks {
            title: Format::new().set_bold().set_font_size(16),
            mut_: Format::new().set_font_color(Color::RGB(0x5d6570)),
            warn: Format::new().set_bold().set_font_color(Color::RGB(0x8a5200)),
            head_right: head.clone().set_align(FormatAlign::Right),
            head,
            date: Format::new().set_num_format("d mmm yy").set_font_color(Color::RGB(0x5d6570)).set_align(FormatAlign::Right),
            stamp: Format::new().set_num_format("yyyy-mm-dd hh:mm"),
            group: Format::new().set_bold().set_background_color(Color::RGB(0xeef0f4)),
            bold: Format::new().set_bold(),
            text: Format::new(),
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

/// A row's figures whole, with the places its size asks for: ground to the BCM and the tonne.
fn looks_like(r: &ReportRow) -> String {
    number_format(if is_amount(&r.unit) { 0 } else { places_of(r) })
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
fn put(ws: &mut Worksheet, row: u32, c: u16, formula: &str, result: Option<f64>, look: &Format) -> Result<(), XlsxError> {
    let f = Formula::new(formula);
    ws.write_formula_with_format(row - 1, c, if let Some(v) = result { f.set_result(v.to_string()) } else { f }, look)?;
    Ok(())
}

fn say(ws: &mut Worksheet, row: u32, c: u16, words: &str, look: &Format) -> Result<(), XlsxError> {
    ws.write_string_with_format(row - 1, c, words, look)?;
    Ok(())
}

/// A sheet's title and what it's of, and how it's printed.
fn begin(ws: &mut Worksheet, name: &str, title: &str, of: &str, old: bool, l: &Looks) -> Result<(), XlsxError> {
    ws.set_name(name)?;
    // What a formula with no number gives is empty, never the 0 the library would store.
    ws.set_formula_result_default("");
    ws.set_screen_gridlines(false).set_landscape().set_paper_size(A3).set_print_fit_to_pages(1, 0).set_margins(0.4, 0.4, 0.5, 0.5, 0.3, 0.3);
    say(ws, 1, 0, title, &l.title)?;
    if old { say(ws, 2, 0, &format!("From a run older than its setup. {of}"), &l.warn) } else { say(ws, 2, 0, of, &l.mut_) }
}

/// A sheet of the report by period.
fn periods(ws: &mut Worksheet, p: &Placed<'_>, l: &Looks) -> Result<(), XlsxError> {
    let (s, total) = (p.sheet, p.total());
    say(ws, LABELS, 0, "Period", &l.head)?;
    say(ws, LABELS, 1, "", &l.head)?;
    for (row, words) in [(FROM, "From"), (TO, "To"), (YEARS, "Year")] {
        say(ws, row, 0, words, &l.mut_)?;
    }
    let year = l.mut_.clone().set_align(FormatAlign::Right);
    for (k, label) in s.labels.iter().enumerate() {
        let c = C + k as u16;
        say(ws, LABELS, c, label, &l.head_right)?;
        for (row, day) in [(FROM, &s.from[k]), (TO, &s.to[k])] {
            if let Ok(day) = day.parse() {
                ws.write_number_with_format(row - 1, c, serial(day), &l.date)?;
            }
        }
        if let Some(y) = &s.years[k] {
            say(ws, YEARS, c, y, &year)?;
        }
    }
    say(ws, LABELS, total, "Total", &l.head_right)?;

    let mut group = None;
    for r in &s.rows {
        let row = p.at[r.id.as_str()];
        if group != Some(&r.group) {
            group = Some(&r.group);
            for c in 0..=total {
                say(ws, row - 1, c, if c == 0 { &r.group } else { "" }, &l.group)?;
            }
        }
        let name = if r.behind { &l.mut_ } else if matches!(r.made, RowMade::Sum { .. }) { &l.bold } else { &l.text };
        say(ws, row, 0, &r.name, name)?;
        say(ws, row, 1, &unit_words(&r.unit), &l.mut_)?;
        let look = name.clone().set_num_format(looks_like(r));
        for (k, v) in r.values.iter().enumerate() {
            let c = C + k as u16;
            match made_here(p, r, c) {
                Some(f) => put(ws, row, c, &f, *v, &look)?,
                None => {
                    if let Some(v) = v {
                        ws.write_number_with_format(row - 1, c, *v, &look)?;
                    }
                }
            }
        }
        let bold = look.set_bold();
        let across = |row: u32| format!("C{row}:{}{row}", column(p.last()));
        let formula = match &r.made {
            RowMade::Adds => Some(format!("=SUM({})", across(row))),
            RowMade::Weighted { by } => {
                let (by, t) = (p.at[by.as_str()], column(total));
                Some(format!("=IF({t}{by}=0,\"\",SUMPRODUCT({},{})/{t}{by})", across(row), across(by)))
            }
            RowMade::Alone => None,
            RowMade::Sum { .. } | RowMade::Over { .. } => made_here(p, r, total),
        };
        if let Some(f) = formula {
            put(ws, row, total, &f, r.total, &bold)?;
        }
    }
    ws.set_column_width(0, 34)?;
    ws.set_column_width(1, 9)?;
    ws.set_column_range_width(C, p.last(), 12)?;
    ws.set_column_width(total, 14)?;
    ws.set_freeze_panes(FIRST - 1 - 1, C)?;
    ws.set_repeat_rows(LABELS - 1, YEARS - 1)?;
    ws.set_repeat_columns(0, 1)?;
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
fn summary(ws: &mut Worksheet, v: &ScheduleReportView, monthly: &Placed<'_>, checks: Option<u32>, notes: &[String], l: &Looks) -> Result<(), XlsxError> {
    let s = &v.by_year;
    let apart: Vec<String> = v.checks.iter().filter(|c| !c.ok).map(|c| c.said.clone()).collect();
    let mut warn = Vec::new();
    if !v.changed.is_empty() {
        warn.push(format!("{}. Run it again for figures that match.", capital(&list(&v.changed.iter().map(|c| c.said.clone()).collect::<Vec<_>>()))));
    }
    if !apart.is_empty() {
        warn.push(format!("Checks that don't agree: {}.", list(&apart)));
    }
    say(ws, 3, 0, &warn.join(" "), &l.warn)?;
    say(ws, 4, 0, "Finishes", &l.text)?;
    say(ws, 4, C, &day(&v.end), &l.bold.clone().set_align(FormatAlign::Right))?;
    say(ws, 5, 0, "Tasks", &l.text)?;
    ws.write_number_with_format(4, C, v.tasks as f64, &l.bold.clone().set_num_format("#,##0"))?;
    if let Some(last) = checks {
        say(ws, 6, 0, "Checks that don't agree", &l.text)?;
        put(ws, 6, C, &format!("=COUNTIF('Checks'!$H${FIRST}:$H${last},\"NO\")"), Some(apart.len() as f64), &l.bold.clone().set_num_format("0"))?;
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
    say(ws, FIRST - 1, 0, "By year", &l.head)?;
    say(ws, FIRST - 1, 1, "", &l.head)?;
    for (k, y) in s.labels.iter().enumerate() {
        say(ws, FIRST - 1, C + k as u16, y, &l.head_right)?;
    }
    say(ws, FIRST - 1, total, "Total", &l.head_right)?;
    for r in &rows {
        let row = at[r.id.as_str()];
        let name = if matches!(r.made, RowMade::Sum { .. }) { &l.bold } else { &l.text };
        say(ws, row, 0, &r.name, name)?;
        say(ws, row, 1, &unit_words(&r.unit), &l.mut_)?;
        let look = name.clone().set_num_format(looks_like(r));
        let ratio = |c: u16| match &r.made {
            RowMade::Over { of, per, times } => Some(over(&format!("{}{}", column(c), at[of.as_str()]), &format!("{}{}", column(c), at[per.as_str()]), *times)),
            _ => None,
        };
        for (k, v) in r.values.iter().enumerate() {
            let c = C + k as u16;
            let f = ratio(c).unwrap_or_else(|| format!("=SUMIFS({},{},{}${})", monthly.across(monthly.at[r.id.as_str()]), monthly.across(YEARS), column(c), FIRST - 1));
            put(ws, row, c, &f, *v, &look)?;
        }
        let f = ratio(total).unwrap_or_else(|| format!("=SUM(C{row}:{}{row})", column(total - 1)));
        put(ws, row, total, &f, r.total, &look.set_bold())?;
    }

    let mut row = FIRST + rows.len() as u32 + 1;
    say(ws, row, 0, "What to know", &l.head)?;
    for note in notes {
        row += 1;
        say(ws, row, 0, note, &l.text)?;
    }
    ws.set_column_width(0, 34)?;
    ws.set_column_width(1, 9)?;
    ws.set_column_range_width(C, total, 14)?;
    ws.set_freeze_panes(FIRST - 1 - 1, C)?;
    Ok(())
}

/// One chart: its rows stacked in these colours, and the highest it's drawn to where a month runs far past the rest.
struct Drawn<'a> {
    title: String,
    rows: Vec<&'a ReportRow>,
    colours: &'a [&'a str],
    most: Option<f64>,
}

/// Excel's own charts, off the Monthly sheet.
fn charts(ws: &mut Worksheet, v: &ScheduleReportView, monthly: &Placed<'_>, l: &Looks) -> Result<(), XlsxError> {
    let s = monthly.sheet;
    let long = s.labels.len() > 36;
    let (width, down) = (if long { 1260 } else { 620 }, 17);
    let of = |group: &str, kind: &str| s.rows.iter().filter(|r| r.group == group && r.id.starts_with(kind) && r.values.iter().flatten().any(|v| *v != 0.0)).collect::<Vec<_>>();
    let mut drawn: Vec<Drawn<'_>> = Vec::new();
    for (what, kind, colours) in [(WASTE, "done ", &WASTES[..]), (COAL, "done ", &COALS), (PRODUCT, "product ", &PRODUCTS)] {
        let rows = of(what, kind);
        if v.headline.iter().any(|h| h.what == what) {
            drawn.push(Drawn { title: what.into(), rows, colours, most: None });
        } else {
            // In different units they can't be stacked, so each is its own.
            drawn.extend(rows.into_iter().enumerate().map(|(k, r)| Drawn { title: r.name.clone(), rows: vec![r], colours: &colours[k % colours.len()..], most: None }));
        }
    }
    let ratio: Vec<&ReportRow> = s.rows.iter().filter(|r| r.id == "strip ratio").collect();
    let most = ratio.first().and_then(|r| r.total).map(|t| t * RATIO_MOST).filter(|m| *m > 0.0 && ratio[0].values.iter().flatten().any(|v| v > m));
    drawn.push(Drawn { title: "Strip ratio".into(), rows: ratio, colours: &[GREY], most });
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
        chart.y_axis().set_num_format(if amount { "#,##0," } else { "0.0" }).set_min(0).set_major_gridlines_line(ChartLine::new().set_color(Color::RGB(0xe3e6ea)));
        if let Some(most) = most {
            chart.y_axis().set_max(*most);
        }
        chart.set_width(width).set_height(300);
        let (across, under) = if long { (0, k as u32) } else { (k as u16 % 2 * 10, k as u32 / 2) };
        let row = 4 + under * down;
        ws.insert_chart(row - 1, across, &chart)?;
        if let Some(most) = most {
            say(ws, row + 15, across, &format!("Drawn no higher than {most:.1}, four times the run's. The Monthly sheet has every month's."), &l.mut_)?;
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
fn tasks(book: &mut Workbook, t: &ReportTasks, sheets: &[TaskSheet], of: &str, old: bool, l: &Looks) -> Result<(), XlsxError> {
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
    let (amount, hours, field) = (Format::new().set_num_format("#,##0.0"), Format::new().set_num_format("#,##0.00"), Format::new().set_num_format("#,##0.00"));
    let units: Vec<String> = t.processes.iter().map(|p| unit_words(&p.unit)).collect();
    // To the second, as a start a moment short of the minute would show the one before.
    let at = |hour: f64| t.first_day + (hour * 3_600.0).round() / 86_400.0;
    let mut from = 0;
    for TaskSheet { name, last } in sheets {
        let ws = book.add_worksheet();
        begin(ws, name, name, of, old, l)?;
        for r in from..from + (last - TASK_HEADS) as usize {
            let (row, p) = (TASK_HEADS + (r - from) as u32, t.process[r] as usize);
            ws.write_number(row, 0, (r + 1) as f64)?;
            ws.write_string(row, 1, &t.processes[p].name)?;
            ws.write_number_with_format(row, 2, t.done[r], &amount)?;
            ws.write_string(row, 3, &units[p])?;
            ws.write_string(row, 4, &t.units[t.unit[r] as usize])?;
            let mut c = 5;
            for w in &t.leaves[t.leaf[r] as usize] {
                ws.write_string(row, c, w)?;
                c += 1;
            }
            ws.write_number_with_format(row, c, at(t.start[r]), &l.stamp)?;
            ws.write_number_with_format(row, c + 1, at(t.finish[r]), &l.stamp)?;
            ws.write_number_with_format(row, c + 2, t.hours[r], &hours)?;
            for (k, f) in t.fields.iter().enumerate() {
                if let Some(v) = f.each[r] {
                    ws.write_number_with_format(row, c + 3 + k as u16, v, &field)?;
                }
            }
        }
        from += (last - TASK_HEADS) as usize;
        let table = Table::new().set_name(name.replace(' ', "_")).set_style(TableStyle::Light1).set_banded_rows(false).set_columns(&columns);
        ws.add_table(TASK_HEADS - 1, 0, last - 1, heads.len() as u16 - 1, &table)?;
        ws.set_column_range_width(0, heads.len() as u16 - 1, 14)?;
        ws.set_column_range_width(5 + t.levels.len() as u16, 6 + t.levels.len() as u16, 17)?;
        ws.set_freeze_panes(TASK_HEADS, 0)?;
        ws.set_repeat_rows(TASK_HEADS - 1, TASK_HEADS - 1)?;
    }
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
fn checks(ws: &mut Worksheet, v: &ScheduleReportView, all: &[Checked], l: &Looks) -> Result<(), XlsxError> {
    for (c, words) in ["Check", "Unit", "This", "Against", "Apart", "May differ by", "Must be", "Agrees"].iter().enumerate() {
        say(ws, FIRST - 1, c as u16, words, if (2..6).contains(&c) { &l.head_right } else { &l.head })?;
    }
    let (amount, within) = (Format::new().set_num_format("#,##0.000"), Format::new().set_num_format("#,##0.000").set_font_color(Color::RGB(0x5d6570)));
    for (k, x) in all.iter().enumerate() {
        let (row, c) = (FIRST + k as u32, &x.check);
        say(ws, row, 0, &c.said, &l.text)?;
        say(ws, row, 1, &unit_words(&c.unit), &l.mut_)?;
        for (at, formula, v) in [(2, &x.got, c.got), (3, &x.want, c.want)] {
            match formula {
                Some(f) => put(ws, row, at, f, Some(v), &amount)?,
                None => {
                    ws.write_number_with_format(row - 1, at, v, &amount)?;
                }
            }
        }
        put(ws, row, 4, &format!("=C{row}-D{row}"), Some(c.got - c.want), &amount)?;
        ws.write_number_with_format(row - 1, 5, c.within, &within)?;
        say(ws, row, 6, if c.at_most { "at most" } else { "the same" }, &l.mut_)?;
        let agrees = if c.at_most { format!("E{row}<=F{row}") } else { format!("ABS(E{row})<=F{row}") };
        let formula = Formula::new(format!("=IF({agrees},\"yes\",\"NO\")")).set_result(if c.ok { "yes" } else { "NO" });
        ws.write_formula_with_format(row - 1, 7, formula, if c.ok { &l.text } else { &l.warn })?;
    }
    say(ws, FIRST - 1, 9, "What it ran on", &l.head)?;
    say(ws, FIRST - 1, 10, "Table", &l.head)?;
    for (k, r) in v.read.iter().enumerate() {
        say(ws, FIRST + k as u32, 9, r.part, &l.text)?;
        say(ws, FIRST + k as u32, 10, &r.name, &l.text)?;
    }
    for (c, width) in [(0, 62), (1, 9), (2, 18), (3, 18), (4, 14), (5, 14), (6, 10), (7, 9), (8, 4), (9, 20), (10, 30)] {
        ws.set_column_width(c, width)?;
    }
    ws.set_freeze_panes(FIRST - 1 - 1, 1)?;
    Ok(())
}

/// The workbook: the same sheets in the same order whatever the report's, those it hasn't left out. The Summary, the months its
/// years are added from and the tasks are always there.
fn workbook(v: &ScheduleReportView, t: &ReportTasks, made: &PageMade, rows_a_sheet: usize) -> Result<Vec<u8>, XlsxError> {
    let has = |s: ReportSection| v.sections.contains(&s);
    let mut sheets = Vec::new();
    for (name, sheet, there) in [
        ("Physicals", &v.physicals, has(ReportSection::Physicals)),
        ("Monthly", &v.by_month, true),
        ("By pit", &v.pits, has(ReportSection::ByPit)),
        ("Equipment", &v.equipment, has(ReportSection::Equipment)),
        ("Trucks", &v.trucks, has(ReportSection::Trucks)),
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
    let later = v.sections.iter().filter(|s| matches!(s, ReportSection::Gantt | ReportSection::Pictures | ReportSection::Cases)).map(|s| format!("{}, as the workbook can't show it yet", s.words()));
    let left: Vec<String> = v.left_out.iter().map(|l| format!("{}, as {}", l.words, l.why)).chain(later).collect();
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
    let ws = book.add_worksheet();
    begin(ws, "Summary", &format!("{}: {}", v.scenario, v.report), &format!("{}.", capital(&ran)), old, &l)?;
    let last = has(ReportSection::Checks).then(|| FIRST + all.len() as u32 - 1);
    summary(ws, v, monthly, last, &notes, &l)?;
    if has(ReportSection::Charts) {
        let ws = book.add_worksheet();
        begin(ws, "Charts", "Charts by month", &of, old, &l)?;
        charts(ws, v, monthly, &l)?;
    }
    for p in &sheets {
        let ws = book.add_worksheet();
        begin(ws, p.name, if p.name == "Monthly" { "Physicals by month" } else { p.name }, &of, old, &l)?;
        periods(ws, p, &l)?;
    }
    tasks(&mut book, t, &full, &of, old, &l)?;
    if has(ReportSection::Checks) {
        let ws = book.add_worksheet();
        begin(ws, "Checks", "Checks, and what it ran on", &of, old, &l)?;
        checks(ws, v, &all, &l)?;
    }
    book.save_to_buffer()
}
