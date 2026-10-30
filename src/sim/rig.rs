//! A humanoid rig: joint points (`ir::JOINTS`) solved each frame from what
//! a body is doing, which a rigged body's shape draws round (`joint(i)`).
//! Targets go in (the pelvis, hands, feet, where it looks, the roles every
//! gesture already plays), joints come out: two-bone IK per limb bending
//! the way limbs bend (knees forward, elbows back and down), never past
//! their limits, the spine bending through its segments, and the pelvis
//! shifted so the weight stays over the feet. Walking places the feet by a
//! cycle so they stay planted while the body goes over them. Every length
//! comes from the body's own rest pose: a tall elf and a stocky dwarf solve
//! with their own proportions. Nothing here knows any species.

use crate::lang::ir::*;
use glam::{Quat, Vec3};

pub type Joints = [Vec3; 22];

/// How far a body bends over at the waist to reach something low (radians).
pub const MAX_LEAN: f32 = 1.0;

/// The most a knee or an elbow bends (radians from straight).
pub const MAX_BEND: f32 = 150.0 * std::f32::consts::PI / 180.0;

/// A body's bones: its rest joints and the lengths between them.
#[derive(Clone, Debug)]
pub struct Bones {
    pub rest: Joints,
    pub thigh: f32,
    pub shin: f32,
    pub upper: f32,
    pub fore: f32,
    pub hand: f32,
    /// Its size against a person 1.75 m tall.
    pub k: f32,
}

impl Bones {
    pub fn of(rest: &[[f32; 3]; 22]) -> Bones {
        let r: Joints = rest.map(Vec3::from_array);
        let d = |a: usize, b: usize| (r[a] - r[b]).length().max(1e-3);
        let k = (r[J_HEAD].y / REST_JOINTS[J_HEAD][1]).max(0.05);
        Bones { rest: r, thigh: d(J_HIP + 1, J_KNEE + 1), shin: d(J_KNEE + 1, J_ANKLE + 1), upper: d(J_SHOULDER + 1, J_ELBOW + 1), fore: d(J_ELBOW + 1, J_WRIST + 1), hand: d(J_WRIST + 1, J_HAND + 1), k }
    }

    pub fn of_body(b: &Body) -> Bones {
        Bones::of(&rest_joints(b))
    }

    /// The legs' reach from hip to ankle.
    pub fn leg(&self) -> f32 {
        self.thigh + self.shin
    }

    pub fn arm(&self) -> f32 {
        self.upper + self.fore + self.hand
    }
}

/// How a body holds itself under the roles: standing, on a seat, kneeling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stance {
    #[default]
    Stand,
    /// Hips on a seat this high over the feet's floor (local y of the seat).
    Sit { seat: f32 },
    /// Knees on the floor.
    Kneel,
    /// Off the ground (a jump, a fall): legs drawn up.
    Air,
}

/// How the feet go: a cycle (walk, run, hop, skip, leap) by its numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// Where in the cycle (radians; one cycle is a step of each foot).
    pub phase: f32,
    /// How much it is walking (0 standing … 1 under way): feet ease home.
    pub weight: f32,
    /// One cycle's length (m, its own frame) and how much of it a foot is down.
    pub stride: f32,
    pub duty: f32,
    /// How high a foot lifts as it swings (m).
    pub lift: f32,
    /// The second foot's place in the cycle (0.5: opposite; 0: together, a hop).
    pub offset: f32,
    /// How far the hips rise and fall with each step (m).
    pub bob: f32,
}

impl Gait {
    /// The cycle for going at `speed` (m/s, its own frame): a walk, a run
    /// past ~2.4 m/s, blended between.
    pub fn at(speed: f32, k: f32) -> Gait {
        let run = smooth(1.9 * k, 2.9 * k, speed);
        Gait { phase: 0.0, weight: 1.0, stride: mix(1.27, 2.3, run) * k, duty: mix(0.6, 0.36, run), lift: mix(0.08, 0.22, run) * k, offset: 0.5, bob: mix(0.025, 0.05, run) * k }
    }

    /// A gait by name, for actions that say how they go.
    pub fn named(name: &str, k: f32) -> Option<Gait> {
        let g = Gait::at(1.3 * k, k);
        Some(match name {
            "walk" => g,
            "run" => Gait::at(3.2 * k, k),
            // Both feet together, off and down.
            "hop" => Gait { stride: 0.7 * k, duty: 0.45, lift: 0.18 * k, offset: 0.0, bob: 0.1 * k, ..g },
            // A step and a little hop on each foot.
            "skip" => Gait { stride: 1.5 * k, duty: 0.42, lift: 0.2 * k, offset: 0.5, bob: 0.08 * k, ..g },
            // Long bounds, long in the air.
            "leap" => Gait { stride: 3.2 * k, duty: 0.25, lift: 0.3 * k, offset: 0.5, bob: 0.1 * k, ..g },
            _ => return None,
        })
    }

    /// How fast the cycle turns per metre gone (radians/m).
    pub fn rate(&self) -> f32 {
        std::f32::consts::TAU / self.stride.max(0.05)
    }
}

/// What a body is asked to do this frame, in its own frame (x right, y up
/// from its feet, z forward; metres at its default look).
#[derive(Clone, Debug, Default)]
pub struct Targets {
    /// The pose roles (`actor::Pose`), played as targets.
    pub roles: [f32; 9],
    pub stance: Stance,
    pub gait: Option<Gait>,
    /// Hands to these points (left, right), by how much (1: there; less:
    /// that far from where the roles put them).
    pub hands: [Option<(Vec3, f32)>; 2],
    /// Where the hips go, if not where the roles put them.
    pub pelvis: Option<Vec3>,
    /// The hips lowered to this share of standing, by how much.
    pub squat: Option<(f32, f32)>,
    /// Where it looks, by how much.
    pub look: Option<(Vec3, f32)>,
    /// The ground's height under each foot (a slope, a stair).
    pub ground: [f32; 2],
    /// Another body close by (a hug, a dance): its torso as a capsule (from,
    /// to, girth), which arms go round and hands rest on, never through.
    pub avoid: Option<(Vec3, Vec3, f32)>,
}

/// The nearest points of two segments (p0→p1, q0→q1): their distance.
pub fn seg_dist(p0: Vec3, p1: Vec3, q0: Vec3, q1: Vec3) -> f32 {
    let (d1, d2, r) = (p1 - p0, q1 - q0, p0 - q0);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    let (s, t) = if a < 1e-9 && e < 1e-9 {
        (0.0, 0.0)
    } else if a < 1e-9 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e < 1e-9 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s = if den > 1e-9 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    ((p0 + d1 * s) - (q0 + d2 * t)).length()
}

/// Part way from `a` to `b` round a body (from, to, girth) rather than
/// through it: along it, round it and out from it each in turn, never
/// nearer than its breadth until it gets there.
fn around(a: Vec3, b: Vec3, by: f32, (p, q, r): (Vec3, Vec3, f32)) -> Vec3 {
    let u = (q - p).normalize_or(Vec3::Y);
    let split = |x: Vec3| {
        let h = (x - p).dot(u);
        (h, x - p - u * h)
    };
    let ((ha, ra), (hb, rb)) = (split(a), split(b));
    let (la, lb) = (ra.length(), rb.length());
    let (da, db) = (ra.normalize_or(Vec3::Z), rb.normalize_or(Vec3::Z));
    let ang = da.dot(db).clamp(-1.0, 1.0).acos();
    let axis = da.cross(db).normalize_or(u);
    let dir = Quat::from_axis_angle(axis, ang * by) * da;
    let rad = (la + (lb - la) * by).max(r * 1.45 * (1.0 - by) + r * by).max(lb.min(r * 1.45) * by);
    p + u * (ha + (hb - ha) * by) + dir * rad
}

/// How deep an arm (shoulder, elbow, hand) goes into the bodies about it:
/// its own torso, and another's.
fn sunk(b: &Bones, sh: Vec3, el: Vec3, hand: Vec3, own: (Vec3, Vec3), avoid: Option<(Vec3, Vec3, f32)>) -> f32 {
    let girth = 0.1 * b.k;
    // Its own torso: only the forearm (the upper arm hangs against it).
    let mut d = (girth - seg_dist(el, hand, own.0, own.1)).max(0.0);
    if let Some((a, c, r)) = avoid {
        // Round its breadth (shoulders and arms), the hand itself resting
        // on its back.
        let wide = r * 1.45;
        d += (wide - seg_dist(sh, el, a, c)).max(0.0) + (wide - seg_dist(el, el.lerp(hand, 0.6), a, c)).max(0.0) + (r - seg_dist(el, hand, a, c)).max(0.0);
    }
    d
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Two bones from `a` toward `t`, bending toward `pole`: the middle joint
/// and the end. The end stops at full stretch out of reach and at the
/// tightest bend (`MAX_BEND`) too close; the bend is always to the pole's
/// side, so a knee never bends backwards.
pub fn two_bone(a: Vec3, t: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let d = t - a;
    let dist = d.length();
    let dir = if dist > 1e-5 { d / dist } else { Vec3::NEG_Y };
    let tight = (l1 * l1 + l2 * l2 - 2.0 * l1 * l2 * (std::f32::consts::PI - MAX_BEND).cos()).max(0.0).sqrt();
    let dd = dist.clamp(tight.max((l1 - l2).abs() + 1e-4), l1 + l2 - 1e-5);
    let end = a + dir * dd;
    let ca = ((l1 * l1 + dd * dd - l2 * l2) / (2.0 * l1 * dd)).clamp(-1.0, 1.0);
    let sa = (1.0 - ca * ca).max(0.0).sqrt();
    let mut side = pole - dir * pole.dot(dir);
    if side.length_squared() < 1e-8 {
        side = dir.any_orthonormal_vector();
    }
    let side = side.normalize();
    (a + dir * (ca * l1) + side * (sa * l1), end)
}

/// The bend at a middle joint (radians from straight).
pub fn bend(a: Vec3, m: Vec3, e: Vec3) -> f32 {
    std::f32::consts::PI - (a - m).angle_between(e - m)
}

/// Where the roles put a hand, from its shoulder, in the torso's frame:
/// raised sideways (`raise` 0 down … 1 up), swung forward (`reach`), held a
/// little out from the body, the arm a little short of straight.
fn role_hand(b: &Bones, side: f32, raise: f32, reach: f32) -> Vec3 {
    let a = raise.clamp(0.0, 1.0) * 3.0;
    let f = reach.clamp(0.0, 1.0) * 1.45;
    // Hanging, straight; lifted or reaching, the elbow gives a little.
    let len = b.arm() * mix(1.0, 0.96, ((raise + reach) * 3.0).clamp(0.0, 1.0));
    Vec3::new(side * (0.04 * b.k + len * a.sin()), -len * a.cos() * f.cos(), len * a.cos() * f.sin())
}

/// Lying down (tilted past ~50°), there is no ground under the feet to
/// squat on: a crouch draws the knees up instead, the legs held as a
/// sitter's (a sleeper curled on its side).
pub fn lying_legs(b: &Bones, roles: &[f32; 9], lay: Quat, stance: Stance) -> Stance {
    let c = roles[CROUCH_ROLE].clamp(0.0, 1.0);
    if lay.w.abs() > 0.9 || c < 0.05 || stance != Stance::Stand {
        return stance;
    }
    Stance::Sit { seat: b.rest[J_PELVIS].y * (1.0 - 0.45 * c) }
}

/// Solve the joints.
pub fn solve(b: &Bones, t: &Targets) -> Joints {
    let r = &t.roles;
    let k = b.k;
    let crouch = r[CROUCH_ROLE].clamp(0.0, 1.0);
    let lean = r[LEAN_ROLE].clamp(-0.3, 0.6);
    let nod = r[NOD_ROLE].clamp(-1.0, 1.0);
    let rest = &b.rest;
    let g = t.gait.filter(|g| g.weight > 0.001 && matches!(t.stance, Stance::Stand));
    let w = g.map(|g| g.weight).unwrap_or(0.0);
    // The feet first: planted where they stand, or where the cycle has them.
    let mut ankles = [Vec3::ZERO; 2];
    let mut lifts = [0.0f32; 2];
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let home = rest[J_ANKLE + i] + Vec3::Y * t.ground[i];
        let mut p = home;
        if let Some(g) = g {
            let u = (g.phase / std::f32::consts::TAU + if i == 1 { g.offset } else { 0.0 }).rem_euclid(1.0);
            let travel = g.stride * g.duty;
            let front = travel * 0.38;
            let (z, lift) = if u < g.duty {
                (front - u / g.duty * travel, 0.0)
            } else {
                let s = (u - g.duty) / (1.0 - g.duty);
                (front - travel + travel * smooth(0.0, 1.0, s), g.lift * (std::f32::consts::PI * s).sin())
            };
            let walk = Vec3::new(home.x + side * 0.01 * k, home.y + lift, rest[J_ANKLE + i].z + z);
            p = home.lerp(walk, g.weight);
            lifts[i] = lift * g.weight;
        }
        ankles[i] = p;
    }
    // The hips: down with a crouch and back to keep over the feet; lower
    // and bobbing under way; on the seat sitting; over the knees kneeling.
    let mut pelvis = rest[J_PELVIS];
    pelvis.y -= crouch * 0.38 * k;
    pelvis.z -= (crouch * 0.1 + lean.max(0.0) * 0.12) * k;
    if let Some(g) = g {
        let up = (g.phase * 2.0).cos();
        pelvis.y -= (0.035 * k + g.bob * (0.5 - 0.5 * up)) * g.weight;
    }
    match t.stance {
        Stance::Sit { seat } => {
            pelvis = Vec3::new(0.0, seat + 0.06 * k, -0.02 * k);
            for i in 0..2 {
                let fwd = b.thigh * 0.95;
                ankles[i] = Vec3::new(rest[J_ANKLE + i].x * 1.2, t.ground[i] + rest[J_ANKLE + i].y, fwd);
            }
        }
        Stance::Kneel => {
            pelvis = Vec3::new(0.0, t.ground[0] + b.shin * 0.92 + 0.06 * k, -0.05 * k);
            for i in 0..2 {
                ankles[i] = Vec3::new(rest[J_ANKLE + i].x, t.ground[i] + 0.09 * k, -b.shin * 0.95);
            }
        }
        Stance::Air => {
            pelvis.y = rest[J_PELVIS].y;
            for i in 0..2 {
                ankles[i] = Vec3::new(rest[J_ANKLE + i].x, rest[J_PELVIS].y - b.leg() * 0.72, -0.12 * k + if i == 0 { 0.1 * k } else { -0.05 * k });
            }
        }
        Stance::Stand => {}
    }
    if let Some((frac, by)) = t.squat.filter(|_| matches!(t.stance, Stance::Stand)) {
        let y = mix(pelvis.y, rest[J_PELVIS].y * frac.clamp(0.3, 1.0), by.clamp(0.0, 1.0));
        pelvis.z -= (pelvis.y - y).max(0.0) * 0.2;
        pelvis.y = y.min(pelvis.y);
    }
    if let Some(p) = t.pelvis {
        pelvis = p;
    }
    let mut out = [Vec3::ZERO; 22];
    // Solve the body over the hips; a hand sent further than the arm
    // reaches leans the body in (and lower) until it gets there; then the
    // hips shift so the weight is over the feet, and it is solved again.
    let mut lean = lean;
    for _ in 0..6 {
        upper(b, t, pelvis, lean, nod, w, g, &mut out);
        // (Only for a hand fully sent: one easing in or out gets there by itself.)
        let miss = (0..2).filter_map(|i| t.hands[i].filter(|(_, by)| *by > 0.95).map(|(h, _)| (out[J_HAND + i] - h).length())).fold(0.0f32, f32::max);
        if miss < 0.02 * k || lean >= MAX_LEAN || !matches!(t.stance, Stance::Stand) {
            break;
        }
        // Too low to reach by leaning alone: the knees give too.
        let low = (0..2).filter_map(|i| t.hands[i].map(|(h, _)| h.y)).fold(f32::MAX, f32::min);
        lean = (lean + (miss / (0.5 * k)).clamp(0.05, 0.2)).min(MAX_LEAN);
        if low < rest[J_PELVIS].y * 0.8 && pelvis.y > rest[J_PELVIS].y * 0.47 {
            let down = miss.min(0.12 * k).min(pelvis.y - rest[J_PELVIS].y * 0.47);
            pelvis.y -= down;
            pelvis.z -= down * 0.2;
        }
    }
    for pass in 0..2 {
        upper(b, t, pelvis, lean, nod, w, g, &mut out);
        legs(b, pelvis, &ankles, &lifts, t, &mut out);
        if pass == 1 || !matches!(t.stance, Stance::Stand) || t.pelvis.is_some() || w > 0.5 {
            break;
        }
        let com = out[J_PELVIS] * 0.45 + out[J_CHEST] * 0.3 + out[J_HEAD] * 0.1 + (out[J_HAND] + out[J_HAND + 1]) * 0.075;
        let (lo, hi) = (ankles[0].z.min(ankles[1].z) - 0.05 * k, ankles[0].z.max(ankles[1].z) + 0.12 * k);
        let shift = com.z.clamp(lo, hi) - com.z;
        if shift.abs() < 1e-3 {
            break;
        }
        pelvis.z += shift;
    }
    out
}

const LEAN_ROLE: usize = 4;
const NOD_ROLE: usize = 5;
const CROUCH_ROLE: usize = 6;

/// The spine, head and arms over the hips.
fn upper(b: &Bones, t: &Targets, pelvis: Vec3, lean: f32, nod: f32, w: f32, g: Option<Gait>, out: &mut Joints) {
    let rest = &b.rest;
    let r = &t.roles;
    // Walking, the shoulders turn against the hips.
    let twist = g.map(|g| 0.12 * g.phase.sin() * g.weight).unwrap_or(0.0);
    let turn = Quat::from_rotation_y(twist);
    // Bent through the spine: a little at the waist, the most at the chest.
    let q1 = Quat::from_rotation_x(lean * 0.85);
    let q2 = turn * Quat::from_rotation_x(lean * 1.0);
    let q3 = turn * Quat::from_rotation_x(lean * 1.1);
    out[J_PELVIS] = pelvis;
    out[J_SPINE] = pelvis + q1 * (rest[J_SPINE] - rest[J_PELVIS]);
    out[J_CHEST] = out[J_SPINE] + q2 * (rest[J_CHEST] - rest[J_SPINE]);
    out[J_NECK] = out[J_CHEST] + q3 * (rest[J_NECK] - rest[J_CHEST]);
    // The head: nodded down (positive) about the neck, turned to look.
    let mut hq = q3 * Quat::from_rotation_x(nod * 0.35);
    if let Some((at, by)) = t.look {
        let d = at - (out[J_NECK] + hq * (rest[J_HEAD] - rest[J_NECK]));
        let yaw = d.x.atan2(d.z).clamp(-1.2, 1.2);
        let pitch = (-d.y).atan2(Vec3::new(d.x, 0.0, d.z).length()).clamp(-0.6, 0.8);
        hq = hq.slerp(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch), by.clamp(0.0, 1.0));
    }
    out[J_HEAD] = out[J_NECK] + hq * (rest[J_HEAD] - rest[J_NECK]);
    out[J_FACE] = out[J_HEAD] + hq * (rest[J_FACE] - rest[J_HEAD]);
    // Arms: hands where the roles or the targets put them, elbows back and
    // down; walking, they swing against the legs.
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let sh = out[J_CHEST] + q3 * (rest[J_SHOULDER + i] - rest[J_CHEST]);
        let raise = r[i];
        let reach = r[2 + i];
        let mut hand = sh + q3 * role_hand(b, side, raise, reach);
        if let Some(g) = g {
            let still = 1.0 - (reach * 2.0).clamp(0.0, 1.0);
            let swing = (g.phase + if i == 1 { std::f32::consts::PI } else { 0.0 }).sin();
            hand += Vec3::new(0.0, 0.02 * b.k * swing.abs(), -0.22 * b.k * swing) * still * w;
        }
        if let Some((h, by)) = t.hands[i] {
            hand = match t.avoid {
                Some(o) if by < 0.999 => around(hand, h, by.clamp(0.0, 1.0), o),
                _ => hand.lerp(h, by.clamp(0.0, 1.0)),
            };
        }
        // The hand goes on along the forearm: aim the wrist so it lands there.
        // Elbows down, out and a little back, whatever the hands do.
        let pole = q3 * Vec3::new(side * 0.6, -1.0, -0.4) + Vec3::new(side * 0.5, 0.0, 0.0) * raise.clamp(0.0, 1.0);
        let arm = |hand: Vec3, pole: Vec3| {
            let mut dir = (hand - sh).normalize_or(Vec3::NEG_Y);
            let (mut elbow, mut wr) = (sh, sh);
            for _ in 0..3 {
                (elbow, wr) = two_bone(sh, hand - dir * b.hand, b.upper, b.fore, pole);
                dir = (wr - elbow).normalize_or(dir);
            }
            (elbow, wr, dir)
        };
        let own = (out[J_PELVIS] + (out[J_CHEST] - out[J_PELVIS]) * 0.3, out[J_NECK]);
        let (mut elbow, mut wr, mut dir) = arm(hand, pole);
        // Through a body: swing the elbow round the line to the hand until
        // the arm clears (the least turn that does); a hand sent behind
        // another's body slides round to this arm's side of it until the
        // arm can get there.
        let sunk_now = |el: Vec3, wr: Vec3, dir: Vec3| sunk(b, sh, el, wr + dir * b.hand, own, t.avoid);
        if sunk_now(elbow, wr, dir) > 0.005 * b.k {
            let mut goal = hand;
            if let Some((a, c, r)) = t.avoid {
                let axis = (c - a).normalize_or(Vec3::Y);
                let mid = a + axis * (goal - a).dot(axis).clamp(0.0, (c - a).length());
                let off = goal - mid;
                let rad = off.length().max(r);
                let off = off.normalize_or(Vec3::Z);
                goal = mid + off * rad;
            }
            let mut best = (sunk_now(elbow, wr, dir), elbow, wr, dir);
            'round: for slide in 0..5 {
                if slide > 0 {
                    let Some((a, c, _)) = t.avoid else { break };
                    let axis = (c - a).normalize_or(Vec3::Y);
                    let mid = a + axis * (goal - a).dot(axis);
                    // Round the other body toward this arm's side.
                    let turn = Quat::from_axis_angle(axis, side * 0.26 * axis.y.signum());
                    goal = mid + turn * (goal - mid);
                }
                let line = (goal - sh).normalize_or(Vec3::NEG_Y);
                for step in 0..8 {
                    let ang = (step as f32 * 0.5).ceil() * 0.5 * if step % 2 == 1 { side } else { -side };
                    let p = Quat::from_axis_angle(line, ang) * pole;
                    let (e, w2, d2) = arm(goal, p);
                    let s = sunk_now(e, w2, d2);
                    if s < best.0 - 1e-4 {
                        best = (s, e, w2, d2);
                    }
                    if s <= 0.005 * b.k {
                        break 'round;
                    }
                }
            }
            (_, elbow, wr, dir) = best;
        }
        out[J_SHOULDER + i] = sh;
        out[J_ELBOW + i] = elbow;
        out[J_WRIST + i] = wr;
        out[J_HAND + i] = wr + dir * b.hand;
    }
}

/// The legs from the hips to the planted feet: knees forward, the heel
/// rising when the hip is too far from the foot for it to stay flat.
fn legs(b: &Bones, pelvis: Vec3, ankles: &[Vec3; 2], lifts: &[f32; 2], t: &Targets, out: &mut Joints) {
    let rest = &b.rest;
    let k = b.k;
    let foot = rest[J_TOE + 1] - rest[J_ANKLE + 1];
    let flen = foot.length();
    let twist = t.gait.map(|g| -0.07 * g.phase.sin() * g.weight).unwrap_or(0.0);
    let hips = Quat::from_rotation_y(twist);
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let hip = pelvis + hips * (rest[J_HIP + i] - rest[J_PELVIS]);
        let mut ankle = ankles[i];
        let side_foot = Vec3::new(foot.x * if i == 0 { -1.0 } else { 1.0 }, foot.y, foot.z);
        // Too far to reach flat-footed: up on the toes, the toe where it was
        // (the heel rises round it until the hip reaches the ankle).
        let reach = b.leg() * 0.995;
        let mut heel_up = None;
        if (ankle - hip).length() > reach && lifts[i] == 0.0 && matches!(t.stance, Stance::Stand) {
            let toe = ankle + side_foot;
            let at = |a: f32| toe + Vec3::new(-side_foot.x, flen * a.sin(), -flen * a.cos());
            let lo = (-side_foot.y / flen).clamp(-1.0, 1.0).asin();
            let (mut a0, mut a1) = (lo, 1.25f32);
            if (at(a1) - hip).length() <= reach {
                for _ in 0..14 {
                    let m = (a0 + a1) * 0.5;
                    if (at(m) - hip).length() > reach { a0 = m } else { a1 = m }
                }
            }
            ankle = at(a1);
            heel_up = Some(toe);
        }
        let pole = Vec3::new(side * 0.12, 0.0, 1.0);
        let (knee, an) = two_bone(hip, ankle, b.thigh, b.shin, pole);
        // The foot: flat on the ground, pitched onto the toe, or pointing
        // as it swings and as it kneels.
        let toe = match t.stance {
            Stance::Kneel => an + Vec3::new(0.0, -0.06 * k, -flen * 0.95),
            Stance::Air => an + Vec3::new(foot.x * side.signum() * rest[J_TOE + 1].x.signum(), foot.y - 0.06 * k, foot.z * 0.8),
            _ => match heel_up {
                // Pointing a little as it swings.
                _ if lifts[i] > 0.01 => an + Quat::from_rotation_x(0.25 * (lifts[i] / (0.1 * k)).min(1.0)) * side_foot,
                Some(toe) if (an - ankle).length() < 1e-3 => toe,
                // Out of reach even on its toes: the foot hangs pointed.
                Some(_) => an + (side_foot.with_y(-flen * 0.6)).normalize() * flen,
                None => an + side_foot,
            },
        };
        out[J_HIP + i] = hip;
        out[J_KNEE + i] = knee;
        out[J_ANKLE + i] = an;
        out[J_TOE + i] = toe;
    }
}

/// The old figure's own maths for the roles, as joints: straight arms from
/// the shoulder, knees bent only by the crouch, the whole upper body
/// leaning at the hip. For far bodies (cheap) and the review sheet's
/// before-and-after.
pub fn solve_legacy(b: &Bones, roles: &[f32; 9], phase: f32) -> Joints {
    let k = b.k;
    let rest = &b.rest;
    let crouch = roles[CROUCH_ROLE].clamp(0.0, 1.0);
    let lean = roles[LEAN_ROLE].clamp(-0.3, 0.6);
    let nod = roles[NOD_ROLE].clamp(-1.0, 1.0);
    let hip = rest[J_PELVIS].y - crouch * 0.38 * k;
    let sw = phase.sin() * 0.32 * (1.0 - crouch);
    let still = 1.0 - (roles[2].max(roles[3]) * 2.0 + crouch).clamp(0.0, 1.0);
    let q = Quat::from_rotation_x(lean);
    let up = |p: Vec3| Vec3::new(0.0, hip, 0.0) + q * (p - Vec3::Y * rest[J_PELVIS].y);
    let mut out = [Vec3::ZERO; 22];
    for j in [J_PELVIS, J_SPINE, J_CHEST, J_NECK] {
        out[j] = up(rest[j]);
    }
    let hq = q * Quat::from_rotation_x(nod * 0.35);
    out[J_HEAD] = out[J_NECK] + hq * (rest[J_HEAD] - rest[J_NECK]);
    out[J_FACE] = out[J_HEAD] + hq * (rest[J_FACE] - rest[J_HEAD]);
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let sh = rest[J_SHOULDER + i];
        let a = roles[i].clamp(0.0, 1.0) * 3.0;
        let f = roles[2 + i].clamp(0.0, 1.0) * 1.45;
        let len = b.arm();
        let hand = Vec3::new(sh.x + side * (0.04 * k + len * a.sin()), sh.y - len * a.cos() * f.cos(), len * a.cos() * f.sin() + side * sw * 0.8 * still * k);
        out[J_SHOULDER + i] = up(sh);
        out[J_HAND + i] = up(hand);
        out[J_WRIST + i] = up(hand + (sh - hand).normalize_or(Vec3::Y) * b.hand);
        out[J_ELBOW + i] = up(sh.lerp(hand, b.upper / len));
        let s = sw * side;
        let ax = rest[J_HIP + i].x;
        let kz = crouch * 0.32 * k;
        out[J_HIP + i] = Vec3::new(ax, hip, 0.0);
        out[J_KNEE + i] = Vec3::new(ax * 0.95, (0.5 - crouch * 0.12) * k, kz - s * 0.5 * k);
        out[J_ANKLE + i] = Vec3::new(ax, rest[J_ANKLE + i].y, -s * k);
        out[J_TOE + i] = out[J_ANKLE + i] + (rest[J_TOE + i] - rest[J_ANKLE + i]);
    }
    out
}

/// What a solved pose gets wrong, as numbers (a pose the checks pass has
/// none worth showing).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Faults {
    /// The furthest a hand is from where it was asked to go (m).
    pub hand_miss: f32,
    /// The furthest a planted foot sinks into or floats over its ground (m).
    pub foot_off: f32,
    /// A knee or elbow at its limit.
    pub limit: bool,
    /// A hand or forearm through the torso (its own, or another's it is
    /// close to).
    pub through: bool,
    /// Its weight outside its feet (m past their edge).
    pub tips: f32,
}

impl Faults {
    /// Within what the checks allow.
    pub fn ok(&self) -> bool {
        self.hand_miss <= 0.1 && self.foot_off <= 0.03 && !self.limit && !self.through && self.tips <= 0.08
    }

    pub fn worst(&mut self, o: &Faults) {
        self.hand_miss = self.hand_miss.max(o.hand_miss);
        self.foot_off = self.foot_off.max(o.foot_off);
        self.limit |= o.limit;
        self.through |= o.through;
        self.tips = self.tips.max(o.tips);
    }

    /// The numbers, for the one who wrote the action to fix.
    pub fn describe(&self) -> String {
        let mut v = Vec::new();
        if self.hand_miss > 0.1 {
            v.push(format!("a hand ends {:.0} cm from where it was sent", self.hand_miss * 100.0));
        }
        if self.foot_off > 0.03 {
            v.push(format!("a planted foot is {:.0} cm off the ground", self.foot_off * 100.0));
        }
        if self.limit {
            v.push("a knee or elbow is bent as far as it goes".into());
        }
        if self.through {
            v.push("a hand or forearm goes through the body".into());
        }
        if self.tips > 0.08 {
            v.push(format!("its weight is {:.0} cm past its feet", self.tips * 100.0));
        }
        v.join("; ")
    }
}

/// Measure a solved pose against what it was asked: hands to their
/// targets, planted feet on their ground, joints short of their limits,
/// limbs clear of the torso, weight over the feet (`airborne`: a leap or
/// a fall, where it needn't be).
pub fn check(b: &Bones, t: &Targets, j: &Joints, airborne: bool) -> Faults {
    let mut f = Faults::default();
    for i in 0..2 {
        if let Some((h, by)) = t.hands[i].filter(|(_, by)| *by > 0.99) {
            let _ = by;
            f.hand_miss = f.hand_miss.max((j[J_HAND + i] - h).length());
        }
        let planted = t.gait.is_none_or(|g| g.weight < 0.01) && !matches!(t.stance, Stance::Air | Stance::Sit { .. });
        if planted && !matches!(t.stance, Stance::Kneel) {
            let off = (j[J_TOE + i].y - (t.ground[i] + b.rest[J_TOE + i].y)).abs();
            f.foot_off = f.foot_off.max(off);
        }
        let limb = |a: usize, m: usize, e: usize| bend(j[a + i], j[m + i], j[e + i]) > MAX_BEND - 0.02;
        f.limit |= limb(J_HIP, J_KNEE, J_ANKLE) || limb(J_SHOULDER, J_ELBOW, J_WRIST);
        // Through the torso: the forearm's points within the chest's girth.
        let (a, c) = (j[J_PELVIS] + (j[J_CHEST] - j[J_PELVIS]) * 0.3, j[J_NECK]);
        let girth = 0.11 * b.k;
        for s in 0..=4 {
            let p = j[J_ELBOW + i].lerp(j[J_HAND + i], s as f32 / 4.0);
            let ab = c - a;
            let h = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            if (p - (a + ab * h)).length() < girth {
                f.through = true;
            }
        }
        if let Some((a, c, r)) = t.avoid {
            let arm = seg_dist(j[J_SHOULDER + i], j[J_ELBOW + i], a, c).min(seg_dist(j[J_ELBOW + i], j[J_ELBOW + i].lerp(j[J_HAND + i], 0.6), a, c));
            f.through |= arm < r * 1.2 || seg_dist(j[J_ELBOW + i], j[J_HAND + i], a, c) < r * 0.8;
        }
    }
    if !airborne && matches!(t.stance, Stance::Stand) {
        let com = j[J_PELVIS] * 0.45 + j[J_CHEST] * 0.3 + j[J_HEAD] * 0.1 + (j[J_HAND] + j[J_HAND + 1]) * 0.075;
        let lo = j[J_ANKLE].z.min(j[J_ANKLE + 1].z) - 0.08 * b.k;
        let hi = j[J_TOE].z.max(j[J_TOE + 1].z) + 0.02 * b.k;
        f.tips = (lo - com.z).max(com.z - hi).max(0.0);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> Bones {
        Bones::of(&REST_JOINTS)
    }

    #[test]
    fn at_rest_the_joints_are_the_rest_pose() {
        let b = person();
        let j = solve(&b, &Targets::default());
        for (i, r) in b.rest.iter().enumerate() {
            assert!((j[i] - *r).length() < 0.05, "{} at {:?}, rest {:?}", JOINTS[i], j[i], r);
        }
        assert!(check(&b, &Targets::default(), &j, false).ok(), "{:?}", check(&b, &Targets::default(), &j, false));
    }

    #[test]
    fn a_hand_reaches_a_target_in_range_and_stops_at_full_stretch_out_of_it() {
        let b = person();
        let near = Vec3::new(0.35, 1.2, 0.35);
        let t = Targets { hands: [None, Some((near, 1.0))], ..Default::default() };
        let j = solve(&b, &t);
        assert!((j[J_HAND + 1] - near).length() < 0.01, "on it: {:?}", j[J_HAND + 1]);
        let far = Vec3::new(0.3, 1.4, 3.0);
        let t = Targets { hands: [None, Some((far, 1.0))], roles: { let mut r = [0.0; 9]; r[LEAN_ROLE] = 0.6; r }, ..Default::default() };
        let j = solve(&b, &t);
        let sh = j[J_SHOULDER + 1];
        let stretch = (j[J_HAND + 1] - sh).length();
        assert!((stretch - b.arm()).abs() < 0.01, "full stretch: {stretch:.3} of {:.3}", b.arm());
        let toward = (j[J_HAND + 1] - sh).normalize().dot((far - sh).normalize());
        assert!(toward > 0.999, "toward it");
    }

    #[test]
    fn knees_never_bend_backwards_and_stop_at_their_limit() {
        let b = person();
        for c in [0.0, 0.3, 0.6, 1.0] {
            for lean in [-0.3, 0.0, 0.6] {
                let mut roles = [0.0; 9];
                roles[CROUCH_ROLE] = c;
                roles[LEAN_ROLE] = lean;
                let j = solve(&b, &Targets { roles, ..Default::default() });
                for i in 0..2 {
                    let (h, k, a) = (j[J_HIP + i], j[J_KNEE + i], j[J_ANKLE + i]);
                    // The knee is in front of the line from hip to ankle.
                    let line = a - h;
                    let off = (k - h) - line * ((k - h).dot(line) / line.length_squared());
                    assert!(off.z >= -1e-4, "crouch {c} lean {lean}: knee behind ({off:?})");
                    assert!(bend(h, k, a) <= MAX_BEND + 1e-3);
                }
            }
        }
        // Asked for more than a knee gives, it stops at its limit.
        let (_, end) = two_bone(Vec3::ZERO, Vec3::new(0.0, -0.01, 0.0), 0.4, 0.4, Vec3::Z);
        assert!(end.length() > 0.1, "it can't fold flat");
    }

    #[test]
    fn feet_stay_planted_through_a_step() {
        let b = person();
        let mut g = Gait::at(1.3, 1.0);
        let n = 200;
        let speed = 1.3;
        let dt = g.stride / speed / n as f32;
        // Walking forward at the speed the cycle turns: a foot that is down
        // stays still in the world.
        let mut last: [Option<Vec3>; 2] = [None, None];
        let mut most: f32 = 0.0;
        let mut downs = 0;
        for s in 0..n * 2 {
            g.phase = s as f32 / n as f32 * std::f32::consts::TAU;
            let j = solve(&b, &Targets { gait: Some(g), ..Default::default() });
            let body = speed * dt * s as f32;
            for i in 0..2 {
                let toe = j[J_TOE + i] + Vec3::Z * body;
                let down = j[J_TOE + i].y < b.rest[J_TOE + i].y + 0.004;
                if down {
                    if let Some(p) = last[i] {
                        most = most.max((toe - p).with_y(0.0).length());
                        downs += 1;
                    }
                    last[i] = Some(toe);
                } else {
                    last[i] = None;
                }
            }
        }
        assert!(downs > n / 2, "feet are down much of the time ({downs})");
        assert!(most < 0.004, "a planted foot slips {most:.4} m a step");
    }

    /// Every gesture there is (built in, and the library's actions), played
    /// on a rigged person, passes the checks.
    #[test]
    fn every_gesture_passes_its_checks() {
        use crate::sim::actor::{GestureKind, library};
        let builtin = ["wave", "bow", "nod", "point", "cheer", "shrug", "dance", "sit", "handshake", "high_five", "hug", "kiss", "wag", "pet", "punch", "grab", "throw", "touch"];
        let mut bad = Vec::new();
        for name in builtin.iter().map(|s| s.to_string()).chain(library().iter().map(|g| g.name.clone())) {
            let k = GestureKind::named(&name).unwrap_or_else(|| panic!("{name}"));
            let f = check_action(k);
            if !f.ok() {
                bad.push(format!("{name}: {}", f.describe()));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn crouching_bends_the_knees_with_the_feet_where_they_were() {
        let b = person();
        let mut roles = [0.0; 9];
        roles[CROUCH_ROLE] = 0.8;
        let j = solve(&b, &Targets { roles, ..Default::default() });
        assert!(j[J_PELVIS].y < 0.65, "low: {:?}", j[J_PELVIS]);
        for i in 0..2 {
            assert!((j[J_ANKLE + i] - b.rest[J_ANKLE + i]).length() < 0.01, "feet stay");
            assert!(bend(j[J_HIP + i], j[J_KNEE + i], j[J_ANKLE + i]) > 1.0, "knees bent");
        }
        assert!(check(&b, &Targets { roles, ..Default::default() }, &j, false).tips <= 0.08, "weight over the feet");
    }
}

/// A rigged body's pose this frame, kept on its actor: its joints, and its
/// own walk cycle (where in it, how much it is walking).
#[derive(Clone, Debug)]
pub struct RigPose {
    pub joints: Joints,
    pub phase: f32,
    pub walk: f32,
}

/// Put a rigged body's joints in the frame's holes for its shape to read.
pub fn push_rig(g: &mut crate::render::GpuInst, j: &Joints, holes: &mut Vec<[f32; 4]>) {
    g.set_rig(holes.len());
    holes.extend(j.iter().map(|v| [v.x, v.y, v.z, 0.0]));
}

/// Joints as the language reads them.
pub fn arrays(j: &Joints) -> [[f32; 3]; 22] {
    j.map(|v| v.to_array())
}

impl super::Sim {
    /// The body type an actor lives in.
    pub fn body_type_of(&self, who: super::ActorId) -> Option<std::sync::Arc<crate::world::TypeEntry>> {
        let figure = || self.snap.figure_type.and_then(|f| self.snap.type_of(f)).cloned();
        match who {
            super::ActorId::Npc(c) => self.cast.get(c).and_then(|n| self.snap.type_of(n.body_ty).cloned()).or_else(figure),
            _ => self.own_body_type().cloned().or_else(figure),
        }
    }

    /// A rigged body type's bones (kept once worked out).
    pub fn bones_for(&self, ty: &crate::world::TypeEntry) -> Option<std::sync::Arc<Bones>> {
        let b = ty.ct.meta.body.as_ref().filter(|b| !b.rig.is_empty())?;
        let mut cache = self.rig_bones.lock();
        Some(cache.entry(ty.id).or_insert_with(|| std::sync::Arc::new(Bones::of_body(b))).clone())
    }

    /// Every rigged body's joints for this step, from what it is doing:
    /// walking (its own cycle, feet planted on the ground's slope), sitting
    /// at a spot (hips on the seat, feet on the floor), kneeling, in the
    /// air, hands to a spot's reach. Bodies far from every traveler play
    /// the old cheap pose instead.
    pub(super) fn pose_rigs(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let near = self.cfg.near;
        for who in self.actor_ids() {
            let Some(ty) = self.body_type_of(who) else { continue };
            let Some(bones) = self.bones_for(&ty) else {
                if let Some(a) = self.actor_mut(who) {
                    a.rig = None;
                }
                continue;
            };
            let Some(a) = self.actor(who) else { continue };
            let close = who.is_traveler() || self.dist_to_travelers(a.pos) <= near;
            let ratio = a.dims.ratio.max(0.05);
            let (mut phase, mut walk) = a.rig.as_ref().map(|r| (r.phase, r.walk)).unwrap_or((a.phase, 0.0));
            let speed = a.moved / dt / ratio;
            let mut gait = Gait::at(speed, bones.k);
            let want = smooth(0.08 * bones.k, 0.45 * bones.k, speed) * (!a.seated() && a.grounded && !a.swimming) as u8 as f32;
            walk += (want - walk) * (dt * 7.0).min(1.0);
            phase = (phase + a.moved / ratio * gait.rate()).rem_euclid(std::f32::consts::TAU * 64.0);
            gait.phase = phase;
            gait.weight = walk;
            let joints = if close {
                let t = self.rig_targets(who, a, &bones, gait);
                solve(&bones, &t)
            } else {
                solve_legacy(&bones, &a.pose, a.phase)
            };
            if let Some(a) = self.actor_mut(who) {
                a.rig = Some(Box::new(RigPose { joints, phase, walk }));
            }
        }
    }

    /// What a body is asked to do, in its own frame.
    fn rig_targets(&self, who: super::ActorId, a: &super::actor::Actor, b: &Bones, gait: Gait) -> Targets {
        let ratio = a.dims.ratio.max(0.05);
        let local = |p: Vec3| {
            let d = p - a.pos;
            Vec3::new(d.dot(a.right()), d.y, d.dot(a.forward())) / ratio
        };
        let mut t = Targets { roles: a.pose, gait: Some(gait), ..Default::default() };
        if !a.grounded && !a.swimming && a.alt <= 0.0 && a.ladder.is_none() && !a.seated() && a.vy.abs() > 0.8 {
            t.stance = Stance::Air;
        }
        if let Some(s) = a.spot.as_ref().filter(|s| s.stage != super::spots::Stage::Going) {
            let floor = (s.stand[1] - a.pos.y) / ratio;
            let w = s.weight(self.t);
            match s.posture.as_str() {
                "sit" | "perch" if w > 0.5 => {
                    let seat = match self.site_of(&s.at) {
                        Some(site) => (site.place(s.at.place).y - a.pos.y) / ratio,
                        None => -s.def.lift / b.k,
                    };
                    t.stance = Stance::Sit { seat };
                    t.ground = [floor; 2];
                }
                "kneel" if w > 0.5 => {
                    t.stance = Stance::Kneel;
                    t.ground = [floor; 2];
                }
                _ => {}
            }
            if let Some(r) = self.spot_reach(who).filter(|_| w > 0.9) {
                let r = local(r);
                t.hands = [Some((r + Vec3::X * -0.12 * b.k, 1.0)), Some((r + Vec3::X * 0.12 * b.k, 1.0))];
            }
            t.gait = None;
        }
        t.stance = lying_legs(b, &t.roles, a.lay, t.stance);
        // Something big held, or an animal carried: both hands on it, as
        // far apart as it is wide.
        let load = match self.carried_of(who) {
            Some(c) => self.actor(c).map(|x| x.dims.radius),
            None => a.held.filter(|_| self.held_size(who) == Some(true)).and_then(|id| self.things.get(id)).and_then(|th| Some(self.snap.type_of(th.type_id)?.radius() * th.scale)),
        };
        if let Some(r) = load {
            let half = (r / ratio).clamp(0.11 * b.k, 0.32 * b.k);
            for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
                t.hands[i] = Some((Vec3::new(side * half, 1.02 * b.k, 0.36 * b.k + half * 0.5), 0.8));
            }
        }
        // What the gesture under way aims at: hands on another's back, the
        // hips down, the eyes on them, the feet stepping.
        if let Some(g) = &a.gesture {
            // Close to another body: arms go round it, not through.
            if let Some(o) = g.with.and_then(|o| self.actor(o)).filter(|o| (o.pos - a.pos).length() < 1.5 * ratio) {
                if let Some(r) = &o.rig {
                    let turn = Quat::from_rotation_y(o.yaw) * o.lay;
                    let j = |i: usize| local(o.pos + turn * (r.joints[i] * o.dims.ratio));
                    t.avoid = Some((j(J_PELVIS).lerp(j(J_CHEST), 0.3), j(J_NECK), 0.13 * o.dims.ratio / ratio));
                }
            }
            let u = ((self.t - g.t0) as f32 / g.dur).clamp(0.0, 1.0);
            if let Some(now) = g.kind.for_body(&a.species).aims(u) {
                for i in 0..2 {
                    if let Some((p, by)) = self.aim_point(who, a, g.with, &now.hands[i]) {
                        t.hands[i] = Some((local(p), by));
                    }
                }
                if let Some((p, by)) = self.aim_point(who, a, g.with, &now.look) {
                    t.look = Some((local(p), by));
                }
                t.squat = now.pelvis;
                if let Some(mut step) = now.feet.as_deref().and_then(|f| Gait::named(f, b.k)) {
                    // In place: the cycle runs with time, the feet barely travel.
                    step.phase = (self.t - g.t0) as f32 * std::f32::consts::TAU / 0.6;
                    step.stride = 0.05 * b.k;
                    t.gait = Some(step);
                }
            }
        }
        // On the land's slope, each foot on the ground under it.
        if a.grounded && a.support.is_none_or(|(_, h)| (h - self.snap.terrain.height(a.pos.x, a.pos.z)).abs() < 0.05) && t.stance == Stance::Stand && a.spot.is_none() {
            for i in 0..2 {
                let f = b.rest[crate::lang::ir::J_ANKLE + i] * ratio;
                let w = a.pos + a.right() * f.x + a.forward() * f.z;
                t.ground[i] = ((self.snap.terrain.height(w.x, w.z) - a.pos.y) / ratio).clamp(-0.25 * b.k, 0.25 * b.k);
            }
        }
        t
    }

    /// Where a gesture's aims put a part (world), and how much they count.
    fn aim_point(&self, who: super::ActorId, a: &super::actor::Actor, with: Option<super::ActorId>, aims: &[(crate::sim::actor::Aim, f32)]) -> Option<(Vec3, f32)> {
        let mut sum = Vec3::ZERO;
        let mut k = 0.0;
        for (aim, w) in aims {
            if let Some(p) = self.aim_world(who, a, with, aim) {
                sum += p * *w;
                k += *w;
            }
        }
        (k > 1e-4).then(|| (sum / k, k.min(1.0)))
    }

    /// An aim's point in the world.
    fn aim_world(&self, who: super::ActorId, a: &super::actor::Actor, with: Option<super::ActorId>, aim: &crate::sim::actor::Aim) -> Option<Vec3> {
        let (on, part) = aim.to.split_once('.').unwrap_or((aim.to.as_str(), ""));
        let off = Vec3::from_array(aim.off);
        let at = |p: Vec3, b: &super::actor::Actor| p + b.right() * off.x + Vec3::Y * off.y + b.forward() * off.z;
        match on {
            "other" => {
                let o = with?;
                let b = self.actor(o)?;
                Some(at(self.body_point(b, part), b))
            }
            "self" => Some(at(self.body_point(a, part), a)),
            "thing" => self.spot_reach(who).map(|p| at(p, a)),
            "ground" => Some(at(a.pos + a.forward() * 0.35 * a.dims.ratio, a)),
            _ => None,
        }
    }

    /// A named point on a body (world): from its joints when rigged, else
    /// from its size (a cat's back is the top of it, half way along).
    pub fn body_point(&self, b: &super::actor::Actor, part: &str) -> Vec3 {
        let (up, fwd, right) = (Vec3::Y, b.forward(), b.right());
        if let Some(r) = &b.rig {
            let turn = Quat::from_rotation_y(b.yaw) * b.lay;
            let j = |i: usize| b.pos + turn * (r.joints[i] * b.dims.ratio);
            let s = b.dims.ratio;
            return match part {
                "back" => j(J_CHEST) - turn * Vec3::Z * 0.13 * s,
                "chest" => j(J_CHEST) + turn * Vec3::Z * 0.11 * s,
                "head" => j(J_HEAD),
                "hand" => j(J_HAND + 1),
                "hand_l" => j(J_HAND),
                "shoulder" => j(J_SHOULDER + 1),
                "waist" => j(J_SPINE) - turn * Vec3::Z * 0.09 * s,
                _ => j(J_CHEST),
            };
        }
        let (h, rad) = (b.dims.height, b.dims.radius);
        match part {
            "back" => b.pos + up * h * 0.86,
            "chest" => b.pos + up * h * 0.55 + fwd * rad * 0.6,
            "head" => b.pos + up * b.dims.eye + fwd * rad * 0.7,
            "hand" | "hand_l" => b.hand(false),
            "shoulder" => b.pos + up * h * 0.8 + right * rad * 0.5,
            "waist" => b.pos + up * h * 0.5,
            _ => b.pos + up * h * 0.6,
        }
    }

    /// A rigged body's joints when it is a thing (remains, a statue made
    /// of one): posed by the roles it was left in.
    pub fn thing_joints(&self, t: &super::things::Thing, ty: &crate::world::TypeEntry) -> Option<Joints> {
        let b = self.bones_for(ty)?;
        let mut roles = [0.0f32; 9];
        roles[..8].copy_from_slice(&t.state);
        Some(solve(&b, &Targets { roles, ..Default::default() }))
    }

    /// A body's joints to draw it with: this step's, else its roles' cheap pose.
    pub fn joints_of(&self, a: &super::actor::Actor, ty: &crate::world::TypeEntry) -> Option<Joints> {
        let b = self.bones_for(ty)?;
        Some(a.rig.as_ref().map(|r| r.joints).unwrap_or_else(|| solve_legacy(&b, &a.pose, a.phase)))
    }
}

/// The scene an action is checked in: a person (at the origin, facing +z)
/// doing it with someone before them (a person, or for an action done low
/// to another's back, an animal) at a counter of the right height.
pub struct Stage {
    pub bones: Bones,
    /// The other, as a person's joints (in the doer's frame), or an animal's
    /// size (its back's height and its length).
    pub other: Option<Joints>,
    pub animal: Option<(f32, f32)>,
    pub gap: f32,
    pub reach: Vec3,
}

impl Stage {
    /// The stage for an action: who it is done with and how far off.
    pub fn for_action(g: &crate::sim::actor::CustomGesture) -> Stage {
        let bones = Bones::of(&REST_JOINTS);
        let low = g.frames.iter().any(|f| f.aims.pelvis.is_some_and(|p| p < 0.8) && f.aims.hand_r.as_ref().or(f.aims.hand_l.as_ref()).is_some_and(|a| a.to == "other.back"));
        let gap = if g.contact { g.distance } else if low { 0.5 } else { 0.8 };
        let animal = low.then_some((0.32, 0.55));
        Stage { other: (!low).then(|| Stage::facing(&rest_of(&bones), gap)), bones, animal, gap, reach: Vec3::new(0.0, 0.92, 0.55) }
    }

    /// Another's joints turned to face the doer `gap` away.
    fn facing(j: &Joints, gap: f32) -> Joints {
        j.map(|p| Vec3::new(-p.x, p.y, gap - p.z))
    }

    /// A point an aim names, in the doer's frame.
    fn point(&self, j: &Joints, aim: &crate::sim::actor::Aim) -> Option<Vec3> {
        let (on, part) = aim.to.split_once('.').unwrap_or((aim.to.as_str(), ""));
        let off = Vec3::from_array(aim.off);
        // The other faces back: their right is our left, their forward our back.
        let theirs = Vec3::new(-off.x, off.y, -off.z);
        let person = |j: &Joints, back: f32| -> Vec3 {
            match part {
                "back" => j[J_CHEST] + Vec3::Z * back * 0.13,
                "chest" => j[J_CHEST] - Vec3::Z * back * 0.11,
                "head" => j[J_HEAD],
                "hand" => j[J_HAND + 1],
                "hand_l" => j[J_HAND],
                "shoulder" => j[J_SHOULDER + 1],
                "waist" => j[J_SPINE] + Vec3::Z * back * 0.09,
                _ => j[J_CHEST],
            }
        };
        match on {
            "other" => match (&self.other, self.animal) {
                (Some(o), _) => Some(person(o, 1.0) + theirs),
                (None, Some((h, len))) => {
                    let mid = Vec3::new(0.0, 0.0, self.gap);
                    Some(match part {
                        "back" => mid + Vec3::Y * h,
                        "head" => mid + Vec3::new(0.0, h * 1.1, -len * 0.5),
                        _ => mid + Vec3::Y * h * 0.6,
                    } + theirs)
                }
                _ => None,
            },
            "self" => Some(person(j, -1.0) + off),
            "thing" => Some(self.reach + off),
            "ground" => Some(Vec3::new(0.0, 0.0, 0.35) + off),
            _ => None,
        }
    }

    /// The targets of an action at progress u, with the doer's joints
    /// last solved (for the points on itself).
    pub fn targets(&self, kind: crate::sim::actor::GestureKind, u: f32, j: &Joints) -> Targets {
        let mut t = Targets { roles: kind.rig_pose(u, 0.0), ..Default::default() };
        t.avoid = self.other.as_ref().map(|o| (o[J_PELVIS] + (o[J_CHEST] - o[J_PELVIS]) * 0.3, o[J_NECK], 0.13 * self.bones.k));
        if let Some(now) = kind.aims(u) {
            let blend = |aims: &[(crate::sim::actor::Aim, f32)]| -> Option<(Vec3, f32)> {
                let (mut sum, mut k) = (Vec3::ZERO, 0.0);
                for (a, w) in aims {
                    if let Some(p) = self.point(j, a) {
                        sum += p * *w;
                        k += *w;
                    }
                }
                (k > 1e-4).then(|| (sum / k, k.min(1.0)))
            };
            t.hands = [blend(&now.hands[0]), blend(&now.hands[1])];
            t.look = blend(&now.look);
            t.squat = now.pelvis;
            if let Some(mut g) = now.feet.as_deref().and_then(|f| Gait::named(f, 1.0)) {
                g.phase = u * 12.0;
                g.stride = 0.05;
                t.gait = Some(g);
            }
        }
        t
    }

    /// Solve an action at progress u (the other doing it back, for one
    /// done together).
    pub fn solve(&mut self, kind: crate::sim::actor::GestureKind, u: f32) -> (Targets, Joints) {
        let mut j = rest_of(&self.bones);
        let mut t = Targets::default();
        for _ in 0..2 {
            t = self.targets(kind, u, &j);
            j = solve(&self.bones, &t);
            if kind.contact() && self.other.is_some() {
                self.other = Some(Stage::facing(&j, self.gap));
            }
        }
        (t, j)
    }
}

fn rest_of(b: &Bones) -> Joints {
    b.rest
}

/// The progress points an action is checked (and shown) at.
pub const CHECK_AT: [f32; 6] = [0.1, 0.25, 0.4, 0.55, 0.7, 0.9];

/// Check an action as a person does it: solved at its frames in its scene
/// and measured (see `check`). The worst of each fault over the frames.
pub fn check_action(kind: crate::sim::actor::GestureKind) -> Faults {
    let g = match kind {
        crate::sim::actor::GestureKind::Custom(_) => None,
        k => crate::sim::actor::library_action(&k.name()).cloned(),
    }
    .or_else(|| crate::sim::actor::custom_gesture(kind));
    let Some(g) = g else { return check_roles(kind) };
    let mut stage = Stage::for_action(&g);
    let mut worst = Faults::default();
    let airborne = g.frames.iter().any(|f| f.aims.feet.as_deref().is_some_and(|x| x == "leap" || x == "hop" || x == "skip"));
    // Its own key poses (where its aims count in full), and between.
    let keys = g.frames.iter().map(|f| f.t).filter(|t| *t > 0.01 && *t < 0.99);
    for u in CHECK_AT.into_iter().chain(keys) {
        let (t, j) = stage.solve(kind, u);
        worst.worst(&check(&stage.bones, &t, &j, airborne));
    }
    worst
}

/// A gesture of roles alone, played on the rig and checked.
fn check_roles(kind: crate::sim::actor::GestureKind) -> Faults {
    let b = Bones::of(&REST_JOINTS);
    let mut worst = Faults::default();
    for u in CHECK_AT {
        let t = Targets { roles: kind.rig_pose(u, 0.0), ..Default::default() };
        let j = solve(&b, &t);
        worst.worst(&check(&b, &t, &j, false));
    }
    worst
}
