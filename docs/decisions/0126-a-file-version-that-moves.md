# 0126 — A project file's version moves: every change to what a file holds moves it on by one and adds a step to one list, an older file is brought up as it opens, and a newer one is refused in plain words

Date: 2026-12-12 · Status: accepted (Tim, 2026-12-12: "Yes agree - go for it", to the order of the review's structural
items, starting with the file format version)

## Why

The review of 10 December found the `.zdp` file's version had never moved: it was 1 after 380 pull requests. Every
change to what a file holds had been taken up some other way, and none of those ways can ever be taken out, because
nothing in a file says which of them it needs:

- defaults for what's missing (225 in `zd-core`);
- readers that take an old form or the new one, tried in turn;
- conversions run on every open, at the same revisions (`read_project`, `one_list_on_open`);
- commands the session runs as a project opens (filters as ranges, a table's own recipe).

It also left the other direction open. A file saved by a newer build and opened by an older one either stopped on a
raw read error naming a field, or, where the older build ignored what it didn't know, opened and then dropped it at the
next save without a word. With several builds on one machine (the app, and a spike or two) that is one click away.

It is cheap now, while every file is Tim's, and dear once anyone else holds files.

## Decision

1. **The version moves with every change to what a file holds.** A change is anything an older build would refuse,
   misread or drop when it saved: a field added to, renamed in or taken out of an object's JSON body, the manifest or
   the run log, or a value that now means something else. Each moves `ZDP_VERSION` on by one. The version is 2 from
   this record on.
2. **One list of steps, in one place** (`crates/zd-io/src/migrate.rs`). Each move of the version adds one step to the
   end of the list: the version it starts from, a line on what changed, and, where an older file doesn't read as it
   is, how to rewrite it. A test fails if the version has moved without its step. A step that has shipped is never
   changed, since files converted by it are already out there.
3. **An older file is brought up as it opens.** Every step from the file's version on is run, in order, on the file's
   JSON as it was saved, before any of it is read into this build's types. What that converted is said as the project
   opens, with the other conversions. A step that fails stops the open and says which step, on which object and why;
   the file is left as it was.
4. **The file keeps its old form until it's saved.** An older file that reads as it is stays at its version until
   something in it changes, so a build of its own version can still open it. A file that a step rewrote is written at
   this build's version by the next save, whether or not anything else changed.
5. **A newer file is refused in plain words, before the rest of it is read:** "this project was saved by a newer
   build of the app: its file is version 3, and this build reads up to version 2. Open it with that build or a newer
   one". The version is read first, on its own, so a manifest the newer build changed can't trip the reader before it
   gets that far.
6. **Older project folders go through the same steps.** A `.zdproj` folder (0058) was last written before versions
   moved, so its JSON goes through every step, as a version 1 file's does.
7. **A file from every version is kept, and must still open.** `crates/zd-io/tests/data/version-N.zdp` holds one
   small project a version, written by that version and never written again. A test opens each and checks what it
   holds. When the version moves, the test fails until the new version's file is written and committed.
8. **What was done before versions moved stays as it is.** Version 1 files differ among themselves, so the defaults
   and the conversions on every open still read them. They are not gated on the version here: some of what they
   convert can still be made by a running build (the table model's older forms, the review's structural item 4), so a
   version 2 file may hold it. They move into the list, or go, as that work lands.
9. **The Parquet tables keep their own versions** (0058): a table changes only by columns that may be empty, or by a
   new version its readers know. The file's version is over all of it.

What this costs: a build made before a change refuses a file saved after it. That is the point, and it is also a
nuisance with several builds on one machine: a spike's app refuses a project the main app has since saved, until the
spike's branch takes `main` in. Two branches that each move the version meet at the merge, on the version and on the
end of the list; the second to merge takes the next number, as decision records do.

## Built

**The version, the steps and the kept files** (2026-12-12). `zd-io/src/migrate.rs` holds `ZDP_VERSION` (2), the
`Migration` steps (`MIGRATIONS`: one, from version 1, which rewrites nothing) and `Stored`, what a step may rewrite:
each object's JSON body by kind (`each_body`) and the run log (`run_log`). A body a step leaves alone stays byte for
byte as the file holds it; one it changes goes through JSON once, numbers exactly (`float_roundtrip` is on).
`read_project` and `ZdpStore::open` read the manifest's format and version first (`checked_manifest`), run the steps
on an older file, and give back the file's `version` and whether anything was `rewritten`. `ProjectStore::open` does
the same for a folder, and its `Opened` now carries what was `converted`, which the session says as it opens.
`StoreError::Version` says a newer file in the words above. An older file that reads as it is still fills the save
cache from its own entries, so the first open after the version moves encodes nothing.

Tests, all synthetic:

- **The steps** (`migrate.rs`, 6): a file at version 1 goes through a rename then a change of units, in order: a
  batter of 65° becomes a slope of one in 0.4663076582, one of 70° one in 0.3639702343, to 1e-9; a file at version 2
  skips the rename; mine grid coordinates (E 650,000.125, N 7,450,000.875) come through a rewrite exactly; a step that
  fails names itself and the object; this build's list has one step from each earlier version, and a list with a
  version moved and no step, a step out of order or a step twice is refused.
- **A file, end to end** (`zdp/version_tests.rs`, 6): an older file is rewritten as it opens, keeps its old form on
  disk, is written at this version by a save with nothing else changed, and is not converted again; an older file
  that reads as it is saves nothing until something changes, then encodes only what changed; a newer file whose
  manifest this build's reader would trip on is refused in the words above and not locked; a failed step leaves the
  file's bytes as they were; a project folder goes through the steps; the files kept from versions 1 and 2 open and
  hold a string at mine grid coordinates exactly, a 10 x 20 x 30 m block of 6,000 m³ to 1e-6 m³, and one of each
  kind whose body is JSON.

Not timed on a large project. On a file of this build's version the added work is one read of the manifest's first
two fields.

## Known limits

- **Nothing checks that a change to what a file holds moved the version.** The test checks only that a moved version
  has its step and its kept file. The rule is in `.claude/rules/exchange.md` and CLAUDE.md's stack table, for every
  session to follow.
- The kept file for version 1 is version 2's under the earlier number: the two hold exactly the same. It is not one
  of the older version 1 forms, which their own tests cover.
- The kept project is small: one of each kind whose body is JSON, most of them empty. A step that rewrites a kind
  should add to its own tests a file that holds what it rewrites.
- A table's JSON body in a folder is the whole table, values and all; in a `.zdp` it is the table's settings and its
  columns' headers. A step on tables sees either, under the same names.
- A step works on JSON bodies and the run log. One that must change the manifest, an attribute or a Parquet table has
  nowhere to go yet.
