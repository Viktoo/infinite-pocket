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

/// "Set the dogs against the phantoms": the deed is done to every dog
/// around the traveler, not only the one they point at, and not to a dog far off.
#[test]
fn a_deed_on_the_dogs_is_done_to_each_dog_near() {
    use crate::sim::interp::{BeingFx, InterpEffect, PendingInterp};
    let w = world_with("flock", 84, bare());
    let p = flat_spot(&w, 30.0);
    let rex = add_being(&w, "Rex", "dog", &[], p + Vec3::new(2.0, 0.0, 0.0));
    let fido = add_being(&w, "Fido", "dog", &[], p + Vec3::new(-2.0, 0.0, 3.0));
    let far = add_being(&w, "Far", "dog", &[], p + Vec3::new(80.0, 0.0, 0.0));
    let mut s = session(&w, 84, None);
    s.sim.store_species(crate::sim::phantom::phantom_species());
    s.sim.player.pos = p;
    let pi = PendingInterp { actor: ActorId::Player, text: "set the dogs against the phantoms".into(), held: None, target: None, hit: None, key: String::new(), at: 0.0, aim: None };
    let foes = [("phantoms".to_string(), 0.9)].into_iter().collect();
    let fx = InterpEffect { narration: "The dogs bristle.".into(), being: Some(BeingFx { all: Some("dogs".into()), foes, ..Default::default() }), ..Default::default() };
    s.sim.apply_interp(&pi, &fx);
    for d in [rex, fido] {
        assert_eq!(s.sim.cast.get(d).unwrap().foes.get("phantom"), Some(&0.9), "{d}");
    }
    assert!(s.sim.cast.get(far).unwrap().foes.is_empty(), "not the dog far off");
}

/// Someone set against a kind goes at one of them that comes near, with
/// nothing done to them by it.
#[test]
fn a_foe_of_a_kind_goes_at_one_that_comes_near() {
    let w = world_with("foe", 85, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "brave, bold, fearless, a soldier", &[], p);
    let mut s = session(&w, 85, None);
    s.sim.cfg.hunting = true;
    s.sim.t = before_dusk(2.0, 3.0);
    s.sim.player.pos = p + Vec3::new(200.0, 0.0, 0.0);
    s.step(0.1);
    calm(&mut s);
    let pin = ground(&w, p.x, p.z + 7.0);
    let ph = s.sim.make_phantom(pin).expect("a phantom");
    {
        let n = s.sim.cast.get_mut(ph).unwrap();
        n.away = false;
        n.think_at = f64::MAX;
    }
    let them = ActorId::Npc(ph);
    assert!(s.sim.grudge_near(ada).is_none(), "nothing against it yet");
    s.sim.cast.get_mut(ada).unwrap().foes.insert(crate::sim::phantom::PHANTOM.into(), 0.8);
    s.sim.cast.get_mut(ada).unwrap().think_at = 0.0;
    let all = record(&mut s);
    let mut struck = false;
    for _ in 0..400 {
        s.step(0.1);
        // It stays, by day too: this is about Ada.
        let n = s.sim.cast.get_mut(ph).unwrap();
        n.away = false;
        n.a.pos = pin;
        n.plan.clear();
        n.a.task = None;
        if of(&all, "struck").iter().any(|e| e.actor == Some(ActorId::Npc(ada)) && e.subject.as_deref() == Some(them.key().as_str())) {
            struck = true;
            break;
        }
    }
    assert!(struck, "Ada went at it: {:?}", of(&all, "struck"));
}

/// Hurt in their sleep, someone wakes; their cry wakes whoever sleeps
/// close by, not one sleeping far off.
#[test]
fn a_blow_wakes_the_sleeper_and_their_cry_those_near() {
    let w = world_with("wake", 86, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "calm", &[], p);
    let bo = add_char(&w, "Bo", "calm", &[], p + Vec3::new(3.0, 0.0, 0.0));
    let cid = add_char(&w, "Cid", "calm", &[], p + Vec3::new(30.0, 0.0, 0.0));
    let mut s = session(&w, 86, None);
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 20.0);
    for c in [ada, bo, cid] {
        s.sim.cast.get_mut(c).unwrap().a.asleep = true;
    }
    s.sim.take_blow(crate::sim::tool::Blow { by: Some(ActorId::Player), to: ActorId::Npc(ada), hurt: 0.1, push: Vec3::ZERO, how: "kicked by the traveler".into(), told: "the traveler kicked Ada".into(), felt: String::new(), weapon: None, mass: 4.0, speed: 3.0, motion: "fist" });
    let asleep = |c: i64| s.sim.cast.get(c).unwrap().a.asleep;
    assert!(!asleep(ada) && !asleep(bo), "Ada woke, and her cry woke Bo");
    assert!(asleep(cid), "Cid sleeps on, far off");
}

/// A planner that answers its "think it over" question from a script, and
/// has no other ideas.
fn thinks(w: &W, f: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Arc<Llm> {
    Llm::scripted(w.db.clone(), Arc::new(move |sys: &str, msgs: &[Msg]| {
        let user = msgs.last().map(|m| m.text.as_str()).unwrap_or("");
        if sys.contains("You decide what a character") {
            return f(user).unwrap_or_else(|| r#"{"goal": "", "steps": []}"#.into());
        }
        "{}".into()
    }))
}

/// Run a game until `done` or `secs` have gone by, waiting for the planner.
fn run_until(s: &mut Session, secs: f32, mut done: impl FnMut(&Session) -> bool) -> bool {
    let steps = (secs / 0.25) as usize;
    for i in 0..steps {
        s.step(0.25);
        if i % 8 == 0 {
            s.pump(std::time::Duration::from_millis(2));
            if done(s) {
                return true;
            }
        }
    }
    done(s)
}

/// A person thinks it over one morning and takes up an hour of their own:
/// they go up to the rock at dawn, day after day, and it strengthens. They
/// bring a friend along. Nothing in the engine knows what a dawn watch is.
#[test]
fn a_habit_taken_up_in_the_morning_is_kept_day_after_day() {
    let w = world_with("habit", 84, bare());
    let p = flat_spot(&w, 30.0);
    let rock = add_type(&w, &fixture("sims/hut.js").replacen("name: \"wooden hut\"", "name: \"lookout rock\"", 1));
    place(&w, rock, p + Vec3::new(20.0, 0.0, 12.0), 0.0);
    let ada = add_char(&w, "Ada", "quiet", &["Ben: dear friend"], p);
    let ben = add_char(&w, "Ben", "friendly", &["Ada: dear friend"], p + Vec3::new(3.0, 0.0, 0.0));
    let llm = thinks(&w, |user| {
        (user.contains("\"event\": \"reflect\"") && user.contains("\"character\": \"Ada\"")).then(|| r#"{"goal": "", "steps": [], "habit": {"text": "watch the light come up", "from_hour": 6, "to_hour": 8.5, "place": "lookout rock", "with": "Ben"}}"#.to_string())
    });
    let mut s = session(&w, 84, Some(llm));
    s.sim.player.pos = p + Vec3::new(-20.0, 0.0, 0.0);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.0 + day * 0.40;
    let all = record(&mut s);
    assert!(run_until(&mut s, 300.0, |s| s.sim.goals.list.iter().any(|g| g.owner == ada && g.every.is_some())), "she took it up");
    // Two dawns.
    s.sim.t = day * 2.0 + day * 0.2;
    let kept = |s: &Session| s.sim.goals.list.iter().find(|g| g.owner == ada && g.every.is_some()).map(|g| g.every.as_ref().unwrap().kept).unwrap_or(0);
    assert!(run_until(&mut s, (day * 0.3) as f32, |s| kept(s) >= 1), "kept the first dawn");
    let at = s.sim.cast.get(ada).unwrap().a.pos;
    assert!((at - (p + Vec3::new(20.0, 0.0, 12.0))).length() < 12.0, "at the rock: {at}");
    assert!(of(&all, "goal_set").iter().any(|e| e.actor == Some(ActorId::Npc(ben)) && e.text.contains("join Ada")), "Ben was asked along: {:?}", of(&all, "goal_set"));
    s.sim.t = day * 3.0 + day * 0.2;
    assert!(run_until(&mut s, (day * 0.3) as f32, |s| kept(s) >= 2), "and the next");
    // It is saved with them.
    s.save();
    let s2 = session(&w, 85, None);
    assert!(s2.sim.goals.list.iter().any(|g| g.owner == ada && g.every.as_ref().is_some_and(|e| e.kept >= 2)));
    assert!(s2.sim.cast.get(ada).unwrap().reflected > 0.0);
    // Left alone it wears away.
    let mut s3 = s2;
    for d in 4..12 {
        s3.sim.t = day * d as f64 + day * 0.37;
        if let Some(n) = s3.sim.cast.get_mut(ada) {
            n.a.asleep = true;
        }
        s3.sim.step_habits();
    }
    assert!(!s3.sim.goals.list.iter().any(|g| g.owner == ada && g.every.is_some() && g.open()), "missed day after day, it fell away");
}

/// A long aim in words is acted on: their free moments ask what to do about it.
#[test]
fn an_aim_in_words_is_acted_on() {
    let w = world_with("aim", 86, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "kind", &[], p);
    let llm = thinks(&w, |user| user.contains("You have set your mind on this: find out who lives over the hill").then(|| r#"{"goal": "go and see", "say": "Right.", "steps": [{"do": "wave"}], "kept": true}"#.to_string()));
    let mut s = session(&w, 86, Some(llm));
    s.sim.player.pos = p + Vec3::new(-10.0, 0.0, 0.0);
    s.sim.t = crate::render::sky::DAY_SECONDS * 1.4;
    let all = record(&mut s);
    s.sim.add_goal(ada, crate::sim::goals::Want::Words { text: "find out who lives over the hill".into() }, "find out who lives over the hill", "my own idea", 0.6, None, None, crate::sim::goals::Source::Plan);
    assert!(run_until(&mut s, 400.0, |s| !of(&all, "goal_met").is_empty()), "acted on, and done: {:?}", of(&all, "decided"));
    let _ = s;
}

/// Two strangers: one comes to want the other, goes and asks, and is
/// answered. They live under one roof after, and a child comes. The child can
/// be nobody's sweetheart, whoever asks; grown up, they say who they became.
#[test]
fn two_people_choose_each_other_and_a_child_grows_up() {
    let w = world_with("bond", 87, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "warm", &[], p);
    let ben = add_char(&w, "Ben", "warm", &[], p + Vec3::new(14.0, 0.0, 0.0));
    let llm = thinks(&w, |user| {
        let me = |n: &str| user.contains(&format!("\"character\": \"{n}\""));
        if user.contains("\"event\": \"reflect\"") && me("Ada") {
            return Some(r#"{"goal": "", "steps": [], "bond": {"with": "Ben"}}"#.to_string());
        }
        if user.contains("\"event\": \"asked_bond\"") {
            return Some(r#"{"goal": "", "say": "Yes.", "steps": [], "bond": {"with": "Ada"}}"#.to_string());
        }
        if user.contains("\"event\": \"grown\"") {
            return Some(r#"{"goal": "", "steps": [], "become": {"personality": "restless, good with their hands", "goals": "see what is past the hills"}}"#.to_string());
        }
        None
    });
    let mut s = session(&w, 87, Some(llm));
    s.sim.player.pos = p + Vec3::new(-20.0, 0.0, 0.0);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.4;
    s.sim.cfg.life_speed = 10.0;
    let all = record(&mut s);
    assert!(run_until(&mut s, 600.0, |s| s.sim.social.rel(ActorId::Npc(ada), ActorId::Npc(ben)).is_some_and(|r| r.partner)), "they chose each other: {:?}", of(&all, "courted"));
    assert!((s.sim.cast.get(ada).unwrap().def.home - s.sim.cast.get(ben).unwrap().def.home).length() < 0.1, "one roof");
    s.sim.social.rel_mut(ActorId::Npc(ada), ActorId::Npc(ben)).affection = 0.9;
    assert!(run_until(&mut s, 2400.0, |s| s.sim.cast.npcs.iter().any(|n| n.parents.contains(&ada))), "a child came");
    let kid = s.sim.cast.npcs.iter().find(|n| n.parents.contains(&ada)).unwrap().def.id;
    assert!(!s.sim.grown(kid));
    // Nobody can court a child: not asked for, not by a planner's words.
    let courted = of(&all, "courted").len();
    s.sim.decision_bond(ben, &serde_json::json!({ "with": s.sim.actor_name(ActorId::Npc(kid)) }));
    assert!(s.sim.cast.get(ben).unwrap().courting.is_none_or(|(o, _)| o != kid));
    assert_eq!(of(&all, "courted").len(), courted);
    assert!(s.sim.propose(ActorId::Npc(ben), ActorId::Npc(kid), "kiss", None).is_err(), "nor a kiss");
    assert!(run_until(&mut s, 1200.0, |s| s.sim.grown(kid) && s.sim.cast.get(kid).unwrap().def.persona.personality.contains("restless")), "grew up and said who they became: {:?}", s.sim.cast.get(kid).unwrap().def.persona.personality);
    sound(&s);
}

/// The very old die in their own time, and leave a body like anyone.
#[test]
fn the_very_old_die() {
    let w = world_with("old", 88, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "old and calm", &[], p);
    let mut s = session(&w, 88, None);
    s.sim.player.pos = p + Vec3::new(-20.0, 0.0, 0.0);
    s.sim.t = crate::render::sky::DAY_SECONDS * 100.0;
    for _ in 0..4000 {
        s.sim.step_ageing();
        if s.sim.cast.get(ada).unwrap().dead {
            break;
        }
    }
    assert!(s.sim.cast.get(ada).unwrap().dead, "at {} years", s.sim.years(ada));
    assert!(s.sim.things.live().any(|t| t.origin.remains == Some(ada)));
}

/// What a settlement takes for granted is its own; the next one over never
/// heard of it. An idea passes in talk (with trust) or by seeing it done, even
/// among those with no words for it; a rewording grows from it; someone who
/// distrusts the teller stands against it; unattended, it fades.
#[test]
fn ideas_spread_differ_between_places_and_fade() {
    let w = world_with("ideas", 89, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "curious", &["Ben: dear friend", "Cal: enemy"], p);
    let ben = add_char(&w, "Ben", "curious", &["Ada: dear friend"], p + Vec3::new(5.0, 0.0, 0.0));
    let cal = add_char(&w, "Cal", "curious", &["Ada: rival, distrust"], p + Vec3::new(0.0, 0.0, 5.0));
    let far = add_char(&w, "Dov", "curious", &[], p + Vec3::new(400.0, 0.0, 0.0));
    let mut s = session(&w, 89, None);
    s.sim.player.pos = p;
    let (at, there) = (s.sim.cast.get(ada).unwrap().def.home, s.sim.cast.get(far).unwrap().def.home);
    s.sim.on_culture([at.x, at.z], &serde_json::json!({ "ideas": ["the first catch goes back to the water"] }));
    s.sim.on_culture([there.x, there.z], &serde_json::json!({ "ideas": ["nothing is owed to the dead"] }));
    let line = s.sim.culture_line(ben).unwrap_or_default();
    assert!(line.contains("first catch") && !line.contains("owed to the dead"), "{line}");
    assert!(s.sim.culture_line(far).unwrap_or_default().contains("owed to the dead"));
    // Someone comes to think something new.
    s.sim.decision_idea(ada, &serde_json::json!({ "text": "the hill hears those who ask it at dawn" }));
    let hill = s.sim.find_idea("the hill hears those who ask it at dawn").unwrap();
    for _ in 0..3 {
        s.sim.pass_idea(ada, ben);
        s.sim.pass_idea(ada, cal);
    }
    assert!(s.sim.ideas.conviction(ben, hill) > 0.2, "a friend takes it up: {}", s.sim.ideas.conviction(ben, hill));
    assert!(s.sim.ideas.conviction(cal, hill) < 0.0, "a rival stands against it: {}", s.sim.ideas.conviction(cal, hill));
    assert_eq!(s.sim.ideas.conviction(far, hill), 0.0, "nobody over there has heard");
    // Told on, it changes; the new one remembers where it came from.
    s.sim.decision_idea(ben, &serde_json::json!({ "text": "the hill answers only those who bring it something", "about": "the hill hears those who ask it" }));
    let child = s.sim.find_idea("the hill answers only those who bring it something").unwrap();
    assert_eq!(s.sim.ideas.list[&child].parent, Some(hill));
    // Seen done, it passes without a word.
    let silent = s.sim.ideas.conviction(far, hill);
    s.sim.cast.get_mut(far).unwrap().a.pos = s.sim.cast.get(ada).unwrap().a.pos + Vec3::new(3.0, 0.0, 0.0);
    s.sim.idea_practised(ada, hill);
    assert!(s.sim.ideas.conviction(far, hill) > silent, "watching is enough");
    // Unattended, it goes; a craft practised stays.
    s.sim.practise(ada, "carpentry");
    for _ in 0..4 {
        s.sim.practise(ada, "carpentry");
        s.sim.practise(ada, "carpentry");
    }
    assert!(s.sim.skill_band(ada, "make a stool with carpentry tools") >= 1);
    assert_eq!(s.sim.skill_band(ben, "make a stool with carpentry tools"), 0);
    assert!(s.sim.skills_line(ada).unwrap().contains("carpentry"));
    s.sim.t += crate::render::sky::DAY_SECONDS * 40.0;
    s.sim.fade_ideas(crate::render::sky::DAY_SECONDS * 40.0);
    assert_eq!(s.sim.ideas.conviction(ben, child), 0.0, "forgotten");
    assert!(s.sim.skills_line(ada).unwrap().contains("carpentry"), "the hands remember");
    // Saved with the world.
    s.save();
    let s2 = session(&w, 90, None);
    assert!(s2.sim.skills_line(ada).unwrap().contains("carpentry"));
}

/// Nobody's words but a script's say any of this: the engine has no idea what
/// it is. Someone means to do something at the pavilion with everyone: chairs
/// are fetched from the barn and set out in rows, people come at the hour,
/// and what was to be done there is done by those it was asked of. Word
/// travelled by talk; those who dislike them stay away.
#[test]
fn a_whole_village_sets_out_chairs_and_gathers() {
    let w = world_with("gather", 91, bare());
    let p = flat_spot(&w, 30.0);
    let hall = add_type(&w, &fixture("sims/hut.js").replacen("name: \"wooden hut\"", "name: \"pavilion\"", 1));
    let chair = add_type(&w, &fixture("sims/ball.js").replacen("name: \"leather ball\"", "name: \"chair\"", 1).replacen("bounce: 0.8", "bounce: 0.1", 1).replacen("\"ball\"", "\"seat\"", 1));
    let at = p + Vec3::new(20.0, 0.0, 0.0);
    place(&w, hall, at, 0.0);
    for i in 0..8 {
        place(&w, chair, p + Vec3::new(-14.0, 0.0, i as f32 * 1.5), 0.0);
    }
    let names = ["Ada", "Ben", "Cal", "Dot", "Eli", "Fay", "Gus", "Hal", "Ivy"];
    let ids: Vec<i64> = names.iter().enumerate().map(|(i, n)| add_char(&w, n, "friendly and warm", &["Ada: dear friend", "Ben: dear friend"], p + Vec3::new((i % 3) as f32 * 3.0, 0.0, (i / 3) as f32 * 3.0))).collect();
    let sour = add_char(&w, "Zed", "sour", &["Ada: enemy, hate", "Ben: enemy, hate"], p + Vec3::new(-3.0, 0.0, -3.0));
    let llm = thinks(&w, |user| {
        (user.contains("\"event\": \"reflect\"") && user.contains("\"character\": \"Ada\"")).then(|| r#"{"goal": "", "steps": [], "plan": {"what": "say our words before everyone", "why": "Ben and I have chosen each other", "place": "pavilion", "when_hours": 6, "idea": "two who choose each other say so before everyone", "tasks": [
            {"text": "set out chairs", "kind": "count", "what": "chair", "n": 8, "layout": "rows"},
            {"text": "come to the pavilion", "kind": "gather", "role": "everyone", "after": [0], "layout": "rows"},
            {"text": "say the words", "kind": "act", "role": "Ada", "after": [1], "steps": [{"do": "say", "text": "Before all of you, I choose Ben."}]},
            {"text": "answer", "kind": "act", "role": "Ben", "after": [2], "steps": [{"do": "say", "text": "And I, Ada."}]},
            {"text": "cheer", "kind": "act", "role": "everyone", "after": [3], "steps": [{"do": "gesture", "kind": "cheer"}]}
        ]}}"#.to_string())
    });
    let mut s = session(&w, 91, Some(llm));
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 40.0);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.33;
    let all = record(&mut s);
    assert!(run_until(&mut s, 700.0, |s| s.sim.plans.list.iter().any(|p| !p.tasks.is_empty())), "Ada set it going");
    assert!(run_until(&mut s, (day * 0.5) as f32, |s| !of(&all, "plan_done").is_empty() || s.sim.plans.list.iter().all(|p| !p.open())), "over: {:?}", of(&all, "task_done"));
    assert!(!of(&all, "plan_done").is_empty(), "it was finished: {:?} {:?}", of(&all, "task_done"), of(&all, "plan_lapsed"));
    let plan = s.sim.plans.list.first().unwrap();
    // The chairs stand in rows by the pavilion, not in the barn.
    let chairs: Vec<Vec3> = s.sim.things.live().filter(|t| s.sim.thing_name(t.id) == "chair").map(|t| t.pos).collect();
    assert_eq!(chairs.len(), 8, "every chair was moved");
    assert!(chairs.iter().all(|c| (*c - at).length() < 25.0), "by the pavilion: {chairs:?}");
    // Nearly all came (nobody was told to); the one who hates them didn't.
    let gathered = plan.tasks[1].claimed.len();
    assert!(gathered >= 7, "the village came: {gathered} of {}", ids.len());
    assert!(!plan.people.contains(&sour), "Zed stayed away");
    // And they did it in order, said what was asked, cheered.
    let said = of(&all, "said");
    assert!(said.iter().any(|e| e.text.contains("I choose Ben")) && said.iter().any(|e| e.text.contains("And I, Ada")), "{said:?}");
    let one = s.sim.find_idea("two who choose each other say so before everyone").unwrap();
    assert!(s.sim.ideas.holders(one).len() >= 5, "what it stood for spread: {:?}", s.sim.ideas.holders(one));
    sound(&s);
}

/// No word of what these plans are for is in the engine or its prompts.
#[test]
fn the_engine_knows_no_institution_by_name() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "tests") {
                    walk(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "tests.rs") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap().to_lowercase();
        for word in ["wedding", "funeral", "marriage", "mayor", "religion", "jail", "worship", "election"] {
            assert!(!text.contains(word), "{word} in {}", f.display());
        }
    }
}

/// Someone has died, and to those who hold with it the dead belong in the
/// ground: a grave is dug, two carry the body to it, it is covered, people
/// gather and a few words are said. All with verbs that were already there.
#[test]
fn the_dead_are_carried_and_buried_with_a_few_words() {
    let w = world_with("burial", 92, bare());
    let p = flat_spot(&w, 30.0);
    let oak = add_type(&w, &fixture("sims/hut.js").replacen("name: \"wooden hut\"", "name: \"old oak\"", 1));
    place(&w, oak, p + Vec3::new(22.0, 0.0, 0.0), 0.0);
    let ada = add_char(&w, "Ada", "kind and generous", &["Cid: dear friend", "Ben: dear friend"], p);
    let ben = add_char(&w, "Ben", "kind and generous", &["Cid: dear friend", "Ada: dear friend"], p + Vec3::new(4.0, 0.0, 0.0));
    let dot = add_char(&w, "Dot", "kind and generous", &["Ada: dear friend", "Ben: dear friend"], p + Vec3::new(0.0, 0.0, 4.0));
    let cid = add_char(&w, "Cid", "kind", &["Ada: dear friend"], p + Vec3::new(3.0, 0.0, 4.0));
    let llm = Llm::scripted(w.db.clone(), Arc::new(move |sys: &str, msgs: &[Msg]| {
        let user = msgs.last().map(|m| m.text.as_str()).unwrap_or("");
        if sys.contains("You decide what a character") {
            if user.contains("\"event\": \"reflect\"") && user.contains("\"character\": \"Ada\"") {
                return r#"{"goal": "", "steps": [], "plan": {"what": "lay Cid to rest", "place": "old oak", "tasks": [
                    {"text": "dig a grave", "kind": "act", "role": "Ada", "steps": [{"do": "do", "text": "dig a grave by the oak"}]},
                    {"text": "bring Cid", "kind": "count", "what": "body of Cid", "n": 1, "after": [0]},
                    {"text": "lay them in", "kind": "act", "role": "Ben", "after": [1], "steps": [{"do": "do", "text": "lay Cid in the grave and cover them", "on": "body of Cid"}]},
                    {"text": "come and stand", "kind": "gather", "role": "everyone", "after": [2], "layout": "ring"},
                    {"text": "say a few words", "kind": "act", "role": "Ada", "after": [3], "steps": [{"do": "say", "text": "Rest now, Cid."}]}
                ]}}"#.into();
            }
            return r#"{"goal": "", "steps": []}"#.into();
        }
        if sys.contains("physics and common sense") {
            if user.contains("dig a grave") {
                return r#"{"narration": "Ada digs.", "ground": [{"depth_m": 1.2, "wide_m": 2, "sides": "sheer"}]}"#.into();
            }
            if user.contains("lay Cid in the grave") {
                return r#"{"narration": "Ben lays them in and covers them.", "remove": ["target"]}"#.into();
            }
        }
        "{}".into()
    }));
    let mut s = session(&w, 92, Some(llm));
    s.sim.cfg.hunting = true;
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 40.0);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.33;
    let all = record(&mut s);
    s.step(0.1);
    s.sim.kill(cid, "taken in the night", None);
    let body = s.sim.things.live().find(|t| t.origin.remains == Some(cid)).map(|t| t.id).expect("a body");
    assert!(!s.sim.things.get(body).unwrap().liftable(1), "too heavy for one");
    assert!(run_until(&mut s, (day * 0.45) as f32, |s| !of(&all, "plan_done").is_empty()), "done: {:?} {:?} {:?}", of(&all, "task_done").iter().map(|e| e.text.clone()).collect::<Vec<_>>(), of(&all, "together"), s.sim.plans.list.first().map(|p| p.status));
    assert!(!of(&all, "together").is_empty(), "two carried them");
    assert!(s.sim.things.get(body).is_none(), "they are in the ground");
    assert!(of(&all, "said").iter().any(|e| e.text.contains("Rest now")));
    let plan = s.sim.plans.list.first().unwrap();
    assert!(plan.people.contains(&ada) && plan.people.contains(&ben) && plan.people.contains(&dot));
    sound(&s);
}

/// What someone large makes goes up over time: cut away above how far it has
/// come, in collision and on screen alike. Two raise it faster than one. Left
/// half built, it stays so across a save. Finished, it is whole.
#[test]
fn something_large_goes_up_over_time_and_survives_a_save() {
    let w = world_with("site", 93, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "kind and crafty, a carpenter", &["Ben: dear friend"], p);
    let ben = add_char(&w, "Ben", "kind", &["Ada: dear friend"], p + Vec3::new(4.0, 0.0, 0.0));
    let hut = fixture("sims/hut.js").replacen("name: \"wooden hut\"", "name: \"long house\"", 1);
    let script = move |w: &W| {
        let hut = hut.clone();
        Llm::scripted(w.db.clone(), Arc::new(move |sys: &str, msgs: &[Msg]| {
            let user = msgs.last().map(|m| m.text.as_str()).unwrap_or("");
            if sys.contains("You decide what a character") {
                if user.contains("\"event\": \"reflect\"") && user.contains("\"character\": \"Ada\"") {
                    return r#"{"goal": "", "steps": [], "plan": {"what": "raise a long house", "tasks": [{"text": "build it", "kind": "build", "what": "a long house"}]}}"#.into();
                }
                return r#"{"goal": "", "steps": []}"#.into();
            }
            if sys.contains("physics and common sense") {
                return r#"{"narration": "Ada lays out the first posts.", "practice": "carpentry", "make": [{"text": "a long house"}]}"#.into();
            }
            if user.contains("is making something in the world") {
                return format!("```json\n{{\"summary\": \"it\", \"reuse\": null, \"placements\": [{{\"right\": 0, \"forward\": 6}}]}}\n```\n```js\n{hut}\n```");
            }
            r#"{"lines": []}"#.into()
        }))
    };
    let mut s = session(&w, 93, Some(script(&w)));
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 30.0);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.33;
    let all = record(&mut s);
    let site = |s: &Session| s.sim.things.live().find(|t| t.origin.site.is_some()).map(|t| (t.id, t.origin.site.clone().unwrap()));
    assert!(run_until(&mut s, 900.0, |s| site(s).is_some()), "it was begun: {:?}", of(&all, "plan_started"));
    assert_eq!(s.sim.plans.list[0].tasks.len(), 1);
    assert!(matches!(s.sim.plans.list[0].tasks[0].kind, crate::sim::plans::TaskKind::Build { thing: Some(_), .. }), "the task knows its site");
    let (id, _) = site(&s).unwrap();
    let solid_at = |s: &Session, y: f32| {
        let th = s.sim.things.get(id).unwrap();
        let ty = s.sim.snap.type_of(th.type_id).unwrap().clone();
        let g = crate::sim::render::thing_inst(th, &ty, [0.0; 4]);
        g.sdf(&ty.ct, th.pos + Vec3::new(2.0, y, 0.0)) < 0.2
    };
    // Barely begun, there are no walls at head height.
    assert!(!solid_at(&s, 1.8), "not up yet");
    assert!(run_until(&mut s, 900.0, |s| site(s).is_some_and(|(_, x)| x.progress > 0.5)), "work goes on: {:?}", site(&s));
    assert!(solid_at(&s, 0.5), "the lower part stands");
    s.save();
    let saved = site(&s).unwrap().1.progress;
    drop(s);
    let mut s = session(&w, 94, Some(script(&w)));
    let back = site(&s).expect("still a site after a load");
    assert!((back.1.progress - saved).abs() < 0.05);
    assert!(run_until(&mut s, 1200.0, |s| site(s).is_none()), "finished");
    let th = s.sim.things.get(id).unwrap();
    assert!(th.shape.cuts.is_empty(), "whole");
    assert!(s.sim.skills_line(ada).is_some_and(|l| l.contains("carpentry")), "Ada's hands learned");
    assert_eq!(th.origin.owner, Some(ActorId::Npc(ada).code()));
    let _ = ben;
    sound(&s);
}

/// A closed wall holds: a night walker can't get at the one behind it.
#[test]
fn a_closed_wall_stops_a_walker() {
    let w = world_with("wall", 94, bare());
    let p = flat_spot(&w, 40.0);
    let ring = add_type(&w, r#"export const meta = { name: "ring wall", bounds: [8.0, 4.0, 8.0], tags: ["building"], props: { mass: 5000 } };
export function sdf(x, y, z, k) { return max(abs(sqrt(x * x + z * z) - 7.0) - 0.6, abs(y - 2.0) - 2.0); }
export function color(x, y, z, k) { return rgb(120, 110, 100); }
"#);
    place(&w, ring, p, 0.0);
    let mut s = session(&w, 94, None);
    s.sim.cfg.difficulty = 1;
    s.sim.player.pos = ground(&w, p.x, p.z);
    s.sim.t = before_dusk(1.0, 2.0);
    let all = record(&mut s);
    s.run(6.0, 0.1);
    let dark = the_dark(&s);
    assert!(!dark.is_empty());
    for id in s.sim.cast.npcs.iter().filter(|n| n.species.hostile).map(|n| n.def.id).collect::<Vec<_>>() {
        s.sim.cast.get_mut(id).unwrap().a.pos = p + Vec3::new(300.0, 0.0, 300.0);
        s.sim.cast.get_mut(id).unwrap().think_at = f64::MAX;
    }
    let out = ground(&w, p.x + 18.0, p.z);
    s.sim.cast.get_mut(dark[0]).unwrap().a.pos = out;
    s.run(150.0, 0.1);
    let at = s.sim.cast.get(dark[0]).unwrap().a.pos;
    let flat = Vec3::new(at.x - p.x, 0.0, at.z - p.z).length();
    assert!(flat > 6.5, "it never got inside: {flat:.1} m");
    assert!(of(&all, "touched").is_empty(), "nor reached them");
}

/// Whose a thing is matters: taking it unasked is seen and felt, buying it
/// makes it the buyer's (for what they hold, or owing), and what isn't yours
/// you can't lock. A claim counts for as many as hold it, and falls as they
/// stop holding it.
#[test]
fn what_is_whose_and_who_is_what() {
    let w = world_with("claims", 95, bare());
    let p = flat_spot(&w, 30.0);
    let door = builtin_id(&w, "door");
    let d = place(&w, door, p + Vec3::new(0.0, 0.0, -2.0), 0.0);
    let ola = add_char(&w, "Ola", "kind", &["Ben: friend"], p);
    let ben = add_char(&w, "Ben", "kind", &["Ola: friend"], p + Vec3::new(2.0, 0.0, 0.0));
    let cal = add_char(&w, "Cal", "kind", &["Ola: friend"], p + Vec3::new(-2.0, 0.0, 0.0));
    let mut s = session(&w, 95, None);
    calm(&mut s);
    s.sim.t = crate::render::sky::DAY_SECONDS * 1.4;
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 60.0);
    let all = record(&mut s);
    let stick = s.sim.type_by_name("stick").unwrap().id;
    let goods = |s: &mut Session, at: Vec3| {
        let id = s.sim.spawn_thing(stick, at, 0.0, 1.0, Default::default(), true).unwrap();
        s.sim.things.get_mut(id).unwrap().origin.owner = Some(ActorId::Npc(ola).code());
        id
    };
    // Seen taking what is Ola's: Ola and a friend of hers feel it.
    let cloak = goods(&mut s, p + Vec3::new(2.0, 0.0, 0.5));
    let trust = s.sim.social.rel(ActorId::Npc(cal), ActorId::Npc(ben)).map(|r| r.trust).unwrap_or(0.0);
    s.sim.act(ActorId::Npc(ben), Action::Hold { target: Target::Thing(cloak) }).unwrap();
    assert!(!of(&all, "took").is_empty());
    assert!(s.sim.social.anger(ActorId::Npc(ola), ActorId::Npc(ben)) > 0.2, "Ola is angry");
    assert!(s.sim.social.rel(ActorId::Npc(cal), ActorId::Npc(ben)).unwrap().trust < trust, "Cal saw");
    s.sim.act(ActorId::Npc(ben), Action::Drop).unwrap();
    // Asked for, with nothing to pay: it is Cal's, and Cal owes for it.
    let bowl = goods(&mut s, p + Vec3::new(-2.0, 0.0, 0.5));
    s.sim.act(ActorId::Npc(cal), Action::Buy { target: Target::Thing(bowl), pay: Some("a day's work".into()) }).unwrap();
    assert_eq!(s.sim.things.get(bowl).unwrap().origin.owner, Some(ActorId::Npc(cal).code()));
    assert!(of(&all, "took").len() == 1, "no theft in that");
    let owed = s.sim.claims.iter().find(|c| c.who == cal && c.word.contains("owes Ola")).expect("a debt");
    assert!(s.sim.ideas.conviction(ola, owed.idea) > 0.2 && s.sim.ideas.conviction(cal, owed.idea) > 0.2, "both know it");
    // And someone she has hurt won't get a sale.
    let another = goods(&mut s, p + Vec3::new(2.0, 0.0, 0.5));
    assert!(s.sim.act(ActorId::Npc(ben), Action::Buy { target: Target::Thing(another), pay: None }).is_err(), "Ola won't sell to the one who stole from her");
    // Locked by her, shut to others.
    s.sim.cast.get_mut(ola).unwrap().a.pos = ground(&w, p.x, p.z - 0.6);
    s.sim.cast.get_mut(ben).unwrap().a.pos = ground(&w, p.x + 0.4, p.z - 0.6);
    s.sim.act(ActorId::Npc(ola), Action::Lock { target: Target::Instance(d), open: false }).unwrap();
    assert!(s.sim.act(ActorId::Npc(ben), Action::Open { target: Target::Instance(d), close: false }).is_err(), "locked to Ben");
    assert!(s.sim.act(ActorId::Npc(ben), Action::Lock { target: Target::Instance(d), open: true }).is_err(), "not his to unlock");
    s.sim.act(ActorId::Npc(ola), Action::Open { target: Target::Instance(d), close: false }).expect("open to Ola");
    // A claim is worth what people hold it to be worth.
    s.sim.decision_claim(ben, &serde_json::json!({ "who": "Ola", "is": "the one who decides here" }));
    let c = s.sim.claims.iter().find(|c| c.who == ola && c.word.contains("decides")).unwrap().clone();
    assert_eq!(s.sim.accepted(&c), (1, 3), "one holds it");
    s.sim.ideas.hold(ola, c.idea, 0.5, s.sim.t, None);
    s.sim.ideas.hold(cal, c.idea, 0.5, s.sim.t, None);
    assert_eq!(s.sim.accepted(&c).0, 3, "all do now");
    assert!(s.sim.standing_words(ola).unwrap().contains("the one who decides here by 3 of the 3"));
    assert!(s.sim.decide_context(cal, "x").contains("the one who decides here"), "and everyone is told so");
    for x in [ben, cal, ola] {
        s.sim.ideas.hold(x, c.idea, -1.5, s.sim.t, None);
    }
    assert_eq!(s.sim.standing(ola), 0.0, "nobody holds it any more, so it is nothing");
    // Saved with the world.
    s.save();
    let s2 = session(&w, 96, None);
    assert_eq!(s2.sim.claims.len(), s.sim.claims.len());
    assert_eq!(s2.sim.things.get(bowl).unwrap().origin.owner, Some(ActorId::Npc(cal).code()));
}

/// A plan with no end comes round every day: someone keeps a stall, day
/// after day, and that is all that makes it one.
#[test]
fn a_plan_with_no_end_comes_round_every_day() {
    let w = world_with("stall", 97, bare());
    let p = flat_spot(&w, 30.0);
    let stall = add_type(&w, &fixture("sims/hut.js").replacen("name: \"wooden hut\"", "name: \"stall\"", 1));
    place(&w, stall, p + Vec3::new(10.0, 0.0, 0.0), 0.0);
    let ola = add_char(&w, "Ola", "kind", &[], p);
    let mut s = session(&w, 97, None);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.3;
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 40.0);
    let all = record(&mut s);
    let id = s.sim.start_plan(ola, &serde_json::json!({ "what": "keep a stall", "place": "stall", "standing": true, "tasks": [
        {"text": "open up", "kind": "gather", "n": 1, "role": "Ola", "every": [8, 16]}
    ]})).expect("a plan");
    assert!(s.sim.plans.get(id).unwrap().standing);
    for d in 1..3 {
        s.sim.t = day * d as f64 + day * 0.33;
        let n = of(&all, "task_done").len();
        assert!(run_until(&mut s, 400.0, |_| of(&all, "task_done").len() > n), "it came round on day {d}");
    }
    assert!(s.sim.plans.get(id).unwrap().open(), "and it goes on");
    let at = s.sim.cast.get(ola).unwrap().a.pos;
    assert!((at - (p + Vec3::new(10.0, 0.0, 0.0))).length() < 12.0, "Ola is at the stall");
}

/// A place keeps its story. Out of sight, it goes on: what they set out to
/// build goes up, and young come, with nobody walking about to do it.
#[test]
fn a_place_out_of_sight_goes_on_and_keeps_a_chronicle() {
    let w = world_with("far", 98, bare());
    let far = flat_spot(&w, 1500.0);
    let hut = add_type(&w, &fixture("sims/hut.js"));
    let h = place(&w, hut, far + Vec3::new(8.0, 0.0, 0.0), 0.0);
    let ada = add_char(&w, "Ada", "warm", &["Ben: wife"], far);
    let ben = add_char(&w, "Ben", "warm", &["Ada: husband"], far + Vec3::new(2.0, 0.0, 0.0));
    let mut s = session(&w, 98, None);
    let day = crate::render::sky::DAY_SECONDS;
    s.sim.t = day * 1.3;
    s.sim.cfg.life_speed = 4.0;
    s.sim.player.pos = w.spawn;
    s.sim.wake_places();
    assert!(!s.sim.chronicle.places.iter().any(|p| p.awake), "nobody near");
    let site = s.sim.begin_site(ada, h).expect("a site");
    let plan = s.sim.start_plan(ada, &serde_json::json!({ "what": "raise the hut", "tasks": [{ "text": "work on it", "kind": "build", "what": "wooden hut", "thing": site }] })).unwrap();
    assert!(s.sim.plans.get(plan).unwrap().open());
    let from = s.sim.cast.get(ada).unwrap().a.pos;
    let all = record(&mut s);
    for _ in 0..(day * 2.0 / 60.0) as usize {
        s.sim.t += 60.0;
        s.sim.step_chronicle();
    }
    assert!(s.sim.things.get(site).unwrap().origin.site.is_none(), "it was finished, with nobody near");
    assert!(of(&all, "plan_done").len() == 1);
    assert!(s.sim.cast.npcs.iter().any(|n| n.parents.contains(&ben)), "and a child came");
    assert_eq!(s.sim.cast.get(ada).unwrap().a.pos, from, "and nobody walked anywhere");
    assert!(!s.sim.chronicle.places[0].pages.is_empty(), "written down: {:?}", s.sim.chronicle.places[0].today);
    assert!(s.sim.chronicle.places[0].pages.iter().any(|p| p.text.contains("raise the hut")), "{:?}", s.sim.chronicle.places[0].pages);
    // Come back: all of it runs, however far anyone wandered.
    s.sim.player.pos = far;
    s.sim.wake_places();
    assert!(s.sim.cast.get(ada).unwrap().place_awake);
    s.save();
    assert!(!session(&w, 99, None).sim.chronicle.places[0].pages.is_empty());
}

/// One place goes against another. With nobody there to see, numbers tell it:
/// people die, and nobody forgets. In sight, those who go really go, and
/// really fight.
#[test]
fn two_places_come_to_blows() {
    let w = world_with("war", 99, bare());
    let a = flat_spot(&w, 30.0);
    let b = a + Vec3::new(240.0, 0.0, 0.0);
    let ours: Vec<i64> = (0..4).map(|i| add_char(&w, &format!("Ash{i}"), "brave and bold", &[], a + Vec3::new(i as f32 * 2.0, 0.0, 0.0))).collect();
    let theirs: Vec<i64> = (0..4).map(|i| add_char(&w, &format!("Elm{i}"), "brave and bold", &[], ground(&w, b.x + i as f32 * 2.0, b.z))).collect();
    let day = crate::render::sky::DAY_SECONDS;
    // Out of sight.
    let mut s = session(&w, 99, None);
    s.sim.t = day * 1.33;
    s.sim.cfg.hunting = true;
    s.sim.player.pos = a + Vec3::new(0.0, 0.0, 3000.0);
    s.sim.wake_places();
    s.sim.chronicle.places[1].name = "Elm".into();
    let all = record(&mut s);
    s.sim.start_plan(ours[0], &serde_json::json!({ "what": "go against Elm", "tasks": [{ "text": "go and fight", "kind": "fight", "against": "Elm" }] })).unwrap();
    for _ in 0..(day * 0.5 / 60.0) as usize {
        s.sim.t += 60.0;
        s.sim.step_chronicle();
    }
    assert_eq!(of(&all, "battle").len(), 1, "it was fought");
    assert!(ours.iter().chain(theirs.iter()).any(|c| s.sim.cast.get(*c).unwrap().dead), "people died: {:?} {:?}", of(&all, "battle"), s.sim.chronicle.places.iter().map(|p| (p.at, p.name.clone())).collect::<Vec<_>>());
    let (x, y) = (ours.iter().find(|c| !s.sim.cast.get(**c).unwrap().dead), theirs.iter().find(|c| !s.sim.cast.get(**c).unwrap().dead));
    if let (Some(x), Some(y)) = (x, y) {
        assert!(s.sim.social.anger(ActorId::Npc(*x), ActorId::Npc(*y)) > 0.2, "nobody forgets");
    }
    drop(s);
    // In sight: a fresh world, the same two places.
    let mut s = session(&w, 100, None);
    s.sim.t = day * 1.33;
    s.sim.cfg.hunting = true;
    s.sim.player.pos = a + Vec3::new(120.0, 0.0, 30.0);
    for c in ours.iter().chain(theirs.iter()) {
        let n = s.sim.cast.get_mut(*c).unwrap();
        n.dead = false;
    }
    s.step(0.1);
    s.sim.wake_places();
    let all = record(&mut s);
    let plan = s.sim.start_plan(ours[0], &serde_json::json!({ "what": "go against the next place", "tasks": [{ "text": "go and fight", "kind": "fight", "against": "Elm" }] })).unwrap();
    for c in &ours[1..] {
        s.sim.claim(*c, plan, 0);
    }
    let hit = run_until(&mut s, 600.0, |_| of(&all, "struck").iter().any(|e| matches!(e.actor, Some(ActorId::Npc(c)) if ours.contains(&c))));
    assert!(hit, "they went and struck: {:?}", s.sim.cast.get(ours[0]).map(|n| (n.a.pos, n.doing.clone())));
    assert!(of(&all, "struck").iter().any(|e| matches!(e.actor, Some(ActorId::Npc(c)) if theirs.contains(&c))) || run_until(&mut s, 120.0, |_| of(&all, "struck").iter().any(|e| matches!(e.actor, Some(ActorId::Npc(c)) if theirs.contains(&c)))), "and were struck back");
    sound(&s);
}

/// A blow by accident between two who love each other is forgiven, not
/// answered; a quarrel between two someone loves is not theirs to join. (First
/// found in Maple Cove, where a thrown basket ended in a beating.)
#[test]
fn those_who_love_each_other_dont_come_to_blows_by_reflex() {
    let w = world_with("love", 101, bare());
    let p = flat_spot(&w, 30.0);
    let owen = add_char(&w, "Owen", "brave and bold", &["Grace: wife"], p);
    let grace = add_char(&w, "Grace", "brave and bold", &["Owen: husband"], p + Vec3::new(1.5, 0.0, 0.0));
    let pip = add_being(&w, "Pip", "dog", &["Owen: owner", "Grace: owner"], p + Vec3::new(0.0, 0.0, 3.0));
    let far = add_char(&w, "Zed", "brave and bold", &[], p + Vec3::new(-2.0, 0.0, -2.0));
    let mut s = session(&w, 101, None);
    s.sim.cfg.hunting = true;
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 30.0);
    s.sim.t = crate::render::sky::DAY_SECONDS * 1.4;
    let all = record(&mut s);
    s.sim.take_blow(crate::sim::tool::Blow { by: Some(ActorId::Npc(owen)), to: ActorId::Npc(grace), hurt: 0.1, push: Vec3::ZERO, how: "hit by a thrown basket".into(), told: "Owen hit Grace with a thrown basket".into(), felt: String::new(), weapon: None, mass: 2.0, speed: 5.0, motion: "thrown" });
    s.run(120.0, 0.1);
    let struck = of(&all, "struck");
    assert_eq!(struck.len(), 1, "nobody answered it: {:?}", struck.iter().map(|e| e.text.clone()).collect::<Vec<_>>());
    assert!(!s.sim.cast.get(grace).unwrap().dead);
    let _ = (pip, far);
}

/// A stranger who hurts someone gets a few blows, not a killing: anger lets
/// out as it lands, and people stop when the other has had enough.
#[test]
fn a_fight_stops_short_of_a_killing() {
    let w = world_with("fight", 102, bare());
    let p = flat_spot(&w, 30.0);
    let ada = add_char(&w, "Ada", "brave and bold", &[], p);
    let zed = add_char(&w, "Zed", "timid, nervous", &[], p + Vec3::new(1.2, 0.0, 0.0));
    let mut s = session(&w, 102, None);
    s.sim.cfg.hunting = true;
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 30.0);
    s.sim.t = crate::render::sky::DAY_SECONDS * 1.4;
    s.sim.take_blow(crate::sim::tool::Blow { by: Some(ActorId::Npc(zed)), to: ActorId::Npc(ada), hurt: 0.4, push: Vec3::ZERO, how: "hit by Zed".into(), told: "Zed hit Ada".into(), felt: String::new(), weapon: None, mass: 2.0, speed: 5.0, motion: "fist" });
    s.run(300.0, 0.1);
    assert!(!s.sim.cast.get(zed).unwrap().dead, "Zed lives");
    assert!(s.sim.social.anger(ActorId::Npc(ada), ActorId::Npc(zed)) < 0.5);
}

#[test]
fn what_is_too_heavy_for_two_stays_put_and_nobody_keeps_trying() {
    let w = world_with("heavy-joint", 91, bare());
    let p = flat_spot(&w, 30.0);
    let post = place(&w, add_type(&w, &fixture("physics/sword.js")), p + Vec3::new(1.0, 0.0, 1.0), 0.0);
    let a = add_char(&w, "Ada", "A worker.", &[], p);
    let b = add_char(&w, "Bram", "A worker.", &[], p + Vec3::new(2.0, 0.0, 0.0));
    let mut s = session(&w, 91, None);
    s.sim.player.pos = p + Vec3::new(200.0, 0.0, 0.0);
    s.step(0.1);
    let id = s.sim.liven(&Target::Instance(post)).unwrap();
    s.sim.things.get_mut(id).unwrap().props[P_MASS] = 2000.0;
    s.sim.start_joint(crate::sim::social::JointKind::Carry { thing: id, dest: p + Vec3::new(10.0, 0.0, 10.0) }, ActorId::Npc(a), ActorId::Npc(b));
    s.run(2.0, 0.1);
    assert!(s.sim.social.joints.is_empty(), "they don't keep at it");
    assert!(events(&s.sim, "plan_failed").iter().all(|e| !e.text.contains("heavy")));
}

#[test]
fn an_idea_put_another_way_is_the_same_idea() {
    let w = world_with("reworded", 92, bare());
    let a = add_char(&w, "Ada", "A thinker.", &[], flat_spot(&w, 30.0));
    let mut s = session(&w, 92, None);
    let say = |x: &str| serde_json::json!({ "text": x });
    s.sim.decision_idea(a, &say("A village this quiet ought to have a proper general store that sells honey and apples under one roof, so folk need not walk far for them."));
    s.sim.decision_idea(a, &say("A quiet village like this should have one general store where honey and apples sit together, so no one walks far for them."));
    assert_eq!(s.sim.ideas.list.len(), 1, "one idea");
    s.sim.decision_idea(a, &say("The sea takes what it is owed and a sensible person never argues."));
    assert_eq!(s.sim.ideas.list.len(), 2, "another is another");
}

/// Whoever is to blame may say it was someone else, unless they are kind;
/// a witness isn't taken in, and thinks less of them.
#[test]
fn the_guilty_lie_and_witnesses_see_through_it() {
    let w = world_with("lies", 93, bare());
    let p = flat_spot(&w, 30.0);
    let dale = add_char(&w, "Dale", "A shopkeeper.", &[], p);
    let june = add_char(&w, "June", "A postmistress.", &[], p + Vec3::new(2.0, 0.0, 0.0));
    let saw = add_char(&w, "Saw", "A neighbour.", &[], p + Vec3::new(4.0, 0.0, 0.0));
    let _ = add_char(&w, "Zed", "A stranger.", &[], p + Vec3::new(6.0, 0.0, 0.0));
    let mut s = session(&w, 93, None);
    s.step(0.1);
    s.sim.cast.get_mut(dale).unwrap().traits.generous = 0.0;
    let all = record(&mut s);
    use crate::sim::beliefs::{Claim, Source};
    let fire = Claim::Cause { incident: 1, noun: "fire".into(), what: "the lit lamp".into(), by: Some("Dale".into()) };
    let key = fire.key();
    s.sim.believe(dale, fire.clone(), Source::Saw, 1.0, 0.9);
    s.sim.believe(saw, fire.clone(), Source::Saw, 1.0, 0.9);
    s.sim.pass_belief(dale, june);
    let told = s.sim.beliefs.get(june, &key).cloned().expect("June heard");
    assert!(told.twisted && told.claim != fire, "{told:?}");
    let before = s.sim.social.rel(ActorId::Npc(saw), ActorId::Npc(dale)).map(|r| r.trust).unwrap_or(0.0);
    s.sim.pass_belief(dale, saw);
    assert!(s.sim.beliefs.get(saw, &key).is_some_and(|b| b.claim == fire), "the witness keeps what they saw");
    assert!(s.sim.social.rel(ActorId::Npc(saw), ActorId::Npc(dale)).unwrap().trust < before);
    assert!(!of(&all, "caught_lying").is_empty());
}

/// A throw that goes astray hurts, but it is nobody's blow; one that was
/// meant is.
#[test]
fn a_throw_that_goes_astray_is_nobodys_blow() {
    let w = world_with("stray", 94, bare());
    let p = flat_spot(&w, 30.0);
    let box_at = place(&w, add_type(&w, &fixture("physics/crate.js")), p + Vec3::new(1.0, 0.0, 1.0), 0.0);
    let a = ActorId::Npc(add_char(&w, "Anna", "A girl.", &[], p));
    let b = ActorId::Npc(add_char(&w, "Nico", "A boy.", &[], p + Vec3::new(6.0, 0.0, 0.0)));
    let c = ActorId::Npc(add_char(&w, "Enzo", "A porter.", &[], p + Vec3::new(3.0, 0.0, 0.0)));
    let mut s = session(&w, 94, None);
    s.step(0.1);
    let id = s.sim.liven(&Target::Instance(box_at)).unwrap();
    let t = s.sim.t;
    let th = s.sim.things.get_mut(id).unwrap();
    th.props[P_MASS] = 5.0;
    th.thrown_by = Some((a, t));
    th.aimed_at = Some(b);
    s.sim.flying_hit(id, c, 8.0, Vec3::X);
    assert_eq!(s.sim.social.anger(c, a), 0.0);
    assert_eq!(s.sim.social.fear(c, a), 0.0);
    s.sim.things.get_mut(id).unwrap().aimed_at = Some(c);
    s.sim.flying_hit(id, c, 8.0, Vec3::X);
    assert!(s.sim.social.anger(c, a) > 0.0, "this one was meant");
}

/// Two who ask each other at once carry it once, and nobody else takes hold.
#[test]
fn one_load_one_pair() {
    let w = world_with("one-load", 95, bare());
    let p = flat_spot(&w, 30.0);
    let box_at = place(&w, add_type(&w, &fixture("physics/crate.js")), p + Vec3::new(1.0, 0.0, 1.0), 0.0);
    let [a, b, c, d] = ["Ada", "Bram", "Cleo", "Dan"].map(|n| ActorId::Npc(add_char(&w, n, "A worker.", &[], p)));
    let mut s = session(&w, 95, None);
    s.step(0.1);
    let id = s.sim.liven(&Target::Instance(box_at)).unwrap();
    let th = s.sim.things.get_mut(id).unwrap();
    th.props[P_MASS] = 300.0;
    th.anchored = false;
    s.sim.propose(a, b, "carry", Some(id)).unwrap();
    s.sim.propose(b, a, "carry", Some(id)).unwrap();
    s.sim.answer(b, Some(a), true).unwrap();
    s.sim.answer(a, Some(b), true).unwrap();
    assert_eq!(s.sim.social.joints.len(), 1);
    assert!(s.sim.propose(c, d, "carry", Some(id)).is_err());
}

/// Someone who struck once is feared for days, but run from only while it
/// could happen again.
#[test]
fn someone_feared_and_calm_is_not_run_from() {
    let w = world_with("calm", 96, bare());
    let p = flat_spot(&w, 30.0);
    let me = ActorId::Npc(add_char(&w, "Ada", "A neighbour.", &[], p));
    let o = ActorId::Npc(add_char(&w, "Enzo", "A porter.", &[], p + Vec3::new(2.0, 0.0, 0.0)));
    let mut s = session(&w, 96, None);
    s.step(0.1);
    s.sim.social.add_fear(me, o, 0.8);
    s.sim.social.struck_at.insert(o.code(), s.sim.t);
    assert!(s.sim.menace(me, o) > 0.0);
    s.sim.t += crate::render::sky::DAY_SECONDS / 6.0;
    assert_eq!(s.sim.menace(me, o), 0.0);
    assert!(s.sim.social.fear(me, o) > 0.0, "it stays in mind");
}

/// Something everyone does together is over a while after the first of them
/// did it, however many never got round to it.
#[test]
fn everyones_moment_passes() {
    let w = world("moment", 91);
    let c = dry_spot(&w, 8.0, 0.5);
    let ids: Vec<i64> = (0..5).map(|i| add_char(&w, &format!("P{i}"), "calm", &[], c + Vec3::new(i as f32, 0.0, 3.0))).collect();
    let mut s = session(&w, 91, None);
    let id = s.sim.start_plan(ids[0], &serde_json::json!({ "what": "eat together", "place": "here", "tasks": [{ "text": "eat", "role": "everyone", "kind": "act", "steps": [] }, { "text": "clear up", "kind": "words", "after": [0] }] })).expect("a plan");
    s.run(6.0, 0.1);
    let (done, claimed) = { let x = &s.sim.plans.get(id).unwrap().tasks[0]; (x.done, x.claimed.len()) };
    assert!(!done && claimed >= 3, "everyone is in on it: {claimed}");
    let t = s.sim.t;
    s.sim.task_done_by(ids[0], id, 0);
    assert!(!s.sim.plans.get(id).unwrap().tasks[0].done, "one of them isn't everyone");
    s.sim.t = t + 2.0 * crate::render::sky::DAY_SECONDS / 24.0;
    s.sim.step_plans();
    assert!(s.sim.plans.get(id).unwrap().tasks[0].done, "the moment has passed");
}

/// A cat called Pumpkin is not what they mean by eating a pumpkin.
#[test]
fn the_pet_called_what_they_want_to_eat_is_safe() {
    let w = world_with("pumpkin", 96, bare());
    let p = flat_spot(&w, 30.0);
    let crate_at = place(&w, add_type(&w, &fixture("physics/crate.js")), p + Vec3::new(1.0, 0.0, 0.0), 0.0);
    let walt = ActorId::Npc(add_char(&w, "Walt", "A sailor.", &[], p));
    add_char(&w, "Crate", "A cat.", &[], p + Vec3::new(0.5, 0.0, 0.0));
    let mut s = session(&w, 96, None);
    s.step(0.1);
    let id = s.sim.liven(&Target::Instance(crate_at)).unwrap();
    s.sim.things.get_mut(id).unwrap().props[P_EDIBLE] = 1.0;
    s.sim.act(walt, Action::Eat { target: Some(Target::Name("crate".into())) }).expect("the thing, not the cat");
}

/// Handed something with their hands full, they put down what they hold.
#[test]
fn offered_something_they_set_down_what_they_hold() {
    let w = world_with("hands", 97, bare());
    let p = flat_spot(&w, 30.0);
    let ty = add_type(&w, &fixture("physics/spade.js"));
    let (one, two) = (place(&w, ty, p + Vec3::new(0.5, 0.0, 0.0), 0.0), place(&w, ty, p + Vec3::new(1.0, 0.0, 0.0), 0.0));
    let a = ActorId::Npc(add_char(&w, "Rosie", "A baker.", &["Hattie: friend"], p));
    let b = ActorId::Npc(add_char(&w, "Hattie", "A widow.", &["Rosie: friend"], p + Vec3::new(1.0, 0.0, 0.0)));
    let mut s = session(&w, 97, None);
    s.step(0.1);
    let (x, y) = (s.sim.liven(&Target::Instance(one)).unwrap(), s.sim.liven(&Target::Instance(two)).unwrap());
    s.sim.act(a, Action::Hold { target: Target::Thing(x) }).unwrap();
    s.sim.act(b, Action::Hold { target: Target::Thing(y) }).unwrap();
    let by = s.sim.actor(a).unwrap().pos + Vec3::new(0.8, 0.0, 0.0);
    s.sim.actor_mut(b).unwrap().pos = by;
    s.sim.act(a, Action::Give { to: Target::Actor(b) }).expect("she takes it");
    assert_eq!(s.sim.actor(b).unwrap().held, Some(x));
    assert_eq!(s.sim.actor(a).unwrap().held, None);
    assert!(s.sim.things.get(y).unwrap().holder.is_none());
}

/// Whoever someone means to win over is on their mind, however far off.
#[test]
fn who_their_goals_name_is_on_their_mind_out_of_sight() {
    let w = world_with("mind", 98, bare());
    let p = flat_spot(&w, 30.0);
    let clara = add_char(&w, "Clara", "A girl who draws.", &[], p);
    add_char(&w, "Finn O'Leary", "A fiddler.", &[], p + Vec3::new(80.0, 0.0, 0.0));
    add_char(&w, "Nell", "An innkeeper.", &[], p + Vec3::new(80.0, 0.0, 5.0));
    let mut s = session(&w, 98, None);
    s.step(0.1);
    assert_eq!(s.sim.on_mind_line(clara), None);
    use crate::sim::goals::{Source, Want};
    s.sim.add_goal(clara, Want::Words { text: "win Finn's heart".into() }, "win Finn's heart", "", 0.5, None, None, Source::Persona);
    let line = s.sim.on_mind_line(clara).expect("Finn");
    assert!(line.contains("Finn O'Leary") && !line.contains("Nell ("), "{line}");
    assert!(s.sim.decide_context(clara, "").contains("On your mind"));
}

/// Whether something wants two is for whoever has hold of it, however strong
/// the one who comes to help.
#[test]
fn the_strong_take_the_other_end_from_the_weak() {
    let w = world_with("ends", 99, bare());
    let p = flat_spot(&w, 30.0);
    let chair = place(&w, add_type(&w, &fixture("physics/crate.js")), p + Vec3::new(0.5, 0.0, 0.0), 0.0);
    let (a, b) = (ActorId::Npc(add_char(&w, "Abe", "An old man.", &[], p)), ActorId::Npc(add_char(&w, "Dale", "A strong man.", &[], p + Vec3::new(1.0, 0.0, 0.0))));
    let mut s = session(&w, 99, None);
    s.step(0.1);
    let id = s.sim.liven(&Target::Instance(chair)).unwrap();
    let weak = s.sim.strength(a);
    s.sim.actor_mut(b).unwrap().dims.mass *= 3.0;
    s.sim.things.get_mut(id).unwrap().props[P_MASS] = weak * 1.5;
    s.sim.things.get_mut(id).unwrap().anchored = false;
    let by = s.sim.things.get(id).unwrap().pos;
    s.sim.actor_mut(a).unwrap().pos = by;
    s.sim.actor_mut(b).unwrap().pos = by;
    s.sim.act(a, Action::Hold { target: Target::Thing(id) }).unwrap();
    s.sim.act(b, Action::Hold { target: Target::Thing(id) }).expect("the other end");
    assert_eq!(s.sim.things.get(id).unwrap().co_holder, Some(b));
}

/// Dark comes and the grown stay up a while, the sociable longest; children
/// go in, and in time so does everyone.
#[test]
fn an_evening_before_bed() {
    let w = world_with("evening", 100, bare());
    let p = flat_spot(&w, 30.0);
    let (a, b) = (add_char(&w, "Gus", "A publican.", &[], p), add_char(&w, "Hal", "A hermit.", &[], p + Vec3::new(2.0, 0.0, 0.0)));
    let mut s = session(&w, 100, None);
    s.step(0.1);
    s.sim.cast.get_mut(a).unwrap().traits.sociable = 0.9;
    s.sim.cast.get_mut(b).unwrap().traits.sociable = 0.1;
    use crate::render::sky::DAY_SECONDS;
    s.sim.t = DAY_SECONDS * 2.0 + DAY_SECONDS * 20.0 / 24.0;
    assert!(s.sim.evening_yet(a) && !s.sim.evening_yet(b), "at 20:00");
    s.sim.t = DAY_SECONDS * 2.0 + DAY_SECONDS * 23.0 / 24.0;
    assert!(!s.sim.evening_yet(a), "at 23:00");
}
