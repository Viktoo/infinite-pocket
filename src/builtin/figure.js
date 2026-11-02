// Built-in human body (and the template other upright peoples' bodies are
// written from). Faces +z, stands on y = 0; its own maths is for a person
// 1.75 m tall, scaled by height.
// Look: a = height (m), b = build, c = skin tone, d = top hue, e = bottom
// hue (hues round the wheel 0 … 1; 1 … 1.2 fades to no colour), f = walk
// phase (radians), g = shape (0 a man's … 1 a woman's: shoulders, chest,
// waist, hips, jaw), h = hair length (0 shaven … 0.2 cropped … 0.5 chin …
// 0.75 shoulders … 1 the waist), i = hair colour (0 black, 0.25 dark brown,
// 0.45 brown, 0.6 auburn, 0.75 blond, 0.9 flaxen, 1 grey), j = hair style
// (0 straight, 0.5 curly, 0.8 tied back), k / l = top / bottom shade (dark …
// light), m = top: how far it covers (0 bare, 0.2 a band across the chest,
// 0.4 cropped, 0.6 to the waist, 0.8 the hips, 1 a tunic to mid-thigh),
// n = sleeves (0 none … 1 to the wrist), o = neckline (0 high collar, 0.35
// round, 0.7 a deep V, 0.9 off the shoulders), p = skirt or dress below the
// waist (0 none, 0.2 short, 0.5 knee, 0.8 calf, 1 the floor), q = trouser
// legs (0 none, 0.25 shorts, 0.55 knee, 1 ankle), r = shoes (0 bare feet,
// 0.2 sandals, 0.45 shoes, 0.7 ankle boots, 1 knee boots), s = beard (0 …
// 1 long), t = underwear (0 none, 1 worn), u = trim hue (belt, hems,
// collars, shoes, hat), v = hat (0 none, 0.2 a kerchief, 0.4 a cap, 0.6 a
// brimmed hat, 0.8 a wide straw hat, 1 a tall hat), w = eye colour (0 near
// black, 0.25 brown, 0.45 hazel, 0.6 green, 0.8 grey, 1 blue), x = skin
// undertone (0 rosy … 0.5 neutral … 1 golden or olive), y = eyes (0 round
// and deep-set under a strong brow, with a crease over the lid … 1 narrower,
// tilted up at the outer corner, a fold over the lid, a low flat brow),
// z = nose (0 narrow with a high bridge … 1 broad with a low bridge),
// aa = muscle (0 slight … 0.4 everyday … 1 a strongman: shoulders, arms,
// chest, back, thighs, calves), ab = fat (0 lean … 0.3 soft … 1 heavy:
// belly, hips, seat, thighs, upper arms, breasts), ac = sleeve hang (0
// close to the arm … 0.4 a bell widening to the cuff … 1 a deep bag of
// cloth hanging from the whole forearm), ad = wrap (0 a front in one piece
// … 1 wrapped across, left over right, its edge banded in the trim, the
// skirt below falling straight), ae = sash (0 none, 0.3 a belt, 0.6 a
// broad sash, 1 a wide band up to the ribs tied at the back). Build (b)
// is the frame: how broad the bones are.
// Clothes are shells a little outside the skin, so taking one off (its
// slider to 0) shows what is under it.
// Its limbs are a rig (meta.body.rig): the engine solves where its joints
// are each frame (joint(i): 0 pelvis, 1 spine, 2 chest, 3 neck, 4 head, 5 a
// point before the face, 6/7 shoulders, 8/9 elbows, 10/11 wrists, 12/13
// hands, 14/15 hips, 16/17 knees, 18/19 ankles, 20/21 toes; left first, in
// the 1.75 m frame) from the roles and what it is doing, and the shape is
// drawn round them: the torso along pelvis to neck, the head on the neck,
// each arm and leg along its bones. Roles (live pose, played through the
// rig): s0/s1 = left/right arm raised sideways (0 down … 1 up), s2/s3 =
// left/right arm reaching forward (0 … 1), s4 = lean forward (radians),
// s5 = head down, s6 = crouch (0 … 1), s8 = grip (0 open hands … 1 fists).
// The engine also poses the face: s9 = mouth open (talking), s10 = eyes shut
// (a blink, sleep), s11 = a clock in seconds that hair stirs with.
// parts(i, _, _, k): where the right hand (0), left hand (1), the middle of
// the head (2) and of the chest (3) are in this pose, from the joints.
export const meta = { name: "figure", bounds: [0.95, 2.4, 0.95], tags: ["builtin", "figure", "body"],
  body: { height: 1.75, eye: 1.65, radius: 0.35, reach: 2.4, grip: [0.3, 1.0, 0.3],
          roles: ["raise", "reach", "lean", "head", "crouch", "grip"], gait: "biped", arms: true, rig: "biped",
          look: { height: [1.3, 2.0], build: [0.7, 1.4], skin: [0, 1], top: [0, 1.2], bottom: [0, 1.2],
                  shape: [0, 1], hair: [0, 1], hair_color: [0, 1], hair_style: [0, 1], top_shade: [0, 1], bottom_shade: [0, 1],
                  top_cover: [0, 1, 0.75], sleeves: [0, 1, 0.8], neckline: [0, 1, 0.35], skirt: [0, 1, 0], legs: [0, 1, 1],
                  shoes: [0, 1, 0.5], beard: [0, 1, 0.1], underwear: [0, 1, 1], trim: [0, 1.2], hat: [0, 1, 0],
                  eyes: [0, 1, 0.1], undertone: [0, 1], eye_shape: [0, 1], nose: [0, 1], muscle: [0, 1], fat: [0, 1],
                  sleeve_hang: [0, 1, 0], wrap: [0, 1, 0], sash: [0, 1, 0] } } };

export function sdf(x, y, z, k) {
  const h = clamp(k.a, 1.3, 2.0) / 1.75;
  const w = clamp(k.b, 0.7, 1.4);
  const fem = smoothstep(0.3, 0.7, k.g);
  const px = x / h;
  const py = y / h;
  const pz = z / h;
  const p = vec3(px, py, pz);
  const crouch = clamp(k.s6, 0, 1);
  const still = 1 - clamp(max(k.s2, k.s3) * 2 + crouch, 0, 1);
  const th = 0.009;
  // The torso's frame, pelvis to neck, square to the shoulders.
  const P = joint(0);
  const N = joint(3);
  let up = N - P;
  up = up / max(length3(up.x, up.y, up.z), 0.001);
  let rt = joint(7) - joint(6);
  rt = rt - up * (rt.x * up.x + rt.y * up.y + rt.z * up.z);
  rt = rt / max(length3(rt.x, rt.y, rt.z), 0.001);
  const fw = vec3(rt.y * up.z - rt.z * up.y, rt.z * up.x - rt.x * up.z, rt.x * up.y - rt.y * up.x);
  const dp = p - P;
  const ux = dp.x * rt.x + dp.y * rt.y + dp.z * rt.z;
  const uy = dp.x * up.x + dp.y * up.y + dp.z * up.z + 0.9;
  const uz = dp.x * fw.x + dp.y * fw.y + dp.z * fw.z;
  // What is worn.
  const tc = clamp(k.m, 0, 1);
  const sk = clamp(k.p, 0, 1);
  const lg = clamp(k.q, 0, 1);
  const sh = clamp(k.r, 0, 1);
  const uw = clamp(k.t, 0, 1);
  const hg = clamp(k.ac, 0, 1);
  const wr = clamp(k.ad, 0, 1);
  const sa = clamp(k.ae, 0, 1);
  const band = tc > 0.04 && tc <= 0.28;
  const hem = tc > 0.28 ? mix(1.17, 0.72, (tc - 0.28) / 0.72) : 1.19;
  // Flesh: how muscled (k.aa) and how fat (k.ab). Muscle swells the
  // bellies of the muscles (shoulders, arms, chest, thighs, calves); fat
  // rounds the belly, hips, seat, thighs and upper arms.
  const mu = clamp(k.aa, 0, 1);
  const fa = clamp(k.ab, 0, 1);
  // Legs: a thigh tapering to the knee and a calf to the ankle, the big
  // muscles on the side each bend folds to (the thigh's front, the calf's
  // back), so they follow any pose; in trousers (or boots) as far as they
  // go, by how high on the leg it is standing.
  const lx = (0.09 + 0.012 * fem) * w;
  const legEnd = lg > 0.04 ? 0.88 - lg * 0.8 : 9;
  const boot = sh > 0.55 ? 0.1 + (sh - 0.55) * 0.95 : 0.0;
  const rT = (0.082 + 0.012 * fem + 0.022 * fa + 0.012 * mu) * w;
  const rK = (0.05 + 0.005 * fa + 0.003 * mu) * w;
  let legs = 10;
  for (let i = 0; i < 2; i++) {
    const side = i * 2 - 1;
    const wide = vec3(side * (lx - 0.09), 0, 0);
    const Hp = joint(14 + i) + wide;
    const K = joint(16 + i) + wide;
    const A = joint(18 + i) + wide;
    const T = joint(20 + i) + wide;
    const ta = K - Hp;
    const tq = p - Hp;
    const tl = max(length3(ta.x, ta.y, ta.z), 0.001);
    const t1 = clamp((tq.x * ta.x + tq.y * ta.y + tq.z * ta.z) / (tl * tl), 0, 1);
    const ca = A - K;
    const cq = p - K;
    const cl = max(length3(ca.x, ca.y, ca.z), 0.001);
    const t2 = clamp((cq.x * ca.x + cq.y * ca.y + cq.z * ca.z) / (cl * cl), 0, 1);
    const bone = min(length3(tq.x - ta.x * t1, tq.y - ta.y * t1, tq.z - ta.z * t1), length3(cq.x - ca.x * t2, cq.y - ca.y * t2, cq.z - ca.z * t2));
    let leg = bone - 0.09 * w;
    if (bone < 0.22) {
      // The thigh's front: away from where the shin folds (forward when straight).
      const ax = ta / tl;
      const sa = ca / cl;
      let tf = vec3(0, 0, 0.2) - sa;
      tf = tf - ax * (tf.x * ax.x + tf.y * ax.y + tf.z * ax.z);
      tf = tf / max(length3(tf.x, tf.y, tf.z), 0.001);
      // The calf's back: toward where the thigh folds (behind when straight).
      let cb = vec3(0, 0, -0.2) - ax;
      cb = cb - sa * (cb.x * sa.x + cb.y * sa.y + cb.z * sa.z);
      cb = cb / max(length3(cb.x, cb.y, cb.z), 0.001);
      // Each a spindle of two tapered pieces, widest at the muscle's belly.
      const Q = Hp + ta * 0.38 + tf * (0.01 + 0.012 * mu) * w;
      const rQ = (0.07 + 0.022 * mu + 0.014 * fa + 0.008 * fem) * w;
      const thigh = smoothUnion(cone(p.x, p.y, p.z, Hp.x, Hp.y, Hp.z, Q.x, Q.y, Q.z, rT, rQ), cone(p.x, p.y, p.z, Q.x, Q.y, Q.z, K.x, K.y, K.z, rQ, rK), 0.04);
      const M = K + ca * 0.27 + cb * (0.012 + 0.008 * mu) * w;
      const rM = (0.05 + 0.012 * mu + 0.008 * fa) * w;
      const calf = smoothUnion(cone(p.x, p.y, p.z, K.x, K.y, K.z, M.x, M.y, M.z, rK * 0.96, rM), cone(p.x, p.y, p.z, M.x, M.y, M.z, A.x, A.y, A.z, rM, 0.031 * w), 0.04);
      leg = smoothUnion(thigh, calf, 0.035);
    }
    const lh = t1 < 1 && length3(tq.x - ta.x * t1, tq.y - ta.y * t1, tq.z - ta.z * t1) < length3(cq.x - ca.x * t2, cq.y - ca.y * t2, cq.z - ca.z * t2) ? mix(0.9, 0.5, t1) : mix(0.5, 0.1, t2);
    // Trousers over the legs; boots up the calf.
    leg = min(leg, max(leg - th, legEnd - lh));
    leg = min(leg, max(leg - th * 1.4, lh - boot));
    // A top past the waist covers the tops of the legs under it too.
    if (tc > 0.28) {
      leg = min(leg, max(leg - th * 1.5, max(max(hem - uy, uy - 1.2), 0.8 - lh)));
    }
    // The foot in its own frame: along it (fz), up from its sole (fy).
    let foot = 10;
    const q = p - A;
    if (length3(q.x, q.y, q.z) < 0.3) {
      const f = T - A;
      const fl = max(length2(f.x, f.z), 0.001);
      const dd = atan2(f.y, fl) + 0.397;
      const cs = cos(dd);
      const ss = sin(dd);
      const hx = f.x / fl;
      const hz = f.z / fl;
      const qy = -(q.x * hx + q.z * hz) * ss + q.y * cs;
      const qz = (q.x * hx + q.z * hz) * cs + q.y * ss;
      const qx = q.x * hz - q.z * hx;
      foot = capsule(qx, qy, qz, 0, -0.03, -0.02, side * 0.0045, -0.06, 0.13, 0.038 * w);
      foot = smoothUnion(foot, sphere(qx, qy + 0.055, qz, 0.045), 0.03);
      if (sh > 0.3) {
        foot = foot - th * 1.6;
      } else if (sh > 0.08) {
        // A sandal: a sole under the foot.
        foot = min(foot, max(foot - th * 1.6, qy + 0.075));
      }
    }
    legs = min(legs, smoothUnion(leg, foot, 0.02));
  }
  // Hips and seat, about the pelvis: the seat a little below the hip
  // joints, riding up and back as the thighs come forward (sitting).
  const bx = px - P.x;
  const by = py - P.y;
  const bz = pz - P.z;
  const flex = clamp((joint(16).z + joint(17).z - joint(14).z - joint(15).z) * 2.5 - 0.1, 0, 1);
  const hw = (0.15 + 0.03 * fem + 0.03 * fa) * w;
  const gr = (0.068 + 0.006 * fem + 0.01 * fa + 0.006 * mu) * w;
  const gy = by + mix(0.07, 0.02, flex);
  const gz = bz + 0.04 + 0.01 * fa + 0.03 * flex;
  const pelvis = smoothUnion(
    ellipsoid(bx, by - 0.05, bz, hw, 0.13, (0.1 + 0.02 * fa) * w),
    min(sphere(bx - lx * 0.82, gy, gz, gr), sphere(bx + lx * 0.82, gy, gz, gr)),
    0.05
  );
  // Upper body, in the torso's frame: the ribs, the belly under them
  // (out in front with fat), a man's chest, a woman's breasts; the
  // shoulders slope from the neck (the trapezius), broader with muscle.
  const ribw = (0.15 - 0.025 * fem + 0.012 * mu + 0.02 * fa) * w;
  const chest = ellipsoid(ux, uy - 1.29, uz + 0.008 * (1 - fem), ribw, 0.17, (0.098 - 0.01 * fem + 0.008 * mu + 0.018 * fa) * w);
  const belly = ellipsoid(ux, uy - 1.07 + 0.02 * fa, uz - 0.045 * fa, (0.128 - 0.012 * fem + 0.05 * fa) * w, 0.15 + 0.02 * fa, (0.088 + 0.06 * fa) * w);
  let torso = smoothUnion(chest, belly, 0.12 - 0.05 * fem + 0.04 * fa);
  // The back's breadth under the arms (the lats), with muscle.
  if (mu > 0.2) {
    torso = smoothUnion(torso, ellipsoid(ux, uy - 1.31, uz + 0.025, ribw + 0.035 * (mu - 0.2) * w, 0.1, 0.07 * w), 0.05);
  }
  if (fem < 0.95) {
    const pec = (1 - fem) * (0.55 + 0.75 * mu);
    torso = smoothUnion(torso, roundBox(ux, uy - 1.34, uz - 0.032 * w - 0.01 * mu, 0.12 * w * pec, 0.055 * pec, 0.05 * w * pec, 0.04 * pec), 0.05);
  }
  const shw = (0.15 - 0.02 * fem + 0.012 * mu) * w;
  const trap = (0.032 + 0.01 * mu + 0.006 * fa) * w;
  torso = smoothUnion(torso, min(
    cone(ux, uy, uz, 0, 1.5, -0.02, -shw, 1.43, -0.012, trap, 0.032 * w),
    cone(ux, uy, uz, 0, 1.5, -0.02, shw, 1.43, -0.012, trap, 0.032 * w)), 0.04);
  if (fem > 0.05) {
    const bs = fem * (0.85 + 0.35 * hash(k.seed, 7)) * (1 + 0.5 * fa);
    torso = smoothUnion(torso, min(
      ellipsoid(ux + 0.07 * w, uy - 1.255 + 0.015 * fa, uz - 0.07 * w - 0.01 * fa, 0.06 * bs, 0.058 * bs, 0.05 * bs),
      ellipsoid(ux - 0.07 * w, uy - 1.255 + 0.015 * fa, uz - 0.07 * w - 0.01 * fa, 0.06 * bs, 0.058 * bs, 0.05 * bs)), 0.03);
  }
  torso = smoothUnion(torso, pelvis, 0.05);
  const neck = capsule(ux, uy, uz, 0, 1.42, -0.01, 0, 1.57, 0.0, (0.048 - 0.008 * fem + 0.01 * mu + 0.008 * fa) * w);
  torso = smoothUnion(torso, neck, 0.03);
  // Torso clothes: the top (between its hem and its neckline), then what
  // is worn at the waist and below it (trousers, a skirt's band, briefs).
  const nk = clamp(k.o, 0, 1);
  // Up over the shoulders to a hole round the neck (wider as the neckline
  // opens), dipping in front; a high collar rises up the neck.
  let top = length2(ux, uz + 0.01) > (0.05 - 0.008 * fem + 0.01 * mu + 0.008 * fa) * w + 0.036 + 0.03 * nk ? 1.6 : 1.45 + max(0.1 - nk, 0) * 0.8;
  // Round or scooped, then a V as it plunges; wrapped, always a V,
  // crossing a little right of the middle.
  const nv = wr > 0.04 ? max(nk, 0.55) : nk;
  const nd = 0.02 + nv * 0.22;
  const nw = 0.06 + 0.1 * nv;
  const ox = 0.035 * wr;
  if (uz > 0) {
    top = min(top, nv < 0.55 ? (abs(ux) < nw ? 1.47 - nd * (1 - (ux * ux) / (nw * nw)) : 1.62) : 1.47 - nd + abs(ux - ox) * nd / nw);
  }
  if (nk > 0.85) {
    top = 1.34;
  }
  if (band) {
    top = 1.34;
  }
  let cover = tc > 0.04 ? max(hem - uy, (uy - top) * 0.6) : 9;
  const waist = lg > 0.04 || sk > 0.04 ? 1.03 : uw > 0.5 ? 0.97 : 0;
  cover = min(cover, uy - waist);
  if (uw > 0.5 && fem > 0.5 && tc <= 0.04) {
    cover = min(cover, max(1.19 - uy, uy - 1.33));
  }
  torso = min(torso, max(torso - th * clamp(-cover / 0.012, 0.4, 1), cover));
  // Wrapped, the outer side lies over the other: its edge runs on down
  // from the crossing toward the waist, then straight down.
  if (wr > 0.04 && tc > 0.28 && uz > 0) {
    const ex = min(ox + (1.47 - nd - uy) * nw / nd, ox + 0.05);
    torso = min(torso, max(torso - 0.004, max(max(ux - ex, uy - 1.47 + nd), cover)));
  }
  // A belt or sash round the waist over what is worn, a broad one tied
  // in a knot at the back.
  if (sa > 0.04) {
    const sb = 0.006 + 0.11 * sa;
    torso = min(torso, max(torso - th - 0.008, abs(uy - 0.99 - sb) - sb));
    if (sa > 0.6) {
      torso = min(torso, roundBox(ux, uy - 0.99 - sb, uz + (0.13 + 0.015 * fa) * w, 0.1 * sa, sb * 0.75, 0.03, 0.012));
    }
  }
  // Arms: an upper arm from the shoulder's round (the deltoid) to the
  // elbow, the biceps on the side the elbow folds to; a forearm thick by
  // the elbow, narrowing to the wrist; past it, a hand: a flat palm, four
  // fingers curling under as the grip closes, and a thumb. Drawn in full
  // only near the hand; from afar, a knob. Sleeves cover the arm from the
  // shoulder as far as they go. A broader, stronger or fatter body holds
  // its arms further out, the hands clear of the hips.
  const sl = tc > 0.28 ? 0.04 + clamp(k.n, 0, 1) * 0.92 : 0;
  const sl0 = nk > 0.85 ? 0.14 : 0;
  const g = clamp(k.s8, 0, 1);
  const outS = ribw + 0.012 * mu * w - 0.15;
  const outH = max(outS, hw + 0.012 * mu * w - 0.15);
  let arms = 10;
  for (let i = 0; i < 2; i++) {
    const side = i * 2 - 1;
    const S = joint(6 + i) + rt * (side * outS);
    const E = joint(8 + i) + rt * (side * outH);
    const W = joint(10 + i) + rt * (side * outH);
    const Hd = joint(12 + i) + rt * (side * outH);
    const ua = E - S;
    const uq = p - S;
    const ul = max(length3(ua.x, ua.y, ua.z), 0.001);
    const t1 = clamp((uq.x * ua.x + uq.y * ua.y + uq.z * ua.z) / (ul * ul), 0, 1);
    const fa2 = W - E;
    const fq = p - E;
    const fl2 = max(length3(fa2.x, fa2.y, fa2.z), 0.001);
    const t2 = clamp((fq.x * fa2.x + fq.y * fa2.y + fq.z * fa2.z) / (fl2 * fl2), 0, 1);
    const da0 = length3(uq.x - ua.x * t1, uq.y - ua.y * t1, uq.z - ua.z * t1);
    const db0 = length3(fq.x - fa2.x * t2, fq.y - fa2.y * t2, fq.z - fa2.z * t2);
    let arm = min(da0, db0) - 0.075 * w;
    if (min(da0, db0) < 0.18) {
      const au = ua / ul;
      const af = fa2 / fl2;
      // The inside of the elbow's bend (forward when straight).
      let bi = af + fw * 0.25;
      bi = bi - au * (bi.x * au.x + bi.y * au.y + bi.z * au.z);
      bi = bi / max(length3(bi.x, bi.y, bi.z), 0.001);
      const rS = (0.044 + 0.008 * mu + 0.012 * fa) * w;
      const B = S + ua * 0.5 + bi * (0.006 + 0.008 * mu) * w;
      const rB = (0.038 + 0.016 * mu + 0.012 * fa) * w;
      const rE = (0.034 + 0.004 * fa) * w;
      const upperArm = smoothUnion(cone(p.x, p.y, p.z, S.x, S.y, S.z, B.x, B.y, B.z, rS, rB), cone(p.x, p.y, p.z, B.x, B.y, B.z, E.x, E.y, E.z, rB, rE), 0.03);
      // The shoulder's round, over the top of the arm.
      const dm = S + au * 0.04 + rt * (side * 0.008 * w);
      const delt = sphere(p.x - dm.x, p.y - dm.y, p.z - dm.z, (0.045 + 0.012 * mu + 0.006 * fa) * w);
      const F = E + fa2 * 0.25;
      const rF = (0.038 + 0.011 * mu + 0.005 * fa) * w;
      const fore = smoothUnion(cone(p.x, p.y, p.z, E.x, E.y, E.z, F.x, F.y, F.z, rE, rF), cone(p.x, p.y, p.z, F.x, F.y, F.z, W.x, W.y, W.z, rF, (0.026 - 0.003 * fem) * w), 0.03);
      arm = smoothUnion(smoothUnion(upperArm, delt, 0.04), fore, 0.02);
    }
    // How far along the arm, shoulder (0) to wrist (1).
    const t = da0 < db0 ? 0.5 * t1 : 0.5 + 0.5 * t2;
    // A wide sleeve: a bell flaring from the elbow to the cuff, and wider
    // still a bag of cloth hanging from the arm as far as the cuff, falling
    // the way the arm lets it (down and behind when the arm hangs straight,
    // slipping back toward the shoulder as the arm is raised).
    const bell = sl > 0.5 ? 0.075 * min(hg * 2.5, 1) * clamp((t - 0.5) / (sl - 0.5), 0, 1) : 0;
    arm = min(arm, max(arm - th - bell, sl > 0 ? max(t - sl, sl0 - t) : 9));
    if (hg > 0.4 && sl > 0.6 && min(da0, db0) < 0.55) {
      const C = E + fa2 * (sl * 2 - 1);
      const A0 = S + ua * 0.5;
      let ad = C - A0;
      ad = ad / max(length3(ad.x, ad.y, ad.z), 0.001);
      const dn = vec3(0, -1, 0) + ad * ad.y;
      const gv = length3(dn.x, dn.y, dn.z);
      const bk = (fw.x * ad.x + fw.y * ad.y + fw.z * ad.z) * ad - fw;
      let dir = dn + bk * 0.3;
      dir = dir / max(length3(dir.x, dir.y, dir.z), 0.001);
      const dd = 0.4 * smoothstep(0.4, 1, hg) * clamp(1 - ad.y * 1.5, 0.15, 1);
      const Cd = C + vec3(0, -dd * 0.6 * (1 - gv), 0);
      const B1 = Cd + dir * (dd * mix(0.55, 1, gv));
      const B0 = A0 + dir * (dd * mix(0.55, 1, gv));
      arm = min(arm, min(min(triangle(px, py, pz, A0.x, A0.y, A0.z, C.x, C.y, C.z, Cd.x, Cd.y, Cd.z, 0.02), triangle(px, py, pz, A0.x, A0.y, A0.z, Cd.x, Cd.y, Cd.z, B1.x, B1.y, B1.z, 0.02)), triangle(px, py, pz, A0.x, A0.y, A0.z, B1.x, B1.y, B1.z, B0.x, B0.y, B0.z, 0.02)));
    }
    const hx = Hd.x;
    const hy = Hd.y;
    const hz = Hd.z;
    const near = length3(px - hx, py - hy, pz - hz);
    if (near > 0.22) {
      arms = min(arms, arm);
      // Never past the hand: an open one reaches further.
      arms = min(arms, near - 0.06 - (1 - g) * 0.09);
    } else {
      const hd = Hd - E;
      const al = max(length3(hd.x, hd.y, hd.z), 0.001);
      const dx = hd.x / al;
      const dy = hd.y / al;
      const dz = hd.z / al;
      // Palm-down: from "down and a little back", made square to the arm.
      const rd = -dy - 0.3 * dz;
      let nx = -dx * rd;
      let ny = -1 - dy * rd;
      let nz = -0.3 - dz * rd;
      const nl = max(length3(nx, ny, nz), 0.001);
      nx = nx / nl;
      ny = ny / nl;
      nz = nz / nl;
      const bx = dy * nz - dz * ny;
      const by = dz * nx - dx * nz;
      const bz = dx * ny - dy * nx;
      // The hand is drawn in its own frame: s across the knuckles, v out of
      // the palm, u along the fingers.
      const qx = px - hx;
      const qy = py - hy;
      const qz = pz - hz;
      const hs = qx * bx + qy * by + qz * bz;
      const hv = qx * nx + qy * ny + qz * nz;
      const hu = qx * dx + qy * dy + qz * dz;
      // A flat palm, a little thicker at the heel.
      const palm = roundBox(hs, hv + 0.002, hu - 0.002, 0.037 * w, (0.0115 + 0.003 * clamp(-hu * 20, 0, 1)) * w, 0.045, 0.011);
      // Four fingers of three joints, the middle one longest, the little
      // one short and thin; they fan a little when open and curl into the
      // palm as the grip closes, every joint bending a little at rest.
      const b1 = 0.14 + g * 1.45;
      const b2 = b1 + 0.16 + g * 1.6;
      const b3 = b2 + 0.1 + g * 1.05;
      let fingers = 10;
      let knuckles = 10;
      for (let j = 0; j < 4; j++) {
        const pinky = step(2.5, j);
        const fl = 0.092 - 0.008 * abs(j - 1) - 0.012 * pinky;
        const fr = (0.0098 - 0.0009 * pinky) * w;
        const sp = (j - 1.5) * 0.07 * (1 - g);
        const cs = cos(sp);
        const ss = sin(sp);
        const ks = (j - 1.5) * 0.0205 * w;
        const ku = 0.043 - 0.003 * abs(j - 1.2);
        const m1s = ks + ss * cos(b1) * fl * 0.46;
        const m1v = sin(b1) * fl * 0.46;
        const m1u = ku + cs * cos(b1) * fl * 0.46;
        const m2s = m1s + ss * cos(b2) * fl * 0.31;
        const m2v = m1v + sin(b2) * fl * 0.31;
        const m2u = m1u + cs * cos(b2) * fl * 0.31;
        const m3s = m2s + ss * cos(b3) * fl * 0.23;
        const m3v = m2v + sin(b3) * fl * 0.23;
        const m3u = m2u + cs * cos(b3) * fl * 0.23;
        fingers = min(fingers, min(capsule(hs, hv, hu, ks, 0, ku, m1s, m1v, m1u, fr), min(capsule(hs, hv, hu, m1s, m1v, m1u, m2s, m2v, m2u, fr * 0.93), capsule(hs, hv, hu, m2s, m2v, m2u, m3s, m3v, m3u, fr * 0.84))));
        knuckles = min(knuckles, length3(hs - ks, hv + 0.003, hu - ku + 0.004) - fr * 1.12);
      }
      // The thumb comes off the heel of the palm on the side toward the
      // body, angled out; it folds across the front of a fist.
      const ts = -side;
      const t1s = mix(0.55, 0.3, g) * ts;
      const t1v = mix(0.3, 0.5, g);
      const t1u = mix(0.78, 0.85, g);
      const t2s = mix(0.38, -0.15, g) * ts;
      const t2v = mix(0.18, 0.6, g);
      const t2u = mix(0.9, 0.75, g);
      const t3s = mix(0.22, -0.95, g) * ts;
      const t3v = mix(0.2, 0.1, g);
      const t3u = mix(0.95, 0.25, g);
      const l1 = length3(t1s, t1v, t1u);
      const l2 = length3(t2s, t2v, t2u);
      const l3 = length3(t3s, t3v, t3u);
      const p0s = ts * 0.026 * w;
      const p0v = 0.006;
      const p0u = -0.032;
      const p1s = p0s + t1s / l1 * 0.046;
      const p1v = p0v + t1v / l1 * 0.046;
      const p1u = p0u + t1u / l1 * 0.046;
      const p2s = p1s + t2s / l2 * 0.033;
      const p2v = p1v + t2v / l2 * 0.033;
      const p2u = p1u + t2u / l2 * 0.033;
      const p3s = p2s + t3s / l3 * 0.028;
      const p3v = p2v + t3v / l3 * 0.028;
      const p3u = p2u + t3u / l3 * 0.028;
      const thumb = min(capsule(hs, hv, hu, p0s, p0v, p0u, p1s, p1v, p1u, 0.0135 * w), min(capsule(hs, hv, hu, p1s, p1v, p1u, p2s, p2v, p2u, 0.0112 * w), capsule(hs, hv, hu, p2s, p2v, p2u, p3s, p3v, p3u, 0.0102 * w)));
      const hand = smoothUnion(smoothUnion(palm, knuckles, 0.006), min(fingers, thumb), 0.006);
      arms = min(arms, smoothUnion(arm, hand, 0.014));
    }
  }
  let body = smoothUnion(min(legs, arms), torso, 0.05);
  // A skirt (or a tunic's tail).
  const tun = tc > 0.9 ? (0.86 - hem) : 0;
  const drop = max(sk > 0.04 ? 0.12 + sk * 0.86 : 0, tun);
  if (drop > 0.01) {
    // Cloth hangs from the waist: over the seat and hips, across the
    // thighs wherever they go (a lap when sitting), and from each knee
    // straight down, flaring as it falls; it ends where the cloth runs
    // out, measured down from the waist, along the thighs, then down
    // from the knees.
    const sw = vec3(lx - 0.09, 0, 0);
    const H0 = joint(14) - sw;
    const H1 = joint(15) + sw;
    const K0 = joint(16) - sw;
    const K1 = joint(17) + sw;
    const rr = rT + 0.022;
    const fl = rr + 0.02 + 0.13 * min(drop, 0.8) * (1 - 0.6 * wr);
    const lap = min(triangle(px, py, pz, H0.x, H0.y, H0.z, H1.x, H1.y, H1.z, K1.x, K1.y, K1.z, rr), triangle(px, py, pz, H0.x, H0.y, H0.z, K1.x, K1.y, K1.z, K0.x, K0.y, K0.z, rr));
    const hang = min(min(cone(px, py, pz, K0.x, K0.y, K0.z, K0.x, 0.03, K0.z, rr, fl), cone(px, py, pz, K1.x, K1.y, K1.z, K1.x, 0.03, K1.z, rr, fl)), min(triangle(px, py, pz, K0.x, K0.y, K0.z, K1.x, K1.y, K1.z, K1.x, 0.03, K1.z, rr), triangle(px, py, pz, K0.x, K0.y, K0.z, K1.x, 0.03, K1.z, K0.x, 0.03, K0.z, rr)) - (fl - rr) * 0.8 * clamp((min(K0.y, K1.y) - py) / 0.5, 0, 1));
    const seat = ellipsoid(px - P.x, py - P.y + 0.02, pz - P.z + 0.01, hw + 0.015, 0.16, (0.115 + 0.02 * fa) * w + 0.012);
    let sd = smoothUnion(smoothUnion(seat, lap, 0.06), hang, 0.06);
    const Hm = (H0 + H1) * 0.5;
    const Km = (K0 + K1) * 0.5;
    const tv = Km - Hm;
    const tl2 = max(tv.x * tv.x + tv.y * tv.y + tv.z * tv.z, 0.0001);
    const st = ((px - Hm.x) * tv.x + (py - Hm.y) * tv.y + (pz - Hm.z) * tv.z) / tl2;
    const cl = max(0.13 + sqrt(tl2) * clamp(st, 0, 1) + max(Km.y - py, 0) * clamp((st - 0.75) * 4, 0, 1), P.y + 0.13 - py);
    sd = max(sd, max(cl - drop, py - P.y - 0.14));
    body = min(body, sd);
  }
  // The head, on the neck, the way the face points.
  const H = joint(4);
  let hu = H - N;
  hu = hu / max(length3(hu.x, hu.y, hu.z), 0.001);
  let hf = joint(5) - H;
  hf = hf - hu * (hf.x * hu.x + hf.y * hu.y + hf.z * hu.z);
  hf = hf / max(length3(hf.x, hf.y, hf.z), 0.001);
  const hr0 = vec3(hu.y * hf.z - hu.z * hf.y, hu.z * hf.x - hu.x * hf.z, hu.x * hf.y - hu.y * hf.x);
  const dh = p - H;
  const hx = dh.x * hr0.x + dh.y * hr0.y + dh.z * hr0.z;
  const hy = dh.x * hu.x + dh.y * hu.y + dh.z * hu.z;
  const hz = dh.x * hf.x + dh.y * hf.y + dh.z * hf.z;
  const hl = clamp(k.h, 0, 1);
  const style = clamp(k.j, 0, 1);
  const curly = style > 0.3 && style < 0.65 ? 1 : 0;
  const tied = style >= 0.65 ? 1 : 0;
  const swayx = 0.012 * sin(k.s11 * 1.7 + k.seed * 6) + 0.025 * sin(k.f) * (1 - still * 0.5);
  const swayz = 0.01 * sin(k.s11 * 1.1 + k.seed * 3) + 0.02 * abs(sin(k.f));
  const hr = length3(hx, hy, hz);
  // A hat: a kerchief, a cap, a brimmed hat, a wide one, a tall one.
  const hk = clamp(k.v, 0, 1);
  let hat = 10;
  if (hk > 0.08) {
    if (hr > 0.42) {
      hat = hr - 0.32;
    } else if (hk < 0.3) {
      hat = ellipsoid(hx, hy - 0.022, hz + 0.014, 0.104, 0.119, 0.117);
      hat = max(hat, min(hz - 0.02, 0.068 - hy + abs(hx) * 0.25));
      hat = max(hat, -0.06 - hy);
      hat = min(hat, sphere(hx, hy + 0.05, hz + 0.105, 0.022));
    } else if (hk < 0.5) {
      hat = max(ellipsoid(hx, hy - 0.05, hz + 0.004, 0.107, 0.08, 0.117), 0.045 - hy);
      hat = min(hat, max(ellipsoid(hx, hy - 0.05, hz - 0.085, 0.085, 0.009, 0.07), 0.05 - hz));
    } else {
      const wide = hk > 0.7 && hk < 0.9 ? 1 : 0;
      const tall = hk >= 0.9 ? 1 : 0;
      const ch = 0.045 + 0.02 * (1 - wide) + 0.045 * tall;
      hat = cappedCone(hx, hy - 0.05 - ch, hz + 0.005, ch, 0.1, 0.085 + 0.005 * tall);
      const br = 0.15 + 0.11 * wide - 0.02 * tall;
      hat = min(hat, cylinder(hx, hy - 0.052 + length2(hx, hz) * 0.12 * wide, hz + 0.005, br, 0.004));
    }
  }
  let head = hat;
  if (hr > 0.26) {
    head = hr - 0.2;
  } else {
    // Skull, face and jaw; a nose, brow, ears, lips.
    const cranium = ellipsoid(hx, hy - 0.015, hz + 0.01, 0.092, 0.108, 0.106);
    const jaw = ellipsoid(hx, hy + 0.04, hz - 0.03, 0.07 + 0.01 * (1 - fem), 0.075, 0.075);
    head = smoothUnion(cranium, jaw, 0.04);
    const open = clamp(k.s9, 0, 1);
    head = smoothUnion(head, sphere(hx, hy + 0.088 + open * 0.01, hz - 0.066, 0.027 - 0.004 * fem), 0.02);
    // The brow and the eyes under it: deep-set under a strong brow, or
    // shallow under a low flat one.
    const es = clamp(k.y, 0, 1);
    head = smoothUnion(head, capsule(hx, hy, hz, -0.046, 0.04 - 0.003 * es, 0.086 - 0.006 * es, 0.046, 0.04 - 0.003 * es, 0.086 - 0.006 * es, 0.011 - 0.004 * es), 0.012);
    // The eyes: balls the face swells over with no seam round them; the lids
    // are drawn on them by color.
    const ball = length3(abs(hx) - 0.034, hy - 0.011, hz - 0.081) - 0.017;
    head = smoothUnion(head, ball, 0.006);
    // The nose: narrow and high-bridged, or broad and low-bridged.
    const nb = clamp(k.z, 0, 1);
    const nose = capsule(hx, hy, hz, 0, 0.018, 0.099 - 0.016 * nb, 0, -0.022, 0.118 - 0.01 * nb - 0.004 * fem, 0.0100 + 0.004 * nb - 0.002 * fem);
    head = smoothUnion(head, min(nose, ellipsoid(hx, hy + 0.025, hz - 0.1, 0.014 + 0.012 * nb, 0.011 + 0.001 * nb, 0.012)), 0.01);
    head = smoothUnion(head, ellipsoid(abs(hx) - 0.092, hy + 0.0, hz + 0.005, 0.013, 0.03, 0.019), 0.008);
    const lips = min(ellipsoid(hx, hy + 0.051, hz - 0.095, 0.024, 0.0075, 0.01), ellipsoid(hx, hy + 0.066 + open * 0.012, hz - 0.091, 0.022, 0.0085 + 0.002 * fem, 0.011));
    head = smoothUnion(head, lips, 0.006);
    // A beard on the jaw, a moustache above the lip.
    const bd = clamp(k.s, 0, 1) * (1 - fem);
    if (bd > 0.3) {
      let beard = ellipsoid(hx, hy + 0.07 + 0.03 * bd, hz - 0.045, 0.078, 0.04 + 0.05 * bd, 0.068);
      beard = max(beard, hy + 0.04);
      beard = min(beard, ellipsoid(hx, hy + 0.044, hz - 0.098, 0.028, 0.007, 0.01));
      head = smoothUnion(head, beard, 0.01);
    }
    // The mouth, open as they talk.
    head = smoothSubtract(head, ellipsoid(hx, hy + 0.059 + open * 0.007, hz - 0.098, 0.018, 0.0025 + 0.012 * open, 0.016), 0.004);
    // Hair: a cap over the skull (the face left clear), and below it what
    // falls loose or is tied back.
    if (hl > 0.05) {
      const thick = 0.004 + 0.008 * smoothstep(0.1, 0.45, hl) + 0.02 * curly;
      let cap = ellipsoid(hx, hy - 0.022, hz + 0.014, 0.093 + thick, 0.108 + thick, 0.106 + thick);
      cap = max(cap, min(hz - 0.03, 0.058 - hy + abs(hx) * 0.3));
      cap = max(cap, -0.03 - smoothstep(0.15, 0.5, hl) * 0.05 + hz * 0.3 - hy);
      // Under a hat only what shows below it; a kerchief hides it all.
      if (hk > 0.08) {
        cap = max(cap, hk < 0.3 ? 1 : hy - 0.05);
      }
      if (curly > 0) {
        cap = cap - (noise3(hx * 70, hy * 70, hz * 70) - 0.5) * 0.012;
      }
      head = min(head, cap);
    }
  }
  // Long hair falls behind the head and over the back; tied, a bun and a tail.
  if (hl > 0.38 && tied < 1 && hr < 0.9) {
    const len = mix(0.1, 0.62, (hl - 0.38) / 0.62);
    const tt = clamp(-hy / len, 0, 1);
    // A mass draped round the back of the head and down the back,
    // fuller below, never in front of the ears.
    const dz = hz + 0.03 + 0.035 * tt - swayz * tt;
    const dx = hx - swayx * tt;
    const ax = 0.1 + 0.028 * tt + 0.016 * curly;
    const az = 0.074 + 0.01 * tt + 0.014 * curly;
    let fall = (length2(dx / ax, dz / az) - 1) * az;
    fall = max(fall, max(hz - 0.035 + 0.07 * tt, max(-hy - len, hy - 0.07)));
    if (curly > 0 && fall < 0.05) {
      fall = fall - (noise3(hx * 50, hy * 50, hz * 50) - 0.5) * 0.016;
    }
    head = min(head, fall);
  }
  if (hl > 0.3 && tied > 0 && hr < 0.9) {
    head = min(head, sphere(hx, hy - 0.025, hz + 0.115, 0.03 + 0.02 * hl));
    if (hl > 0.55) {
      const tl = 0.12 + 0.35 * hl;
      // A tail from the bun, falling close down the back of the neck, tapering.
      const tm = vec3(swayx, -0.04 - tl * 0.35, -0.13);
      head = min(head, smoothUnion(cone(hx, hy, hz, 0, -0.03, -0.12, tm.x, tm.y, tm.z, 0.024, 0.02), cone(hx, hy, hz, tm.x, tm.y, tm.z, swayx * 2, -0.04 - tl, -0.125 - swayz * 2, 0.02, 0.01), 0.01));
    }
  }
  return smoothUnion(body, head, 0.025) * h;
}

export function color(x, y, z, k) {
  const h = clamp(k.a, 1.3, 2.0) / 1.75;
  const w = clamp(k.b, 0.7, 1.4);
  const fem = smoothstep(0.3, 0.7, k.g);
  const crouch = clamp(k.s6, 0, 1);
  const mu = clamp(k.aa, 0, 1);
  const fa = clamp(k.ab, 0, 1);
  const px = x / h;
  const py = y / h;
  const pz = z / h;
  const p = vec3(px, py, pz);
  // The torso's frame, as sdf() has it.
  const P = joint(0);
  const N = joint(3);
  let up = N - P;
  up = up / max(length3(up.x, up.y, up.z), 0.001);
  let rt = joint(7) - joint(6);
  rt = rt - up * (rt.x * up.x + rt.y * up.y + rt.z * up.z);
  rt = rt / max(length3(rt.x, rt.y, rt.z), 0.001);
  const fw = vec3(rt.y * up.z - rt.z * up.y, rt.z * up.x - rt.x * up.z, rt.x * up.y - rt.y * up.x);
  const dp = p - P;
  const ux = dp.x * rt.x + dp.y * rt.y + dp.z * rt.z;
  const uy = dp.x * up.x + dp.y * up.y + dp.z * up.z + 0.9;
  const uz = dp.x * fw.x + dp.y * fw.y + dp.z * fw.z;
  const hip = P.y;
  // Skin: pale … brown … deep brown, rosy or golden beneath.
  const tone = clamp(k.c, 0, 1);
  const warm = clamp(k.x, 0, 1);
  const pale = mix(rgb(246, 210, 196), rgb(240, 212, 166), warm);
  const mid = mix(rgb(176, 120, 100), rgb(184, 132, 82), warm);
  const deep = mix(rgb(62, 40, 36), rgb(72, 48, 28), warm);
  const skin = mix(mix(pale, mid, clamp(tone * 2, 0, 1)), deep, clamp(tone * 2 - 1, 0, 1));
  // Hair: black, browns, auburn, blond, flaxen, then grey.
  const hc = clamp(k.i, 0, 1);
  let hairc = mix(rgb(22, 18, 16), rgb(58, 38, 26), clamp(hc / 0.25, 0, 1));
  hairc = mix(hairc, rgb(105, 70, 42), clamp((hc - 0.25) / 0.2, 0, 1));
  hairc = mix(hairc, rgb(140, 58, 28), clamp((hc - 0.45) / 0.15, 0, 1));
  hairc = mix(hairc, rgb(196, 160, 96), clamp((hc - 0.6) / 0.15, 0, 1));
  hairc = mix(hairc, rgb(224, 210, 170), clamp((hc - 0.75) / 0.15, 0, 1));
  hairc = mix(hairc, rgb(176, 174, 170), clamp((hc - 0.9) / 0.1, 0, 1));
  // Cloth: a hue at a shade; past 1 the colour fades to grey.
  const tgrey = clamp(k.d - 1, 0, 0.2) * 5;
  const topv = mix(0.18, 0.92, clamp(k.k, 0, 1));
  const topc = mix(hsv(k.d, 0.5 * (1 - abs(k.k - 0.5)), topv), rgb(255, 255, 255) * topv, tgrey);
  const bgrey = clamp(k.e - 1, 0, 0.2) * 5;
  const botv = mix(0.15, 0.85, clamp(k.l, 0, 1));
  const botc = mix(hsv(k.e, 0.45 * (1 - abs(k.l - 0.5)), botv), rgb(255, 255, 255) * botv, bgrey);
  const trimc = mix(hsv(k.u, 0.55, 0.55), rgb(120, 116, 110), clamp(k.u - 1, 0, 0.2) * 5);
  const under = mix(rgb(232, 226, 214), trimc, 0.15);
  const tc = clamp(k.m, 0, 1);
  const sk = clamp(k.p, 0, 1);
  const lg = clamp(k.q, 0, 1);
  const sh = clamp(k.r, 0, 1);
  const uw = clamp(k.t, 0, 1);
  const nk = clamp(k.o, 0, 1);
  const hg = clamp(k.ac, 0, 1);
  const wr = clamp(k.ad, 0, 1);
  const sa = clamp(k.ae, 0, 1);
  const band = tc > 0.04 && tc <= 0.28;
  // The neckline, as sdf() cuts it.
  const nv = wr > 0.04 ? max(nk, 0.55) : nk;
  const nd = 0.02 + nv * 0.22;
  const nw = 0.06 + 0.1 * nv;
  const ox = 0.035 * wr;
  const hem = tc > 0.28 ? mix(1.17, 0.72, (tc - 0.28) / 0.72) : 1.19;
  const topp = topc;
  // The head.
  const H = joint(4);
  let hu = H - N;
  hu = hu / max(length3(hu.x, hu.y, hu.z), 0.001);
  let hf = joint(5) - H;
  hf = hf - hu * (hf.x * hu.x + hf.y * hu.y + hf.z * hu.z);
  hf = hf / max(length3(hf.x, hf.y, hf.z), 0.001);
  const hr0 = vec3(hu.y * hf.z - hu.z * hf.y, hu.z * hf.x - hu.x * hf.z, hu.x * hf.y - hu.y * hf.x);
  const dh = p - H;
  const hx = dh.x * hr0.x + dh.y * hr0.y + dh.z * hr0.z;
  const hy = dh.x * hu.x + dh.y * hu.y + dh.z * hu.z;
  const hz = dh.x * hf.x + dh.y * hf.y + dh.z * hf.z;
  const hl = clamp(k.h, 0, 1);
  const style = clamp(k.j, 0, 1);
  const curly = style > 0.3 && style < 0.65 ? 1 : 0;
  const tied = style >= 0.65 ? 1 : 0;
  const still = 1 - clamp(max(k.s2, k.s3) * 2 + crouch, 0, 1);
  const swayx = 0.012 * sin(k.s11 * 1.7 + k.seed * 6) + 0.025 * sin(k.f) * (1 - still * 0.5);
  const swayz = 0.01 * sin(k.s11 * 1.1 + k.seed * 3) + 0.02 * abs(sin(k.f));
  const hr = length3(hx, hy, hz);
  // A hat: a kerchief, a cap, a brimmed hat, a wide one, a tall one.
  const hk = clamp(k.v, 0, 1);
  let hat = 10;
  if (hk > 0.08) {
    if (hr > 0.42) {
      hat = hr - 0.32;
    } else if (hk < 0.3) {
      hat = ellipsoid(hx, hy - 0.022, hz + 0.014, 0.104, 0.119, 0.117);
      hat = max(hat, min(hz - 0.02, 0.068 - hy + abs(hx) * 0.25));
      hat = max(hat, -0.06 - hy);
      hat = min(hat, sphere(hx, hy + 0.05, hz + 0.105, 0.022));
    } else if (hk < 0.5) {
      hat = max(ellipsoid(hx, hy - 0.05, hz + 0.004, 0.107, 0.08, 0.117), 0.045 - hy);
      hat = min(hat, max(ellipsoid(hx, hy - 0.05, hz - 0.085, 0.085, 0.009, 0.07), 0.05 - hz));
    } else {
      const wide = hk > 0.7 && hk < 0.9 ? 1 : 0;
      const tall = hk >= 0.9 ? 1 : 0;
      const ch = 0.045 + 0.02 * (1 - wide) + 0.045 * tall;
      hat = cappedCone(hx, hy - 0.05 - ch, hz + 0.005, ch, 0.1, 0.085 + 0.005 * tall);
      const br = 0.15 + 0.11 * wide - 0.02 * tall;
      hat = min(hat, cylinder(hx, hy - 0.052 + length2(hx, hz) * 0.12 * wide, hz + 0.005, br, 0.004));
    }
  }
  if (hat < 0.006) {
    // A band round the crown.
    return hk > 0.5 && hy < 0.075 && hy > 0.058 ? trimc * 0.55 : trimc * (0.9 + 0.2 * noise3(hx * 90, hy * 90, hz * 90));
  }
  if (hl > 0.38 && tied < 1 && hr < 0.9) {
    const len = mix(0.1, 0.62, (hl - 0.38) / 0.62);
    const tt = clamp(-hy / len, 0, 1);
    const dz = hz + 0.03 + 0.035 * tt - swayz * tt;
    const dx = hx - swayx * tt;
    const ax = 0.1 + 0.028 * tt + 0.016 * curly;
    const az = 0.074 + 0.01 * tt + 0.014 * curly;
    let fall = (length2(dx / ax, dz / az) - 1) * az;
    fall = max(fall, max(hz - 0.035 + 0.07 * tt, max(-hy - len, hy - 0.07)));
    if (fall < 0.012 + 0.008 * curly) {
      return hairc * (0.85 + 0.3 * noise3(hx * 40, hy * 200, hz * 40));
    }
  }
  if (hl > 0.3 && tied > 0 && hr < 0.9) {
    const tl = 0.12 + 0.35 * hl;
    const bun = sphere(hx, hy - 0.025, hz + 0.115, 0.03 + 0.02 * hl);
    const tm = vec3(swayx, -0.04 - tl * 0.35, -0.13);
    const tail = hl > 0.55 ? min(cone(hx, hy, hz, 0, -0.03, -0.12, tm.x, tm.y, tm.z, 0.024, 0.02), cone(hx, hy, hz, tm.x, tm.y, tm.z, swayx * 2, -0.04 - tl, -0.125 - swayz * 2, 0.02, 0.01)) : 10;
    if (min(bun, tail) < 0.008) {
      return hairc * (0.85 + 0.3 * noise3(hx * 120, hy * 120, hz * 120));
    }
  }
  if (hr < 0.2 && (hy > -0.1 || (uy > 1.47 && length2(ux, uz + 0.01) < (0.05 + 0.01 * mu + 0.008 * fa) * w + 0.03))) {
    const open = clamp(k.s9, 0, 1);
    const shut = clamp(k.s10, 0, 1);
    // Hair on the skull.
    if (hl > 0.05) {
      const thick = 0.004 + 0.008 * smoothstep(0.1, 0.45, hl) + 0.02 * curly;
      let cap = ellipsoid(hx, hy - 0.022, hz + 0.014, 0.093 + thick, 0.108 + thick, 0.106 + thick);
      cap = max(cap, min(hz - 0.03, 0.058 - hy + abs(hx) * 0.3));
      cap = max(cap, -0.03 - smoothstep(0.15, 0.5, hl) * 0.05 + hz * 0.3 - hy);
      if (hk > 0.08) {
        cap = max(cap, hk < 0.3 ? 1 : hy - 0.05);
      }
      if (cap < 0.004 + 0.008 * curly) {
        return hairc * (0.85 + 0.3 * noise3(hx * 50, hy * 160, hz * 50));
      }
    }
    // A little colour in the cheeks (over the lower lids too).
    const cheek = length3(abs(hx) - 0.05, hy + 0.025, hz - 0.07);
    const face = mix(skin, rgb(214, 120, 110), clamp(0.025 - cheek, 0, 0.025) * (6 + 6 * fem));
    // Eyes: white, an iris, the pupil; lids that come down to blink.
    const ex = abs(hx) - 0.034;
    const ey = hy - 0.011;
    const ez = hz - 0.081;
    if (length3(ex, ey, ez) < 0.019 && ez > 0.0) {
      // Narrower eyes tilt up at the outer corner (ex > 0) under a fold.
      const es = clamp(k.y, 0, 1);
      const tilt = ex * 0.15 * es;
      const lid = 0.0068 - 0.0036 * es - shut * 0.019 - abs(ex) * 0.2 + tilt;
      const lidLo = -0.0068 + 0.0016 * es + abs(ex) * 0.15 + tilt;
      // Shut, the lashes meet in a line along the lower lid.
      if (lid + 0.0025 < lidLo + 0.001 && abs(ey - lidLo) < 0.0007 && abs(ex) < 0.013) {
        return rgb(34, 24, 22);
      }
      if (ey > lid + 0.0025 || ey < lidLo) {
        // The lid, shaded only near its edge so it melts into the face; a
        // crease over a round eye's lid, a smooth fold over a narrow one.
        const edge = clamp(max(ey - lid - 0.0025, lidLo - ey) / 0.003, 0, 1);
        const fade = clamp((0.019 - length3(ex, ey, ez)) / 0.004, 0, 1);
        const crease = ey > lid + 0.0045 && ey < lid + 0.0065 ? 0.2 * (1 - es / 0.6) * fade : 0;
        return face * (0.86 + 0.14 * edge - max(crease, 0));
      }
      if (ey > lid - 0.0005) {
        return rgb(34, 24, 22);
      }
      const ir = length2(ex, ey + 0.0005);
      if (ir < 0.0038) {
        return rgb(14, 12, 12);
      }
      if (ir < 0.0082) {
        const ec = clamp(k.w, 0, 1);
        let iris = mix(rgb(34, 22, 16), rgb(92, 58, 34), clamp(ec / 0.25, 0, 1));
        iris = mix(iris, rgb(120, 92, 46), clamp((ec - 0.25) / 0.2, 0, 1));
        iris = mix(iris, rgb(90, 116, 70), clamp((ec - 0.45) / 0.15, 0, 1));
        iris = mix(iris, rgb(112, 120, 126), clamp((ec - 0.6) / 0.2, 0, 1));
        iris = mix(iris, rgb(70, 112, 160), clamp((ec - 0.8) / 0.2, 0, 1));
        return iris * (0.8 + 0.4 * (ir / 0.0082));
      }
      return rgb(236, 230, 222);
    }
    // Brows.
    if (hz > 0.07 && abs(hx) > 0.012 && abs(hx) < 0.056 && abs(hy - 0.04 + abs(hx) * 0.1) < 0.0055 - fem * 0.0015) {
      return mix(hairc, rgb(30, 24, 20), 0.35);
    }
    // The mouth: lips, and inside it the teeth and the dark.
    const my = hy + 0.059 + open * 0.007;
    if (abs(hx) < 0.03 && hz > 0.075 && my > -0.019 - open * 0.01 && my < 0.014) {
      const inside = ellipsoid(hx, my, hz - 0.098, 0.018, 0.0025 + 0.012 * open, 0.016);
      if (inside < 0.002 && hz < 0.096) {
        return my < -0.002 - open * 0.004 ? rgb(70, 22, 26) : rgb(222, 214, 198);
      }
      // Lips: fuller in the middle, a bow on the upper one.
      const lw = 0.025 - 0.004 * fem;
      const lh = (my > 0 ? 0.0085 - 0.0025 * smoothstep(0.0, 0.006, 0.006 - abs(hx)) : 0.0105 + 0.002 * fem) + open * 0.009;
      if ((hx * hx) / (lw * lw) + (my * my) / (lh * lh) < 1) {
        return mix(skin, rgb(176, 78, 82), 0.38 + 0.25 * fem);
      }
    }
    // Beard and moustache; stubble.
    const bd = clamp(k.s, 0, 1) * (1 - fem);
    if (bd > 0.3) {
      let beard = ellipsoid(hx, hy + 0.07 + 0.03 * bd, hz - 0.045, 0.078, 0.04 + 0.05 * bd, 0.068);
      beard = max(beard, hy + 0.04);
      beard = min(beard, ellipsoid(hx, hy + 0.044, hz - 0.098, 0.028, 0.007, 0.01));
      if (beard < 0.004) {
        return hairc * (0.75 + 0.3 * noise3(hx * 90, hy * 150, hz * 90));
      }
    } else if (bd > 0.12 && hy < -0.035 && hz > -0.02) {
      return mix(skin, hairc, 0.3);
    }
    return face;
  }
  const lx = (0.09 + 0.012 * fem) * w;
  const ribw = (0.15 - 0.025 * fem + 0.012 * mu + 0.02 * fa) * w;
  const hw = (0.15 + 0.03 * fem + 0.03 * fa) * w;
  const outS = ribw + 0.012 * mu * w - 0.15;
  const outH = max(outS, hw + 0.012 * mu * w - 0.15);
  // A wide sleeve's bell and bag, as sdf() draws them.
  const slv = tc > 0.28 ? 0.04 + clamp(k.n, 0, 1) * 0.92 : 0;
  if (hg > 0.04 && slv > 0.5) {
    for (let i = 0; i < 2; i++) {
      const side = i * 2 - 1;
      const S = joint(6 + i) + rt * (side * outS);
      const E = joint(8 + i) + rt * (side * outH);
      const W = joint(10 + i) + rt * (side * outH);
      const fa2 = W - E;
      const fq = p - E;
      const t2 = clamp((fq.x * fa2.x + fq.y * fa2.y + fq.z * fa2.z) / max(fa2.x * fa2.x + fa2.y * fa2.y + fa2.z * fa2.z, 0.0001), 0, 1);
      const bell = 0.075 * min(hg * 2.5, 1) * clamp((0.5 * t2) / (slv - 0.5), 0, 1);
      if (0.5 + 0.5 * t2 < slv && length3(fq.x - fa2.x * t2, fq.y - fa2.y * t2, fq.z - fa2.z * t2) < 0.05 * w + bell + 0.012) {
        return topp;
      }
      if (hg > 0.4 && slv > 0.6) {
        const C = E + fa2 * (slv * 2 - 1);
        const A0 = S + (E - S) * 0.5;
        let ad = C - A0;
        ad = ad / max(length3(ad.x, ad.y, ad.z), 0.001);
        const dn = vec3(0, -1, 0) + ad * ad.y;
        const gv = length3(dn.x, dn.y, dn.z);
        const bk = (fw.x * ad.x + fw.y * ad.y + fw.z * ad.z) * ad - fw;
        let dir = dn + bk * 0.3;
        dir = dir / max(length3(dir.x, dir.y, dir.z), 0.001);
        const dd = 0.4 * smoothstep(0.4, 1, hg) * clamp(1 - ad.y * 1.5, 0.15, 1);
        const Cd = C + vec3(0, -dd * 0.6 * (1 - gv), 0);
        const B1 = Cd + dir * (dd * mix(0.55, 1, gv));
        const B0 = A0 + dir * (dd * mix(0.55, 1, gv));
        const bag = min(min(triangle(px, py, pz, A0.x, A0.y, A0.z, C.x, C.y, C.z, Cd.x, Cd.y, Cd.z, 0.02), triangle(px, py, pz, A0.x, A0.y, A0.z, Cd.x, Cd.y, Cd.z, B1.x, B1.y, B1.z, 0.02)), triangle(px, py, pz, A0.x, A0.y, A0.z, B1.x, B1.y, B1.z, B0.x, B0.y, B0.z, 0.02));
        if (bag < 0.006) {
          return topp;
        }
      }
    }
  }
  // A skirt or a tunic's tail, as sdf() hangs it.
  const tun = tc > 0.9 ? (0.86 - hem) : 0;
  const drop = max(sk > 0.04 ? 0.12 + sk * 0.86 : 0, tun);
  if (drop > 0.01) {
    const LX = (0.09 + 0.012 * fem) * w;
    const RT = (0.082 + 0.012 * fem + 0.022 * fa + 0.012 * mu) * w;
    const HW = (0.15 + 0.03 * fem + 0.03 * fa) * w;
    // Cloth hangs from the waist: over the seat and hips, across the
    // thighs wherever they go (a lap when sitting), and from each knee
    // straight down, flaring as it falls; it ends where the cloth runs
    // out, measured down from the waist, along the thighs, then down
    // from the knees.
    const sw = vec3(LX - 0.09, 0, 0);
    const H0 = joint(14) - sw;
    const H1 = joint(15) + sw;
    const K0 = joint(16) - sw;
    const K1 = joint(17) + sw;
    const rr = RT + 0.022;
    const fl = rr + 0.02 + 0.13 * min(drop, 0.8) * (1 - 0.6 * wr);
    const lap = min(triangle(px, py, pz, H0.x, H0.y, H0.z, H1.x, H1.y, H1.z, K1.x, K1.y, K1.z, rr), triangle(px, py, pz, H0.x, H0.y, H0.z, K1.x, K1.y, K1.z, K0.x, K0.y, K0.z, rr));
    const hang = min(min(cone(px, py, pz, K0.x, K0.y, K0.z, K0.x, 0.03, K0.z, rr, fl), cone(px, py, pz, K1.x, K1.y, K1.z, K1.x, 0.03, K1.z, rr, fl)), min(triangle(px, py, pz, K0.x, K0.y, K0.z, K1.x, K1.y, K1.z, K1.x, 0.03, K1.z, rr), triangle(px, py, pz, K0.x, K0.y, K0.z, K1.x, 0.03, K1.z, K0.x, 0.03, K0.z, rr)) - (fl - rr) * 0.8 * clamp((min(K0.y, K1.y) - py) / 0.5, 0, 1));
    const seat = ellipsoid(px - P.x, py - P.y + 0.02, pz - P.z + 0.01, HW + 0.015, 0.16, (0.115 + 0.02 * fa) * w + 0.012);
    let sd = smoothUnion(smoothUnion(seat, lap, 0.06), hang, 0.06);
    const Hm = (H0 + H1) * 0.5;
    const Km = (K0 + K1) * 0.5;
    const tv = Km - Hm;
    const tl2 = max(tv.x * tv.x + tv.y * tv.y + tv.z * tv.z, 0.0001);
    const st = ((px - Hm.x) * tv.x + (py - Hm.y) * tv.y + (pz - Hm.z) * tv.z) / tl2;
    const cl = max(0.13 + sqrt(tl2) * clamp(st, 0, 1) + max(Km.y - py, 0) * clamp((st - 0.75) * 4, 0, 1), P.y + 0.13 - py);
    sd = max(sd, max(cl - drop, py - P.y - 0.14));
    if (sd < 0.02) {
      if (sa > 0.04 && uy > 0.985 && uy < 1.0 + 0.22 * sa) {
        return trimc;
      }
      const c = sk > 0.04 && sk * 0.86 + 0.12 >= tun ? botc : topp;
      const edge = wr > 0.04 && uz > 0 && ux < ox + 0.05 && ux > ox + 0.05 - 0.008 - 0.022 * wr;
      return cl > drop - 0.02 || edge ? mix(c, trimc, 0.5) : c;
    }
  }
  // Which part the point is on: the nearest of the legs, the arms (a hand
  // past the wrist) and the torso, each measured round its bones as sdf()
  // draws it, so a hand by the hip never colours the trousers.
  let armd = 9;
  let armt = 0;
  let legd = 9;
  let legh = 0;
  for (let i = 0; i < 2; i++) {
    const side = i * 2 - 1;
    const S = joint(6 + i) + rt * (side * outS);
    const E = joint(8 + i) + rt * (side * outH);
    const W = joint(10 + i) + rt * (side * outH);
    const Hd = joint(12 + i) + rt * (side * outH);
    const ua = E - S;
    const uq = p - S;
    const t1 = clamp((uq.x * ua.x + uq.y * ua.y + uq.z * ua.z) / max(ua.x * ua.x + ua.y * ua.y + ua.z * ua.z, 0.0001), 0, 1);
    const da = length3(uq.x - ua.x * t1, uq.y - ua.y * t1, uq.z - ua.z * t1) - mix(0.05 + 0.014 * mu + 0.014 * fa, 0.038, t1) * w;
    const fa2 = W - E;
    const fq = p - E;
    const t2 = clamp((fq.x * fa2.x + fq.y * fa2.y + fq.z * fa2.z) / max(fa2.x * fa2.x + fa2.y * fa2.y + fa2.z * fa2.z, 0.0001), 0, 1);
    const db = length3(fq.x - fa2.x * t2, fq.y - fa2.y * t2, fq.z - fa2.z * t2) - mix(0.04 + 0.01 * mu, 0.026, t2) * w;
    // Past the wrist, along the forearm: the hand.
    const fl = max(length3(fa2.x, fa2.y, fa2.z), 0.001);
    const past = ((px - W.x) * fa2.x + (py - W.y) * fa2.y + (pz - W.z) * fa2.z) / fl;
    const ht = clamp(((px - W.x) * (Hd.x - W.x) + (py - W.y) * (Hd.y - W.y) + (pz - W.z) * (Hd.z - W.z)) / max((Hd.x - W.x) * (Hd.x - W.x) + (Hd.y - W.y) * (Hd.y - W.y) + (Hd.z - W.z) * (Hd.z - W.z), 0.0001), 0, 2.2);
    const dh = past > -0.004 ? length3(px - W.x - (Hd.x - W.x) * ht, py - W.y - (Hd.y - W.y) * ht, pz - W.z - (Hd.z - W.z) * ht) - 0.03 : 9;
    const d = min(min(da, db), dh);
    if (d < armd) {
      armd = d;
      armt = dh <= min(da, db) ? 1.2 : da < db ? 0.5 * t1 : 0.5 + 0.5 * t2;
    }
    const wide = vec3(side * (lx - 0.09), 0, 0);
    const Hp = joint(14 + i) + wide;
    const K = joint(16 + i) + wide;
    const A = joint(18 + i) + wide;
    const T = joint(20 + i) + wide;
    const ta = K - Hp;
    const tq = p - Hp;
    const s1 = clamp((tq.x * ta.x + tq.y * ta.y + tq.z * ta.z) / max(ta.x * ta.x + ta.y * ta.y + ta.z * ta.z, 0.0001), 0, 1);
    const dt = length3(tq.x - ta.x * s1, tq.y - ta.y * s1, tq.z - ta.z * s1) - mix(0.082 + 0.012 * fem + 0.022 * fa + 0.012 * mu, 0.05, s1) * w;
    const ca = A - K;
    const cq = p - K;
    const s2 = clamp((cq.x * ca.x + cq.y * ca.y + cq.z * ca.z) / max(ca.x * ca.x + ca.y * ca.y + ca.z * ca.z, 0.0001), 0, 1);
    const dc = length3(cq.x - ca.x * s2, cq.y - ca.y * s2, cq.z - ca.z * s2) - mix(0.05, 0.031, s2) * w;
    const fo = T - A;
    const fq2 = p - A;
    const s3 = clamp((fq2.x * fo.x + fq2.y * fo.y + fq2.z * fo.z) / max(fo.x * fo.x + fo.y * fo.y + fo.z * fo.z, 0.0001), -0.4, 1);
    const df = length3(fq2.x - fo.x * s3, fq2.y - fo.y * s3, fq2.z - fo.z * s3) - 0.045;
    const dl = min(dt, min(dc, df));
    if (dl < legd) {
      legd = dl;
      legh = dt < dc ? mix(0.9, 0.5, s1) : mix(0.5, 0.1, s2);
      if (df <= min(dt, dc)) {
        // The sole and toe darker; up the heel the shoe's own colour.
        legh = length3(fq2.x, fq2.y, fq2.z) < 0.03 ? 0.11 : 0.05 - 0.035 * clamp(-fq2.y / 0.08, 0, 1);
      }
    }
  }
  // The torso's own distance: ribs, belly, hips and seat, neck.
  const dtor = min(min(
    ellipsoid(ux, uy - 1.29, uz, ribw + 0.02, 0.19, 0.12 * w),
    ellipsoid(ux, uy - 1.07 + 0.02 * fa, uz - 0.045 * fa, (0.128 + 0.05 * fa) * w + 0.01, 0.17, (0.09 + 0.06 * fa) * w + 0.01)),
    min(ellipsoid(px - P.x, py - P.y + 0.05, pz - P.z + 0.02, hw + 0.01, 0.16, (0.13 + 0.02 * fa) * w), capsule(ux, uy, uz, 0, 1.42, 0, 0, 1.6, 0, 0.06)));
  // Feet and shoes.
  if (legd < armd && legd < dtor && legh < 0.13) {
    if (sh > 0.3) {
      return mix(rgb(52, 38, 30), trimc, 0.3) * (legh < 0.022 ? 0.6 : 1.0);
    }
    if (sh > 0.08 && legh < 0.03) {
      return rgb(96, 70, 48);
    }
    return skin;
  }
  // The arms: sleeve as far as it goes; the hands bare.
  if (armd < legd && armd < dtor) {
    const sl = tc > 0.28 ? 0.04 + clamp(k.n, 0, 1) * 0.92 : 0;
    const sl0 = nk > 0.85 ? 0.14 : 0;
    if (sl <= 0 || armt > sl || armt < sl0) {
      return skin;
    }
    return mix(topp, trimc, armt > sl - 0.035 && sl < 0.9 ? 0.6 : 0);
  }
  // Legs: trousers as far as they go, boots up the calf.
  if (legd < dtor || (legh < 0.84 && legd < dtor + 0.03)) {
    if (tc > 0.28 && uy > hem && uy < 1.2 && legh > 0.8) {
      return topp;
    }
    const legEnd = lg > 0.04 ? 0.88 - lg * 0.8 : 9;
    const boot = sh > 0.55 ? 0.1 + (sh - 0.55) * 0.95 : 0.0;
    if (legh < boot) {
      return mix(rgb(52, 38, 30), trimc, 0.3);
    }
    if (legh > legEnd) {
      return legh < legEnd + 0.02 ? botc * 0.85 : botc;
    }
    if (uw > 0.5 && legh > 0.8) {
      return under;
    }
    return skin;
  }
  // The torso: top, then the waistband and what is below it.
  // Up over the shoulders to a hole round the neck (wider as the neckline
  // opens), dipping in front; a high collar rises up the neck.
  let top = length2(ux, uz + 0.01) > (0.05 - 0.008 * fem + 0.01 * mu + 0.008 * fa) * w + 0.036 + 0.03 * nk ? 1.6 : 1.45 + max(0.1 - nk, 0) * 0.8;
  if (uz > 0) {
    top = min(top, nv < 0.55 ? (abs(ux) < nw ? 1.47 - nd * (1 - (ux * ux) / (nw * nw)) : 1.62) : 1.47 - nd + abs(ux - ox) * nd / nw);
  }
  if (nk > 0.85 || band) {
    top = 1.34;
  }
  if (sa > 0.04 && uy > 0.985 && uy < 1.0 + 0.22 * sa) {
    return trimc;
  }
  if (tc > 0.04 && uy > hem && uy < top) {
    // Wrapped, a band in the trim round the neck and down the outer edge.
    const bw = 0.018 + 0.022 * wr;
    const ex = min(ox + (1.47 - nd - uy) * nw / nd, ox + 0.05);
    if (uy > top - bw || (wr > 0.04 && uz > 0 && uy < 1.47 - nd && ux < ex && ux > ex - bw)) {
      return wr > 0.04 ? trimc : mix(topp, trimc, 0.5);
    }
    return topp;
  }
  if ((lg > 0.04 || sk > 0.04) && uy < 1.03) {
    return uy > 0.99 ? trimc * 0.8 : botc;
  }
  if (uw > 0.5 && (uy < 0.97 || (fem > 0.5 && tc <= 0.04 && uy > 1.19 && uy < 1.33))) {
    return under;
  }
  return skin;
}

export function parts(x, y, z, k) {
  const h = clamp(k.a, 1.3, 2.0) / 1.75;
  const w = clamp(k.b, 0.7, 1.4);
  const fem = smoothstep(0.3, 0.7, k.g);
  const mu = clamp(k.aa, 0, 1);
  const fa = clamp(k.ab, 0, 1);
  // The hands (as the arms are drawn: a broader body's further out), the
  // head, and the chest on the torso's line.
  const ribw = (0.15 - 0.025 * fem + 0.012 * mu + 0.02 * fa) * w;
  const hw = (0.15 + 0.03 * fem + 0.03 * fa) * w;
  const outH = max(ribw + 0.012 * mu * w - 0.15, hw + 0.012 * mu * w - 0.15);
  const P = joint(0);
  const N = joint(3);
  let rt = joint(7) - joint(6);
  rt = rt / max(length3(rt.x, rt.y, rt.z), 0.001);
  let u = P + (N - P) * 0.53;
  if (x < 0.5) {
    u = joint(13) + rt * outH;
  } else if (x < 1.5) {
    u = joint(12) - rt * outH;
  } else if (x < 2.5) {
    u = joint(4);
  }
  return u * h;
}
