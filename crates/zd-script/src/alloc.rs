//! What an allocation step reads and changes through (the Waste allocation plan, decisions 3 and 4): `column`, the block
//! column's units top down, and each `unit`, its fields, words and labels, its block and parameters. The column is the
//! engine's own: a split is the column's split, done in Rust, so the pieces add back to the unit exactly and the balance
//! holds; a field set is set on the unit. Nothing a script holds outlives the run.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use allocative::Allocative;
use starlark::any::ProvidesStaticType;
use starlark::starlark_simple_value;
use starlark::values::list::{AllocList, UnpackList};
use starlark::values::none::NoneType;
use starlark::values::tuple::UnpackTuple;
use starlark::values::{Heap, NoSerialize, StarlarkValue, Value, ValueLike};
use starlark::StarlarkPagablePanic;
use starlark_derive::starlark_value;
use starlark::eval::Evaluator;
use zd_reserves::{Amount, Column, Destination, End, FieldKind, Labels, SectionAt, UnitId};

use crate::handles::{Event, Log, Params, Parts, Placed, Reads, from_starlark, note, to_starlark};
use crate::{Declared, Kind, ScriptValue, Values};

/// Where a unit ends once `final` writes it: in a ROM coal section, or in ROM waste. A unit neither (a small volume, the
/// underburden left, waste below the last coal) has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ends {
    Coal,
    Waste,
}

/// What an allocation step is run on: the column, its blocks' attributes and parameters by input unit (each unit's
/// `origin`), the column's own attributes and parameters (its levels above the seam), and where each unit ends.
pub struct AllocationInput {
    pub column: Column,
    /// The column's words (`Pit/3/B1`).
    pub name: String,
    pub blocks: Vec<Values>,
    pub parameters: Vec<Values>,
    pub column_block: Values,
    pub column_parameters: Values,
    pub ends: HashMap<UnitId, Ends>,
    /// The blocks either side along the strip (decision 0115), as measured before the run's steps: read only.
    pub next_block: Option<NeighbourBlock>,
    pub previous_block: Option<NeighbourBlock>,
    /// The largest plan area of the column's blocks: a section's area where the dataflow has no area field.
    pub block_area: f64,
}

/// A block beside the column along the strip (decision 0115, the Steps plan's decision 6): its name, its levels' words,
/// and its units added up by each field's rule as measured, before any step ran. Columns run side by side, so one can't
/// read another as it stands mid-step: this is what was measured, read only.
#[derive(Debug, Clone, Default)]
pub struct NeighbourBlock {
    pub name: String,
    pub block: Values,
    pub totals: Values,
}

/// A move a step made (decision 0115): the piece it sent, the unit it came off (itself where it took all of it), its
/// volume, where it went, the script's line that moved it, and how many parameters the script had read by then (the
/// first of [`Allocated::read`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MoveMade {
    pub piece: UnitId,
    pub from: UnitId,
    pub volume: f64,
    pub to: Destination,
    pub line: Option<u32>,
    pub reads: usize,
}

/// A split an allocation step made: the unit, how (`thickness 0.5, 4.5`, `shares 0.2, 0.3, 0.5`) and its pieces top
/// down, the unit's own id among them, none where a piece asked for nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitMade {
    pub unit: UnitId,
    pub how: String,
    pub pieces: Vec<Option<UnitId>>,
}

/// What an allocation step gave back: the column as it left it, the splits it made, what it placed onto other leaves (by
/// the unit that placed it), what it printed and the parameters it read (whose, a unit's or the column's, and the name).
#[derive(Debug, Clone)]
pub struct Allocated {
    pub column: Column,
    pub splits: Vec<SplitMade>,
    /// Its moves, in the order made (decision 0115).
    pub moves: Vec<MoveMade>,
    /// What it said as checks, each with what it names (`column.say`), as a built-in step's warnings.
    pub checks: Vec<(String, String)>,
    pub placed: Vec<(UnitId, Placed)>,
    pub said: Vec<String>,
    pub read: Vec<(Option<UnitId>, String)>,
}

/// The column in work, shared by every handle of one run.
pub(crate) struct State {
    pub column: Column,
    pub ends: HashMap<UnitId, Ends>,
    pub blocks: Vec<Values>,
    pub parameters: Vec<Values>,
    pub splits: Vec<SplitMade>,
    pub placed: Vec<(UnitId, Placed)>,
    pub moves: Vec<MoveMade>,
    pub checks: Vec<(String, String)>,
}

pub(crate) type Shared = Arc<Mutex<State>>;

/// What every handle of one run carries.
#[derive(Clone)]
pub(crate) struct Run {
    pub state: Shared,
    pub declared: Arc<Declared>,
    pub log: Option<Log>,
    pub reads: Reads,
    pub name: String,
    pub column_block: Values,
    pub column_parameters: Values,
    pub next_block: Option<Arc<NeighbourBlock>>,
    pub previous_block: Option<Arc<NeighbourBlock>>,
    pub block_area: f64,
}

impl State {
    fn at(&self, id: UnitId) -> anyhow::Result<usize> {
        self.column.position(id).ok_or_else(|| anyhow::anyhow!("a unit went missing from the column"))
    }

    /// A unit in words: `OB waste, bench 2`.
    fn words(&self, id: UnitId) -> String {
        let Some(at) = self.column.position(id) else { return "a unit".into() };
        let u = &self.column.units()[at];
        format!("{} {}{}", u.in_situ.seam, u.in_situ.material, u.bench.as_ref().map_or(String::new(), |b| format!(", bench {}", b.label)))
    }

    /// A field, word or label of a unit as a script reads it; none for a name the dataflow hasn't.
    fn read(&self, id: UnitId, name: &str, declared: &Declared) -> Option<ScriptValue> {
        let u = &self.column.units()[self.column.position(id)?];
        if let Ok(i) = self.column.fields().at(name) {
            let x = u.value(i);
            return Some(if x.is_nan() { ScriptValue::None } else { ScriptValue::Number(x) });
        }
        if let Some(f) = declared.fields.iter().find(|f| f.name == name) {
            return Some(match (f.kind, u.word(name)) {
                (Kind::Text, Some(w)) => ScriptValue::Text(w.to_string()),
                _ => ScriptValue::None,
            });
        }
        let text = |s: Option<String>| s.map_or(ScriptValue::None, ScriptValue::Text);
        match name {
            "seam" => Some(ScriptValue::Text(u.in_situ.seam.clone())),
            "material" => Some(ScriptValue::Text(u.in_situ.material.clone())),
            "bench" => Some(text(u.bench.as_ref().map(|b| b.label.clone()))),
            "became" => Some(text(u.became.as_ref().map(|b| b.kind.word().to_string()))),
            // What kind it became (`roof`, `parting`), its working section's and ROM section's numbers, and the block it
            // came from (decision 0115).
            "became_kind" => Some(text(u.became.as_ref().map(|b| b.detail.clone()))),
            "section_id" => Some(u.section.as_ref().and_then(|s| s.id).map_or(ScriptValue::None, |id| ScriptValue::Number(f64::from(id)))),
            "rom_id" => Some(u.rom.as_ref().and_then(|s| s.id).map_or(ScriptValue::None, |id| ScriptValue::Number(f64::from(id)))),
            "block_name" => Some(ScriptValue::Text(self.column.origins()[u.origin as usize].name.clone())),
            _ => declared.is_label(name).then_some(ScriptValue::None),
        }
    }
}

impl Run {
    fn unit(&self, id: UnitId) -> AllocUnit {
        AllocUnit { id, run: self.clone() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("allocation column")
    }

    /// Units as a Starlark list, a piece asked for nothing as None.
    fn list<'v>(&self, ids: impl IntoIterator<Item = Option<UnitId>>, heap: Heap<'v>) -> Value<'v> {
        let items: Vec<Value<'v>> = ids.into_iter().map(|id| id.map_or_else(Value::new_none, |id| heap.alloc(self.unit(id)))).collect();
        heap.alloc(AllocList(items))
    }

    /// The units a script handed over (a list of units), by id; a thing that isn't one of this column's units is refused.
    fn ids_of(&self, units: &[Value<'_>], what: &str) -> anyhow::Result<Vec<UnitId>> {
        units.iter().map(|v| self.id_of(*v, what)).collect()
    }

    fn id_of(&self, v: Value<'_>, what: &str) -> anyhow::Result<UnitId> {
        match v.downcast_ref::<AllocUnit>() {
            Some(u) => Ok(u.id),
            None => anyhow::bail!("{what} takes units of the column, not {} ({})", v.get_type(), v.to_repr()),
        }
    }
}

/// The block column an allocation step works on, its units top down.
#[derive(ProvidesStaticType, NoSerialize, StarlarkPagablePanic, Allocative)]
pub(crate) struct ColumnHandle {
    #[allocative(skip)]
    pub run: Run,
}
starlark_simple_value!(ColumnHandle);

impl fmt::Debug for ColumnHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "column({})", self.run.name)
    }
}

impl fmt::Display for ColumnHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "column({}, {} units)", self.run.name, self.run.lock().column.len())
    }
}

#[starlark_value(type = "column")]
impl<'v> StarlarkValue<'v> for ColumnHandle {
    fn get_methods() -> Option<&'static starlark::environment::Methods> {
        starlark::methods_static!(COLUMN_METHODS = column_methods);
        Some(COLUMN_METHODS.methods())
    }

    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "units" => {
                let ids: Vec<Option<UnitId>> = self.run.lock().column.units().iter().map(|u| Some(u.id)).collect();
                Some(self.run.list(ids, heap))
            }
            "name" => Some(heap.alloc_str(&self.run.name).to_value()),
            "block" => Some(heap.alloc(Parts { kind: "block", values: Some(self.run.column_block.clone()), log: self.run.log.clone() })),
            "field_names" => {
                let names: Vec<Value<'v>> = self.run.lock().column.fields().list().iter().map(|f| heap.alloc_str(&f.name).to_value()).collect();
                Some(heap.alloc(AllocList(names)))
            }
            "next_block" | "previous_block" => {
                let found = if attribute == "next_block" { &self.run.next_block } else { &self.run.previous_block };
                Some(found.as_ref().map_or_else(Value::new_none, |b| heap.alloc(NeighbourHandle { block: b.clone(), log: self.run.log.clone() })))
            }
            _ => None,
        }
    }

    fn has_attr(&self, attribute: &str, _heap: Heap<'v>) -> bool {
        matches!(attribute, "units" | "name" | "block" | "next_block" | "previous_block" | "field_names")
    }

    fn dir_attr(&self) -> Vec<String> {
        ["units", "name", "block", "next_block", "previous_block", "field_names"].map(String::from).to_vec()
    }
}

/// `column.waste()`, `column.coal()`, `column.after(unit)`, `column.before(unit)`, `column.group_while(...)` and
/// `column.total(...)`: the column read in Rust.
#[starlark::starlark_module]
fn column_methods(builder: &mut starlark::environment::MethodsBuilder) {
    /// The units that end in ROM waste, top down: waste, partings left out of a section, losses and discarded coal.
    fn waste<'v>(this: &ColumnHandle, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let ids = ending(&this.run, Ends::Waste);
        Ok(this.run.list(ids, heap))
    }

    /// The units that end in a ROM coal section, top down: its coal, partings and dilution.
    fn coal<'v>(this: &ColumnHandle, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let ids = ending(&this.run, Ends::Coal);
        Ok(this.run.list(ids, heap))
    }

    /// The unit below this one in the column, None for the last.
    fn after<'v>(this: &ColumnHandle, #[starlark(require = pos)] unit: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let id = this.run.id_of(unit, "after")?;
        let next = {
            let s = this.run.lock();
            let at = s.at(id)?;
            s.column.units().get(at + 1).map(|u| u.id)
        };
        Ok(next.map_or_else(Value::new_none, |id| heap.alloc(this.run.unit(id))))
    }

    /// The unit above this one in the column, None for the first.
    fn before<'v>(this: &ColumnHandle, #[starlark(require = pos)] unit: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let id = this.run.id_of(unit, "before")?;
        let above = {
            let s = this.run.lock();
            let at = s.at(id)?;
            at.checked_sub(1).map(|a| s.column.units()[a].id)
        };
        Ok(above.map_or_else(Value::new_none, |id| heap.alloc(this.run.unit(id))))
    }

    /// Runs of neighbouring units, in the order given (every unit, top down, by default), that have the same value for
    /// each name (a field, a word or a label): `column.group_while("process", "zone", units=column.waste())`, a list of
    /// lists. Units given apart in the column but next to each other in the list are one run if their values agree.
    fn group_while<'v>(
        this: &ColumnHandle,
        #[starlark(args)] names: UnpackTuple<String>,
        #[starlark(require = named, default = NoneOr::None)] units: starlark::values::none::NoneOr<UnpackList<Value<'v>>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        if names.items.is_empty() {
            anyhow::bail!("group_while takes the names to group by: column.group_while(\"process\", \"zone\")");
        }
        let ids = match units {
            starlark::values::none::NoneOr::Other(list) => this.run.ids_of(&list.items, "group_while's units")?,
            starlark::values::none::NoneOr::None => this.run.lock().column.units().iter().map(|u| u.id).collect(),
        };
        let keys: Vec<Vec<Option<ScriptValue>>> = {
            let s = this.run.lock();
            ids.iter().map(|&id| names.items.iter().map(|n| s.read(id, n, &this.run.declared)).collect()).collect()
        };
        if let Some(n) = names.items.iter().enumerate().find(|(k, _)| keys.first().is_some_and(|first| first[*k].is_none())).map(|(_, n)| n) {
            anyhow::bail!("`{n}` isn't a field, word or label of this dataflow{}", crate::check::did_you_mean(n, this.run.declared.fields.iter().map(|f| f.name.as_str())));
        }
        let mut groups: Vec<Vec<Option<UnitId>>> = Vec::new();
        for (k, &id) in ids.iter().enumerate() {
            match groups.last_mut() {
                Some(g) if k > 0 && keys[k] == keys[k - 1] => g.push(Some(id)),
                _ => groups.push(vec![Some(id)]),
            }
        }
        let lists: Vec<Value<'v>> = groups.into_iter().map(|g| this.run.list(g, heap)).collect();
        Ok(heap.alloc(AllocList(lists)))
    }

    /// The runs of neighbouring units that end in ROM waste, top down, each a list of its units in order: the waste
    /// intervals between the coal sections, a unit or several (two waste horizons, a discarded thin coal between them, a
    /// loss mined with the waste). `ends="coal"` gives the ROM coal sections' runs the same way.
    fn intervals<'v>(this: &ColumnHandle, #[starlark(require = named, default = "waste")] ends: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let want = match ends {
            "waste" => Ends::Waste,
            "coal" => Ends::Coal,
            other => anyhow::bail!("intervals ends in \"waste\" (the default) or \"coal\", not {other:?}"),
        };
        let runs: Vec<Vec<Option<UnitId>>> = {
            let s = this.run.lock();
            let mut runs: Vec<Vec<Option<UnitId>>> = Vec::new();
            let mut current: Vec<Option<UnitId>> = Vec::new();
            for u in s.column.units() {
                if s.ends.get(&u.id) == Some(&want) {
                    current.push(Some(u.id));
                } else if !current.is_empty() {
                    runs.push(std::mem::take(&mut current));
                }
            }
            if !current.is_empty() {
                runs.push(current);
            }
            runs
        };
        let lists: Vec<Value<'v>> = runs.into_iter().map(|r| this.run.list(r, heap)).collect();
        Ok(heap.alloc(AllocList(lists)))
    }

    /// A thickness taken off the top of these units, across as many as it needs, the one it ends in split: the pieces
    /// taken, top down. Each piece is the column's own split, so the pieces and what's left add back exactly. More than
    /// the units hold is refused, saying how thick they are.
    fn take_from_top<'v>(this: &ColumnHandle, #[starlark(require = pos)] units: UnpackList<Value<'v>>, #[starlark(require = pos)] thickness: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let ids = this.run.ids_of(&units.items, "take_from_top's units")?;
        let taken = take_thickness(&this.run, &ids, number(thickness, "take_from_top")?, End::Top, "take_from_top")?;
        note(&this.run.log, Event::Read { what: format!("take_from_top {} m", figure(number(thickness, "take_from_top")?)), value: ScriptValue::Text(format!("{} pieces", taken.len())) });
        Ok(this.run.list(taken.into_iter().map(Some), heap))
    }

    /// A thickness taken off the bottom of these units, across as many as it needs, as `take_from_top` from the top: a
    /// dragline system's zones from the bottom up, a wedge over the coal.
    fn take_from_bottom<'v>(this: &ColumnHandle, #[starlark(require = pos)] units: UnpackList<Value<'v>>, #[starlark(require = pos)] thickness: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let ids = this.run.ids_of(&units.items, "take_from_bottom's units")?;
        let taken = take_thickness(&this.run, &ids, number(thickness, "take_from_bottom")?, End::Bottom, "take_from_bottom")?;
        note(&this.run.log, Event::Read { what: format!("take_from_bottom {} m", figure(number(thickness, "take_from_bottom")?)), value: ScriptValue::Text(format!("{} pieces", taken.len())) });
        Ok(this.run.list(taken.into_iter().map(Some), heap))
    }

    /// Moves material (decision 0115): a piece of these units sent where `to` says, the one way a step changes where
    /// material ends. `units` is a unit or a list of them; the amount is one of `bcm=` (m³), `thickness=` (m, true
    /// thickness off the `end`, "top" by default or "bottom"), `share=` (of one unit, 0 to 1) or `all=True`; across a list
    /// it's taken from the end given, whole units first and the one it ends in split. `to` is one of ground, loss,
    /// dilution, thin_loss, high_ash_loss, small_volume or discarded, of a `kind=` in words (`roof`), `into=` a unit of the
    /// working section it goes into (dilution into a coal section; a loss into the section beside it). Each piece keeps
    /// its own density and qualities; the pieces and what's left add back to the units exactly. Refused, not trimmed:
    /// more than the units hold, an amount below zero or missing, two amounts, or a destination that isn't one. An amount
    /// of 0 moves nothing. Gives back the piece moved (None for 0), or the pieces top down for a list.
    // It takes its amount and where it goes by name, as a step writes it: Starlark's keywords, not a Rust struct.
    #[allow(clippy::too_many_arguments)]
    fn r#move<'v>(
        this: &ColumnHandle,
        #[starlark(require = pos)] units: Value<'v>,
        #[starlark(require = pos)] to: &str,
        #[starlark(require = named, default = "")] kind: &str,
        #[starlark(require = named, default = NoneOr::None)] into: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] bcm: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] thickness: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] share: NoneOr<Value<'v>>,
        #[starlark(require = named, default = false)] all: bool,
        #[starlark(require = named, default = "top")] end: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let line = eval.call_stack_top_location().map(|s| s.resolve_span().begin.line as u32 + 1);
        let reads = this.run.reads.lock().map_or(0, |r| r.len());
        let one = units.downcast_ref::<AllocUnit>().is_some();
        let ids: Vec<UnitId> = if one {
            vec![this.run.id_of(units, "move")?]
        } else {
            match <UnpackList<Value<'v>> as starlark::values::UnpackValue>::unpack_value(units) {
                Ok(Some(list)) => this.run.ids_of(&list.items, "move")?,
                _ => anyhow::bail!("move takes a unit or a list of units first, not {} ({})", units.get_type(), units.to_repr()),
            }
        };
        let end = match end {
            "top" => End::Top,
            "bottom" => End::Bottom,
            other => anyhow::bail!("move takes end=\"top\" or end=\"bottom\", not {other:?}"),
        };
        let given = |v: NoneOr<Value<'v>>, name: &str| -> anyhow::Result<Option<f64>> {
            match v {
                NoneOr::None => Ok(None),
                NoneOr::Other(v) => Ok(Some(number(v, &format!("move's {name}="))?)),
            }
        };
        let (bcm, thickness, share) = (given(bcm, "bcm")?, given(thickness, "thickness")?, given(share, "share")?);
        let amounts = [bcm.is_some(), thickness.is_some(), share.is_some(), all].iter().filter(|x| **x).count();
        if amounts != 1 {
            anyhow::bail!("move takes one amount, bcm=, thickness=, share= or all=True; it was given {amounts}");
        }
        let into = match into {
            NoneOr::None => None,
            NoneOr::Other(v) => Some(section_at(&this.run, v, "move's into=")?),
        };
        let to = Destination::named(to, kind, into).map_err(|e| anyhow::anyhow!("move: {e}"))?;
        let moved = {
            let mut s = this.run.lock();
            let pieces = match (bcm, thickness, share) {
                (Some(v), _, _) => take(&mut s, &ids, Amount::Volume(v), end)?,
                (_, Some(t), _) => take(&mut s, &ids, Amount::Thickness(t), end)?,
                (_, _, Some(f)) => {
                    let [id] = ids.as_slice() else { anyhow::bail!("move's share= is of one unit, not a list of {}", ids.len()) };
                    if !(0.0..=1.0).contains(&f) {
                        anyhow::bail!("move's share= is 0 to 1, not {f}");
                    }
                    if f == 0.0 {
                        Vec::new()
                    } else if f >= 1.0 {
                        vec![(*id, *id)]
                    } else {
                        let at = s.at(*id)?;
                        let split = s.column.split(at, Amount::Fraction(f), end).map_err(|e| anyhow::anyhow!(e.to_string()))?;
                        let piece = s.column.units()[split.piece].id;
                        let side = if end == End::Top { "top" } else { "bottom" };
                        let pieces = if end == End::Top { vec![Some(piece), Some(*id)] } else { vec![Some(*id), Some(piece)] };
                        settle(&mut s, *id, format!("share {} off the {side}", figure(f)), &pieces);
                        vec![(piece, *id)]
                    }
                }
                _ => ids.iter().map(|&id| (id, id)).collect(),
            };
            let volume = s.column.fields().volume();
            let mut moved = Vec::with_capacity(pieces.len());
            for (piece, from) in pieces {
                let at = s.at(piece)?;
                s.column.send(at, &to);
                let unit = &s.column.units()[at];
                let ends = match to.became.as_ref().map(|b| b.kind) {
                    Some(zd_reserves::BecameKind::Dilution) => Some(Ends::Coal),
                    Some(zd_reserves::BecameKind::SmallVolume) => None,
                    Some(_) => Some(Ends::Waste),
                    None => Some(if unit.in_situ.material == "coal" && SectionAt::of(unit).is_some_and(|x| x.coal) { Ends::Coal } else { Ends::Waste }),
                };
                let v = unit.value(volume);
                match ends {
                    Some(e) => s.ends.insert(piece, e),
                    None => s.ends.remove(&piece),
                };
                let made = MoveMade { piece, from, volume: v, to: to.clone(), line, reads };
                s.moves.push(made.clone());
                moved.push(made);
            }
            moved
        };
        let total: f64 = moved.iter().map(|m| m.volume).sum();
        note(&this.run.log, Event::Read { what: format!("move to {}", to.words()), value: ScriptValue::Text(format!("{} m³ in {} piece{}", figure(total), moved.len(), if moved.len() == 1 { "" } else { "s" })) });
        if one {
            return Ok(moved.first().map_or_else(Value::new_none, |m| heap.alloc(this.run.unit(m.piece))));
        }
        let mut placed: Vec<(usize, UnitId)> = {
            let s = this.run.lock();
            moved.iter().map(|m| s.at(m.piece).map(|at| (at, m.piece))).collect::<anyhow::Result<_>>()?
        };
        placed.sort_unstable();
        Ok(this.run.list(placed.into_iter().map(|(_, id)| Some(id)), heap))
    }

    /// A check the run says, as a built-in step's warning (decision 0115): `what`, the same words for each block it's
    /// said for, grouped over the run with the blocks named: `column.say("ROM section over its ash cut-off, rejected",
    /// "3_B1 section U (16.32 over 15.00)")`.
    fn say<'v>(this: &ColumnHandle, #[starlark(require = pos)] what: &str, #[starlark(require = pos)] detail: &str) -> anyhow::Result<NoneType> {
        this.run.lock().checks.push((what.to_string(), detail.to_string()));
        Ok(NoneType)
    }

    /// The working sections and the waste between them, top down, as `working_sections` formed them (decision 0115):
    /// each `.id`, `.coal`, `.name` (its seams, `A-B`), `.units` (top down, those set aside left out) and `.area` (the
    /// largest of its units' plan areas, else the column's largest block's). What they are when asked: a move after
    /// doesn't change the list.
    fn sections<'v>(this: &ColumnHandle, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let found = sections_now(&this.run);
        let items: Vec<Value<'v>> = found.into_iter().map(|s| heap.alloc(SectionHandle { section: s, run: this.run.clone() })).collect();
        Ok(heap.alloc(AllocList(items)))
    }

    /// The units a ROM coal section holds now (decision 0115): those sent to it, and its own not sent elsewhere or set
    /// aside, top down. `section` is one of `column.sections()` or its number.
    fn rom_units<'v>(this: &ColumnHandle, #[starlark(require = pos)] section: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let id = section_id(section)?;
        let ids: Vec<Option<UnitId>> = {
            let s = this.run.lock();
            s.column
                .units()
                .iter()
                .filter(|u| match &u.rom {
                    Some(r) => r.id == Some(id),
                    None => !u.is_set_aside() && u.section.as_ref().is_some_and(|x| x.id == Some(id) && x.material == "coal"),
                })
                .map(|u| Some(u.id))
                .collect()
        };
        Ok(this.run.list(ids, heap))
    }

    /// Puts units into another working section (decision 0115): `into=` a section of `column.sections()` or a unit of
    /// it (a thin section's units into the nearest waste, Spry's way), or `waste=True`, their section kept but counted
    /// as waste (a rejected section's partings). Where they are in the column, and what they became, stay.
    fn regroup<'v>(
        this: &ColumnHandle,
        #[starlark(require = pos)] units: UnpackList<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] into: NoneOr<Value<'v>>,
        #[starlark(require = named, default = false)] waste: bool,
    ) -> anyhow::Result<NoneType> {
        let ids = this.run.ids_of(&units.items, "regroup")?;
        let to = match (into, waste) {
            (NoneOr::Other(v), false) => Some(section_at(&this.run, v, "regroup's into=")?),
            (NoneOr::None, true) => None,
            _ => anyhow::bail!("regroup takes into= a section, or waste=True, one of them"),
        };
        let mut s = this.run.lock();
        for id in ids {
            let at = s.at(id)?;
            let unit = s.column.unit_mut(at);
            match &to {
                Some(t) => unit.section = Some(Labels { material: if t.coal { "coal".into() } else { "waste".into() }, seam: t.seam.clone(), id: Some(t.id) }),
                None => {
                    if let Some(section) = unit.section.as_mut() {
                        section.material = "waste".into();
                    }
                }
            }
        }
        Ok(NoneType)
    }

    /// A number field over units (every unit by default) added up by its own rule: a volume summed, a quality averaged
    /// by its weight. None where no unit has a value.
    fn total<'v>(
        this: &ColumnHandle,
        #[starlark(require = pos)] field: &str,
        #[starlark(require = named, default = NoneOr::None)] units: starlark::values::none::NoneOr<UnpackList<Value<'v>>>,
    ) -> anyhow::Result<starlark::values::none::NoneOr<f64>> {
        let s = this.run.lock();
        let Ok(i) = s.column.fields().at(field) else {
            anyhow::bail!("`{field}` isn't a number field of this dataflow{}", crate::check::did_you_mean(field, s.column.fields().list().iter().map(|f| f.name.as_str())));
        };
        let at: Vec<usize> = match units {
            starlark::values::none::NoneOr::Other(list) => {
                let ids = this.run.ids_of(&list.items, "total's units")?;
                ids.iter().map(|&id| s.at(id)).collect::<anyhow::Result<_>>()?
            }
            starlark::values::none::NoneOr::None => (0..s.column.len()).collect(),
        };
        let x = s.column.add_up(at)[i];
        note(&this.run.log, Event::Read { what: format!("column.total({field})"), value: if x.is_nan() { ScriptValue::None } else { ScriptValue::Number(x) } });
        Ok(if x.is_nan() { starlark::values::none::NoneOr::None } else { starlark::values::none::NoneOr::Other(x) })
    }
}

use starlark::values::none::NoneOr;

/// `thickness` taken off the top or bottom of these units in the column's order, whole units first and the one it ends
/// in split there; the pieces taken, top down. Each split is noted as `split_thickness` notes one.
fn take_thickness(run: &Run, ids: &[UnitId], asked: f64, end: End, call: &str) -> anyhow::Result<Vec<UnitId>> {
    let mut s = run.lock();
    let thickness = s.column.fields().thickness();
    let mut order: Vec<(usize, UnitId)> = ids.iter().map(|&id| s.at(id).map(|at| (at, id))).collect::<anyhow::Result<_>>()?;
    order.sort_unstable();
    order.dedup();
    let held: f64 = order.iter().map(|&(at, _)| s.column.units()[at].value(thickness)).filter(|t| t.is_finite()).sum();
    if asked < 0.0 {
        anyhow::bail!("{call} can't take {asked} m");
    }
    if asked > held * (1.0 + 1e-12) + 1e-12 {
        anyhow::bail!("{call} asks {} m of units {} m thick", figure(asked), figure(held));
    }
    if end == End::Bottom {
        order.reverse();
    }
    let mut left = asked;
    let mut taken: Vec<UnitId> = Vec::new();
    for (_, id) in order {
        if left <= 0.0 {
            break;
        }
        let at = s.at(id)?;
        let has = s.column.units()[at].value(thickness);
        let has = if has.is_finite() { has } else { 0.0 };
        if has <= left * (1.0 + 1e-12) {
            taken.push(id);
            left -= has;
            continue;
        }
        let split = s.column.split(at, Amount::Thickness(left), end).map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let piece = s.column.units()[split.piece].id;
        let pieces = match end {
            End::Top => vec![Some(piece), Some(id)],
            End::Bottom => vec![Some(id), Some(piece)],
        };
        let side = if end == End::Top { "top" } else { "bottom" };
        settle(&mut s, id, format!("thickness {} off the {side}", figure(left)), &pieces);
        taken.push(piece);
        left = 0.0;
    }
    let mut placed: Vec<(usize, UnitId)> = taken.iter().map(|&id| s.at(id).map(|at| (at, id))).collect::<anyhow::Result<_>>()?;
    placed.sort_unstable();
    Ok(placed.into_iter().map(|(_, id)| id).collect())
}

/// A volume or thickness taken off the top or bottom of these units for a move (decision 0115): whole units first, the
/// one it ends in split there; each piece with the unit it came off. Refused when it asks for more than they hold or
/// for less than nothing; nothing for 0.
fn take(s: &mut State, ids: &[UnitId], amount: Amount, end: End) -> anyhow::Result<Vec<(UnitId, UnitId)>> {
    let (field, asked, unit_word) = match amount {
        Amount::Volume(v) => (s.column.fields().volume(), v, "m³"),
        Amount::Thickness(t) => (s.column.fields().thickness(), t, "m"),
        Amount::Fraction(_) => unreachable!("a share is taken off one unit"),
    };
    if !(asked >= 0.0 && asked.is_finite()) {
        anyhow::bail!("move can't take {asked} {unit_word}");
    }
    let mut order: Vec<(usize, UnitId)> = ids.iter().map(|&id| s.at(id).map(|at| (at, id))).collect::<anyhow::Result<_>>()?;
    order.sort_unstable();
    order.dedup();
    let held: f64 = order.iter().map(|&(at, _)| s.column.units()[at].value(field)).filter(|x| x.is_finite()).sum();
    if asked > held * (1.0 + 1e-12) + 1e-12 {
        let what = if order.len() == 1 { s.words(order[0].1) } else { format!("{} units", order.len()) };
        anyhow::bail!("move asks {} {unit_word} of {what}, which hold{} {} {unit_word}", figure(asked), if order.len() == 1 { "s" } else { "" }, figure(held));
    }
    if end == End::Bottom {
        order.reverse();
    }
    let mut left = asked;
    let mut taken = Vec::new();
    for (_, id) in order {
        if left <= 0.0 {
            break;
        }
        let at = s.at(id)?;
        let has = s.column.units()[at].value(field);
        let has = if has.is_finite() { has } else { 0.0 };
        if has <= left * (1.0 + 1e-12) {
            taken.push((id, id));
            left -= has;
            continue;
        }
        let split = s.column.split(at, amount_of(amount, left), end).map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let piece = s.column.units()[split.piece].id;
        let pieces = match end {
            End::Top => vec![Some(piece), Some(id)],
            End::Bottom => vec![Some(id), Some(piece)],
        };
        let side = if end == End::Top { "top" } else { "bottom" };
        settle(s, id, format!("{} {unit_word} off the {side}", figure(left)), &pieces);
        taken.push((piece, id));
        left = 0.0;
    }
    Ok(taken)
}

fn amount_of(like: Amount, x: f64) -> Amount {
    match like {
        Amount::Volume(_) => Amount::Volume(x),
        Amount::Thickness(_) => Amount::Thickness(x),
        Amount::Fraction(_) => Amount::Fraction(x),
    }
}

/// A block beside the column along the strip, read only: `column.next_block.name`, `.block.strip`, and any field as
/// measured, `.volume`, `.ash`.
#[derive(ProvidesStaticType, NoSerialize, StarlarkPagablePanic, Allocative)]
pub(crate) struct NeighbourHandle {
    #[allocative(skip)]
    pub block: Arc<NeighbourBlock>,
    #[allocative(skip)]
    pub log: Option<Log>,
}
starlark_simple_value!(NeighbourHandle);

impl fmt::Debug for NeighbourHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "block({})", self.block.name)
    }
}

impl fmt::Display for NeighbourHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "block({})", self.block.name)
    }
}

#[starlark_value(type = "neighbour_block")]
impl<'v> StarlarkValue<'v> for NeighbourHandle {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "name" => Some(heap.alloc_str(&self.block.name).to_value()),
            "block" => Some(heap.alloc(Parts { kind: "block", values: Some(self.block.block.clone()), log: self.log.clone() })),
            _ => {
                let value = self.block.totals.iter().find(|(k, _)| k == attribute).map(|(_, v)| v.clone())?;
                note(&self.log, Event::Read { what: format!("{}.{attribute}", self.block.name), value: value.clone() });
                Some(to_starlark(&value, heap))
            }
        }
    }

    fn has_attr(&self, attribute: &str, _heap: Heap<'v>) -> bool {
        matches!(attribute, "name" | "block") || self.block.totals.iter().any(|(k, _)| k == attribute)
    }

    fn dir_attr(&self) -> Vec<String> {
        let mut names = vec!["name".to_string(), "block".to_string()];
        names.extend(self.block.totals.iter().map(|(k, _)| k.clone()));
        names
    }
}

/// A working section as `column.sections()` gives it: its number, coal or waste, its name, its units and its area.
#[derive(Debug, Clone)]
pub(crate) struct SectionNow {
    pub id: u32,
    pub coal: bool,
    pub name: String,
    pub units: Vec<UnitId>,
    pub area: f64,
}

/// The column's working sections and the waste between them, top down, from their labels: consecutive units of one
/// section number, those set aside left out; each section's area the largest of its units' plan areas, else the
/// column's largest block's.
fn sections_now(run: &Run) -> Vec<SectionNow> {
    let s = run.lock();
    let area = s.column.fields().list().iter().position(|f| f.kind == FieldKind::Area);
    let mut out: Vec<SectionNow> = Vec::new();
    for u in s.column.units() {
        if u.is_set_aside() {
            continue;
        }
        let Some(label) = &u.section else { continue };
        let id = label.id.unwrap_or(0);
        match out.last_mut() {
            Some(last) if last.id == id => last.units.push(u.id),
            _ => out.push(SectionNow { id, coal: label.material == "coal", name: label.seam.clone(), units: vec![u.id], area: 0.0 }),
        }
    }
    for section in &mut out {
        section.area = match area {
            Some(a) => section.units.iter().filter_map(|&id| s.column.position(id)).map(|at| s.column.units()[at].value(a)).fold(0.0, f64::max),
            None => run.block_area,
        };
    }
    out
}

/// The section a script names: one of `column.sections()` as it was given, or the section a unit is in now.
fn section_at(run: &Run, v: Value<'_>, what: &str) -> anyhow::Result<SectionAt> {
    if let Some(h) = v.downcast_ref::<SectionHandle>() {
        return Ok(SectionAt { id: h.section.id, seam: h.section.name.clone(), coal: h.section.coal });
    }
    let id = run.id_of(v, what)?;
    let s = run.lock();
    let u = &s.column.units()[s.at(id)?];
    SectionAt::of(u).ok_or_else(|| anyhow::anyhow!("{what} is {}, in no working section: working sections are formed first", s.words(id)))
}

fn section_id(v: Value<'_>) -> anyhow::Result<u32> {
    if let Some(h) = v.downcast_ref::<SectionHandle>() {
        return Ok(h.section.id);
    }
    match v.unpack_i32() {
        Some(n) if n >= 0 => Ok(n as u32),
        _ => anyhow::bail!("rom_units takes a section of column.sections() or its number, not {}", v.to_repr()),
    }
}

/// One of `column.sections()`: `.id`, `.coal`, `.name`, `.units`, `.area`.
#[derive(ProvidesStaticType, NoSerialize, StarlarkPagablePanic, Allocative)]
pub(crate) struct SectionHandle {
    #[allocative(skip)]
    pub section: SectionNow,
    #[allocative(skip)]
    pub run: Run,
}
starlark_simple_value!(SectionHandle);

impl fmt::Debug for SectionHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "section({})", self.section.id)
    }
}

impl fmt::Display for SectionHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "section({} {} {})", self.section.id, if self.section.coal { "coal" } else { "waste" }, self.section.name)
    }
}

#[starlark_value(type = "section")]
impl<'v> StarlarkValue<'v> for SectionHandle {
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "id" => Some(heap.alloc(self.section.id)),
            "coal" => Some(Value::new_bool(self.section.coal)),
            "name" => Some(heap.alloc_str(&self.section.name).to_value()),
            "area" => Some(heap.alloc(self.section.area)),
            "units" => Some(self.run.list(self.section.units.iter().map(|&id| Some(id)), heap)),
            _ => None,
        }
    }

    fn has_attr(&self, attribute: &str, _heap: Heap<'v>) -> bool {
        matches!(attribute, "id" | "coal" | "name" | "area" | "units")
    }

    fn dir_attr(&self) -> Vec<String> {
        ["id", "coal", "name", "area", "units"].map(String::from).to_vec()
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<SectionHandle>().is_some_and(|o| o.section.id == self.section.id))
    }
}

fn ending(run: &Run, ends: Ends) -> Vec<Option<UnitId>> {
    let s = run.lock();
    s.column.units().iter().filter(|u| s.ends.get(&u.id) == Some(&ends)).map(|u| Some(u.id)).collect()
}

/// A unit of the column, by its id: what it reads is the column's as it stands, so a split or a set earlier in the
/// script is seen.
#[derive(ProvidesStaticType, NoSerialize, StarlarkPagablePanic, Allocative)]
pub(crate) struct AllocUnit {
    pub id: UnitId,
    #[allocative(skip)]
    pub run: Run,
}
starlark_simple_value!(AllocUnit);

impl fmt::Debug for AllocUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unit({})", self.id)
    }
}

impl fmt::Display for AllocUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unit({})", self.run.lock().words(self.id))
    }
}

/// `unit.split_thickness(0.5, 4.5)`, `unit.split_shares([0.2, 0.3, 0.5])` and `unit.place_onto(...)`.
#[starlark::starlark_module]
fn alloc_unit_methods(builder: &mut starlark::environment::MethodsBuilder) {
    /// Pieces off the top of the unit of these thicknesses, then the rest: a list one longer than the thicknesses asked,
    /// a piece of 0 m (or the rest, when nothing is left) None. Each piece takes the unit's labels and words, its summed
    /// fields shared by thickness and the others kept; the pieces add back to the unit exactly. Asking for more than the
    /// unit holds is refused with how thick it is.
    fn split_thickness<'v>(this: &AllocUnit, #[starlark(args)] thicknesses: UnpackTuple<Value<'v>>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let asked: Vec<f64> = thicknesses.items.iter().map(|v| number(*v, "split_thickness")).collect::<anyhow::Result<_>>()?;
        if asked.is_empty() {
            anyhow::bail!("split_thickness takes the thicknesses to take off the top: unit.split_thickness(0.5, 4.5)");
        }
        let pieces = {
            let mut s = this.run.lock();
            let thickness = s.column.fields().thickness();
            let at = s.at(this.id)?;
            let had = s.column.units()[at].value(thickness);
            let total: f64 = asked.iter().sum();
            if let Some(bad) = asked.iter().find(|t| **t < 0.0) {
                anyhow::bail!("split_thickness can't take {bad} m off {}", s.words(this.id));
            }
            if total > had * (1.0 + 1e-12) + 1e-12 {
                anyhow::bail!("split_thickness asks {} m of {}, which is {} m thick", total, s.words(this.id), had);
            }
            let mut pieces: Vec<Option<UnitId>> = Vec::with_capacity(asked.len() + 1);
            let mut rest = Some(at);
            for &t in &asked {
                match rest {
                    Some(r) if t > 0.0 => {
                        let split = s.column.split(r, Amount::Thickness(t), End::Top).map_err(|e| anyhow::anyhow!(e.to_string()))?;
                        pieces.push(Some(s.column.units()[split.piece].id));
                        rest = split.rest;
                    }
                    _ => pieces.push(None),
                }
            }
            pieces.push(rest.map(|r| s.column.units()[r].id));
            let how = format!("thickness {}", asked.iter().map(|t| figure(*t)).collect::<Vec<_>>().join(", "));
            settle(&mut s, this.id, how, &pieces);
            pieces
        };
        note(&this.run.log, Event::Read { what: format!("{} split by thickness", this), value: ScriptValue::Text(format!("{} pieces", pieces.iter().flatten().count())) });
        Ok(this.run.list(pieces, heap))
    }

    /// The unit split by volume shares that add up to 1, in order top down: a list a share, a share of 0 None. Each piece
    /// takes the unit's labels and words, its summed fields shared by the share and the others kept; the last piece is
    /// what's left, so the pieces add back to the unit exactly.
    fn split_shares<'v>(this: &AllocUnit, #[starlark(require = pos)] shares: UnpackList<Value<'v>>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let shares: Vec<f64> = shares.items.iter().map(|v| number(*v, "split_shares")).collect::<anyhow::Result<_>>()?;
        if let Some(bad) = shares.iter().find(|x| **x < 0.0) {
            anyhow::bail!("split_shares takes shares of 0 or more, not {bad}");
        }
        let sum: f64 = shares.iter().sum();
        if (sum - 1.0).abs() > 1e-9 {
            anyhow::bail!("split_shares' shares add up to {sum}, not 1");
        }
        let pieces = {
            let mut s = this.run.lock();
            let mut at = s.at(this.id)?;
            let last = shares.iter().rposition(|x| *x > 0.0).expect("shares adding to 1 have one over 0");
            let mut left: f64 = shares[..=last].iter().sum();
            let mut pieces: Vec<Option<UnitId>> = Vec::with_capacity(shares.len());
            for (k, &share) in shares.iter().enumerate() {
                if share <= 0.0 {
                    pieces.push(None);
                } else if k == last {
                    pieces.push(Some(s.column.units()[at].id));
                } else {
                    let split = s.column.split(at, Amount::Fraction(share / left), End::Top).map_err(|e| anyhow::anyhow!(e.to_string()))?;
                    pieces.push(Some(s.column.units()[split.piece].id));
                    at = split.rest.expect("a share less than what's left leaves a rest");
                    left -= share;
                }
            }
            let how = format!("shares {}", shares.iter().map(|x| figure(*x)).collect::<Vec<_>>().join(", "));
            settle(&mut s, this.id, how, &pieces);
            pieces
        };
        note(&this.run.log, Event::Read { what: format!("{} split by shares", this), value: ScriptValue::Text(format!("{} pieces", pieces.iter().flatten().count())) });
        Ok(this.run.list(pieces, heap))
    }

    /// As a formula's `unit.place_onto` (decision 5): a schedule field's value written on the leaf of the block these
    /// levels name, not the unit's own; or, with `unit=top`, on the leaves another unit of the column is written on,
    /// shared by its benches as its own pieces are (a blast's drill and blast on its top unit's leaves).
    fn place_onto<'v>(this: &AllocUnit, #[starlark(require = pos)] field: &str, #[starlark(require = pos)] value: Value<'v>, #[starlark(kwargs)] leaf: starlark::values::dict::UnpackDictEntries<String, Value<'v>>) -> anyhow::Result<NoneType> {
        let onto_unit = match leaf.entries.iter().find(|(k, _)| k == "unit") {
            Some((_, v)) => Some(this.run.id_of(*v, "place_onto's unit=")?),
            None => None,
        };
        let levels: Vec<(String, Value<'v>)> = leaf.entries.iter().filter(|(k, _)| k != "unit").cloned().collect();
        if onto_unit.is_some() && !levels.is_empty() {
            anyhow::bail!("place_onto goes on a unit's leaves (unit=) or on the levels named, not both");
        }
        let Some(mut placed) = crate::handles::placed(&this.run.declared, field, value, &levels)? else { return Ok(NoneType) };
        placed.unit = onto_unit;
        note(&this.run.log, Event::Placed { field: placed.field.clone(), value: placed.value, onto: placed.onto.clone() });
        this.run.lock().placed.push((this.id, placed));
        Ok(NoneType)
    }
}

/// The pieces of a split take the unit's ending, and the split is noted.
fn settle(s: &mut State, unit: UnitId, how: String, pieces: &[Option<UnitId>]) {
    if let Some(&ends) = s.ends.get(&unit) {
        for id in pieces.iter().flatten() {
            s.ends.insert(*id, ends);
        }
    }
    s.splits.push(SplitMade { unit, how, pieces: pieces.to_vec() });
}

fn figure(x: f64) -> String {
    let s = format!("{x:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn number(v: Value<'_>, what: &str) -> anyhow::Result<f64> {
    match from_starlark(v, Kind::Number) {
        Ok(ScriptValue::Number(x)) => Ok(x),
        Ok(_) => anyhow::bail!("{what} takes numbers, not None"),
        Err(why) => anyhow::bail!("{what} {why}"),
    }
}

impl AllocUnit {
    fn read(&self, name: &str) -> Option<ScriptValue> {
        self.run.lock().read(self.id, name, &self.run.declared)
    }

    fn origin(&self) -> Option<usize> {
        let s = self.run.lock();
        s.column.position(self.id).map(|at| s.column.units()[at].origin as usize)
    }
}

#[starlark_value(type = "unit")]
impl<'v> StarlarkValue<'v> for AllocUnit {
    fn get_methods() -> Option<&'static starlark::environment::Methods> {
        starlark::methods_static!(ALLOC_UNIT_METHODS = alloc_unit_methods);
        Some(ALLOC_UNIT_METHODS.methods())
    }

    fn equals(&self, other: Value<'v>) -> starlark::Result<bool> {
        Ok(other.downcast_ref::<AllocUnit>().is_some_and(|o| o.id == self.id && Arc::ptr_eq(&o.run.state, &self.run.state)))
    }

    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "block" => {
                let values = self.origin().and_then(|o| self.run.lock().blocks.get(o).cloned());
                return Some(heap.alloc(Parts { kind: "block", values, log: self.run.log.clone() }));
            }
            // The unit above or below in the column as it stands now (decision 0115), None at the top or foot.
            "above" | "below" => {
                let id = {
                    let s = self.run.lock();
                    let at = s.column.position(self.id)?;
                    let k = if attribute == "above" { at.checked_sub(1) } else { Some(at + 1) };
                    k.and_then(|k| s.column.units().get(k)).map(|u| u.id)
                };
                return Some(id.map_or_else(Value::new_none, |id| heap.alloc(self.run.unit(id))));
            }
            "p" => {
                let values = self.origin().and_then(|o| self.run.lock().parameters.get(o).cloned()).unwrap_or_default();
                return Some(heap.alloc(Params { values, log: self.run.log.clone(), lookups: Some(self.run.declared.lookups.clone()), reads: Some((self.run.reads.clone(), Some(self.id))) }));
            }
            _ => {}
        }
        let value = self.read(attribute)?;
        note(&self.run.log, Event::Read { what: format!("{self}.{attribute}"), value: value.clone() });
        Some(to_starlark(&value, heap))
    }

    fn has_attr(&self, attribute: &str, _heap: Heap<'v>) -> bool {
        matches!(attribute, "block" | "p" | "above" | "below") || self.read(attribute).is_some()
    }

    fn dir_attr(&self) -> Vec<String> {
        let mut names: Vec<String> = self.run.declared.fields.iter().map(|f| f.name.clone()).collect();
        names.extend(self.run.declared.labels.iter().cloned());
        names.extend(["block", "p", "above", "below", "became_kind", "section_id", "rom_id", "block_name"].map(String::from));
        names
    }

    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let Some(name) = index.unpack_str() else {
            return Err(starlark::Error::new_other(anyhow::anyhow!("a unit's field is named in words, not {}", index.to_repr())));
        };
        match self.get_attr(name, heap) {
            Some(v) if !matches!(name, "block" | "p") => Ok(v),
            _ => Err(starlark::Error::new_other(anyhow::anyhow!("`{name}` isn't a field of this dataflow{}", crate::check::did_you_mean(name, self.run.declared.fields.iter().map(|f| f.name.as_str()))))),
        }
    }

    fn set_at(&self, index: Value<'v>, new_value: Value<'v>) -> starlark::Result<()> {
        let Some(name) = index.unpack_str() else {
            return Err(starlark::Error::new_other(anyhow::anyhow!("a unit's field is named in words, not {}", index.to_repr())));
        };
        self.set_attr(name, new_value)
    }

    /// Sets a field or word on the unit in the column. The volume is of record: a split shares it, nothing sets it.
    fn set_attr(&self, attribute: &str, new_value: Value<'v>) -> starlark::Result<()> {
        let fail = |why: String| Err(starlark::Error::new_other(anyhow::anyhow!(why)));
        let Some(field) = self.run.declared.fields.iter().find(|f| f.name == attribute) else {
            return fail(if self.run.declared.is_label(attribute) {
                format!("`{attribute}` is a label of the unit, not a field a script sets")
            } else {
                format!("`{attribute}` isn't a field of this dataflow{}", crate::check::did_you_mean(attribute, self.run.declared.fields.iter().map(|f| f.name.as_str())))
            });
        };
        let value = match from_starlark(new_value, field.kind) {
            Ok(v) => v,
            Err(why) => return fail(format!("`{attribute}` {why}")),
        };
        let words = self.to_string();
        {
            let mut s = self.run.lock();
            let Some(at) = s.column.position(self.id) else { return fail("a unit went missing from the column".into()) };
            match &value {
                ScriptValue::Text(w) => s.column.unit_mut(at).set_word(attribute, Some(w.clone())),
                ScriptValue::None if field.kind == Kind::Text => s.column.unit_mut(at).set_word(attribute, None),
                v => {
                    let i = s.column.fields().at(attribute).map_err(|e| starlark::Error::new_other(anyhow::anyhow!(e.to_string())))?;
                    if i == s.column.fields().volume() {
                        return fail(format!("it sets {attribute} on {words}: the volume is of record; split the unit to share it"));
                    }
                    s.column.unit_mut(at).set(i, if let ScriptValue::Number(x) = v { *x } else { f64::NAN });
                }
            }
        }
        note(&self.run.log, Event::Set { field: format!("{words}.{attribute}"), value });
        Ok(())
    }
}
