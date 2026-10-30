//! Use spots: how bodies use places on things. A spot anchor says where on
//! a thing a body rests (a mattress top, a seat, the floor before a stove),
//! which way it faces, in what posture (`ir::POSTURES`), what for, how many
//! at once and where the hands go; `bed` and `seat` anchors are spots too
//! (lie to sleep, sit to rest). A body walks to the spot, eases into the
//! posture its own body says, stays while the use lasts, and gets up where
//! it stood. Nothing here knows what a bed is: a hammock, a pew, a loom and
//! a sleeping shell under the sea are the same.

use super::actions::{ActErr, Outcome, fail};
use super::render::thing_inst;
use super::things::ThingId;
use super::{ActorId, Note, Sim, Target};
use crate::lang::ir::{Anchor, Body, PostureDef};
use crate::render::GpuInst;
use crate::world::TypeEntry;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

/// How long easing into or out of a posture takes (s).
pub const SETTLE_SECS: f32 = 0.5;
/// How near its spot a body must stand to ease into it (m).
const NEAR: f32 = 0.45;
/// From this near a body steps to the spot itself; farther, it walks there first (m).
pub const STEP_IN: f32 = 3.0;
/// How far a body looks for somewhere to rest (m).
pub const REST_NEAR: f32 = 15.0;
/// Giving up on a spot it can't get to (s).
const GOING_FOR: f64 = 20.0;
/// Fondness two need to share a bed.
const SHARE_BED: f32 = 0.4;

/// What a spot is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpotOn {
    Thing(ThingId),
    /// A placed shape of the static world (it stays put; nothing is made live).
    Instance(i64),
    /// The bare ground (a body lying down where there is no bed).
    Ground,
}

/// One place at one spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SpotRef {
    pub on: SpotOn,
    pub anchor: u8,
    pub place: u8,
}

/// What a spot says about itself, from its anchor.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub posture: String,
    pub uses: String,
    pub places: u8,
    /// Across and along the way it faces (local metres).
    pub size: [f32; 2],
    pub reach: Option<Vec3>,
}

impl Spot {
    /// The spot an anchor makes, if it is one: `spot`, or the shorthands
    /// `bed` (lie, to sleep) and `seat` (sit, to rest).
    pub fn of(a: &Anchor) -> Option<Spot> {
        let (posture, uses, size) = match a.kind.as_str() {
            "spot" => {
                let p = a.posture.clone()?;
                let uses = a.uses.clone().unwrap_or_else(|| default_use(&p).into());
                (p, uses, a.size.unwrap_or([0.6, 0.6]))
            }
            "bed" => ("lie".into(), "sleep".into(), [0.9, 2.0]),
            "seat" => ("sit".into(), "rest".into(), [0.5, 0.5]),
            _ => return None,
        };
        Some(Spot { posture, uses, places: a.places.unwrap_or(1).clamp(1, 12), size, reach: a.reach.map(Vec3::from_array) })
    }

    pub fn lies(&self) -> bool {
        self.posture.starts_with("lie")
    }
}

/// What a posture is for, when a spot doesn't say.
fn default_use(posture: &str) -> &'static str {
    match posture {
        "lie" | "lie_side" => "sleep",
        "sit" | "perch" | "lean" => "rest",
        "kneel" => "pray",
        _ => "work",
    }
}

/// A spot as the world has it now: on what, and where.
#[derive(Clone, Debug)]
pub struct Site {
    pub on: SpotOn,
    pub anchor: u8,
    pub spot: Spot,
    /// Its surface (world): where hips, a back or feet go.
    pub at: Vec3,
    /// The way it faces (world yaw) and its right (world, level).
    pub yaw: f32,
    pub right: Vec3,
    /// Its size in the world (scaled).
    pub size: [f32; 2],
    /// Where the hands go (world).
    pub reach: Option<Vec3>,
    pub name: String,
}

impl Site {
    pub fn fwd(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }

    /// Place `i` of its places, side by side across it.
    pub fn place(&self, i: u8) -> Vec3 {
        let n = self.spot.places.max(1) as f32;
        let off = self.size[0] * ((i.min(self.spot.places - 1) as f32 + 0.5) / n - 0.5);
        self.at + self.right * off
    }

    /// Where a body of `radius` stands to get into place `i` (and gets up
    /// to): before a seat, at a stove, beside a bed on the side `from` is.
    pub fn stand(&self, i: u8, from: Vec3, radius: f32) -> Vec3 {
        let p = self.place(i);
        let out = match self.spot.posture.as_str() {
            "sit" | "perch" => self.fwd() * (radius + 0.3),
            "kneel" | "lean" => self.fwd() * 0.12,
            "lie" | "lie_side" => {
                let n = self.spot.places;
                let side = if n > 1 && i == 0 {
                    -1.0
                } else if n > 1 && i == n - 1 {
                    1.0
                } else if (from - p).dot(self.right) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                self.right * side * (self.size[0] / n as f32 * 0.5 + radius + 0.15)
            }
            _ => Vec3::ZERO,
        };
        p + out
    }
}

/// How a body holds itself at a spot, worked out once when it gets there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpotUse {
    pub at: SpotRef,
    pub posture: String,
    pub uses: String,
    pub def: PostureDef,
    /// Where it stands to get in and out (world).
    pub stand: [f32; 3],
    /// Lying on the bare ground: where, and which way (x, y, z, yaw).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<[f32; 4]>,
    pub stage: Stage,
    /// When the stage began (game time).
    pub since: f64,
    /// When the use is over (0: until it is told, or moves off).
    #[serde(default)]
    pub until: f64,
    /// Arms reaching to the spot's `reach` (a stove top): reach, lean.
    #[serde(skip)]
    pub aim: Option<[f32; 2]>,
    /// It sleeps there once it lies down (and gets up when it wakes).
    #[serde(default)]
    pub sleep: bool,
}

/// The reach and lean that bring a person's hands from its shoulders to
/// `to` (its own frame: x right, y up from the feet, z forward; metres for
/// a body `height` tall): the body leans in, from the hips, as far as it
/// must for the arm to get there, and the arm swings out to it.
pub fn aim_at(to: Vec3, height: f32) -> [f32; 2] {
    let k = height / 1.75;
    let (hip, up, arm) = (0.9 * k, 0.52 * k, 0.56 * k);
    let mut lean = 0.0f32;
    let mut d = Vec3::ZERO;
    while lean <= 0.6 {
        let shoulder = Vec3::new(0.0, hip + up * lean.cos(), up * lean.sin());
        d = to - shoulder;
        if Vec3::new(0.0, d.y, d.z.max(0.0)).length() <= arm {
            break;
        }
        lean += 0.05;
    }
    // The arm hangs along the leaning torso: from it, forward is that much more.
    let lean = lean.min(0.6);
    let f = d.z.max(0.0).atan2(-d.y) + lean;
    [(f / 1.45).clamp(0.0, 1.0), lean]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// On its way to the spot.
    Going,
    /// Easing in, or there.
    In,
    /// Getting up.
    Out,
}

impl SpotUse {
    /// How far into the posture it is now (0 standing … 1 in it).
    pub fn weight(&self, t: f64) -> f32 {
        let k = ((t - self.since) as f32 / SETTLE_SECS).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        match self.stage {
            Stage::Going => 0.0,
            Stage::In => k,
            Stage::Out => 1.0 - k,
        }
    }
}

/// A posture's tilt (degrees: back, turned about its own length, onto its
/// right side) as a turn after the body's yaw.
pub fn tilt_of(d: &PostureDef) -> Quat {
    let [b, t, s] = d.tilt;
    Quat::from_rotation_x(-b.to_radians()) * Quat::from_rotation_y(t.to_radians()) * Quat::from_rotation_z(-s.to_radians())
}

/// Where a body's feet go, its yaw and its tilt, held at `p` (a spot's
/// surface) facing `yaw`: its middle over the place, its lift above it.
pub fn posed(p: Vec3, yaw: f32, d: &PostureDef, height: f32, ratio: f32) -> (Vec3, Quat) {
    let lay = tilt_of(d);
    let mid = Quat::from_rotation_y(yaw) * (lay * Vec3::Y * height * 0.5);
    let feet = Vec3::new(p.x - mid.x, p.y + d.lift * ratio, p.z - mid.z);
    // Lying, the middle (not the feet) sits over the place.
    (if d.tilt == [0.0; 3] { Vec3::new(p.x, feet.y, p.z) } else { feet }, lay)
}

impl Sim {
    /// The spots on a thing or placed shape, where they are now.
    pub fn sites_on(&self, on: SpotOn) -> Vec<Site> {
        let Some((g, ty, name)) = self.spot_shape(on) else { return Vec::new() };
        let mut out = Vec::new();
        for (i, a) in ty.ct.meta.anchors.iter().enumerate() {
            let Some(spot) = Spot::of(a) else { continue };
            out.push(self.site(on, i as u8, spot, a, &g, &ty, &name));
        }
        out
    }

    /// One spot by reference.
    pub fn site_of(&self, r: &SpotRef) -> Option<Site> {
        let (g, ty, name) = self.spot_shape(r.on)?;
        let a = ty.ct.meta.anchors.get(r.anchor as usize)?;
        let spot = Spot::of(a)?;
        Some(self.site(r.on, r.anchor, spot, a, &g, &ty, &name))
    }

    fn site(&self, on: SpotOn, anchor: u8, spot: Spot, a: &Anchor, g: &GpuInst, ty: &TypeEntry, name: &str) -> Site {
        let s = g.pos_scale[3];
        let local = Vec3::from_array(a.at) + Vec3::Y * self.spot_top(ty, anchor, &spot, a);
        let at = g.from_local(local);
        let ahead = g.from_local(local + Vec3::from_array(a.out())) - at;
        let yaw = ahead.x.atan2(ahead.z);
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let reach = spot.reach.map(|r| g.from_local(r));
        Site { on, anchor, size: [spot.size[0] * s, spot.size[1] * s], spot, at, yaw, right, reach, name: name.to_string() }
    }

    /// A thing's or placed shape's frame, type and name.
    fn spot_shape(&self, on: SpotOn) -> Option<(GpuInst, Arc<TypeEntry>, String)> {
        match on {
            SpotOn::Thing(id) => {
                let t = self.things.get(id)?;
                let ty = self.snap.type_of(t.type_id)?.clone();
                Some((thing_inst(t, &ty, [0.0; 4]), ty, self.thing_name(id)))
            }
            SpotOn::Instance(i) => {
                if let Some(id) = self.things.by_instance.get(&i) {
                    return self.spot_shape(SpotOn::Thing(*id));
                }
                let p = self.snap.instances.iter().find(|p| p.id == i)?;
                let ty = self.snap.type_of(p.type_id)?.clone();
                let name = ty.ct.meta.name.replace('_', " ");
                Some((p.gpu(&ty, 1.0), ty, name))
            }
            SpotOn::Ground => None,
        }
    }

    /// How far above its anchor a spot's surface really is (local): a
    /// mattress or a seat is found under the point, so a bed whose anchor
    /// sits in the middle of its mattress is still lain on, not in.
    fn spot_top(&self, ty: &TypeEntry, anchor: u8, spot: &Spot, a: &Anchor) -> f32 {
        if !matches!(spot.posture.as_str(), "lie" | "lie_side" | "sit" | "perch") {
            return 0.0;
        }
        let key = (ty.id, anchor);
        if let Some(v) = self.spot_tops.lock().get(&key) {
            return *v;
        }
        let k = crate::lang::probe::default_k(0.37);
        let at = Vec3::from_array(a.at);
        // Down from a little over it to the first surface.
        let mut y = at.y + 0.6;
        let mut top = 0.0;
        for _ in 0..64 {
            let d = ty.ct.sdf([at.x, y, at.z], &k);
            if !d.is_finite() || y < at.y - 0.6 {
                break;
            }
            if d < 0.004 {
                top = if y > at.y + 0.59 { 0.0 } else { y - at.y };
                break;
            }
            y -= (d * 0.9).max(0.004);
        }
        self.spot_tops.lock().insert(key, top);
        top
    }

    /// Every spot near `p` (within `r` m), on placed shapes and live things.
    pub fn sites_near(&self, p: Vec3, r: f32) -> Vec<Site> {
        let mut out = Vec::new();
        for (inst, at) in &self.spot_insts {
            if (*at - p).length() > r + 4.0 || self.things.by_instance.contains_key(inst) {
                continue;
            }
            out.extend(self.sites_on(SpotOn::Instance(*inst)));
        }
        for t in self.things.live() {
            if (t.pos - p).length() > r + 4.0 || t.holder.is_some() || t.worn.is_some() {
                continue;
            }
            let Some(ty) = self.snap.type_of(t.type_id) else { continue };
            if ty.ct.meta.drive.is_some() || !ty.ct.meta.anchors.iter().any(|a| Spot::of(a).is_some()) {
                continue;
            }
            out.extend(self.sites_on(SpotOn::Thing(t.id)));
        }
        out.retain(|s| (s.at - p).length() <= r);
        out
    }

    /// Who is at a spot, on their way to it, or keeping it, by place.
    fn at_site(&self, on: SpotOn, anchor: u8) -> Vec<(ActorId, u8)> {
        if on == SpotOn::Ground {
            return Vec::new();
        }
        let mut out: Vec<(ActorId, u8)> = self
            .actor_ids()
            .into_iter()
            .filter_map(|a| {
                let s = self.actor(a)?.spot.as_ref()?;
                (s.at.on == on && s.at.anchor == anchor).then_some((a, s.at.place))
            })
            .collect();
        for (a, (r, until)) in &self.spot_claims {
            if r.on == on && r.anchor == anchor && *until > self.t && !out.iter().any(|(b, _)| b == a) && self.actor(*a).is_some_and(|x| x.spot.is_none()) {
                out.push((*a, r.place));
            }
        }
        out
    }

    /// A free place at a spot for `who`: one nobody has taken, and in a bed
    /// only beside someone they are fond of (a couple shares, strangers don't).
    pub fn free_place(&self, who: ActorId, site: &Site) -> Option<u8> {
        let there = self.at_site(site.on, site.anchor);
        if let Some((_, p)) = there.iter().find(|(a, _)| *a == who) {
            return Some(*p);
        }
        if there.len() >= site.spot.places as usize {
            return None;
        }
        if site.spot.lies() && there.iter().any(|(a, _)| self.social.affection(who, *a) < SHARE_BED || self.social.affection(*a, who) < SHARE_BED) {
            return None;
        }
        (0..site.spot.places).find(|i| !there.iter().any(|(_, p)| p == i))
    }

    /// Whether a body fits a spot: lying, its length on the bed (a cat's
    /// basket is no bed for a man); otherwise any.
    fn fits(&self, who: ActorId, site: &Site) -> bool {
        let Some(a) = self.actor(who) else { return false };
        if !site.spot.lies() {
            return true;
        }
        let long = if a.dims.arms { a.dims.height } else { (a.dims.radius * 2.4).max(a.dims.height * 0.9) };
        site.size[1] >= long * 0.75 && site.size[0] / site.spot.places as f32 >= a.dims.radius * 1.1
    }

    /// The best free spot for a use near `p`: the nearest that fits,
    /// beds by how well they fit (a dog takes its basket, not the bed).
    pub fn spot_for(&self, who: ActorId, uses: &[&str], p: Vec3, r: f32) -> Option<(Site, u8)> {
        let body = self.actor(who).map(|a| a.dims.height).unwrap_or(1.75);
        self.sites_near(p, r)
            .into_iter()
            .filter(|s| uses.contains(&s.spot.uses.as_str()) && self.fits(who, s))
            .filter_map(|s| self.free_place(who, &s).map(|i| (s, i)))
            .min_by(|(a, _), (b, _)| {
                let score = |s: &Site| (s.at - p).length() + if s.spot.lies() { (s.size[1] - body).abs() * 4.0 } else { 0.0 };
                score(a).total_cmp(&score(b))
            })
    }

    /// The body an actor lives in.
    fn body_meta(&self, who: ActorId) -> Body {
        let ty = match who {
            ActorId::Npc(c) => self.cast.get(c).and_then(|n| self.snap.type_of(n.body_ty)),
            _ => self.own_body_type(),
        };
        ty.or_else(|| self.snap.figure_type.and_then(|f| self.snap.type_of(f))).and_then(|t| t.ct.meta.body.clone()).unwrap_or_default()
    }

    /// Take place `place` at a spot: step to it (or say how far it is to
    /// walk), then ease into the posture. `until`: game time it ends (0:
    /// until moved off).
    pub fn take_spot(&mut self, who: ActorId, site: &Site, place: u8, until: f64) -> Result<Outcome, ActErr> {
        let name = self.actor_name(who);
        let me = self.actor(who).cloned().ok_or(ActErr::Fail("no such actor".into()))?;
        if me.riding.is_some() || me.aboard.is_some() || me.carried_by.is_some() {
            return fail(format!("{name} is already sitting"));
        }
        if !self.fits(who, site) {
            return fail(format!("{name} doesn't fit on the {}", site.name));
        }
        let stand = self.stand_point(who, site, place, me.pos, me.dims.radius);
        let d = Vec3::new(stand.x - me.pos.x, 0.0, stand.z - me.pos.z).length();
        if d > STEP_IN || (stand.y - me.pos.y).abs() > 1.2 {
            return Err(ActErr::TooFar { at: stand, dist: d });
        }
        let body = self.body_meta(who);
        let def = body.posture(&site.spot.posture);
        let t = self.t;
        let use_ = SpotUse {
            at: SpotRef { on: site.on, anchor: site.anchor, place },
            posture: site.spot.posture.clone(),
            uses: site.spot.uses.clone(),
            def,
            stand: stand.to_array(),
            ground: None,
            stage: if d > NEAR { Stage::Going } else { Stage::In },
            since: t,
            until,
            aim: None,
            sleep: false,
        };
        if let Some(a) = self.actor_mut(who) {
            a.spot = Some(Box::new(use_));
            a.task = None;
            a.crouching = false;
        }
        self.spot_claims.remove(&who);
        // In a house (a bed built into it), on a bed.
        let big = self.spot_shape(site.on).is_some_and(|(g, _, _)| g.radius() > 2.5);
        let verb = match (site.spot.posture.as_str(), big) {
            ("lie" | "lie_side", true) => "lies down in",
            ("lie" | "lie_side", false) => "lies down on",
            ("sit" | "perch", true) => "sits down in",
            ("sit" | "perch", false) => "sits down on",
            ("kneel", _) => "kneels at",
            ("lean", _) => "leans on",
            _ => "stands at",
        };
        let subject = match site.on {
            SpotOn::Thing(id) => Some(format!("thing:{id}")),
            SpotOn::Instance(i) => Some(format!("instance:{i}")),
            SpotOn::Ground => None,
        };
        let msg = format!("{name} {verb} the {}", site.name);
        let kind = if site.spot.posture == "sit" { "sat" } else { "took_spot" };
        self.event(kind, Some(who), subject, msg.clone(), Some(site.at), json!({ "posture": site.spot.posture, "use": site.spot.uses, "place": place }));
        self.note_near(site.at, 15.0, Note::seen(format!("{}.", super::physics::cap(&msg)), who == ActorId::Player));
        let hint = if who.is_traveler() { " (e to get up)" } else { "" };
        Ok(Outcome::ok(format!("{msg}{hint}")))
    }

    /// Go to sleep at the spot it is taking (asleep once it lies there),
    /// lying there as the body sleeps (curled on its side, not laid out).
    pub fn sleep_at_spot(&mut self, who: ActorId) {
        let asleep = self.body_meta(who).posture("sleep");
        if let Some(a) = self.actor_mut(who) {
            if let Some(s) = a.spot.as_mut() {
                s.sleep = true;
                if s.posture.starts_with("lie") {
                    s.def = asleep;
                }
                a.asleep = s.stage == Stage::In;
            }
        }
    }

    /// Up (or down) to a bed right over or under where it stands, on
    /// another floor of the house it walked into but whose stairs it
    /// didn't find: it takes the stairs. Whether it is there now.
    pub(super) fn up_to(&mut self, who: ActorId, site: &Site, place: u8) -> bool {
        let Some(me) = self.actor(who).cloned() else { return false };
        let stand = self.stand_point(who, site, place, me.pos, me.dims.radius);
        let flat = Vec3::new(stand.x - me.pos.x, 0.0, stand.z - me.pos.z).length();
        let rise = (stand.y - me.pos.y).abs();
        if flat > STEP_IN || rise <= 1.2 || rise > 8.0 {
            return rise <= 1.2 && flat <= STEP_IN;
        }
        if let Some(a) = self.actor_mut(who) {
            a.pos = stand;
            a.vy = 0.0;
        }
        true
    }

    /// Lie down where it stands, on the bare ground, the way it faces.
    pub fn lie_here(&mut self, who: ActorId) {
        let Some(a) = self.actor(who).cloned() else { return };
        if a.spot.is_some() || a.carried() {
            return;
        }
        let def = self.body_meta(who).posture("sleep");
        let use_ = SpotUse {
            at: SpotRef { on: SpotOn::Ground, anchor: 0, place: 0 },
            posture: "lie".into(),
            uses: "sleep".into(),
            def,
            stand: a.pos.to_array(),
            ground: Some([a.pos.x, a.pos.y, a.pos.z, a.yaw]),
            stage: Stage::In,
            since: self.t,
            until: 0.0,
            aim: None,
            sleep: true,
        };
        if let Some(a) = self.actor_mut(who) {
            a.spot = Some(Box::new(use_));
        }
    }

    /// Where a body stands to get into a spot: beside it on the floor, on a
    /// side with room to stand (a bed against a wall is got into from its
    /// open side or its foot).
    fn stand_point(&mut self, who: ActorId, site: &Site, place: u8, from: Vec3, radius: f32) -> Vec3 {
        let first = site.stand(place, from, radius);
        if site.spot.posture == "stand" {
            return first;
        }
        let p = site.place(place);
        let (fwd, right) = (site.fwd(), site.right);
        let along = site.size[1] * 0.5 + radius + 0.15;
        let across = site.size[0] / site.spot.places as f32 * 0.5 + radius + 0.15;
        let mut tries = vec![first];
        if site.spot.lies() {
            tries.extend([p * 2.0 - first, p + fwd * along, p - fwd * along]);
            tries[1].y = first.y;
        } else {
            tries.extend([p + right * across, p - right * across]);
        }
        let solids = self.solids_near(p, 4.0);
        let obs = crate::world::collide::Obstacles { solids: &solids, bodies: &[] };
        let mut cap = self.capsule(who);
        cap.height = cap.height.min(1.2);
        let terrain = &self.snap.terrain;
        let floor = |q: Vec3| {
            let f = crate::world::collide::support_under(terrain, &solids, q, radius, site.at.y + 0.3);
            Vec3::new(q.x, f.max(site.at.y - 1.5), q.z)
        };
        tries.iter().map(|q| floor(*q)).find(|q| obs.dist_body(q.x, q.z, q.y, cap) >= cap.radius * 0.8).unwrap_or_else(|| floor(first))
    }

    /// Get up from a spot (eased back to where it stood).
    pub fn leave_spot(&mut self, who: ActorId) -> Result<Outcome, ActErr> {
        let name = self.actor_name(who);
        let t = self.t;
        let Some(s) = self.actor(who).and_then(|a| a.spot.clone()) else { return fail(format!("{name} isn't sitting or lying anywhere")) };
        let w = s.weight(t);
        let site = self.site_of(&s.at).map(|x| x.name).unwrap_or_else(|| "ground".into());
        if let Some(a) = self.actor_mut(who) {
            match s.stage {
                // Not there yet: just doesn't go.
                Stage::Going => a.spot = None,
                Stage::In => {
                    if let Some(x) = a.spot.as_mut() {
                        x.stage = Stage::Out;
                        // From as far in as it got.
                        x.since = t - ((1.0 - w) * SETTLE_SECS) as f64;
                    }
                }
                Stage::Out => {}
            }
            a.asleep = false;
        }
        let msg = format!("{name} gets up from the {site}");
        let at = self.actor(who).map(|a| a.pos);
        self.event("got_up", Some(who), None, msg.clone(), at, json!({}));
        Ok(Outcome::ok(msg))
    }

    /// Bodies at spots: walking the last steps to them, easing in and out,
    /// held in place while there (a bench carried off takes its sitter
    /// up; a spot gone, they stand).
    pub(super) fn update_spots(&mut self, dt: f32) {
        let t = self.t;
        let users: Vec<(ActorId, SpotUse)> = self.actor_ids().into_iter().filter_map(|a| self.actor(a).and_then(|x| x.spot.as_deref().cloned()).map(|s| (a, s))).collect();
        for (who, s) in users {
            let (place, yaw, reach) = match s.ground {
                Some(g) => (Vec3::new(g[0], g[1], g[2]), g[3], None),
                None => match self.site_of(&s.at) {
                    Some(site) => (site.place(s.at.place), site.yaw, site.reach),
                    None => {
                        self.unseat(who, &s);
                        continue;
                    }
                },
            };
            let stand = Vec3::from_array(s.stand);
            match s.stage {
                Stage::Going => {
                    let me = self.actor(who).map(|a| a.pos).unwrap_or(stand);
                    let flat = Vec3::new(stand.x - me.x, 0.0, stand.z - me.z);
                    if flat.length() <= NEAR {
                        if let Some(a) = self.actor_mut(who) {
                            a.asleep |= s.sleep;
                            if let Some(x) = a.spot.as_mut() {
                                x.stage = Stage::In;
                                x.since = t;
                                x.stand = me.to_array();
                            }
                        }
                    } else if !self.step_toward(who, stand, super::actor::NPC_WALK, dt) && t - s.since > 3.0 || t - s.since > GOING_FOR {
                        // Stuck short of it: from close by (a sleeper from as
                        // near as it would step in from), in anyway; else not.
                        let close = flat.length() < if s.sleep { STEP_IN } else { 1.3 };
                        if let Some(a) = self.actor_mut(who) {
                            if close {
                                a.asleep |= s.sleep;
                                if let Some(x) = a.spot.as_mut() {
                                    x.stage = Stage::In;
                                    x.since = t;
                                    x.stand = me.to_array();
                                }
                            } else {
                                a.spot = None;
                            }
                        }
                        // A sleeper who can't get to the bed sleeps where they are.
                        if !close && s.sleep {
                            self.lie_here(who);
                            if let Some(a) = self.actor_mut(who) {
                                a.asleep = true;
                            }
                        }
                    }
                    continue;
                }
                Stage::In => {
                    let woke = s.sleep && self.actor(who).is_some_and(|a| !a.asleep) && s.weight(t) >= 1.0;
                    if (s.until > 0.0 && t >= s.until) || woke {
                        let _ = self.leave_spot(who);
                    }
                }
                Stage::Out if s.weight(t) <= 0.0 => {
                    self.unseat(who, &s);
                    continue;
                }
                Stage::Out => {}
            }
            let Some(a) = self.actor(who) else { continue };
            let (height, ratio) = (a.dims.height, a.dims.ratio);
            let (feet, lay) = posed(place, yaw, &s.def, height, ratio);
            let w = s.weight(t);
            // Turned to face the way the spot does as it eases in.
            let from_yaw = match s.stage {
                Stage::Out => yaw,
                _ => a.yaw,
            };
            let mut dy = (yaw - from_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            if s.stage == Stage::In {
                dy *= (dt / (SETTLE_SECS * 0.5)).min(1.0);
            }
            let mut going = false;
            if let Some(a) = self.actor_mut(who) {
                a.pos = stand.lerp(feet, w);
                if s.stage == Stage::In {
                    a.yaw = from_yaw + dy;
                }
                a.lay = Quat::IDENTITY.slerp(lay, w);
                a.vy = 0.0;
                a.grounded = true;
                a.moved = 0.0;
                a.support = None;
                // Hands to where the spot says they go.
                let aim = reach.filter(|_| s.stage == Stage::In).map(|r| {
                    let d = r - a.pos;
                    aim_at(Vec3::new(d.dot(a.right()), d.y, d.dot(a.forward())), a.dims.height)
                });
                if let Some(x) = a.spot.as_mut() {
                    x.aim = aim;
                }
                // Waiting (resting a while) is done sitting; going anywhere gets them up.
                going = matches!(a.task, Some(super::actor::Task::Goto { .. } | super::actor::Task::Move { .. } | super::actor::Task::Follow { .. }));
            }
            if going && s.stage == Stage::In {
                let _ = self.leave_spot(who);
            }
            // At work there: the action of its use, over and over (stirring
            // at a stove, praying at an altar), when there is one.
            if s.stage == Stage::In && w >= 1.0 && s.ground.is_none() {
                let idle = self.actor(who).is_some_and(|a| a.gesture.is_none() && !a.asleep);
                if let Some(k) = idle.then(|| super::actor::GestureKind::parse(&s.uses)).flatten().filter(|k| !matches!(k, super::actor::GestureKind::Sit)) {
                    let t0 = self.t;
                    if let Some(a) = self.actor_mut(who) {
                        a.gesture = Some(super::actor::GestureRun { kind: k, with: None, t0, dur: k.duration() });
                    }
                }
            }
        }
    }

    /// Off a spot, on its feet where it stood.
    fn unseat(&mut self, who: ActorId, s: &SpotUse) {
        if let Some(a) = self.actor_mut(who) {
            a.spot = None;
            a.lay = Quat::IDENTITY;
            if s.stage != Stage::Going {
                a.pos = Vec3::from_array(s.stand);
            }
        }
    }

    /// Use the spots on what someone points at with e (or a plan's "use"):
    /// the free one nearest `at` (where they point; else nearest them),
    /// within reach of that spot itself and not through a wall.
    pub fn use_spot(&mut self, who: ActorId, target: &Target, at: Option<Vec3>, until: f64) -> Option<Result<Outcome, ActErr>> {
        let on = match target {
            Target::Thing(id) => SpotOn::Thing(*id),
            Target::Instance(i) => match self.things.by_instance.get(i) {
                Some(id) => SpotOn::Thing(*id),
                None => SpotOn::Instance(*i),
            },
            _ => return None,
        };
        let sites = self.sites_on(on);
        if sites.is_empty() {
            return None;
        }
        let name = self.actor_name(who);
        let me = self.actor(who).cloned()?;
        if let Some(s) = &me.spot {
            if s.at.on == on {
                return Some(self.leave_spot(who));
            }
        }
        let chest = me.pos + Vec3::Y * me.dims.height * 0.6;
        let aim = at.unwrap_or(me.pos);
        let mut free: Vec<(Site, u8, Vec3)> = sites.into_iter().filter_map(|s| self.free_place(who, &s).map(|i| (s.clone(), i, s.place(i)))).collect();
        if free.is_empty() {
            return Some(fail(format!("there's no room on the {}", self.spot_shape(on).map(|x| x.2).unwrap_or_default())));
        }
        free.sort_by(|a, b| (a.2 - aim).length().total_cmp(&(b.2 - aim).length()));
        let reach = self.reach_of(who) + 0.4;
        // The traveler takes the one they point at, if they can get to it;
        // characters walk to it.
        if who.is_traveler() {
            let near = free.iter().find(|(_, _, p)| (*p - chest).length() <= reach + 0.6 && self.clear_to(on, chest, *p));
            return Some(match near {
                Some((s, i, _)) => {
                    let (s, i) = (s.clone(), *i);
                    self.take_spot(who, &s, i, until)
                }
                None => fail(format!("{name} can't get to the {} from here", free[0].0.name)),
            });
        }
        let (s, i, _) = free.swap_remove(0);
        Some(self.take_spot(who, &s, i, until))
    }

    /// Nothing of the shape stands between `a` and `b` (a wall between the
    /// traveler and a stool inside).
    fn clear_to(&self, on: SpotOn, a: Vec3, b: Vec3) -> bool {
        let Some((g, ty, _)) = self.spot_shape(on) else { return true };
        let len = (b - a).length();
        let n = ((len / 0.08).ceil() as usize).clamp(4, 48);
        // The last stretch is the spot itself (a seat's own top).
        (1..n).map(|i| a.lerp(b, i as f32 / n as f32)).filter(|p| (*p - b).length() > 0.3).all(|p| g.sdf(&ty.ct, p) > 0.0)
    }

    /// Whether a thing or placed shape has spots to use (not a vehicle's seats).
    pub fn has_spots(&self, t: &Target) -> bool {
        self.target_shape(t).is_some_and(|(_, ty, _)| ty.ct.meta.drive.is_none() && ty.ct.meta.anchors.iter().any(|a| Spot::of(a).is_some()))
    }

    /// Where the hands go at the spot `who` is at, if it says.
    pub fn spot_reach(&self, who: ActorId) -> Option<Vec3> {
        let s = self.actor(who)?.spot.as_ref()?;
        if s.stage == Stage::Going {
            return None;
        }
        self.site_of(&s.at)?.reach
    }

    /// A place to sleep for a character: a bed (or whatever their body
    /// sleeps in) in or by their home, free for them.
    pub fn bed_for(&self, cid: i64) -> Option<(Site, u8)> {
        let home = self.cast.get(cid)?.def.home;
        let me = ActorId::Npc(cid);
        // Their own house's beds first; by a stable choice among those free.
        let room = self.room_at(home + Vec3::Y * 0.5).or_else(|| self.rooms.iter().position(|r| (r.g.pos() - home).length() < r.half.x.max(r.half.z) * r.g.pos_scale[3] + 6.0));
        let near = self.sites_near(home, 14.0);
        let mut beds: Vec<(Site, u8)> = near.into_iter().filter(|s| s.spot.uses == "sleep" && self.fits(me, s)).filter_map(|s| self.free_place(me, &s).map(|i| (s, i))).collect();
        if beds.is_empty() {
            return None;
        }
        let body = self.actor(me).map(|a| a.dims.height).unwrap_or(1.75);
        let in_room = |s: &Site| room.is_some_and(|r| self.rooms.get(r).is_some_and(|r| r.holds(s.at + Vec3::Y * 0.3)));
        beds.sort_by(|(a, _), (b, _)| {
            let score = |s: &Site| (!in_room(s)) as u8 as f32 * 20.0 + (s.size[1] - body).abs() * 4.0 + (s.at - home).length() * 0.2;
            score(a).total_cmp(&score(b))
        });
        // Someone already in it they are fond of: beside them.
        if let Some(i) = beds.iter().position(|(s, _)| !self.at_site(s.on, s.anchor).is_empty()) {
            return Some(beds.swap_remove(i));
        }
        Some(beds.swap_remove(0))
    }

    /// A bed for everyone in their own home: where a home holds no free bed
    /// for one who lives in it, a plain bed goes on a clear stretch of its
    /// ground floor, along a wall and away from its doors and stairs (once:
    /// it stays). People only (sapient, with hands), not animals.
    pub fn furnish_beds(&mut self) {
        if self.mirror.on {
            return;
        }
        let Some(bed) = self.snap.scene.types.values().find(|t| t.name() == "bed" && t.ct.meta.tags.iter().any(|g| g == "builtin")).map(|t| t.id) else { return };
        let todo: Vec<i64> = self.cast.npcs.iter().filter(|n| !n.bed_checked && !n.dead && n.a.dims.human_arms && n.species.mind == crate::world::species::Mind::Sapient).map(|n| n.def.id).collect();
        for cid in todo {
            if let Some(n) = self.cast.get_mut(cid) {
                n.bed_checked = true;
            }
            if self.bed_for(cid).is_some() {
                continue;
            }
            let Some(home) = self.cast.get(cid).map(|n| n.def.home) else { continue };
            let flat = |a: Vec3, b: Vec3| Vec3::new(a.x - b.x, 0.0, a.z - b.z).length();
            // A dwelling: called or tagged one, or already with a bed.
            let dwelling = |r: &super::rooms::Room| {
                self.snap.type_of(r.g.info[0]).is_some_and(|t| {
                    let words = format!("{} {}", t.name(), t.ct.meta.tags.join(" ")).to_lowercase();
                    !r.beds.is_empty() || ["house", "home", "cottage", "hut", "cabin", "cell", "dwelling", "lodge", "hall", "inn", "tent", "yurt", "hovel", "farmhouse", "manor", "longhouse"].iter().any(|w| words.contains(w))
                })
            };
            let room = self.room_at(home + Vec3::Y * 0.5).filter(|r| self.rooms.get(*r).is_some_and(dwelling)).or_else(|| {
                self.rooms.iter().enumerate().filter(|(_, r)| dwelling(r) && flat(r.g.pos(), home) < r.half.x.max(r.half.z) * r.g.pos_scale[3] + 6.0).min_by(|a, b| flat(a.1.g.pos(), home).total_cmp(&flat(b.1.g.pos(), home))).map(|(i, _)| i)
            });
            let Some((p, yaw)) = room.and_then(|r| self.bed_room(r)) else { continue };
            let made_by = self.cast.get(cid).map(|n| n.name().to_string());
            let origin = super::things::Origin { made_by, ..Default::default() };
            if let Some(id) = self.spawn_thing(bed, p, yaw, 1.0, origin, true) {
                if let Some(t) = self.things.get_mut(id) {
                    t.asleep = true;
                    t.dirty = true;
                }
            }
        }
    }

    /// Where a bed (2.1 × 1 m) fits on room `r`'s ground floor: clear of
    /// walls and things, the floor level under all of it, not before a
    /// door or a stair; the one most snug against a wall.
    fn bed_room(&mut self, r: usize) -> Option<(Vec3, f32)> {
        let room = self.rooms.get(r)?;
        let g = room.g;
        let (c, s, sc) = (g.rot[0], g.rot[1], g.pos_scale[3]);
        let to_world = |l: Vec3| g.pos() + Vec3::new(c * l.x + s * l.z, l.y, -s * l.x + c * l.z) * sc;
        let floor = room.doors.iter().map(|d| d.1.y).fold(f32::MAX, f32::min);
        let floor = if floor < f32::MAX { floor } else { to_world(Vec3::Y * room.bottom).y };
        let keep_clear: Vec<Vec3> = room.doors.iter().map(|d| d.1).chain(room.stairs.iter().flat_map(|s| [s.0, s.1])).collect();
        let (hx, hz) = (room.half.x * 0.92, room.half.z * 0.92);
        let solids = self.solids_near(g.pos(), room.half.x.max(room.half.z) * sc + 3.0);
        let terrain = self.snap.terrain.clone();
        let clear = |p: Vec3| solids.iter().map(|s| s.sdf(p)).fold(f32::MAX, f32::min);
        let level = |p: Vec3| (crate::world::collide::support_under(&terrain, &solids, Vec3::new(p.x, floor + 0.4, p.z), 0.1, floor + 0.4) - floor).abs() < 0.12;
        let room_yaw = s.atan2(c);
        let mut best: Option<(f32, Vec3, f32)> = None;
        let step = 0.3 / sc;
        for turn in [0.0f32, 1.0] {
            let yaw = room_yaw + turn * std::f32::consts::FRAC_PI_2;
            let u = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            let v = Vec3::new(u.z, 0.0, -u.x);
            let mut lx = -hx;
            while lx <= hx {
                let mut lz = -hz;
                while lz <= hz {
                    let mid = to_world(Vec3::new(lx, 0.0, lz)).with_y(floor);
                    lz += step;
                    // The whole bed a metre clear of doors and stairs.
                    let near_way = |k: &Vec3| {
                        let d = (*k - mid).with_y(0.0);
                        let along = d.dot(u).clamp(-1.05, 1.05);
                        let across = d.dot(v).clamp(-0.5, 0.5);
                        (d - u * along - v * across).length() < 1.0
                    };
                    if keep_clear.iter().any(near_way) {
                        continue;
                    }
                    let fits = [-1.05f32, -0.5, 0.0, 0.5, 1.05].iter().all(|a| {
                        [-0.5f32, 0.0, 0.5].iter().all(|b| {
                            let q = mid + u * *a + v * *b;
                            level(q) && clear(q + Vec3::Y * 0.25) > 0.05 && clear(q + Vec3::Y * 0.65) > 0.05
                        })
                    });
                    // All of it under the roof.
                    let roofed = |q: Vec3| (4..24).any(|i| clear(q + Vec3::Y * (0.25 * i as f32)) < 0.05);
                    if !fits || ![-1.0f32, 1.0].iter().all(|a| [-0.45f32, 0.45].iter().all(|b| roofed(mid + u * *a + v * *b))) {
                        continue;
                    }
                    // Snug: its head and one side to a wall.
                    let head = clear(mid - u * 1.1 + Vec3::Y * 0.5);
                    let side = clear(mid + v * 0.55 + Vec3::Y * 0.5).min(clear(mid - v * 0.55 + Vec3::Y * 0.5));
                    let score = head + side;
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, mid, yaw));
                    }
                }
                lx += step;
            }
        }
        best.map(|(_, p, yaw)| (p + Vec3::Y * 0.33, yaw))
    }

    /// Keep a place for `who` while they make their way to it (a bed for
    /// the night), so nobody else heads for it.
    pub fn claim_spot(&mut self, who: ActorId, site: &Site, place: u8, secs: f64) {
        let until = self.t + secs;
        self.spot_claims.retain(|_, (_, u)| *u > until - secs);
        self.spot_claims.insert(who, (SpotRef { on: site.on, anchor: site.anchor, place }, until));
    }
}

/// The placed shapes of a world version that have spots, and where they stand.
pub fn insts_with_spots(snap: &crate::world::WorldSnapshot) -> Vec<(i64, Vec3)> {
    snap.instances
        .iter()
        .filter(|p| snap.type_of(p.type_id).is_some_and(|ty| ty.ct.meta.drive.is_none() && ty.ct.meta.anchors.iter().any(|a| Spot::of(a).is_some())))
        .map(|p| (p.id, p.pos))
        .collect()
}
