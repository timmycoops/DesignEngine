//! A table's report as one HTML page (decision 0117, workstream 3c-a): the workflow report's look and script (0068),
//! nothing fetched, and each saved chart drawn here as inline SVG from its worked-out marks, in the Analyse tab's colours,
//! order and labels (not its pixels: Copy picture on Analyse gives the screen's own). Every mark has its value as a
//! tooltip, and its numbers are in a table under it that sorts and saves as CSV.

use std::fmt::Write;

use crate::report::civil;
use crate::report_html::{SCRIPT, STYLE, esc, fixed};
use crate::table_chart::ChartView;
use crate::table_checks::CheckOutcome;
use crate::table_report::{ReportChart, TableReport};

/// The Analyse tab's series colours (`app/src/panels/analyse.ts`), light and dark, taken in order as the screen takes
/// them where a chart is of several fields. One told apart by a field's words has its legend's colours in their place.
pub const SERIES_LIGHT: [&str; 8] = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"];
pub const SERIES_DARK: [&str; 8] = ["#338ced", "#e76624", "#00a888", "#d28e05", "#e24d8b", "#0aac23", "#9887ef", "#eb6263"];

/// The drawing's width in SVG units; it scales to the page.
pub const WIDTH: f64 = 880.0;
/// The plot's height, between its top and its axis.
pub const PLOT_HEIGHT: f64 = 260.0;
const TOP: f64 = 10.0;
const BOTTOM: f64 = 46.0;
const RIGHT: f64 = 16.0;
/// The widest a bar is drawn, as on Analyse.
const BAR_MOST: f64 = 48.0;
/// Past this many points a scatter's points are drawn small and without a tooltip each.
const MANY_POINTS: usize = 5_000;

/// Which of its colours a chart's `k`th series or group has: its own of the legend's, or the next of the eight.
fn slot(v: &ChartView, k: usize) -> usize {
    if v.by.is_some() { k } else { k % SERIES_LIGHT.len() }
}

/// A chart's own colours put in place of the page's.
fn own_colours(c: &ReportChart) -> String {
    if c.colours.is_empty() {
        return String::new();
    }
    let mut s = String::from(" style=\"");
    for (k, [r, g, b]) in c.colours.iter().enumerate() {
        let _ = write!(s, "--s{k}:#{r:02x}{g:02x}{b:02x};");
    }
    s.push('"');
    s
}

/// The page's style, for charts of up to this many colours.
fn style(most: usize) -> String {
    let mut s = String::from(":root{");
    for (i, c) in SERIES_LIGHT.iter().enumerate() {
        let _ = write!(s, "--s{i}:{c};");
    }
    s.push_str("}@media (prefers-color-scheme:dark){:root{");
    for (i, c) in SERIES_DARK.iter().enumerate() {
        let _ = write!(s, "--s{i}:{c};");
    }
    s.push_str("}}");
    for i in 0..most.max(SERIES_LIGHT.len()) {
        let _ = write!(s, ".f{i}{{fill:var(--s{i})}}.k{i}{{stroke:var(--s{i})}}.b{i}{{background:var(--s{i})}}");
    }
    s.push_str(
        r#"
h3{font-size:14px;margin:18px 0 2px}
.chart svg{width:100%;height:auto;display:block;margin:4px 0}
.chart svg text{fill:var(--mut);font:11px "Segoe UI",system-ui,sans-serif}.chart svg text.name{fill:var(--fg)}
.chart svg .ax{stroke:var(--fg);stroke-opacity:.5}.chart svg .grid{stroke:var(--line)}
.chart svg .sp{stroke:var(--bg);stroke-width:1}.chart svg .ln{fill:none;stroke-width:2}.chart svg .dot{stroke:var(--bg);stroke-width:1.5}
.chart svg .pt{fill-opacity:.8}
.legend{font-size:12px;margin:4px 0}.legend span{margin-right:14px;white-space:nowrap}.legend i{display:inline-block;width:10px;height:10px;border-radius:2px;margin-right:5px;vertical-align:-1px}
.said{color:var(--warn)}.bad{color:var(--bad)}
.line{display:grid;grid-template-columns:18px 1fr;gap:0 6px;padding:2px 0}.line .ok{color:var(--ok)}.line .no{color:var(--warn)}
@media print{.chart{break-inside:avoid}}
"#,
    );
    s
}

/// The page.
pub fn page(r: &TableReport) -> String {
    let mut h = String::with_capacity(64 * 1024);
    let (date, time) = civil(r.made_unix_ms, r.utc_offset_minutes);
    let _ = write!(h, "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} · table report</title><style>{STYLE}{}</style></head><body><div class=\"wrap\">", esc(&r.table), style(r.charts.iter().map(|c| c.colours.len()).max().unwrap_or(0)));
    let licensed = zd_io::licence_stamp().map(|s| format!(" · {}", esc(&s))).unwrap_or_default();
    let _ = write!(h, "<div class=\"mut\">Zovlyn Pit Design · table report{licensed}</div><h1>{}</h1>", esc(&r.table));
    let ran = match r.last_run_unix_ms {
        Some(ms) => {
            let (d, t) = civil(ms, r.utc_offset_minutes);
            format!("last run {d} {t}")
        }
        None => "not run in this project's log".into(),
    };
    let levels = if r.levels.is_empty() { "no levels".to_string() } else { format!("levels {}", esc(&r.levels.join(" › "))) };
    let _ = write!(h, "<div class=\"mut\">{}{} row{} · {levels} · {ran} · made {date} {time}</div>", r.project.as_deref().map(|p| format!("{} · ", esc(p))).unwrap_or_default(), fixed(r.rows as f64, 0), s(r.rows));
    h.push_str("<div>");
    h.push_str(if r.ready.ready { "<span class=\"tag ok\">Ready for a schedule</span>" } else { "<span class=\"tag warn\">Not ready for a schedule</span>" });
    let failing = r.checks.iter().filter(|c| c.outcome == CheckOutcome::Fails).count();
    if !r.checks.is_empty() {
        let _ = match failing {
            0 => write!(h, "<span class=\"tag ok\">{} check{} pass{}</span>", r.checks.len(), s(r.checks.len()), if r.checks.len() == 1 { "es" } else { "" }),
            n => write!(h, "<span class=\"tag bad\">{n} check{} fail{}</span>", s(n), if n == 1 { "s" } else { "" }),
        };
    }
    let _ = write!(h, "<span class=\"tag\">{} chart{}</span></div>", r.charts.len(), s(r.charts.len()));
    h.push_str("<div class=\"toc\"><a href=\"#ready\">Ready for a schedule</a><a href=\"#checks\">Checks</a><a href=\"#charts\">Charts</a><a href=\"#views\">Views</a><a href=\"#made\">Inputs and steps</a></div>");
    ready(&mut h, r);
    checks(&mut h, r);
    h.push_str("<h2 id=\"charts\">Charts</h2>");
    if r.charts.is_empty() {
        h.push_str("<p class=\"mut\">No charts are saved on this table: save one on its Analyse tab and it's drawn here.</p>");
    }
    for (k, c) in r.charts.iter().enumerate() {
        chart(&mut h, c, k);
    }
    views(&mut h, r);
    made_of(&mut h, r);
    let _ = write!(h, "<p class=\"mut\" style=\"margin-top:24px\">Written by Zovlyn Pit Design from the table as it stood at {date} {time} (decision 0117). Every bar, step and bin is added up by its field's own rule, as the Grid adds a group: a quality by its tonnes, never an average of averages.</p></div><script>{SCRIPT}</script></body></html>");
    h
}

fn ready(h: &mut String, r: &TableReport) {
    let ready = &r.ready;
    h.push_str("<h2 id=\"ready\">Ready for a schedule</h2>");
    let fields = ready.schedule_fields.len();
    let head = if !ready.ready {
        format!("{} missing: {}. A schedule can't map it until each line has a tick.", ready.missing.len(), ready.missing.join(", "))
    } else if fields == 0 {
        "Ready for coal and waste only: it has no Scheduled fields.".into()
    } else {
        format!("Ready: a schedule can map it, with its {fields} Scheduled field{}.", s(fields))
    };
    let checks = if ready.checks_failing > 0 { format!(" {} check{} fail{}: it doesn't stop a schedule, but look at it first.", ready.checks_failing, s(ready.checks_failing), if ready.checks_failing == 1 { "s" } else { "" }) } else { String::new() };
    let _ = write!(h, "<div class=\"rec{}\">{}{}</div>", if ready.ready { "" } else { " bad" }, esc(&head), esc(&checks));
    for l in &ready.lines {
        let (mark, class) = if l.ok { ("✓", "ok") } else { ("!", "no") };
        let _ = write!(h, "<div class=\"line\"><b class=\"{class}\">{mark}</b><div><b>{}</b> <span class=\"mut\">{}</span></div></div>", esc(&l.title), esc(&l.said));
    }
    if fields > 0 {
        let _ = write!(h, "<details class=\"mut\"><summary>{fields} Scheduled field{}</summary>{}</details>", s(fields), esc(&ready.schedule_fields.join(", ")));
    }
}

fn checks(h: &mut String, r: &TableReport) {
    h.push_str("<h2 id=\"checks\">Checks</h2>");
    if r.checks.is_empty() {
        h.push_str("<p class=\"mut\">No checks are kept on this table.</p>");
        return;
    }
    h.push_str("<div class=\"scroll\"><table><thead><tr><th>Check</th><th class=\"l\">Result</th><th class=\"l\">What it found</th></tr></thead><tbody>");
    for c in &r.checks {
        let (words, class) = match c.outcome {
            CheckOutcome::Passes => ("passes", "ok"),
            CheckOutcome::Fails => ("fails", "bad"),
            CheckOutcome::CantTell => ("can't tell", "warn"),
        };
        let _ = write!(h, "<tr><td>{}</td><td class=\"l\"><span class=\"tag {class}\">{words}</span></td><td class=\"l\" style=\"white-space:normal\">{}</td></tr>", esc(&c.check.name), esc(&c.said));
    }
    h.push_str("</tbody></table></div>");
}

fn views(h: &mut String, r: &TableReport) {
    h.push_str("<h2 id=\"views\">Views</h2>");
    if r.views.is_empty() {
        h.push_str("<p class=\"mut\">No views are saved on this table.</p>");
    } else {
        let _ = write!(h, "<p>{}</p><p class=\"mut\">Kept on the table and named here only: a view can be thousands of rows. Open it on the table's Grid.</p>", r.views.iter().map(|v| format!("<span class=\"tag\">{}</span>", esc(v))).collect::<String>());
    }
}

fn made_of(h: &mut String, r: &TableReport) {
    h.push_str("<h2 id=\"made\">Inputs and steps</h2>");
    let list = |items: &[String]| if items.is_empty() { "none".to_string() } else { esc(&items.join(", ")) };
    let _ = write!(h, "<div><b>Inputs</b> <span class=\"mut\">{}</span></div><div><b>Steps</b> <span class=\"mut\">{}</span></div>", list(&r.inputs), list(&r.steps));
}

/// The chart's kind and what it's along, in words.
fn heading(v: &ChartView) -> String {
    match v.kind.as_str() {
        "scatter" => format!("Scatter of {} against {}", v.series.get(1).map(|s| s.name.as_str()).unwrap_or(""), v.across),
        "histogram" => format!("Histogram of {}", v.across),
        "line" => format!("Line along {}", v.across),
        _ => format!("Bars along {}", v.across),
    }
}

fn chart(h: &mut String, c: &ReportChart, k: usize) {
    let _ = write!(h, "<div class=\"chart\" id=\"chart-{k}\"{}><h3>{}</h3>", own_colours(c), esc(&c.name));
    let Some(v) = &c.view else {
        let _ = write!(h, "<p class=\"bad\">It can't be drawn: {}</p></div>", esc(c.refused.as_deref().unwrap_or("")));
        return;
    };
    let _ = write!(h, "<div class=\"mut\">{} · {} row{}</div>", esc(&heading(v)), fixed(v.rows as f64, 0), s(v.rows));
    for said in &v.said {
        let _ = write!(h, "<div class=\"said\">{}</div>", esc(said));
    }
    legend(h, v);
    h.push_str(&chart_svg(v));
    numbers(h, v, k);
    h.push_str("</div>");
}

fn legend(h: &mut String, v: &ChartView) {
    let names: Vec<&str> = if v.kind == "scatter" { v.colours.iter().map(|c| if c.is_empty() { "(none)" } else { c.as_str() }).collect() } else { v.series.iter().map(|s| s.name.as_str()).collect() };
    if names.len() < 2 && v.kind != "scatter" || names.is_empty() {
        return;
    }
    h.push_str("<div class=\"legend\">");
    for (i, n) in names.iter().enumerate() {
        let _ = write!(h, "<span><i class=\"b{}\"></i>{}</span>", slot(v, i), esc(n));
    }
    h.push_str("</div>");
}

/// A value as Analyse writes it: tonnes and BCM whole, a quality to two places, a small number to three.
pub fn value_words(v: f64) -> String {
    let a = v.abs();
    let text = fixed(v, if a >= 1000.0 { 0 } else if a >= 1.0 { 2 } else { 3 });
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
}

fn with_unit(name: &str, unit: &str) -> String {
    if unit.is_empty() { name.to_string() } else { format!("{name} ({unit})") }
}

/// Whether a chart's bars stack: bars of more than one series, each adding up, as on Analyse.
pub fn stacked(v: &ChartView) -> bool {
    v.kind == "bars" && v.series.len() > 1 && v.series.iter().all(|s| s.adds_up)
}

/// The rows under each place along: a bar's stack or group added (its series are a word each), else the first
/// series' (each field's marks hold the same rows).
fn place_rows(v: &ChartView) -> Vec<usize> {
    (0..v.categories.len()).map(|i| if v.kind == "bars" { v.series.iter().map(|s| s.marks.get(i).map_or(0, |m| m.rows)).sum() } else { v.series.first().and_then(|s| s.marks.get(i)).map_or(0, |m| m.rows) }).collect()
}

/// The numbers under a chart: a row a bar, step or bin, a column a series, then their total where they add up and the
/// rows under each. A scatter's points are rows: it says how many.
fn numbers(h: &mut String, v: &ChartView, k: usize) {
    if v.kind == "scatter" {
        let _ = write!(h, "<p class=\"mut\">{} point{} drawn of {} row{} with both values.</p>", fixed(v.points.len() as f64, 0), s(v.points.len()), fixed(v.of.unwrap_or(0) as f64, 0), s(v.of.unwrap_or(0)));
        return;
    }
    if v.categories.is_empty() {
        return;
    }
    let id = format!("numbers-{k}");
    let total_column = stacked(v);
    let _ = write!(h, "<div class=\"scroll\"><table class=\"sortable\" id=\"{id}\"><thead><tr><th>{}</th>", esc(&v.across));
    for sr in &v.series {
        let _ = write!(h, "<th>{}</th>", esc(&with_unit(&sr.name, &sr.unit)));
    }
    if total_column {
        let _ = write!(h, "<th>{}</th>", esc(&with_unit("Total", &v.series[0].unit)));
    }
    h.push_str("<th>Rows</th></tr></thead><tbody>");
    let rows = place_rows(v);
    for (i, cat) in v.categories.iter().enumerate() {
        let _ = write!(h, "<tr><td>{}</td>", esc(cat));
        for sr in &v.series {
            h.push_str(&cell(sr.marks.get(i).and_then(|m| m.value)));
        }
        if total_column {
            let values: Vec<f64> = v.series.iter().filter_map(|sr| sr.marks.get(i).and_then(|m| m.value)).collect();
            h.push_str(&cell((!values.is_empty()).then(|| values.iter().sum())));
        }
        let _ = write!(h, "<td data-v=\"{0}\">{1}</td></tr>", rows[i], fixed(rows[i] as f64, 0));
    }
    h.push_str("</tbody>");
    // The total row, for series that add up: a quality's total isn't the sum of its bars.
    if v.series.iter().any(|sr| sr.adds_up) {
        h.push_str("<tfoot><tr class=\"tot\"><td>Total</td>");
        let mut all = 0.0;
        for sr in &v.series {
            if sr.adds_up {
                let t: f64 = sr.marks.iter().filter_map(|m| m.value).sum();
                all += t;
                h.push_str(&cell(Some(t)));
            } else {
                h.push_str("<td></td>");
            }
        }
        if total_column {
            h.push_str(&cell(Some(all)));
        }
        let n: usize = rows.iter().sum();
        let _ = write!(h, "<td data-v=\"{n}\">{}</td></tr></tfoot>", fixed(n as f64, 0));
    }
    let _ = write!(h, "</table></div><button class=\"csv\" data-table=\"{id}\" data-name=\"{}\">Save as CSV</button>", esc(&v.name));
}

fn cell(v: Option<f64>) -> String {
    match v {
        Some(v) if v.is_finite() => format!("<td data-v=\"{v}\">{}</td>", value_words(v)),
        _ => "<td>–</td>".into(),
    }
}

/// An axis of round steps over `lo..hi`, from zero where asked (bars, lines and bins start at zero, as on Analyse).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
}

impl Axis {
    pub fn over(lo: f64, hi: f64, from_zero: bool) -> Axis {
        let (mut lo, mut hi) = if from_zero { (lo.min(0.0), hi.max(0.0)) } else { (lo, hi) };
        if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
            let pad = if lo == 0.0 { 1.0 } else { lo.abs() * 0.1 };
            lo -= if from_zero && lo >= 0.0 { 0.0 } else { pad };
            hi += pad;
        }
        let raw = (hi - lo) / 5.0;
        let mag = 10f64.powf(raw.log10().floor());
        let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|f| f * mag).find(|s| *s >= raw * (1.0 - 1e-12)).unwrap_or(10.0 * mag);
        Axis { lo: (lo / step).floor() * step, hi: (hi / step).ceil() * step, step }
    }

    pub(crate) fn ticks(&self) -> Vec<f64> {
        let n = ((self.hi - self.lo) / self.step).round() as usize;
        (0..=n).map(|i| self.lo + i as f64 * self.step).collect()
    }

    /// A tick in as few places as its step needs.
    pub(crate) fn words(&self, v: f64) -> String {
        let mut dp = (-self.step.log10()).ceil().max(0.0) as usize;
        if ((self.step * 10f64.powi(dp as i32)).fract()).abs() > 1e-9 {
            dp += 1;
        }
        fixed(if v.abs() < self.step * 1e-9 { 0.0 } else { v }, dp)
    }
}

/// Where the plot sits in the drawing.
struct Frame {
    left: f64,
    plot_width: f64,
}

impl Frame {
    fn y(&self, axis: &Axis, v: f64) -> f64 {
        TOP + PLOT_HEIGHT * (axis.hi - v) / (axis.hi - axis.lo)
    }
}

fn frame(y: &Axis) -> Frame {
    let widest = y.ticks().iter().map(|t| y.words(*t).chars().count()).max().unwrap_or(1) as f64;
    let left = 26.0 + widest * 6.5 + 8.0;
    Frame { left, plot_width: WIDTH - left - RIGHT }
}

fn r1(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r:.1}") }
}

/// The value axis: its grid, its ticks and its name, turned up the left.
fn y_axis(svg: &mut String, f: &Frame, axis: &Axis, name: &str) {
    for t in axis.ticks() {
        let y = r1(f.y(axis, t));
        let _ = write!(svg, "<line class=\"grid\" x1=\"{}\" x2=\"{}\" y1=\"{y}\" y2=\"{y}\"/><text x=\"{}\" y=\"{y}\" dy=\"3.5\" text-anchor=\"end\">{}</text>", r1(f.left), r1(f.left + f.plot_width), r1(f.left - 6.0), axis.words(t));
    }
    let mid = r1(TOP + PLOT_HEIGHT / 2.0);
    let _ = write!(svg, "<text class=\"name\" x=\"12\" y=\"{mid}\" text-anchor=\"middle\" transform=\"rotate(-90 12 {mid})\">{}</text>", esc(name));
}

fn x_name(svg: &mut String, f: &Frame, name: &str) {
    let _ = write!(svg, "<text class=\"name\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>", r1(f.left + f.plot_width / 2.0), r1(TOP + PLOT_HEIGHT + 36.0), esc(name));
}

/// The places' words under the axis, every one or every so many so they don't run together.
fn x_labels(svg: &mut String, f: &Frame, labels: &[String]) {
    let band = f.plot_width / labels.len().max(1) as f64;
    let widest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64 * 6.2 + 10.0;
    let every = (widest / band).ceil().max(1.0) as usize;
    for (i, l) in labels.iter().enumerate().filter(|(i, _)| i % every == 0) {
        let _ = write!(svg, "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>", r1(f.left + (i as f64 + 0.5) * band), r1(TOP + PLOT_HEIGHT + 15.0), esc(l));
    }
}

/// The chart drawn as SVG, sized to [`WIDTH`] and scaling to the page.
pub fn chart_svg(v: &ChartView) -> String {
    let height = TOP + PLOT_HEIGHT + BOTTOM;
    let mut svg = format!("<svg viewBox=\"0 0 {WIDTH} {height}\" role=\"img\" aria-label=\"{}\">", esc(&format!("{}: {}", v.name, heading(v))));
    let empty = if v.kind == "scatter" { v.points.is_empty() } else { v.categories.is_empty() };
    if empty {
        let _ = write!(svg, "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\">No rows to chart</text></svg>", WIDTH / 2.0, TOP + PLOT_HEIGHT / 2.0);
        return svg;
    }
    match v.kind.as_str() {
        "scatter" => scatter(&mut svg, v),
        "line" => line(&mut svg, v),
        _ => bars(&mut svg, v),
    }
    svg.push_str("</svg>");
    svg
}

fn value_name(v: &ChartView) -> String {
    match v.series.as_slice() {
        [one] => with_unit(&one.name, &one.unit),
        many => many.first().map(|s| s.unit.clone()).unwrap_or_default(),
    }
}

fn tip(v: &ChartView, series: usize, i: usize, value: f64, rows: usize) -> String {
    let who = if v.series.len() > 1 { format!(" · {}", v.series[series].name) } else { String::new() };
    let unit = &v.series[series].unit;
    format!("<title>{}{}: {}{} ({} row{})</title>", esc(&v.categories[i]), esc(&who), value_words(value), if unit.is_empty() { String::new() } else { format!(" {}", esc(unit)) }, fixed(rows as f64, 0), s(rows))
}

/// Bars and bins: stacked where each series adds up and there's more than one, else side by side, from zero.
fn bars(svg: &mut String, v: &ChartView) {
    let n = v.categories.len();
    let stack = stacked(v);
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for i in 0..n {
        let values = v.series.iter().filter_map(|sr| sr.marks.get(i).and_then(|m| m.value)).filter(|x| x.is_finite());
        if stack {
            let (up, down) = values.fold((0.0, 0.0), |(u, d), x| if x >= 0.0 { (u + x, d) } else { (u, d + x) });
            hi = hi.max(up);
            lo = lo.min(down);
        } else {
            for x in values {
                hi = hi.max(x);
                lo = lo.min(x);
            }
        }
    }
    let axis = Axis::over(lo, hi, true);
    let f = frame(&axis);
    y_axis(svg, &f, &axis, &value_name(v));
    let band = f.plot_width / n as f64;
    let gap = if v.kind == "histogram" { 0.04 } else { 0.3 };
    let zero = f.y(&axis, 0.0);
    let ns = v.series.len().max(1);
    for i in 0..n {
        let centre = f.left + (i as f64 + 0.5) * band;
        if stack {
            let w = (band * (1.0 - gap)).min(BAR_MOST);
            let (mut up, mut down) = (0.0, 0.0);
            for (k, sr) in v.series.iter().enumerate() {
                let Some(m) = sr.marks.get(i) else { continue };
                let Some(x) = m.value.filter(|x| x.is_finite() && *x != 0.0) else { continue };
                let (from, to) = if x > 0.0 {
                    up += x;
                    (up - x, up)
                } else {
                    down += x;
                    (down, down - x)
                };
                let (top, bottom) = (f.y(&axis, to), f.y(&axis, from));
                let _ = write!(svg, "<rect class=\"f{} sp\" data-v=\"{x}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\">{}</rect>", slot(v, k), r1(centre - w / 2.0), r1(top), r1(w), r1(bottom - top), tip(v, k, i, x, m.rows));
            }
        } else {
            let w = (band * (1.0 - gap) / ns as f64).min(BAR_MOST);
            let start = centre - w * ns as f64 / 2.0;
            for (k, sr) in v.series.iter().enumerate() {
                let Some(m) = sr.marks.get(i) else { continue };
                let Some(x) = m.value.filter(|x| x.is_finite()) else { continue };
                let y = f.y(&axis, x);
                let (top, bottom) = if x >= 0.0 { (y, zero) } else { (zero, y) };
                let inner = if ns > 1 { (w - 1.0).max(0.5) } else { w };
                let _ = write!(svg, "<rect class=\"f{}\" data-v=\"{x}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\">{}</rect>", slot(v, k), r1(start + k as f64 * w), r1(top), r1(inner), r1(bottom - top), tip(v, k, i, x, m.rows));
            }
        }
    }
    let _ = write!(svg, "<line class=\"ax\" x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\"/>", r1(f.left), r1(f.left + f.plot_width), r1(zero), r1(zero));
    x_labels(svg, &f, &v.categories);
    x_name(svg, &f, &v.across);
}

/// A line a series along its places, broken where a place has no value, each point marked.
fn line(svg: &mut String, v: &ChartView) {
    let n = v.categories.len();
    let values = v.series.iter().flat_map(|sr| sr.marks.iter().filter_map(|m| m.value)).filter(|x| x.is_finite());
    let (lo, hi) = values.fold((0.0f64, 0.0f64), |(l, h), x| (l.min(x), h.max(x)));
    let axis = Axis::over(lo, hi, true);
    let f = frame(&axis);
    y_axis(svg, &f, &axis, &value_name(v));
    let band = f.plot_width / n as f64;
    let zero = f.y(&axis, 0.0);
    let _ = write!(svg, "<line class=\"ax\" x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\"/>", r1(f.left), r1(f.left + f.plot_width), r1(zero), r1(zero));
    for (k, sr) in v.series.iter().enumerate() {
        let class = slot(v, k);
        let mut d = String::new();
        let mut pen_down = false;
        for (i, m) in sr.marks.iter().enumerate() {
            match m.value.filter(|x| x.is_finite()) {
                Some(x) => {
                    let _ = write!(d, "{}{},{}", if pen_down { "L" } else { "M" }, r1(f.left + (i as f64 + 0.5) * band), r1(f.y(&axis, x)));
                    pen_down = true;
                }
                None => pen_down = false,
            }
        }
        if !d.is_empty() {
            let _ = write!(svg, "<path class=\"k{class} ln\" d=\"{d}\"/>");
        }
        for (i, m) in sr.marks.iter().enumerate() {
            if let Some(x) = m.value.filter(|x| x.is_finite()) {
                let _ = write!(svg, "<circle class=\"f{class} dot\" data-v=\"{x}\" cx=\"{}\" cy=\"{}\" r=\"4\">{}</circle>", r1(f.left + (i as f64 + 0.5) * band), r1(f.y(&axis, x)), tip(v, k, i, x, m.rows));
            }
        }
    }
    x_labels(svg, &f, &v.categories);
    x_name(svg, &f, &v.across);
}

/// A point a row, coloured by its word, both axes over the points' own range.
fn scatter(svg: &mut String, v: &ChartView) {
    let (x_lo, x_hi) = v.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p.x), h.max(p.x)));
    let (y_lo, y_hi) = v.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p.y), h.max(p.y)));
    let (xa, ya) = (Axis::over(x_lo, x_hi, false), Axis::over(y_lo, y_hi, false));
    let f = frame(&ya);
    let names = |i: usize| v.series.get(i).map(|sr| with_unit(&sr.name, &sr.unit)).unwrap_or_default();
    y_axis(svg, &f, &ya, &names(1));
    let x_at = |x: f64| f.left + f.plot_width * (x - xa.lo) / (xa.hi - xa.lo);
    for t in xa.ticks() {
        let x = r1(x_at(t));
        let _ = write!(svg, "<line class=\"grid\" x1=\"{x}\" x2=\"{x}\" y1=\"{}\" y2=\"{}\"/><text x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{}</text>", r1(TOP), r1(TOP + PLOT_HEIGHT), r1(TOP + PLOT_HEIGHT + 15.0), xa.words(t));
    }
    let _ = write!(svg, "<line class=\"ax\" x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\"/>", r1(f.left), r1(f.left + f.plot_width), r1(TOP + PLOT_HEIGHT), r1(TOP + PLOT_HEIGHT));
    let many = v.points.len() > MANY_POINTS;
    let r = if many { "1.6" } else { "3" };
    for p in &v.points {
        let class = slot(v, p.by.unwrap_or(0));
        let _ = write!(svg, "<circle class=\"f{class} pt\" cx=\"{}\" cy=\"{}\" r=\"{r}\"", r1(x_at(p.x)), r1(f.y(&ya, p.y)));
        if many {
            svg.push_str("/>");
        } else {
            let _ = write!(svg, "><title>row {}: {}, {}</title></circle>", p.row + 1, value_words(p.x), value_words(p.y));
        }
    }
    x_name(svg, &f, &names(0));
}

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_take_round_steps_from_zero() {
        assert_eq!(Axis::over(0.0, 600.0, true), Axis { lo: 0.0, hi: 600.0, step: 200.0 });
        assert_eq!(Axis::over(100.0, 300.0, true), Axis { lo: 0.0, hi: 300.0, step: 100.0 });
        assert_eq!(Axis::over(10.0, 20.0, false), Axis { lo: 10.0, hi: 20.0, step: 2.0 });
        assert_eq!(Axis::over(0.0, 13.6, true), Axis { lo: 0.0, hi: 15.0, step: 5.0 });
        let a = Axis::over(5.0, 5.0, false);
        assert!(a.hi > a.lo, "one value still has an axis: {a:?}");
        assert_eq!(Axis::over(0.0, 0.0, true).hi, 1.0);
        assert_eq!(Axis::over(0.0, 1.0, true).words(0.4), "0.4");
        assert_eq!(Axis::over(0.0, 10.0, true).words(5.0), "5");
        assert_eq!(Axis::over(0.0, 12.0, true).words(2.5), "2.5");
    }

    #[test]
    fn values_read_as_on_analyse() {
        assert_eq!(value_words(1_550_380.6), "1,550,381");
        assert_eq!(value_words(16.434), "16.43");
        assert_eq!(value_words(0.4567), "0.457");
        assert_eq!(value_words(600.0), "600", "no trailing zeros, as on Analyse");
        assert_eq!(value_words(13.6), "13.6");
    }
}
