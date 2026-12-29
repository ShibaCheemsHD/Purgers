//! Le mani della prima persona, dito per dito: un dorso, quattro dita di tre falangi e un pollice, ognuno girato alla sua
//! giuntura. Qui stanno la presa (`Grasp`), i conti che ne fanno le giunture (`joints`) e i pezzi scolpiti (`made`).
//! Lo spazio è quello di `suit::hand`: polso nell'origine, dita verso -y, nocche lungo z, dorso verso fuori.
use super::suit::{self, NONE, Shape};
use crate::sim::model::{add, blend, bx, cap, ell};
use crate::sim::voxel::mat;
use bevy::math::{Mat3, Quat, Vec3, vec3};
use bevy::prelude::{Mesh, Transform};

/// Dal disegno al vero: le stesse misure del guanto di `suit.rs`.
const S: f32 = 1.20 * 1.14;
/// Quanto è lunga ogni falange, e quanto cambia da dito a dito: indice, medio, anulare, mignolo.
const LONG: [f32; 3] = [0.050, 0.040, 0.033];
const SPAN: [f32; 4] = [0.97, 1.08, 1.02, 0.86];
/// Il pollice: l'osso nel palmo e le due falangi.
const THUMB: [f32; 3] = [0.054, 0.031, 0.026];
/// Quanti pezzi per mano: il dorso, le dodici falangi, i tre del pollice.
pub const BITS: usize = 16;

/// Come stanno le dita.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grasp {
    /// Indice, medio, anulare, mignolo: quanto si piega alla nocca, in radianti, e quanto si arriccia, da 0 a 1.
    pub base: [f32; 4],
    pub curl: [f32; 4],
    /// Quanto sono larghe.
    pub splay: f32,
    /// 0 = in fuori, 1 = chiuso sulle dita; sotto zero si tende via.
    pub thumb: f32,
    /// Quanto si muovono da sole, a onda, dall'indice al mignolo.
    pub play: f32,
}
impl Default for Grasp {
    fn default() -> Self {
        GRIP
    }
}
const fn all(base: f32, curl: f32, splay: f32, thumb: f32) -> Grasp {
    Grasp { base: [base; 4], curl: [curl; 4], splay, thumb, play: 0.0 }
}
/// Stretta su un'impugnatura.
pub const GRIP: Grasp = all(0.13, 1.0, 0.0, 1.0);
pub const FIST: Grasp = Grasp { base: [0.42, 0.45, 0.48, 0.52], ..all(0.0, 1.0, 0.0, 1.05) };
pub const FLAT: Grasp = Grasp { curl: [0.05, 0.03, 0.06, 0.12], ..all(0.04, 0.0, 0.25, 0.05) };
/// Dita larghe e tese all'indietro: chi ferma o spinge.
pub const WIDE: Grasp = Grasp { base: [-0.16, -0.20, -0.17, -0.10], curl: [0.10, 0.06, 0.10, 0.16], ..all(0.0, 0.0, 1.0, -0.35) };
pub const CLAW: Grasp = Grasp { base: [0.02, -0.04, 0.02, 0.08], ..all(0.0, 0.52, 0.95, 0.25) };
pub const CUP: Grasp = Grasp { base: [0.28, 0.34, 0.38, 0.42], ..all(0.0, 0.26, 0.12, 0.25) };
pub const POINT: Grasp = Grasp { base: [0.0, 0.62, 0.68, 0.72], curl: [0.02, 0.98, 1.0, 1.0], ..all(0.0, 0.0, 0.0, 0.85) };
/// Indice e medio tesi, le altre raccolte sotto il pollice: chi benedice.
pub const BLESS: Grasp = Grasp { base: [0.02, 0.05, 0.75, 0.80], curl: [0.04, 0.06, 0.95, 1.0], ..all(0.0, 0.0, 0.10, 0.95) };
/// Indice e pollice che reggono un filo, le altre aperte a ventaglio.
pub const PINCH: Grasp = Grasp { base: [0.72, 0.34, 0.16, 0.0], curl: [0.55, 0.30, 0.20, 0.14], ..all(0.0, 0.0, 0.75, 0.62) };
/// Molle: chi si riposa o si avvicina a qualcosa.
pub const LOOSE: Grasp = Grasp { base: [0.16, 0.22, 0.28, 0.34], curl: [0.22, 0.30, 0.36, 0.42], ..all(0.0, 0.0, 0.22, 0.30) };

impl Grasp {
    pub const fn play(self, play: f32) -> Grasp {
        Grasp { play, ..self }
    }
    pub fn to(self, b: Grasp, k: f32) -> Grasp {
        self.each(b, [k; 5])
    }
    /// Ogni dito ci va per conto suo; l'ultimo passo è del pollice.
    pub fn each(self, b: Grasp, k: [f32; 5]) -> Grasp {
        let m = |a: f32, b: f32, k: f32| a + (b - a) * k;
        Grasp {
            base: std::array::from_fn(|n| m(self.base[n], b.base[n], k[n])),
            curl: std::array::from_fn(|n| m(self.curl[n], b.curl[n], k[n])),
            splay: m(self.splay, b.splay, k[1]),
            thumb: m(self.thumb, b.thumb, k[4]),
            play: m(self.play, b.play, k[1]),
        }
    }
    /// Dove sono dopo `dt`: l'indice parte per primo e il mignolo arriva per ultimo, come in una mano vera.
    pub fn follow(self, b: Grasp, quick: f32, dt: f32) -> Grasp {
        self.each(b, [1.0, 0.86, 0.70, 0.56, 0.90].map(|k| 1.0 - (-quick * k * dt).exp()))
    }
    /// L'onda che corre fra le dita.
    pub fn alive(mut self, now: f32) -> Grasp {
        for n in 0..4 {
            let w = (now * 7.0 - n as f32 * 0.95).sin() * self.play;
            self.base[n] += 0.24 * w;
            self.curl[n] = (self.curl[n] + 0.13 * w).max(0.0);
        }
        self.thumb += 0.10 * self.play * (now * 5.0).cos();
        self
    }
}

/// Dove sta ogni pezzo nello spazio della mano; `side` 1 = destra.
pub fn joints(g: &Grasp, side: f32) -> [Transform; BITS] {
    let mut o = [Transform::IDENTITY; BITS];
    // i pezzi sono scolpiti per la destra: per la sinistra si girano, e il dorso passa dall'altra parte
    let turn = if side < 0.0 { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
    for f in 0..4 {
        let mut at = vec3(0.034 * side, -0.087 + [0.0, -0.004, -0.001, 0.006][f], -0.039 + 0.028 * f as f32) * S;
        let fan = Quat::from_rotation_x(g.splay * [0.21, 0.05, -0.09, -0.26][f]);
        let mut bend = 0.0;
        for k in 0..3 {
            bend += [g.base[f], 1.72 * g.curl[f], 0.78 * g.curl[f]][k];
            let q = fan * Quat::from_rotation_z(-side * bend);
            // le dita lunghe sono anche un poco più grosse
            o[1 + f * 3 + k] = Transform { translation: at, rotation: q * turn, scale: vec3(1.0, SPAN[f], 1.0) * if f == 3 { 0.92 } else { 1.0 } };
            at += q * Vec3::NEG_Y * LONG[k] * S * o[1 + f * 3 + k].scale.y;
        }
    }
    let m = vec3(side, 1.0, 1.0);
    let mut at = vec3(0.012, -0.030, -0.034) * m * S;
    const OPEN: [Vec3; 3] = [vec3(-0.30, -0.60, -0.74), vec3(-0.16, -0.90, -0.40), vec3(-0.20, -0.95, -0.22)];
    const SHUT: [Vec3; 3] = [vec3(-0.84, -0.51, -0.18), vec3(-0.10, -0.98, 0.16), vec3(0.22, -0.82, 0.52)];
    for k in 0..3 {
        let d = (OPEN[k].lerp(SHUT[k], g.thumb) * m).normalize();
        let y = -d;
        let back = vec3(-0.35, 0.10, -1.0) * m;
        let x = back.reject_from(y).normalize_or(Vec3::NEG_Z);
        o[13 + k] = Transform::from_translation(at).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))));
        at += d * THUMB[k] * S;
    }
    o
}

/// La punta di ogni dito, dai pezzi già al loro posto: indice, medio, anulare, mignolo, pollice.
pub fn tips(bits: &[Transform; BITS]) -> [Vec3; 5] {
    std::array::from_fn(|f| if f < 4 { bits[3 + f * 3].transform_point(Vec3::NEG_Y * LONG[2] * S) } else { bits[15].transform_point(Vec3::NEG_Y * THUMB[2] * S) })
}
/// Lamine che montano una sull'altra lungo il pezzo.
fn lames(o: Shape, m: u8, d: f32, along: f32, step: f32, lift: f32, edge: f32) -> Shape {
    let f = (along / step).rem_euclid(1.0);
    add(o, m, suit::cut(suit::shell(d, -0.008, lift + 0.0042 * f), edge))
}
/// Una falange lunga `long`, dalla giuntura in giù, col dorso verso +x.
fn bone(q: Vec3, long: f32, r: (f32, f32), last: bool, first: bool) -> Shape {
    let end = vec3(0.0, -long, 0.0);
    let flesh = cap(q, Vec3::ZERO, end, r.0, r.1);
    // pieghe del cuoio dalla parte del palmo
    let fold = 0.0011 * ((q.y / long * 3.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5) * ((-q.x) / r.0).clamp(0.0, 1.0);
    let mut o = add(NONE, mat::LEATHER, flesh + fold);
    // la cucitura di fianco
    o = add(o, mat::DARK, suit::cut(suit::shell(flesh, -0.003, 0.0010), suit::cut((q.x + 0.004).abs() - 0.0012, q.y.max(-long - q.y))));
    let back = 0.0015 + 0.10 * q.z.abs() - q.x;
    if last {
        // il ditale: una punta di ferro smussata
        o = add(o, mat::STEEL, suit::cut(suit::shell(cap(q, Vec3::ZERO, end + vec3(0.0016, -0.0015, 0.0), r.0, r.1), -0.006, 0.0030), suit::cut(back, q.y + 0.006)));
        return add(o, mat::ARMOR, ell(q, vec3(r.1 * 0.86, -long * 0.72, 0.0), vec3(0.0042, 0.0100, 0.0074)));
    }
    o = lames(o, mat::STEEL, flesh, -q.y, long * 0.36, 0.0026, suit::cut(back, suit::cut(q.y + 0.004, -long + 0.0035 - q.y)));
    // il cappuccio della giuntura, con la sua cresta
    let k = if first { 0.0142 } else { 0.0112 };
    let cop = ell(q, vec3(r.0 * 0.62, 0.001, 0.0), vec3(k * 0.92, k, k * 1.02)) + 0.0012 * (q.z.abs() / 0.004).min(1.0);
    o = add(o, if first { mat::ARMOR } else { mat::STEEL }, cop);
    o
}
/// Il dorso e il palmo, senza dita.
fn slab(p: Vec3, side: f32) -> Shape {
    let q = vec3(p.x * side, p.y, p.z);
    let palm = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.014, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.031, -0.060, 0.003), vec3(0.020, 0.036, 0.050), 0.018),
        0.02,
    );
    // l'eminenza del pollice e quella del mignolo: un palmo, non una tavola
    let palm = blend(palm, ell(q, vec3(0.010, -0.042, -0.030), vec3(0.018, 0.030, 0.020)), 0.014);
    let palm = blend(palm, ell(q, vec3(0.012, -0.050, 0.034), vec3(0.015, 0.032, 0.016)), 0.014);
    let mut o = add(NONE, mat::LEATHER, palm);
    let edge = suit::cut(suit::cut(q.y - 0.012, -0.086 - q.y), 0.020 - q.x + 0.25 * (q.z - 0.004).abs());
    o = lames(o, mat::STEEL, palm, q.y, 0.021, 0.0040, edge);
    // la cresta di smalto in mezzo al dorso
    let ridge = suit::cut((q.z - 0.003).abs() - 0.013 - 0.12 * (-q.y).max(0.0), edge + 0.006);
    add(o, mat::ARMOR, suit::cut(suit::shell(palm, -0.004, 0.0098 - 0.24 * (q.z - 0.003).abs()), ridge))
}

/// Il pezzo `k` di una mano, nella sua giuntura.
pub fn made(k: usize, side: f32) -> Option<Mesh> {
    let shape = |p: Vec3| -> Shape {
        let q = p / S;
        let o = match k {
            0 => slab(q, side),
            13 => bone(q, THUMB[0], (0.0195, 0.0170), false, false),
            14 => bone(q, THUMB[1], (0.0172, 0.0156), false, false),
            15 => bone(q, THUMB[2], (0.0158, 0.0128), true, false),
            _ => match (k - 1) % 3 {
                0 => bone(q, LONG[0], (0.0166, 0.0154), false, true),
                1 => bone(q, LONG[1], (0.0156, 0.0143), false, false),
                _ => bone(q, LONG[2], (0.0145, 0.0112), true, false),
            },
        };
        (o.0, o.1 * S)
    };
    let (lo, hi) = if k == 0 { (vec3(-0.066, -0.112, -0.068), vec3(0.066, 0.066, 0.068)) } else { (vec3(-0.026, -0.076, -0.026), vec3(0.030, 0.026, 0.026)) };
    let g = crate::sim::voxel::Grid::sculpt(lo * S, hi * S, if k == 0 { 0.0085 } else { 0.0056 }, shape);
    Some(super::lighten::lighten(super::mesh::forged(&g, &|p| shape(p).1)?, 0.0010))
}
