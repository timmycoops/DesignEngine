//! Ranges (Table model workstream 3, decision 0113): named filters kept on a table, defined once and used by name. A
//! range is either the filter words (decision 0088) over the table's levels and fields, or nodes picked from its tree,
//! kept by their keys (`3_B1_U @ Pit › 3 › B1 › U`, which never change while the node is the same node). Anywhere filter
//! words are kept, the key `range` names ranges by id, a comma list: `range: <id>, <id>` fits either, and beside other
//! words all must fit. A name is read too, so words typed by a person work, and the commands that keep words put ids in
//! their place, so a rename follows everywhere.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{AttrValue, Attributes, ColumnValues, ObjectId, Table, filter_fits, list_fits};

/// The key filter words name ranges by.
pub const RANGE_KEY: &str = "range";

/// How deep ranges may name ranges before a run gives up: a cycle is refused when a range is saved, so this only guards
/// a project edited by hand.
const DEEPEST: usize = 32;

/// A named filter kept on a table (decision 1): its words, or the nodes picked, by key. Neither is every node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub id: ObjectId,
    pub name: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<String>,
}

impl Range {
    /// Whether it's nodes picked rather than words.
    pub fn is_picked(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// What it is, in a few words: its words as typed, or how many nodes it holds.
    pub fn words_said(&self, ranges: &[Range]) -> String {
        if self.is_picked() {
            return format!("{} node{} picked", self.nodes.len(), if self.nodes.len() == 1 { "" } else { "s" });
        }
        if self.words.is_empty() {
            return "every node".into();
        }
        to_names(ranges, &self.words).iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("; ")
    }
}

/// The items of a list, trimmed, the empty ones left out.
fn items(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|s| !s.is_empty())
}

/// The ranges a filter names, as written: ids or names.
pub fn named_in(words: &BTreeMap<String, String>) -> Vec<&str> {
    words.iter().filter(|(k, _)| k.eq_ignore_ascii_case(RANGE_KEY)).flat_map(|(_, v)| items(v)).collect()
}

/// Whether a filter names a range.
pub fn names_a_range(words: &BTreeMap<String, String>) -> bool {
    !named_in(words).is_empty()
}

/// A range by its id, else by its name, case aside.
pub fn find<'a>(ranges: &'a [Range], item: &str) -> Option<&'a Range> {
    ObjectId::parse(item).and_then(|id| ranges.iter().find(|r| r.id == id)).or_else(|| ranges.iter().find(|r| r.name.eq_ignore_ascii_case(item)))
}

/// The words without the ranges they name.
fn plain(words: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    words.iter().filter(|(k, _)| !k.eq_ignore_ascii_case(RANGE_KEY)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// The words with each range named by its id (decision 4), so a rename follows everywhere: refused, naming it, where a
/// range isn't on the table.
pub fn to_ids(ranges: &[Range], words: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut out = plain(words);
    let named = named_in(words);
    if named.is_empty() {
        return Ok(out);
    }
    let mut ids = Vec::new();
    for item in named {
        let range = find(ranges, item).ok_or_else(|| format!("there's no range {item} on this table"))?;
        if !ids.contains(&range.id) {
            ids.push(range.id);
        }
    }
    out.insert(RANGE_KEY.into(), ids.iter().map(ObjectId::to_string).collect::<Vec<_>>().join(", "));
    Ok(out)
}

/// The words with each range named by its name, for a person to read; one not on the table stays as written.
pub fn to_names(ranges: &[Range], words: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = plain(words);
    let named = named_in(words);
    if !named.is_empty() {
        let names: Vec<String> = named.iter().map(|item| find(ranges, item).map_or_else(|| item.to_string(), |r| r.name.clone())).collect();
        out.insert(RANGE_KEY.into(), names.join(", "));
    }
    out
}

/// The ranges a filter names, and those they name in turn, by id: one not on the table left out.
pub fn reached(ranges: &[Range], words: &BTreeMap<String, String>) -> BTreeSet<ObjectId> {
    let mut seen = BTreeSet::new();
    let mut todo: Vec<&Range> = named_in(words).into_iter().filter_map(|i| find(ranges, i)).collect();
    while let Some(r) = todo.pop() {
        if seen.insert(r.id) {
            todo.extend(named_in(&r.words).into_iter().filter_map(|i| find(ranges, i)));
        }
    }
    seen
}

/// Refuses words that name a range not on the table, or, for range `this`, words that come back to it through the
/// ranges they name (decision 5), naming the way round.
pub fn check(ranges: &[Range], words: &BTreeMap<String, String>, this: Option<(&ObjectId, &str)>) -> Result<(), String> {
    for item in named_in(words) {
        let range = find(ranges, item).ok_or_else(|| format!("there's no range {item} on this table"))?;
        if let Some((id, name)) = this {
            if range.id == *id {
                return Err(format!("{name} can't name itself"));
            }
            if reached(ranges, &range.words).contains(id) {
                return Err(format!("{name} names {}, which comes back to {name}", range.name));
            }
        }
    }
    Ok(())
}

/// A node key's place in the levels, top down: `3_B1 @ Pit › 3 › B1` is Pit, 3, B1.
pub fn path_of(key: &str) -> Vec<String> {
    let place = key.split_once(" @ ").map_or(key, |(_, p)| p);
    place.split('›').map(|w| w.trim().to_string()).collect()
}

/// Whether a leaf's words, top down, are under a picked node's place.
fn under(leaf: &[String], place: &[String]) -> bool {
    place.len() <= leaf.len() && place.iter().zip(leaf).all(|(p, w)| p.eq_ignore_ascii_case(w))
}

/// The ranges of a table, with its levels and their defaults, to say whether a solid, a unit or a row fits words that
/// name them. With no table, a range named fits nothing.
#[derive(Debug, Clone, Default)]
pub struct Ranges<'a> {
    pub ranges: &'a [Range],
    pub levels: Vec<String>,
    pub defaults: Vec<(String, String)>,
}

impl<'a> Ranges<'a> {
    /// A table's ranges, its levels, and each level's default word (pit `Pit`).
    pub fn of(table: &'a Table) -> Ranges<'a> {
        Ranges { ranges: &table.ranges, levels: crate::leaves::levels(table), defaults: crate::leaves::level_defaults(table) }
    }

    /// No table's: words that name a range fit nothing.
    pub fn none() -> Ranges<'static> {
        Ranges::default()
    }

    /// Whether attributes fit words that may name ranges: every other word fits, and, where ranges are named, one of
    /// them does.
    pub fn fits(&self, words: &BTreeMap<String, String>, attributes: &Attributes) -> bool {
        self.fits_at(words, attributes, 0)
    }

    fn fits_at(&self, words: &BTreeMap<String, String>, attributes: &Attributes, depth: usize) -> bool {
        let named = named_in(words);
        if named.is_empty() {
            return filter_fits(words, attributes);
        }
        if depth > DEEPEST || !filter_fits(&plain(words), attributes) {
            return false;
        }
        named.into_iter().filter_map(|i| find(self.ranges, i)).any(|r| self.range_fits(r, attributes, depth + 1))
    }

    /// The ranges a thing carrying these attributes is in, as it carries them under `range` for a parameter's rows
    /// (decision 0157): each one's name and its id, a comma list, empty where it's in none.
    pub fn carried(&self, attributes: &Attributes) -> String {
        self.ranges.iter().filter(|r| self.range_fits(r, attributes, 1)).flat_map(|r| [r.name.clone(), r.id.to_string()]).collect::<Vec<_>>().join(", ")
    }

    /// The attributes with the ranges they're in under `range`, after any word they carry there already.
    pub fn carrying(&self, attributes: &Attributes) -> Attributes {
        let own = crate::attribute_ci(attributes, RANGE_KEY).map(crate::attribute_word).unwrap_or_default();
        let held: Vec<String> = [own, self.carried(attributes)].into_iter().filter(|w| !w.is_empty()).collect();
        let mut out: Attributes = attributes.iter().filter(|(k, _)| !k.eq_ignore_ascii_case(RANGE_KEY)).map(|(k, v)| (k.to_string(), v.clone())).collect();
        out.insert(RANGE_KEY.into(), AttrValue::Text(held.join(", ")));
        out
    }

    /// The names its ranges are judged by: its levels, and every name their words give.
    pub fn read_by(&self) -> BTreeSet<String> {
        let words = self.ranges.iter().flat_map(|r| r.words.keys()).filter(|k| !k.eq_ignore_ascii_case(RANGE_KEY));
        self.levels.iter().chain(words).map(|k| k.to_lowercase()).collect()
    }

    /// Whether attributes fit a range: its words, or a node picked that their leaf is under.
    pub fn range_fits(&self, range: &Range, attributes: &Attributes, depth: usize) -> bool {
        if range.is_picked() {
            let leaf = crate::leaves::leaf_of(&self.levels, &self.defaults, attributes);
            return range.nodes.iter().any(|k| under(&leaf, &path_of(k)));
        }
        self.fits_at(&range.words, attributes, depth)
    }
}

/// The rows of a table a range holds, in order (decision 1): those its words keep, or those under a node it picked.
pub fn range_rows(table: &Table, range: &Range) -> Vec<usize> {
    range_rows_at(table, range, 0)
}

fn range_rows_at(table: &Table, range: &Range, depth: usize) -> Vec<usize> {
    if range.is_picked() {
        let words = table.level_words();
        let places: Vec<Vec<String>> = range.nodes.iter().map(|k| path_of(k)).collect();
        return (0..table.rows())
            .filter(|&i| {
                let leaf: Vec<String> = words.iter().map(|w| w[i].clone()).collect();
                places.iter().any(|p| under(&leaf, p))
            })
            .collect();
    }
    rows_named_at(table, &range.words, depth)
}

/// The rows of a table its words keep, ranges named among them read from the table's own (decision 7): every row with no
/// words.
pub(crate) fn rows_named_at(table: &Table, words: &BTreeMap<String, String>, depth: usize) -> Vec<usize> {
    let named = named_in(words);
    let rows = crate::leaves::rows_by_words(table, &plain(words));
    if named.is_empty() {
        return rows;
    }
    if depth > DEEPEST {
        return Vec::new();
    }
    let mut held = BTreeSet::new();
    for r in named.into_iter().filter_map(|i| find(&table.ranges, i)) {
        held.extend(range_rows_at(table, r, depth + 1));
    }
    rows.into_iter().filter(|i| held.contains(i)).collect()
}

/// The picked keys of a range no node of the table has now (decision 6): listed, never dropped.
pub fn missing(table: &Table, range: &Range) -> Vec<String> {
    let words = table.level_words();
    let leaves: Vec<Vec<String>> = (0..table.rows()).map(|i| words.iter().map(|w| w[i].clone()).collect()).collect();
    range.nodes.iter().filter(|k| !leaves.iter().any(|l| under(l, &path_of(k)))).cloned().collect()
}

/// Whether one value of a row fits a list, as the filter reads it: for a check outside a table.
pub fn value_fits(list: &str, value: Option<&AttrValue>) -> bool {
    list_fits(list, value)
}

/// A row's words and numbers as attributes, for a row filtered as a solid is.
pub fn row_attributes(table: &Table, row: usize) -> Attributes {
    let mut a = Attributes::new();
    for c in &table.columns {
        match &c.values {
            ColumnValues::Text(v) => {
                if let Some(w) = v[row].as_deref().filter(|w| !w.is_empty()) {
                    a.insert(c.name.clone(), AttrValue::Text(w.to_string()));
                }
            }
            ColumnValues::Number(v) => {
                if let Some(x) = v[row].filter(|x| x.is_finite()) {
                    a.insert(c.name.clone(), AttrValue::Number(x));
                }
            }
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TableColumn;

    fn words(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// Four strips of one block, each with a U and an L seam: eight rows.
    fn table() -> Table {
        let mut strip = Vec::new();
        let mut seam = Vec::new();
        let mut volume = Vec::new();
        for s in 1..=4 {
            for (k, h) in ["U", "L"].iter().enumerate() {
                strip.push(Some(s.to_string()));
                seam.push(Some(h.to_string()));
                volume.push(Some(100.0 * s as f64 + k as f64));
            }
        }
        let mut t = Table::default();
        t.columns = vec![
            TableColumn::text("pit", vec![Some("Pit".into()); 8]),
            TableColumn::text("strip", strip),
            TableColumn::text("block", vec![Some("B1".into()); 8]),
            TableColumn::text("seam", seam),
            TableColumn::number("volume", "m3", volume),
        ];
        t.levels = ["pit", "strip", "block", "seam"].iter().map(|l| crate::TableLevel::new(l)).collect();
        t
    }

    fn range(name: &str, w: &[(&str, &str)]) -> Range {
        Range { id: ObjectId::new(), name: name.into(), words: words(w), nodes: Vec::new() }
    }

    #[test]
    fn a_range_of_words_holds_the_rows_they_keep_and_one_naming_it_adds_its_own() {
        let mut t = table();
        let east = range("East", &[("strip", "1-2")]);
        let coal_l = Range { words: words(&[("range", "East"), ("seam", "L")]), ..range("East L", &[]) };
        t.ranges = vec![east.clone(), coal_l.clone()];
        assert_eq!(range_rows(&t, &east), [0, 1, 2, 3]);
        assert_eq!(range_rows(&t, &coal_l), [1, 3], "East and L together");
        // Named by id, then by name: the same rows.
        let by_id = words(&[("range", &east.id.to_string())]);
        assert_eq!(crate::leaves::rows_fitting(&t, &by_id), [0, 1, 2, 3]);
        assert_eq!(crate::leaves::rows_fitting(&t, &words(&[("range", "east, East L")])), [0, 1, 2, 3], "either");
        assert_eq!(to_ids(&t.ranges, &words(&[("range", "east")])).unwrap(), by_id);
        assert_eq!(to_names(&t.ranges, &by_id), words(&[("range", "East")]));
        assert!(to_ids(&t.ranges, &words(&[("range", "West")])).unwrap_err().contains("no range West"));
    }

    #[test]
    fn picked_nodes_hold_what_is_under_them_and_a_gone_one_is_listed() {
        let t = table();
        let keys = t.node_keys();
        let picked = Range { nodes: vec!["3 @ Pit › 3".into(), keys[7].clone(), "9_B1 @ Pit › 9 › B1".into()], ..range("Picked", &[]) };
        assert_eq!(range_rows(&t, &picked), [4, 5, 7], "strip 3's two seams and strip 4's L");
        assert_eq!(missing(&t, &picked), ["9_B1 @ Pit › 9 › B1"]);
        // A solid of strip 3 fits; one of strip 2 doesn't; one with no pit takes the level's default.
        let mut attributes = Attributes::new();
        attributes.insert("strip".into(), AttrValue::Number(3.0));
        attributes.insert("block".into(), AttrValue::Text("B1".into()));
        attributes.insert("seam".into(), AttrValue::Text("U".into()));
        let ranges = vec![picked.clone()];
        let mut owner = t.clone();
        owner.ranges = ranges;
        owner.levels[0].default = Some("Pit".into());
        let set = Ranges::of(&owner);
        assert!(set.fits(&words(&[("range", "Picked")]), &attributes));
        attributes.insert("strip".into(), AttrValue::Number(2.0));
        assert!(!set.fits(&words(&[("range", "Picked")]), &attributes));
        assert!(!Ranges::none().fits(&words(&[("range", "Picked")]), &attributes), "no table's ranges: fits nothing");
    }

    #[test]
    fn a_range_that_comes_back_to_itself_is_refused() {
        let a = range("A", &[("strip", "1")]);
        let b = Range { words: words(&[("range", &a.id.to_string())]), ..range("B", &[]) };
        let ranges = vec![a.clone(), b.clone()];
        assert_eq!(check(&ranges, &words(&[("range", "A")]), Some((&a.id, "A"))).unwrap_err(), "A can't name itself");
        assert_eq!(check(&ranges, &words(&[("range", "B")]), Some((&a.id, "A"))).unwrap_err(), "A names B, which comes back to A");
        assert!(check(&ranges, &words(&[("range", "A")]), Some((&b.id, "B"))).is_ok());
        assert_eq!(reached(&ranges, &words(&[("range", "B")])), [a.id, b.id].into_iter().collect());
    }
}
