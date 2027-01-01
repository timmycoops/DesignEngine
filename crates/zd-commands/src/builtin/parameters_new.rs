//! A new parameter of a table's own (decision 0157): it belongs to the table, and the table's dataflow reads it last, so a
//! column another parameter gives is still that one's. One with no value in it changes no number, and neither does a copy
//! whose every column is given the same by one before it, so the table stays up to date until it gives something new.

use std::sync::Arc;

use zd_core::recipe::owner_of;
use zd_core::{Body, Change, ObjectId, ObjectKind, ParameterTable, Project};

use super::parameters_split::as_read;
use crate::{CommandError, Inputs};

fn parameter(project: &Project, id: ObjectId) -> Option<&ParameterTable> {
    match project.object(id).map(|o| &o.body) {
        Some(Body::ParameterTable(t)) => Some(t),
        _ => None,
    }
}

/// The change that has `table` read the parameter `new` after every one it reads now: on its own dataflow's list, or on
/// the table's own list where it keeps one. None for a table with no dataflow, whose formulas look it up by name.
pub(super) fn read_last(inputs: &Inputs<'_>, table: ObjectId, new: ObjectId) -> Result<Option<Change>, CommandError> {
    let object = inputs.object(table)?;
    let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() }) };
    let Some(step) = t.reserves_step() else { return Ok(None) };
    let flow = inputs.project().object(step.dataflow);
    let listed = match flow.map(|o| &o.body) {
        Some(Body::Dataflow(d)) => d.parameters.clone(),
        _ => Vec::new(),
    };
    if step.tables.is_none()
        && let Some(o) = flow.filter(|o| owner_of(&o.attributes) == Some(table))
        && let Body::Dataflow(d) = &o.body
    {
        let mut d = (**d).clone();
        d.parameters.push(new);
        return Ok(Some(Change::revise_body(o, Body::Dataflow(Arc::new(d)))));
    }
    let mut next = (**t).clone();
    if let Some(s) = next.reserves_step_mut() {
        s.tables.get_or_insert(listed).push(new);
    }
    Ok(Some(Change::revise_body(object, Body::Table(Arc::new(next)))))
}

/// Whether a parameter read after `before` gives nothing they don't: each of its columns holds no value, or one before it
/// has the column with the same rows and values, which then gives it first or leaves it blank just as this would.
fn gives_nothing_new(project: &Project, before: &[ObjectId], id: ObjectId) -> bool {
    let Some(t) = parameter(project, id) else { return false };
    t.columns.iter().all(|c| {
        let given = as_read(t, &c.name);
        given.as_ref().is_none_or(|(_, rows)| rows.is_empty()) || before.iter().filter_map(|&b| parameter(project, b)).any(|b| as_read(b, &c.name) == given)
    })
}

/// The parameters in `now` that weren't in `then` and give something those before them don't.
pub(crate) fn added_since(project: &Project, then: &[ObjectId], now: &[ObjectId]) -> Vec<ObjectId> {
    now.iter().enumerate().filter(|(i, id)| !then.contains(id) && !gives_nothing_new(project, &now[..*i], **id)).map(|(_, &id)| id).collect()
}

/// Whether `now` is the list `then` with only parameters put on that give nothing new.
pub(crate) fn same_list(project: &Project, then: &[ObjectId], now: &[ObjectId]) -> bool {
    now.iter().filter(|id| then.contains(id)).eq(then) && added_since(project, then, now).is_empty()
}
