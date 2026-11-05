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
