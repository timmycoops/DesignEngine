//! A scenario's report as one HTML page (decision 0138, RP2): what [`schedule_report`] worked out, laid out to read on a screen or
//! print on A3 or A4 landscape. It fetches nothing and has no script, so it opens anywhere, as it is, with no network.
//!
//! Nothing is worked out here but how many places a figure is shown to. Tonnes and BCM are shown in thousands, and hovering a
//! figure gives it whole. A table too wide for paper is printed in blocks of periods, one under another, so none is cut off.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use zd_core::ObjectId;

use crate::builtin::{COAL, PRODUCT, ReportAsk, ReportRow, ReportSection, ReportSheet, RowMade, ScheduleReportView, WAITED, WASTE, schedule_ran_at, schedule_report};
use crate::report::{civil, file_safe, now_ms};
use crate::report_html::{esc, fixed};
use crate::table_report_html::Axis;
use crate::{CommandError, Session};

/// The most periods a printed table has across, its total beside them: what fits A4 landscape and can still be read.
pub const PERIODS_ACROSS: usize = 12;

/// How far up a strip ratio's chart goes, in times the whole run's: a month of prestrip with a truck of coal in it would flatten
/// every other.
pub(crate) const RATIO_MOST: f64 = 4.0;

/// The colours of a chart's parts, in order, each set checked for colour-blind readers; past the last they're drawn as one.
pub(crate) const WASTES: [&str; 6] = ["#f47230", "#00b894", "#f2a600", "#6a4ce2", "#ee7fac", "#008a17"];
pub(crate) const COALS: [&str; 6] = ["#3a4048", "#f2a600", "#257de0", "#00b894", "#ec4647", "#6a4ce2"];
pub(crate) const PRODUCTS: [&str; 6] = ["#257de0", "#f2a600", "#00b894", "#6a4ce2", "#ec4647", "#008a17"];
pub(crate) const GREY: &str = "#8b93a0";

const STYLE: &str = r#"
:root{color-scheme:light;--ink:#1b1f24;--mut:#5d6570;--line:#e3e6ea;--rule:#aab1bb;--ok:#1e7b45;--bad:#b3261e}
*{box-sizing:border-box}body{margin:0;background:#fff;color:var(--ink);font:14px/1.5 "Segoe UI",system-ui,sans-serif}
main{max-width:1240px;margin:0 auto;padding:28px 32px 48px}
h1{font-size:27px;line-height:1.15;margin:2px 0 6px}h2{font-size:17px;margin:34px 0 8px}h3{font-size:13.5px;margin:0 0 4px}p{margin:0 0 8px;max-width:85ch}
.mut{color:var(--mut);font-size:12.5px}.bar{border-radius:7px;padding:9px 14px;margin:12px 0 0;background:#fbeccb;color:#5d3d00;font-size:13.5px}.bar.bad{background:#fbe4e2;color:#7d1710}.bar.note{background:#f1f3f5;color:#3c434b}
.top{display:grid;grid-template-columns:repeat(auto-fit,minmax(130px,1fr));gap:12px 28px;border-top:2px solid var(--ink);margin-top:18px;padding-top:12px}
.top b{display:block;font-size:25px;line-height:1.2;font-weight:600;font-variant-numeric:tabular-nums}.top small{color:var(--mut);font-size:12.5px}
.scroll{overflow-x:auto}table{border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}
th,td{padding:3px 8px;border-bottom:1px solid var(--line);text-align:right;white-space:nowrap}
th{font-size:12px;font-weight:600;color:var(--mut);border-bottom-color:var(--rule)}
th:first-child,td:first-child{text-align:left;position:sticky;left:0;background:#fff;padding-left:0;min-width:210px}.on th:first-child,.on td:first-child{min-width:0}
td span{color:var(--mut);margin-left:6px;font-weight:400}tr.g td{padding-top:11px;font-weight:600;border-bottom-color:var(--rule)}tr.s td,td.t{font-weight:600}
.l{text-align:left!important}.duo{display:flex;flex-wrap:wrap;gap:18px 48px;align-items:flex-start}.ok{color:var(--ok);font-weight:600}.no{color:var(--bad);font-weight:600}.paper{display:none}
.charts{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,480px),1fr));gap:24px 32px}.charts.long{grid-template-columns:minmax(0,1fr)}
.key{display:flex;flex-wrap:wrap;gap:2px 16px;color:var(--mut);font-size:12.5px;margin-bottom:4px}.key i{width:10px;height:10px;border-radius:2px;display:inline-block;margin-right:6px}
svg{display:block;width:100%;height:auto}svg text{font:11px "Segoe UI",system-ui,sans-serif;fill:#5d6570}details{margin-top:14px}summary{cursor:pointer;color:var(--mut)}
@page{size:landscape;margin:12mm}
.end{margin-top:28px}
@media print{.end{margin-top:8px;max-width:none;font-size:11px}main{max-width:none;padding:0}body{font-size:12px;-webkit-print-color-adjust:exact;print-color-adjust:exact}h1{font-size:22px}h2{margin-top:20px;break-after:avoid}
.screen,details{display:none}.paper{display:block}.scroll{overflow:visible}.paper table{table-layout:fixed;margin-bottom:14px}table{font-size:10.5px}th{font-size:10px}th,td{padding:2px 5px}
th:first-child,td:first-child{position:static;min-width:0}.paper td:first-child{overflow:hidden;text-overflow:ellipsis}thead{display:table-header-group}tr,tbody,.chart,.bar,.top{break-inside:avoid}.any tbody{break-inside:auto}.top{grid-template-columns:none;grid-auto-flow:column;grid-auto-columns:1fr;gap:16px}.top b{font-size:19px}.charts{gap:14px 24px;grid-template-columns:1fr 1fr}.charts.long{grid-template-columns:minmax(0,1fr)}}
"#;

/// What a page says of itself, beside its figures.
#[derive(Debug, Clone, Default)]
pub struct PageMade {
    pub project: Option<String>,
    pub ran_unix_ms: Option<u64>,
    pub made_unix_ms: u64,
    pub utc_offset_minutes: i32,
}

impl Session {
    /// A scenario's report as its page, not written anywhere: what a preview shows, and what the file has. Dated in the machine's
    /// own time by `utc_offset_minutes`.
    pub fn schedule_report_page(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<String, CommandError> {
        self.report_and_page(schedule, ask, utc_offset_minutes).map(|(.., page)| page)
    }

    /// Writes a scenario's report as a page into `folder`, or the project's reports folder beside its file, as
    /// `<scenario> <report> <date> <time>.html`, never over another. Returns where it went.
    pub fn write_schedule_report(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32, folder: Option<&Path>) -> Result<PathBuf, CommandError> {
        let (view, made, page) = self.report_and_page(schedule, ask, utc_offset_minutes)?;
        self.write_report_file(&file_safe(&format!("{} {}", view.scenario, view.report)), (made.made_unix_ms, utc_offset_minutes), folder, "html", page.as_bytes())
    }

    fn report_and_page(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<(ScheduleReportView, PageMade, String), CommandError> {
        let (view, made) = self.report_made(schedule, ask, utc_offset_minutes)?;
        let page = page(&view, &made);
        Ok((view, made, page))
    }

    /// A report's figures, and what a page or a workbook says of itself beside them.
    pub(crate) fn report_made(&self, schedule: ObjectId, ask: &ReportAsk, utc_offset_minutes: i32) -> Result<(ScheduleReportView, PageMade), CommandError> {
        let view = schedule_report(self.setups(), self.project(), schedule, ask).map_err(CommandError::Invalid)?;
        let made = PageMade {
            project: self.file().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
            ran_unix_ms: schedule_ran_at(self.project(), self.log(), schedule),
            made_unix_ms: now_ms(),
            utc_offset_minutes,
        };
        Ok((view, made))
    }
}

/// How a row's figures are shown: what each is divided by, to how many places, and the unit then.
struct Shown {
    per: f64,
    places: usize,
    unit: String,
}

/// `bcm` and `m3` as they're written, whatever the table has.
pub(crate) fn unit_words(unit: &str) -> String {
    let word = |u: &str| match u.to_lowercase().as_str() {
        "bcm" | "lcm" => u.to_uppercase(),
        "m3" => "m³".into(),
        _ => u.to_string(),
    };
    unit.trim().split('/').map(word).collect::<Vec<_>>().join("/")
}

/// An amount's unit in thousands. A thousand cubic metres isn't a km³, which is a cubic kilometre.
pub(crate) fn thousands(unit: &str) -> String {
    let unit = unit_words(unit);
    if unit == "m³" { "'000 m³".into() } else { format!("k{unit}") }
}

/// Whether a unit is an amount of ground, shown in thousands and millions.
pub(crate) fn is_amount(unit: &str) -> bool {
    matches!(unit.trim().to_lowercase().as_str(), "bcm" | "lcm" | "m3" | "m³" | "t" | "tonnes")
}

fn shown(r: &ReportRow) -> Shown {
    let most = r.values.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    let unit = unit_words(&r.unit);
    if is_amount(&r.unit) {
        let places = if most >= 1e5 { 0 } else if most >= 1e4 { 1 } else { 2 };
        return Shown { per: 1e3, places, unit: thousands(&unit) };
    }
    Shown { per: 1.0, places: places_of(r), unit }
}

/// How many places a row's figures are read to, as they are.
pub(crate) fn places_of(r: &ReportRow) -> usize {
    let most = r.values.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    match unit_words(&r.unit).as_str() {
        "h" => usize::from(most < 10.0),
        "" => usize::from(r.values.iter().flatten().any(|v| (v - v.round()).abs() > 1e-6)),
        "%" if most >= 10.0 => 1,
        _ if most >= 1e3 => 0,
        _ if most >= 100.0 => 1,
        _ if most >= 1.0 => 2,
        _ => 3,
    }
}

/// A figure whole, as hovering it says.
fn whole(v: f64, unit: &str) -> String {
    let text = fixed(v, if v.abs() >= 1e3 { 0 } else { 3 });
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    format!("{text} {}", unit_words(unit)).trim_end().to_string()
}

fn cell(h: &mut String, s: &Shown, unit: &str, v: Option<f64>, class: &str) {
    match v {
        Some(v) if v.is_finite() => {
            let _ = write!(h, "<td{class} title=\"{}\">{}</td>", esc(&whole(v, unit)), fixed(v / s.per, s.places));
        }
        _ => {
            let _ = write!(h, "<td{class}>–</td>");
        }
    }
}

/// A figure in millions, or thousands where it isn't a million, as the top of the page has it.
fn big(v: f64, unit: &str) -> String {
    let unit = unit_words(unit);
    match v.abs() {
        a if !is_amount(&unit) => format!("{} {unit}", fixed(v, if unit == "%" { 1 } else if a >= 100.0 { 0 } else { 2 })),
        a if a >= 1e6 => format!("{} M{unit}", fixed(v / 1e6, if a >= 1e7 { 1 } else { 2 })),
        a => format!("{} {}", fixed(v / 1e3, if a >= 1e5 { 0 } else { 1 }), thousands(&unit)),
    }
}

/// `2027-08-05 00:00` as `5 Aug 2027`.
pub(crate) fn day(stamp: &str) -> String {
    let date = stamp.split(' ').next().unwrap_or(stamp);
    date.parse::<chrono::NaiveDate>().map_or_else(|_| stamp.to_string(), |d| d.format("%-d %b %Y").to_string())
}

pub(crate) fn when(unix_ms: u64, utc_offset_minutes: i32) -> String {
    let (date, time) = civil(unix_ms, utc_offset_minutes);
    format!("{} {time}", day(&date))
}

pub(crate) fn list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The page.
pub fn page(v: &ScheduleReportView, made: &PageMade) -> String {
    let mut h = String::with_capacity(256 * 1024);
    let title = format!("{}: {}", v.scenario, v.report);
    let _ = write!(h, "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title><style>{STYLE}</style></head><body><main>", esc(&title));
    head(&mut h, v, made, &title);
    let mut later = Vec::new();
    for section in &v.sections {
        match section {
            ReportSection::Summary => summary(&mut h, v),
            ReportSection::Physicals => sheet(&mut h, "Physicals", "physicals", &v.physicals),
            ReportSection::Charts => charts(&mut h, v),
            ReportSection::ByPit => sheet(&mut h, "By pit", "pits", &v.pits),
            ReportSection::Equipment => sheet(&mut h, "Equipment", "equipment", &v.equipment),
            ReportSection::Trucks => sheet(&mut h, "Trucks", "trucks", &v.trucks),
            ReportSection::Checks => checks(&mut h, v),
            ReportSection::Gantt | ReportSection::Pictures | ReportSection::Cases => later.push(section.words()),
        }
    }
    let left = v.left_out.iter().map(|l| format!("{}, as {}", l.words, l.why)).chain(later.iter().map(|w| format!("{w}, as the page can't show it yet"))).collect::<Vec<_>>();
    if !left.is_empty() {
        let _ = write!(h, "<h2>Left out</h2><p id=\"left-out\">{}.</p>", esc(&left.join("; ")));
    }
    let licensed = zd_io::licence_stamp().map(|s| format!(" {}.", esc(&s))).unwrap_or_default();
    let _ = write!(h, "<p class=\"mut end\">Made by Zovlyn Pit Design.{licensed} A quality's total is weighted by its tonnes, and a ratio's is one total over the other, never an average of the periods.<span class=\"screen\"> Hover a figure to see it whole.</span></p></main></body></html>");
    h
}

fn head(h: &mut String, v: &ScheduleReportView, made: &PageMade, title: &str) {
    let ran = made.ran_unix_ms.map_or_else(|| "run at a time this project's log doesn't say".into(), |ms| format!("run {}", when(ms, made.utc_offset_minutes)));
    let project = made.project.as_deref().map(|p| format!("{} · ", esc(p))).unwrap_or_default();
    let _ = write!(h, "<header><h1>{}</h1><div class=\"mut\">{project}{ran} · made {} · by {}, years from {}</div>", esc(title), when(made.made_unix_ms, made.utc_offset_minutes), v.by, v.year_starts);
    if !v.changed.is_empty() {
        let said: Vec<String> = v.changed.iter().map(|c| c.said.clone()).collect();
        let _ = write!(h, "<div class=\"bar\" id=\"changed\"><b>From a run older than its setup.</b> {}. Run it again for figures that match.</div>", esc(&capital(&list(&said))));
    }
    let apart = v.checks.iter().filter(|c| !c.ok).count();
    if apart > 0 {
        let _ = write!(h, "<div class=\"bar bad\" id=\"apart\"><b>{apart} check{} agree.</b> {}.</div>", if apart == 1 { " doesn't" } else { "s don't" }, esc(&list(&v.checks.iter().filter(|c| !c.ok).map(|c| c.said.clone()).collect::<Vec<_>>())));
    }
    for said in &v.said {
        let _ = write!(h, "<div class=\"bar note\">{}.</div>", esc(&capital(said)));
    }
    let _ = write!(h, "<div class=\"top\" id=\"top\"><div><b>{}</b><small>Finish</small></div>", day(&v.end));
    for (what, r, total) in headline(v) {
        let _ = write!(h, "<div><b title=\"{}\">{}</b><small>{what}</small></div>", esc(&whole(total, &r.unit)), esc(&big(total, &r.unit)));
    }
    h.push_str("</div></header>");
}

pub(crate) fn capital(words: &str) -> String {
    let mut c = words.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// The figures at the top, each with the row it's the total of.
fn headline(v: &ScheduleReportView) -> impl Iterator<Item = (&'static str, &ReportRow, f64)> {
    v.headline.iter().filter_map(|x| {
        let r = v.physicals.rows.iter().find(|r| r.id == x.row)?;
        Some((x.what, r, r.total?))
    })
}

/// What it comes to in a sentence or two, then by year.
fn summary(h: &mut String, v: &ScheduleReportView) {
    let of = |what: &str| headline(v).find(|(w, ..)| *w == what).map(|(_, r, t)| big(t, &r.unit));
    let mut words = format!("{} finishes on {}", v.scenario, day(&v.end));
    match (of(WASTE), of(COAL)) {
        (Some(waste), Some(coal)) => words.push_str(&format!(", digging {waste} of waste for {coal} of coal")),
        (Some(one), None) => words.push_str(&format!(", digging {one} of waste")),
        (None, Some(one)) => words.push_str(&format!(", digging {one} of coal")),
        (None, None) => {}
    }
    if let Some(ratio) = of("Strip ratio") {
        words.push_str(&format!(", a strip ratio of {ratio}"));
    }
    words.push('.');
    if let Some(made) = of(PRODUCT) {
        words.push_str(&format!(" It makes {made} of product{}.", of("Yield").map(|y| format!(" at a yield of {y}")).unwrap_or_default()));
    }
    // One unit's own wait, or all of them.
    if let Some(waited) = v.trucks.rows.iter().rfind(|r| r.group == WAITED).and_then(|r| r.total) {
        words.push_str(&format!(" Its units wait {} hours for trucks.", fixed(waited, 0)));
    }
    let _ = write!(h, "<section><h2>Summary</h2><p id=\"said\">{}</p>", esc(&words));
    let products = v.by_year.rows.iter().filter(|r| r.id.starts_with("product ")).count();
    let rows: Vec<&ReportRow> = v.by_year.rows.iter().filter(|r| v.headline.iter().any(|x| x.row == r.id) || products > 1 && r.id.starts_with("product ")).collect();
    table(h, "by_year", &v.by_year, &rows, false);
    h.push_str("</section>");
}

fn sheet(h: &mut String, title: &str, id: &str, s: &ReportSheet) {
    let rows: Vec<&ReportRow> = s.rows.iter().filter(|r| !r.behind).collect();
    let _ = write!(h, "<section><h2>{title}</h2>");
    table(h, id, s, &rows, true);
    h.push_str("</section>");
}

/// A sheet's rows as a table that scrolls on a screen, and in blocks of periods on paper where it's too wide for one.
fn table(h: &mut String, id: &str, s: &ReportSheet, rows: &[&ReportRow], grouped: bool) {
    let n = s.labels.len();
    let how: Vec<Shown> = rows.iter().map(|r| shown(r)).collect();
    let one = |h: &mut String, periods: std::ops::Range<usize>, total: bool| {
        // Every column the same width, so a short block lines up with those above it and a short table isn't spread out.
        let across = periods.len() + usize::from(total);
        let _ = write!(h, "<table data-sheet=\"{id}\" style=\"width:{}%\"><colgroup><col style=\"width:{}%\"></colgroup><thead><tr><th></th>", 22 + 6 * across, 2200 / (22 + 6 * across));
        for p in periods.clone() {
            let _ = write!(h, "<th title=\"{} to {}\">{}</th>", day(&s.from[p]), day(&s.to[p]), esc(&s.labels[p]));
        }
        // A body a group, which paper keeps on one page.
        h.push_str(if total { "<th>Total</th></tr></thead><tbody>" } else { "</tr></thead><tbody>" });
        let mut group = "";
        for (r, how) in rows.iter().zip(&how) {
            if grouped && r.group != group {
                if !group.is_empty() {
                    h.push_str("</tbody><tbody>");
                }
                group = &r.group;
                let _ = write!(h, "<tr class=\"g\"><td>{}</td>{}</tr>", esc(group), "<td></td>".repeat(across));
            }
            let sum = if matches!(r.made, RowMade::Sum { .. }) { " class=\"s\"" } else { "" };
            let _ = write!(h, "<tr{sum} data-row=\"{}\"><td>{}<span>{}</span></td>", esc(&r.id), esc(&r.name), esc(&how.unit));
            for p in periods.clone() {
                cell(h, how, &r.unit, r.values[p], "");
            }
            if total && r.made == RowMade::Alone {
                h.push_str("<td class=\"t\"></td>");
            } else if total {
                cell(h, how, &r.unit, r.total, " class=\"t\"");
            }
            h.push_str("</tr>");
        }
        h.push_str("</tbody></table>");
    };
    if n <= PERIODS_ACROSS {
        h.push_str("<div class=\"scroll\">");
        one(h, 0..n, true);
        h.push_str("</div>");
        return;
    }
    h.push_str("<div class=\"scroll screen\">");
    one(h, 0..n, true);
    h.push_str("</div><div class=\"paper\">");
    for from in (0..n).step_by(PERIODS_ACROSS) {
        let to = n.min(from + PERIODS_ACROSS);
        one(h, from..to, to == n);
    }
    h.push_str("</div>");
}

/// Waste, coal, product and strip ratio, always by month: bars of a month beside bars of a quarter look like a jump in the mining.
fn charts(h: &mut String, v: &ScheduleReportView) {
    let s = &v.by_month;
    let long = s.labels.len() > 36;
    let of = |group: &str, kind: &str| s.rows.iter().filter(|r| r.group == group && r.id.starts_with(kind) && r.values.iter().flatten().any(|v| *v != 0.0)).collect::<Vec<_>>();
    let adds = |what: &str| v.headline.iter().any(|x| x.what == what);
    let _ = write!(h, "<section><h2>Charts</h2><div class=\"charts{}\">", if long { " long" } else { "" });
    for (what, kind, colours) in [(WASTE, "done ", &WASTES), (COAL, "done ", &COALS), (PRODUCT, "product ", &PRODUCTS)] {
        let rows = of(what, kind);
        if adds(what) {
            columns(h, what, s, &rows, colours, None, long);
        } else {
            // In different units they can't be stacked, so each is its own.
            for (k, r) in rows.iter().enumerate() {
                columns(h, &r.name, s, &[r], &colours[k % colours.len()..], None, long);
            }
        }
    }
    let ratio: Vec<&ReportRow> = s.rows.iter().filter(|r| r.id == "strip ratio").collect();
    columns(h, "Strip ratio", s, &ratio, &[GREY], ratio.first().and_then(|r| r.total).map(|t| t * RATIO_MOST), long);
    h.push_str("</div>");
    if v.by != "months" {
        h.push_str("<details><summary>The charts' figures, by month</summary>");
        let rows: Vec<&ReportRow> = s.rows.iter().filter(|r| !r.behind).collect();
        table(h, "by_month", s, &rows, true);
        h.push_str("</details>");
    }
    h.push_str("</section>");
}

const TOP: f64 = 8.0;
const PLOT: f64 = 170.0;

/// Columns a month, one row on another. Past `most` a column is drawn to the top and its figure said under the chart.
fn columns(h: &mut String, title: &str, s: &ReportSheet, rows: &[&ReportRow], colours: &[&str], most: Option<f64>, long: bool) {
    let n = s.labels.len();
    let Some(first) = rows.first().filter(|_| n > 0) else { return };
    let (per, unit) = if is_amount(&first.unit) { (1e3, thousands(&first.unit)) } else { (1.0, unit_words(&first.unit)) };
    // The last colour's parts are drawn as one where there are more parts than colours.
    let parts = rows.len().min(colours.len());
    let folded = rows.len() > parts;
    let at = |k: usize, p: usize| -> f64 {
        let last = if folded && k + 1 == parts { rows.len() } else { k + 1 };
        rows[k..last].iter().map(|r| r.values[p].unwrap_or(0.0)).sum::<f64>() / per
    };
    let name = |k: usize| if folded && k + 1 == parts { format!("{} others", rows.len() - k) } else { rows[k].name.clone() };
    let tallest = (0..n).map(|p| (0..parts).map(|k| at(k, p)).sum::<f64>()).fold(0.0, f64::max);
    let cut = most.filter(|m| *m > 0.0 && tallest > *m);
    let axis = Axis::over(0.0, cut.unwrap_or(tallest), true);
    let width = if long { 1176.0 } else { 560.0 };
    let left = 14.0 + 6.4 * axis.ticks().iter().map(|t| axis.words(*t).chars().count()).max().unwrap_or(1) as f64;
    let (band, y) = ((width - left) / n as f64, |v: f64| TOP + PLOT * (1.0 - v.min(axis.hi) / axis.hi));
    let _ = write!(h, "<div class=\"chart\" data-chart=\"{0}\"><h3>{0}, {1}</h3>", esc(title), esc(&unit));
    if parts > 1 {
        h.push_str("<div class=\"key\">");
        for (k, colour) in colours.iter().enumerate().take(parts) {
            let _ = write!(h, "<span><i style=\"background:{colour}\"></i>{}</span>", esc(&name(k)));
        }
        h.push_str("</div>");
    }
    let _ = write!(h, "<svg viewBox=\"0 0 {width} {}\" role=\"img\" aria-label=\"{} by month, {}\">", TOP + PLOT + 22.0, esc(title), esc(&unit));
    for t in axis.ticks() {
        let _ = write!(h, "<line x1=\"{left:.1}\" x2=\"{width}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#e3e6ea\"/><text x=\"{1:.1}\" y=\"{2:.1}\" text-anchor=\"end\">{3}</text>", y(t), left - 6.0, y(t) + 4.0, axis.words(t));
    }
    let gap = (band * 0.2).min(3.0);
    for (p, period) in s.labels.iter().enumerate() {
        let mut under = 0.0;
        for (k, colour) in colours.iter().enumerate().take(parts) {
            let v = at(k, p);
            if v <= 0.0 {
                continue;
            }
            let (bottom, top) = (y(under), y(under + v));
            // A gap between two parts, where there's room for one.
            let between = if under > 0.0 && bottom - top > 3.0 { 1.5 } else { 0.0 };
            let _ = write!(h, "<rect x=\"{:.2}\" y=\"{top:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{colour}\"><title>{}, {}: {}</title></rect>", left + p as f64 * band + gap / 2.0, band - gap, bottom - top - between, esc(&name(k)), esc(period), esc(&whole(v * per, &first.unit)));
            under += v;
        }
    }
    let every = (54.0 / band).ceil().max(1.0) as usize;
    for p in (0..n).step_by(every) {
        let x = (left + (p as f64 + 0.5) * band).clamp(left + 16.0, width - 18.0);
        let _ = write!(h, "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>", TOP + PLOT + 16.0, esc(&s.labels[p]));
    }
    h.push_str("</svg>");
    if let Some(cut) = cut {
        let past: Vec<String> = (0..n).filter(|&p| at(0, p) > cut).map(|p| format!("{} {}", s.labels[p], fixed(at(0, p), 1))).collect();
        let more = past.len().saturating_sub(4);
        let _ = write!(h, "<div class=\"mut\">Off the top: {}{}.</div>", esc(&past[..past.len() - more].join(", ")), if more > 0 { format!(", and {more} more") } else { String::new() });
    }
    h.push_str("</div>");
}

/// Every check with its two figures, those that don't agree first, then what the run was made from.
fn checks(h: &mut String, v: &ScheduleReportView) {
    h.push_str("<section><h2>Checks, and what it ran on</h2><div class=\"duo any\"><div class=\"scroll\"><table data-sheet=\"checks\"><thead><tr><th>Check</th><th>This</th><th>Against</th><th>Apart</th><th></th></tr></thead><tbody>");
    let (ok, apart): (Vec<_>, Vec<_>) = v.checks.iter().partition(|c| c.ok);
    for c in apart.into_iter().chain(ok) {
        let places = if c.want.abs() >= 1e3 { 0 } else { 1 };
        let (unit, most) = (unit_words(&c.unit), if c.at_most { "at most " } else { "" });
        let (class, words) = if c.ok { ("ok", "✓") } else { ("no", "✗ look") };
        // To a thousandth where it doesn't agree, so a small one isn't shown as none.
        let _ = write!(h, "<tr><td>{}<span>{}</span></td><td>{}</td><td>{most}{}</td><td>{}</td><td class=\"{class}\">{words}</td></tr>", esc(&c.said), esc(&unit), fixed(c.got, places), fixed(c.want, places), fixed(c.got - c.want, if c.ok { places } else { 3 }));
    }
    h.push_str("</tbody></table></div><div class=\"scroll\"><table class=\"on\"><thead><tr><th>What it ran on</th><th class=\"l\">Table</th></tr></thead><tbody>");
    for r in &v.read {
        let _ = write!(h, "<tr><td>{}</td><td class=\"l\">{}</td></tr>", esc(r.part), esc(&r.name));
    }
    let _ = write!(h, "<tr><td>Tasks</td><td class=\"l\">{}</td></tr></tbody></table></div></div></section>", fixed(v.tasks as f64, 0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(unit: &str, values: &[f64]) -> ReportRow {
        ReportRow { id: "x".into(), group: "G".into(), name: "X".into(), unit: unit.into(), made: RowMade::Adds, values: values.iter().copied().map(Some).collect(), total: None, behind: false }
    }

    #[test]
    fn figures_are_shown_to_the_places_a_planner_reads() {
        for (unit, v, want) in [("bcm", 540_000.4, "540 kBCM"), ("t", 38_400.0, "38.4 kt"), ("t", 960.0, "0.96 kt"), ("bcm/t", 2.5, "2.50 BCM/t"), ("%", 16.6667, "16.7 %"), ("%", 0.55, "0.550 %"), ("kcal/kg", 5_600.0, "5,600 kcal/kg"), ("h", 744.0, "744 h"), ("h", 4.8, "4.8 h"), ("", 4.0, "4 "), ("", 4.05, "4.0 "), ("m3", 540_000.0, "540 '000 m³"), ("m3/t", 2.5, "2.50 m³/t")] {
            let s = shown(&row(unit, &[v]));
            assert_eq!(format!("{} {}", fixed(v / s.per, s.places), s.unit), want);
        }
        assert_eq!((big(720_000.0, "bcm").as_str(), big(2.88e6, "t").as_str(), big(45.63e6, "m3").as_str(), big(2.5, "bcm/t").as_str()), ("720 kBCM", "2.88 Mt", "45.6 Mm³", "2.50 BCM/t"));
        assert_eq!((whole(249_600.0, "t").as_str(), whole(0.0, "h").as_str(), whole(4.8, "").as_str()), ("249,600 t", "0 h", "4.8"));
    }

    #[test]
    fn days_and_lists_read_as_words() {
        assert_eq!((day("2027-08-05 00:00").as_str(), day("no day").as_str()), ("5 Aug 2027", "no day"));
        assert_eq!(list(&["a".into(), "b".into(), "c".into()]), "a, b and c");
    }

    /// A month past the most is drawn to the top of the chart and said, not left to flatten the others or cut quietly.
    #[test]
    fn a_strip_ratio_off_the_top_is_said() {
        let s = ReportSheet { labels: vec!["Jan 27".into(), "Feb 27".into()], from: vec!["2027-01-01".into(), "2027-02-01".into()], to: vec!["2027-01-31".into(), "2027-02-28".into()], years: vec![None, None], rows: Vec::new() };
        let (mut h, r) = (String::new(), row("BCM/t", &[312.4, 5.0]));
        columns(&mut h, "Strip ratio", &s, &[&r], &[GREY], Some(20.0), false);
        assert!(h.contains("Off the top: Jan 27 312.4.") && h.contains("y=\"8.00\"") && h.contains("Jan 27: 312.4 BCM/t"), "{h}");
        let mut h = String::new();
        columns(&mut h, "Strip ratio", &s, &[&r], &[GREY], Some(400.0), false);
        assert!(!h.contains("Off the top"));
    }

    /// Seven parts on six colours: the sixth is the last two as one, and what's drawn still adds up.
    #[test]
    fn more_parts_than_colours_are_drawn_as_one() {
        let s = ReportSheet { labels: vec!["Jan 27".into()], from: vec!["2027-01-01".into()], to: vec!["2027-01-31".into()], years: vec![None], rows: Vec::new() };
        let rows: Vec<ReportRow> = (1..=7).map(|k| ReportRow { name: format!("P{k}"), ..row("t", &[1e5 * f64::from(k)]) }).collect();
        let mut h = String::new();
        columns(&mut h, "Product", &s, &rows.iter().collect::<Vec<_>>(), &PRODUCTS, None, false);
        assert!(h.contains("2 others, Jan 27: 1,300,000 t") && !h.contains("P6") && h.matches("<rect").count() == 6, "{h}");
    }
}
