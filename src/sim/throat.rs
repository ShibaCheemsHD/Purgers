//! Le Gole: coni di muscolo con una bocca viva in cima, e sotto un pozzo da cui i nemici risalgono.
//!
//! Attorno alla bocca c'è un giro di petali, ognuno fatto di due pezzi con la loro osso: chiusi respirano, poi la gola
//! ha un conato, si spalanca, sputa chi stava salendo e si richiude di scatto. Ogni petalo è una molla: i colpi lo
//! scuotono, e la punta arriva sempre dopo la base.
//!
//! Non c'è niente di teso da bucare: il buco c'è già, ed è da lì che escono. Si uccide in due modi. Da fuori, strappando
//! metà dei petali: senza, non tiene più aperta la bocca e si inghiotte da sola. Da dentro, colpendo il boccone che
//! sale mentre è aperta: chi stava nascendo muore, e la seconda volta la gola soffoca.
use super::flayed::{Flayed, flat, meat, strands};
use super::model::{add, blend, both, cap, ell, horn, tube};
use super::soil::lump;
use super::voxel::{Grid, hash3, mat, raycast_world};
use super::{Body, DT, Ev, Group, Mode, Out, Shot, Snd, World, dent};
use bevy::math::{IVec3, Mat3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Le tre taglie: che cosa ne esce lo dice la grandezza.
pub const SMALL: f32 = 0.80;
pub const PLAIN: f32 = 1.15;
pub const GREAT: f32 = 1.70;
/// Vivi oltre i quali le gole aspettano.
pub const MAX_FLEAS: usize = 14;
pub const MAX_FLAYED: usize = 13;
/// Conta solo chi si batte qui attorno: una pattuglia di passaggio, o chi dorme altrove, non chiude le gole.
const CROWD: f32 = 60.0;
/// Una bocca aperta partorisce a raffica: quante spinte, e quanti scorticati e pulci per spinta, dalla piccola alla
/// grande. Chi la strozza a metà ferma le altre.
pub const LITTER: [(u8, usize, usize); 3] = [(4, 0, 2), (2, 1, 1), (3, 1, 1)];
const PUSH: f32 = 0.34;
/// Quanto durano il conato, la bocca aperta, lo strozzamento, l'agonia.
const GULP: f32 = 1.9;
const GAPE: f32 = 1.7;
const CHOKE: f32 = 7.0;
const AGONY: f32 = 1.5;
/// Quando, da aperta, sputa chi sale.
const SPIT: f32 = 0.24;
/// Da quanto vicino una gola si mette al lavoro, e quanto lontano smette. Oltre `ASLEEP` non si muove nemmeno.
const HEAR: f32 = 44.0;
const FORGET: f32 = 58.0;
const ASLEEP: f32 = 90.0;
/// Sotto queste parti di base e di punta un petalo si stacca.
const LOW: f32 = 0.74;
const TOP: f32 = 0.62;
/// Parte del boccone da portare via per strozzarla.
const CLOT: f32 = 0.15;

/// Centro della bocca, a taglia 1, e verso in cui si apre.
const LIP: Vec3 = Vec3::new(0.0, 1.62, 0.30);
const TILT: f32 = 0.52;
const RIM: f32 = 1.02;
/// Lunghezza di base e punta di un petalo.
const LONG: [f32; 2] = [0.82, 0.92];

fn axis() -> Vec3 {
    vec3(0.0, TILT.cos(), TILT.sin())
}

// ----------------------------------------------------------------------- forme

/// Il cono: fasci di muscolo che salgono a spirale, costole conficcate, radici, e un pozzo dentro.
fn cone(p: Vec3) -> (u8, f32) {
    let up = axis();
    let (a, b) = (vec3(0.0, -0.35, -0.75), vec3(0.0, 0.62, -0.42));
    let (d0, t) = tube(p, a, b, LIP, 2.05, 1.34);
    let on = a.lerp(b, t).lerp(b.lerp(LIP, t), t);
    // angolo attorno all'asse
    let q = p - on;
    let ang = q.dot(up.cross(Vec3::X)).atan2(q.x);
    let twist = ang + 0.8 * p.y;
    let wave = strands(twist + 0.15 * (p.y * 5.0).sin(), p.y * 0.8, 13.0);
    let fold = 0.07 * (p.y * 7.5 + 0.9 * (ang * 3.0).sin()).sin() * (p.y / 1.4).clamp(0.0, 1.0);
    let mut d = d0 - 0.10 * (twist * 5.0).cos() - 0.045 * wave - fold;
    // radici che stringono il terreno
    for k in 0..8 {
        let h = |s| hash3(IVec3::new(k, 31, 4), s);
        let b = (k as f32 + 0.5 * h(1)) * TAU / 8.0;
        let (w, s) = (vec3(b.cos(), 0.0, b.sin()), vec3(-b.sin(), 0.0, b.cos()));
        let o = vec3(0.0, 0.0, -0.5);
        let knee = o + w * 2.0 + s * 0.35 * (h(2) - 0.5) + Vec3::Y * 0.16;
        let end = o + w * (2.35 + 0.25 * h(3)) + s * 0.6 * (h(4) - 0.5) - Vec3::Y * 0.05;
        let arm = cap(p, o + w * 1.45 + Vec3::Y * 0.55, knee, 0.26, 0.17).min(cap(p, knee, end, 0.17, 0.07));
        d = blend(d, arm, 0.16);
    }
    // la bocca è tagliata di sbieco, con un labbro gonfio
    let l = p - LIP;
    let (high, far) = (l.dot(up), (l - up * l.dot(up)).length());
    d = both(d, high + 0.02);
    let lobe = 0.05 * (ang * 9.0).sin();
    d = blend(d, vec2(far - 1.16, high + 0.02).length() - 0.23 - lobe, 0.10);
    let (well, _) = tube(p, vec3(0.0, 0.10, -0.62), vec3(0.0, 0.70, -0.36), LIP + up * 0.5, 0.66, 0.96);
    let inner = well + 0.05 * (high * 13.0).sin();
    d = both(d, -inner);
    let skin = match meat(d, -wave, 0.05, mat::MUSCLE) {
        _ if inner < 0.12 => mat::MAW,
        _ if p.y < 0.22 + 0.10 * (ang * 5.0).sin() => mat::FILTH,
        _ if (lump(vec2(ang * 1.7, p.y * 1.5), 82) - 0.5).abs() < 0.030 => mat::VEIN,
        m => m,
    };
    let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
    // costole conficcate nella carne, che tengono su il cono
    for k in 0..6 {
        let h = |s| hash3(IVec3::new(k, 32, 4), s);
        let b = (k as f32 + 0.35 + 0.3 * h(1)) * TAU / 6.0;
        let w = vec3(b.cos(), 0.0, b.sin());
        let foot = vec3(0.0, -0.1, -0.55) + w * 2.12;
        let u = up.cross(Vec3::X) * b.sin() + Vec3::X * b.cos();
        let head = LIP + u * 1.40 - up * (0.05 + 0.25 * h(2));
        let bone = horn(p, foot, foot.lerp(head, 0.5) + w * 0.42, head + u * 0.12 + up * 0.28, 0.17);
        out = add(out, mat::BONE, bone);
        // legacci che la tengono premuta
        if out.1 > 0.0 {
            let tie = both(bone - 0.05, (p.y - 0.55 - 0.45 * h(3)).abs() - 0.07);
            out = add(out, mat::SINEW, tie);
        }
    }
    out
}

/// Un petalo: `k` 0 è la base, 1 la punta. Parte dall'origine, sale lungo y; il dentro della bocca è verso -z.
fn leaf(p: Vec3, k: usize, seed: u32) -> (u8, f32) {
    let long = LONG[k];
    let h = |s| hash3(IVec3::new(seed as i32, 33, k as i32), s);
    let t = (p.y / long).clamp(0.0, 1.0);
    let wide = if k == 0 { 0.60 - 0.06 * t } else { 0.54 * (1.0 - t * t * 0.86) };
    // incurvato come una foglia, coi margini in dentro
    let sag = -0.42 * p.x * p.x - 0.07 * (t * 3.1).sin();
    let e = (p.x / wide).abs().min(1.0);
    let wave = strands(p.x * 5.0 + 0.5 * (p.y * 4.0 + h(1) * 6.0).sin(), p.y * 1.2, 5.0);
    let thick = 0.035 + 0.115 * (1.0 - e * e).sqrt() + 0.012 * wave;
    let mut d = (p.z - sag).abs() - thick;
    let torn = 0.035 * (p.y * 17.0 + h(2) * 9.0).sin() + 0.02 * (p.y * 31.0).sin();
    d = both(d, p.x.abs() - wide - torn);
    d = both(d, (-0.12 - p.y).max(p.y - long));
    let inside = p.z < sag - 0.02;
    let m = if inside {
        if (lump(vec2(p.x, p.y) * 5.0, 84 + seed) - 0.5).abs() < 0.05 { mat::VEIN } else { mat::FLESH }
    } else if e > 0.80 {
        mat::SINEW
    } else {
        meat(d, -wave, 0.10, mat::MUSCLE)
    };
    let mut out = (if d < 0.0 { m } else { mat::AIR }, d);
    // l'osso lungo il dorso, con le nocche e tre raggi per lato
    let ridge = |t: f32| vec3(0.03 * (t * 4.0 + h(3) * 6.0).sin(), t * long, 0.10 - 0.05 * t);
    let r = if k == 0 { 0.105 } else { 0.090 };
    if k == 0 {
        out = add(out, mat::BONE, cap(p, ridge(-0.05), ridge(1.0), r, r * 0.88));
        out = add(out, mat::BONE, ell(p, ridge(0.0), vec3(0.17, 0.13, 0.15)));
        out = add(out, mat::BONE, ell(p, ridge(1.0), vec3(0.15, 0.12, 0.13)));
    } else {
        // finisce in un artiglio che rientra
        out =
            add(out, mat::BONE, horn(p, ridge(0.0), ridge(0.65) + Vec3::Z * 0.06, vec3(0.0, long + 0.34, -0.26), 0.12));
    }
    for i in 0..3 {
        let u = 0.18 + 0.28 * i as f32;
        for s in [-1.0f32, 1.0] {
            let end = vec3(s * wide * 0.95, (u + 0.30) * long, -0.36 * wide * wide);
            out = add(out, mat::BONE, cap(p, ridge(u), end, 0.036, 0.016));
        }
    }
    // denti lungo i margini, rivolti in dentro
    for i in 0..4 {
        let u = 0.14 + 0.24 * i as f32;
        for s in [-1.0f32, 1.0] {
            let w = if k == 0 { 0.60 } else { 0.54 * (1.0 - u * u * 0.86) };
            let o = vec3(s * w * 0.90, u * long, -0.42 * w * w * 0.8);
            let l = 0.17 + 0.09 * h(10 + i);
            out = add(out, mat::BONE, horn(p, o, o - Vec3::Z * l * 0.6, o + vec3(-s * 0.05, 0.04, -l), 0.042));
        }
    }
    out
}

/// Il boccone: chi sta per nascere, fasciato in un sacco lucido.
fn clot(p: Vec3) -> (u8, f32) {
    let a = p.z.atan2(p.x);
    let wave = strands(a + p.y * 1.6, p.y, 7.0);
    let mut d = ell(p, Vec3::ZERO, vec3(0.62, 0.52, 0.62)) - 0.03 * wave;
    for k in 0..5 {
        let b = k as f32 * 2.4;
        let y = 0.30 - 0.13 * k as f32;
        d = blend(d, p.distance(vec3(b.cos() * 0.40, y, b.sin() * 0.40)) - 0.19, 0.08);
    }
    let vein = (lump(vec2(a * 1.4, p.y * 3.5), 85) - 0.5).abs() < 0.09;
    let m = if vein {
        mat::VEIN
    } else if wave > 0.6 {
        mat::SINEW
    } else {
        mat::FLESH
    };
    let mut out = (if d < 0.0 { m } else { mat::AIR }, d);
    // qualche punta d'osso già lo buca da dentro
    for k in 0..4 {
        let b = k as f32 * TAU / 4.0 + 0.6;
        let w = vec3(b.cos(), 0.0, b.sin());
        let o = w * 0.34 + Vec3::Y * 0.28;
        out = add(out, mat::BONE, horn(p, o, o + w * 0.16 + Vec3::Y * 0.16, o + w * 0.18 + Vec3::Y * 0.36, 0.06));
    }
    out
}

const KINDS: usize = 3;
/// Tutto ciò che serve per una taglia: il cono, basi e punte in tre versioni, il boccone.
struct Cast {
    cone: Grid,
    leaves: [[Grid; KINDS]; 2],
    clot: Grid,
}
fn casts() -> &'static [Cast; 3] {
    static DONE: OnceLock<[Cast; 3]> = OnceLock::new();
    DONE.get_or_init(|| {
        let tidy = |mut g: Grid| {
            g.tidy();
            g
        };
        let cone = tidy(Grid::sculpt(vec3(-2.75, 0.0, -3.2), vec3(2.75, 2.5, 2.4), 0.10, cone));
        let leaves: [[Grid; KINDS]; 2] = std::array::from_fn(|k| {
            std::array::from_fn(|s| {
                let hi = vec3(0.72, LONG[k] + if k == 0 { 0.12 } else { 0.42 }, 0.32);
                tidy(Grid::sculpt(vec3(-0.72, -0.20, -0.62), hi, 0.055, |p| leaf(p, k, s as u32)))
            })
        });
        let clot = tidy(Grid::sculpt(Vec3::splat(-0.85), Vec3::splat(0.85), 0.075, clot));
        [SMALL, PLAIN, GREAT].map(|s| Cast {
            cone: super::lair::sound(cone.scaled(s)),
            leaves: leaves.each_ref().map(|l| l.each_ref().map(|g| g.scaled(s))),
            clot: clot.scaled(s),
        })
    })
}
fn cast(size: f32) -> &'static Cast {
    let k = if size < 0.95 {
        0
    } else if size < 1.4 {
        1
    } else {
        2
    };
    &casts()[k]
}
/// Il cono di una taglia, con l'origine al centro a terra.
pub fn base(size: f32) -> Grid {
    cast(size).cone.clone()
}
/// Un esemplare per ogni forma, così la grafica ne prepara la superficie all'avvio.
pub fn samples() -> Vec<Grid> {
    let all = casts().iter();
    all.flat_map(|c| c.leaves.iter().flatten().chain([&c.cone, &c.clot])).cloned().collect()
}

// ------------------------------------------------------------------------ stato

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// Chiusa: respira. Secondi che mancano al conato.
    Rest(f32),
    /// Il conato: qualcosa risale. Da quanto.
    Gulp(f32),
    /// Spalancata. Da quanto, e quante spinte ha già dato.
    Gape(f32, u8),
    /// Strozzata: tossisce e non riesce a chiudersi. Quanto manca.
    Choke(f32),
    /// Morente. Da quanto.
    Dying(f32),
    Dead,
}

struct Leaf {
    /// Base e punta.
    parts: [Body; 2],
    whole: [usize; 2],
    /// Angolo attorno alla bocca.
    around: f32,
    /// Apertura della base e piega della punta, con le loro velocità.
    ang: [f32; 2],
    vel: [f32; 2],
    /// Sbandata di lato.
    side: (f32, f32),
    /// Cubetti del cono attorno al cardine, da intero.
    seat: usize,
}

pub struct Throat {
    /// La struttura del cono, e dove sta.
    pub prop: u32,
    pub at: Vec3,
    /// Verso in cui si apre, e la taglia.
    pub out: Vec3,
    pub size: f32,
    pub alive: bool,
    pub awake: bool,
    pub phase: Phase,
    leaves: Vec<Leaf>,
    /// Quanti petali aveva.
    many: usize,
    bolus: Body,
    full: usize,
    /// Quante volte è stata strozzata.
    choked: u32,
    /// Quanti ne ha già fatti nascere.
    pub sent: usize,
    rev: u32,
    cells: usize,
    t: f32,
    seed: f32,
}

fn spring(x: &mut f32, v: &mut f32, to: f32, k: f32, c: f32) {
    *v += ((to - *x) * k - *v * c) * DT;
    *x += *v * DT;
}

impl Throat {
    /// La carne in cui è cresciuta si è spostata.
    pub fn ferry(&mut self, d: &Pose) {
        (self.at, self.out) = (d.transform_point(self.at), d.rotation * self.out);
        self.leaves.iter_mut().flat_map(|l| &mut l.parts).chain([&mut self.bolus]).for_each(|b| b.pose = *d * b.pose);
    }
    /// Metà dei petali: persi quelli, è finita.
    pub fn needed(&self) -> usize {
        self.many.div_ceil(2)
    }
    pub fn lost(&self) -> usize {
        self.many - self.leaves.len()
    }
    fn turn(&self) -> Quat {
        Quat::from_rotation_y(facing(self.out))
    }
    /// Il centro della bocca.
    pub fn center(&self) -> Vec3 {
        self.at + self.turn() * (LIP * self.size)
    }
    /// Dove guarda la bocca.
    pub fn gaze(&self) -> Vec3 {
        self.turn() * axis()
    }
    /// Quanto è aperta, 0..1: per luci e suoni.
    pub fn open(&self) -> f32 {
        match self.phase {
            Phase::Gulp(t) => 0.35 * t / GULP,
            Phase::Gape(..) => 1.0,
            Phase::Choke(_) => 0.4,
            _ => 0.0,
        }
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        let inner = !matches!(self.phase, Phase::Dead);
        self.leaves.iter().flat_map(|l| &l.parts).chain(inner.then_some(&self.bolus))
    }
    /// Quante spinte, e quanti scorticati e pulci per spinta.
    pub fn litter(&self) -> (u8, usize, usize) {
        LITTER[if self.size < 0.95 {
            0
        } else if self.size > 1.4 {
            2
        } else {
            1
        }]
    }
    /// Un punto in mezzo a ogni petalo: dove mirare.
    pub fn targets(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.leaves.iter().map(|l| l.parts[0].pose.transform_point(vec3(0.0, 0.45, 0.08) * self.size))
    }

    /// Da che parte vanno i petali ora: apertura della base e piega della punta.
    fn wish(&self, a: f32) -> (f32, f32) {
        let t = self.t + self.seed;
        let shut = (-0.34, -0.78);
        match self.phase {
            Phase::Rest(_) => {
                let b = 0.045 * (t * 1.6 + a).sin();
                (shut.0 + b, shut.1 - b * 1.4)
            }
            Phase::Gulp(u) => {
                // due conati, il secondo più forte, e un tremito che cresce
                let u = u / GULP;
                let heave = (u * TAU * 2.0 - 1.2).sin().max(0.0) * (0.35 + 0.6 * u);
                let shake = 0.10 * u * (t * 38.0 + a * 3.0).sin();
                // alla seconda si socchiude, e dentro si vede chi sale
                let ajar = ((u - 0.55) / 0.25).clamp(0.0, 1.0);
                (shut.0 + 0.55 * heave + 0.62 * ajar + shake, shut.1 + 0.42 * heave + 0.55 * ajar)
            }
            Phase::Gape(u, _) => {
                let flap = 0.07 * (t * 9.0 + a * 2.0).sin() * (1.0 - u / GAPE);
                (1.02 + flap, 0.42 - flap)
            }
            Phase::Choke(_) => {
                let cough = (t * 7.0 + a * 0.7).sin() * (t * 2.3).sin().max(0.0);
                (0.18 + 0.32 * cough, -0.15 + 0.35 * cough)
            }
            Phase::Dying(u) => {
                (0.3 + 1.1 * (t * 17.0 + a * 5.0).sin() * (1.0 - 0.5 * u / AGONY), -0.5 + 0.9 * (t * 23.0 + a).sin())
            }
            Phase::Dead => shut,
        }
    }
    /// Muove i petali verso dove devono stare.
    fn sway(&mut self) {
        let wish: Vec<(f32, f32)> = self.leaves.iter().map(|l| self.wish(l.around)).collect();
        // più è grande più è lenta
        let s = self.size.powf(-0.7);
        for (l, w) in self.leaves.iter_mut().zip(wish) {
            let fast = if matches!(self.phase, Phase::Gape(..)) { 1.5 } else { 1.0 };
            spring(&mut l.ang[0], &mut l.vel[0], w.0, 150.0 * s * fast, 11.0);
            // la punta resta indietro e poi frusta
            let lag = -0.13 * l.vel[0];
            spring(&mut l.ang[1], &mut l.vel[1], w.1 + lag, 110.0 * s * fast, 8.0);
            spring(&mut l.side.0, &mut l.side.1, 0.0, 90.0, 7.0);
        }
        self.pose();
    }
    fn pose(&mut self) {
        let (q, up, s) = (self.turn(), axis(), self.size);
        let depth = match self.phase {
            Phase::Rest(_) | Phase::Dead => 1.25,
            Phase::Gulp(u) => 1.25 - 0.80 * (u / GULP).powi(2) - 0.12 * (u * 9.0).sin(),
            Phase::Gape(u, 0) => 0.45 - 1.2 * (u / SPIT).min(1.0),
            // sputato chi doveva uscire ne resta il sacco, che ricade giù
            Phase::Gape(u, n) => {
                let push = (1.0 - (u - SPIT - PUSH * (n - 1) as f32) / PUSH).clamp(0.0, 1.0);
                0.30 + 0.8 * ((u - SPIT) / (GAPE - SPIT)).clamp(0.0, 1.0) - 0.35 * push * push
            }
            Phase::Choke(_) => 0.40 + 0.10 * (self.t * 11.0).sin(),
            Phase::Dying(u) => 0.40 + u,
        };
        let down = up * -depth - Vec3::Z * 0.28 * depth;
        let roll = Quat::from_axis_angle(up, self.t * 0.6 + self.seed);
        let bolus = Pose::from_parts(self.at + q * ((LIP + down) * s), q * roll);
        let set = |b: &mut Body, p: Pose| {
            b.prev = b.pose;
            b.pose = p;
        };
        set(&mut self.bolus, bolus);
        for l in &mut self.leaves {
            let (c, n) = (l.around.cos(), l.around.sin());
            let u = Vec3::X * c + up.cross(Vec3::X) * n;
            let frame = |open: f32| {
                let y = up * open.cos() + u * open.sin();
                let z = u * open.cos() - up * open.sin();
                Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
            };
            let lean = Quat::from_axis_angle(up, l.side.0);
            let hinge = LIP + u * RIM;
            let low = lean * frame(l.ang[0]);
            let joint = hinge + low * vec3(0.0, LONG[0] * 0.96, 0.02);
            let high = lean * frame(l.ang[0] + l.ang[1]);
            set(&mut l.parts[0], Pose::from_parts(self.at + q * (hinge * s), q * low));
            set(&mut l.parts[1], Pose::from_parts(self.at + q * (joint * s), q * high));
        }
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, u32, Vec3, u8)> {
        // lontano dalla bocca non serve guardare i petali
        let c = self.center() - o;
        let along = c.dot(d).clamp(0.0, max);
        if (c - d * along).length() > 2.6 * self.size {
            return None;
        }
        let mut best: Option<(f32, u32, Vec3, u8)> = None;
        for b in self.bodies() {
            if let Some(h) = raycast_world(&b.grid, &b.pose, o, d, best.map_or(max, |b| b.0)) {
                best = Some((h.t, b.id, b.pose.rotation * h.normal, b.grid.get(h.cell)));
            }
        }
        best
    }

    /// Un colpo su un petalo o sul boccone.
    pub fn damage(&mut self, id: u32, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        if !self.alive {
            return;
        }
        // la carne tesa si lacera più di quella piena, tanto più quanto è grande
        let k = 1.25 * self.size.max(1.0).powf(0.6);
        let shot = &Shot { wide: shot.wide * k, power: shot.power * k * k, ..*shot };
        let hit = |b: &mut Body, out: &mut Out| {
            let pose = b.pose;
            let p = pose.inverse_transform_point(at + dir * shot.wide * 0.4);
            let gone = b.grid.strike(p, pose.rotation.inverse() * dir * shot.force, shot.wide, shot.power, shot.pierce);
            if shot.heat == 0.0 {
                out.ev.push(Ev::Dent { body: b.id, at, dir, deep: dent(shot.force) * 1.3 });
            }
            if !gone.is_empty() {
                let cells = gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect();
                out.ev.push(Ev::Voxels { cells, size: b.grid.size, dir, force: shot.force.max(1.0) });
            }
        };
        if self.bolus.id == id {
            hit(&mut self.bolus, out);
            let left = self.bolus.grid.count as f32 / self.full as f32;
            if left < 1.0 - CLOT && matches!(self.phase, Phase::Gulp(_) | Phase::Gape(..)) {
                self.choke(out);
            }
            return;
        }
        let Some((k, j)) =
            (0..self.leaves.len()).flat_map(|k| [(k, 0), (k, 1)]).find(|(k, j)| self.leaves[*k].parts[*j].id == id)
        else {
            return;
        };
        let l = &mut self.leaves[k];
        hit(&mut l.parts[j], out);
        // si piega sotto la botta: in dentro o in fuori secondo da dove arriva
        let z = l.parts[j].pose.rotation * Vec3::Z;
        let x = l.parts[j].pose.rotation * Vec3::X;
        let kick = shot.force.powf(0.7) / self.size;
        l.vel[j] += dir.dot(z) * 3.2 * kick;
        l.side.1 -= dir.dot(x) * 1.6 * kick;
        // i brandelli rimasti per aria cadono; resta il pezzo col cardine
        let pose = l.parts[j].pose;
        let g = &mut l.parts[j].grid;
        let low = |c: &Vec<usize>| c.iter().map(|&i| g.cell_of(i).y).min().unwrap_or(99);
        let all = g.components();
        if all.len() > 1 {
            let keep = (0..all.len()).min_by_key(|&i| (low(&all[i]), usize::MAX - all[i].len())).unwrap();
            for (i, cells) in all.into_iter().enumerate().filter(|c| c.0 != keep) {
                if cells.len() < 12 {
                    let c = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
                    out.ev.push(Ev::Voxels { cells: c, size: g.size, dir, force: 3.0 });
                    cells.iter().for_each(|&i| _ = g.remove(i));
                } else {
                    let vel = dir * (1.0 + shot.force * 0.4) + Vec3::Y * 1.5;
                    let ang = dir.cross(Vec3::Y) * -(3.0 + i as f32);
                    out.groups.push(Group { items: vec![(g.extract(&cells), pose)], links: vec![], vel, ang });
                }
            }
        }
        let left = |j: usize| l.parts[j].grid.count as f32 / l.whole[j] as f32;
        if left(0) < LOW || left(1) < TOP {
            self.pluck(k, dir * shot.force.sqrt(), out);
        }
    }

    /// Un petalo si strappa: base e punta cadono ancora attaccate.
    fn pluck(&mut self, k: usize, push: Vec3, out: &mut Out) {
        let l = self.leaves.remove(k);
        let at = l.parts[0].pose.translation;
        let s = self.size;
        let (low, high) = l.parts.map(|b| (b.grid, b.pose)).into();
        let away = flat(at - self.center()).normalize_or(self.out);
        let mut items = vec![];
        let mut links = vec![];
        for (g, p) in [low, high] {
            if g.count > 20 {
                items.push((g, p));
            }
        }
        if items.len() == 2 {
            links.push((0, 1, vec3(0.0, LONG[0], 0.0) * s, Vec3::ZERO));
        }
        if !items.is_empty() {
            let vel = away * 2.0 + push * 0.5 + Vec3::Y * 1.6;
            out.groups.push(Group { items, links, vel, ang: away.cross(Vec3::Y) * -2.5 });
        }
        let cells = (0..34).map(|i| {
            let a = i as f32 * 2.4;
            let p = at + vec3(a.cos(), 0.3 * (a * 1.7).sin(), a.sin()) * 0.35 * s;
            (p, [mat::FLESH, mat::MUSCLE, mat::BONE][i % 3])
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.07, dir: away, force: 5.0 });
        out.ev.push(Ev::Sound(Snd::Crack, at, 0.9));
        out.ev.push(Ev::Sound(Snd::Splat, at, 0.9));
        // le altre si scuotono
        for l in &mut self.leaves {
            l.vel[0] += 5.0;
            l.vel[1] -= 7.0;
        }
        if !self.alive || matches!(self.phase, Phase::Dying(_)) {
            return;
        }
        if self.lost() >= self.needed() {
            self.fail("No petals left: the throat swallows itself", out);
        } else {
            out.ev.push(Ev::Sound(Snd::Groan, at, 0.6));
        }
    }

    fn choke(&mut self, out: &mut Out) {
        let (c, dir) = (self.center(), self.gaze());
        self.choked += 1;
        let cells = (0..80).map(|k| {
            let a = k as f32 * 2.4;
            (c + vec3(a.cos(), 0.0, a.sin()) * 0.5 * self.size, [mat::FLESH, mat::MUSCLE, mat::BONE, mat::VEIN][k % 4])
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.08, dir, force: 8.0 });
        out.ev.push(Ev::Burst(c));
        out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Groan, c, 1.0));
        if self.choked > 1 {
            self.fail("Choked: the throat gives in", out);
        } else {
            self.phase = Phase::Choke(CHOKE);
            out.ev.push(Ev::Label("Killed on its way up: once more and the throat chokes".into()));
        }
    }
    /// Ciò di cui viveva è morto.
    pub(super) fn starve(&mut self, out: &mut Out) {
        if self.alive && !matches!(self.phase, Phase::Dying(_)) {
            self.phase = Phase::Dying(0.0);
            out.ev.push(Ev::Sound(Snd::Groan, self.center(), 0.7));
        }
    }
    fn fail(&mut self, why: &str, out: &mut Out) {
        self.phase = Phase::Dying(0.0);
        out.ev.push(Ev::Label(why.into()));
        out.ev.push(Ev::Sound(Snd::Roar, self.center(), 0.9));
    }
}

// ----------------------------------------------------------------------- mondo

impl World {
    /// Mette una gola in `at` che si apre verso `dir`.
    pub(super) fn add_throat(&mut self, at: Vec3, dir: Vec3, size: f32, k: usize) -> Throat {
        let c = cast(size);
        let i = self.add(at - Vec3::Y * 0.12 * size, facing(dir), c.cone.clone());
        // chi ci è nato ci sale sopra
        self.props[i].low = true;
        // è un bersaglio: resta rossa
        self.props[i].body.grid.lair = false;
        let (prop, cone) = (self.props[i].body.id, &self.props[i].body.grid);
        let cells = cone.count;
        let many = if size > 1.4 { 8 } else { 6 };
        let mut ids = self.ids;
        let mut body = |g: &Grid| {
            ids += 1;
            Body::new(ids, g.clone(), Pose::from_translation(at))
        };
        let up = axis();
        let leaves = (0..many)
            .map(|j| {
                let around = (j as f32 + 0.5) * TAU / many as f32;
                let kind = (j * 2 + k) % KINDS;
                let parts = [0, 1].map(|p| body(&c.leaves[p][kind]));
                let whole = [0, 1].map(|p| parts[p].grid.count);
                let hinge = (LIP + (Vec3::X * around.cos() + up.cross(Vec3::X) * around.sin()) * RIM) * size;
                Leaf {
                    parts,
                    whole,
                    around,
                    ang: [-0.34, -0.78],
                    vel: [0.0; 2],
                    side: (0.0, 0.0),
                    seat: near(cone, hinge, size),
                }
            })
            .collect();
        let bolus = body(&c.clot);
        self.ids = ids;
        let mut t = Throat {
            prop,
            at,
            out: dir,
            size,
            alive: true,
            awake: false,
            phase: Phase::Rest(0.6 + 1.1 * (k % 5) as f32),
            leaves,
            many,
            full: c.clot.count,
            bolus,
            choked: 0,
            sent: 0,
            rev: self.props[i].body.grid.rev,
            cells,
            t: 0.0,
            seed: k as f32 * 1.7,
        };
        t.pose();
        t.pose();
        t
    }

    /// Un passo di tutte le gole del nido `n`. Restituisce quelle morte ora.
    pub(super) fn run_throats(&mut self, n: usize, out: &mut Out) -> Vec<usize> {
        let mut dead = vec![];
        let mut all = std::mem::take(&mut self.nests[n].throats);
        let awake = self.nests[n].awake;
        for (k, g) in all.iter_mut().enumerate().filter(|g| g.1.alive) {
            let near = self.players.iter().map(|p| p.pos.distance(g.at)).fold(f32::MAX, f32::min);
            if self.gulp(n, g, awake, near, out) {
                dead.push(k);
            }
        }
        self.nests[n].throats = all;
        dead
    }

    /// Vero quando muore.
    fn gulp(&mut self, nest: usize, g: &mut Throat, awake: bool, dist: f32, out: &mut Out) -> bool {
        // il cono, da qualunque parte venga il danno: colpi, scoppi, un rigattiere che ci sbatte
        let Some(w) = self.props.iter().position(|p| p.body.id == g.prop) else {
            self.swallow(g, None, out);
            return true;
        };
        let grid = &self.props[w].body.grid;
        if g.rev != grid.rev {
            g.rev = grid.rev;
            let up = axis();
            let seat = |l: &Leaf| {
                let u = Vec3::X * l.around.cos() + up.cross(Vec3::X) * l.around.sin();
                near(grid, (LIP + u * RIM) * g.size, g.size) * 10 < l.seat * 4
            };
            // senza carne sotto il cardine il petalo cade
            let loose = g.leaves.iter().position(seat);
            let gutted = grid.count * 100 < g.cells * 58;
            if let Some(k) = loose {
                g.pluck(k, Vec3::ZERO, out);
            }
            if gutted && !matches!(g.phase, Phase::Dying(_)) {
                g.fail("Cone smashed: the throat collapses", out);
            }
        }
        let hears = dist < if g.awake { FORGET } else { HEAR };
        g.awake = awake && hears;
        if dist > ASLEEP && !matches!(g.phase, Phase::Dying(_)) {
            return false;
        }
        g.t += DT;
        let c = g.center();
        let (small, big) = self.berths(c);
        let full = if g.size < 0.95 { small == 0 } else { big == 0 };
        g.phase = match g.phase {
            Phase::Rest(t) if g.awake && (t > DT || !full) => {
                if t > DT {
                    Phase::Rest(t - DT)
                } else {
                    // il sacco si riforma
                    g.bolus.grid = cast(g.size).clot.clone();
                    out.ev.push(Ev::Sound(Snd::Groan, c, 0.8));
                    Phase::Gulp(0.0)
                }
            }
            Phase::Rest(t) => Phase::Rest(t),
            Phase::Gulp(t) => {
                if (self.tick + g.many as u32).is_multiple_of(8) {
                    let r = &mut self.rng;
                    let cells = (0..4).map(|_| (c + vec3(r.s(), r.s() * 0.4, r.s()) * 0.7 * g.size, mat::FLESH));
                    out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.05, dir: g.gaze(), force: 3.0 });
                }
                if t + DT < GULP {
                    Phase::Gulp(t + DT)
                } else {
                    out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
                    out.ev.push(Ev::Sound(Snd::Roar, c, 0.6));
                    self.shake_off(g, out);
                    Phase::Gape(0.0, 0)
                }
            }
            Phase::Gape(t, n) if n < g.litter().0 && t + DT > SPIT + PUSH * n as f32 => {
                self.birth(nest, g, n, out);
                Phase::Gape(t + DT, n + 1)
            }
            Phase::Gape(t, s) if t + DT < GAPE => Phase::Gape(t + DT, s),
            Phase::Gape(..) => {
                out.ev.push(Ev::Sound(Snd::Thud, c, 0.6));
                Phase::Rest((5.0 + 2.5 * self.rng.f()) * g.size.sqrt())
            }
            Phase::Choke(t) if t > DT => {
                if (self.tick + g.many as u32).is_multiple_of(50) {
                    out.ev.push(Ev::Sound(Snd::Grunt, c, 0.7));
                    let cells = vec![(c, mat::FLESH); 8];
                    out.ev.push(Ev::Voxels { cells, size: 0.06, dir: g.gaze(), force: 5.0 });
                }
                Phase::Choke(t - DT)
            }
            Phase::Choke(_) => Phase::Rest(2.0),
            Phase::Dying(t) => {
                // i petali cedono uno dopo l'altro
                let left = (g.leaves.len() as f32 * AGONY / g.many as f32).min(AGONY);
                if !g.leaves.is_empty() && t > AGONY * 1.1 - left {
                    let k = g.leaves.len() / 2;
                    g.pluck(k, Vec3::ZERO, out);
                }
                Phase::Dying(t + DT)
            }
            Phase::Dead => Phase::Dead,
        };
        g.sway();
        if matches!(g.phase, Phase::Dying(t) if t > AGONY) {
            self.swallow(g, Some(w), out);
            return true;
        }
        false
    }

    /// Chi stava in piedi sulla bocca viene scagliato via.
    fn shake_off(&mut self, g: &Throat, out: &mut Out) {
        let c = g.center();
        for i in 0..self.players.len() {
            let d = self.players[i].pos - c;
            if flat(d).length() < 1.2 * g.size && (-0.6 * g.size..1.4 * g.size).contains(&d.y) {
                let push = (g.out + flat(d).normalize_or(g.out) * 0.5) * 6.0 + Vec3::Y * 5.0;
                out.hurt.push((push, 14.0));
                self.wound(i, out);
            }
        }
    }

    /// Quante pulci e quanti scorticati possono ancora nascere da una bocca in `c`.
    fn berths(&self, c: Vec3) -> (usize, usize) {
        if self.lab.quiet {
            return (0, 0);
        }
        let here = |p: Vec3, m: &super::mind::Mind| m.aware() && p.distance(c) < CROWD;
        let fleas = self.fleas.iter().filter(|f| here(f.pos, &f.mind)).count();
        let pack = self.pack.iter().filter(|f| here(f.pos, &f.mind)).count();
        // e in tutto non più di una volta e mezza tanto: due nidi vicini non si sommano all'infinito
        let loud = self.fleas.iter().filter(|f| f.mind.aware()).count();
        let wild = self.pack.iter().filter(|f| f.mind.aware()).count();
        let left = |max: usize, near: usize, all: usize| max.saturating_sub(near).min((max + max / 2).saturating_sub(all));
        (left(MAX_FLEAS, fleas, loud), left(MAX_FLAYED, pack, wild))
    }

    /// Nasce: lo sputa in alto e in avanti, con un arco che finisce davanti al cono.
    fn birth(&mut self, nest: usize, g: &mut Throat, n: u8, out: &mut Out) {
        let (c, size) = (g.center(), g.size);
        // ogni spinta un po' più di lato, così non si cadono addosso
        let dir = Quat::from_rotation_y([0.0, 0.55, -0.55][n as usize % 3]) * g.out;
        let (_, big, small) = g.litter();
        let yaw = (-dir.x).atan2(-dir.z);
        let side = dir.cross(Vec3::Y);
        let foot = self.soil.on(c);
        let high = (c.y - foot.y - 0.35).max(0.8);
        let room = self.berths(c);
        for i in 0..small.min(room.0) {
            // a ventaglio, e quelle che escono con uno scorticato gli passano di lato
            let e = i as f32 - 0.5 * (small - 1) as f32;
            let s = side * if big > 0 && e == 0.0 { 0.0 } else { e.signum() * (0.5 + e.abs()) };
            let i = self.spawn_flea(foot + s * 0.35 * size, yaw, Mode::Fight);
            let v = dir * (3.6 + self.rng.f() * 1.5) + s * 1.9 + Vec3::Y * (3.6 + self.rng.f());
            self.fleas[i].burst_out(high + 0.3, v);
        }
        for i in 0..big.min(room.1) {
            let s = side * (i as f32 - 0.5 * (big - 1) as f32) * 1.7;
            let kind = self.breed(Some(nest));
            let mut f = Flayed::new(kind, foot + s, yaw, Mode::Fight, &mut self.ids, &mut self.rng);
            f.burst_out(high, dir * (4.4 + 0.9 * i as f32) + s * 0.6 + Vec3::Y * 3.4);
            self.pack.push(f);
        }
        g.sent += 1;
        let r = &mut self.rng;
        let cells = (0..60).map(|k| {
            let p = c + vec3(r.s(), r.s() * 0.5, r.s()) * 0.6 * size;
            (p, if k % 3 == 0 { mat::SINEW } else { mat::FLESH })
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.065, dir: g.gaze(), force: 8.0 });
        out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Roar, c, 0.6));
    }

    /// Si inghiotte: il cono frana dentro il suo pozzo e resta un anello di carne morta.
    fn swallow(&mut self, g: &mut Throat, w: Option<usize>, out: &mut Out) {
        g.alive = false;
        g.phase = Phase::Dead;
        while !g.leaves.is_empty() {
            g.pluck(0, Vec3::ZERO, out);
        }
        let (at, size, c) = (g.at, g.size, g.center());
        if let Some(w) = w {
            let grid = &self.props[w].body.grid;
            let mut parts: Vec<Vec<usize>> = vec![vec![]; 9];
            for i in grid.solid() {
                let p = grid.center(grid.cell_of(i)) / size;
                if p.y < 0.42 + 0.30 * hash3(grid.cell_of(i) / 3, 5) {
                    continue; // l'anello alla base resta
                }
                let a = (p.z + 0.4).atan2(p.x) / TAU + 0.5;
                parts[(a * 9.0) as usize % 9].push(i);
            }
            parts.retain(|p| !p.is_empty());
            self.drop(w, parts, out, |p, r| {
                let inward = flat(at - p) * 1.6;
                inward + vec3(r.s(), -0.6, r.s()) * 0.8
            });
            self.ask(w, at);
        }
        let r = &mut self.rng;
        let cells = (0..90).map(|k| {
            let p = c + vec3(r.s(), r.s() * 0.7, r.s()) * size;
            (p, [mat::FILTH, mat::FLESH, mat::MUSCLE][k % 3])
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.09, dir: Vec3::Y, force: 7.0 });
        out.ev.push(Ev::Died(c, false));
        out.ev.push(Ev::Burst(c));
        out.ev.push(Ev::Sound(Snd::Boom, c, 0.6));
        out.ev.push(Ev::Sound(Snd::Groan, c, 1.0));
        out.ev.push(Ev::Dust(at, 14.0));
        self.wake(at);
    }

    /// Per le prove automatiche: strappa tutti i petali della gola più vicina a `at`.
    pub fn quell(&mut self, at: Vec3) {
        let mut out = Out::default();
        for _ in 0..12 {
            self.maul_throats(at, 0.5, &super::BLAST, 8, &mut out);
        }
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }

    /// Scoppi e miracoli: i `most` petali più vicini a `at`, entro `r`, prendono il colpo.
    pub(super) fn maul_throats(&mut self, at: Vec3, r: f32, shot: &Shot, most: usize, out: &mut Out) {
        for g in self.nests.iter_mut().flat_map(|n| &mut n.throats).filter(|g| g.alive) {
            let c = g.center();
            if flat(c - at).length() > r + 1.5 * g.size || (c.y - at.y).abs() > r + 2.6 * g.size {
                continue;
            }
            let mid = vec3(0.0, 0.45, 0.08) * g.size;
            let mut hits: Vec<(f32, u32, Vec3)> = (g.leaves.iter())
                .map(|l| (l.parts[0].id, l.parts[0].pose.transform_point(mid)))
                .map(|(id, p)| (p.distance(at), id, p))
                .collect();
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, id, p) in hits.into_iter().take(most) {
                g.damage(id, p, (p - at).normalize_or(Vec3::Y), shot, out);
            }
        }
    }
}

/// Quanti cubetti ci sono attorno a un punto del cono.
fn near(g: &Grid, p: Vec3, size: f32) -> usize {
    let r = 0.34 * size;
    let (a, b) = (((p - r - g.origin) / g.size).as_ivec3(), ((p + r - g.origin) / g.size).as_ivec3());
    let mut n = 0;
    for z in a.z..=b.z {
        for y in a.y..=b.y {
            for x in a.x..=b.x {
                n += (g.get(IVec3::new(x, y, z)) != 0) as usize;
            }
        }
    }
    n
}

/// Angolo attorno a y per guardare verso `dir`: la faccia davanti è +z.
pub fn facing(dir: Vec3) -> f32 {
    dir.x.atan2(dir.z)
}
