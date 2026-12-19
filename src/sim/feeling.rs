//! Feeling. Seeing someone hurt moves a being by who they care about: how
//! much they care for the one harmed, less how much they care for the one who
//! did it. It comes out as fear, anger, or both (`Rel::fear`, `Rel::anger`,
//! one way each), split by nature and by how the two compare. Awe (`Rel::awe`)
//! comes from seeing someone do what nobody here can.
//!
//! Nothing here names phantoms, dogs or the traveler. Anger only says who
//! someone is angry at and how much; the thinking are told it and choose (a
//! shout, fetching others, a plan for next week), and when nobody thinks for
//! them it is a reflex: take up something that strikes and go at them.

use super::scorer::SAFETY;
use super::{ActorId, Request, Sim};
use crate::render::sky::DAY_SECONDS;
use crate::world::species::Mind;
use glam::Vec3;
use serde_json::json;

/// Anger halves over about this many game days, awe over this many.
const ANGER_DAYS: f64 = 2.0;
const AWE_DAYS: f64 = 12.0;
/// Below this nobody acts on it.
pub(super) const ANGRY: f32 = 0.2;
/// Below this they say so, sulk, plan: only past it does anger raise a hand
/// with nobody thinking for them.
pub(super) const BLOWS: f32 = 0.45;
/// Only past this do they go for a weapon, or use the one they hold.
const WEAPONS: f32 = 0.75;
/// How far off someone they are angry at moves them to go at them (m).
const CONFRONT: f32 = 40.0;
/// Who they care for this little or less isn't worth a word to their planner.
const TOLD: f32 = 0.3;

/// Anger in words, as the one who feels it would put it.
pub fn anger_words(a: f32) -> Option<&'static str> {
    match a {
        a if a > 0.7 => Some("furious at them"),
        a if a > 0.4 => Some("angry at them"),
        a if a > ANGRY => Some("resentful of them"),
        _ => None,
    }
}

pub fn awe_words(a: f32) -> Option<&'static str> {
    match a {
        a if a > 0.6 => Some("in awe of them"),
        a if a > 0.25 => Some("wondering at what they can do"),
        _ => None,
    }
}

impl super::social::Social {
    pub fn anger(&self, a: ActorId, b: ActorId) -> f32 {
        self.rel(a, b).map(|r| r.anger[(a.code() > b.code()) as usize]).unwrap_or(0.0)
    }

    pub fn add_anger(&mut self, a: ActorId, b: ActorId, by: f32) {
        if a == b {
            return;
        }
        let i = (a.code() > b.code()) as usize;
        let r = self.rel_mut(a, b);
        r.anger[i] = (r.anger[i] + by).clamp(0.0, 1.0);
    }

    pub fn awe(&self, a: ActorId, b: ActorId) -> f32 {
        self.rel(a, b).map(|r| r.awe[(a.code() > b.code()) as usize]).unwrap_or(0.0)
    }

    pub fn add_awe(&mut self, a: ActorId, b: ActorId, by: f32) {
        if a == b {
            return;
        }
        let i = (a.code() > b.code()) as usize;
        let r = self.rel_mut(a, b);
        r.awe[i] = (r.awe[i] + by).clamp(0.0, 1.0);
    }
}

impl Sim {
    /// How much `me` cares what becomes of `o`, 0..1: their own at the top,
    /// someone of their own sort a little even if a stranger.
    pub fn care_for(&self, me: ActorId, o: ActorId) -> f32 {
        if self.of_the_dark(o) {
            return 0.0;
        }
        let thinks = |a: ActorId| !matches!(a, ActorId::Npc(c) if self.cast.get(c).is_none_or(|n| n.species.mind != Mind::Sapient));
        let base = if thinks(me) && thinks(o) { 0.15 } else { 0.0 };
        let Some(r) = self.social.rel(me, o) else { return base };
        if r.partner || r.family || r.owner.is_some() {
            return 1.0;
        }
        (r.affection - r.rivalry * 0.5).clamp(-1.0, 1.0).max(if r.affection < 0.0 { 0.0 } else { base })
    }

    fn brave_of(&self, who: ActorId) -> f32 {
        match who {
            ActorId::Npc(c) => self.cast.get(c).map(|n| n.traits.brave).unwrap_or(0.5),
            _ => 0.5,
        }
    }

    /// `w` saw (or felt) `by` hurt `victim`, shock this big: they grow angry
    /// by how much the one harmed means to them. Returns how much they cared.
    pub fn appraise(&mut self, w: ActorId, victim: ActorId, by: ActorId, shock: f32) -> f32 {
        if self.of_the_dark(w) || w == by {
            return 0.0;
        }
        // Who did it counts for as much as who it was done to: a blow from
        // someone dear hurts, and is forgiven; a quarrel between two they love
        // is nobody's to join.
        let dear = self.care_for(w, by).max(0.0);
        let care = if w == victim { 1.0 - 0.9 * dear } else { (self.care_for(w, victim) - dear).max(0.0) };
        if care <= 0.0 {
            return 0.0;
        }
        let own = self.social.rel(w, victim).is_some_and(|r| r.partner || r.family || r.owner.is_some()) || w == victim;
        let k = (0.4 + self.brave_of(w)) * if own { 2.4 } else { 1.6 };
        self.social.add_anger(w, by, shock * care * k);
        // A death at someone's hand costs them more than the moment.
        if shock >= 0.4 && w != victim {
            let r = self.social.rel_mut(w, by);
            r.affection = (r.affection - care * 0.3).max(-1.0);
            r.trust = (r.trust - care * 0.3).max(-1.0);
        }
        care
    }

    /// Whether `me`'s anger at `o` outweighs what they fear of them: their
    /// own nature, the other's size, who is armed.
    pub fn defiant(&self, me: ActorId, o: ActorId) -> bool {
        let anger = self.anger_at(me, o);
        // It takes more to raise a hand to someone dear: to one's own, more than anger can be.
        if anger < ANGRY + self.care_for(me, o).max(0.0) * 0.8 || self.of_the_dark(me) {
            return false;
        }
        let brave = self.brave_of(me);
        let fear = self.social.fear(me, o).max(if self.of_the_dark(o) { 0.4 } else { 0.0 });
        let gap = (self.mass_of(o) / self.mass_of(me).max(0.1)).sqrt().clamp(0.5, 2.0) * if self.armed(o).is_some() && self.armed(me).is_none() { 1.3 } else { 1.0 };
        anger * (0.4 + brave) > fear * (1.4 - brave) * gap
    }

    /// How angry `me` is at `o`: at them, or at their kind (a foe's species).
    pub fn anger_at(&self, me: ActorId, o: ActorId) -> f32 {
        let own = self.social.anger(me, o);
        let (ActorId::Npc(c), ActorId::Npc(oc)) = (me, o) else { return own };
        let (Some(n), Some(on)) = (self.cast.get(c), self.cast.get(oc)) else { return own };
        if n.foes.is_empty() {
            return own;
        }
        let kind = n.foes.get(&on.species.name).copied().unwrap_or(0.0);
        own.max(kind)
    }

    /// Who, near, they are most angry at and dare go at.
    pub fn grudge_near(&self, cid: i64) -> Option<(ActorId, f32)> {
        let me = ActorId::Npc(cid);
        let pos = self.actor(me)?.pos;
        self.actor_ids()
            .into_iter()
            .filter(|o| *o != me && !matches!(o, ActorId::Npc(c) if self.cast.get(*c).is_none_or(|n| !n.here())))
            .filter(|o| self.actor(*o).is_some_and(|a| (a.pos - pos).length() < CONFRONT))
            .filter(|o| !(*o == ActorId::Player && self.fallen()))
            .map(|o| (o, self.anger_at(me, o)))
            .filter(|(o, a)| *a >= BLOWS && self.defiant(me, *o) && !self.had_enough(*o, *a))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Beaten down far enough, unless the anger is past reason: people stop.
    /// Nobody stops for the dark's own.
    fn had_enough(&self, o: ActorId, anger: f32) -> bool {
        if self.of_the_dark(o) || anger > 0.9 {
            return false;
        }
        let health = match o {
            ActorId::Npc(c) => self.cast.get(c).and_then(|n| n.props.get(super::props::P_HEALTH).copied()).unwrap_or(1.0),
            ActorId::Player => self.health(),
            ActorId::Traveler(_) => 1.0,
        };
        health < 0.5
    }

    /// One turn of going at someone they are angry at: a shout first, then
    /// what any fighter does (see `phantom::attack`).
    pub(super) fn confront(&mut self, cid: i64, o: ActorId) {
        let me = ActorId::Npc(cid);
        let Some(pos) = self.actor(me).map(|a| a.pos) else { return };
        let Some(tp) = self.actor(o).map(|a| a.pos) else { return };
        let name = self.actor_name(o);
        let (t, last) = (self.t, self.cast.get(cid).map(|n| n.last_line).unwrap_or(f64::MIN));
        if self.speaks(me) && t - last > 20.0 {
            self.say_template(me, "anger", &name);
        }
        self.set_doing(cid, &format!("going at {name}"));
        // Fists, until it is past that; the dark's own get whatever is to hand.
        let restrain = !self.of_the_dark(o) && self.anger_at(me, o) < WEAPONS;
        self.attack(cid, o, tp, (tp - pos).length(), restrain);
    }

    /// A being that isn't made to harm hits with what it has: no sharper
    /// than its own weight makes it. On a world at peace, a shove.
    pub(super) fn fist(&mut self, cid: i64, o: ActorId) {
        let me = ActorId::Npc(cid);
        let (Some(from), Some(at)) = (self.actor(me).map(|a| a.pos), self.actor(o).map(|a| a.pos)) else { return };
        let name = self.actor_name(me);
        let oname = self.actor_name(o);
        let hurt = (0.04f32 * (self.mass_of(me) / 70.0).sqrt()).clamp(0.01, 0.12);
        let push = Vec3::new(at.x - from.x, 0.0, at.z - from.z).normalize_or_zero() * 0.3;
        self.take_blow(super::tool::Blow {
            by: Some(me),
            to: o,
            hurt,
            push,
            how: format!("hit by {name}"),
            told: format!("{name} hit {oname}"),
            felt: format!("{name} just hit you."),
            weapon: None,
            mass: self.mass_of(me).min(20.0),
            speed: 3.0,
            motion: "fist",
        });
    }

    /// Anger and awe fade.
    pub fn fade_feeling(&mut self, dt: f32) {
        let k = |days: f64| (-(dt as f64) / (days * DAY_SECONDS) * std::f64::consts::LN_2).exp() as f32;
        let (anger, awe) = (k(ANGER_DAYS), k(AWE_DAYS));
        let mut any = false;
        for r in self.social.rels.values_mut() {
            for (f, k) in r.anger.iter_mut().map(|f| (f, anger)).chain(r.awe.iter_mut().map(|f| (f, awe))) {
                if *f > 0.0 {
                    *f = if *f * k < 0.01 { 0.0 } else { *f * k };
                    any = true;
                }
            }
        }
        self.social.dirty |= any;
    }

    /// What someone just saw, for those it moved: they stop what they are
    /// doing, and the thinking are asked what they do.
    pub(super) fn moved_by(&mut self, c: i64, victim: ActorId, by: ActorId, died: bool, care: f32) {
        let me = ActorId::Npc(c);
        if care < TOLD || self.social.anger(me, by) < BLOWS || !self.defiant(me, by) {
            return;
        }
        let t = self.t;
        if let Some(n) = self.cast.get_mut(c) {
            n.plan.clear();
            n.a.task = None;
            n.think_at = t;
        }
        let (vn, bn) = (self.actor_name(victim), self.actor_name(by));
        let words = anger_words(self.social.anger(me, by)).unwrap_or("angry at them").replace(" them", &format!(" {bn}"));
        let who = self.social.rel(me, victim).map(|r| r.describe()).unwrap_or_else(|| "a stranger".into());
        let done = if died { "kill" } else { "hurt" };
        let at = self.actor(me).map(|a| a.pos).unwrap_or_default();
        self.event("angered", Some(me), Some(by.key()), format!("{} saw {bn} {done} {vn} and grew angry", self.actor_name(me)), Some(at), json!({ "care": (care * 100.0).round() / 100.0 }));
        if self.has_llm && self.mind_of(me) == Mind::Sapient {
            let ctx = format!("You just saw {bn} {done} {vn} ({who}). You are {words}.");
            let context = self.decide_context(c, &ctx);
            self.request_weighted(Request::Decide { cid: c, event: "angered".into(), context }, at, 1.0);
        }
    }

    /// The anger someone feels near them, for their planner and their talk.
    pub fn anger_line(&self, me: i64, o: ActorId) -> Option<String> {
        let words = anger_words(self.social.anger(ActorId::Npc(me), o))?;
        Some(format!("You are {} {}.", words.trim_end_matches(" them").trim_end_matches(" of").trim_end_matches(" at"), if words.contains(" of ") { format!("of {}", self.actor_name(o)) } else { format!("at {}", self.actor_name(o)) }))
    }

    /// What goes on the scorer's table: go at them, above running away.
    pub(super) fn confront_score(&self, anger: f32) -> f32 {
        SAFETY + 0.6 + anger * 0.3
    }
}
