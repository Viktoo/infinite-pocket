//! Lives over time: pairs who love each other have young, the young grow up
//! and follow their parents, and over generations a line drifts with what
//! happens to it (fed by people: tamer; hunted: warier) until it is a
//! variety of its own, and then a species. All in numbers; no LLM.

use super::{ActorId, Note, Sim};
use crate::render::sky::DAY_SECONDS;
use crate::world::characters::SavedState;
use crate::world::species::{Mind, Temper, Variety};
use glam::Vec3;
use serde_json::json;

/// Game days from one litter to the next, and to grow up.
const BIRTH_GAP_DAYS: f64 = 1.0;
const GROW_DAYS: f64 = 2.0;
/// How far a line's temper must drift from its species' to be a variety,
/// and then a species of its own.
const VARIETY_DRIFT: f32 = 0.1;
const SPECIES_DRIFT: f32 = 0.3;

const SYLLABLES: [&str; 16] = ["ka", "ri", "mo", "ta", "len", "si", "bo", "ru", "na", "fe", "dor", "li", "pa", "vin", "to", "ash"];

impl Sim {
    /// Grown-up fraction for someone born at `born`.
    pub fn growth_at(&self, born: f64) -> f32 {
        if born <= 0.0 {
            return 1.0;
        }
        let days = (self.t - born) / DAY_SECONDS * self.cfg.life_speed as f64;
        (0.3 + 0.7 * (days / GROW_DAYS)).clamp(0.3, 1.0) as f32
    }

    /// The young grow (their bodies refitted as they do).
    pub fn grow(&mut self, cid: i64) {
        let Some(n) = self.cast.get(cid) else { return };
        if n.born <= 0.0 || n.parents.is_empty() || n.growth >= 1.0 {
            return;
        }
        let g = self.growth_at(n.born);
        if g - n.growth > 0.03 || (g >= 1.0 && n.growth < 1.0) {
            let snap = self.snap.clone();
            let seed = self.seed;
            if let Some(n) = self.cast.get_mut(cid) {
                n.growth = g;
                super::npc::fit(n, &snap, seed);
            }
            if g >= 1.0 {
                self.came_of_age(cid);
            }
        }
    }

    /// A parent to stay near, for the young.
    pub fn parent_of(&self, cid: i64) -> Option<ActorId> {
        let n = self.cast.get(cid)?;
        if n.growth >= 0.8 {
            return None;
        }
        let pos = n.a.pos;
        n.parents
            .iter()
            .filter_map(|p| self.cast.get(*p).filter(|m| m.here()).map(|m| (m.def.id, (m.a.pos - pos).length())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| ActorId::Npc(x.0))
    }

    /// Once a game minute: pairs that may have young.
    pub fn step_life(&mut self) {
        if self.cfg.life_speed <= 0.0 {
            return;
        }
        self.step_ageing();
        self.drift_together();
        let t = self.t;
        let gap = BIRTH_GAP_DAYS * DAY_SECONDS / self.cfg.life_speed as f64;
        let ready: Vec<(i64, Vec3, String, bool)> = self
            .cast
            .npcs
            .iter()
            .filter(|n| n.here() && !n.species.touch.harms() && (!n.a.asleep || n.species.mind == Mind::Sapient) && n.growth >= 0.99 && n.needs.hunger < 0.6 && t - n.last_birth > gap && n.a.riding.is_none())
            .filter(|n| n.place_awake || self.dist_to_travelers(n.a.pos) <= self.cfg.medium)
            .filter(|n| n.species.mind != Mind::Sapient || self.grown(n.def.id))
            .map(|n| (n.def.id, n.a.pos, self.snap.type_of(n.body_ty).map(|t| self.snap.body_root(t.name())).unwrap_or_default(), n.species.mind == Mind::Sapient))
            .collect();
        let mut pairs = Vec::new();
        for (i, (a, pa, ba, sa)) in ready.iter().enumerate() {
            for (b, pb, bb, sb) in ready.iter().skip(i + 1) {
                // Mixing is open to any two of one body's line (a reshaped
                // cat is still a cat's mate).
                if ba != bb || sa != sb || (*pa - *pb).length() > 8.0 {
                    continue;
                }
                let (x, y) = (ActorId::Npc(*a), ActorId::Npc(*b));
                let Some(r) = self.social.rel(x, y) else { continue };
                if r.family && !r.partner {
                    continue;
                }
                let bonded = if *sa { r.partner && r.affection > 0.6 } else { r.affection > 0.6 };
                if bonded {
                    pairs.push((*a, *b));
                }
            }
        }
        for (a, b) in pairs {
            // Kinds that descend from one another share the limit.
            let sp = self.cast.get(a).map(|n| n.species.root().to_string()).unwrap_or_default();
            let at = self.cast.get(a).map(|n| n.a.pos).unwrap_or_default();
            // A neighbourhood (about a region across) holds only so many.
            let here = self.cast.npcs.iter().filter(|n| n.here() && n.species.root() == sp && (n.a.pos - at).length() < 150.0).count();
            let cap = self.cfg.max_creatures.max(2);
            if here >= cap {
                continue;
            }
            // Fewer births as a place fills up.
            let p = 0.12 * self.cfg.life_speed.min(10.0) * (1.0 - here as f32 / cap as f32);
            if self.rand() < p {
                self.birth(a, b);
            }
        }
    }

    /// The best feeling a being has for any person (being fed and handled).
    fn handled(&self, cid: i64) -> f32 {
        let me = ActorId::Npc(cid);
        self.actor_ids()
            .into_iter()
            .filter(|o| *o != me && self.mind_of(*o) == Mind::Sapient)
            .map(|o| self.social.affection(me, o))
            .fold(-1.0, f32::max)
    }

    fn name_for(&mut self) -> String {
        let n = 2 + (self.rand() * 1.5) as usize;
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(SYLLABLES[(self.rand() * SYLLABLES.len() as f32) as usize % SYLLABLES.len()]);
        }
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(s)
    }

    /// Young for a pair: their looks blended with a little drift, their
    /// temper blended and nudged by what their parents lived through.
    pub fn birth(&mut self, a: i64, b: i64) -> Option<i64> {
        let coin = self.rand();
        let (Some(na), Some(nb)) = (self.cast.get(a), self.cast.get(b)) else { return None };
        let species = if coin < 0.5 { na.def.persona.species.clone() } else { nb.def.persona.species.clone() };
        // A reshaped body runs in the family: the young take after the
        // parent whose species they are.
        let own_body = if coin < 0.5 { na.def.persona.body.clone() } else { nb.def.persona.body.clone() };
        let variety = na.def.persona.variety.clone();
        let body = self.snap.type_of(na.body_ty).and_then(|t| t.ct.meta.body.clone()).unwrap_or_default();
        let (sa, sb) = (na.sliders, nb.sliders);
        let (ta, tb) = (na.temper, nb.temper);
        let lineage = na.lineage;
        let at = na.a.pos;
        let owner = self.owner_of(a).or_else(|| self.owner_of(b));
        let frights = na.frights + nb.frights;
        let sapient = na.species.mind == Mind::Sapient;
        let (an, bn) = (na.name().to_string(), nb.name().to_string());
        let mut look = crate::world::species::LookMap::new();
        for (i, (name, lo, hi)) in body.look.iter().enumerate().take(crate::lang::ir::MAX_SLIDERS) {
            let mid = (sa[i] + sb[i]) * 0.5 + (self.rand() - 0.5) * 0.1 * (hi - lo);
            look.insert(name.clone(), mid.clamp(lo.min(*hi), hi.max(*lo)));
        }
        let handled = self.handled(a).max(self.handled(b));
        let j = |s: &mut Sim| (s.rand() - 0.5) * 0.06;
        let mut temper = Temper {
            bold: (ta.bold + tb.bold) * 0.5 + j(self),
            wary: (ta.wary + tb.wary) * 0.5 + j(self),
            playful: (ta.playful + tb.playful) * 0.5 + j(self),
            tame: (ta.tame + tb.tame) * 0.5 + j(self),
        };
        if handled > 0.5 {
            temper.tame += 0.06;
            temper.wary -= 0.03;
        }
        if frights >= 3 {
            temper.wary += 0.05;
            temper.tame -= 0.03;
        }
        for v in [&mut temper.bold, &mut temper.wary, &mut temper.playful, &mut temper.tame] {
            *v = v.clamp(0.0, 1.0);
        }
        let name = self.name_for();
        let persona = crate::world::Persona {
            name: name.clone(),
            age: 0,
            species,
            variety,
            look,
            temper: Some(temper),
            body: own_body,
            personality: if sapient { "a small child, curious and playful".into() } else { String::new() },
            ..Default::default()
        };
        let side = Vec3::new((self.rand() - 0.5) * 2.0, 0.0, (self.rand() - 0.5) * 2.0);
        let p = at + side;
        let state = SavedState { x: p.x, z: p.z, born: self.t, parents: vec![a, b], lineage, ..Default::default() };
        let id = self.add_being(persona, p, state)?;
        let kid = ActorId::Npc(id);
        self.raise_on_ideas(id, &[a, b]);
        for parent in [a, b] {
            let r = self.social.rel_mut(kid, ActorId::Npc(parent));
            r.family = true;
            r.affection = r.affection.max(0.85);
            r.trust = r.trust.max(0.8);
            r.familiarity = 1.0;
        }
        // Brothers and sisters.
        let sibs: Vec<i64> = self.cast.npcs.iter().filter(|n| n.def.id != id && n.here() && n.parents.iter().any(|p| *p == a || *p == b)).map(|n| n.def.id).collect();
        for s in sibs {
            let r = self.social.rel_mut(kid, ActorId::Npc(s));
            r.family = true;
            r.affection = r.affection.max(0.6);
            r.familiarity = r.familiarity.max(0.8);
        }
        // Their people's animals' young are theirs too.
        if let Some(o) = owner {
            let r = self.social.rel_mut(kid, o);
            r.owner = Some(o.code());
            r.affection = r.affection.max(0.5);
        }
        let t = self.t;
        for parent in [a, b] {
            if let Some(n) = self.cast.get_mut(parent) {
                n.last_birth = t;
                n.needs.hunger = (n.needs.hunger + 0.2).min(1.0);
            }
        }
        let msg = format!("{an} and {bn} have a young one, {name}");
        self.event("born", Some(kid), Some(ActorId::Npc(a).key()), msg.clone(), Some(p), json!({ "parents": [a, b], "lineage": lineage, "tame": temper.tame, "wary": temper.wary }));
        self.note_near(p, 30.0, Note::Notable(format!("{msg}.")));
        self.witness(p, 30.0, &msg, 0.6, &[]);
        self.drift(lineage);
        Some(id)
    }

    /// A line far enough from its species becomes a variety, then a species.
    fn drift(&mut self, lineage: i64) {
        let mut line: Vec<(f64, i64)> = self.cast.npcs.iter().filter(|n| !n.dead && n.born > 0.0 && n.lineage == lineage).map(|n| (n.born, n.def.id)).collect();
        if line.len() < 2 {
            return;
        }
        // What the line is now: its youngest.
        line.sort_by(|a, b| b.0.total_cmp(&a.0));
        let members: Vec<i64> = line.iter().take(3).map(|x| x.1).collect();
        let Some(first) = self.cast.get(members[0]) else { return };
        let species = first.species.clone();
        let current = first.def.persona.variety.clone();
        let base = species.temper;
        let k = members.len() as f32;
        let mean = |f: &dyn Fn(&Temper) -> f32| members.iter().filter_map(|m| self.cast.get(*m)).map(|n| f(&n.temper)).sum::<f32>() / k;
        let (tame, wary) = (mean(&|t| t.tame), mean(&|t| t.wary));
        let (dt, dw) = (tame - base.tame, wary - base.wary);
        let drift = dt.abs().max(dw.abs());
        if drift < VARIETY_DRIFT {
            return;
        }
        let word = if dt.abs() >= dw.abs() { if dt > 0.0 { "tame" } else { "wild" } } else if dw > 0.0 { "shy" } else { "bold" };
        let plural = species.plural();
        let new_species = drift >= SPECIES_DRIFT && species.mind != Mind::Sapient;
        let name = format!("{word} {}", if new_species { species.name.clone() } else { plural.clone() });
        if (!new_species && current == name) || (new_species && species.name == name) {
            return;
        }
        let parent_name = self.cast.get(members[0]).and_then(|n| n.parents.first().copied()).map(|p| self.actor_name(ActorId::Npc(p))).unwrap_or_default();
        let at = self.cast.get(members[0]).map(|n| n.a.pos);
        if new_species {
            // Same body, its own numbers and name; everyone of the line takes it.
            let mut sp = (*species).clone();
            sp.kin_of = Some(species.root().to_string());
            sp.name = name.clone();
            sp.plural = String::new();
            sp.temper = Temper { tame, wary, ..base };
            sp.description = format!("{} descended from {}'s line, {word} now", plural, parent_name);
            sp.varieties.clear();
            if let Ok(j) = serde_json::to_string(&sp) {
                let _ = self.db.with(|c| crate::db::put_species(c, &sp.name, &j));
            }
            let mut book = (*self.snap.species).clone();
            book.add(sp.clone());
            self.set_species_book(book);
            for m in &members {
                let n = name.clone();
                self.change_persona(*m, |p| {
                    p.species = n;
                    p.variety.clear();
                });
            }
            let msg = format!("{}'s line are {} now, a kind of their own", parent_name, sp.plural());
            self.event("new_species", None, None, msg.clone(), at, json!({ "species": name, "from": species.name, "lineage": lineage }));
            if let Some(p) = at {
                self.note_near(p, 40.0, Note::Notable(format!("{msg}.")));
                self.witness(p, 40.0, &msg, 0.6, &[]);
            }
            return;
        }
        // A variety of the species: the line's looks and temper, by name.
        let body = self.snap.type_of(first.body_ty).and_then(|t| t.ct.meta.body.clone()).unwrap_or_default();
        let mut look = std::collections::BTreeMap::new();
        for (i, (sname, _, _)) in body.look.iter().enumerate().take(crate::lang::ir::MAX_SLIDERS) {
            let vals: Vec<f32> = members.iter().filter_map(|m| self.cast.get(*m)).map(|n| n.sliders[i]).collect();
            let (lo, hi) = (vals.iter().copied().fold(f32::MAX, f32::min), vals.iter().copied().fold(f32::MIN, f32::max));
            look.insert(sname.clone(), [lo, hi]);
        }
        let mut sp = (*species).clone();
        sp.varieties.retain(|v| v.name != name);
        sp.varieties.push(Variety { name: name.clone(), look, layers: Vec::new() });
        if let Ok(j) = serde_json::to_string(&sp) {
            let _ = self.db.with(|c| crate::db::put_species(c, &sp.name, &j));
        }
        let mut book = (*self.snap.species).clone();
        book.add(sp);
        self.set_species_book(book);
        for m in &members {
            let n = name.clone();
            self.change_persona(*m, |p| p.variety = n);
        }
        let msg = format!("people have started calling {}'s line the {name}", parent_name);
        self.event("new_variety", None, None, msg.clone(), at, json!({ "variety": name, "species": species.name, "lineage": lineage, "tame": tame, "wary": wary }));
        if let Some(p) = at {
            self.note_near(p, 40.0, Note::Notable(format!("{}.", super::physics::cap(&msg))));
            self.witness(p, 40.0, &msg, 0.5, &[]);
        }
    }

    /// Use a changed species book now (the world's next version brings it from the save too).
    pub fn set_species_book(&mut self, book: crate::world::species::SpeciesBook) {
        let mut snap = (*self.snap).clone();
        snap.species = std::sync::Arc::new(book);
        self.snap = std::sync::Arc::new(snap);
    }
}

/// One game day is a year of a grown life.
const YEARS_PER_DAY: f64 = 1.0;
/// How long the sapient live unless their species says otherwise (years).
const LIFESPAN: f32 = 80.0;
/// Grown, in years.
const GROWN: f64 = 18.0;
/// How long someone waits on a question of the heart (game days).
const COURT_DAYS: f64 = 0.5;

impl Sim {
    /// How old someone is by now, in years.
    pub fn years(&self, cid: i64) -> f64 {
        let Some(n) = self.cast.get(cid) else { return 0.0 };
        let speed = self.cfg.life_speed as f64;
        let days = |since: f64| ((self.t - since).max(0.0) / DAY_SECONDS) * speed;
        if n.born > 0.0 {
            // Childhood goes quickly, so that one can be seen; then a day a year.
            let d = days(n.born);
            if d < GROW_DAYS { d / GROW_DAYS * GROWN } else { GROWN + (d - GROW_DAYS) * YEARS_PER_DAY }
        } else {
            let start = if n.def.persona.age > 0 { n.def.persona.age as f64 } else { 30.0 };
            start + days(0.0) * YEARS_PER_DAY
        }
    }

    /// Grown up. The engine's own rule, whatever anyone's words say: bonds,
    /// courting and having young are between grown bodies only.
    pub fn grown(&self, cid: i64) -> bool {
        self.cast.get(cid).is_some_and(|n| n.growth >= 0.99) && self.years(cid) >= GROWN
    }

    /// Whether these two could bond at all.
    fn may_bond(&self, a: i64, b: i64) -> bool {
        if a == b || !self.grown(a) || !self.grown(b) || !self.person(a) || !self.person(b) {
            return false;
        }
        !self.social.rel(ActorId::Npc(a), ActorId::Npc(b)).is_some_and(|r| r.family && !r.partner)
    }

    /// Someone grown who shares their life with nobody knows it, and knows who
    /// else here doesn't.
    pub(super) fn alone_line(&self, cid: i64) -> Option<String> {
        let single = |c: i64| !self.social.rels.iter().any(|((x, y), r)| r.partner && (*x == ActorId::Npc(c).code() || *y == ActorId::Npc(c).code()));
        if !self.grown(cid) || !self.person(cid) || !single(cid) {
            return None;
        }
        let me = ActorId::Npc(cid);
        let mut others: Vec<(f32, String)> = self.neighbours(cid).into_iter().filter(|o| self.may_bond(cid, *o) && single(*o)).filter_map(|o| Some((self.social.rel(me, ActorId::Npc(o)).map(|r| r.affection).unwrap_or(0.0), self.cast.get(o)?.name().to_string()))).collect();
        others.sort_by(|a, b| b.0.total_cmp(&a.0));
        let names: Vec<String> = others.into_iter().take(5).map(|x| x.1).collect();
        Some(if names.is_empty() { "You share your life with nobody.".to_string() } else { format!("You share your life with nobody, and that may suit you or it may not. Nor do: {}. If one of them is on your mind, nobody will ask for you (\"bond\").", names.join(", ")) })
    }

    /// What a decision says about bonds: {"with": name} to ask or to answer
    /// yes, {"end": name} to part.
    pub fn decision_bond(&mut self, cid: i64, v: &serde_json::Value) {
        let me = ActorId::Npc(cid);
        let at = self.actor(me).map(|a| a.pos).unwrap_or_default();
        let who = |s: &mut Sim, k: &str| match v.get(k).and_then(|x| x.as_str()).and_then(|n| s.find_named(n, at, me)) {
            Some(super::Target::Actor(ActorId::Npc(o))) if o != cid => Some(o),
            _ => None,
        };
        if let Some(o) = who(self, "end") {
            self.part(cid, o);
        }
        let Some(o) = who(self, "with") else { return };
        if !self.may_bond(cid, o) || self.social.rel(me, ActorId::Npc(o)).is_some_and(|r| r.partner) {
            return;
        }
        // They already asked: this is the answer.
        if self.cast.get(o).is_some_and(|n| n.courting.is_some_and(|(x, _)| x == cid)) {
            self.form_bond(o, cid);
            return;
        }
        self.court(cid, o);
    }

    /// Set out to ask someone.
    fn court(&mut self, cid: i64, o: i64) {
        let until = self.t + COURT_DAYS * DAY_SECONDS;
        if let Some(n) = self.cast.get_mut(cid) {
            n.courting = Some((o, until));
            n.court_asked = false;
        }
        let name = self.actor_name(ActorId::Npc(o));
        self.plan(ActorId::Npc(cid), vec![super::Action::Goto { target: super::Target::Actor(ActorId::Npc(o)), run: false }], &format!("go to {name}"), false);
    }

    /// Once a second: whoever has gone to ask, asks; a question left too
    /// long lapses. Nobody thinking for them, two who are dear and have
    /// known each other a while may come to it by themselves (see `step_life`).
    pub fn step_courting(&mut self) {
        let t = self.t;
        let list: Vec<(i64, i64, f64, bool)> = self.cast.npcs.iter().filter(|n| !n.dead).filter_map(|n| n.courting.map(|(o, until)| (n.def.id, o, until, n.court_asked))).collect();
        for (c, o, until, asked) in list {
            let (me, them) = (ActorId::Npc(c), ActorId::Npc(o));
            if t > until || !self.may_bond(c, o) {
                if let Some(n) = self.cast.get_mut(c) {
                    n.courting = None;
                }
                continue;
            }
            if asked {
                continue;
            }
            let close = matches!((self.actor(me), self.actor(them)), (Some(a), Some(b)) if (a.pos - b.pos).length() < 5.0 && !b.asleep);
            if !close {
                continue;
            }
            if let Some(n) = self.cast.get_mut(c) {
                n.court_asked = true;
            }
            let (cn, on) = (self.actor_name(me), self.actor_name(them));
            let at = self.actor(me).map(|a| a.pos);
            self.event("courted", Some(me), Some(them.key()), format!("{cn} asked {on} to share their life"), at, json!({}));
            if self.has_llm && self.mind_of(them) == Mind::Sapient {
                let ctx = format!("{cn} has just asked you to share your life with them. Answer as you truly feel: \"bond\": {{\"with\": \"{cn}\"}} for yes; for no, say so and leave \"bond\" out.");
                let context = self.decide_context(o, &ctx);
                let pos = self.actor(them).map(|a| a.pos).unwrap_or_default();
                self.request_weighted(super::Request::Decide { cid: o, event: "asked_bond".into(), context }, pos, 1.0);
            } else {
                let yes = self.social.affection(them, me) > 0.55 && self.social.anger(them, me) < 0.2;
                if yes {
                    self.form_bond(c, o);
                } else {
                    self.turned_down(c, o);
                }
            }
        }
    }

    fn turned_down(&mut self, c: i64, o: i64) {
        let (me, them) = (ActorId::Npc(c), ActorId::Npc(o));
        if let Some(n) = self.cast.get_mut(c) {
            n.courting = None;
        }
        let (cn, on) = (self.actor_name(me), self.actor_name(them));
        let at = self.actor(them).map(|a| a.pos);
        self.event("declined", Some(them), Some(me.key()), format!("{on} said no to {cn}"), at, json!({}));
        self.out.push(super::Request::Witness { cid: c, text: format!("I asked {on} to share their life with me, and they said no."), importance: 0.7 });
    }

    /// Two who both said yes.
    fn form_bond(&mut self, a: i64, b: i64) {
        if !self.may_bond(a, b) {
            return;
        }
        let (x, y) = (ActorId::Npc(a), ActorId::Npc(b));
        let t = self.t;
        {
            let r = self.social.rel_mut(x, y);
            r.partner = true;
            r.affection = r.affection.max(0.7);
            r.trust = r.trust.max(0.5);
            r.last = t;
        }
        if let Some(n) = self.cast.get_mut(a) {
            n.courting = None;
        }
        let (an, bn) = (self.actor_name(x), self.actor_name(y));
        let at = self.actor(x).map(|p| p.pos).unwrap_or_default();
        let msg = format!("{an} and {bn} have chosen each other");
        self.event("bonded", Some(x), Some(y.key()), msg.clone(), Some(at), json!({}));
        self.note_near(at, 30.0, Note::Notable(format!("{msg}.")));
        self.witness(at, 25.0, &msg, 0.7, &[]);
        for (c, o) in [(a, &bn), (b, &an)] {
            self.out.push(super::Request::Witness { cid: c, text: format!("{o} and I have chosen each other."), importance: 0.9 });
        }
        // They live under one roof: the one who asked moves in with the other.
        let home = self.cast.get(b).map(|n| n.def.home);
        if let Some(home) = home {
            self.set_home(a, home);
        }
    }

    /// One leaves the other.
    fn part(&mut self, cid: i64, o: i64) {
        let (x, y) = (ActorId::Npc(cid), ActorId::Npc(o));
        if !self.social.rel(x, y).is_some_and(|r| r.partner) {
            return;
        }
        {
            let r = self.social.rel_mut(x, y);
            r.partner = false;
            r.affection = (r.affection - 0.3).max(-1.0);
        }
        let (cn, on) = (self.actor_name(x), self.actor_name(y));
        let at = self.actor(x).map(|p| p.pos);
        self.event("parted", Some(x), Some(y.key()), format!("{cn} left {on}"), at, json!({}));
        self.out.push(super::Request::Witness { cid: o, text: format!("{cn} left me."), importance: 0.9 });
        if let Some(n) = self.cast.get_mut(o) {
            n.shaken = true;
        }
    }

    /// Where someone lives from now on.
    pub fn set_home(&mut self, cid: i64, home: Vec3) {
        let Some(n) = self.cast.get_mut(cid) else { return };
        let mut d = (*n.def).clone();
        d.home = home;
        n.def = std::sync::Arc::new(d);
        let _ = self.db.with(|c| {
            c.execute("UPDATE characters SET home_x = ?1, home_z = ?2 WHERE id = ?3", rusqlite::params![home.x as f64, home.z as f64, cid])?;
            Ok(())
        });
    }

    /// Who someone has become, in their own words.
    pub fn rewrite_persona(&mut self, cid: i64, personality: Option<&str>, goals: Option<&str>) {
        let Some(n) = self.cast.get_mut(cid) else { return };
        let mut d = (*n.def).clone();
        if let Some(p) = personality.map(str::trim).filter(|p| !p.is_empty()) {
            d.persona.personality = p.chars().take(240).collect();
        }
        if let Some(g) = goals.map(str::trim).filter(|g| !g.is_empty()) {
            d.persona.goals = g.chars().take(240).collect();
        }
        let json = serde_json::to_string(&d.persona).unwrap_or_default();
        n.def = std::sync::Arc::new(d);
        let _ = self.db.with(|c| crate::db::set_persona(c, cid, &json));
    }

    /// Someone born here has grown up: they say who they have become.
    pub(super) fn came_of_age(&mut self, cid: i64) {
        let me = ActorId::Npc(cid);
        let Some(n) = self.cast.get(cid) else { return };
        if n.species.mind != Mind::Sapient || n.parents.is_empty() {
            return;
        }
        let name = n.name().to_string();
        let parents: Vec<String> = n.parents.iter().map(|p| self.actor_name(ActorId::Npc(*p))).collect();
        let at = n.a.pos;
        self.event("grew_up", Some(me), None, format!("{name} has grown up"), Some(at), json!({}));
        self.rewrite_persona(cid, Some(&format!("young, grown up here, child of {}", parents.join(" and "))), None);
        if self.has_llm {
            let ctx = format!("You have grown up, child of {}. From all you remember of growing up here, say who you have become: \"become\": {{\"personality\": \"a sentence or two\", \"goals\": \"what you are after\"}}.", parents.join(" and "));
            let context = self.decide_context(cid, &ctx);
            self.request_weighted(super::Request::Decide { cid, event: "grown".into(), context }, at, 0.9);
        }
    }

    /// Once a game minute: the very old die, in their own time.
    pub fn step_ageing(&mut self) {
        let speed = self.cfg.life_speed;
        if speed <= 0.0 {
            return;
        }
        let old: Vec<(i64, f32)> = self.cast.npcs.iter().filter(|n| n.here() && n.species.mind == Mind::Sapient && !n.species.hostile).map(|n| (n.def.id, n.species.lifespan.unwrap_or(LIFESPAN))).collect();
        for (c, span) in old {
            // Whoever a world began old has years in them yet.
            let start = self.cast.get(c).filter(|n| n.born <= 0.0).map(|n| n.def.persona.age as f32 + 25.0).unwrap_or(0.0);
            let over = self.years(c) as f32 - span.max(start);
            if over > 0.0 && self.rand() < 0.003 * (1.0 + over) * speed.min(10.0) {
                self.kill(c, "taken by old age", None);
            }
        }
    }

    /// Two grown people who have grown dear with no planner to say so.
    pub(super) fn drift_together(&mut self) {
        if self.has_llm {
            return;
        }
        let ids: Vec<i64> = self.cast.npcs.iter().filter(|n| n.here() && n.courting.is_none() && !n.a.asleep).map(|n| n.def.id).collect();
        for (i, a) in ids.iter().enumerate() {
            for b in ids.iter().skip(i + 1) {
                let (x, y) = (ActorId::Npc(*a), ActorId::Npc(*b));
                let dear = self.social.rel(x, y).is_some_and(|r| !r.partner && !r.family && r.affection > 0.75 && r.familiarity > 0.6);
                if dear && self.may_bond(*a, *b) && self.rand() < 0.02 {
                    self.court(*a, *b);
                    return;
                }
            }
        }
    }
}
