//! A table's moves and where its material ended (decision 0115, the Steps plan's decisions 5 and 11): read for Python,
//! the Recipe and the Balance view. Nothing here changes anything.

use std::collections::BTreeMap;

use serde::Serialize;
use zd_core::{Body, ObjectId, ObjectKind, Project, Table, TableMove};

use crate::CommandError;

fn table_of(project: &Project, table: ObjectId) -> Result<&Table, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    match &object.body {
        Body::Table(t) => Ok(t),
        _ => Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() }),
    }
}

/// The moves a table's last run made, in order; with `node`, only those off it or into it (by name, any case).
pub fn table_moves(project: &Project, table: ObjectId, node: Option<&str>) -> Result<Vec<TableMove>, CommandError> {
    let t = table_of(project, table)?;
    let fits = |m: &TableMove| node.is_none_or(|n| m.from.eq_ignore_ascii_case(n) || m.into.as_deref().is_some_and(|i| i.eq_ignore_ascii_case(n)));
    Ok(t.moves.iter().filter(|m| fits(m)).cloned().collect())
}

/// Where a table's material ended (decision 0115): BCM by destination, added over its columns; their total less the
/// underburden, which is what came in, the blocks' in situ; and the underburden a run adds below the model (`underburden:
/// …`), apart. `ground` is what was left where it lay, mined with what it lies in.
#[derive(Debug, Clone, Serialize)]
pub struct TableBalance {
    pub ends: BTreeMap<String, f64>,
    pub total: f64,
    pub underburden: f64,
    pub columns: usize,
    pub moves: usize,
}

pub fn table_balance(project: &Project, table: ObjectId) -> Result<TableBalance, CommandError> {
    let t = table_of(project, table)?;
    let mut ends: BTreeMap<String, f64> = BTreeMap::new();
    for column in t.ends.values() {
        for (k, v) in column {
            *ends.entry(k.clone()).or_default() += v;
        }
    }
    let underburden: f64 = ends.iter().filter(|(k, _)| k.starts_with("underburden: ")).map(|(_, v)| v).sum();
    let total = ends.values().sum::<f64>() - underburden;
    Ok(TableBalance { ends, total, underburden, columns: t.ends.len(), moves: t.moves.len() })
}
