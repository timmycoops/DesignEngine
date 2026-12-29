//! A schedule (decision 0120, workstream 2), a scenario in the app (decision 0130): the table it schedules and the
//! setup tables it reads, each a table of the project named by id, and the layer its results go on. Its processes,
//! rates, paths, equipment, dependencies, groups, reporting periods and reporting fields are its own parts (0130, decision 1): tables it owns, marked by the
//! `owner` attribute (`recipe::OWNER`), never listed in the Library, copied and deleted with it. The table it schedules,
//! its calendars, downtime and starting surface are inputs (decision 2), shared by any schedule that picks them. It
//! holds no rows of its own: what it reads is in its tables, edited as tables.

use serde::{Deserialize, Serialize};

use crate::ObjectId;

/// What a schedule reads, by id; a part not picked yet is none. Equipment, downtime, dependencies and groups may stay
/// none for good: with no dependencies table a schedule links its tasks by the three rules (process order, down the
/// stack, along the strip), and with no groups a block is its own group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    /// The table scheduled, ready for a schedule (0117).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processes: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rates: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendars: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downtime: Option<ObjectId>,
    /// The dependencies (D1): a row a rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dependencies: Option<ObjectId>,
    /// The groups (0122): a row a way to make groups of the table's leaves the rules read as levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<ObjectId>,
    /// The starting surface (decision 0123, SS3): the ground its mined-out topography starts from, a surface of the
    /// project. A copy may start from another survey.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<ObjectId>,
    /// Its reporting periods (decision 0130, S3): a row a grain and how far it runs (shifts to six months, days to two
    /// years, months to five, years after), the output cut into them when shown. None reads that default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periods: Option<ObjectId>,
    /// Its equipment paths (0130, S5): a row a line of a unit's path (unit or class, line, process, place, advance),
    /// what a unit may dig and in what order it goes after it. None, or a process no row names, lets every unit with a
    /// rate for it dig anywhere, in the table's order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths: Option<ObjectId>,
    /// Its reporting fields (0130, S4): a row a field of the scheduled table each task carries in proportion to what it
    /// dug, by the process named, beyond what each process did and the strip ratio. None reports only those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<ObjectId>,
    /// Its sorts (0133): a row a name and what it goes by, for a path line's `order`. None has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sorts: Option<ObjectId>,
    /// Its sets of dependencies (0134): a row a set and the pits that use it. None has every rule for every pit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sets: Option<ObjectId>,
    /// Its shared names (0134): a row a place a name stands for, the names in the deposit's order from the top down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<ObjectId>,
    /// The blender's (0135): what each product must be, a row a spec. None, and the scenario isn't blended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub products: Option<ObjectId>,
    /// Which of its processes dig the coal the blender is fed, a row each, and where its tonnes and stone are (0135).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<ObjectId>,
    /// What each product sells for from a date (0135, PC1). None, and nothing is valued.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prices: Option<ObjectId>,
    /// What its plant can run (0135, CB3): its standard densities and campaign rules. None, and only the ideal is worked out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant: Option<ObjectId>,
    /// Its ROM and product piles and the trains (0135, CB4), read where its plant has a feed rate. None, and every pile is
    /// empty at the start with room for any amount, and everything made is railed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stockpiles: Option<ObjectId>,
    /// How the coal washes (0135): curves by seam or place. An input, as the coal is the same in every scenario.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub washability: Option<ObjectId>,
    /// Its truck fleets (0136): how many trucks from which day, the hours they work and what one carries. None, and it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trucks: Option<ObjectId>,
    /// How long a truck's cycle takes (0136), the first row that fits a unit, a process, a place and a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycles: Option<ObjectId>,
    /// The dumps its waste goes to (0139): a table of dump blocks, their room and the order they're filled in. An input, as
    /// the ground they're drawn on is the same in every scenario. None, and where waste goes isn't followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dumps: Option<ObjectId>,
    /// Which waste goes to which dumps (0139), a line a row, the first that takes it with room going first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tips: Option<ObjectId>,
    /// What must be dug, or full, before a dump opens (0139).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub releases: Option<ObjectId>,
    /// The roads its waste is hauled on (0139): a string a row, its speed limit, its rolling resistance and the days it's open.
    /// None, and every cycle time is typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roads: Option<ObjectId>,
    /// How fast its trucks go by grade (0139), loaded and empty, a row a grade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speeds: Option<ObjectId>,
    /// What it costs (0139): a rate a row, for a truck hour, a unit's hour, a BCM, a tonne or a cube tipped. None changes what it digs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costs: Option<ObjectId>,
    /// Whether its trucks limit it (0136); not, and they're only counted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truck_limit: bool,
    /// How its trucks are shared when there aren't enough (0136): empty, the waste needed soonest first; `evenly`, each
    /// waste digger short by the same proportion.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub truck_share: String,
    /// Its levers (0137): the numbers of its setup worth trying low and high, a row each number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levers: Option<ObjectId>,
    /// Its cases (0137): each a name and the changes it makes to this setup, a row each. None changes the scenario itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cases: Option<ObjectId>,
    /// Its reports (0138): each a name, the sections it has in order, and the periods it's by, a row a section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports: Option<ObjectId>,
    /// How it's blended (0135, CB2): empty, again as it's run or an input changes; `by hand`, when asked; `off`, not.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub blend: String,
    /// What its products are made by (0135, PC1): empty, their rank; `price`, the most money.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub made_by: String,
    /// The layer its results are written on; empty is the schedule's own layer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub layer: String,
}

/// The parts a schedule owns (0130, decision 1): a table of its own each, copied with it and deleted with it.
pub const OWNED_PARTS: [&str; 26] = ["processes", "rates", "paths", "equipment", "dependencies", "sets", "names", "groups", "sorts", "periods", "fields", "products", "prices", "feed", "plant", "stockpiles", "trucks", "cycles", "tips", "releases", "roads", "speeds", "costs", "levers", "cases", "reports"];
/// The parts that are inputs (0130, decision 2): objects of the project any schedule may pick, never copied.
pub const SHARED_PARTS: [&str; 6] = ["table", "dumps", "calendars", "downtime", "surface", "washability"];
/// The parts the blender reads (0135): none of them changes what a schedule digs or when.
pub const BLEND_PARTS: [&str; 6] = ["products", "prices", "feed", "plant", "stockpiles", "washability"];

/// The parts its trucks are read from (0136), made when they're asked for, not with every schedule.
pub const TRUCK_PARTS: [&str; 2] = ["trucks", "cycles"];

/// The parts that say what goes to its dumps and when they open (0139), made when they're asked for.
pub const DUMP_PARTS: [&str; 2] = ["tips", "releases"];

/// The parts a load's cycle time is worked out from (0139), made when they're asked for.
pub const HAUL_PARTS: [&str; 2] = ["roads", "speeds"];

/// The part that says what it costs (0139): it changes nothing the scenario digs, and is made when it's asked for.
pub const COST_PARTS: [&str; 1] = ["costs"];

/// The parts that try changes on it (0137): none of them changes what the scenario itself digs or when, and each is made when
/// it's asked for, not with every schedule.
pub const CASE_PARTS: [&str; 2] = ["levers", "cases"];

/// The part that says what its reports show (0138): it changes nothing the scenario digs, and is made when it's asked for.
pub const REPORT_PARTS: [&str; 1] = ["reports"];

/// Whether a part is one a schedule owns.
pub fn is_owned_part(part: &str) -> bool {
    OWNED_PARTS.contains(&part)
}

impl Schedule {
    /// The tables it owns, with their part's name, in the setup's order.
    pub fn owned_parts(&self) -> Vec<(&'static str, ObjectId)> {
        self.parts().into_iter().filter(|(k, _)| is_owned_part(k)).collect()
    }

    /// Every table it names, with its part's name, in the setup's order.
    pub fn parts(&self) -> Vec<(&'static str, ObjectId)> {
        [("table", self.table), ("processes", self.processes), ("rates", self.rates), ("paths", self.paths), ("equipment", self.equipment), ("calendars", self.calendars), ("downtime", self.downtime), ("dependencies", self.dependencies), ("sets", self.sets), ("names", self.names), ("groups", self.groups), ("sorts", self.sorts), ("periods", self.periods), ("fields", self.fields), ("products", self.products), ("prices", self.prices), ("feed", self.feed), ("plant", self.plant), ("stockpiles", self.stockpiles), ("trucks", self.trucks), ("cycles", self.cycles), ("dumps", self.dumps), ("tips", self.tips), ("releases", self.releases), ("roads", self.roads), ("speeds", self.speeds), ("costs", self.costs), ("levers", self.levers), ("cases", self.cases), ("reports", self.reports), ("washability", self.washability)]
            .into_iter()
            .filter_map(|(k, id)| id.map(|id| (k, id)))
            .collect()
    }
}
