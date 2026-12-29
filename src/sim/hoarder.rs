//! Il Rigattiere: il grosso corazzato della Carne.
//!
//! Un lumacone di carne con due braccia enormi, che cammina sulle nocche. Nasce nudo: la corazza se la fa da solo,
//! strappando pezzi dalle strutture o raccogliendoli da terra e sbattendoseli sulla schiena, dove la colla li tiene.
//! Ogni pezzo resta della sua materia e si rompe come quella: vedi `matter`. Il fuoco scioglie anche la colla.
//! Spogliato fa l'eccezione alla regola della specie: scappa a cercare altra roba. Se non ce n'è, torna ad avanzare.
use super::carnal;
use super::flayed::{along, bend, damp, flat, meat, rows, strands};
use super::gait::{self, Ache, Step, dice, drift};
use super::matter::{self, Break};
use super::model::{self, add, blend, boil, cap, disc, ell, fester, horn};
use super::voxel::{Grid, hash3, mat};
use super::{BLAST, Body, DT, Ev, Firm, Group, Out, Rng, Shot, Snd, WallProbe, World, knock, min_cells, pivot};
use super::{Mode, wrap};
use bevy::math::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

const VOX: f32 = model::VOX;
/// Altezza del petto da terra.
const TALL: f32 = 0.90;
/// Braccio, e avambraccio fino a dove poggiano le nocche.
const UP: f32 = 0.62;
const FORE: f32 = 0.88;
/// Metri coperti in un ciclo di braccia.
const STRIDE: f32 = 1.7;
/// Dove il ventre si attacca al petto, e la coda al ventre.
const WAIST: Vec3 = Vec3::new(0.0, -0.04, 0.38);
const RUMP: Vec3 = Vec3::new(0.0, -0.10, 0.82);
/// Cubetti che la ghiandola può perdere prima di scoppiare.
const KNOT: usize = 103;
const GLAND: Vec3 = Vec3::new(0.0, 0.50, 0.42);

/// Con così pochi pezzi addosso si sente nudo e scappa.
const BARE: usize = 3;
/// Con così tanti smette di cercare e viene avanti.
const ENOUGH: usize = 18;
/// Dal centro al gomito di fuori.
const GIRTH: f32 = 1.45;
/// Secondi per afferrare un pezzo, e per sbatterselo addosso.
const REACH: f32 = 0.34;
/// Secondi per strapparsi un pezzo di dosso e scagliarlo.
const HURL: f32 = 0.95;
const SLAP: f32 = 0.54;
/// Quanto lontano sente l'odore di roba da raccogliere.
const NOSE: f32 = 30.0;
/// Pezzo più lungo che riesce a portarsi addosso.
const LONG: f32 = 1.75;
/// Quanta vita costa ogni cubetto di carne perso.
const WEAR: f32 = 0.00031;
/// Pugno che apre un varco.
/// Secondi con le braccia in alto prima della botta a terra.
const HEAVE: f32 = 0.72;
const FIST: Shot = Shot {
    way: super::Way::Pierce,
    radius: 0.5,
    wide: 0.5,
    power: 4.0,
    force: 5.0,
    pierce: 2.0,
    crack: 0.9,
    heat: 0.0,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bit {
    Chest,
    Belly,
    Tail,
    Up(usize),
    Fore(usize),
}
/// Pari = sinistra.
const BITS: [Bit; 7] = [Bit::Chest, Bit::Belly, Bit::Tail, Bit::Up(0), Bit::Up(1), Bit::Fore(0), Bit::Fore(1)];
impl Bit {
    fn id(self) -> usize {
        match self {
            Bit::Chest => 0,
            Bit::Belly => 1,
            Bit::Tail => 2,
            Bit::Up(k) => 3 + k,
            Bit::Fore(k) => 5 + k,
        }
    }
}
/// Cosa si colpisce: carne, o il pezzo di corazza in quel posto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Flesh(Bit),
    Slab(usize),
}
fn side(k: usize) -> f32 {
    if k == 0 { -1.0 } else { 1.0 }
}
fn shoulder(k: usize) -> Vec3 {
    vec3(side(k) * 0.56, 0.20, -0.14)
}
/// Dove poggiano le nocche, rispetto al petto.
fn rest(k: usize) -> Vec3 {
    vec3(side(k) * 0.92, 0.0, -0.62)
}

/// Un posto per la corazza: su quale pezzo del corpo, dove, verso dove guarda, e quanto lungo può essere.
struct Spot {
    on: Bit,
    at: Vec3,
    out: Vec3,
    long: f32,
    /// Secondo strato: sta su quello che c'è in quest'altro posto, e cade con lui.
    over: Option<usize>,
}
pub const SPOTS: usize = 24;
/// Nell'ordine in cui li riempie: prima la ghiandola, poi le spalle.
fn spot(k: usize) -> Spot {
    let s = |on, at: [f32; 3], out: [f32; 3], long, over| Spot {
        on,
        at: at.into(),
        out: Vec3::from(out).normalize(),
        long,
        over,
    };
    match k {
        0 => s(Bit::Belly, [0.0, 0.60, 0.42], [0.0, 1.0, 0.0], LONG, None),
        1 => s(Bit::Chest, [-0.52, 0.44, 0.0], [-0.7, 0.8, -0.1], 1.2, None),
        2 => s(Bit::Chest, [0.52, 0.44, 0.0], [0.7, 0.8, -0.1], 1.2, None),
        3 => s(Bit::Chest, [0.0, 0.54, 0.08], [0.0, 1.0, -0.15], LONG, None),
        4 => s(Bit::Belly, [-0.52, 0.18, 0.42], [-1.0, 0.45, 0.0], LONG, None),
        5 => s(Bit::Belly, [0.52, 0.18, 0.42], [1.0, 0.45, 0.0], LONG, None),
        6 => s(Bit::Chest, [0.0, 0.10, -0.62], [0.0, 0.25, -1.0], 1.4, None),
        7 => s(Bit::Tail, [0.0, 0.36, 0.30], [0.0, 1.0, 0.25], 1.4, None),
        8 | 9 => s(Bit::Fore(k - 8), [0.22, -0.36, 0.0], [1.0, 0.0, 0.0], 1.0, None),
        10 => s(Bit::Tail, [-0.36, 0.08, 0.34], [-1.0, 0.4, 0.2], 1.3, None),
        11 => s(Bit::Tail, [0.36, 0.08, 0.34], [1.0, 0.4, 0.2], 1.3, None),
        12 | 13 => s(Bit::Up(k - 12), [0.20, -0.28, 0.0], [1.0, 0.3, 0.0], 1.0, None),
        14 => s(Bit::Belly, [0.10, 0.90, 0.46], [0.25, 1.0, 0.1], LONG, Some(0)),
        15 => s(Bit::Chest, [-0.24, 0.84, 0.20], [-0.4, 1.0, 0.0], LONG, Some(3)),
        16 => s(Bit::Belly, [-0.76, 0.52, 0.36], [-0.8, 0.7, 0.0], 1.5, Some(4)),
        17 => s(Bit::Belly, [0.76, 0.52, 0.36], [0.8, 0.7, 0.0], 1.5, Some(5)),
        18 => s(Bit::Chest, [-0.80, 0.70, -0.02], [-0.9, 0.7, -0.2], 1.2, Some(1)),
        19 => s(Bit::Chest, [0.80, 0.70, -0.02], [0.9, 0.7, -0.2], 1.2, Some(2)),
        20 => s(Bit::Tail, [0.05, 0.64, 0.34], [0.2, 1.0, 0.4], 1.3, Some(7)),
        21 => s(Bit::Chest, [0.0, 0.42, -0.74], [0.1, 0.7, -1.0], 1.3, Some(6)),
        22 => s(Bit::Belly, [-0.14, 1.18, 0.30], [-0.3, 1.0, 0.0], 1.4, Some(14)),
        _ => s(Bit::Chest, [0.22, 1.10, 0.10], [0.3, 1.0, -0.2], 1.3, Some(15)),
    }
}

// ---------------------------------------------------------------------- forma

/// Pelle da lumaca: pieghe attorno al corpo, fibra che si intravede, suola chiara sotto.
fn hide(p: Vec3, d: f32, sole: f32) -> (u8, f32) {
    let a = p.y.atan2(p.x);
    // rotoli tondi divisi da pieghe strette
    let fold = 2.0 * ((p.z * 15.0 + (a * 3.0).sin() * 0.9 + (a * 7.0 + 1.0).sin() * 0.35) * 0.5).cos().abs() - 1.0;
    let vein = strands(a, p.z, 11.0);
    let d = d - fold * 0.030 - vein * 0.011;
    let m = if d >= 0.0 {
        mat::AIR
    } else if p.y < sole && d > -0.07 {
        mat::SINEW
    } else {
        // tendini sottili in cima alle fibre, a tratti; mai a chiazze
        meat(d, -vein, 0.05 * (a * 3.0 + p.z * 6.0).sin().max(0.0), mat::MUSCLE)
    };
    (m, d)
}
/// Bolla di colla che affiora dalla schiena.
fn glue(out: (u8, f32), p: Vec3, c: Vec3, r: f32, new: bool) -> (u8, f32) {
    // vera: una colata sbavata che segue i solchi dei muscoli
    let d = if new { carnal::ooze(p, c, r) } else { ell(p, c, vec3(r, r * 0.45, r)) };
    let mut out = (if d < 0.0 && out.1 > -0.03 { mat::GLUE } else { out.0 }, out.1);
    out.1 = blend(out.1, d, 0.03);
    if out.1 < 0.0 && out.0 == mat::AIR {
        out.0 = mat::GLUE;
    }
    out
}
/// Uncino d'osso: esce dalla schiena e tiene fermi i pezzi più grossi.
fn hook(out: (u8, f32), q: Vec3, a: Vec3, l: f32) -> (u8, f32) {
    let n = vec3(a.x, a.y, 0.0).normalize_or(Vec3::Y);
    add(out, mat::BONE, horn(q, a, a + n * l * 0.8, a + n * l + Vec3::Z * l * 0.6, l * 0.22))
}

fn chest(p: Vec3, new: bool) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    let trunk = ell(p, vec3(0.0, 0.02, 0.04), vec3(0.58, 0.53, 0.58));
    let lump = ell(q, vec3(0.42, 0.20, -0.12), vec3(0.29, 0.31, 0.33));
    // il davanti finisce in un cappuccio molle, senza faccia
    let hood = ell(p, vec3(0.0, -0.06, -0.46), vec3(0.34, 0.30, 0.28));
    let d = blend(blend(trunk, lump, 0.10), hood, 0.10);
    let mut out = if new { carnal::cover(p, 1.0, 540, ((-p.z - 0.25) * 0.8).clamp(0.0, 1.0), carnal::ox_chest) } else { hide(p, d, -0.34) };
    // cornetti da lumaca, corti e ciechi
    let stalk = cap(q, vec3(0.13, 0.12, -0.60), vec3(0.21, 0.36, -0.82), 0.062, 0.040);
    let stalk = stalk.min(q.distance(vec3(0.21, 0.37, -0.83)) - 0.058);
    if !new {
        out.1 = blend(out.1, stalk, 0.05);
    }
    if out.1 < 0.0 && out.0 == mat::AIR {
        out.0 = if q.z < -0.76 { mat::SINEW } else { mat::MUSCLE };
    }
    for (x, y, z, r) in [(0.0, 0.52, 0.10, 0.19), (0.36, 0.46, -0.06, 0.15), (0.24, 0.47, 0.34, 0.11)] {
        out = glue(out, if new { p } else { q }, vec3(x, y, z), r, new);
        if new && x > 0.0 {
            out = glue(out, p, vec3(-x, y, z + 0.05), r * 0.9, new);
        }
    }
    for (a, l) in [(vec3(0.20, 0.48, -0.14), 0.15), (vec3(0.56, 0.38, 0.06), 0.17), (vec3(0.40, 0.38, 0.34), 0.13)] {
        out = hook(out, q, a, l);
    }
    out
}

fn belly(p: Vec3, new: bool) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    let d = ell(p, vec3(0.0, 0.0, 0.40), vec3(0.57, 0.52, 0.66));
    let d = blend(d, ell(q, vec3(0.30, -0.24, 0.42), vec3(0.30, 0.24, 0.52)), 0.08);
    let mut out = if new { carnal::cover(p, 1.0, 540, 0.0, carnal::ox_belly) } else { hide(p, d, -0.36) };
    for (x, y, z, r) in [(0.30, 0.43, 0.20, 0.13), (0.34, 0.40, 0.62, 0.14), (0.50, 0.16, 0.40, 0.15)] {
        out = glue(out, if new { p } else { q }, vec3(x, y, z), r, new);
        if new && x > 0.0 {
            out = glue(out, p, vec3(-x, y, z + 0.05), r * 0.9, new);
        }
    }
    // ghiandola: un bulbo acceso stretto in un anello di tendine, da cui la colla cola lungo la schiena
    for k in 0..6 {
        let a = k as f32 * TAU / 6.0 + 0.3;
        let to = GLAND + vec3(a.cos() * 0.40, -0.16, a.sin() * 0.36);
        out = add(out, mat::GLUE, cap(p, GLAND + Vec3::Y * 0.02, to, 0.045, 0.028));
    }
    let r = vec2(vec2(p.x - GLAND.x, p.z - GLAND.z).length() - 0.15, (p.y - GLAND.y + 0.01) * 0.8).length() - 0.055;
    out = add(out, mat::SINEW, r);
    let bulb = boil(p, GLAND + Vec3::Y * 0.02, 0.135, 60);
    out = fester(out, mat::HEART, bulb);
    for (a, l) in [(vec3(0.44, 0.34, 0.12), 0.15), (vec3(0.46, 0.33, 0.70), 0.14)] {
        out = hook(out, q, a, l);
    }
    out
}

fn tail(p: Vec3, new: bool) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    let t = (p.z / 1.10).clamp(0.0, 1.0);
    let mid = -0.16 * t * t;
    let r = 0.45 * (1.0 - t).powf(0.55) + 0.05;
    let e = vec2(p.x, (p.y - mid) * 1.18).length() - r;
    let d = (e * 0.85).max(-p.z - 0.30).max(p.z - 1.12);
    let mut out = if new { carnal::cover(p, 1.0, 540, 0.0, carnal::ox_tail) } else { hide(p, d, -0.24 + mid) };
    for (x, y, z, r) in [(0.0, 0.36, 0.26, 0.15), (0.33, 0.12, 0.34, 0.12)] {
        out = glue(out, if new { p } else { q }, vec3(x, y, z), r, new);
        if new && x > 0.0 {
            out = glue(out, p, vec3(-x, y, z + 0.05), r * 0.9, new);
        }
    }
    hook(out, q, vec3(0.20, 0.27, 0.42), 0.12)
}

/// Un ventre di muscolo: da `a` a `b`, grosso `r` in mezzo e tendine ai capi. Dà distanza e materia.
fn thew(p: Vec3, a: Vec3, b: Vec3, r: f32, n: f32) -> (f32, u8) {
    let ab = b - a;
    let long = ab.length();
    let w = ab / long;
    let l = (p - a).dot(w);
    let t = (l / long).clamp(0.0, 1.0);
    let q = p - a - w * l;
    let u = w.any_orthonormal_vector();
    let wave = strands(q.dot(u).atan2(q.dot(w.cross(u))), l * 1.2, n);
    let thick = r * (0.34 + 0.66 * (t * PI).sin().max(0.0).powf(0.75));
    let d = cap(p, a, b, thick, thick) - wave * r * 0.085;
    let pull = ((0.16 - t) * 7.0).max((t - 0.80) * 6.0).clamp(0.0, 1.3);
    (d, meat(d, -wave, pull, mat::MUSCLE))
}
/// Aggiunge un muscolo: resta il solco dove tocca gli altri.
fn flex(out: (u8, f32), (d, m): (f32, u8)) -> (u8, f32) {
    (if d < 0.0 && d < out.1 { m } else { out.0 }, blend(out.1, d, 0.012))
}

/// Come `flex`, ma due muscoli vicini restano divisi da un solco scuro.
fn crease(out: (u8, f32), (d, m): (f32, u8)) -> (u8, f32) {
    let seam = (1.0 - (out.1 - d).abs() / 0.022).clamp(0.0, 1.0);
    let o = if d < out.1 { (if d < 0.0 { m } else { out.0 }, d) } else { out };
    (if seam > 0.5 && o.1 < 0.0 && o.0 != mat::BONE { mat::FLESH } else { o.0 }, o.1 + 0.014 * seam)
}

/// Braccio: da 0 a -UP lungo y, x = verso l'esterno.
fn upper(p: Vec3, new: bool) -> (u8, f32) {
    let pull = |p, a, b, r, n| if new { carnal::thew(p, a, b, r, n) } else { thew(p, a, b, r, n) };
    let flex = |out: (u8, f32), t: (f32, u8)| if new { crease(out, t) } else { flex(out, t) };
    let mut out: (u8, f32) = (mat::AIR, 9.0);
    // spalla, bicipite davanti, due capi del tricipite dietro
    out = flex(out, pull(p, vec3(-0.02, 0.10, 0.0), vec3(0.06, -0.40, 0.0), 0.205, 7.0));
    out = flex(out, pull(p, vec3(0.0, -0.08, -0.07), vec3(0.01, -UP + 0.03, -0.075), 0.150, 5.0));
    out = flex(out, pull(p, vec3(0.03, -0.06, 0.09), vec3(0.03, -UP + 0.04, 0.085), 0.145, 5.0));
    out = flex(out, pull(p, vec3(-0.06, -0.04, 0.04), vec3(-0.04, -UP + 0.05, 0.03), 0.135, 5.0));
    if out.1 < 0.0 && out.0 == mat::AIR {
        out.0 = mat::MUSCLE;
    }
    if cap(p, Vec3::ZERO, vec3(0.0, -UP, 0.0), 0.06, 0.06) < 0.0 {
        out.0 = mat::BONE;
    }
    // gomito nudo: due condili, la gola in mezzo e lo sperone
    let q = vec3(p.x, p.y + UP, p.z.abs());
    out = add(out, mat::BONE, q.distance(vec3(0.015, 0.0, 0.085)) - 0.088);
    out = add(out, mat::BONE, disc(q, vec3(0.01, 0.0, 0.0), Vec3::Z, 0.066, 0.10, 0.02));
    let a = vec3(0.04, -UP + 0.02, 0.0);
    add(out, mat::BONE, horn(p, a, a + vec3(0.17, 0.02, 0.0), a + vec3(0.30, 0.13, 0.0), 0.085))
}

/// Avambraccio smisurato: due ossa che bucano la carne e un pugno con le nocche nude. Poggia in (0, -FORE, 0).
fn fore(p: Vec3, new: bool) -> (u8, f32) {
    let pull = |p, a, b, r, n| if new { carnal::thew(p, a, b, r, n) } else { thew(p, a, b, r, n) };
    let flex = |out: (u8, f32), t: (f32, u8)| if new { crease(out, t) } else { flex(out, t) };
    let mut out: (u8, f32) = (mat::AIR, 9.0);
    // le due ossa, scoperte vicino al polso
    let wrist = -FORE + 0.27;
    for z in [-0.085, 0.085] {
        let bone = cap(p, vec3(0.0, 0.0, z * 0.5), vec3(0.02, wrist, z), 0.058, 0.062);
        out = add(out, mat::BONE, bone);
        out = add(out, mat::BONE, p.distance(vec3(0.045, wrist + 0.02, z * 1.25)) - 0.062);
    }
    // estensori fuori, flessori dentro, e il ventre grosso davanti
    out = flex(out, pull(p, vec3(0.05, 0.03, 0.05), vec3(0.075, -0.52, 0.07), 0.165, 6.0));
    out = flex(out, pull(p, vec3(0.03, 0.02, -0.07), vec3(0.055, -0.50, -0.085), 0.170, 6.0));
    out = flex(out, pull(p, vec3(-0.05, 0.02, 0.0), vec3(-0.060, -0.58, 0.0), 0.175, 6.0));
    // tendini tesi dal muscolo alle nocche
    for k in 0..4 {
        let z = k as f32 - 1.5;
        let cord = cap(p, vec3(0.085, -0.40, z * 0.045), vec3(0.120, -FORE + 0.20, z * 0.108), 0.022, 0.019);
        out = add(out, mat::SINEW, cord);
    }
    // palmo
    let palm = ell(p, vec3(0.005, -FORE + 0.25, 0.0), vec3(0.125, 0.125, 0.215));
    out = flex(out, (palm, if palm < -0.05 { mat::FLESH } else { mat::MUSCLE }));
    // quattro dita chiuse: cammina sulle nocche
    for k in 0..4 {
        let s = k as f32 - 1.5;
        let z = s * 0.118;
        let low = -FORE + 0.066 + s.abs() * 0.010;
        let (root, knuckle) = (vec3(0.075, -FORE + 0.27, s * 0.095), vec3(0.085, low, z));
        let (mid, tip) = (vec3(-0.075, low + 0.004, z), vec3(-0.105, low + 0.115, z * 0.96));
        out = add(out, mat::MUSCLE, cap(p, root, knuckle, 0.052, 0.050));
        out = add(out, mat::SINEW, cap(p, knuckle, mid, 0.050, 0.043));
        out = add(out, mat::MUSCLE, cap(p, mid, tip, 0.043, 0.036));
        // la placca della nocca, con la cresta, e quella del dito
        out = add(out, mat::BONE, ell(p, knuckle + vec3(0.022, 0.012, 0.0), vec3(0.070, 0.074, 0.050)));
        out = add(out, mat::BONE, ell(p, vec3(0.0, low - 0.020, z), vec3(0.050, 0.044, 0.044)));
        out = add(out, mat::BONE, horn(p, tip, tip + vec3(0.02, 0.06, 0.0), tip + vec3(0.075, 0.085, 0.0), 0.034));
    }
    // pollice
    let (a, b, c) =
        (vec3(-0.02, -FORE + 0.33, -0.17), vec3(-0.05, -FORE + 0.19, -0.255), vec3(-0.10, -FORE + 0.085, -0.205));
    out = add(out, mat::MUSCLE, cap(p, a, b, 0.060, 0.050));
    out = add(out, mat::BONE, p.distance(b) - 0.053);
    out = add(out, mat::BONE, horn(p, b, b.lerp(c, 0.6) - Vec3::Z * 0.03, c, 0.046));
    if out.1 < 0.0 && out.0 == mat::AIR {
        out.0 = mat::MUSCLE;
    }
    // schegge d'osso sul dorso
    for (y, l) in [(-0.22, 0.17), (-0.38, 0.13)] {
        let a = vec3(0.17, y, 0.05);
        out = add(out, mat::BONE, horn(p, a, a + vec3(l * 0.7, 0.03, 0.0), a + vec3(l, l * 0.8, 0.0), 0.040));
    }
    out
}

pub(super) fn shapes() -> &'static [Grid; 5] {
    static MODEL: OnceLock<[Grid; 5]> = OnceLock::new();
    MODEL.get_or_init(|| {
        let jobs: [(Vec3, Vec3, fn(Vec3, bool) -> (u8, f32)); 5] = [
            (vec3(-0.84, -0.60, -0.96), vec3(0.84, 0.76, 0.72), chest),
            (vec3(-0.76, -0.60, -0.36), vec3(0.76, 0.76, 1.12), belly),
            (vec3(-0.56, -0.56, -0.32), vec3(0.56, 0.52, 1.16), tail),
            (vec3(-0.32, -0.92, -0.32), vec3(0.44, 0.28, 0.32), |p, new| if new { carnal::cover(p, 0.8, 560, 0.0, |p| upper(p, true)) } else { upper(p, false) }),
            (vec3(-0.40, -0.92, -0.40), vec3(0.44, 0.24, 0.40), |p, new| if new { carnal::cover(p, 0.8, 580, 0.0, |p| fore(p, true)) } else { fore(p, false) }),
        ];
        std::thread::scope(|s| {
            jobs.map(|(lo, hi, f)| {
                s.spawn(move || {
                    let new = |p| {
                        let (m, d) = f(p, true);
                        (m, if m == mat::BONE { d + carnal::chipped(p) } else { d })
                    };
                    Grid::creature((lo, hi, VOX), 3, |p| f(p, false), new)
                })
            })
            .map(|j| j.join().unwrap())
        })
    })
}
fn shape(b: Bit) -> &'static Grid {
    &shapes()[match b {
        Bit::Chest => 0,
        Bit::Belly => 1,
        Bit::Tail => 2,
        Bit::Up(_) => 3,
        Bit::Fore(_) => 4,
    }]
}

// ---------------------------------------------------------------------- stato

struct Piece {
    body: Body,
    rows0: Vec<usize>,
    /// Com'era la griglia l'ultima volta che ho guardato cosa si stacca.
    seen: u32,
}
/// Un pezzo di corazza: roba trovata, con la sua materia.
pub struct Slab {
    pub body: Body,
    /// Posa rispetto al pezzo di corpo che lo porta.
    set: Pose,
    base: usize,
    main: u8,
    /// Quanto tiene la colla, 1..0.
    pub grip: f32,
    /// Traballa quando lo si colpisce: rotazione e velocità.
    shake: Vec3,
    shake_v: Vec3,
}

/// Roba da raccogliere.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Loot {
    /// Un pezzo a terra.
    Chunk(u32),
    /// Un pezzo da strappare a questa struttura.
    Prop(u32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Fermo, solo in modalità bersaglio.
    Idle,
    Walk,
    /// Allunga un braccio verso la roba.
    Reach(usize),
    /// Se la sbatte addosso.
    Slap(usize),
    Slam {
        hit: bool,
        wall: bool,
    },
    /// Pianta le nocche due volte: sta avvertendo chi si avvicina.
    Warn,
    /// Si strappa un pezzo di dosso con questo braccio e lo scaglia.
    Hurl(usize),
    /// Accasciato: ha perso di colpo la corazza, o un braccio.
    Slump(f32),
}

#[derive(Clone, Copy, Default)]
struct Hand {
    at: Vec3,
    from: Vec3,
    up: bool,
    step: Step,
}

pub struct Hoarder {
    bits: [Option<Piece>; 7],
    slabs: [Option<Slab>; SPOTS],
    /// Pezzo in mano: braccio, posto a cui è destinato, posa in cui stava.
    held: Option<(usize, usize, Pose, Slab)>,
    hands: [Hand; 2],
    /// Dove gli fa male, braccio per braccio, e quante cose ha già fatto.
    ache: Ache<2>,
    nth: u32,
    pub pos: Vec3,
    pub yaw: f32,
    /// Verso di ventre e coda: seguono il petto in ritardo.
    trail: [f32; 2],
    pub vel: Vec3,
    /// Quanto sporco ha sotto, 0..1: vedi `nest::FED`.
    pub fed: f32,
    kb: Vec3,
    y: f32,
    y_v: f32,
    tilt: Vec2,
    tilt_v: Vec2,
    /// Petto, ventre e coda scartano ognuno per conto suo, e ognuno si tira dietro il vicino.
    give: [super::Give; 3],
    phase: f32,
    pub act: Act,
    pub t: f32,
    cool: f32,
    pub mode: Mode,
    /// Cerca roba invece di venire avanti.
    pub seeking: bool,
    /// Cosa sta andando a prendere, dove, e da quanto ci prova.
    pub loot: Option<(Loot, Vec3)>,
    chase: f32,
    /// Quanto le è arrivato vicino, e da quanto non fa progressi.
    stuck: (f32, f32),
    /// Roba che non è riuscito a prendere, e per quanto la ignora.
    spurned: Vec<(Loot, f32)>,
    /// Deve ancora annunciare che non trova niente.
    told: bool,
    /// Braccio che in questo passo chiude la presa.
    grab: bool,
    detour: (f32, f32),
    pub pool: f32,
    heart0: usize,
    pub alive: bool,
    pub burning: bool,
    seed: f32,
    /// Un numero solo suo, che non cambia perdendo pezzi.
    pub id: u32,
    /// Secondi che gli restano da statua di sale.
    pub still: f32,
    pub mind: super::mind::Mind,
    /// Secondi prima di poter scagliare un altro pezzo, e il pezzo che parte in questo passo.
    sling: f32,
    thrown: Option<Body>,
}

impl Hoarder {
    /// Ciò che ha sotto i piedi si è spostato: si sposta anche lui, con tutto quello che porta.
    pub fn ferry(&mut self, d: &Pose, yaw: f32) {
        self.pos = d.transform_point(self.pos);
        self.yaw += yaw;
        self.trail.iter_mut().for_each(|t| *t += yaw);
        for h in &mut self.hands {
            (h.at, h.from) = (d.transform_point(h.at), d.transform_point(h.from));
        }
        self.bits.iter_mut().flatten().for_each(|b| b.body.pose = *d * b.body.pose);
        self.slabs.iter_mut().flatten().for_each(|s| s.body.pose = *d * s.body.pose);
        if let Some(h) = &mut self.held {
            (h.2, h.3.body.pose) = (*d * h.2, *d * h.3.body.pose);
        }
        if let Some(l) = &mut self.loot {
            l.1 = d.transform_point(l.1);
        }
        self.mind.ferry(d);
    }
    pub fn new(pos: Vec3, yaw: f32, mode: Mode, ids: &mut u32, rng: &mut Rng) -> Hoarder {
        let bits = BITS.map(|b| {
            *ids += 1;
            let grid = shape(b).clone();
            Some(Piece { rows0: rows(&grid), seen: 1, body: Body::new(*ids, grid, Pose::identity()) })
        });
        let mut h = Hoarder {
            heart0: shape(Bit::Belly).count_of(|m, _| m == mat::HEART),
            bits,
            slabs: Default::default(),
            held: None,
            hands: Default::default(),
            ache: Ache::default(),
            nth: 0,
            pos,
            yaw,
            trail: [yaw; 2],
            vel: Vec3::ZERO,
            fed: 0.0,
            kb: Vec3::ZERO,
            y: TALL,
            y_v: 0.0,
            tilt: Vec2::ZERO,
            tilt_v: Vec2::ZERO,
            give: [super::Give::default(); 3],
            phase: rng.f(),
            act: Act::Idle,
            t: 0.0,
            cool: 1.0,
            mode,
            seeking: true,
            loot: None,
            chase: 0.0,
            stuck: (f32::MAX, 0.0),
            spurned: vec![],
            told: false,
            grab: false,
            detour: (1.0, 0.0),
            pool: 1.0,
            alive: true,
            burning: false,
            seed: rng.f() * 50.0,
            id: *ids,
            still: 0.0,
            mind: Default::default(),
            sling: 2.0,
            thrown: None,
        };
        for k in 0..2 {
            let at = h.stand(k);
            h.hands[k] = Hand { at, from: at, ..Default::default() };
        }
        h.place();
        h.bodies_mut().for_each(|b| b.prev = b.pose);
        h
    }

    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        let held = self.held.iter().map(|h| &h.3.body);
        self.bits.iter().flatten().map(|b| &b.body).chain(self.slabs.iter().flatten().map(|s| &s.body)).chain(held)
    }
    pub fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        let held = self.held.iter_mut().map(|h| &mut h.3.body);
        let slabs = self.slabs.iter_mut().flatten().map(|s| &mut s.body);
        self.bits.iter_mut().flatten().map(|b| &mut b.body).chain(slabs).chain(held)
    }
    pub fn part(&self, b: Bit) -> Option<&Body> {
        self.bits[b.id()].as_ref().map(|p| &p.body)
    }
    pub fn slab(&self, k: usize) -> Option<&Slab> {
        self.slabs[k].as_ref()
    }
    /// Quanti pezzi ha addosso.
    pub fn load(&self) -> usize {
        self.slabs.iter().flatten().count()
    }
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * self.y
    }
    pub fn forward(&self) -> Vec3 {
        vec3(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }
    pub fn has_arm(&self, k: usize) -> bool {
        self.bits[Bit::Fore(k).id()].is_some()
    }
    pub fn arms(&self) -> usize {
        self.has_arm(0) as usize + self.has_arm(1) as usize
    }
    /// Cerchi a terra che lo occupano: dove, e quanto larghi.
    pub fn girth(&self) -> [(Vec3, f32); 3] {
        let more = 0.25 * self.load() as f32 / SPOTS as f32;
        let at = |b: Bit, z: f32| self.part(b).map_or(self.pos, |b| flat(b.pose.transform_point(Vec3::Z * z)));
        [(self.pos, 0.85 + more), (at(Bit::Belly, 0.4), 0.80 + more), (at(Bit::Tail, 0.5), 0.55 + more)]
    }
    fn set(&mut self, a: Act) {
        self.act = a;
        self.t = 0.0;
        self.nth += 1;
    }
    /// Avverte, se non ha altro per le mani.
    pub fn warn(&mut self) -> bool {
        let ok = self.act == Act::Walk && self.arms() == 2;
        if ok {
            self.set(Act::Warn);
        }
        ok
    }
    fn say(&self, out: &mut Out, s: &str) {
        out.ev.push(Ev::Note(s.into()));
    }
    fn stand(&self, k: usize) -> Vec3 {
        self.pos + Quat::from_rotation_y(self.yaw) * rest(k)
    }

    // ------------------------------------------------------------------ danni

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Hit, Vec3, u8)> {
        let c = self.center() - self.forward() * 0.6 - o;
        if (c - d * c.dot(d).max(0.0)).length() > 3.2 {
            return None;
        }
        let mut best: Option<(f32, Hit, Vec3, u8)> = None;
        let slabs = (0..SPOTS).filter_map(|k| self.slabs[k].as_ref().map(|s| (Hit::Slab(k), &s.body)));
        let flesh = BITS.into_iter().filter_map(|b| self.part(b).map(|p| (Hit::Flesh(b), p)));
        for (hit, b) in slabs.chain(flesh) {
            if let Some(h) = super::voxel::raycast_world(&b.grid, &b.pose, o, d, best.map_or(max, |b| b.0)) {
                best = Some((h.t, hit, b.pose.rotation * h.normal, b.grid.get(h.cell)));
            }
        }
        best
    }

    pub fn damage(&mut self, hit: Hit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        self.mind.stung = true;
        if !self.alive {
            return;
        }
        let shot = &super::nest::dulled(shot, self.fed);
        let f = shot.force.powf(0.6);
        // più è carico meno si muove; di posto non si sposta mai: la botta la assorbe la carne
        let light = 1.0 - 0.6 * self.load() as f32 / SPOTS as f32;
        let t = Quat::from_rotation_y(-self.yaw) * (at - self.center()).cross(dir * f);
        self.tilt_v += vec2(t.z, t.x) * 0.9 * light;
        let on = match hit {
            Hit::Flesh(b) => b,
            Hit::Slab(k) => spot(k).on,
        };
        let k = match on {
            Bit::Belly => 1,
            Bit::Tail => 2,
            _ => 0,
        };
        self.give[k].vel += dir * f * 1.1 * light;
        // sotto la corazza l'onda arriva smorzata
        let soft = if matches!(hit, Hit::Flesh(_)) { 1.7 } else { 0.8 };
        if let Some(b) = self.part(on).filter(|_| shot.heat == 0.0) {
            out.ev.push(Ev::Dent { body: b.id, at, dir, deep: super::dent(shot.force) * soft });
        }
        match hit {
            Hit::Slab(k) => self.chip(k, at, dir, shot, rng, out),
            Hit::Flesh(b) => self.wound(b, at, dir, shot, rng, out),
        }
    }

    /// Un colpo sulla corazza: il pezzo si rompe secondo la sua materia, e la colla che lo tiene si stanca.
    fn chip(&mut self, k: usize, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        let vel = self.vel;
        let Some(s) = &mut self.slabs[k] else { return };
        let pose = s.body.pose;
        let g = &mut s.body.grid;
        let kind = matter::of(s.main).kind;
        let local = pose.inverse_transform_point(at + dir * shot.radius * 0.4);
        if shot.heat > 0.0 {
            g.warm(local, shot.radius * 3.0, shot.heat);
        }
        let gone = g.strike(local, pose.rotation.inverse() * dir * shot.force, shot.radius, shot.power, shot.pierce);
        let mut dust: Vec<(Vec3, u8)> = gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect();
        let mut off =
            if shot.crack > 0.0 { g.cracks(local, shot.crack * 0.7, shot.power, shot.pierce) } else { vec![] };
        // un blocco solo che è tutto il pezzo non si stacca: si crepa finché non cede la colla
        off.retain(|c| c.len() * 10 < g.count * 9);
        let mut loose: Vec<Grid> = off.iter().map(|c| g.extract(c)).collect();
        loose
            .extend(g.components().iter().skip(1).map(|c| c.to_vec()).collect::<Vec<_>>().iter().map(|c| g.extract(c)));
        let size = g.size;
        for l in loose {
            if l.count < min_cells(size, kind) {
                dust.extend(l.solid().map(|i| (pose.transform_point(l.center(l.cell_of(i))), l.cells[i])));
            } else {
                let ang = vec3(rng.s(), rng.s(), rng.s()) * 5.0;
                let vel = vel + dir * (1.0 + shot.force * 0.3) + vec3(rng.s(), 1.0 + rng.f(), rng.s());
                out.groups.push(Group { items: vec![(l, pose)], links: vec![], vel, ang });
            }
        }
        out.ev.push(Ev::Voxels { cells: dust, size, dir, force: shot.force.max(1.0) });
        s.grip -= if shot.heat > 0.0 && shot.force < 1.0 { 0.030 } else { 0.038 * shot.force.powf(1.4) };
        s.shake_v += (at - pose.translation).cross(dir) * shot.force.powf(0.6) * 14.0;
        self.check_slab(k, dir, shot.force, rng, out);
        self.stripped(out);
    }

    /// Un miracolo lo prende: gli strappa un pezzo di corazza e un po' di vita.
    pub fn smite(&mut self, by: f32, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        self.mind.stung = true;
        if !self.alive {
            return;
        }
        // da statua si spacca di più
        self.pool -= if self.still > 0.0 { by * 2.0 } else { by };
        let near = (0..SPOTS).filter(|k| self.slabs[*k].is_some()).nth((rng.f() * self.load() as f32) as usize);
        if let Some(k) = near.filter(|_| force > 3.0) {
            self.drop_slab(k, dir * 2.0, rng, out);
        }
        self.shed(dir, force, rng, out);
        if self.alive {
            self.stripped(out);
        }
    }
    /// Troppo grosso per restarci a lungo, ma si ferma.
    pub fn petrify(&mut self, secs: f32) {
        self.still = self.still.max(secs * 0.6);
        self.bodies_mut().for_each(|b| b.salt = true);
    }
    pub fn light(&mut self) {
        if let Some(p) = &mut self.bits[0] {
            p.body.grid.warm(vec3(0.0, 0.2, 0.0), 0.5, 4.0);
        }
    }

    /// Spinto, ma pesa.
    pub fn shove(&mut self, v: Vec3) {
        self.kb += flat(v) * (1.0 - 0.75 * self.load() as f32 / SPOTS as f32);
    }

    /// Un pezzo di corazza scardinato dalla carica.
    pub fn wrench(&mut self, k: usize, pull: Vec3, rng: &mut Rng, out: &mut Out) {
        self.drop_slab(k, pull, rng, out);
        self.stripped(out);
    }

    fn check_slab(&mut self, k: usize, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if self.slabs[k].as_ref().is_some_and(|s| s.grip <= 0.0 || s.body.grid.count * 100 < s.base * 38) {
            self.drop_slab(k, dir * (1.0 + force * 0.4), rng, out);
        }
    }

    /// Un pezzo si scolla e cade, con quello che ci stava sopra.
    fn drop_slab(&mut self, k: usize, push: Vec3, rng: &mut Rng, out: &mut Out) {
        let Some(s) = self.slabs[k].take() else { return };
        let away = s.body.pose.translation - self.center();
        let at = s.body.pose.translation;
        // fili di colla che si strappano
        let cells = (0..10).map(|_| (at + vec3(rng.s(), rng.s(), rng.s()) * 0.2, mat::GLUE)).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.035, dir: away.normalize_or(Vec3::Y), force: 1.5 });
        out.ev.push(Ev::Sound(knock(s.main, true), at, 0.8));
        out.ev.push(Ev::Sound(Snd::Flesh, at, 0.6));
        out.ev.push(Ev::Severed(at));
        shed(s.body, self.vel + away.normalize_or(Vec3::Y) * 1.6 + push + Vec3::Y * 1.2, rng, out);
        for j in 0..SPOTS {
            if spot(j).over == Some(k) {
                self.drop_slab(j, push * 0.6, rng, out);
            }
        }
    }

    /// Resta con troppo poco addosso: si accascia, poi scappa a rifornirsi.
    fn stripped(&mut self, out: &mut Out) {
        if !self.seeking && self.load() <= BARE && self.alive && self.arms() > 0 {
            self.seeking = true;
            self.told = false;
            self.loot = None;
            self.chase = 0.0;
            self.say(out, "Stripped: it runs off to find more junk");
            out.ev.push(Ev::Sound(Snd::Groan, self.pos, 0.9));
            if self.mode == Mode::Fight {
                self.set(Act::Slump(0.65));
            }
        }
    }

    fn wound(&mut self, bit: Bit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        let c = at + dir * shot.radius * 0.45;
        for b in BITS {
            let Some(p) = &mut self.bits[b.id()] else { continue };
            let pose = p.body.pose;
            let local = pose.inverse_transform_point(c);
            if shot.heat > 0.0 {
                p.body.grid.warm(local, shot.radius * 3.0, shot.heat);
            }
            let d = pose.rotation.inverse() * dir;
            // la ghiandola è soda: anche un colpo pieno ne porta via solo un pezzo
            let gland = b == Bit::Belly && local.distance(GLAND) < 0.30;
            let radius = shot.radius.min(if gland { 0.13 } else { 0.26 });
            let gone = p.body.grid.strike(local, d, radius, shot.power, shot.pierce);
            if gone.is_empty() {
                continue;
            }
            self.pool -= gone.len() as f32 * WEAR;
            out.ev.push(Ev::Voxels {
                cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: VOX,
                dir,
                force: shot.force,
            });
        }
        self.pool -= shot.force * 0.004;
        if let Bit::Up(k) | Bit::Fore(k) = bit {
            self.hands[k].at += flat(dir) * 0.08 * shot.force.powf(0.6);
            self.ache.hurt(k, 0.16 * shot.force.powf(0.6));
        }
        let local = Quat::from_rotation_y(-self.yaw) * (at - self.center());
        self.ache.body(vec2(local.x, -local.z), 0.10 * shot.force.powf(0.6));
        self.shed(dir, shot.force, rng, out);
    }

    /// Cosa si è staccato dalla carne.
    fn shed(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        let vel = self.vel * 0.7 + dir * (1.0 + force * 0.4) + Vec3::Y * (1.4 + force * 0.2);
        let arms = self.arms();
        let mut lost = [false; 2];
        for b in BITS {
            let Some(p) = &mut self.bits[b.id()] else { continue };
            if p.body.grid.rev == p.seen {
                continue;
            }
            let g = &mut p.body.grid;
            let pose = p.body.pose;
            let limb = matches!(b, Bit::Up(_) | Bit::Fore(_));
            if limb {
                // una fetta assottigliata cede, e porta via tutto ciò che sta sotto
                let now = rows(g);
                for y in 1..now.len() - 1 {
                    if now[y] > 0 && now[y] * 100 < p.rows0[y] * 42 {
                        let cells: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y == y as i32).collect();
                        cells.into_iter().for_each(|i| _ = g.remove(i));
                    }
                }
            }
            let near = |cs: &[usize]| cs.iter().filter(|&&i| g.center(g.cell_of(i)).length() < 0.24).count();
            let comps = g.components();
            let main = if b == Bit::Chest || b == Bit::Belly {
                (!comps.is_empty()).then_some(0)
            } else {
                (0..comps.len()).map(|i| (near(&comps[i]), i)).max().filter(|(n, _)| *n >= 12).map(|(_, i)| i)
            };
            for (i, cells) in comps.iter().enumerate() {
                if Some(i) == main {
                    continue;
                }
                let ang = vec3(rng.s(), rng.s(), rng.s()) * (3.0 + force);
                let l = g.extract(cells);
                if l.count > 20 {
                    out.groups.push(Group { items: vec![(l, pose)], links: vec![], vel, ang });
                }
            }
            p.seen = p.body.grid.rev;
            let g = &p.body.grid;
            let cut = g.count * 100 < shape(b).count * 45;
            match b {
                Bit::Up(k) | Bit::Fore(k) if main.is_none() || cut => lost[k] = true,
                _ => {}
            }
        }
        for k in (0..2).filter(|k| lost[*k]) {
            self.lose_arm(k, vel, rng, out);
        }
        if let Some(b) = &self.bits[1] {
            if b.body.grid.count_of(|m, _| m == mat::HEART) + KNOT < self.heart0 {
                self.say(out, "Gland burst: the glue holds nothing now");
                self.die(true, rng, out);
                return;
            }
        }
        if self.pool <= 0.0 {
            self.say(out, "Hoarder down: only a pile of junk left");
            self.die(false, rng, out);
            return;
        }
        if self.arms() < arms {
            out.ev.push(Ev::Severed(self.center()));
            out.ev.push(Ev::Sound(Snd::Crack, self.center(), 1.0));
            self.say(
                out,
                if self.arms() == 1 {
                    "Arm torn off: it gathers with the one it has left"
                } else {
                    "No arms, nothing to gather with: it crawls at you"
                },
            );
            self.pool -= 0.10;
            if self.mode == Mode::Fight {
                self.set(Act::Slump(0.8));
            }
        }
    }

    fn lose_arm(&mut self, k: usize, vel: Vec3, rng: &mut Rng, out: &mut Out) {
        if self.held.as_ref().is_some_and(|h| h.0 == k) {
            let (.., s) = self.held.take().unwrap();
            shed(s.body, vel, rng, out);
        }
        for j in 0..SPOTS {
            if matches!(spot(j).on, Bit::Up(i) | Bit::Fore(i) if i == k) {
                self.drop_slab(j, Vec3::ZERO, rng, out);
            }
        }
        // l'avambraccio va sempre; il braccio solo se è rotto lui
        let up = Bit::Up(k).id();
        let whole = |p: &Piece| p.body.grid.count * 100 > shape(Bit::Up(k)).count * 60;
        let mut g = Group { items: vec![], links: vec![], vel, ang: vec3(rng.s(), rng.s(), rng.s()) * 5.0 };
        if !self.bits[up].as_ref().is_some_and(whole) {
            if let Some(p) = self.bits[up].take().filter(|p| p.body.grid.count > 20) {
                g.items.push((p.body.grid, p.body.pose));
            }
        }
        if let Some(p) = self.bits[Bit::Fore(k).id()].take().filter(|p| p.body.grid.count > 20) {
            g.items.push((p.body.grid, p.body.pose));
            if g.items.len() == 2 {
                g.links.push((0, 1, vec3(0.0, -UP, 0.0), Vec3::ZERO));
            }
        }
        if !g.items.is_empty() {
            out.groups.push(g);
        }
    }

    /// `burst`: la ghiandola scoppia e la roba vola via; se no gli frana addosso.
    fn die(&mut self, burst: bool, rng: &mut Rng, out: &mut Out) {
        self.alive = false;
        let c = self.center();
        out.ev.push(Ev::Died(c, burst));
        out.ev.push(Ev::Sound(if burst { Snd::Splat } else { Snd::Groan }, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Crumble, c, 0.9));
        out.ev.push(Ev::Dust(flat(c), 7.0));
        if let Some((.., s)) = self.held.take() {
            shed(s.body, self.vel, rng, out);
        }
        for k in 0..SPOTS {
            let Some(s) = self.slabs[k].take() else { continue };
            let away = (s.body.pose.translation - c).normalize_or(Vec3::Y);
            shed(s.body, if burst { away * (3.5 + 2.0 * rng.f()) + Vec3::Y * 2.0 } else { away * 0.8 }, rng, out);
        }
        if burst {
            if let Some(b) = &mut self.bits[1] {
                let pose = b.body.pose;
                let gone = b.body.grid.carve(GLAND, 0.42, 3.0);
                out.ev.push(Ev::Burst(pose.transform_point(GLAND)));
                let cells = gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect();
                out.ev.push(Ev::Voxels { cells, size: VOX, dir: Vec3::Y, force: 7.0 });
            }
        }
        let ang = Quat::from_rotation_y(self.yaw) * vec3(-0.6, 0.0, rng.s());
        let mut g = Group { items: vec![], links: vec![], vel: self.vel + Vec3::Y * 0.6, ang };
        let mut at = [None; 7];
        for b in BITS {
            let Some(mut p) = self.bits[b.id()].take() else { continue };
            let all = p.body.grid.components();
            all.iter().skip(1).flatten().for_each(|&i| _ = p.body.grid.remove(i));
            let root = match b {
                Bit::Chest => None,
                Bit::Belly | Bit::Up(_) => at[0],
                Bit::Tail => at[1],
                Bit::Fore(k) => at[Bit::Up(k).id()],
            };
            let joint = match b {
                Bit::Belly => WAIST,
                Bit::Tail => RUMP,
                Bit::Up(k) => shoulder(k),
                _ => vec3(0.0, -UP, 0.0),
            };
            g.items.push((p.body.grid, p.body.pose));
            let me = g.items.len() - 1;
            if let Some(r) = root {
                g.links.push((r, me, joint, Vec3::ZERO));
            }
            at[b.id()] = Some(me);
        }
        out.groups.push(g);
    }

    /// Fuoco: il legno brucia per conto suo, e intanto la colla si scioglie. Restituisce chi brucia e dove.
    pub fn blaze(&mut self, dt: f32, rng: &mut Rng, out: &mut Out) -> Vec<(u32, Vec<Vec3>)> {
        let (mut hot, mut embers) = (vec![], 0);
        for b in BITS {
            let Some(p) = &mut self.bits[b.id()] else { continue };
            if !p.body.grid.burning() {
                continue;
            }
            embers += p.body.grid.embers();
            let was = p.body.grid.count;
            let (at, _) = p.body.grid.burn(dt, 0.25);
            self.pool -= (was - p.body.grid.count) as f32 * WEAR;
            let pose = p.body.pose;
            hot.push((p.body.id, at.iter().take(2).map(|p| pose.transform_point(*p)).collect()));
        }
        if embers > 80 && !self.burning && self.alive {
            self.burning = true;
            self.say(out, "Hoarder on fire: the glue is melting");
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.7));
        }
        self.burning &= embers > 0;
        for k in 0..SPOTS {
            let Some(s) = &mut self.slabs[k] else { continue };
            if s.body.grid.burning() {
                let (at, _) = s.body.grid.burn(dt, 1.0);
                let pose = s.body.pose;
                hot.push((s.body.id, at.iter().take(3).map(|p| pose.transform_point(*p)).collect()));
                s.grip -= dt * 0.16;
            }
            if self.burning {
                s.grip -= dt * 0.10;
            }
            self.check_slab(k, Vec3::ZERO, 0.0, rng, out);
        }
        if self.burning {
            self.pool -= dt * 0.05;
            self.shed(Vec3::NEG_Y, 0.5, rng, out);
        }
        self.stripped(out);
        hot
    }

    /// Un'esplosione vicina: scolla i pezzi, i più esposti per primi.
    fn jolt(&mut self, at: Vec3, rng: &mut Rng, out: &mut Out) {
        // chi sta sotto è riparato da chi sta sopra
        let safe: Vec<bool> =
            (0..SPOTS).map(|k| (0..SPOTS).any(|j| spot(j).over == Some(k) && self.slabs[j].is_some())).collect();
        for k in 0..SPOTS {
            let Some(s) = &mut self.slabs[k] else { continue };
            let d = s.body.pose.translation - at;
            let l = d.length();
            if l < 2.4 {
                s.grip -= if safe[k] { 0.3 } else { 0.9 } * (1.0 - l / 2.4);
                s.shake_v += d.cross(Vec3::Y) * 6.0 / (0.4 + l);
                self.check_slab(k, d.normalize_or(Vec3::Y), 5.0, rng, out);
            }
        }
        self.stripped(out);
    }

    // ---------------------------------------------------------------- corazza

    /// Primo posto libero per un pezzo lungo `long`.
    fn room(&self, long: f32) -> Option<usize> {
        (0..SPOTS).find(|&k| {
            let s = spot(k);
            let under = s.over.is_none_or(|j| self.slabs[j].is_some());
            self.slabs[k].is_none() && self.bits[s.on.id()].is_some() && under && long <= s.long
        })
    }

    /// Un pezzo appena preso passa nella mano; se non sa dove metterlo lo lascia lì.
    fn take(&mut self, arm: usize, body: Body, rng: &mut Rng) -> Result<(), Body> {
        let g = &body.grid;
        let ext = g.dims.as_vec3() * g.size;
        let Some(k) = self.room(ext.max_element()) else { return Err(body) };
        // di piatto: il lato più sottile verso l'esterno, il più lungo lungo il corpo
        let thin = ext.min_position();
        let long = ext.max_position();
        let long = if long == thin { (thin + 1) % 3 } else { long };
        let (ea, eb) = (Vec3::AXES[thin], Vec3::AXES[long]);
        let sp = spot(k);
        let grain = if matches!(sp.on, Bit::Up(_) | Bit::Fore(_)) { Vec3::Y } else { Vec3::Z };
        let t = (grain - sp.out * grain.dot(sp.out)).normalize_or(sp.out.any_orthonormal_vector());
        let t = Quat::from_axis_angle(sp.out, rng.s() * 0.6) * t;
        let to = Mat3::from_cols(sp.out, t, sp.out.cross(t));
        let from = Mat3::from_cols(ea, eb, ea.cross(eb));
        let lean = Quat::from_axis_angle(t, rng.s() * 0.16);
        let rot = lean * Quat::from_mat3(&(to * from.transpose()));
        let mid = g.origin + ext * 0.5;
        let set = Pose::from_parts(sp.at + sp.out * (ext[thin] * 0.36 - 0.02) - rot * mid, rot);
        let slab = Slab { set, base: g.count, main: g.main(), grip: 1.0, shake: Vec3::ZERO, shake_v: Vec3::ZERO, body };
        self.held = Some((arm, k, slab.body.pose, slab));
        self.set(Act::Slap(arm));
        Ok(())
    }

    // ------------------------------------------------------ mente e movimento

    /// `goal`: dove va di suo; è chi gioca quando ce l'ha con lui, se no un posto qualunque vicino a casa.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        player: Vec3,
        home: Vec3,
        clear: bool,
        walls: &dyn WallProbe,
        rng: &mut Rng,
        out: &mut Out,
    ) {
        if !self.alive {
            return;
        }
        let angry = self.mind.mood == super::mind::Mood::Hunt;
        self.sling -= dt;
        self.bodies_mut().for_each(|b| b.prev = b.pose);
        if self.still > 0.0 {
            self.still -= dt;
            if self.still <= 0.0 {
                self.bodies_mut().for_each(|b| b.salt = false);
            }
            return;
        }
        self.t += dt;
        self.cool -= dt;
        self.detour.1 -= dt;
        self.grab = false;
        for s in &mut self.spurned {
            s.1 -= dt;
        }
        self.spurned.retain(|s| s.1 > 0.0);

        let to = flat(player - self.pos);
        let dist = to.length();
        let full = self.load() as f32 / SPOTS as f32;
        let bare = self.load() <= BARE;
        let arms = self.arms();
        if self.seeking && (self.load() >= ENOUGH || arms == 0) {
            self.seeking = false;
            self.loot = None;
            if arms > 0 {
                if angry {
                    self.say(out, "Armoured Hoarder: here it comes");
                    out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.9));
                }
            }
        }
        // a corto di roba torna alla regola della Carne: avanti lo stesso
        let hunt = !self.seeking || self.loot.is_none();
        if angry && self.seeking && self.loot.is_none() && !self.told && self.chase > 0.0 && self.act == Act::Walk {
            self.told = true;
            self.say(out, "Nothing to gather: the Hoarder comes as it is");
        }
        let fwd = self.forward();
        let mut pace = 3.6 - 2.0 * full.powf(0.8);
        if self.seeking && bare && !hunt {
            pace *= 1.25; // paura
        }
        if self.burning {
            pace *= 1.15;
        }
        if !angry {
            pace *= if self.loot.is_some() { 0.75 } else { 0.5 };
        }
        pace *= [0.34, 0.72, 1.0][arms] * (1.0 + super::nest::FED.0 * self.fed);
        let mut turn = 3.0 - 1.5 * full;
        let goal = match self.loot {
            Some((_, at)) => flat(at - self.pos),
            None if angry => to,
            None => flat(home - self.pos),
        };
        let mut near = if self.loot.is_some() { 1.30 } else { 1.55 };

        match self.act {
            Act::Idle => {
                pace = 0.0;
                if self.mode == Mode::Fight {
                    self.set(Act::Walk);
                    out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.8));
                }
            }
            Act::Walk if self.mode == Mode::Dummy => self.set(Act::Idle),
            Act::Walk => {
                let face = |v: Vec3| fwd.dot(v.normalize_or(fwd));
                if self.loot.is_some() && goal.length() < 1.75 && face(goal) > 0.55 {
                    // la mano dal lato in cui sta la roba, se c'è
                    let k = (fwd.cross(goal).y < 0.0) as usize;
                    let k = if self.has_arm(k) { k } else { 1 - k };
                    self.set(Act::Reach(k));
                } else if angry
                    && clear
                    && !self.seeking
                    && self.load() >= 7
                    && (8.0..21.0).contains(&dist)
                    && self.sling <= 0.0
                    && face(to) > 0.92
                {
                    // non ti raggiunge: ti tira addosso la sua corazza, e resta più scoperto
                    let k = if rng.f() < 0.5 { 0 } else { 1 };
                    let k = if self.has_arm(k) { k } else { 1 - k };
                    let on = |j: &usize| {
                        self.slabs[*j].is_some()
                            && !(0..SPOTS).any(|i| spot(i).over == Some(*j) && self.slabs[i].is_some())
                    };
                    if let Some(j) = (0..SPOTS).rev().find(on)
                        && let Some(s) = self.slabs[j].take()
                    {
                        out.ev.push(Ev::Sound(Snd::Flesh, s.body.pose.translation, 0.9));
                        out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 1.0));
                        self.held = Some((k, j, s.body.pose, s));
                        self.sling = 6.0 + 3.0 * rng.f();
                        self.set(Act::Hurl(k));
                    }
                } else if angry && dist < 2.5 && self.cool <= 0.0 && face(to) > 0.5 && !(self.seeking && self.t < 0.8) {
                    self.set(Act::Slam { hit: false, wall: false });
                    out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.9));
                }
            }
            Act::Reach(_) => {
                pace *= 0.10;
                if self.loot.is_none() {
                    self.set(Act::Walk);
                } else if self.t >= REACH {
                    self.grab = true;
                }
            }
            Act::Slap(k) => {
                pace *= if hunt { 0.6 } else { 0.35 };
                if self.t >= SLAP {
                    if let Some((_, j, _, s)) = self.held.take() {
                        let at = s.body.pose.translation;
                        out.ev.push(Ev::Sound(knock(s.main, true), at, 0.9));
                        out.ev.push(Ev::Sound(Snd::Flesh, at, 0.7));
                        out.ev.push(Ev::Dust(at, 2.0));
                        self.tilt_v += vec2(side(k) * -1.2, 1.6);
                        self.y_v -= 0.8;
                        self.slabs[j] = Some(s);
                    }
                    self.set(Act::Walk);
                }
            }
            Act::Warn => {
                pace = 0.0;
                for k in [0.55, 1.05] {
                    if self.t >= k && self.t - dt < k {
                        let at = self.pos + fwd * 1.1;
                        self.y_v -= 1.6;
                        out.ev.push(Ev::Thud(at, 4.0));
                        out.ev.push(Ev::Dust(at, 4.0));
                        out.ev.push(Ev::Sound(Snd::Thud, at, 1.0));
                    }
                }
                if self.t > 1.35 {
                    self.set(Act::Walk);
                }
            }
            Act::Hurl(_) => {
                pace *= 0.1;
                if self.t >= HURL {
                    self.thrown = self.held.take().map(|h| h.3.body);
                    self.tilt_v.y -= 2.4;
                    out.ev.push(Ev::Sound(Snd::Whoosh, self.center(), 1.0));
                    self.set(Act::Walk);
                    self.stripped(out);
                }
            }
            Act::Slam { hit, wall } => {
                // tutte e due le braccia in alto, poi giù con tutto il peso
                pace *= if self.t < HEAVE { 0.45 } else { 0.05 };
                turn *= if self.t < HEAVE { 0.8 } else { 0.0 };
                if !hit && self.t > HEAVE + 0.16 {
                    self.act = Act::Slam { hit: true, wall };
                    self.cool = 1.1 + 0.6 * rng.f() + if wall { 0.6 } else { 0.0 };
                    self.y_v -= 2.0;
                    let at = self.pos + fwd * 1.45;
                    let heavy = 0.5 + 0.5 * full;
                    out.ev.push(Ev::Thud(at, 5.0 + 5.0 * full));
                    out.ev.push(Ev::Dust(at, 6.0 + 4.0 * full));
                    out.ev.push(Ev::Sound(Snd::Boom, at, 0.4 + 0.4 * full));
                    if wall {
                        out.smash.push((at + Vec3::Y * 0.7, fwd, 5.0));
                    }
                    if flat(player - at).length() < 1.55 && player.y - self.pos.y < 1.3 {
                        let push = to.normalize_or(fwd);
                        out.hurt.push(((push * 7.0 + Vec3::Y * 3.5) * heavy, 26.0 * heavy * arms as f32 * 0.5));
                    }
                }
                if self.t > HEAVE + 0.72 {
                    self.set(Act::Walk);
                }
            }
            Act::Slump(d) => {
                pace = 0.0;
                turn = 0.0;
                if self.t > d {
                    self.set(if self.mode == Mode::Fight { Act::Walk } else { Act::Idle });
                }
            }
        }
        if angry && arms == 0 && dist < 1.7 && self.cool <= 0.0 && self.act == Act::Walk {
            // senza braccia: panciata
            self.cool = 1.4;
            self.y_v += 2.4;
            self.vel += fwd * 2.5;
            out.hurt.push((fwd * 3.0, 8.0));
        }
        if self.mode == Mode::Dummy {
            pace = 0.0;
        }

        let mut dir = goal.normalize_or(fwd);
        if self.loot.is_none() && (self.mind.aware() || goal.length() < near) && !angry {
            // tiene d'occhio chi si è avvicinato, senza muoversi
            dir = if self.mind.aware() { to.normalize_or(fwd) } else { fwd };
            pace = 0.0;
        }
        if self.detour.1 > 0.0 {
            dir = Quat::from_rotation_y(self.detour.0 * 1.2) * dir;
            near = 0.0;
        }
        if self.mode == Mode::Fight {
            let err = wrap((-dir.x).atan2(-dir.z) - self.yaw);
            self.yaw = wrap(self.yaw + err.clamp(-1.0, 1.0) * turn * dt);
        }
        let fwd = self.forward();
        // a ogni appoggio di nocche il corpo viene tirato avanti di peso
        let beat = 0.62 + 0.76 * (self.phase * TAU).sin().abs();
        let go = if goal.length() < near { 0.0 } else { fwd.dot(dir).clamp(0.12, 1.0) };
        self.vel += (fwd * pace * beat * go - self.vel) * damp(6.0 - 2.5 * full, dt);
        self.kb *= 1.0 - damp(6.0, dt);
        self.pos += (self.vel + self.kb) * dt;
        if let Some((push, _)) = walls.probe(self.pos, 0.78, 0.15, 1.5) {
            self.pos += push;
            let n = flat(push).normalize_or_zero();
            let into = -self.vel.dot(n);
            if into > 0.0 {
                self.vel += n * into;
                if into > 0.25 && self.act == Act::Walk && goal.length() > 1.8 {
                    if angry && hunt && arms > 0 && fwd.dot(-n) > 0.6 && self.cool <= 0.0 {
                        // un muro in mezzo: lo butta giù
                        self.set(Act::Slam { hit: false, wall: true });
                    } else if self.detour.1 <= 0.0 {
                        let s = (Quat::from_rotation_y(PI * 0.5) * n).dot(dir);
                        self.detour = (if s > 0.0 { -1.0 } else { 1.0 }, 0.8 + 0.5 * rng.f());
                    }
                }
            }
        }
        // l'onda passa da un segmento all'altro
        let was = self.give.map(|g| g.at);
        for (a, b) in [(0, 1), (1, 0), (1, 2), (2, 1)] {
            self.give[a].vel += (was[b] - was[a]) * 90.0 * dt;
        }
        self.give.iter_mut().for_each(|g| g.run(130.0, 7.5, 0.26, dt));
        self.settle(dt, full, out);
        self.walk(dt, player, out);
        for s in self.slabs.iter_mut().flatten() {
            s.shake_v += (-s.shake * 420.0 - s.shake_v * 15.0) * dt;
            s.shake = (s.shake + s.shake_v * dt).clamp_length_max(0.35);
        }
        self.place();
    }

    /// Altezza, inclinazione e il corpo che segue il petto.
    fn settle(&mut self, dt: f32, full: f32, out: &mut Out) {
        let speed = flat(self.vel).length();
        let step = self.phase * TAU;
        let go = (speed / 2.0).min(1.0);
        let time = self.t + self.seed;
        let mut high = TALL - 0.08 * full + 0.09 * step.sin().abs() * go;
        let mut tilt = vec2(step.cos() * 0.09 * go, 0.05 + 0.05 * (step * 2.0).cos() * go);
        // zoppica: sul braccio che duole pesa meno, e il corpo si ritrae dalla ferita
        for k in 0..2 {
            let pain = self.ache.limb[k];
            if !self.hands[k].up {
                tilt.x += side(k) * 0.13 * pain;
                high -= 0.05 * pain;
            }
        }
        tilt += self.ache.side * vec2(0.10, 0.07);
        tilt += vec2(drift(time * 0.8, 1.0), drift(time * 0.6, 4.0)) * 0.045 * (1.0 - go);
        let weak = (0.45 - self.pool).max(0.0);
        tilt += vec2(drift(time * 24.0, 2.0), drift(time * 21.0, 6.0)) * 0.09 * weak;
        high -= 0.18 * weak;
        let gone = self.has_arm(1) as i32 as f32 - self.has_arm(0) as i32 as f32;
        tilt.x += gone * 0.22;
        if self.arms() == 0 {
            high = 0.62 + 0.06 * (time * 5.0).sin();
        }
        match self.act {
            Act::Idle => high += 0.02 * (time * 1.8).sin(),
            Act::Reach(k) => {
                high -= 0.14;
                tilt += vec2(-side(k) * 0.12, -0.20);
            }
            Act::Slap(k) => {
                high += 0.10;
                tilt += vec2(side(k) * 0.12, 0.26);
            }
            Act::Slam { .. } if self.t < HEAVE + 0.08 => {
                high += 0.26;
                tilt.y += 0.55;
            }
            Act::Slam { .. } if self.t < HEAVE + 0.38 => {
                high -= 0.22;
                tilt.y -= 0.30;
            }
            Act::Warn => {
                let up = (((self.t - 0.05) / 0.5).fract() * PI).sin().max(0.0);
                high += 0.18 * up;
                tilt.y += 0.42 * up - 0.08;
            }
            Act::Hurl(k) => {
                let back = (self.t / HURL).min(1.0);
                high += 0.16 * back;
                tilt += vec2(side(k) * 0.16 * back, 0.42 * back);
            }
            Act::Slump(_) => {
                high = 0.58;
                tilt.y -= 0.12;
            }
            _ => {}
        }
        self.tilt_v += ((tilt - self.tilt) * 90.0 - self.tilt_v * 11.0) * dt;
        self.tilt = (self.tilt + self.tilt_v * dt).clamp(Vec2::splat(-0.6), Vec2::splat(0.75));
        self.y_v += ((high - self.y) * 120.0 - self.y_v * 13.0) * dt;
        self.y += self.y_v * dt;
        if self.y < 0.50 {
            if self.y_v < -1.5 {
                out.ev.push(Ev::Thud(self.pos, 3.0));
            }
            (self.y, self.y_v) = (0.50, self.y_v.max(0.0));
        }
        // la coda frusta di più quando scappa
        let wag =
            0.10 * (step + 0.8).sin() * go + 0.10 * (time * 9.0).sin() * (self.seeking && speed > 3.0) as i32 as f32;
        let lead = [self.yaw, self.trail[0]];
        for k in 0..2 {
            let off = wrap(self.trail[k] - lead[k]) * (1.0 - damp(3.6 + speed, dt));
            self.trail[k] = wrap(lead[k] + off.clamp(-0.55, 0.55) + wag * k as f32 * dt * 8.0);
        }
    }

    /// Le braccia: una pianta le nocche e tira, l'altra passa avanti.
    fn walk(&mut self, dt: f32, player: Vec3, out: &mut Out) {
        let speed = flat(self.vel).length();
        let off = (0..2).any(|k| self.hands[k].at.distance(self.stand(k)) > 0.32);
        let rate = if speed > 0.3 { (speed / STRIDE).max(0.8) } else { 1.4 * off as i32 as f32 };
        self.phase = (self.phase + rate * dt).fract();
        let q = Quat::from_rotation_y(self.yaw);
        let chest = Pose::from_parts(self.center(), self.spin());
        let lead = self.vel * (0.25 / rate.max(0.8));
        let time = self.t + self.seed;
        let whole = [0, 1].map(|k| self.has_arm(k) as i32 as f32);
        self.ache.heal(|k| whole[k], dt);
        let (id, nth) = (self.id, self.nth);
        let rate = if speed > 0.3 { rate } else { 0.0 };
        for k in 0..2 {
            let s = side(k);
            let pain = self.ache.limb[k];
            let d = |what: u32| dice(id, k, nth, 10 + what);
            let loose = vec3(d(0) * 0.12, d(1) * 0.10, d(2) * 0.12);
            // il braccio ferito lo tiene più vicino
            let rest = self.stand(k).lerp(self.pos, 0.18 * pain);
            let free = match self.act {
                Act::Reach(j) if j == k => {
                    let at = self.loot.map_or(rest, |l| l.1);
                    // prima indietro, poi si allunga
                    if self.t < 0.12 { Some((rest + q * vec3(0.0, 0.45, 0.2), 14.0)) } else { Some((at, 20.0)) }
                }
                Act::Slap(j) if j == k => {
                    let over = chest.transform_point(vec3(s * 0.62, 1.05, -0.45));
                    let seat = self.held.as_ref().map(|h| self.seat(h.1, &h.3).translation);
                    Some(if self.t < SLAP * 0.5 { (over, 17.0) } else { (seat.unwrap_or(over), 20.0) })
                }
                Act::Hurl(j) if j == k => {
                    let over = chest.transform_point(vec3(s * 0.62, 1.15, 0.25));
                    let seat = self.held.as_ref().map(|h| h.2.translation);
                    Some(if self.t < HURL * 0.35 { (seat.unwrap_or(over), 22.0) } else { (over, 12.0) })
                }
                Act::Warn => {
                    let up = (((self.t - 0.05) / 0.5).fract() * PI).sin().max(0.0);
                    let down = self.pos + q * vec3(s * 0.42, 0.02, -1.0);
                    Some((down.lerp(chest.transform_point(vec3(s * 0.62, 0.75, -0.55)), up), 24.0))
                }
                Act::Slam { .. } if self.t < HEAVE + 0.06 => {
                    Some((chest.transform_point(vec3(s * 0.40, 1.15, -0.30 + 0.3 * self.t) + loose), 11.0 + 3.0 * d(3)))
                }
                Act::Slam { .. } if self.t < HEAVE + 0.50 => {
                    let d = flat(player - self.pos).length().clamp(1.1, 1.5);
                    let (x, z) = (dice(id, k, nth, 20) * 0.10, dice(id, k, nth, 21) * 0.12);
                    Some((self.pos + q * vec3(s * 0.26 + x, 0.02, z - d), 34.0))
                }
                Act::Slump(_) => Some((rest + q * vec3(s * 0.25, 0.0, 0.1 * (time * 12.0 + s).sin()), 9.0)),
                _ => None,
            };
            let turn = (self.phase - k as f32 * 0.5).rem_euclid(1.0) < 0.5;
            let away = flat(self.hands[k].at - rest).length() / 0.85;
            let alone = self.hands[1 - k].up;
            let hand = &mut self.hands[k];
            if let Some((p, pull)) = free {
                hand.step.busy();
                hand.at += (p - hand.at) * damp(pull, dt);
                hand.up = true;
                hand.from = hand.at;
                continue;
            }
            // mai tutte e due le nocche in aria, se non è il loro turno
            let off = if alone { away.min(0.9) } else { away };
            let air = hand.step.run(&gait::Cue { id, limb: k, turn, rate, off, pain }, dt);
            let stray = q * vec3(hand.step.stray.x, 0.0, hand.step.stray.y) * 0.13;
            if let Some(u) = air {
                if !hand.up {
                    hand.up = true;
                    hand.from = hand.at;
                }
                let e = 1.0 - (1.0 - u).powf(2.2);
                hand.at = hand.from.lerp(rest + lead + stray, e);
                hand.at.y = (hand.from.y + (rest.y - hand.from.y) * e) + (u * PI).sin() * 0.30 * hand.step.lift;
            } else {
                if hand.up {
                    hand.up = false;
                    if speed > 0.5 {
                        out.ev.push(Ev::Step(hand.at, 0.6));
                    }
                }
                hand.at.y += (rest.y - hand.at.y) * damp(24.0, dt);
            }
        }
    }

    fn spin(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.tilt.x) * Quat::from_rotation_x(self.tilt.y)
    }
    /// Posa di un pezzo di corazza al suo posto.
    fn seat(&self, k: usize, s: &Slab) -> Pose {
        let on = self.part(spot(k).on).map_or(Pose::identity(), |b| b.pose);
        let p = on * s.set;
        Pose::from_parts(p.translation, Quat::from_scaled_axis(s.shake) * p.rotation)
    }

    fn place(&mut self) {
        let give = self.give.map(|g| g.at.with_y(g.at.y.max(-0.08)));
        let chest = Pose::from_parts(self.center() + give[0], self.spin());
        // ventre e coda si appoggiano a terra e ondeggiano come una lumaca
        let step = self.phase * TAU * 2.0;
        let go = (flat(self.vel).length() / 2.0).min(1.0);
        let low = self.pos.y;
        let link = |a: Vec3, yaw: f32, long: f32, high: f32, roll: f32| {
            let dip = ((a.y - low - high) / long).clamp(-0.6, 0.8).asin();
            let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(dip) * Quat::from_rotation_z(roll);
            Pose::from_parts(a, q)
        };
        let waist = chest.transform_point(WAIST) + (give[1] - give[0]) * 0.8;
        let belly = link(waist, self.trail[0], 0.42, 0.54 + 0.05 * (step - 1.3).sin() * go, self.tilt.x * 0.5);
        let rump = belly.transform_point(RUMP) + (give[2] - give[1]) * 0.8;
        let tail = link(rump, self.trail[1], 0.55, 0.34 + 0.05 * (step - 2.6).sin() * go, 0.0);
        let mut set = |b: Bit, p: Pose| {
            if let Some(q) = &mut self.bits[b.id()] {
                q.body.pose = p;
            }
        };
        set(Bit::Chest, chest);
        set(Bit::Belly, belly);
        set(Bit::Tail, tail);
        for k in 0..2 {
            let hip = chest.transform_point(shoulder(k));
            let pole = chest.rotation * vec3(side(k) * 0.9, 0.35, 0.8);
            let (elbow, fist) = bend(hip, self.hands[k].at, UP, FORE, pole);
            let out = chest.rotation * vec3(side(k), 0.15, 0.25);
            set(Bit::Up(k), Pose::from_parts(hip, along((elbow - hip).normalize_or(Vec3::NEG_Y), out)));
            set(Bit::Fore(k), Pose::from_parts(elbow, along((fist - elbow).normalize_or(Vec3::NEG_Y), out)));
        }
        for k in 0..SPOTS {
            if let Some(mut s) = self.slabs[k].take() {
                s.body.pose = self.seat(k, &s);
                self.slabs[k] = Some(s);
            }
        }
        if let Some((arm, k, from, mut s)) = self.held.take() {
            let seat = self.seat(k, &s);
            let hand = self.part(Bit::Fore(arm)).map_or(from, |b| {
                Pose::from_parts(b.pose.transform_point(vec3(0.0, -FORE - 0.06, 0.0)), b.pose.rotation * from.rotation)
            });
            let ease = |a: f32, b: f32| {
                let u = ((self.t / SLAP - a) / (b - a)).clamp(0.0, 1.0);
                u * u * (3.0 - 2.0 * u)
            };
            let mix = |a: Pose, b: Pose, e: f32| {
                Pose::from_parts(a.translation.lerp(b.translation, e), a.rotation.slerp(b.rotation, e))
            };
            s.body.pose = match self.act {
                Act::Hurl(_) => mix(from, hand, ((self.t / HURL - 0.25) / 0.3).clamp(0.0, 1.0)),
                _ => mix(mix(from, hand, ease(0.0, 0.25)), seat, ease(0.45, 1.0)),
            };
            self.held = Some((arm, k, from, s));
        }
    }
}

/// Un pezzo di corazza torna a essere roba a terra, o polvere se ne resta troppo poco.
fn shed(body: Body, vel: Vec3, rng: &mut Rng, out: &mut Out) {
    let (g, pose) = (body.grid, body.pose);
    if g.count < min_cells(g.size, g.matter_of_main().kind) {
        let cells = g.solid().map(|i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
        out.ev.push(Ev::Voxels { cells, size: g.size, dir: vel.normalize_or(Vec3::Y), force: 1.5 });
        return;
    }
    let ang = vec3(rng.s(), rng.s(), rng.s()) * 3.0;
    out.groups.push(Group { items: vec![(g, pose)], links: vec![], vel, ang });
}

/// Roba buona per una corazza: non la carne, e non ciò che si sbriciola.
fn useful(m: u8) -> bool {
    m != mat::EMBER && !matches!(matter::of(m).kind, Break::Pulp | Break::Crumble)
}

// ----------------------------------------------------------------------- mondo

impl World {
    pub fn spawn_hoarder(&mut self, at: Vec3, yaw: f32, mode: Mode) {
        let mut at = at;
        for _ in 0..12 {
            match self.props.probe(at, 1.2, 0.1, 1.6) {
                Some((push, _)) => at += push * 1.1,
                None => break,
            }
        }
        let h = Hoarder::new(self.soil.on(at), yaw, mode, &mut self.ids, &mut self.rng);
        self.hoard.push(h);
    }

    /// Il pezzo migliore da prendere: vicino a lui e, se è nudo, lontano da chi gli spara.
    fn find_loot(&self, h: &Hoarder, player: Vec3) -> Option<(Loot, Vec3)> {
        let scared = h.load() <= BARE;
        let far = if h.seeking { NOSE } else { 2.6 };
        // è un collezionista: di ciò che ha già ne vuole meno
        let cost = |at: Vec3, m: u8| {
            let kind = matter::of(m);
            // il vetro lo prende solo se non c'è altro
            let poor = if kind.kind == Break::Shatter { 5.0 } else { 0.0 };
            let kind = kind.name;
            let same = h.slabs.iter().flatten().filter(|s| matter::of(s.main).name == kind).count();
            let d = flat(at - h.pos).length();
            let risk = (10.0 - flat(at - player).length()).max(0.0) * if scared { 2.6 } else { 0.0 };
            (d < far).then_some(d + risk + poor + same as f32 * 0.7)
        };
        let fresh = |l: Loot| !h.spurned.iter().any(|s| s.0 == l);
        let mut best: Option<(f32, Loot, Vec3)> = None;
        for c in &self.chunks {
            let at = c.body.pose.translation;
            let g = &c.body.grid;
            let ext = g.dims.as_vec3() * g.size;
            let fits = useful(c.main) && h.room(ext.max_element()).is_some() && ext.max_element() > 0.28;
            // appena caduto non lo vede ancora; se è scottante lo lascia lì
            if !fits
                || c.age < 1.2
                || c.vel.length() > 2.0
                || at.y - self.soil.at(at) > 1.9
                || g.burning()
                || !fresh(Loot::Chunk(c.body.id))
            {
                continue;
            }
            if let Some(k) = cost(at, c.main).filter(|k| best.is_none_or(|b| *k < b.0)) {
                best = Some((k, Loot::Chunk(c.body.id), at));
            }
        }
        // strappare è più faticoso che raccogliere
        for p in self.props.iter().filter(|p| fresh(Loot::Prop(p.body.id)) && !p.body.grid.burning()) {
            let (g, pose) = (&p.body.grid, p.body.pose);
            let l = pose.inverse_transform_point(h.pos + Vec3::Y * 0.8);
            let edge = l.clamp(g.origin, g.origin + g.dims.as_vec3() * g.size);
            if best.is_some_and(|b| edge.distance(l) + 1.5 > b.0) || edge.distance(l) > far {
                continue;
            }
            // di una volta enorme guarda solo la parte più vicina
            let cells = g.around(edge, 0.9).filter(|i| i % 5 == 0 && useful(g.cells[*i]));
            let cells = cells.map(|i| g.center(g.cell_of(i)));
            let high = |c: &Vec3| (0.35..1.7).contains(&(pose.translation.y + c.y - h.pos.y));
            if let Some(c) = cells.filter(high).min_by(|a, b| a.distance(l).total_cmp(&b.distance(l))) {
                let at = pose.transform_point(c);
                if let Some(k) = cost(at, g.get(((c - g.origin) / g.size).floor().as_ivec3()))
                    .map(|k| k + 1.5)
                    .filter(|k| best.is_none_or(|b| *k < b.0))
                {
                    best = Some((k, Loot::Prop(p.body.id), at));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Chiude la mano: solleva un pezzo da terra, o ne strappa uno a una struttura.
    fn grab(&mut self, loot: Loot, at: Vec3, h: &Hoarder, out: &mut Out) -> Option<Body> {
        match loot {
            Loot::Chunk(id) => {
                let k = self.chunk(id)?;
                let b = self.remove_chunk(k);
                out.ev.push(Ev::Sound(knock(b.grid.main(), false), at, 0.7));
                Some(b)
            }
            Loot::Prop(id) => {
                let w = self.props.iter().position(|p| p.body.id == id)?;
                let pose = self.props[w].body.pose;
                let c = pose.inverse_transform_point(at);
                let g = &mut self.props[w].body.grid;
                let seed = g.rev;
                // quanto basta per il posto che ha in mente
                let wide = h.room(0.0).map_or(1.0, |k| spot(k).long) * 0.42;
                // uno strappo irregolare, più lungo lungo la vena del legno
                let cells: Vec<usize> = g
                    .solid()
                    .filter(|&i| {
                        let q = g.cell_of(i);
                        let grain = match g.cells[i] {
                            mat::WOOD => vec3(1.7, 0.95, 1.7),
                            mat::WOOD_X => vec3(0.95, 1.7, 1.7),
                            mat::WOOD_Z => vec3(1.7, 1.7, 0.95),
                            _ => vec3(1.1, 0.9, 1.1),
                        };
                        let rough = hash3((g.center(q) / 0.18).floor().as_ivec3(), seed);
                        useful(g.cells[i]) && ((g.center(q) - c) * grain).length() < wide * (0.8 + 0.4 * rough)
                    })
                    .collect();
                if cells.is_empty() {
                    return None;
                }
                let mut torn = g.extract(&cells);
                torn.components().into_iter().skip(1).flatten().for_each(|i| _ = torn.remove(i));
                let m = torn.main();
                self.ask(w, at);
                let away = (h.pos - at).normalize_or(Vec3::Y);
                let cells = (0..14).map(|_| (at + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.3, m)).collect();
                out.ev.push(Ev::Voxels { cells, size: torn.size * 0.8, dir: away, force: 2.5 });
                out.ev.push(Ev::Sound(knock(m, true), at, 1.0));
                out.ev.push(Ev::Dust(at, 5.0));
                if torn.count < min_cells(torn.size, matter::of(m).kind) * 2 {
                    return None;
                }
                let mut pose = pose;
                pivot(&mut torn, &mut pose);
                self.ids += 1;
                Some(Body::new(self.ids, torn, pose))
            }
        }
    }

    /// Un colpo da un punto qualunque contro il primo rigattiere che incontra, per test e prove automatiche.
    pub fn test_shot(&mut self, o: Vec3, d: Vec3, shot: &Shot) -> Option<Hit> {
        let hits = self.hoard.iter().enumerate().filter_map(|(i, h)| h.raycast(o, d, 20.0).map(|r| (i, r)));
        let Some((i, (t, hit, ..))) = hits.min_by(|a, b| a.1.0.total_cmp(&b.1.0)) else {
            // nessun Rigattiere sulla linea: tocca allo scorticato più vicino
            let hits = self.pack.iter().enumerate().filter_map(|(i, f)| f.raycast(o, d, 20.0).map(|r| (i, r)));
            let (i, (t, hit, ..)) = hits.min_by(|a, b| a.1.0.total_cmp(&b.1.0))?;
            let mut out = Out::default();
            self.pack[i].damage(hit, o + d * t, d, shot, &mut self.rng, &mut out);
            self.absorb(&mut out);
            self.ev.append(&mut out.ev);
            return None;
        };
        let mut out = Out::default();
        self.hoard[i].damage(hit, o + d * t, d, shot, &mut self.rng, &mut out);
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
        Some(hit)
    }

    /// Un colpo in un punto preciso di uno scorticato, per le prove automatiche.
    pub fn test_wound(&mut self, i: usize, bit: super::flayed::Bit, off: Vec3, d: Vec3, shot: &Shot) {
        let Some(at) = self.pack.get(i).and_then(|f| f.part(bit)).map(|b| b.pose.transform_point(off)) else { return };
        let mut out = Out::default();
        self.pack[i].damage(bit, at, d, shot, &mut self.rng, &mut out);
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }

    pub(super) fn run_hoard(&mut self, out: &mut Out) {
        let mut hoard = std::mem::take(&mut self.hoard);
        for h in &mut hoard {
            let who = self.nearest(h.pos);
            let rival = self.rival(h.id, h.pos);
            let target = rival.map_or(self.players[who].pos, |r| r.at.with_y(h.pos.y));
            if self.asleep(&h.mind, h.pos) && !h.seeking {
                h.bodies_mut().for_each(|b| b.prev = b.pose);
                continue;
            }
            if rival.is_some() {
                h.mind.turn(super::mind::Mood::Hunt);
            }
            let home = self.grudge(h, who, out);
            let calm = matches!(h.act, Act::Walk) && h.mode == Mode::Fight && h.arms() > 0;
            // la roba si sposta, sparisce, o qualcun altro la prende
            if let Some((l @ Loot::Chunk(id), _)) = h.loot {
                h.loot = self.chunk(id).map(|k| (l, self.chunks[k].body.pose.translation));
                if h.loot.is_none() {
                    h.chase = 0.0;
                }
            }
            h.chase -= DT;
            if let Some((l, at)) = h.loot.filter(|_| calm) {
                let d = flat(at - h.pos).length();
                h.stuck = if d < h.stuck.0 - 0.15 { (d, 0.0) } else { (h.stuck.0, h.stuck.1 + DT) };
                if h.stuck.1 > 1.6 {
                    // non ci arriva: lascia perdere
                    h.spurned.push((l, 12.0));
                    h.loot = None;
                    h.chase = 0.0;
                }
            }
            if h.chase <= 0.0 && calm {
                let busy = !h.seeking && flat(target - h.pos).length() < 4.5;
                let was = h.loot.map(|l| l.0);
                h.loot = if busy { None } else { self.find_loot(h, target) };
                if h.loot.map(|l| l.0) != was {
                    h.stuck = (f32::MAX, 0.0);
                }
                h.chase = if h.loot.is_some() { 0.5 } else { 0.35 };
            }
            let clear = h.sling <= 0.0
                && h.mind.mood == super::mind::Mood::Hunt
                && (self.tick + h.id).is_multiple_of(10)
                && self.sees(h.center() + Vec3::Y * 1.0, target + Vec3::Y * 1.2);
            h.update(DT, target, home, clear, &Firm { props: &self.props, soil: &self.soil }, &mut self.rng, out);
            // è largo: le spalle stanno fuori dalle pareti di terra
            h.pos += self.soil.berth(h.pos, GIRTH) * 4.0 * DT;
            h.pos = super::gloom::hold(h.pos, 1.0);
            // il ventre striscia: segue il terreno senza scatti
            h.pos.y += (self.soil.at(h.pos) - h.pos.y) * 0.25;
            if let Some(b) = h.thrown.take() {
                // mira dove sarà chi gioca, ma solo a metà: chi corre di lato la evita
                let p = &self.players[who];
                let from = b.pose.transform_point(b.grid.centroid());
                let to = target + Vec3::Y * 0.9;
                let fly = (flat(to - from).length() / 14.0).max(0.3);
                let d = to + flat(p.vel) * fly * 0.5 - from;
                let vel = d / fly + Vec3::Y * 0.5 * 13.0 * fly;
                let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 7.0;
                let id = self.spawn_chunk(b.grid, b.pose, vel, ang, 0);
                self.flung.push((id, 0.0));
            }
            match rival {
                Some(r) => self.betray(r, out),
                None => self.wound(who, out),
            }
            if let (true, Some((l, at)), Act::Reach(arm)) = (h.grab, h.loot, h.act) {
                h.loot = None;
                h.chase = 0.0;
                match self.grab(l, at, h, out) {
                    Some(b) => {
                        if let Err(b) = h.take(arm, b, &mut self.rng) {
                            // troppo grosso: lo spacca e riprova con i pezzi
                            let k = self.chunks.len();
                            self.spawn_chunk(b.grid, b.pose, Vec3::Y, Vec3::ZERO, 0);
                            self.hit_chunk(k, at, h.forward(), &FIST, out);
                            h.set(Act::Walk);
                        }
                    }
                    None => {
                        h.spurned.push((l, 10.0));
                        h.set(Act::Walk);
                    }
                }
            }
            // sposta chi gli sta tra i piedi
            for (c, r) in h.girth() {
                for p in self.pack.iter_mut().map(|f| &mut f.pos) {
                    let d = flat(*p - c);
                    if d.length() < r + 0.35 {
                        *p += d.normalize_or(Vec3::X) * (r + 0.35 - d.length()) * 0.15;
                    }
                }
                for f in self.fleas.iter_mut().filter(|f| !f.airborne() && !f.held()) {
                    let d = flat(f.pos - c);
                    if d.length() < r {
                        f.pos += d.normalize_or(Vec3::X) * (r - d.length()) * 0.25;
                    }
                }
            }
        }
        self.junked += hoard.iter().filter(|h| !h.alive).count();
        hoard.iter().filter(|h| !h.alive).for_each(|h| self.alms(h.id, super::miracle::ALMS[2]));
        hoard.retain(|h| h.alive);
        self.hoard = hoard;
    }

    pub(super) fn blast_hoard(&mut self, at: Vec3, out: &mut Out) {
        for h in &mut self.hoard {
            let mid = h.center() - h.forward() * 0.5;
            let d = mid - at;
            if d.length() > 4.0 {
                continue;
            }
            let dir = d.normalize_or(Vec3::Y);
            if let Some((t, hit, ..)) = h.raycast(at - dir * 0.4, dir, 1.9) {
                h.damage(hit, at + dir * (t - 0.4), dir, &BLAST, &mut self.rng, out);
            }
            if h.alive {
                h.jolt(at, &mut self.rng, out);
            }
        }
    }

    pub(super) fn blaze_hoard(&mut self, out: &mut Out) -> Vec<(u32, Vec<Vec3>)> {
        let t = self.tick;
        let now = self.hoard.iter_mut().filter(|h| super::turn(h.id, t));
        now.flat_map(|h| h.blaze(DT * 6.0, &mut self.rng, out)).collect()
    }
}

/// Petto, ventre, coda, due braccia.
#[cfg(test)]
pub fn pieces() -> Vec<Grid> {
    [0, 1, 2, 3, 3, 4, 4].map(|k| shapes()[k].clone()).to_vec()
}
