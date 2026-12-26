# Kept project files

Files this crate's tests open (`src/zdp/version_tests.rs`). Each was written once, by the build named, and is never
written again: a kept file is what that build wrote, not what this one would (decision 0126). All are small and
synthetic. `.gitattributes` here keeps git from changing a byte of them.

| File | Written by | Holds |
|---|---|---|
| `version-1.zdp` to `version-12.zdp` | the build that first wrote each version | one of every kind of object whose body is JSON, a string at mine grid coordinates and a 10 x 20 x 30 m block of 6,000 m³ |
| `older-tables.zdp` | the build before the table model (PR #288, commit 2ac2c63), file version 1 | five tables in the older forms: a `setup`, `add_up` on columns and `adds` on calculated columns in the names of then, and no levels (decision 0129) |
| `older-tables-folder/` | the same build | the same project as a `.zdproj` folder, kept under a name `.gitignore` lets through |
| `tables-version-3.zdp` to `tables-version-12.zdp` | the build that first wrote each version | `older-tables.zdp` brought up and saved: the same five tables in the one form a table has from version 3 |
| `rules-version-3.zdp` | the build of version 3 (PR #394, commit 28e33aa) | a dataflow whose fields say how they add up under `add_up`, a workflow whose step saves it, and a reserves table of one strip whose thickness, area, length, width and dip have no rule (decision 0129, workstream 2) |
| `rules-version-3-folder/` | the same build | the same project as a `.zdproj` folder |
| `rules-version-4.zdp` to `rules-version-12.zdp` | the build that first wrote each version | `rules-version-3.zdp` brought up and saved: every field and measure with its rule |
| `levels-version-4.zdp` | the build of version 4 (PR #395, commit 32beeea) | a reserves table and a table taken in and never run, each with its levels' default words in a `levels` attribute, and a script's table and a schedule's event log with rows and no levels (decision 0129, workstream 3) |
| `levels-version-4-folder/` | the same build | the same project as a `.zdproj` folder |
| `levels-version-5.zdp` to `levels-version-12.zdp` | the build that first wrote each version | `levels-version-4.zdp` brought up and saved: every table's levels on the table, a default word on its level |
| `setup-version-5.zdp` | the build of version 5 (PR #396, commit a472442) | strip 3's two blocks, a dataflow and its run log: two reserves tables that hold no setup, as a table made before tables kept one did, one with a comment entered since its run; a third run undone; and a reserves table that holds its setup (decision 0129, workstream 4) |
| `setup-version-5-folder/` | the same build | the same project as a `.zdproj` folder |
| `setup-version-5-read.json` | the same build | what that build's own reader made of each of the three tables' settings from the run log, and the blocks it picked: what the step from version 5 must give again |
| `setup-version-6.zdp` to `setup-version-12.zdp` | the build that first wrote each version | `setup-version-5.zdp` brought up and saved beside its run log: each reserves table holding its setup |

`older-tables-writer.rs` is the program that wrote the two older-tables files. It is not built here: it was built
against a checkout of commit 2ac2c63, with that commit's `Cargo.lock`, so the files are that build's own writing.
`rules-version-3-writer.rs` wrote the two rules files the same way, against a checkout of commit 28e33aa, and
`levels-version-4-writer.rs` the two levels files, against a checkout of commit 32beeea.
`setup-version-5-writer.rs` wrote the three setup files against a checkout of commit a472442: it runs that build's
own commands (the solids, the dataflow, four reserves runs, an entry and an undo), then writes the project with two
of the tables holding no setup.

When the file's version moves, `cargo test -p zd-io -- --ignored keep_a_file_of_this_version` writes the new version's
`version-N.zdp`, `tables-version-N.zdp`, `rules-version-N.zdp`, `levels-version-N.zdp` and `setup-version-N.zdp`,
never over one that is there.
