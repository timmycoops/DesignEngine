//! Version 31 to 32 (decision 0154, 1 January 2027): each reporting period a list of its own.
//!
//! Version 31's reporting periods ran on one from the other, shifts to years, and months, quarters and years were listed
//! beside them whether they were among them or not. A table's rows now each say a period the scenario is reported by, so
//! they read as they are. What changes is which are listed, and that is said as the project opens; nothing is rewritten.
//!
//! This step works on JSON and on nothing of this build's types.

use super::Stored;

pub(super) fn periods_ticked(stored: &mut Stored) -> Result<Vec<String>, String> {
    let mut with = Vec::new();
    stored.each_body("schedule", |name, body| {
        if body.get("periods").is_some_and(|p| p.is_string()) {
            with.push(name.to_string());
        }
        Ok(false)
    })?;
    Ok(if with.is_empty() {
        Vec::new()
    } else {
        vec![format!("{}: each reporting period is now a list of its own over the run, and only those ticked are listed. Tick quarters under Reports to have them back", with.join(", "))]
    })
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;

    #[test]
    fn a_scenario_with_reporting_periods_is_named_and_nothing_is_rewritten() {
        let mut stored = Stored::new();
        let with = stored.push("schedule", "Base", r#"{"periods":"0a"}"#.into());
        stored.push("schedule", "Plain", r#"{"table":"0b"}"#.into());
        let said = migrate(&mut stored, 31, MIGRATIONS).unwrap();
        assert!(said.len() == 1 && said[0].starts_with("Base: each reporting period"), "{said:?}");
        assert_eq!(stored.body(with), r#"{"periods":"0a"}"#);
        assert!(!stored.rewritten());
        assert!(migrate(&mut stored, 32, MIGRATIONS).unwrap().is_empty());
    }
}
