//! The results table a run makes: what the columns wrote, by leaf, with the schedule, balance, ratio and audit columns.

use super::*;

/// Coal folders where some leaves hold a volume and no tonnes, though others of the folder have tonnes: each with how
/// many of its leaves with coal, and their volume (m³). A total of tonnes leaves those leaves out, and so does every
/// ratio on it, while their volume and their waste stay in.
pub(super) fn coal_without_tonnes(columns: &[TableColumn]) -> Vec<(String, usize, usize, f64)> {
    let numbers = |name: &str| columns.iter().find(|c| c.name == name).and_then(|c| match &c.values {
        zd_core::ColumnValues::Number(v) => Some(v),
        _ => None,
    });
    let mut found = Vec::new();
    for c in columns {
        let Some(folder) = c.name.strip_suffix("\\volume").filter(|f| coal_folder(f) && !f.starts_with("Summary\\")) else { continue };
        let (Some(volume), Some(tonnes)) = (numbers(&c.name), numbers(&format!("{folder}\\tonnes"))) else { continue };
        let with_coal = volume.iter().filter(|v| v.is_some_and(|v| v > 0.0)).count();
        let short: Vec<f64> = volume.iter().zip(tonnes).filter_map(|(v, t)| v.filter(|v| *v > 0.0 && t.is_none())).collect();
        if !short.is_empty() {
            found.push((folder.to_string(), short.len(), with_coal, short.iter().sum()));
        }
    }
    found
}

/// A case's table, and what it must say of its tonnes: coal with a volume and none, and a ROM stage whose tonnes are by
/// the in situ density.
pub(super) fn table_of(prepared: &Prepared, ran: &[&Ran], when: &str, left_out: &str) -> (Table, Vec<String>) {
    let fields = prepared.fields.list();
    // The leaves in the order they were first written, and what each holds.
    // A leaf: its key (case and level values), each folder's pieces' values, and its words by column.
    // And what formulas placed on it by schedule field (Waste allocation plan, decision 5).
    type Leaf = (Vec<String>, BTreeMap<String, Vec<Vec<f64>>>, BTreeMap<String, String>, BTreeMap<String, f64>, BTreeMap<usize, f64>);
    let mut leaves: Vec<Leaf> = Vec::new();
    let mut at: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    let mut folders: Vec<String> = Vec::new();
    let mut text_columns: Vec<String> = Vec::new();
    for r in ran {
        for piece in &r.rows {
            let mut key = vec![r.key.case.clone()];
            key.extend(r.key.path.iter().cloned());
            key.extend(piece.leaf.iter().cloned());
            let i = *at.entry(key.clone()).or_insert_with(|| {
                leaves.push((key, BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new()));
                leaves.len() - 1
            });
            if !folders.contains(&piece.folder) {
                folders.push(piece.folder.clone());
            }
            leaves[i].1.entry(piece.folder.clone()).or_default().push(piece.values.clone());
            for (column, word) in &piece.texts {
                if !text_columns.contains(column) {
                    text_columns.push(column.clone());
                }
                let held = leaves[i].2.entry(column.clone()).or_default();
                if held.is_empty() {
                    *held = word.clone();
                } else if !held.split("; ").any(|w| w == word) {
                    held.push_str("; ");
                    held.push_str(word);
                }
            }
        }
        // What moved between coal and waste, on the leaves of the units it moved (decision 0086).
        let v = prepared.fields.volume();
        for piece in &r.moves {
            let mut key = vec![r.key.case.clone()];
            key.extend(r.key.path.iter().cloned());
            key.extend(piece.leaf.iter().cloned());
            let i = *at.entry(key.clone()).or_insert_with(|| {
                leaves.push((key, BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new()));
                leaves.len() - 1
            });
            *leaves[i].3.entry(piece.folder.clone()).or_default() += piece.values[v];
        }
        for p in &r.placed {
            let mut key = vec![r.key.case.clone()];
            key.extend(r.key.path.iter().cloned());
            key.extend(p.leaf.iter().cloned());
            let i = *at.entry(key.clone()).or_insert_with(|| {
                leaves.push((key, BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new()));
                leaves.len() - 1
            });
            *leaves[i].4.entry(p.field).or_default() += p.value;
        }
    }
    let mut columns = vec![TableColumn::text("case", leaves.iter().map(|l| Some(l.0[0].clone())).collect())];
    for (n, level) in prepared.upper.iter().chain(&prepared.lower).enumerate() {
        columns.push(TableColumn::text(level, leaves.iter().map(|l| Some(l.0[n + 1].clone()).filter(|v| !v.is_empty())).collect()));
    }
    let setting = |key: &str| prepared.steps.iter().find(|(n, _, _)| n == "in_situ").map_or(key.to_string(), |(_, _, s)| s.setting(key).to_string());
    let field = |key: &str| fields.iter().position(|f| f.name == setting(key));
    let v = prepared.fields.volume();
    // ROM stages written by the in situ density, having a ROM density field no leaf holds a value of.
    let mut by_in_situ: Vec<&str> = Vec::new();
    for folder in &folders {
        // Each leaf's pieces in this folder, added up by the fields' rules.
        let added: Vec<Option<Vec<f64>>> = leaves
            .iter()
            .map(|l| {
                l.1.get(folder).map(|pieces| {
                    let refs: Vec<&[f64]> = pieces.iter().map(Vec::as_slice).collect();
                    zd_reserves::add_up_values(&prepared.fields, &refs)
                })
            })
            .collect();
        let value = |f: usize| added.iter().map(|a| a.as_ref().map(|a| a[f]).filter(|x| x.is_finite())).collect::<Vec<_>>();
        let mut push = |column: TableColumn| {
            if let zd_core::ColumnValues::Number(values) = &column.values
                && values.iter().any(Option::is_some)
            {
                columns.push(column);
            }
        };
        // ROM and Scheduled waste keep what waste has (decision 0086): no qualities or moistures, which are coal's.
        let waste_out = folder == "ROM\\Waste" || folder == "Scheduled\\Waste";
        for (i, f) in fields.iter().enumerate() {
            if waste_out && matches!(f.kind, FieldKind::Quality | FieldKind::Moisture | FieldKind::MoistureFactor) {
                continue;
            }
            // A schedule field is written under Scheduled only, by its own name (Waste allocation plan, decision 5).
            if zd_core::is_schedule_field(&f.name) {
                continue;
            }
            // A thickness adds down a column and an area is a column's largest; across leaves neither adds up, so a
            // summary shows neither.
            // So is a block's dip (decision 0086): the Reserves table tab adds these up by block.
            let across = if matches!(f.kind, FieldKind::Thickness | FieldKind::Area | FieldKind::Length) || f.name == "dip" { None } else { Some(f.add_up.clone()) };
            push(TableColumn { name: format!("{folder}\\{}", f.name), unit: unit_of_field(f).to_string(), rule: across.map(Into::into), basis: None, kind: zd_core::ColumnKind::Written, values: zd_core::ColumnValues::Number(value(i)) });
        }
        let tonnes = |d: usize| added.iter().map(|a| a.as_ref().map(|a| a[v] * a[d]).filter(|x| x.is_finite())).collect::<Vec<_>>();
        let named = |n: &str| format!("{folder}\\{n}");
        // ROM, Scheduled and clean coal on the ROM basis: tonnes by the ROM density, qualities × (1 − Mrom) ÷ (1 − Mad).
        let rom_basis = ["ROM", "Scheduled"].iter().any(|top| folder.starts_with(&format!("{top}\\")));
        if let (true, Some(rd), Some(rd_rom)) = (rom_basis, field("rd"), field("rd_rom"))
            && added.iter().flatten().any(|a| a[rd_rom].is_finite())
        {
            push(TableColumn::adding(&named("tonnes"), "t", AddUp::Sum, tonnes(rd_rom)));
            push(TableColumn::adding(&named("tonnes_ad"), "t", AddUp::Sum, tonnes(field(super::super::TONNES_AD_PER_M3).unwrap_or(rd))));
            if let (false, Some(mad), Some(mrom)) = (waste_out, field("mad"), field("mrom")) {
                for (q, f) in fields.iter().enumerate().filter(|(_, f)| f.kind == FieldKind::Quality) {
                    let values = added.iter().map(|a| a.as_ref().map(|a| a[q] * (1.0 - a[mrom] / 100.0) / (1.0 - a[mad] / 100.0)).filter(|x| x.is_finite())).collect();
                    push(TableColumn::adding(&named(&format!("{}_rom", f.name)), "", AddUp::Mass { density: named(&setting("rd_rom")) }, values));
                }
            }
            continue;
        }
        if rom_basis && coal_folder(folder) && field("rd_rom").is_some() && field("rd_is").is_some_and(|d| added.iter().flatten().any(|a| a[d].is_finite())) {
            by_in_situ.push(folder);
        }
        match (field("rd"), field("rd_is")) {
            (Some(rd), Some(rd_is)) if added.iter().flatten().any(|a| a[rd_is].is_finite()) => {
                push(TableColumn::adding(&named("tonnes"), "t", AddUp::Sum, tonnes(rd_is)));
                push(TableColumn::adding(&named("tonnes_ad"), "t", AddUp::Sum, tonnes(field(super::super::TONNES_AD_PER_M3).unwrap_or(rd))));
                if let (Some(mad), Some(mis)) = (field("mad"), field("mis")) {
                    for (q, f) in fields.iter().enumerate().filter(|(_, f)| f.kind == FieldKind::Quality) {
                        let values = added.iter().map(|a| a.as_ref().map(|a| a[q] * (1.0 - a[mis] / 100.0) / (1.0 - a[mad] / 100.0)).filter(|x| x.is_finite())).collect();
                        push(TableColumn::adding(&named(&format!("{}_is", f.name)), "", AddUp::Mass { density: named(&setting("rd_is")) }, values));
                    }
                }
            }
            _ => {
                if let Some(d) = fields.iter().position(|f| f.kind == FieldKind::Density) {
                    push(TableColumn::adding(&named("tonnes"), "t", AddUp::Sum, tonnes(d)));
                }
            }
        }
    }
    columns.extend(schedule_columns(prepared, &leaves.iter().map(|l| (&l.1, &l.4)).collect::<Vec<_>>()));
    for column in &text_columns {
        columns.push(TableColumn::text(column, leaves.iter().map(|l| l.2.get(column).cloned().filter(|w| !w.is_empty())).collect()));
    }
    if ran.iter().any(|r| r.finalised) {
        let moved: Vec<&BTreeMap<String, f64>> = leaves.iter().map(|l| &l.3).collect();
        let written: Vec<&BTreeMap<String, Vec<Vec<f64>>>> = leaves.iter().map(|l| &l.1).collect();
        columns.extend(balance_columns(&written, &moved, v));
    }
    columns.extend(ratio_columns(&columns));
    let mut audit = vec![("run", when.to_string()), ("dataflow", prepared.audit_dataflow.clone()), ("parameters", prepared.audit_tables.clone())];
    // Read from a table, not solids (decision 12 of 0099): its volumes are imported, not of record.
    if let Some(from) = &prepared.imported_from {
        audit.push(("input", format!("imported from {from}: volumes not of record")));
    }
    // What the run left out stays with its table: the run's notes aren't there when the table is read later.
    if !left_out.is_empty() {
        audit.push(("left out", left_out.to_string()));
    }
    let mut tonnes_said = Vec::new();
    let none = coal_without_tonnes(&columns);
    if !none.is_empty() {
        let each: Vec<String> = none.iter().map(|(folder, n, of, volume)| format!("{folder} {n} of {of} lea{} ({volume:.1} m3)", if *of == 1 { "f" } else { "ves" })).collect();
        tonnes_said.push(format!("coal with a volume and no tonnes, having no density there: {}; totals of tonnes and the ratios on them leave it out", each.join(", ")));
    }
    if !by_in_situ.is_empty() {
        tonnes_said.push(format!("no leaf has a {}, so tonnes are by the in situ density in {}", setting("rd_rom"), by_in_situ.join(", ")));
    }
    if !tonnes_said.is_empty() {
        audit.push(("tonnes", tonnes_said.join("; ")));
    }
    for (name, words) in audit {
        columns.push(TableColumn::text(&format!("Summary\\Audit\\{name}"), leaves.iter().map(|_| Some(words.clone()).filter(|w| !w.is_empty())).collect()));
    }
    // The moves its steps made, and where its material ended (decision 0115), kept on the table.
    let moves = ran.iter().flat_map(|r| r.step_moves.iter().cloned()).collect();
    let ends = ran.iter().map(|r| (column_words(&r.key), r.ends.clone())).collect();
    (Table { columns, calculated: Vec::new(), objects: false, moves, ends, ..Default::default() }, tonnes_said)
}

/// The schedule fields' columns (Waste allocation plan, decision 5): each field named with a folder written once, as
/// `Scheduled\<its name>` (`Scheduled\Waste\Dragline\Prime Volume`), a leaf's Scheduled pieces, coal and waste, added up
/// by the field's rule, with what formulas placed onto the leaf added in. A leaf with nothing scheduled and nothing placed
/// has none; a field no leaf has a value for has no column.
pub(super) fn schedule_columns(prepared: &Prepared, leaves: &[(&Folders, &BTreeMap<usize, f64>)]) -> Vec<TableColumn> {
    let fields = prepared.fields.list();
    let mut columns = Vec::new();
    for (i, f) in fields.iter().enumerate().filter(|(_, f)| zd_core::is_schedule_field(&f.name)) {
        let values: Vec<Option<f64>> = leaves
            .iter()
            .map(|(folders, placed)| {
                let pieces: Vec<&[f64]> = folders.iter().filter(|(folder, _)| folder.starts_with("Scheduled\\")).flat_map(|(_, p)| p.iter().map(Vec::as_slice)).collect();
                let own = (!pieces.is_empty()).then(|| zd_reserves::add_up_values(&prepared.fields, &pieces)[i]).filter(|x| x.is_finite());
                match (own, placed.get(&i)) {
                    (Some(x), Some(p)) => Some(x + p),
                    (None, Some(p)) => Some(*p),
                    (own, None) => own,
                }
            })
            .collect();
        if values.iter().any(Option::is_some) {
            columns.push(TableColumn { name: format!("Scheduled\\{}", f.name), unit: unit_of_schedule_field(f).to_string(), rule: Some((&f.add_up).into()), basis: None, kind: zd_core::ColumnKind::Written, values: zd_core::ColumnValues::Number(values) });
        }
    }
    columns
}

/// A schedule field's unit in the table: its kind's, or for a field of no kind of its own (`other`), what its last name
/// says, as Spry's sections name them: a volume in m³, a thickness in m, tonnes in t.
pub(super) fn unit_of_schedule_field(f: &zd_reserves::Field) -> &'static str {
    let last = f.name.rsplit('\\').next().unwrap_or_default().to_ascii_lowercase();
    match unit_of_field(f) {
        "" if last.contains("volume") => "m3",
        "" if last.contains("thickness") => "m",
        "" if last.contains("tonnes") => "t",
        unit => unit,
    }
}

/// The table's balance (decision 0086): coal, waste and the two together, each with its volume at every stage, what
/// moved between them and in from or out of the model, and each stage's check against the one before, which is zero for
/// every block. A leaf can be off where material moves between seams; read at the block and above.
pub(super) fn balance_columns(written: &[&BTreeMap<String, Vec<Vec<f64>>>], moved: &[&BTreeMap<String, f64>], v: usize) -> Vec<TableColumn> {
    let n = written.len();
    // A stage's volume on each leaf: its coal folder, or every other material's (waste, partings) together.
    let stage = |top: &str, coal: bool| -> Vec<f64> {
        written
            .iter()
            .map(|folders| {
                folders
                    .iter()
                    .filter(|(f, _)| f.split_once('\\').is_some_and(|(t, m)| t == top && !m.contains('\\') && (m == "Coal") == coal && m != "Clean coal"))
                    .flat_map(|(_, pieces)| pieces.iter().map(|p| p[v]))
                    .sum()
            })
            .collect()
    };
    let moves = |what: &str| -> Vec<f64> { moved.iter().map(|m| m.get(what).copied().unwrap_or(0.0)).collect() };
    // A dataflow with no in situ step writes no Insitu: ROM is checked against what came in less small volumes.
    let has_insitu = written.iter().any(|folders| folders.keys().any(|f| f.starts_with("Insitu\\")));
    let (to_waste, to_coal, from_outside, not_mined) = (moves("to_waste"), moves("to_coal"), moves("from_outside"), moves("not_mined"));
    let zero = vec![0.0; n];
    let mut columns = Vec::new();
    for part in ["Coal", "Waste", "Total"] {
        let of = |top: &str| -> Vec<f64> {
            match part {
                "Coal" => stage(top, true),
                "Waste" => stage(top, false),
                _ => stage(top, true).iter().zip(stage(top, false)).map(|(a, b)| a + b).collect(),
            }
        };
        let (imported, small, rom, scheduled) = (of("Imported"), of("Small volume"), of("ROM"), of("Scheduled"));
        let insitu: Vec<f64> = if has_insitu { of("Insitu") } else { (0..n).map(|i| imported[i] - small[i]).collect() };
        // Coal sends to waste and takes to coal; waste the other way; the total only gains from outside and loses what
        // isn't mined.
        let (sign_waste, sign_coal, outside, unmined) = match part {
            "Coal" => (-1.0, 1.0, &from_outside, &zero),
            "Waste" => (1.0, -1.0, &zero, &not_mined),
            _ => (0.0, 0.0, &from_outside, &not_mined),
        };
        let unaccounted_insitu: Vec<f64> = (0..n).map(|i| imported[i] - small[i] - insitu[i]).collect();
        let unaccounted_rom: Vec<f64> = (0..n).map(|i| insitu[i] + sign_waste * to_waste[i] + sign_coal * to_coal[i] + outside[i] - unmined[i] - rom[i]).collect();
        let unaccounted_scheduled: Vec<f64> = (0..n).map(|i| rom[i] - scheduled[i]).collect();
        let shown = |x: &[f64]| x.iter().map(|&x| (x != 0.0).then_some(x)).collect::<Vec<_>>();
        let always = |x: &[f64]| x.iter().map(|&x| Some(x)).collect::<Vec<_>>();
        let mut add = |name: &str, values: Vec<Option<f64>>| {
            if values.iter().any(Option::is_some) {
                columns.push(TableColumn::adding(&format!("Summary\\Balance\\{part}\\{name}"), "m3", AddUp::Sum, values));
            }
        };
        add("imported", shown(&imported));
        add("small_volume", shown(&small));
        if has_insitu {
            add("insitu", shown(&insitu));
        }
        if part != "Total" {
            add("to_waste", shown(&to_waste));
            add("to_coal", shown(&to_coal));
        }
        add("from_outside", shown(outside));
        add("not_mined", shown(unmined));
        add("rom", shown(&rom));
        add("scheduled", shown(&scheduled));
        if has_insitu {
            add("unaccounted_insitu", always(&unaccounted_insitu));
        }
        add("unaccounted_rom", always(&unaccounted_rom));
        add("unaccounted_scheduled", always(&unaccounted_scheduled));
    }
    columns
}

/// The table's ratios (decision 0086), each a ratio of sums so it adds up right: the strip ratio in ROM (ROM waste bcm
/// per ROM coal tonne) and in situ, and the clean coal yield (ROM clean coal tonnes per ROM coal tonne), with the sums
/// they're made of beside them.
pub(super) fn ratio_columns(columns: &[TableColumn]) -> Vec<TableColumn> {
    let numbers = |name: &str| columns.iter().find(|c| c.name == name).and_then(|c| match &c.values {
        zd_core::ColumnValues::Number(v) => Some(v.clone()),
        _ => None,
    });
    let mut out = Vec::new();
    let ratio = |out: &mut Vec<TableColumn>, name: &str, unit: &str, (of, of_name, of_unit): (&str, &str, &str), (per, per_name, per_unit): (&str, &str, &str)| {
        let (Some(top), Some(bottom)) = (numbers(of), numbers(per)) else { return };
        let at = |n: &str| format!("Summary\\Ratios\\{n}");
        for (n, u, values) in [(of_name, of_unit, &top), (per_name, per_unit, &bottom)] {
            if !out.iter().any(|c: &TableColumn| c.name == at(n)) {
                out.push(TableColumn::adding(&at(n), u, AddUp::Sum, values.clone()));
            }
        }
        let values = top.iter().zip(&bottom).map(|(a, b)| match (a, b) {
            (Some(a), Some(b)) if *b != 0.0 => Some(a / b),
            _ => None,
        });
        out.push(TableColumn::adding(&at(name), unit, AddUp::Ratio { of: of_name.into(), per: per_name.into() }, values.collect()));
    };
    ratio(&mut out, "strip_ratio", "bcm/t", ("ROM\\Waste\\volume", "rom_waste", "m3"), ("ROM\\Coal\\tonnes", "rom_coal", "t"));
    ratio(&mut out, "insitu_strip_ratio", "bcm/t", ("Insitu\\Waste\\volume", "insitu_waste", "m3"), ("Insitu\\Coal\\tonnes", "insitu_coal", "t"));
    ratio(&mut out, "clean_coal_yield", "t/t", ("ROM\\Clean coal\\tonnes", "clean_coal", "t"), ("ROM\\Coal\\tonnes", "rom_coal", "t"));
    out
}
