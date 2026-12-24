//! What each pit stacks and the names suggested for it (0134, DP4), on the three pits of [`crate::before_cases`]: North's
//! U, MD and L with waste between, South's VU1, VU2 and VL that turn to K1 and K2 from strip S40, East's benches with the
//! coal in RL60. Every answer is worked out by hand from it.

use zd_core::{Table, TableColumn, TableLevel};

use crate::before_cases::three_pits;
use crate::inputs::tests::{table, text};
use crate::names::{NameRow, name_rows_from_table};
use crate::stacks::{StackLevel, Stacks, stacks};

fn rows(names: &[(&str, &str)]) -> Vec<NameRow> {
    name_rows_from_table(&table(vec![text("name", &names.iter().map(|r| r.0).collect::<Vec<_>>()), text("where", &names.iter().map(|r| r.1).collect::<Vec<_>>())])).unwrap()
}

fn at<'a>(s: &'a Stacks, k: usize) -> &'a StackLevel {
    s.levels.iter().find(|l| l.level == k).expect("a stacked level")
}

/// Each suggestion as `name ← place`, a new name marked.
fn said(l: &StackLevel) -> Vec<String> {
    l.suggested.iter().map(|s| format!("{}{} ← {}", s.name, if s.new { " (new)" } else { "" }, s.place)).collect()
}

/// A pit a column of seams top down, a strip a list: `("North", &[("1", "U M L")])`, one block a strip, coal alone.
fn pits(of: &[(&str, &[(&str, &str)])], more: Option<(&str, &dyn Fn(&str, &str) -> Option<&'static str>)>, positions: &[&str]) -> Table {
    let mut rows: Vec<[String; 4]> = Vec::new();
    for (pit, strips) in of {
        for (strip, seams) in *strips {
            rows.extend(seams.split(' ').map(|s| [pit, strip, "B1", s].map(String::from)));
        }
    }
    let col = |k: usize| rows.iter().map(|r| Some(r[k].clone())).collect::<Vec<_>>();
    let mut t = Table {
        columns: vec![
            TableColumn::text("Pit", col(0)),
            TableColumn::text("Strip", col(1)),
            TableColumn::text("Block", col(2)),
            TableColumn::text("Seam", col(3)),
            TableColumn::number("Coal", "t", rows.iter().map(|r| (!r[3].starts_with('W')).then_some(1000.0)).collect()),
        ],
        ..Table::default()
    };
    if let Some((name, of)) = more {
        t.columns.push(TableColumn::text(name, rows.iter().map(|r| of(&r[0], &r[3]).map(String::from)).collect()));
    }
    t.levels = vec![TableLevel::new("Pit"), TableLevel::new("Strip"), TableLevel::new("Block"), if positions.is_empty() { TableLevel::new("Seam") } else { TableLevel::fixed("Seam", positions) }];
    t
}

/// North is one stretch though MD pinches out from strip 3; South is two, its seams called something else from S40.
#[test]
fn a_pit_is_cut_where_its_words_change_and_not_where_a_seam_pinches_out() {
    let s = stacks(&three_pits(), &[]).unwrap();
    let l = at(&s, 3);
    assert!(l.seams && !l.agree);
    let each: Vec<(String, usize, String)> = l.stretches.iter().map(|s| (s.at.clone(), s.blocks, s.words.iter().map(|w| w.word.as_str()).collect::<Vec<_>>().join(" "))).collect();
    assert_eq!(
        each,
        [
            ("North".to_string(), 11, "W1 U W2 MD W3 L".to_string()),
            ("South, strip S10 to S30".into(), 6, "OB VU1 VU2 IB VL".into()),
            ("South, strip S40".into(), 2, "OB K1 IB K2".into()),
            ("East".into(), 6, "RL80 RL70 RL60".into()),
        ]
    );
    // MD is on strips 1 and 2, three blocks each.
    assert_eq!(l.stretches[0].words.iter().map(|w| (w.coal, w.leaves)).collect::<Vec<_>>(), [(false, 11), (true, 11), (false, 11), (true, 6), (false, 11), (true, 11)]);
    // Every seam and no parting wants a name: North 28, South 18 and 4, East 6.
    assert_eq!(l.unnamed.len(), 28 + 18 + 4 + 6);
}

/// With no names, they start from North's own words, and nothing is guessed for South or East: South's three seams have
/// one parting between them where North's have two.
#[test]
fn names_start_from_the_fullest_stretch_and_a_count_alone_matches_nothing() {
    let s = stacks(&three_pits(), &[]).unwrap();
    let l = at(&s, 3);
    assert_eq!(said(l), ["U (new) ← pit: North; seam: U", "MD (new) ← pit: North; seam: MD", "L (new) ← pit: North; seam: L"]);
    assert_eq!(l.order, ["U", "MD", "L"]);
    let why = ", as no stretch with names has as many seams there with the same partings";
    assert_eq!(l.unmatched, [format!("South, strip S10 to S30: VU1, VU2 and VL{why}"), format!("South, strip S40: K1 and K2{why}"), format!("East: RL60{why}")]);
}

/// Half named, the rest is matched below what's named: with K1 Upper as VU1 and VU2 are, and VL Lower, K2 is the one seam
/// under Upper with waste between. The word is nowhere else in South, so its strips aren't said.
#[test]
fn a_seam_is_matched_by_its_order_below_one_that_is_named() {
    let names = [("Upper", "pit: North; seam: U"), ("Upper", "pit: South; seam: VU1, VU2, K1"), ("Middle", "pit: North; seam: MD"), ("Lower", "pit: North; seam: L"), ("Lower", "pit: South; seam: VL")];
    let s = stacks(&three_pits(), &rows(&names)).unwrap();
    let l = at(&s, 3);
    assert_eq!(said(l), ["Lower ← pit: South; seam: K2"]);
    assert!(!l.suggested[0].by_word);
    assert_eq!((l.suggested[0].at.as_str(), l.suggested[0].leaves), ("South, strip S40: K2", 2));
    assert_eq!(l.unnamed.len(), 2 + 6);
    // Put in the Names table, it reads.
    let more = [&names[..], &[("Lower", l.suggested[0].place.as_str())]].concat();
    assert_eq!(at(&stacks(&three_pits(), &rows(&more)).unwrap(), 3).unnamed.len(), 6);
}

/// Pits that use the same words need no names, and nothing is flagged, whether or not a planner names one of them.
#[test]
fn pits_with_the_same_words_need_no_names() {
    let t = pits(&[("A", &[("1", "U M L"), ("2", "U L")]), ("B", &[("1", "U M L"), ("2", "M L")])], None, &["U", "M", "L"]);
    let s = stacks(&t, &[]).unwrap();
    let l = at(&s, 3);
    assert!(l.agree && l.unnamed.is_empty() && l.suggested.is_empty() && l.unmatched.is_empty());
    let s = stacks(&t, &rows(&[("Upper", "seam: U")])).unwrap();
    let l = at(&s, 3);
    assert!(l.agree && l.unnamed.is_empty() && l.suggested.is_empty() && l.unmatched.is_empty());
    assert_eq!(l.order, ["Upper"]);
    assert_eq!(l.stretches.iter().flat_map(|s| &s.words).filter(|w| w.name.is_some()).map(|w| w.word.as_str()).collect::<std::collections::BTreeSet<_>>(), ["U"].into());
}

/// The same count, the same partings: matched by order, whatever the words. And a word that's another seam in the next
/// pit isn't taken as a new name: `U` is B's middle seam here.
#[test]
fn stacks_that_line_up_are_matched_top_down() {
    let t = pits(&[("A", &[("1", "U W1 M W2 L"), ("2", "U W1 M W2 L")]), ("B", &[("1", "T Wa U Wb V")])], None, &["T", "Wa", "U", "Wb", "W1", "M", "W2", "V", "L"]);
    let l = at(&stacks(&t, &[]).unwrap(), 3).clone();
    // B shares U with A, but each has its own next to the other's.
    assert_eq!(l.stretches.len(), 2);
    assert_eq!(said(&l), ["Seam U (new) ← pit: A; seam: U", "Seam U (new) ← pit: B; seam: T", "M (new) ← pit: A; seam: M", "M (new) ← pit: B; seam: U", "L (new) ← pit: A; seam: L", "L (new) ← pit: B; seam: V"]);
    // All taken, every seam has one name and the check has nothing to say.
    let taken: Vec<(&str, &str)> = l.suggested.iter().map(|s| (s.name.as_str(), s.place.as_str())).collect();
    let s = stacks(&t, &rows(&taken)).unwrap();
    assert!(s.refused.is_empty(), "{:?}", s.refused);
    assert!(at(&s, 3).unnamed.is_empty());
    assert_eq!(s.names.list.iter().map(|n| (n.name.as_str(), n.leaves)).collect::<Vec<_>>(), [("Seam U", 3), ("M", 3), ("L", 3)]);
}

/// A word that is one seam on some strips and another further on is said with its strips.
#[test]
fn a_word_used_twice_in_a_pit_is_placed_by_its_strips() {
    let t = pits(&[("A", &[("1", "U L"), ("2", "U L"), ("3", "U L"), ("4", "K U V"), ("5", "K U V")])], None, &["K", "U", "V", "L"]);
    let l = at(&stacks(&t, &rows(&[("Top", "strip: 1-3; seam: U"), ("Base", "strip: 1-3; seam: L")])).unwrap(), 3).clone();
    assert_eq!(l.stretches.iter().map(|s| s.at.as_str()).collect::<Vec<_>>(), ["A, strip 1 to 3", "A, strip 4 to 5"]);
    // Three seams against two, so nothing is guessed; with V left as it is, the two above it are matched.
    assert_eq!((said(&l).len(), l.unmatched.len()), (0, 1));
    let t = pits(&[("A", &[("1", "U L"), ("2", "U L"), ("3", "U L"), ("4", "K U V"), ("5", "K U V")]), ("B", &[("1", "P Q R")])], None, &["K", "P", "U", "Q", "V", "L", "R"]);
    let names = rows(&[("Top", "pit: A; strip: 1-3; seam: U"), ("Top", "pit: B; seam: P"), ("Middle", "pit: B; seam: Q"), ("Base", "pit: A; strip: 1-3; seam: L"), ("Base", "pit: B; seam: R")]);
    let l = at(&stacks(&t, &names).unwrap(), 3).clone();
    assert_eq!(said(&l), ["Top ← pit: A; seam: K", "Middle ← pit: A; strip: 4, 5; seam: U", "Base ← pit: A; seam: V"]);
}

/// A row that can't be read is left out and said, the rest still drawn.
#[test]
fn a_row_that_cannot_be_read_is_said_and_the_rest_drawn() {
    let s = stacks(&three_pits(), &rows(&[("Upper", "pit: North; seam: U"), ("Lost", "pit: North; seam: Q"), ("Area", "area: North")])).unwrap();
    assert_eq!(s.refused.iter().map(|(r, _)| *r).collect::<Vec<_>>(), [2, 3]);
    assert!(s.refused[0].1.contains("no leaf is where Lost is said to be"), "{}", s.refused[0].1);
    assert_eq!(s.names.list.len(), 1);
}

/// Names from a column: its words in the order the stacks have them, a place each, and a place typed for a name wins
/// though its row is above the column's. B's seams are the other way up in the list but not down its blocks.
#[test]
fn names_come_from_a_column_and_a_typed_place_wins() {
    let common = |pit: &str, seam: &str| match (pit, seam) {
        ("A", "U") | ("B", "X1" | "X2") => Some("Upper"),
        ("A", "M") => Some("Middle"),
        ("A", "L") | ("B", "Y") => Some("Lower"),
        _ => None,
    };
    let t = pits(&[("B", &[("1", "X1 X2 W1 Y Z")]), ("A", &[("1", "U W1 M W2 L"), ("2", "U W1 M W2 L")])], Some(("Common seam", &common)), &["X1", "X2", "U", "W1", "M", "W2", "Y", "Z", "L"]);
    let l = at(&stacks(&t, &[]).unwrap(), 3).clone();
    assert_eq!(l.columns.len(), 1);
    let c = &l.columns[0];
    assert_eq!((c.column.as_str(), c.leaves, c.without, c.used), ("Common seam", 9, 1, false));
    let from: Vec<(&str, &str)> = c.names.iter().map(|(n, w)| (n.as_str(), w.as_str())).collect();
    assert_eq!(from, [("Upper", "seam: *; Common seam: Upper"), ("Middle", "seam: *; Common seam: Middle"), ("Lower", "seam: *; Common seam: Lower")]);
    let s = stacks(&t, &rows(&[&[("Lower", "pit: B; seam: X2, Z")], &from[..]].concat())).unwrap();
    // X2 is Lower by hand, the column's Upper notwithstanding: Upper 2 and 1, Middle 2, Lower 2, Y, X2 and Z.
    let mut counts: Vec<(&str, usize)> = s.names.list.iter().map(|n| (n.name.as_str(), n.leaves)).collect();
    counts.sort_unstable();
    assert_eq!(counts, [("Lower", 5), ("Middle", 2), ("Upper", 3)]);
    assert!(at(&s, 3).columns[0].used && at(&s, 3).unnamed.is_empty());
    // Coal or waste comes back down a block, so it's no name for a seam.
    let kind = |_: &str, seam: &str| Some(if seam.starts_with('W') { "Waste" } else { "Coal" });
    let t = pits(&[("A", &[("1", "U W1 M W2 L")])], Some(("Material", &kind)), &["U", "W1", "M", "W2", "L"]);
    assert!(at(&stacks(&t, &[]).unwrap(), 3).columns.is_empty());
}

/// The stacks at the large mine's size (140,000 blocks, two seams, and pits that don't agree): `cargo test --release -p
/// zd-sched stacks_cases::timing -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_the_stacks_at_the_large_mine_s_size() {
    let t = crate::tasks::tests::strip_table(140, 1_000);
    for (said, names) in [("no names", &[][..]), ("one of two named", &[("Upper", "seam: U")][..]), ("both named", &[("Upper", "seam: U"), ("Lower", "seam: L")][..])] {
        let rows = rows(names);
        let started = std::time::Instant::now();
        let s = stacks(&t, &rows).unwrap();
        println!("{said}: {} leaves, {} levels, {} stretches in {:.0} ms", t.rows(), s.levels.len(), s.levels.iter().map(|l| l.stretches.len()).sum::<usize>(), started.elapsed().as_secs_f64() * 1000.0);
    }
}
