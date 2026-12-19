//! Experiment: 50 villagers and 50 night walkers, all with pitchforks, on
//! flat ground at night. `cargo test --release battle -- --ignored --nocapture`

use super::*;

const PITCHFORK: &str = r#"export const meta = {
  name: "pitchfork", bounds: [0.15, 0.04, 1.0], tags: ["item"], props: { mass: 2.0 },
  tool: { grip: [0, 0, -0.2], tip: [0, 0, 0.98], motions: ["thrust"], sharp: 0.8 },
};
export function sdf(x, y, z, k) {
  let d = capsule(x, y, z, 0, 0, -0.95, 0, 0, 0.75, 0.018);
  d = min(d, capsule(x, y, z, -0.1, 0, 0.75, 0.1, 0, 0.75, 0.012));
  for (let i = -1; i <= 1; i++) d = min(d, capsule(x, y, z, i * 0.1, 0, 0.75, i * 0.1, 0, 0.98, 0.01));
  return d;
}
export function color(x, y, z, k) {
  if (z > 0.74) return rgb(150, 150, 160);
  return rgb(120, 90, 60);
}
"#;

#[test]
#[ignore]
fn battle_of_pitchforks() {
    let w = world_with("battle", 91, bare());
    let p = flat_spot(&w, 30.0);
    let fork = add_type(&w, PITCHFORK);
    let musket = add_type(&w, &fixture("physics/musket.js"));
    let mut people = Vec::new();
    for i in 0..50 {
        let at = ground(&w, p.x - 15.0 - (i / 10) as f32 * 1.5, p.z + (i % 10) as f32 * 1.5 - 7.0);
        people.push(add_char(&w, &format!("Villager {i}"), "brave, bold, a farmer", &[], at));
    }
    let mut s = session(&w, 91, None);
    s.sim.cfg.hunting = true;
    s.sim.store_species(crate::sim::night::walker_species());
    // Night walkers that go after people, not only the traveler.
    let mut sp = crate::sim::night::walker_species();
    sp.want = "human".into();
    let sp = Arc::new(sp);
    let mut dark = Vec::new();
    for i in 0..50 {
        let at = ground(&w, p.x + 15.0 + (i / 10) as f32 * 1.5, p.z + (i % 10) as f32 * 1.5 - 7.0);
        let persona = crate::world::Persona { name: format!("the night walker {i}"), species: "night walker".into(), ..Default::default() };
        dark.push(s.sim.add_being(persona, at, Default::default()).unwrap());
    }
    s.sim.t = before_dusk(1.0, -120.0);
    // The night's hunt is on (it starts at dusk, which this run starts past).
    s.sim.night.hunting = true;
    s.sim.player.pos = p + Vec3::new(0.0, 0.0, 50.0);
    s.step(0.1);
    calm(&mut s);
    let mut armed = 0;
    for (i, c) in people.iter().enumerate() {
        let at = s.sim.cast.get(*c).unwrap().a.pos;
        let id = s.sim.spawn_thing(if i % 6 == 0 && i < 48 { musket } else { fork }, at, 0.0, 1.0, Default::default(), false).unwrap();
        s.sim.hand_to(ActorId::Npc(*c), id);
        armed += s.sim.armed(ActorId::Npc(*c)).is_some() as usize;
    }
    for c in &people {
        let n = s.sim.cast.get_mut(*c).unwrap();
        n.foes.insert("night walker".into(), 0.9);
        n.think_at = 0.0;
    }
    for c in &dark {
        let n = s.sim.cast.get_mut(*c).unwrap();
        n.species = sp.clone();
        n.away = false;
        n.think_at = 0.0;
    }
    println!("armed: {armed} villagers");
    let all = record(&mut s);
    let alive = |s: &Session, l: &[i64]| l.iter().filter(|c| s.sim.cast.get(**c).is_some_and(|n| !n.dead)).count();
    let health = |s: &Session, l: &[i64]| l.iter().filter_map(|c| s.sim.cast.get(*c)).filter(|n| !n.dead).map(|n| n.props.get(P_HEALTH).copied().unwrap_or(1.0)).sum::<f32>();
    let mid = |s: &Session, l: &[i64]| { let v: Vec<Vec3> = l.iter().filter_map(|c| s.sim.cast.get(*c)).filter(|n| !n.dead).map(|n| n.a.pos).collect(); v.iter().copied().sum::<Vec3>() / v.len().max(1) as f32 - p };
    let wall = std::time::Instant::now();
    for sec in 0..=240 {
        if sec % 20 == 0 {
            let by = |kind: &str, l: &[i64]| of(&all, kind).iter().filter(|e| matches!(e.actor, Some(ActorId::Npc(c)) if l.contains(&c))).count();
            let (mp, md) = (mid(&s, &people), mid(&s, &dark));
            println!(
                "t={sec:>3}s  villagers {:>2} alive (hp {:>5.1}) at x={:>6.1}  | walkers {:>2} alive (hp {:>5.1}) at x={:>6.1}  | blows by v {} · shots {} · claws {} · fled v {}",
                alive(&s, &people), health(&s, &people), mp.x, alive(&s, &dark), health(&s, &dark), md.x,
                by("struck", &people), by("shot", &people), by("touched", &dark), by("fled", &people),
            );
        }
        // The stock night walker is put back now and then: keep these ones after people.
        for c in &dark {
            if let Some(n) = s.sim.cast.get_mut(*c) {
                n.away = false;
                n.species = sp.clone();
            }
        }
        for _ in 0..10 {
            s.step(0.1);
        }
    }
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for e in all.lock().iter() {
        *kinds.entry(e.kind.clone()).or_default() += 1;
    }
    println!("events: {kinds:?}");
    for k in ["died", "shot", "struck", "touched", "said"] {
        for e in of(&all, k).iter().take(6) {
            println!("  {k}: {}", e.text);
        }
    }
    println!("wall {:.1}s", wall.elapsed().as_secs_f32());
}

/// The same battle, filmed: frames into $POCKET_FILM (default a temp dir),
/// with `log.tsv` of what happened (clip second, game second, kind, text).
#[test]
#[ignore]
fn film_battle_of_pitchforks() {
    use crate::record::{Move, Plan, Pose};
    let out = std::path::PathBuf::from(std::env::var("POCKET_FILM").unwrap_or_else(|_| std::env::temp_dir().join("pocket-battle").to_string_lossy().into_owned()));
    std::fs::create_dir_all(&out).unwrap();
    for e in std::fs::read_dir(&out).unwrap().flatten() {
        if e.file_name().to_string_lossy().starts_with("frame") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let w = world_with("film", 91, bare());
    let p = flat_spot(&w, 30.0);
    let fork = add_type(&w, PITCHFORK);
    let musket = add_type(&w, &fixture("physics/musket.js"));
    let mut people = Vec::new();
    for i in 0..50 {
        let at = ground(&w, p.x - 15.0 - (i / 10) as f32 * 1.5, p.z + (i % 10) as f32 * 1.5 - 7.0);
        people.push(add_char(&w, &format!("Villager {i}"), "brave, bold, a farmer", &[], at));
    }
    let l = crate::load(&w.path).unwrap();
    let hour: f64 = std::env::var("POCKET_HOUR").ok().and_then(|h| h.parse().ok()).unwrap_or(19.4);
    let day = crate::render::sky::DAY_SECONDS;
    let home = p + Vec3::new(0.0, 0.0, 60.0);
    let mut sim = Sim::new(l.db.clone(), l.snap.clone(), home, 0.0, day + hour / 24.0 * day, 91);
    sim.cfg.hunting = true;
    sim.step(0.05);
    sim.night.hunting = true;
    sim.store_species(crate::sim::night::walker_species());
    let mut sp = crate::sim::night::walker_species();
    sp.want = "human".into();
    let sp = Arc::new(sp);
    let mut dark = Vec::new();
    for i in 0..50 {
        let at = ground(&w, p.x + 15.0 + (i / 10) as f32 * 1.5, p.z + (i % 10) as f32 * 1.5 - 7.0);
        let persona = crate::world::Persona { name: format!("the night walker {i}"), species: "night walker".into(), ..Default::default() };
        dark.push(sim.add_being(persona, at, Default::default()).unwrap());
    }
    sim.step(0.05);
    for (i, c) in people.iter().enumerate() {
        let at = sim.cast.get(*c).unwrap().a.pos;
        let id = sim.spawn_thing(if i % 6 == 0 && i < 48 { musket } else { fork }, at, 0.0, 1.0, Default::default(), false).unwrap();
        sim.hand_to(ActorId::Npc(*c), id);
    }
    for c in &people {
        let n = sim.cast.get_mut(*c).unwrap();
        n.foes.insert("night walker".into(), 0.9);
        n.think_at = 0.0;
    }
    for c in &dark {
        let n = sim.cast.get_mut(*c).unwrap();
        n.species = sp.clone();
        n.away = false;
        n.think_at = 0.0;
    }
    let events = record_sim(&mut sim);
    let (w_px, h_px) = std::env::var("POCKET_SIZE").ok().and_then(|s| s.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((1280, 720));
    let fps = 24.0;
    let plan = Plan { frames: 1, fps, speed: 1.0, hour: None, width: w_px, height: h_px, path: Move::Still(Pose { x: 0.0, z: 0.0, yaw: 0.0, lift: 0.0, pitch: 0.0 }), fade: 0 };
    let mut handle = match &l.gpu {
        Some(g) => crate::render::gpu::spawn(g.clone()),
        None => crate::render::cpu::spawn(),
    };
    // Shots: (clip seconds, game seconds it covers, camera at clip-fraction k).
    let alive = |sim: &Sim, l: &[i64]| l.iter().filter(|c| sim.cast.get(**c).is_some_and(|n| !n.dead)).map(|c| sim.cast.get(*c).unwrap().a.pos).collect::<Vec<Vec3>>();
    let mid = |v: &[Vec3]| if v.is_empty() { p } else { v.iter().copied().sum::<Vec3>() / v.len() as f32 };
    let cam = |sim: &Sim, at: Vec3, from: Vec3, look: Vec3| {
        let y = sim.snap.terrain.height(at.x, at.z) + from.y;
        let pos = Vec3::new(at.x, y, at.z);
        let d = look - pos;
        crate::render::Camera { pos, yaw: d.x.atan2(d.z), pitch: (d.y / Vec3::new(d.x, 0.0, d.z).length().max(0.1)).atan(), fov_y: 0.9, roll: 0.0 }
    };
    struct Shot { secs: f32, game: f32, name: &'static str }
    let shots = [
        Shot { secs: 5.0, game: 2.0, name: "the field" },
        Shot { secs: 5.0, game: 5.0, name: "villagers" },
        Shot { secs: 4.0, game: 4.0, name: "walkers" },
        Shot { secs: 7.0, game: 10.0, name: "clash" },
        Shot { secs: 14.0, game: 90.0, name: "melee" },
        Shot { secs: 9.0, game: 60.0, name: "the last" },
        Shot { secs: 7.0, game: 7.0, name: "after" },
    ];
    let mut log = String::new();
    let (mut clip_t, mut i, mut seen) = (0.0f32, 0u32, 0usize);
    let start = sim.t;
    let mut last_cam: Option<crate::render::Camera> = None;
    let mut last_one: Option<i64> = None;
    for shot in &shots {
        let n = (shot.secs * fps).round() as u32;
        let per = shot.game / n as f32;
        for f in 0..n {
            let k = f as f32 / n as f32;
            let e = k * k * (3.0 - 2.0 * k);
            for c in &dark {
                if let Some(n) = sim.cast.get_mut(*c) {
                    n.away = false;
                }
            }
            let (vp, wp) = (alive(&sim, &people), alive(&sim, &dark));
            let (mv, mw) = (mid(&vp), mid(&wp));
            let fight = (mv + mw) * 0.5;
            let c = match shot.name {
                "the field" => cam(&sim, p + Vec3::new(-8.0 + 10.0 * e, 0.0, -34.0 + 6.0 * e), Vec3::Y * (11.0 - 3.0 * e), p + Vec3::Y * 0.5),
                "villagers" => cam(&sim, p + Vec3::new(-30.0 + 4.0 * e, 0.0, -9.0 + 5.0 * e), Vec3::Y * 0.4, mv.lerp(mw, 0.15) + Vec3::Y * 1.6),
                "walkers" => cam(&sim, mw + Vec3::new(-9.0 - 2.0 * e, 0.0, -15.0), Vec3::Y * 1.5, mw + Vec3::Y * 1.2),
                "clash" => cam(&sim, fight + Vec3::new(-2.0 + 4.0 * e, 0.0, -12.0 + 2.0 * e), Vec3::Y * 1.8, fight + Vec3::Y * 1.0),
                "melee" => {
                    let a = -1.6 + 2.4 * k;
                    cam(&sim, fight + Vec3::new(a.sin(), 0.0, -a.cos()) * 18.0, Vec3::Y * (7.0 - 2.0 * e), fight + Vec3::Y * 0.8)
                }
                "the last" => {
                    // Whoever is still standing of the villagers, followed.
                    let one = last_one.filter(|c| sim.cast.get(*c).is_some_and(|n| !n.dead)).or_else(|| people.iter().copied().rev().find(|c| sim.cast.get(*c).is_some_and(|n| !n.dead)));
                    if one.is_some() {
                        last_one = one;
                    }
                    let at = last_one.and_then(|c| sim.cast.get(c)).map(|n| n.a.pos).unwrap_or(mv);
                    cam(&sim, at + Vec3::new(-7.0, 0.0, -7.0), Vec3::Y * 2.5, at + Vec3::Y * 1.0)
                }
                _ => cam(&sim, mw + Vec3::new(0.0, 0.0, -30.0 + 8.0 * e), Vec3::Y * (3.0 + 2.0 * e), mw + Vec3::Y * 1.2),
            };
            // A dolly, not a string: ease after the wanted spot within a shot.
            let c = match (last_cam, f) {
                (Some(l), f) if f > 0 => crate::render::Camera { pos: l.pos + (c.pos - l.pos) * 0.12, yaw: l.yaw + (c.yaw - l.yaw) * 0.12, pitch: l.pitch + (c.pitch - l.pitch) * 0.12, ..c },
                _ => c,
            };
            last_cam = Some(c);
            let fr = crate::record::frame(&mut sim, &mut handle, c, &plan, i, l.gpu.is_some()).unwrap();
            let mut rgb = Vec::with_capacity((fr.width * fr.height * 3) as usize);
            for px in &fr.pixels {
                rgb.extend_from_slice(&crate::render::unpack(*px));
            }
            std::fs::write(out.join(format!("frame{i:05}.png")), crate::png::encode(fr.width, fr.height, &rgb)).unwrap();
            i += 1;
            clip_t += 1.0 / fps;
            let mut left = per;
            while left > 0.0 {
                let d = left.min(0.1);
                for c in &dark {
                    if let Some(n) = sim.cast.get_mut(*c) {
                        n.away = false;
                        n.species = sp.clone();
                    }
                }
                sim.player.pos = home;
                sim.player.yaw = 0.0;
                sim.step(d);
                left -= d;
            }
            let ev = events.lock();
            for e in &ev[seen..] {
                let (v, d) = (alive(&sim, &people).len(), alive(&sim, &dark).len());
                log.push_str(&format!("{clip_t:.2}\t{:.1}\t{}\t{}\t{v}\t{d}\t{}\n", sim.t - start, e.kind, e.text.replace('\t', " ").replace('\n', " "), shot.name));
            }
            seen = ev.len();
        }
        println!("{} done at clip {clip_t:.1}s, game {:.0}s: {} villagers, {} walkers", shot.name, sim.t - start, alive(&sim, &people).len(), alive(&sim, &dark).len());
    }
    handle.shutdown();
    std::fs::write(out.join("log.tsv"), log).unwrap();
    println!("{i} frames in {}", out.display());
}
