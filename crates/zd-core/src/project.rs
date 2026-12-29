//! The project: every revision of every object, the layers, and the history of applied runs.
//!
//! Revisions are shared and never change. An edit adds the next revision of the same object and a
//! delete adds a tombstone, so undo steps back exactly and redo steps forward again without
//! re-running any command (decision 0004).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::display::{self, Colouring, Contours, Display, Look, ReservesFilter};
use crate::{Attributes, Body, ColourLook, ColourRule, FieldLegend, HiddenRow, Layer, LayerId, Object, ObjectId, RunId, object_fits};

/// One change a command asks for. A run's changes apply together or not at all.
#[derive(Debug, Clone)]
pub enum Change {
    /// A new object on the named layer; the layer is created if it does not exist.
    Create { name: String, layer: String, attributes: Attributes, body: Body },
    /// A new object with an id the run chose, so other changes in the same run can point at it (a table's own copy of
    /// a parameter table its setup names, the Build Plan's "Recipe and library plan"). An id already in the project, or
    /// made earlier in the run, is refused.
    CreateAs { id: ObjectId, name: String, layer: String, attributes: Attributes, body: Body },
    /// The next revision of an object. Fields left `None` carry over. `base` is the revision the
    /// command read, so a change worked out from a stale revision is refused.
    Revise {
        id: ObjectId,
        base: u32,
        name: Option<String>,
        layer: Option<String>,
        attributes: Option<Attributes>,
        body: Option<Body>,
    },
    /// Deletes an object by adding a tombstone revision; undo brings it back.
    Delete { id: ObjectId, base: u32 },
    /// A new layer. Creating a layer that already exists is an error. `id` names it up front, so a change in the same
    /// run can point at it (a table's own layer, `table.take_in`); none, a new id.
    CreateLayer { name: String, colour: Option<[u8; 3]>, id: Option<LayerId> },
    /// A layer's new name or colour. Fields left `None` carry over.
    ReviseLayer { id: LayerId, name: Option<String>, colour: Option<[u8; 3]> },
    /// Removes a layer, which must hold nothing once this run's changes are counted.
    DeleteLayer { id: LayerId },
}

impl Change {
    /// The next revision of `object` with a new body.
    pub fn revise_body(object: &Object, body: Body) -> Change {
        Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(body) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Created,
    Revised,
    Deleted,
}

/// One revision a run added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedChange {
    pub id: ObjectId,
    pub revision: u32,
    pub change: ChangeKind,
    pub name: String,
}

/// What applying a run's changes did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    pub changes: Vec<AppliedChange>,
    pub layers_created: Vec<Layer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    MissingObject(ObjectId),
    /// An object made with an id that's already taken.
    DuplicateId(ObjectId),
    Deleted(ObjectId),
    /// The command read revision `base`, but the object has moved on to `current`.
    Stale { id: ObjectId, base: u32, current: u32 },
    DuplicateLayer(String),
    MissingLayer(LayerId),
    /// A layer can go only when nothing is left on it.
    LayerInUse(String),
    EmptyName,
    /// A revision may not turn a string into a surface, or the like.
    KindChanged(ObjectId),
    /// One run may change each object only once.
    ChangedTwice(ObjectId),
    /// A saved project lists the same object or layer twice, or an object on a missing layer.
    Corrupt(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectError::MissingObject(id) => write!(f, "no object {id}"),
            ProjectError::DuplicateId(id) => write!(f, "object {id} already exists"),
            ProjectError::Deleted(id) => write!(f, "object {id} has been deleted"),
            ProjectError::Stale { id, base, current } => {
                write!(f, "object {id} is at revision {current}, but the command read revision {base}")
            }
            ProjectError::DuplicateLayer(name) => write!(f, "layer '{name}' already exists"),
            ProjectError::MissingLayer(id) => write!(f, "no layer {id}"),
            ProjectError::LayerInUse(name) => write!(f, "layer '{name}' still has objects on it"),
            ProjectError::EmptyName => write!(f, "names cannot be empty"),
            ProjectError::KindChanged(id) => write!(f, "a revision cannot change the kind of object {id}"),
            ProjectError::ChangedTwice(id) => write!(f, "object {id} is changed twice in one run"),
            ProjectError::Corrupt(message) => write!(f, "saved project is inconsistent: {message}"),
        }
    }
}

impl std::error::Error for ProjectError {}

/// One step of an object's history: a revision, or a tombstone where it was deleted.
#[derive(Debug, Clone)]
struct Entry {
    revision: u32,
    object: Option<Arc<Object>>,
}

/// A layer as it stood and as a run left it (`None` if removed), with its place in the list. Whether
/// it's shown is display state, so undo and redo leave that as it is.
#[derive(Debug, Clone)]
struct LayerEdit {
    place: usize,
    before: Layer,
    after: Option<Layer>,
}

/// Everything one run added, kept so undo can take it off and redo can put it back.
#[derive(Debug, Clone)]
struct Transaction {
    run: RunId,
    layers: Vec<Layer>,
    layer_edits: Vec<LayerEdit>,
    entries: Vec<(ObjectId, Entry)>,
}

const LAYER_COLOURS: [[u8; 3]; 6] =
    [[168, 145, 107], [91, 107, 125], [140, 154, 166], [201, 162, 39], [111, 143, 95], [176, 96, 80]];

/// Cloned only to change a project something is still reading: a run (decision 0060), during which the app changes nothing,
/// or prices being tried (0135), during which it may. Objects are shared, so a copy is of what lists them.
#[derive(Debug, Default, Clone)]
pub struct Project {
    layers: Vec<Layer>,
    histories: HashMap<ObjectId, Vec<Entry>>,
    /// Object ids in creation order, for listing.
    order: Vec<ObjectId>,
    done: Vec<Transaction>,
    undone: Vec<Transaction>,
    /// Objects hidden one by one. Display state, saved with the project; shared so a snap can read it
    /// without holding the project.
    hidden: Arc<HashSet<ObjectId>>,
    /// How objects and layers look, and the layers' filters: display state, saved with the project.
    display: Display,
    /// Objects a layer's filter leaves out (decision 0088, workstream 3), worked out again when an object, a layer or a
    /// filter changes. Not saved: the filters are.
    filtered: Arc<HashSet<ObjectId>>,
    /// The solids on a legend's hidden rows (decision 0140), as last worked out from their values. Not saved: the rows are.
    off_legend: Arc<HashSet<ObjectId>>,
    /// What isn't drawn, snapped to or cut by a section: the hidden, the filtered out and those on a legend's hidden rows. Shared as `hidden` is.
    concealed: Arc<HashSet<ObjectId>>,
    /// The names of objects deleted before the project was opened, by id, read from its run log: a saved table may still
    /// name one (decision 0059). Not saved: the run log is.
    gone_names: Arc<HashMap<ObjectId, String>>,
    /// See [`Project::generation`]. Not saved.
    generation: u64,
}

/// A number no project has held before.
fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Project {
    pub fn new() -> Self {
        Project { generation: next_generation(), ..Project::default() }
    }

    /// A number that changes with every change to the project, a layer shown or hidden included,
    /// and that no other project has held: what is worked out from a project can be kept against it.
    /// A look (colour, opacity) leaves it alone, as nothing worked out from a project depends on one.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// A project rebuilt from saved layers and objects (each at its saved revision, in listing
    /// order). The undo history starts empty: it does not survive closing a project.
    pub fn from_saved(layers: Vec<Layer>, objects: Vec<Object>) -> Result<Project, ProjectError> {
        let mut project = Project::new();
        for layer in layers {
            non_empty(&layer.name)?;
            if project.layers.iter().any(|l| l.id == layer.id || l.name == layer.name) {
                return Err(ProjectError::Corrupt(format!("layer '{}' listed twice", layer.name)));
            }
            project.layers.push(layer);
        }
        for object in objects {
            non_empty(&object.name)?;
            if project.layer(object.layer).is_none() {
                return Err(ProjectError::Corrupt(format!("object '{}' is on a missing layer", object.name)));
            }
            if object.revision == 0 || project.histories.contains_key(&object.id) {
                return Err(ProjectError::Corrupt(format!("object {} listed twice or at revision 0", object.id)));
            }
            project.order.push(object.id);
            project.histories.insert(object.id, vec![Entry { revision: object.revision, object: Some(Arc::new(object)) }]);
        }
        Ok(project)
    }

    /// The same project with these objects hidden, as saved.
    pub fn with_hidden(mut self, ids: impl IntoIterator<Item = ObjectId>) -> Project {
        self.hidden = Arc::new(ids.into_iter().collect());
        self.conceal();
        self
    }

    /// The same project with these looks and filters, as saved.
    pub fn with_display(mut self, display: Display) -> Project {
        self.display = display;
        self.refilter();
        self
    }

    /// Sets a layer's filter: attribute or measure name to the comma list it may hold, as the bench rules type them
    /// (decision 0088). Blank lists are dropped, and a filter of nothing takes the layer's away. What doesn't fit, on the
    /// layer and the layers under it (`Pit` over `Pit\Strips`), isn't drawn, snapped to or cut by a section, as hidden;
    /// a command that names it still takes it. Display state only: not a change, not undone. Returns whether it changed.
    pub fn set_layer_filter(&mut self, id: LayerId, when: BTreeMap<String, String>) -> bool {
        if self.layer(id).is_none() {
            return false;
        }
        let when: BTreeMap<String, String> = when.into_iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, v)| !k.is_empty() && !v.is_empty()).collect();
        if self.display.filters.get(&id).map_or(when.is_empty(), |was| *was == when) {
            return false;
        }
        if when.is_empty() {
            self.display.filters.remove(&id);
        } else {
            self.display.filters.insert(id, when);
        }
        self.refilter();
        self.generation = next_generation();
        true
    }

    /// Carries a reserves table's leaves filter to the view (decision 0090), or takes it away (None): the solids on the
    /// table's leaves that the filter leaves out, and with `coal_only` the waste on those it keeps, are drawn, snapped
    /// to and cut as hidden, as a layer's filter leaves them out. Solids on no leaf of the table are left as they are.
    /// One at a time; worked out again when the table runs again. Display state only: not undone. Returns whether it
    /// changed.
    pub fn set_reserves_filter(&mut self, filter: Option<ReservesFilter>) -> bool {
        let filter = filter
            .map(|f| ReservesFilter { when: f.when.into_iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, v)| !k.is_empty() && !v.is_empty()).collect(), ..f })
            .filter(|f| !f.when.is_empty() || f.coal_only);
        if self.display.reserves == filter {
            return false;
        }
        self.display.reserves = filter;
        self.refilter();
        self.generation = next_generation();
        true
    }

    /// The units table's field sets as a planner named them (Reserves case plan, decision 12), in place of those there:
    /// each name given once (case aside) and none a built-in set's, its fields named, each once, trimmed. Display state:
    /// saved with the project, not undone. True where they changed.
    pub fn set_field_sets(&mut self, sets: Vec<display::FieldSet>) -> Result<bool, String> {
        let mut out: Vec<display::FieldSet> = Vec::with_capacity(sets.len());
        for set in sets {
            let name = set.name.trim().to_string();
            if name.is_empty() {
                return Err("a field set has no name".into());
            }
            if display::BUILT_IN_FIELD_SETS.iter().any(|b| b.eq_ignore_ascii_case(&name)) {
                return Err(format!("{name} is one of the table's own field sets: name yours another way"));
            }
            if out.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("two field sets are named {name}"));
            }
            let mut fields: Vec<String> = Vec::new();
            for f in set.fields.iter().map(|f| f.trim()).filter(|f| !f.is_empty()) {
                if !fields.iter().any(|g| g == f) {
                    fields.push(f.to_string());
                }
            }
            if fields.is_empty() {
                return Err(format!("{name} shows no fields"));
            }
            out.push(display::FieldSet { name, fields });
        }
        if self.display.field_sets == out {
            return Ok(false);
        }
        self.display.field_sets = out;
        self.generation = next_generation();
        Ok(true)
    }

    /// A layer's own filter, if it has one.
    pub fn layer_filter(&self, id: LayerId) -> Option<&BTreeMap<String, String>> {
        self.display.filters.get(&id)
    }

    /// Whether a layer's filter, its own or one over it, leaves this object out.
    pub fn is_filtered_out(&self, id: ObjectId) -> bool {
        self.filtered.contains(&id)
    }

    /// Every object a layer's filter leaves out.
    pub fn filtered_out(&self) -> &Arc<HashSet<ObjectId>> {
        &self.filtered
    }

    /// Whether an object isn't drawn, snapped to or cut by a section: hidden, or left out by a filter.
    pub fn is_concealed(&self, id: ObjectId) -> bool {
        self.concealed.contains(&id)
    }

    /// Every object not drawn, snapped to or cut by a section: the hidden and the filtered out.
    pub fn concealed(&self) -> &Arc<HashSet<ObjectId>> {
        &self.concealed
    }

    /// Works out again what the filters leave out: each layer's filter, and those of the layers it's under by name,
    /// read on each object on it, its attributes then its measures.
    fn refilter(&mut self) {
        if self.display.filters.is_empty() && self.display.reserves.is_none() {
            if !self.filtered.is_empty() {
                self.filtered = Arc::default();
            }
            return self.conceal();
        }
        let mut filtered = self.reserves_filtered();
        let filters: Vec<(&str, &BTreeMap<String, String>)> = self.display.filters.iter().filter_map(|(id, when)| self.layer(*id).map(|l| (l.name.as_str(), when))).collect();
        let under: HashMap<LayerId, Vec<&BTreeMap<String, String>>> = self
            .layers
            .iter()
            .map(|l| (l.id, filters.iter().filter(|(name, _)| l.name == *name || l.name.strip_prefix(*name).is_some_and(|rest| rest.starts_with('\\'))).map(|(_, when)| *when).collect::<Vec<_>>()))
            .filter(|(_, whens)| !whens.is_empty())
            .collect();
        filtered.extend(self.objects().filter(|o| under.get(&o.layer).is_some_and(|whens| !whens.iter().all(|when| object_fits(when, o)))).map(|o| o.id));
        self.filtered = Arc::new(filtered);
        self.conceal();
    }

    /// What a reserves table's filter in the view leaves out (decision 0090): the solids on its leaves it doesn't keep,
    /// and with `coal_only` the waste on those it does. Nothing when the table is gone.
    fn reserves_filtered(&self) -> HashSet<ObjectId> {
        let Some(f) = &self.display.reserves else { return HashSet::new() };
        let Some(table) = self.object(f.table) else { return HashSet::new() };
        let Body::Table(t) = &table.body else { return HashSet::new() };
        let leaves = crate::leaves::TableLeaves::new(t, &table.attributes, &f.when);
        self.objects()
            .filter(|o| matches!(o.body, Body::Solid(_)))
            .filter(|o| leaves.leaf(&o.attributes).is_some_and(|leaf| !leaves.keeps(&leaf) || (f.coal_only && crate::leaves::is_waste(&o.attributes))))
            .map(|o| o.id)
            .collect()
    }

    /// The hidden, the filtered out and those on a legend's hidden rows together.
    fn conceal(&mut self) {
        let more = [&self.filtered, &self.off_legend];
        self.concealed = if more.iter().all(|m| m.is_empty()) { self.hidden.clone() } else { Arc::new(self.hidden.iter().chain(more.into_iter().flat_map(|m| m.iter())).copied().collect()) };
    }

    /// Sets what solids are coloured by (decision 0140), in place of what was. Display state only: not a change, not
    /// undone. Refused where two lines say of the same layer and material. Returns whether it changed.
    pub fn set_colouring(&mut self, rules: Vec<ColourRule>) -> Result<bool, String> {
        crate::colours::check_rules(&rules, &|l| self.layer(l).is_some())?;
        let changed = self.display.colours.rules != rules;
        self.display.colours.rules = rules;
        Ok(changed)
    }

    /// Sets a field's legend, one a field for the whole project (decision 0140). Display state only.
    pub fn set_legend(&mut self, legend: FieldLegend) -> Result<bool, String> {
        self.display.colours.set_legend(legend)
    }

    /// Sets which rows of the legends are hidden. Their solids are worked out from their values:
    /// [`Project::set_off_legend`]. Display state only. Returns whether they changed.
    pub fn set_hidden_rows(&mut self, rows: Vec<HiddenRow>) -> bool {
        let mut kept: Vec<HiddenRow> = Vec::with_capacity(rows.len());
        for r in rows {
            if !kept.iter().any(|k| k.field.eq_ignore_ascii_case(&r.field) && k.row.is(&r.row)) {
                kept.push(r);
            }
        }
        let changed = self.display.colours.hidden != kept;
        self.display.colours.hidden = kept;
        changed
    }

    /// Sets the looks saved by name, each name once, case aside. Display state only. Returns whether they changed.
    pub fn set_colour_looks(&mut self, looks: Vec<ColourLook>) -> Result<bool, String> {
        let layers: HashSet<LayerId> = self.layers.iter().map(|l| l.id).collect();
        self.display.colours.set_looks(looks, &|l| layers.contains(&l))
    }

    /// A saved look by its name, case aside, without its lines for layers since deleted. Refused where no look has the name.
    pub fn colour_look(&self, name: &str) -> Result<ColourLook, String> {
        let looks = &self.display.colours.looks;
        let mut look = looks.iter().find(|l| l.name.eq_ignore_ascii_case(name.trim())).cloned().ok_or_else(|| format!("no look is named {}", name.trim()))?;
        look.rules.retain(|r| r.on.is_none_or(|l| self.layer(l).is_some()));
        Ok(look)
    }

    /// Puts a saved look on: what each layer is coloured by and the rows hidden, a layer since deleted passed over.
    /// Refused where no look has the name.
    pub fn show_colour_look(&mut self, name: &str) -> Result<bool, String> {
        let look = self.colour_look(name)?;
        let changed = self.set_colouring(look.rules)?;
        Ok(self.set_hidden_rows(look.hidden) || changed)
    }

    /// The solids on the legends' hidden rows, as worked out: not drawn, snapped to or cut by a section, as hidden ones
    /// aren't. Returns whether they changed.
    pub fn set_off_legend(&mut self, solids: HashSet<ObjectId>) -> bool {
        if *self.off_legend == solids {
            return false;
        }
        self.off_legend = Arc::new(solids);
        self.conceal();
        self.generation = next_generation();
        true
    }

    /// The solids on the legends' hidden rows, as last worked out.
    pub fn off_legend(&self) -> &Arc<HashSet<ObjectId>> {
        &self.off_legend
    }

    /// Whether an object would be drawn but for the legends' hidden rows: its layer on, it not hidden or filtered out.
    pub fn is_shown_but_for_legends(&self, object: &Object) -> bool {
        self.layer(object.layer).is_some_and(|l| l.visible) && !self.hidden.contains(&object.id) && !self.filtered.contains(&object.id)
    }

    /// How objects and layers look. An object deleted keeps its look here, so undoing the delete brings
    /// it back as it was.
    pub fn display(&self) -> &Display {
        &self.display
    }

    /// Sets how live objects are coloured, how see-through they are, or both. Display state only: not a
    /// change, not undone. An opacity is held to 0 to 1. Returns how many changed.
    pub fn set_looks(&mut self, ids: &[ObjectId], colouring: Option<Colouring>, opacity: Option<f64>) -> usize {
        let opacity = match opacity.map(display::opacity) {
            Some(None) => return 0,
            Some(Some(o)) => Some(o),
            None => None,
        };
        let live: Vec<ObjectId> = ids.iter().copied().filter(|&id| self.object(id).is_some()).collect();
        let mut changed = 0;
        for id in live {
            let was = self.display.look(id);
            let look = Look { colouring: colouring.unwrap_or(was.colouring), opacity: opacity.unwrap_or(was.opacity) };
            changed += usize::from(self.display.set_look(id, look));
        }
        changed
    }

    /// Sets how see-through a layer is, held to 0 to 1; it multiplies its objects' opacity. Display state
    /// only. Returns whether it changed.
    pub fn set_layer_opacity(&mut self, id: LayerId, opacity: f64) -> bool {
        match display::opacity(opacity) {
            Some(opacity) if self.layer(id).is_some() => self.display.set_layer_opacity(id, opacity),
            _ => false,
        }
    }

    /// The Tables side's tabs and their layout, as the app's dock writes them (decision 0117, decision 4). Display state
    /// only: saved with the project, not undone, and nothing to redraw. Returns whether it changed.
    pub fn set_table_tabs(&mut self, tabs: Option<serde_json::Value>) -> bool {
        if self.display.table_tabs == tabs {
            return false;
        }
        self.display.table_tabs = tabs;
        true
    }

    /// Puts `side`'s list of what's on show in front (decision 0123, SS5): the layers' ticks and the objects hidden one by
    /// one as that side last left them, the side in front now keeping its own until it's in front again. A side never in
    /// front before starts with what's on show now. Display state only: not a change, not undone. Returns whether the
    /// side in front changed.
    pub fn show_side(&mut self, side: &str) -> bool {
        let side = side.trim();
        if side.is_empty() || self.display.front == side {
            return false;
        }
        let leaving = display::OnShow { layers_off: self.layers.iter().filter(|l| !l.visible).map(|l| l.id).collect(), hidden: self.hidden.iter().copied().collect() };
        let leaving_side = std::mem::replace(&mut self.display.front, side.to_string());
        self.display.sides.insert(leaving_side, leaving);
        if let Some(arriving) = self.display.sides.remove(side) {
            for layer in &mut self.layers {
                layer.visible = !arriving.layers_off.contains(&layer.id);
            }
            self.hidden = Arc::new(arriving.hidden.into_iter().collect());
            self.conceal();
        }
        self.generation = next_generation();
        true
    }

    /// The side whose list of what's on show is live (decision 0123, SS5).
    pub fn side_in_front(&self) -> &str {
        &self.display.front
    }

    /// Sets the bands of colour by RL. Display state only. Returns whether it changed; an interval that
    /// isn't a positive number of metres changes nothing.
    pub fn set_contours(&mut self, contours: Contours) -> bool {
        if !contours.is_valid() || self.display.contours == contours {
            return false;
        }
        self.display.contours = contours;
        true
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_named(&self, name: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.name == name)
    }

    /// Display state only: not a change, not undone.
    pub fn set_layer_visible(&mut self, id: LayerId, visible: bool) -> bool {
        match self.layers.iter_mut().find(|l| l.id == id) {
            Some(layer) => {
                layer.visible = visible;
                self.generation = next_generation();
                true
            }
            None => false,
        }
    }

    /// Shows or hides live objects one by one. Display state only: not a change, not undone. Hidden means
    /// not drawn, snapped to or cut by a section; a command that names the object still takes it. Showing
    /// an object on a layer that's off brings the layer on with only that object showing, as nothing else
    /// on it was showing before. Returns how many changed.
    pub fn set_objects_visible(&mut self, ids: &[ObjectId], visible: bool) -> usize {
        let live: Vec<(ObjectId, LayerId)> = ids.iter().filter_map(|&id| self.object(id).map(|o| (id, o.layer))).collect();
        let off: HashSet<LayerId> = live.iter().map(|&(_, layer)| layer).filter(|&layer| visible && self.layer(layer).is_some_and(|l| !l.visible)).collect();
        let changing: HashSet<ObjectId> = live.iter().filter(|&&(id, layer)| off.contains(&layer) || self.is_hidden(id) == visible).map(|&(id, _)| id).collect();
        if changing.is_empty() {
            return 0;
        }
        let named: HashSet<ObjectId> = live.iter().map(|&(id, _)| id).collect();
        let others: Vec<ObjectId> = self.objects().filter(|o| off.contains(&o.layer) && !named.contains(&o.id)).map(|o| o.id).collect();
        let hidden = Arc::make_mut(&mut self.hidden);
        hidden.extend(others);
        for id in &changing {
            if visible {
                hidden.remove(id);
            } else {
                hidden.insert(*id);
            }
        }
        for layer in self.layers.iter_mut().filter(|l| off.contains(&l.id)) {
            layer.visible = true;
        }
        self.conceal();
        self.generation = next_generation();
        changing.len()
    }

    pub fn is_hidden(&self, id: ObjectId) -> bool {
        self.hidden.contains(&id)
    }

    /// Every object hidden one by one. An object deleted while hidden stays here, so undoing the delete
    /// brings it back hidden.
    pub fn hidden(&self) -> &Arc<HashSet<ObjectId>> {
        &self.hidden
    }

    /// The current revision of a live object.
    pub fn object(&self, id: ObjectId) -> Option<&Arc<Object>> {
        self.histories.get(&id)?.last()?.object.as_ref()
    }

    /// The last revision an object had, deleted or not. None once its run is undone, and for one deleted before the
    /// project was opened, as a file keeps no deleted objects.
    pub fn last_live(&self, id: ObjectId) -> Option<&Arc<Object>> {
        self.histories.get(&id)?.iter().rev().find_map(|e| e.object.as_ref())
    }

    /// The name an object has, or had last where it's been deleted, this session or before it was opened. None for one
    /// the project never held.
    pub fn last_name(&self, id: ObjectId) -> Option<&str> {
        self.last_live(id).map(|o| o.name.as_str()).or_else(|| self.gone_names.get(&id).map(String::as_str))
    }

    /// The project with the names of what was deleted before it was opened, for [`Project::last_name`].
    pub fn with_gone_names(mut self, names: HashMap<ObjectId, String>) -> Project {
        self.gone_names = Arc::new(names);
        self
    }

    /// Any revision still in the history.
    pub fn revision(&self, id: ObjectId, revision: u32) -> Option<&Arc<Object>> {
        self.histories.get(&id)?.iter().find(|e| e.revision == revision)?.object.as_ref()
    }

    /// Live objects at their current revision, in creation order.
    pub fn objects(&self) -> impl Iterator<Item = &Arc<Object>> {
        self.order.iter().filter_map(|&id| self.object(id))
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Applies one run's changes together, or none of them if any is refused. A new run clears
    /// the redo stack; a run that changes nothing (a report, or a file written) adds no undo step.
    pub fn apply(&mut self, run: RunId, changes: Vec<Change>) -> Result<Applied, ProjectError> {
        let mut staged = Staged { project: self, run, layers: Vec::new(), layer_edits: Vec::new(), entries: Vec::new(), touched: HashSet::new(), applied: Applied::default() };
        for change in changes {
            staged.stage(change)?;
        }
        let Staged { layers, layer_edits, entries, mut applied, .. } = staged;
        if layers.is_empty() && layer_edits.is_empty() && entries.is_empty() {
            return Ok(applied);
        }
        applied.layers_created = layers.clone();
        let transaction = Transaction { run, layers, layer_edits, entries };
        self.push(&transaction);
        self.done.push(transaction);
        self.undone.clear();
        self.refilter();
        self.generation = next_generation();
        Ok(applied)
    }

    /// Takes the last run off; returns its id.
    pub fn undo(&mut self) -> Option<RunId> {
        let transaction = self.done.pop()?;
        let mut gone = HashSet::new();
        for (id, entry) in transaction.entries.iter().rev() {
            let history = self.histories.get_mut(id).expect("undone object has a history");
            let popped = history.pop().expect("undone revision is in the history");
            debug_assert_eq!(popped.revision, entry.revision);
            if history.is_empty() {
                self.histories.remove(id);
                gone.insert(*id);
            }
        }
        self.order.retain(|o| !gone.contains(o));
        for edit in transaction.layer_edits.iter().rev() {
            match self.layers.iter_mut().find(|l| l.id == edit.before.id) {
                Some(layer) => *layer = Layer { visible: layer.visible, ..edit.before.clone() },
                None => self.layers.insert(edit.place.min(self.layers.len()), edit.before.clone()),
            }
        }
        let added: HashSet<LayerId> = transaction.layers.iter().map(|l| l.id).collect();
        self.layers.retain(|l| !added.contains(&l.id));
        let run = transaction.run;
        self.undone.push(transaction);
        self.refilter();
        self.generation = next_generation();
        Some(run)
    }

    /// How many runs undo can take off.
    pub fn undo_steps(&self) -> usize {
        self.done.len()
    }

    /// Makes the runs applied since undo could take off `since` of them one undo step, under `run`: a workflow run's
    /// steps undo and redo together (decision 0065). Returns how many runs were joined.
    pub fn join_since(&mut self, since: usize, run: RunId) -> usize {
        if self.done.len() <= since {
            return 0;
        }
        let parts: Vec<Transaction> = self.done.drain(since..).collect();
        let joined = parts.len();
        let mut whole = Transaction { run, layers: Vec::new(), layer_edits: Vec::new(), entries: Vec::new() };
        for part in parts {
            whole.layers.extend(part.layers);
            whole.layer_edits.extend(part.layer_edits);
            whole.entries.extend(part.entries);
        }
        self.done.push(whole);
        joined
    }

    /// Puts the last undone run back; returns its id.
    pub fn redo(&mut self) -> Option<RunId> {
        let transaction = self.undone.pop()?;
        self.push(&transaction);
        let run = transaction.run;
        self.done.push(transaction);
        self.refilter();
        self.generation = next_generation();
        Some(run)
    }

    fn push(&mut self, transaction: &Transaction) {
        self.layers.extend(transaction.layers.iter().cloned());
        for (id, entry) in &transaction.entries {
            let history = self.histories.entry(*id).or_default();
            if history.is_empty() {
                self.order.push(*id);
            }
            history.push(entry.clone());
        }
        for edit in &transaction.layer_edits {
            match (&edit.after, self.layers.iter_mut().find(|l| l.id == edit.before.id)) {
                (Some(after), Some(layer)) => *layer = Layer { visible: layer.visible, ..after.clone() },
                _ => self.layers.retain(|l| l.id != edit.before.id),
            }
        }
    }

    fn current(&self, id: ObjectId) -> Result<(u32, &Arc<Object>), ProjectError> {
        let last = self.histories.get(&id).and_then(|h| h.last()).ok_or(ProjectError::MissingObject(id))?;
        let object = last.object.as_ref().ok_or(ProjectError::Deleted(id))?;
        Ok((last.revision, object))
    }
}

/// A run's changes checked against the project before anything is applied.
struct Staged<'a> {
    project: &'a Project,
    run: RunId,
    layers: Vec<Layer>,
    layer_edits: Vec<LayerEdit>,
    entries: Vec<(ObjectId, Entry)>,
    touched: HashSet<ObjectId>,
    applied: Applied,
}

impl Staged<'_> {
    fn stage(&mut self, change: Change) -> Result<(), ProjectError> {
        match change {
            Change::CreateLayer { name, colour, id } => {
                let taken = id.is_some_and(|id| self.project.layers.iter().chain(&self.layers).any(|l| l.id == id));
                if self.layer_id(&name).is_some() || taken {
                    return Err(ProjectError::DuplicateLayer(name));
                }
                self.add_layer(name, colour, id)?;
            }
            Change::ReviseLayer { id, name, colour } => {
                let (place, before) = self.existing_layer(id)?;
                if let Some(name) = &name {
                    non_empty(name)?;
                    if *name != before.name && self.layer_id(name).is_some() {
                        return Err(ProjectError::DuplicateLayer(name.clone()));
                    }
                }
                let after = Layer { name: name.unwrap_or_else(|| before.name.clone()), colour: colour.unwrap_or(before.colour), ..before.clone() };
                self.layer_edits.push(LayerEdit { place, before, after: Some(after) });
            }
            Change::DeleteLayer { id } => {
                let (place, before) = self.existing_layer(id)?;
                let staying_off: HashSet<ObjectId> = self.entries.iter().filter(|(_, e)| e.object.as_ref().is_none_or(|o| o.layer != id)).map(|(id, _)| *id).collect();
                let arriving = self.entries.iter().any(|(_, e)| e.object.as_ref().is_some_and(|o| o.layer == id));
                if arriving || self.project.objects().any(|o| o.layer == id && !staying_off.contains(&o.id)) {
                    return Err(ProjectError::LayerInUse(before.name));
                }
                self.layer_edits.push(LayerEdit { place, before, after: None });
            }
            Change::CreateAs { id, name, layer, attributes, body } => {
                non_empty(&name)?;
                if self.project.object(id).is_some() || self.entries.iter().any(|(e, _)| *e == id) {
                    return Err(ProjectError::DuplicateId(id));
                }
                let layer = self.layer_or_create(layer)?;
                self.touched.insert(id);
                let object = Object { id, revision: 1, name: name.clone(), layer, provenance: self.run, attributes, body };
                self.entries.push((id, Entry { revision: 1, object: Some(Arc::new(object)) }));
                self.applied.changes.push(AppliedChange { id, revision: 1, change: ChangeKind::Created, name });
            }
            Change::Create { name, layer, attributes, body } => {
                non_empty(&name)?;
                let layer = self.layer_or_create(layer)?;
                let id = ObjectId::new();
                self.touched.insert(id);
                let object = Object { id, revision: 1, name: name.clone(), layer, provenance: self.run, attributes, body };
                self.entries.push((id, Entry { revision: 1, object: Some(Arc::new(object)) }));
                self.applied.changes.push(AppliedChange { id, revision: 1, change: ChangeKind::Created, name });
            }
            Change::Revise { id, base, name, layer, attributes, body } => {
                let old = self.base(id, base)?;
                if body.as_ref().is_some_and(|b| b.kind() != old.kind()) {
                    return Err(ProjectError::KindChanged(id));
                }
                let name = name.unwrap_or_else(|| old.name.clone());
                non_empty(&name)?;
                let layer = match layer {
                    Some(layer) => self.layer_or_create(layer)?,
                    None => old.layer,
                };
                let object = Object {
                    id,
                    revision: base + 1,
                    name: name.clone(),
                    layer,
                    provenance: self.run,
                    attributes: attributes.unwrap_or_else(|| old.attributes.clone()),
                    body: body.unwrap_or_else(|| old.body.clone()),
                };
                self.entries.push((id, Entry { revision: base + 1, object: Some(Arc::new(object)) }));
                self.applied.changes.push(AppliedChange { id, revision: base + 1, change: ChangeKind::Revised, name });
            }
            Change::Delete { id, base } => {
                let name = self.base(id, base)?.name.clone();
                self.entries.push((id, Entry { revision: base + 1, object: None }));
                self.applied.changes.push(AppliedChange { id, revision: base + 1, change: ChangeKind::Deleted, name });
            }
        }
        Ok(())
    }

    /// The object at revision `base`, checking it is still current and untouched by this run.
    fn base(&mut self, id: ObjectId, base: u32) -> Result<Arc<Object>, ProjectError> {
        if !self.touched.insert(id) {
            return Err(ProjectError::ChangedTwice(id));
        }
        let (current, object) = self.project.current(id)?;
        if current != base {
            return Err(ProjectError::Stale { id, base, current });
        }
        Ok(object.clone())
    }

    /// A layer already in the project, with its place in the list.
    fn existing_layer(&self, id: LayerId) -> Result<(usize, Layer), ProjectError> {
        let place = self.project.layers.iter().position(|l| l.id == id).ok_or(ProjectError::MissingLayer(id))?;
        Ok((place, self.project.layers[place].clone()))
    }

    fn layer_id(&self, name: &str) -> Option<LayerId> {
        self.project.layer_named(name).or_else(|| self.layers.iter().find(|l| l.name == name)).map(|l| l.id)
    }

    fn layer_or_create(&mut self, name: String) -> Result<LayerId, ProjectError> {
        match self.layer_id(&name) {
            Some(id) => Ok(id),
            None => self.add_layer(name, None, None),
        }
    }

    fn add_layer(&mut self, name: String, colour: Option<[u8; 3]>, id: Option<LayerId>) -> Result<LayerId, ProjectError> {
        non_empty(&name)?;
        let n = self.project.layers.len() + self.layers.len();
        let layer = Layer { id: id.unwrap_or_default(), name, colour: colour.unwrap_or(LAYER_COLOURS[n % LAYER_COLOURS.len()]), visible: true };
        let id = layer.id;
        self.layers.push(layer);
        Ok(id)
    }
}

fn non_empty(name: &str) -> Result<(), ProjectError> {
    if name.trim().is_empty() { Err(ProjectError::EmptyName) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Polyline;

    fn line(points: &[[f64; 3]]) -> Body {
        Body::String(Polyline { vertices: points.to_vec(), closed: false })
    }

    fn create(name: &str, layer: &str, body: Body) -> Change {
        Change::Create { name: name.into(), layer: layer.into(), attributes: Attributes::new(), body }
    }

    fn vertices(o: &Object) -> Vec<[f64; 3]> {
        match &o.body {
            Body::String(p) => p.vertices.clone(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn create_revise_delete_then_undo_and_redo() {
        let mut p = Project::new();
        let a = p.apply(RunId::new(), vec![create("toe", "design", line(&[[0.0; 3], [1.0, 0.0, 0.0]]))]).unwrap();
        let id = a.changes[0].id;
        assert_eq!(a.layers_created.len(), 1, "layer 'design' made on demand");
        let v1 = p.object(id).unwrap().clone();

        let moved = line(&[[0.0; 3], [2.0, 0.0, 0.0]]);
        p.apply(RunId::new(), vec![Change::revise_body(&v1, moved)]).unwrap();
        assert_eq!(p.object(id).unwrap().revision, 2);
        assert_eq!(vertices(&v1), vec![[0.0; 3], [1.0, 0.0, 0.0]], "revision 1 is untouched");
        assert!(Arc::ptr_eq(p.revision(id, 1).unwrap(), &v1));

        p.apply(RunId::new(), vec![Change::Delete { id, base: 2 }]).unwrap();
        assert!(p.object(id).is_none());
        assert_eq!(p.objects().count(), 0);

        p.undo();
        assert_eq!(p.object(id).unwrap().revision, 2, "delete undone");
        p.undo();
        assert_eq!(p.object(id).unwrap().revision, 1, "edit undone");
        p.undo();
        assert!(p.object(id).is_none() && p.layers().is_empty(), "creation and its layer undone");
        assert!(!p.can_undo());

        p.redo();
        p.redo();
        assert_eq!(vertices(p.object(id).unwrap()), vec![[0.0; 3], [2.0, 0.0, 0.0]]);
        assert_eq!(p.layers().len(), 1);
    }

    #[test]
    fn a_refused_run_changes_nothing() {
        let mut p = Project::new();
        let a = p.apply(RunId::new(), vec![create("toe", "design", line(&[[0.0; 3], [1.0, 0.0, 0.0]]))]).unwrap();
        let id = a.changes[0].id;
        // Second change is stale (base 7): the first must not land either, nor its new layer.
        let err = p
            .apply(
                RunId::new(),
                vec![create("crest", "other", line(&[[0.0; 3], [0.0, 1.0, 0.0]])), Change::Delete { id, base: 7 }],
            )
            .unwrap_err();
        assert_eq!(err, ProjectError::Stale { id, base: 7, current: 1 });
        assert_eq!(p.objects().count(), 1);
        assert_eq!(p.layers().len(), 1);
        assert!(p.apply(RunId::new(), vec![Change::Delete { id, base: 1 }, Change::Delete { id, base: 1 }]).is_err());
        assert!(p.object(id).is_some(), "changed-twice run refused whole");
        let solid_body = Body::Grid(Arc::new(crate::Grid::from_fn([0.0, 0.0], [1.0, 1.0], 2, 2, |_, _| 0.0)));
        assert_eq!(
            p.apply(RunId::new(), vec![Change::revise_body(p.object(id).unwrap(), solid_body)]).unwrap_err(),
            ProjectError::KindChanged(id)
        );
        assert_eq!(p.apply(RunId::new(), vec![Change::CreateLayer { name: "design".into(), colour: None, id: None }]).unwrap_err(), ProjectError::DuplicateLayer("design".into()));
    }

    /// A layer named up front (a table's own layer, `table.take_in`): an object created on it by name in the same run lands
    /// there, the id taken twice is refused, and undo takes the layer away.
    #[test]
    fn a_layer_given_its_id_up_front_is_the_one_made() {
        let mut p = Project::new();
        let own = LayerId::new();
        let body = Body::Grid(Arc::new(crate::Grid::from_fn([0.0, 0.0], [1.0, 1.0], 2, 2, |_, _| 0.0)));
        let applied = p
            .apply(RunId::new(), vec![
                Change::CreateLayer { name: "Strip 3 solids".into(), colour: None, id: Some(own) },
                Change::Create { name: "g".into(), layer: "Strip 3 solids".into(), attributes: Attributes::new(), body },
            ])
            .unwrap();
        assert_eq!(p.layer_named("Strip 3 solids").map(|l| l.id), Some(own));
        assert_eq!(p.object(applied.changes[0].id).unwrap().layer, own);
        assert_eq!(p.apply(RunId::new(), vec![Change::CreateLayer { name: "another".into(), colour: None, id: Some(own) }]).unwrap_err(), ProjectError::DuplicateLayer("another".into()));
        p.undo();
        assert!(p.layer_named("Strip 3 solids").is_none());
    }

    /// Live objects as (id, revision, name, vertices), in creation order.
    fn snapshot(p: &Project) -> Vec<(ObjectId, u32, String, Vec<[f64; 3]>)> {
        p.objects().map(|o| (o.id, o.revision, o.name.clone(), vertices(o))).collect()
    }

    #[test]
    fn undo_and_redo_retrace_one_hundred_random_runs_exactly() {
        let mut p = Project::new();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut snapshots = vec![snapshot(&p)];
        for step in 0..100 {
            let live: Vec<Arc<Object>> = p.objects().cloned().collect();
            let change = match (live.is_empty(), next(3)) {
                (true, _) | (_, 0) => create(&format!("s{step}"), &format!("L{}", next(3)), line(&[[step as f64, 0.0, 0.0], [0.0, step as f64, 0.0]])),
                (_, 1) => {
                    let o = &live[next(live.len())];
                    let mut v = vertices(o);
                    v.push([next(100) as f64, next(100) as f64, 1.5]);
                    Change::revise_body(o, line(&v))
                }
                _ => {
                    let o = &live[next(live.len())];
                    Change::Delete { id: o.id, base: o.revision }
                }
            };
            p.apply(RunId::new(), vec![change]).unwrap();
            snapshots.push(snapshot(&p));
        }
        for expected in snapshots.iter().rev().skip(1) {
            p.undo().unwrap();
            assert_eq!(&snapshot(&p), expected);
        }
        assert!(p.undo().is_none() && p.layers().is_empty());
        for expected in snapshots.iter().skip(1) {
            p.redo().unwrap();
            assert_eq!(&snapshot(&p), expected);
        }
    }

    #[test]
    fn runs_joined_as_one_undo_step_undo_and_redo_together() {
        // A workflow run's steps (decision 0065): random runs creating, revising and deleting objects and renaming
        // layers, joined in groups of up to five; undo and redo step a whole group, and retrace it exactly.
        let mut p = Project::new();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let layers = |p: &Project| p.layers().iter().map(|l| (l.id, l.name.clone())).collect::<Vec<_>>();
        let mut snapshots = vec![(snapshot(&p), layers(&p))];
        let mut groups = Vec::new();
        for group in 0..30 {
            let since = p.undo_steps();
            let runs = 1 + next(5);
            for step in 0..runs {
                let live: Vec<Arc<Object>> = p.objects().cloned().collect();
                let change = match (live.is_empty(), next(4)) {
                    (true, _) | (_, 0) => create(&format!("g{group}s{step}"), &format!("L{}", next(4)), line(&[[step as f64, 0.0, 0.0], [0.0, group as f64, 0.0]])),
                    (_, 1) => {
                        let o = &live[next(live.len())];
                        let mut v = vertices(o);
                        v.push([next(100) as f64, next(100) as f64, 2.5]);
                        Change::revise_body(o, line(&v))
                    }
                    (_, 2) => {
                        let layer = &p.layers()[next(p.layers().len())];
                        Change::ReviseLayer { id: layer.id, name: Some(format!("{} g{group}", layer.name)), colour: None }
                    }
                    _ => {
                        let o = &live[next(live.len())];
                        Change::Delete { id: o.id, base: o.revision }
                    }
                };
                p.apply(RunId::new(), vec![change]).unwrap();
            }
            let run = RunId::new();
            assert_eq!(p.join_since(since, run), runs);
            assert_eq!(p.undo_steps(), since + 1);
            groups.push(run);
            snapshots.push((snapshot(&p), layers(&p)));
        }
        assert_eq!(p.join_since(p.undo_steps(), RunId::new()), 0, "nothing new, nothing joined");
        for (expected, run) in snapshots.iter().rev().skip(1).zip(groups.iter().rev()) {
            assert_eq!(p.undo(), Some(*run));
            assert_eq!(&(snapshot(&p), layers(&p)), expected);
        }
        assert!(p.undo().is_none() && p.layers().is_empty());
        for expected in snapshots.iter().skip(1) {
            p.redo().unwrap();
            assert_eq!(&(snapshot(&p), layers(&p)), expected);
        }
    }

    #[test]
    fn a_new_run_clears_redo() {
        let mut p = Project::new();
        p.apply(RunId::new(), vec![create("a", "L", line(&[[0.0; 3], [1.0; 3]]))]).unwrap();
        p.undo();
        assert!(p.can_redo());
        p.apply(RunId::new(), vec![create("b", "L", line(&[[0.0; 3], [1.0; 3]]))]).unwrap();
        assert!(!p.can_redo());
    }

    #[test]
    fn a_run_that_changes_nothing_adds_no_undo_step() {
        let mut p = Project::new();
        p.apply(RunId::new(), vec![create("a", "L", line(&[[0.0; 3], [1.0; 3]]))]).unwrap();
        p.undo();
        let applied = p.apply(RunId::new(), Vec::new()).unwrap();
        assert!(applied.changes.is_empty());
        assert!(!p.can_undo(), "nothing to undo");
        assert!(p.can_redo(), "and the redo stack is kept");
    }

    #[test]
    fn the_generation_moves_with_every_change_and_with_nothing_else() {
        let mut p = Project::new();
        assert_ne!(p.generation(), Project::new().generation(), "no two projects share one");
        let mut seen = vec![p.generation()];
        let mut moved = |p: &Project, why: &str| {
            assert!(!seen.contains(&p.generation()), "{why}");
            seen.push(p.generation());
        };
        let a = p.apply(RunId::new(), vec![create("a", "L", line(&[[0.0; 3], [1.0; 3]]))]).unwrap();
        moved(&p, "a run");
        let layer = p.object(a.changes[0].id).unwrap().layer;
        p.set_layer_visible(layer, false);
        moved(&p, "a layer hidden");
        p.undo();
        moved(&p, "an undo");
        p.redo();
        moved(&p, "a redo");

        let before = p.generation();
        p.apply(RunId::new(), Vec::new()).unwrap();
        assert_eq!(p.generation(), before, "a run that changes nothing");
        p.objects().count();
        assert_eq!(p.generation(), before, "reading");
    }

    #[test]
    fn each_side_keeps_its_own_list_of_what_is_on_show() {
        let mut p = Project::new();
        let made = p
            .apply(RunId::new(), vec![create("toe", "Strings", line(&[[0.0; 3], [1.0; 3]])), create("crest", "Strings", line(&[[0.0; 3], [2.0; 3]])), create("topo", "Topography", line(&[[0.0; 3], [3.0; 3]]))])
            .unwrap();
        let [toe, crest, topo] = [0, 1, 2].map(|k| made.changes[k].id);
        let strings = p.layer_named("Strings").unwrap().id;
        let topography = p.layer_named("Topography").unwrap().id;
        assert_eq!(p.side_in_front(), display::DESIGN_SIDE);
        p.set_objects_visible(&[crest], false);

        // The Schedule side first starts with what Design shows; ticks there leave Design's alone.
        let g = p.generation();
        assert!(p.show_side("schedule"));
        assert_ne!(p.generation(), g, "what's on show changed, so what's worked out from it is worked out again");
        assert!(p.is_hidden(crest) && p.layer(strings).unwrap().visible, "Schedule starts as Design was");
        p.set_objects_visible(&[crest], true);
        p.set_objects_visible(&[topo], false);
        p.set_layer_visible(strings, false);
        assert!(!p.show_side("schedule"), "already in front");

        assert!(p.show_side("design"));
        assert!(p.layer(strings).unwrap().visible && p.layer(topography).unwrap().visible, "Design's ticks as it left them");
        assert!(p.is_hidden(crest) && !p.is_hidden(topo) && !p.is_hidden(toe), "Design's hidden objects as it left them");
        assert!(p.is_concealed(crest) && !p.is_concealed(topo), "what isn't drawn or snapped to follows");

        // A layer made on Design shows on Schedule too; Schedule's own ticks come back.
        p.apply(RunId::new(), vec![create("ramp", "Ramps", line(&[[0.0; 3], [4.0; 3]]))]).unwrap();
        let ramps = p.layer_named("Ramps").unwrap().id;
        assert!(p.show_side("schedule"));
        assert!(!p.layer(strings).unwrap().visible, "Schedule's tick off kept");
        assert!(p.layer(ramps).unwrap().visible, "a layer made on Design shows on Schedule");
        assert!(!p.is_hidden(crest) && p.is_hidden(topo));
        assert_eq!(p.display().sides.get(display::DESIGN_SIDE).map(|d| d.hidden.iter().copied().collect::<Vec<_>>()), Some(vec![crest]));
    }

    #[test]
    fn a_look_is_display_state_kept_through_undo_and_a_delete() {
        let mut p = Project::new();
        let a = p.apply(RunId::new(), vec![create("topo", "surfaces", line(&[[0.0; 3], [1.0; 3]])), create("roof", "surfaces", line(&[[0.0; 3], [2.0; 3]]))]).unwrap();
        let (topo, roof) = (a.changes[0].id, a.changes[1].id);
        let layer = p.object(topo).unwrap().layer;
        let generation = p.generation();
        assert_eq!(p.display().look(topo), Look { colouring: Colouring::ByRl, opacity: 1.0 }, "by RL and solid unless set");

        assert_eq!(p.set_looks(&[topo, roof], None, Some(0.5)), 2);
        assert_eq!(p.set_looks(&[topo], Some(Colouring::Layer), None), 1, "colouring alone leaves opacity");
        assert_eq!(p.display().look(topo), Look { colouring: Colouring::Layer, opacity: 0.5 });
        assert_eq!(p.set_looks(&[roof], None, Some(0.5)), 0, "the same look again changes nothing");
        assert_eq!(p.set_looks(&[roof], None, Some(f64::NAN)), 0, "an opacity that isn't a number changes nothing");
        assert_eq!(p.set_looks(&[roof], None, Some(3.0)), 1);
        assert_eq!(p.display().look(roof).opacity, 1.0, "held to 1");
        assert!(!p.display().objects.contains_key(&roof), "a default look isn't kept");
        assert_eq!(p.set_looks(&[ObjectId::new()], None, Some(0.2)), 0, "only live objects");

        assert!(p.set_layer_opacity(layer, 0.25));
        assert!(!p.set_layer_opacity(LayerId::new(), 0.25), "only layers that exist");
        assert_eq!(p.display().layer_opacity(layer), 0.25);

        let contours = Contours { interval: Some(5.0), edge_lines: true, shared: true };
        assert!(p.set_contours(contours));
        assert!(!p.set_contours(Contours { interval: Some(0.0), ..contours }), "an interval must be positive");
        assert!(!p.set_contours(Contours { interval: Some(-5.0), ..contours }));
        assert_eq!(p.display().contours, contours);
        assert_eq!(p.generation(), generation, "a look leaves the generation, so nothing is worked out again");

        let base = p.object(topo).unwrap().revision;
        p.apply(RunId::new(), vec![Change::Delete { id: topo, base }]).unwrap();
        p.undo();
        assert_eq!(p.display().look(topo), Look { colouring: Colouring::Layer, opacity: 0.5 }, "a delete undone comes back as it looked");
        p.undo();
        assert!(p.object(topo).is_none());
        assert_eq!(p.display().layer_opacity(layer), 0.25, "undo leaves a look alone");
    }

    /// A reserves table's filter in the view (decision 0090). The table holds four leaves of strip 1: B1 U 100 (coal
    /// 1,000 m³), B1 U 110 (none), B1 L (500) and B2 U (2,000), of case Base. Solids: a coal and a waste piece on B1 U 100,
    /// one on each other leaf, one of another case on B1 U 100, and a strip solid (no block) on no leaf. Coal volume >0
    /// leaves out only the solid on B1 U 110; Coal solids only also leaves out the waste on B1 U 100. The other case's and
    /// the strip's are never touched. The table run again (revised) is read again; the table deleted takes it away.
    #[test]
    fn a_reserves_tables_filter_leaves_out_the_solids_on_the_leaves_it_does_not_keep() {
        use crate::{AttrValue, ColumnValues, Solid, Table, TableColumn, TriMesh};
        let t = |w: &[&str]| w.iter().map(|w| (!w.is_empty()).then(|| w.to_string())).collect::<Vec<_>>();
        let table = |coal: [f64; 4]| {
            Body::Table(Arc::new(Table {
                columns: vec![
                    TableColumn::text("strip", t(&["1", "1", "1", "1"])),
                    TableColumn::text("block", t(&["B1", "B1", "B1", "B2"])),
                    TableColumn::text("seam", t(&["U", "U", "L", "U"])),
                    TableColumn::text("bench", t(&["100", "110", "", ""])),
                    TableColumn { name: "Insitu\\Coal\\volume".into(), unit: "m3".into(), rule: None, basis: None, kind: crate::ColumnKind::Written, values: ColumnValues::Number(coal.map(Some).to_vec()) },
                ],
                calculated: Vec::new(),
                objects: false,
                levels: ["strip", "block", "seam", "bench"].iter().map(|l| crate::TableLevel::new(l)).collect(),
                ..Default::default()
            }))
        };
        let solid = || Body::Solid(Solid::new(TriMesh::new(vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])).unwrap());
        let piece = |name: &str, words: &[(&str, &str)]| Change::Create {
            name: name.into(),
            layer: "blocks".into(),
            attributes: words.iter().map(|(k, v)| (k.to_string(), if *k == "strip" { AttrValue::Number(v.parse().unwrap()) } else { AttrValue::Text(v.to_string()) })).collect(),
            body: solid(),
        };
        let mut p = Project::new();
        let made = p
            .apply(
                RunId::new(),
                vec![
                    create("Reserves", "tables", table([1_000.0, 0.0, 500.0, 2_000.0])),
                    piece("coal", &[("strip", "1"), ("block", "B1"), ("seam", "U"), ("bench", "100"), ("material", "coal")]),
                    piece("waste", &[("strip", "1"), ("block", "B1"), ("seam", "U"), ("bench", "100"), ("material", "waste")]),
                    piece("no coal", &[("strip", "1"), ("block", "B1"), ("seam", "U"), ("bench", "110"), ("material", "coal")]),
                    piece("L", &[("strip", "1"), ("block", "B1"), ("seam", "L"), ("material", "coal")]),
                    piece("B2", &[("strip", "1"), ("block", "B2"), ("seam", "U"), ("material", "coal")]),
                    piece("other case", &[("strip", "1"), ("block", "B1"), ("seam", "U"), ("bench", "100"), ("material", "waste"), ("case", "60")]),
                    piece("strip", &[("strip", "1")]),
                ],
            )
            .unwrap();
        let ids: Vec<ObjectId> = made.changes.iter().map(|c| c.id).collect();
        let (tid, solids) = (ids[0], &ids[1..]);
        let out = |p: &Project| solids.iter().map(|&id| p.is_filtered_out(id)).collect::<Vec<_>>();
        let when = |k: &str, v: &str| [(k.to_string(), v.to_string())].into_iter().collect::<BTreeMap<_, _>>();

        assert!(p.set_reserves_filter(Some(ReservesFilter { table: tid, when: when("Insitu\\coal\\volume", ">0"), coal_only: false })));
        assert_eq!(out(&p), [false, false, true, false, false, false, false], "only the leaf with no coal is out");
        assert!(p.is_concealed(solids[2]) && !p.is_hidden(solids[2]));
        assert!(p.set_reserves_filter(Some(ReservesFilter { table: tid, when: when("Insitu\\coal\\volume", ">0"), coal_only: true })));
        assert_eq!(out(&p), [false, true, true, false, false, false, false], "and the waste on a leaf kept");
        assert!(!p.set_reserves_filter(Some(ReservesFilter { table: tid, when: when("Insitu\\coal\\volume", ">0"), coal_only: true })), "the same filter");
        assert!(p.set_reserves_filter(Some(ReservesFilter { table: tid, when: BTreeMap::new(), coal_only: true })));
        assert_eq!(out(&p), [false, true, false, false, false, false, false], "Coal solids only on its own: every bench's waste out");
        p.set_reserves_filter(Some(ReservesFilter { table: tid, when: when("Insitu\\coal\\volume", ">0"), coal_only: false }));

        // The table run again: B1 U 110 now has coal, B2 U none.
        let v1 = p.object(tid).unwrap().clone();
        p.apply(RunId::new(), vec![Change::revise_body(&v1, table([1_000.0, 300.0, 500.0, 0.0]))]).unwrap();
        assert_eq!(out(&p), [false, false, false, false, true, false, false], "worked out again from the table's new values");

        assert!(!p.set_reserves_filter(Some(ReservesFilter { table: tid, when: when("seam", " "), coal_only: false })) || p.display().reserves.is_none(), "a blank filter is no filter");
        p.set_reserves_filter(Some(ReservesFilter { table: tid, when: when("Insitu\\coal\\volume", ">0"), coal_only: false }));
        p.apply(RunId::new(), vec![Change::Delete { id: tid, base: 2 }]).unwrap();
        assert_eq!(out(&p), [false; 7], "the table gone, nothing is left out");
        assert!(p.set_reserves_filter(None) && p.filtered_out().is_empty());
    }

    /// The units table's field sets (Reserves case plan, decision 12): named once each, none a built-in set's, their
    /// fields trimmed and each once; saved as display state and read back.
    #[test]
    fn field_sets_are_named_once_and_kept_as_display_state() {
        use crate::display::FieldSet;
        let set = |name: &str, fields: &[&str]| FieldSet { name: name.into(), fields: fields.iter().map(|f| f.to_string()).collect() };
        let mut p = Project::new();
        assert_eq!(p.set_field_sets(vec![set(" Haul ", &["volume", " tonnes", "volume", ""])]), Ok(true));
        assert_eq!(p.display().field_sets, vec![set("Haul", &["volume", "tonnes"])]);
        assert_eq!(p.set_field_sets(vec![set("Haul", &["volume", "tonnes"])]), Ok(false), "the same sets");
        assert!(p.set_field_sets(vec![set("All", &["volume"])]).unwrap_err().contains("table's own"));
        assert!(p.set_field_sets(vec![set("a", &["volume"]), set("A", &["ash"])]).unwrap_err().contains("two field sets"));
        assert!(p.set_field_sets(vec![set("b", &[" "])]).unwrap_err().contains("shows no fields"));
        assert_eq!(p.display().field_sets.len(), 1, "a refused change leaves them");
        let back: crate::Display = serde_json::from_str(&serde_json::to_string(p.display()).unwrap()).unwrap();
        assert_eq!(back.field_sets, p.display().field_sets);
        assert!(!serde_json::to_string(&crate::Display::default()).unwrap().contains("field_sets"), "none, none written");
    }
}
