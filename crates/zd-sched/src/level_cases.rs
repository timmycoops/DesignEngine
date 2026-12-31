//! Blocks kept level (0142) on the made-up mines of the rolling ramps' tests, every link worked out by hand. Counts are
//! exact. The mines' benches are a level called Horizon, numbered from 1 down.

use crate::deps::{Rule, RuleKind};
use crate::ramps_cases::{ground, lines, mine, planned, whole};
use crate::tasks::Plan;
use crate::tasks::tests::{find, waits};
use crate::way_out::no_way_out;

/// Lines with blocks kept level, `within` so many.
fn level(benches: usize, ramps: &[(&str, &str, &str)], more: &[(&str, &str, &str)], within: &str) -> Vec<Rule> {
    let mut rules = lines(benches, ramps, more);
    let mut rule = Rule::new(RuleKind::BlocksLevel);
    rule.within = if within.is_empty() { Vec::new() } else { vec![within.into()] };
    rules.push(rule);
    rules
}

/// Each link the levelling made, as the task and the one it waits for: strip, block and bench.
fn made(p: &Plan) -> Vec<String> {
    let i = p.rules.iter().position(|r| r.kind == RuleKind::BlocksLevel).unwrap();
    let word = |t: usize| p.words[p.tasks[t].row].join("/");
    let mut out: Vec<String> = (0..p.tasks.len()).flat_map(|t| p.tasks[t].waits_on.iter().filter(|w| w.rule == i).map(move |w| (t, w.on))).map(|(t, u)| format!("{} after {}", word(t), word(u))).collect();
    out.sort();
    out
}

#[test]
fn a_block_is_no_more_than_a_bench_below_the_ones_beside_it() {
    let t = whole(1, 3, 3);
    let one = planned(&t, &level(0, &[], &[], "1 horizon"), None).unwrap();
    // Benches 2 and 3 of a block after the bench above in each block beside it: block 2 has two of those.
    assert_eq!(made(&one), ["1/1/2 after 1/2/1", "1/1/3 after 1/2/2", "1/2/2 after 1/1/1", "1/2/2 after 1/3/1", "1/2/3 after 1/1/2", "1/2/3 after 1/3/2", "1/3/2 after 1/2/1", "1/3/3 after 1/2/2"]);
    let i = one.rules.len() - 1;
    assert_eq!((one.gaps[i].loops, one.gaps[i].bare), (0, 0));
    // Within two, only bench 3 waits, for bench 1.
    let two = planned(&t, &level(0, &[], &[], "2 horizons"), None).unwrap();
    assert_eq!(made(&two), ["1/1/3 after 1/2/1", "1/2/3 after 1/1/1", "1/2/3 after 1/3/1", "1/3/3 after 1/2/1"]);
    // Three benches can't be more than three apart.
    assert!(made(&planned(&t, &level(0, &[], &[], "3 Horizon"), None).unwrap()).is_empty());
}

#[test]
fn a_bench_the_block_beside_hasnt_is_not_waited_for() {
    // Block 2 starts at bench 2: block 1's bench 2 has nothing above it there, and its bench 3 waits for block 2's bench 2.
    let t = mine(1, 2, 3, |_, b, k| (b, k) != (2, 1));
    let p = planned(&t, &level(0, &[], &[], "1 horizon"), None).unwrap();
    assert_eq!(made(&p), ["1/1/3 after 1/2/2", "1/2/2 after 1/1/1", "1/2/3 after 1/1/2"]);
}

#[test]
fn a_link_that_would_loop_with_another_line_is_left_out_and_counted() {
    // Block 1 down to bench 2 before block 2 starts: so block 1's bench 2 can't wait for block 2's bench 1.
    let p = planned(&whole(1, 2, 3), &level(0, &[], &[("before", "block: 1; horizon: 2", "block: 2; horizon: 1")], "1 horizon"), None).unwrap();
    assert_eq!(made(&p), ["1/1/3 after 1/2/2", "1/2/2 after 1/1/1", "1/2/3 after 1/1/2"]);
    assert_eq!(p.gaps[p.rules.len() - 1].loops, 1);
}

#[test]
fn a_strips_ramp_is_kept_level_with_itself_and_not_with_the_ground_beside_it() {
    let p = planned(&whole(2, 3, 3), &level(3, &[("West", "", "blocks 1 to 3")], &[], "1 horizon"), None).unwrap();
    // Dug first: block 1's bench 1, block 2's 1 and 2, block 3's 1 to 3. Then strip 1's ramp, block 2's bench 3 after block
    // 1's bench 2. Strip 2's ramp stays.
    let own = |s: usize| [format!("{s}/2/2 after {s}/1/1"), format!("{s}/2/2 after {s}/3/1"), format!("{s}/3/2 after {s}/2/1"), format!("{s}/3/3 after {s}/2/2")];
    let mut want: Vec<String> = own(1).into_iter().chain(["1/2/3 after 1/1/2".to_string()]).chain(own(2)).collect();
    want.sort();
    assert_eq!(made(&p), want);
}

#[test]
fn how_near_level_is_said_in_benches_or_refused() {
    let t = whole(1, 2, 2);
    let said = |within: &str| planned(&t, &level(0, &[], &[], within), None).unwrap_err();
    // The table's benches have another name, and nothing said is one bench.
    for within in ["", "1 bench", "2 benches"] {
        assert!(said(within).contains("the table has no level bench") && said(within).contains("say within 1 Horizon"), "{}", said(within));
    }
    for within in ["bench", "0 horizons", "1.5 horizons", "ten metres"] {
        assert!(said(within).contains("like 1 bench"), "{within}: {}", said(within));
    }
    assert!(said("1 block").contains("the table has no level block"), "{}", said("1 block"));
}

#[test]
fn the_end_of_a_strip_is_a_way_out_from_a_step_below_its_own_surface() {
    // Block 4's surface is a bench lower than the rest, as a dip or a gully has it. Its first bench, the pit's second, dug
    // from the ground there and its next from a step below: 10 m over a 100 m block is 10 %. The one under that is dug from
    // 20 m down, with no way up.
    let t = mine(1, 4, 4, |_, b, k| (b, k) != (4, 1));
    let dig = |p: &Plan| {
        let mut dug = vec![None; p.words.len()];
        for (at, bench) in ["2", "3", "4"].iter().enumerate() {
            dug[(0..p.words.len()).find(|&r| p.words[r] == ["1", "4", bench]).unwrap()] = Some([at as f64, at as f64 + 1.0]);
        }
        dug
    };
    for heights in [true, false] {
        let p = planned(&t, &lines(4, &[("West", "", "blocks 1 to 4")], &[]), heights.then(|| ground(&t, 100.0, &[10.0; 4]))).unwrap();
        let stuck: Vec<String> = no_way_out(&p.ramps, &dig(&p)).iter().map(|&r| p.words[r].join("/")).collect();
        assert_eq!(stuck, ["1/4/4"], "heights {heights}");
    }
    // Shallow benches: 4 m and 8 m below the ground are both a road up over the block, wherever the pit's first bench is.
    let p = planned(&t, &lines(4, &[("West", "", "blocks 1 to 4")], &[]), Some(ground(&t, 100.0, &[4.0; 4]))).unwrap();
    assert_eq!(no_way_out(&p.ramps, &dig(&p)), Vec::<usize>::new());
}

#[test]
fn a_levelled_bench_waits_as_its_task_says() {
    let p = planned(&whole(1, 2, 2), &level(0, &[], &[], "1 horizon"), None).unwrap();
    let said = waits(&p, find(&p, "Dig on 1 › 1 › 2"));
    assert!(said.iter().any(|w| w.contains("1 › 2 › 1")), "{said:?}");
}
