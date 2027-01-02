# 0161 — A mine plan template comes with the app

Date: 2027-01-02 · Status: accepted (Tim, 2027-01-02, on the cover: blocks to a monthly schedule with costs and margin, one prestrip and
one coal fleet, made-up figures for each site to replace, in the same list as the site's own)

The Build Plan's "Table calculations plan", TC8c. It uses 0160 (a template builds the table) and amends 0158 (the library is one file).

## Why

The tools to go from blocks to a margin by month were all there, and a new user had to put them together from nothing. The template had to be
made from those tools alone: anything it needed that they couldn't do is a fault in the tool, put right for every table.

## Decision

1. **The app ships templates, in every library list.** They are beside the site's own in Use a template…, Add from library… and the
   Library page, with or without a library file, and say they come with the app.
2. **They are read, never written.** The site's file holds the site's alone. A site can't save over the app's name; it saves its own under another.
3. **Nothing about one is special.** It is an ordinary library item, made by the calls a planner's clicks make, and the app knows nothing of what
   its numbers mean. Every revision that has gone out is kept, so a table with an older one can be brought up to date.
4. **The first is Mine plan:** pit, strip, block, seam and bench; the starter reserves dataflow; a prestrip fleet and a coal fleet under four
   dependency lines; product coal, revenue, waste cost, coal cost and margin; strip ratio, cost a tonne and margin a tonne as measures;
   By strip, By month and four monthly charts. **Every loss, rate, price and cost in it is made up**, and its note says so.
5. **A run measures the blocks it needs measured.** Where the reserves dataflow reads `volume` and a solid taken in has none, the run measures it
   first, and says so. A solid that has a volume keeps it.

## How it's worked out

- `crates/zd-commands/templates/mine_plan.json` is a library file's own JSON, built into the engine. `app_library.rs` reads it, and its
  `read_library` gives the file's items and then the app's. `LibraryItem.shipped` marks them; it's never saved.
- `testdata/synthetic/mine_plan_template.py` makes the template on a made-up pit. `--write` adds it as the next revision.
- `table_run.rs` runs `solid.measure` on the unmeasured solids before the reserves step. `template_reads` says `measured` for what it will fill.

## Put right along the way

- **A block cut again on Design kept its old volume when taken in again**, so its tonnes were the old block's. Its table's own measures are now
  dropped where the mesh has changed, and the run measures it afresh.
- **A bench of waste alone had no margin, and the table's margin left its cost out.** The price is by the day the coal is out, and such a bench
  has none: blank revenue made a blank margin. Found by putting the template on the demo pit in the app. Its revenue is now nothing, and the
  figures a tonne are blank there.

## Built

- **Tests**, `crates/zd-commands/tests/mine_plan_template.rs`: a second pit of 20 blocks, every attribute under another name and nothing measured, and a bench of waste alone on top, goes
  from solids to margin by month through the template. Its 5,006,400 BCM, 1,417,664 t ROM, $167.85 M revenue and $82.12 M margin match a
  sum worked from the seams' roofs, floors and densities, to 1e-9, and the months add to them. The app's templates are listed with no
  file, and never written to one. `take_again.rs`: a block with no volume is measured as the table runs, one cut again is measured afresh, and one with
  a volume is left alone, to 1e-9.
- **In the app** (`--library`): Mine plan put on the demo pit from Use a template…, its schedule run, and a margin in every strip.

## Known limits

- Its seam names aren't asked for: the yield is one figure for every seam until the site adds rows to Product yield.
- A block's coal is priced on the day the block's coal is finished, not spread over the days it was dug.
- Dumps, hauls, trucks and blending are for later templates.
- Blocks with a bench need its floor as `bench_floor`, as the cut writes it; under another name the run is refused, and says so.
