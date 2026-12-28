//! Version 14 to 15 (decision 0136, 28 December 2026): how a scenario's trucks are shared.
//!
//! Version 14 had one way: after coal, each waste digger short by the same proportion. A scenario now says which way it is,
//! and one that says nothing sends them to the waste needed soonest. So that a schedule made before runs again as it ran, a
//! scenario with trucks is told `evenly`; one without says nothing, and takes the new way if it's given trucks.
//!
//! This step works on JSON and on nothing of this build's types.

use serde_json::json;

use super::Stored;

pub(super) fn trucks_shared_evenly(stored: &mut Stored) -> Result<Vec<String>, String> {
    let mut told = Vec::new();
    stored.each_body("schedule", |name, body| {
        let Some(schedule) = body.as_object_mut() else { return Ok(false) };
        if !schedule.get("trucks").is_some_and(|t| t.is_string()) || schedule.contains_key("truck_share") {
            return Ok(false);
        }
        schedule.insert("truck_share".into(), json!("evenly"));
        told.push(name.to_string());
        Ok(true)
    })?;
    Ok(if told.is_empty() { Vec::new() } else { vec![format!("{} still share{} trucks evenly", told.join(", "), if told.len() == 1 { "s" } else { "" })] })
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;

    #[test]
    fn a_scenario_with_trucks_still_shares_them_evenly_and_one_without_is_left_as_it_was() {
        let mut stored = Stored::new();
        let with = stored.push("schedule", "Base", r#"{"trucks":"0a","truck_limit":true}"#.into());
        let without = stored.push("schedule", "Plain", r#"{"table":"0b"}"#.into());
        let table = stored.push("table", "Trucks", r#"{"trucks":"0c"}"#.into());
        assert_eq!(migrate(&mut stored, 14, MIGRATIONS).unwrap(), ["Base still shares trucks evenly"]);
        let read = |at: usize, s: &Stored| serde_json::from_str::<serde_json::Value>(s.body(at)).unwrap();
        assert_eq!(read(with, &stored), json!({ "trucks": "0a", "truck_limit": true, "truck_share": "evenly" }));
        assert_eq!(stored.body(without), r#"{"table":"0b"}"#);
        assert_eq!(stored.body(table), r#"{"trucks":"0c"}"#);
        // Gone through once, a file at this version isn't changed again.
        assert!(migrate(&mut stored, 15, MIGRATIONS).unwrap().is_empty());
    }
}
