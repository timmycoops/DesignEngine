# Kept project files

Files this crate's tests open (`src/zdp/version_tests.rs`). Each was written once, by the build named, and is never
written again: a kept file is what that build wrote, not what this one would (decision 0126). All are small and
synthetic. `.gitattributes` here keeps git from changing a byte of them.

| File | Written by | Holds |
|---|---|---|
| `version-1.zdp`, `version-2.zdp`, `version-3.zdp` | the build that first wrote each version | one of every kind of object whose body is JSON, a string at mine grid coordinates and a 10 x 20 x 30 m block of 6,000 m³ |
| `older-tables.zdp` | the build before the table model (PR #288, commit 2ac2c63), file version 1 | five tables in the older forms: a `setup`, `add_up` on columns and `adds` on calculated columns in the names of then, and no levels (decision 0129) |
| `older-tables-folder/` | the same build | the same project as a `.zdproj` folder, kept under a name `.gitignore` lets through |
| `tables-version-3.zdp` | the build that first wrote version 3 | `older-tables.zdp` brought up and saved: the same five tables in the one form a table has from version 3 |

`older-tables-writer.rs` is the program that wrote the two older-tables files. It is not built here: it was built
against a checkout of commit 2ac2c63, with that commit's `Cargo.lock`, so the files are that build's own writing.

When the file's version moves, `cargo test -p zd-io -- --ignored keep_a_file_of_this_version` writes the new version's
`version-N.zdp` and `tables-version-N.zdp`, never over one that is there.
