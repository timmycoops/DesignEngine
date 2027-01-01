//! A project file's version, and how a file saved by an older build is brought up to this one's (decision 0126).
//!
//! The rule: a change to what a project file holds moves [`ZDP_VERSION`] on by one and adds one entry to the end of
//! [`MIGRATIONS`]. A change is anything an older build would refuse, misread or drop when it saved: a field added
//! to, renamed in or taken out of an object's JSON body, the manifest or the run log, or a value that now means
//! something else. The entry says what changed and, where an older file doesn't read as it is, rewrites it.
//!
//! Opening a file older than this build runs every entry from the file's version on, in order, on the file's JSON as
//! it was saved, before any of it is read into this build's types. What that converted is said as the project opens,
//! and the file keeps its old form until it's saved. A file newer than this build is refused in plain words before
//! anything else in it is read.
//!
//! What was done before versions moved is being brought in here, a kind at a time: a table's older forms are step 2's
//! (decision 0129). The rest is still read by defaults for what's missing and by the conversions the session runs on
//! every open.

use serde_json::Value;

mod levels_one_place;
mod older_tables;
mod periods_ticked;
pub(crate) mod one_rule;
mod setup_from_the_log;
mod trucks_shared_evenly;

/// The version this build writes. Moved on with every change to what a file holds, each with its entry below.
pub const ZDP_VERSION: u32 = 36;

/// How a step rewrites an older file's JSON: it says what it converted, a line each (names and counts), or why it
/// can't.
pub type Rewrite = fn(&mut Stored<'_>) -> Result<Vec<String>, String>;

/// One step from a version to the next.
pub struct Migration {
    /// The version a file is at before this step: a file at this version or older is taken through it.
    pub from: u32,
    /// What changed in what a file holds, in a line.
    pub what: &'static str,
    /// Rewrites an older file's JSON. None where an older file reads as it is.
    pub rewrite: Option<Rewrite>,
}

/// Every step, oldest first: one for each version before [`ZDP_VERSION`], in order. Add to the end, never change one
/// that has shipped, since files converted by it are already out there.
pub const MIGRATIONS: &[Migration] = &[
    Migration { from: 1, what: "Versions move from here (decision 0126): nothing a file holds changed shape.", rewrite: None },
    Migration {
        from: 2,
        what: "A table has one stored form (decision 0129): a setup is its inputs and steps, a rule is in today's names, and a table with rows keeps its own levels.",
        rewrite: Some(older_tables::older_tables),
    },
    Migration {
        from: 3,
        what: "One rule vocabulary (decision 0129): a dataflow's field holds the rule its column shows in a table, and a thickness, an area, a length, a width and a dip say they are totalled by block.",
        rewrite: Some(one_rule::one_rule),
    },
    Migration {
        from: 4,
        what: "Levels from one place (decision 0129): a level's default word is on the level, not in the table's `levels` attribute, and a table with rows that was told no levels keeps those its words columns name.",
        rewrite: Some(levels_one_place::levels_one_place),
    },
    Migration {
        from: 5,
        what: "A reserves table holds its setup (decision 0129): one a run made before tables had setups is given the settings of that run, from the run log, its blocks named one by one.",
        rewrite: Some(setup_from_the_log::setup_from_the_log),
    },
    Migration {
        from: 6,
        what: "A scenario has its own sorts, and a path line may say its groups, their order, a stay, a claim, a pick, a label and a note (decision 0133): an older build would drop the sorts and dig as if the rest weren't there.",
        rewrite: None,
    },
    Migration {
        from: 7,
        what: "A scenario may have sets of dependencies and shared names, and a dependency may finish one place before another (decision 0134): an older build would drop the sets and names and refuse the rest.",
        rewrite: None,
    },
    Migration {
        from: 8,
        what: "A scenario may have products, a feed and washability for the blender (decision 0135): an older build would drop them when it saved.",
        rewrite: None,
    },
    Migration {
        from: 9,
        what: "A product may have a highest cut density, a feed its reserves' own clean coal, and a scenario says how it is blended (decision 0135): an older build would blend with no limit on the cut, and drop the last when it saved.",
        rewrite: None,
    },
    Migration {
        from: 10,
        what: "A scenario may have a plant, and a feed its feed groups (decision 0135): an older build would drop the plant when it saved.",
        rewrite: None,
    },
    Migration {
        from: 11,
        what: "A plant may have a feed rate, a calendar and moistures, and a scenario its stockpiles (decision 0135): an older build would blend as if the plant had any hours, and drop the stockpiles when it saved.",
        rewrite: None,
    },
    Migration {
        from: 12,
        what: "A scenario may have prices and make its products by them, a product a least and a most tonnes, and a plant a wash cost (decision 0135): an older build would blend by rank with no limit on tonnes, and drop the prices when it saved.",
        rewrite: None,
    },
    Migration {
        from: 13,
        what: "A scenario may have trucks, their cycle times and a truck limit (decision 0136): an older build would schedule as if trucks had no limit, and drop them when it saved.",
        rewrite: None,
    },
    Migration {
        from: 14,
        what: "A scenario says how its trucks are shared (decision 0136): one with trucks shared them evenly, and still does; a new one gives them to the waste needed soonest.",
        rewrite: Some(trucks_shared_evenly::trucks_shared_evenly),
    },
    Migration {
        from: 15,
        what: "A scenario may have levers and cases, and a rate, a cycle time or a setup cell may move the column it names, as in `Dig rate × 1.1` (decision 0137): an older build would drop the first when it saved and refuse the rest.",
        rewrite: None,
    },
    Migration {
        from: 16,
        what: "A scenario may have reports (decision 0138): an older build would drop them when it saved.",
        rewrite: None,
    },
    Migration {
        from: 17,
        what: "A scenario may have dumps, what goes to them and what opens them, and a cycle time the dump it's for (decision 0139): an older build would schedule as if waste went nowhere, and drop them when it saved.",
        rewrite: None,
    },
    Migration {
        from: 18,
        what: "A scenario may have roads and truck speeds, and a fleet its fixed minutes and site factor (decision 0139): an older build would take only the cycle times typed, and drop them when it saved.",
        rewrite: None,
    },
    Migration {
        from: 19,
        what: "A scenario may have costs (decision 0139): an older build would drop them when it saved, and refuse a report with them in it.",
        rewrite: None,
    },
    Migration {
        from: 20,
        what: "A project keeps what its solids are coloured by, their legends and saved looks (decision 0140): an older build would drop them when it saved.",
        rewrite: None,
    },
    Migration {
        from: 21,
        what: "A unit's path may have a deadhead between its lines (decision 0141): an older build would refuse the path.",
        rewrite: None,
    },
    Migration {
        from: 22,
        what: "Solids may be coloured by the strip ratio left at a date (decision 0140): an older build would refuse the colouring.",
        rewrite: None,
    },
    Migration {
        from: 23,
        what: "A dependency may be a rolling ramp, its name in the table's `ramp` column and its way down in `down` (decision 0142): an older build would refuse the row, so the schedule's check and its run.",
        rewrite: None,
    },
    Migration {
        from: 24,
        what: "A scenario's report may have its ramps, and a case may move one (decision 0142): an older build would refuse the report, and the case.",
        rewrite: None,
    },
    Migration {
        from: 25,
        what: "A dependency may keep a strip's blocks level (decision 0142): an older build would refuse the row, so the schedule's check and its run.",
        rewrite: None,
    },
    Migration {
        from: 26,
        what: "A release may be a ramp up the dumps (decision 0142): an older build doesn't know its columns and would refuse them, so the schedule's check and its run.",
        rewrite: None,
    },
    Migration {
        from: 27,
        what: "A calculated column may give words, read other calculated columns and look up any table (decision 0150): an older build would drop the words and refuse what it reads.",
        rewrite: None,
    },
    Migration {
        from: 28,
        what: "A group may show its last row's value, and a formula may read other rows (decision 0151): an older build knows neither the rule nor rows(…).",
        rewrite: None,
    },
    Migration {
        from: 29,
        what: "A formula may read a scenario's last run, and a table keeps which revision a new formula left its values at (decision 0152): an older build refuses the one and drops the other.",
        rewrite: None,
    },
    Migration {
        from: 30,
        what: "A table's saved view may split its rows by when a scenario's last run dug them (decision 0153): an older build refuses the view.",
        rewrite: None,
    },
    Migration {
        from: 31,
        what: "A scenario is reported by the periods its table names, each a list of its own over the run (decision 0154): an older build would run one on from the other, and refuse a report by days, weeks or shifts.",
        rewrite: Some(periods_ticked::periods_ticked),
    },
    Migration {
        from: 32,
        what: "A scenario's rates may start on a date, and any number of its setup may be a formula (decision 0155): an older build would read every rate from the start and refuse the formulas.",
        rewrite: None,
    },
    Migration {
        from: 33,
        what: "A table's formula may be one of its measures, and a saved chart may go along when a scenario's last run dug its rows (decision 0156): an older build would drop the one when it saved and refuse the other.",
        rewrite: None,
    },
    Migration {
        from: 34,
        what: "A parameter's row may be for a range by its name (decision 0157): an older build would fit the row to nothing and read the value under it.",
        rewrite: None,
    },
    Migration {
        from: 35,
        what: "A table's level may be marked as its seam, whatever it's called (decision 0159): an older build would read only one named Seam or Horizon and schedule the blocks with nothing down the stack.",
        rewrite: None,
    },
];

/// A table's values, for a step that must read them, where the file keeps them apart from the table's body: a `.zdp`
/// keeps a table's settings and its columns' headers in its body, and its values in the entry the body names.
pub trait TableValues {
    /// How many rows the entry holds; none where the file has no such entry.
    fn rows(&self, entry: &str) -> Option<usize>;
    /// A words column of the entry, a row each, an empty cell none.
    fn words(&self, entry: &str, column: &str) -> Result<Vec<Option<String>>, String>;
}

/// One object's JSON body as the file holds it, and its attributes where a step may need them.
struct StoredBody {
    kind: String,
    name: String,
    json: String,
    /// The object's attributes as a JSON object (name: a word, a number or a flag); none where the reader gave none.
    attributes: Option<String>,
    /// The object's id and the run that made its revision, as the file writes them; none where the reader gave none.
    made: Option<(String, String)>,
}

/// Which object a body is, for a step that must find it in the run log: its name, its id and the run that made the
/// revision the file holds, as the file writes them.
pub struct Made<'a> {
    pub name: &'a str,
    pub id: &'a str,
    pub provenance: &'a str,
}

/// What a file holds that a step may rewrite: each object's JSON body, by kind, and the run log. A table's body in a
/// `.zdp` is its settings and its columns' headers, with its values in a Parquet entry; in an older `.zdproj` folder
/// it is the whole table, values and all, under the same names.
#[derive(Default)]
pub struct Stored<'a> {
    bodies: Vec<StoredBody>,
    run_log: Option<String>,
    rewritten: bool,
    values: Option<&'a dyn TableValues>,
}

impl<'a> Stored<'a> {
    pub fn new() -> Stored<'a> {
        Stored::default()
    }

    /// With the file's table values to read, where it keeps them apart from the tables' bodies.
    pub fn with_values(mut self, values: &'a dyn TableValues) -> Stored<'a> {
        self.values = Some(values);
        self
    }

    /// The file's table values, where it keeps them apart from the tables' bodies. A step reads them; none are
    /// rewritten.
    pub fn values(&self) -> Option<&'a dyn TableValues> {
        self.values
    }

    /// Adds an object's JSON body, and returns where it's kept for [`Stored::body`].
    pub fn push(&mut self, kind: &str, name: &str, json: String) -> usize {
        self.bodies.push(StoredBody { kind: kind.to_string(), name: name.to_string(), json, attributes: None, made: None });
        self.bodies.len() - 1
    }

    /// Adds an object's JSON body with its attributes as a JSON object, for [`Stored::each_object`]; a reader gives
    /// them for the kinds a step reads them of (a table's, decision 0129).
    pub fn push_with_attributes(&mut self, kind: &str, name: &str, json: String, attributes: String) -> usize {
        self.bodies.push(StoredBody { kind: kind.to_string(), name: name.to_string(), json, attributes: Some(attributes), made: None });
        self.bodies.len() - 1
    }

    /// Says which object the body kept at `at` is: its id and the run that made its revision, as the file writes them.
    /// A reader gives them for the kinds a step finds in the run log (a table's, decision 0129), for
    /// [`Stored::each_made`].
    pub fn made_by(&mut self, at: usize, id: &str, provenance: &str) {
        self.bodies[at].made = Some((id.to_string(), provenance.to_string()));
    }

    /// The attributes kept at `at`, as they now are; none where none were given.
    pub fn attributes(&self, at: usize) -> Option<&str> {
        self.bodies[at].attributes.as_deref()
    }

    pub fn with_run_log(mut self, run_log: Option<String>) -> Stored<'a> {
        self.run_log = run_log;
        self
    }

    /// The body kept at `at`, as it now is.
    pub fn body(&self, at: usize) -> &str {
        &self.bodies[at].json
    }

    pub fn take_run_log(&mut self) -> Option<String> {
        self.run_log.take()
    }

    /// Whether any step changed anything.
    pub fn rewritten(&self) -> bool {
        self.rewritten
    }

    /// Hands each body of `kind` to `change` with its object's name; `change` says whether it changed it. Returns how
    /// many it changed. A body `change` leaves alone stays byte for byte as the file holds it.
    pub fn each_body(&mut self, kind: &str, mut change: impl FnMut(&str, &mut Value) -> Result<bool, String>) -> Result<usize, String> {
        let mut changed = 0;
        for body in self.bodies.iter_mut().filter(|b| b.kind == kind) {
            let mut value: Value = serde_json::from_str(&body.json).map_err(|e| format!("{kind} '{}' is not JSON: {e}", body.name))?;
            if change(&body.name, &mut value).map_err(|e| format!("{kind} '{}': {e}", body.name))? {
                body.json = serde_json::to_string(&value).map_err(|e| format!("{kind} '{}': {e}", body.name))?;
                changed += 1;
            }
        }
        self.rewritten |= changed > 0;
        Ok(changed)
    }

    /// Hands each object of `kind` to `change`: its name, its body and its attributes (an empty object where the
    /// reader gave none, and then what `change` does to them is not kept); `change` says whether it changed either.
    /// Returns how many it changed. What `change` leaves alone stays byte for byte as the file holds it.
    pub fn each_object(&mut self, kind: &str, mut change: impl FnMut(&str, &mut Value, &mut Value) -> Result<bool, String>) -> Result<usize, String> {
        let mut changed = 0;
        for body in self.bodies.iter_mut().filter(|b| b.kind == kind) {
            let bad = |e: serde_json::Error| format!("{kind} '{}' is not JSON: {e}", body.name);
            let mut value: Value = serde_json::from_str(&body.json).map_err(bad)?;
            let mut attributes: Value = match &body.attributes {
                Some(a) => serde_json::from_str(a).map_err(bad)?,
                None => Value::Object(Default::default()),
            };
            if change(&body.name, &mut value, &mut attributes).map_err(|e| format!("{kind} '{}': {e}", body.name))? {
                body.json = serde_json::to_string(&value).map_err(bad)?;
                if body.attributes.is_some() {
                    body.attributes = Some(serde_json::to_string(&attributes).map_err(bad)?);
                }
                changed += 1;
            }
        }
        self.rewritten |= changed > 0;
        Ok(changed)
    }

    /// Hands each object of `kind` the reader said the id of to `change`, with which object it is; `change` says whether
    /// it changed the body. Returns how many it changed. A body `change` leaves alone stays byte for byte as the file
    /// holds it, as does one the reader gave no id for.
    pub fn each_made(&mut self, kind: &str, mut change: impl FnMut(&Made<'_>, &mut Value) -> Result<bool, String>) -> Result<usize, String> {
        let mut changed = 0;
        for body in self.bodies.iter_mut().filter(|b| b.kind == kind) {
            let Some((id, provenance)) = &body.made else { continue };
            let mut value: Value = serde_json::from_str(&body.json).map_err(|e| format!("{kind} '{}' is not JSON: {e}", body.name))?;
            if change(&Made { name: &body.name, id, provenance }, &mut value).map_err(|e| format!("{kind} '{}': {e}", body.name))? {
                body.json = serde_json::to_string(&value).map_err(|e| format!("{kind} '{}': {e}", body.name))?;
                changed += 1;
            }
        }
        self.rewritten |= changed > 0;
        Ok(changed)
    }

    /// The run log as the file holds it, to read: none where the file has none.
    pub fn read_run_log(&self) -> Result<Option<Value>, String> {
        self.run_log.as_deref().map(|text| serde_json::from_str(text).map_err(|e| format!("the run log is not JSON: {e}"))).transpose()
    }

    /// Hands the run log to `change`, which says whether it changed it. False where the file has no run log.
    pub fn run_log(&mut self, change: impl FnOnce(&mut Value) -> Result<bool, String>) -> Result<bool, String> {
        let Some(text) = &self.run_log else { return Ok(false) };
        let mut value: Value = serde_json::from_str(text).map_err(|e| format!("the run log is not JSON: {e}"))?;
        let changed = change(&mut value).map_err(|e| format!("the run log: {e}"))?;
        if changed {
            self.run_log = Some(serde_json::to_string(&value).map_err(|e| format!("the run log: {e}"))?);
            self.rewritten = true;
        }
        Ok(changed)
    }
}

/// Takes what a file at `version` holds through every step of `steps` from that version on, in order, and returns
/// what they said they converted. A step that fails stops the open, saying which step and why: nothing is half
/// converted and read.
pub fn migrate(stored: &mut Stored<'_>, version: u32, steps: &[Migration]) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    for step in steps.iter().filter(|s| s.from >= version) {
        if let Some(rewrite) = step.rewrite {
            said.extend(rewrite(stored).map_err(|e| format!("a file of version {} could not be brought to version {}: {e}", step.from, step.from + 1))?);
        }
    }
    Ok(said)
}

/// What's wrong with a list of steps for a build writing `version`, if anything: there must be one step from each
/// earlier version, in order.
pub fn steps_problem(steps: &[Migration], version: u32) -> Option<String> {
    let have: Vec<u32> = steps.iter().map(|s| s.from).collect();
    let want: Vec<u32> = (1..version).collect();
    (have != want).then(|| format!("a build writing version {version} needs one step from each of versions {want:?}, in order, and has steps from {have:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stored() -> Stored<'static> {
        let mut s = Stored::new().with_run_log(Some(r#"[{"command":"face.project"}]"#.to_string()));
        s.push("face_design", "North wall", r#"{"batter":65.0,"toe":[650000.125,7450000.875,212.5]}"#.to_string());
        s.push("schedule", "LOM", r#"{"start":"2027-01-01"}"#.to_string());
        s.push("face_design", "South wall", r#"{"angle":70.0}"#.to_string());
        s
    }

    /// Version 1 to 2 in these tests: a face design's `batter` becomes `angle`.
    fn batter_to_angle(s: &mut Stored) -> Result<Vec<String>, String> {
        let n = s.each_body("face_design", |_, v| {
            let Some(batter) = v.as_object_mut().and_then(|o| o.remove("batter")) else { return Ok(false) };
            v["angle"] = batter;
            Ok(true)
        })?;
        Ok(if n == 0 { vec![] } else { vec![format!("{n} face designs: batter read as angle")] })
    }

    /// Version 2 to 3 in these tests: an angle in degrees becomes a slope, one in so many.
    fn angle_to_slope(s: &mut Stored) -> Result<Vec<String>, String> {
        let n = s.each_body("face_design", |_, v| {
            let angle = v["angle"].as_f64().ok_or("no angle")?;
            v.as_object_mut().unwrap().remove("angle");
            v["one_in"] = json!(1.0 / angle.to_radians().tan());
            Ok(true)
        })?;
        Ok(vec![format!("{n} face designs: angle read as a slope")])
    }

    const STEPS: &[Migration] = &[
        Migration { from: 1, what: "batter renamed angle", rewrite: Some(batter_to_angle) },
        Migration { from: 2, what: "a note on schedules", rewrite: None },
        Migration { from: 3, what: "angle as a slope", rewrite: Some(angle_to_slope) },
    ];

    #[test]
    fn this_builds_steps_are_one_from_each_earlier_version() {
        assert_eq!(steps_problem(MIGRATIONS, ZDP_VERSION), None);
        assert!(MIGRATIONS.iter().all(|s| !s.what.is_empty()));
        // What the check refuses: a version moved with no step, a step out of order, a step twice.
        assert!(steps_problem(MIGRATIONS, ZDP_VERSION + 1).is_some());
        assert!(steps_problem(&[Migration { from: 2, what: "", rewrite: None }, Migration { from: 1, what: "", rewrite: None }], 3).is_some());
        assert!(steps_problem(&[Migration { from: 1, what: "", rewrite: None }, Migration { from: 1, what: "", rewrite: None }], 3).is_some());
        assert_eq!(steps_problem(STEPS, 4), None);
    }

    #[test]
    fn an_older_file_goes_through_every_step_from_its_version_in_order() {
        // From version 1: the batter of 65 becomes an angle, then both angles become slopes. tan 65 = 2.1445069205,
        // so one in 0.4663076582; tan 70 = 2.7474774195, so one in 0.3639702343. Stated to 1e-9.
        let mut s = stored();
        let said = migrate(&mut s, 1, STEPS).unwrap();
        assert_eq!(said, vec!["1 face designs: batter read as angle", "2 face designs: angle read as a slope"]);
        let north: Value = serde_json::from_str(s.body(0)).unwrap();
        let south: Value = serde_json::from_str(s.body(2)).unwrap();
        assert!((north["one_in"].as_f64().unwrap() - 0.4663076582).abs() < 1e-9);
        assert!((south["one_in"].as_f64().unwrap() - 0.3639702343).abs() < 1e-9);
        assert!(north.get("batter").is_none() && north.get("angle").is_none());
        assert!(s.rewritten());
    }

    #[test]
    fn a_step_before_the_files_version_is_not_run_again() {
        // A file already at version 2 holds `angle`: the rename is skipped, the slope is made.
        let mut s = Stored::new();
        s.push("face_design", "South wall", r#"{"angle":45.0}"#.to_string());
        assert_eq!(migrate(&mut s, 2, STEPS).unwrap(), vec!["1 face designs: angle read as a slope"]);
        assert!((serde_json::from_str::<Value>(s.body(0)).unwrap()["one_in"].as_f64().unwrap() - 1.0).abs() < 1e-12);
        // A file at this build's version goes through nothing.
        let mut s = stored();
        assert!(migrate(&mut s, 4, STEPS).unwrap().is_empty());
        assert!(!s.rewritten());
    }

    #[test]
    fn what_a_step_leaves_alone_stays_as_the_file_holds_it() {
        let mut s = stored();
        let (schedule, south, log) = (s.body(1).to_string(), s.body(2).to_string(), s.run_log.clone());
        migrate(&mut s, 1, &STEPS[..1]).unwrap();
        // Mine grid coordinates come through a rewrite exactly.
        let north: Value = serde_json::from_str(s.body(0)).unwrap();
        assert_eq!(north["toe"], json!([650000.125, 7450000.875, 212.5]));
        assert_eq!(north["angle"], json!(65.0));
        assert_eq!((s.body(1), s.body(2)), (schedule.as_str(), south.as_str()));
        assert_eq!(s.take_run_log(), log);
    }

    #[test]
    fn a_step_that_fails_says_which_and_on_what() {
        let mut s = Stored::new();
        s.push("face_design", "East wall", r#"{"angle":"steep"}"#.to_string());
        let e = migrate(&mut s, 3, STEPS).unwrap_err();
        assert_eq!(e, "a file of version 3 could not be brought to version 4: face_design 'East wall': no angle");
        let mut s = Stored::new();
        s.push("face_design", "East wall", "{not json".to_string());
        assert!(migrate(&mut s, 3, STEPS).unwrap_err().contains("face_design 'East wall' is not JSON"));
    }

    #[test]
    fn the_run_log_is_rewritten_only_when_a_step_changes_it() {
        let mut s = stored();
        assert!(!s.run_log(|_| Ok(false)).unwrap());
        assert!(!s.rewritten());
        let renamed = s.run_log(|log| {
            log[0]["command"] = json!("face.design");
            Ok(true)
        });
        assert!(renamed.unwrap() && s.rewritten());
        assert_eq!(s.take_run_log().unwrap(), r#"[{"command":"face.design"}]"#);
        assert!(!Stored::new().run_log(|_| Ok(true)).unwrap());
    }
}
