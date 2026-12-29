//! Several steps in one answer: what each one is, and which of them must be finished first.
//!
//! The shape is that of plan 309, so the cursors of change 307 can run the same steps side by side. Here they run one
//! after another. A step names its control, because the window it is meant for may not be open yet; the control is
//! looked up when the step's turn comes and has to be the only one of that name. That, and waiting a moment for a control
//! that is not there yet, is Opensky's `replay` (`app/workflows.js`, MIT, see THIRD_PARTY_NOTICES.md). The first
//! step that does not go as expected takes all the others with it: they were planned for a screen that never came.

use super::finish::{names, norm};
use super::prompt::{clean, NAME};
use super::{Act, Expect, Role, View, Window};

/// In place of a control's id in `Expect`: the control of the step itself.
pub(crate) const OWN: u64 = u64::MAX;
/// The most steps in one answer.
pub(crate) const MOST_PLANNED: usize = 8;

/// One planned step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: u32,
    /// The program it runs in, or the one it opens. Empty: the one in front when the plan was made.
    pub program: String,
    /// The control, for a click and for typing.
    pub target: Option<Target>,
    pub action: Action,
    /// These steps must be finished and checked before.
    pub after: Vec<u32>,
    /// The model thinks it cannot be taken back. That only ever adds a question; `risk` decides without it.
    pub risky: bool,
    pub expect: Expect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    /// The row or group beside it. Empty: not said.
    pub near: String,
    /// The control the model saw, if it was on the screen already.
    pub seen: Option<Seen>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub id: u64,
    pub role: Role,
    pub on: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Open,
    Click,
    Type(String),
    Key(String),
    Scroll { down: bool },
    Wait { ms: u64 },
}

/// Why a planned step cannot run right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Miss {
    /// Not there, or greyed out. It may still come.
    NotYet(String),
    /// Waiting does not help.
    Never(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ready {
    Go(Act, Expect),
    /// The switch or the box already is as the step wants it.
    Already,
}

impl Step {
    /// The same step on the screen as it is now.
    pub(crate) fn bind(&self, view: &View) -> Result<Ready, Miss> {
        let own = |id: u64| match &self.expect {
            Expect::Value(OWN, text) => Expect::Value(id, text.clone()),
            Expect::Switched(OWN, on) => Expect::Switched(id, *on),
            other => other.clone(),
        };
        let go = |act: Act| Ok(Ready::Go(act, own(OWN)));
        let types = matches!(self.action, Action::Type(_));
        match &self.action {
            Action::Open => return go(Act::Open { app: self.program.clone() }),
            Action::Key(key) => return go(Act::Key { key: key.clone() }),
            Action::Scroll { down } => return go(Act::Scroll { down: *down }),
            Action::Wait { ms } => return go(Act::Wait { ms: *ms }),
            Action::Click | Action::Type(_) => {}
        }
        let Some(target) = &self.target else { return Err(Miss::Never("a step without a control".into())) };
        let c = target.find(view, types)?;
        if !c.enabled {
            return Err(Miss::NotYet(format!("\"{}\" is greyed out", clean(&target.name, NAME))));
        }
        if let Action::Type(text) = &self.action {
            if c.role != Role::Document && c.value.as_deref() == Some(text) {
                return Ok(Ready::Already);
            }
            return Ok(Ready::Go(Act::Type { control: c.id, text: text.clone() }, own(c.id)));
        }
        if let (Expect::Switched(OWN, wanted), Some(on)) = (&self.expect, c.on) {
            if *wanted == on {
                return Ok(Ready::Already);
            }
        } else if c.role == Role::Check && target.seen.as_ref().is_some_and(|s| s.on != c.on) {
            // Pressing it now would do the opposite of what was planned.
            return Err(Miss::Never(format!("\"{}\" was switched in the meantime", clean(&target.name, NAME))));
        }
        Ok(Ready::Go(Act::Click { control: c.id }, own(c.id)))
    }
}

impl Target {
    /// Exactly one control, or none.
    fn find<'a>(&self, view: &'a View, types: bool) -> Result<&'a super::Control, Miss> {
        let name = clean(&self.name, NAME);
        let near = clean(&self.near, NAME);
        let fits = |c: &&super::Control| {
            (!types || c.role.takes_text())
                && self.seen.as_ref().is_none_or(|s| s.role == c.role && clean(&c.near, NAME) == near)
                && (near.is_empty() || norm(&clean(&c.near, NAME)) == norm(&near))
        };
        if let Some(c) = self.seen.as_ref().and_then(|s| view.control(s.id)).filter(fits) {
            if clean(&c.name, NAME) == name {
                return Ok(c);
            }
        }
        for exact in [true, false] {
            let same = |c: &&super::Control| if exact { clean(&c.name, NAME) == name } else { norm(&clean(&c.name, NAME)) == norm(&name) };
            let mut hits = view.controls.iter().filter(fits).filter(same);
            match (hits.next(), hits.next()) {
                (Some(c), None) => return Ok(c),
                (Some(_), Some(_)) => return Err(Miss::Never(format!("there is more than one \"{name}\""))),
                _ => {}
            }
        }
        Err(Miss::NotYet(format!("\"{name}\" is not there")))
    }
}

/// Steps in the order they may run.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    left: Vec<Step>,
    done: Vec<u32>,
    /// The step that ran last.
    last: Option<u32>,
    /// The window in front when the plan was made.
    from: u64,
}

impl Plan {
    /// Refuses two steps with one number, a step that waits for one that does not exist, and a ring.
    pub fn new(mut steps: Vec<Step>, from: u64) -> Result<Self, String> {
        for (i, s) in steps.iter().enumerate() {
            if steps[..i].iter().any(|o| o.id == s.id) {
                return Err(format!("two steps have the number {}", s.id));
            }
            if let Some(a) = s.after.iter().find(|a| !steps.iter().any(|o| o.id == **a)) {
                return Err(format!("step {} waits for step {a}, which does not exist", s.id));
            }
        }
        let mut free: Vec<u32> = Vec::new();
        while free.len() < steps.len() {
            let next = steps.iter().find(|s| !free.contains(&s.id) && s.after.iter().all(|a| free.contains(a))).map(|s| s.id);
            free.push(next.ok_or("the steps wait for each other")?);
        }
        // A step that names no program belongs to the one of the step before it.
        for id in &free {
            let Some(i) = steps.iter().position(|s| s.id == *id && s.program.is_empty()) else { continue };
            let from = steps[i].after.last().and_then(|a| steps.iter().find(|s| s.id == *a)).map(|s| s.program.clone());
            steps[i].program = from.unwrap_or_default();
        }
        Ok(Self { left: steps, done: vec![], last: None, from })
    }

    /// Every step that may run now.
    pub fn ready(&self) -> impl Iterator<Item = &Step> {
        self.left.iter().filter(|s| s.after.iter().all(|a| self.done.contains(a)))
    }

    /// The next one for a single cursor: what follows the last step, else the first that is ready.
    pub fn next_step(&self) -> Option<&Step> {
        self.ready().find(|s| self.last.is_some_and(|l| s.after.contains(&l))).or_else(|| self.ready().next())
    }

    pub fn finished(&mut self, id: u32) {
        self.left.retain(|s| s.id != id);
        self.done.push(id);
        self.last = Some(id);
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    /// The first step runs on the very screen the model was shown.
    pub(crate) fn untouched(&self) -> bool {
        self.last.is_none()
    }

    /// Does this step belong into the window in front? `Some(program)`: that one has to come forward first.
    pub(crate) fn elsewhere(&self, step: &Step, front: &Window) -> Result<(), Option<String>> {
        if step.action == Action::Open {
            return Ok(());
        }
        // Where the step before it ended is where this one goes on, also when that opened another program.
        let follows = self.last.is_some_and(|l| step.after.contains(&l));
        if follows || (step.program.is_empty() && front.id == self.from) || (!step.program.is_empty() && names(&step.program, front)) {
            return Ok(());
        }
        Err(Some(step.program.clone()).filter(|p| !p.is_empty()))
    }

    /// Give up what is left. Says which steps that were.
    pub(crate) fn drop_rest(&mut self) -> Option<String> {
        // One step alone: the model knows which.
        let several = !self.done.is_empty() || self.left.len() > 1;
        let left: Vec<String> = std::mem::take(&mut self.left).iter().map(|s| s.id.to_string()).collect();
        (several && !left.is_empty()).then(|| format!("Of your steps, {} did not run.", left.join(", ")))
    }
}
