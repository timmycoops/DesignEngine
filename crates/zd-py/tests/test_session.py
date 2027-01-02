"""The Phase 1 gate's Python item, end to end: open a project, list its objects, run a command and
read the run log (decision 0012). Plain asserts, so it runs with nothing but the built `zd` module:

    python crates/zd-py/tests/test_session.py
"""

import math
import os
import pathlib
import struct
import tempfile
import zipfile

import zd

E, N = 650_000.1, 7_450_000.2


def bits(points):
    return [struct.pack("<d", c) for p in points for c in p]


def a_project_is_made_saved_and_opened(tmp):
    s = zd.Session()
    assert repr(s) == "<zd.Session: 0 objects on 0 layers>"
    toe = s.run("string.create", name="toe", layer="design", points=[[E, N, 50.0], [E + 100.3, N, 50.0], [E + 100.3, N + 100.7, 50.0]])
    toe_id = toe["outputs"][0]["id"]
    # 'from' is reserved in Python: pass it in a dict.
    s.run("string.set_grade", {"string": toe_id, "from": 0}, grade=10.0)
    s.run("string.offset", string=toe_id, distance=10.0, side="right", layer="crests")
    box = [[E + i % 2 * 10.0, N + i // 2 % 2 * 20.0, 30.0 + i // 4 * 5.0] for i in range(8)]
    faces = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]]
    s.run("solid.from_mesh", name="block", layer="solids", vertices=box, triangles=faces)
    report = s.save(pathlib.Path(tmp) / "pit.zdp")
    assert report["bytes"] > 0 and not report["unchanged"], report
    assert s.save(pathlib.Path(tmp) / "pit.zdp")["unchanged"], "nothing changed, nothing written"
    return s


def the_gate_open_list_run_read(tmp, original):
    # Open the saved project.
    s = zd.open(os.path.join(tmp, "pit.zdp"))
    assert repr(s) == "<zd.Session: 3 objects on 3 layers>"
    assert s.open_notes == [] and s.links() == [], "no seam models, so nothing to find"

    # List its objects.
    names = sorted(o["name"] for o in s.objects())
    assert names == ["block", "toe", "toe offset 10 m right"], names
    assert [o["name"] for o in s.objects(kind="solid")] == ["block"]
    assert [o["name"] for o in s.objects(layer="crests")] == ["toe offset 10 m right"]
    assert sorted(layer["name"] for layer in s.layers()) == ["crests", "design", "solids"]

    # Measurements, and every coordinate exactly as saved.
    toe = next(o for o in s.objects() if o["name"] == "toe")
    detail = s.object(toe["id"])
    assert detail["kind"] == "string" and detail["revision"] == 2
    assert bits(detail["points"]) == bits(original.object(toe["id"])["points"])
    assert detail["points"][0] == [E, N, 50.0]
    assert math.isclose(detail["points"][2][2], 50.0 + 0.1 * (100.3 + 100.7), abs_tol=1e-9), detail["points"]
    block = s.object(s.objects(kind="solid")[0]["id"])
    assert abs(block["volume"] - 1000.0) < 1e-6, block["volume"]
    assert block["validity"]["closed"] and block["crossings"]["pairs"] == 0
    assert block["bounds"] == [[E, N, 30.0], [E + 10.0, N + 20.0, 35.0]], block["bounds"]
    mesh = s.mesh(block["id"])
    assert len(mesh["vertices"]) == 8 and len(mesh["triangles"]) == 12

    # What it's coloured by (0140): its volume, cut where it is, so it's in the band above. Not a run, so nothing to undo.
    runs = len(s.log())
    assert s.solid_colours()["legends"][0]["kind"] == "own", "nothing set: its layer's colour"
    c = s.solid_colours(rules=[{"by": {"from": "solid", "name": "volume"}}], legend={"field": "volume", "cuts": [1000]})
    rows = [(r["label"], r["solids"], round(r["bcm"], 3)) for r in c["legends"][0]["rows"]]
    assert rows == [("Under 1000", 0, 0), ("1000 and over", 1, 1000), ("No value", 0, 0)], rows
    assert c["ids"] == [block["id"]] and c["row"] == [1] and len(s.log()) == runs
    try:
        s.solid_colours(legend={"field": "volume", "cut": [1000]})
        raise AssertionError("a legend with a name it hasn't, and not refused")
    except ValueError as e:
        assert "cut" in str(e), e

    # Names have their legend's colours, whether any solid is coloured by the field or not, and keep them (0140).
    ex1, ld1 = s.name_colours("Digger", ["EX1", "LD1"])
    assert ex1 != ld1 and s.name_colours("digger", ["LD1", "new", "ex1"])[::2] == [ld1, ex1]
    assert s.name_colours("volume", ["999", "1000"]) == [r["colour"] for r in c["legends"][0]["rows"][:2]]

    # Run a command.
    record = s.run("string.set_elevation", string=toe["id"], rl=42.5)
    assert record["status"] == "ok" and record["outputs"][0]["change"] == "revised"
    assert [n["text"] for n in record["notes"]] == record["messages"], "each line a note, its text as before"
    assert "refused" not in record
    assert all(p[2] == 42.5 for p in s.object(toe["id"])["points"])

    # Read the run log: it carries on from the saved project's.
    log = s.log()
    assert [e["event"] for e in log][-3:] == ["saved", "opened", "run"], [e["event"] for e in log]
    assert log[-1]["command"] == "string.set_elevation"
    assert sum(1 for e in log if e["event"] == "run") == 5

    # A refused run raises, and is logged as failed.
    try:
        s.run("string.offset", string=toe["id"], distance=10.0, side="up")
        raise AssertionError("expected zd.CommandError")
    except zd.CommandError as e:
        assert "side" in str(e) or "variant" in str(e), str(e)
    assert s.log()[-1]["status"] != "ok"
    assert issubclass(zd.CommandError, zd.Error)

    # Undo and redo.
    assert s.can_undo
    assert s.undo() == record["run"]
    assert all(p[2] != 42.5 for p in s.object(toe["id"])["points"])
    assert s.redo() == record["run"]

    # The command list.
    assert "solid.import" in [c["name"] for c in s.commands()]

    # Bad input is a Python error, not a crash.
    for bad in (lambda: s.object("not-an-id"), lambda: zd.open(os.path.join(tmp, "missing.zdp")), lambda: s.run("string.create", name="x", layer="d", points=[[float("nan"), 0, 0], [1, 1, 1]])):
        try:
            bad()
            raise AssertionError("expected an error")
        except (ValueError, zd.Error):
            pass


def a_workflow_is_captured_and_run_again():
    """Decision 0065: a 100 m by 60 m pit from RL 0 to 100 cut at RL 40, captured from its runs and run again: the same
    solids at their next revisions, 240,000 and 360,000 m3 (to 1e-6 m3), undone in one."""
    s = zd.Session()
    e, n = 650_000.0, 7_450_000.0
    corners = [[e - 100, n - 100], [e + 300, n - 100], [e + 300, n + 300], [e - 100, n + 300]]
    top, bottom = (s.run("surface.from_mesh", name=name, layer="surfaces", vertices=[[x, y, z] for x, y in corners], triangles=[[0, 1, 2], [0, 2, 3]])["outputs"][0]["id"]
                   for name, z in (("Top", 100.0), ("Bottom", 0.0)))
    outline = s.run("string.create", name="Outline", layer="outline", closed=True,
                    points=[[e, n, 0.0], [e + 100, n, 0.0], [e + 100, n + 60, 0.0], [e, n + 60, 0.0]])["outputs"][0]["id"]
    solid = s.run("solid.between_surfaces", top=top, bottom=bottom, string=outline, layer="pit")
    cut = s.run("solid.cut_by_surface", solids=[solid["outputs"][0]["id"]], rl=40.0, layer="cut")
    workflow = s.capture_workflow("Box pit", [solid["run"], cut["run"]])["outputs"][0]["id"]
    steps = s.object(workflow)["workflow"]["steps"]
    assert steps[1]["action"]["inputs"]["solids"]["from"] == {"step": 1}, steps[1]
    pieces = [o["id"] for o in cut["outputs"]]
    record = s.run_workflow(workflow)
    assert record["status"] == "finished" and [step["outcome"] for step in record["steps"]] == ["ran", "ran"], record
    volumes = sorted(s.object(p)["volume"] for p in pieces)
    assert [s.object(p)["revision"] for p in pieces] == [2, 2]
    assert abs(volumes[0] - 240_000.0) < 1e-6 and abs(volumes[1] - 360_000.0) < 1e-6, volumes
    assert s.log()[-1]["event"] == "workflow"
    assert s.undo() == record["run"] and [s.object(p)["revision"] for p in pieces] == [1, 1]
    paused = s.run_workflow(workflow, from_step=2)
    assert paused["from"] == 2 and paused["status"] == "finished"
    # A case (decision 0066): cut at RL 60 on its own layers, tagged with its case.
    content = s.object(workflow)["workflow"]
    content["cases"] = [{"name": "60", "settings": {"2": {"rl": 60.0}}}]
    s.run("workflow.save", workflow=workflow, name="Box pit", content=content)
    records = s.run_all_cases(workflow)
    assert [(r["case"], r["status"]) for r in records] == [("Base", "finished"), ("60", "finished")], records
    case = sorted(s.object(o["id"])["volume"] for o in s.objects(layer="cut 60", kind="solid"))
    assert abs(case[0] - 240_000.0) < 1e-6 and abs(case[1] - 360_000.0) < 1e-6, case
    assert all(o["attributes"]["case"] == "60" for o in s.objects(layer="cut 60"))
    assert s.run_workflow(workflow, case="60")["case"] == "60"
    # A layer shown or hidden: display state, not a run.
    runs = len(s.log())
    assert s.set_layer_visible("surfaces", False) and not next(l for l in s.layers() if l["name"] == "surfaces")["visible"]
    assert not s.set_layer_visible("no such layer", False) and len(s.log()) == runs


def several_strings_are_one_run():
    """Decision 0078: three toes set to RL 120 as `strings` are one run and one undo; one that can't be done refuses
    the run with every string as it was."""
    s = zd.Session()
    e, n = 650_000.0, 7_450_000.0
    toes = [s.run("string.create", name=f"Toe {k + 1}", layer="toes", points=[[e, n - 50 * k, 100.0 + k], [e + 200, n - 50 * k, 100.0 + k], [e + 400, n - 50 * k + 30, 100.0 + k]])["outputs"][0]["id"] for k in range(3)]
    record = s.run("string.set_elevation", strings=toes, rl=120.0)
    assert len(record["outputs"]) == 3 and record["messages"][0] == "set to RL 120.000: 3 of 3 strings"
    assert all(p[2] == 120.0 for toe in toes for p in s.object(toe)["points"])
    short = s.run("string.create", name="Short", layer="toes", points=[[e, n + 500, 0.0], [e + 100, n + 500, 0.0]])["outputs"][0]["id"]
    try:
        s.run("string.set_closed", strings=toes + [short], closed=True)
        raise AssertionError("expected zd.CommandError")
    except zd.CommandError as refused:
        assert "1 of 4 strings can't be done, so nothing was changed" in str(refused), refused
    assert not any(s.object(toe)["closed"] for toe in toes)
    s.undo()
    s.undo()
    assert [s.object(toe)["points"][0][2] for toe in toes] == [100.0, 101.0, 102.0], "one undo for the three"


def pieces_are_joined_into_one():
    """Decision 0078, workstream 3: three pieces of a toe given as `strings` are joined end to end into the first, a
    3-4-5 gap bridged and said as 5 m, in one run."""
    s = zd.Session()
    e, n = 650_000.0, 7_450_000.0
    pieces = [[[e + 10, n, 50.0], [e + 20, n, 50.0]], [[e + 10, n, 50.0], [e, n, 50.0]], [[e + 23, n + 4, 50.0], [e + 40, n + 4, 50.0]]]
    ids = [s.run("string.create", name=f"Piece {k + 1}", layer="pieces", points=points)["outputs"][0]["id"] for k, points in enumerate(pieces)]
    record = s.run("string.join", strings=ids)
    assert record["messages"][0] == "joined 3 strings into 'Piece 1': 5 vertices; 1 join met, 1 gap bridged, 5.000 m in all", record["messages"]
    assert [p[0] - e for p in s.object(ids[0])["points"]] == [0.0, 10.0, 20.0, 23.0, 40.0]
    assert sum(1 for o in record["outputs"] if o["change"] == "deleted") == 2


def a_case_runs_its_dataflows_in_order():
    """Reserves case plan, decisions 2, 4 and 14: two strips, each a block of OB (10 m) over 3 m of coal at RD 1.5,
    100 m by 50 m: 22,500 t of coal a block. Haulage, a row dataflow on strip 1 only, gives 2 km and 45,000 t.km there
    and nothing on strip 2. `run_case` runs the reserves dataflow, then Haulage: two records, in order."""
    s = zd.Session()
    e, n = 650_000.0, 7_450_000.0
    faces = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]]
    cells = []
    for strip in (1, 2):
        x = (strip - 1) * 100.0
        for name, z0, z1, a in (("OB", 20.0, 30.0, {"horizon": "OB", "material": "waste", "seam": "L"}),
                                ("L", 12.0, 15.0, {"horizon": "L", "material": "coal", "seam": "L", "rd": 1.5})):
            box = [[e + x + i % 2 * 100.0, n + i // 2 % 2 * 50.0, z0 if i < 4 else z1] for i in range(8)]
            solid = s.run("solid.from_mesh", name=f"{strip}_{name}", layer="blocks", vertices=box, triangles=faces)["outputs"][0]["id"]
            for k, v in dict(a, strip=float(strip), block="B1").items():
                cells.append({"object": solid, "attribute": k, "value": v})
    s.run("object.set_attributes", cells=cells)
    blocks = [o["id"] for o in s.objects(layer="blocks")]
    assumptions = s.run("parameters.save", name="assumptions", csv="when material,rd (t/m3)\nwaste,2.3\n")["outputs"][0]["id"]
    fields = [{"name": "volume", "kind": "volume", "rule": {"by": "sum"}, "from": "volume"},
              {"name": "thickness", "kind": "thickness", "rule": {"by": "block", "total": "stacked"}, "from": "thickness"},
              {"name": "rd", "kind": "density", "rule": {"by": "weighted_by", "field": "volume"}, "from": "attribute", "attribute": "rd"}]
    reserves = s.run("dataflow.save", name="Reserves", content={"fields": fields, "steps": [{"step": "initialise"}, {"step": "final"}], "parameters": [assumptions]})["outputs"][0]["id"]
    table = s.run("reserves.run", dataflow=reserves, blocks=blocks, stack=["OB", "L"], layer="reserves")["outputs"][0]["id"]
    # Decision 0115: no step moved anything, so no moves, and all 130,000 m3 (two blocks of 13 m over 5,000 m2) where it lay.
    assert s.moves(table) == [], s.moves(table)
    # Decision 0115, 5b: a built-in rom_loss becomes the starter Move step `loss`, where it was; nothing else changes.
    content = s.object(reserves)["dataflow"]
    content["steps"].insert(1, {"step": "rom_loss"})
    starter = s.starter_steps(content)
    assert [x["step"] for x in starter["steps"]] == ["initialise", "loss", "final"], starter["steps"]
    assert "def allocate(column, p):" in starter["steps"][1]["allocation"]["script"]
    balance = s.balance(table)
    assert balance["columns"] == 2 and balance["moves"] == 0 and abs(balance["ends"]["ground"] - 130_000.0) < 1e-6, balance
    distances = s.run("parameters.save", name="haul distances", csv="when strip,distance (km)\n1,2\n,5\n")["outputs"][0]["id"]
    haul = "def formula(row, p):\n    row.distance = p.distance\n    row.tkm = row[\"Imported\\\\Coal\\\\tonnes\"] * p.distance\n"
    haulage = s.run("dataflow.save", name="Haulage", content={
        "rows": True, "units": {"distance": "km", "tkm": "t.km"}, "parameters": [distances],
        "fields": [{"name": "distance", "kind": "other", "rule": {"by": "same", "total": "largest"}, "from": "worked"}, {"name": "tkm", "kind": "other", "rule": {"by": "sum"}, "from": "worked"}],
        "steps": [{"step": "haul", "formula": {"script": haul}}]})["outputs"][0]["id"]
    setup = s.table_setup(table)
    setup["row_dataflows"] = [{"dataflow": haulage, "range": {"strip": "1"}}]
    s.run("table.setup", table=table, setup=setup)
    # One Run (decision 0115, 5c-2): the reserves dataflow, then Haulage as a row step after final, in one record.
    records = s.run_case(table)
    assert [r["command"] for r in records] == ["reserves.run"], [r["command"] for r in records]
    assert any("Haulage ran on 1 of 2 rows (strip 1)" in m for m in records[0]["messages"]), records[0]["messages"]
    t = s.object(table)
    assert t["units"]["Haulage\\tkm"] == "t.km"
    by_strip = dict(zip(t["columns"]["strip"], t["columns"]["Haulage\\tkm"]))
    assert abs(by_strip["1"] - 45_000.0) < 1e-6 and by_strip["2"] is None, by_strip
    only = s.run_case(table, dataflow=haulage)
    assert [r["command"] for r in only] == ["reserves.run"], "any of its dataflows runs the whole table"
    # One out of date: both up to date; nothing to run. Haulage's distances revised: the table out of date, Haulage with
    # it, and one Run brings both up to date.
    state = s.case_state(table)
    assert [(d["name"], d["up_to_date"], d["why"]) for d in state["dataflows"]] == [("Reserves", True, []), ("Haulage", True, [])], state
    assert s.run_case(table, out_of_date=True) == []
    s.run("parameters.save", table=distances, name="haul distances", csv="when strip,distance (km)\n1,3\n,5\n")
    assert s.case_state(table)["dataflows"][0]["why"] == ["haul distances changed"], s.case_state(table)
    assert not s.case_state(table)["dataflows"][1]["up_to_date"]
    assert [r["command"] for r in s.run_case(table, out_of_date=True)] == ["reserves.run"]
    assert all(d["up_to_date"] for d in s.case_state(table)["dataflows"])
    assert [d["tables"] for d in s.case_state(table)["dataflows"]] == [["assumptions"], ["haul distances"]]
    heads = s.case_headlines()
    assert [(h["table"], h["base"]) for h in heads] == [(table, True)], heads
    # Haulage at its step (workstream 6): strip 1 at 3 km as saved, 67,500 t.km; at 4 km as edited, 90,000, not saved.
    at = s.row_step(table, "Haulage", 1)
    tkm = {c["field"]: c for c in at["columns"]}["tkm"]
    assert at["rows_in_range"] + at["outside"] == s.object(table)["rows"] and tkm["before"] is None, at
    assert abs(tkm["after"] - 67_500.0) < 1e-6 and abs(tkm["last_run"] - 67_500.0) < 1e-6, tkm
    edited = s.row_step(table, haulage, 1, tables={"haul distances": "when strip,distance (km)\n1,4\n,5\n"})
    assert abs({c["field"]: c for c in edited["columns"]}["tkm"]["after"] - 90_000.0) < 1e-6, edited["columns"]
    assert "1,3" in s.object(distances)["csv"], "the edit wasn't saved"
    a_case_is_kept_at_a_step(s, table, assumptions)


def a_case_is_kept_at_a_step(s, table, assumptions):
    """Reserves case plan, decisions 8 and 9: the case of the two strips kept at its small volumes step, then at `final`. Each
    strip's coal, 15,000 m3, is over a minimum volume of 10 m3; edited to 20,000 m3 (not saved), the small volumes step runs
    again from the columns kept before it and sets both aside, 30,000 m3; the table from there has the table's rows, and
    nothing is saved."""
    edit = "when material,rd (t/m3),min_volume (m3)\nwaste,2.3,\ncoal,,{}\n"
    s.run("parameters.save", table=assumptions, name="assumptions", csv=edit.format(10))
    flow = s.table_setup(table)["dataflow"]
    content = s.object(flow)["dataflow"]
    content["steps"] = [{"step": "small_volumes"}] + content["steps"]
    s.run("dataflow.save", dataflow=flow, name="Reserves", content=content)
    s.run_case(table, dataflow=flow)
    # Saved, `small_volumes` is the starter Move step `set_aside_small_volumes` (decision 0115, 5c-1).
    totals = s.step_case(table, "set_aside_small_volumes")
    assert (totals["step"], totals["name"], totals["steps"]) == (1, "set_aside_small_volumes", ["set_aside_small_volumes", "initialise", "final"]), totals
    assert totals["balance"]["balanced"] and abs(totals["balance"]["volume_in"] - 130_000.0) < 1e-6, totals["balance"]
    assert totals["said"] == [], totals["said"]
    totals = s.step_case(table, "set_aside_small_volumes", tables={"assumptions": edit.format(20_000)})
    assert totals["ran_from"] == 1 and [r["name"] for r in totals["ran"]] == ["set_aside_small_volumes"], totals["ran"]
    said = {x["what"]: (x["units"], x["volume"]) for x in totals["said"]}
    moved = said["set aside as small volumes"]
    assert moved[0] == 2 and abs(moved[1] - 30_000.0) < 1e-6, said
    units = s.step_units(table)
    assert units["table"]["rows"] == 4 and units["step"] == "set_aside_small_volumes", units
    totals = s.step_case(table, "final", tables={"assumptions": edit.format(20_000)})
    assert totals["ran_from"] is None and [r["name"] for r in totals["ran"]] == ["initialise", "final"], totals["ran"]
    # The flow (decision 10): the case after every step, the blocks first, every step adding back to the 130,000 m3 in.
    flow = s.step_flow(table)
    assert [f["name"] for f in flow] == ["as input", "set_aside_small_volumes", "initialise", "final"], [f["name"] for f in flow]
    assert all(abs(sum(g["volume"] for g in f["groups"]) - 130_000.0) < 1e-6 for f in flow), flow
    made = s.step_table(table)
    assert made["rows"] == s.object(table)["rows"], made["rows"]
    assert "coal,,10" in s.object(assumptions)["csv"], "the edit wasn't saved"


def a_table_keeps_its_levels_and_fields(tmp):
    """Table model, Nodes and fields plan: a CSV of 2 strips x 3 blocks x 3 horizons taken in as a table, its blocks put
    in a site's own order, its ash weighted by tonnes on an air-dried basis, the nodes next to S3_B2_U, and all of it
    kept through a save and reopen with nothing to convert."""
    s = zd.Session()
    lines = ["strip,block,seam,volume (m3),tonnes (t),ash (%)"]
    ash = 10
    for strip in ("S3", "S4"):
        for block in ("B1", "B2", "B3"):
            for seam in ("OB", "U", "L"):
                lines.append(f"{strip},{block},{seam},1000,1400,{ash}")
                ash += 1
    table = s.run("table.import", name="Blocks", csv="\n".join(lines) + "\n")["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "strip"}, {"name": "block", "positions": ["B3", "B2", "B1"]}, {"name": "seam"}])
    s.run("table.fields", table=table, fields=[{"name": "ash", "rule": {"by": "weighted_by", "field": "tonnes"}, "basis": "air_dried"}])
    nodes = {n["node"]: n for n in s.neighbours(table)}
    mid = nodes["S3_B2_U"]
    assert (mid["above"], mid["below"], mid["next"], mid["before"]) == ("S3_B2_OB", "S3_B2_L", "S3_B1_U", "S3_B3_U"), mid
    assert nodes["S4_B3_OB"]["before"] is None and nodes["S4_B3_OB"]["above"] is None, nodes["S4_B3_OB"]
    path = os.path.join(tmp, "levels and fields.zdp")
    s.save(path)
    again = zd.Session.open(path)
    assert again.open_notes == [], again.open_notes
    assert again.neighbours(table) == s.neighbours(table)


def a_table_owns_its_recipe_and_the_library_keeps_it(tmp):
    """Recipe and library plan: a table's recipe saved to a library file, added to a copy of the table from it, and
    the two compared after one changes a row."""
    s = zd.Session()
    csv = "strip,block,seam,volume (m3),tonnes (t)\nS3,B1,U,1000,1400\nS3,B2,U,1000,1400\n"
    table = s.run("table.import", name="Blocks", csv=csv)["outputs"][0]["id"]
    rates = s.run("parameters.save", name="rates", csv="when seam,rate (t/h)\nU,900\n")["outputs"][0]["id"]
    library = os.path.join(tmp, "site.zdlib")
    # The app's own template alone, with no file yet (decision 0161).
    assert [(i["name"], i["shipped"]) for i in s.library_items(library)] == [("Mine plan", True)]
    # A parameter table of the project's saved as a library item, then added to the table, keys kept.
    assert s.library_save(library, table, "Site rates", object=rates, note="dig rates") == 1
    items = [i for i in s.library_items(library) if not i["shipped"]]
    assert [(i["name"], i["kind"], i["revision"]) for i in items] == [("Site rates", "parameter table", 1)], items
    assert s.table_compare(table, table) == {"recipe": [], "totals": []}


def a_template_holds_formulas_and_goes_on_other_names(tmp):
    """Table calculations plan, TC7 (0158): a table's formula and measure saved as a template, its fields matched to another
    table's, the same numbers; then the library's next revision taken. 720,000 BCM over 288,000 t is 2.5."""
    s = zd.Session()
    first = s.run("table.import", name="Pits", csv="pit,waste (bcm),coal (t)\nNorth,480000,96000\nSouth,240000,192000\n")["outputs"][0]["id"]
    s.run("table.calculate", table=first, column={"name": "sales", "unit": "$", "script": "row.coal * 100", "rule": {"by": "sum"}})
    s.run("table.calculate", table=first, column={"name": "ratio", "script": "row.waste / row.coal", "rule": {"by": "from_inputs"}, "measure": True})
    assert s.template_holds(first) == {"holds": ["the levels pit and 2 fields", "1 formula, 1 measure"], "left": []}, s.template_holds(first)
    library = os.path.join(tmp, "templates.zdlib")
    assert s.library_save(library, first, "Pit sums") == 1
    other = s.run("table.import", name="Others", csv="pit,Overburden (bcm),ROM coal (t)\nNorth,480000,96000\nSouth,240000,192000\n")["outputs"][0]["id"]
    asked = s.library_add_preview(other, library, "Pit sums")
    assert [(f["name"], f["to"]) for f in asked["fields"]] == [("waste", None), ("coal", None)], asked
    s.run("library.add", table=other, library=library, item="Pit sums", map={"waste": "Overburden", "coal": "ROM coal"})
    total = lambda: s.table_grid(other, {"group": ["pit"], "columns": ["sales", "ratio"]})["rows"][0]["cells"]
    assert total() == [28_800_000, 2.5], total()
    s.run("table.calculate", table=first, column={"name": "sales", "unit": "$", "script": "row.coal * 110", "rule": {"by": "sum"}})
    assert s.library_save(library, first, "Pit sums") == 2
    changes = s.library_changes(other, library)
    assert (changes["library"], changes["local"], changes["both"]) == (["the formula sales changed"], [], []), changes
    s.run("library.update", object=other, library=library)
    assert abs(total()[0] - 31_680_000) < 1e-3 and total()[1] == 2.5, total()


def a_template_builds_a_table_from_another_pits_blocks(tmp):
    """Table calculations plan, TC8b (0160): a reserves table of two 10 m cubes saved as a template, and an empty table in another
    project built from it, whose blocks are called Panel, Ply and Type: the same fields, and its own 2,000 and 1,000 m3."""
    faces = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]]
    flow = {
        "levels": [{"attribute": "strip"}, {"attribute": "seam"}],
        "fields": [{"name": "volume", "unit": "m3", "kind": "volume", "rule": {"by": "sum"}, "from": "volume"},
                   {"name": "thickness", "kind": "thickness", "rule": {"by": "block", "total": "stacked"}, "from": "thickness"},
                   {"name": "rd", "kind": "density", "rule": {"by": "weighted_by", "field": "volume"}, "from": "attribute", "attribute": "rd"}],
        "steps": [{"step": "initialise"}, {"step": "final"}],
    }

    def pit(names, size):
        s = zd.Session()
        solids = []
        for k, (seam, material) in enumerate((("Upper", "waste"), ("Lower", "coal"))):
            box = [[size[k] * (i & 1), 10 * (i >> 1 & 1), 10 * (i >> 2 & 1) - 10 * k] for i in range(8)]
            solids.append(s.run("solid.from_mesh", name=f"{seam} block", layer="blocks", vertices=box, triangles=faces)["outputs"][0]["id"])
            words = zip((*names, "horizon"), ("1", seam, material, seam))
            s.run("object.set_attributes", cells=[{"object": solids[k], "attribute": n, "value": v} for n, v in words])
        return s, solids

    s, solids = pit(("strip", "seam", "material"), (10, 10))
    flow["parameters"] = [s.run("parameters.save", name="Densities", csv="when material,rd (t/m3)\nwaste,2.3\ncoal,1.5\n")["outputs"][0]["id"]]
    flow = s.run("dataflow.save", name="Volumes", content=flow)["outputs"][0]["id"]
    first = s.run("table.new", name="North")["outputs"][0]["id"]
    s.run("table.add_input", table=first, input={"kind": "solids", "solids": solids, "how": "copy"})
    s.run("table.add_step", table=first, step={"kind": "reserves", "dataflow": flow, "stack": ["Upper", "Lower"]})
    s.run_table(first)
    library = os.path.join(tmp, "builds.zdlib")
    assert s.library_save(library, first, "Volumes") == 1

    o, solids = pit(("Panel", "Ply", "Type"), (20, 10))
    south = o.run("table.new", name="South")["outputs"][0]["id"]
    by_name = {r["name"]: r["from"] for r in o.template_reads(library, "Volumes", solids)["reads"]}
    assert all(by_name[n] is None for n in ("strip", "seam", "material")), by_name
    levels = {"strip": "Panel", "seam": "Ply", "material": "Type"}
    reads = o.template_reads(library, "Volumes", solids, asked=levels)
    assert all(r["blocks"] == 2 for r in reads["reads"] if r["name"] in levels), reads
    o.run("library.add", table=south, library=library, item="Volumes")
    o.run("table.add_input", table=south, input={"kind": "solids", "solids": solids, "how": "copy", "levels": levels})
    o.run_table(south)
    grid = lambda s, t: s.table_grid(t, {"group": ["strip"]})
    names = lambda g: sorted(c["name"] for c in g["columns"])
    assert names(grid(s, first)) == names(grid(o, south)), (names(grid(s, first)), names(grid(o, south)))
    # Waste over coal: a seam's volume is in its own material's field.
    volumes = [r"Imported\Waste\volume", r"Imported\Coal\volume"]
    at = lambda s, t: {r["label"]: sum(v or 0 for v in r["cells"]) for r in s.table_grid(t, {"group": ["seam"], "columns": volumes})["rows"] if r["label"] != "All"}
    assert at(s, first) == {"Upper": 1000, "Lower": 1000} and at(o, south) == {"Upper": 2000, "Lower": 1000}, (volumes, at(s, first), at(o, south))


def a_table_keeps_its_charts():
    """Build a table plan, workstream 3a: a chart saved on a table and worked out in the engine, its ash weighted by
    tonnes (10 % on 100 t and 20 % on 300 t is 17.5 %, not 15 %), against the Grid's own group."""
    s = zd.Session()
    csv = "strip,seam,tonnes (t),ash (%)\n1,U,100,10\n2,U,120,12\n2,L,80,16\n3,U,300,20\n"
    table = s.run("table.import", name="Strips", csv=csv)["outputs"][0]["id"]
    s.run("table.fields", table=table, fields=[{"name": "tonnes", "rule": {"by": "sum"}}, {"name": "ash", "rule": {"by": "weighted_by", "field": "tonnes"}}])
    s.run("table.save_chart", table=table, name="Ash by seam", kind="bars", fields=["ash"], along="seam", when={"strip": "1, 3"})
    chart = s.table_chart(table, "Ash by seam")
    assert chart["categories"] == ["U"], chart
    assert abs(chart["series"][0]["marks"][0]["value"] - 17.5) < 1e-9, chart
    grid = s.table_grid(table, {"when": {"strip": "1, 3"}, "group": ["seam"], "columns": ["ash"]})
    group = [r for r in grid["rows"] if r["kind"] == "group"][0]
    assert group["label"] == "U", group
    assert [v["name"] for v in s.object(table)["charts"]] == ["Ash by seam"]
    s.run("table.save_chart", table=table, name="Tonnes", kind="bars", fields=["tonnes"], along="seam")
    assert [m["value"] for m in s.table_chart(table, "Tonnes")["series"][0]["marks"]] == [520, 80]


def a_table_pivots_under_analyse():
    """Table screen plan, workstream 1 (0121): ash by seam down and strip across. Strip 2's ash is 13.6 % on its own
    leaves (12 % on 120 t, 16 % on 80 t), seam U's 16.23 % (8,440 / 520), the whole 16.2 %: never the cells averaged."""
    s = zd.Session()
    csv = "strip,seam,tonnes (t),ash (%)\nS1,U,100,10\nS2,U,120,12\nS2,L,80,16\nS3,U,300,20\n"
    table = s.run("table.import", name="Strips", csv=csv)["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "strip"}, {"name": "seam"}])
    s.run("table.fields", table=table, fields=[{"name": "tonnes", "rule": {"by": "sum"}}, {"name": "ash", "rule": {"by": "weighted_by", "field": "tonnes"}}])
    p = s.table_pivot(table, {"down": "seam", "across": "strip", "field": "ash"})
    col = {c: i for i, c in enumerate(p["columns"])}
    row = {r: i for i, r in enumerate(p["rows"])}
    assert set(col) == {"S1", "S2", "S3"} and set(row) == {"U", "L"}, p
    assert p["cells"][row["L"]][col["S1"]] is None and p["cells"][row["L"]][col["S2"]] == 16, p
    assert abs(p["column_totals"][col["S2"]] - 13.6) < 1e-9, p
    assert abs(p["row_totals"][row["U"]] - 8440 / 520) < 1e-9, p
    assert abs(p["total"] - 16.2) < 1e-9 and p["leaves"] == 4, p
    tonnes = s.table_pivot(table, {"down": "seam", "across": "strip", "field": "tonnes", "when": {"strip": "S2, S3"}})
    assert tonnes["total"] == 500 and tonnes["leaves"] == 3, tonnes
    try:
        s.table_pivot(table, {"down": "seam", "across": "seam", "field": "ash"})
        raise AssertionError("the same level both ways should be refused")
    except zd.CommandError as e:
        assert "both" in str(e), e


def a_table_keeps_its_checks():
    """Build a table plan, workstream 4a: checks saved on a table and worked out whenever read. Ash over 15 % is two
    rows; the tonnes add to 600 t, 1.69 % more than 590 t; strip 2's ash by tonnes is 13.6 %, not the rows' 14 %."""
    s = zd.Session()
    csv = "strip,seam,tonnes (t),ash (%)\n1,U,100,10\n2,U,120,12\n2,L,80,16\n3,U,300,20\n"
    table = s.run("table.import", name="Strips", csv=csv)["outputs"][0]["id"]
    s.run("table.fields", table=table, fields=[{"name": "tonnes", "rule": {"by": "sum"}}, {"name": "ash", "rule": {"by": "weighted_by", "field": "tonnes"}}])
    s.run("table.save_check", table=table, name="High ash", kind="no_rows", when={"ash": ">15"})
    s.run("table.save_check", table=table, name="Budget", kind="total", field="tonnes", against={"number": 590}, within={"amount": 1, "percent": True})
    s.run("table.save_check", table=table, name="Strip 2 ash", kind="total", field="ash", when={"strip": "2"}, against={"number": 14}, within={"amount": 0.5, "percent": False})
    checks = {c["check"]["name"]: c for c in s.table_checks(table)}
    assert (checks["High ash"]["outcome"], checks["High ash"]["rows"]) == ("fails", 2), checks["High ash"]
    assert checks["Budget"]["outcome"] == "fails" and "(1.69 %)" in checks["Budget"]["said"], checks["Budget"]
    assert abs(checks["Strip 2 ash"]["ours"] - 13.6) < 1e-9 and checks["Strip 2 ash"]["outcome"] == "passes", checks["Strip 2 ash"]
    rows = s.table_check_rows(table, "High ash")
    assert (rows["count"], rows["columns"], [r["values"][0] for r in rows["rows"]]) == (2, ["ash"], [16, 20]), rows
    assert [c["name"] for c in s.object(table)["checks"]] == ["High ash", "Budget", "Strip 2 ash"]
    s.run("table.remove_check", table=table, check="Budget")
    assert len(s.table_checks(table)) == 2

def a_table_says_whether_a_schedule_can_map_it():
    """Build a table plan, workstream 5: a CSV of 2 strips x 2 blocks of seam U, made ready a line at a time. Before
    its coal tonnes have a basis, a schedule couldn't map it; with one, its four lines pass."""
    s = zd.Session()
    csv = "strip,block,seam,coal_t (t),waste_bcm (m3),ash (%)\nS1,B1,U,100,400,10\nS1,B2,U,120,500,12\nS2,B1,U,300,600,20\nS2,B2,U,80,300,16\n"
    table = s.run("table.import", name="Blocks", csv=csv)["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "strip"}, {"name": "block"}, {"name": "seam"}])
    s.run("table.fields", table=table, fields=[{"name": "coal_t", "rule": {"by": "sum"}}, {"name": "waste_bcm", "rule": {"by": "sum"}}, {"name": "ash", "rule": {"by": "weighted_by", "field": "coal_t"}}])
    r = s.table_schedule_ready(table)
    assert not r["ready"] and r["missing"] == ["quantities"], r
    assert r["lines"][3]["said"].startswith("coal_t has no basis"), r["lines"][3]
    s.run("table.fields", table=table, fields=[{"name": "coal_t", "basis": "in_situ"}])
    r = s.table_schedule_ready(table)
    assert r["ready"] and r["said"] == "ready, with no Scheduled fields", r
    assert [l["line"] for l in r["lines"]] == ["levels", "nodes", "positions", "quantities", "qualities"]
    assert r["lines"][3]["fields"] == ["coal_t", "waste_bcm"], r["lines"][3]


def a_table_writes_its_own_report(tmp):
    """Build a table plan, workstream 3c-a: a table's report, one page that fetches nothing, its chart drawn with the
    numbers it was worked out from: tonnes by seam, 520 t of U and 80 t of L."""
    s = zd.Session()
    csv = "strip,seam,tonnes (t),ash (%)\n1,U,100,10\n2,U,120,12\n2,L,80,16\n3,U,300,20\n"
    table = s.run("table.import", name="Strips", csv=csv)["outputs"][0]["id"]
    s.run("table.fields", table=table, fields=[{"name": "tonnes", "rule": {"by": "sum"}}, {"name": "ash", "rule": {"by": "weighted_by", "field": "tonnes"}}])
    s.run("table.save_chart", table=table, name="Tonnes by seam", kind="bars", fields=["tonnes"], along="seam")
    r = s.table_report(table)
    assert [c["name"] for c in r["charts"]] == ["Tonnes by seam"], r["charts"]
    assert [m["value"] for m in r["charts"][0]["view"]["series"][0]["marks"]] == [520, 80], r["charts"][0]
    path = s.write_table_report(table, folder=os.path.join(tmp, "reports"))
    assert os.path.basename(path).startswith("Strips table report "), path
    with open(path, encoding="utf-8") as f:
        html = f.read()
    assert html.count("<svg ") == 1 and "https://" not in html and "Tonnes by seam" in html

def a_table_schema_is_text_both_ways():
    """Levels and fields plan, workstream 4: a table's schema as text, a line a field; read back as it was written it
    changes nothing; edited, it is one change, one undo; a line that can't be read raises with its number."""
    s = zd.Session()
    csv = "strip,block,seam,tonnes (t),ash (%)\nS3,B1,U,1000,10\nS3,B2,U,3000,14\n"
    table = s.run("table.import", name="Blocks", csv=csv)["outputs"][0]["id"]
    text = s.schema_text(table)
    assert text.splitlines()[0] == "levels: strip › block › seam", text
    brief = s.schema_brief(table)
    assert "how it adds up" in brief and text in brief, brief
    lines = [line for line in text.splitlines() if not line.startswith(("levels:", "tonnes:"))]
    edited = "\n".join(["levels: strip › block", *lines, "Coal (t): was tonnes, t, in situ, adds, the input"]) + "\n"
    edited = edited.replace("ash: %", "ash: %, air dried, weighted by Coal (t)")
    record = s.set_schema_text(table, edited)
    assert "renamed tonnes → Coal (t)" in record["messages"][0], record["messages"]
    after = s.schema_text(table)
    assert after.splitlines()[0] == "levels: strip › block", after
    assert "Coal (t): t, in situ, adds, the input" in after and "ash: %, air dried, weighted by Coal (t)" in after, after
    s.undo()
    assert s.schema_text(table) == text, "one undo a change"
    try:
        s.set_schema_text(table, "levels: none\nash weighted by tonnes\n")
        raise AssertionError("a line with no colon is refused")
    except zd.CommandError as e:
        assert "line 2" in str(e), e


def a_level_list_travels_with_the_schema_text():
    """Positions plan, workstream 3 (0119): a level's list in brackets makes it Fixed with those positions, written short
    as a range; a row off the list is said and kept; brackets dropped make it Open again, its positions kept."""
    s = zd.Session()
    csv = "strip,block,seam,tonnes (t)\nS3,B1,U,1000\nS3,B2,U,3000\nS3,B9,U,500\n"
    table = s.run("table.import", name="Blocks", csv=csv)["outputs"][0]["id"]
    text = s.schema_text(table)
    assert text.splitlines()[0] == "levels: strip › block › seam", text
    s.set_schema_text(table, text.replace("levels: strip › block", "levels: strip [S3, S4] › block [B1-B4]", 1))
    after = s.schema_text(table)
    assert after.splitlines()[0] == "levels: strip [S3, S4] › block [B1-B4] › seam", after
    ready = s.table_schedule_ready(table)
    line = next(l for l in ready["lines"] if l["line"] == "positions")
    assert not line["ok"] and "B9" in line["said"], line
    s.set_schema_text(table, after.replace(" [S3, S4]", "", 1))
    assert s.schema_text(table).splitlines()[0] == "levels: strip › block [B1-B4] › seam"


def a_table_is_scheduled():
    """The scheduler (0100 amended 6 December; its setup, 0120): one strip of two blocks, one seam, each 10,000 BCM and
    5,000 t; an excavator at 1,000 BCM/h and a loader at 500 t/h, 20 hours a day from 1 March 2027. Waste B1 0-10 h, B2
    10-20 h; coal B1 10-20 h, B2 20-30 h of operating time: done noon on 2 March (10 of its 20 hours), 36 clock hours in,
    30 of them rostered and operating, the excavator working 20."""
    s = zd.Session()
    waste, coal = r"Scheduled\Waste\volume", r"Scheduled\Coal\tonnes"
    csv = f"Strip,Block,Seam,{waste} (m3),{coal} (t)\nS1,B1,U,10000,5000\nS1,B2,U,10000,5000\n"
    table = s.run("table.import", name="Reserves", csv=csv)["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}, {"name": "Seam"}])
    processes = s.run("table.import", name="Processes", csv=f"process,field,order\nWaste dig,{waste},1\nCoal dig,{coal},2\n")["outputs"][0]["id"]
    rates = s.run("table.import", name="Rates", csv="unit,process,rate\nEX1,Waste dig,1000\nLD1,Coal dig,500\n")["outputs"][0]["id"]
    calendars = s.run("table.import", name="Calendars", csv="from,hours\n2027-03-01,20\n")["outputs"][0]["id"]
    run = s.run("schedule.run", table=table, processes=processes, rates=rates, calendars=calendars, name="Base")
    said = "\n".join(n["text"] for n in run["notes"])
    assert "2027-03-01 00:00 to 2027-03-02 12:00" in said, said
    assert "EX1: 30 h rostered, 0 lost to downtime, 30 available, 30 operating, 20 worked (67 % of operating)" in said, said
    assert f"Coal dig: 10,000 t from {coal}, equal to the table's total" in said, said
    assert [o["name"] for o in run["outputs"]] == ["Base output"], run["outputs"]  # one output a scenario (0130, S3)


def a_measure_is_written_once():
    """Waste over coal on the case `a_table_is_scheduled` works by hand, as a measure of its table (0156): 20,000 BCM over
    10,000 t is 2 for the whole table and for the run, all of it dug in March."""
    s = zd.Session()
    csv = "Strip,Block,waste (m3),coal (t)\nS1,B1,10000,4000\nS1,B2,10000,6000\n"
    table = s.run("table.import", name="Reserves", csv=csv)["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}])
    column = {"name": "waste_coal", "unit": "BCM/t", "script": "row.waste / row.coal", "rule": {"by": "from_inputs"}, "measure": True}
    s.run("table.calculate", table=table, column=column)
    (m,) = s.table_measures(table)
    assert m["column"]["name"] == "waste_coal" and m["whole"] == 2.0 and m["said"] is None, m
    processes = s.run("table.import", name="Processes", csv="process,field,order\nWaste dig,waste,1\nCoal dig,coal,2\n")["outputs"][0]["id"]
    rates = s.run("table.import", name="Rates", csv="unit,process,rate\nEX1,Waste dig,1000\nLD1,Coal dig,500\n")["outputs"][0]["id"]
    calendars = s.run("table.import", name="Calendars", csv="calendar,from,hours\nSite,2027-03-01,20\n")["outputs"][0]["id"]
    equipment = s.run("table.import", name="Equipment", csv="unit,calendar\nEX1,Site\nLD1,Site\n")["outputs"][0]["id"]
    made = s.run("schedule.new", name="Base", table=table, processes=processes, rates=rates, calendars=calendars, equipment=equipment)
    scenario = next(o["id"] for o in made["outputs"] if o["name"] == "Base")
    s.run("schedule.run", schedule=scenario)
    (m,) = s.schedule_measures(scenario)["measures"]
    assert m["unit"] == "BCM/t" and abs(m["whole"] - 2.0) < 1e-9 and len(m["each"]) == 1 and abs(m["each"][0] - 2.0) < 1e-9, m


def a_scenario_is_read_by_name():
    """A scenario and its parts by name (0130, S7): the case `a_table_is_scheduled` works by hand, made a scenario Base
    and run. Base in any case; its rates by the part's words; its output as a table, a row a unit on a task; the output
    cut into months; a part it hasn't refused, naming the parts it has."""
    s = zd.Session()
    waste, coal = r"Scheduled\Waste\volume", r"Scheduled\Coal\tonnes"
    csv = f"Strip,Block,Seam,{waste} (m3),{coal} (t)\nS1,B1,U,10000,5000\nS1,B2,U,10000,5000\n"
    table = s.run("table.import", name="Reserves", csv=csv)["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}, {"name": "Seam"}])
    processes = s.run("table.import", name="Processes", csv=f"process,field,order\nWaste dig,{waste},1\nCoal dig,{coal},2\n")["outputs"][0]["id"]
    rates = s.run("table.import", name="Rates", csv="unit,process,rate\nEX1,Waste dig,1000\nLD1,Coal dig,500\n")["outputs"][0]["id"]
    calendars = s.run("table.import", name="Calendars", csv="calendar,from,hours\nSite,2027-03-01,20\n")["outputs"][0]["id"]
    equipment = s.run("table.import", name="Equipment", csv="unit,calendar\nEX1,Site\nLD1,Site\n")["outputs"][0]["id"]
    made = s.run("schedule.new", name="Base", table=table, processes=processes, rates=rates, calendars=calendars, equipment=equipment)
    scenario = next(o["id"] for o in made["outputs"] if o["name"] == "Base")
    s.run("schedule.run", schedule=scenario)
    [base] = s.scenarios()
    assert base["name"] == "Base" and base["output"]["rows"] == 4, base
    assert [p["part"] for p in base["parts"]][0] == "table", base["parts"]
    assert s.scenario("base", check=True)["ready"], "it ran, so its check passes"
    rates = s.scenario_table("Base", "Rates")
    assert rates["part"] == "rates" and rates["columns"]["unit"] == ["EX1", "LD1"], rates
    output = s.output("base")
    assert output["columns"]["Unit"] == ["EX1", "EX1", "LD1", "LD1"], output["columns"]["Unit"]
    assert sum(v or 0 for v in output["columns"]["Done\\Waste dig"]) == 20000
    months = s.output_periods("Base", by="month")
    assert months["labels"] == ["2027-03"] and months["processes"]["Coal dig"]["values"] == [10000], months
    assert months["worked"]["EX1"] == [20], months["worked"]
    # The reserves table by month (0153): everything dug in March, the total its own; a formula on the output is there
    # after the next run, 10,000 t at 30 $/t being 300 $k.
    grid = s.table_grid(table, {"columns": [waste, coal], "by": {"scenario": scenario, "every": "month"}})
    assert grid["period"] == "Month", grid
    assert [(r["label"], r["cells"]) for r in grid["rows"] if r["kind"] == "group"] == [("2027-03", [20000, 10000])], grid["rows"]
    s.run("table.calculate", table=base["output"]["id"], column={"name": "load_cost", "unit": "$k", "script": 'row["Done\\Coal dig"] * 30 / 1000', "rule": {"by": "sum"}})
    s.run("schedule.run", schedule=scenario)
    again = s.scenarios()[0]["output"]["id"]
    assert s.table_grid(again, {"columns": ["load_cost"]})["rows"][0]["cells"] == [300], "the formula stays on the output"
    # With no rule along the strip, so the path says which block goes first.
    rules = s.scenario_table("Base", "Dependencies")
    names = list(rules["columns"])
    s.run("table.set_rows", table=rules["id"], columns=names, rows=[[r if n == "rule" else "" for n in names] for r in ["process order", "down the stack"]])
    # A path written whole, a sort and a grouping of the planner's own, by the commands the app uses (0133): B2 first by
    # the sort, the output saying the group and label each task was dug on. Numbers and True read as the table's words.
    s.run("schedule.save_grouping", schedule=scenario, name="Side", rows=[{"group": "East", "how": "range", "value": "block: B2"}, {"group": "West", "how": "range"}])
    s.run("schedule.save_sort", schedule=scenario, name="East first", by="Side, block")
    s.run("schedule.set_path", schedule=scenario, unit="EX1", lines=[{"process": "Waste dig", "line": 1, "order": "East first", "group": "Side", "stay": True, "label": "Main", "note": "The east goes first"}])
    paths = s.scenario_table("Base", "Paths")["columns"]
    assert paths["stay"] == ["yes"] and paths["line"] == [1] and paths["note"] == ["The east goes first"], paths
    assert s.scenario_table("Base", "Sorts")["columns"] == {"sort": ["East first"], "by": ["Side, block"]}
    s.run("schedule.run", schedule=scenario)
    columns = s.output("Base")["columns"]
    dug = [(b, g, l) for u, b, g, l in zip(columns["Unit"], columns["Block"], columns["Path group"], columns["Path label"]) if u == "EX1"]
    assert dug == [("B2", "East", "Main"), ("B1", "West", "Main")], dug
    # A deadhead (0141): 6 operating hours from B2 to B1 on a line of its own, walked in March and no hour worked.
    s.run("schedule.set_path", schedule=scenario, unit="EX1", lines=[{"process": "Waste dig", "place": "block: B2"}, {"deadhead": "6 h"}, {"process": "Waste dig", "place": "block: B1"}])
    assert s.scenario_table("Base", "Paths")["columns"]["deadhead"] == [None, "6 h", None], s.scenario_table("Base", "Paths")
    s.run("schedule.run", schedule=scenario)
    months = s.output_periods("Base", by="month")
    assert months["deadhead"]["EX1"] == [6] and months["deadhead"]["LD1"] == [0] and months["worked"]["EX1"] == [20], months
    # A shared name and a dependency written on it (0134): B1's top seam finished before B2 starts.
    s.run("schedule.save_name", schedule=scenario, name="Top seam", places=["seam: U"])
    rows = [{"rule": "process order"}, {"rule": "before", "from": "block: B1; seam: Top seam", "to": "block: B2", "note": "B1 first"}]
    columns = ["rule", "from", "to", "note"]
    s.run("table.set_rows", table=rules["id"], columns=names + [c for c in columns if c not in names], rows=[[r.get(n, "") for n in names + [c for c in columns if c not in names]] for r in rows])
    assert s.scenario_table("Base", "Names")["columns"]["name"] == ["Top seam"]
    checked = s.scenario("Base", check=True)
    assert checked["ready"], checked
    try:
        s.scenario_table("Base", "haulage")
        raise AssertionError("a part there isn't")
    except zd.CommandError as e:
        assert "Base has no part haulage" in str(e), e


def a_ramp_tried_from_every_first_block():
    """Rolling ramps as options (0142) from Python: two strips of three blocks and three benches. From B1 a strip leaves
    2 + 1 = 3 pieces, and the other way from B3 the same; from B2 or B3 the strip runs out of blocks. Counts exact."""
    s = zd.Session()
    waste = r"Scheduled\Waste\volume"
    made = lambda name, csv: s.run("table.import", name=name, csv=csv)["outputs"][0]["id"]
    rows = [f"S{t},B{b},H{h},1000" for t in (1, 2) for b in (1, 2, 3) for h in (1, 2, 3)]
    table = made("Reserves", "\n".join([f"Strip,Block,Horizon,{waste} (m3)", *rows]) + "\n")
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}, {"name": "Horizon"}])
    parts = {
        "processes": made("Processes", f"process,field,order\nWaste dig,{waste},1\n"),
        "rates": made("Rates", "unit,process,rate\nEX1,Waste dig,1000\n"),
        "equipment": made("Equipment", "unit,calendar\nEX1,Site\n"),
        "calendars": made("Calendars", "calendar,from,hours\nSite,2027-01-01,24\n"),
        "dependencies": made("Dependencies", "rule,ramp,down\ndown the stack,,\nrolling ramp,West,blocks B1 to B3\n"),
    }
    s.run("schedule.new", name="Base", table=table, **parts)
    o = s.ramp_options("Base")
    assert o["ramps"][o["ramp"]]["name"] == "West" and o["where"] == "ramp: West", o
    fits = [(x["block"], x["other_way"], x["pieces"], x["own"]) for x in o["starts"] if not x["refused"]]
    assert fits == [("B1", False, 6, True), ("B3", True, 6, False)], o
    try:
        s.ramp_options("Base", 0)
        raise AssertionError("a row that isn't a ramp")
    except zd.CommandError as e:
        assert "isn't a rolling ramp" in str(e), e


def a_scenario_s_waste_goes_to_its_dumps():
    """Dumps (0139) from Python: 100,000 BCM at 1,000 BCM/h swells to 125,000 m³. The first lift holds 100,000, so it's full
    at 80 h and the rest is in the second by 100 h, within 1e-6 h and 0.001 m³."""
    s = zd.Session()
    waste = r"Scheduled\Waste\volume"
    made = lambda name, csv: s.run("table.import", name=name, csv=csv)["outputs"][0]["id"]
    table = made("Reserves", f"Strip,Block,{waste} (m3)\nS1,B1,100000\n")
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}])
    dumps = made("Spoil", "Strip,Lift,room (m3)\nS1,L1,100000\nS1,L2,100000\n")
    s.run("table.levels", table=dumps, levels=[{"name": "Strip"}, {"name": "Lift"}])
    parts = {
        "processes": made("Processes", f"process,field,order\nWaste dig,{waste},1\n"),
        "rates": made("Rates", "unit,process,rate\nEX1,Waste dig,1000\n"),
        "equipment": made("Equipment", "unit,calendar\nEX1,Site\n"),
        "calendars": made("Calendars", "calendar,from,hours\nSite,2027-01-01,24\n"),
    }
    outputs = s.run("schedule.new", name="Base", table=table, **parts)["outputs"]
    scenario = next(o["id"] for o in outputs if o["name"] == "Base")
    s.run("schedule.set", schedule=scenario, parts={"dumps": dumps, "tips": made("Tips", "process,swell\nWaste dig,1.25\n")})
    said = s.run("schedule.run", schedule=scenario)["messages"]
    assert any("Dumps: 125,000 m³" in m for m in said), said
    columns = s.output("Base")["columns"]
    assert columns["Dump to"] == ["S1 › L1", "S1 › L2"], columns
    assert abs(columns["Finish hour"][0] - 80) < 1e-6 and abs(columns["Finish hour"][1] - 100) < 1e-6, columns
    assert abs(columns["Tipped"][0] - 100_000) < 1e-3 and abs(columns["Tipped"][1] - 25_000) < 1e-3, columns
    # A block tipped in two pieces is dug when its last one is, so a deadhead below it (0141) sets off at 100 h, not at 80:
    # the next strip's 20,000 BCM is dug from 110 to 130 h, into what room the second lift has left.
    two = made("Two strips", f"Strip,Block,{waste} (m3)\nS1,B1,100000\nS2,B1,20000\n")
    s.run("table.levels", table=two, levels=[{"name": "Strip"}, {"name": "Block"}])
    outputs = s.run("schedule.new", name="Two", table=two, **parts)["outputs"]
    walks = next(o["id"] for o in outputs if o["name"] == "Two")
    s.run("schedule.set", schedule=walks, parts={"dumps": dumps, "tips": made("Tips two", "process,swell\nWaste dig,1.25\n")})
    s.run("schedule.set_path", schedule=walks, unit="EX1", lines=[{"process": "Waste dig", "place": "strip: S1"}, {"deadhead": "10 h"}, {"process": "Waste dig", "place": "strip: S2"}])
    said = s.run("schedule.run", schedule=walks)["messages"]
    assert any("EX1: a deadhead of 10 operating hours from 2027-01-05 04:00" in m for m in said), said
    finish = s.output("Two")["columns"]["Finish hour"]
    assert len(finish) == 3 and all(abs(a - b) < 1e-6 for a, b in zip(finish, [80, 100, 130])), finish
    assert s.output_periods("Two", by="month")["deadhead"]["EX1"] == [10]
    # No dumps in Settings and it's as it was: one row, no word of a dump.
    s.run("schedule.set", schedule=scenario, parts={"dumps": None, "tips": None})
    s.run("schedule.run", schedule=scenario)
    columns = s.output("Base")["columns"]
    assert len(columns["Finish hour"]) == 1 and "Dump to" not in columns, columns


def a_scenario_s_waste_is_hauled_by_road():
    """Hauls (0139) from Python: 660 m along the bench, a road up 24 m at 8 % then 200 m flat, and 360 m along the lift. At
    32 km/h loaded and 40 empty on the flat, 14 up and 34 down, with 4.5 minutes fixed and a site factor of 0.85, a cycle is
    12.273678 minutes, within 1e-9; a typed one wins."""
    s = zd.Session()
    waste = r"Scheduled\Waste\volume"
    made = lambda name, csv: s.run("table.import", name=name, csv=csv)["outputs"][0]["id"]
    table = made("Reserves", f"Strip,Block,{waste} (m3)\nS1,B1,90000\n")
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}])
    dumps = made("Spoil", "Dump,room (m3)\nD1,300000\n")
    s.run("table.levels", table=dumps, levels=[{"name": "Dump"}])
    faces = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]]
    for name, x, z, words in (("Block", -660, 0, {"Strip": "S1", "Block": "B1"}), ("Dump", 860, 14, {"Dump": "D1"})):
        box = [[x + 100 * (i & 1) - 50, 100 * (i >> 1 & 1) - 50, z + 10 * (i >> 2 & 1)] for i in range(8)]
        solid = s.run("solid.from_mesh", name=name, layer=name, vertices=box, triangles=faces)["outputs"][0]["id"]
        s.run("object.set_attributes", cells=[{"object": solid, "attribute": k, "value": v} for k, v in words.items()])
    s.run("string.create", name="Haul road", layer="Roads", points=[[0, 0, 0], [300, 0, 24], [500, 0, 24]])
    parts = {
        "processes": made("Processes", f"process,field,order,truck load\nWaste dig,{waste},1,waste\n"),
        "rates": made("Rates", "unit,process,rate\nEX1,Waste dig,1000\n"),
        "equipment": made("Equipment", "unit,calendar\nEX1,Site\n"),
        "calendars": made("Calendars", "calendar,from,hours\nSite,2027-01-01,24\n"),
    }
    outputs = s.run("schedule.new", name="Base", table=table, **parts)["outputs"]
    scenario = next(o["id"] for o in outputs if o["name"] == "Base")
    s.run("schedule.set", schedule=scenario, parts={
        "dumps": dumps,
        "tips": made("Tips", "process\nWaste dig\n"),
        "trucks": made("Fleets", "fleet,trucks,waste,fixed minutes,site factor\n793F,10,90,4.5,0.85\n"),
        "roads": made("Haul roads", "road\nHaul road\n"),
        "speeds": made("Speeds", "grade,loaded,empty\n-8,34,34\n0,32,40\n8,14,14\n"),
    })
    s.run("schedule.run", schedule=scenario)
    columns = s.output("Base")["columns"]
    by_hand = (60 * (1.22 / 32 + 0.3 / 14 + 1.22 / 40 + 0.3 / 34) + 4.5) / 0.85
    assert abs(columns["Cycle time"][0] - by_hand) < 1e-9 and columns["Cycle from"] == ["Roads"], columns
    s.run("schedule.set", schedule=scenario, parts={"cycles": made("Cycles", "process,minutes\nWaste dig,18\n")})
    s.run("schedule.run", schedule=scenario)
    columns = s.output("Base")["columns"]
    assert columns["Cycle time"] == [18] and columns["Cycle from"] == ["Typed"], columns


def a_scenario_is_limited_by_its_trucks():
    """Trucks (0136) from Python: 40,000 t at 1,000 t/h from 31 January, 100 t trucks on a 30 minute cycle, so 5 wanted.
    With 4 the loader digs 0.8 of the time: 19.2 h and 19,200 t in January, done at 50 h, within 1e-6 h and 0.001 t."""
    s = zd.Session()
    coal = r"Scheduled\Coal\tonnes"
    made = lambda name, csv: s.run("table.import", name=name, csv=csv)["outputs"][0]["id"]
    table = made("Reserves", f"Strip,Block,Seam,{coal} (t)\nS1,B1,U,40000\n")
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}, {"name": "Seam"}])
    parts = {
        "processes": made("Processes", f"process,field,order,truck load\nCoal dig,{coal},1,coal\n"),
        "rates": made("Rates", "unit,process,rate\nLD1,Coal dig,1000\n"),
        "equipment": made("Equipment", "unit,calendar\nLD1,Site\n"),
        "calendars": made("Calendars", "calendar,from,hours\nSite,2027-01-31,24\n"),
    }
    outputs = s.run("schedule.new", name="Base", table=table, **parts)["outputs"]
    scenario = next(o["id"] for o in outputs if o["name"] == "Base")
    trucks = made("Fleets", "fleet,trucks,coal\n793F,4,100\n")
    cycles = made("Cycles", "process,minutes\nCoal dig,30\n")
    s.run("schedule.set", schedule=scenario, parts={"trucks": trucks, "cycles": cycles})
    s.run("schedule.run", schedule=scenario)
    counted = s.output_periods("Base", "month")["trucks"]
    assert not counted["limited"] and abs(counted["used"]["793F"][0] - 120) < 1e-6 and abs(counted["short"]["793F"][0] - 24) < 1e-6, counted
    assert abs(s.output("Base")["columns"]["Finish hour"][0] - 40) < 1e-6

    s.run("schedule.set", schedule=scenario, truck_limit=True)
    s.run("schedule.run", schedule=scenario)
    january = s.output_periods("Base", "month")
    limited = january["trucks"]
    assert abs(january["processes"]["Coal dig"]["values"][0] - 19_200) < 1e-3, january
    assert limited["limited"] and abs(limited["waited"]["LD1"][0] - 4.8) < 1e-6 and abs(limited["wanted"]["793F"][0] - 5) < 1e-6, limited
    columns = s.output("Base")["columns"]
    assert abs(columns["Finish hour"][0] - 50) < 1e-6 and abs(columns["Waiting for trucks"][0] - 10) < 1e-6, columns

    # What it costs (0139): 400 loads of half an hour are 200 truck hours at $460, and LD1 digs 40 hours at $1,000. To $0.001.
    s.run("schedule.set", schedule=scenario, parts={"costs": made("Costs", "cost,per,who,rate\nTrucks,truck hour,,460\nLoader,unit hour,LD1,1000\n")})
    costs = s.costs("Base")
    assert [(c["name"], round(c["total"], 3)) for c in costs["lines"]] == [("Trucks", 92_000), ("Loader", 40_000)], costs
    assert abs(costs["run"]["total"] - 132_000) < 1e-3 and abs(costs["run"]["coal"] - 40_000) < 1e-3 and costs["refused"] is None, costs
    # Its hauls against the best (0139): with no dumps there's nothing to share another way, and it says so.
    try:
        s.hauls_best("Base")
        raise AssertionError("no dumps, and not refused")
    except zd.CommandError as e:
        assert "no trucks hauling to dumps" in str(e), e
    # The fewest held all the way: with no limit it ends at 40 h, and 4 end 10 h or 0.42 days later. Nothing is written.
    objects = len(s.objects())
    found = s.steady_trucks("Base", days=[0, 0.5])
    assert found["busiest"] == 5 and [w["trucks"] for w in found["fewest"]] == [5, 4] and found["share"] == "soonest", found
    assert abs(next(t["later"] for t in found["tried"] if t["trucks"] == 4) - 10 / 24) < 1e-6 and len(s.objects()) == objects, found
    assert columns["Needed by hour"] == [40] and columns["Place in line"] == [1], columns
    # 4 tried: done 10 h later, and the fifth truck takes back all of it.
    tried = s.try_fleet("Base", [4])
    assert abs(tried["tries"][0]["sooner"] - 10 / 24) < 1e-6 and abs(tried["tries"][0]["coal"] - 40_000) < 1e-3 and tried["no_limit"]["trucks"] is None, tried
    # Cases (0137): a fifth truck is the same 10 h sooner; a rate 10 % up is held by the 4 trucks at 800 t/h, so no sooner.
    more = {"part": "trucks", "column": "trucks", "how": "by", "to": "1"}
    faster = {"part": "rates", "where": "unit: LD1", "column": "rate", "how": "by %", "to": "10"}
    runs = s.try_changes("Base", [[], [more], [faster], [{**faster, "where": "unit: LD9"}]])
    assert [r["figures"] and round(r["figures"]["finish_hour"], 6) for r in runs] == [50, 40, 50, None], runs
    assert "no row of Rates is unit: LD9 now" in runs[3]["refused"] and len(s.objects()) == objects, runs
    assert abs(s.case_output("Base", [more])["columns"]["Finish hour"][0] - 40) < 1e-6
    # Another calendar in place of its own (CL5): 12 h a day, and the trucks are on the one calendar there is, so twice the 50 h.
    s.run("table.import", name="Half days", csv="calendar,from,hours\nSite,2027-01-31,12\n")
    half = s.try_changes("Base", [[{"part": "calendars", "how": "use", "to": "Half days"}], [{"part": "calendars", "how": "use", "to": "Gone"}]])
    assert half[0]["figures"] and abs(half[0]["figures"]["finish_hour"] - 100) < 1e-6 and "there's no table Gone" in half[1]["refused"], half
    s.run("schedule.make_part", schedule=scenario, part="cases")
    cases = next(o["id"] for o in s.objects() if o["name"] == "Base cases")
    s.run("table.set_rows", table=cases, columns=["case", "change", "part", "where", "column", "how", "to"], rows=[["Five", "", "trucks", "", "trucks", "by", "1"]])
    s.run("schedule.run_cases", schedule=scenario)
    five = s.cases("Base")
    assert five["changed"] is None and abs(five["cases"][0]["run"]["measures"]["later"] + 10 / 24) < 1e-6, five
    # Its report (0138): 24 h of the run is January's, the other 26 February's, and with no waste there's no strip ratio.
    assert s.run_state("Base") == {"ran": True, "changed": []}, s.run_state("Base")
    report = s.report("Base", by="months", year="January")
    rows = {r["id"]: r for r in report["physicals"]["rows"]}
    dug = rows["done 0"]
    assert report["physicals"]["labels"] == ["Jan 27", "Feb 27"] and dug["how"] == "adds" and "strip ratio" not in rows, report["physicals"]
    assert abs(dug["values"][0] - 19_200) < 1e-3 and abs(dug["total"] - 40_000) < 1e-3, dug
    assert report["changed"] == [] and report["ran_at"] and all(c["ok"] for c in report["checks"]), report
    assert s.report("Base")["by"] == "months then quarters" and s.report("Base")["left_out"][0]["words"] == "By strip" and s.report("Base")["pits_by"] == "strip"
    # As a page (RP2): its figures the report's, and nothing in it to fetch.
    with tempfile.TemporaryDirectory() as folder:
        path = s.write_report("Base", by="months", year="January", folder=folder)
        with open(path, encoding="utf-8") as f:
            page = f.read()
    assert os.path.basename(path).startswith("Base Mine plan 20") and "http" not in page and "<script" not in page, path
    assert '<td title="19,200 t">19.2</td><td title="20,800 t">20.8</td><td class="t" title="40,000 t">40.0</td>' in page, page
    # As a workbook (RP3): the coal's total a formula with the engine's own figure stored.
    with tempfile.TemporaryDirectory() as folder:
        path = s.write_workbook("Base", by="months", year="January", folder=folder)
        with zipfile.ZipFile(path) as z:
            sheets = [z.read(n).decode() for n in z.namelist() if n.startswith("xl/worksheets/sheet")]
    assert os.path.basename(path).startswith("Base Mine plan 20") and path.endswith(".xlsx"), path
    assert any("<v>40000</v>" in x and "<f>SUM(C" in x for x in sheets), sheets[1][:2000]
    s.run("schedule.set", schedule=scenario, truck_limit=False)
    assert [c["said"] for c in s.run_state("Base")["changed"]] == [c["said"] for c in s.report("Base")["changed"]] != []
    s.undo()
    assert s.run_state("Base")["changed"] == []
    # Side by side (CL3): the one change is the whole 10 h between them; made a scenario of its own, it digs in the case's 40 h.
    both = s.compare_cases("Base", "", "five")
    hours = [r["figures"]["finish_hour"] for r in both["runs"]]
    assert abs(hours[1] - hours[0] + 10) < 1e-6 and [(b["from"], b["to"]) for b in both["bridge"]] == [(0, 1)], both
    assert [round(d[0], 6) for d in both["dug"]] == [50, 40], both["dug"]
    s.run("schedule.make_case_scenario", schedule=scenario, case="Five", name="Five trucks")
    own = next(o["id"] for o in s.objects() if o["name"] == "Five trucks")
    s.run("schedule.run", schedule=own)
    assert abs(s.output("Five trucks")["columns"]["Finish hour"][0] - 40) < 1e-6
    s.run("schedule.set", schedule=scenario, truck_share="evenly")
    assert s.steady_trucks("Base", fleet="793f")["share"] == "evenly"


def a_scenario_is_blended():
    """The blender (0135) from Python: 10,000 t of a seam that floats 70 % at 8 % ash and sinks 30 % at 48 %, to 10 %.
    The floats are 14 kt.% under and each tonne of sinks 38 over: 7,000 + 368.4 = 7,368.4 t, within 0.1 t."""
    s = zd.Session()
    coal = r"Scheduled\Coal\tonnes"
    table = s.run("table.import", name="Reserves", csv=f"Strip,Block,Seam,{coal} (t)\nS1,B1,U,6000\nS1,B2,U,4000\n")["outputs"][0]["id"]
    s.run("table.levels", table=table, levels=[{"name": "Strip"}, {"name": "Block"}, {"name": "Seam"}])
    processes = s.run("table.import", name="Processes", csv=f"process,field,order\nCoal dig,{coal},1\n")["outputs"][0]["id"]
    rates = s.run("table.import", name="Rates", csv="unit,process,rate\nLD1,Coal dig,500\n")["outputs"][0]["id"]
    calendars = s.run("table.import", name="Calendars", csv="calendar,from,hours\nSite,2027-03-01,20\n")["outputs"][0]["id"]
    equipment = s.run("table.import", name="Equipment", csv="unit,calendar\nLD1,Site\n")["outputs"][0]["id"]
    made = s.run("schedule.new", name="Base", table=table, processes=processes, rates=rates, equipment=equipment, calendars=calendars)
    scenario = next(o["id"] for o in made["outputs"] if o["name"] == "Base")
    s.run("schedule.run", schedule=scenario)
    assert s.blend("base") == {"blended": False}
    parts = {
        "feed": "process\nCoal dig\n",
        "products": "product,quality,at most\nCoking,ash,10\n",
        "washability": "Seam,density,mass,ash\nU,1.4,70,8\n,,30,48\n",
    }
    parts = {k: s.run("table.import", name=k, csv=csv)["outputs"][0]["id"] for k, csv in parts.items()}
    s.run("schedule.set", schedule=scenario, parts=parts)
    s.run("schedule.blend", schedule=scenario)
    blend = s.blend("Base")
    assert blend["blended"] and blend["changed"] is None and blend["by"] == "months then years", blend
    made = blend["products"]["columns"]
    assert made["Period"] == ["2027-03"] and abs(made["Tonnes"][0] - (7000 + 14000 / 38)) < 0.1, made
    assert abs(made["ash"][0] - 10) < 1e-5 and made["Why"] == ["held back by ash at most 10"], made
    coal = blend["coal"]["columns"]
    assert abs(coal["Into Coking"][0] + coal["Rejects"][0] + coal["Not placed"][0] - 10000) < 1e-5, coal
    assert "campaigns" not in blend and "Value" not in made
    # By price (PC1): at $100 a tonne, $1 off for each 1 % of ash over 9, it's $99 at 10 %.
    prices = s.run("table.import", name="prices", csv="product,price,quality,base,off per 1\nCoking,100,ash,9,1\n")["outputs"][0]["id"]
    s.run("schedule.set", schedule=scenario, parts={"prices": prices}, made_by="price")
    s.run("schedule.blend", schedule=scenario)
    made = s.blend("Base")["products"]["columns"]
    assert made["Price"] == [100] and abs(made["Value"][0] - (7000 + 14000 / 38) * 99) < 10, made
    # Tried at $50 and $200 (PC3), $49 and $199 at 10 %, and nothing written.
    objects = len(s.objects())
    tried = s.try_prices("Base", "coking", [50, 200])
    assert [t["price"] for t in tried["tries"]] == [50, 200] and tried["answer"] == "ideal" and tried["by"] == "months then years", tried
    assert all(abs(t["by_price"]["worth"] - (7000 + 14000 / 38) * net) < 10 for t, net in zip(tried["tries"], (49, 199))), tried
    assert len(s.objects()) == objects and s.blend("Base")["products"]["columns"] == made
    s.run("schedule.set", schedule=scenario, made_by="rank")
    # A case (0137, CL4) at 12 % ash: the floats are 4 under and the sinks 36 over, so 7,000 + 28,000 / 36 = 7,777.8 t.
    looser = {"part": "products", "where": "product: Coking", "column": "at most", "how": "to", "to": "12"}
    runs = s.try_changes("Base", [[], [looser], [{**looser, "column": "efficiency", "to": "0"}]])
    made_of = [r["figures"]["product"] and sum(r["figures"]["product"]["made"][0]["months"]) for r in runs]
    assert abs(made_of[0] - (7000 + 14000 / 38)) < 0.1 and abs(made_of[1] - (7000 + 28000 / 36)) < 0.1, made_of
    assert made_of[2] is None and runs[2]["figures"]["not_blended"] and runs[2]["figures"]["finish_hour"] == runs[0]["figures"]["finish_hour"], runs[2]
    assert len(s.objects()) == objects
    # With a plant (CB3): one campaign at 1.45, read as 1.4, takes the floats alone: 7,000 t at 8 %. A new one runs at
    # 800 t/h (CB4), so it's done in 12.5 of March's 620 hours, and its products are railed at 10 % moisture, not 9.
    s.run("schedule.make_part", schedule=scenario, part="plant")
    s.run("schedule.blend", schedule=scenario)
    blend = s.blend("Base")
    made, campaigns = blend["products"]["columns"], blend["campaigns"]["columns"]
    wet = 0.91 / 0.9
    assert abs(made["Plan tonnes"][0] - 7000 * wet) < 0.1 and abs(made["Tonnes"][0] - (7000 + 14000 / 38) * wet) < 0.1, made
    assert campaigns["Feed group"] == ["U"] and campaigns["Density"] == [1.45] and abs(campaigns["Fed"][0] - 10000) < 0.1, campaigns
    plant, balance = blend["plant"]["columns"], blend["balance"]["columns"]
    assert plant["Hours"] == [620] and abs(plant["Washed"][0] - 10000) < 0.1 and plant["Held back by"] == ["Coal"], plant
    solids = {side: sum(t for s, t in zip(balance["Side"], balance["Solids"]) if s == side) for side in ("In", "Out")}
    assert abs(solids["In"] - 9100) < 1e-3 and abs(solids["Out"] - 9100) < 1e-3, balance
    assert set(blend["piles"]["columns"]["Pile"]) == {"U", "Coking"}


def a_plant_needs_washability():
    """+ Plant ("Plant step plan", PL1) from Python: refused whole on a table without washability, or at densities a plant
    can't be set to. What it makes is checked by testdata/synthetic/washability_demo.py, on a whole pit."""
    s = zd.Session()
    table = s.run("table.import", name="Pit", csv="Strip,Seam,ROM (t)\nS1,U,100\n")["outputs"][0]["id"]
    objects = len(s.objects())
    for densities, why in (([1.4], "has no washability"), ([1.5, 1.4], "rise from the lightest"), ([], "needs a density")):
        try:
            s.add_plant(table, densities)
        except zd.CommandError as e:
            assert why in str(e), e
        else:
            raise AssertionError(f"{densities} wasn't refused")
    assert len(s.objects()) == objects


def a_csv_is_read_through_a_mapping_seen_first():
    """CSV mapping plan, ws3 (0124): the preview guesses strip > block > seam with their nodes and coal adding up; a
    column left out; table.import with the mapping makes the levels, the coal under Imported; without
    a mapping it reads every column as before, by its header."""
    s = zd.Session()
    csv = "STRIP,BLOCK,SEAM,Coal vol (m3),Note\n1,B1,U,1000,x\n1,B1,L,500,\n1,B2,U,1500,\n"
    p = s.csv_preview(csv=csv)
    assert [(l["level"], l["nodes"]) for l in p["levels"]] == [("strip", 1), ("block", 2), ("seam", 3)], p["levels"]
    coal = next(c for c in p["columns"] if c["column"] == "Coal vol")
    assert coal["becomes"]["name"] == "Imported\\Coal vol" and coal["becomes"]["rule"] == {"by": "sum"}, coal
    mapping = p["mapping"]
    for c in mapping["columns"]:
        if c["column"] == "Note":
            c.clear()
            c.update({"column": "Note", "as": "leave_out"})
    again = s.csv_preview(csv=csv, mapping=mapping)
    assert next(c for c in again["columns"] if c["column"] == "Note")["by_you"]
    assert not any(c["stops"] for c in again["checks"]), again["checks"]
    table = s.run("table.import", name="Blocks", csv=csv, mapping=mapping)["outputs"][0]["id"]
    schema = s.schema_text(table)
    assert "strip" in schema and "Imported" in schema and "Note" not in schema, schema
    plain = s.run("table.import", name="As before", csv=csv)["outputs"][0]["id"]
    assert "Note" in s.schema_text(plain), "without a mapping every column is read as before"


def main():
    with tempfile.TemporaryDirectory() as tmp:
        original = a_project_is_made_saved_and_opened(tmp)
        the_gate_open_list_run_read(tmp, original)
        a_table_keeps_its_levels_and_fields(tmp)
        a_table_owns_its_recipe_and_the_library_keeps_it(tmp)
        a_template_holds_formulas_and_goes_on_other_names(tmp)
        a_template_builds_a_table_from_another_pits_blocks(tmp)
        a_table_writes_its_own_report(tmp)
    a_workflow_is_captured_and_run_again()
    several_strings_are_one_run()
    pieces_are_joined_into_one()
    a_case_runs_its_dataflows_in_order()
    a_table_keeps_its_charts()
    a_table_pivots_under_analyse()
    a_table_keeps_its_checks()
    a_table_says_whether_a_schedule_can_map_it()
    a_table_schema_is_text_both_ways()
    a_level_list_travels_with_the_schema_text()
    a_table_is_scheduled()
    a_measure_is_written_once()
    a_scenario_is_read_by_name()
    a_ramp_tried_from_every_first_block()
    a_scenario_s_waste_goes_to_its_dumps()
    a_scenario_s_waste_is_hauled_by_road()
    a_scenario_is_limited_by_its_trucks()
    a_scenario_is_blended()
    a_plant_needs_washability()
    a_csv_is_read_through_a_mapping_seen_first()
    print(f"zd {zd.__version__}: open, list, run and read the log all pass")


if __name__ == "__main__":
    main()
