//! The humanoid rig in the world: a person petting a cat bends their
//! knees with a hand on its back; a hug puts both hands on the other's
//! back; the hands seen from inside are the rig's.

use super::*;
use crate::lang::ir::{J_HAND, J_PELVIS, REST_JOINTS};

/// The rig's joints of a character, in the world.
fn world_joint(s: &Session, id: ActorId, j: usize) -> Vec3 {
    let a = s.sim.actor(id).unwrap();
    let r = a.rig.as_ref().expect("rigged");
    a.pos + glam::Quat::from_rotation_y(a.yaw) * (a.lay * (r.joints[j] * a.dims.ratio))
}

/// Petting a cat on the ground, a person goes down on bent knees (hips
/// under 0.6 of their standing height) and strokes its back.
#[test]
fn petting_a_cat_bends_the_knees_with_a_hand_on_its_back() {
    let w = world("pet-rig", 51);
    let p = dry_spot(&w, 9.0, 0.7);
    let mog = add_being(&w, "Mog", "cat", &[], p);
    let ola = add_char(&w, "Ola", "kind", &[], p + Vec3::new(0.0, 0.0, -0.65));
    let mut s = session(&w, 51, None);
    calm(&mut s);
    s.sim.t = crate::render::sky::DAY_SECONDS * 0.45;
    let (m, o) = (ActorId::Npc(mog), ActorId::Npc(ola));
    s.sim.social.bond(m, o, 0.8, s.sim.t);
    s.sim.cast.get_mut(ola).unwrap().a.yaw = 0.0;
    s.run(0.3, 0.05);
    let r = s.sim.act(o, Action::Pet { target: Target::Actor(m) });
    assert!(r.is_ok(), "{r:?}");
    // A third of the way in: down and stroking.
    let mut lowest: f32 = 9.0;
    let mut nearest: f32 = 9.0;
    for _ in 0..20 {
        s.step(0.05);
        let pel = s.sim.actor(o).unwrap().rig.as_ref().unwrap().joints[J_PELVIS].y;
        lowest = lowest.min(pel / REST_JOINTS[J_PELVIS][1]);
        let back = s.sim.body_point(s.sim.actor(m).unwrap(), "back");
        nearest = nearest.min((world_joint(&s, o, J_HAND + 1) - back).length());
    }
    assert!(lowest < 0.6, "down on bent knees: hips at {lowest:.2} of standing");
    assert!(nearest < 0.12, "a hand on its back: {nearest:.2} m off");
}

/// Two who are fond of each other hug: both put both hands on the
/// other's back.
#[test]
fn a_hug_puts_both_hands_on_the_others_back() {
    let w = world("hug-rig", 52);
    let p = dry_spot(&w, 9.0, 1.7);
    let a = add_char(&w, "Ana", "warm", &[], p);
    let b = add_char(&w, "Ben", "warm", &[], p + Vec3::new(0.0, 0.0, 1.2));
    let mut s = session(&w, 52, None);
    calm(&mut s);
    s.sim.t = crate::render::sky::DAY_SECONDS * 0.45;
    let (x, y) = (ActorId::Npc(a), ActorId::Npc(b));
    for (p, q) in [(x, y), (y, x)] {
        s.sim.social.rel_mut(p, q).affection = 0.9;
        s.sim.social.rel_mut(p, q).trust = 0.8;
    }
    let r = s.sim.act(x, Action::Gesture { kind: "hug".into(), to: Some(Target::Actor(y)) });
    assert!(r.is_ok(), "{r:?}");
    // Into each other's arms, then half way through.
    let mut best = [9.0f32; 2];
    for _ in 0..200 {
        s.step(0.05);
        let hugging = |id: ActorId| s.sim.actor(id).unwrap().gesture.as_ref().is_some_and(|g| g.kind.name() == "hug" && (s.sim.t - g.t0) / g.dur as f64 > 0.35);
        if hugging(x) && hugging(y) {
            for (k, (me, them)) in [(x, y), (y, x)].into_iter().enumerate() {
                let o = s.sim.actor(them).unwrap();
                let back = s.sim.body_point(o, "back");
                // Anywhere on the back: across it, and from the shoulder
                // blades down to the small of it.
                let across = o.right() * 0.15;
                let up = Vec3::Y * 0.15;
                let off = |h: Vec3| {
                    let t = ((h - back).dot(across) / across.length_squared()).clamp(-1.0, 1.0);
                    let v = ((h - back).dot(up) / up.length_squared()).clamp(-1.0, 0.5);
                    (h - (back + across * t + up * v)).length()
                };
                let worst = off(world_joint(&s, me, J_HAND)).max(off(world_joint(&s, me, J_HAND + 1)));
                best[k] = best[k].min(worst);
            }
            break;
        }
    }
    assert!(best.iter().all(|d| *d < 0.1), "both hands on the other's back: {best:?}");
}

/// What the traveler sees of their own arms is the rig: the hand drawn in
/// view is where the joints put it, and it moves with a gesture.
#[test]
fn hands_seen_from_inside_are_the_rigs() {
    let w = world("own-rig", 53);
    let mut s = session(&w, 53, None);
    s.step(0.05);
    let cam = crate::render::Camera { pos: s.sim.player.eye(), yaw: s.sim.player.yaw, pitch: -0.2, fov_y: 1.0, roll: 0.0 };
    let rest = s.sim.own_view(&cam).expect("own view");
    assert!(rest.joints.is_some(), "the traveler's body is rigged");
    let t = s.sim.t;
    let k = crate::sim::actor::GestureKind::Punch;
    s.sim.player.gesture = Some(crate::sim::actor::GestureRun { kind: k, with: None, t0: t - (k.duration() * 0.35) as f64, dur: k.duration() });
    for _ in 0..30 {
        s.sim.player.update_pose(t, 0.05, None);
    }
    let v = s.sim.own_view(&cam).expect("own view");
    let j = v.joints.unwrap();
    let joint_hand = j[J_HAND + 1];
    let rest_hand = rest.joints.unwrap()[J_HAND + 1];
    assert!(joint_hand.z > rest_hand.z + 0.3, "the punch's fist goes out: {joint_hand:?}");
    // The hand drawn there is the joint's (as the body's parts() places it).
    let shown = v.hand(false);
    let d = s.sim.player.dims;
    let from_joint = cam.pos + glam::Quat::from_rotation_y(cam.yaw) * glam::Quat::from_rotation_x(-(cam.pitch + 0.24)) * (joint_hand * d.ratio - Vec3::Y * d.eye);
    assert!((shown - from_joint).length() < 0.08, "drawn at the joint: {:.3} m off", (shown - from_joint).length());
}

/// An action written to be done that a body can't do (a hand sent a metre
/// past its reach) is sent back once with the numbers; written wrong
/// again, the library's nearest action is learned under its name.
#[test]
fn a_written_action_that_fails_its_checks_goes_back_then_the_nearest_is_used() {
    let w = world("redo", 54);
    let asked: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let a2 = asked.clone();
    let llm = Llm::scripted(w.db.clone(), Arc::new(move |sys: &str, msgs: &[Msg]| {
        if sys.contains("You animate a simple body") {
            a2.lock().push(msgs.last().map(|m| m.text.clone()).unwrap_or_default());
            return r#"{"duration": 2, "frames": [{"t": 0, "pose": {}}, {"t": 0.5, "pose": {"reach_r": 0.9}, "hand_r": {"to": "ground", "off": [0, 0.1, 1.4]}}, {"t": 1, "pose": {}}]}"#.into();
        }
        r#"{"goal": "", "steps": []}"#.into()
    }));
    let mut s = session(&w, 54, Some(llm));
    let _ = act_once(&mut s, ActorId::Player, Action::Gesture { kind: "scoop_far".into(), to: None }, 1.0);
    let asked = asked.lock().clone();
    assert_eq!(asked.len(), 2, "asked again once: {asked:?}");
    assert!(asked[1].contains("went wrong") && asked[1].contains("cm from where it was sent"), "with the numbers: {}", asked[1]);
    let k = crate::sim::actor::GestureKind::parse("scoop_far").expect("learned");
    assert!(crate::sim::rig::check_action(k).ok(), "what is kept can be done");
}
