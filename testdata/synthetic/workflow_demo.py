"""A workflow to learn from (decision 0065): the made-up pit taken from a toe to interrogated blocks, captured as a
workflow with a note on every step and a pause to look at the strips, saved as "Workflow demo.zdp".

What you draw by hand stays yours, and the workflow does the rest from it:

- the base toe (on '1 toes'), the pit limit (on '0 pit limit'), the ramp strings (on '0 ramp strings') and the
  first block line with the two closing lines (on '7 block lines') are drawn first and are not steps: edit any of them,
  run the workflow again, and everything after follows;
- the highwall is 65 degrees to the base of weathering, a 30 m berm there, then 45 degrees to the topography, with 50 m
  roads at 10 % starting 100 m inside the pit's west end: A straight up both walls of strips 1 to 5, and B on strip 6,
  the final highwall, turning back on the berm, a switchback;
- each step puts what it makes on a layer numbered in the order of the workflow: '1 toes', '2 faces', '3 pit',
  '4 strips', '5 seam pieces', '6 benches', '7 block lines', '8 block polygons', '9 blocks';
- it's saved with only the toes, the pit limit, the block lines and the blocks on show, so what the run makes is what
  you see; the grids, faces, pit, strips, seam pieces and polygons are a tick away in Layers.

The grids and the seam model are imported first and aren't steps either: they're the geology the workflow reads.

    .venv\\Scripts\\python testdata/synthetic/workflow_demo.py [folder]

Writes the grids and "Workflow demo.zdp" to the folder (testdata/synthetic/reserves/workflow demo by default), and prints
the steps, how long the run took and what it made.
"""

import pathlib
import sys
import time

import zd

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ramp_template import at, made  # noqa: E402
from reserves_workflow import BASE, LIMIT_EAST, LIMIT_NORTH, LIMIT_SOUTH, LIMIT_WEST, STRIP_WIDTH, STRIPS, import_grids, write_grids  # noqa: E402

BLOCK_LENGTH = 100.0

# A note on each step, by its command (and its name where one command is used for several steps): why it's there.
NOTES = {
    "string.offset Toe": "The base toe offset north a strip width (60 m) five times: one toe a strip.",
    "string.number_across": "Each toe numbered by a line across them, south to north: its strip number.",
    "string.drape": "The toe draped on the L floor, so the face starts on the seam it mines to.",
    "face.save_design": "The highwall profile: 65 degrees to the base of weathering, 45 to the topography, on to RL 400 up and RL -300 down so each face passes right through the pit. A 30 m berm at the base of weathering. 50 m roads at 10 %: A straight up both walls of strips 1 to 5, B on strip 6 turning back on the berm, a switchback.",
    "face.project": "One face a toe, on '2 faces'.",
    "solid.between_surfaces": "The pit: topography to the L floor inside the pit limit, on '3 pit'.",
    "solid.slice_by_faces": "The pit sliced into strips by the faces, each strip what lies in front of its face, on '4 strips'. Checked first: every face must pass right through the pit.",
    "object.delete": "What's behind the last face isn't a strip: deleted.",
    "pause": "Look at the strips: tick '4 strips' in Layers. Delete any you don't want, then Continue.",
    "solid.cut_by_seams": "Each strip cut by the seam model's horizons in one run: overburden, U, U-M, M, M-L, L and below, each piece carrying its seam, material and horizon, on '5 seam pieces'. Checked first: the grids must cover every strip.",
    "solid.cut_by_benches": "Every seam piece cut at bench levels, RL -300 to 500 every 10 m, each piece taking its bench (its floor RL), on '6 benches'. The bench rules in this step's settings decide what's benched and how: by horizon, material, strip or any attribute.",
    "string.offset Block line": "The first block line offset east every 100 m to the pit's east end: the block length is this distance.",
    "string.polygons_from_lines": "The block lines and the two closing lines made into block polygons B1 to B15, west to east, on '8 block polygons'.",
    "solid.cut_by_polygons": "Every bench cut vertically by the block polygons, each block named strip_block_horizon_bench, on '9 blocks'. Checked first: the polygons must cover every piece.",
    "solid.measure": "Each block's volume, plan area, thickness, length, width and centroid written onto it, for the reserves dataflow to read.",
    "solid.interrogate": "Each coal block's qualities (ash, sulphur, RD) averaged from the seam grids over it, written onto it.",
}

# The bench rules (decision 0071): everything benched every 10 m, each bench named by its floor RL.
BENCH_RULES = [{"from": -300.0, "to": 500.0, "every": 10.0}]

# On show when it's saved: what you draw and what the workflow ends with.
SHOWN = {"0 pit limit", "0 ramp strings", "1 toes", "7 block lines", "9 blocks", "9 blocks 50m"}

# The roads: 50 m wide at 10 %, Tim's standard (coal ramp norms), each set by a string drawn across the strips.
ROAD = {"width": 50.0, "grade": 10.0}
# The berm at the base of weathering the road turns back on, and the least bench height that stands one.
BERM, MIN_BENCH = 30.0, 3.0
# The roads, each set by a string drawn across the strips it serves, starting where it crosses each toe 100 m inside the
# pit's west end: behind its start the toe moves back by the road, its entrance, and the face going down follows it.
# A climbs straight up both walls of strips 1 to 5; B, on strip 6, the final highwall, climbs east to the berm at the
# base of weathering, turns back on a switchback box there, and climbs west to the topography. A switchback's box is the
# road, the berm and the road again wide (130 m), more than a strip, so only the last strip, with nothing mined behind it,
# takes one. Name, x, south and north ends of its string, how it's held, and whether it turns.
RAMPS = (("A", 150.0, -150.0, 280.0, "start", False), ("B", 150.0, 280.0, 600.0, "start", True))


def drawn_by_hand(s):
    """What the workflow starts from, drawn as you would: the base toe, the pit limit and the block lines' frame."""
    toe = made(s.run("string.create", name="Base toe", layer="1 toes", points=[at(x, y, 0.0) for x, y in BASE]))[0]
    limit = made(s.run("string.create", name="Pit limit", layer="0 pit limit", closed=True,
                       points=[at(LIMIT_WEST, LIMIT_SOUTH), at(LIMIT_EAST, LIMIT_SOUTH), at(LIMIT_EAST, LIMIT_NORTH), at(LIMIT_WEST, LIMIT_NORTH)]))[0]
    first = made(s.run("string.create", name="Block line 0", layer="7 block lines",
                       points=[at(LIMIT_WEST, LIMIT_SOUTH - 200.0, -300.0), at(LIMIT_WEST, LIMIT_NORTH + 200.0, -300.0)]))[0]
    for name, y in (("South closing line", LIMIT_SOUTH - 100.0), ("North closing line", LIMIT_NORTH + 100.0)):
        s.run("string.create", name=name, layer="7 block lines", points=[at(LIMIT_WEST - 100.0, y, -300.0), at(LIMIT_EAST + 100.0, y, -300.0)])
    # A string across the strips for each road, the road starting where it crosses each toe.
    ramps = {name: made(s.run("string.create", name=f"Ramp {name}", layer="0 ramp strings", points=[at(x, south), at(x, north)]))[0] for name, x, south, north, _, _ in RAMPS}
    return toe, limit, first, ramps


def reserves_dataflow(s, model):
    """The reserves dataflow and its assumptions (decisions 0072, 0073), from the starter: volume, thickness and area
    from each block, RD, ash and sulphur from the interrogation, every step; then the waste row of its parameter table
    given an RD of 2.3 and its coal row moistures of 3.5 % air dried, 8 % in situ and 10 % ROM, as a planner would fill
    them in."""
    made_ = s.dataflow_starter(model, "Reserves")
    table = s.object(made_["parameters"])["parameters"]
    waste = next(r for r in table["rows"] if r.get("when", {}).get("material") == "waste")
    waste["values"].update({"rd_default": 2.3, "as_default": 85.0, "ts_default": 0.3})
    coal = next(r for r in table["rows"] if r.get("when", {}).get("material") == "coal")
    coal["values"].update({"mad": 3.5, "mis": 8.0, "mrom": 10.0, "min_parting": 0.5, "ws_strip_ratio": 1.0, "min_coal_thickness": 0.3, "insitu_ash_cutoff": 35.0,
                          "roof_loss": 0.1, "floor_loss": 0.1, "edge_loss": 0.05, "other_loss": 1.0,
                          "roof_dilution": 0.05, "floor_dilution": 0.05, "edge_dilution": 0.02, "other_dilution": 0.5, "rom_ash_cutoff": 30.0})
    s.run("parameters.save", table=made_["parameters"], name="Reserves assumptions", content=table)
    return made_["dataflow"]


def the_steps(s, g, model, toe, limit, first, ramps, flow=None):
    """Toe to interrogated blocks, each run a step to capture, and with a dataflow the reserves run over the blocks;
    returns the runs in order."""
    runs = []

    def run(command, **params):
        record = s.run(command, params)
        runs.append(record["run"])
        return record

    offsets = made(run("string.offset", string=toe, distance=STRIP_WIDTH, side="left", times=STRIPS - 1, name="Toe", layer="1 toes"))
    toes = [toe, *offsets]
    run("string.number_across", strings=toes, start=1, **{"from": at(700.0, -100.0), "to": at(700.0, 600.0)})
    for t in toes:
        run("string.drape", string=t, surface=g["L sf"], crossings=False)
    toes_layer = next(layer["id"] for layer in s.layers() if layer["name"] == "1 toes")
    roads = [r[0] for r in RAMPS]
    turning = [r[0] for r in RAMPS if r[5]]
    # The road climbs the first wall to the base of weathering, turns back on a switchback box on the berm there, and
    # climbs the weathered wall the other way to the topography.
    steps = [
        {"step": "project", "to": {"kind": "surface", "id": g["BOW sf"]}, "batter": 65.0, "ramps": roads},
        {"step": "berm", "width": BERM, "min_bench": MIN_BENCH},
        {"step": "project", "to": {"kind": "surface", "id": g["TOPO sf"]}, "batter": 45.0, "ramps": roads, "turns": turning},
        {"step": "project", "to": {"kind": "rl", "rl": 400.0}, "batter": 45.0, "ramps": []},
    ]
    register = {"kind": "surface", "id": g["L sf"]}
    road_list = [{"name": name, "string": ramps[name], "fixed": fixed, "heading": "along", **ROAD} for name, _, _, _, fixed, _ in RAMPS]
    up = {"name": "Highwall", "direction": "up", "register": register, "condition": 0.1, "steps": steps, "ramps": road_list}
    down = {"name": "Highwall down", "direction": "down", "register": register, "condition": 0.1, "ramps": [],
            "steps": [{"step": "project", "to": {"kind": "rl", "rl": -300.0}, "batter": 65.0, "ramps": []}]}
    lines = [{"layer": toes_layer, "profile": name, "side": "left", "run_on": [100.0, 100.0]} for name in ("Highwall", "Highwall down")]
    design = made(run("face.save_design", name="Highwall", content={"layer": "2 faces", "lines": lines, "profiles": [up, down]}))[0]
    run("face.project", design=design)
    faces = [o["id"] for o in s.objects(layer="2 faces", kind="surface")]
    pit = made(run("solid.between_surfaces", top=g["TOPO sf"], bottom=g["L sf"], string=limit, layer="3 pit", name="Pit"))[0]
    strips = made(run("solid.slice_by_faces", solid=pit, faces=faces, layer="4 strips"))
    run("object.delete", object=strips[-1])
    pieces = made(run("solid.cut_by_seams", solids=strips[:-1], model=model, layer="5 seam pieces"))
    benches = made(run("solid.cut_by_benches", solids=pieces, layer="6 benches", rules=BENCH_RULES))
    count = round((LIMIT_EAST - LIMIT_WEST) / BLOCK_LENGTH)
    run("string.offset", string=first, distance=BLOCK_LENGTH, side="right", times=count, name="Block line", layer="7 block lines")
    block_lines = [o["id"] for o in s.objects(layer="7 block lines", kind="string")]
    polygons = made(run("string.polygons_from_lines", strings=block_lines, layer="8 block polygons", name="B#"))
    blocks = made(run("solid.cut_by_polygons", solids=benches, polygons=polygons, layer="9 blocks"))
    # Every block's geometry onto it (decision 0074): what the dataflow reads, to check and correct in its parameters.
    run("solid.measure", solids=blocks)
    coal = [b for b in blocks if s.object(b)["attributes"].get("material") == "coal"]
    run("solid.interrogate", solids=coal, model=model)
    if flow is not None:
        run("reserves.run", dataflow=flow, blocks=blocks, model=model, layer="10 reserves")
    return runs


def noted(steps):
    """Each step's note, and a pause after the next strip is deleted."""
    out = []
    for step in steps:
        action = step["action"]
        name = action["settings"].get("name", "")
        step["note"] = NOTES.get(f"{action['command']} {name}") or NOTES.get(action["command"], "")
        out.append(step)
        if action["command"] == "object.delete":
            out.append({"id": max(s["id"] for s in steps) + 1, "note": NOTES["pause"], "action": {"kind": "pause"}})
    return out


# The demo's reserves totals, to 0.1 m3 and t, checked on every run of this script. Recorded 19 November 2026 at the
# app review branch: since 0074 recorded its table, measuring blocks along their strips (25b41af, 0074) moved 41.1 m3
# of Base's ROM waste into ROM coal through edge loss and dilution, and 0077's formulas moved 50m's (0077's tables).
RECORDED = {
    "Base": {"ROM coal m3": 6_247_592.2, "ROM coal t": 9_234_488.8, "ROM waste m3": 69_785_935.0, "out of model m3": 30_369.7, "clean coal m3": 6_051_001.9},
    "50m": {"ROM coal m3": 6_243_043.6, "ROM coal t": 9_227_428.1, "ROM waste m3": 69_790_493.5, "out of model m3": 30_379.6, "clean coal m3": 6_046_929.8},
}


def main():
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "reserves" / "workflow demo"
    folder.mkdir(parents=True, exist_ok=True)
    definition = write_grids(folder)
    s = zd.Session()
    g, model = import_grids(s, folder, definition)
    toe, limit, first, ramps = drawn_by_hand(s)
    flow = reserves_dataflow(s, model)
    started = time.perf_counter()
    runs = the_steps(s, g, model, toe, limit, first, ramps, flow)
    by_hand = time.perf_counter() - started

    record = s.capture_workflow("Toe to blocks", runs)
    workflow = record["outputs"][0]["id"]
    picked = [n for n in record["notes"] if n.get("code") == "workflow.picked"]
    content = s.object(workflow)["workflow"]
    content["steps"] = noted(content["steps"])
    s.run("workflow.save", workflow=workflow, name="Toe to blocks", content=content)
    print(f"Captured {len(runs)} runs as 'Toe to blocks', {len(content['steps'])} steps with the pause; {len(picked)} inputs kept as picked")
    for k, step in enumerate(content["steps"], 1):
        action = step["action"]
        what = action["command"] if action["kind"] == "command" else "PAUSE"
        rules = ", ".join(f"{field} from {next(iter(r['from']))}" for field, r in action.get("inputs", {}).items())
        print(f"   {k:2}. {what}" + (f" ({rules})" if rules else ""))

    # A case (decision 0066): 50 m blocks, the block line offset 50 m 30 times instead of 100 m 15 times.
    content = s.object(workflow)["workflow"]
    blocks_step = next(st["id"] for st in content["steps"] if st["action"]["kind"] == "command" and st["action"]["command"] == "string.offset" and st["action"]["settings"].get("name") == "Block line")
    count = round((LIMIT_EAST - LIMIT_WEST) / BLOCK_LENGTH)
    content["cases"] = [{"name": "50m", "settings": {str(blocks_step): {"distance": BLOCK_LENGTH / 2, "times": 2 * count}}}]
    s.run("workflow.save", workflow=workflow, name="Toe to blocks", content=content)

    # Each case run as a workflow, so each step shows what its last run made: to the pause, then on from it.
    for case in ("Base", "50m"):
        started = time.perf_counter()
        first_part = s.run_workflow(workflow, case=case)
        pause = first_part.get("at")
        assert first_part["status"] == "paused", [(r["position"], r["outcome"], r.get("refused"), [n["text"] for n in r.get("checked", []) if n["severity"] != "info"][:3]) for r in first_part["steps"] if r["outcome"] != "ran"]
        rest = s.run_workflow(workflow, from_step=pause + 1, case=case)
        assert rest["status"] == "finished", [(r["position"], r.get("refused")) for r in rest["steps"] if r["outcome"] == "refused"]
        print(f"{case}: steps 1 to {pause - 1}, paused at {pause}, then {pause + 1} to the end, in {time.perf_counter() - started:.1f} s"
              + (f" (the runs by hand took {by_hand:.1f} s)" if case == "Base" else ""))

    # Each case's blocks add up to its benches, and the two cases to the same total, to one part in a hundred thousand
    # million of the total (0.00076 m3 in 76 million): the solid booleans' rounding, which the cut by polygons itself says
    # is within 1.1e-10 of each piece's volume, over some 1,800 blocks (0.00016 m3 found). The benches are the seam pieces
    # less the flaps at the levels, which the bench cut says (decision 0071): within a millionth.
    tolerance = lambda total: 1e-11 * total
    totals = {}
    for case, suffix in (("Base", ""), ("50m", " 50m")):
        blocks = s.objects(layer=f"9 blocks{suffix}", kind="solid")
        benches = s.objects(layer=f"6 benches{suffix}", kind="solid")
        pieces = s.objects(layer=f"5 seam pieces{suffix}", kind="solid")
        coal = [b for b in blocks if b["attributes"].get("material") == "coal"]
        tagged = all(b["attributes"].get("case") == case and "bench" in b["attributes"] for b in blocks)
        total = sum(s.object(b["id"])["volume"] for b in blocks)
        within = sum(s.object(p["id"])["volume"] for p in benches)
        seams = sum(s.object(p["id"])["volume"] for p in pieces)
        totals[case] = total
        print(f"   {case}: {len(blocks)} blocks on '9 blocks{suffix}' ({len(coal)} coal), {total:,.6f} m3; {len(benches)} benches {within:,.6f} m3, "
              f"differ by {abs(total - within):.3g} m3; seam pieces {seams:,.3f} m3, {seams - within:.3f} m3 in flaps at the levels; "
              f"every block tagged case={case} and benched: {tagged}")
        assert tagged and abs(total - within) <= tolerance(total), case
        assert 0.0 <= seams - within <= 1e-6 * seams, case
    assert abs(totals["Base"] - totals["50m"]) <= tolerance(totals["Base"]), totals
    print(f"   the two cases' totals differ by {abs(totals['Base'] - totals['50m']):.3g} m3")

    # The reserves run (decisions 0072 to 0074): each case's reserves table, a leaf a pit, strip, block, seam and bench,
    # adds up to its blocks' volumes and tonnes to 1e-9, in its Imported folders and its Insitu ones: in situ, coal's by
    # Preston-Sanders at Mad 3.5 % and Mis 8 %, waste's the parameter table's 2.3 as given; air dried, Spry's way (decision
    # 0077, point 5), coal's in situ tonnes x (100 - Mis) / (100 - Mad) and waste's as in situ, having no moistures.
    moved = []
    for case, suffix in (("Base", ""), ("50m", " 50m")):
        tables = s.objects(layer=f"10 reserves{suffix}", kind="table")
        assert len(tables) == 1, tables
        table = s.object(tables[0]["id"])
        cols = table["columns"]
        # A field summed over every material under a top folder: Insitu\Coal\volume and Insitu\Waste\volume.
        total = lambda top, field: sum(v for name, values in cols.items() if name.startswith(top + "\\") and name.endswith("\\" + field) and name.count("\\") == 2 for v in values if v is not None)
        ids = cols.get("Working section\\id", [])
        sections = len({(cols["strip"][i], cols["block"][i], w) for i, ws in enumerate(ids) if ws for w in ws.split("; ")})
        blocks = [s.object(b["id"]) for b in s.objects(layer=f"9 blocks{suffix}", kind="solid")]
        volume = sum(b["volume"] for b in blocks)
        ps = lambda rd: rd * 0.965 / (1 + rd * (0.08 - 0.035) - 0.08)
        coal_ = lambda b: b["attributes"].get("material") == "coal"
        tonnes_ad = sum(b["volume"] * (ps(b["attributes"]["rd"]) * 92.0 / 96.5 if coal_(b) else 2.3) for b in blocks)
        tonnes = sum(b["volume"] * (ps(b["attributes"]["rd"]) if coal_(b) else 2.3) for b in blocks)
        imported, written, written_t, written_ad = total("Imported", "volume"), total("Insitu", "volume"), total("Insitu", "tonnes"), total("Insitu", "tonnes_ad")
        benched = sum(1 for b in cols["bench"] if b)
        print(f"   {case}: '{tables[0]['name']}', {table['rows']} leaves ({benched} benched) from {len(blocks)} blocks, {sections} working sections; "
              f"{written:,.3f} m3, {written_t:,.3f} t in situ and {written_ad:,.3f} t air dried, against the blocks by {abs(written - volume):.3g} m3, {abs(written_t - tonnes):.3g} t and {abs(written_ad - tonnes_ad):.3g} t")
        under = lambda *parts: sum(v for v in cols.get(chr(92).join(parts), []) if v is not None)
        losses = {kind: under("Loss", kind, "volume") for kind in ("Roof", "Floor", "Edge", "Other", "Thin", "High ROM ash")}
        dilution = {kind: under("Dilution", kind, "volume") for kind in ("Roof", "Floor", "Edge", "Other")}
        print("      losses, m3: " + ", ".join(f"{k.lower()} {v:,.1f}" for k, v in losses.items()))
        print("      dilution, m3: " + ", ".join(f"{k.lower()} {v:,.1f}" for k, v in dilution.items()))
        # ROM (0074, 4d): ROM coal and waste are the blocks less small volumes, plus underburden taken (out of model);
        # Scheduled is ROM as it stands; clean coal is the coal alone.
        rom_coal, rom_waste = under("ROM", "Coal", "volume"), under("ROM", "Waste", "volume")
        small, out = total("Small volume", "volume"), under("Summary", "Out of model", "volume")
        print(f"      ROM coal {rom_coal:,.1f} m3, {under('ROM', 'Coal', 'tonnes'):,.1f} t at ROM moisture; ROM waste {rom_waste:,.1f} m3; "
              f"small volumes {small:,.1f} m3; out of model {out:,.1f} m3; clean coal {under('ROM', 'Clean coal', 'volume'):,.1f} m3")
        assert abs(rom_coal + rom_waste - (volume - small + out)) <= 1e-9 * volume, (rom_coal, rom_waste, volume, small, out)
        assert abs(under("Scheduled", "Coal", "volume") - rom_coal) <= 1e-9 * volume and abs(under("Scheduled", "Waste", "volume") - rom_waste) <= 1e-9 * volume
        assert abs(imported - volume) <= 1e-9 * volume, (imported, volume)
        assert abs(written_ad - tonnes_ad) <= 1e-9 * tonnes_ad, (written_ad, tonnes_ad)
        assert abs(written - volume) <= 1e-9 * volume and abs(written_t - tonnes) <= 1e-9 * tonnes, case
        now = {"ROM coal m3": rom_coal, "ROM coal t": under("ROM", "Coal", "tonnes"), "ROM waste m3": rom_waste, "out of model m3": out, "clean coal m3": under("ROM", "Clean coal", "volume")}
        moved += [f"{case} {name}: {now[name]:,.1f}, recorded {was:,.1f}" for name, was in RECORDED[case].items() if abs(now[name] - was) > 0.1]
        # The density the Reserves table's Main fields shows beside each folder's tonnes (app review brief, item 2): ROM
        # and Scheduled on rd_rom, any other folder with rd_is on it, else rd. Volume x it is the tonnes, on every leaf.
        sep = chr(92)
        for at in [name[: -len(sep + "tonnes")] for name in cols if name.endswith(sep + "tonnes")]:
            has = lambda f: at + sep + f in cols
            density = "rd_rom" if at.split(sep)[0] in ("ROM", "Scheduled") and has("rd_rom") else "rd_is" if has("rd_is") else "rd"
            for v, d, t in zip(cols[at + sep + "volume"], cols[at + sep + density], cols[at + sep + "tonnes"]):
                if v is not None and t is not None:
                    assert d is not None and abs(v * d - t) <= 1e-9 * max(abs(t), 1.0), (case, at, density, v, d, t)
        assert not any("rd_adt" in name for name in cols), "the field is tonnes_ad_per_m3 now"
    # The demo's totals as recorded (app review brief, 17 Nov, item 6): the one place they're kept. A change that moves
    # them fails here; say why in its decision record, then record the new figures.
    assert not moved, "the demo's totals moved:\n  " + "\n  ".join(moved)
    blocks = [b["id"] for b in s.objects(layer="9 blocks", kind="solid")]
    started = time.perf_counter()
    record = s.run("reserves.run", dataflow=flow, blocks=blocks, model=model, layer="timing")
    print(f"   reserves.run alone on Base: {len(blocks)} blocks in {(time.perf_counter() - started) * 1000:.0f} ms; {record['messages'][0]}")
    s.undo()

    # A table that takes its solids in (Build Plan "Table model", point 4): Base's blocks copied onto its own layer and run
    # there give the recorded totals, and the design cut again (a block deleted) changes nothing in it.
    started = time.perf_counter()
    s.run("table.take_in", name="Taken in", layers=["9 blocks"], dataflow=flow, model=model, layer="11 taken in")
    took = (time.perf_counter() - started) * 1000
    taken = s.objects(layer="11 taken in", kind="table")[0]["id"]
    own = s.objects(layer="Taken in solids", kind="solid")
    started = time.perf_counter()
    s.run_table(taken)
    print(f"   table.take_in: {len(own)} solids copied onto 'Taken in solids' in {took:.0f} ms, run there in {(time.perf_counter() - started) * 1000:.0f} ms")

    def rom_of(table):
        cols = s.object(table)["columns"]
        under = lambda *parts: sum(v for v in cols.get(chr(92).join(parts), []) if v is not None)
        return {"ROM coal m3": under("ROM", "Coal", "volume"), "ROM coal t": under("ROM", "Coal", "tonnes"), "ROM waste m3": under("ROM", "Waste", "volume"),
                "out of model m3": under("Summary", "Out of model", "volume"), "clean coal m3": under("ROM", "Clean coal", "volume")}

    first = rom_of(taken)
    moved = [f"{name}: {first[name]:,.1f}, recorded {was:,.1f}" for name, was in RECORDED["Base"].items() if abs(first[name] - was) > 0.1]
    assert len(own) == len(blocks) and not moved, "the table taken in differs from Base:\n  " + "\n  ".join(moved)
    s.run("object.delete", object=blocks[0])
    s.run_table(taken)
    again = rom_of(taken)
    assert again == first, ("cutting the design again moved the table taken in", first, again)
    print("   the design cut again (a block deleted): the table taken in unchanged")
    # Back to the demo as it was (the delete, both runs and the take-in undone), so the app's checks open it as before.
    for _ in range(4):
        s.undo()
    assert not s.objects(layer="11 taken in") and len(s.objects(layer="9 blocks", kind="solid")) == len(blocks)

    for layer in s.layers():
        s.set_layer_visible(layer["name"], layer["name"] in SHOWN)
    path = folder / "Workflow demo.zdp"
    s.save(path)
    print(f"Saved {path}, with {', '.join(sorted(SHOWN))} on show")


if __name__ == "__main__":
    main()
