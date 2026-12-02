//! The starter Move steps (decision 0115, workstream 5b): today's built-in `small_volumes`, `rom_loss`, `rom_dilution`
//! and `rom_ash_cutoff` written as Starlark a site can read and edit, each deciding what moves and how much from its
//! parameter rows and calling the engine's `move` to do the moving. They give every block's tonnes and qualities as the
//! built-in steps do (the Steps plan's decision 8); `with_starter_steps` puts them in a dataflow in place of those.
//! Where a built-in step quietly took what was there, a step here says so in its own code, `min(wanted, there)`.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{AllocationStep, Body, Dataflow, DataflowStep, Object, ObjectId};

/// What each built-in step becomes: its name as a Move step, and the settings it reads, each a constant at the script's
/// top naming the parameter column or field, as the built-in step's own settings named them.
const STEPS: [(&str, &str, &[&str], &str); 4] = [
    ("small_volumes", "set_aside_small_volumes", &["min_volume"], SMALL_VOLUMES),
    ("rom_loss", "loss", &["roof_loss", "floor_loss", "edge_loss", "other_loss", "loss_between_coal", "length"], LOSS),
    ("rom_dilution", "dilution", &["roof_dilution", "floor_dilution", "edge_dilution", "other_dilution", "length"], DILUTION),
    ("rom_ash_cutoff", "ash_cutoff", &["ash", "rom_ash_cutoff"], ASH_CUTOFF),
];

/// A block's length in plan, for edge loss and dilution: the dataflow's length field, measured on its block.
const LENGTH_OF: &str = r#"
def length_of(u):
    v = getattr(u, LENGTH, None)
    if v == None:
        fail("%s has no %s: measure the blocks (solid.measure) or give one in a parameter row" % (u.block_name, LENGTH))
    return v
"#;

/// What every starter step shares: a unit's coal, a number from its parameter rows, the largest over units (none
/// missing), yes in words, and units' volume added up and taken out of a list.
const COMMON: &str = r#"
def coal(u):
    return u.material.lower() == "coal"

def number(u, name):
    v = getattr(u.p, name, None)
    if type(v) == "string":
        return float(v.strip())
    return v

def largest(units, name):
    most = 0.0
    for u in units:
        v = number(u, name)
        if v == None:
            fail("%s has no %s (no parameter row gives it)" % (u.block_name, name))
        most = max(most, v)
    return most

def yes(u, name):
    v = getattr(u.p, name, None)
    if v == None:
        return False
    if type(v) == "string":
        return v.strip().lower() in ("yes", "y", "true", "1")
    return v == 1

def volume(units):
    total = 0.0
    for u in units:
        total += u.volume
    return total

def without(units, taken):
    return [u for u in units if u not in taken]
"#;

/// `small_volumes`: a unit under its smallest volume worth carrying is set aside, never in ROM.
const SMALL_VOLUMES: &str = r#"
def allocate(column, p):
    for u in column.units:
        if u.became in ("loss", "thin_loss", "high_ash_loss", "small_volume"):
            continue
        least = number(u, MIN_VOLUME)
        if least != None and u.volume < least:
            column.move(u, "small_volume", all=True)
"#;

/// `rom_loss`, Spry's way: for each coal working section, top down, roof loss off its top into the section above and
/// floor loss off its bottom into the section below (across a boundary with coal only where `loss_between_coal` is
/// yes); a section that can't hold them is thin loss, all of it; then each ply's edge and other loss off its top into
/// the nearest waste above, a section that can't hold them thin loss.
const LOSS: &str = r#"
def thin(column, s, sections, k, why):
    # A section too thin for its loss: its coal thin loss and its partings waste again, all of it into the nearest
    # waste, above, else below.
    to = None
    for j in reversed(range(k)):
        if not sections[j].coal:
            to = sections[j]
            break
    if to == None:
        for j in range(k + 1, len(sections)):
            if not sections[j].coal:
                to = sections[j]
                break
    for u in s.units:
        if coal(u):
            column.move(u, "thin_loss", kind=why, all=True)
        else:
            column.move(u, "ground", all=True)
        if to != None:
            column.regroup([u], into=to)

def allocate(column, p):
    sections = column.sections()
    for k in range(len(sections)):
        s = sections[k]
        if not s.coal:
            continue
        plies = [u for u in s.units if coal(u)]
        roof = largest(plies, ROOF_LOSS)
        floor = largest(plies, FLOOR_LOSS)
        edge = largest(plies, EDGE_LOSS)
        other = largest(plies, OTHER_LOSS)
        between = len(plies) > 0 and yes(plies[0], LOSS_BETWEEN_COAL)
        above = None
        if k > 0 and (not sections[k - 1].coal or between):
            above = sections[k - 1]
        below = None
        if k + 1 < len(sections) and (not sections[k + 1].coal or between):
            below = sections[k + 1]
        roof_v = roof * s.area if above != None else 0.0
        floor_v = floor * s.area
        if floor_v > 0.0 and below == None and k + 1 >= len(sections):
            fail("working section %d (%s) has no waste below it for its floor loss: the column ends in coal with no underburden" % (s.id, s.name))
        # Too thin for its roof and floor loss: thin loss, all of it.
        if volume(s.units) <= roof_v + floor_v:
            thin(column, s, sections, k, "short of its roof and floor loss")
            continue
        # Edge and other loss come from each ply as it stood before roof and floor loss.
        asked = []
        for u in plies:
            length = length_of(u) if edge > 0.0 else 0.0
            asked.append((u, edge * length * u.thickness, other / 100.0 * u.volume))
        rest = list(s.units)
        if above != None and roof_v > 0.0:
            rest = without(rest, column.move(rest, "loss", kind="roof", into=above, bcm=roof_v))
        if below != None and floor_v > 0.0:
            rest = without(rest, column.move(rest, "loss", kind="floor", into=below, bcm=floor_v, end="bottom"))
        waste_above = None
        for j in reversed(range(k)):
            if not sections[j].coal:
                waste_above = sections[j]
                break
        if waste_above == None:
            continue
        wanted = 0.0
        for a in asked:
            wanted += a[1] + a[2]
        if volume(rest) <= wanted:
            thin(column, s, sections, k, "short of its edge and other loss")
            continue
        for a in asked:
            ply = a[0]
            if ply not in rest:
                continue
            for amount, kind in ((a[1], "edge"), (a[2], "other")):
                if amount > 0.0:
                    # A ply thinner than its own edge and other loss gives what it has.
                    column.move(ply, "loss", kind=kind, into=waste_above, bcm=min(amount, ply.volume))
"#;

/// `rom_dilution`, Spry's way: each waste interval, top down, gives the coal either side its dilution: floor dilution for
/// the coal above off its top, roof dilution for the coal below off its bottom, then edge and other dilution for every
/// coal section below down to the next waste. Where the waste can't give it all, each is shared out by what it asked,
/// and the losses sent into that waste go back to their coal.
const DILUTION: &str = r#"
def largest_left(s, name):
    plies = [u for u in s.units if coal(u) and u.became == None]
    return largest(plies, name)

def allocate(column, p):
    sections = column.sections()
    for k in range(len(sections)):
        w = sections[k]
        if w.coal:
            continue
        above = sections[k - 1] if k > 0 and sections[k - 1].coal else None
        below = []
        for j in range(k + 1, len(sections)):
            if not sections[j].coal:
                break
            below.append(sections[j])
        asks = []
        if above != None:
            asks.append(["floor", largest_left(above, FLOOR_DILUTION) * above.area, above])
        if below:
            asks.append(["roof", largest_left(below[0], ROOF_DILUTION) * below[0].area, below[0]])
        for b in below:
            edge = largest_left(b, EDGE_DILUTION)
            other = largest_left(b, OTHER_DILUTION)
            e = 0.0
            o = 0.0
            for u in b.units:
                if not coal(u) or u.became != None:
                    continue
                if edge > 0.0:
                    e += edge * length_of(u) * u.thickness
                o += other / 100.0 * u.volume
            asks.append(["edge", e, b])
            asks.append(["other", o, b])
        asks = [a for a in asks if a[1] > 0.0]
        total = 0.0
        for a in asks:
            total += a[1]
        if total <= 0.0:
            continue
        held = volume(w.units)
        if held < total * (1.0 - 1e-12):
            # Too thin: all of it given, shared out by what each asked; the losses sent into it go back to their coal.
            scale = held / total
            for a in asks:
                a[1] = a[1] * scale
            for u in column.units:
                if u.became == "loss" and u.rom_id == w.id:
                    column.move(u, "ground", all=True)
            column.say("short of their dilution (dilution shared out, losses sent there returned)", "%s (%s of %s m3 asked)" % (w.units[0].block_name, fixed(held, 1), fixed(total, 1)))
        # Floor dilution off the top; the rest off the bottom, roof first. What's left gives what it has.
        rest = list(w.units)
        for a in asks:
            if a[0] == "floor":
                rest = without(rest, column.move(rest, "dilution", kind="floor", into=a[2], bcm=min(a[1], volume(rest))))
        for a in asks:
            if a[0] != "floor":
                rest = without(rest, column.move(rest, "dilution", kind=a[0], into=a[2], bcm=min(a[1], volume(rest)), end="bottom"))
"#;

/// `rom_ash_cutoff`, once, as Spry: each ROM coal section's ash over its coal, partings and dilution, against the
/// smallest of its plies' cut-offs. Over it, the section is rejected: its coal and the losses it sent become high ROM ash
/// loss, its dilution goes back to its waste, and its partings are waste again.
const ASH_CUTOFF: &str = r#"
def allocate(column, p):
    if ASH not in column.field_names:
        return
    for s in column.sections():
        if not s.coal:
            continue
        cutoff = None
        for u in s.units:
            if coal(u):
                c = number(u, ROM_ASH_CUTOFF)
                if c != None:
                    cutoff = c if cutoff == None else min(cutoff, c)
        if cutoff == None:
            continue
        rom_ash = column.total(ASH, units=column.rom_units(s))
        if rom_ash == None or not rom_ash > cutoff:
            continue
        column.say("ROM section over its ash cut-off, rejected", "%s section %s (%s over %s)" % (s.units[0].block_name, s.name, fixed(rom_ash, 2), fixed(cutoff, 2)))
        for u in column.units:
            from_here = u.section_id == s.id
            if u.rom_id == s.id and u.became == "dilution" and u.became_kind != "parting":
                column.move(u, "ground", all=True)
            elif from_here and coal(u) and (u.became == None or u.became == "loss"):
                column.move(u, "high_ash_loss", kind="rom ash", all=True)
            elif from_here and not coal(u):
                if u.became_kind == "parting":
                    column.move(u, "ground", all=True)
                column.regroup([u], waste=True)
"#;

/// A built-in step's Move step: the settings it reads as constants, the shared helpers, then its own script. A setting
/// the step doesn't use (`length` with no edge loss) is still named, so editing a row brings it in.
fn script(step: &DataflowStep, settings: &[&str], body: &str) -> String {
    let mut out = String::from("# A starter step (decision 0115): edit it as the site's own. The settings name parameter columns and fields.\n");
    for key in settings {
        out.push_str(&format!("{} = {:?}\n", key.to_uppercase(), step.setting(key)));
    }
    out.push_str(COMMON);
    if settings.contains(&"length") {
        out.push_str(LENGTH_OF);
    }
    out.push_str(body);
    out
}

/// The built-in steps a starter step stands for, by name.
pub const REPLACED_BY_STARTER_STEPS: [&str; 4] = ["small_volumes", "rom_loss", "rom_dilution", "rom_ash_cutoff"];

/// The dataflow with today's built-in `small_volumes`, `rom_loss`, `rom_dilution` and `rom_ash_cutoff` replaced by
/// their starter Move steps, each where the built-in step was, on or off as it was, its settings its constants. The
/// names of the steps replaced, in order; none where the dataflow has none of them.
pub fn with_starter_steps(d: &mut Dataflow) -> Vec<String> {
    let mut replaced = Vec::new();
    for s in d.steps.iter_mut() {
        let Some((built_in, name, settings, body)) = STEPS.iter().find(|(b, ..)| *b == s.step && s.is_built_in()) else { continue };
        let source = script(s, settings, body);
        *s = DataflowStep { step: name.to_string(), on: s.on, settings: Default::default(), formula: None, table: None, allocation: Some(AllocationStep { script: source }) };
        replaced.push(built_in.to_string());
    }
    replaced
}

/// A project as it opens (decision 0115, 5c-1; the Steps plan's 5c decisions 2 to 4): every dataflow naming a built-in
/// step the starter steps replace has them put in its place, and every dataflow's add-ons are folded into it as its own
/// steps, where a run put them (before `final`, table scripts last), so a table's steps are one list. A table whose
/// setup lists add-ons of its own has them folded into the dataflow it owns. Done as the file is read, at the same
/// revisions, so nothing is out of date for it: the numbers are the same (5b). Gives back what it did, a line each, counts
/// and names of no client's data. A dataflow whose add-ons won't fold (a step named twice, no `final`) is left as it was
/// and said: a run still puts its add-ons in.
pub fn one_list_on_open(objects: &mut [Object]) -> Vec<String> {
    let mut said = Vec::new();
    let mut converted = 0;
    for o in objects.iter_mut() {
        if let Body::Dataflow(d) = &o.body {
            let mut c = (**d).clone();
            if !with_starter_steps(&mut c).is_empty() {
                o.body = Body::Dataflow(Arc::new(c));
                converted += 1;
            }
        }
    }
    if converted > 0 {
        said.push(format!("{converted} dataflow{}: the built-in small volumes, loss, dilution and ROM ash cut-off steps are starter steps now, the same numbers, each a script to read and edit", if converted == 1 { "" } else { "s" }));
    }
    // Which add-ons each main dataflow folds in: its own, or those of the table that owns it, where its setup lists some.
    let flows: BTreeMap<ObjectId, (String, Arc<Dataflow>)> = objects
        .iter()
        .filter_map(|o| match &o.body {
            Body::Dataflow(d) => Some((o.id, (o.name.clone(), d.clone()))),
            _ => None,
        })
        .collect();
    let mut fold: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
    for (id, (_, d)) in &flows {
        if !d.add_ons.is_empty() && !d.add_on && !d.rows {
            fold.insert(*id, d.add_ons.clone());
        }
    }
    let mut tables_folded: Vec<ObjectId> = Vec::new();
    for o in objects.iter() {
        let Body::Table(t) = &o.body else { continue };
        let Some(setup) = &t.setup() else { continue };
        let Some(list) = &setup.add_ons else { continue };
        let owned = objects.iter().find(|x| x.id == setup.dataflow).is_some_and(|x| crate::recipe::owner_of(&x.attributes) == Some(o.id));
        if owned {
            fold.insert(setup.dataflow, list.clone());
            tables_folded.push(o.id);
        }
    }
    let (mut folded, mut left) = (0, 0);
    let mut done: Vec<ObjectId> = Vec::new();
    for (id, add_ons) in &fold {
        let Some((_, main)) = flows.get(id) else { continue };
        let pairs: Option<Vec<(&str, &Dataflow)>> = add_ons.iter().map(|a| flows.get(a).map(|(n, d)| (n.as_str(), d.as_ref()))).collect();
        match pairs.map(|p| main.with_add_ons(&p)) {
            Some(Ok(merged)) => {
                if let Some(o) = objects.iter_mut().find(|o| o.id == *id) {
                    o.body = Body::Dataflow(Arc::new(merged));
                }
                folded += 1;
                done.push(*id);
            }
            _ => left += 1,
        }
    }
    // The tables whose own add-ons were folded no longer list them.
    for o in objects.iter_mut() {
        if !tables_folded.contains(&o.id) {
            continue;
        }
        let Body::Table(t) = &o.body else { continue };
        if !t.reserves_step().is_some_and(|s| done.contains(&s.dataflow)) {
            continue;
        }
        let mut next = (**t).clone();
        if let Some(s) = next.reserves_step_mut() {
            s.add_ons = None;
        }
        o.body = Body::Table(Arc::new(next));
    }
    if folded > 0 {
        said.push(format!("{folded} dataflow{}: {} add-ons folded in as {} own steps, where a run put them", if folded == 1 { "" } else { "s" }, if folded == 1 { "its" } else { "their" }, if folded == 1 { "its" } else { "their" }));
    }
    if left > 0 {
        said.push(format!("{left} dataflow{}'s add-ons couldn't be folded in (a step named twice, or no final): a run still puts them in", if left == 1 { "" } else { "s" }));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AttrValue, Attributes, LayerId, RunId, Table, TableSetup};

    fn object(name: &str, attributes: Attributes, body: Body) -> Object {
        Object { id: ObjectId::new(), revision: 3, name: name.into(), layer: LayerId::new(), provenance: RunId::new(), attributes, body }
    }

    fn flow(steps: &[&str], add_ons: Vec<ObjectId>) -> Dataflow {
        Dataflow { steps: steps.iter().map(|s| DataflowStep::on(s)).collect(), add_ons, ..Dataflow::default() }
    }

    fn steps(o: &Object) -> Vec<String> {
        let Body::Dataflow(d) = &o.body else { panic!("a dataflow") };
        d.steps.iter().map(|s| s.step.clone()).collect()
    }

    /// A project saved before 0115 (5c-1): a main dataflow naming `rom_loss` and listing an add-on, and a table that owns
    /// a second dataflow and lists the add-on in its setup. Opened: the built-in step is the starter's `loss`, each
    /// add-on's step is the dataflow's own before `final`, nothing listed after, the revisions as they were.
    #[test]
    fn a_project_opens_with_one_list_of_steps() {
        let add_on = Dataflow { steps: vec![DataflowStep::allocation("haul_split", "def allocate(column, p):\n    pass\n")], add_on: true, ..Dataflow::default() };
        let a = object("Waste allocation", Attributes::new(), Body::Dataflow(Arc::new(add_on)));
        let main = object("Reserves", Attributes::new(), Body::Dataflow(Arc::new(flow(&["initialise", "rom_loss", "rom", "final"], vec![a.id]))));
        let mut owned_by = Attributes::new();
        let table_id = ObjectId::new();
        owned_by.insert(crate::recipe::OWNER.into(), AttrValue::Text(table_id.to_string()));
        let own = object("Reserves (Base)", owned_by, Body::Dataflow(Arc::new(flow(&["initialise", "rom", "final"], Vec::new()))));
        let setup: TableSetup = serde_json::from_value(serde_json::json!({ "dataflow": own.id, "add_ons": [a.id], "blocks": {} })).unwrap();
        let mut table = object("Base", Attributes::new(), Body::Table(Arc::new({ let mut t = Table::default(); t.set_setup(setup); t })));
        table.id = table_id;
        let mut objects = vec![a, main, own, table];
        let said = one_list_on_open(&mut objects);
        assert_eq!(steps(&objects[1]), ["initialise", "loss", "rom", "haul_split", "final"]);
        assert_eq!(steps(&objects[2]), ["initialise", "rom", "haul_split", "final"]);
        let Body::Dataflow(d) = &objects[1].body else { panic!() };
        assert!(d.add_ons.is_empty());
        let Body::Table(t) = &objects[3].body else { panic!() };
        assert_eq!(t.reserves_step().unwrap().add_ons, None);
        assert!(objects.iter().all(|o| o.revision == 3), "at the same revisions");
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with("1 dataflow: the built-in small volumes, loss, dilution and ROM ash cut-off steps are starter steps now"), "{said:?}");
        assert!(said[1].starts_with("2 dataflows: their add-ons folded in"), "{said:?}");
        // Opened again: nothing more to do.
        assert!(one_list_on_open(&mut objects).is_empty());
    }
}
