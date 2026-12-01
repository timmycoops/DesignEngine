//! The starter Move steps (decision 0115, workstream 5b): today's built-in `small_volumes`, `rom_loss`, `rom_dilution`
//! and `rom_ash_cutoff` written as Starlark a site can read and edit, each deciding what moves and how much from its
//! parameter rows and calling the engine's `move` to do the moving. They give every block's tonnes and qualities as the
//! built-in steps do (the Steps plan's decision 8); `with_starter_steps` puts them in a dataflow in place of those.
//! Where a built-in step quietly took what was there, a step here says so in its own code, `min(wanted, there)`.

use zd_core::{AllocationStep, Dataflow, DataflowStep};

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
