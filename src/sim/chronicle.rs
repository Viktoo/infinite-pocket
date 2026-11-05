//! Places, and what happens in them. A settlement is whoever's homes lie
//! together; it keeps a chronicle, a page a day, written from what happened
//! there. The chronicle only reads: nobody is pushed by it. It is told to whoever
//! comes back, and it is how places out of sight go on: nobody walks about
//! there, but time passes, work gets done, children come, and word of it is
//! written down. Near or far, a place is one whole: if anyone of it is in
//! range, all of it runs.

use super::plans::{Plan, PlanStatus, TaskKind};
use super::{ActorId, Note, Sim};
use crate::render::sky::DAY_SECONDS;
use crate::world::species::Mind;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The events worth writing down.
const NOTABLE: &[&str] = &["died", "born", "bonded", "parted", "grew_up", "plan_started", "plan_done", "plan_lapsed", "site_done", "idea", "angered", "traded", "took", "claimed", "habit_kept", "battle", "traveler_fell"];
/// The most a day's page draws on, and the pages a place keeps.
const MOST_A_DAY: usize = 40;
const PAGES: usize = 60;
/// A battle's walk: how fast a party goes when nobody is watching (m/s).
const MARCH: f32 = 1.5;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub day: i64,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Place {
    pub at: [f32; 2],
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub today: Vec<String>,
    #[serde(default)]
    pub last_day: i64,
    /// Kept awake till then (a party has come to it).
    #[serde(default)]
    pub held_until: f64,
    /// Anyone of it in range.
    #[serde(skip)]
    pub awake: bool,
}

impl Place {
    pub fn centre(&self) -> Vec3 {
        Vec3::new(self.at[0], 0.0, self.at[1])
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Chronicle {
    pub places: Vec<Place>,
    #[serde(skip)]
    pub seen: u64,
}

impl Sim {
    /// Which place a home belongs to.
    pub fn place_of(&self, home: Vec3) -> Option<usize> {
        self.chronicle.places.iter().enumerate().filter(|(_, p)| (p.centre() - Vec3::new(home.x, 0.0, home.z)).length() < super::reflect::SETTLEMENT).min_by(|a, b| (a.1.centre() - home).length().total_cmp(&(b.1.centre() - home).length())).map(|x| x.0)
    }

    pub fn place_named(&self, name: &str) -> Option<usize> {
        let q = name.trim();
        self.chronicle.places.iter().position(|p| !p.name.is_empty() && (p.name.eq_ignore_ascii_case(q) || super::goals::fits(q, &p.name)))
    }

    /// Everyone living at a place.
    pub fn people_of(&self, place: usize) -> Vec<i64> {
        let Some(p) = self.chronicle.places.get(place) else { return Vec::new() };
        let c = p.centre();
        self.cast.npcs.iter().filter(|n| self.person(n.def.id) && (Vec3::new(n.def.home.x, 0.0, n.def.home.z) - c).length() < super::reflect::SETTLEMENT).map(|n| n.def.id).collect()
    }

    /// Who is awake where. Called often enough for people to keep running when they walk out of range.
    pub fn wake_places(&mut self) {
        // New homes, new places.
        let homes: Vec<Vec3> = self.cast.npcs.iter().filter(|n| self.person(n.def.id)).map(|n| n.def.home).collect();
        for h in homes {
            if self.place_of(h).is_none() {
                self.chronicle.places.push(Place { at: [h.x, h.z], last_day: (self.t / DAY_SECONDS).floor() as i64, ..Default::default() });
            }
        }
        let t = self.t;
        let spots = self.traveler_spots();
        let medium = self.cfg.medium;
        let mut awake = vec![false; self.chronicle.places.len()];
        for n in self.cast.npcs.iter().filter(|n| !n.dead) {
            if spots.iter().any(|s| (*s - n.a.pos).length() <= medium) {
                if let Some(i) = self.place_of(n.def.home) {
                    awake[i] = true;
                }
            }
        }
        for (p, a) in self.chronicle.places.iter_mut().zip(awake) {
            p.awake = a || p.held_until > t;
        }
        let list: Vec<(i64, bool)> = self.cast.npcs.iter().map(|n| (n.def.id, self.place_of(n.def.home).is_some_and(|i| self.chronicle.places[i].awake))).collect();
        for (c, a) in list {
            if let Some(n) = self.cast.get_mut(c) {
                n.place_awake = a;
            }
        }
    }

    /// Once a game minute: what happened is noted; a day done is written up;
    /// places out of sight go on.
    pub fn step_chronicle(&mut self) {
        self.wake_places();
        self.note_events();
        let day = (self.t / DAY_SECONDS).floor() as i64;
        for i in 0..self.chronicle.places.len() {
            if self.chronicle.places[i].last_day < day {
                self.write_page(i, day - 1);
                self.chronicle.places[i].last_day = day;
            }
            if !self.chronicle.places[i].awake {
                self.place_goes_on(i, 60.0);
            }
        }
    }

    fn note_events(&mut self) {
        let total = self.log.total;
        let new = (total.saturating_sub(self.chronicle.seen) as usize).min(self.log.recent.len());
        self.chronicle.seen = total;
        let lines: Vec<(Vec3, String)> = self.log.recent.iter().rev().take(new).filter(|e| NOTABLE.contains(&e.kind.as_str())).filter_map(|e| e.pos.map(|p| (Vec3::from(p), e.text.clone()))).collect();
        for (p, text) in lines.into_iter().rev() {
            let c = Vec3::new(p.x, 0.0, p.z);
            let near = self.chronicle.places.iter_mut().filter(|x| (x.centre() - c).length() < super::reflect::SETTLEMENT + 60.0).min_by(|a, b| (a.centre() - c).length().total_cmp(&(b.centre() - c).length()));
            if let Some(place) = near {
                if place.today.len() < MOST_A_DAY && !place.today.contains(&text) {
                    place.today.push(text);
                }
            }
        }
    }

    /// A day's page: written, with someone to write it; else what happened, plainly.
    fn write_page(&mut self, i: usize, day: i64) {
        let folk = self.people_of(i);
        if folk.is_empty() {
            return;
        }
        let p = &mut self.chronicle.places[i];
        let events = std::mem::take(&mut p.today);
        let (awake, name, at) = (p.awake, p.name.clone(), p.centre());
        let last = p.pages.last().map(|x| x.text.clone()).unwrap_or_default();
        if self.has_llm && (!events.is_empty() || !awake) {
            let who: Vec<String> = folk.iter().take(30).filter_map(|c| self.cast.get(*c).map(|n| format!("{} ({})", n.name(), n.def.persona.personality.chars().take(40).collect::<String>()))).collect();
            let afoot = self.place_plans(i);
            let held = folk.first().and_then(|c| self.culture_line(*c)).unwrap_or_default();
            let mode = if awake { "The place is in full view: tell only what happened." } else { "Nobody is watching this place just now. Besides telling the day, say what they got up to, if anything came of it: \"ideas\" and \"plans\" (see below)." };
            let context = format!("The place: {}.\nWho lives here: {}.\nWhat people hold: {held}\nWhat is afoot: {afoot}\nThe day before: {last}\nWhat happened today:\n{}\n{mode}", if name.is_empty() { "as yet unnamed" } else { &name }, who.join("; "), events.join("\n"));
            self.think(super::thoughts::Thought::Page { place: i, day }, "chronicle", context, at);
        } else if !events.is_empty() {
            self.add_page(i, day, events.join(". "));
        }
    }

    fn place_plans(&self, i: usize) -> String {
        let folk = self.people_of(i);
        let list: Vec<String> = self.plans.list.iter().filter(|p| p.open() && folk.contains(&p.by)).map(|p| format!("{} ({})", p.what, self.actor_name(ActorId::Npc(p.by)))).collect();
        if list.is_empty() { "nothing in particular".into() } else { list.join("; ") }
    }

    fn add_page(&mut self, i: usize, day: i64, text: String) {
        let p = &mut self.chronicle.places[i];
        p.pages.push(Page { day, text: text.clone() });
        while p.pages.len() > PAGES {
            p.pages.remove(0);
        }
        let name = if p.name.is_empty() { "here".to_string() } else { format!("in {}", p.name) };
        if p.awake {
            let at = p.centre();
            self.note_near(at, self.cfg.medium, Note::Ambient(format!("Yesterday {name}: {text}")));
        }
    }

    /// {"story": "…", "ideas": ["…"], "plans": [{"by": a name, "what": "…"}]}.
    pub fn on_page(&mut self, i: usize, day: i64, v: &Value) {
        if let Some(story) = v.get("story").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
            self.add_page(i, day, story.trim().to_string());
        }
        // Far from anyone, what they thought and set out to do comes from here.
        if self.chronicle.places.get(i).is_none_or(|p| p.awake) {
            return;
        }
        let folk = self.people_of(i);
        let t = self.t;
        for x in v.get("ideas").and_then(|x| x.as_array()).into_iter().flatten().take(2) {
            let Some(text) = x.as_str().filter(|s| !s.trim().is_empty()) else { continue };
            let by = folk.first().copied();
            let id = self.ideas.intern(text, by, t, false);
            for c in folk.iter().take(folk.len().div_ceil(2)) {
                self.ideas.hold(*c, id, 0.5, t, None);
            }
        }
        for x in v.get("plans").and_then(|x| x.as_array()).into_iter().flatten().take(1) {
            let by = x.get("by").and_then(|b| b.as_str()).and_then(|b| folk.iter().copied().find(|c| self.cast.get(*c).is_some_and(|n| super::goals::fits(b, n.name()))));
            if let Some(by) = by {
                self.start_plan(by, x);
            }
        }
    }

    /// Time passing in a place nobody is near: bodies don't walk, but work
    /// gets done at the pace it would, and young come.
    fn place_goes_on(&mut self, i: usize, secs: f32) {
        let folk = self.people_of(i);
        if folk.is_empty() {
            return;
        }
        let t = self.t;
        let plans: Vec<Plan> = self.plans.list.iter().filter(|p| p.open() && folk.contains(&p.by)).cloned().collect();
        for p in plans {
            self.plan_goes_on(&p, &folk, secs);
        }
        // Couples, a roof, time.
        let speed = self.cfg.life_speed;
        if speed > 0.0 {
            for (x, a) in folk.iter().enumerate() {
                for b in folk.iter().skip(x + 1) {
                    let bonded = self.social.rel(ActorId::Npc(*a), ActorId::Npc(*b)).is_some_and(|r| r.partner && r.affection > 0.6);
                    let ready = |s: &Sim, c: i64| s.grown(c) && s.cast.get(c).is_some_and(|n| t - n.last_birth > DAY_SECONDS / speed as f64);
                    if bonded && ready(self, *a) && ready(self, *b) && self.rand() < 0.01 * speed.min(10.0) {
                        self.birth(*a, *b);
                    }
                }
            }
        }
    }

    fn plan_goes_on(&mut self, p: &Plan, folk: &[i64], secs: f32) {
        let t = self.t;
        let half_hour = super::headless::hour_s() * 0.5;
        for (n, x) in p.tasks.iter().enumerate() {
            if x.done || !p.ready_now(n, t) {
                continue;
            }
            match &x.kind {
                TaskKind::Build { thing: Some(site), .. } => {
                    let hands = folk.len().div_ceil(3).max(1);
                    for c in folk.iter().take(hands) {
                        self.work_site(*site, *c, secs);
                    }
                    if self.things.get(*site).is_none_or(|th| th.origin.site.is_none()) {
                        self.plans.finish_task(p.id, n, t);
                    }
                }
                TaskKind::Build { thing: None, .. } => {}
                TaskKind::Fight { .. } => self.far_battle(p.id, n),
                _ => {
                    // A task at a time, each taking its while.
                    if t - p.last_work > half_hour {
                        self.plans.finish_task(p.id, n, t);
                    }
                }
            }
            break;
        }
        if !p.standing && self.plans.get(p.id).is_some_and(|q| q.status == PlanStatus::Open && q.tasks.iter().all(|x| x.done)) {
            self.plan_is_done(p.id);
        }
    }

    /// Two places come to blows with nobody there to see: told by numbers.
    fn far_battle(&mut self, plan: u64, task: usize) {
        let Some(p) = self.plans.get(plan).cloned() else { return };
        let TaskKind::Fight { against } = p.tasks[task].kind.clone() else { return };
        let them = self.place_of(Vec3::new(against[0], 0.0, against[1]));
        let Some(them) = them else {
            self.plans.finish_task(plan, task, self.t);
            return;
        };
        let foes = self.people_of(them);
        // Nobody to see who really went: whoever would have.
        let ours: Vec<i64> = self.neighbours(p.by).into_iter().filter(|c| self.grown(*c) && self.willing(*c, &p) >= 0.0).collect();
        let dist = self.cast.get(p.by).map(|n| (n.def.home - Vec3::new(against[0], n.def.home.y, against[1])).length()).unwrap_or(0.0);
        if self.t - p.since < (dist / MARCH) as f64 {
            return;
        }
        let strength = |s: &Sim, v: &[i64]| v.iter().filter_map(|c| s.cast.get(*c)).map(|n| 0.5 + n.traits.brave).sum::<f32>();
        let (a, d) = (strength(self, &ours), strength(self, &foes));
        let losses = |s: &mut Sim, v: &[i64], against: f32, own: f32| {
            let n = ((v.len() as f32) * 0.5 * against / (against + own).max(0.1) * (0.5 + s.rand())).round() as usize;
            n.min(v.len())
        };
        let (la, ld) = (losses(self, &ours, d, a), losses(self, &foes, a, d));
        let (ourname, theirname) = (self.place_label(self.cast.get(p.by).map(|n| n.def.home).unwrap_or_default()), self.chronicle.places[them].name.clone());
        let theirs = if theirname.is_empty() { "the next place".to_string() } else { theirname };
        for c in ours.iter().rev().take(la) {
            self.kill(*c, &format!("killed fighting the people of {theirs}"), None);
        }
        for c in foes.iter().rev().take(ld) {
            self.kill(*c, &format!("killed when the people of {ourname} came"), None);
        }
        let at = Vec3::new(against[0], self.snap.terrain.height(against[0], against[1]), against[1]);
        self.event("battle", Some(ActorId::Npc(p.by)), None, format!("the people of {ourname} fought the people of {theirs}: {la} and {ld} dead"), Some(at), json!({ "ours": la, "theirs": ld }));
        // Nobody forgets.
        for x in &ours {
            for y in &foes {
                self.social.add_anger(ActorId::Npc(*x), ActorId::Npc(*y), 0.3);
                self.social.add_anger(ActorId::Npc(*y), ActorId::Npc(*x), 0.3);
            }
        }
        for c in ours.iter().chain(foes.iter()).copied().collect::<Vec<_>>() {
            if self.cast.get(c).is_some_and(|n| !n.dead && n.species.mind == Mind::Sapient) {
                self.out.push(super::Request::Witness { cid: c, text: format!("There was fighting between the people of {ourname} and of {theirs}: {la} and {ld} dead."), importance: 0.9 });
            }
        }
        self.plans.finish_task(plan, task, self.t);
    }

    pub fn place_label(&self, home: Vec3) -> String {
        self.place_of(home).map(|i| self.chronicle.places[i].name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "this place".into())
    }

    /// The latest of a place's story, for someone thinking over their life.
    pub fn story_line(&self, cid: i64) -> Option<String> {
        let home = self.cast.get(cid)?.def.home;
        let p = self.chronicle.places.get(self.place_of(home)?)?;
        let text: Vec<&str> = p.pages.iter().rev().take(2).map(|x| x.text.as_str()).collect();
        (!text.is_empty()).then(|| format!("{}Lately here: {}", if p.name.is_empty() { String::new() } else { format!("This place is {}. ", p.name) }, text.into_iter().rev().collect::<Vec<_>>().join(" ")))
    }

    /// Other places they have heard of, for whoever is thinking on it.
    pub fn others_line(&self, cid: i64) -> Option<String> {
        let home = self.cast.get(cid)?.def.home;
        let here = self.place_of(home)?;
        let list: Vec<String> = self.chronicle.places.iter().enumerate().filter(|(i, p)| *i != here && !p.name.is_empty()).map(|(_, p)| format!("{} ({:.0} m {})", p.name, (p.centre() - Vec3::new(home.x, 0.0, home.z)).length(), super::compass(p.centre() - home))).take(4).collect();
        (!list.is_empty()).then(|| format!("Other places: {}.", list.join(", ")))
    }
}
