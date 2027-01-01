//! A table's own report (decision 0117, the Build a table plan, workstream 3c-a): one HTML page beside the project, each
//! saved chart drawn by the engine as SVG from its worked-out marks with its numbers in a table under it.
//!
//! The table is workstream 3a's: strips 1 to 3, strip 1 one row in seam U (100 t at 10 % ash), strip 2 two (U 120 t at
//! 12 %, L 80 t at 16 %), strip 3 one (U 300 t at 20 %), ash weighted by tonnes. Strip tonnes are 100, 200 and 300 t,
//! 600 t in all; strip 2's ash is (120 × 12 + 80 × 16) / 200 = 13.6 %. Bars are drawn to scale: every bar's height over
//! its value is the same, to the 0.1 SVG unit the drawing is written to.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use zd_commands::table_chart::saved_chart;
use zd_commands::table_report_html::{PLOT_HEIGHT, chart_svg, page};
use zd_commands::{Command, CommandError, CommandSpec, Inputs, Outcome, Registry, RunRecord, Session};
use zd_core::{Attributes, Body, Change, ChangeKind, FieldLegend, FieldRule, ObjectId, Table, TableColumn, TableLevel, WeightBy, word_colour};

/// The drawing is written to 0.1 of a unit: a height is within half that of its true place, a stack within a unit.
const DRAWN: f64 = 0.15;

struct PutTable;

#[derive(Serialize, Deserialize)]
struct PutTableParams {
    name: String,
    table: Table,
}

impl Command for PutTable {
    type Params = PutTableParams;
    const NAME: &'static str = "test.put_table";

    fn spec(&self) -> CommandSpec {
        CommandSpec { name: Self::NAME, summary: "put a table", inputs: Vec::new(), params: Vec::new(), outputs: Vec::new() }
    }

    fn run(&self, _: &Inputs<'_>, p: &PutTableParams) -> Result<Outcome, CommandError> {
        Ok(Outcome::new(vec![Change::CreateAs { id: ObjectId::new(), name: p.name.clone(), layer: "tables".into(), attributes: Attributes::new(), body: Body::Table(Arc::new(p.table.clone())) }]))
    }
}

fn session() -> Session {
    let mut registry = Registry::with_builtins();
    registry.register(zd_commands::Module::Design, PutTable);
    Session::new(registry)
}

fn created(record: &RunRecord) -> Vec<ObjectId> {
    record.outputs.iter().filter(|o| o.change == ChangeKind::Created).map(|o| o.id).collect()
}

fn words(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|w| Some(w.to_string())).collect()
}

fn numbers(v: &[f64]) -> Vec<Option<f64>> {
    v.iter().map(|x| Some(*x)).collect()
}

fn strips() -> Table {
    Table {
        columns: vec![
            TableColumn::text("strip", words(&["1", "2", "2", "3"])),
            TableColumn::text("seam", words(&["U", "U", "L", "U"])),
            TableColumn::adding("tonnes", "t", FieldRule::AddsUp, numbers(&[100.0, 120.0, 80.0, 300.0])),
            TableColumn::adding("ash", "%", FieldRule::WeightedBy(WeightBy { field: "tonnes".into(), times: None }), numbers(&[10.0, 12.0, 16.0, 20.0])),
        ],
        levels: vec![TableLevel::new("strip"), TableLevel { name: "seam".into(), default: None, positions: vec!["U".into(), "L".into()], fixed: false, seam: None }],
        ..Default::default()
    }
}

fn put(s: &mut Session, name: &str, table: Table) -> ObjectId {
    created(&s.run("test.put_table", json!({ "name": name, "table": table })).unwrap())[0]
}

/// The strips table with a chart of each kind, two checks and a view.
fn charted(s: &mut Session) -> ObjectId {
    let id = put(s, "Strips", strips());
    let chart = |s: &mut Session, p: serde_json::Value| {
        let mut p = p;
        p["table"] = json!(id);
        s.run("table.save_chart", p).unwrap();
    };
    chart(s, json!({ "name": "Tonnes by strip", "kind": "bars", "fields": ["tonnes"], "along": "strip", "by": "seam" }));
    chart(s, json!({ "name": "Ash by strip", "kind": "bars", "fields": ["ash"], "along": "strip" }));
    chart(s, json!({ "name": "Ash along the strips", "kind": "line", "fields": ["ash"], "along": "strip" }));
    chart(s, json!({ "name": "Ash in bins", "kind": "histogram", "fields": ["ash"], "step": 5.0 }));
    chart(s, json!({ "name": "Tonnes against ash", "kind": "scatter", "fields": ["ash", "tonnes"], "by": "seam" }));
    s.run("table.save_check", json!({ "table": id, "name": "High ash", "kind": "no_rows", "when": { "ash": ">15" } })).unwrap();
    s.run("table.save_check", json!({ "table": id, "name": "All tonnes", "kind": "total", "field": "tonnes", "against": { "number": 600.0 } })).unwrap();
    s.run("table.save_view", json!({ "table": id, "name": "U only", "when": { "seam": "U" }, "group": ["strip"] })).unwrap();
    id
}

/// An attribute's number in one element's text.
fn attr(el: &str, name: &str) -> f64 {
    let at = el.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("no {name} in {el}")) + name.len() + 3;
    el[at..at + el[at..].find('"').unwrap()].parse().unwrap()
}

/// Each `<rect …>` of a drawing: its value, top and height.
fn bars(svg: &str) -> Vec<(f64, f64, f64)> {
    svg.split("<rect ").skip(1).map(|el| (attr(el, "data-v"), attr(el, "y"), attr(el, "height"))).collect()
}

/// A chart's own part of the page.
fn part<'a>(html: &'a str, k: usize) -> &'a str {
    let from = html.find(&format!("id=\"chart-{k}\"")).unwrap();
    let to = html[from..].find("</table>").or_else(|| html[from..].find("</svg>")).unwrap();
    &html[from..from + to]
}

#[test]
fn every_chart_is_drawn_with_the_numbers_it_was_worked_out_from() {
    let mut s = session();
    let id = charted(&mut s);
    let r = s.table_report(id, 600).unwrap();
    assert_eq!(r.table, "Strips");
    assert_eq!((r.rows, r.levels.clone()), (4, vec!["strip".to_string(), "seam".to_string()]));
    assert_eq!(r.charts.len(), 5);
    for c in &r.charts {
        assert!(c.refused.is_none(), "{}: {:?}", c.name, c.refused);
        let worked = saved_chart(s.project(), id, &c.name).unwrap();
        let view = c.view.as_ref().unwrap();
        assert_eq!(view.categories, worked.categories, "{}", c.name);
        for (a, b) in view.series.iter().zip(&worked.series) {
            let (a, b): (Vec<_>, Vec<_>) = (a.marks.iter().map(|m| (m.value, m.rows)).collect(), b.marks.iter().map(|m| (m.value, m.rows)).collect());
            assert_eq!(a, b, "{}: the report's marks are table_chart's", c.name);
        }
    }
    assert_eq!(r.views, ["U only"]);
    let failing: Vec<&str> = r.checks.iter().filter(|c| c.outcome == zd_commands::table_checks::CheckOutcome::Fails).map(|c| c.check.name.as_str()).collect();
    assert_eq!(failing, ["High ash"], "rows of 16 and 20 % ash");
    assert_eq!(r.ready.checks_failing, 1, "said beside ready, as on Build");

    let html = page(&r);
    assert_eq!(html.matches("<svg ").count(), 5, "a drawing a chart");
    for name in ["Tonnes by strip", "Ash by strip", "Ash along the strips", "Ash in bins", "Tonnes against ash", "High ash", "All tonnes", "U only", "Ready for a schedule"] {
        assert!(html.contains(name), "{name} in the report");
    }

    // Stacked by seam: strip 2 is 120 t of U under 80 t of L, every bar to one scale, a stack as tall as its strip's
    // tonnes. Its numbers: a column a seam, a total a strip, 600 t in all.
    let stacked = part(&html, 0);
    let rects = bars(stacked);
    assert_eq!(rects.len(), 4, "strip 1 U, strip 2 U and L, strip 3 U: no bar for a seam a strip hasn't");
    let scale = rects[0].2 / rects[0].0;
    for (v, _, h) in &rects {
        assert!((h - v * scale).abs() <= DRAWN, "a bar of {v} is {h} high, not {}", v * scale);
    }
    let (u2, l2) = (rects.iter().find(|r| r.0 == 120.0).unwrap(), rects.iter().find(|r| r.0 == 80.0).unwrap());
    assert!((l2.1 + l2.2 - u2.1).abs() <= DRAWN, "L sits on U: {l2:?} on {u2:?}");
    let strip3 = rects.iter().find(|r| r.0 == 300.0).unwrap().2;
    assert!(((u2.2 + l2.2) - strip3 * 2.0 / 3.0).abs() <= 2.0 * DRAWN, "strip 2's 200 t stands two thirds of strip 3's 300 t");
    assert!(stacked.contains("<th>U (t)</th><th>L (t)</th><th>Total (t)</th><th>Rows</th>"), "{stacked}");
    assert!(stacked.contains("<td>2</td><td data-v=\"120\">120</td><td data-v=\"80\">80</td><td data-v=\"200\">200</td><td data-v=\"2\">2</td>"), "{stacked}");
    assert!(stacked.contains("<td>Total</td><td data-v=\"520\">520</td><td data-v=\"80\">80</td><td data-v=\"600\">600</td><td data-v=\"4\">4</td>"), "{stacked}");

    // Ash by strip: weighted by tonnes, 13.6 % on strip 2 and never the rows' 14; no total, as a quality doesn't add.
    let ash = part(&html, 1);
    assert!(ash.contains("<td>2</td><td data-v=\"13.6"), "{ash}");
    assert!(ash.contains(">13.6</td>"), "{ash}");
    assert!(!ash.contains("<tfoot>"), "ash has no total row: {ash}");
    let rects = bars(ash);
    assert_eq!(rects.len(), 3);
    let scale = rects[0].2 / rects[0].0;
    assert!(rects.iter().all(|(v, _, h)| (h - v * scale).abs() <= DRAWN), "{rects:?}");

    // The line: a point a strip, joined.
    let line = part(&html, 2);
    assert_eq!(line.matches("<circle ").count(), 3);
    assert!(line.contains("<path class=\"k0 ln\" d=\"M"));

    // The histogram: bins of 5 % holding 220, 80 and 300 t, adding to 600 t.
    let bins = part(&html, 3);
    let rects = bars(bins);
    assert_eq!(rects.iter().map(|r| r.0).collect::<Vec<_>>(), [220.0, 80.0, 300.0]);
    assert!(bins.contains("<td>Total</td><td data-v=\"600\">600</td>"), "{bins}");

    // The scatter: a point a row, coloured by seam, said in words in place of a table.
    let scatter = &html[html.find("id=\"chart-4\"").unwrap()..];
    assert_eq!(scatter[..scatter.find("</svg>").unwrap()].matches("<circle ").count(), 4);
    assert!(scatter.contains("4 points drawn of 4 rows with both values"));
    assert!(scatter.contains("<i class=\"b1\"></i>L"), "the legend names L in its colour");
}

#[test]
fn a_chart_told_apart_by_seam_has_the_seams_own_colours() {
    let mut s = session();
    let id = charted(&mut s);
    let colours = |s: &Session| s.table_report(id, 0).unwrap().charts.into_iter().map(|c| c.colours).collect::<Vec<_>>();
    // U then L, by the table's order, on both charts by seam; the ones of a field alone have none of their own.
    let apart = colours(&s);
    assert_eq!((apart[0].as_slice(), apart[4].as_slice()), (&[word_colour(0), word_colour(1)][..], &[word_colour(0), word_colour(1)][..]));
    assert!(apart[1..4].iter().all(Vec::is_empty));
    assert!(s.project().display().colours.is_empty(), "a report read keeps nothing");

    // U made another colour on its legend is that colour on the page, in the bars, the points and their keys.
    s.set_legend(FieldLegend { words: [("U".to_string(), [1, 2, 3])].into(), ..FieldLegend::new("Seam") }).unwrap();
    assert_eq!(colours(&s)[0], [[1, 2, 3], word_colour(0)]);
    let html = page(&s.table_report(id, 0).unwrap());
    assert_eq!(html.matches("style=\"--s0:#010203;--s1:#257de0;\"").count(), 2);
}

#[test]
fn a_report_says_a_table_is_ready_without_naming_a_material() {
    let mut s = session();
    let id = charted(&mut s);
    let mut r = s.table_report(id, 600).unwrap();
    r.ready.ready = true;
    r.ready.schedule_fields.clear();
    let html = page(&r);
    assert!(html.contains("Ready: a schedule can map it. It has no Scheduled fields."));
    assert!(!html.contains("coal and waste"), "a model's materials are its own");
}

#[test]
fn the_page_fetches_nothing() {
    let mut s = session();
    let id = charted(&mut s);
    let html = page(&s.table_report(id, 0).unwrap());
    for outside in ["http://", "https://", " src=", "url(", "@import", "<link"] {
        assert!(!html.contains(outside), "the report reaches outside: {outside}");
    }
    assert!(html.starts_with("<!doctype html>") && html.ends_with("</html>"));
}

#[test]
fn a_table_with_no_charts_still_reports_and_says_so() {
    let mut s = session();
    let id = put(&mut s, "Bare", strips());
    let r = s.table_report(id, 0).unwrap();
    assert!(r.charts.is_empty() && r.checks.is_empty() && r.views.is_empty());
    let html = page(&r);
    assert!(html.contains("No charts are saved on this table"));
    assert!(html.contains("No checks are kept on this table"));
    assert!(html.contains("No views are saved on this table"));
    assert!(html.contains("not run in this project's log"));
    assert!(!html.contains("<svg "));
}

#[test]
fn a_chart_with_no_rows_says_so_in_its_place() {
    let mut s = session();
    let id = put(&mut s, "Strips", strips());
    s.run("table.save_chart", json!({ "table": id, "name": "Nothing", "kind": "bars", "fields": ["tonnes"], "along": "strip", "when": { "seam": "X" } })).unwrap();
    let view = saved_chart(s.project(), id, "Nothing").unwrap();
    let svg = chart_svg(&view);
    assert!(svg.contains("No rows to chart"), "{svg}");
    assert!(svg.contains(&format!("{}", PLOT_HEIGHT as i64 / 2 + 10)), "said in the middle of the plot");
}

#[test]
fn the_report_is_written_beside_the_project_and_never_over_another() {
    let mut s = session();
    let id = charted(&mut s);
    let refused = s.write_table_report(id, 0, None).unwrap_err().to_string();
    assert!(refused.contains("save the project first"), "{refused}");

    let dir = std::env::temp_dir().join(format!("zd-table-report-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Pit.zdp");
    s.save(&path).unwrap();
    let opened = &s;
    let first = opened.write_table_report(id, 600, None).unwrap();
    assert_eq!(first.parent().unwrap(), dir.join("Pit reports"));
    let name = first.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("Strips table report ") && name.ends_with(".html"), "{name}");
    let second = opened.write_table_report(id, 600, None).unwrap();
    assert_ne!(first, second, "a second report in the same minute is a file of its own");
    let html = std::fs::read_to_string(&first).unwrap();
    assert!(html.contains("Pit.zdp · 4 rows"), "the project named at the head");
    let elsewhere = opened.write_table_report(id, 0, Some(&dir.join("out"))).unwrap();
    assert_eq!(elsewhere.parent().unwrap(), dir.join("out"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Workstream 3c-b: Analyse lists a table's reports, newest first, and never a workflow's or another table's whose
/// name begins the same; a name with a character a file can't hold is found as it was written.
#[test]
fn a_tables_reports_are_listed_newest_first_and_never_with_a_workflows() {
    use zd_commands::report::{reports_folder, workflow_reports};
    use zd_commands::table_report::table_reports;
    let mut s = session();
    let id = charted(&mut s);
    let slashed = put(&mut s, "Toe/crest", strips());
    let dir = std::env::temp_dir().join(format!("zd-table-reports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Pit.zdp");
    assert!(table_reports(&path, "Strips").is_empty(), "no reports folder yet: none listed");
    s.save(&path).unwrap();
    let older = s.write_table_report(id, 600, None).unwrap();
    let newer = s.write_table_report(id, 600, None).unwrap();
    // Set apart by a minute, so the order doesn't hang on how finely the disk keeps time.
    let minute_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(&older).unwrap().set_modified(minute_ago).unwrap();
    let folder = reports_folder(&path);
    for other in ["Strips 2026-12-04 1310.html", "Strips 50m table report 2026-12-04 1310.html", "Strips table report notes.html", "Strips table report 2026-12-04 1310.txt"] {
        std::fs::write(folder.join(other), "<html></html>").unwrap();
    }
    assert_eq!(table_reports(&path, "Strips"), vec![newer.clone(), older.clone()], "newest first, and only the table's own");
    assert_eq!(table_reports(&path, "Strips 50m"), vec![folder.join("Strips 50m table report 2026-12-04 1310.html")]);
    assert_eq!(workflow_reports(&path, "Strips"), vec![folder.join("Strips 2026-12-04 1310.html")], "a workflow named as the table lists only its own");
    let toe = s.write_table_report(slashed, 0, None).unwrap();
    assert!(toe.file_name().unwrap().to_string_lossy().starts_with("Toe_crest table report "), "{}", toe.display());
    assert_eq!(table_reports(&path, "Toe/crest"), vec![toe]);
    let _ = std::fs::remove_dir_all(&dir);
}
