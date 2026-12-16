//! An object a run names that isn't in the project any more, named in the refusal with what took it away, not by its id
//! alone (decision 0059).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use zd_core::{Body, ChangeKind, Object, ObjectId, ObjectKind, Project, RunId};

use crate::{CommandError, LogEntry, RunRecord, RunStatus, Session};

/// An object that was in the project and isn't now.
#[derive(Debug, Clone, PartialEq)]
pub struct Gone {
    pub id: ObjectId,
    /// Its name as the run log last had it.
    pub name: String,
    /// What it was. Not known once the project has been saved and opened since: a file keeps no deleted objects.
    pub kind: Option<ObjectKind>,
    pub how: How,
}

/// What took it away, by the command's name.
#[derive(Debug, Clone, PartialEq)]
pub enum How {
    /// A run deleted it.
    Deleted { by: String },
    /// The run that made it was undone.
    Undone { made_by: String },
}

/// How many objects that are gone a workflow step names before it counts the rest. Each is looked up in the run log, so
/// a step that picked thousands of blocks doesn't search it for every one.
const NAMED: usize = 5;

impl Gone {
    /// What it was: "the string 'toe'", or its name alone where what it was isn't known.
    fn what(&self) -> String {
        match self.kind {
            Some(kind) => format!("the {} '{}'", crate::builtin::object::kind_words(kind), self.name),
            None => format!("'{}'", self.name),
        }
    }

    /// Its name in a list, with what became of it: "Factors (deleted since)".
    pub(crate) fn since(&self) -> String {
        match self.how {
            How::Deleted { .. } => format!("{} (deleted since)", self.name),
            How::Undone { .. } => format!("{} (undone since)", self.name),
        }
    }
}

impl fmt::Display for Gone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} isn't in the project any more: ", self.what())?;
        match &self.how {
            How::Deleted { by } => write!(f, "{by} deleted it"),
            How::Undone { made_by } => write!(f, "the {made_by} run that made it was undone"),
        }
    }
}

impl Session {
    /// A refusal as it's given: one for an object that's gone names it and what took it away. One for an id this
    /// project never held stays as it was.
    pub fn name_the_gone(&self, refusal: CommandError) -> CommandError {
        name_the_gone(self.project(), self.log(), refusal)
    }

    /// An object as it is now, for a view of it; one that's gone is refused by its name and what took it away.
    pub fn live(&self, id: ObjectId) -> Result<&Arc<Object>, CommandError> {
        self.project().object(id).ok_or_else(|| self.name_the_gone(CommandError::MissingObject(id)))
    }

    /// The name of each object that's gone, with what became of it, "Factors (deleted since)", for a list that still names
    /// it. None for one that's there, or that the run log doesn't know.
    pub fn names_since(&self, ids: &[ObjectId]) -> Vec<Option<String>> {
        ids.iter().map(|&id| self.gone(id).map(|g| g.since())).collect()
    }

    /// Why a view of a schedule was refused: that the schedule, or the table it schedules, is gone where one is, else
    /// what the view said.
    pub fn why_no_schedule_view(&self, schedule: ObjectId, said: String) -> String {
        let project = self.project();
        let Some(o) = project.object(schedule) else {
            return self.gone(schedule).map_or(said, |g| g.to_string());
        };
        let table = match &o.body {
            Body::Schedule(s) => s.table,
            _ => None,
        };
        match table.filter(|&id| project.object(id).is_none()) {
            None => said,
            Some(id) => match self.gone(id) {
                Some(g) => format!("{}'s table is gone: {g}", o.name),
                None => format!("{}'s table is gone", o.name),
            },
        }
    }

    /// What took several objects away, for a workflow step that can't find them: "object.delete deleted the string
    /// 'toe'; undoing string.offset took away 'Toe 1' and 'Toe 2'", the first few named and the rest counted. Nothing
    /// where the run log knows none of those.
    pub(crate) fn what_took(&self, ids: &[ObjectId]) -> Option<String> {
        let gone: Vec<Gone> = ids.iter().take(NAMED).filter_map(|&id| self.gone(id)).collect();
        let mut by_cause: Vec<(&How, Vec<String>)> = Vec::new();
        for g in &gone {
            match by_cause.iter_mut().find(|(how, _)| *how == &g.how) {
                Some((_, what)) => what.push(g.what()),
                None => by_cause.push((&g.how, vec![g.what()])),
            }
        }
        let mut said: Vec<String> = by_cause
            .iter()
            .map(|(how, what)| match how {
                How::Deleted { by } => format!("{by} deleted {}", listed(what)),
                How::Undone { made_by } => format!("undoing {made_by} took away {}", listed(what)),
            })
            .collect();
        if said.is_empty() {
            return None;
        }
        if ids.len() > gone.len() {
            said.push(format!("and {} more", ids.len() - gone.len()));
        }
        Some(said.join("; "))
    }

    /// What became of an object that isn't in the project.
    fn gone(&self, id: ObjectId) -> Option<Gone> {
        gone(self.project(), self.log(), id)
    }
}

/// A refusal as it's given, by the project and its log: see [`Session::name_the_gone`].
pub(crate) fn name_the_gone(project: &Project, log: &[LogEntry], refusal: CommandError) -> CommandError {
    match refusal {
        CommandError::MissingObject(id) => gone(project, log, id).map_or(refusal, CommandError::Gone),
        other => other,
    }
}

/// An object's name for a view that lists what something reads: its name as it is now, or where it's gone the name it
/// had last and what became of it, "Factors (deleted since)". `unknown` where the run log doesn't know it.
pub(crate) fn name_now_or_last(project: &Project, log: &[LogEntry], id: ObjectId, unknown: &str) -> String {
    match project.object(id) {
        Some(o) => o.name.clone(),
        None => gone(project, log, id).map_or_else(|| unknown.to_string(), |g| g.since()),
    }
}

/// The last name of everything the run log made that isn't in the project, for a project just opened to keep: its file
/// holds no deleted objects, and what a table reads may be one.
pub(crate) fn names_of_the_gone(project: &Project, log: &[LogEntry]) -> HashMap<ObjectId, String> {
    let mut names = HashMap::new();
    for e in log {
        if let LogEntry::Run(r) = e
            && r.status == RunStatus::Ok
        {
            for o in r.outputs.iter().filter(|o| project.object(o.id).is_none()) {
                names.insert(o.id, o.name.clone());
            }
        }
    }
    names
}

/// What became of an object that isn't in the project, from the run log; none if it's there, or never was.
pub(crate) fn gone(project: &Project, log: &[LogEntry], id: ObjectId) -> Option<Gone> {
    if project.object(id).is_some() {
        return None;
    }
    let was = project.last_live(id);
    let opened = log.iter().rposition(|e| matches!(e, LogEntry::Opened { .. })).unwrap_or(0);
    let change = |r: &RunRecord| r.outputs.iter().rev().find(|o| o.id == id).map(|o| o.change);
    let runs = || {
        log.iter().enumerate().rev().filter_map(|(at, e)| match e {
            LogEntry::Run(r) if r.status == RunStatus::Ok => Some((at, r)),
            _ => None,
        })
    };
    let name = runs().find_map(|(_, r)| r.outputs.iter().rev().find(|o| o.id == id)).map(|o| o.name.clone())?;
    let made = runs().find(|(_, r)| change(r) == Some(ChangeKind::Created));
    // The project keeps what was deleted since it was opened, so one made since and not kept was undone.
    let undone = was.is_none() && made.is_some_and(|(at, _)| at >= opened);
    let taken_off = undone_runs(log);
    let deleted = runs().find(|(_, r)| change(r) == Some(ChangeKind::Deleted) && !taken_off.contains(&r.run)).filter(|_| !undone);
    let how = match deleted {
        Some((_, r)) => How::Deleted { by: r.command.clone() },
        None => How::Undone { made_by: made?.1.command.clone() },
    };
    Some(Gone { id, name, kind: was.map(|o| o.kind()), how })
}

/// "a", "a and b", "a, b and c".
fn listed(words: &[String]) -> String {
    match words {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => words.concat(),
    }
}

/// The runs undone and not redone since, a workflow run's steps with it.
fn undone_runs(log: &[LogEntry]) -> HashSet<RunId> {
    let mut out = crate::builtin::case_state::undone(log);
    for e in log {
        if let LogEntry::Workflow(w) = e
            && out.contains(&w.run)
        {
            out.extend(w.steps.iter().filter_map(|s| s.run));
        }
    }
    out
}
