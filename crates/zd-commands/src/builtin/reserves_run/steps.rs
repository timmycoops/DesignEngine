//! The built-in steps, in Spry's order: initialise, in situ, join benches, working sections, ROM and the final step.

use super::*;

/// `initialise` (decision 0073, points 2 to 4): the stack order, benches top down; each unit's thickness and area
/// checked against `max_thickness` and `max_area` (said, never changed: they're the solid's); underburden below the last
/// coal where there's no waste there. Limits and defaults are the starter's `limits` formula now (decision 0077).
pub(super) fn initialise(run: &mut ColumnRun<'_>, step: &DataflowStep) -> Result<(), String> {
    run.column.sort();
    check_size(run, step);
    add_underburden(run, step);
    Ok(())
}

/// Thickness and area against their maximums, the blocks beyond named by check.
pub(super) fn check_size(run: &mut ColumnRun<'_>, step: &DataflowStep) {
    let fields = run.column.fields();
    let thickness = fields.thickness();
    let area = fields.list().iter().position(|f| f.kind == FieldKind::Area);
    for at in 0..run.column.len() {
        let u = &run.column.units()[at];
        if u.is_set_aside() {
            continue;
        }
        let over = |value: f64, column: &str| run.parameter(at, column).is_some_and(|max| value > max);
        let thick = over(u.value(thickness), step.setting("max_thickness"));
        let wide = area.is_some_and(|a| over(u.value(a), step.setting("max_area")));
        let name = run.name_of(at);
        if thick {
            run.said.name("thicker than max_thickness", &name);
        }
        if wide {
            run.said.name("wider than max_area", &name);
        }
    }
}

/// Where the column's last unit is coal, underburden below it (decision 0073, point 4): waste `underburden_thickness`
/// thick (10 m where no row gives one; 0 for none) over the column's largest block area, outside the model, its volume
/// kept out of the column's balance to its blocks.
pub(super) fn add_underburden(run: &mut ColumnRun<'_>, step: &DataflowStep) {
    let Some(last) = (0..run.column.len()).rev().find(|&at| !run.column.units()[at].is_set_aside()) else { return };
    if !is_coal(&run.column.units()[last]) {
        return;
    }
    let thickness = run.parameter(last, step.setting("underburden_thickness")).unwrap_or(UNDERBURDEN_THICKNESS);
    if thickness <= 0.0 {
        return;
    }
    let fields = run.column.fields();
    let area = fields.list().iter().position(|f| f.kind == FieldKind::Area).map(|a| run.column.units().iter().map(|u| u.value(a)).fold(0.0, f64::max)).filter(|a| *a > 0.0).unwrap_or(run.block_area);
    let mut attributes = run.attributes[run.column.units()[last].origin as usize].clone();
    attributes.insert("material".into(), AttrValue::Text("waste".into()));
    attributes.insert("horizon".into(), AttrValue::Text("underburden".into()));
    attributes.remove("seam");
    attributes.remove("bench");
    // Its values as a waste block's would be: its size, and the rest from its parameter rows.
    let values: Vec<f64> = run
        .dataflow
        .fields
        .iter()
        .enumerate()
        .map(|(i, f)| match f.field.kind {
            FieldKind::Volume => thickness * area,
            FieldKind::Thickness => thickness,
            FieldKind::Area => area,
            _ => match &f.source {
                FieldSource::Attribute { .. } => parameter(run.tables, &attributes, &f.field.name).unwrap_or(f64::NAN),
                FieldSource::Parameter { column } => parameter(run.tables, &attributes, column).unwrap_or(f64::NAN),
                _ if fields.is_summed(i) => 0.0,
                _ => f64::NAN,
            },
        })
        .collect();
    run.attributes.push(attributes);
    run.horizons.push("underburden".into());
    let stack = (run.horizons.len() - 1) as u32;
    let origin = Origin { object: OUT_OF_MODEL.into(), name: "underburden".into() };
    let volume = thickness * area;
    run.column.push_input(origin, stack, Labels::new("waste", ""), values).expect("the underburden's values are one a field");
    run.added_volume += volume;
    run.said.count("underburden added below the last coal, out of model".into(), volume);
}

/// What the walk sees: a coal ply, or a run of waste (discarded coal with it) between plies.
#[derive(Debug, Clone)]
pub(super) enum Item {
    Ply(usize),
    Waste(Vec<usize>),
}

/// `working_sections` (decision 0073, points 6 and 7), after the benches are joined, in Spry's order:
///
/// 1. coal set aside by hand (`discard` yes) or by its in situ ash over `insitu_ash_cutoff` is discarded: carried as
///    waste, and always a break;
/// 2. a run of waste between plies thicker than `min_parting` breaks the column into groups (the run's own setting,
///    else the larger of the plies' either side);
/// 3. within a group, top down, a section starts at its first ply; the next parting and the ply below it join it if that
///    ply's coal volume × `ws_strip_ratio` (the largest of the section's plies' and its own) covers the parting's volume,
///    bcm for bcm; otherwise the section closes and the next starts at that ply;
/// 4. a section counts if its thickness, partings in, exceeds `min_coal_thickness` (the largest of its plies'); the coal
///    of one that doesn't is thin loss, set aside, and its partings stay waste;
/// 5. a section is split where its plies' `ws_split` names change, the parting going with the ply above.
///
/// Sections are numbered top down with the waste between them, each coal section named by its roof and floor seams; a
/// parting in a section is parting dilution. Each section, thin ply and discarded ply is written at `sections`.
pub(super) fn working_sections(run: &mut ColumnRun<'_>, step: &DataflowStep) -> Result<(), String> {
    let fields = run.column.fields();
    let (thickness, volume) = (fields.thickness(), fields.volume());
    let active: Vec<usize> = (0..run.column.len()).filter(|&i| !run.column.units()[i].is_set_aside()).collect();

    // 1. Discarded coal: what the starter's `discard` formula marked (decision 0077, 7c), 1 by hand, 2 by its in situ
    // ash, any other number by a site's own formula. A dataflow with no `discarded` field discards nothing.
    if let Ok(discarded) = fields.at(step.setting("discarded")) {
        for &i in &active {
            let u = &run.column.units()[i];
            let mark = u.value(discarded);
            if !is_coal(u) || u.became.is_some() || mark.is_nan() || mark <= 0.0 {
                continue;
            }
            let detail = match mark {
                1.0 => "user specified",
                2.0 => "high in situ ash",
                _ => "by formula",
            };
            let (v, id) = (u.value(volume), u.id);
            run.column.label_became(i, Became { kind: BecameKind::Discarded, detail: detail.into() });
            run.said.count(format!("coal discarded, {detail}"), v);
            run.work(&[id], || Line::test("discarded", format!("{} {}", step.setting("discarded"), set(mark)), format!("{detail}: carried as waste, and a break")));
        }
    }

    // The plies and the waste between them, top down.
    let is_ply = |run: &ColumnRun<'_>, i: usize| {
        let u = &run.column.units()[i];
        is_coal(u) && u.became.is_none()
    };
    let mut items: Vec<Item> = Vec::new();
    for &i in &active {
        if is_ply(run, i) {
            // Plies one on another (a seam's benches not joined) meet with no parting: an empty one between them,
            // which never breaks a group and always joins by the strip ratio.
            if matches!(items.last(), Some(Item::Ply(_))) {
                items.push(Item::Waste(Vec::new()));
            }
            items.push(Item::Ply(i));
        } else if let Some(Item::Waste(w)) = items.last_mut() {
            w.push(i);
        } else {
            items.push(Item::Waste(vec![i]));
        }
    }
    let need = |run: &ColumnRun<'_>, i: usize, key: &str| -> Result<f64, String> {
        run.parameter(i, step.setting(key)).ok_or_else(|| format!("{} has no {} (no parameter row gives it)", run.name_of(i), step.setting(key)))
    };
    let sum = |run: &ColumnRun<'_>, units: &[usize], f: usize| units.iter().map(|&i| run.column.units()[i].value(f)).sum::<f64>();

    // 2. Groups of plies, split at thick partings and discarded coal.
    let mut groups: Vec<Vec<Item>> = Vec::new();
    let mut current: Vec<Item> = Vec::new();
    for (k, item) in items.iter().enumerate() {
        match item {
            Item::Ply(_) => current.push(item.clone()),
            Item::Waste(w) if w.is_empty() => current.push(item.clone()),
            Item::Waste(w) => {
                let between = matches!(items.get(k.wrapping_sub(1)), Some(Item::Ply(_))) && matches!(items.get(k + 1), Some(Item::Ply(_)));
                let discarded = w.iter().any(|&i| run.column.units()[i].became.as_ref().is_some_and(|b| b.kind == BecameKind::Discarded));
                // The parting's thickness against its limit, and whether the limit was its own row's.
                let mut tested: Option<(f64, f64, bool)> = None;
                let breaks = !between || discarded || {
                    let own = w.iter().filter_map(|&i| run.parameter(i, step.setting("min_parting"))).fold(f64::NAN, f64::max);
                    let limit = if own.is_nan() {
                        let (Item::Ply(above), Item::Ply(below)) = (&items[k - 1], &items[k + 1]) else { unreachable!("between plies") };
                        need(run, *above, "min_parting")?.max(need(run, *below, "min_parting")?)
                    } else {
                        own
                    };
                    let t = sum(run, w, thickness);
                    tested = Some((t, limit, !own.is_nan()));
                    t > limit
                };
                if between {
                    let then = if breaks { "a break: the plies either side start new groups" } else { "may join the plies either side, by the strip ratio" };
                    run.work(&run.ids(w), || match tested {
                        None => Line::test("parting", "holds discarded coal".into(), then),
                        Some((t, limit, own)) => {
                            let whose = if own { "its own row's" } else { "the larger of the plies' either side" };
                            Line::test("parting", format!("thickness {} m {} {} {} m ({whose})", set(t), if breaks { ">" } else { "≤" }, step.setting("min_parting"), set(limit)), then)
                        }
                    });
                }
                if breaks {
                    if !current.is_empty() {
                        groups.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(item.clone());
                }
            }
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }

    // 3. Within each group, sections top down by the strip ratio; 4. kept if thick enough; 5. split by name.
    let mut sections: Vec<Vec<usize>> = Vec::new();
    let mut thin: Vec<usize> = Vec::new();
    for group in groups {
        let mut formed: Vec<(Vec<usize>, Vec<usize>)> = Vec::new(); // (units, plies)
        let mut k = 0;
        while k < group.len() {
            let Item::Ply(first) = group[k] else { unreachable!("a group starts and ends with a ply") };
            let (mut units, mut plies) = (vec![first], vec![first]);
            let mut ratio = need(run, first, "ws_strip_ratio")?;
            k += 1;
            while k + 1 < group.len() {
                let (Item::Waste(parting), Item::Ply(ply)) = (&group[k], &group[k + 1]) else { unreachable!("plies and partings alternate") };
                let threshold = ratio.max(need(run, *ply, "ws_strip_ratio")?);
                let (ply_volume, parting_volume) = (run.column.units()[*ply].value(volume), sum(run, parting, volume));
                let joins = ply_volume * threshold >= parting_volume;
                let mut on = run.ids(parting);
                on.push(run.column.units()[*ply].id);
                // Plies one on another join with no test to say.
                run.work(if parting.is_empty() { &[] } else { &on }, || {
                    let ply_words = run.words_of(*ply);
                    let sum = format!(
                        "{ply_words} {} m³ × {} {} = {} m³ {} parting {} m³",
                        vol(ply_volume),
                        step.setting("ws_strip_ratio"),
                        set(threshold),
                        vol(ply_volume * threshold),
                        if joins { "≥" } else { "<" },
                        vol(parting_volume)
                    );
                    let then = if joins { format!("{ply_words} joins the section, with the parting") } else { format!("the section closes and the next starts at {ply_words}; the parting stays waste") };
                    Line::sum("strip ratio", sum, ply_volume * threshold, "m³").then(then)
                });
                if joins {
                    units.extend(parting);
                    units.push(*ply);
                    plies.push(*ply);
                    ratio = threshold;
                    k += 2;
                } else {
                    k += 1;
                    break;
                }
            }
            formed.push((units, plies));
        }
        for (units, plies) in formed {
            let mut minimum: f64 = 0.0;
            for &p in &plies {
                minimum = minimum.max(need(run, p, "min_coal_thickness")?);
            }
            let t = sum(run, &units, thickness);
            let kept = t > minimum;
            run.work(&run.ids(&units), || {
                let sum = format!("{} m, partings in, {} {} {} m", set(t), if kept { ">" } else { "≤" }, step.setting("min_coal_thickness"), set(minimum));
                Line::test("section thickness", sum, if kept { "a working section" } else { "thin loss: its coal set aside, its partings waste" })
            });
            if !kept {
                thin.extend(plies);
                continue;
            }
            // Forced splits: a new part where the plies' names change, each parting with the ply above.
            let name = |run: &ColumnRun<'_>, i: usize| run.parameter_word(i, step.setting("ws_split")).unwrap_or_default();
            let mut part: Vec<usize> = Vec::new();
            let mut last: Option<String> = None;
            for &i in &units {
                if is_ply(run, i) {
                    let n = name(run, i);
                    if let Some(l) = last.as_ref().filter(|l| **l != n) {
                        run.work(&run.ids(&[i]), || Line::test("forced split", format!("{} {l} → {n}", step.setting("ws_split")), "a new section starts at this ply; the partings above it go with the ply above"));
                        // The partings since the last ply go with the ply above.
                        sections.push(std::mem::take(&mut part));
                    }
                    last = Some(n);
                }
                part.push(i);
            }
            sections.push(part);
        }
    }

    // Labels: thin coal set aside, partings in sections are dilution, numbers top down.
    for &i in &thin {
        let v = run.column.units()[i].value(volume);
        run.column.label_became(i, Became { kind: BecameKind::ThinLoss, detail: "thin".into() });
        run.said.count("coal in no working section, thin loss".into(), v);
    }
    let section_of: BTreeMap<usize, usize> = sections.iter().enumerate().flat_map(|(s, units)| units.iter().map(move |&i| (i, s))).collect();
    let mut id = 0u32;
    let mut previous: Option<Option<usize>> = None;
    for &i in &active {
        if run.column.units()[i].is_set_aside() {
            continue;
        }
        let s = section_of.get(&i).copied();
        if previous != Some(s) {
            id += 1;
            previous = Some(s);
        }
        let name = match s {
            Some(s) => {
                let plies: Vec<usize> = sections[s].iter().copied().filter(|&p| is_ply(run, p)).collect();
                let seam = |p: usize| run.column.units()[p].in_situ.seam.clone();
                let (roof, floor) = (seam(plies[0]), seam(*plies.last().expect("a section has a ply")));
                if roof == floor { roof } else { format!("{roof}-{floor}") }
            }
            None => run.column.units()[i].in_situ.seam.clone(),
        };
        let coal = s.is_some();
        let parting = coal && !is_ply(run, i);
        run.work(&run.ids(&[i]), || {
            let line = Line::note("working section", format!("number {id}, {}, {name}", if coal { "coal" } else { "waste" }));
            if parting { line.then("a parting in a coal section: parting dilution") } else { line }
        });
        if parting {
            run.column.label_became(i, Became { kind: BecameKind::Dilution, detail: "parting".into() });
        }
        run.column.unit_mut(i).section = Some(Labels { material: if coal { "coal".into() } else { "waste".into() }, seam: name, id: Some(id) });
    }

    // The writes: each section's units under Working section, with its number and name; thin and discarded coal under
    // Loss, as Spry's Loss\Thin, Loss\Discarded and Loss\High Insitu Ash.
    for units in &sections {
        let v = sum(run, units, volume);
        run.said.count("coal formed into working sections".into(), v);
    }
    write_pieces(
        run,
        |u| match &u.became {
            Some(b) if b.kind == BecameKind::ThinLoss => Some("Loss\\Thin".into()),
            Some(b) if b.kind == BecameKind::Discarded && b.detail == "high in situ ash" => Some("Loss\\High insitu ash".into()),
            Some(b) if b.kind == BecameKind::Discarded => Some("Loss\\Discarded".into()),
            _ if u.section.as_ref().is_some_and(|s| s.material == "coal") => Some("Working section".into()),
            _ => None,
        },
        |u| match &u.section {
            Some(s) if s.material == "coal" => vec![("Working section\\id".into(), s.id.map_or(String::new(), |i| i.to_string())), ("Working section\\name".into(), s.seam.clone())],
            _ => Vec::new(),
        },
    );
    Ok(())
}

/// The column's working sections and the waste between them, top down, from the labels `working_sections` gave.
pub(super) fn sections_of(run: &ColumnRun<'_>) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for u in run.column.units() {
        if u.is_set_aside() {
            continue;
        }
        let Some(s) = &u.section else { continue };
        let id = s.id.unwrap_or(0);
        match out.last_mut() {
            Some(last) if last.id == id => last.units.push(u.id),
            _ => out.push(Section { id, coal: s.material == "coal", name: s.seam.clone(), units: vec![u.id] }),
        }
    }
    out
}

/// A section in a working's words: `section 2 coal A-B`.
pub(super) fn section_words(s: &Section) -> String {
    format!("section {} {} {}", s.id, if s.coal { "coal" } else { "waste" }, s.name).trim_end().to_string()
}

/// What a ROM section holds: the units sent to it, and its own units not sent elsewhere or set aside.
pub(super) fn rom_members(run: &ColumnRun<'_>, id: u32) -> Vec<usize> {
    (0..run.column.len())
        .filter(|&i| {
            let u = &run.column.units()[i];
            match &u.rom {
                Some(r) => r.id == Some(id),
                None => !u.is_set_aside() && u.section.as_ref().is_some_and(|s| s.id == Some(id) && s.material == "coal"),
            }
        })
        .collect()
}

/// The coal plies of a ROM coal section, top down: its coal in situ, nothing done to it.
pub(super) fn plies_of(run: &ColumnRun<'_>, s: &Section) -> Vec<usize> {
    s.units.iter().filter_map(|&id| run.column.position(id)).filter(|&at| {
        let u = &run.column.units()[at];
        is_coal(u) && u.became.is_none()
    }).collect()
}

pub(super) fn says_yes(run: &ColumnRun<'_>, at: usize, column: &str) -> bool {
    run.parameter_word(at, column).is_some_and(|t| matches!(t.to_lowercase().as_str(), "yes" | "y" | "true" | "1"))
}

/// `rom` (decision 0074, point 8): nothing built in since decision 0077 (7c, part 2). The starter's `rom_qualities`
/// formula, after it, gives dilution and partings their coal's moistures, aligns their air-dried moisture with the coal's
/// (qualities, RD and air-dried tonnes reworked, Spry's way), gives a negative quality the coal's and works every unit's
/// ROM density. The step stays as the stage those formulas follow.
pub(super) fn rom(_: &mut ColumnRun<'_>, _: &DataflowStep) -> Result<(), String> {
    Ok(())
}

/// Where a piece goes in the reserves table: onto the leaves of `onto`, a joined unit's benches by their in situ shares
/// (Spry's reinstated benches), its summed fields shared out, under `folder`, with the words of the unit `from` it is
/// (Waste allocation plan, decision 2) beside its numbers. A move between coal and waste (`to_coal`, a folder of no
/// parts) and a Summary folder take no words.
pub(super) fn place(run: &ColumnRun<'_>, values: &[f64], from: usize, onto: usize, folder: &str, texts: &[(String, String)]) -> Vec<Piece> {
    let fields = run.column.fields();
    let mut texts = texts.to_vec();
    if folder.contains('\\') && !folder.starts_with("Summary") {
        texts.extend(word_texts(&run.column.units()[from], folder));
    }
    let u = &run.column.units()[onto];
    let shares: Vec<(u32, f64)> = match u.joined {
        Some(j) => run.column.joins()[j as usize].benches.iter().map(|b| (b.origin, b.share)).collect(),
        None => vec![(u.origin, 1.0)],
    };
    shares
        .into_iter()
        .map(|(origin, share)| {
            let attributes = &run.attributes[origin as usize];
            let leaf = run.lower.iter().map(|l| attribute_ci(attributes, l).map(attribute_word).unwrap_or_default()).collect();
            let values = values.iter().enumerate().map(|(f, x)| if fields.is_summed(f) { x * share } else { *x }).collect();
            Piece { folder: folder.to_string(), unit: u.id, leaf, values, texts: texts.clone() }
        })
        .collect()
}

/// `final` (decision 0074, point 9). Every unit written where it ends, Spry's way:
///
/// - **ROM coal**, each section's: its coal and partings on their own leaves; roof dilution on its first ply's leaves and
///   floor dilution on its last's; edge and other dilution over its plies by their volumes; coal lost into it from the
///   section above on its first ply's, from below on its last's. A joined ply's benches take their pieces by their in situ
///   shares. Where the first ply's row says `aggregate_sections` yes, each piece carries the section's qualities.
/// - **ROM waste**: waste, discarded, thin and high ROM ash coal on their own leaves; roof, edge and other loss on the last
///   unit of the waste it went into, floor loss on its first; a loss into the underburden, which has no leaf, on its own.
/// - **Scheduled**, beside them: what a schedule takes, a copy of ROM until factors come between them.
/// - **ROM clean coal** (`ROM\Clean coal`, decision 0086): what's coal in situ and in ROM, each section's coal alone, its qualities the section's coal's where
///   aggregated.
/// - **Out of model**: underburden taken into ROM coal as dilution, under `Summary\Out of model`, on the leaves it's
///   written on; the underburden left is never written. Small volumes are never in ROM.
pub(super) fn final_step(run: &mut ColumnRun<'_>, step: &DataflowStep) -> Result<(), String> {
    let v = run.column.fields().volume();
    let qualities: Vec<usize> = run.column.fields().list().iter().enumerate().filter(|(_, f)| f.kind == FieldKind::Quality).map(|(i, _)| i).collect();
    let sections = sections_of(run);
    let mut pieces: Vec<Piece> = Vec::new();
    let mut moves: Vec<Piece> = Vec::new();
    let mut in_rom_coal = vec![false; run.column.len()];
    for s in sections.iter().filter(|s| s.coal) {
        let plies = plies_of(run, s);
        if plies.is_empty() {
            continue;
        }
        let members = rom_members(run, s.id);
        let aggregate = says_yes(run, plies[0], step.setting("aggregate_sections"));
        // Clean coal at its section's coal average, by tonnes (Spry's Aggregate WS Clean Coal), where the first ply's row
        // says `clean_coal_average` yes, or where the section's qualities are aggregated anyway.
        let clean_average = aggregate || says_yes(run, plies[0], step.setting("clean_coal_average"));
        let section_values = run.column.add_up(members.iter().copied());
        let clean_values = run.column.add_up(plies.iter().copied());
        let texts = vec![("ROM\\section".to_string(), s.name.clone())];
        let ply_volume: f64 = plies.iter().map(|&p| run.column.units()[p].value(v)).sum();
        if aggregate && !qualities.is_empty() {
            run.work(&run.ids(&members), || {
                let q: Vec<String> = qualities.iter().map(|&q| format!("{} {}", run.column.fields().list()[q].name, figure(section_values[q], 2))).collect();
                Line::note("section qualities", format!("{} yes: every piece of {} at the section's {}", step.setting("aggregate_sections"), section_words(s), q.join(", ")))
            });
        }
        for &m in &members {
            in_rom_coal[m] = true;
            let u = &run.column.units()[m];
            let mut values = u.values().to_vec();
            if aggregate {
                for &q in &qualities {
                    values[q] = section_values[q];
                }
            }
            let kind = u.became.as_ref().map(|b| (b.kind, b.detail.clone()));
            // Which plies it goes on, and in what shares.
            let onto: Vec<(usize, f64)> = match &kind {
                None => vec![(m, 1.0)],
                Some((BecameKind::Dilution, d)) if d == "parting" => vec![(m, 1.0)],
                Some((BecameKind::Dilution, d)) if d == "roof" => vec![(plies[0], 1.0)],
                Some((BecameKind::Dilution, d)) if d == "floor" => vec![(*plies.last().expect("plies"), 1.0)],
                Some((BecameKind::Loss, d)) if d == "floor" => vec![(plies[0], 1.0)],
                Some((BecameKind::Loss, _)) => vec![(*plies.last().expect("plies"), 1.0)],
                _ => plies.iter().map(|&p| (p, if ply_volume > 0.0 { run.column.units()[p].value(v) / ply_volume } else { 1.0 / plies.len() as f64 })).collect(),
            };
            let out_of_model = run.is_out_of_model(u);
            run.work(&[u.id], || {
                let whose = if out_of_model { "underburden, outside the model, " } else { "" };
                match onto.as_slice() {
                    [(p, _)] if *p == m => Line::sum("ROM coal", format!("{whose}{}", run.words_of(m)), u.value(v), "m³").then(format!("ROM\\Coal and Scheduled\\Coal, {} on its own leaves", section_words(s))),
                    [(p, _)] => Line::sum("ROM coal", format!("{whose}{}", run.words_of(m)), u.value(v), "m³").then(format!("ROM\\Coal and Scheduled\\Coal, {}, on {}'s leaves", section_words(s), run.words_of(*p))),
                    many => {
                        let shares: Vec<String> = many.iter().map(|(p, share)| format!("{} {} m³", run.words_of(*p), vol(u.value(v) * share))).collect();
                        Line::sum("ROM coal", format!("{whose}{}, shared over the plies by their volumes", run.words_of(m)), u.value(v), "m³").then(format!("ROM\\Coal and Scheduled\\Coal, {}: {}", section_words(s), shares.join(", ")))
                    }
                }
            });
            for &(p, share) in &onto {
                let scaled: Vec<f64> = values.iter().enumerate().map(|(f, x)| if run.column.fields().is_summed(f) { x * share } else { *x }).collect();
                pieces.extend(place(run, &scaled, m, p, "ROM\\Coal", &texts));
                pieces.extend(place(run, &scaled, m, p, "Scheduled\\Coal", &texts));
                if out_of_model {
                    pieces.extend(place(run, &scaled, m, p, "Summary\\Out of model", &[]));
                }
            }
            if out_of_model {
                run.said.count("underburden taken into ROM coal, out of model".into(), u.value(v));
            }
            // Waste ending in ROM coal moved to coal; the underburden came from outside the model (decision 0086). The
            // underburden has no record of its own (no seam, never written): what came in from outside is said on the
            // records it went into as ROM coal's rock, the lowest coal for floor dilution, so each record balances.
            if out_of_model {
                for &(p, share) in &onto {
                    let scaled: Vec<f64> = u.values().iter().enumerate().map(|(f, x)| if run.column.fields().is_summed(f) { x * share } else { *x }).collect();
                    moves.extend(place(run, &scaled, m, p, "from_outside", &[]));
                }
            } else if !is_coal(u) {
                moves.extend(place(run, u.values(), m, m, "to_coal", &[]));
            }
            if plies.contains(&m) {
                let mut clean = values.clone();
                if clean_average {
                    for &q in &qualities {
                        clean[q] = clean_values[q];
                    }
                }
                run.work(&[run.column.units()[m].id], || {
                    let at = if clean_average { format!(", at the section's coal average ({} or {} yes)", step.setting("clean_coal_average"), step.setting("aggregate_sections")) } else { String::new() };
                    Line::sum("clean coal", format!("{}{at}", run.words_of(m)), clean[v], "m³").then("ROM\\Clean coal")
                });
                pieces.extend(place(run, &clean, m, m, "ROM\\Clean coal", &texts));
            }
        }
    }
    // Model waste below the last coal isn't mined: it's taken as underburden, as Spry's Final Calculations take it, and
    // netted off the out-of-model volume (decision 0077, point 7): `Summary\Out of model` is the underburden taken into
    // ROM coal less this.
    let last_coal = (0..run.column.len()).rev().find(|&i| {
        let u = &run.column.units()[i];
        is_coal(u) && !run.is_out_of_model(u)
    });
    // ROM waste: everything else in the model but small volumes.
    for (i, &taken) in in_rom_coal.iter().enumerate() {
        let u = &run.column.units()[i];
        if taken {
            continue;
        }
        if run.is_out_of_model(u) || u.became.as_ref().is_some_and(|b| b.kind == BecameKind::SmallVolume) {
            let why = if run.is_out_of_model(u) { "the underburden left, outside the model" } else { "a small volume" };
            run.work(&[u.id], || Line::test("ROM", format!("{}: {why}", run.words_of(i)), "never written in ROM"));
            continue;
        }
        if last_coal.is_some_and(|c| i > c) && !is_coal(u) {
            let summed: Vec<f64> = u.values().iter().enumerate().map(|(f, x)| if run.column.fields().is_summed(f) { -x } else { *x }).collect();
            run.work(&[u.id], || Line::sum("out of model", format!("{}, model waste below the last coal", run.words_of(i)), -u.value(v), "m³").then("not mined: taken as underburden, netted off Summary\\Out of model"));
            moves.extend(place(run, u.values(), i, i, "not_mined", &[]));
            pieces.extend(place(run, &summed, i, i, "Summary\\Out of model", &[]));
            run.said.count("model waste below the last coal taken as underburden, out of model".into(), u.value(v));
            continue;
        }
        let onto = match (&u.became, &u.rom) {
            (Some(b), Some(r)) if b.kind == BecameKind::Loss => {
                let target = sections.iter().find(|s| Some(s.id) == r.id && !s.coal);
                let at = target.and_then(|t| if b.detail == "floor" { t.units.first() } else { t.units.last() }).and_then(|&id| run.column.position(id));
                // A loss into the underburden, outside the model, has no leaf there: it's written on its own.
                at.filter(|&at| !run.is_out_of_model(&run.column.units()[at])).unwrap_or(i)
            }
            _ => i,
        };
        run.work(&[u.id], || {
            let then = if onto == i { "ROM\\Waste and Scheduled\\Waste, on its own leaves".to_string() } else { format!("ROM\\Waste and Scheduled\\Waste, on {}'s leaves, the waste it was lost into", run.words_of(onto)) };
            Line::sum("ROM waste", run.words_of(i), u.value(v), "m³").then(then)
        });
        // Coal ending in ROM waste moved to waste: losses, thin and high ROM ash coal, discarded coal (decision 0086).
        if is_coal(u) {
            moves.extend(place(run, u.values(), i, i, "to_waste", &[]));
        }
        let values = u.values().to_vec();
        pieces.extend(place(run, &values, i, onto, "ROM\\Waste", &[]));
        pieces.extend(place(run, &values, i, onto, "Scheduled\\Waste", &[]));
    }
    land_placements(run, &pieces);
    run.rows.extend(pieces);
    run.moves.extend(moves);
    run.finalised = true;
    Ok(())
}

/// `join_benches`: each horizon's benches joined into one unit, each bench's in situ share of its volume kept.
pub(super) fn join_benches(run: &mut ColumnRun<'_>, _: &DataflowStep) -> Result<(), String> {
    let before: Vec<UnitId> = run.column.units().iter().map(|u| u.id).collect();
    // Each bench as it comes in, by the block it came from: whose lines a join's working goes on.
    let mut benches: BTreeMap<u32, UnitId> = BTreeMap::new();
    for u in run.column.units().iter().filter(|u| u.bench.is_some() && u.became.is_none() && u.joined.is_none()) {
        benches.entry(u.origin).or_insert(u.id);
    }
    run.column.join_benches();
    work_joins(run, &before, &benches);
    Ok(())
}

/// The joins' workings (decision 0082, workstream 4): each bench's volume and the joined unit's, with each bench's in situ
/// share, on the benches and the unit they made.
pub(super) fn work_joins(run: &ColumnRun<'_>, before: &[UnitId], benches: &BTreeMap<u32, UnitId>) {
    if run.workings.is_none() {
        return;
    }
    let v = run.column.fields().volume();
    for u in run.column.units() {
        let Some(j) = u.joined else { continue };
        if before.contains(&u.id) {
            continue;
        }
        let join = &run.column.joins()[j as usize];
        let horizon = &run.horizons[u.stack as usize];
        let ids: Vec<UnitId> = join.benches.iter().filter_map(|b| benches.get(&b.origin).copied()).chain([u.id]).collect();
        run.work(&ids, || {
            let parts: Vec<String> = join.benches.iter().map(|b| format!("bench {} {} m³", b.bench.label, vol(b.values[v]))).collect();
            let shares: Vec<String> = join.benches.iter().map(|b| format!("{} {}", b.bench.label, figure(b.share, 4))).collect();
            Line::sum("join", format!("{horizon} {}", parts.join(" + ")), u.value(v), "m³").then(format!("one unit, {horizon} ({} benches), each bench's in situ share kept to write it back: {}", join.benches.len(), shares.join(", ")))
        });
    }
}

/// `in_situ` (decision 0073, point 5): each horizon's units put back on their benches and written, a row a horizon and
/// bench; units set aside and the underburden, outside the model, left out. The densities it writes with are the
/// starter's `densities` formula's now (decision 0077): a coal unit that reaches it with none stops its block, said. A
/// dataflow with no in situ density is written on its RD's own basis, as before.
pub(super) fn in_situ(run: &mut ColumnRun<'_>, step: &DataflowStep) -> Result<(), String> {
    if let Ok(rd_is) = run.column.fields().at(step.setting("rd_is")) {
        for i in 0..run.column.len() {
            let u = &run.column.units()[i];
            if !u.is_set_aside() && is_coal(u) && !u.value(rd_is).is_finite() {
                return Err(format!("{} is coal with no {}: no step worked it (the starter's densities formula does)", run.name_of(i), step.setting("rd_is")));
            }
        }
    }
    work_in_situ(run, step);
    write_pieces(run, |u| (!u.is_set_aside()).then(|| "Insitu".into()), |_| Vec::new());
    Ok(())
}

/// The in situ step's workings (decision 0082, workstream 4): each unit's volume and, where the dataflow has an in situ
/// density, its in situ tonnes, and where it's written; a unit set aside or outside the model isn't written, said.
pub(super) fn work_in_situ(run: &ColumnRun<'_>, step: &DataflowStep) {
    if run.workings.is_none() {
        return;
    }
    let fields = run.column.fields();
    let v = fields.volume();
    let rd_is = fields.at(step.setting("rd_is")).ok();
    for (at, u) in run.column.units().iter().enumerate() {
        run.work(&[u.id], || {
            if run.is_out_of_model(u) {
                return Line::test("in situ", format!("{}: the underburden, outside the model", run.words_of(at)), "not written");
            }
            if let Some(b) = u.became.as_ref().filter(|_| u.is_set_aside()) {
                return Line::test("in situ", format!("{}: set aside, {}", run.words_of(at), format!("{:?}", b.kind).to_lowercase()), "not written in situ");
            }
            let folder = format!("Insitu\\{}", title(&u.in_situ.material));
            let then = match u.joined {
                Some(j) => format!("{folder}, on its {} benches by their in situ shares", run.column.joins()[j as usize].benches.len()),
                None => folder,
            };
            match rd_is.map(|d| u.value(d)).filter(|d| d.is_finite()) {
                Some(d) => Line::sum("in situ tonnes", format!("{} {} m³ × {} {} t/m³", run.words_of(at), vol(u.value(v)), step.setting("rd_is"), set(d)), u.value(v) * d, "t").then(then),
                None => Line::sum("in situ", run.words_of(at), u.value(v), "m³").then(then),
            }
        });
    }
}

/// Writes each unit `folder` names a folder for (decision 0074): a piece a bench it holds, a joined unit's summed fields
/// shared out by its benches' in situ shares, each on the leaf of the block it came from, under `folder\Material` (the
/// unit's material from the seam stack), or the folder as named where it already ends in a material or kind. The
/// underburden, outside the model, is never written.
pub(super) fn write_pieces(run: &mut ColumnRun<'_>, folder: impl Fn(&Unit) -> Option<String>, texts: impl Fn(&Unit) -> Vec<(String, String)>) {
    let fields = run.column.fields();
    let summed: Vec<bool> = (0..fields.len()).map(|f| fields.is_summed(f)).collect();
    let mut pieces = Vec::new();
    for u in run.column.units() {
        if run.is_out_of_model(u) {
            continue;
        }
        let Some(top) = folder(u) else { continue };
        // A folder of its own (Loss\Thin) as named; a stage gets the material below it.
        let folder = if top.contains('\\') { top } else { format!("{top}\\{}", title(&u.in_situ.material)) };
        let mut texts = texts(u);
        texts.extend(word_texts(u, &folder));
        let shares: Vec<(u32, f64)> = match u.joined {
            Some(j) => run.column.joins()[j as usize].benches.iter().map(|b| (b.origin, b.share)).collect(),
            None => vec![(u.origin, 1.0)],
        };
        for (origin, share) in shares {
            let values = u.values().iter().zip(&summed).map(|(v, s)| if *s { v * share } else { *v }).collect();
            let attributes = &run.attributes[origin as usize];
            let leaf = run.lower.iter().map(|l| attribute_ci(attributes, l).map(attribute_word).unwrap_or_default()).collect();
            pieces.push(Piece { folder: folder.clone(), unit: u.id, leaf, values, texts: texts.clone() });
        }
    }
    run.rows.extend(pieces);
}
