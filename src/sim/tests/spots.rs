//! Use spots: lying in a bed, sitting on a bench, standing at a stove;
//! who shares a bed; the traveler sitting down and getting up with e.

use super::*;
use crate::sim::spots::{SpotOn, Stage};

/// A bed `w` metres across for `n`: a mattress on a frame, its spot
/// anchored in the middle of the mattress (the surface is found).
fn bed(w: f32, n: u8) -> String {
    format!(
        r#"export const meta = {{ name: "bed{n}", bounds: [{hx}, 0.3, 1.05], tags: ["furniture"], props: {{ mass: 40 }},
  anchors: [{{ kind: "spot", at: [0, 0.0, 0], face: 0, posture: "lie", use: "sleep", size: [{w}, 2.0], holds: {n} }}] }};
export function sdf(x, y, z, k) {{ return roundBox(x, y + 0.1, z, {hw}, 0.2, 1.0, 0.03); }}
export function color(x, y, z, k) {{ return rgb(200, 190, 170); }}"#,
        hx = w * 0.5 + 0.05,
        hw = w * 0.5
    )
}

const BASKET: &str = r#"export const meta = { name: "dog basket", bounds: [0.4, 0.1, 0.4], tags: ["furniture"], props: { mass: 3 },
  anchors: [{ kind: "spot", at: [0, 0.0, 0], posture: "lie", use: "sleep", size: [0.7, 0.7] }] };
export function sdf(x, y, z, k) { return roundBox(x, y + 0.04, z, 0.35, 0.05, 0.35, 0.02); }
export function color(x, y, z, k) { return rgb(150, 110, 70); }"#;

/// The middle of a lying body (world): halfway along it from the feet.
fn middle(a: &crate::sim::actor::Actor) -> Vec3 {
    a.pos + glam::Quat::from_rotation_y(a.yaw) * (a.lay * Vec3::Y * a.dims.height * 0.5)
}

/// How far a body is tipped off upright (degrees).
fn tipped(a: &crate::sim::actor::Actor) -> f32 {
    (a.lay * Vec3::Y).angle_between(Vec3::Y).to_degrees()
}

/// At night a villager goes home to bed and lies in it, flat on the
/// mattress, within it; at dawn they get up.
#[test]
fn a_villager_sleeps_lying_in_their_bed_and_gets_up_at_dawn() {
    let w = world("bed", 41);
    let home = dry_spot(&w, 8.0, 0.5);
    let ty = add_type(&w, &bed(0.9, 1));
    let b = place(&w, ty, home + Vec3::new(2.0, 0.0, 0.0), 0.3);
    let cid = add_char(&w, "Ines", "calm", &[], home);
    let mut s = session(&w, 41, None);
    s.sim.t = crate::render::sky::DAY_SECONDS * (1.0 + 22.5 / 24.0);
    run_for(&mut s, 60.0);
    let n = s.sim.cast.get(cid).unwrap();
    let a = &n.a;
    let sp = a.spot.as_ref().unwrap_or_else(|| panic!("in bed: {} at {:?}", n.doing, a.pos));
    assert_eq!(sp.at.on, SpotOn::Instance(b));
    assert!(a.asleep && sp.stage == Stage::In);
    assert!(tipped(a) > 80.0, "lying flat: {:.0}°", tipped(a));
    let pl = s.sim.snap.instances.iter().find(|p| p.id == b).unwrap().clone();
    let g = pl.gpu(s.sim.snap.type_of(ty).unwrap(), 1.0);
    let m = Vec3::from(g.to_local(middle(a)));
    let top = 0.1 + 0.03;
    assert!(m.x.abs() < 0.45 && m.z.abs() < 1.0, "within the bed: {m:?}");
    assert!(a.pos.y - g.from_local(Vec3::new(0.0, top, 0.0)).y > 0.0 && a.pos.y - g.from_local(Vec3::new(0.0, top, 0.0)).y < 0.2, "on the mattress top, not in it: feet {:.2} over it", a.pos.y - g.from_local(Vec3::new(0.0, top, 0.0)).y);
    s.sim.t = crate::render::sky::DAY_SECONDS * (2.0 + 7.5 / 24.0);
    run_for(&mut s, 6.0);
    let a = &s.sim.cast.get(cid).unwrap().a;
    assert!(a.spot.is_none() && !a.asleep && tipped(a) < 1.0, "up at dawn: {:?}", a.spot);
}

/// A stranger doesn't share a single bed (they lie down on the ground
/// instead); a couple shares a double one, side by side.
#[test]
fn strangers_dont_share_a_bed_a_couple_does() {
    let w = world("share", 42);
    let p = dry_spot(&w, 8.0, 1.5);
    let single = add_type(&w, &bed(0.9, 1));
    let double = add_type(&w, &bed(1.5, 2));
    let one = place(&w, single, p + Vec3::new(0.0, 0.0, 6.0), 0.0);
    let two = place(&w, double, p + Vec3::new(5.0, 0.0, -6.0), 0.0);
    let a = add_char(&w, "Ana", "calm", &[], p + Vec3::new(0.0, 0.0, 4.5));
    let b = add_char(&w, "Bo", "calm", &[], p + Vec3::new(0.5, 0.0, 4.5));
    let c = add_char(&w, "Cy", "calm", &[], p + Vec3::new(5.0, 0.0, -4.0));
    let d = add_char(&w, "Di", "calm", &[], p + Vec3::new(5.5, 0.0, -4.0));
    let mut s = session(&w, 42, None);
    s.sim.t = crate::render::sky::DAY_SECONDS * (1.0 + 22.5 / 24.0);
    calm(&mut s);
    for (x, y) in [(c, d), (d, c)] {
        s.sim.social.rel_mut(ActorId::Npc(x), ActorId::Npc(y)).affection = 0.8;
    }
    for id in [a, b, c, d] {
        let r = act_once(&mut s, ActorId::Npc(id), Action::Sleep, 4.0);
        assert_eq!(r["ok"], true, "{r}");
    }
    let spot = |s: &Session, id: i64| s.sim.cast.get(id).unwrap().a.spot.as_ref().map(|u| (u.at.on, u.at.place));
    assert_eq!(spot(&s, a), Some((SpotOn::Instance(one), 0)), "Ana in the single bed");
    assert_eq!(spot(&s, b).map(|x| x.0), Some(SpotOn::Ground), "Bo, a stranger to her, on the ground");
    let (sc, sd) = (spot(&s, c).unwrap(), spot(&s, d).unwrap());
    assert!(sc.0 == SpotOn::Instance(two) && sd.0 == SpotOn::Instance(two) && sc.1 != sd.1, "the couple side by side: {sc:?} {sd:?}");
    run_for(&mut s, 1.0);
    let gap = (middle(&s.sim.cast.get(c).unwrap().a) - middle(&s.sim.cast.get(d).unwrap().a)).length();

    assert!(gap > 0.4 && gap < 1.2, "a body's width apart: {gap:.2}");
}

/// A dog sleeps in its own basket (not the bed beside it), lying as a
/// four-legged body lies, folded under itself, not tipped onto its back.
#[test]
fn a_dog_lies_in_its_own_basket_its_own_way() {
    let w = world("dog", 43);
    let p = dry_spot(&w, 8.0, 2.5);
    let basket = add_type(&w, BASKET);
    let bt = add_type(&w, &bed(0.9, 1));
    let k = place(&w, basket, p + Vec3::new(1.0, 0.0, 0.0), 0.0);
    place(&w, bt, p + Vec3::new(-1.5, 0.0, 0.0), 0.0);
    let rex = add_being(&w, "Rex", "dog", &[], p);
    let mut s = session(&w, 43, None);
    s.sim.t = crate::render::sky::DAY_SECONDS * (1.0 + 23.5 / 24.0);
    calm(&mut s);
    let r = act_once(&mut s, ActorId::Npc(rex), Action::Sleep, 3.0);
    assert_eq!(r["ok"], true, "{r}");
    run_for(&mut s, 1.5);
    let a = &s.sim.cast.get(rex).unwrap().a;
    assert_eq!(a.spot.as_ref().map(|u| u.at.on), Some(SpotOn::Instance(k)), "in its basket");
    assert!(tipped(a) < 1.0 && a.pose[crate::sim::actor::CROUCH] > 0.8, "folded down, not on its back: {:.0}° crouch {:.2}", tipped(a), a.pose[crate::sim::actor::CROUCH]);
    assert!((a.pos - s.sim.sites_on(SpotOn::Instance(k))[0].at).length() < 0.15, "on it");
}

/// A hut whose stool stands inside, against its wall.
const HUT: &str = r#"export const meta = { name: "hut", bounds: [2.0, 1.5, 2.0], tags: ["building"], props: { mass: 5000 },
  anchors: [{ kind: "seat", at: [1.5, -1.0, 0], face: 270 }] };
export function sdf(x, y, z, k) {
  const shell = max(box(x, y, z, 2.0, 1.5, 2.0), -box(x, y + 0.1, z, 1.8, 1.5, 1.8));
  const open = box(x, y + 1.0, z - 1.9, 0.5, 0.6, 0.3);
  const stool = roundBox(x - 1.5, y + 1.25, z, 0.2, 0.25, 0.2, 0.02);
  return min(max(shell, -open), stool);
}
export function color(x, y, z, k) { return rgb(160, 140, 110); }"#;

/// The traveler sits on a bench with e and gets up with e again; the
/// stool inside a hut can't be sat on through its wall.
#[test]
fn the_traveler_sits_with_e_and_not_through_a_wall() {
    let w = world("sit", 44);
    let p = dry_spot(&w, 10.0, 3.0);
    let bench = builtin_id(&w, "bench");
    let b = place(&w, bench, p, 0.0);
    let hut = add_type(&w, HUT);
    let h = place(&w, hut, p + Vec3::new(12.0, 0.0, 0.0), 0.0);
    let mut s = session(&w, 44, None);
    let me = ActorId::Player;
    // Before the bench, pointing at its right half.
    let seat = s.sim.sites_on(SpotOn::Instance(b)).into_iter().max_by(|x, y| x.at.x.total_cmp(&y.at.x)).unwrap();
    s.sim.player.pos = ground(&w, seat.at.x, seat.at.z + 0.9);
    s.sim.player.yaw = std::f32::consts::PI;
    let r = act_once(&mut s, me, Action::Use { target: Some(Target::Instance(b)), on: None, at: Some(seat.at.to_array()) }, 1.5);
    assert_eq!(r["ok"], true, "{r}");
    let a = &s.sim.player;
    assert!(a.at_spot() && a.seated(), "sitting");
    assert_eq!(a.spot.as_ref().unwrap().at.anchor, seat.anchor, "on the seat pointed at");
    let hips = a.pos.y + 0.383 * a.dims.height;
    assert!((hips - seat.at.y).abs() < 0.05 && Vec3::new(a.pos.x - seat.at.x, 0.0, a.pos.z - seat.at.z).length() < 0.1, "hips on the seat");
    assert!((a.yaw - seat.yaw).abs() < 0.05, "facing the way it does");
    let r = act_once(&mut s, me, Action::Dismount, 1.0);
    assert_eq!(r["ok"], true, "{r}");
    assert!(s.sim.player.spot.is_none() && !s.sim.player.seated(), "up again");
    // Outside the hut's wall, by the stool inside.
    let hp = s.sim.snap.instances.iter().find(|x| x.id == h).unwrap().pos;
    s.sim.player.pos = ground(&w, hp.x + 2.5, hp.z);
    s.sim.player.yaw = -std::f32::consts::FRAC_PI_2;
    let wall = hp + Vec3::new(2.0, -0.5, 0.0);
    let r = act_once(&mut s, me, Action::Use { target: Some(Target::Instance(h)), on: None, at: Some(wall.to_array()) }, 1.0);
    assert_eq!(r["ok"], false, "not through the wall: {r}");
    assert!(s.sim.player.spot.is_none());
}

const STOVE: &str = r#"export const meta = { name: "stove", bounds: [0.5, 0.45, 0.85], tags: ["furniture"], props: { mass: 200 },
  anchors: [{ kind: "spot", at: [0, -0.45, 0.75], face: 180, posture: "stand", use: "cook", reach: [0, 0.45, 0.15] }] };
export function sdf(x, y, z, k) { return box(x, y, z + 0.1, 0.5, 0.45, 0.4); }
export function color(x, y, z, k) { return rgb(60, 60, 64); }"#;

/// A cook told to use the stove walks to its spot, stands there facing it
/// and puts their hands to its top.
#[test]
fn a_cook_stands_at_the_stove_with_hands_on_it() {
    let w = world("stove", 45);
    let p = dry_spot(&w, 8.0, 4.0);
    let st = add_type(&w, STOVE);
    let id = place(&w, st, p, 0.0);
    let cid = add_char(&w, "Pia", "busy", &[], p + Vec3::new(4.0, 0.0, 4.0));
    let mut s = session(&w, 45, None);
    calm(&mut s);
    let r = act_once(&mut s, ActorId::Npc(cid), Action::Use { target: Some(Target::Instance(id)), on: None, at: None }, 15.0);
    assert_eq!(r["ok"], true, "{r}");
    run_for(&mut s, 2.0);
    let site = s.sim.sites_on(SpotOn::Instance(id)).remove(0);
    let a = &s.sim.cast.get(cid).unwrap().a;
    assert!(a.at_spot(), "at the stove: {:?}", a.spot);
    assert!(Vec3::new(a.pos.x - site.at.x, 0.0, a.pos.z - site.at.z).length() < 0.1, "on its spot");
    let to = (p - a.pos).with_y(0.0).normalize();
    assert!(a.forward().dot(to) > 0.95, "facing it");
    let hand = a.hand(false);
    let reach = site.reach.unwrap();
    assert!((hand - reach).length() < 0.35, "hands at its top: {:.2} m off", (hand - reach).length());
}
