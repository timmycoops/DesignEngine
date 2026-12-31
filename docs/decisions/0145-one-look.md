# 0145 — One look: four text sizes, and one way to write a date, a unit and an amount

Date: 2026-12-31 · Status: accepted (Tim, 2026-12-31: "start on the next workstream in the UI lift plan")

From the UI lift plan, workstream 4, first of two parts. The second is the shared cards, charts and key figures (0146).

## Why

Words were typed in at 9, 10, 11, 12, 12.5, 13, 13.5, 14, 16, 20 and 24 px, over a hundred of them under 12. One date had five
spellings: `31 May 2027`, `2027-05-31 20:00`, `10 Jan 27`, `2027-01` and `May 2027`, and June and September were long in some places
and short in others. A volume was m3 on one page and m³ on the next.

## Decision

1. **Four text sizes**: 12 px for small words, 13 for what's read, 15 for a page's title and the sentence it opens with, 18 for a
   figure that stands alone. None under 12, on a page or a chart.
2. **A day is `31 May 2027`**, a time `31 May 2027 20:00`, a month `May 2027`, a quarter `Q2 2027`. Months are three letters. The year is
   left off only where it's plain, and a span says what its ends share once: `3 to 9 Jan 2027`.
3. **What's typed, kept in a table or sent to the engine stays `2027-05-31`**, as that's what it reads.
4. **Units**: m³, t/m³, BCM. A volume in `m3` is shown as m³ and called BCM only by a page that knows it's in the ground, since
   the same unit may be a volume as dumped.
5. **Amounts**: tonnes in full in a table, or as kt (t under one) in a sentence or on a chart; money short as `$3.4 M`; a loss with a
   minus sign.

## How it's worked out

`app.css` clears Tailwind's own sizes and gives the four, so any other does nothing. `panels/format.ts` alone writes a date, a unit's name,
kt and short money. The engine's own sentences keep their dates as it writes them, and `datesSaid` rewords them as they're drawn, any
object's name in them left alone: once for every message line (`WordsSaid`, in the kit), and where a page shows a reason. `tests/look.test.mjs` fails a size of its own or a date made elsewhere. The app's own `--schedule` and `--ready` hold
every word on each page to it as it's drawn (`bench/lookScan.ts`), and every other check lists what its pictures show off it.

## Known limits

- Names are left as they were given, so an object the engine called `Base dug 2027-01` keeps that in Layers and in the run log. A
  name typed into a table with a date in it is only told from a date in a message line, where the project's objects are known.
- The report and the Excel workbook are written by the engine and aren't touched here.
- The labels on the section overview are drawn to its scale, not at one of the four sizes.
