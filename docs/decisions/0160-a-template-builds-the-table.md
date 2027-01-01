# 0160 — A template builds the table, and a pit's blocks are matched to it

Date: 2027-01-02 · Status: accepted (Tim, 2027-01-02: "I want a template that is the built table structure, that will align with the
dataflows and the associated table structure and formulas. Reserves can be easily created and mapped at the same structure")

The Build Plan's "Table calculations plan", TC8b. It amends 0158 (a template holds the whole table) and 0117 (Use a template…).

## Why

A template held what's worked out on a table, and not the table. Put on a pit with other names, each field it read had to be matched and every
formula written again in that pit's names, so no two pits had the same fields, and a schedule built for one had to be fitted to the next. An
empty table couldn't take one at all.

## Decision

1. **A template holds the table's structure as well:** its levels with their lists, whether each is fixed, its default word and which is
   the seam; its fields, with their units and how each adds up; and how its solids are interrogated and its dataflow reads them.
2. **A table with no rows of its own is built from it.** It takes the template's levels and fields under the template's own names, its dataflow
   and steps, then its formulas, views, charts and scenarios as they were written.
3. **The pit's blocks are matched to the template, not the template to the pit.** Each level, each word a run reads (whether a block is coal, its
   place in the column) and each attribute the dataflow reads is found on the blocks by name, or picked. What's picked is kept on the
   table's solids, so blocks taken in again are matched as the first were. What isn't found is said, and nothing is guessed.
4. **A table that has rows or a dataflow of its own keeps its structure.** The template's formulas, views and scenarios go on it with their
   fields matched, as 0158 has it.
5. **One way in.** Use a template… lists Reserves and the site's own templates together, and asks each the same things: which blocks, which
   geology, what they're called here.

## How it's worked out

- `zd_core::recipe::Template` has `levels`, `fields`, `fraction_sets`, `interrogate`, `reserves` and `rows`. `template_structure.rs` keeps them,
  builds a table from them (`built`) and says what's read off the blocks (`block_reads`). `library.add` takes the seam `model` and `reads`, the
  attributes that go by another name; the levels' are `table.add_input`'s `levels`, and `table.input_levels` changes them later.
- The values aren't kept: a template is a structure, and a field comes in blank until a run fills it.
- A dataflow worked out on rows (0099) has its name in front of its fields. Where a project has one of that name the new one is called the
  next, and the formulas, views and dataflows that read its fields follow.
- The library file is version 4. Older ones are read as they are. The project file doesn't change.

**In the app**, the form's third question lists what the template reads, what these blocks have for it, how many have it and what it's for.
The Inputs sheet shows the same for a reserves table's solids afterwards, and changes it there.

## Put right along the way

- A table made with + From solids said every change on Design was "changed in both", since taking its solids in wasn't counted as
  doing so. Take in again now tells a change made here from one made on Design, and matching or interrogating the solids isn't an edit.
- A column picked to fill a level was passed over where the rows had one of the level's own name as well. The pick is read.

## Built

- **Tests**, `crates/zd-commands/tests/template_structure.rs`: an empty table built from a template and given another pit's blocks, with its
  levels called Panel and Ply, has the same fields and tonnes; blocks taken in again are matched as the first were; the new pit's own seam
  model interrogates it, and two row dataflows, one reading the other's fields, give 1,200 t.km and $120 under their new names; a table of a
  CSV's rows gives a blank one its levels and fields; a table with its own rows keeps them. `library.rs`: an older library's levels are read.
- **End to end, on the demo pit** (1,815 blocks, 458 fields): reserves, three formulas and a monthly schedule saved as one template, then put in a
  project whose blocks have another name for strip, block, seam, bench, material, density and ash. Built and run in 0.2 s, it has the same 458
  fields, and the same revenue, cost and margin in each month, to the cent.
- **In the app** (`--library`): Reserves Base saved, a new table built from it in Use a template…, its blocks matched, and the same number in every
  field of every strip, one undo.

## Known limits

- In one project a second pit's row dataflow goes by the next name, so its fields do too: `Haulage (2)\tkm`. In a project of its own they're the same.
- A script among a table's steps isn't kept, nor an Interrogate step on a second seam model. Both are said before it's saved.
- What's matched is the name alone. A density on another moisture basis is matched like any other: the basis is the planner's to check.
