"""A made-up mine of three pits that don't line up and wait on each other, for the dependencies (decision 0134, DP2).

- North: strips 1 to 12 with no 4, eight blocks a strip (six from strip 10). Down each block W1, U, W2, MD, W3 and L,
  with no MD from strip 7 on.
- South: strips S10 to S100, six blocks. OB, VU1, VU2, IB and VL; from S70 the seams are named K1 (for VU1 and VU2) and
  K2 (for VL). Its strips run across North's.
- East: strips 1 to 8, six blocks (four on strips 3 and 6), on benches: RL80, RL70 and RL60, the coal in RL60.

Shared names say what matches: Upper, Middle and Lower. Each pit has its own set of dependencies, and three lines
between pits tie them together. Every leaf has a box solid, so the release logic plays on the pit.

    .venv\\Scripts\\python testdata/synthetic/several_pits.py [folder]

Writes "Several pits.zdp" to the folder (testdata/synthetic/reserves/several pits unless given), its scenario Base run
once. Prints what the check says of the dependencies, held to the links worked out by hand. Made-up coordinates and names.
"""

import pathlib
import sys

import zd

E, N = 650_000.0, 7_450_000.0
WASTE = r"Scheduled\Waste\volume"
COAL = r"Scheduled\Coal\tonnes"
SEAMS = ["W1", "OB", "RL80", "U", "VU1", "K1", "VU2", "W2", "IB", "RL70", "MD", "W3", "L", "VL", "K2", "RL60"]
IS_WASTE = {"W1", "OB", "RL80", "W2", "IB", "RL70", "W3"}
THICK = {"W1": 24, "OB": 30, "RL80": 12, "RL70": 12, "RL60": 12, "W2": 18, "IB": 20, "W3": 15, "U": 4, "MD": 3, "L": 5, "VU1": 2, "VU2": 2, "K1": 4, "VL": 6, "K2": 6}
RD = 1.45


def leaves():
    """Every leaf: its pit, strip, block and seam, and its box (west, south, top, length, width, thickness)."""
    def stack(pit, strip, block, seams, west, south, length, width):
        top = 100.0
        for seam in seams:
            yield pit, strip, block, seam, (west, south, top, length, width, THICK[seam])
            top -= THICK[seam]

    for i in [k for k in range(1, 13) if k != 4]:
        seams = ["W1", "U", "W2", "MD", "W3", "L"] if i < 7 else ["W1", "U", "W2", "W3", "L"]
        for j in range(1, 7 if i >= 10 else 9):
            yield from stack("North", str(i), f"B{j}", seams, 100.0 * (j - 1), 900.0 + 60.0 * (i - 1), 100.0, 60.0)
    for i in range(1, 11):
        seams = ["OB", "VU1", "VU2", "IB", "VL"] if i < 7 else ["OB", "K1", "IB", "K2"]
        for j in range(1, 7):
            yield from stack("South", f"S{10 * i}", f"C{j}", seams, 60.0 * (i - 1), 780.0 - 100.0 * j, 60.0, 100.0)
    for i in range(1, 9):
        for j in range(1, 5 if i in (3, 6) else 7):
            yield from stack("East", str(i), f"D{j}", ["RL80", "RL70", "RL60"], 1100.0 + 80.0 * (j - 1), 300.0 + 50.0 * (i - 1), 80.0, 50.0)


def box(west, south, top, length, width, thick):
    x, y, z = (E + west, E + west + length), (N + south, N + south + width), (top - thick, top)
    vertices = [[x[i & 1], y[i >> 1 & 1], z[i >> 2 & 1]] for i in range(8)]
    triangles = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]]
    return vertices, triangles


NAMES = [
    ("Upper", ["pit: North; seam: U", "pit: South; seam: VU1, VU2", "pit: South; strip: S70-S100; seam: K1"]),
    ("Middle", ["pit: North; seam: MD"]),
    ("Lower", ["pit: North; seam: L", "pit: South; seam: VL, K2", "pit: East; seam: RL60"]),
]
# rule, set, from, to, note
LINES = [
    ("process order", "", "", "", ""),
    ("down the stack", "", "", "", ""),
    ("before", "Coal ahead", "seam: Middle", "strip: +1; seam: Upper", "Middle out before the next strip's Upper"),
    ("before", "Strip by strip", "seam: Lower", "strip: +1; seam: Upper", "A strip finished before the next one's coal"),
    ("before", "Benches", "seam: RL60", "strip: +1; seam: RL80", "Down to the bottom bench, then the next strip"),
    ("before", "", "pit: North; strip: 1-3; seam: Lower", "pit: South; strip: S10; seam: OB", "South opens once North has three strips out"),
    ("before", "", "pit: South; strip: S10-S30; seam: Lower", "pit: East; strip: 1; seam: RL80", "East waits for South's first three strips"),
    ("before", "", "pit: East; strip: 1-2; seam: Lower", "pit: North; strip: 8; seam: Upper", "North's strip 8 waits for East's first two"),
]


def main():
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent / "reserves" / "several pits"
    folder.mkdir(parents=True, exist_ok=True)
    s = zd.Session()
    rows, cells = [f"Pit,Strip,Block,Seam,{WASTE} (m3),{COAL} (t)"], []
    for pit, strip, block, seam, b in leaves():
        volume = b[3] * b[4] * b[5]
        waste, coal = (volume, "") if seam in IS_WASTE else ("", volume * RD)
        rows.append(f"{pit},{strip},{block},{seam},{waste},{coal}")
        vertices, triangles = box(*b)
        solid = s.run("solid.from_mesh", name=f"{pit} {strip} {block} {seam}", layer=f"{pit} blocks", vertices=vertices, triangles=triangles)["outputs"][0]["id"]
        cells += [{"object": solid, "attribute": a, "value": v} for a, v in zip(["Pit", "Strip", "Block", "Seam"], [pit, strip, block, seam])]
    s.run("object.set_attributes", cells=cells)

    def table(name, csv):
        return s.run("table.import", name=name, csv=csv)["outputs"][0]["id"]

    reserves = table("Reserves", "\n".join(rows) + "\n")
    s.run("table.levels", table=reserves, levels=[{"name": "Pit"}, {"name": "Strip"}, {"name": "Block"}, {"name": "Seam", "positions": SEAMS, "fixed": True}])
    made = s.run(
        "schedule.new", name="Base", table=reserves, start="2027-01-01",
        processes=table("Processes", f"process,field,order,digs\nWaste dig,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"),
        rates=table("Rates", "unit,process,rate\nEX1,Waste dig,2500\nEX2,Waste dig,2500\nEX3,Waste dig,1800\nLD1,Coal dig,900\nLD2,Coal dig,900\n"),
        equipment=table("Equipment", "unit,calendar\n" + "".join(f"{u},Site\n" for u in ["EX1", "EX2", "EX3", "LD1", "LD2"])),
        calendars=table("Calendars", "calendar,from,hours\nSite,2027-01-01,20\n"),
    )
    base = next(o["id"] for o in made["outputs"] if o["name"] == "Base")
    for name, places in NAMES:
        s.run("schedule.save_name", schedule=base, name=name, places=places)
    for name, pits in [("Coal ahead", "North"), ("Strip by strip", "South"), ("Benches", "East")]:
        s.run("schedule.save_set", schedule=base, name=name, pits=pits)
    rules = s.scenario_table("Base", "Dependencies")
    columns = list(rules["columns"]) + [c for c in ["set", "note"] if c not in rules["columns"]]
    lines = [dict(zip(["rule", "set", "from", "to", "note"], line)) for line in LINES]
    s.run("table.set_rows", table=rules["id"], columns=columns, rows=[[line.get(c, "") for c in columns] for line in lines])

    check = s.scenario("Base", check=True)
    for line in check["check"]:
        if not line["ok"] or line["part"] in ("sets", "names", "dependencies"):
            print(f"{line['part']}: {'' if line['ok'] else 'REFUSED '}{line['said']}")
    said = next(line["said"] for line in check["check"] if line["part"] == "dependencies")
    # By hand. Down the stack, a link less than its seams a block: 368 North, 216 South, 88 East. Row 3: every Middle block
    # holds every Upper one on the next strip, 7 pairs of strips 8 by 8, one 8 by 6, two 6 by 6. Row 4: nine 6 by 6. Row 5:
    # 6, 6, 4, 6, 6, 4, 6, 6 blocks, each by the next. Rows 6 to 8: 24 by 6, 18 by 6, 12 by 8. The gaps: Middle missing on
    # strips 7 to 11, which hold a strip after them.
    for words in ["672 down the stack", "568 before, row 3", "324 before, row 4", "204 before, row 5", "144 before, row 6", "108 before, row 7", "96 before, row 8", "36 blocks without"]:
        assert words in said, words
    assert check["ready"], "the check passes"
    s.run("schedule.run", schedule=base)
    print(f"{len(rows) - 1} leaves, {s.scenarios()[0]['output']['rows']} tasks dug; {s.save(folder / 'Several pits.zdp') and folder}")


if __name__ == "__main__":
    main()
