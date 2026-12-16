//! An object a run names that isn't in the project any more, named in the refusal with what took it away, not by its id
//! alone (decision 0059).

use std::collections::HashSet;
use std::fmt;

use zd_core::{ChangeKind, ObjectId, ObjectKind, RunId};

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

impl fmt::Display for Gone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(kind) = self.kind {
            write!(f, "the {} ", crate::builtin::object::kind_words(kind))?;
        }
        write!(f, "'{}' isn't in the project any more: ", self.name)?;
        match &self.how {
            How::Deleted { by } => write!(f, "{by} deleted it"),
            How::Undone { made_by } => write!(f, "the {made_by} run that made it was undone"),
        }
    }
}

impl Session {
    /// A refusal as it's given: one for an object that's gone names it and what took it away. One for an id this
    /// project never held stays as it was.
    pub(crate) fn name_the_gone(&self, refusal: CommandError) -> CommandError {
        match refusal {
            CommandError::MissingObject(id) => self.gone(id).map_or(refusal, CommandError::Gone),
            other => other,
        }
    }

    /// What became of an object that isn't in the project, from the run log; none if it's there, or never was.
    fn gone(&self, id: ObjectId) -> Option<Gone> {
        if self.project().object(id).is_some() {
            return None;
        }
        let log = self.log();
        let was = self.project().last_live(id);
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
