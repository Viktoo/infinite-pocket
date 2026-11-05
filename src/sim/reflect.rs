//! Thinking over one's life. Once a day, in the morning (or soon after
//! something that shook them), a person stops to think: what has happened,
//! who matters and how, what they want and haven't got, what bothers them
//! about this place or is missing from it. It is the planner's own call with
//! a different question, and what comes of it lands in primitives: aims,
//! habits, feelings, later ideas and plans. Nothing tells them what to want.
//!
//! A habit is a goal that comes round again (`Goal::every`): an hour of the
//! day, maybe a place, maybe someone to bring along. Keeping it strengthens
//! it, missing it wears it away. That is all a morning at the bluff or a
//! cup with a friend is, to the engine.

use super::goals::{Every, Source, Want};
use super::{ActorId, Request, Sim};
use crate::render::sky::DAY_SECONDS;
use crate::world::species::Mind;
use glam::Vec3;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A person thinks it over this often at most (game days), and sooner by
/// this much after something that shook them.
const REFLECT_GAP: f64 = 0.8;
const SHAKEN_GAP: f64 = 0.15;
/// How far off is still "here" for what stands around them (m).
const PLACE_RANGE: f32 = 130.0;
/// A settlement: whoever's home is this near theirs (m).
pub const SETTLEMENT: f32 = 160.0;
/// How long a habit holds them to be kept (game seconds): half a game hour.
const DWELL: f64 = DAY_SECONDS / 48.0;
/// How many habits one person keeps.
const MAX_HABITS: usize = 3;
/// What a feeling said in a reply can move by at most, each.
const FEEL_MOST: f32 = 0.3;

impl Sim {
    /// Who thinks for themselves and lives here: the sapient not made to harm.
    pub fn person(&self, cid: i64) -> bool {
        self.cast.get(cid).is_some_and(|n| !n.dead && n.species.mind == Mind::Sapient && !n.species.hostile && !n.species.touch.harms())
    }

    /// Everyone who lives in `cid`'s settlement, themselves included.
    pub fn neighbours(&self, cid: i64) -> Vec<i64> {
        let Some(home) = self.cast.get(cid).map(|n| n.def.home) else { return Vec::new() };
        self.cast.npcs.iter().filter(|n| self.person(n.def.id) && (n.def.home - home).length() < SETTLEMENT).map(|n| n.def.id).collect()
    }

    /// Once a second: whoever's turn it is thinks it over.
    pub fn step_reflection(&mut self) {
        if !self.has_llm {
            return;
        }
        let (t, hour) = (self.t, self.hour());
        let due: Vec<i64> = self
            .cast
            .npcs
            .iter()
            .filter(|n| n.here() && !n.a.asleep && n.growth >= 0.5 && !n.a.carried() && self.talking_to != Some(n.def.id))
            .filter(|n| {
                let since = (t - n.reflected) / DAY_SECONDS;
                // Spread through the morning, so a village doesn't think all at once.
                let turn = 6.0 + (n.def.id as f32 * 2.399).sin().abs() * 5.0;
                ((since > REFLECT_GAP || n.reflected == 0.0) && hour >= turn && hour < 20.0) || (n.shaken && since > SHAKEN_GAP)
            })
            .map(|n| n.def.id)
            .collect();
        for c in due {
            if self.person(c) && self.cast.get(c).is_some_and(|n| n.place_awake || self.dist_to_travelers(n.a.pos) <= self.cfg.medium) {
                self.reflect(c);
            }
        }
    }

    /// Ask them to think it over.
    pub fn reflect(&mut self, cid: i64) {
        let t = self.t;
        let Some(n) = self.cast.get_mut(cid) else { return };
        n.reflected = t;
        n.shaken = false;
        let strange = n.traits.strange;
        let at = n.a.pos;
        let young = n.growth < 0.99;
        let what = format!(
            "You stop for a moment and think over your life. What has happened lately? Who matters to you, and how? What do you want and haven't got? What bothers you about this place, or is missing from it? If you could change or add one thing here, what would it be? How far your mind strays from other people's, 0-1: {strange:.1}: the further, the less like anyone else's thoughts.{} Answer with what comes of it, in your own terms for this place, using whichever fit: \"aim\" (something you now mean to bring about), \"habit\" (something you come to do every day), \"idea\" (something you have come to think), \"plan\" (something you mean to get others to do with you), \"feel\" (how you have come to feel about someone), \"bond\", \"claim\". Something real, not nothing, unless truly nothing moves you today. Steps only if you get up and act on it now.\n{}",
            if young { " You are still young." } else { "" },
            [self.place_line(cid), self.alone_line(cid), self.story_line(cid), self.others_line(cid)].into_iter().flatten().collect::<Vec<_>>().join("\n")
        );
        let context = self.decide_context(cid, &what);
        self.request_weighted(Request::Decide { cid, event: "reflect".into(), context }, at, 0.8);
    }

    /// What stands around them and who lives here, for thinking over.
    pub fn place_line(&self, cid: i64) -> Option<String> {
        let home = self.cast.get(cid)?.def.home;
        let mut stands: BTreeMap<String, u32> = BTreeMap::new();
        for pl in &self.snap.instances {
            if (pl.pos - home).length() < PLACE_RANGE && !self.things.by_instance.contains_key(&pl.id) {
                if let Some(ty) = self.snap.type_of(pl.type_id).filter(|ty| ty.radius() * pl.scale > 0.4) {
                    *stands.entry(ty.name().to_string()).or_default() += 1;
                }
            }
        }
        for th in self.things.live().filter(|th| (th.pos - home).length() < PLACE_RANGE && !th.held()) {
            if let Some(ty) = self.snap.type_of(th.type_id).filter(|ty| ty.radius() * th.scale > 0.4) {
                *stands.entry(ty.name().to_string()).or_default() += 1;
            }
        }
        let stands: Vec<String> = stands.into_iter().map(|(k, n)| if n > 1 { format!("{n} {k}") } else { k }).take(40).collect();
        let people: Vec<String> = self.neighbours(cid).into_iter().filter(|o| *o != cid).filter_map(|o| self.cast.get(o).map(|n| n.name().to_string())).take(40).collect();
        let building = self.sites_line(home).map(|l| format!("\nGoing up: {l}.")).unwrap_or_default();
        Some(format!("What stands around here: {}.{building}\nWho lives here: {}.", if stands.is_empty() { "nothing much".into() } else { stands.join(", ") }, if people.is_empty() { "only you".into() } else { people.join(", ") }))
    }

    /// What a decision says about their mind: a habit taken up, a feeling.
    pub fn decision_mind(&mut self, cid: i64, d: &crate::world::characters::Decision) {
        if let Some(i) = &d.idea {
            self.decision_idea(cid, i);
        }
        if let Some(h) = &d.habit {
            self.take_up_habit(cid, h);
        }
        if let Some(c) = &d.claim {
            self.decision_claim(cid, c);
        }
        if let Some(j) = d.join.as_deref() {
            self.decision_join(cid, j);
        }
        if let Some(p) = &d.plan {
            if let Some(id) = self.start_plan(cid, p) {
                if self.plans.get(id).is_some_and(|x| !x.tasks.is_empty()) {
                    self.claim_first(cid, id);
                }
            }
        }
        if let Some(Value::Array(v)) = &d.feel {
            for f in v.iter().take(4) {
                self.feel_from(cid, f);
            }
        }
    }

    fn feel_from(&mut self, cid: i64, f: &Value) {
        let me = ActorId::Npc(cid);
        let at = self.actor(me).map(|a| a.pos).unwrap_or_default();
        let Some(name) = f.get("who").and_then(|x| x.as_str()) else { return };
        let Some(super::Target::Actor(o)) = self.find_named(name, at, me) else { return };
        if o == me {
            return;
        }
        let v = |k: &str| f.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(-FEEL_MOST as f64, FEEL_MOST as f64) as f32;
        let (anger, awe, aff, trust) = (v("anger"), v("awe"), v("affection"), v("trust"));
        self.social.add_anger(me, o, anger);
        self.social.add_awe(me, o, awe);
        if aff != 0.0 || trust != 0.0 {
            let r = self.social.rel_mut(me, o);
            r.affection = (r.affection + aff).clamp(-1.0, 1.0);
            r.trust = (r.trust + trust).clamp(-1.0, 1.0);
        }
    }

    /// {"text", "from_hour", "to_hour", "place", "with"}.
    pub fn take_up_habit(&mut self, cid: i64, h: &Value) {
        let me = ActorId::Npc(cid);
        let s = |k: &str| h.get(k).and_then(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
        let Some(text) = s("text") else { return };
        let from = h.get("from_hour").and_then(|x| x.as_f64()).unwrap_or(8.0) as f32;
        let to = h.get("to_hour").and_then(|x| x.as_f64()).unwrap_or(from as f64 + 1.5) as f32;
        if self.goals.list.iter().filter(|g| g.owner == cid && g.open() && g.every.is_some()).count() >= MAX_HABITS {
            return;
        }
        let at = self.actor(me).map(|a| a.pos).unwrap_or_default();
        let with = s("with").and_then(|n| match self.find_named(&n, at, me) {
            Some(super::Target::Actor(o)) if o != me => Some(o),
            _ => None,
        });
        let want = match s("place") {
            Some(place) => Want::Be { place },
            None => Want::Words { text: text.clone() },
        };
        let id = self.add_goal(cid, want, &text, "how I like to live", 0.5, None, None, Source::Plan);
        if let Some(g) = self.goals.list.iter_mut().find(|g| g.id == id) {
            g.every = Some(Every { from: from.rem_euclid(24.0), to: to.rem_euclid(24.0), ..Default::default() });
            g.with = with;
        }
    }

    /// Whether a habit of theirs holds them up now (past bedtime, say).
    /// Dark has only just come and they aren't ready for bed: the sociable stay
    /// up longest, children not at all, and nobody with the dark's own about.
    pub fn evening_yet(&self, cid: i64) -> bool {
        const DARK: f32 = 19.2;
        const LONGEST: f32 = 3.0;
        let Some(n) = self.cast.get(cid) else { return false };
        let hour = self.hour();
        !self.night.hunting && self.person(cid) && self.grown(cid) && hour >= DARK && hour - DARK < n.traits.sociable * LONGEST
    }

    pub fn habit_due(&self, cid: i64) -> bool {
        let (hour, day) = (self.hour(), (self.t / DAY_SECONDS).floor());
        self.goals.list.iter().any(|g| g.owner == cid && g.open() && g.every.as_ref().is_some_and(|e| e.open_at(hour) && e.done_day != day))
    }

    /// Every few seconds: habits kept, missed, and whoever is brought along.
    pub fn step_habits(&mut self) {
        let (t, hour, day) = (self.t, self.hour(), (self.t / DAY_SECONDS).floor());
        let list: Vec<(u64, i64, Every, Want, String, Option<ActorId>)> = self.goals.list.iter().filter(|g| g.open()).filter_map(|g| g.every.clone().map(|e| (g.id, g.owner, e, g.want.clone(), g.text.clone(), g.with))).collect();
        for (id, owner, e, want, text, with) in list {
            let me = ActorId::Npc(owner);
            let name = self.actor_name(me);
            let open = e.open_at(hour);
            if !open {
                // The hour went by and they didn't: it wears away.
                if e.done_day != day && e.missed_day != day && (hour - e.to).rem_euclid(24.0) < 1.0 && e.started_day <= day {
                    let gone = self.edit_every(id, |g, ev| {
                        ev.missed_day = day;
                        ev.since = None;
                        g.priority = (g.priority - 0.1).max(0.0);
                        g.priority <= 0.15
                    });
                    if gone {
                        self.close_goal(id, false, "it fell away");
                    }
                }
                continue;
            }
            if e.done_day == day || self.cast.get(owner).is_none_or(|n| n.a.asleep || !n.here()) {
                continue;
            }
            let Some(pos) = self.actor(me).map(|a| a.pos) else { continue };
            // Who they bring along, once, when the hour comes.
            if let Some(w) = with.filter(|_| e.asked_day != day) {
                self.edit_every(id, |_, ev| {
                    ev.asked_day = day;
                    false
                });
                self.invite(owner, w, &want, &text, &e);
            }
            let place = match &want {
                Want::Be { place } => self.find_named(place, pos, me).and_then(|tg| self.resolve(&tg, me)).map(|r| r.pos),
                _ => Some(pos),
            };
            let there = place.is_some_and(|p| Vec3::new(p.x - pos.x, 0.0, p.z - pos.z).length() < 6.0);
            if !there {
                self.edit_every(id, |_, ev| {
                    ev.since = None;
                    false
                });
                continue;
            }
            let Some(since) = e.since else {
                self.edit_every(id, |_, ev| {
                    ev.since = Some(t);
                    false
                });
                // Come to do it: what they do there is up to them.
                if self.has_llm {
                    self.ask_planner_weighted(owner, "habit", &format!("It is the hour you keep for this: {text}. You are there. What do you do?"), false, 0.5);
                }
                continue;
            };
            if t - since < DWELL {
                continue;
            }
            self.edit_every(id, |g, ev| {
                ev.done_day = day;
                ev.since = None;
                ev.kept += 1;
                g.priority = (g.priority + 0.05).min(1.0);
                false
            });
            if let Some(n) = self.cast.get_mut(owner) {
                n.needs.fun = (n.needs.fun - 0.2).max(0.0);
            }
            if let Some(w) = with.filter(|w| self.actor(*w).is_some_and(|a| (a.pos - pos).length() < 8.0)) {
                self.social.bond(me, w, 0.04, t);
                if let ActorId::Npc(wc) = w {
                    self.social.want_chat(owner, wc, t);
                }
            }
            self.event("habit_kept", Some(me), None, format!("{name}: {text}"), Some(pos), json!({ "goal": id, "kept": e.kept + 1 }));
            self.practised(owner, id);
        }
    }

    /// Something they keep to: whatever idea stands behind it is practised,
    /// and whoever saw takes a little of it (see `ideas`).
    fn practised(&mut self, owner: i64, goal: u64) {
        let id = self.goals.list.iter().find(|g| g.id == goal).and_then(|g| g.idea);
        let id = id.or_else(|| {
            let text = self.goals.list.iter().find(|g| g.id == goal).map(|g| g.text.clone())?;
            let t = self.t;
            let id = self.ideas.intern(&text, Some(owner), t, false);
            if self.ideas.conviction(owner, id) < 0.3 {
                self.ideas.hold(owner, id, 0.4, t, None);
            }
            if let Some(g) = self.goals.list.iter_mut().find(|g| g.id == goal) {
                g.idea = Some(id);
            }
            Some(id)
        });
        if let Some(id) = id {
            self.idea_practised(owner, id);
        }
    }

    fn edit_every(&mut self, id: u64, f: impl FnOnce(&mut super::goals::Goal, &mut Every) -> bool) -> bool {
        let Some(g) = self.goals.list.iter_mut().find(|g| g.id == id) else { return false };
        let Some(mut e) = g.every.take() else { return false };
        let r = f(g, &mut e);
        g.every = Some(e);
        r
    }

    /// Ask someone along: they come if they would, for this once.
    fn invite(&mut self, owner: i64, w: ActorId, want: &Want, text: &str, e: &Every) {
        let ActorId::Npc(wc) = w else { return };
        let me = ActorId::Npc(owner);
        let name = self.actor_name(me);
        let close = matches!((self.actor(me), self.actor(w)), (Some(a), Some(b)) if (a.pos - b.pos).length() < 120.0 && !b.asleep);
        if !close || !self.npc_goes_along(wc, me) {
            return;
        }
        let place = match want {
            Want::Be { place } => place.clone(),
            _ => name.clone(),
        };
        let left = (e.to - self.hour()).rem_euclid(24.0) as f64 * super::headless::hour_s();
        self.add_goal(wc, Want::Be { place }, &format!("join {name}: {text}"), &format!("{name} asked me along"), 0.7, Some(self.t + left), None, Source::Mission);
    }
}
