//! Claims: "X is held to be Y". The words are free (keeper of the bridge,
//! the one who decides, a thief, the one who hears us). A claim is an idea with
//! a subject: it passes from head to head like any idea, and what it is worth
//! is the share of people here who hold it. Nobody is what nobody accepts;
//! when the share falls, so does what they are.
//!
//! The engine reads only three things about standing and what is whose. Taking
//! what is someone else's without leave is an act people see and feel about.
//! Exchange makes a thing someone else's, with payment or a debt. A door may be
//! locked by whoever it belongs to, and then only they open it (force breaks it,
//! as it breaks anything).

use super::actions::{ActErr, Outcome};
use super::{ActorId, Sim, Target};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// How far someone taking something is seen (m).
const SEEN: f32 = 22.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim {
    /// The idea that is the claim, in words.
    pub idea: u64,
    /// Who it is about.
    pub who: i64,
    pub word: String,
    pub by: i64,
    pub since: f64,
}

impl Sim {
    /// {"who": a name, "is": words}. Someone says someone is something.
    pub fn decision_claim(&mut self, cid: i64, v: &Value) {
        let me = ActorId::Npc(cid);
        let at = self.actor(me).map(|a| a.pos).unwrap_or_default();
        let word = v.get("is").and_then(|x| x.as_str()).map(str::trim).unwrap_or_default().to_string();
        let name = v.get("who").and_then(|x| x.as_str()).unwrap_or_default().to_string();
        if word.is_empty() {
            return;
        }
        let who = if name.trim().eq_ignore_ascii_case("me") || name.trim().is_empty() {
            cid
        } else {
            match self.find_named(&name, at, me) {
                Some(Target::Actor(ActorId::Npc(o))) => o,
                Some(Target::Actor(_)) => return self.claim_traveler(cid, &word),
                _ => return,
            }
        };
        self.make_claim(cid, who, &word);
    }

    /// One may hold the traveler to be something; it lives only as an idea.
    fn claim_traveler(&mut self, cid: i64, word: &str) {
        let t = self.t;
        let id = self.ideas.intern(&format!("the traveler is {word}"), Some(cid), t, false);
        self.ideas.hold(cid, id, 0.7, t, None);
    }

    pub fn make_claim(&mut self, by: i64, who: i64, word: &str) -> u64 {
        let t = self.t;
        let name = self.actor_name(ActorId::Npc(who));
        let text = format!("{name} is {word}");
        let idea = self.ideas.intern(&text, Some(by), t, false);
        self.ideas.hold(by, idea, 0.7, t, None);
        if !self.claims.iter().any(|c| c.idea == idea) {
            self.claims.push(Claim { idea, who, word: word.to_string(), by, since: t });
            let at = self.actor(ActorId::Npc(by)).map(|a| a.pos);
            let byn = self.actor_name(ActorId::Npc(by));
            self.event("claimed", Some(ActorId::Npc(by)), Some(ActorId::Npc(who).key()), format!("{byn} holds that {text}"), at, json!({ "idea": idea }));
        }
        idea
    }

    /// The share of those who live here who hold a claim, and of how many.
    pub fn accepted(&self, c: &Claim) -> (usize, usize) {
        let folk = self.neighbours(c.who);
        let yes = folk.iter().filter(|f| self.ideas.conviction(**f, c.idea) > 0.2).count();
        (yes, folk.len())
    }

    /// How much of a place stands behind someone, 0..1 (their largest claim).
    pub fn standing(&self, who: i64) -> f32 {
        self.claims.iter().filter(|c| c.who == who).map(|c| self.accepted(&c.clone())).map(|(y, n)| y as f32 / n.max(1) as f32).fold(0.0, f32::max)
    }

    /// Someone's standing, for the planners of those around them.
    pub fn standing_words(&self, who: i64) -> Option<String> {
        let parts: Vec<String> = self
            .claims
            .iter()
            .filter(|c| c.who == who)
            .filter_map(|c| {
                let (y, n) = self.accepted(c);
                (y > 0).then(|| format!("held to be {} by {y} of the {n} who live here", c.word))
            })
            .take(2)
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// Someone takes up a thing that is someone else's, with no leave. It is
    /// their act: whoever sees it feels as they would. True when it is theft.
    pub fn took(&mut self, who: ActorId, id: super::things::ThingId) -> bool {
        let Some(t) = self.things.get(id) else { return false };
        let Some(code) = t.origin.owner else { return false };
        let owner = ActorId::from_code(code);
        if owner == who || t.origin.site.is_some() {
            return false;
        }
        // What is for playing with is for anyone; what is in the family is the family's.
        let toy = super::props::is_toy(&t.props);
        if toy || self.social.rel(who, owner).is_some_and(|r| r.family || r.partner) || self.social.joint_of(who).is_some() {
            return false;
        }
        // Whoever is at work on what the owner set out to do has leave.
        if let ActorId::Npc(c) = who {
            if self.plans.list.iter().any(|p| p.open() && ActorId::Npc(p.by) == owner && p.people.contains(&c)) {
                return false;
            }
        }
        let at = t.pos;
        let tname = self.thing_name(id);
        let (name, oname) = (self.actor_name(who), self.actor_name(owner));
        let told = format!("{name} took the {tname}, which is {oname}'s");
        self.event("took", Some(who), Some(owner.key()), told.clone(), Some(at), json!({ "thing": id }));
        self.witness(at, SEEN, &told, 0.7, &[who]);
        let seen: Vec<i64> = self.cast.npcs.iter().filter(|n| n.here() && !n.a.asleep && ActorId::Npc(n.def.id) != who && (n.a.pos - at).length() < SEEN).map(|n| n.def.id).collect();
        for c in seen {
            let me = ActorId::Npc(c);
            let care = if me == owner { 1.0 } else { self.care_for(me, owner) };
            self.social.add_anger(me, who, 0.22 * care);
            let r = self.social.rel_mut(me, who);
            r.trust = (r.trust - 0.3 * care.max(0.2)).max(-1.0);
            r.affection = (r.affection - 0.15 * care).max(-1.0);
            if let Some(n) = self.cast.get_mut(c) {
                n.shaken = true;
            }
        }
        if let Some(th) = self.things.get_mut(id) {
            th.origin.owner = None;
        }
        true
    }

    /// Buy a thing from whoever it belongs to: for what the buyer holds, or
    /// owing them for it. The seller may say no, by how they stand with them.
    pub fn buy(&mut self, who: ActorId, target: &Target, pay: Option<String>) -> Result<Outcome, ActErr> {
        let name = self.actor_name(who);
        let r = self.resolve(target, who).ok_or(ActErr::Fail("there is nothing like that here".into()))?;
        let id = self.liven(&r.target).ok_or(ActErr::Fail("that can't be bought".into()))?;
        let Some(code) = self.things.get(id).and_then(|t| t.origin.owner) else {
            return Err(ActErr::Fail(format!("the {} is nobody's to sell", r.name)));
        };
        let owner = ActorId::from_code(code);
        if owner == who {
            return Ok(Outcome::ok(format!("the {} is {name}'s already", r.name)));
        }
        let oname = self.actor_name(owner);
        let me = self.actor(who).map(|a| a.pos).unwrap_or_default();
        if self.actor(owner).is_none_or(|a| (a.pos - me).length() > 30.0) {
            return Err(ActErr::Fail(format!("{oname} isn't here to ask")));
        }
        if self.social.affection(owner, who) < -0.25 || self.social.anger(owner, who) > 0.2 {
            self.event("refused", Some(owner), Some(who.key()), format!("{oname} wouldn't sell the {} to {name}", r.name), Some(me), json!({}));
            return Err(ActErr::Fail(format!("{oname} won't sell it to {name}")));
        }
        // What they hold changes hands; else it is owed.
        let held = self.actor(who).and_then(|a| a.held).filter(|h| *h != id);
        let told = if let Some(h) = held {
            let what = self.thing_name(h);
            self.release(h);
            if let Some(t) = self.things.get_mut(h) {
                t.origin.owner = Some(code);
                t.pos = r.pos;
                t.asleep = false;
                t.dirty = true;
            }
            format!("{name} bought the {} from {oname} for the {what}", r.name)
        } else {
            let word = format!("owes {oname} for the {}{}", r.name, pay.filter(|p| !p.trim().is_empty()).map(|p| format!(": {p}")).unwrap_or_default());
            if let (ActorId::Npc(b), ActorId::Npc(s)) = (who, owner) {
                let idea = self.make_claim(s, b, &word);
                let t = self.t;
                self.ideas.hold(b, idea, 0.6, t, None);
            }
            format!("{name} took the {} from {oname}, owing for it", r.name)
        };
        if let Some(t) = self.things.get_mut(id) {
            t.origin.owner = Some(who.code());
        }
        self.event("traded", Some(who), Some(owner.key()), told.clone(), Some(me), json!({ "thing": id }));
        self.witness(me, 15.0, &told, 0.4, &[]);
        self.social.bond(who, owner, 0.03, self.t);
        Ok(Outcome::ok(told).thing(id))
    }

    /// Lock or unlock what is theirs (a door nobody owns becomes theirs).
    pub fn lock(&mut self, who: ActorId, target: &Target, open: bool) -> Result<Outcome, ActErr> {
        let name = self.actor_name(who);
        let r = self.resolve(target, who).ok_or(ActErr::Fail("there is nothing like that here".into()))?;
        if !self.target_hinged(&r.target) {
            return Err(ActErr::Fail(format!("the {} doesn't lock", r.name)));
        }
        let id = self.liven(&r.target).ok_or(ActErr::Fail("that can't be locked".into()))?;
        let me = self.actor(who).map(|a| a.pos).unwrap_or_default();
        if !self.in_reach(who, r.nearest(me)) {
            return Err(ActErr::TooFar { at: r.pos, dist: (r.pos - me).length() });
        }
        let Some(t) = self.things.get_mut(id) else { return Err(ActErr::Fail("it's gone".into())) };
        if t.origin.owner.is_some_and(|o| o != who.code()) {
            return Err(ActErr::Fail(format!("the {} isn't {name}'s to lock", r.name)));
        }
        t.origin.owner = Some(who.code());
        t.origin.locked = !open;
        if !open {
            t.shape.open_to = 0.0;
        }
        t.dirty = true;
        let told = format!("{name} {} the {}", if open { "unlocked" } else { "locked" }, r.name);
        self.event(if open { "unlocked" } else { "locked" }, Some(who), Some(format!("thing:{id}")), told.clone(), Some(me), json!({}));
        Ok(Outcome::ok(told).thing(id))
    }
}
