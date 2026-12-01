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
    table_balance_under(project, table, &[])
}

/// A table's balance (as [`table_balance`]) over the block columns under a node of its tree (see [`column_under`]).
pub fn table_balance_under(project: &Project, table: ObjectId, node: &[String]) -> Result<TableBalance, CommandError> {
    let t = table_of(project, table)?;
    let mut ends: BTreeMap<String, f64> = BTreeMap::new();
    let under: Vec<&BTreeMap<String, f64>> = t.ends.iter().filter(|(c, _)| column_under(c, node)).map(|(_, e)| e).collect();
    let moves = t.moves.iter().filter(|m| column_under(&m.column, node)).count();
    for column in under.iter().copied() {
        for (k, v) in column {
            *ends.entry(k.clone()).or_default() += v;
        }
    }
    let underburden: f64 = ends.iter().filter(|(k, _)| k.starts_with("underburden: ")).map(|(_, v)| v).sum();
    let total = ends.values().sum::<f64>() - underburden;
    Ok(TableBalance { ends, total, underburden, columns: under.len(), moves })
}

/// Whether a block column (its case and levels in words, `Base › Pit › 3 › B1`) is under a node of a table's tree, its
/// words from the top (`Pit`, `3`), with or without the case first: the node is the column or above it, or a seam or bench
/// of it below, whose moves are the block's. Every column is under the root (no words). Matched in any case.
pub fn column_under(column: &str, node: &[String]) -> bool {
    let words: Vec<&str> = column.split(" › ").collect();
    let along = |of: &[&str]| of.iter().zip(node).all(|(a, b)| a.eq_ignore_ascii_case(b));
    node.is_empty() || along(&words) || words.len() > 1 && along(&words[1..])
}

/// The moves under a node of a table's tree (Balance view, decision 0115, 5d): how many, the first `limit` in order, and
/// all of them added up by step and destination, in the order first made.
#[derive(Debug, Clone, Serialize)]
pub struct MovesUnder {
    pub count: usize,
    pub moves: Vec<TableMove>,
    pub groups: Vec<MoveGroup>,
}

/// Moves of one step to one destination (its words without the section it went into), added up.
#[derive(Debug, Clone, Serialize)]
pub struct MoveGroup {
    pub step: String,
    pub to: String,
    pub count: usize,
    pub bcm: f64,
    /// Their tonnes, where every one of them had a density.
    pub tonnes: Option<f64>,
}

pub fn table_moves_under(project: &Project, table: ObjectId, node: &[String], limit: usize) -> Result<MovesUnder, CommandError> {
    let t = table_of(project, table)?;
    let mut count = 0;
    let mut moves = Vec::new();
    let mut groups: Vec<MoveGroup> = Vec::new();
    for m in t.moves.iter().filter(|m| column_under(&m.column, node)) {
        count += 1;
        if moves.len() < limit {
            moves.push(m.clone());
        }
        let to = m.to.split(" into ").next().unwrap_or(&m.to);
        let at = match groups.iter().position(|g| g.step == m.step && g.to == to) {
            Some(at) => at,
            None => {
                groups.push(MoveGroup { step: m.step.clone(), to: to.to_string(), count: 0, bcm: 0.0, tonnes: Some(0.0) });
                groups.len() - 1
            }
        };
        let g = &mut groups[at];
        g.count += 1;
        g.bcm += m.bcm;
        g.tonnes = g.tonnes.zip(m.tonnes).map(|(a, b)| a + b);
    }
    Ok(MovesUnder { count, moves, groups })
}
