//! La Macina: una spina dorsale lunga come una via che si morde la coda e rotola. Fuori, sul battistrada, le spine delle
//! vertebre; dentro, le coste piegate verso il mozzo come raggi, e in mezzo lo stomaco che tritura ciò che la ruota
//! raccoglie. Quando il morso cede si srotola, e le stesse coste sono le zampe di un millepiedi. Per ora è solo la forma,
//! ferma: si vede nel campione (`--prova campione --macina`).
use super::carnal::{flesh, over, veins};
use super::flayed::strands;
use super::model::{add, boil, cap, ell, fester, horn};
use super::skinned::{Shape, h, muscle, rough, worn};
use super::voxel::{Grid, mat};
use super::{Body, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Vertebre in tutto, testa e coda comprese, e quanto ne separa due.
pub(super) const LINKS: usize = 17;
pub(super) const PITCH: f32 = 1.42;
/// Raggio della ruota dove passano le vertebre: fuori sporgono ancora le spine, per circa un metro.
pub(super) const RING: f32 = LINKS as f32 * PITCH / TAU;
/// Quanto sta alta da terra la spina quando cammina srotolata.
pub(super) const WALK: f32 = 2.05;

/// Quanto è lunga la piastra lungo la spina: ognuna copre l'orlo di quella dietro anche quando la ruota è chiusa, che
/// fuori le vertebre stanno più larghe che al centro.
const NOSE: f32 = -0.86;
const TAILS: f32 = 1.10;
/// Mezza larghezza e altezza della corazza, viste di fronte.
const SHELL: (f32, f32) = (1.22, 0.86);

/// La piastra di una vertebra: una tegola d'osso che avvolge dorso e fianchi, più larga dietro, dove copre la seguente.
/// `gap` apre sui fianchi le tacche in cui stanno i nodi. Restituisce la distanza.
fn tile(p: Vec3, s: i32, gap: bool) -> f32 {
    let q = vec3(p.x.abs(), p.y + 0.10, p.z);
    let along = (p.z - NOSE) / (TAILS - NOSE);
    let grow = 0.90 + 0.17 * along.clamp(0.0, 1.0).powf(1.4);
    let (a, b) = (SHELL.0 * grow, SHELL.1 * grow);
    // schiacciata ai fianchi: più un tetto a tre falde che un tubo
    let e = ((q.x / a).powf(2.6) + (q.y.abs() / b).powf(2.6)).powf(1.0 / 2.6).max(0.05);
    let g = q.x.atan2(q.y);
    let r = vec2(q.x, q.y).length();
    let out = (e - 1.0) * r / e;
    // l'orlo dietro è a festone, con una punta in mezzo a ogni falda
    let hem = TAILS - 0.16 + 0.15 * (g * 4.0).cos() + 0.07 * rough(vec3(p.x * 2.6, p.y * 2.6, s as f32), 201)
        - 0.16 * (rough(vec3(g * 9.0, s as f32, 0.5), 215) - 0.18).max(0.0) * 4.0;
    // cresce a strati, come un corno: gradini netti paralleli all'orlo, ognuno un po' sbeccato
    let near = hem - p.z;
    let step = near * 4.6 + 0.9 * rough(p * vec3(2.2, 2.2, 1.1) + s as f32, 203) + 0.35 * rough(p * 8.0, 204);
    let step = step.rem_euclid(1.0);
    let grown = 0.050 * (1.0 - step).powi(2) * (1.0 - (near / 1.7).clamp(0.0, 0.75));
    let lip = 0.035 * (1.0 - near / 0.22).clamp(0.0, 1.0);
    // fessure che partono dall'orlo e si stringono salendo
    let split = {
        let k = (g * 3.2 + 0.3).round();
        let i = k as i32 + s * 3 + if p.x > 0.0 { 0 } else { 40 };
        let c = (k - 0.3 + 0.5 * h(i, 217)) / 3.2 + 0.03 * (p.z * 9.0).sin() + 0.02 * (p.z * 23.0).sin();
        let l = 0.95 * (h(i, 219) + 0.5);
        let w = 0.050 * (1.0 - near / l.max(0.05)).max(0.0);
        if w > 0.0 { 0.16 * (1.0 - ((g - c) * r / w).abs()).max(0.0).sqrt() } else { 0.0 }
    };
    // le suture: una sul dorso e una per fianco, a zig zag, dove le ossa si sono saldate
    let crack = |at: f32| {
        let d = (g - at) * r - 0.035 * ((p.z * 19.0).sin() + 0.5 * (p.z * 43.0).sin());
        (1.0 - d.abs() / 0.030).max(0.0)
    };
    let seam = 0.045 * crack(0.72) + 0.045 * crack(1.52);
    // colpi vecchi: solchi lunghi nel verso in cui rotola, e buche
    let score = (0.5 - rough(vec3(g * 3.4 + p.z * 0.5, p.z * 0.9, s as f32 * 3.0), 205).abs() * 11.0).max(0.0) * 0.075;
    let pit = (rough(p * 3.6 + s as f32, 207) - 0.24).max(0.0) * 0.30;
    // creste che corrono sulle falde
    let ridge = 0.090 * (1.0 - ((g - 1.12).abs() * r / 0.17)).max(0.0).powf(1.5) + 0.050 * (1.0 - ((g - 0.36).abs() * r / 0.12)).max(0.0).powf(1.5);
    let face = out - 0.075 - grown - lip - ridge + seam + score + pit + split;
    let back = -out - 0.085;
    let mut d = face.max(back).max(p.z - hem).max(NOSE - p.z);
    // sotto finisce poco oltre il fianco, con l'orlo mangiato
    let end = 2.02 + 0.16 * (along * PI).sin() + 0.10 * rough(vec3(p.z * 3.0, 0.0, s as f32), 209);
    d = d.max((g - end) * r);
    if gap {
        // la tacca: un occhio aperto a metà fianco, dall'orlo dietro in avanti
        let eye = vec2((g - 1.42) * r / 0.50, (p.z - 0.52) / 0.62).length() - 1.0;
        let eye = eye * 0.5 - 0.05 * rough(p * 4.0, 211);
        d = d.max(-eye);
        // l'osso attorno è cresciuto in un cercine
        let f = (g - 1.42).atan2(p.z - 0.52);
        let rim = vec2(eye * 0.8, (out - 0.05) * 1.2).length() - 0.095 - 0.045 * rough(vec3(f.cos(), f.sin(), s as f32) * 2.6, 229)
            + 0.05 * (0.5 - rough(vec3(f.cos() * 4.0, f.sin() * 4.0, out * 2.0), 235).abs() * 7.0).max(0.0);
        d = d.min(rim.max((g - end) * r));
    }
    d
}

/// Una vertebra col suo tratto di carne. `y` è fuori dalla ruota (il dorso), `-z` è verso la testa. `kind` cambia i
/// dettagli; con `gap` la corazza lascia scoperto il nodo.
fn link(p: Vec3, kind: usize, gap: bool) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    const X: Vec3 = Vec3::X;
    const Y: Vec3 = Vec3::Y;
    let s = kind as i32 * 17;
    let core = cap(p, vec3(0.0, -0.05, -0.70), vec3(0.0, -0.05, 0.70), 0.50, 0.50);
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let list = [
        muscle(vec3(0.34, 0.34, -0.92), vec3(0.34, 0.34, 0.86), Y, 0.27, 1.2, 9.0),
        muscle(vec3(0.66, 0.14, -0.88), vec3(0.64, 0.16, 0.92), X, 0.25, 1.2, 9.0),
        muscle(vec3(0.62, -0.32, -0.88), vec3(0.62, -0.30, 0.90), X, 0.25, 1.2, 9.0),
        // il ventre, fra una costa e l'altra
        muscle(vec3(0.22, -0.52, -0.88), vec3(0.24, -0.52, 0.88), -Y, 0.24, 1.3, 8.0),
        muscle(vec3(0.52, -0.52, -0.80), vec3(0.20, -0.56, 0.60), -Y, 0.16, 1.4, 6.0),
        // la spalla della costa
        muscle(vec3(0.38, -0.40, 0.30), vec3(1.02, -0.34, 0.02), -Y, 0.22, 1.1, 7.0),
        muscle(vec3(0.38, -0.40, -0.34), vec3(1.02, -0.34, -0.02), -Y, 0.22, 1.1, 7.0),
    ];
    o = over(o, flesh(q, 1.6, &list));
    // le vertebre affiorano anche sotto: corpo e due faccette
    o = add(o, mat::BONE, ell(p, vec3(0.0, -0.60, 0.0), vec3(0.20, 0.18, 0.40)) - 0.03 * (p.z * 14.0).cos() + worn(p) * 1.6);
    o = add(o, mat::BONE, horn(q, vec3(0.10, -0.62, -0.34), vec3(0.30, -0.74, -0.44), vec3(0.42, -0.66, -0.66), 0.10) + worn(p) * 1.6);
    // la corazza
    o = add(o, mat::PLATE, tile(p, s, gap) + worn(p) * 1.8);
    // il battistrada: due zoccoli spaccati, uno grande e uno piccolo, consumati in piano dal rotolare
    for (z, big, k) in [(-0.10, 1.0, 0), (0.66, 0.72, 1)] {
        let blunt = 0.80 + 0.38 * big + 0.06 * h(s + k, 3);
        let t = ((p.y - 0.45) / (blunt - 0.45)).clamp(0.0, 1.0);
        let c = z + 0.16 * t;
        let waist = 1.0 + 0.55 * (1.0 - t).powi(3);
        let half = vec2(0.33 + 0.10 * t, 0.19 + 0.13 * t) * big * waist;
        let n = vec2(p.x / half.x, (p.z - c) / half.y).abs();
        let block = ((n.x.powi(4) + n.y.powi(4)).powf(0.25) - 1.0) * half.y;
        // la faccia che tocca terra è rigata nel verso della corsa
        let flat = p.y - blunt + 0.05 * (p.x * 26.0).sin().max(0.0) + 0.10 * (p.x / half.x).powi(2) + 0.09 * rough(p * 4.0, 213);
        let cleft = vec2(p.x + 0.04 * h(s + k, 5), (p.y - blunt) * 0.40).length() - 0.075;
        let ring = 0.030 * (p.y * 9.0 + 0.6 * rough(p * 4.0, 223)).rem_euclid(1.0) + 0.05 * (0.5 - rough(vec3(p.x * 7.0, p.y * 1.5, p.z * 7.0), 225).abs() * 8.0).max(0.0);
        let block = block.max(flat).max(0.35 - p.y).max(-cleft) + ring;
        o = add(o, mat::BONE, block + worn(p) * 1.8);
    }
    // spine sui fianchi, una per falda, piegate all'indietro
    for (k, (g, z, l)) in [(0.86f32, 0.30, 0.55), (1.30, -0.30, 0.70), (1.86, 0.36, 0.85)].into_iter().enumerate() {
        if gap && k > 0 {
            continue;
        }
        let k = k as i32 + s;
        let way = vec3(g.sin(), g.cos(), 0.0);
        let at = way * vec3(1.16, 0.90, 0.0) + vec3(0.0, -0.10, z);
        let l = l * (1.0 + 0.4 * h(k, 7));
        let d = horn(q, at - way * 0.10, at + way * l * 0.60 + Vec3::Z * 0.10, at + way * l + Vec3::Z * 0.55 * l, 0.19);
        o = add(o, mat::PLATE, d + 0.05 * (0.5 - rough(p * vec3(6.0, 6.0, 2.0), 221).abs() * 9.0).max(0.0) + worn(p) * 1.2);
    }
    if gap {
        // dentro la tacca, il letto del nodo: tendini che ci arrivano da ogni parte
        let c = vec3(1.02, 0.02, 0.52);
        let v = q - c;
        let bed = ell(q, c - X * 0.22, vec3(0.24, 0.52, 0.62)) - 0.030 * strands(v.y.atan2(v.z), v.length(), 18.0);
        o = add(o, mat::SINEW, bed);
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Dove sta il nodo di destra sulla sua vertebra.
pub(super) const KNOT: Vec3 = Vec3::new(1.12, 0.02, 0.52);
/// Il nodo che tiene in tensione la ruota: funi di tendine annodate attorno alle pustole, che è dove si colpisce.
fn knot(p: Vec3, torn: bool) -> Shape {
    let r = vec2(p.y, p.z).length();
    let a = p.y.atan2(p.z);
    let mut o = (mat::AIR, 0.2);
    // le funi escono a croce, verso le vertebre accanto
    for k in 0..8 {
        let b = TAU * (k as f32 + 0.3 * h(k, 221)) / 8.0;
        let way = vec3(0.0, b.sin() * 0.80, b.cos());
        let side = vec3(0.0, way.z, -way.y);
        let end = way * 0.60 - Vec3::X * 0.10;
        let cord = if torn {
            // strappate: monconi che pendono in fuori, arricciati
            let l = 0.30 + 0.35 * (h(k, 223) + 0.5);
            horn(p, end, way * 0.42 + Vec3::X * 0.12 * l, way * 0.40 + Vec3::X * l + side * 0.25 * h(k, 225) - Vec3::Y * 0.10, 0.085)
        } else {
            horn(p, end, way * 0.34 + Vec3::X * 0.16, side * 0.22 + Vec3::X * 0.17, 0.105).min(cap(p, side * 0.22 + Vec3::X * 0.17, side * -0.10 + way * 0.24 + Vec3::X * 0.20, 0.075, 0.075))
        };
        o = add(o, mat::SINEW, cord - 0.010 * strands(a * 2.0, r * 3.0, 12.0));
    }
    if torn {
        // resta un cratere di polpa
        let pulp = ell(p, vec3(-0.12, 0.0, 0.0), vec3(0.16, 0.36, 0.42)) + 0.10 * rough(p * 6.0, 227);
        o = add(o, mat::MUSCLE, pulp);
    } else {
        o = fester(o, mat::HEART, boil(p, vec3(0.14, 0.0, 0.0), 0.36, 70));
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Una costa: raggio della ruota da chiusa, zampa da aperta. L'origine è l'attaccatura, a destra.
fn spoke(p: Vec3, long: f32) -> Shape {
    let knee = vec3(0.50, -0.46, -0.04);
    let tip = vec3(0.02, -long, 0.06);
    let mid = vec3(0.64, -0.64 * long, -0.08);
    // una lama d'osso: larga nel verso della corsa, col solco in mezzo e il taglio dentellato
    let flat = vec3(p.x, p.y, p.z * 0.72);
    let low = horn(flat, knee + vec3(-0.02, 0.12, 0.0), mid, tip, 0.185);
    let bite = 0.045 * ((p.y * 11.0).sin().abs() - 0.4) * (1.0 - ((p.x - 0.36) / 0.25).clamp(0.0, 1.0));
    let nick = 0.05 * (0.5 - (rough(vec3(p.x * 2.0, p.y * 7.0, p.z * 2.0), 41)).abs() * 7.0).max(0.0);
    let line = {
        // il solco segue la curva della lama
        let t = ((knee.y - p.y) / (knee.y - tip.y)).clamp(0.0, 1.0);
        let on = knee.lerp(mid, t).lerp(mid.lerp(tip, t), t);
        0.05 * (1.0 - ((p.x - on.x) / 0.045).abs()).max(0.0) * (1.0 - t)
    };
    let mut o = (mat::AIR, 0.2);
    o = add(o, mat::BONE, low + nick + line - bite.max(0.0) + worn(p) * 1.8);
    let up = horn(p, vec3(-0.14, 0.02, 0.0), vec3(0.42, 0.10, 0.0), knee, 0.165);
    o = add(o, mat::BONE, up + worn(p) * 1.6);
    // il ginocchio: due condili e una rotula
    for z in [-0.12, 0.10] {
        o = add(o, mat::BONE, ell(p, knee + Vec3::Z * z, vec3(0.20, 0.21, 0.13)) + 0.02 * rough(p * 7.0, 231) + worn(p) * 1.6);
    }
    let cop = horn(p, knee + vec3(0.02, 0.08, 0.0), knee + vec3(0.22, 0.14, 0.04), knee + vec3(0.30, 0.44, 0.16), 0.145);
    o = add(o, mat::PLATE, cop + 0.012 * (p.y * 38.0).sin() + worn(p) * 1.6);
    let down = knee.lerp(mid, 0.62);
    let list = [
        muscle(vec3(-0.16, 0.14, 0.08), knee + vec3(0.0, 0.12, 0.08), Vec3::Y, 0.15, 1.2, 7.0),
        muscle(vec3(-0.16, 0.14, -0.08), knee + vec3(0.0, 0.12, -0.08), Vec3::Y, 0.15, 1.2, 7.0),
        muscle(vec3(-0.16, -0.12, 0.0), knee + vec3(-0.08, -0.08, 0.0), Vec3::NEG_Y, 0.17, 1.2, 8.0),
        muscle(knee + vec3(-0.10, 0.02, 0.10), down + vec3(-0.06, 0.0, 0.05), vec3(-0.6, 0.0, 1.0), 0.12, 1.3, 6.0),
        muscle(knee + vec3(-0.10, 0.02, -0.10), down + vec3(-0.06, 0.12, -0.05), vec3(-0.6, 0.0, -1.0), 0.12, 1.3, 6.0),
    ];
    o = over(o, flesh(p, 1.5, &list));
    // il tendine che scende a tirare la punta
    o = add(o, mat::SINEW, cap(p, knee + vec3(-0.16, -0.06, 0.0), mid + vec3(-0.17, -0.10, 0.0), 0.045, 0.028));
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// La testa: niente faccia. L'ultima vertebra finisce in due ganci d'osso e una gola, fatta per afferrare la coda.
fn head(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o = link(vec3(p.x, p.y, p.z.max(-0.30) + 0.02), 0, false);
    if p.z < -0.30 {
        o = (mat::AIR, o.1.max(-0.30 - p.z).max(0.02));
    }
    let list = [
        muscle(vec3(0.44, 0.26, 0.30), vec3(0.80, 0.14, -0.98), vec3(0.6, 1.0, 0.0), 0.27, 1.1, 9.0),
        muscle(vec3(0.60, 0.00, 0.30), vec3(0.88, 0.00, -0.98), Vec3::X, 0.24, 1.1, 9.0),
        muscle(vec3(0.44, -0.30, 0.30), vec3(0.80, -0.16, -0.98), vec3(0.6, -1.0, 0.0), 0.27, 1.1, 9.0),
        muscle(vec3(0.12, -0.52, 0.30), vec3(0.16, -0.54, -0.84), Vec3::NEG_Y, 0.24, 1.2, 8.0),
    ];
    let skull = ell(p, vec3(0.0, 0.0, -0.36), vec3(0.68, 0.56, 0.70));
    o = over(o, (if skull < 0.0 { mat::FLESH } else { mat::AIR }, skull));
    o = over(o, flesh(q, 1.6, &list));
    // un elmo: tre piastre che si accavallano verso la bocca, l'ultima col becco basso
    for (k, (z, size)) in [(-0.30, 0.98), (-0.72, 0.86), (-1.08, 0.70)].into_iter().enumerate() {
        let c = vec3(p.x / size, (p.y + 0.04) / size, (p.z - z) / size * 1.7);
        let d = tile(c, 90 + k as i32, false) * size * 0.60;
        o = add(o, mat::PLATE, d.max(-0.05 - p.y - 0.25 * k as f32) + worn(p) * 1.8);
    }
    // la gola
    let hole = ell(p, vec3(0.0, -0.02, -1.25), vec3(0.46, 0.40, 0.86));
    if -hole > o.1 {
        o = (if hole > 0.0 && o.1 < 0.0 { o.0 } else { mat::AIR }, o.1.max(-hole));
    }
    let a = p.x.atan2(p.y);
    let rim = ell(p, vec3(0.0, -0.02, -1.25), vec3(0.54, 0.48, 0.92)) - 0.025 * (a * 16.0).cos();
    o = add(o, mat::MAW, rim.max(-hole).max(-1.08 - p.z));
    // due giri di denti corti, che tengono il pomo mentre i ganci tirano
    for (n, z, r, l) in [(12, -1.02, 0.52, 0.34), (10, -0.80, 0.46, 0.26)] {
        let k = (a / TAU * n as f32 - 0.5 * (n == 10) as i32 as f32).round() + 0.5 * (n == 10) as i32 as f32;
        for j in [-1.0, 0.0, 1.0] {
            let b = (k + j) * TAU / n as f32;
            let way = vec3(b.sin(), b.cos() * 0.88, 0.0);
            let c = way * r + Vec3::Z * z;
            o = add(o, mat::BONE, horn(p, c, c - way * l * 0.4 - Vec3::Z * 0.10, c - way * l + Vec3::Z * 0.06, 0.078) + worn(p));
        }
    }
    // i ganci: la mandibola aperta in due, a segmenti saldati, coi denti rivolti all'indietro
    let (m0, m1, m2) = (vec3(0.72, -0.04, -0.62), vec3(1.72, 0.06, -1.40), vec3(0.20, -0.08, -2.42));
    let bite = |t: f32| m0.lerp(m1, t).lerp(m1.lerp(m2, t), t);
    let long = vec3(q.x, (q.y + 0.04) * 0.78, q.z);
    let ring = 0.06 * (0.5 - rough(vec3(q.x * 2.0, q.y * 7.0, q.z * 2.0), 237).abs() * 8.0).max(0.0) + 0.03 * rough(p * 5.0, 239);
    o = add(o, mat::BONE, horn(long, m0, m1, m2, 0.36) + ring + worn(p) * 2.0);
    o = add(o, mat::BONE, ell(q, m0 + vec3(0.06, 0.0, 0.0), vec3(0.32, 0.36, 0.32)) + 0.05 * rough(p * 4.0, 233) + worn(p) * 2.0);
    for k in 0..6 {
        let c = bite(0.28 + 0.12 * k as f32);
        let l = 0.34 - 0.03 * k as f32;
        let into = vec3(-0.8, 0.0, 0.55 - 0.10 * k as f32).normalize();
        o = add(o, mat::BONE, horn(q, c, c + into * l * 0.6 - Vec3::Z * 0.05, c + into * l + Vec3::Z * 0.06, 0.10) + worn(p));
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// La coda: si stringe in un collo e finisce in una testa d'osso, il pomo che la bocca afferra.
fn tail(p: Vec3) -> Shape {
    let t = ((p.z + 0.3) / 1.0).clamp(0.0, 1.0);
    let k = 1.0 - 0.52 * t * t * (3.0 - 2.0 * t);
    let mut o = link(vec3(p.x / k, p.y / k, p.z), 2, false);
    o.1 *= k;
    if p.z > 0.66 {
        o = (mat::AIR, o.1.max(p.z - 0.66).max(0.02));
    }
    let a = p.y.atan2(p.x);
    o = add(o, mat::SINEW, cap(p, vec3(0.0, 0.0, 0.40), vec3(0.0, 0.0, 1.1), 0.27, 0.18) - 0.016 * strands(a, p.z, 9.0));
    // il pomo: un femore senza gamba, coi segni dei denti
    let knob = ell(p, vec3(0.15, 0.0, 1.22), vec3(0.27, 0.32, 0.30)).min(ell(p, vec3(-0.15, 0.0, 1.22), vec3(0.27, 0.32, 0.30)));
    let mark = 0.05 * (1.0 - ((p.z - 1.16).abs() / 0.05)).max(0.0) * (a * 6.0).cos().max(0.0);
    o = add(o, mat::BONE, knob + 0.05 * rough(p * 5.0, 71) + mark + worn(p) * 2.0);
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Raggio del cerchione del mozzo, dove si infilano le punte delle coste, e quante ne tiene per lato.
const RIM: f32 = 1.72;
/// Il mozzo: lo stomaco, un ventriglio. Attorno un cerchione d'osso coi buchi in cui si infilano le coste; dal cerchione
/// alla bocca, su ogni lato, due strati di muscolo incrociati che lo strizzano. Le mole stanno a parte, che girano.
fn hub(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let r = vec2(p.y, p.z).length();
    let a = p.z.atan2(p.y);
    let n = LINKS as f32;
    // il fianco: una lente gonfia che scende verso la bocca, e lì si alza in un labbro
    let t = ((r - 0.70) / (RIM - 0.70)).clamp(0.0, 1.0);
    let swell = 0.62 + 0.30 * (t * PI).sin().max(0.0).powf(0.8) - 0.10 * t;
    let side = if p.x > 0.0 { 1.0 } else { -1.0 };
    // strato di sotto: raggi; strato di sopra: fasce a spirale, ognuna più spessa in mezzo, con gli spazi fra l'una e l'altra
    let below = q.x - swell + 0.07 - 0.036 * strands(a, r * 0.6, 40.0);
    let turn = a * 9.0 / TAU + side * 0.85 * t;
    let band = (turn - turn.round()).abs() * 2.0;
    let above = q.x - swell - 0.17 * (1.0 - band * band * 1.9).max(-0.6) - 0.034 * strands(turn * 0.7, r * 0.5, 20.0);
    let (flank, stuff) = if above < below { (above, mat::MUSCLE) } else { (below, mat::SINEW) };
    let mut o = (mat::AIR, (flank * 0.85).max(r - RIM - 0.02));
    if o.1 < 0.0 {
        o.0 = stuff;
    }
    // tendini che legano le fasce al cerchione
    let lash = {
        let k = turn.round();
        let b = (k - side * 0.85) * TAU / 9.0;
        let c = vec3(swell - 0.02, b.cos() * (RIM - 0.05), b.sin() * (RIM - 0.05));
        ell(q, c, vec3(0.16, 0.24, 0.24)) - 0.02 * strands(a * 3.0, r, 9.0)
    };
    o = add(o, mat::SINEW, lash);
    // il cerchione: un blocco d'osso per costa, coi margini a incastro
    let block = (a / TAU * n) - (a / TAU * n).round();
    let gap = (0.5 - block.abs()) * TAU / n * r;
    let joint = (1.0 - (gap - 0.02 * (p.x * 24.0).sin()).abs() / 0.035).max(0.0);
    let wide = 0.62 - 0.10 * (block * 2.0).powi(2);
    let hoop = vec2((q.x / wide).powi(3), ((r - RIM).abs() / 0.25).powi(3)).length().powf(1.0 / 3.0) - 1.0;
    let hoop = hoop * 0.24 - 0.04 * (block * PI).cos() + 0.06 * joint + 0.05 * rough(p * 3.4, 241);
    o = add(o, mat::PLATE, hoop + worn(p) * 2.0);
    // l'alloggio di ogni punta: un cercine e il suo buco, a destra e a sinistra
    let b = (a / TAU * n).round() * TAU / n;
    let way = vec3(0.0, b.cos(), b.sin());
    let v = q - way * (RIM + 0.20) - Vec3::X * 0.34;
    let up = v.dot(way);
    let flat = (v - way * up).length();
    let cup = vec2(flat - 0.18, up).length() - 0.085;
    o = add(o, mat::BONE, cup + worn(p) * 1.5);
    let hole = (flat - 0.12).max(up.abs() - 0.22);
    if -hole > o.1 {
        o = (if hole > 0.0 && o.1 < 0.0 { o.0 } else { mat::AIR }, o.1.max(-hole));
    }
    // il labbro, a grinze, e dietro il pozzo in cui stanno le mole
    let lip = vec2((r - 0.98) * 0.9, q.x - 0.72).length() - 0.15 - 0.030 * (a * 30.0).cos() - 0.02 * rough(vec3(a * 4.0, 0.0, side), 243);
    o = add(o, mat::MUSCLE, lip);
    let well = (r - 0.90 + 0.25 * (0.75 - q.x).max(0.0)).max(0.16 - q.x);
    if -well > o.1 {
        o = (if well > 0.0 && o.1 < 0.0 { o.0 } else { mat::AIR }, o.1.max(-well));
    }
    if o.1 < 0.0 && well < 0.10 {
        o.0 = mat::MAW;
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}
/// Una mola: la bocca di un lato. Un giro di molari larghi che schiacciano e, più dentro, zanne che spingono in gola.
/// Le due girano in versi opposti. `x` guarda in fuori.
fn mill(p: Vec3) -> Shape {
    let r = vec2(p.y, p.z).length();
    let a = p.z.atan2(p.y);
    // la gengiva: un anello a imbuto
    let deep = 0.16 + 0.48 * ((r - 0.30) / 0.58).clamp(0.0, 1.2);
    let gum = (p.x - deep - 0.02 * (a * 13.0).cos()).max(deep - 0.24 - p.x) * 0.8;
    let gum = gum.max(r - 0.90).max(0.30 - r);
    let mut o = (if gum < 0.0 { mat::MUSCLE } else { mat::AIR }, gum);
    const N: f32 = 13.0;
    let k = (a / TAU * N).round();
    for j in [-1.0, 0.0, 1.0] {
        let i = (k + j).rem_euclid(N) as i32;
        let b = (k + j) * TAU / N;
        let way = vec3(0.0, b.cos(), b.sin());
        let over = vec3(0.0, -b.sin(), b.cos());
        // il molare: un blocco con quattro cuspidi e i solchi in mezzo
        let c = way * 0.72 + Vec3::X * 0.60;
        let v = p - c;
        let (u, w, up) = (v.dot(way) / 0.175, v.dot(over) / 0.150, v.x + 0.35 * v.dot(way));
        let crown = ((u.abs().powi(4) + w.abs().powi(4)).powf(0.25) - 1.0) * 0.155;
        let high = 0.15 + 0.04 * h(i, 251) + 0.055 * (u * 3.0).cos().abs().powf(0.6) * (w * 3.0).sin().abs() - 0.03 * u * u;
        let tooth = crown.max((up - high).max(-0.30 - up)) + 0.03 * rough(p * 9.0, 253);
        o = add(o, mat::BONE, tooth + worn(p));
        // la zanna, sfalsata di mezzo dente
        let b = b + 0.5 * TAU / N;
        let way = vec3(0.0, b.cos(), b.sin());
        let l = 0.30 * (1.0 + 0.4 * h(i, 255));
        let c = way * 0.47 + Vec3::X * 0.30;
        o = add(o, mat::BONE, horn(p, c, c - way * l * 0.4 + Vec3::X * 0.12, c - way * l - Vec3::X * 0.04, 0.085) + worn(p));
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Tre vertebre diverse, testa, coda, mozzo, la costa di destra e di sinistra, il budello che tiene lo stomaco, la
/// vertebra che porta i nodi, il nodo intero e quello strappato, e la mola.
pub(super) const KINDS: usize = 13;
pub(super) fn shapes() -> &'static [Grid; KINDS] {
    static MODEL: OnceLock<[Grid; KINDS]> = OnceLock::new();
    MODEL.get_or_init(|| {
        // è grande dieci metri: cinque centimetri di dettaglio bastano, e con la metà costerebbe il quadruplo
        let carve = |size: f32, lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3) -> Shape + Sync)| {
            let mut g = Grid::sculpt_fine(lo, hi, size, if size < 0.055 { 3 } else { 2 }, f);
            g.tidy();
            g
        };
        let (lo, hi) = (vec3(-1.9, -1.1, -1.2), vec3(1.9, 1.5, 1.4));
        std::array::from_fn(|i| match i {
            0..3 => carve(0.10, lo, hi, &move |p| link(p, i, false)),
            3 => carve(0.10, vec3(-1.9, -1.1, -2.7), vec3(1.9, 1.5, 1.4), &head),
            4 => carve(0.10, lo, vec3(1.9, 1.5, 1.7), &tail),
            5 => carve(0.08, vec3(-1.2, -2.2, -2.2), vec3(1.2, 2.2, 2.2), &hub),
            8 => carve(0.10, vec3(-0.6, -0.6, -1.7), vec3(0.6, 0.6, 1.7), &|p| {
                let thin = 0.24 + 0.05 * (p.z * 5.0).sin();
                let d = cap(p, vec3(0.05, 0.10, -1.3), vec3(-0.05, -0.05, 1.3), thin, thin + 0.05);
                let d = d - 0.02 * strands(p.y.atan2(p.x) + p.z * 1.5, p.z, 7.0) - 0.02 * veins(p);
                (if d < 0.0 { mat::MUSCLE_Z } else { mat::AIR }, d)
            }),
            9 => carve(0.10, lo, hi, &|p| link(p, 1, true)),
            10 | 11 => carve(0.06, vec3(-0.5, -0.9, -0.9), vec3(0.9, 0.9, 0.9), &move |p| knot(p, i == 11)),
            12 => carve(0.05, vec3(-0.2, -1.0, -1.0), vec3(1.0, 1.0, 1.0), &mill),
            _ => {
                let s = if i == 6 { 1.0 } else { -1.0 };
                let (lo, hi) = (vec3(-0.5, -2.4, -0.5), vec3(1.2, 0.6, 0.6));
                let (lo, hi) = if s > 0.0 { (lo, hi) } else { (vec3(-hi.x, lo.y, lo.z), vec3(-lo.x, hi.y, hi.z)) };
                carve(0.08, lo, hi, &move |p| spoke(p * vec3(s, 1.0, 1.0), 2.05))
            }
        })
    })
}
/// Dove si attacca la costa di destra sulla vertebra.
pub(super) const JOINT: Vec3 = Vec3::new(1.0, -0.36, 0.0);
/// Le vertebre che portano un nodo per lato. Rotti tutti e tre, il morso cede.
pub(super) const KNOTS: [usize; 3] = [3, 8, 13];

pub struct Macina {
    pub parts: Vec<Body>,
    /// Da quale stampo viene ogni pezzo: serve solo al Mantice.
    pub kinds: Vec<usize>,
}
impl World {
    /// Ferma, per guardarla. `open` = srotolata: la testa sta in `at` e il corpo le va dietro serpeggiando. `torn` = quanti
    /// nodi sono già strappati.
    pub fn show_macina(&mut self, at: Vec3, yaw: f32, open: bool, torn: usize) {
        let turn = Quat::from_rotation_y(yaw);
        let mut all: Vec<(usize, Vec3, Quat)> = vec![];
        for k in 0..LINKS {
            let kind = if k == 0 { 3 } else if k == LINKS - 1 { 4 } else if KNOTS.contains(&k) { 9 } else { k % 3 };
            let (pos, rot) = if open {
                let path = |s: f32| vec3(1.5 * (s * 0.42).sin() * (s / 6.0).min(1.0), 0.0, s);
                let s = k as f32 * PITCH;
                let way = path(s + 0.1) - path(s - 0.1);
                let here = self.soil.on(at + turn * path(s));
                // cammina a onde, e la testa si alza a cercare
                let rise = WALK + 0.10 * (s * 1.1).sin() + 0.9 * (1.0 - s / 3.6).max(0.0).powi(2);
                let nod = if k < 3 { 0.05 - 0.10 * k as f32 } else { 0.0 };
                (here + Vec3::Y * rise, turn * Quat::from_rotation_y(way.x.atan2(way.z)) * Quat::from_rotation_x(nod))
            } else {
                let a = TAU * k as f32 / LINKS as f32;
                let mid = self.soil.on(at) + Vec3::Y * (RING + 0.80);
                (mid + turn * vec3(0.0, a.cos(), a.sin()) * RING, turn * Quat::from_rotation_x(a))
            };
            all.push((kind, pos, rot));
            if let Some(n) = KNOTS.iter().position(|n| *n == k) {
                for s in [1.0, -1.0] {
                    let flip = if s > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
                    all.push((if n < torn { 11 } else { 10 }, pos + rot * (KNOT * vec3(s, 1.0, 1.0)), rot * flip));
                }
            }
            if k == 0 || k == LINKS - 1 {
                continue;
            }
            for (kind, s) in [(6, 1.0), (7, -1.0)] {
                let (fold, sway) = if open {
                    // un'onda di passi corre lungo il corpo
                    let w = k as f32 * 0.9 + if s > 0.0 { 0.0 } else { PI };
                    (0.16 + 0.16 * w.sin().max(0.0), 0.38 * w.cos())
                } else {
                    // chiusa, le coste stringono il mozzo
                    (-0.32, 0.0)
                };
                let lean = Quat::from_rotation_z(s * fold) * Quat::from_rotation_x(sway);
                all.push((kind, pos + rot * (JOINT * vec3(s, 1.0, 1.0)), rot * lean));
            }
        }
        // srotolata, si trascina dietro lo stomaco, legato alla coda da un budello
        if open {
            let (_, end, rot) = *all.iter().find(|a| a.0 == 4).unwrap();
            let hub = self.soil.on(end + rot * vec3(0.3, 0.0, 4.6)) + Vec3::Y * 1.55;
            all.push((5, hub, rot * Quat::from_rotation_z(0.22)));
            let (from, to) = (end + rot * vec3(0.0, 0.0, 0.8), hub - rot * Vec3::Z * 1.2);
            all.push((8, (from + to) * 0.5, Quat::from_rotation_arc(Vec3::Z, (to - from).normalize())));
        } else {
            all.push((5, self.soil.on(at) + Vec3::Y * (RING + 0.80), turn));
        }
        // le due mole, una per lato
        let (_, mid, rot) = *all.iter().find(|a| a.0 == 5).unwrap();
        all.push((12, mid, rot * Quat::from_rotation_x(0.2)));
        all.push((12, mid, rot * Quat::from_rotation_y(PI)));
        let parts = all.into_iter().map(|(kind, pos, rot)| {
            self.ids += 1;
            Body::new(self.ids, shapes()[kind].clone(), Pose::from_parts(pos, rot))
        });
        let parts = parts.collect();
        self.macine.push(Macina { parts, kinds: vec![] });
    }
}
