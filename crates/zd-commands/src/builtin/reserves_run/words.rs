//! How a run says a number, a unit, a column and a move.

use super::*;

/// A number as a working shows it: thousands marked, to `dp` places at most, no trailing zeros (`9,570.5`, `0.05`).
pub(super) fn figure(x: f64, dp: usize) -> String {
    if !x.is_finite() {
        return "none".into();
    }
    let text = format!("{:.*}", dp, x.abs());
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let part = part.trim_end_matches('0');
    let mut marked = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            marked.push(',');
        }
        marked.push(c);
    }
    let sign = if x < 0.0 && (marked != "0" || !part.is_empty()) { "-" } else { "" };
    if part.is_empty() { format!("{sign}{marked}") } else { format!("{sign}{marked}.{part}") }
}

/// A volume or area to a tenth; a setting or thickness to what it holds, up to four places.
pub(super) fn vol(x: f64) -> String {
    figure(x, 1)
}

pub(super) fn set(x: f64) -> String {
    figure(x, 4)
}

/// A material as a folder: its first letter capital, as Spry's Coal and Waste.
pub(super) fn title(material: &str) -> String {
    let mut c = material.trim().chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => "Unknown".into(),
    }
}

pub(crate) fn unit_of_kind(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Volume => "m3",
        FieldKind::Thickness => "m",
        FieldKind::Area => "m2",
        FieldKind::Length => "m",
        FieldKind::Density => "t/m3",
        FieldKind::Moisture => "%",
        _ => "",
    }
}

/// A field's unit in the table: its kind's, and a block's dip in degrees and its centroid in metres (decision 0086).
pub(super) fn unit_of_field(f: &zd_reserves::Field) -> &'static str {
    match f.name.as_str() {
        "dip" => "deg",
        "centroid_x" | "centroid_y" | "centroid_z" => "m",
        _ => unit_of_kind(f.kind),
    }
}

pub(super) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// The reserves table of one case's columns (decision 0074): a row a leaf (the case, then a value a level), a column a
/// field under each folder its pieces were written to, `Insitu\Coal\volume` say, each a leaf's pieces added up by the
/// field's rule, with the field's unit. Where a folder holds an in situ density, its tonnes on the in situ basis, its
/// air-dried tonnes and each quality on the in situ basis beside them; where only an RD, its tonnes on the RD's basis.
/// A column with no value at all is left out.
/// What a run says of a move, in the words the built-in steps said it (decision 0115): `roof loss`, `floor dilution`,
/// `set aside as small volumes`; a piece sent back where it lay, `returned where it lay`.
pub(super) fn move_words(to: &zd_reserves::Destination) -> String {
    let Some(b) = &to.became else { return "returned where it lay".into() };
    let kind = b.detail.trim();
    match b.kind {
        BecameKind::Loss => format!("{kind} loss").trim().to_string(),
        BecameKind::Dilution => format!("{kind} dilution").trim().to_string(),
        BecameKind::ThinLoss if kind.is_empty() => "thin loss".into(),
        BecameKind::ThinLoss => format!("coal in a working section {kind}, thin loss"),
        BecameKind::HighAshLoss => "coal in a ROM section over its ash cut-off, high ROM ash loss".into(),
        BecameKind::SmallVolume => "set aside as small volumes".into(),
        BecameKind::Discarded if kind.is_empty() => "coal discarded".into(),
        BecameKind::Discarded => format!("coal discarded, {kind}"),
    }
}

/// The folder a moved piece is written under at its step, as the built-in steps write theirs; none for a piece left in
/// the ground or discarded, which `final` writes.
pub(super) fn moved_folder(u: &Unit) -> Option<String> {
    let b = u.became.as_ref()?;
    match b.kind {
        BecameKind::Loss if is_coal(u) => Some(format!("Loss\\{}", title(&b.detail))),
        BecameKind::ThinLoss if is_coal(u) => Some("Loss\\Thin".into()),
        BecameKind::Dilution if b.detail != "parting" => Some(format!("Dilution\\{}", title(&b.detail))),
        BecameKind::HighAshLoss => Some("Loss\\High ROM ash".into()),
        BecameKind::SmallVolume => Some("Small volume".into()),
        _ => None,
    }
}

/// A block column in words, its case and levels: `Base › Pit › 3 › B1`, as a table's moves and ends name it.
pub(crate) fn column_words(key: &ColumnKey) -> String {
    std::iter::once(key.case.as_str()).chain(key.path.iter().map(String::as_str)).collect::<Vec<_>>().join(" › ")
}

/// A parameter table of the run in words, by its place in the list read: `Loss settings r3`.
pub(super) fn prepared_table_word(run: &ColumnRun<'_>, table: usize) -> String {
    run.table_words.get(table).cloned().unwrap_or_else(|| format!("parameter table {}", table + 1))
}

/// Whether a folder holds coal: its last part says so (`ROM\Coal`, `ROM\Clean coal`).
pub(super) fn coal_folder(folder: &str) -> bool {
    folder.rsplit('\\').next().is_some_and(|last| last.to_lowercase().contains("coal"))
}

/// A moment as the audit says it: the date and time, UTC (`2026-11-18 09:31 UTC`).
pub(crate) fn utc_words(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Days to a civil date (Howard Hinnant's days_from_civil, inverted).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", rest / 3_600, rest % 3_600 / 60)
}

/// A table's levels and their defaults, as its `levels` attribute holds them, so a leaf can be matched to its solids as the
/// run placed them (decision 0075).
pub(crate) fn levels_words(dataflow: &Dataflow) -> String {
    let levels = dataflow.levels.iter().map(|l| match &l.default {
        Some(d) => format!("{}={d}", l.attribute),
        None => l.attribute.clone(),
    });
    levels.collect::<Vec<_>>().join(";")
}
