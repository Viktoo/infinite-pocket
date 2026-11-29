//! Species: a body plus a row of numbers on shared axes (the taxonomy).
//! Everything that happens between species reads only these numbers, never
//! names: a wolf scares a goat because it eats meat and is bigger.

use crate::lang::ir::Body;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A word the game doesn't know ("social": "group") is the usual one, not
/// a species lost.
fn or_default<'de, D: serde::Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(T::deserialize(v).unwrap_or_default())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mind {
    /// Scoring only, never the LLM.
    Instinct,
    /// Rare LLM goals, no words.
    Simple,
    /// Full minds: plans, crafts, making things.
    #[default]
    Sapient,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Speech {
    None,
    /// Answers in noises and gestures.
    Sounds,
    #[default]
    Words,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Social {
    Solitary,
    Pair,
    Pack,
    Herd,
    #[default]
    Village,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Diet {
    #[serde(default)]
    pub plants: f32,
    #[serde(default)]
    pub meat: f32,
    /// Anything else they eat, by property (a dragon that eats `heat`).
    #[serde(default)]
    pub props: BTreeMap<String, f32>,
}

impl Default for Diet {
    fn default() -> Self {
        Diet { plants: 0.5, meat: 0.5, props: BTreeMap::new() }
    }
}

impl Diet {
    /// Lives on plants (a goat, a deer): grazes grass and leaves where they
    /// grow. Mixed eaters like people want food that is edible.
    pub fn grazes(&self) -> bool {
        self.plants >= 0.8
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Temper {
    #[serde(default = "half")]
    pub bold: f32,
    #[serde(default = "half")]
    pub wary: f32,
    #[serde(default = "half")]
    pub playful: f32,
    #[serde(default = "half")]
    pub tame: f32,
}

impl Default for Temper {
    fn default() -> Self {
        Temper { bold: 0.5, wary: 0.5, playful: 0.5, tame: 0.5 }
    }
}

fn half() -> f32 {
    0.5
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Moves {
    #[serde(default = "walk")]
    pub walk: f32,
    #[serde(default = "run")]
    pub run: f32,
    #[serde(default)]
    pub fly: f32,
    #[serde(default)]
    pub swim: f32,
}

fn walk() -> f32 {
    1.3
}

fn run() -> f32 {
    3.2
}

impl Default for Moves {
    fn default() -> Self {
        Moves { walk: 1.3, run: 3.2, fly: 0.0, swim: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Life {
    /// Hours of sleep: [from, to] (wrapping past midnight when from > to).
    #[serde(default = "sleep")]
    pub sleep: [f32; 2],
}

fn sleep() -> [f32; 2] {
    [21.0, 6.0]
}

impl Default for Life {
    fn default() -> Self {
        Life { sleep: sleep() }
    }
}

/// How fast each need drifts (1 = as for a person).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct NeedRates {
    #[serde(default = "one")]
    pub hunger: f32,
    #[serde(default = "one")]
    pub fatigue: f32,
    #[serde(default = "one")]
    pub social: f32,
    #[serde(default = "one")]
    pub fun: f32,
    #[serde(default = "one")]
    pub curiosity: f32,
}

impl Default for NeedRates {
    fn default() -> Self {
        NeedRates { hunger: 1.0, fatigue: 1.0, social: 1.0, fun: 1.0, curiosity: 1.0 }
    }
}

/// The hours a being is about; outside them it is away (not drawn, not met).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Active {
    #[default]
    Always,
    Day,
    Night,
}

impl Active {
    pub fn at(self, night: bool) -> bool {
        match self {
            Active::Always => true,
            Active::Day => !night,
            Active::Night => night,
        }
    }
}

/// What a being's touch does to whatever it goes after (see `Species::want`).
/// Harmful beings come only on worlds whose difficulty lets them.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Touch {
    /// Takes this much of their health (0..1), less what they wear softens.
    #[serde(default)]
    pub hurt: f32,
    /// Makes them glow for a while (0..1), like a firefly's dust.
    #[serde(default)]
    pub glow: f32,
    /// Changes to needs ("fatigue": 0.3 makes them sleepy).
    #[serde(default)]
    pub needs: BTreeMap<String, f32>,
}

impl Touch {
    pub fn harms(&self) -> bool {
        self.hurt > 0.0
    }
    pub fn any(&self) -> bool {
        self.harms() || self.glow > 0.0 || !self.needs.is_empty()
    }
}

/// A named set of look ranges (and, later, default layers) within a species.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Variety {
    pub name: String,
    #[serde(default)]
    pub look: BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    pub layers: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Species {
    pub name: String,
    #[serde(default)]
    pub plural: String,
    /// Name of the body type.
    pub body: String,
    /// Instance scale: the body's size multiplier.
    #[serde(default = "one")]
    pub size: f32,
    #[serde(default, deserialize_with = "or_default")]
    pub mind: Mind,
    #[serde(default, deserialize_with = "or_default")]
    pub speech: Speech,
    #[serde(default)]
    pub diet: Diet,
    #[serde(default, deserialize_with = "or_default")]
    pub social: Social,
    #[serde(default)]
    pub temper: Temper,
    #[serde(rename = "move", default)]
    pub moves: Moves,
    #[serde(default)]
    pub life: Life,
    /// How much it lives in water, 0..1: 0 on land (it may still swim
    /// across, at the top), in between in both (an otter, a frog, a seal),
    /// 1 only in water (a fish, a whale): it never leaves it, and stranded
    /// it suffers.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub water: f32,
    /// How deep it swims, [lo, hi] metres under the surface (a carp [0.3, 2],
    /// a cod [5, 60]); [0, 0] at the top. Where the water is shallower it
    /// keeps above the bed.
    #[serde(default, skip_serializing_if = "is_surface")]
    pub depth: [f32; 2],
    /// It lives in caves, under the ground and out of the light (a bat
    /// colony, a blind salamander, cave crickets): its home is a cave's
    /// floor, and it keeps to them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub caves: bool,
    #[serde(default)]
    pub needs: NeedRates,
    /// Look ranges for this species (subsets of the body's slider ranges).
    #[serde(default)]
    pub look: BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    pub varieties: Vec<Variety>,
    /// Noises it makes when it can't speak ("woof", "a low purr").
    #[serde(default)]
    pub sounds: Vec<String>,
    /// How each of `sounds` sounds (same order): see `audio::call`. Missing
    /// or unreadable ones are guessed from the words.
    #[serde(default, deserialize_with = "crate::audio::call::lenient_calls", skip_serializing_if = "Vec::is_empty")]
    pub voice: Vec<crate::audio::call::Call>,
    /// How those of it who speak sound, as numbers (a character's own
    /// `tone` goes over it): see `voice::recipe::Recipe::of`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tone: LookMap,
    /// Mass in kg at full size.
    #[serde(default = "mass")]
    pub mass: f32,
    #[serde(default)]
    pub description: String,
    /// The species it descends from (a line that drifted into its own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kin_of: Option<String>,
    /// When it is about: always, by day or by night (owls, moths, horrors).
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "is_always")]
    pub active: Active,
    /// What it goes after: a species name, "traveler", "anyone", or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub want: String,
    /// What its touch does to what it goes after.
    #[serde(default, skip_serializing_if = "no_touch")]
    pub touch: Touch,
    /// Properties it won't come near ("light", "fire", "wet").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shuns: Vec<String>,
    /// It moves only while the traveler isn't looking at it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moves_unseen: bool,
    /// It means harm: to the traveler most, but to anyone not its own kind.
    /// It arms and armours itself with what it finds, and goes after them
    /// (the night's phantoms).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hostile: bool,
    /// A purpose every one of its kind is born with, told to its mind with
    /// everything else it weighs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub drive: String,
    /// How long one lives, in years (a game day is a year of a grown life).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifespan: Option<f32>,
    /// What the traveler notices when it is near but out of sight ("You
    /// hear a rustle behind you."), written for the species.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signs: Vec<String>,
    /// What its body has beyond a plain living body, by property name: a
    /// fire spirit { heat: 600, light: 1 }, a ghost { heat: -5 }, a holy
    /// beast { blessed: 1 }. The world's rules then act on it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, f32>,
    /// How it feels about weather, by word (a weather kind's name, what
    /// falls, "rain", "snow", "storm", "wind", "fog", "clear"): -1 hates it
    /// .. 1 loves it. Weather it doesn't name: it minds what falls on it,
    /// storms and gales.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weather: BTreeMap<String, f32>,
    /// It only comes out in this weather ("rain", "fog", a kind's name);
    /// empty: whatever the weather.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comes_with: Vec<String>,
    /// It needs air to live: without any about it (or worn, held, or in the
    /// room it is in) it suffocates. False for what never draws breath (a
    /// golem, a ghost, a vacuum-born thing).
    #[serde(default = "one_bool", skip_serializing_if = "is_true")]
    pub breathes: bool,
}

fn one_bool() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_surface(d: &[f32; 2]) -> bool {
    *d == [0.0, 0.0]
}

fn is_always(a: &Active) -> bool {
    *a == Active::Always
}

fn no_touch(t: &Touch) -> bool {
    !t.any()
}

fn mass() -> f32 {
    70.0
}

impl Species {
    /// Keep LLM-written numbers in sensible ranges.
    pub fn sanitize(&mut self) {
        let u = |v: &mut f32| *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        self.name = self.name.trim().to_lowercase();
        self.size = if self.size.is_finite() { self.size.clamp(0.2, 12.0) } else { 1.0 };
        self.mass = if self.mass.is_finite() { self.mass.clamp(0.5, 50_000.0) } else { 70.0 };
        u(&mut self.diet.plants);
        u(&mut self.diet.meat);
        for v in [&mut self.temper.bold, &mut self.temper.wary, &mut self.temper.playful, &mut self.temper.tame] {
            u(v);
        }
        for v in [&mut self.moves.walk, &mut self.moves.run, &mut self.moves.fly, &mut self.moves.swim] {
            *v = if v.is_finite() { v.clamp(0.0, 40.0) } else { 0.0 };
        }
        u(&mut self.water);
        for v in self.depth.iter_mut() {
            *v = if v.is_finite() { v.clamp(0.0, 500.0) } else { 0.0 };
        }
        if self.depth[0] > self.depth[1] {
            self.depth.swap(0, 1);
        }
        // What lives in water swims, whatever its numbers forgot.
        if self.water > 0.0 && self.moves.swim <= 0.0 {
            self.moves.swim = self.moves.walk.max(1.0);
        }
        self.moves.walk = self.moves.walk.max(0.3);
        self.moves.run = self.moves.run.max(self.moves.walk);
        for v in [&mut self.needs.hunger, &mut self.needs.fatigue, &mut self.needs.social, &mut self.needs.fun, &mut self.needs.curiosity] {
            *v = if v.is_finite() { v.clamp(0.1, 4.0) } else { 1.0 };
        }
        for h in self.life.sleep.iter_mut() {
            *h = if h.is_finite() { h.rem_euclid(24.0) } else { 0.0 };
        }
        self.sounds.truncate(6);
        self.voice.truncate(self.sounds.len());
        self.props.retain(|k, v| v.is_finite() && !k.trim().is_empty());
        while self.props.len() > 8 {
            let k = self.props.keys().next_back().cloned().unwrap_or_default();
            self.props.remove(&k);
        }
        self.varieties.truncate(6);
        self.description = self.description.chars().take(160).collect();
        self.drive = self.drive.trim().chars().take(400).collect();
        self.want = self.want.trim().to_lowercase();
        if matches!(self.want.as_str(), "player" | "the traveler" | "traveller" | "the traveller" | "you") {
            self.want = "traveler".into();
        }
        let t = &mut self.touch;
        for v in [&mut t.hurt, &mut t.glow] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        }
        t.needs.retain(|k, v| v.is_finite() && matches!(k.as_str(), "hunger" | "fatigue" | "social" | "fun" | "curiosity"));
        for v in t.needs.values_mut() {
            *v = v.clamp(-1.0, 1.0);
        }
        self.signs = self.signs.iter().map(|s| s.trim().chars().take(120).collect::<String>()).filter(|s| !s.is_empty()).take(8).collect();
        self.shuns = self.shuns.iter().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).take(4).collect();
        self.weather = std::mem::take(&mut self.weather).into_iter().filter(|(k, v)| v.is_finite() && !k.trim().is_empty()).map(|(k, v)| (k.trim().to_lowercase(), v.clamp(-1.0, 1.0))).take(8).collect();
        self.comes_with = self.comes_with.iter().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).take(4).collect();
    }

    /// About at this time of day?
    pub fn about(&self, night: bool) -> bool {
        self.active.at(night)
    }

    /// The oldest species of its family (itself, unless it descends from one).
    pub fn root(&self) -> &str {
        self.kin_of.as_deref().unwrap_or(&self.name)
    }

    pub fn is_human(&self) -> bool {
        self.name == "human"
    }
    pub fn plural(&self) -> String {
        if self.plural.is_empty() { format!("{}s", self.name) } else { self.plural.clone() }
    }
    /// Lives only in water (a fish, a whale): it never leaves it.
    pub fn water_only(&self) -> bool {
        self.water >= 0.95
    }
    pub fn group(&self) -> bool {
        matches!(self.social, Social::Pack | Social::Herd)
    }
    /// Asleep at this hour?
    pub fn sleeps_at(&self, hour: f32) -> bool {
        let [a, b] = self.life.sleep;
        if a <= b { hour >= a && hour < b } else { hour >= a || hour < b }
    }
}

/// All species of a universe: the built-ins plus its own.
#[derive(Clone, Debug, Default)]
pub struct SpeciesBook {
    pub list: Vec<Arc<Species>>,
    /// The universe's size multiplier per species ("everyone is a giant").
    pub sizes: BTreeMap<String, f32>,
    /// The traveler's height (m).
    pub traveler_height: Option<f32>,
    /// Starting feelings between peoples (only the start: each pair's own
    /// history takes over).
    pub attitudes: Vec<Attitude>,
}

/// How one species starts out feeling about another.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Attitude {
    pub a: String,
    pub b: String,
    #[serde(default)]
    pub affection: f32,
    #[serde(default)]
    pub trust: f32,
    #[serde(default)]
    pub rivalry: f32,
}

/// World-wide species settings, stored as JSON in kv `species.world`.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SpeciesWorld {
    #[serde(default)]
    pub sizes: BTreeMap<String, f32>,
    #[serde(default, alias = "traveller_height")]
    pub traveler_height: Option<f32>,
    #[serde(default)]
    pub attitudes: Vec<Attitude>,
    /// How a species looks in this world, slider ranges by name, laid over
    /// its own ("human": the skin, eyes and nose of the people of the place).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub looks: BTreeMap<String, BTreeMap<String, [f32; 2]>>,
}

pub const BUILTIN_SPECIES: &str = include_str!("../builtin/species.json");

impl SpeciesBook {
    pub fn builtin() -> SpeciesBook {
        let list: Vec<Species> = serde_json::from_str(BUILTIN_SPECIES).expect("builtin species.json");
        SpeciesBook { list: list.into_iter().map(Arc::new).collect(), ..Default::default() }
    }

    /// Built-ins, then the universe's own species and world settings.
    pub fn load(rows: &[(String, String)], world: Option<&str>) -> SpeciesBook {
        let mut b = SpeciesBook::builtin();
        for (name, json) in rows {
            match serde_json::from_str::<Species>(json) {
                Ok(mut s) => {
                    // Saved before the American spelling.
                    if s.want == "traveller" {
                        s.want = "traveler".into();
                    }
                    b.add(s)
                }
                Err(e) => crate::log::info(format!("species {name}: unreadable ({e})")),
            }
        }
        if let Some(w) = world.and_then(|w| serde_json::from_str::<SpeciesWorld>(w).ok()) {
            b.sizes = w.sizes;
            b.traveler_height = w.traveler_height;
            b.attitudes = w.attitudes;
            for (name, look) in w.looks {
                if let Some(i) = b.list.iter().position(|s| s.name == name) {
                    let s = Arc::make_mut(&mut b.list[i]);
                    for (k, r) in look {
                        s.look.insert(look_name(&k), r);
                    }
                }
            }
        }
        b
    }

    /// The starting attitude of species `a` towards `b` (either way round).
    pub fn attitude(&self, a: &str, b: &str) -> Option<&Attitude> {
        self.attitudes.iter().find(|x| (x.a == a && x.b == b) || (x.a == b && x.b == a))
    }

    pub fn size_of(&self, species: &str) -> f32 {
        self.sizes.get(species).copied().filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.2, 6.0)
    }

    /// Add or replace a species by name.
    pub fn add(&mut self, s: Species) {
        let s = Arc::new(s);
        match self.list.iter().position(|x| x.name == s.name) {
            Some(i) => self.list[i] = s,
            None => self.list.push(s),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Arc<Species>> {
        let n = name.trim().to_lowercase();
        self.list.iter().find(|s| s.name == n || s.plural().to_lowercase() == n)
    }

    /// The species for a persona's word ("" is human).
    pub fn of(&self, name: &str) -> Arc<Species> {
        let n = if name.trim().is_empty() { "human" } else { name };
        self.get(n).or_else(|| self.get("human")).cloned().unwrap_or_else(|| Arc::new(human_fallback()))
    }
}

fn human_fallback() -> Species {
    serde_json::from_value(serde_json::json!({ "name": "human", "body": "figure" })).unwrap()
}

/// Character look sliders by name. Old personas used `shirt_hue` and
/// `trousers_hue`; both spellings are read.
pub type LookMap = BTreeMap<String, f32>;

/// A look slider's name as bodies spell it ("Top_Hue" → "top", "shirt" →
/// "top", "hair colour" → "hair_color").
pub fn look_name(k: &str) -> String {
    let k = k.trim().to_lowercase().replace([' ', '-'], "_").replace("colour", "color");
    match k.as_str() {
        "shirt" | "shirt_hue" | "top_hue" | "top_color" => "top".into(),
        "trousers" | "trousers_hue" | "bottom_hue" | "bottom_color" => "bottom".into(),
        "trim_hue" | "trim_color" => "trim".into(),
        "hair_hue" => "hair_color".into(),
        "hair_length" => "hair".into(),
        _ => k,
    }
}

pub fn look_value(look: &LookMap, name: &str) -> Option<f32> {
    // Older names for the same sliders.
    let alias: &[&str] = match name {
        // Bodies written from the figure before it had clothes.
        "shirt" => &["shirt_hue", "top", "top_hue"],
        "trousers" => &["trousers_hue", "bottom", "bottom_hue"],
        "top" => &["top_hue", "shirt", "shirt_hue"],
        "bottom" => &["bottom_hue", "trousers", "trousers_hue"],
        _ => &[],
    };
    look.get(name)
        .or_else(|| alias.iter().find_map(|a| look.get(*a)))
        // Any spelling of it ("trim_hue", "Hair colour").
        .or_else(|| {
            let want = look_name(name);
            look.iter().find(|(k, _)| !k.starts_with("was_") && look_name(k) == want).map(|(_, v)| v)
        })
        .copied()
        .filter(|v| v.is_finite())
}

/// Size numbers for one body, at one look and scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    pub height: f32,
    pub eye: f32,
    pub radius: f32,
    pub reach: f32,
    /// Local, scaled (x right, y up, z forward).
    pub grip: [f32; 3],
    pub seat: Option<[f32; 3]>,
    /// Body lengths per body-default length (look height × scale).
    pub ratio: f32,
    /// The instance scale the renderer uses.
    pub scale: f32,
    pub arms: bool,
    /// Arms built like the human figure's (its line starts at "figure"):
    /// hands follow the figure's arm maths; other arms swing from the grip.
    pub human_arms: bool,
    pub flies: bool,
    pub mass: f32,
    /// How the walk phase moves: radians per metre walked, and per second
    /// at rest (hovering bodies keep bobbing).
    pub stride: f32,
    pub idle: f32,
    /// The body's stance at rest, added to every pose (role order).
    pub rest: [f32; 8],
}

impl Default for Dims {
    fn default() -> Self {
        let mut d = Dims::of(&Body { arms: true, ..Body::default() }, 1.75, 1.0, 70.0);
        d.human_arms = true;
        d
    }
}

impl Dims {
    /// `height`: the look's height when the body has a height slider (the
    /// shape draws it itself), otherwise the body's own height.
    pub fn of(b: &Body, height: f32, scale: f32, mass: f32) -> Dims {
        let r = height / b.height.max(0.01) * scale;
        let s3 = |p: [f32; 3]| [p[0] * r, p[1] * r, p[2] * r];
        Dims {
            height: b.height * r,
            eye: b.eye * r,
            radius: b.radius * r,
            // Reach shrinks slower than size: a cat still reaches its toy.
            reach: (b.reach * r.sqrt()).max(0.6),
            grip: s3(b.grip),
            seat: b.seat.map(s3),
            ratio: r,
            scale,
            arms: b.arms,
            human_arms: false,
            flies: b.flies,
            mass,
            stride: stride(&b.gait, b.height * r, b.radius * r),
            idle: if b.gait == "hover" { 2.0 } else { 0.0 },
            rest: b.rest,
        }
    }
}

/// Walk phase per metre for a gait at this size: one full cycle of the
/// legs (two steps) covers about 1.1 body heights upright (3.2 rad/m for a
/// person), 1.3 on four legs, and one wave runs along about three footprint
/// radii of a slithering body. Hovering bodies drift.
pub fn stride(gait: &str, height: f32, radius: f32) -> f32 {
    let cycle = match gait {
        "quad" => 1.3 * height,
        "slither" => 3.0 * radius,
        "hover" => 2.5 * height,
        _ => 1.12 * height,
    };
    std::f32::consts::TAU / cycle.max(0.1)
}

/// The k.a … k.e values of a character's body: their own sliders, else a
/// value chosen from the species (or variety) range by `seed`.
pub fn sliders(b: &Body, sp: &Species, variety: Option<&Variety>, look: &LookMap, seed: u32) -> [f32; crate::lang::ir::MAX_SLIDERS] {
    let mut out = [0.5f32; crate::lang::ir::MAX_SLIDERS];
    for (i, (name, lo, hi)) in b.look.iter().enumerate().take(crate::lang::ir::MAX_SLIDERS) {
        let range = variety.and_then(|v| v.look.get(name)).or_else(|| sp.look.get(name)).copied();
        let usual = b.usual(name).filter(|_| range.is_none());
        let range = range.unwrap_or([*lo, *hi]);
        let v = look_value(look, name).or(usual).unwrap_or_else(|| {
            let h = crate::noise::u2f(crate::noise::pcg(seed ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9)));
            range[0] + (range[1] - range[0]) * h
        });
        out[i] = v.clamp(lo.min(*hi), hi.max(*lo));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_word_keeps_the_species() {
        let sp: Species = serde_json::from_str(r#"{"name": "cancer cell", "body": "blob", "social": "group", "mind": "instinct"}"#).unwrap();
        assert_eq!((sp.social, sp.mind), (Social::Village, Mind::Instinct));
    }

    #[test]
    fn builtin_species_parse_and_old_looks_read() {
        let b = SpeciesBook::builtin();
        for n in ["human", "dog", "cat", "horse", "wolf", "goat", "deer"] {
            assert!(b.get(n).is_some(), "{n}");
        }
        assert!(b.of("").is_human());
        assert_eq!(b.get("dogs").unwrap().name, "dog");
        let mut look = LookMap::new();
        look.insert("shirt_hue".into(), 0.25);
        assert_eq!(look_value(&look, "shirt"), Some(0.25));
        assert!(b.get("human").unwrap().sleeps_at(23.0) && !b.get("human").unwrap().sleeps_at(12.0));
    }

    #[test]
    fn walk_phase_follows_size_and_gait() {
        // A person keeps the old 3.2 rad/m; a cat steps much faster per metre
        // than a horse; a snake's wave runs by its footprint.
        assert!((stride("biped", 1.75, 0.35) - 3.2).abs() < 0.01);
        assert!(stride("quad", 0.32, 0.12) > 3.0 * stride("quad", 1.7, 0.5));
        assert!(stride("slither", 0.3, 0.4) < stride("slither", 0.3, 0.1));
        let hover = Dims::of(&Body { gait: "hover".into(), ..Body::default() }, 1.75, 1.0, 1.0);
        assert!(hover.idle > 0.0 && Dims::of(&Body::default(), 1.75, 1.0, 1.0).idle == 0.0);
    }
}
