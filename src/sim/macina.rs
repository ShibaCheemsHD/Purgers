//! La Macina: una spina dorsale lunga come una via che si morde la coda e rotola. Fuori, sul battistrada, le spine delle
//! vertebre; dentro, le coste piegate verso il mozzo come raggi, e in mezzo lo stomaco che tritura ciò che la ruota
//! raccoglie. Quando il morso cede si srotola, e le stesse coste sono le zampe di un millepiedi. Per ora è solo la forma,
//! ferma: si vede nel campione (`--prova campione --macina`).
use super::carnal::{flesh, over, veins};
use super::flayed::strands;
use super::model::{add, cap, ell, horn};
use super::skinned::{Shape, h, muscle, rough, worn};
use super::voxel::{Grid, mat};
use super::{Body, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Vertebre in tutto, testa e coda comprese, e quanto ne separa due.
pub(super) const LINKS: usize = 17;
const PITCH: f32 = 1.42;
/// Raggio della ruota dove passano le vertebre: fuori sporgono ancora le spine, per circa un metro.
pub(super) const RING: f32 = LINKS as f32 * PITCH / TAU;
/// Quanto sta alta da terra la spina quando cammina srotolata.
const WALK: f32 = 2.05;

/// Una vertebra col suo tratto di carne. `y` è fuori dalla ruota (il dorso), `-z` è verso la testa. `kind` cambia i dettagli.
fn link(p: Vec3, kind: usize) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    const X: Vec3 = Vec3::X;
    const Y: Vec3 = Vec3::Y;
    let s = kind as i32 * 17;
    let core = cap(p, vec3(0.0, -0.05, -0.70), vec3(0.0, -0.05, 0.70), 0.42, 0.42);
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let list = [
        // le due corde del dorso, che stringono la ruota o la distendono
        muscle(vec3(0.30, 0.34, -0.92), vec3(0.30, 0.34, 0.86), Y, 0.25, 1.2, 9.0),
        muscle(vec3(0.56, 0.16, -0.84), vec3(0.54, 0.18, 0.90), X, 0.22, 1.2, 8.0),
        // i fianchi, in diagonale da una vertebra alla costa di quella dopo
        muscle(vec3(0.40, 0.20, -0.72), vec3(0.72, -0.26, 0.62), X, 0.21, 1.4, 7.0),
        muscle(vec3(0.56, -0.40, -0.78), vec3(0.44, -0.34, 0.80), X, 0.24, 1.2, 8.0),
        // il ventre
        muscle(vec3(0.20, -0.50, -0.84), vec3(0.22, -0.50, 0.84), -Y, 0.25, 1.3, 8.0),
        // la spalla della costa
        muscle(vec3(0.42, 0.30, 0.10), vec3(1.02, -0.02, 0.0), Y, 0.22, 1.1, 7.0),
        muscle(vec3(0.38, -0.46, 0.06), vec3(1.00, -0.18, 0.0), -Y, 0.20, 1.1, 7.0),
    ];
    o = over(o, flesh(q, 2.2, &list));
    let meat = o.1;
    // la vertebra: corpo, due ali ai lati, e una spina larga e consumata che fa da battistrada
    let blunt = 0.92 + 0.10 * h(s, 3);
    let chip = 0.05 * rough(p * 4.0, 11 + kind as u32);
    let t = ((p.y - 0.30) / (blunt - 0.30)).clamp(0.0, 1.0);
    let half = vec2(0.17 + 0.20 * t * t, 0.24 + 0.16 * t);
    let blade = vec2(p.x / half.x, (p.z - 0.05 - 0.10 * t) / half.y);
    let blade = (blade.x.abs().powi(3) + blade.y.abs().powi(3)).powf(1.0 / 3.0) - 1.0;
    let blade = (blade * 0.20).max(p.y - blunt - 0.06 * (p.z * 7.0 + s as f32).sin()).max(0.10 - p.y) - chip * 0.6;
    // un solco in cima: due labbri d'osso, come uno zoccolo
    let cleft = vec2(p.x + 0.03 * h(s, 5), (p.y - blunt - 0.02) * 0.45).length() - 0.085;
    o = add(o, mat::BONE, blade.max(-cleft) + worn(p) * 2.0);
    for (k, z) in [-0.42, 0.52].into_iter().enumerate() {
        let k = k as i32 + s;
        let tip = vec3(0.50 + 0.10 * h(k, 7), 0.80 + 0.14 * h(k, 8), z + 0.22);
        o = add(o, mat::BONE, horn(q, vec3(0.16, 0.30, z), vec3(0.34, 0.66, z - 0.06), tip, 0.125) + worn(p) * 1.6);
    }
    let wing = horn(q, vec3(0.20, 0.10, 0.0), vec3(0.78, 0.30, -0.05), vec3(1.12, 0.02, 0.06), 0.17);
    o = add(o, mat::BONE, wing + worn(p) * 1.6);
    // l'osso affiora anche sotto, fra i muscoli del ventre
    o = add(o, mat::BONE, ell(p, vec3(0.0, -0.56, 0.0), vec3(0.17, 0.20, 0.42)) + worn(p) * 1.6);
    // tendini di traverso, tesi fra una vertebra e l'altra
    for z in [-0.62, 0.66] {
        let tie = vec2(meat.max(-0.06), (p.z - z - 0.12 * (p.y * 3.0 + s as f32).sin()) * 0.7).length() - 0.042;
        o = add(o, mat::SINEW, tie);
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Una costa: raggio della ruota da chiusa, zampa da aperta. L'origine è l'attaccatura, a destra.
fn spoke(p: Vec3, long: f32) -> Shape {
    let knee = vec3(0.52, -0.42, -0.04);
    let tip = vec3(0.02, -long, 0.10);
    let low = horn(p, knee + vec3(-0.03, 0.10, 0.0), vec3(0.62, -0.62 * long, -0.10), tip, 0.150);
    // una lama: più larga che spessa, coi segni di ciò che ha tritato
    let nick = 0.05 * (0.5 - (rough(vec3(p.x * 2.0, p.y * 7.0, p.z * 2.0), 41)).abs() * 7.0).max(0.0);
    let mut o = (mat::AIR, 0.2);
    o = add(o, mat::BONE, low + nick + worn(p) * 1.6);
    let up = horn(p, vec3(-0.10, 0.02, 0.0), vec3(0.42, 0.14, 0.0), knee, 0.150);
    o = add(o, mat::BONE, up + worn(p) * 1.6);
    o = add(o, mat::BONE, ell(p, knee, vec3(0.19, 0.20, 0.18)) + worn(p) * 1.6);
    // uno sperone di dietro al ginocchio
    o = add(o, mat::BONE, horn(p, knee, knee + vec3(0.22, 0.10, 0.12), knee + vec3(0.34, 0.34, 0.24), 0.11) + worn(p) * 1.6);
    let down = vec3(0.56, -0.52 * long, -0.06);
    let list = [
        muscle(vec3(-0.12, 0.14, 0.02), knee + vec3(0.02, 0.12, 0.0), Vec3::Y, 0.17, 1.2, 7.0),
        muscle(vec3(-0.12, -0.12, 0.0), knee + vec3(-0.06, -0.10, 0.0), Vec3::NEG_Y, 0.17, 1.2, 7.0),
        muscle(knee + vec3(-0.08, 0.02, 0.10), down + vec3(-0.02, 0.0, 0.03), vec3(-0.6, 0.0, 1.0), 0.15, 1.3, 6.0),
        muscle(knee + vec3(-0.08, 0.02, -0.10), down + vec3(-0.02, 0.12, -0.04), vec3(-0.6, 0.0, -1.0), 0.14, 1.3, 6.0),
    ];
    o = over(o, flesh(p, 2.0, &list));
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// La testa: niente faccia. Una vertebra che finisce in due ganci d'osso e una gola, fatta per afferrare la coda.
fn head(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o = link(vec3(p.x, p.y, p.z.max(-0.30) + 0.02), 0);
    if p.z < -0.30 {
        o = (mat::AIR, o.1.max(-0.30 - p.z).max(0.02));
    }
    let list = [
        muscle(vec3(0.34, 0.30, 0.30), vec3(0.72, 0.16, -0.92), vec3(0.6, 1.0, 0.0), 0.30, 1.1, 9.0),
        muscle(vec3(0.34, -0.30, 0.30), vec3(0.74, -0.14, -0.92), vec3(0.6, -1.0, 0.0), 0.30, 1.1, 9.0),
        muscle(vec3(0.10, 0.46, 0.30), vec3(0.14, 0.46, -0.80), Vec3::Y, 0.24, 1.2, 8.0),
        muscle(vec3(0.12, -0.52, 0.30), vec3(0.14, -0.50, -0.80), Vec3::NEG_Y, 0.24, 1.2, 8.0),
    ];
    let skull = ell(p, vec3(0.0, 0.0, -0.36), vec3(0.62, 0.52, 0.66));
    o = over(o, (if skull < 0.0 { mat::FLESH } else { mat::AIR }, skull));
    o = over(o, flesh(q, 2.2, &list));
    // la gola
    let hole = ell(p, vec3(0.0, 0.0, -1.10), vec3(0.42, 0.38, 0.70));
    if hole < 0.0 && o.1 < 0.0 || -hole > o.1 {
        o = (if -hole.max(o.1) < 0.10 && hole > -0.0 { o.0 } else { mat::AIR }, o.1.max(-hole));
    }
    let rim = ell(p, vec3(0.0, 0.0, -1.10), vec3(0.47, 0.43, 0.76)).max(-hole).max(-0.98 - p.z);
    o = add(o, mat::MAW, rim);
    // i ganci: la mandibola aperta in due, coi denti rivolti all'indietro
    let bite = |t: f32| vec3(0.62, 0.0, -0.50).lerp(vec3(1.62, 0.12, -1.35), t).lerp(vec3(1.62, 0.12, -1.35).lerp(vec3(0.22, -0.06, -2.25), t), t);
    o = add(o, mat::BONE, horn(q, bite(0.0), vec3(1.62, 0.12, -1.35), bite(1.0), 0.29) + worn(p) * 2.0);
    for k in 0..4 {
        let c = bite(0.30 + 0.18 * k as f32);
        o = add(o, mat::BONE, horn(q, c, c + vec3(-0.16, 0.0, 0.02), c + vec3(-0.32, 0.03, 0.16), 0.10) + worn(p));
    }
    // attorno alla gola una corona di denti corti, che tengono il pomo mentre i ganci tirano
    for k in 0..9 {
        let a = PI * (k as f32 + 0.5) / 9.0;
        let c = vec3(0.50 * a.sin(), 0.46 * a.cos(), -0.86);
        let tip = vec3(0.24 * a.sin(), 0.22 * a.cos(), -1.16 - 0.10 * h(k, 61));
        o = add(o, mat::BONE, horn(q, c, vec3(c.x, c.y, -1.10), tip, 0.095) + worn(p));
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// La coda: si stringe in un collo e finisce in una testa d'osso, il pomo che la bocca afferra.
fn tail(p: Vec3) -> Shape {
    let t = ((p.z + 0.2) / 0.9).clamp(0.0, 1.0);
    let k = 1.0 - 0.50 * t * t * (3.0 - 2.0 * t);
    let mut o = link(vec3(p.x / k, p.y / k, p.z), 2);
    o.1 *= k;
    if p.z > 0.72 {
        o = (mat::AIR, o.1.max(p.z - 0.72).max(0.02));
    }
    o = add(o, mat::SINEW, cap(p, vec3(0.0, 0.0, 0.40), vec3(0.0, 0.0, 1.0), 0.24, 0.17) - 0.012 * strands(p.y.atan2(p.x), p.z, 7.0));
    o = add(o, mat::BONE, ell(p, vec3(0.0, 0.0, 1.10), vec3(0.34, 0.32, 0.30)) + 0.05 * rough(p * 3.0, 71) + worn(p) * 2.0);
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Il mozzo: lo stomaco, preso fra le punte delle coste. Ai due lati la bocca vera, aperta, con un anello di denti che
/// girano con la ruota; sotto la pelle tesa premono le pietre che ha ingoiato.
fn hub(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let r = vec2(p.y, p.z).length();
    let a = p.z.atan2(p.y);
    // a spicchi, stretti dalle punte delle coste
    let pinch = 0.10 * (a * (LINKS - 2) as f32 * 0.5).cos().abs().powi(3);
    let wide = 1.02;
    let body = ell(p, Vec3::ZERO, vec3(wide, 1.78, 1.78)) + pinch * (r / 1.7).powi(2);
    let lump = |k: i32| {
        let b = TAU * (k as f32 + 0.4 * h(k, 51)) / 9.0;
        vec3(0.55 * (h(k, 52)), 1.50 * b.cos(), 1.50 * b.sin())
    };
    let mut skin = body;
    for k in 0..9 {
        let d = ell(p, lump(k), vec3(0.30, 0.32, 0.34) * (1.0 + 0.3 * h(k, 53)));
        let w = (0.5 + 0.5 * (skin - d) / 0.16).clamp(0.0, 1.0);
        skin = skin + (d - skin) * w - 0.16 * w * (1.0 - w);
    }
    let skin = skin - 0.030 * strands(a * 1.0, r * 0.6, 26.0) - 0.020 * veins(p * 0.8);
    let mut o = (if skin < 0.0 { mat::MUSCLE } else { mat::AIR }, skin);
    // la bocca di ogni lato: un imbuto profondo
    let deep = ((q.x - 0.20) / 0.95).clamp(0.0, 1.0);
    let gape = 0.34 + 0.52 * deep * deep + 0.03 * (a * 11.0).sin();
    let hole = (r - gape).max(0.20 - q.x) * 0.8;
    let lip = vec2(r - 0.98, q.x - 0.92).length() - 0.19 - 0.03 * (a * 22.0).cos();
    o = add(o, mat::MUSCLE, lip);
    if -hole > o.1 {
        o = (if hole > 0.0 && o.1 < 0.0 { o.0 } else { mat::AIR }, o.1.max(-hole));
    }
    if o.1 < 0.0 && hole < 0.09 {
        o.0 = mat::MAW;
    }
    // due giri di denti, piegati verso il fondo
    for (n, at, x, l) in [(18, 0.90, 0.98, 0.46), (13, 0.58, 0.56, 0.34)] {
        let k = (a / TAU * n as f32).round();
        for j in [-1.0, 0.0, 1.0] {
            let b = (k + j) * TAU / n as f32;
            let way = vec3(0.0, b.cos(), b.sin());
            let l = l * (1.0 + 0.35 * h((k + j).rem_euclid(n as f32) as i32, 57 + n));
            let root = way * (at + 0.06) + Vec3::X * x;
            o = add(o, mat::BONE, horn(q, root, root - way * l * 0.5 + Vec3::X * 0.06, root - way * l - Vec3::X * 0.10, 0.090) + worn(p));
        }
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Tre vertebre diverse, testa, coda, mozzo, la costa di destra e di sinistra, e il budello che tiene lo stomaco.
const KINDS: usize = 9;
fn shapes() -> &'static [Grid; KINDS] {
    static MODEL: OnceLock<[Grid; KINDS]> = OnceLock::new();
    MODEL.get_or_init(|| {
        const SIZE: f32 = 0.10;
        let carve = |lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3) -> Shape + Sync)| {
            let mut g = Grid::sculpt_fine(lo, hi, SIZE, 4, f);
            g.tidy();
            g
        };
        std::array::from_fn(|i| match i {
            0..3 => carve(vec3(-1.4, -1.0, -1.1), vec3(1.4, 1.2, 1.1), &move |p| link(p, i)),
            3 => carve(vec3(-1.6, -1.0, -2.5), vec3(1.6, 1.3, 1.1), &head),
            4 => carve(vec3(-1.4, -1.0, -1.1), vec3(1.4, 1.2, 1.6), &tail),
            5 => carve(vec3(-1.5, -2.2, -2.2), vec3(1.5, 2.2, 2.2), &hub),
            8 => carve(vec3(-0.6, -0.6, -1.7), vec3(0.6, 0.6, 1.7), &|p| {
                let thin = 0.24 + 0.05 * (p.z * 5.0).sin();
                let d = cap(p, vec3(0.05, 0.10, -1.3), vec3(-0.05, -0.05, 1.3), thin, thin + 0.05);
                let d = d - 0.02 * strands(p.y.atan2(p.x) + p.z * 1.5, p.z, 7.0);
                (if d < 0.0 { mat::MUSCLE_Z } else { mat::AIR }, d)
            }),
            _ => {
                let s = if i == 6 { 1.0 } else { -1.0 };
                let (lo, hi) = (vec3(-0.4, -2.3, -0.5), vec3(1.2, 0.5, 0.6));
                let (lo, hi) = if s > 0.0 { (lo, hi) } else { (vec3(-hi.x, lo.y, lo.z), vec3(-lo.x, hi.y, hi.z)) };
                carve(lo, hi, &move |p| spoke(p * vec3(s, 1.0, 1.0), 2.0))
            }
        })
    })
}
/// Dove si attacca la costa di destra sulla vertebra.
const JOINT: Vec3 = Vec3::new(1.0, -0.06, 0.0);

pub struct Macina {
    pub parts: Vec<Body>,
}
impl World {
    /// Ferma, per guardarla. `open` = srotolata: la testa sta in `at` e il corpo le va dietro serpeggiando.
    pub fn show_macina(&mut self, at: Vec3, yaw: f32, open: bool) {
        let turn = Quat::from_rotation_y(yaw);
        let mut all: Vec<(usize, Vec3, Quat)> = vec![];
        for k in 0..LINKS {
            let kind = if k == 0 { 3 } else if k == LINKS - 1 { 4 } else { k % 3 };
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
                    (-0.26, 0.0)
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
        let parts = all.into_iter().map(|(kind, pos, rot)| {
            self.ids += 1;
            Body::new(self.ids, shapes()[kind].clone(), Pose::from_parts(pos, rot))
        });
        let parts = parts.collect();
        self.macine.push(Macina { parts });
    }
}
