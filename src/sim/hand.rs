//! La Mano: scende dalle nuvole, schiaccia una zona col palmo e se ne va. Lascia la sua impronta.
//!
//! Una sola per volta, un'attesa in cui bisogna resistere, un segno sulla mappa.
use super::miracle::Foe;
use super::model::{add, both, bx, cap, disc, ell, groove, hoop};
use super::soil::Scar;
use super::voxel::{Grid, mat};
use super::flayed::flat;
use super::{Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Secondi di ogni momento: attesa sotto le nuvole, caduta, palmo a terra, risalita.
pub const CALL: f32 = 2.0;
const FALL: f32 = 0.22;
const PRESS: f32 = 0.60;
const LIFT: f32 = 1.3;
/// Trasformata: quanti pugni, per quanti secondi, entro quanti metri dal centro; e i tempi di un pugno: giù, a terra, su.
const FISTS: usize = 6;
const BARRAGE: f32 = 5.0;
const ZONE: f32 = 8.5;
const JAB: (f32, f32, f32) = (0.12, 0.06, 0.30);
/// Dove aspettano fra un pugno e l'altro.
const GUARD: f32 = 12.5;
/// Quota da cui compare e quota da cui si lancia.
const SKY: (f32, f32) = (46.0, 12.0);
/// Quanto si tira su prima di cadere.
const RISE: f32 = 4.0;
/// Profondità dell'impronta, e altezza dell'argine.
const DEEP: f32 = 1.7;
const RIM: f32 = 0.7;
/// Le misure della forma qui sotto valgono per una mano di 11 metri: questa è la mano vera.
pub const S: f32 = 1.2;
/// Le distanze attorno alla mano sono state trovate a 1,5: crescono con lei.
pub const R: f32 = S / 1.5;
/// Danno del palmo: 1 è uno scorticato intero.
const CRUSH: f32 = 9.0;
/// Fin dove è pericoloso stare: il cerchio dell'avviso.
pub const HARM: f32 = 9.0;
/// Fin dove la botta sbalza via, senza ferire.
pub const WAVE: f32 = 14.0;
/// Quanto lontano da chi la chiama cade come minimo: le dita puntano verso di lui e arrivano a nove metri dal palmo,
/// poi serve lo spazio per non essere sbalzati.
pub const CLEAR: f32 = 15.0;
/// A che velocità corre.
const RUSH: f32 = 60.0;
/// Nemici colpiti al massimo in un passo: gli altri al passo dopo.
const MOST: usize = 8;

/// Dove nasce ogni dito nel palmo, quanto è lungo, quanto è grosso.
pub const FINGERS: [(Vec3, f32, f32); 4] = [
    (vec3(-2.02, 0.05, -2.10), 3.7, 0.60),
    (vec3(-0.70, 0.12, -2.45), 4.7, 0.68),
    (vec3(0.68, 0.12, -2.50), 5.0, 0.70),
    (vec3(2.02, 0.05, -2.25), 4.3, 0.66),
];
pub const THUMB: (Vec3, f32, f32) = (vec3(2.35, -0.15, 1.05), 3.9, 0.76);
pub const WRIST: Vec3 = vec3(0.0, 0.10, 2.55);
/// Quanta parte del dito è la prima falange.
pub const KNUCKLE: f32 = 0.54;

pub enum Sign {
    Call { at: Vec3 },
    Slam { at: Vec3, dir: Vec3 },
    Lift { at: Vec3 },
    /// Uno dei pugni della raffica.
    Jab { at: Vec3 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Call,
    Fall,
    Press,
    Lift,
}

pub struct Hand {
    pub t: f32,
    pub phase: Phase,
    /// Punto a terra sotto il palmo, e verso in cui guarda chi l'ha chiamata.
    pub at: Vec3,
    pub dir: Vec3,
    /// Il centro di dove picchia la raffica.
    zone: Vec3,
    /// Quota del terreno com'era prima di passarci.
    base: f32,
    /// Un pugno della raffica: quale, e da quanto è stato chiamato. La manata che la chiude non lo è.
    pub jab: Option<(usize, f32)>,
    pose: Pose,
    scar: Scar,
    /// Chi è già stato preso, e a che passo.
    seen: BTreeMap<u32, u32>,
    from: Pose,
    pub bodies: Vec<Body>,
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Il palmo in giù, con le dita verso `dir`.
fn prone(dir: Vec3) -> Quat {
    let z = -dir;
    Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(z), Vec3::Y, z))
}
// ---------------------------------------------------------------------- forma

type Shape = (u8, f32);
const NONE: Shape = (0, 9.0);

fn shell(d: f32, a: f32, b: f32) -> f32 {
    both(d - b, a - d)
}
/// Occhio incassato in una palpebra d'acciaio, sul dorso.
fn eye(mut o: Shape, p: Vec3, c: Vec3, r: f32) -> Shape {
    let e = p - c;
    if e.length() > r * 2.2 {
        return o;
    }
    let slit = e.x.abs() - r * 0.62 * (1.0 - (e.z / (r * 1.12)).powi(2)).max(-0.5);
    let lid = both(ell(e, Vec3::ZERO, vec3(r * 1.05, r * 0.62, r * 1.42)), -e.y - r * 0.4);
    o = add(o, mat::STEEL, lid.max(-slit * 0.8));
    if slit < 0.0 && lid < 0.05 {
        let ball = e.length() - r * 0.56;
        let l = vec2(e.x, e.z).length();
        let m = match l / r {
            v if v < 0.16 => mat::DARK,
            v if v < 0.40 => mat::VISOR,
            _ => mat::TAPE,
        };
        o = (if ball < 0.0 { m } else { mat::AIR }, ball.max(slit * 0.8).max(-0.1));
    }
    o
}

/// Una falange, dall'articolazione in poi lungo -z.
fn phalanx(p: Vec3, long: f32, r: f32, last: bool) -> Shape {
    let end = vec3(0.0, if last { -0.10 } else { 0.0 }, -long);
    let tip = if last { r * 0.74 } else { r * 0.90 };
    let core = cap(p, Vec3::ZERO, end, r, tip);
    let creases = 0.05 * (p.z * 7.0).sin().max(0.0) * (-p.y / r).clamp(0.0, 1.0);
    let mut o = add(NONE, mat::HIDE, core + creases);
    // piastra di smalto sul dorso, con l'orlo d'ottone
    let (a, b) = (-long * 0.16, -long * if last { 0.99 } else { 0.86 });
    let lid = both((p.z - (a + b) * 0.5).abs() - (a - b) * 0.5, r * 0.10 - p.y);
    let seam = groove(p.z - (a * 0.45 + b * 0.55), 0.05, 0.07);
    o = add(o, mat::ARMOR, both(shell(core, -0.10, 0.17), lid) + seam);
    o = add(o, mat::BRASS, both(shell(core, -0.10, 0.22), both(lid, (p.z - b - 0.10).abs() - 0.08)));
    for s in [-1.0, 1.0] {
        o = add(o, mat::STEEL, (p - vec3(s * r * 0.80, r * 0.62, a - 0.20)).length() - 0.11);
    }
    // nocca
    let ball = ell(p, vec3(0.0, r * 0.36, 0.0), vec3(r * 1.02, r * 0.92, r * 0.86));
    o = add(o, mat::STEEL, both(ball, -p.y - r * 0.05));
    if last {
        // unghia di ferro: di taglio raschia
        let nail = bx(p, vec3(0.0, r * 0.30, -long - r * 0.42), vec3(r * 0.50, 0.10, r * 0.55), 0.06);
        o = add(o, mat::STEEL, nail);
    }
    o
}

/// Il palmo: guantone di cuoio, dorso corazzato con un occhio, e in mezzo il buco da cui esce la luce.
fn palm(p: Vec3) -> Shape {
    let taper = 1.0 - 0.10 * ((p.z + 0.5) / 2.6).clamp(-1.0, 1.0);
    let q = vec3(p.x / taper, p.y, p.z);
    let core = bx(q, vec3(0.0, 0.0, 0.05), vec3(2.62, 0.86, 2.55), 0.62);
    // cuscinetti sotto le dita e sotto il pollice
    let pads = FINGERS.iter().map(|f| ell(p, f.0 + vec3(0.0, -0.62, 0.55), vec3(0.66, 0.42, 0.70)));
    let heel = ell(p, vec3(1.65, -0.60, 1.10), vec3(1.10, 0.62, 1.55)).min(ell(
        p,
        vec3(-1.45, -0.62, 1.20),
        vec3(0.95, 0.52, 1.45),
    ));
    let under = pads.fold(heel, f32::min);
    let folds = 0.05 * ((p.z * 2.2 + (p.x * 0.8).sin()) * 3.0).sin().max(0.0) * (p.y < 0.0) as i32 as f32;
    let mut o = add(NONE, mat::HIDE, super::model::blend(core, under, 0.25) + folds);
    // il chiodo è passato da qui: orlo d'ottone, dentro la luce
    let l = vec2(p.x, p.z).length();
    o = add(o, mat::BRASS, hoop(p, vec3(0.0, -0.90, 0.0), Vec3::Y, 0.78, 0.15));
    if l < 0.70 && p.y < -0.40 {
        o = (if p.y > -0.62 { mat::FIRE } else { mat::AIR }, (-0.62 - p.y).max(l - 0.70).max(-0.1));
    }
    // dorso: quattro lamelle che corrono verso le nocche, chiuse da un bordo
    let edge = both(q.x.abs() - 2.52, (p.z - 0.05).abs() - 2.40);
    let ribs = 0.10 * ((q.x + 2.68) / 1.34 * std::f32::consts::PI).sin().abs();
    let line = groove((q.x + 0.01).abs().min((q.x.abs() - 1.34).abs()), 0.06, 0.12);
    o = add(o, mat::ARMOR, both(both(shell(core, -0.10, 0.20 + ribs), 0.12 - p.y), edge) + line);
    o = add(o, mat::BRASS, both(both(shell(core, -0.10, 0.34), 0.20 - p.y), (edge + 0.12).abs() - 0.10));
    o = eye(o, p, vec3(0.0, 1.02, 0.35), 1.22);
    for x in [-1.9f32, 1.9] {
        for z in [-1.7f32, 0.3, 2.0] {
            o = add(o, mat::STEEL, disc(p, vec3(x, 1.14, z), Vec3::Y, 0.17, 0.10, 0.04));
        }
    }
    o
}

/// L'avambraccio, dal polso in poi lungo +z: un bracciale di smalto a quattro lame, e dopo il bracciale c'è solo luce.
fn arm(p: Vec3) -> Shape {
    let wide = 1.30 + 0.62 * ((p.z - 0.8) / 6.0).clamp(0.0, 1.0).powf(1.2);
    let core = (vec2(p.x, p.y * 1.10).length() - wide) * 0.9;
    let a = (p.y * 1.10).atan2(p.x);
    let mut o = add(NONE, mat::HIDE, both(core + 0.05 * (p.z * 5.0).sin(), (p.z - 0.4).abs() - 1.2));
    // sotto lo smalto, tubi di ghisa
    let ribs = 0.10 * (a * 14.0).sin().abs();
    o = add(o, mat::CAST, both(core - 0.02 + ribs, (p.z - 3.6).abs() - 2.7));
    // quattro lame che verso la spalla finiscono a punta, sempre più staccate dal braccio
    let part = (a / std::f32::consts::FRAC_PI_2 + 0.5).rem_euclid(1.0) - 0.5;
    let half = 0.43 * (1.0 - ((p.z - 4.2) / 4.6).max(0.0).powf(1.6));
    let flare = 0.30 * ((p.z - 3.0) / 5.0).clamp(0.0, 1.0).powi(2);
    let blade = both((part.abs() - half) * wide * 1.4, 1.35 - p.z);
    let skin = shell(core - flare, 0.0, 0.26);
    let slit = groove(part * wide * 1.5, 0.06, 0.08);
    o = add(o, mat::ARMOR, both(skin, blade) + slit);
    o = add(o, mat::BRASS, both(shell(core - flare, -0.02, 0.32), (blade + 0.09).abs() - 0.09));
    for z in [1.25f32, 3.6] {
        o = add(o, mat::BRASS, both(shell(core, -0.2, 0.40), (p.z - z).abs() - 0.20));
    }
    for k in 0..4 {
        let b = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
        let r = wide + 0.12;
        o = add(o, mat::STEEL, (p - vec3(b.cos() * r, b.sin() * r / 1.10, 3.6)).length() - 0.30);
    }
    // in fondo il braccio è vuoto: dentro è luce
    if p.z > 5.9 && core < -0.10 {
        o = (if p.z < 6.15 { mat::FIRE } else { mat::AIR }, (p.z - 6.15).max(core + 0.10).max(-0.1));
    }
    o
}

/// I dodici pezzi: palmo, prime e ultime falangi delle quattro dita, le due del pollice, avambraccio.
pub fn grids() -> &'static [Grid; 12] {
    static ALL: OnceLock<[Grid; 12]> = OnceLock::new();
    fn big(lo: Vec3, hi: Vec3, size: f32, f: impl Fn(Vec3) -> Shape + Sync) -> Grid {
        let real = |p: Vec3| {
            let (m, d) = f(p / S);
            (m, d * S)
        };
        Grid::sculpt(lo * S, hi * S, size * S, real).stamp()
    }
    ALL.get_or_init(|| {
        std::thread::scope(|s| {
            let jobs: [_; 12] = std::array::from_fn(|k| {
                s.spawn(move || {
                    let bone = |long: f32, r: f32, last: bool| {
                        let w = r + 0.35;
                        let lo = vec3(-w, -w, -long - r - 0.45);
                        big(lo, vec3(w, w, w), 0.065, |p| phalanx(p, long, r, last))
                    };
                    let of = |f: (Vec3, f32, f32), last: bool| {
                        bone(f.1 * if last { 1.0 - KNUCKLE } else { KNUCKLE }, f.2 * if last { 0.92 } else { 1.0 }, last)
                    };
                    match k {
                        0 => big(vec3(-3.0, -1.5, -3.2), vec3(3.2, 1.9, 3.0), 0.08, palm),
                        1..=4 => of(FINGERS[k - 1], false),
                        5..=8 => of(FINGERS[k - 5], true),
                        9 | 10 => of(THUMB, k == 10),
                        _ => big(vec3(-2.7, -2.5, -1.0), vec3(2.7, 2.5, 9.0), 0.095, arm),
                    }
                })
            });
            jobs.map(|j| j.join().unwrap())
        })
    })
}

/// Impronta vista dall'alto: metri dal bordo (dentro negativo), con le dita verso -y.
fn print(p: Vec2) -> f32 {
    let p = p / S;
    let q = (p - vec2(0.0, 0.05)).abs() - vec2(2.2, 2.1);
    let mut d = q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - 0.5;
    let line = |a: Vec2, b: Vec2, r: f32| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * t) - r
    };
    for (k, f) in FINGERS.iter().enumerate() {
        let a = vec2(f.0.x, f.0.z);
        d = d.min(line(a, a + Vec2::from_angle(splay(k)).rotate(vec2(0.0, -f.1)), f.2));
    }
    let a = vec2(THUMB.0.x, THUMB.0.z);
    d.min(line(a, a + vec2(0.75, -0.66) * THUMB.1, THUMB.2)) * S
}
/// Quanto ogni dito si apre di lato.
fn splay(k: usize) -> f32 {
    [-0.17, -0.05, 0.05, 0.17][k]
}

impl Hand {
    /// Mette ogni pezzo al suo posto: `curl` chiude le dita, `open` le allarga.
    fn bend(&mut self, curl: f32, open: f32) {
        let root = self.pose;
        let on = |at: Vec3, q: Quat| Pose::from_parts(root.transform_point(at * S), root.rotation * q);
        let mut all = Vec::with_capacity(12);
        all.push(root);
        let mut tips = vec![];
        let digit = |f: (Vec3, f32, f32), turn: Quat, a: f32, b: f32| {
            let first = on(f.0, turn * Quat::from_rotation_x(-a));
            let end = first.transform_point(Vec3::NEG_Z * f.1 * KNUCKLE * S);
            (first, Pose::from_parts(end, first.rotation * Quat::from_rotation_x(-b)))
        };
        for (k, f) in FINGERS.iter().enumerate() {
            // ogni dito a modo suo, o sembra un rastrello
            let own = 0.05 * ((self.t * 1.7 + k as f32 * 1.9).sin() + (k as f32 * 2.4).sin());
            let turn = Quat::from_rotation_y(-splay(k) * open);
            let (a, b) = digit(*f, turn, curl * (0.8 + own), curl * 1.1 + own + 0.04);
            all.push(a);
            tips.push(b);
        }
        all.append(&mut tips);
        let (a, b) = digit(THUMB, Quat::from_rotation_y(-0.85) * Quat::from_rotation_z(-0.35), curl * 0.5, curl * 0.7 + 0.1);
        all.extend([a, b]);
        // il braccio viene sempre dal cielo, comunque stia girato il palmo
        let back = root.rotation * Vec3::Z;
        let axis = (back * 0.55 + Vec3::Y - self.dir * 0.12).normalize();
        let x = (root.rotation * Vec3::X - axis * (root.rotation * Vec3::X).dot(axis)).normalize_or(Vec3::X);
        let arm = Quat::from_mat3(&Mat3::from_cols(x, axis.cross(x), axis));
        all.push(Pose::from_parts(root.transform_point(WRIST * S), arm));
        for (b, pose) in self.bodies.iter_mut().zip(all) {
            (b.prev, b.pose) = (b.pose, pose);
        }
    }
    /// Da dove esce la luce: la bocca della manica, e verso dove guarda.
    pub fn sleeve(&self) -> (Vec3, Vec3) {
        let arm = self.bodies[11].pose;
        (arm.transform_point(Vec3::Z * 6.4 * S), arm.rotation * Vec3::Z)
    }
    /// Il centro del palmo.
    pub fn heart(&self) -> Vec3 {
        self.pose.translation
    }
    /// Quanto manca all'urto, 1..0.
    pub fn dread(&self) -> f32 {
        match self.phase {
            Phase::Call => (1.0 - self.t / (CALL + FALL)).min(1.0),
            Phase::Fall => (FALL - self.t) / (CALL + FALL),
            _ => 0.0,
        }
    }
}

// ----------------------------------------------------------------------- mondo

/// Colpo sulle gole e sui portali che stanno sotto la Mano.
const FIST: Shot = Shot { way: Way::Pierce, radius: 1.2, wide: 1.4, power: 40.0, force: 14.0, pierce: 9.0, crack: 0.0, heat: 0.0 };

impl World {
    /// Chiama la Mano su un punto. Una alla volta.
    pub fn call_hand(&mut self, who: usize, at: Vec3) -> bool {
        if !self.hands.is_empty() {
            return false;
        }
        // chi chiama da sotto terra la fa cadere sulla volta
        let at = if self.soil.roofed(at) { self.soil.sky_on(at) } else { self.soil.on(at) };
        let dir = flat(at - self.players[who].pos).normalize_or(Vec3::NEG_Z);
        let plus = self.players[who].halo.blest(super::deck::Wonder::Hand);
        if plus {
            for n in 0..FISTS {
                let h = self.raise_hand(at, dir, Some((n, 0.0)), 0.0);
                self.hands.push(h);
            }
        }
        // dopo la raffica, la manata
        let h = self.raise_hand(at, dir, None, if plus { -BARRAGE } else { 0.0 });
        self.hands.push(h);
        self.ev.push(Ev::Hand(Sign::Call { at }));
        true
    }
    fn raise_hand(&mut self, at: Vec3, dir: Vec3, jab: Option<(usize, f32)>, t: f32) -> Hand {
        let pose = Pose::from_parts(at + Vec3::Y * SKY.0, prone(dir));
        let bodies = grids()
            .iter()
            .map(|g| {
                self.ids += 1;
                Body::new(self.ids, g.clone(), pose)
            })
            .collect();
        let mut h = Hand {
            t,
            phase: Phase::Call,
            at,
            dir,
            zone: at,
            base: at.y,
            jab,
            pose,
            scar: Scar { deep: DEEP, rim: RIM, ..Default::default() },
            seen: BTreeMap::new(),
            from: pose,
            bodies,
        };
        h.bend(0.1, 1.2);
        h.bodies.iter_mut().for_each(|b| b.prev = b.pose);
        h
    }
    /// Un pugno della raffica: aspetta in cielo, e per cinque secondi picchia chi trova nella zona.
    fn run_jab(&mut self, h: &mut Hand, (n, age): (usize, f32), out: &mut Out) -> bool {
        let age = age + DT;
        h.jab = Some((n, age));
        h.t += DT;
        let first = CALL + JAB.0 + 0.08 * n as f32;
        let a = n as f32 * std::f32::consts::TAU / FISTS as f32 + age * 0.9;
        let mid = h.zone;
        let home = mid + vec3(a.cos(), 0.0, a.sin()) * 5.6 + Vec3::Y * (GUARD + 0.5 * (age * 5.0 + n as f32 * 2.0).sin());
        // le nocche in giù, il dorso verso chi l'ha chiamata, ognuno un po' storto a modo suo
        let y = -h.dir;
        let tilt = Quat::from_rotation_z(0.16 * (n as f32 * 1.9).sin()) * Quat::from_rotation_x(0.14 * (n as f32 * 2.7).cos());
        let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(Vec3::Y), y, Vec3::Y)) * tilt;
        let over = age > CALL + BARRAGE;
        let (at, curl, span) = match h.phase {
            Phase::Call => {
                let k = ease(h.t / CALL);
                (home + Vec3::Y * (SKY.0 - GUARD) * (1.0 - k), 0.3 + 0.9 * ease((h.t - CALL + 0.7) / 0.4), first)
            }
            Phase::Fall => {
                let k = (h.t / JAB.0).min(1.0);
                (h.from.translation.lerp(h.at + Vec3::Y * 2.7, k * k), 1.2, JAB.0)
            }
            Phase::Press => (h.at + Vec3::Y * (2.7 - 0.5 * (h.t / JAB.1).min(1.0)), 1.25, JAB.1),
            Phase::Lift if over => {
                let k = (h.t / 0.9).min(1.0);
                (h.from.translation + Vec3::Y * SKY.0 * k * k, 1.2 - 0.8 * k, 0.9)
            }
            Phase::Lift => (h.from.translation.lerp(home, ease(h.t / JAB.2)), 1.2, JAB.2),
        };
        h.pose = Pose::from_parts(at, turn);
        h.bend(curl, 0.1);
        if h.t < span {
            return true;
        }
        (h.t, h.from) = (0.0, h.pose);
        h.phase = match h.phase {
            Phase::Call | Phase::Lift if !over => {
                h.at = self.victim(mid);
                Phase::Fall
            }
            Phase::Call | Phase::Lift => return false,
            Phase::Fall => {
                self.jab(h.at, n, out);
                Phase::Press
            }
            Phase::Press => Phase::Lift,
        };
        true
    }
    /// Dove picchia il prossimo pugno: un nemico a caso fra quelli nella zona, o un punto qualunque.
    fn victim(&mut self, mid: Vec3) -> Vec3 {
        let all: Vec<Vec3> = self.foes().into_iter().map(|f| f.at).filter(|p| flat(*p - mid).length() < ZONE + 1.0).collect();
        let r = &mut self.rng;
        let a = r.f() * std::f32::consts::TAU;
        let d = vec3(a.cos(), 0.0, a.sin());
        let at = match all.len() {
            0 => mid + d * ZONE * r.f().sqrt(),
            n => all[((r.f() * n as f32) as usize).min(n - 1)] + d * 0.8 * r.f(),
        };
        if self.soil.roofed(mid) { self.soil.sky_on(at) } else { self.soil.on(at) }
    }
    fn jab(&mut self, at: Vec3, n: usize, out: &mut Out) {
        out.ev.push(Ev::Hand(Sign::Jab { at }));
        self.reap(
            &mut BTreeMap::new(),
            MOST,
            |f| {
                let d = f.at - at;
                let l = (flat(d).length() - f.r).max(0.0);
                let v = flat(d).normalize_or(Vec3::X) * 4.0 + Vec3::Y * 4.5;
                (l < 3.8 && d.y.abs() < 5.0).then(|| (if l < 2.2 { 2.6 } else { 0.6 }, v))
            },
            out,
        );
        let low = at.y - 0.4;
        self.gouge(at, 5.0, |p| p.y > low && flat(p - at).length() < 2.4, |c| flat(c - at).normalize_or(Vec3::X) * 6.0 + Vec3::Y * 4.0, out);
        self.scour(at, 3.2, Vec3::Y, 6.0, |_| 2.0, out);
        self.maul_throats(at, 2.8, &FIST, 2, out);
        self.blast_portals(at, 3.0, &FIST, out);
        self.gust(at, 0.5, 4.5, (6.0, 4.0));
        // scavare costa: un pugno su sei lascia la buca
        if n == 0 {
            let mut scar = Scar { deep: 0.7, rim: 0.25, ..Default::default() };
            self.gash(&mut scar, at, 4.0, |p| {
                let l = p.distance(vec2(at.x, at.z));
                (ease((3.0 - l) / 2.0), ease((l - 2.4) / 0.6) * ease((4.0 - l) / 1.0))
            });
        }
    }

    pub(super) fn run_hands(&mut self, out: &mut Out) {
        for mut h in std::mem::take(&mut self.hands) {
            if self.run_hand(&mut h, out) {
                self.hands.push(h);
            }
        }
    }

    fn run_hand(&mut self, h: &mut Hand, out: &mut Out) -> bool {
        if let Some(j) = h.jab {
            return self.run_jab(h, j, out);
        }
        h.t += DT;
        let span = match h.phase {
            Phase::Call => CALL,
            Phase::Fall => FALL,
            Phase::Press => PRESS,
            Phase::Lift => LIFT,
        };
        let k = (h.t / span).min(1.0);
        let low = h.base - DEEP;
        match h.phase {
            Phase::Call => {
                // scende, si affaccia sopra l'orda, e prima di cadere prende la rincorsa
                let wind = ease((h.t - CALL + 0.42) / 0.42);
                let y = SKY.0 + (SKY.1 - SKY.0) * ease(h.t / (CALL - 0.42)) + 0.4 * (h.t * 2.2).sin() + RISE * wind;
                let tilt = Quat::from_rotation_x(0.10 * (h.t * 1.4).sin() + 0.18 * k + 0.30 * wind);
                h.pose = Pose::from_parts(h.at + Vec3::Y * y, prone(-h.dir) * tilt);
                h.bend(0.35 - 0.25 * ease(k) - 0.15 * wind, 0.7 + 0.7 * k);
            }
            Phase::Fall => {
                let end = h.at.with_y(low + S);
                let at = h.from.translation.lerp(end, k * k);
                h.pose = Pose::from_parts(at, h.from.rotation.slerp(prone(-h.dir), k));
                h.bend(-0.05 + 0.08 * k, 1.4);
            }
            Phase::Press => {
                // affonda ancora un poco, e la terra trema
                let shake = 0.14 * (1.0 - k) * vec3((h.t * 90.0).sin(), (h.t * 71.0).cos(), (h.t * 83.0).sin());
                h.pose = Pose::from_parts(h.at.with_y(low + S - 0.2 * k) + shake, prone(-h.dir));
                h.bend(0.05 + 0.10 * k, 1.3 - 0.3 * k);
                self.wave(h, out);
            }
            Phase::Lift => {
                let e = k * k;
                let up = h.from.translation + Vec3::Y * (SKY.0 * e);
                h.pose = Pose::from_parts(up, h.from.rotation);
                h.bend(0.35 * (1.0 - k), 0.2 + k);
            }
        }
        if h.t < span {
            return true;
        }
        (h.t, h.from) = (0.0, h.pose);
        h.phase = match h.phase {
            Phase::Call => {
                out.ev.push(Ev::Sound(Snd::Whoosh, h.at + Vec3::Y * 8.0, 2.0));
                Phase::Fall
            }
            Phase::Fall => {
                self.stomp(h, out);
                Phase::Press
            }
            Phase::Press => {
                out.ev.push(Ev::Hand(Sign::Lift { at: h.at }));
                Phase::Lift
            }
            Phase::Lift => return false,
        };
        true
    }

    /// L'urto: impronta, tutto ciò che c'è sotto, e l'onda attorno.
    fn stomp(&mut self, h: &mut Hand, out: &mut Out) {
        let (at, dir) = (h.at, h.dir);
        out.ev.push(Ev::Hand(Sign::Slam { at, dir }));
        // le dita guardano chi l'ha chiamata
        let right = Vec3::Y.cross(dir);
        let on = move |p: Vec3| vec2((p - at).dot(right), (p - at).dot(dir));
        self.gash(&mut h.scar, at, 15.0 * R, |p| {
            let q = on(vec3(p.x, 0.0, p.y));
            let d = print(q);
            // il bordo è dolce: chi ci finisce dentro ne esce camminando
            (ease((0.6 - d) / 2.4), ease((d - 0.2) / 0.8) * ease((3.6 - d) / 2.6))
        });
        // tutto ciò che sta nella colonna sotto la Mano, tetti compresi
        let base = h.base;
        let under = move |p: Vec3| p.y > base - DEEP - 0.5 && print(on(p)) < 0.35;
        self.gouge(at, 16.0 * R, under, |c| flat(c - at).normalize_or(Vec3::X) * 7.0 + Vec3::Y * 5.0, out);
        self.scour(at, 12.0 * R, Vec3::Y, 8.0, |_| 3.0, out);
        self.maul_throats(at, 9.0 * R, &FIST, 5, out);
        self.blast_portals(at, 9.5 * R, &FIST, out);
        // chi ci è corso sotto vola via ammaccato, ma il proprio miracolo non uccide
        for i in 0..self.players.len() {
            let d = self.players[i].pos - at;
            let k = 1.0 - flat(d).length() / WAVE;
            let edge = print(on(self.players[i].pos));
            // a distanza di sicurezza si sente solo la terra che salta
            if edge > 2.5 {
                continue;
            }
            let push = flat(d).normalize_or(dir) * (4.0 + 9.0 * k) + Vec3::Y * (2.0 + 5.0 * k);
            self.bruise(i, push, if edge < 0.3 { 22.0 } else { 14.0 * (1.0 - edge / 2.5) }, out);
        }
    }

    /// L'onda corre fuori dall'impronta: prende chi incontra quando ci arriva, pochi per passo.
    fn wave(&mut self, h: &mut Hand, out: &mut Out) {
        let (at, dir) = (h.at, h.dir);
        let right = Vec3::Y.cross(dir);
        let on = move |p: Vec3| vec2((p - at).dot(right), (p - at).dot(dir));
        let front = h.t * RUSH;
        self.reap(
            &mut h.seen,
            MOST,
            |f| {
                let d = flat(f.at - at);
                let away = d.normalize_or(Vec3::X);
                let l = d.length();
                if print(on(f.at)) < 0.4 + f.r {
                    Some((CRUSH, away * 5.0 + Vec3::Y * 2.0))
                } else if l < WAVE.min(front) {
                    let k = 1.0 - l / WAVE;
                    Some((0.0, away * (3.0 + 7.0 * k) + Vec3::Y * (2.5 + 5.0 * k)))
                } else {
                    None
                }
            },
            out,
        );
        self.gust(at, front, WAVE, (7.0, 4.0));
    }

    // ------------------------------------------------- usabile da ogni miracolo gigante

    /// Colpisce insieme tutti i nemici per cui `f` dà un danno (1 = uno scorticato) e una spinta, al massimo `most`
    /// per passo. `seen` si ricorda chi è già stato preso.
    pub(super) fn reap(
        &mut self,
        seen: &mut BTreeMap<u32, u32>,
        most: usize,
        mut f: impl FnMut(&Foe) -> Option<(f32, Vec3)>,
        out: &mut Out,
    ) -> usize {
        let mut n = 0;
        for foe in self.foes() {
            if n >= most || seen.contains_key(&foe.id) {
                continue;
            }
            let Some((dmg, v)) = f(&foe) else { continue };
            seen.insert(foe.id, self.tick);
            n += 1;
            self.fling(foe, v, out);
            // senza danno è solo un volo: a ferirlo ci penserà la caduta. Fino a 3 il corpo resta intero e vola via
            if dmg > 0.0 {
                self.harm(foe, dmg, v.normalize_or(Vec3::Y), v.length().min(3.0), out);
            }
        }
        n
    }
    /// L'onda è arrivata a `front` metri: i detriti che ha appena raggiunto volano via, meno forte verso `far`.
    pub(super) fn gust(&mut self, at: Vec3, front: f32, far: f32, (side, up): (f32, f32)) {
        for c in 0..self.chunks.len() {
            let d = flat(self.chunks[c].body.pose.translation - at);
            let l = d.length();
            if l < far && l >= front - RUSH * DT && l < front {
                let k = 1.0 - l / far;
                self.kick(c, d.normalize_or(Vec3::X) * side * k + Vec3::Y * (up * 0.5 + up * k));
            }
        }
    }
    /// Lancia un detrito.
    pub(super) fn kick(&mut self, c: usize, v: Vec3) {
        let c = &mut self.chunks[c];
        self.phys.bodies[c.rb].set_linvel(v, true);
        c.vel = v;
    }
    pub(super) fn bruise(&mut self, i: usize, push: Vec3, dmg: f32, out: &mut Out) {
        out.hurt.push((push, dmg));
        self.wound(i, out);
        out.hurt.clear();
    }
    /// Porta via da ogni struttura ciò che sta dentro `inside`; il resto resta in piedi, se ci riesce.
    pub(super) fn gouge(
        &mut self,
        at: Vec3,
        r: f32,
        inside: impl Fn(Vec3) -> bool,
        vel: impl Fn(Vec3) -> Vec3,
        out: &mut Out,
    ) {
        let throats: Vec<u32> = self.nests.iter().flat_map(|n| &n.throats).filter(|g| g.alive).map(|g| g.prop).collect();
        let near: Vec<u32> = self.props.near(at, r).map(|p| p.body.id).filter(|id| !throats.contains(id)).collect();
        for id in near {
            self.carve(id, at, &inside, &vel, out);
        }
        self.wake(at);
    }
    /// Lo stesso, su una struttura sola.
    pub(super) fn carve(
        &mut self,
        id: u32,
        at: Vec3,
        inside: &impl Fn(Vec3) -> bool,
        vel: &impl Fn(Vec3) -> Vec3,
        out: &mut Out,
    ) {
        let Some(w) = self.props.iter().position(|p| p.body.id == id) else { return };
        let b = &self.props[w].body;
        let g = &b.grid;
        let pose = b.pose;
        let cells: Vec<usize> =
            g.solid().filter(|&i| inside(pose.transform_point(g.center(g.cell_of(i))))).collect();
        if cells.is_empty() {
            return;
        }
        // pezzi grossi: tanti blocchetti non li vedrebbe nessuno e peserebbero
        let blocks = g.fracture(&cells, cells.len() < 1500);
        self.drop(w, blocks, out, |c, r| vel(c) + vec3(r.s(), r.f(), r.s()) * 2.5);
        self.props[w].flowing = true;
        if self.props[w].body.grid.count == 0 {
            self.crumble(w, out);
        } else {
            self.ask(w, at);
        }
    }
    /// Scava la terra attorno a `at` e aggiorna tutto ciò che la legge: fisica, strade, sporco, ciò che ci sta sopra.
    pub(super) fn gash(&mut self, scar: &mut Scar, at: Vec3, r: f32, f: impl Fn(Vec2) -> (f32, f32)) {
        // un mondo tutto piatto ha una lastra sola: va rifatta a riquadri
        let slab = self.soil.flat();
        let (lo, hi) = (vec2(at.x, at.z) - r, vec2(at.x, at.z) + r);
        self.soil.gash(scar, lo, hi, f);
        if slab {
            return self.lay();
        }
        let mut out = Out::default();
        self.resurface(lo, hi, &mut out);
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }
}
