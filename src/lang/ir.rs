//! Typed IR produced by the allowlist checker. Both translators consume this;
//! nothing downstream ever sees the JS AST.

use super::api::{Api, Ty};

/// Instance parameter fields readable as `k.<name>`: 8 static parameters,
/// then the 8 live state slots (`s0`..`s7`, written by behaviour code),
/// then what the engine poses on a body (never written by code): `s8` its
/// grip, `s9` how open its mouth is (talking), `s10` how shut its eyes are
/// (a blink, sleep), `s11` a clock in seconds (hair and cloth stir with it);
/// then look sliders six onward, `g` … `z` (the first five are `a` … `e`).
pub const K_FIELDS: [&str; 48] = [
    "seed", "scale", "a", "b", "c", "d", "e", "f", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "aa", "ab", "ac", "ad", "ae", "af", "ag", "ah",
];
/// Where look slider `i` (0 = the first) is in k: a … e, then g … z, then aa … ah.
pub const fn look_k(i: usize) -> usize {
    if i < 5 { 2 + i } else { 20 + (i - 5) }
}
/// State slots writable as `s.<name>` in behaviour functions.
pub const STATE_FIELDS: [&str; 8] = ["s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7"];
/// What a behaviour function knows about its situation, read as `w.<name>`.
/// Every other `w.<name>` is one of the thing's own properties.
pub const CTX_FIELDS: [&str; 10] = ["dt", "hour", "age", "held", "near", "speed", "ground", "water", "impact", "on"];
pub const MAX_PROPS: usize = 32;

pub fn k_field(name: &str) -> Option<u8> {
    K_FIELDS.iter().position(|f| *f == name).map(|i| i as u8)
}

pub fn state_field(name: &str) -> Option<u8> {
    STATE_FIELDS.iter().position(|f| *f == name).map(|i| i as u8)
}

pub fn ctx_field(name: &str) -> Option<u8> {
    CTX_FIELDS.iter().position(|f| *f == name).map(|i| i as u8)
}

/// A property name: lower-case letters, digits and underscores, starting with a letter.
pub fn valid_prop_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 24 && n.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Ty,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Num(f32),
    Local(u32),
    /// 0 = x, 1 = y, 2 = z
    Param(u8),
    KField(u8),
    /// Behaviour: `s.sN`.
    State(u8),
    /// Behaviour: `w.<ctx field>`.
    Ctx(u8),
    /// Behaviour: `w.<prop>` (other = false) or `o.<prop>` (other = true);
    /// `idx` indexes `Module::prop_names`.
    Prop { other: bool, idx: u16 },
    /// Component 0..2 of a vec3 expression.
    Comp(Box<Expr>, u8),
    /// Arithmetic negation (number or vec3).
    Neg(Box<Expr>),
    Not(Box<Expr>),
    /// Number → boolean (`x != 0`), JS truthiness for conditions.
    Truthy(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Cmp(CmpOp, Box<Expr>, Box<Expr>),
    /// true = &&, false = ||
    Logic(bool, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(Api, Vec<Expr>),
}

/// Things behaviour code can ask the world to do. They are queued, never run
/// directly; the simulation applies them with per-tick caps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// say(i): speak `meta.says[i]`.
    Say,
    /// sound(i): make the sound `meta.sounds[i]`.
    Sound,
    /// spawn(i): make a new `meta.spawns[i]` next to it.
    Spawn,
    /// transform(i): turn into `meta.spawns[i]`.
    Transform,
    /// remove(): vanish.
    Remove,
}

impl Effect {
    pub fn from_name(n: &str) -> Option<Effect> {
        Some(match n {
            "say" => Effect::Say,
            "sound" => Effect::Sound,
            "spawn" => Effect::Spawn,
            "transform" => Effect::Transform,
            "remove" => Effect::Remove,
            _ => return None,
        })
    }
    pub fn takes_index(self) -> bool {
        self != Effect::Remove
    }
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let { id: u32, init: Expr },
    Assign { id: u32, value: Expr },
    If { cond: Expr, then: Vec<Stmt>, els: Vec<Stmt> },
    /// `for (let i = start; i < end; i += step)`, unrolled count known statically.
    For { id: u32, start: f32, step: f32, count: u32, body: Vec<Stmt> },
    Return(Expr),
    /// Behaviour: `s.sN = value`.
    SetState { idx: u8, value: Expr },
    /// Behaviour: `w.<prop> = value` / `o.<prop> = value`.
    SetProp { other: bool, idx: u16, value: Expr },
    /// Behaviour: an effect call statement.
    Effect { effect: Effect, arg: Option<Expr> },
    /// Behaviour: `return;`
    End,
}

#[derive(Clone, Debug)]
pub struct Local {
    pub name: String,
    pub ty: Ty,
    pub mutable: bool,
}

#[derive(Clone, Debug)]
pub struct Func {
    pub locals: Vec<Local>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub struct Meta {
    pub name: String,
    pub bounds: [f32; 3],
    pub tags: Vec<String>,
    /// Initial property values, e.g. `props: { mass: 2, burns: 0.6 }`.
    #[serde(default)]
    pub props: Vec<(String, f32)>,
    /// Lines for `say(i)`.
    #[serde(default)]
    pub says: Vec<String>,
    /// Sounds for `sound(i)`.
    #[serde(default)]
    pub sounds: Vec<String>,
    /// Type names for `spawn(i)` / `transform(i)`.
    #[serde(default)]
    pub spawns: Vec<String>,
    /// How it sounds struck, brushed or stepped on, when its properties
    /// don't say: `sound: { hard: 0.2, dry: 0.3, ring: 0 }` (each 0–1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sound: Vec<(String, f32)>,
    /// Present when the type is a body that a being can live in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// For a layer (clothing, armour, gear): the body it is written for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fits: Option<String>,
    /// Named points on the shape: doorways, shelves, seats, beds, stairs,
    /// fixed parts. What fits together is told by these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<Anchor>,
    /// A hinge it swings on (a door, a gate, a lid, a trapdoor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<Joint>,
    /// How it is held and worked: where the hand goes, where it strikes,
    /// and the motions it knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<Tool>,
    /// Ground it takes away under itself: a cellar, a burrow, a house set
    /// into a hill. The terrain inside the box is lowered to `floor`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hollow: Option<Hollow>,
    /// Set into the ground (a cliff dwelling, an earth house, a bunker, a
    /// well): the earth is cleared exactly from its box and stays round and
    /// over it; its floor lies this many metres under the ground before its
    /// doorway (0: the doorway opens onto the surface, as from a hillside or
    /// a rock face; deeper, a way is dug down to it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_ground: Option<f32>,
    /// It carries a rider who steers it (a cart, a car, a boat, a flying
    /// carpet): its top speed and what it goes on. The rider sits at its
    /// first `seat` anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<Drive>,
    /// It goes off: a blast that hurts and throws what is near, blows out
    /// the ground and holes in what stands close, maybe sets things alight
    /// (a grenade, a stick of dynamite, a powder keg, a shell, a firework).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst: Option<Burst>,
    /// Where it grows when scattered over the land, by the water over the
    /// ground (reeds at the edge, lilies on a pond, kelp in the sea).
    /// None: on dry ground, clear of the water.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grows: Option<Grows>,
}

/// Where a scattered thing grows: `depth` [lo, hi] metres of water over the
/// ground (a negative lo lets it grow on dry ground up to that high above
/// the water), standing on the bed or floating at the surface.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Grows {
    pub depth: [f32; 2],
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub surface: bool,
    /// In hollows under the ground (cave floors), out of the light, and
    /// never on the open land.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cave: bool,
}

impl Grows {
    /// Things that say nothing grow on dry ground, this far over the water.
    pub const DRY: Grows = Grows { depth: [f32::NEG_INFINITY, -0.35], surface: false, cave: false };

    /// Whether it grows on the open land where the water stands `wd` metres
    /// over the ground (negative: the ground is that far above the water).
    pub fn fits(&self, wd: f32) -> bool {
        !self.cave && wd >= self.depth[0] && wd <= self.depth[1]
    }

    /// Whether it grows on a cave's floor where the water stands `wd`
    /// metres over it (caves under no sea are dry).
    pub fn fits_cave(&self, wd: f32) -> bool {
        self.cave && wd >= self.depth[0] && wd <= self.depth[1]
    }
}

impl Meta {
    /// Where it grows (dry ground unless it says otherwise).
    pub fn grows(&self) -> &Grows {
        self.grows.as_ref().unwrap_or(&Grows::DRY)
    }
}

/// What a vehicle goes on.
pub const DRIVE_ON: [&str; 4] = ["land", "water", "under", "air"];

/// How a vehicle moves: top speed (m/s), land, water, under it (a
/// submarine: from the bed up to the surface) or air, and what
/// drives it, in a word: "legs" (pedals, a scooter), "oars" (a paddle, a
/// pole), "wind" (a sail), "beast" (a horse or ox pulling it), "engine"
/// (and anything else: magic, steam). Muscle tires the one driving and goes
/// at their strength; wind goes with the weather; a beast's vehicle needs
/// one harnessed to it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Drive {
    pub speed: f32,
    pub on: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

/// What an anchor is for.
pub const ANCHOR_KINDS: [&str; 9] = ["door", "hatch", "slot", "seat", "bed", "spot", "stairs", "part", "light"];

/// How a body holds itself at a spot. The set grows only with a body
/// contract for each (see `Body::postures`).
pub const POSTURES: [&str; 7] = ["lie", "lie_side", "sit", "kneel", "stand", "lean", "perch"];

/// A named point on a shape (local metres; `face` in degrees, 0 = +z, the
/// way out of a doorway or the way a seat faces).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Anchor {
    pub kind: String,
    pub at: [f32; 3],
    #[serde(default)]
    pub face: f32,
    /// An opening's width and height (doors).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 2]>,
    /// The top of a stair or ladder (`at` is its foot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<[f32; 3]>,
    /// What is set there (a slot's sword, a part's rope ladder): a type name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<String>,
    /// A spot: how a body rests there (one of `POSTURES`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<String>,
    /// A spot: what it is for, in the needs' words (sleep, rest, cook, work, pray…).
    #[serde(default, rename = "use", skip_serializing_if = "Option::is_none")]
    pub uses: Option<String>,
    /// A spot: how many bodies it takes at once (its `holds` number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub places: Option<u8>,
    /// A spot: where the hands go (a stove top, a loom), local to the thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<[f32; 3]>,
}

impl Anchor {
    /// The way it faces, as a local unit vector in the ground plane.
    pub fn out(&self) -> [f32; 3] {
        let a = self.face.to_radians();
        [a.sin(), 0.0, a.cos()]
    }
}

/// A hinge: a local axis through `at`, turned `open` radians when fully open.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Joint {
    pub axis: [f32; 3],
    pub at: [f32; 3],
    pub open: f32,
}

/// Motions a held tool can make.
pub const MOTIONS: [&str; 6] = ["swing", "chop", "thrust", "dig", "pour", "shoot"];

/// A tool: hand position, striking point (local), motions it knows.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Tool {
    pub grip: [f32; 3],
    pub tip: [f32; 3],
    pub motions: Vec<String>,
    /// How keen its tip or edge is, 0..1 (a club 0, an axe 0.6, a spear or
    /// an arrowhead 0.9). A keen thing hurts more, and one that flies point
    /// first sticks where it lands hard. None: judged from its motions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sharp: Option<f32>,
    /// It sends something flying from its tip (a bow, a sling, a gun, a
    /// cannon, a blowpipe): the "shoot" motion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<Launch>,
}

impl Tool {
    /// How keen it is: as said, or as its motions suggest.
    pub fn keen(&self) -> f32 {
        let has = |m: &str| self.motions.iter().any(|x| x == m);
        self.sharp.unwrap_or(if has("thrust") { 0.8 } else if has("chop") { 0.6 } else if has("swing") { 0.4 } else { 0.0 }).clamp(0.0, 1.0)
    }
}

/// What a launcher sends flying, and how.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Launch {
    /// The type name of what it shoots ("arrow", "musket ball", "stone").
    pub ammo: String,
    /// How fast it leaves, m/s (a sling 30, a bow 55, a musket 400).
    pub speed: f32,
    /// How far shots stray, degrees.
    #[serde(default)]
    pub spread: f32,
    /// How many shots it holds when full (a quiver's worth, a magazine);
    /// 0: it never runs out (a wand that shoots sparks).
    #[serde(default = "twelve")]
    pub holds: u32,
    /// How many go at once (a blunderbuss's shot: 8).
    #[serde(default = "one_u")]
    pub per_shot: u32,
    /// Seconds to make ready between shots (draw a bow 0.8, ram a musket 6).
    #[serde(default = "ready_secs")]
    pub ready: f32,
}

fn twelve() -> u32 {
    12
}
fn one_u() -> u32 {
    1
}
fn ready_secs() -> f32 {
    0.8
}

/// What happens when a thing goes off.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Burst {
    /// How far it reaches, metres.
    pub radius: f32,
    /// How badly it hurts a body at its heart, 0..1 (it fades to nothing at
    /// `radius`; what is worn softens it).
    #[serde(default)]
    pub hurt: f32,
    /// How hard it throws what is near, m/s at its heart.
    #[serde(default)]
    pub push: f32,
    /// How deep it blows out the ground, metres, and the size of the holes
    /// it tears in what stands close (0: none).
    #[serde(default)]
    pub crater: f32,
    /// How hot it sets what is near, 0..1 (1: things that burn catch).
    #[serde(default)]
    pub fire: f32,
    /// Seconds from being lit (used, or caught by fire) to going off.
    #[serde(default)]
    pub fuse: f32,
    /// It goes off when it hits something hard.
    #[serde(default)]
    pub impact: bool,
}

/// Terrain cut away under a shape: |x| < half[0], |z| < half[1] (local),
/// down to local y = floor.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Hollow {
    pub half: [f32; 2],
    pub floor: f32,
}

/// The pose roles a body can answer to (k.s0 … k.s8). `grip` closes the
/// hands (0 open … 1 a fist; a claw, a fin folding in).
pub const ROLES: [&str; 9] = ["raise_l", "raise_r", "reach_l", "reach_r", "lean", "head", "crouch", "spread", "grip"];

/// Look sliders a body may declare: k.a … k.e, then k.g … k.z, then k.aa … k.ah, in order.
pub const MAX_SLIDERS: usize = 33;

/// What a body type says about itself (`meta.body`). Lengths are metres at
/// the body's default look and scale 1; the engine scales them with size.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Body {
    /// Standing height.
    pub height: f32,
    pub eye: f32,
    /// Collision radius on the ground.
    pub radius: f32,
    pub reach: f32,
    /// Where a held thing sits (x right, y up, z forward).
    pub grip: [f32; 3],
    /// Where a rider sits, if it can be ridden.
    #[serde(default)]
    pub seat: Option<[f32; 3]>,
    /// Roles the shape answers to (names from ROLES).
    pub roles: Vec<String>,
    /// biped | quad | slither | hover
    pub gait: String,
    pub flies: bool,
    /// Two arms with hands (big things are held in both). Bodies written
    /// from the figure keep its arm maths; other arms hang from above the
    /// grip, which is the right hand at rest.
    pub arms: bool,
    /// Look sliders (name, lo, hi), read as k.a … k.e, then k.g … k.z, then k.aa … k.ah.
    pub look: Vec<(String, f32, f32)>,
    /// Sliders that are one value unless something says otherwise (what is
    /// worn: most people are dressed), by name; the rest vary per being.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usual: Vec<(String, f32)>,
    /// The body it was written from (a cat's body from the quadruped, one
    /// cat's reshaped body from the cat's): layers and kin follow the line.
    #[serde(default)]
    pub from: Option<String>,
    /// How it stands at rest, per role (in ROLES order): a stoop, an arm
    /// always half-raised. Added to every pose, so what it wears follows.
    #[serde(default)]
    pub rest: [f32; 8],
    /// How it lies dead, per role (in ROLES order), if not as it stands:
    /// a stoop straightened, so it lies flat once it has fallen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead: Option<[f32; 8]>,
    /// How it holds each posture it has its own way of holding (a dog's
    /// `lie` curled, a swan's `sit` on its belly), by name (`POSTURES`); the
    /// rest come from its gait (see `Body::posture`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub postures: Vec<(String, PostureDef)>,
    /// Its limbs are joints the engine solves ("biped"): the shape draws
    /// round `joint(i)` (see `JOINTS`) instead of working its limbs out.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rig: String,
    /// Where its joints are at rest, where it differs from a person's made
    /// to its height (local metres at its default look).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<(String, [f32; 3])>,
}

/// How a body holds a posture: role values (ROLES order, the way `rest`
/// and `dead` are), a tilt of the whole body (degrees: back, turned about
/// its own length, onto its right side) and how far its feet sit above the
/// spot's surface (metres, scaled with it; a sitter's is below: its hips are
/// on the seat).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub struct PostureDef {
    #[serde(default)]
    pub roles: [f32; 8],
    #[serde(default)]
    pub tilt: [f32; 3],
    #[serde(default)]
    pub lift: f32,
}

/// Rigs a body may opt into (`meta.body.rig`).
pub const RIGS: [&str; 1] = ["biped"];

/// A biped rig's joints, by number (`joint(i)` in a shape): points the
/// engine solves each frame, in the body's own frame at its default look
/// (metres; x right, y up, z forward).
pub const JOINTS: [&str; 22] = [
    "pelvis", "spine", "chest", "neck", "head", "face", "shoulder_l", "shoulder_r", "elbow_l", "elbow_r", "wrist_l", "wrist_r", "hand_l", "hand_r", "hip_l", "hip_r", "knee_l", "knee_r", "ankle_l", "ankle_r", "toe_l", "toe_r",
];
pub const J_PELVIS: usize = 0;
pub const J_SPINE: usize = 1;
pub const J_CHEST: usize = 2;
pub const J_NECK: usize = 3;
pub const J_HEAD: usize = 4;
pub const J_FACE: usize = 5;
/// Left of each pair; the right is the next.
pub const J_SHOULDER: usize = 6;
pub const J_ELBOW: usize = 8;
pub const J_WRIST: usize = 10;
pub const J_HAND: usize = 12;
pub const J_HIP: usize = 14;
pub const J_KNEE: usize = 16;
pub const J_ANKLE: usize = 18;
pub const J_TOE: usize = 20;

/// A person's joints at rest, 1.75 m tall, standing on y = 0 facing +z,
/// arms hanging (the figure's own proportions).
pub const REST_JOINTS: [[f32; 3]; 22] = [
    [0.0, 0.9, 0.0],
    [0.0, 1.1, 0.0],
    [0.0, 1.3, 0.0],
    [0.0, 1.56, 0.0],
    [0.0, 1.62, 0.0],
    [0.0, 1.62, 0.1],
    [-0.185, 1.42, 0.0],
    [0.185, 1.42, 0.0],
    [-0.2, 1.14, -0.012],
    [0.2, 1.14, -0.012],
    [-0.216, 0.91, 0.0],
    [0.216, 0.91, 0.0],
    [-0.224, 0.86, 0.008],
    [0.224, 0.86, 0.008],
    [-0.09, 0.9, 0.0],
    [0.09, 0.9, 0.0],
    [-0.0855, 0.5, 0.0],
    [0.0855, 0.5, 0.0],
    [-0.09, 0.1, -0.005],
    [0.09, 0.1, -0.005],
    [-0.0945, 0.035, 0.15],
    [0.0945, 0.035, 0.15],
];

/// A rigged body's joints at rest: a person's made to its height, with
/// those it places itself (`joints`) where it says.
pub fn rest_joints(b: &Body) -> [[f32; 3]; 22] {
    let k = b.height / 1.75;
    let mut out = REST_JOINTS.map(|p| [p[0] * k, p[1] * k, p[2] * k]);
    for (name, p) in &b.joints {
        if let Some(i) = JOINTS.iter().position(|j| j == name) {
            out[i] = *p;
        }
    }
    out
}

/// The parts a body's `parts(x, y, z, k)` tells the place of, by number
/// (`x`): 0 where it holds a thing (the right hand, a mouth, a claw), 1 the
/// other hand, 2 the middle of its head, 3 the middle of its chest. What is
/// held goes in those hands, and what is worn follows those parts.
pub const PARTS: &[&str] = &["hand", "other hand", "head", "chest"];

impl Default for Body {
    fn default() -> Self {
        Body { height: 1.75, eye: 1.65, radius: 0.35, reach: 2.4, grip: [0.3, 1.0, 0.3], seat: None, roles: Vec::new(), gait: "biped".into(), flies: false, arms: false, look: Vec::new(), usual: Vec::new(), from: None, rest: [0.0; 8], dead: None, postures: Vec::new(), rig: String::new(), joints: Vec::new() }
    }
}

impl Body {
    pub fn has_role(&self, r: &str) -> bool {
        self.roles.iter().any(|x| x == r)
    }
    /// A slider's usual value, if it has one.
    pub fn usual(&self, name: &str) -> Option<f32> {
        self.usual.iter().find(|u| u.0 == name).map(|u| u.1)
    }
    /// Slider index (0 = k.a) by name.
    pub fn slider(&self, name: &str) -> Option<usize> {
        self.look.iter().position(|l| l.0 == name)
    }
    /// How it holds a posture: its own way, else its gait's. A body that
    /// can't hold one (a snake can't kneel) holds the nearest it can.
    pub fn posture(&self, name: &str) -> PostureDef {
        if let Some((_, p)) = self.postures.iter().find(|(n, _)| n == name) {
            return p.clone();
        }
        let r = |pairs: &[(usize, f32)]| {
            let mut roles = [0.0f32; 8];
            for (i, v) in pairs {
                roles[*i] = *v;
            }
            roles
        };
        let (raise, reach, lean, head, crouch) = (0, 2, 4, 5, 6);
        let h = self.height;
        match (self.gait.as_str(), name) {
            ("biped", "lie") => PostureDef { roles: r(&[(raise, 0.06), (raise + 1, 0.06)]), tilt: [90.0, 0.0, 0.0], lift: 0.07 * h },
            ("biped", "lie_side") => PostureDef { roles: r(&[(crouch, 0.35), (reach, 0.35), (reach + 1, 0.25), (head, 0.2)]), tilt: [90.0, 90.0, 0.0], lift: 0.11 * h },
            // Asleep: on its side, knees drawn up, back rounded, head
            // tucked, hands before its chest.
            ("biped", "sleep") => PostureDef { roles: r(&[(crouch, 0.6), (lean, 0.25), (head, 0.35), (reach, 0.15), (reach + 1, 0.45)]), tilt: [90.0, 90.0, 0.0], lift: 0.11 * h },
            // Other bodies sleep as they lie.
            (_, "sleep") => self.posture("lie"),
            ("biped", "sit" | "perch") => PostureDef { roles: r(&[(crouch, 0.55), (reach, 0.3), (reach + 1, 0.3)]), tilt: [0.0; 3], lift: -0.383 * h },
            ("biped", "kneel") => PostureDef { roles: r(&[(crouch, 0.75), (lean, 0.08)]), tilt: [0.0; 3], lift: 0.0 },
            ("biped", "lean") => PostureDef { roles: r(&[(head, -0.1)]), tilt: [-7.0, 0.0, 0.0], lift: 0.0 },
            // Four legs: folded under it, head down on its paws; on its side.
            ("quad", "lie" | "kneel") => PostureDef { roles: r(&[(crouch, 1.0), (head, 0.45)]), tilt: [0.0; 3], lift: 0.0 },
            ("quad", "lie_side") => PostureDef { roles: r(&[(crouch, 0.4), (head, 0.2)]), tilt: [0.0, 0.0, 85.0], lift: self.radius * 0.6 },
            ("quad", "sit" | "perch") => PostureDef { roles: r(&[(crouch, 0.5), (head, -0.15)]), tilt: [0.0; 3], lift: 0.0 },
            // Coiled, or settled low.
            ("slither", "lie" | "lie_side" | "sit" | "kneel" | "perch") => PostureDef { roles: r(&[(crouch, 1.0)]), tilt: [0.0; 3], lift: 0.0 },
            _ => PostureDef::default(),
        }
    }
}

/// Behaviour entry points a type may export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Behavior {
    /// Runs a few times a second while anyone is near.
    Tick,
    /// Runs when someone uses it.
    Use,
    /// Runs when something hits it.
    Touch,
}

impl Behavior {
    pub fn name(self) -> &'static str {
        match self {
            Behavior::Tick => "tick",
            Behavior::Use => "use",
            Behavior::Touch => "touch",
        }
    }
    pub fn from_name(n: &str) -> Option<Behavior> {
        Some(match n {
            "tick" => Behavior::Tick,
            "use" => Behavior::Use,
            "touch" => Behavior::Touch,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Module {
    pub meta: Meta,
    pub sdf: Func,
    pub color: Func,
    /// Where a body's parts are in this pose (CPU only): see `PARTS`.
    pub parts: Option<Func>,
    pub behaviors: Vec<(Behavior, Func)>,
    /// Property names read or written by behaviour code (`w.<prop>`, `o.<prop>`).
    pub prop_names: Vec<String>,
}
