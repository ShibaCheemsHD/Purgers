//! Il golem di Lazzaro da vicino. Non è un corpo con sopra dei pezzi: i pezzi sono il corpo. Tre scorticati interi fanno
//! la gobba, un quarto è la mazza del braccio sinistro, le loro lame sono le dita del destro. Li tengono insieme muscoli
//! grandi come travi, tendini tirati e chiodi d'ottone; in mezzo, tra le costole, la luce.
//! Le misure sono per un golem alto 1; carne, osso e graffi sono grandi come quelli dei nemici da cui viene.
use super::relic::{NONE, along, bake, joined, land, lathe, ring};
use super::smith::Smith;
use crate::sim::lazarus::{self, ARM, FORE, SHIN, SHOULDER, THIGH};
use crate::sim::model::{add, blend, cap, ell, horn};
use crate::sim::skinned::{self, Muscle, Shape, bundle, muscle, rough, worn};
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const Q: f32 = lazarus::MODEL;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const FACE: Vec3 = Vec3::NEG_Z;

const fn mu(a: Vec3, b: Vec3, n: Vec3, r: f32, flat: f32, many: f32) -> Muscle {
    muscle(vec3(a.x * Q, a.y * Q, a.z * Q), vec3(b.x * Q, b.y * Q, b.z * Q), n, r * Q, flat, many)
}
/// Carne. Vicino a `core` la luce filtra dai solchi.
fn flesh(o: Shape, p: Vec3, list: &[Muscle], core: Option<(Vec3, f32)>) -> Shape {
    // lontano da tutti basta la distanza dalla scatola che li contiene
    let (lo, hi) = list.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), m| {
        let r = Vec3::splat(m.r * 1.4);
        (lo.min(m.a.min(m.b) - r), hi.max(m.a.max(m.b) + r))
    });
    let far = (p * Q - (p * Q).clamp(lo, hi)).length() / Q;
    if far > 0.015 {
        return add(o, mat::MUSCLE, far);
    }
    let (m, d) = bundle(p * Q, list);
    let lit = core.is_some_and(|(c, r)| p.distance(c) < r * (1.0 + 0.5 * rough(p * Q * 4.0, 21)));
    // strappi e fasce chiare lungo la fibra: carne scuoiata, non gomma
    let film = 0.8 * rough(p * Q * vec3(26.0, 3.2, 26.0), 25) + 0.45 * rough(p * Q * vec3(5.0, 2.2, 5.0), 26);
    let m = match m {
        mat::FLESH if lit => mat::FIRE,
        mat::MUSCLE | mat::MUSCLE_Z if film > 0.30 => mat::SINEW,
        mat::MUSCLE | mat::MUSCLE_Z if film < -0.36 => mat::FLESH,
        m => m,
    };
    let d = d / Q;
    if d < o.1 { (if d < 0.0 { m } else { o.0 }, d) } else { o }
}
fn scar(p: Vec3) -> f32 {
    worn(p * Q) / Q
}
fn thorn(o: Shape, p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32) -> Shape {
    let far = cap(p, a, c, r + 0.004, r) - b.distance((a + c) * 0.5);
    if far > 0.012 {
        return add(o, mat::BONE, far);
    }
    add(o, mat::BONE, horn(p * Q, a * Q, b * Q, c * Q, r * Q) / Q + 0.002 + scar(p))
}

/// Un pezzo di scorticato preso com'è: dove sta, come è girato, quanto è grande.
#[derive(Clone, Copy)]
struct Piece {
    at: Vec3,
    back: Quat,
    s: f32,
}
impl Piece {
    /// Il muso verso `fwd`, la schiena verso `up`.
    fn new(at: Vec3, fwd: Vec3, up: Vec3, s: f32) -> Piece {
        let z = -fwd.normalize();
        let x = up.cross(z).normalize();
        Piece { at, back: Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)).inverse(), s }
    }
    /// Una lama: la punta verso `tip`, la costa verso `out`.
    fn blade(at: Vec3, tip: Vec3, out: Vec3, s: f32) -> Piece {
        let y = -tip.normalize();
        let x = out.reject_from(y).normalize();
        Piece { at, back: Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).inverse(), s }
    }
    fn local(&self, p: Vec3) -> Vec3 {
        self.back * (p - self.at) * Q / self.s
    }
    fn world(&self, p: Vec3) -> Vec3 {
        self.at + self.back.inverse() * p * self.s / Q
    }
    fn put(&self, o: Shape, (m, d): Shape) -> Shape {
        add(o, m, d * self.s / Q)
    }
    /// Il corpo intero: spina con gli spuntoni, costole, muso spalancato.
    fn body(&self, o: Shape, p: Vec3) -> Shape {
        let q = self.local(p);
        let far = (((q - vec3(0.0, 0.10, -0.04)) / vec3(0.60, 0.50, 0.80)).length() - 1.0) * 0.50;
        self.put(o, if far > 0.05 { (mat::MUSCLE, far) } else { skinned::body(q) })
    }
    fn jaw(&self, o: Shape, p: Vec3) -> Shape {
        let q = self.local(p);
        let far = q.distance(vec3(0.0, -0.05, -0.22)) - 0.45;
        self.put(o, if far > 0.05 { (mat::BONE, far) } else { skinned::jaw(q) })
    }
    fn edge(&self, o: Shape, p: Vec3, l: f32) -> Shape {
        let q = self.local(p);
        let far = cap(q, Vec3::ZERO, vec3(0.08, -l, 0.0), 0.22, 0.20);
        self.put(o, if far > 0.05 { (mat::BONE, far) } else { skinned::blade(q, l) })
    }
    fn spike(&self, o: Shape, p: Vec3, l: f32) -> Shape {
        let q = self.local(p);
        let far = cap(q, Vec3::ZERO, vec3(0.03, -l, 0.0), 0.16, 0.12);
        self.put(o, if far > 0.05 { (mat::BONE, far) } else { skinned::spike(q, l) })
    }
}

fn thigh(p: Vec3) -> Shape {
    const FLESH: [Muscle; 8] = [
        mu(vec3(0.010, 0.050, -0.044), vec3(0.002, -0.178, -0.034), FACE, 0.060, 1.1, 8.0),
        mu(vec3(0.056, 0.035, -0.014), vec3(0.026, -0.172, -0.022), X, 0.060, 1.1, 8.0),
        mu(vec3(-0.044, 0.025, -0.020), vec3(-0.026, -0.180, -0.020), Vec3::NEG_X, 0.054, 1.1, 7.0),
        mu(vec3(0.034, 0.035, 0.044), vec3(0.028, -0.185, 0.026), Z, 0.054, 1.1, 7.0),
        mu(vec3(-0.030, 0.035, 0.044), vec3(-0.026, -0.185, 0.026), Z, 0.052, 1.1, 7.0),
        mu(vec3(0.078, 0.055, 0.016), vec3(0.046, -0.145, 0.010), X, 0.030, 1.5, 4.0),
        mu(vec3(-0.050, 0.040, 0.016), vec3(-0.040, -0.110, 0.006), Vec3::NEG_X, 0.044, 1.2, 5.0),
        mu(vec3(-0.030, 0.060, -0.040), vec3(0.030, -0.150, -0.050), FACE, 0.022, 1.5, 3.0),
    ];
    let o = add(NONE, mat::BONE, cap(p, Vec3::ZERO, vec3(0.0, -THIGH, 0.0), 0.028, 0.034) + scar(p));
    flesh(o, p, &FLESH, None)
}
/// Lo stinco: la tibia che buca la pelle, il ginocchio nudo, e un piede largo che è tutto artigli.
fn shin(p: Vec3) -> Shape {
    const FLESH: [Muscle; 8] = [
        mu(vec3(0.028, 0.020, 0.030), vec3(0.008, -0.158, 0.030), Z, 0.044, 1.1, 7.0),
        mu(vec3(-0.028, 0.020, 0.030), vec3(-0.008, -0.155, 0.030), Z, 0.043, 1.1, 7.0),
        mu(vec3(0.034, 0.010, -0.008), vec3(0.024, -0.165, -0.008), X, 0.032, 1.2, 5.0),
        mu(vec3(-0.034, 0.010, -0.008), vec3(-0.024, -0.165, -0.008), Vec3::NEG_X, 0.032, 1.2, 5.0),
        // il collo del piede
        mu(vec3(0.016, -0.140, -0.012), vec3(0.036, -0.196, -0.090), Y, 0.026, 1.2, 4.0),
        mu(vec3(0.000, -0.140, -0.016), vec3(0.000, -0.192, -0.098), Y, 0.028, 1.2, 4.0),
        mu(vec3(-0.016, -0.140, -0.012), vec3(-0.036, -0.196, -0.090), Y, 0.026, 1.2, 4.0),
        mu(vec3(0.000, -0.090, 0.040), vec3(0.000, -0.200, 0.046), Z, 0.018, 1.2, 3.0),
    ];
    let mut o = flesh(NONE, p, &FLESH, None);
    // la cresta della tibia, scoperta e scheggiata
    let ridge = cap(p, vec3(0.0, 0.0, -0.022), vec3(0.0, -SHIN, -0.014), 0.024, 0.018) - 0.006 * (1.0 - p.x.abs() / 0.012).max(0.0);
    o = add(o, mat::BONE, ridge + scar(p));
    let cop = blend(ell(p, vec3(0.0, 0.012, -0.044), vec3(0.036, 0.036, 0.022)), ell(p, vec3(0.0, -0.022, -0.034), vec3(0.028, 0.024, 0.020)), 0.012);
    o = add(o, mat::BONE, cop + scar(p));
    o = add(o, mat::BONE, ell(p, vec3(0.0, -SHIN - 0.028, 0.040), vec3(0.028, 0.020, 0.030)) + scar(p));
    for x in [-1.0f32, 0.0, 1.0] {
        let k = vec3(x * 0.040, -SHIN - 0.020, -0.092 - 0.012 * (1.0 - x.abs()));
        o = add(o, mat::BONE, ell(p, k, vec3(0.023, 0.021, 0.024)) + scar(p));
        o = thorn(o, p, k, k + vec3(x * 0.012, 0.012, -0.038), k + vec3(x * 0.022, -0.026, -0.078), 0.019);
    }
    // schegge che escono di lato
    o = thorn(o, p, vec3(0.030, -0.050, 0.010), vec3(0.062, -0.052, 0.016), vec3(0.078, -0.026, 0.030), 0.013);
    thorn(o, p, vec3(0.000, 0.022, -0.050), vec3(0.004, 0.048, -0.072), vec3(0.010, 0.086, -0.070), 0.016)
}

const CORE: Vec3 = vec3(0.0, 0.245, -0.095);
/// I tre corpi della gobba.
fn hump() -> [Piece; 3] {
    [
        Piece::new(vec3(0.050, 0.440, 0.050), vec3(0.80, -0.06, -0.60), vec3(-0.12, 0.92, 0.36), 0.95),
        Piece::new(vec3(-0.120, 0.335, 0.085), vec3(-0.50, 0.80, -0.34), vec3(-0.52, 0.10, 0.85), 0.92),
        Piece::new(vec3(0.105, 0.210, 0.085), vec3(0.42, -0.88, 0.05), vec3(0.46, 0.18, 0.86), 0.80),
    ]
}
/// Le zampe rimaste piantate nella schiena: posto, punta, costa, grandezza, lunghezza.
fn spines() -> [(Piece, f32); 7] {
    [
        (Piece::blade(vec3(0.185, 0.470, 0.050), vec3(0.62, 0.70, 0.30), vec3(0.5, -0.6, 0.5), 0.66), 1.10),
        (Piece::blade(vec3(0.075, 0.510, 0.095), vec3(0.20, 0.88, 0.52), vec3(0.1, -0.4, 0.9), 0.78), 1.15),
        (Piece::blade(vec3(-0.090, 0.480, 0.095), vec3(-0.34, 0.84, 0.50), vec3(-0.2, -0.4, 0.9), 0.72), 1.10),
        (Piece::blade(vec3(-0.190, 0.420, 0.080), vec3(-0.78, 0.52, 0.40), vec3(-0.4, -0.6, 0.6), 0.62), 1.05),
        (Piece::blade(vec3(0.150, 0.320, 0.130), vec3(0.62, 0.30, 0.74), vec3(0.3, -0.9, 0.2), 0.54), 1.00),
        (Piece::blade(vec3(-0.090, 0.230, 0.150), vec3(-0.40, 0.14, 0.92), vec3(0.0, -1.0, 0.1), 0.50), 0.95),
        (Piece::blade(vec3(-0.150, 0.150, 0.060), vec3(-0.90, -0.10, 0.42), vec3(0.0, -1.0, 0.0), 0.42), 0.90),
    ]
}
fn trunk(p: Vec3, hump: &[Piece; 3], spines: &[(Piece, f32); 7]) -> Shape {
    const FLESH: [Muscle; 19] = [
        // dorsali e trapezi: travi che vanno dalla gobba alle braccia
        mu(vec3(0.225, 0.350, 0.020), vec3(0.060, 0.030, 0.075), Z, 0.082, 1.5, 9.0),
        mu(vec3(0.020, 0.470, -0.030), vec3(0.250, 0.420, -0.060), Y, 0.074, 1.2, 8.0),
        mu(vec3(0.040, 0.420, -0.150), vec3(0.225, 0.420, -0.095), Y, 0.056, 1.2, 6.0),
        // il petto, aperto in mezzo
        mu(vec3(0.080, 0.310, -0.140), vec3(0.245, 0.390, -0.095), FACE, 0.066, 1.4, 8.0),
        mu(vec3(0.090, 0.240, -0.135), vec3(0.238, 0.340, -0.095), FACE, 0.060, 1.4, 7.0),
        mu(vec3(0.092, 0.180, -0.120), vec3(0.215, 0.290, -0.075), FACE, 0.046, 1.4, 5.0),
        // dentati, uno sotto l'altro
        mu(vec3(0.190, 0.270, -0.040), vec3(0.135, 0.150, -0.100), X, 0.038, 1.3, 4.0),
        mu(vec3(0.195, 0.225, 0.000), vec3(0.145, 0.105, -0.060), X, 0.038, 1.3, 4.0),
        // addome
        mu(vec3(0.036, 0.160, -0.122), vec3(0.034, 0.080, -0.122), FACE, 0.042, 1.2, 4.0),
        mu(vec3(0.034, 0.090, -0.118), vec3(0.030, 0.012, -0.104), FACE, 0.042, 1.2, 4.0),
        mu(vec3(0.030, 0.022, -0.100), vec3(0.020, -0.060, -0.070), FACE, 0.040, 1.2, 4.0),
        mu(vec3(0.158, 0.200, -0.050), vec3(0.076, 0.000, -0.090), X, 0.058, 1.3, 8.0),
        mu(vec3(0.166, 0.190, 0.030), vec3(0.120, -0.010, 0.020), X, 0.060, 1.3, 8.0),
        mu(vec3(0.042, 0.360, 0.105), vec3(0.042, -0.030, 0.088), Z, 0.050, 1.2, 6.0),
        // anche
        mu(vec3(0.028, 0.050, 0.078), vec3(0.125, -0.070, 0.034), Z, 0.064, 1.1, 8.0),
        mu(vec3(0.122, 0.060, -0.010), vec3(0.118, -0.075, -0.004), X, 0.052, 1.2, 7.0),
        mu(vec3(0.024, 0.000, -0.075), vec3(0.118, -0.062, -0.034), FACE, 0.048, 1.2, 6.0),
        // la spalla, dove il braccio entra
        mu(vec3(0.150, 0.440, 0.020), vec3(0.262, 0.350, 0.000), Y, 0.062, 1.2, 7.0),
        mu(vec3(0.150, 0.360, -0.110), vec3(0.262, 0.350, -0.090), FACE, 0.050, 1.2, 6.0),
    ];
    let q = vec3(p.x.abs(), p.y, p.z);
    let old = scar(p);
    let mut o = add(NONE, mat::MAW, ell(p, vec3(0.0, 0.290, -0.005), vec3(0.175, 0.155, 0.115)));
    o = add(o, mat::MAW, cap(p, vec3(0.0, -0.01, 0.0), vec3(0.0, 0.20, -0.005), 0.080, 0.100));
    o = flesh(o, q, &FLESH, Some((CORE, 0.150)));
    // il petto è spaccato: un buco, e dentro la luce
    let hole = ell(p, vec3(0.004, 0.250, -0.165), vec3(0.074, 0.112, 0.078)) + 0.018 * rough(p * Q * 6.0, 22);
    if hole < 0.012 && o.1 < 0.0 {
        o.0 = if hole < 0.004 { mat::MAW } else { mat::FLESH };
    }
    o.1 = o.1.max(-hole);
    if o.1 >= 0.0 {
        o.0 = mat::AIR;
    }
    // la brace: in fondo, irregolare, stretta da fili di carne che non l'hanno ancora lasciata
    let ember = ell(p, CORE + vec3(0.0, 0.004, 0.018), vec3(0.052, 0.086, 0.034)) + 0.030 * rough(p * Q * 5.0, 23) + 0.012 * rough(p * Q * 13.0, 27);
    o = add(o, mat::FIRE, ember);
    if hole < 0.02 {
        for (a, b, r) in [
            (vec3(-0.080, 0.330, -0.110), vec3(0.040, 0.150, -0.128), 0.0085),
            (vec3(0.078, 0.300, -0.112), vec3(-0.022, 0.215, -0.134), 0.0070),
            (vec3(0.012, 0.350, -0.110), vec3(0.052, 0.165, -0.126), 0.0060),
        ] {
            let c = cap(p, a, b, r, r * 0.8) + 0.006 * rough(p * Q * 9.0, 28);
            o = add(o, if (p.distance(a) + p.distance(b)) > a.distance(b) + 0.004 { mat::MUSCLE } else { mat::SINEW }, c);
        }
    }
    // costole strappate in fuori, che si chiudono sulla luce come dita
    if p.z < 0.02 && p.y > 0.08 && p.y < 0.42 {
        for k in 0..5 {
            let r = |s: u32| skinned::h(k * 2 + (p.x > 0.0) as i32, s);
            let y = 0.150 + 0.046 * k as f32 + 0.012 * r(31);
            let side = if p.x > 0.0 { 1.0 } else { -1.0 };
            let a = vec3(side * 0.150, y + 0.030, -0.085);
            let b = vec3(side * (0.125 + 0.02 * r(32)), y + 0.004, -0.215 - 0.02 * r(33));
            let c = vec3(side * (0.022 + 0.022 * r(34)), y - 0.018 + 0.03 * r(35), -0.196 - 0.03 * r(36));
            o = thorn(o, p, a, b, c, 0.0165);
        }
    }
    for h in hump {
        o = h.body(o, p);
    }
    for (s, l) in spines {
        o = s.edge(o, p, *l);
    }
    // sperone d'osso su ogni anca
    o = thorn(o, q, vec3(0.128, 0.020, 0.010), vec3(0.176, 0.036, 0.014), vec3(0.190, 0.088, 0.030), 0.022);
    add(o, mat::BONE, ell(q, vec3(0.128, 0.014, 0.006), vec3(0.030, 0.040, 0.042)) + old)
}

/// Le braccia: `s` 1 è il destro. Fuori è +x per il destro, e il sinistro è il suo specchio con altri pezzi addosso.
fn upper(p: Vec3, right: bool, extra: &[Piece; 3]) -> Shape {
    const FLESH: [Muscle; 9] = [
        mu(vec3(0.016, 0.078, 0.000), vec3(0.046, -0.125, 0.000), X, 0.074, 1.1, 9.0),
        mu(vec3(0.000, 0.070, -0.044), vec3(0.036, -0.115, -0.022), FACE, 0.062, 1.1, 8.0),
        mu(vec3(0.000, 0.070, 0.044), vec3(0.036, -0.115, 0.022), Z, 0.062, 1.1, 8.0),
        mu(vec3(-0.008, 0.010, -0.034), vec3(0.000, -0.224, -0.030), FACE, 0.056, 1.05, 8.0),
        mu(vec3(-0.030, 0.000, -0.020), vec3(-0.012, -0.220, -0.020), Vec3::NEG_X, 0.046, 1.1, 6.0),
        mu(vec3(0.032, -0.070, -0.022), vec3(0.018, -0.232, -0.014), X, 0.042, 1.1, 6.0),
        mu(vec3(-0.018, 0.000, 0.036), vec3(0.000, -0.215, 0.032), Z, 0.057, 1.05, 8.0),
        mu(vec3(0.036, -0.030, 0.030), vec3(0.012, -0.212, 0.026), X, 0.048, 1.1, 7.0),
        mu(vec3(-0.036, 0.010, 0.020), vec3(-0.010, -0.205, 0.014), Vec3::NEG_X, 0.042, 1.1, 6.0),
    ];
    let q = if right { p } else { vec3(-p.x, p.y, p.z) };
    let mut o = add(NONE, mat::BONE, cap(p, Vec3::ZERO, vec3(0.0, -ARM, 0.0), 0.028, 0.030) + scar(p));
    o = flesh(o, q, &FLESH, None);
    let elbow = blend(ell(q, vec3(0.0, -ARM, 0.004), vec3(0.040, 0.034, 0.034)), ell(q, vec3(0.0, -ARM + 0.006, 0.036), vec3(0.024, 0.032, 0.024)), 0.014);
    o = add(o, mat::BONE, elbow + scar(p));
    o = thorn(o, q, vec3(0.0, -ARM + 0.008, 0.045), vec3(0.004, -ARM + 0.012, 0.092), vec3(0.010, -ARM + 0.060, 0.128), 0.022);
    if right {
        // una mandibola che gli morde la spalla
        extra[0].jaw(o, p)
    } else {
        extra[2].spike(extra[1].spike(o, p, 0.80), p, 0.70)
    }
}
fn upper_bits() -> [Piece; 3] {
    [
        Piece::new(vec3(0.014, 0.062, 0.000), vec3(0.86, -0.50, -0.10), vec3(0.50, 0.86, 0.00), 0.98),
        Piece::blade(vec3(-0.050, 0.055, -0.012), vec3(-0.62, 0.74, -0.24), vec3(-0.7, -0.6, 0.0), 0.62),
        Piece::blade(vec3(-0.066, 0.010, 0.030), vec3(-0.84, 0.36, 0.40), vec3(-0.3, -0.9, 0.0), 0.55),
    ]
}
/// L'avambraccio destro: due ossa scoperte verso il polso, e per dita le lame degli scorticati.
fn claw(p: Vec3, fingers: &[(Piece, f32); 5]) -> Shape {
    const FLESH: [Muscle; 11] = [
        mu(vec3(0.030, 0.030, 0.000), vec3(0.020, -0.205, 0.000), X, 0.052, 1.1, 8.0),
        mu(vec3(-0.028, 0.010, -0.010), vec3(-0.018, -0.215, -0.012), Vec3::NEG_X, 0.050, 1.1, 8.0),
        mu(vec3(0.004, 0.030, -0.036), vec3(0.002, -0.215, -0.040), FACE, 0.050, 1.1, 8.0),
        mu(vec3(0.004, 0.020, 0.036), vec3(0.002, -0.215, 0.040), Z, 0.048, 1.1, 8.0),
        mu(vec3(0.034, 0.055, -0.026), vec3(0.012, -0.160, -0.050), X, 0.038, 1.2, 5.0),
        mu(vec3(-0.020, 0.010, 0.026), vec3(-0.016, -0.200, 0.026), Vec3::NEG_X, 0.040, 1.1, 6.0),
        // la mano: un fascio per dito
        mu(vec3(0.004, -0.205, -0.040), vec3(0.012, -0.300, -0.076), X, 0.034, 1.2, 4.0),
        mu(vec3(0.006, -0.200, -0.014), vec3(0.016, -0.306, -0.026), X, 0.035, 1.2, 4.0),
        mu(vec3(0.006, -0.200, 0.014), vec3(0.016, -0.306, 0.026), X, 0.035, 1.2, 4.0),
        mu(vec3(0.004, -0.205, 0.040), vec3(0.012, -0.300, 0.076), X, 0.034, 1.2, 4.0),
        mu(vec3(-0.004, -0.190, -0.030), vec3(-0.050, -0.275, -0.066), Vec3::NEG_X, 0.032, 1.2, 4.0),
    ];
    let mut o = add(NONE, mat::BONE, cap(p, vec3(0.018, -0.05, -0.030), vec3(0.018, -FORE - 0.010, -0.046), 0.017, 0.022) + scar(p));
    o = add(o, mat::BONE, cap(p, vec3(0.022, -0.05, 0.030), vec3(0.020, -FORE - 0.010, 0.046), 0.017, 0.022) + scar(p));
    o = flesh(o, p, &FLESH, None);
    for (f, l) in fingers {
        o = add(o, mat::BONE, ell(p, f.at, Vec3::splat(0.024)) + scar(p));
        o = f.edge(o, p, *l);
    }
    thorn(o, p, vec3(0.040, -0.090, 0.020), vec3(0.086, -0.086, 0.030), vec3(0.104, -0.030, 0.052), 0.018)
}
fn fingers() -> [(Piece, f32); 5] {
    let f = |z: f32, l: f32| (Piece::blade(vec3(0.014, -0.306, z), vec3(-0.10, -1.0, z * 2.2), X, 0.62), l);
    [f(-0.078, 0.92), f(-0.027, 1.06), f(0.027, 1.02), f(0.078, 0.86), (Piece::blade(vec3(-0.052, -0.278, -0.068), vec3(-0.42, -0.86, -0.30), vec3(-0.8, 0.3, -0.5), 0.52), 0.80)]
}
/// Il sinistro finisce in uno scorticato intero, piantato a testa in giù: la mazza ha ancora la bocca.
fn maul(p: Vec3, club: &(Piece, Piece)) -> Shape {
    const FLESH: [Muscle; 8] = [
        mu(vec3(-0.030, 0.030, 0.000), vec3(-0.040, -0.225, 0.000), Vec3::NEG_X, 0.056, 1.1, 8.0),
        mu(vec3(0.028, 0.010, -0.010), vec3(0.036, -0.225, -0.012), X, 0.054, 1.1, 8.0),
        mu(vec3(-0.004, 0.030, -0.036), vec3(-0.004, -0.235, -0.056), FACE, 0.055, 1.1, 8.0),
        mu(vec3(-0.004, 0.020, 0.036), vec3(-0.004, -0.235, 0.056), Z, 0.054, 1.1, 8.0),
        mu(vec3(-0.034, 0.055, -0.026), vec3(-0.050, -0.180, -0.040), Vec3::NEG_X, 0.040, 1.2, 5.0),
        // si aggrappano alla mazza
        mu(vec3(-0.036, -0.140, 0.034), vec3(-0.066, -0.300, 0.046), Vec3::NEG_X, 0.038, 1.3, 5.0),
        mu(vec3(0.040, -0.140, 0.030), vec3(0.074, -0.300, 0.040), X, 0.038, 1.3, 5.0),
        mu(vec3(0.010, -0.150, -0.050), vec3(0.030, -0.300, -0.080), FACE, 0.036, 1.3, 5.0),
    ];
    let mut o = flesh(NONE, p, &FLESH, None);
    o = club.0.body(o, p);
    o = club.1.jaw(o, p);
    thorn(o, p, vec3(-0.040, -0.070, 0.024), vec3(-0.088, -0.070, 0.034), vec3(-0.110, -0.014, 0.050), 0.019)
}
fn club() -> (Piece, Piece) {
    let (fwd, up) = (vec3(0.16, -1.0, -0.10), vec3(-1.0, -0.16, 0.10));
    let body = Piece::new(vec3(0.0, -FORE - 0.085, 0.0), fwd, up, 0.92);
    let hinge = body.world(vec3(0.0, -0.09, -0.20));
    (body, Piece::new(hinge, vec3(0.62, -1.0, -0.10), vec3(-1.0, -0.62, 0.10), 0.92))
}

/// Il teschio: basso, largo, col sopracciglio che sporge e gli occhi in fondo.
fn skull(p: Vec3) -> Shape {
    const FLESH: [Muscle; 5] = [
        // il collo taurino
        mu(vec3(0.034, 0.066, 0.004), vec3(0.092, -0.030, 0.070), Y, 0.048, 1.2, 6.0),
        mu(vec3(0.012, 0.080, 0.000), vec3(0.030, 0.030, 0.090), Y, 0.044, 1.2, 5.0),
        mu(vec3(0.030, -0.006, -0.010), vec3(0.060, -0.060, 0.060), Vec3::NEG_Y, 0.040, 1.2, 5.0),
        // la tempia e il muscolo che chiude il morso
        mu(vec3(0.040, 0.084, -0.030), vec3(0.064, 0.012, -0.052), X, 0.028, 1.4, 5.0),
        mu(vec3(0.068, 0.028, -0.062), vec3(0.058, -0.022, -0.030), X, 0.022, 1.3, 4.0),
    ];
    let q = vec3(p.x.abs(), p.y, p.z);
    let old = scar(p);
    let vault = ell(q, vec3(0.0, 0.050, -0.046), vec3(0.060, 0.050, 0.070));
    let snout = ell(q, vec3(0.0, 0.018, -0.116), vec3(0.042, 0.034, 0.050));
    let mut d = blend(vault, snout, 0.022);
    // sopracciglio, zigomo, cresta
    d = blend(d, cap(q, vec3(0.006, 0.066, -0.116), vec3(0.058, 0.058, -0.084), 0.015, 0.012), 0.008);
    d = blend(d, cap(q, vec3(0.040, 0.018, -0.118), vec3(0.070, 0.026, -0.060), 0.011, 0.009), 0.008);
    d -= 0.007 * (1.0 - q.x / 0.012).max(0.0) * ((p.y - 0.060) / 0.02).clamp(0.0, 1.0);
    // orbite, naso, e una crepa che scende dalla fronte
    // inclinate verso il naso: guarda male
    let e = vec3(q.x, q.y - 0.55 * (q.x - 0.031), q.z);
    let socket = ell(e, vec3(0.031, 0.041, -0.130), vec3(0.020, 0.0115, 0.040));
    let nose = ell(q, vec3(0.009, 0.022, -0.168), vec3(0.008, 0.015, 0.020));
    d = d.max(-socket).max(-nose);
    let split = (p.x - 0.016 - 0.012 * rough(vec3(p.y * Q * 7.0, 1.0, p.z * Q * 3.0), 24)).abs();
    d += 0.007 * (1.0 - split / 0.004).max(0.0) * ((p.y - 0.060) / 0.01).clamp(0.0, 1.0);
    let mut o = flesh(NONE, q, &FLESH, None);
    // osso vecchio: butterato, con le suture aperte e le macchie che colano dalle orbite
    let pit = 0.0045 * (rough(p * Q * 11.0, 29) - 0.16).max(0.0) * 4.0 + 0.0022 * (1.0 - rough(p * Q * vec3(6.0, 3.0, 6.0), 30).abs() / 0.03).max(0.0);
    let stain = rough(p * Q * vec3(10.0, 2.5, 10.0), 39) + 0.25 * (1.0 - socket / 0.02).clamp(0.0, 1.0) + 0.2 * (1.0 - (p.y + 0.004).abs() / 0.014).max(0.0);
    o = add(o, if stain > 0.27 { mat::SINEW } else { mat::BONE }, d + old + pit);
    o = add(o, mat::MAW, ell(e, vec3(0.031, 0.041, -0.098), vec3(0.024, 0.016, 0.012)));
    o = add(o, mat::FIRE, ell(e, vec3(0.029, 0.040, -0.111), vec3(0.0085, 0.0070, 0.0080)));
    // gengiva e denti di sopra, storti
    o = add(o, mat::FLESH, cap(q, vec3(0.0, -0.008, -0.150), vec3(0.036, -0.008, -0.098), 0.012, 0.011));
    for k in -5i32..=5 {
        let r = |s| skinned::h(k, s);
        let a = k as f32 / 5.0 * 1.45;
        let c = vec3(a.sin() * 0.038, -0.010, -0.108 - a.cos() * 0.050);
        let big = matches!(k.abs(), 2 | 4) as i32 as f32;
        let tip = c + vec3(0.012 * r(41), -0.024 - 0.022 * big + 0.012 * r(42), -0.006 + 0.012 * r(43));
        o = thorn(o, p, c, c.lerp(tip, 0.5) + vec3(a.sin(), 0.0, -a.cos()) * 0.004, tip, 0.0068 + 0.0022 * big);
    }
    // due corna spezzate, di lunghezza diversa
    let long = if p.x > 0.0 { 1.0 } else { 0.55 };
    let (a, b, c) = (vec3(0.050, 0.074, -0.050), vec3(0.108, 0.092, -0.054), vec3(0.128, 0.150, -0.086));
    thorn(o, q, a, a.lerp(b, long), a.lerp(b, long).lerp(c, long), 0.020)
}

/// Un chiodo d'ottone battuto nella carne: gambo quadro, testa larga.
fn nail(s: &mut Smith, f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3, r: f32) {
    let Some((p, n)) = land(f, from, way, 0.40) else { return };
    let d = (n - way.normalize() * 0.8).normalize();
    s.within(along(p, d), |s| {
        lathe(s, default(), &[(0.36 * r, -3.0 * r), (0.52 * r, 3.4 * r)], 4, mat::BRASS);
        lathe(s, default(), &[(0.5 * r, 3.1 * r), (1.15 * r, 3.3 * r), (1.25 * r, 3.6 * r), (0.85 * r, 4.0 * r), (0.0, 4.1 * r)], 6, mat::BRASS);
    });
}
/// Un tendine tirato sopra la carne: segue la superficie, ma teso, senza entrare nei solchi.
fn tendon(s: &mut Smith, f: &dyn Fn(Vec3) -> f32, path: &[(Vec3, Vec3)], r: f32) {
    let mut on: Vec<Vec3> = vec![];
    for w in path.windows(2) {
        for k in 0..8 {
            let u = k as f32 / 8.0;
            let (from, way) = (w[0].0.lerp(w[1].0, u), w[0].1.lerp(w[1].1, u));
            on.extend(land(f, from, way, 0.40).map(|(p, _)| p - way.normalize() * r * 0.4));
        }
    }
    for _ in 0..3 {
        for k in 1..on.len().saturating_sub(1) {
            let mid = (on[k - 1] + on[k + 1]) * 0.5;
            // si tende solo verso fuori
            if f(mid) > f(on[k]) {
                on[k] = on[k].lerp(mid, 0.7);
            }
        }
    }
    if on.len() > 2 {
        s.wire(&on, r, 6, mat::SINEW);
    }
}

pub fn made(k: usize) -> Option<Mesh> {
    let mut s = Smith::on(Transform::from_scale(Vec3::splat(Q)));
    let slack = 0.0011;
    match k {
        0 | 1 => bake(Q, (vec3(-0.10, -0.25, -0.20), vec3(0.10, 0.10, 0.10), 0.0076), slack, &shin),
        2 | 3 => {
            let m = bake(Q, (vec3(-0.12, -0.25, -0.12), vec3(0.12, 0.09, 0.12), 0.0084), slack, &thigh)?;
            nail(&mut s, &|p| thigh(p).1, vec3(0.20, -0.060, -0.06), vec3(-1.0, 0.0, 0.2), 0.012);
            joined(m, s)
        }
        4 => {
            let (h, b) = (hump(), spines());
            let shape = |p: Vec3| trunk(p, &h, &b);
            let m = bake(Q, (vec3(-0.44, -0.14, -0.27), vec3(0.44, 0.84, 0.40), 0.0088), 0.0021, &shape)?;
            let f = |p: Vec3| shape(p).1;
            for x in [-1.0f32, 1.0] {
                nail(&mut s, &f, SHOULDER * vec3(x, 1.0, 1.0) + vec3(-0.03 * x, 0.02, -0.30), Z, 0.017);
                nail(&mut s, &f, vec3(x * 0.30, 0.055, -0.10), vec3(-x, 0.0, 0.3), 0.014);
            }
            nail(&mut s, &f, vec3(-0.10, 0.60, -0.16), vec3(0.1, -1.0, 0.5), 0.015);
            let front = |x: f32, y: f32| (vec3(x, y, -0.34), Z);
            let rear = |x: f32, y: f32| (vec3(x, y, 0.42), FACE);
            tendon(&mut s, &f, &[front(-0.15, 0.40), front(-0.02, 0.385), front(0.14, 0.36)], 0.0060);
            tendon(&mut s, &f, &[front(-0.13, 0.13), front(0.0, 0.105), front(0.14, 0.135)], 0.0056);
            tendon(&mut s, &f, &[rear(-0.16, 0.28), rear(0.0, 0.31), rear(0.17, 0.27)], 0.0062);
            tendon(&mut s, &f, &[rear(-0.13, 0.10), rear(0.0, 0.12), rear(0.13, 0.06)], 0.0056);
            // l'aureola, spezzata da un lato: larga e piantata dietro la gobba tra le lame, perché da ogni parte lo si
            // guardi si capisca subito che questo è dei nostri
            let r = 0.235;
            let t = Transform::from_xyz(0.006, 0.505, 0.275).with_rotation(Quat::from_rotation_z(0.13) * Quat::from_rotation_x(FRAC_PI_2 - 0.24));
            let arc: Vec<Vec3> = (0..=48).map(|k| 0.35 + k as f32 / 48.0 * (TAU - 0.50)).map(|a| t * vec3(a.cos() * r, 0.0, a.sin() * r)).collect();
            s.wire(&arc, 0.0125, 8, mat::HALO);
            for k in 0..11 {
                let a = 0.50 + k as f32 / 11.0 * (TAU - 0.58);
                let l = [0.060, 0.098, 0.050, 0.080, 0.046, 0.090, 0.066, 0.054, 0.084, 0.048, 0.074][k];
                s.within(t * Transform::from_rotation(Quat::from_rotation_y(-a)) * Transform::from_xyz(r, 0.0, 0.0).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)), |s| {
                    lathe(s, default(), &[(0.0165, 0.0), (0.0180, l * 0.3), (0.0, l)], 4, mat::BRASS);
                    ring(s, default(), (0.006, 0.0215), (-0.014, 0.010), 8, mat::BRASS);
                });
            }
            joined(m, s)
        }
        5 | 6 => {
            let e = upper_bits();
            let shape = |p: Vec3| upper(p, k == 5, &e);
            let m = bake(Q, (vec3(-0.25, -0.30, -0.15), vec3(0.25, 0.28, 0.16), 0.0082), slack, &shape)?;
            let f = |p: Vec3| shape(p).1;
            nail(&mut s, &f, vec3(0.0, -0.110, -0.20), Z, 0.013);
            joined(m, s)
        }
        7 => {
            let e = fingers();
            let shape = |p: Vec3| claw(p, &e);
            let m = bake(Q, (vec3(-0.17, -0.55, -0.20), vec3(0.15, 0.11, 0.20), 0.0082), slack, &shape)?;
            let f = |p: Vec3| shape(p).1;
            for (y, z) in [(-0.180f32, 0.0f32), (-0.215, 0.022)] {
                let turn: Vec<(Vec3, Vec3)> = (0..=6).map(|k| Vec2::from_angle(k as f32 / 6.0 * TAU)).map(|v| (vec3(v.x * 0.16, y + z * v.x, v.y * 0.16), vec3(-v.x, 0.0, -v.y))).collect();
                tendon(&mut s, &f, &turn, 0.0062);
            }
            joined(m, s)
        }
        8 => {
            let e = club();
            let shape = |p: Vec3| maul(p, &e);
            let m = bake(Q, (vec3(-0.30, -0.60, -0.20), vec3(0.24, 0.11, 0.20), 0.0084), 0.0018, &shape)?;
            let f = |p: Vec3| shape(p).1;
            for (y, z) in [(-0.165f32, 0.012f32), (-0.200, -0.015)] {
                let turn: Vec<(Vec3, Vec3)> = (0..=6).map(|k| Vec2::from_angle(k as f32 / 6.0 * TAU)).map(|v| (vec3(v.x * 0.18, y + z * v.x, v.y * 0.18), vec3(-v.x, 0.0, -v.y))).collect();
                tendon(&mut s, &f, &turn, 0.0066);
            }
            nail(&mut s, &f, vec3(0.02, -0.235, -0.25), Z, 0.016);
            joined(m, s)
        }
        9 => bake(Q, (vec3(-0.17, -0.12, -0.20), vec3(0.17, 0.20, 0.12), 0.0066), slack, &skull),
        _ => {
            // la mandibola di uno scorticato, com'è
            let j = Piece::new(Vec3::ZERO, FACE, Y, 0.80);
            bake(Q, (vec3(-0.10, -0.09, -0.16), vec3(0.10, 0.09, 0.05), 0.0062), slack, &|p| j.jaw(NONE, p))
        }
    }
}
