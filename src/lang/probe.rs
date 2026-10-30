//! Step 4: probe a compiled type on the CPU evaluator at ~2,000 points in and
//! around its bounds.

use super::ir::{Behavior, CTX_FIELDS};
use super::vm::{BehaviorIo, CTX_LEN, VmError};
use super::{BEHAVIOR_FUEL, CompiledType, Diag, Stage};
use crate::noise::{pcg, u2f};

/// An sdf call may use at most this much fuel (keeps GPU cost bounded too).
pub const PROBE_FUEL_LIMIT: u32 = 8_000;
pub const PROBE_POINTS: usize = 2000;

#[derive(Clone, Debug)]
pub struct ProbeReport {
    /// Lowest and highest solid points found, local space.
    pub bottom: f32,
    pub top: f32,
    /// Points inside the shape (local space), for overlap checks.
    pub interior: Vec<[f32; 3]>,
    pub max_fuel: u32,
}

pub fn default_k(seed: f32) -> [f32; crate::lang::vm::K_LEN] {
    let mut k = [0.0; crate::lang::vm::K_LEN];
    k[..8].copy_from_slice(&[seed, 1.0, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5]);
    k
}

/// The deterministic probe point set for a bounds box.
pub fn sample_points(b: [f32; 3]) -> Vec<[f32; 3]> {
    let mut pts = Vec::with_capacity(PROBE_POINTS);
    let n = 12;
    let ext = [b[0] * 1.5 + 0.3, b[1] * 1.5 + 0.3, b[2] * 1.5 + 0.3];
    for i in 0..n {
        for j in 0..n {
            for l in 0..n {
                let f = |q: usize, e: f32| ((q as f32 + 0.5) / n as f32 * 2.0 - 1.0) * e;
                pts.push([f(i, ext[0]), f(j, ext[1]), f(l, ext[2])]);
            }
        }
    }
    let mut s = 0x1234_5678u32;
    while pts.len() < PROBE_POINTS {
        let mut r = || {
            s = pcg(s);
            u2f(s) * 2.0 - 1.0
        };
        pts.push([r() * b[0], r() * b[1], r() * b[2]]);
    }
    pts
}

fn outside_bounds(p: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).any(|i| p[i].abs() > b[i] * 1.02 + 0.02)
}

fn fmt_p(p: [f32; 3]) -> String {
    format!("({:.2}, {:.2}, {:.2})", p[0], p[1], p[2])
}

pub fn probe(t: &CompiledType) -> Result<ProbeReport, Vec<Diag>> {
    let Some(body) = t.meta.body.as_ref() else { return probe_with(t, &default_k(0.37)) };
    let mut k = default_k(0.37);
    for (i, (_, lo, hi)) in body.look.iter().enumerate().take(super::ir::MAX_SLIDERS) {
        k[super::ir::look_k(i)] = (lo + hi) * 0.5;
    }
    let rep = probe_with(t, &k)?;
    probe_body(t, body, &k)?;
    Ok(rep)
}

/// A rigged body's joints for the roles in `k` (none for other bodies).
pub fn posed_joints(body: &super::ir::Body, k: &[f32; crate::lang::vm::K_LEN]) -> Option<[[f32; 3]; 22]> {
    if body.rig.is_empty() {
        return None;
    }
    let mut roles = [0.0f32; 9];
    roles.copy_from_slice(&k[8..17]);
    let b = crate::sim::rig::Bones::of_body(body);
    let j = crate::sim::rig::solve(&b, &crate::sim::rig::Targets { roles, ..Default::default() });
    Some(j.map(|v| v.to_array()))
}

/// Its distances at `pts` with its body posed as `k` says (a rigged body's
/// joints solved once for the pose).
fn posed_sdf<'a>(t: &CompiledType, body: &super::ir::Body, pts: impl IntoIterator<Item = &'a [f32; 3]>, k: &[f32; crate::lang::vm::K_LEN]) -> Vec<f32> {
    let j = posed_joints(body, k);
    super::vm::with_rig(j.as_ref(), || pts.into_iter().map(|p| t.sdf(*p, k)).collect())
}

/// A body must answer to every role it lists, and stay sound in any pose and
/// at the ends of its look sliders.
fn probe_body(t: &CompiledType, body: &super::ir::Body, k: &[f32; crate::lang::vm::K_LEN]) -> Result<(), Vec<Diag>> {
    use super::ir::ROLES;
    let pts: Vec<[f32; 3]> = sample_points(t.meta.bounds).into_iter().step_by(5).collect();
    let base: Vec<f32> = posed_sdf(t, body, &pts, k);
    let mut dead = Vec::new();
    for (i, role) in ROLES.iter().enumerate() {
        if !body.has_role(role) {
            continue;
        }
        let mut kk = *k;
        kk[8 + i] = if *role == "lean" { 0.4 } else { 0.8 };
        // A grip is small: look for it with the arms out, among all the points.
        let changed = if *role == "grip" {
            let mut out = *k;
            for r in ["reach_l", "reach_r"] {
                if let Some(j) = ROLES.iter().position(|x| *x == r).filter(|_| body.has_role(r)) {
                    out[8 + j] = 0.9;
                }
            }
            let mut closed = out;
            closed[8 + i] = 1.0;
            let all = sample_points(t.meta.bounds);
            let (a, b) = (posed_sdf(t, body, &all, &closed), posed_sdf(t, body, &all, &out));
            a.iter().zip(&b).filter(|(x, y)| (*x - *y).abs() > 0.005).count()
        } else {
            posed_sdf(t, body, &pts, &kk).iter().zip(&base).filter(|(x, d)| (*x - **d).abs() > 0.01).count()
        };
        if changed == 0 {
            dead.push(*role);
        }
    }
    if !dead.is_empty() {
        return Err(vec![Diag::new(Stage::Probe, 0, format!("meta.body.roles lists {} but moving k.s{} changes nothing in sdf; make the shape answer to it or drop it from roles", dead.join(", "), ROLES.iter().position(|r| *r == dead[0]).unwrap_or(0)))]);
    }
    // Extreme poses and looks: finite, cheap and inside the bounds.
    let mut poses = Vec::new();
    for v in [0.0f32, 1.0] {
        let mut kk = *k;
        for (i, (_, lo, hi)) in body.look.iter().enumerate().take(super::ir::MAX_SLIDERS) {
            kk[super::ir::look_k(i)] = if v > 0.5 { *hi } else { *lo };
        }
        for (i, role) in ROLES.iter().enumerate() {
            if body.has_role(role) {
                kk[8 + i] = if *role == "lean" { 0.6 * v } else { v };
            }
        }
        kk[7] = 1.3 * v;
        poses.push((kk, "its most extreme pose and look".to_string()));
    }
    // Each posture it holds its own way: sound, in its bounds, and doing something.
    for (name, d) in &body.postures {
        let mut kk = *k;
        kk[8..16].copy_from_slice(&d.roles);
        if d.roles.iter().any(|v| v.abs() > 0.05) && posed_sdf(t, body, &pts, &kk).iter().zip(&base).all(|(x, b)| (*x - *b).abs() <= 0.01) && d.tilt == [0.0; 3] {
            return Err(vec![Diag::new(Stage::Probe, 0, format!("meta.body.postures.{name} changes nothing in sdf; give it roles the shape answers to, or a tilt"))]);
        }
        poses.push((kk, format!("its {name} posture")));
    }
    for (kk, what) in &poses {
        let j = posed_joints(body, kk);
        if let Err(mut d) = super::vm::with_rig(j.as_ref(), || probe_with(t, kk)) {
            for x in &mut d {
                x.msg = format!("in {what}: {}", x.msg);
            }
            return Err(d);
        }
    }
    Ok(())
}

pub fn probe_with(t: &CompiledType, k: &[f32; crate::lang::vm::K_LEN]) -> Result<ProbeReport, Vec<Diag>> {
    let b = t.meta.bounds;
    let pts = sample_points(b);
    let mut diags = Vec::new();
    let mut vals = Vec::with_capacity(pts.len());
    let mut max_fuel = 0;
    let mut nan_reported = 0;
    for p in &pts {
        match t.sdf_checked(*p, k, PROBE_FUEL_LIMIT) {
            Ok((d, used)) => {
                max_fuel = max_fuel.max(used);
                if !d.is_finite() {
                    if nan_reported < 3 {
                        diags.push(Diag::new(Stage::Probe, 0, format!("sdf returns {} at {}", if d.is_nan() { "NaN" } else { "Infinity" }, fmt_p(*p))));
                    }
                    nan_reported += 1;
                }
                vals.push(d);
            }
            Err(VmError::OutOfFuel) => {
                return Err(vec![Diag::new(Stage::Probe, 0, format!("sdf is too expensive: more than {PROBE_FUEL_LIMIT} operations per call; simplify it or use fewer loop iterations"))]);
            }
            Err(VmError::NoReturn) => {
                return Err(vec![Diag::new(Stage::Probe, 0, "sdf finished without returning".into())]);
            }
        }
    }
    if nan_reported > 3 {
        diags.push(Diag::new(Stage::Probe, 0, format!("…and {} more non-finite results; guard divisions and sqrt of negatives", nan_reported - 3)));
    }
    if !diags.is_empty() {
        return Err(diags);
    }

    // Other seeds must stay finite too.
    for seed in [0.0f32, 0.91, 7.0] {
        let mut kk = *k;
        kk[0] = seed;
        for p in pts.iter().step_by(7) {
            match t.sdf_checked(*p, &kk, PROBE_FUEL_LIMIT) {
                Ok((d, _)) if d.is_finite() => {}
                Ok(_) => return Err(vec![Diag::new(Stage::Probe, 0, format!("sdf returns NaN/Infinity at {} when k.seed = {seed}", fmt_p(*p)))]),
                Err(_) => return Err(vec![Diag::new(Stage::Probe, 0, format!("sdf is too expensive when k.seed = {seed}"))]),
            }
        }
    }

    // Non-empty.
    let mut interior: Vec<[f32; 3]> = pts.iter().zip(&vals).filter(|(_, d)| **d < 0.0).map(|(p, _)| *p).collect();
    if interior.is_empty() {
        // Thin shapes can slip between grid points: descend from the closest sample.
        let (mut p, _) = pts.iter().zip(&vals).min_by(|a, b| a.1.total_cmp(b.1)).map(|(p, d)| (*p, *d)).unwrap_or(([0.0; 3], 1.0));
        for _ in 0..40 {
            let d = t.sdf(p, k);
            if d < 0.0 {
                interior.push(p);
                break;
            }
            let e = 0.01;
            let g = [
                t.sdf([p[0] + e, p[1], p[2]], k) - t.sdf([p[0] - e, p[1], p[2]], k),
                t.sdf([p[0], p[1] + e, p[2]], k) - t.sdf([p[0], p[1] - e, p[2]], k),
                t.sdf([p[0], p[1], p[2] + e], k) - t.sdf([p[0], p[1], p[2] - e], k),
            ];
            let gl = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-6);
            let step = d + 0.005;
            for i in 0..3 {
                p[i] -= g[i] / gl * step;
            }
        }
        if interior.is_empty() {
            let min = vals.iter().copied().fold(f32::MAX, f32::min);
            return Err(vec![Diag::new(Stage::Probe, 0, format!("shape is empty: sdf is never negative in or near the bounds (closest approach {min:.2} m)"))]);
        }
    }

    // Fits within bounds.
    let mut out_of_bounds = Vec::new();
    for (p, d) in pts.iter().zip(&vals) {
        if outside_bounds(*p, b) && *d <= 0.0 {
            out_of_bounds.push(*p);
        }
    }
    if !out_of_bounds.is_empty() {
        let mut ext = [0.0f32; 3];
        for p in &out_of_bounds {
            for i in 0..3 {
                ext[i] = ext[i].max(p[i].abs());
            }
        }
        return Err(vec![Diag::new(
            Stage::Probe,
            0,
            format!(
                "shape extends outside meta.bounds [{}, {}, {}]: solid at {} ({} samples); it reaches about [{:.1}, {:.1}, {:.1}]; enlarge bounds or shrink the shape",
                b[0], b[1], b[2], fmt_p(out_of_bounds[0]), out_of_bounds.len(), ext[0].max(b[0]), ext[1].max(b[1]), ext[2].max(b[2])
            ),
        )]);
    }

    // Colour must be valid wherever the surface can be hit.
    for (p, d) in pts.iter().zip(&vals) {
        if *d < 0.25 {
            match t.color_checked(*p, k, PROBE_FUEL_LIMIT).map(|(c, u)| (super::api::split_glow(c).0, u)) {
                Ok((c, _)) if c.iter().all(|v| v.is_finite() && (-1e-4..=1.0001).contains(v)) => {}
                Ok((c, _)) => {
                    return Err(vec![Diag::new(Stage::Probe, 0, format!("color returns an invalid colour ({}, {}, {}) at {}; glow() must wrap the colour you return, not be mixed or scaled", c[0], c[1], c[2], fmt_p(*p)))]);
                }
                Err(VmError::OutOfFuel) => return Err(vec![Diag::new(Stage::Probe, 0, "color is too expensive".into())]),
                Err(VmError::NoReturn) => return Err(vec![Diag::new(Stage::Probe, 0, "color finished without returning a colour".into())]),
            }
        }
    }

    // Doorways must be open, with room behind them: a body walks through.
    for a in t.meta.anchors.iter().filter(|a| a.kind == "door") {
        let [w, h] = a.size.unwrap_or([1.0, 2.0]);
        let out = a.out();
        let right = [out[2], 0.0, -out[0]];
        let mut blocked = None;
        'scan: for i in 0..5 {
            for j in 1..6 {
                for dd in [-0.6f32, -0.3, 0.0, 0.3] {
                    let u = (i as f32 / 4.0 - 0.5) * w * 0.6;
                    let y = a.at[1] + 0.15 + (j as f32 / 6.0) * (h * 0.85 - 0.15);
                    let p = [a.at[0] + right[0] * u + out[0] * dd, y, a.at[2] + right[2] * u + out[2] * dd];
                    if t.sdf(p, k) < 0.02 {
                        blocked = Some(p);
                        break 'scan;
                    }
                }
            }
        }
        if let Some(p) = blocked {
            return Err(vec![Diag::new(
                Stage::Probe,
                0,
                format!("the doorway (door anchor at {}, {w:.2} × {h:.2} m, facing {:.0}°) is blocked at {}: cut the opening right through the wall (subtract a box of about that size, deeper than the wall), or move the anchor to where the opening is", fmt_p(a.at), a.face, fmt_p(p)),
            )]);
        }
        let inn = [a.at[0] - out[0], a.at[1] + h * 0.5, a.at[2] - out[2]];
        if t.sdf(inn, k) < 0.05 {
            return Err(vec![Diag::new(Stage::Probe, 0, format!("behind the doorway at {} there is no room (solid at {}): hollow out the inside, or make face point out of the building (0 = +z)", fmt_p(a.at), fmt_p(inn)))]);
        }
    }

    // Lowest solid point: refine downward from the lowest interior sample.
    let mut bottom = interior.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    if let Some(lp) = interior.iter().find(|p| p[1] == bottom).copied() {
        let mut lo = -b[1] - 0.05;
        let mut hi = lp[1];
        if t.sdf([lp[0], lo, lp[2]], k) >= 0.0 {
            for _ in 0..16 {
                let mid = (lo + hi) * 0.5;
                if t.sdf([lp[0], mid, lp[2]], k) < 0.0 { hi = mid } else { lo = mid }
            }
            bottom = hi;
        } else {
            bottom = lo;
        }
    }

    let mut top = interior.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    if let Some(hp) = interior.iter().find(|p| p[1] == top).copied() {
        let mut lo = hp[1];
        let mut hi = b[1] + 0.05;
        if t.sdf([hp[0], hi, hp[2]], k) >= 0.0 {
            for _ in 0..16 {
                let mid = (lo + hi) * 0.5;
                if t.sdf([hp[0], mid, hp[2]], k) < 0.0 { lo = mid } else { hi = mid }
            }
            top = lo;
        } else {
            top = hi;
        }
    }

    interior.truncate(400);
    probe_behavior(t, k)?;
    Ok(ProbeReport { bottom, top, interior, max_fuel })
}

/// Behaviour code must stay cheap and finite: run every entry point through
/// a few typical situations (day and night, held and not, hit, used on things).
pub fn probe_behavior(t: &CompiledType, k: &[f32; crate::lang::vm::K_LEN]) -> Result<(), Vec<Diag>> {
    let n = t.prop_names.len();
    for b in [Behavior::Tick, Behavior::Use, Behavior::Touch] {
        if t.behavior(b).is_none() {
            continue;
        }
        let name = b.name();
        let mut state = [0.0f32; 8];
        let mut props: Vec<f32> = t.prop_names.iter().map(|p| if p == "temp" { 15.0 } else { 0.2 }).collect();
        let mut other: Vec<f32> = vec![0.3; n];
        for step in 0..48u32 {
            let mut ctx = [0.0f32; CTX_LEN];
            let set = |ctx: &mut [f32; CTX_LEN], name: &str, v: f32| {
                if let Some(i) = CTX_FIELDS.iter().position(|f| *f == name) {
                    ctx[i] = v;
                }
            };
            set(&mut ctx, "dt", if b == Behavior::Tick { 0.25 } else { 0.0 });
            set(&mut ctx, "hour", (step as f32 * 0.7) % 24.0);
            set(&mut ctx, "age", step as f32 * 30.0);
            set(&mut ctx, "held", (step % 2) as f32);
            set(&mut ctx, "near", (step % 3) as f32);
            set(&mut ctx, "speed", (step % 5) as f32);
            set(&mut ctx, "ground", ((step + 1) % 2) as f32);
            set(&mut ctx, "water", (step % 7 == 3) as u32 as f32);
            set(&mut ctx, "impact", if b == Behavior::Touch { 1.0 + (step % 6) as f32 } else { 0.0 });
            set(&mut ctx, "on", (step % 2) as f32);
            let mut effects = Vec::new();
            let io = BehaviorIo { k, state: &mut state, ctx: &ctx, props: &mut props, other: &mut other, effects: &mut effects };
            match t.run_behavior(b, io, BEHAVIOR_FUEL) {
                Some(Ok(_)) | None => {}
                Some(Err(VmError::OutOfFuel)) => {
                    return Err(vec![Diag::new(Stage::Probe, 0, format!("{name}() is too expensive: more than {BEHAVIOR_FUEL} operations per call"))]);
                }
                Some(Err(VmError::NoReturn)) => return Err(vec![Diag::new(Stage::Probe, 0, format!("{name}() did not finish"))]),
            }
            if let Some(i) = state.iter().position(|v| !v.is_finite()) {
                return Err(vec![Diag::new(Stage::Probe, 0, format!("{name}() makes s.s{i} NaN or Infinity; guard divisions"))]);
            }
            if let Some(i) = props.iter().chain(other.iter()).position(|v| !v.is_finite()) {
                let p = t.prop_names.get(i % n.max(1)).cloned().unwrap_or_default();
                return Err(vec![Diag::new(Stage::Probe, 0, format!("{name}() sets the property {p} to NaN or Infinity"))]);
            }
            // Keep values in a sane range between calls, as the world does.
            for v in props.iter_mut().chain(other.iter_mut()) {
                *v = v.clamp(-1e4, 1e4);
            }
        }
    }
    Ok(())
}
