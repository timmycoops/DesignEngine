"""The mine plan template that comes with the app (decision 0161): blocks to a monthly schedule with costs and margin, made
here on a made-up pit from the tools a planner has in the app, then saved whole as a site saves its own.

The pit is six strips of six blocks, 100 m by 60 m, with two flat seams, U (3 m) over L (4.5 m), and overburden that
deepens strip by strip. Every factor, rate, price and cost is made up, for each site to put its own in.

    .venv\\Scripts\\python testdata/synthetic/mine_plan_template.py [--write]

Prints the strips, the months and how long it took. With --write, saves it as the next revision in
crates/zd-commands/templates/mine_plan.json. That file keeps every revision, as a library file does, so a table with an
older one can be brought up to date: never rewrite one that has gone out with the app.
"""

import json
import os
import pathlib
import struct
import sys
import tempfile
import time
import zipfile

import zd

HERE = pathlib.Path(__file__).resolve().parent
SHIPPED = HERE.parents[1] / "crates" / "zd-commands" / "templates" / "mine_plan.json"
NAME = "Mine plan"
NOTE = "Block solids to a monthly schedule with costs and margin: one prestrip fleet and one coal fleet. Every loss, rate, price and cost in it is made up, so put your site's own in."
PLAN = "Base plan"

E0, N0 = 650_000.0, 7_450_000.0
BLOCK, STRIP = 100.0, 60.0
# Name, floor RL, roof RL, air-dried RD, raw ash (%).
SEAMS = [("U", 30.0, 33.0, 1.45, 22.0), ("L", 12.0, 16.5, 1.40, 17.0)]
FACES = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]]

WASTE, COAL, ASH = "Scheduled\\Waste\\volume", "Scheduled\\Coal\\tonnes", "Scheduled\\Coal\\ash_rom"
COLUMNS = [WASTE, COAL, ASH, "Product coal", "Strip ratio", "Revenue", "Waste cost", "Coal cost", "Margin", "Cost a tonne", "Margin a tonne"]


def made(record):
    return record["outputs"][0]["id"]


def flat_grid(path, value, cols=33, rows=25, cell=25.0):
    """A plain Vulcan grid of one value, over the pit and 50 m round it."""
    out = bytearray(b"MADE-UP MINE PLAN TEMPLATE GRID ")
    for v in (E0 - 50.0, E0 - 50.0 + (cols - 1) * cell, N0 - 50.0, N0 - 50.0 + (rows - 1) * cell):
        out += struct.pack(">d", v)
    out += struct.pack(">ii", cols * rows, 0) + struct.pack(">ff", cell, cell) + struct.pack(">ii", cols, rows)
    out += struct.pack(">fi", value, 1) * (cols * rows)
    path.write_bytes(bytes(out))


def seam_model(s, folder):
    lines = ["horizon,parent,material,working,roof,floor,rd,ash"]
    for name, floor, roof, rd, ash in SEAMS:
        n = name.lower()
        for ext, value in (("srg", roof), ("sfg", floor), ("rdg", rd), ("asg", ash)):
            flat_grid(folder / f"{n}.{ext}", value)
        lines.append(f"{name},,coal,yes,{n}.srg,{n}.sfg,{n}.rdg,{n}.asg")
    (folder / "stack.csv").write_text("\n".join(lines) + "\n")
    return made(s.run("seam.build_model", definition=str(folder / "stack.csv"), layer="geology", name="Seam model"))


def blocks(s, strips=6, along=6):
    """Overburden, U, the interburden and L of each block, 26 m of overburden growing 5.5 m a strip and 1.2 m a block."""
    (_, u_floor, u_roof, *_), (_, l_floor, l_roof, *_) = SEAMS
    out = []
    for strip in range(1, strips + 1):
        for b in range(1, along + 1):
            top = u_roof + 26.0 + 5.5 * (strip - 1) + 1.2 * (b - 1)
            x, y = E0 + (b - 1) * BLOCK, N0 + (strip - 1) * STRIP
            for seam, material, horizon, low, high in (("U", "waste", "OB", u_roof, top), ("U", "coal", "U", u_floor, u_roof), ("L", "waste", "U-L", l_roof, u_floor), ("L", "coal", "L", l_floor, l_roof)):
                corners = [[x + BLOCK * (i & 1), y + STRIP * (i >> 1 & 1), high if i >> 2 & 1 else low] for i in range(8)]
                solid = made(s.run("solid.from_mesh", name=f"{strip}_B{b}_{horizon}", layer="blocks", vertices=corners, triangles=FACES))
                words = {"strip": strip, "block": f"B{b}", "seam": seam, "material": material, "horizon": horizon}
                s.run("object.set_attributes", cells=[{"object": solid, "attribute": k, "value": v} for k, v in words.items()])
                out.append(solid)
    return out


def reserves(s, table, solids, model):
    """Interrogate and the starter reserves dataflow, its factors filled in, then the blocks taken in and run."""
    flow = s.dataflow_starter(model, "Reserves")
    factors = s.object(flow["parameters"])["parameters"]
    of = lambda material: next(r for r in factors["rows"] if r.get("when", {}).get("material") == material)["values"]
    of("waste").update({"rd_default": 2.3, "ash_default": 85.0})
    of("coal").update({
        "mad": 3.0, "mis": 8.0, "mrom": 9.0,
        "min_parting": 0.3, "ws_strip_ratio": 1.0, "min_coal_thickness": 0.3, "insitu_ash_cutoff": 50.0, "rom_ash_cutoff": 50.0,
        "roof_loss": 0.1, "floor_loss": 0.05, "edge_loss": 0.0, "other_loss": 2.0,
        "roof_dilution": 0.05, "floor_dilution": 0.05, "edge_dilution": 0.0, "other_dilution": 0.0,
    })
    s.run("parameters.save", table=flow["parameters"], name="Reserves assumptions", content=factors)
    s.run("table.add_step", table=table, step={"kind": "interrogate", "model": model})
    s.run("table.add_step", table=table, step={"kind": "reserves", "dataflow": flow["dataflow"], "model": model})
    s.run("table.add_input", table=table, input={"kind": "solids", "solids": solids, "how": "copy"})
    s.run("table.save_check", table=table, name="Every block balances", kind="balances")
    s.run_table(table)


def money_tables(s):
    s.run("parameters.save", name="Product yield", csv="when seam,yield (%)\n,80\n")
    s.run("table.import", name="Unit costs", csv="What,Rate ($)\nWaste,5.60\nCoal mining,6.50\nWashing,8.00\nRail and port,24.00\nSite overheads,7.00\n")
    s.run("table.import", name="Prices", csv="From,Price ($/t)\n2027-07-01,148\n2028-01-01,139\n")


def scenario(s, table):
    """A prestrip fleet of two diggers and a coal fleet of one, and the four lines of the digging order."""
    sheet = lambda name, csv: made(s.run("table.import", name=name, csv=csv))
    record = s.run(
        "schedule.new", name=PLAN, table=table,
        processes=sheet("Processes", f"process,field,order,digs\nPrestrip,{WASTE},1,yes\nCoal dig,{COAL},2,yes\n"),
        rates=sheet("Rates", "unit,process,rate\nPrestrip fleet,Prestrip,1750\nCoal fleet,Coal dig,850\n"),
        equipment=sheet("Equipment", "unit,class,calendar\nEX1,Prestrip fleet,Prestrip\nEX2,Prestrip fleet,Prestrip\nLD1,Coal fleet,Coal\n"),
        calendars=sheet("Calendars", "calendar,from,hours,availability,utilisation\nPrestrip,2027-07-01,24,88,82\nCoal,2027-07-01,24,88,82\n"),
    )
    rules = s.scenario_table(PLAN, "Dependencies")
    lines = ["process order", "down the stack", "along the strip", "across strips"]
    columns = list(rules["columns"])
    s.run("table.set_rows", table=rules["id"], columns=columns, rows=[[line if c == "rule" else "" for c in columns] for line in lines])
    return next(o["id"] for o in record["outputs"] if o["name"] == PLAN)


def formulas(s, table):
    """The money, each a line over fields and the tables above, and the three measures worked on the totals. A bench of waste has no
    coal and so no day it's out: it earns nothing and still costs its digging, and nothing is worked a tonne there."""
    tonne = lambda amount, tonnes: f"{amount} / {tonnes} if {tonnes} else None"
    field = lambda name: 'row["' + name.replace("\\", "\\\\") + '"]'
    cost = lambda what: f'lookup("Unit costs", "Rate", What="{what}")'
    last = {"by": "same", "total": "last"}
    for name, unit, script, rule, more in (
        ("Product coal", "t", f'{field(COAL)} * lookup("Product yield", "yield", row) / 100', {"by": "sum"}, {}),
        ("Coal out", "", f'schedule("{PLAN}", process="Coal dig").finish()', last, {"words": True}),
        ("Revenue", "$", 'row["Product coal"] * lookup("Prices", "Price", on=row["Coal out"]) if row["Product coal"] else 0', {"by": "sum"}, {}),
        ("Waste cost", "$", f'{field(WASTE)} * {cost("Waste")}', {"by": "sum"}, {}),
        ("Coal cost", "$", f'{field(COAL)} * ({cost("Coal mining")} + {cost("Washing")} + {cost("Site overheads")}) + row["Product coal"] * {cost("Rail and port")}', {"by": "sum"}, {}),
        ("Margin", "$", 'row["Revenue"] - row["Waste cost"] - row["Coal cost"]', {"by": "sum"}, {}),
        ("Strip ratio", "BCM/t", tonne(field(WASTE), field(COAL)), {"by": "from_inputs"}, {"measure": True}),
        ("Cost a tonne", "$/t", tonne('(row["Waste cost"] + row["Coal cost"])', 'row["Product coal"]'), {"by": "from_inputs"}, {"measure": True}),
        ("Margin a tonne", "$/t", tonne('row["Margin"]', 'row["Product coal"]'), {"by": "from_inputs"}, {"measure": True}),
    ):
        s.run("table.calculate", table=table, column={"name": name, "unit": unit, "script": script, "rule": rule, **more})


def results(s, table, plan):
    month = {"scenario": plan, "every": "month"}
    s.run("table.save_view", table=table, name="By strip", group=["strip"], columns=COLUMNS)
    s.run("table.save_view", table=table, name="By month", columns=COLUMNS, by=month)
    for name, kind, field in (("Waste by month", "bars", WASTE), ("Product coal by month", "bars", "Product coal"), ("Strip ratio by month", "line", "Strip ratio"), ("Margin by month", "bars", "Margin")):
        s.run("table.save_chart", table=table, name=name, kind=kind, fields=[field], period=month)


def build(s, folder):
    """The whole plan on the made-up pit; the table and the scenario."""
    model = seam_model(s, folder)
    solids = blocks(s)
    table = made(s.run("table.new", name=NAME))
    reserves(s, table, solids, model)
    money_tables(s)
    plan = scenario(s, table)
    formulas(s, table)
    results(s, table, plan)
    s.run("schedule.run", schedule=plan)
    return table, plan


def show(s, table, plan):
    for ask in ({"group": ["strip"], "columns": COLUMNS}, {"columns": COLUMNS, "by": {"scenario": plan, "every": "month"}}):
        grid = s.table_grid(table, ask)
        assert not grid["said"], grid["said"]
        print("   " + "; ".join(c["name"].split("\\")[-1] for c in grid["columns"]))
        for r in grid["rows"]:
            print(f"   {r['label']:>8}  " + "  ".join("-" if c is None else f"{c:,.2f}" if isinstance(c, float) else str(c) for c in r["cells"]))


def write(s, table, folder):
    """The template as the next revision of the shipped file, with nothing of this machine in it."""
    library = folder / "mine plan.zdlib"
    s.library_save(str(library), table, "Saved", note=NOTE)
    with zipfile.ZipFile(library) as z:
        saved = json.loads(z.read("library.json"))
    item = saved["items"][0]
    before = json.loads(SHIPPED.read_text(encoding="utf-8"))["items"] if SHIPPED.exists() else []
    item.update({"name": NAME, "revision": len(before) + 1})
    # The file's shape is the library's own; its version moves with the newest revision in it.
    text = json.dumps({"version": saved["version"], "items": [*before, item]}, ensure_ascii=False, indent=1) + "\n"
    assert str(folder).replace("\\", "\\\\") not in text and os.environ.get("USERNAME", "\0") not in text, "the template names a folder on this machine"
    SHIPPED.parent.mkdir(exist_ok=True)
    SHIPPED.write_text(text, encoding="utf-8", newline="\n")
    print(f"{SHIPPED.name}: revision {item['revision']}, {len(text) / 1024:.0f} kB")


def main():
    with tempfile.TemporaryDirectory() as t:
        folder = pathlib.Path(t)
        s = zd.Session()
        started = time.perf_counter()
        table, plan = build(s, folder)
        print(f"{NAME} made on 36 blocks in {time.perf_counter() - started:.2f} s")
        show(s, table, plan)
        held = s.template_holds(table)
        assert not held["left"], held["left"]
        print("   holds " + "; ".join(held["holds"]))
        if "--write" in sys.argv[1:]:
            write(s, table, folder)


if __name__ == "__main__":
    main()
