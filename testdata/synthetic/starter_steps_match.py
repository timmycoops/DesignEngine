"""The starter Move steps against the built-in steps on a real project (decision 0115, workstream 5b).

    .venv\\Scripts\\python testdata/synthetic/starter_steps_match.py <project.zdp> [--layer <blocks layer>] [--counts-only]

Each reserves table in the project is run again as it is (the built-in small_volumes, rom_loss, rom_dilution and
rom_ash_cutoff), then with its dataflow's built-in steps replaced by the starter Move steps, and every value of every
leaf compared, numbers to 1e-9 of their size. A project with no reserves table gets one: its blocks measured and their coal interrogated,
then the starter dataflow made from its seam model run over the blocks layer named (else the layer holding the most
solids that makes a table). Both runs are timed.
Nothing is saved. With --counts-only (golden data, client data stays local) only counts and timings are printed, never
a name or a value.
"""

import argparse
import math
import time

import zd


def reserves_tables(s):
    out = []
    for o in s.objects():
        if o["kind"] != "table":
            continue
        try:
            setup = s.table_setup(o["id"])
        except Exception:
            continue
        if setup and setup.get("dataflow"):
            out.append(o)
    return out


def fill_assumptions(s, parameters):
    """The starter's parameter rows given what the workflow demo gives a planner's: waste RD 2.3, coal moistures, working
    section rules, loss, dilution and a ROM ash cut-off; each only where the starter has the column. The same for both
    runs; nothing printed."""
    table = s.object(parameters)["parameters"]
    columns = {c["name"] for c in table.get("columns", [])}
    def update(row, values):
        row["values"].update({k: v for k, v in values.items() if k in columns or not columns})
    waste = next(r for r in table["rows"] if r.get("when", {}).get("material") == "waste")
    update(waste, {"rd_default": 2.3})
    coal = next(r for r in table["rows"] if r.get("when", {}).get("material") == "coal")
    update(coal, {"mad": 3.5, "mis": 8.0, "mrom": 10.0, "mad_default": 3.5, "mis_default": 8.0, "rd_default": 1.45, "min_parting": 0.5,
                  "ws_strip_ratio": 1.0, "min_coal_thickness": 0.3, "insitu_ash_cutoff": 35.0, "roof_loss": 0.1, "floor_loss": 0.1,
                  "edge_loss": 0.05, "other_loss": 1.0, "roof_dilution": 0.05, "floor_dilution": 0.05, "edge_dilution": 0.02,
                  "other_dilution": 0.5, "rom_ash_cutoff": 30.0})
    s.run("parameters.save", table=parameters, name=s.object(parameters)["name"], content=table)


def make_table(s, layer_name):
    models = [o for o in s.objects() if o["kind"] == "seam_model"]
    if not models:
        raise SystemExit("no reserves table and no seam model to make one from")
    model = models[0]["id"]
    solids = [o for o in s.objects() if o["kind"] == "solid"]
    by_layer = {}
    for o in solids:
        by_layer.setdefault(o["layer"], []).append(o["id"])
    if layer_name:
        layer = next((l for l in s.layers() if l["name"] == layer_name), None)
        if layer is None:
            raise SystemExit("no such layer")
        tries = [by_layer.get(layer["id"], [])]
    else:
        # The layers holding solids, the most first: the first a run makes a table from.
        tries = sorted(by_layer.values(), key=len, reverse=True)
    made = s.dataflow_starter(model)
    fill_assumptions(s, made["parameters"])
    for k, blocks in enumerate(tries, 1):
        # Measured and their coal interrogated first, as New table does, in memory only.
        s.run("solid.measure", solids=blocks)
        coal = [b for b in blocks if str(s.object(b).get("attributes", {}).get("material", "")).lower() == "coal"]
        if coal:
            s.run("solid.interrogate", solids=coal, model=model)
        record = s.run("reserves.run", dataflow=made["dataflow"], blocks=blocks, model=model, layer="starter steps match")
        table = [o["id"] for o in record["outputs"] if o["change"] == "created" and s.object(o["id"])["kind"] == "table"]
        if table:
            return s.object(table[0]), len(blocks)
        codes = sorted({n.get("code") or "none" for n in record["notes"]})
        print(f"layer {k} of {len(tries)} ({len(blocks)} solids): no table; notes coded {', '.join(codes)}")
    raise SystemExit("no layer of solids made a reserves table")


# The audit's words name the dataflow each was run from and when: the two runs differ there by design.
AUDIT = ("Summary\\Audit\\dataflow", "Summary\\Audit\\run")


def compare(a, b):
    """Counts: values compared, those that differ, the largest difference relative to the value's size, and the names of
    the first columns that differ."""
    compared, differ, worst, names = 0, 0, 0.0, []
    for name, x in a.items():
        if name in AUDIT:
            continue
        y = b.get(name)
        if y is None or len(y) != len(x):
            differ += len(x)
            names.append(name)
            continue
        for p, q in zip(x, y):
            compared += 1
            if isinstance(p, float) and isinstance(q, float):
                if math.isnan(p) and math.isnan(q):
                    continue
                size = max(abs(p), abs(q), 1.0)
                worst = max(worst, abs(p - q) / size)
                if abs(p - q) > 1e-9 * size:
                    differ += 1
                    if name not in names:
                        names.append(name)
            elif p != q:
                differ += 1
                if name not in names:
                    names.append(name)
    for name in b:
        if name not in a and name not in AUDIT:
            differ += len(b[name])
            names.append(name)
    return compared, differ, worst, names


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("project")
    ap.add_argument("--layer")
    ap.add_argument("--counts-only", action="store_true")
    args = ap.parse_args()
    started = time.perf_counter()
    s = zd.Session.open(args.project)
    print(f"opened in {time.perf_counter() - started:.1f} s")
    tables = reserves_tables(s)
    if not tables:
        started = time.perf_counter()
        made, n = make_table(s, args.layer)
        print(f"no reserves table: one made from the starter dataflow over {n} blocks in {time.perf_counter() - started:.1f} s")
        tables = [made]
    all_same = True
    for k, t in enumerate(tables, 1):
        label = f"table {k}" if args.counts_only else t["name"]
        started = time.perf_counter()
        built_in = s.run_table(t["id"])
        built_in_s = time.perf_counter() - started
        a = s.object(t["id"])["columns"]
        setup = s.table_setup(t["id"])
        content = s.object(setup["dataflow"])["dataflow"]
        starter = s.starter_steps(content)
        replaced = sum(1 for x in content["steps"] if x["step"] in ("small_volumes", "rom_loss", "rom_dilution", "rom_ash_cutoff"))
        flow = s.run("dataflow.save", name=f"starter steps match {k}", content=starter)["outputs"][0]["id"]
        setup["dataflow"] = flow
        s.run("table.setup", table=t["id"], setup=setup)
        started = time.perf_counter()
        moved = s.run_table(t["id"])
        starter_s = time.perf_counter() - started
        b = s.object(t["id"])["columns"]
        compared, differ, worst, names = compare(a, b)
        moves = len(s.moves(t["id"]))
        leaves = len(next(iter(a.values()))) if a else 0
        stopped = sum(1 for n in moved["notes"] if "stopped" in n.get("text", "") or n.get("severity") == "error")
        print(f"{label}: {leaves} leaves, {len(a)} columns, {replaced} built-in steps replaced; {compared} values compared, "
              f"{differ} differ (largest relative difference {worst:.1e}); {moves} moves; "
              f"built-in {built_in_s:.2f} s, starter {starter_s:.2f} s ({starter_s / built_in_s:.2f}x); {stopped} blocks stopped")
        if differ and not args.counts_only:
            print("   first columns that differ:", ", ".join(names[:6]))
        all_same = all_same and differ == 0
    print("every value the same" if all_same else "values differ")


if __name__ == "__main__":
    import sys
    if "--counts-only" in sys.argv:
        # Golden data: a refusal's words can name a block or hold a value, so only its kind is said.
        try:
            main()
        except SystemExit:
            raise
        except BaseException as e:
            print(f"stopped: {type(e).__name__}")
            sys.exit(1)
    else:
        main()
