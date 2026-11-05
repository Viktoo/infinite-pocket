//! People who start things: feeling, habits, bonds, ideas, plans, sites,
//! claims (docs/society-plan.md). No wish-list word is in `src/` outside
//! tests; these scripts stand in for what an LLM would write.

use super::*;

fn sword_at(w: &W, at: Vec3) -> i64 {
    let sword = add_type(w, &fixture("physics/sword.js"));
    place(w, sword, at, 0.0)
}

/// One of the people dies by a phantom's hand, with two friends looking on:
/// the brave one takes up a sword and goes at it, the timid one runs. Nothing
/// says what a phantom is, or that this is a fight.
#[test]
fn a_friend_killed_by_a_phantom_turns_the_brave_on_it() {
    let w = world_with("anger", 81, bare());
    let p = flat_spot(&w, 30.0);
    sword_at(&w, p + Vec3::new(3.0, 0.0, 1.0));
    let ada = add_char(&w, "Ada", "brave, bold, fearless, a soldier", &["Cid: friend"], p + Vec3::new(2.0, 0.0, 0.0));
    let bo = add_char(&w, "Bo", "timid, nervous, anxious, fearful, cautious", &["Cid: friend"], p + Vec3::new(-3.0, 0.0, 0.0));
    let cid = add_char(&w, "Cid", "kind", &["Ada: friend", "Bo: friend"], p + Vec3::new(0.0, 0.0, 4.0));
    let mut s = session(&w, 81, None);
    s.sim.cfg.hunting = true;
    s.sim.cfg.difficulty = 2;
    s.sim.t = before_dusk(2.0, 3.0);
    s.sim.player.pos = p + Vec3::new(200.0, 0.0, 0.0);
    s.step(0.1);
    calm(&mut s);
    for c in [ada, bo, cid] {
        s.sim.cast.get_mut(c).unwrap().think_at = 0.0;
    }
    let pin = ground(&w, p.x, p.z + 7.0);
    let ph = s.sim.make_phantom(pin).expect("a phantom");
    {
        let n = s.sim.cast.get_mut(ph).unwrap();
        n.away = false;
        n.think_at = f64::MAX;
    }
    let all = record(&mut s);
    let them = ActorId::Npc(ph);
    let cid_at = s.sim.cast.get(cid).unwrap().a.pos;
    s.sim.kill(cid, "clawed by the phantom, and died", Some(them));
    assert!(s.sim.cast.get(cid).unwrap().dead);
    assert!(s.sim.social.anger(ActorId::Npc(ada), them) > s.sim.social.anger(ActorId::Npc(bo), them));
    assert!(s.sim.defiant(ActorId::Npc(ada), them), "the brave dare");
    assert!(!s.sim.defiant(ActorId::Npc(bo), them), "the timid don't");
    let bo_from = s.sim.cast.get(bo).unwrap().a.pos;
    let mut struck = false;
    for _ in 0..600 {
        s.step(0.1);
        // It stands where it is: this is about Ada.
        let n = s.sim.cast.get_mut(ph).unwrap();
        n.a.pos = pin;
        n.plan.clear();
        n.a.task = None;
        if of(&all, "struck").iter().any(|e| e.actor == Some(ActorId::Npc(ada))) {
            struck = true;
            break;
        }
    }
    assert!(struck, "Ada went at it: {:?}", of(&all, "struck"));
    assert!(s.sim.armed(ActorId::Npc(ada)).is_some(), "with the sword she took up");
    let bo_now = s.sim.cast.get(bo).unwrap().a.pos;
    assert!((bo_now - cid_at).length() > (bo_from - cid_at).length(), "Bo got away");
    sound(&s);
}

/// The traveler hits someone's dog: its person goes at them, and on a world
/// at peace that is a shove, not a wound. Someone who doesn't care about the
/// dog is unmoved.
#[test]
fn hit_a_dog_and_its_person_comes_for_you() {
    let w = world_with("dog", 82, bare());
    let p = flat_spot(&w, 30.0);
    let rex = add_being(&w, "Rex", "dog", &["Ola: owner"], p);
    let ola = add_char(&w, "Ola", "brave and bold", &["Rex: my dog"], p + Vec3::new(3.0, 0.0, 0.0));
    let mut s = session(&w, 82, None);
    s.sim.t = crate::render::sky::DAY_SECONDS * 0.4;
    s.step(0.1);
    calm(&mut s);
    s.sim.cast.get_mut(ola).unwrap().think_at = 0.0;
    s.sim.player.pos = p + Vec3::new(-1.0, 0.0, 0.0);
    let all = record(&mut s);
    s.sim.take_blow(crate::sim::tool::Blow { by: Some(ActorId::Player), to: ActorId::Npc(rex), hurt: 0.2, push: Vec3::ZERO, how: "kicked by the traveler".into(), told: "the traveler kicked Rex".into(), felt: String::new(), weapon: None, mass: 4.0, speed: 3.0, motion: "fist" });
    assert!(s.sim.social.anger(ActorId::Npc(ola), ActorId::Player) > 0.2);
    let mut hit = false;
    for _ in 0..300 {
        s.step(0.1);
        if of(&all, "struck").iter().any(|e| e.actor == Some(ActorId::Npc(ola))) {
            hit = true;
            break;
        }
    }
    assert!(hit, "Ola went at the traveler");
    assert_eq!(s.sim.health(), 1.0, "a shove, on a world at peace");
    sound(&s);
}

/// Anger fades, and with it the going at them.
#[test]
fn anger_fades() {
    let w = world_with("fade", 83, bare());
    let p = flat_spot(&w, 30.0);
    let ola = add_char(&w, "Ola", "brave", &[], p);
    let mut s = session(&w, 83, None);
    s.sim.social.add_anger(ActorId::Npc(ola), ActorId::Player, 0.9);
    s.sim.fade_feeling((crate::render::sky::DAY_SECONDS * 8.0) as f32);
    assert!(s.sim.social.anger(ActorId::Npc(ola), ActorId::Player) < 0.2);
}
