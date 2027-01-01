# 0158 — A template holds the whole table

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01: "Yep agree with that, start on the formulas", the plan; "Yes do it" to starting TC7)

From the Build Plan's "Table calculations plan", workstream TC7, after measures (0156).

## Why

The library kept a table's dataflow and parameter tables (0111), which is what a table was then. Since, a table has gained formulas that
read anything, measures, charts by month and a scenario that digs it, and none of them could be taken to another project: they were
written again, field by field. Tim: "we use those to create our mine plan template utilising the tools we have available". A template has to hold
everything those tools make before one can be built from them.

## Decision

1. **A table saved whole to the library is a template.** It's the library's recipe with more in it, not another kind of thing: the dataflow
   and its parameter tables, the formulas and measures, the ranges, views, charts and checks, and the scenarios with their own tables.
2. **What a formula looks up goes with it:** a price table, a parameter table, a script. In the project it's put in, one of that name already
   there is read instead, and where it differs that's said. Calendars, downtime and washability are shared where they're the same.
3. **Its fields are matched to the table's.** Each one a template reads is matched by name, or picked, numbers to numbers and words to words.
   Every formula, view and scenario is then written in the table's own names. One left unmatched stays as it was written, and what reads it
   is listed: nothing is guessed.
4. **Its parts come singly:** the dataflow, the formulas and measures, the analysis, the scenarios.
5. **The table's own is never overwritten.** Where it has another range of the same name, the template's comes in under the next name, and the
   parameter rows (0157), views and steps that came with it read that one. A formula it has by that name is kept and said. A scenario whose name is taken comes in as the next
   one, and the formulas that read it follow.
6. **A newer revision is brought in piece by piece,** as a parameter table's is (0111): what the library changed is taken, what was changed
   here is kept, and what both changed is kept and said. A scenario taken out here stays out.
7. **What it leaves behind is said before it's saved:** the blocks themselves, the starting surface, the dumps, tables made by a run and tables over
   5,000 rows. Those belong to one pit.

## How it's worked out

`zd_core::script::respelled` reads a formula as the checker does and changes only the names: of columns, tables, scenarios and the keys of
a lookup, in code and not in comments or plain text. `template_names.rs` does the same for every other place a name is held, sharing the lists the
scenario tables' own renames use. `template.rs` gathers a template off a table, puts one on as one undo, and notes it on the table with the
matches made and what stands for each thing it held. An update puts both revisions on a copy of the table with none of it there, so the
two and the table are compared in the same names.

A range is held by its name, since its id is the table's: a parameter's rows, a view or a filter that names one is given the id of this
table's as it's put on, and again in an update.

The library file is version 3. Older ones are read as they are; an older build refuses a newer one. The project file doesn't change.

**In the app**, Save to library says what a template of the table keeps and what it doesn't. Add from library ticks its parts and lists each
field it reads, what reads it, and this table's to go to. The templates on a table are at the foot of the same form, each with Update….

## Built

- **Tests**, `crates/zd-commands/tests/templates.rs`, money to 1e-9 of itself: eight formulas and measures put on a table with other
  names give the same margin of 18,296 $k and 7.645 BCM a tonne, and the same number on every block; a scenario put in another project digs the
  same blocks with the same diggers to the same minute, its rate formulas in the new names; what's unmatched, left out or already there is said;
  parts alone; a newer revision against changes made here, and one saved again from another table. `recipe_library.rs`: a formula that reads
  the dataflow's own parameters. A parameter's rows for a range give the same $768,000 on a table with no ranges and on one with another
  range of that name, and a parameter that came in an update reads this table's range. Python has the same calls (`template_holds`, `library_add_preview`).
- **In the app** (`--library`): on a copy of the demo, two pits with a formula, a measure and a scenario saved from Share; put on a
  table with other names, its two fields matched in the form, one undo, the same numbers and the scenario finishing the same day; then both
  tables changed, and the next revision brought in with the table's own change kept.
- **Timings**: 140,220 rows, eight formulas and measures and a scenario (release): saved in 10 ms to a 2 KB file, previewed in 5 ms, put on
  another table in 29 ms, and held against the library in 62 ms.
- **Put right along the way**: updating a copied table changed the first table's scenario. It changes only the copy now.

## Known limits

- Save the next revision from the table it was first saved from, or one with the same field names. Saved from a table with others, it reads
  those, and a table that has the first revision has them unmatched: Update says which before it's taken.
- A template's dataflow isn't updated in place. Its parameter tables are, one by one, and the dataflow alone can be added again.
- A view or a chart by month of a scenario that isn't taken is left out, and said.
- A scenario's own tables name a range by its name, so where the table has another range of that name they read the table's. That's said as
  the template is added. An update reads the table's own in the same way.
- A table of more than 5,000 rows that a formula looks up isn't kept. The project it goes to needs its own of that name.
- "Use a template…" on an empty table still asks for blocks and a seam model and starts from a dataflow. The two become one way in when the first
  template is agreed (TC8).
