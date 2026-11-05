//! Ideas: sentences that live in heads. What people here take for granted,
//! what someone came to think, how something is done. They pass on in talk
//! and by seeing them practised, change as they are told, and fade unless
//! retold or acted on: what lasts is what is practised. Culture is nothing
//! but the count of them among those who live near each other.
//!
//! The engine never reads an idea's words: it counts who holds what and how
//! strongly (`Held::c`, -1..1: people can stand against an idea). The LLM reads
//! them. A skill is an idea of how something is done with hours of practice
//! on it; technology is the same, spread wider.

use super::{ActorId, Sim};
use crate::render::sky::DAY_SECONDS;
use crate::world::species::Mind;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// An idea unattended fades by half over about this many game days.
const FADE_DAYS: f64 = 5.0;
/// Attended this lately, it holds.
const FRESH_DAYS: f64 = 1.0;
/// How many ideas a mind keeps.
const PER_MIND: usize = 14;
/// How far seeing something practised passes it on (m).
const SEEN: f32 = 18.0;
/// One telling moves a listener by at most this.
const TELLING: f32 = 0.35;
/// One sight of it, by this.
const SIGHT: f32 = 0.08;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Idea {
    pub id: u64,
    pub text: String,
    /// What it grew out of, reworded (a schism has a parent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    /// Who first thought it (nobody: the settlement always did).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<i64>,
    pub at: f64,
    /// How something is done, rather than something held true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub how: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Held {
    pub id: u64,
    /// How strongly: -1 stands against it … 1 would die for it.
    pub c: f32,
    /// When it was last told, heard or acted on.
    pub last: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told_by: Option<i64>,
    /// How many times it has been put into practice (a skill's measure).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub practice: f32,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Default, Serialize, Deserialize)]
pub struct Ideas {
    pub list: BTreeMap<u64, Idea>,
    pub held: BTreeMap<i64, Vec<Held>>,
    #[serde(default)]
    pub next: u64,
    /// Settlements (by a home in them) that were asked what they take for granted.
    #[serde(default)]
    pub founded: Vec<[f32; 2]>,
}

/// Sayings this alike are one idea; with one someone holds already, this.
const ALIKE: f32 = 0.65;
const OWN_ALIKE: f32 = 0.45;

/// How far two sayings say the same, 0..1, by the words that carry weight.
pub(super) fn alike(a: &str, b: &str) -> f32 {
    let words = |s: &str| tidy(s).split(' ').filter(|w| w.len() > 3).map(str::to_string).collect::<BTreeSet<String>>();
    let (a, b) = (words(a), words(b));
    2.0 * a.intersection(&b).count() as f32 / (a.len() + b.len()).max(1) as f32
}

fn tidy(s: &str) -> String {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

impl Ideas {
    /// The idea with these words, made if nobody has had it.
    pub fn intern(&mut self, text: &str, by: Option<i64>, at: f64, how: bool) -> u64 {
        let key = tidy(text);
        if let Some(i) = self.list.values().find(|i| tidy(&i.text) == key) {
            return i.id;
        }
        self.next = self.next.max(self.list.keys().max().map(|m| m + 1).unwrap_or(1)).max(1);
        let id = self.next;
        self.next += 1;
        self.list.insert(id, Idea { id, text: text.trim().chars().take(200).collect(), parent: None, by, at, how });
        id
    }

    pub fn conviction(&self, cid: i64, id: u64) -> f32 {
        self.held.get(&cid).and_then(|v| v.iter().find(|h| h.id == id)).map(|h| h.c).unwrap_or(0.0)
    }

    /// Move how strongly someone holds an idea.
    pub fn hold(&mut self, cid: i64, id: u64, by: f32, t: f64, told_by: Option<i64>) {
        let v = self.held.entry(cid).or_default();
        match v.iter_mut().find(|h| h.id == id) {
            Some(h) => {
                h.c = (h.c + by).clamp(-1.0, 1.0);
                h.last = t;
            }
            None => v.push(Held { id, c: by.clamp(-1.0, 1.0), last: t, told_by, practice: 0.0 }),
        }
        if v.len() > PER_MIND {
            // The least held goes (what has been practised stays longest).
            if let Some(i) = v.iter().enumerate().min_by(|a, b| (a.1.c.abs() + a.1.practice * 0.05).total_cmp(&(b.1.c.abs() + b.1.practice * 0.05))).map(|x| x.0) {
                v.remove(i);
            }
        }
    }

    /// Everyone who holds it, how strongly.
    pub fn holders(&self, id: u64) -> Vec<(i64, f32)> {
        self.held.iter().filter_map(|(c, v)| v.iter().find(|h| h.id == id).map(|h| (*c, h.c))).collect()
    }
}

impl Sim {
    fn open_mind(&self, cid: i64) -> f32 {
        self.cast.get(cid).map(|n| 0.3 + 0.5 * n.traits.curious + 0.4 * n.traits.strange).unwrap_or(0.5)
    }

    /// `v`: {"text", "about"?, "against"?}. Someone has come to think
    /// something: anew, or a rewording of what they heard, or against it.
    pub fn decision_idea(&mut self, cid: i64, v: &serde_json::Value) {
        let t = self.t;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
        if let Some(against) = s("against") {
            let found = self.find_idea(&against);
            if let Some(id) = found {
                self.ideas.hold(cid, id, -0.5, t, None);
            }
        }
        let Some(mut text) = s("text") else { return };
        // Put another way it is the same idea: anyone's, nearly word for
        // word, or more loosely one they already hold.
        let same = self.ideas.list.values().filter(|i| !i.how).map(|i| (alike(&i.text, &text), i)).filter(|(a, i)| *a >= if self.ideas.conviction(cid, i.id) > 0.2 { OWN_ALIKE } else { ALIKE }).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, i)) = same {
            text = i.text.clone();
        }
        let fresh = self.ideas.list.values().all(|i| tidy(&i.text) != tidy(&text));
        let id = self.ideas.intern(&text, Some(cid), t, false);
        let parent = s("about").and_then(|a| self.find_idea(&a)).filter(|p| *p != id);
        if fresh {
            if let (Some(p), Some(i)) = (parent, self.ideas.list.get_mut(&id)) {
                i.parent = Some(p);
            }
            let me = ActorId::Npc(cid);
            let name = self.actor_name(me);
            let at = self.actor(me).map(|a| a.pos);
            self.event("idea", Some(me), None, format!("{name} came to think: {text}"), at, json!({ "idea": id, "parent": parent }));
        }
        self.ideas.hold(cid, id, 0.7, t, None);
    }

    /// The idea these words mean, if any: the same words, or most of them.
    pub fn find_idea(&self, words: &str) -> Option<u64> {
        let q = tidy(words);
        if let Some(i) = self.ideas.list.values().find(|i| tidy(&i.text) == q) {
            return Some(i.id);
        }
        let qs: Vec<&str> = q.split(' ').collect();
        self.ideas
            .list
            .values()
            .map(|i| {
                let t = tidy(&i.text);
                let ws: Vec<&str> = t.split(' ').collect();
                let same = qs.iter().filter(|w| ws.contains(w)).count() as f32;
                (i.id, same / qs.len().max(ws.len()).max(1) as f32)
            })
            .filter(|x| x.1 >= 0.6)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// In talk: the teller brings up what is most on their mind, and the
    /// listener moves by how they trust them and how open they are (one who
    /// distrusts the teller moves the other way).
    pub fn pass_idea(&mut self, x: i64, y: i64) -> Option<u64> {
        let t = self.t;
        let top = self.ideas.held.get(&x)?.iter().filter(|h| h.c > 0.15).max_by(|a, b| (a.c + ((t - a.last) / DAY_SECONDS).min(1.0) as f32 * 0.2).total_cmp(&(b.c + ((t - b.last) / DAY_SECONDS).min(1.0) as f32 * 0.2)))?.clone();
        let trust = self.social.rel(ActorId::Npc(y), ActorId::Npc(x)).map(|r| r.trust + r.affection * 0.5 - r.rivalry * 0.5).unwrap_or(0.0).clamp(-0.6, 1.0);
        let by = (trust + 0.1) * top.c * self.open_mind(y) * TELLING;
        self.ideas.hold(y, top.id, by, t, Some(x));
        if let Some(h) = self.ideas.held.get_mut(&x).and_then(|v| v.iter_mut().find(|h| h.id == top.id)) {
            h.last = t;
        }
        Some(top.id)
    }

    /// Something was done that an idea stands behind (`idea`): it holds in
    /// the one who did it, and whoever saw it takes a little of it, words or
    /// no words.
    pub fn idea_practised(&mut self, cid: i64, idea: u64) {
        let t = self.t;
        if let Some(h) = self.ideas.held.get_mut(&cid).and_then(|v| v.iter_mut().find(|h| h.id == idea)) {
            h.last = t;
            h.c = (h.c + 0.03).min(1.0);
            h.practice += 1.0;
        }
        let Some(at) = self.cast.get(cid).map(|n| n.a.pos) else { return };
        let saw: Vec<i64> = self.cast.npcs.iter().filter(|n| n.def.id != cid && n.here() && !n.a.asleep && n.species.mind == Mind::Sapient && (n.a.pos - at).length() < SEEN).map(|n| n.def.id).collect();
        for c in saw {
            let k = self.open_mind(c) * SIGHT;
            self.ideas.hold(c, idea, k, t, Some(cid));
        }
    }

    /// A deed was done that exercises a craft: they get better at it.
    pub fn practise(&mut self, cid: i64, craft: &str) {
        let craft = craft.trim();
        if craft.is_empty() || !self.person(cid) {
            return;
        }
        let t = self.t;
        if let Some(n) = self.cast.get_mut(cid) {
            n.last_craft = Some(craft.to_string());
        }
        let id = self.ideas.intern(craft, Some(cid), t, true);
        if self.ideas.conviction(cid, id) < 0.6 {
            self.ideas.hold(cid, id, 0.6, t, None);
        }
        self.idea_practised(cid, id);
    }

    /// How much their practice tells on a deed in these words: 0 none, up to 3.
    pub fn skill_band(&self, cid: i64, text: &str) -> u8 {
        let Some(v) = self.ideas.held.get(&cid) else { return 0 };
        let words = tidy(text);
        let best = v.iter().filter(|h| h.practice >= 1.0).filter_map(|h| self.ideas.list.get(&h.id).filter(|i| i.how).map(|i| (h.practice, tidy(&i.text)))).filter(|(_, craft)| craft.split(' ').any(|w| w.len() > 3 && words.contains(w))).map(|(p, _)| p).fold(0.0, f32::max);
        band(best)
    }

    /// What they know how to do, in words, for the interpreter and their planner.
    pub fn skills_line(&self, cid: i64) -> Option<String> {
        let v = self.ideas.held.get(&cid)?;
        let list: Vec<String> = v
            .iter()
            .filter_map(|h| self.ideas.list.get(&h.id).filter(|i| i.how).map(|i| (h.practice, i.text.clone())))
            .map(|(p, text)| {
                let level = match band(p) {
                    0 if p < 1.0 => "heard of it, never done it",
                    0 => "a beginner",
                    1 => "practised",
                    2 => "skilled",
                    _ => "a master",
                };
                format!("{text} ({level})")
            })
            .collect();
        (!list.is_empty()).then(|| list.join("; "))
    }

    /// What is held around here, for someone's planner: most of the
    /// settlement's, some of it's, and how they themselves stand.
    pub fn culture_line(&self, cid: i64) -> Option<String> {
        let folk = self.neighbours(cid);
        let mut counts: BTreeMap<u64, u32> = BTreeMap::new();
        for c in &folk {
            for h in self.ideas.held.get(c).into_iter().flatten().filter(|h| h.c > 0.2) {
                *counts.entry(h.id).or_default() += 1;
            }
        }
        let n = folk.len().max(1) as u32;
        let mut most = Vec::new();
        let mut some = Vec::new();
        let mut own = Vec::new();
        let mut order: Vec<(u64, u32)> = counts.into_iter().collect();
        order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (id, k) in order {
            let Some(i) = self.ideas.list.get(&id).filter(|i| !i.how) else { continue };
            let mine = self.ideas.conviction(cid, id);
            if k * 2 > n && most.len() < 6 {
                most.push(with_stance(&i.text, mine));
            } else if k >= 2 && some.len() < 4 {
                some.push(with_stance(&i.text, mine));
            } else if mine > 0.2 && own.len() < 3 {
                own.push(i.text.clone());
            }
        }
        for h in self.ideas.held.get(&cid).into_iter().flatten().filter(|h| h.c < -0.2) {
            if let Some(i) = self.ideas.list.get(&h.id) {
                own.push(format!("(you stand against: {})", i.text));
            }
        }
        let mut parts = Vec::new();
        if !most.is_empty() {
            parts.push(format!("Most people here hold: {}.", most.join("; ")));
        }
        if !some.is_empty() {
            parts.push(format!("Some here hold: {}.", some.join("; ")));
        }
        if !own.is_empty() {
            parts.push(format!("You, almost alone, hold: {}.", own.join("; ")));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// Once a game minute: ideas nobody attends to fade; ones nobody holds go.
    pub fn fade_ideas(&mut self, dt: f64) {
        let t = self.t;
        let k = (-dt / (FADE_DAYS * DAY_SECONDS) * std::f64::consts::LN_2).exp() as f32;
        let fresh = FRESH_DAYS * DAY_SECONDS;
        for v in self.ideas.held.values_mut() {
            for h in v.iter_mut().filter(|h| t - h.last > fresh) {
                h.c *= k;
            }
            v.retain(|h| h.c.abs() >= 0.05 || h.practice >= 1.0);
        }
        let holds: std::collections::BTreeSet<u64> = self.ideas.held.values().flatten().map(|h| h.id).collect();
        let parents: std::collections::BTreeSet<u64> = self.ideas.list.values().filter_map(|i| i.parent).collect();
        self.ideas.list.retain(|id, _| holds.contains(id) || parents.contains(id));
    }

    /// The young take on what their parents hold.
    pub fn raise_on_ideas(&mut self, kid: i64, parents: &[i64]) {
        let t = self.t;
        for p in parents {
            let what: Vec<(u64, f32)> = self.ideas.held.get(p).into_iter().flatten().filter(|h| h.c.abs() > 0.2).map(|h| (h.id, h.c)).collect();
            for (id, c) in what {
                self.ideas.hold(kid, id, c * 0.4, t, Some(*p));
            }
        }
    }

    /// The first time someone of a settlement comes near: it is asked what
    /// it takes for granted (see `prompts::CULTURE_TASK`).
    pub fn found_culture(&mut self) {
        if !self.has_llm {
            return;
        }
        let homes: Vec<(i64, Vec3)> = self.cast.npcs.iter().filter(|n| self.person(n.def.id) && self.dist_to_travelers(n.a.pos) <= self.cfg.medium).map(|n| (n.def.id, n.def.home)).collect();
        for (c, h) in homes {
            if self.ideas.founded.iter().any(|f| Vec3::new(f[0] - h.x, 0.0, f[1] - h.z).length() < super::reflect::SETTLEMENT) {
                continue;
            }
            self.ideas.founded.push([h.x, h.z]);
            self.wake_places();
            let folk: Vec<String> = self.neighbours(c).into_iter().take(30).filter_map(|o| self.cast.get(o)).map(|n| format!("{}: {} {}", n.name(), n.def.persona.personality, n.def.persona.goals).chars().take(160).collect()).collect();
            let place = self.place_line(c).unwrap_or_default();
            let context = format!("{place}\nThe people:\n{}\n", folk.join("\n"));
            self.think(super::thoughts::Thought::Culture { at: [h.x, h.z] }, "culture", context, h);
        }
    }

    /// Their answer: {"ideas": ["…"]}. Most people here hold them.
    pub fn on_culture(&mut self, at: [f32; 2], v: &serde_json::Value) {
        let t = self.t;
        let at = Vec3::new(at[0], 0.0, at[1]);
        let folk: Vec<i64> = self.cast.npcs.iter().filter(|n| self.person(n.def.id) && (n.def.home - at).length() < super::reflect::SETTLEMENT).map(|n| n.def.id).collect();
        // What they call it.
        if let (Some(name), Some(i)) = (v.get("name").and_then(|x| x.as_str()).map(str::trim).filter(|n| !n.is_empty()), self.place_of(at)) {
            self.chronicle.places[i].name = name.chars().take(40).collect();
        }
        let Some(list) = v.get("ideas").and_then(|x| x.as_array()) else { return };
        for x in list.iter().take(8) {
            let Some(text) = x.as_str().filter(|s| !s.trim().is_empty()) else { continue };
            let id = self.ideas.intern(text, None, t, false);
            for c in &folk {
                let k = 0.45 + self.rand() * 0.35;
                if self.rand() < 0.85 {
                    self.ideas.hold(*c, id, k, t, None);
                }
            }
        }
    }
}

fn band(practice: f32) -> u8 {
    match practice {
        p if p >= 60.0 => 3,
        p if p >= 20.0 => 2,
        p if p >= 5.0 => 1,
        _ => 0,
    }
}

fn with_stance(text: &str, mine: f32) -> String {
    match mine {
        m if m > 0.2 => format!("{text} (you too)"),
        m if m < -0.2 => format!("{text} (you stand against it)"),
        _ => text.to_string(),
    }
}
