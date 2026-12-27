"""The made-up pit with washability grids (decision 0135): a cumulative floats yield and ash a cut from 1.30 to 1.80, as
most coal models hold them, beside the raw ash; its blocks in a table that interrogates them and works out its reserves.

The coal: six floats fractions of fixed ash in fixed proportions, and the sinks at 70 %, as much of them as brings a place's
raw ash to the raw ash grid's. So each grid holds what the fractions above it add up to, and a record's fractions come
out the same whichever way they are averaged, if they are averaged by the tonnes that float.

    .venv\\Scripts\\python testdata/synthetic/washability_demo.py [folder]

Writes the grids, "Washability demo.zdp" (washability not added yet, for the app's `--washability` check) and "Washability
filled.zdp" (added and run) and "Plant.zdp" (a plant on it) to testdata/synthetic/reserves/washability demo, or the folder
given. Checks every record filled against its own raw ash, and each fraction's ash against the made-up coal's, to a
millionth and to the grids' f32; and the plant's yields against its sums written out here, to a part in a billion.
"""

import math
import pathlib
import sys
import time

import zd

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ramp_template import made  # noqa: E402
from reserves_workflow import CELL, EAST, NORTH, SEAMS, SOUTH, WEST, import_grids, qualities, vulcan_grid, write_grids  # noqa: E402
from workflow_demo import drawn_by_hand, reserves_dataflow, the_steps  # noqa: E402

CUTS = [1.30, 1.40, 1.50, 1.60, 1.70, 1.80]
# The floats' own proportions and ash (%), lightest first: 7.4 % together. The sinks' ash.
SHARE = [0.45, 0.30, 0.12, 0.06, 0.04, 0.03]
ASH = [2.5, 5.0, 10.0, 20.0, 30.0, 40.0]
SINKS = 70.0
# What the plant can be set to.
DENSITIES = [1.30, 1.35, 1.40, 1.45, 1.50, 1.55, 1.60]


def write_washability(folder, definition):
    """The yield and ash grids of the floats at each cut, and their columns put on the seam definition."""
    cols, rows = round((EAST - WEST) / CELL) + 1, round((NORTH - SOUTH) / CELL) + 1
    nodes = [(WEST + c * CELL, SOUTH + r * CELL) for r in range(rows) for c in range(cols)]
    together = sum(f * a for f, a in zip(SHARE, ASH))
    lines = definition.read_text().splitlines()
    codes = [f"{letter}{round(cut * 100)}" for cut in CUTS for letter in "ya"]
    lines[0] += "," + ",".join(codes)
    for k, seam in enumerate(SEAMS):
        floats = [(SINKS - qualities(seam, x, y)[0]) / (SINKS - together) for x, y in nodes]
        for n, cut in enumerate(CUTS):
            share = sum(SHARE[: n + 1])
            ash = sum(f * a for f, a in zip(SHARE[: n + 1], ASH)) / share
            for letter, values in (("y", [100.0 * share * w for w in floats]), ("a", [ash] * len(nodes))):
                name = f"wash_{seam.lower()}_{letter}{round(cut * 100)}.asg"
                (folder / name).write_bytes(vulcan_grid(values, cols, rows))
                lines[k + 1] += "," + name
    definition.write_text("\n".join(lines) + "\n")
    print(f"   {len(SEAMS) * len(codes)} washability grids, {', '.join(codes)}")


def check(s, table):
    """Every record with coal filled, its fractions adding up to its coal and their ash to its raw ash."""
    cols = s.object(table)["columns"]
    labels = ["F1.30", *(f"{a:.2f}-{b:.2f}" for a, b in zip(CUTS, CUTS[1:])), "S1.80"]
    coal, raw = cols["Insitu\\Coal\\tonnes"], cols["Insitu\\Coal\\as"]
    rows, worst = 0, 0.0
    for r, tonnes in enumerate(coal):
        if not tonnes:
            continue
        t = [cols[f"Wash\\{label}\\tonnes"][r] for label in labels]
        a = [cols[f"Wash\\{label}\\ash"][r] for label in labels]
        assert None not in t and None not in a, (r, t, a)
        assert abs(sum(t) - tonnes) <= 1e-6 * tonnes, (r, sum(t), tonnes)
        worst = max(worst, abs(sum(x * y for x, y in zip(t, a)) / tonnes - raw[r]))
        # The grids are f32, and a thin fraction's ash is a difference of two of them: 0.01 % of ash.
        for got, want in zip(a, [*ASH, SINKS]):
            assert abs(got - want) <= 0.01, (r, a)
        rows += 1
    assert rows and worst <= 1e-6, (rows, worst)
    print(f"   {rows} records with coal, each with {len(labels)} fractions; worst raw ash put back together {worst:.2g} % out")


def plant_makes(p, rom, clean, tonnes, ash, density):
    """What a plant of these numbers makes of a record, worked out apart from the step's own formula: % of the ROM and ash."""
    stone = (rom - clean) / rom if clean is not None and clean < rom * (1 - 1e-9) else p["dilution"] / 100
    middles = [p["lightest_rd"], *((a + b) / 2 for a, b in zip(CUTS, CUTS[1:])), p["sinks_rd"]]
    feed = [(t / sum(tonnes) * (1 - stone), a or 0.0, d) for t, a, d in zip(tonnes, ash, middles)] + [(stone, p["stone_ash"], p["sinks_rd"])]
    cut = min(max(density + p["offset"], p["lowest_cut"]), p["highest_cut"])
    kept = [(m / (1 + math.exp(math.log(3) * (d - cut) / p["ep"])), a) for m, a, d in feed]
    floats = sum(m for m, _ in kept)
    fed_ash = sum(m * a for m, a, _ in feed)
    fines = min(max((p["tailings_ash"] - fed_ash) / (p["tailings_ash"] - p["fines_ash"]), 0), 1)
    coarse, fine = floats * p["coarse_share"] / 100, fines * (1 - p["coarse_share"] / 100)
    made = (coarse * sum(m * a for m, a in kept) / floats + fine * min(fed_ash, p["fines_ash"])) / (coarse + fine)
    reaches = 1 - p["breaker_reject"] / 100
    return 100 * min((coarse + fine) * p["yield_factor"], 1) * reaches, made


def add_a_plant(s, table):
    """A plant at its starting numbers on the filled table ("Plant step plan"): every record's yield and ash at every
    density against `plant_makes`, and its product and rejects adding up to its ROM coal."""
    started = time.perf_counter()
    numbers = s.add_plant(table, DENSITIES)["numbers"]
    added = time.perf_counter() - started
    p = s.object(numbers)["parameters"]["rows"][0]["values"]
    started = time.perf_counter()
    s.run_table(table)
    ran = time.perf_counter() - started
    cols = s.object(table)["columns"]
    labels = ["F1.30", *(f"{a:.2f}-{b:.2f}" for a, b in zip(CUTS, CUTS[1:])), "S1.80"]
    rows, worst, pit = 0, 0.0, {d: [0.0, 0.0, 0.0] for d in DENSITIES}
    for r, rom in enumerate(cols["ROM\\Coal\\tonnes_ad"]):
        tonnes = [cols[f"Wash\\{label}\\tonnes"][r] for label in labels]
        if not rom or None in tonnes:
            continue
        ash = [cols[f"Wash\\{label}\\ash"][r] for label in labels]
        for d in DENSITIES:
            of = {what: cols[f"Plant\\{d:.2f}\\{what}"][r] for what in ("yield", "ash", "product", "rejects")}
            for got, want in zip((of["yield"], of["ash"]), plant_makes(p, rom, cols["ROM\\Clean coal\\tonnes_ad"][r], tonnes, ash, d)):
                worst = max(worst, abs(got - want) / max(1.0, want))
            assert abs(of["product"] + of["rejects"] - rom) <= 1e-9 * rom, (r, d, of)
            pit[d] = [x + y for x, y in zip(pit[d], (rom, of["product"], of["product"] * of["ash"]))]
        rows += 1
    assert rows and worst <= 1e-9, (rows, worst)
    print(f"   a plant added in {added * 1000:.0f} ms; the table run in {ran:.2f} s with it; {rows} records at {len(DENSITIES)} densities, worst {worst:.2g} out")
    print("   " + "; ".join(f"{d:.2f}: {100 * made / rom:.1f} % at {ash / made:.2f}" for d, (rom, made, ash) in pit.items()))


def main():
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "reserves" / "washability demo"
    definition = write_grids(folder)
    write_washability(folder, definition)
    s = zd.Session()
    started = time.perf_counter()
    g, model = import_grids(s, folder, definition)
    the_steps(s, g, model, *drawn_by_hand(s))
    print(f"   the pit to blocks in {time.perf_counter() - started:.1f} s")
    flow = reserves_dataflow(s, model)
    made(s.run("table.take_in", name="Pit", layers=["9 blocks"], dataflow=flow, model=model, interrogate={"model": model}, layer="10 reserves"))
    table = next(o["id"] for o in s.objects(layer="10 reserves") if o["kind"] == "table")
    started = time.perf_counter()
    s.run_table(table)
    before = time.perf_counter() - started
    s.save(folder / "Washability demo.zdp")
    started = time.perf_counter()
    s.add_washability(table, [(cut, f"y{round(cut * 100)}", f"a{round(cut * 100)}") for cut in CUTS], "as")
    added = time.perf_counter() - started
    started = time.perf_counter()
    s.run_table(table)
    print(f"   washability added in {added * 1000:.0f} ms; the table run in {before:.2f} s without it and {time.perf_counter() - started:.2f} s with it")
    check(s, table)
    s.save(folder / "Washability filled.zdp")
    add_a_plant(s, table)
    s.save(folder / "Plant.zdp")
    print(f"Saved {folder}")


if __name__ == "__main__":
    main()
