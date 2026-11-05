//! Plans: a goal many people share. Someone sets out to do something with
//! others; it is written as tasks, in order, at a place, maybe for a time.
//! Word of it travels like any news. Whoever hears may join, or not, by how
//! they feel about whoever means to do it and what it stands for: nothing
//! forces anyone. Taking a task makes it an ordinary goal of theirs, run by
//! the same machinery as every other goal, so interruptions lose nothing.
//!
//! A plan is nothing more than this. The engine doesn't know what any plan
//! is for; it knows chairs by the words a task asks for, and that people are
//! gathered by where they stand. `layout` makes coordination look coordinated
//! (rows, a ring, a line). A plan that doesn't end, with tasks that come
//! round every day, is what a shop or a guild or a congregation is.

use super::actions::Action;
use super::goals::{Source, Want, fits};
use super::{ActorId, Request, Sim, Target};
use crate::render::sky::DAY_SECONDS;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// How long something everyone does together lasts from the first who does it (h).
const MOMENT_HOURS: f64 = 1.5;
/// Open plans a settlement (by whoever means to do them) carries at most.
const MAX_OPEN: usize = 5;
/// How long before someone is asked to lend a hand again (s).
const ASK_AGAIN: f64 = 120.0;
/// Word of a plan passes to whoever is this near someone at work on it (m).
const SEEN: f32 = 15.0;
/// How long before a set time people start to come (game hours).
const LEAD_HOURS: f64 = 1.0;
/// A plan nobody has moved on for this long lapses (game days).
const STALE_DAYS: f64 = 1.5;
/// How far around its place a task may gather things it counts (m), beyond its layout.
const NEAR_PLACE: f32 = 7.0;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Scatter,
    Rows,
    Ring,
    Line,
}

impl Layout {
    fn parse(s: &str) -> Layout {
        match s.trim().to_lowercase().as_str() {
            "rows" | "row" => Layout::Rows,
            "ring" | "circle" | "round" => Layout::Ring,
            "line" => Layout::Line,
            _ => Layout::Scatter,
        }
    }

    /// Where the `i`th of `n` goes, around `c`, with `front` the way the
    /// place faces and `clear` how far out from its middle things can stand.
    pub fn slot(self, c: Vec3, front: Vec3, clear: f32, i: usize, n: usize) -> Vec3 {
        let right = Vec3::new(front.z, 0.0, -front.x);
        let n = n.max(1);
        let (i_f, n_f) = (i as f32, n as f32);
        match self {
            Layout::Rows => {
                let per = (n_f.sqrt().ceil() as usize + 1).clamp(3, 7);
                let (row, col) = (i / per, i % per);
                c + front * (clear + 1.5 + row as f32 * 1.4) + right * ((col as f32 - (per as f32 - 1.0) * 0.5) * 1.2)
            }
            Layout::Ring => {
                let r = clear + 1.0 + n_f * 0.2;
                let a = i_f / n_f * std::f32::consts::TAU;
                c + front * (a.cos() * r) + right * (a.sin() * r)
            }
            Layout::Line => c + front * (clear + 2.0) + right * ((i_f - (n_f - 1.0) * 0.5) * 1.4),
            Layout::Scatter => {
                let a = i_f * 2.399;
                let r = clear + 1.0 + i_f.sqrt() * 1.5;
                c + front * (a.cos() * r) + right * (a.sin() * r)
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskKind {
    /// So many things like this at the place.
    Count { what: String, n: u32 },
    /// So many people at the place.
    Gather { n: u32 },
    /// Do these steps (the planner's own step language).
    Act { steps: Vec<Value> },
    /// Something built over time (see `sites`): made first if `thing` isn't yet.
    Build {
        what: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thing: Option<super::things::ThingId>,
    },
    /// Go to a place and fight whoever lives there (see `chronicle` for
    /// when nobody is there to see).
    Fight { against: [f32; 2] },
    /// Anything else, in words: they work out how.
    Words,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub text: String,
    /// "" anyone; "everyone"; or someone's name.
    #[serde(default)]
    pub role: String,
    pub kind: TaskKind,
    #[serde(default)]
    pub after: Vec<usize>,
    /// Not before this game time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
    /// How many people it wants at most (0: as many as come).
    #[serde(default)]
    pub need: u32,
    #[serde(default)]
    pub layout: Layout,
    /// It comes round every day, in these hours (a plan that doesn't end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<[f32; 2]>,
    #[serde(default)]
    pub claimed: Vec<i64>,
    #[serde(default)]
    pub acting: Vec<i64>,
    #[serde(default)]
    pub done_by: Vec<i64>,
    #[serde(default)]
    pub done: bool,
    /// The game day it was last done (for one that comes round).
    #[serde(default)]
    pub done_day: f64,
    /// When the first of them did it.
    #[serde(default)]
    pub began: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Writing,
    Open,
    Done,
    Lapsed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub id: u64,
    pub what: String,
    #[serde(default)]
    pub why: String,
    pub by: i64,
    #[serde(default)]
    pub place_name: String,
    pub place: [f32; 3],
    /// The way the place faces (toward whoever set it out).
    #[serde(default)]
    pub front: [f32; 3],
    /// How far out from its middle things can stand.
    #[serde(default)]
    pub clear: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<f64>,
    /// Who has heard of it.
    #[serde(default)]
    pub known: BTreeSet<i64>,
    /// Who has done any of it (members, in one that doesn't end).
    #[serde(default)]
    pub people: BTreeSet<i64>,
    pub tasks: Vec<Task>,
    pub status: PlanStatus,
    pub since: f64,
    pub last_work: f64,
    /// It doesn't end.
    #[serde(default)]
    pub standing: bool,
    /// What it stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idea: Option<u64>,
    /// When a place's people are its quarry: who it goes against (see `chronicle`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<[f32; 2]>,
}

impl Plan {
    pub fn open(&self) -> bool {
        self.status == PlanStatus::Open
    }

    pub fn place(&self) -> Vec3 {
        Vec3::from(self.place)
    }

    fn front(&self) -> Vec3 {
        let f = Vec3::from(self.front);
        if f.length_squared() > 0.01 { f.normalize() } else { Vec3::Z }
    }

    /// Whether a task's turn has come.
    pub fn ready_now(&self, i: usize, t: f64) -> bool {
        self.ready(i, t)
    }

    fn ready(&self, i: usize, t: f64) -> bool {
        let task = &self.tasks[i];
        if task.done || task.after.iter().any(|a| self.tasks.get(*a).is_some_and(|x| !x.done)) {
            return false;
        }
        if let Some(e) = task.every {
            let h = crate::render::sky::day_phase(t) * 24.0;
            let open = if e[0] <= e[1] { h >= e[0] && h < e[1] } else { h >= e[0] || h < e[1] };
            return open && task.done_day < (t / DAY_SECONDS).floor();
        }
        task.at.is_none_or(|at| t >= at - LEAD_HOURS * DAY_SECONDS / 24.0)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Plans {
    pub list: Vec<Plan>,
    #[serde(default)]
    pub next: u64,
}

impl Plans {
    pub fn get(&self, id: u64) -> Option<&Plan> {
        self.list.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Plan> {
        self.list.iter_mut().find(|p| p.id == id)
    }

    /// A task is done, by whoever.
    pub fn finish_task(&mut self, id: u64, task: usize, t: f64) {
        let Some(p) = self.get_mut(id) else { return };
        p.last_work = t;
        let Some(x) = p.tasks.get_mut(task) else { return };
        if x.every.is_some() {
            x.done_day = (t / DAY_SECONDS).floor();
            x.claimed.clear();
            x.acting.clear();
            x.done_by.clear();
        } else {
            x.done = true;
        }
    }
}

/// Whether two sayings of what someone means to do are the one thing: most
/// of the words that say anything are the same.
fn same_aim(a: &str, b: &str) -> bool {
    let words = |s: &str| -> BTreeSet<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(|w| w.trim_end_matches('s').to_string()).collect() };
    let (x, y) = (words(a), words(b));
    let least = x.len().min(y.len());
    least > 0 && x.intersection(&y).count() * 10 >= least * 6
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).map(|x| x.trim().to_string()).unwrap_or_default()
}

impl Sim {
    /// `v`: {"what", "why", "place", "when_hours", "idea", "tasks"?, "standing"?}.
    /// Someone sets out to do something with others. Tasks not written yet
    /// are asked for (see `prompts::PLAN_TASK`).
    pub fn start_plan(&mut self, cid: i64, v: &Value) -> Option<u64> {
        let me = ActorId::Npc(cid);
        let what = s(v, "what");
        if what.is_empty() || !self.person(cid) {
            return None;
        }
        let n = self.cast.get(cid)?;
        let (pos, home) = (n.a.pos, n.def.home);
        // Someone here already means to do this: they join that instead.
        let folk = self.neighbours(cid);
        let same = self.plans.list.iter().filter(|p| !matches!(p.status, PlanStatus::Done | PlanStatus::Lapsed) && folk.contains(&p.by)).find(|p| same_aim(&p.what, &what)).map(|p| (p.id, p.status));
        if let Some((id, status)) = same {
            if let Some(p) = self.plans.get_mut(id) {
                p.known.insert(cid);
            }
            if status == PlanStatus::Open {
                self.claim_first(cid, id);
            }
            return None;
        }
        let here = self.plans.list.iter().filter(|p| !matches!(p.status, PlanStatus::Done | PlanStatus::Lapsed) && self.cast.get(p.by).is_some_and(|o| (o.def.home - home).length() < super::reflect::SETTLEMENT)).count();
        if here >= MAX_OPEN {
            return None;
        }
        let place_name = s(v, "place");
        let resolved = if place_name.is_empty() { None } else { self.find_named(&place_name, pos, me).and_then(|tg| self.resolve(&tg, me)).map(|r| r.pos) };
        let place = resolved.unwrap_or(pos);
        let clear = self.clear_of(place);
        let front = Vec3::new(pos.x - place.x, 0.0, pos.z - place.z);
        let t = self.t;
        let hour = super::headless::hour_s();
        let when = v.get("when_hours").and_then(|x| x.as_f64()).filter(|h| h.is_finite() && *h >= 0.0).map(|h| t + h.min(24.0 * 30.0) * hour);
        let idea_text = s(v, "idea");
        let idea = (!idea_text.is_empty()).then(|| {
            let id = self.ideas.intern(&idea_text, Some(cid), t, false);
            self.ideas.hold(cid, id, 0.6, t, None);
            id
        });
        self.plans.next = self.plans.next.max(1);
        let id = self.plans.next;
        self.plans.next += 1;
        let mut known = BTreeSet::new();
        known.insert(cid);
        let plan = Plan { id, what: what.clone(), why: s(v, "why"), by: cid, place_name: place_name.clone(), place: place.to_array(), front: front.to_array(), clear, when, known, people: BTreeSet::new(), tasks: Vec::new(), status: PlanStatus::Writing, since: t, last_work: t, standing: v.get("standing").and_then(|x| x.as_bool()).unwrap_or(false), idea, against: None };
        self.plans.list.push(plan);
        let name = self.actor_name(me);
        self.event("plan_started", Some(me), None, format!("{name} means to {what}"), Some(pos), json!({ "plan": id, "place": place_name }));
        if let Some(tasks) = v.get("tasks").filter(|x| x.is_array()) {
            let reply = json!({ "tasks": tasks, "standing": v.get("standing") });
            self.on_plan_written(id, &reply);
        } else if self.has_llm {
            let context = self.plan_context(id);
            self.think(super::thoughts::Thought::Plan { plan: id, again: false }, "plan", context, pos);
        } else {
            self.lapse(id, "nobody could say how");
        }
        Some(id)
    }

    /// How far from a place's middle things can stand: what is built there
    /// takes up room.
    fn clear_of(&self, p: Vec3) -> f32 {
        let mut r: f32 = 1.0;
        for pl in &self.snap.instances {
            if (pl.pos - p).length() < 6.0 {
                if let Some(ty) = self.snap.type_of(pl.type_id).filter(|ty| ty.solid) {
                    r = r.max((ty.radius() * pl.scale + 0.8).min(14.0));
                }
            }
        }
        for t in self.things.live().filter(|t| t.anchored && (t.pos - p).length() < 6.0) {
            if let Some(ty) = self.snap.type_of(t.type_id) {
                r = r.max((ty.radius() * t.scale + 0.8).min(14.0));
            }
        }
        r
    }

    pub(super) fn plan_context_for(&mut self, id: u64) -> String {
        self.plan_context(id)
    }

    fn plan_context(&mut self, id: u64) -> String {
        let Some(p) = self.plans.get(id).cloned() else { return String::new() };
        let at = p.place();
        let hour = super::headless::hour_s();
        let mut seen = std::collections::BTreeMap::new();
        for pl in &self.snap.instances {
            if (pl.pos - at).length() < 70.0 {
                if let Some(ty) = self.snap.type_of(pl.type_id) {
                    *seen.entry(ty.name().to_string()).or_insert(0u32) += 1;
                }
            }
        }
        for th in self.things.live().filter(|th| (th.pos - at).length() < 70.0 && !th.held() && th.origin.remains.is_none()) {
            if let Some(ty) = self.snap.type_of(th.type_id) {
                *seen.entry(ty.name().to_string()).or_insert(0u32) += 1;
            }
        }
        for th in self.things.live().filter(|th| (th.pos - at).length() < 70.0 && th.origin.remains.is_some()) {
            seen.insert(self.thing_name(th.id), 1);
        }
        let around: Vec<String> = seen.into_iter().take(40).map(|(k, n)| if n > 1 { format!("{k} ×{n}") } else { k }).collect();
        let folk: Vec<String> = self.neighbours(p.by).into_iter().take(40).filter_map(|o| self.cast.get(o).map(|n| format!("{} ({})", n.name(), n.def.persona.personality.chars().take(50).collect::<String>()))).collect();
        format!(
            "{} means to: {}.\nWhy: {}.\nWhere: {}.\nWhen: {}.\nWhat is about there: {}.\nWho lives here: {}.\nWhat people here hold: {}",
            self.actor_name(ActorId::Npc(p.by)),
            p.what,
            if p.why.is_empty() { "they want to" } else { &p.why },
            if p.place_name.is_empty() { "where they stand" } else { &p.place_name },
            p.when.map(|w| format!("in about {:.0} hours", (w - self.t) / hour)).unwrap_or_else(|| "as soon as it can be done".into()),
            around.join(", "),
            folk.join("; "),
            self.culture_line(p.by).unwrap_or_else(|| "nothing in particular".into()),
        )
    }

    /// Its tasks are written. {"tasks": […], "standing"?}.
    pub fn on_plan_written(&mut self, id: u64, v: &Value) {
        let t = self.t;
        let hour = super::headless::hour_s();
        let when = self.plans.get(id).and_then(|p| p.when);
        let mut tasks = Vec::new();
        for x in v.get("tasks").and_then(|x| x.as_array()).into_iter().flatten().take(16) {
            let text = s(x, "text");
            let kind = match s(x, "kind").to_lowercase().as_str() {
                "count" | "bring" | "make" => {
                    let what = s(x, "what");
                    if what.is_empty() {
                        continue;
                    }
                    TaskKind::Count { what, n: x.get("n").and_then(|n| n.as_u64()).unwrap_or(1).clamp(1, 14) as u32 }
                }
                "gather" => TaskKind::Gather { n: x.get("n").and_then(|n| n.as_u64()).unwrap_or(0).min(200) as u32 },
                "fight" => {
                    let name = s(x, "against");
                    let by_home = self.plans.get(id).and_then(|p| self.cast.get(p.by).map(|n| n.def.home));
                    let here = by_home.and_then(|h| self.place_of(h));
                    let there = self.place_named(&name).or_else(|| (0..self.chronicle.places.len()).filter(|i| Some(*i) != here).min_by(|a, b| {
                        let d = |i: &usize| by_home.map(|h| (self.chronicle.places[*i].centre() - h).length()).unwrap_or(0.0);
                        d(a).total_cmp(&d(b))
                    }));
                    let Some(there) = there else { continue };
                    TaskKind::Fight { against: self.chronicle.places[there].at }
                }
                "build" => TaskKind::Build { what: s(x, "what"), thing: x.get("thing").and_then(|n| n.as_i64()) },
                "act" => TaskKind::Act { steps: x.get("steps").and_then(|y| y.as_array()).cloned().unwrap_or_default().into_iter().take(8).collect() },
                _ => TaskKind::Words,
            };
            let gather = matches!(kind, TaskKind::Gather { .. });
            let at = x.get("at_hours").and_then(|h| h.as_f64()).filter(|h| h.is_finite() && *h >= 0.0).map(|h| t + h * hour).or(if gather { when } else { None });
            let every = x.get("every").and_then(|e| e.as_array()).filter(|e| e.len() == 2).and_then(|e| Some([e[0].as_f64()? as f32, e[1].as_f64()? as f32]));
            tasks.push(Task {
                text: if text.is_empty() { "see to it".into() } else { text },
                role: s(x, "role"),
                kind,
                after: x.get("after").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|n| n.as_u64()).map(|n| n as usize).collect()).unwrap_or_default(),
                at,
                need: x.get("need").and_then(|n| n.as_u64()).unwrap_or(0).min(200) as u32,
                layout: Layout::parse(&s(x, "layout")),
                every,
                claimed: Vec::new(),
                acting: Vec::new(),
                done_by: Vec::new(),
                done: false,
                done_day: 0.0,
                began: 0.0,
            });
        }
        if tasks.is_empty() {
            self.lapse(id, "nobody could say how");
            return;
        }
        let standing = v.get("standing").and_then(|x| x.as_bool()).unwrap_or(false);
        let Some(p) = self.plans.get_mut(id) else { return };
        p.tasks = tasks;
        p.status = PlanStatus::Open;
        p.standing |= standing;
        p.last_work = t;
        // The one who means to do it says so.
        let (by, what) = (p.by, p.what.clone());
        self.tell_near(id, by, 30.0);
        self.out.push(Request::Witness { cid: by, text: format!("I mean to {what}."), importance: 0.7 });
        self.claim_first(by, id);
    }

    /// Who is near someone hears of a plan.
    fn tell_near(&mut self, id: u64, from: i64, r: f32) {
        let Some(at) = self.cast.get(from).map(|n| n.a.pos) else { return };
        let near: Vec<i64> = self.cast.npcs.iter().filter(|n| n.def.id != from && n.here() && !n.a.asleep && (n.a.pos - at).length() < r).map(|n| n.def.id).filter(|c| self.person(*c)).collect();
        for c in near {
            self.hear_of(id, c, from);
        }
    }

    fn hear_of(&mut self, id: u64, c: i64, from: i64) {
        let hour = super::headless::hour_s();
        let t = self.t;
        let Some(p) = self.plans.get_mut(id) else { return };
        if !p.known.insert(c) {
            return;
        }
        let (by, what, place, when) = (p.by, p.what.clone(), p.place_name.clone(), p.when);
        let who = if by == c { "I".to_string() } else { self.actor_name(ActorId::Npc(by)) };
        let told = self.actor_name(ActorId::Npc(from));
        let at = if place.is_empty() { String::new() } else { format!(" at the {place}") };
        let time = when.map(|w| format!(", in about {:.0} hours", ((w - t) / hour).max(0.0))).unwrap_or_default();
        self.out.push(Request::Witness { cid: c, text: format!("{told} told me: {who} means to {what}{at}{time}."), importance: 0.5 });
    }

    /// In talk: word of a plan the teller knows passes on.
    pub fn tell_plan(&mut self, x: i64, y: i64) {
        let ids: Vec<u64> = self.plans.list.iter().filter(|p| p.open() && p.known.contains(&x) && !p.known.contains(&y)).map(|p| p.id).collect();
        for id in ids.into_iter().take(2) {
            self.hear_of(id, y, x);
        }
    }

    /// What they know is afoot, for their planner.
    pub fn plans_line(&self, cid: i64) -> Option<String> {
        let t = self.t;
        let hour = super::headless::hour_s();
        let list: Vec<String> = self
            .plans
            .list
            .iter()
            .filter(|p| p.open() && p.known.contains(&cid))
            .take(5)
            .map(|p| {
                let who = if p.by == cid { "you".to_string() } else { self.actor_name(ActorId::Npc(p.by)) };
                let at = if p.place_name.is_empty() { String::new() } else { format!(" at the {}", p.place_name) };
                let when = p.when.map(|w| if w > t { format!(", in about {:.0} hours", (w - t) / hour) } else { ", now".to_string() }).unwrap_or_default();
                let left: Vec<&str> = p.tasks.iter().filter(|x| !x.done).take(4).map(|x| x.text.as_str()).collect();
                format!("{who} mean{} to {}{at}{when} (still to do: {})", if p.by == cid { "" } else { "s" }, p.what, left.join(", "))
            })
            .collect();
        (!list.is_empty()).then(|| list.join("; "))
    }

    /// Whether something they took on holds them up tonight.
    pub fn plan_due(&self, cid: i64) -> bool {
        const OVERDUE_HOURS: f64 = 3.0;
        let t = self.t;
        let late = t - OVERDUE_HOURS * DAY_SECONDS / 24.0;
        self.plans.list.iter().any(|p| p.open() && p.tasks.iter().enumerate().any(|(i, x)| x.claimed.contains(&cid) && !x.done_by.contains(&cid) && x.at.is_some_and(|at| at > late) && p.ready(i, t)))
    }

    /// How much someone would want to take part: what they feel for whoever
    /// means to do it and how they stand on what it stands for.
    pub(super) fn willing(&self, cid: i64, p: &Plan) -> f32 {
        let me = ActorId::Npc(cid);
        let by = ActorId::Npc(p.by);
        let care = if p.by == cid { 1.0 } else { self.care_for(me, by).min(self.social.affection(me, by) + 0.2) };
        let anger = self.social.anger(me, by);
        let belief = p.idea.map(|i| self.ideas.conviction(cid, i)).unwrap_or(0.0);
        let sociable = self.cast.get(cid).map(|n| n.traits.sociable).unwrap_or(0.5);
        // Someone a place stands behind is listened to.
        care * if care < 0.0 { 2.0 } else { 0.8 } + belief * 0.5 + sociable * 0.2 + self.standing(p.by) * 0.4 - anger
    }

    /// What of plans they know could be taken up now: (plan, task, score, words).
    pub(super) fn plan_offers(&self, cid: i64) -> Vec<(u64, usize, f32, String)> {
        let t = self.t;
        let Some(n) = self.cast.get(cid) else { return Vec::new() };
        if n.growth < 0.5 {
            return Vec::new();
        }
        let name = n.name();
        let pos = n.a.pos;
        let mut out = Vec::new();
        for p in self.plans.list.iter().filter(|p| p.open() && p.known.contains(&cid)) {
            // One thing at a time, of any plan.
            if p.tasks.iter().any(|x| x.claimed.contains(&cid) && !x.done && !x.done_by.contains(&cid)) {
                continue;
            }
            let will = self.willing(cid, p);
            if will < 0.0 {
                continue;
            }
            for (i, x) in p.tasks.iter().enumerate() {
                if !p.ready(i, t) || x.done_by.contains(&cid) {
                    continue;
                }
                if !x.role.is_empty() && !x.role.eq_ignore_ascii_case("everyone") && !fits(&x.role, name) {
                    continue;
                }
                if x.need > 0 && x.claimed.len() as u32 >= x.need {
                    continue;
                }
                let due = x.at.is_some() || !x.role.is_empty();
                let d = (p.place() - pos).length();
                let member = if p.people.contains(&cid) { 0.3 } else { 0.0 };
                let score = 0.5 + will + member + if due { 0.7 } else { 0.0 } - (d / 200.0).min(0.5);
                out.push((p.id, i, score, format!("{} ({}: {})", x.text, self.actor_name(ActorId::Npc(p.by)), p.what)));
                break;
            }
        }
        out
    }

    /// Take a task on: it becomes a goal of theirs.
    pub fn claim(&mut self, cid: i64, plan: u64, task: usize) {
        let t = self.t;
        let Some(p) = self.plans.get_mut(plan) else { return };
        let what = p.what.clone();
        let idea = p.idea;
        let by = p.by;
        let Some(x) = p.tasks.get_mut(task) else { return };
        if x.claimed.contains(&cid) {
            return;
        }
        x.claimed.push(cid);
        let text = x.text.clone();
        p.last_work = t;
        p.known.insert(cid);
        p.people.insert(cid);
        let why = if by == cid { "I mean to".to_string() } else { format!("{} means to {what}", self.actor_name(ActorId::Npc(by))) };
        let id = self.add_goal(cid, Want::Task { plan, task }, &format!("{text} ({what})"), &why, 0.8, None, None, Source::Joined);
        if let Some(g) = self.goals.list.iter_mut().find(|g| g.id == id) {
            g.idea = idea;
        }
        let me = ActorId::Npc(cid);
        let at = self.actor(me).map(|a| a.pos);
        let name = self.actor_name(me);
        self.event("plan_joined", Some(me), None, format!("{name} took on: {text} ({what})"), at, json!({ "plan": plan, "task": task, "goal": id }));
    }

    /// Whoever set it out takes on the first of it that wants them.
    pub(super) fn claim_first(&mut self, cid: i64, plan: u64) {
        if let Some((p, t, _, _)) = self.plan_offers(cid).into_iter().find(|o| o.0 == plan) {
            self.claim(cid, p, t);
        }
    }

    /// "join": the plan they mean by these words.
    pub fn decision_join(&mut self, cid: i64, words: &str) {
        let offers = self.plan_offers(cid);
        let hit = offers.iter().find(|o| self.plans.get(o.0).is_some_and(|p| fits(words, &p.what) || p.what.to_lowercase().contains(&words.trim().to_lowercase())));
        if let Some((plan, task, _, _)) = hit.cloned() {
            self.claim(cid, plan, task);
        }
    }

    /// The things like these lying around the place of a plan.
    fn counted(&self, p: &Plan, what: &str, layout_room: f32) -> Vec<Target> {
        let at = p.place();
        let r = p.clear + NEAR_PLACE + layout_room;
        let mut out = Vec::new();
        for t in self.things.live().filter(|t| !t.held() && t.worn.is_none() && (t.pos - at).length() < r) {
            if fits(what, &self.thing_name(t.id)) {
                out.push(Target::Thing(t.id));
            }
        }
        for pl in &self.snap.instances {
            if (pl.pos - at).length() < r && !self.things.by_instance.contains_key(&pl.id) && self.snap.type_of(pl.type_id).is_some_and(|ty| fits(what, ty.name())) {
                out.push(Target::Instance(pl.id));
            }
        }
        out
    }

    /// The next step toward a task: what to do, how much it matters now, how far.
    pub(super) fn task_steps(&mut self, cid: i64, goal: u64, plan: u64, task: usize) -> Option<(Vec<Action>, f32, f32)> {
        let me = ActorId::Npc(cid);
        let t = self.t;
        let p = self.plans.get(plan)?.clone();
        if !p.open() {
            return None;
        }
        let x = p.tasks.get(task)?.clone();
        if !p.ready(task, t) || x.done_by.contains(&cid) {
            return None;
        }
        let pos = self.actor(me)?.pos;
        let held = self.actor(me)?.held;
        let i = x.claimed.iter().position(|c| *c == cid).unwrap_or(0);
        let due = if x.at.is_some() { 0.7 } else { 0.2 };
        let g = |s: &Sim, q: Vec3| Vec3::new(q.x, s.snap.terrain.height(q.x, q.z), q.z);
        match &x.kind {
            TaskKind::Count { what, n } => {
                let n = *n as usize;
                let room = (n as f32).sqrt() * 2.0;
                let have = self.counted(&p, what, room);
                let slot = g(self, x.layout.slot(p.place(), p.front(), p.clear, have.len() + i, n + x.claimed.len()));
                if held.is_some_and(|h| fits(what, &self.thing_name(h))) {
                    return Some((vec![Action::Goto { target: Target::Point(slot.to_array()), run: false }, Action::Place { at: slot.to_array() }], 0.8 + due, (slot - pos).length()));
                }
                // One lying about that isn't already there, nearest first.
                let there: Vec<Target> = have;
                let place = p.place();
                let mut best: Option<(f32, Target, f32, bool)> = None;
                for th in self.things.live().filter(|th| !th.held() && th.worn.is_none() && !self.social.in_joint(th.id)) {
                    if there.contains(&Target::Thing(th.id)) || !fits(what, &self.thing_name(th.id)) {
                        continue;
                    }
                    let d = (th.pos - pos).length();
                    if d < 150.0 && best.as_ref().is_none_or(|b| d < b.0) {
                        best = Some((d, Target::Thing(th.id), th.mass(), th.anchored));
                    }
                }
                let strength = self.strength(me);
                let snap = self.snap.clone();
                for pl in &snap.instances {
                    if self.things.by_instance.contains_key(&pl.id) || there.contains(&Target::Instance(pl.id)) {
                        continue;
                    }
                    let Some(ty) = snap.type_of(pl.type_id) else { continue };
                    if !fits(what, ty.name()) {
                        continue;
                    }
                    let d = (pl.pos - pos).length();
                    if d < 150.0 && best.as_ref().is_none_or(|b| d < b.0) {
                        best = Some((d, Target::Instance(pl.id), 0.0, false));
                    }
                }
                if let Some((d, tg, mass, anchored)) = best {
                    if anchored {
                        return None;
                    }
                    let tid = self.liven(&tg)?;
                    let mass = self.things.get(tid).map(|th| th.mass()).unwrap_or(mass);
                    if mass <= strength {
                        let mut steps = Vec::new();
                        if held.is_some() {
                            steps.push(Action::Drop);
                        }
                        steps.extend([Action::Goto { target: Target::Thing(tid), run: false }, Action::Hold { target: Target::Thing(tid) }, Action::Goto { target: Target::Point(slot.to_array()), run: false }, Action::Place { at: slot.to_array() }]);
                        return Some((steps, 0.8 + due, d));
                    }
                    // Too heavy even for two: it stays where it is.
                    if mass > strength * 4.0 {
                        return None;
                    }
                    // Too heavy for one: someone else in it, or nearest who knows of it.
                    let other = x.claimed.iter().chain(p.people.iter()).chain(p.known.iter()).copied().filter(|c| *c != cid && self.cast.get(*c).is_some_and(|n| n.here() && !n.a.asleep)).filter(|c| !self.social.busy(ActorId::Npc(*c)) && self.social.asked_at.get(&(me.code(), ActorId::Npc(*c).code())).is_none_or(|at| t - at > ASK_AGAIN)).min_by(|a, b| {
                        let at = |c: &i64| self.cast.get(*c).map(|n| (n.a.pos - pos).length()).unwrap_or(1e9);
                        at(a).total_cmp(&at(b))
                    })?;
                    self.social.carry_to.insert(tid, place);
                    let mut steps = Vec::new();
                    if held.is_some() {
                        steps.push(Action::Drop);
                    }
                    steps.extend([Action::Goto { target: Target::Thing(tid), run: false }, Action::Propose { to: Target::Actor(ActorId::Npc(other)), activity: "carry".into(), with: Some(Target::Thing(tid)) }, Action::Wait { secs: 4.0 }]);
                    return Some((steps, 0.8 + due, d));
                }
                // None to be had: make one.
                if self.has_llm && self.cfg.maker_secs > 0.0 {
                    let tried = self.goals.list.iter().find(|g| g.id == goal).map(|g| g.tried).unwrap_or(0.0);
                    if t - tried > 45.0 {
                        if let Some(gl) = self.goals.list.iter_mut().find(|g| g.id == goal) {
                            gl.tried = t;
                        }
                        return Some((vec![Action::Do { text: format!("make {what}"), on: None, at: None }], 0.7 + due, 0.0));
                    }
                }
                None
            }
            TaskKind::Gather { .. } => {
                let n = x.claimed.len().max(1);
                let slot = g(self, x.layout.slot(p.place(), p.front(), p.clear, i, n));
                let d = (slot - pos).length();
                if d > 2.0 {
                    Some((vec![Action::Goto { target: Target::Point(slot.to_array()), run: false }, Action::Wait { secs: 6.0 }], 1.0 + due, d * 0.3))
                } else {
                    Some((vec![Action::Wait { secs: 6.0 }], 1.2 + due, 0.0))
                }
            }
            TaskKind::Act { steps } => {
                if x.acting.contains(&cid) {
                    return None;
                }
                let parsed: Vec<Action> = steps.iter().filter_map(super::npc::parse_step).collect();
                if parsed.is_empty() {
                    return None;
                }
                Some((parsed, 0.9 + due, (p.place() - pos).length() * 0.1))
            }
            TaskKind::Fight { against } => {
                let at = Vec3::new(against[0], 0.0, against[1]);
                let flat = Vec3::new(pos.x, 0.0, pos.z);
                if (at - flat).length() < 40.0 {
                    return None;
                }
                let there = g(self, at);
                Some((vec![Action::Goto { target: Target::Point(there.to_array()), run: true }], 1.5 + due, 0.0))
            }
            TaskKind::Build { what, thing } => {
                let Some(id) = thing else {
                    // Nothing yet: whoever took it on makes a start.
                    let tried = self.goals.list.iter().find(|g| g.id == goal).map(|g| g.tried).unwrap_or(0.0);
                    if !self.has_llm || t - tried < 60.0 {
                        return None;
                    }
                    if let Some(gl) = self.goals.list.iter_mut().find(|g| g.id == goal) {
                        gl.tried = t;
                    }
                    return Some((vec![Action::Do { text: format!("make {what}"), on: None, at: None }], 0.8 + due, 0.0));
                };
                let (at, r) = self.things.get(*id).map(|th| (th.pos, self.snap.type_of(th.type_id).map(|ty| ty.radius() * th.scale).unwrap_or(1.0)))?;
                let n = x.claimed.len().max(1);
                let slot = g(self, Layout::Ring.slot(at, p.front(), r * 0.9, i, n.max(4)));
                let touch = Action::Gesture { kind: "touch".into(), to: None };
                let d = (slot - pos).length();
                if d > 2.5 {
                    Some((vec![Action::Goto { target: Target::Point(slot.to_array()), run: false }, touch, Action::Wait { secs: 2.5 }], 0.8 + due, d))
                } else {
                    Some((vec![touch, Action::Wait { secs: 2.5 }], 0.8 + due, 0.0))
                }
            }
            TaskKind::Words => None,
        }
    }

    /// Someone they asked to make something has made it: if it is large, it
    /// is a site, and word of it goes out like any plan.
    pub(super) fn site_made(&mut self, cid: i64, instance: i64) {
        let needs = self.cast.get_mut(cid).map(|n| std::mem::take(&mut n.site_needs)).unwrap_or_default();
        let Some(id) = self.begin_site(cid, instance) else { return };
        let name = self.thing_name(id);
        let at = self.things.get(id).map(|t| t.pos).unwrap_or_default();
        // Their task to make it, if they had one.
        let mine = self.plans.list.iter().filter(|p| p.open()).find_map(|p| p.tasks.iter().position(|x| x.claimed.contains(&cid) && matches!(x.kind, TaskKind::Build { thing: None, .. })).map(|i| (p.id, i)));
        if let Some((plan, task)) = mine {
            let clear = self.clear_of(at);
            if let Some(p) = self.plans.get_mut(plan) {
                p.clear = p.clear.max(clear);
                if p.place_name.is_empty() {
                    p.place = at.to_array();
                }
                if let TaskKind::Build { thing, .. } = &mut p.tasks[task].kind {
                    *thing = Some(id);
                }
                // It is theirs who meant to have it built.
                let by = ActorId::Npc(p.by).code();
                if let Some(th) = self.things.get_mut(id) {
                    th.origin.owner = Some(by);
                }
            }
            return;
        }
        let mut tasks: Vec<Value> = needs.iter().map(|(what, n)| json!({ "text": format!("bring {what}"), "kind": "count", "what": what, "n": n })).collect();
        let after: Vec<usize> = (0..tasks.len()).collect();
        tasks.push(json!({ "text": format!("build the {name}"), "kind": "build", "what": name, "thing": id, "after": after }));
        if let Some(plan) = self.start_plan(cid, &json!({ "what": format!("build the {name}"), "tasks": tasks })) {
            if let Some(p) = self.plans.get_mut(plan) {
                p.place = at.to_array();
                p.place_name = name;
            }
            let clear = self.clear_of(at);
            if let Some(p) = self.plans.get_mut(plan) {
                p.clear = clear;
            }
        }
    }

    /// A step of a task is being carried out.
    pub(super) fn task_begun(&mut self, cid: i64, plan: u64, task: usize) {
        let t = self.t;
        if let Some(p) = self.plans.get_mut(plan) {
            p.last_work = t;
            if let Some(x) = p.tasks.get_mut(task) {
                if matches!(x.kind, TaskKind::Act { .. }) && !x.acting.contains(&cid) {
                    x.acting.push(cid);
                }
            }
        }
    }

    /// Someone's goal for a task closed with it done.
    pub(super) fn task_done_by(&mut self, cid: i64, plan: u64, task: usize) {
        let t = self.t;
        let Some(p) = self.plans.get_mut(plan) else { return };
        p.last_work = t;
        let Some(x) = p.tasks.get_mut(task) else { return };
        if !x.done_by.contains(&cid) {
            if x.done_by.is_empty() {
                x.began = t;
            }
            x.done_by.push(cid);
        }
    }

    /// Whether a goal for a task is met (true), can't be (false), or neither.
    pub(super) fn task_state(&self, cid: i64, plan: u64, task: usize) -> Option<bool> {
        let Some(p) = self.plans.get(plan) else { return Some(false) };
        if !matches!(p.status, PlanStatus::Open | PlanStatus::Writing) {
            return Some(p.status == PlanStatus::Done);
        }
        let x = p.tasks.get(task)?;
        (x.done || x.done_by.contains(&cid)).then_some(true)
    }

    /// Every few seconds: word passes, tasks finish, plans end or lapse.
    pub fn step_plans(&mut self) {
        let t = self.t;
        let ids: Vec<u64> = self.plans.list.iter().filter(|p| p.open()).map(|p| p.id).collect();
        for id in ids {
            self.step_plan_one(id);
        }
        // Those long over are let go.
        self.plans.list.retain(|p| !matches!(p.status, PlanStatus::Done | PlanStatus::Lapsed) || t - p.last_work < DAY_SECONDS * 2.0);
    }

    fn step_plan_one(&mut self, id: u64) {
        let t = self.t;
        let Some(p) = self.plans.get(id).cloned() else { return };
        // Whoever is near someone at work on it sees what is going on.
        for c in p.tasks.iter().flat_map(|x| x.claimed.iter()).copied().collect::<BTreeSet<i64>>() {
            self.tell_near(id, c, SEEN);
        }
        // People stand around a place when the time comes, and those near come to see.
        if p.when.is_some_and(|w| t >= w - LEAD_HOURS * DAY_SECONDS / 24.0) {
            self.tell_near(id, p.by, 60.0);
        }
        // The hour has come: they make do with whatever got done.
        if p.when.is_some_and(|w| t >= w) {
            for (i, x) in p.tasks.iter().enumerate() {
                if !x.done && matches!(x.kind, TaskKind::Count { .. } | TaskKind::Words | TaskKind::Build { .. }) {
                    self.plans.finish_task(id, i, t);
                }
            }
        }
        let Some(p) = self.plans.get(id).cloned() else { return };
        let place = p.place();
        let mut changed = false;
        for (i, x) in p.tasks.iter().enumerate() {
            if x.done || !p.ready(i, t) {
                continue;
            }
            // A named person, or everyone there, is simply up.
            let auto: Vec<i64> = if x.role.eq_ignore_ascii_case("everyone") && !matches!(x.kind, TaskKind::Gather { .. }) {
                self.cast.npcs.iter().filter(|n| p.known.contains(&n.def.id) && n.here() && !n.a.asleep && (n.a.pos - place).length() < p.clear + 25.0).map(|n| n.def.id).filter(|c| !x.claimed.contains(c) && !x.done_by.contains(c) && self.willing(*c, &p) >= 0.0).collect()
            } else if !x.role.is_empty() && !x.role.eq_ignore_ascii_case("everyone") {
                self.cast.npcs.iter().filter(|n| n.here() && fits(&x.role, n.name())).map(|n| n.def.id).filter(|c| !x.claimed.contains(c)).take(1).collect()
            } else {
                Vec::new()
            };
            for c in auto {
                self.claim(c, id, i);
            }
            let Some(x) = self.plans.get(id).and_then(|p| p.tasks.get(i)).cloned() else { continue };
            // Done with what they were doing?
            let settled: Vec<i64> = x.acting.iter().copied().filter(|c| self.cast.get(*c).is_none_or(|n| n.dead || (n.plan.is_empty() && n.a.task.is_none() && n.deed.is_none() && n.a.gesture.is_none()))).filter(|c| !x.done_by.contains(c)).collect();
            for c in settled {
                self.task_done_by(c, id, i);
            }
            let Some(x) = self.plans.get(id).and_then(|p| p.tasks.get(i)).cloned() else { continue };
            let done = match &x.kind {
                TaskKind::Count { what, n } => {
                    let room = (*n as f32).sqrt() * 2.0;
                    self.counted(&p, what, room).len() as u32 >= *n
                }
                TaskKind::Gather { n } => {
                    let r = p.clear + 6.0 + (x.claimed.len() as f32).sqrt() * 2.5;
                    // Whoever has come stands facing what they came for.
                    for c in &x.claimed {
                        if let Some(m) = self.cast.get_mut(*c).filter(|m| (m.a.pos - place).length() < r && m.plan.iter().all(|a| !matches!(a, Action::Goto { .. }))) {
                            let d = place - m.a.pos;
                            m.a.face(d, 10.0);
                        }
                    }
                    let present = x.claimed.iter().filter(|c| self.cast.get(**c).is_some_and(|m| m.here() && (m.a.pos - place).length() < r)).count() as u32;
                    let want = if *n > 0 { *n } else { ((x.claimed.len() as f32 * 0.7).ceil() as u32).max(1) };
                    let on_time = x.at.is_none_or(|at| t >= at);
                    let very_late = x.at.is_some_and(|at| t > at + DAY_SECONDS / 8.0);
                    on_time && (present >= want || (very_late && present >= 1))
                }
                TaskKind::Act { .. } => {
                    // Most of those in it have, or those who were going to have.
                    let whole = x.role.eq_ignore_ascii_case("everyone");
                    let most = x.done_by.len() as f32 >= x.claimed.len() as f32 * 0.6;
                    // Everyone's moment passes, whoever missed it.
                    !x.done_by.is_empty() && (!whole || most || t - x.began > MOMENT_HOURS * DAY_SECONDS / 24.0)
                }
                TaskKind::Fight { against } => {
                    let at = Vec3::new(against[0], 0.0, against[1]);
                    let Some(foes) = self.place_of(at) else {
                        self.plans.finish_task(id, i, t);
                        continue;
                    };
                    // Whoever has come starts on whoever lives there.
                    let them = self.people_of(foes);
                    let come: Vec<i64> = x.claimed.iter().copied().filter(|c| self.cast.get(*c).is_some_and(|n| n.here() && (Vec3::new(n.a.pos.x, 0.0, n.a.pos.z) - at).length() < 45.0)).collect();
                    if !come.is_empty() {
                        self.chronicle.places[foes].held_until = t + DAY_SECONDS / 8.0;
                        for c in &come {
                            for f in &them {
                                if self.social.anger(ActorId::Npc(*c), ActorId::Npc(*f)) < 0.5 {
                                    self.social.add_anger(ActorId::Npc(*c), ActorId::Npc(*f), 0.5);
                                }
                            }
                        }
                        if let Some(pm) = self.plans.get_mut(id) {
                            pm.last_work = t;
                        }
                    }
                    let left = them.iter().filter(|f| self.cast.get(**f).is_some_and(|n| n.here() && (Vec3::new(n.a.pos.x, 0.0, n.a.pos.z) - at).length() < 80.0)).count();
                    let ours = x.claimed.iter().filter(|c| self.cast.get(**c).is_some_and(|n| !n.dead)).count();
                    (!come.is_empty() && left == 0) || (!x.claimed.is_empty() && ours == 0)
                }
                TaskKind::Build { thing, .. } => {
                    let Some(site) = *thing else { continue };
                    let Some(at) = self.things.get(site).map(|th| th.pos) else {
                        self.lapse(id, "it was lost");
                        return;
                    };
                    if self.things.get(site).is_none_or(|th| th.origin.site.is_none()) {
                        true
                    } else {
                        let r = self.things.get(site).and_then(|th| self.snap.type_of(th.type_id).map(|ty| ty.radius() * th.scale)).unwrap_or(1.0) + 4.0;
                        let hands: Vec<i64> = x.claimed.iter().copied().filter(|c| self.cast.get(*c).is_some_and(|n| n.here() && !n.a.asleep && (n.a.pos - at).length() < r && !n.plan.iter().any(|a| matches!(a, Action::Goto { .. })))).collect();
                        let mut finished = false;
                        for c in &hands {
                            finished |= self.work_site(site, *c, 1.0);
                            if finished {
                                break;
                            }
                        }
                        if !hands.is_empty() {
                            if let Some(pm) = self.plans.get_mut(id) {
                                pm.last_work = t;
                            }
                        }
                        finished
                    }
                }
                TaskKind::Words => {
                    if !x.done_by.is_empty() {
                        true
                    } else {
                        // Nobody to work out how: time alone does it.
                        !self.has_llm && !x.claimed.is_empty() && t - p.last_work > 120.0
                    }
                }
            };
            if done {
                changed = true;
                let name = x.text.clone();
                if let Some(pm) = self.plans.get_mut(id) {
                    pm.last_work = t;
                    if let Some(tm) = pm.tasks.get_mut(i) {
                        if tm.every.is_some() {
                            tm.done_day = (t / DAY_SECONDS).floor();
                            tm.claimed.clear();
                            tm.acting.clear();
                            tm.done_by.clear();
                        } else {
                            tm.done = true;
                        }
                    }
                }
                for c in x.claimed.iter().copied() {
                    if let Some(i) = p.idea {
                        self.idea_practised(c, i);
                    }
                }
                self.event("task_done", Some(ActorId::Npc(p.by)), None, format!("{name} ({}): done", p.what), Some(place), json!({ "plan": id, "task": i }));
                if matches!(x.kind, TaskKind::Build { .. }) {
                    self.consume_brought(&p);
                }
                if let TaskKind::Count { what, .. } = &x.kind {
                    self.face_them(&p, what, (x.layout, 0.0));
                }
            } else if let TaskKind::Count { what, .. } = &x.kind {
                self.face_them(&p, what, (x.layout, 0.0));
            }
        }
        let Some(p) = self.plans.get(id).cloned() else { return };
        if !p.standing && p.tasks.iter().all(|x| x.done) {
            self.plan_finished(id);
            return;
        }
        let stale = STALE_DAYS * DAY_SECONDS;
        let waiting = p.when.is_some_and(|w| t < w);
        if !changed && !waiting && t - p.last_work > stale * if p.standing { 3.0 } else { 1.0 } {
            self.lapse(id, "nobody saw it through");
        }
    }

    /// What was brought for it has gone into it.
    fn consume_brought(&mut self, p: &Plan) {
        for x in &p.tasks {
            let TaskKind::Count { what, n } = &x.kind else { continue };
            let room = (*n as f32).sqrt() * 2.0;
            for tg in self.counted(p, what, room).into_iter().take(*n as usize) {
                if let Some(id) = self.liven(&tg) {
                    self.things.remove(id);
                }
            }
        }
    }

    /// Things set out in a layout face what they were set out for.
    fn face_them(&mut self, p: &Plan, what: &str, _how: (Layout, f32)) {
        let at = p.place();
        let ids: Vec<super::things::ThingId> = self.counted(p, what, 12.0).into_iter().filter_map(|tg| if let Target::Thing(id) = tg { Some(id) } else { None }).collect();
        for id in ids {
            if let Some(th) = self.things.get_mut(id) {
                // Set out for this: whoever means to do it answers for it now.
                th.origin.owner = th.origin.owner.or(Some(ActorId::Npc(p.by).code()));
                let d = at - th.pos;
                let yaw = d.x.atan2(d.z);
                if (th.yaw - yaw).abs() > 0.02 {
                    th.yaw = yaw;
                    th.dirty = true;
                }
            }
        }
    }

    /// (For a place out of sight.)
    pub(super) fn plan_is_done(&mut self, id: u64) {
        self.plan_finished(id);
    }

    fn plan_finished(&mut self, id: u64) {
        let t = self.t;
        let Some(p) = self.plans.get_mut(id) else { return };
        p.status = PlanStatus::Done;
        p.last_work = t;
        let p = p.clone();
        let msg = format!("{} is done", p.what);
        self.event("plan_done", Some(ActorId::Npc(p.by)), None, msg.clone(), Some(p.place()), json!({ "plan": id, "people": p.people.len() }));
        self.note_near(p.place(), 40.0, super::Note::Notable(format!("{}.", super::physics::cap(&msg))));
        let folk: Vec<i64> = p.people.iter().copied().collect();
        for c in &folk {
            self.out.push(Request::Witness { cid: *c, text: format!("We did it together: {}.", p.what), importance: 0.7 });
            for o in &folk {
                if c < o {
                    self.social.bond(ActorId::Npc(*c), ActorId::Npc(*o), 0.05, t);
                }
            }
        }
    }

    pub(super) fn lapse(&mut self, id: u64, why: &str) {
        let t = self.t;
        let Some(p) = self.plans.get_mut(id) else { return };
        p.status = PlanStatus::Lapsed;
        p.last_work = t;
        let p = p.clone();
        self.event("plan_lapsed", Some(ActorId::Npc(p.by)), None, format!("{} came to nothing ({why})", p.what), Some(p.place()), json!({ "plan": id }));
        self.out.push(Request::Witness { cid: p.by, text: format!("I meant to {}, and it came to nothing: {why}.", p.what), importance: 0.6 });
    }
}
