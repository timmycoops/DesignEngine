---
paths:
  - "crates/zd-sched/**"
  - "crates/zd-commands/src/builtin/schedule*.rs"
  - "crates/zd-commands/tests/schedule*.rs"
---

# Scheduling engine

`zd-sched` works a schedule out from tables; `builtin/schedule*.rs` are its commands and views. Decisions 0100 (the
scheduler), 0120 (setup), 0122 (groups, ranged parameters), 0130 (a scenario owns its parts), 0131 and 0133 (paths), 0134
(release logic).

- **Dependencies are never bypassed.** A path, a stay, a claim or a sort only chooses among released tasks.
- **Release logic** (`zd_sched::release`, 0134) is made with the tasks: each one's step before any equipment, and the links
  needed. A run waits on needed links only, so anything that changes what a link means (a share, a lag, a lead) goes in
  `release_logic` too, or a link is dropped that something still needs. The search may keep one too many, never one too
  few. `schedule_release` leaves lines out to try and writes nothing.
- **A path is a row a line** of the Paths table (`zd_sched::paths`): the first line on a unit's path to name a task has
  it, and rows sharing a line number are one line. `group`, `groups by`, `stay`, `claim`, `pick`, `label` and `note`
  (0133) are optional columns, put in the table when a line first uses one; a path using none runs as it did before them.
  `group` may name several, `strip / horizon` (`group_names` in the engine, `groupItems` in the pad: one rule, both sides).
  A row with only a note digs nothing: the pad's note after a path's last line. The pad writes `schedule.set_path`, and
  keeps a unit's line numbers where its class has lines too, as the two are dug by number.
- **Sorts** (`zd_sched::sorts`) are a part of the scenario, as its groups are: a name and what it goes by. A name can't be
  a level's, a field's, a grouping's and a sort's at once.
- **A new owned part** goes in `Schedule`, `OWNED_PARTS` and `parts()` (`zd-core/src/schedule.rs`), `SETUP_PARTS`,
  `part_of`, `set_part` and the setup page's list (`schedule_setup.rs`), `PART_WORDS`, `TREE_PARTS`, and the app's
  `OWNED_PARTS`; and it moves the file version (`exchange.md`).
- **A name is changed by its command**, never by writing the table: `schedule.save_sort` and `schedule.save_grouping`
  follow it everywhere it's used (`GROUPING_NAMED_IN` in `schedule_names.rs`; a new column that can name a grouping goes
  there). One in use is not deleted.
- **A path written out** (`schedule_path_tasks`, 0133): a line's tasks, or the whole path's, in the order the unit goes
  after them, with the dates of the last run. A run keeps a mark of each unit's path (`Reach::path_marks`) and of the
  rest of its setup (`setup_ran`) on its output, so its dates are said to be out of date by what changed, and are its own
  again after an undo. Anything new that moves a date goes in one of the two.
- **What a check keeps** (`SetupCache`, `schedule_held.rs`) is compared by identity, never by revision, which comes round
  again after an undo. Paths and sorts are checked on it without making the tasks again; anything new a check reads is
  either in `SetupParts` or compared there. `kept_as_fresh` in `tests/schedule.rs` holds every view against one made
  afresh.
- **The ground a run leaves** (`schedule_ground.rs`, 0123 SS6): a block is dug once its last task of a process that digs
  is done, and `RunBlocks` is the one place that says so. A solid's floor is taken by `whole_skin` in `mined_out.rs`,
  never by the way its triangles face alone: real floors have slivers, and each becomes a spike.
