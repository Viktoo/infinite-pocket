//! Insides: placed shapes with doorways (from their anchors) are places a
//! body can be in. Walking between inside and out goes through a doorway,
//! between floors by the stairs; a shut door on the way is opened by anyone
//! who can work it. Nothing here knows what a house is: a cave with a
//! doorway, a tree-house with a ladder and a burrow are the same.

use super::{ActorId, Sim};
use crate::render::GpuInst;
use crate::world::WorldSnapshot;
use glam::Vec3;

/// One enterable shape.
#[derive(Clone, Debug)]
pub struct Room {
    pub g: GpuInst,
    /// Local half-extents (its bounds).
    pub half: Vec3,
    /// Its lowest and highest solid (local): over its roof is outside.
    pub bottom: f32,
    pub top: f32,
    /// Each doorway: a step outside it, and a step inside.
    pub doors: Vec<(Vec3, Vec3)>,
    /// Each stair or ladder: foot and top.
    pub stairs: Vec<(Vec3, Vec3)>,
    pub beds: Vec<Vec3>,
    pub seats: Vec<Vec3>,
    /// The air it holds inside (its building's `air`), for a world with little of its own.
    pub air: f32,
}

impl Room {
    /// Whether a point is inside it.
    pub fn holds(&self, p: Vec3) -> bool {
        let l = Vec3::from(self.g.to_local(p));
        l.x.abs() < self.half.x * 0.95 && l.z.abs() < self.half.z * 0.95 && l.y > self.bottom - 0.5 && l.y < self.top - 0.25
    }
}

/// The enterable shapes of a world version.
pub fn rooms_of(snap: &WorldSnapshot) -> Vec<Room> {
    let mut out = Vec::new();
    for p in &snap.instances {
        let Some(ty) = snap.type_of(p.type_id) else { continue };
        let anchors = &ty.ct.meta.anchors;
        if !anchors.iter().any(|a| a.kind == "door" || a.kind == "hatch") {
            continue;
        }
        let g = p.gpu(ty, 1.0);
        let s = p.scale.max(0.1);
        let pt = |v: [f32; 3]| g.from_local(Vec3::from_array(v));
        let half = Vec3::from_array(ty.ct.meta.bounds);
        let (bottom, top) = if ty.top > ty.bottom { (ty.bottom.max(-half.y), ty.top.min(half.y)) } else { (-half.y, half.y) };
        let mut r = Room { g, half, bottom, top, doors: vec![], stairs: vec![], beds: vec![], seats: vec![], air: ty.ct.meta.props.iter().find(|(k, _)| k == "air").map(|(_, v)| *v).unwrap_or(0.0) };
        for a in anchors {
            match a.kind.as_str() {
                "door" => {
                    let at = Vec3::from_array(a.at);
                    let out_dir = Vec3::from_array(a.out());
                    r.doors.push((g.from_local(at + out_dir * (1.0 / s)), g.from_local(at - out_dir * (1.0 / s))));
                }
                // A hatch: over it, and under it (on the ladder or stair below).
                "hatch" => r.doors.push((pt(a.at) + Vec3::Y * 0.3, pt(a.at) - Vec3::Y * 1.2)),
                "stairs" => {
                    if let Some(to) = a.to {
                        r.stairs.push((pt(a.at), pt(to)));
                    }
                }
                "bed" => r.beds.push(pt(a.at)),
                "seat" => r.seats.push(pt(a.at)),
                _ => {}
            }
        }
        out.push(r);
    }
    out
}

const NEAR: f32 = 0.7;

impl Sim {
    /// The room a point is in, if any.
    pub fn room_at(&self, p: Vec3) -> Option<usize> {
        self.rooms.iter().position(|r| r.holds(p))
    }

    /// Where to walk next on the way to `dest`: through a doorway in or out,
    /// up or down the stairs, or straight there.
    pub fn route(&self, who: ActorId, dest: Vec3) -> Vec3 {
        let Some(me) = self.actor(who).map(|a| a.pos) else { return dest };
        // Off the ground: by stairs, ladders and walkways first.
        let dest = self.level_route(who, me, dest).unwrap_or(dest);
        let here = self.room_at(me);
        let there = self.room_at(dest);
        // Out of a room first (by its doorway), then out of the ground;
        // within one room (a basement under it too), by its stairs.
        if here.is_none() {
            if let Some(p) = self.cave_route(me, dest) {
                return p;
            }
        }
        if self.rooms.is_empty() {
            return dest;
        }
        let flat = |a: Vec3, b: Vec3| Vec3::new(a.x - b.x, 0.0, a.z - b.z).length();
        // Between floors of one room: by the stairs.
        let by_stairs = |r: &Room, from: Vec3, to: Vec3| -> Option<Vec3> {
            let (foot, top) = r.stairs.iter().min_by(|a, b| flat(a.0, from).total_cmp(&flat(b.0, from)))?;
            // On the stair already: on along it.
            let on = {
                let (a, b) = (*foot, *top);
                let h = ((from - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                let c = a + (b - a) * h;
                h > 0.2 && h < 0.8 && (from.y - c.y).abs() < 0.5 && flat(from, c) < 0.7
            };
            if on {
                // To the end nearer the height it is going to, and off there.
                let end = if (to.y - foot.y).abs() < (to.y - top.y).abs() { *foot } else { *top };
                return (flat(from, end) > NEAR * 0.5 || (from.y - end.y).abs() > 0.3).then_some(end);
            }
            // To its near end first, unless already a step along it.
            if to.y > from.y + 1.2 {
                Some(if flat(from, *foot) > NEAR && from.y < foot.y + 0.15 { *foot } else { *top })
            } else if to.y < from.y - 1.2 {
                Some(if flat(from, *top) > NEAR && from.y > top.y - 0.15 { *top } else { *foot })
            } else {
                None
            }
        };
        match (here, there) {
            (Some(a), Some(b)) if a == b => by_stairs(&self.rooms[a], me, dest).unwrap_or(dest),
            (Some(a), _) => {
                let r = &self.rooms[a];
                let Some((out, inn)) = r.doors.iter().min_by(|x, y| flat(x.1, me).total_cmp(&flat(y.1, me))).copied() else { return dest };
                // Down to the doorway's floor first.
                if let Some(s) = by_stairs(r, me, inn) {
                    return s;
                }
                if flat(me, inn) > NEAR && flat(me, out) > flat(inn, out) { inn } else { out }
            }
            (None, Some(b)) => {
                let r = &self.rooms[b];
                let Some((out, inn)) = r.doors.iter().min_by(|x, y| flat(x.0, me).total_cmp(&flat(y.0, me))).copied() else { return dest };
                if flat(me, out) > NEAR && flat(me, inn) > flat(out, inn) { out } else { inn }
            }
            (None, None) => dest,
        }
    }

    /// Into or out of a cave: by its mouth and along its way in (its first
    /// part), as through a doorway. None when neither end is in one, or once
    /// past its mouth (a room inside it is found by its doorway).
    fn cave_route(&self, me: Vec3, dest: Vec3) -> Option<Vec3> {
        let t = &self.snap.terrain;
        let caves: Vec<crate::ground::Cave> = {
            let g = t.carve.read();
            let mut v: Vec<crate::ground::Cave> = g.ground.caves_at(me.x, me.z).cloned().collect();
            v.extend(g.ground.caves_at(dest.x, dest.z).filter(|c| !v.contains(c)).cloned().collect::<Vec<_>>());
            v
        };
        if caves.is_empty() {
            return None;
        }
        let flat = |a: Vec3, b: Vec3| Vec3::new(a.x - b.x, 0.0, a.z - b.z).length();
        let inside = |c: &crate::ground::Cave, p: Vec3| c.dist(p + Vec3::Y * 0.4) < 0.0 && p.y < t.height(p.x, p.z) - 0.3;
        for c in &caves {
            let (a, b) = (inside(c, me), inside(c, dest));
            if a == b {
                continue;
            }
            let mouth = Vec3::from_array(c.mouth);
            let way = c.parts.first().map(|q| Vec3::from_array(q.b)).unwrap_or(mouth);
            return if b {
                // Going in: to the mouth, then down the way in.
                (flat(me, mouth) > NEAR && flat(me, way) > flat(mouth, way)).then_some(mouth)
            } else {
                // Coming out: up the way in to the mouth.
                (flat(me, mouth) > NEAR).then_some(mouth)
            };
        }
        None
    }

    /// Whether a body of its full height would stand clear at `p` (room to stand up).
    pub fn room_to_stand(&mut self, who: ActorId, p: Vec3) -> bool {
        let Some(h) = self.actor(who).map(|a| a.dims.height) else { return true };
        let mut cap = self.capsule(who);
        cap.height = h;
        let solids = self.solids_near(p, cap.radius + h + 1.0);
        let obs = crate::world::collide::Obstacles { solids: &solids, bodies: &[] };
        obs.dist_body(p.x, p.z, p.y, cap) >= cap.radius * 0.9
    }

    /// Whether a crouched body would get through at `p` where a standing one can't.
    pub fn crouch_fits(&mut self, who: ActorId, p: Vec3) -> bool {
        let Some(h) = self.actor(who).map(|a| a.dims.height) else { return false };
        let mut cap = self.capsule(who);
        let solids = self.solids_near(p, cap.radius + h + 1.0);
        let obs = crate::world::collide::Obstacles { solids: &solids, bodies: &[] };
        cap.height = h;
        let standing = obs.dist_body(p.x, p.z, p.y, cap);
        cap.height = h * (1.0 - super::actor::Actor::CROUCH_DROP);
        let low = obs.dist_body(p.x, p.z, p.y, cap);
        standing < cap.radius && low >= cap.radius
    }
}
