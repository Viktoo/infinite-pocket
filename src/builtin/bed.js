// Built-in bed: a wooden frame, a mattress, a quilt and a pillow; one
// sleeps in it, head toward -z, feet toward +z. Put in a home that has
// fewer beds than people (see `Sim::furnish_beds`).
export const meta = {
  name: "bed",
  bounds: [0.5, 0.33, 1.06],
  tags: ["builtin", "bed", "furniture", "prop"],
  props: { mass: 40, burns: 0.6, fuel: 0.5 },
  sound: { hard: 0.3, dry: 0.7, ring: 0.02 },
  anchors: [
    { kind: "spot", at: [0, 0.1, 0.04], face: 0, posture: "lie", use: "sleep", size: [0.9, 2.0], holds: 1 },
  ],
};

export function sdf(x, y, z, k) {
  const rails = roundBox(x, y + 0.13, z, 0.47, 0.06, 1.0, 0.02);
  const legs = box(abs(x) - 0.42, y + 0.25, abs(z) - 0.96, 0.04, 0.08, 0.04);
  const head = roundBox(x, y - 0.0, z + 1.01, 0.47, 0.32, 0.03, 0.02);
  const foot = roundBox(x, y + 0.1, z - 1.01, 0.47, 0.17, 0.025, 0.015);
  const mattress = roundBox(x, y + 0.01, z, 0.43, 0.07, 0.96, 0.05);
  // A quilt over the lower part, falling a little over the sides.
  const quilt = roundBox(x, y + 0.0, z - 0.17, 0.46, 0.085, 0.79, 0.04);
  const pillow = ellipsoid(x, y - 0.1, z + 0.78, 0.3, 0.055, 0.14);
  return min(rails, legs, head, foot, smoothUnion(mattress, quilt, 0.01), pillow);
}

export function color(x, y, z, k) {
  const wood = hsv(0.07 + (hash(k.seed, 1) - 0.5) * 0.05, 0.5, 0.28 + hash(k.seed, 2) * 0.2);
  const grain = noise3(x * 6, y * 24, z * 6);
  if (y < -0.07 || abs(z) > 0.985) return mix(wood, wood * 0.75, grain * 0.6);
  if (z < -0.6 && y > 0.0) return rgb(236, 232, 222);
  // The quilt: squares of two colours, its hue the household's own.
  if (z > -0.97 && y > -0.06 && abs(x) < 0.47) {
    const h = hash(k.seed, 3);
    const a = hsv(h, 0.45, 0.62);
    const b = hsv(h + 0.08, 0.25, 0.85);
    const sq = (floor(x * 6 + 10) + floor(z * 6 + 10)) % 2;
    return sq < 0.5 ? a : b;
  }
  return rgb(228, 224, 214);
}
