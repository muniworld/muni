use crate::executor::{certain, kept, shorten, Executor, Halt, Moment, StartError};
use muni_compiler::model::Kind;
use muni_compiler::team::Team;
use muni_compiler::{Rat, Report};
use muni_interfaces::{Command, CueQuery, IntuitionLayer, Reading, TeamRecord, Varies, World};

/// Runs the members of a team. In each tick all of them sense the same moment, and
/// then act at the same time.
///
/// The world knows sensed quantities by their joint names, such as `left.gap`, and
/// gets one command per tick for all members together.
pub struct TeamExecutor<'a> {
    team: &'a Team,
    members: Vec<Executor<'a>>,
    last: Moment,
    tick: u64,
}

/// What one member sees of the world.
struct View<'v> {
    values: &'v [Option<Rat>],
    places: &'v [usize],
    names: Vec<&'v str>,
    command: Option<Command>,
}

impl World for View<'_> {
    fn sense(&mut self, quantity: &str) -> Option<Rat> {
        let q = self.names.iter().position(|n| *n == quantity)?;
        self.values[self.places[q]]
    }
    fn act(&mut self, command: &Command) {
        self.command = Some(command.clone());
    }
}

/// Tells an intuition layer whose signal it is reading, as in `left.human.stress`.
struct Whose<'l>(&'l str, &'l mut dyn IntuitionLayer);

impl IntuitionLayer for Whose<'_> {
    fn name(&self) -> String {
        self.1.name()
    }
    fn read(&mut self, query: &CueQuery) -> Option<Reading> {
        self.1.read(&CueQuery { signal: format!("{}.{}", self.0, query.signal), ..query.clone() })
    }
}

impl<'a> TeamExecutor<'a> {
    /// Picks the named team, or the first one, and checks that it may start.
    pub fn start(report: &'a Report, name: Option<&str>, world: &mut dyn World) -> Result<Self, StartError> {
        let program = report.proved_program().ok_or(StartError::NotProved)?;
        let team = match name {
            None => program.teams.first(),
            Some(n) => program.teams.iter().find(|t| t.name == n),
        }
        .ok_or_else(|| StartError::NoSuchTeam(name.unwrap_or("").into()))?;
        let mut values = vec![];
        for q in &team.joint.quantities {
            values.push(match q.kind {
                Kind::Var { init } => Some(init),
                Kind::Sense { .. } => world.sense(&q.name),
            });
        }
        let mut members = vec![];
        for m in &team.members {
            let agent = &program.agents[m.agent];
            let names = agent.quantities.iter().map(|q| q.name.as_str()).collect();
            let mut view = View { values: &values, places: &m.places, names, command: None };
            members.push(Executor::start(report, Some(&agent.name), &mut view)?);
        }
        let now = together(team, &members);
        if let Some(c) = team.joint.start.iter().find(|c| !certain(c, &now, &[])) {
            return Err(StartError::NotReady(c.text.clone()));
        }
        Ok(TeamExecutor { team, members, last: now, tick: 0 })
    }

    pub fn team(&self) -> &Team {
        self.team
    }

    /// Members that know the same thing under different names get the same number.
    fn shorten(&mut self) {
        let mut joint = together(self.team, &self.members);
        shorten(&self.team.joint, &self.last, &mut joint);
        for (m, ex) in self.team.members.iter().zip(&mut self.members) {
            let vars = ex.source().quantities.iter().map(|q| matches!(q.kind, Kind::Var { .. }));
            for ((place, v), _) in m.places.iter().zip(ex.values_mut()).zip(vars).filter(|(_, var)| *var) {
                *v = joint.values[*place];
            }
        }
        self.last = joint;
    }

    /// Runs one tick of every member.
    pub fn step(&mut self, world: &mut dyn World, intuition: &mut dyn IntuitionLayer) -> Result<TeamRecord, Halt> {
        // One moment for all: what each member controls, and what the world says.
        let joint = &self.team.joint;
        let mut values: Vec<Option<Rat>> = vec![None; joint.quantities.len()];
        for (m, ex) in self.team.members.iter().zip(&self.members) {
            for (q, place) in m.places.iter().enumerate() {
                if matches!(ex.agent().quantities[q].kind, Kind::Var { .. }) {
                    values[*place] = Some(ex.values()[q]);
                }
            }
        }
        for (v, q) in values.iter_mut().zip(&joint.quantities) {
            if matches!(q.kind, Kind::Sense { .. }) {
                *v = world.sense(&q.name);
            }
        }
        let mut views = vec![];
        let mut records = vec![];
        for (m, ex) in self.team.members.iter().zip(&mut self.members) {
            let names = joint_names(ex);
            let mut view = View { values: &values, places: &m.places, names, command: None };
            records.push(ex.begin(&mut view));
            views.push(view);
        }
        // A late sensor can be silent for a while, and then it is still known what can be there.
        let known = values.iter().zip(&joint.quantities).all(|(v, q)| v.is_some() || q.late.is_some());
        let now = together(self.team, &self.members);
        let invariants_hold = known && self.team.asserts.iter().all(|a| kept(a, &self.last, &now));
        // One broken assumption is enough: the proof is about all of them together.
        let covered = invariants_hold && records.iter().all(|r| r.breaches.is_empty() && r.invariants_hold);

        let everything = self.members.iter().all(Executor::senses_everything);

        self.shorten();

        let mut together = Command { action: String::new(), args: vec![], expected: vec![], varies: vec![] };
        for (((m, ex), view), record) in self.team.members.iter().zip(&mut self.members).zip(&mut views).zip(&mut records) {
            ex.finish(view, &mut Whose(&m.name, &mut *intuition), record, covered, everything)?;
            let Some(c) = view.command.take() else { continue };
            if !together.action.is_empty() {
                together.action.push_str(" + ");
            }
            together.action.push_str(&format!("{}.{}", m.name, c.action));
            together.args.extend(c.args.into_iter().map(|(n, v)| (format!("{}.{n}", m.name), v)));
            let joint_name = |name: &str| {
                let q = view.names.iter().position(|n| *n == name)?;
                Some(joint.quantities[m.places[q]].name.clone())
            };
            for v in c.varies {
                if let (Some(quantity), Some(with)) = (joint_name(&v.quantity), joint_name(&v.with)) {
                    together.varies.push(Varies { quantity, with, ..v });
                }
            }
            for (name, change) in c.expected {
                let Some(q) = view.names.iter().position(|n| *n == name) else { continue };
                let name = &joint.quantities[m.places[q]].name;
                match together.expected.iter_mut().find(|e| e.0 == *name) {
                    Some(e) => e.1 = e.1.add(change).ok_or(Halt)?,
                    None => together.expected.push((name.clone(), change)),
                }
            }
        }
        world.act(&together);
        let members = self.team.members.iter().zip(records).map(|(m, r)| (m.name.clone(), r)).collect();
        let record = TeamRecord { tick: self.tick, team: self.team.name.clone(), members, invariants_hold };
        self.tick += 1;
        Ok(record)
    }
}

/// What all members know together. If several know the same thing, the one that knows it
/// best counts, which for a linked `var` is its owner.
fn together(team: &Team, members: &[Executor]) -> Moment {
    let n = team.joint.quantities.len();
    let mut out = Moment { values: vec![Rat::ZERO; n], off: vec![Rat::ZERO; n], doubt: vec![Rat::ZERO; n] };
    let mut seen = vec![false; n];
    for (m, ex) in team.members.iter().zip(members) {
        let now = ex.now();
        for (i, place) in m.places.iter().copied().enumerate() {
            let better = now.off[i].checked_cmp(out.off[place]).is_some_and(|o| o.is_lt());
            if !seen[place] || better {
                seen[place] = true;
                (out.values[place], out.off[place], out.doubt[place]) = (now.values[i], now.off[i], now.doubt[i]);
            }
        }
    }
    out
}

fn joint_names<'a>(ex: &Executor<'a>) -> Vec<&'a str> {
    ex.source().quantities.iter().map(|q| q.name.as_str()).collect()
}
