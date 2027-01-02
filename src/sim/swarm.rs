//! Lo sciame: chi circonda, chi attacca, e il rito che apre il portale.
//!
//! Sei pulci libere bastano per un rito: cinque si impalano sulle punte del pentacolo, la sesta al centro.
//! Quando sono tutte piantate la stella si incide da sola, linea dopo linea. Chi cade viene sostituito finché
//! nello sciame ne restano sei; sotto le sei il rito si spezza.
use super::Mode;
use super::flayed::{Flayed, flat, meat, strands};
use super::flea::{Flea, Goal};
use super::model::{VOX, add, blend, boil, cap, fester, horn};
use super::voxel::{Grid, hash3, mat};
use super::{ARENA, Body, DT, Ev, Group, Land, Out, Shot, Snd, World};
use bevy::math::{IVec3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Pulci che servono per il rito: "più di cinque".
pub const NEED: usize = 6;
/// Raggio del pentacolo.
pub const STAR: f32 = 2.5;
/// Secondi per incidere tutta la stella, una volta piantate.
const DRAW: f32 = 5.0;
/// Quanto aspetta uno sciame prima di provare, e tra un rito e l'altro.
pub const CALM: f32 = 3.0;
const REST: f32 = 10.0;
const MAX_PORTALS: usize = 2;
/// Un portale non genera oltre questi vivi: senza fine sì, ma non tutti insieme.
pub const MAX_FLEAS: usize = 8;
pub const MAX_FLAYED: usize = 6;
/// Secondi tra un'uscita e l'altra.
const EVERY: f32 = 5.0;
/// Chi conta per quei tetti: solo chi sta attorno al portale.
const ROUND: f32 = 40.0;
/// Chi conta per il rito: le pulci sveglie attorno a chi gioca.
const CALL: f32 = 45.0;
/// Secondi perché l'anello si ricomponga, dall'uscita dei pezzi all'ultimo incastro.
const GATHER: f32 = 2.6;
/// Secondi tra l'ultimo incastro e lo squarcio che si apre.
const SEED: f32 = 0.35;
/// Spezzato l'anello, secondi in cui il vortice si mangia tutto prima di scoppiare.
const IMPLODE: f32 = 1.25;

/// Punta `k` della stella. La linea `k` va dalla punta `k*2` alla `k*2+2`, come si disegna a mano.
pub fn point(at: Vec3, yaw: f32, k: usize) -> Vec3 {
    at + Quat::from_rotation_y(yaw - k as f32 * TAU / 5.0) * vec3(0.0, 0.0, -STAR)
}

/// Il segno a terra: quanto è inciso e quanto è acceso, tutti 0..1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub id: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub cut: f32,
    pub glow: f32,
}

pub struct Rite {
    pub mark: Mark,
    /// Chi occupa le cinque punte e il centro.
    pub(super) seats: [Option<u32>; NEED],
    t: f32,
    pub broken: bool,
}

pub struct Portal {
    pub mark: Mark,
    pub body: Body,
    /// Pezzi dell'anello che si muovono da soli: mentre si ricompone e mentre si sfascia.
    pub pieces: Vec<Piece>,
    /// Quanto è composto, 0..1.
    pub grow: f32,
    /// Secondi nella fase in corso: si compone, è aperto, si sfascia.
    t: f32,
    /// Secondi dall'ultima onda d'urto.
    pub wave: f32,
    /// Secondi alla prossima uscita.
    next: f32,
    /// Quanti ne ha già fatti uscire.
    pub sent: usize,
    pub alive: bool,
    /// Cubetti per spicchio dell'anello e per nucleo, da intero.
    whole: Census,
}

/// Un decimo dell'anello.
pub struct Piece {
    pub body: Body,
    k: usize,
    /// Quando comincia a cedere.
    start: f32,
}

// ---------------------------------------------------------------------- forma del portale

const SLICES: usize = 20;
/// Sotto questa parte di uno spicchio l'anello è rotto.
pub const BREAK: f32 = 0.58;
/// Quanta parte di una pustola può andare persa prima che scoppi.
const KNOT: f32 = 0.42;
const MID: Vec3 = Vec3::new(0.0, 1.22, 0.0);
const WIDE: f32 = 1.12;
const TALL: f32 = 1.22;
/// Apertura dentro l'anello, per la membrana.
pub const HOLE: (f32, f32) = (0.98, 1.08);
pub const HOLE_AT: Vec3 = MID;

fn on_ring(a: f32) -> Vec3 {
    MID + vec3(a.sin() * WIDE, a.cos() * TALL, 0.0)
}
/// Centro di una pustola: appena fuori dall'anello, così si vede e si colpisce.
pub(super) fn knot(a: f32) -> Vec3 {
    on_ring(a) + vec3(a.sin(), a.cos(), 0.0) * 0.15
}
fn slice(p: Vec3) -> usize {
    let a = ((p.x) / WIDE).atan2((p.y - MID.y) / TALL);
    (((a / TAU).rem_euclid(1.0)) * SLICES as f32) as usize % SLICES
}

/// Anello di carne in piedi, cucito attorno a vertebre: denti verso l'interno, spuntoni fuori, cinque nuclei.
fn ring(p: Vec3) -> (u8, f32) {
    let q = p - MID;
    let a = (q.x / WIDE).atan2(q.y / TALL);
    let c = on_ring(a);
    let away = vec3(a.sin(), a.cos(), 0.0);
    let (u, v) = ((p - c).dot(away), p.z);
    let r = 0.155 + 0.035 * (a * 3.0 + 0.6).sin() + 0.06 * (-a.cos()).max(0.0);
    let twist = v.atan2(u) + a * 2.0;
    let wave = strands(twist, a * 1.4, 6.0);
    let d = vec2(u, v).length() - r - wave * 0.022;
    let pull = 0.22 + 0.45 * (a * 7.0 + 1.0).sin().max(0.0);
    let mut out = (if d < 0.0 { meat(d, -wave, pull, mat::MUSCLE) } else { mat::AIR }, d);
    if d > 0.55 {
        return out;
    }
    // radici che lo tengono al terreno
    for (x, z) in [(0.75, 0.22), (-0.75, 0.22), (0.75, -0.22), (-0.75, -0.22), (1.25, 0.05), (-1.25, 0.05)] {
        let root = cap(p, vec3(x * 0.85, 0.42, z * 0.3), vec3(x * 1.15, -0.25, z * 1.5), 0.10, 0.075);
        if root < 0.0 && out.1 > 0.0 {
            out.0 = mat::MUSCLE;
        }
        out.1 = blend(out.1, root, 0.06);
        if out.1 < 0.0 && out.0 == mat::AIR {
            out.0 = mat::MUSCLE;
        }
    }
    // vertebre: anelli d'osso attorno al tubo
    let n = (a / TAU * 14.0).round();
    let b = n * TAU / 14.0;
    let along = vec3(b.cos(), -b.sin(), 0.0);
    let s = (p - on_ring(b)).dot(along);
    let rib = vec2(vec2(u, v).length() - r - 0.004, s).length() - 0.030;
    out = add(out, mat::BONE, rib);
    // quattro borchie per anello, dove l'osso si salda
    let quarter = std::f32::consts::FRAC_PI_2;
    let e = v.atan2(u);
    let e = e - (e / quarter - 0.5).round() * quarter - quarter * 0.5;
    let l = vec2(u, v).length();
    let boss = vec3(l * e.cos() - r - 0.012, l * e.sin(), s * 0.8).length() - 0.048;
    out = add(out, mat::BONE, boss);
    // denti e spuntoni, solo quelli vicini
    let m = (a / TAU * 22.0).round();
    let h = |s| hash3(IVec3::new((m as i32).rem_euclid(22), 5, 0), s);
    let b = (m + (h(1) - 0.5) * 0.4) * TAU / 22.0;
    let (c, w) = (on_ring(b), vec3(b.sin(), b.cos(), 0.0));
    let z = (h(2) - 0.5) * 0.16;
    let base = c - w * 0.11 + Vec3::Z * z;
    let long = 0.16 + 0.12 * h(3);
    out = add(out, mat::BONE, horn(p, base, base - w * long * 0.5 + Vec3::Z * z * 0.4, base - w * long, 0.034));
    let m = (a / TAU * 14.0 - 0.5).round() + 0.5;
    let b = m * TAU / 14.0;
    if b.cos() > -0.55 {
        let h = |s| hash3(IVec3::new((m * 2.0) as i32, 6, 0), s);
        let (c, w) = (on_ring(b), vec3(b.sin(), b.cos(), 0.0));
        let side = Vec3::Z * (h(1) - 0.5) * 0.30;
        let long = 0.26 + 0.20 * h(2);
        let base = c + w * 0.10 + side * 0.4;
        out = add(out, mat::BONE, horn(p, base, base + w * long * 0.55 + side * 0.4, base + w * long + side, 0.050));
    }
    // un nucleo per ogni punta della stella
    for k in 0..5 {
        let b = k as f32 * TAU / 5.0;
        out = fester(out, mat::HEART, boil(p, knot(b), 0.165, 40 + k as u32));
    }
    out
}

/// Lo stesso anello da vicino: stesse misure e stesse pustole, carne e ossa vere.
fn fine(p: Vec3) -> (u8, f32) {
    let o = super::carnal::portal(p, MID, (WIDE, TALL), on_ring);
    (0..5).fold(o, |o, k| fester(o, mat::HEART, boil(p, knot(k as f32 * TAU / 5.0), 0.165, 40 + k as u32)))
}

fn shape() -> &'static (Grid, Census) {
    static MODEL: OnceLock<(Grid, Census)> = OnceLock::new();
    MODEL.get_or_init(|| {
        let g = Grid::creature((vec3(-1.72, -0.24, -0.56), vec3(1.72, 3.2, 0.56), VOX), 3, ring, fine);
        let w = census(&g);
        (g, w)
    })
}
/// Pezzi dell'anello: i pari portano un nucleo, i dispari li collegano.
const PARTS: usize = 10;
fn part_of(slice: usize) -> usize {
    slice.div_ceil(2) % PARTS
}
/// Centro del pezzo `k`, e suo angolo dalla cima.
fn part_at(k: usize) -> (Vec3, f32) {
    let a = k as f32 * TAU / PARTS as f32;
    (on_ring(a), a)
}
fn split(g: &mut Grid) -> [Vec<usize>; PARTS] {
    let mut parts = [const { vec![] }; PARTS];
    for i in g.solid() {
        parts[part_of(slice(g.center(g.cell_of(i))))].push(i);
    }
    parts
}
/// Scolpisce il portale prima che serva: farlo in partita ferma tutto per quasi un secondo.
pub(super) fn warm() {
    parts();
    shape();
}
/// I dieci pezzi di un anello intatto.
fn parts() -> &'static Vec<Grid> {
    static MODEL: OnceLock<Vec<Grid>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let mut g = shape().0.clone();
        split(&mut g).iter().map(|c| g.extract(c).stamp()).collect()
    })
}
/// Cubetti di ogni spicchio, poi quelli dei cinque nuclei.
type Census = [usize; SLICES + 5];
fn census(g: &Grid) -> Census {
    let mut n = [0; SLICES + 5];
    for i in g.solid() {
        let k = slice(g.center(g.cell_of(i)));
        n[k] += 1;
        if g.cells[i] == mat::HEART {
            n[SLICES + ((k as f32 + 0.5) * 5.0 / SLICES as f32).round() as usize % 5] += 1;
        }
    }
    n
}
/// Un esemplare di ciò che in gioco compare di colpo: la grafica ne prepara le superfici all'avvio.
pub fn samples() -> Vec<Body> {
    let far = Pose::from_translation(Vec3::Y * -60.0);
    [shape().0.clone()]
        .into_iter()
        .chain(parts().iter().cloned())
        .chain(super::hoarder::shapes().iter().cloned())
        .chain(super::otre::shapes().iter().cloned())
        .chain(super::kite::shapes().iter().cloned())
        .chain(super::macina::shapes().iter().cloned())
        .map(|g| Body::new(0, g, far))
        .zip(1..)
        .map(|(b, k)| Body { id: u32::MAX - k, ..b })
        .collect()
}

/// Da quando a quando il pezzo `k` vola al suo posto. Prima la base, per ultima la cima.
fn flight(k: usize) -> (f32, f32) {
    let high = (part_at(k).1.cos() + 1.0) * 0.5;
    if k % 2 == 0 { (0.95 + 0.45 * high, 0.55) } else { (1.45 + 0.70 * high, 0.42) }
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Posa con cui il punto `c` del pezzo finisce in `to`.
fn hang(to: Vec3, c: Vec3, q: Quat) -> Pose {
    Pose::from_parts(to - q * c, q)
}

impl Portal {
    fn new(mark: Mark, ids: &mut u32) -> Portal {
        let first = *ids + 1;
        *ids += 1 + PARTS as u32;
        let (g, whole) = shape().clone();
        let pose = Pose::from_parts(mark.at, Quat::from_rotation_y(mark.yaw));
        let mut p = Portal {
            mark,
            body: Body::new(first, g, pose),
            pieces: vec![],
            grow: 0.0,
            t: 0.0,
            wave: 9.0,
            next: 1.3,
            sent: 0,
            alive: true,
            whole,
        };
        for (k, g) in parts().iter().enumerate() {
            let body = Body::new(first + 1 + k as u32, g.clone(), p.gather(k, 0.0));
            p.pieces.push(Piece { body, k, start: 0.0 });
        }
        p
    }
    /// L'anello com'è adesso: intero, o a pezzi.
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        let whole = self.alive && self.pieces.is_empty();
        self.pieces.iter().map(|p| &p.body).chain(whole.then_some(&self.body))
    }
    /// Quanto è aperto lo squarcio: 1 = riempie l'anello.
    pub fn hole(&self) -> f32 {
        if !self.alive {
            // si contorce, si stringe, poi si chiude in un punto
            let u = self.t / IMPLODE;
            let twitch = (self.t * 47.0).sin() * (self.t * 31.0).cos();
            let shut = 1.0 - smooth((u - 0.80) / 0.20);
            return if self.grow < 1.0 { 0.0 } else { (1.0 - 0.45 * u + 0.10 * twitch * (1.0 - u)).max(0.0) * shut };
        }
        if self.grow < 1.0 {
            return 0.0;
        }
        if self.t < SEED {
            return 0.10 * smooth(self.t / SEED) * (1.0 + 0.4 * (self.t * 60.0).sin());
        }
        let s = self.t - SEED;
        // si gonfia un attimo prima di sputare qualcuno, e si ritrae dopo
        let load = if s > 1.5 { smooth(1.0 - self.next / 0.6) } else { 0.0 };
        1.0 - (-6.0 * s).exp() * (10.0 * s).cos() + 0.07 * load
    }
    /// Quanto gira all'impazzata, 0..1.
    pub fn frenzy(&self) -> f32 {
        if self.alive { (-(self.t - SEED).max(0.0) * 2.0).exp() } else { 1.0 }
    }

    /// Dove sta il pezzo `k` a `t` secondi dall'inizio. I pezzi coi nuclei escono dalle punte della stella e volano
    /// al loro posto; quelli che li collegano schizzano su dal terreno, sotto l'anello.
    fn gather(&self, k: usize, t: f32) -> Pose {
        let home = self.body.pose;
        let (c, a) = part_at(k);
        let (start, long) = flight(k);
        let u = ((t - start) / long).clamp(0.0, 1.0);
        let e = u.powf(2.2);
        let end = home.transform_point(c);
        let m = &self.mark;
        let (from, q) = if k % 2 == 0 {
            // arco in piedi sulla sua punta, che si dimena
            let n = k / 2;
            let up = smooth((t - 0.10 * n as f32) / 0.75);
            let w = (t * 9.0 + n as f32 * 1.9).sin() * 0.10 * up;
            let yaw = m.yaw - n as f32 * TAU / 5.0;
            let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(w) * Quat::from_rotation_z(a + w * 0.7);
            (point(m.at, m.yaw, n) + Vec3::Y * (-0.75 + 1.35 * up), q)
        } else {
            let q = home.rotation * Quat::from_rotation_z(a.sin().signum() * 2.4);
            (m.at + home.rotation * vec3(a.sin() * 0.4, -1.1, 0.25), q)
        };
        // gira attorno al centro mentre converge
        let swing = if k % 2 == 0 { 1.1 * (e * PI).sin() } else { 0.0 };
        let way = Quat::from_rotation_y(swing) * (from.lerp(end, e) - m.at) + m.at;
        hang(way + Vec3::Y * 0.75 * (e * PI).sin(), c, q.slerp(home.rotation, smooth(u * 1.15)))
    }

    /// Un passo mentre si compone.
    fn compose(&mut self, out: &mut Out) {
        let (was, t) = (self.t - DT, self.t);
        self.grow = (t / GATHER).min(1.0);
        let hit = |x: f32| was < x && x <= t;
        let mut jolt = 0.0f32;
        for i in 0..self.pieces.len() {
            let k = self.pieces[i].k;
            let (start, long) = flight(k);
            let land = start + long;
            let (c, _) = part_at(k);
            let at = self.body.pose.transform_point(c);
            if k % 2 == 0 && hit(0.10 * (k / 2) as f32 + 0.02) {
                let p = point(self.mark.at, self.mark.yaw, k / 2);
                out.ev.push(Ev::Dust(p, 7.0));
                out.ev.push(Ev::Sound(Snd::Crumble, p, 0.6));
                let cells = vec![(p + Vec3::Y * 0.1, mat::EARTH); 16];
                out.ev.push(Ev::Voxels { cells, size: 0.06, dir: Vec3::Y, force: 3.0 });
            }
            if hit(start) {
                let from = self.pieces[i].body.pose.transform_point(c);
                out.ev.push(Ev::Sound(if k % 2 == 0 { Snd::Whoosh } else { Snd::Splat }, from, 0.6));
                if k % 2 == 1 {
                    out.ev.push(Ev::Dust(self.mark.at, 8.0));
                }
            }
            if hit(land) {
                // si incastra: carne schiacciata dalle due giunture
                let q = self.body.pose.rotation;
                for s in [-1.0, 1.0] {
                    let seam = self.body.pose.transform_point(on_ring(part_at(k).1 + s * PI / PARTS as f32));
                    let cells = (0..9).map(|n| (seam, if n % 3 == 0 { mat::HEART } else { mat::FLESH })).collect();
                    out.ev.push(Ev::Voxels { cells, size: VOX, dir: q * Vec3::Z * s, force: 2.5 });
                }
                out.ev.push(Ev::Thud(at, 1.0));
                out.ev.push(Ev::Sound(Snd::Crack, at, 0.9));
                out.ev.push(Ev::Sound(Snd::Splat, at, 0.7));
            }
            if t > land {
                jolt = jolt.max((-(t - land) * 11.0).exp());
            }
        }
        let shake = vec3((t * 71.0).sin(), (t * 57.0).cos(), (t * 63.0).sin()) * 0.035 * jolt;
        for i in 0..self.pieces.len() {
            let mut p = self.gather(self.pieces[i].k, t);
            p.translation += shake;
            let b = &mut self.pieces[i].body;
            (b.prev, b.pose) = (b.pose, p);
        }
        if t >= GATHER {
            self.pieces.clear();
            (self.t, self.grow) = (0.0, 1.0);
            self.shed(Vec3::Y, 1.0, out);
        }
    }

    /// Un passo da aperto: respira, e trema prima di sputare qualcuno.
    fn breathe(&mut self, out: &mut Out) {
        let t = self.t;
        self.body.prev = self.body.pose;
        let load = smooth(1.0 - self.next / 0.6);
        let kick = (-(t - SEED).max(0.0) * 5.0).exp() * (t > SEED) as u8 as f32;
        let roll = 0.012 * (t * 1.3).sin() + 0.018 * load * (t * 52.0).sin() + 0.05 * kick * (t * 24.0).sin();
        let q = Quat::from_rotation_y(self.mark.yaw + 0.010 * (t * 0.9).cos()) * Quat::from_rotation_z(roll);
        self.body.pose = Pose::from_parts(self.mark.at, q);
        if t - DT < SEED && t >= SEED {
            self.wave = 0.0;
            let mid = self.mid();
            out.ev.push(Ev::Burst(mid));
            out.ev.push(Ev::Sound(Snd::Boom, mid, 1.0));
            out.ev.push(Ev::Sound(Snd::Roar, mid, 0.8));
            out.ev.push(Ev::Label("Portal open: break the ring to close it".into()));
            self.puff(2.2, out);
        }
    }
    /// Polvere in cerchio, dove passa l'onda d'urto.
    fn puff(&self, r: f32, out: &mut Out) {
        for k in 0..10 {
            let a = k as f32 * TAU / 10.0;
            out.ev.push(Ev::Dust(self.mark.at + vec3(a.sin(), 0.05, a.cos()) * r, 5.0));
        }
    }

    /// Un passo mentre si sfascia. Restituisce vero nel passo in cui scoppia.
    fn collapse(&mut self, out: &mut Out) -> bool {
        let (was, t) = (self.t - DT, self.t);
        let mid = self.mid();
        let axis = self.body.pose.rotation * Vec3::Z;
        for p in &mut self.pieces {
            let (c, a) = part_at(p.k);
            let u = ((t - p.start) / (IMPLODE - p.start)).clamp(0.0, 1.0);
            if was < p.start && p.start <= t {
                let at = p.body.pose.transform_point(c);
                out.ev.push(Ev::Sound(Snd::Crack, at, 0.9));
                let cells = vec![(at, mat::FLESH); 12];
                out.ev.push(Ev::Voxels { cells, size: VOX, dir: (mid - at).normalize_or(Vec3::Y), force: 3.0 });
            }
            // si scardina, poi il vortice se lo tira dentro girando
            let e = u * u * u;
            let q = Quat::from_axis_angle(axis, -1.9 * e);
            let k = p.k as f32;
            let off = self.body.pose.transform_point(c) - mid;
            let twist =
                Quat::from_rotation_x(u * u * (k * 2.7).sin() * 1.6) * Quat::from_rotation_z(u * (k * 1.3).cos());
            let shake = vec3((t * 61.0 + k).sin(), (t * 53.0 + a).cos(), (t * 47.0 + k).sin()) * 0.05 * u * (1.0 - e);
            let to = mid + q * off * (1.0 - 0.72 * e) + shake;
            p.body.prev = p.body.pose;
            p.body.pose = hang(to, c, q * self.body.pose.rotation * twist);
        }
        if (t * 9.0) as u32 != (was * 9.0) as u32 && t < IMPLODE {
            out.ev.push(Ev::Sound(Snd::Whoosh, mid, 0.5 + 0.5 * t / IMPLODE));
        }
        self.mark.glow = 1.0 + 0.8 * (t / IMPLODE).min(1.0);
        if t < IMPLODE || self.pieces.is_empty() {
            return false;
        }
        self.wave = 0.0;
        out.ev.push(Ev::Burst(mid));
        out.ev.push(Ev::Burst(mid + Vec3::Y * 0.4));
        out.ev.push(Ev::Sound(Snd::Boom, mid, 1.0));
        out.ev.push(Ev::Sound(Snd::Splat, mid, 1.0));
        out.ev.push(Ev::Dust(self.mark.at, 14.0));
        self.puff(2.6, out);
        for p in std::mem::take(&mut self.pieces) {
            let (c, _) = part_at(p.k);
            let h = |s| hash3(IVec3::splat(p.k as i32), s) * 2.0 - 1.0;
            let from = p.body.pose.transform_point(c) - mid;
            let dir = (from.normalize_or(Vec3::Y) + vec3(h(1), 0.0, h(2)) * 0.9 + Vec3::Y * 0.45).normalize_or(Vec3::Y);
            let ang = vec3(h(3), h(4), h(5)) * 7.0;
            let vel = dir * (10.0 + 3.0 * h(6));
            // si aprono di scatto: aggrovigliati com'erano si fermerebbero a vicenda
            let mut pose = p.body.pose;
            pose.translation += dir * 0.6;
            let at = mid + dir * 0.4;
            let cells = (0..26).map(|i| (at, if i % 3 == 0 { mat::BONE } else { mat::FLESH })).collect();
            out.ev.push(Ev::Voxels { cells, size: VOX * 1.4, dir, force: 9.0 });
            out.groups.push(Group { items: vec![(p.body.grid, pose)], links: vec![], vel, ang });
        }
        true
    }

    pub fn mid(&self) -> Vec3 {
        self.body.pose.transform_point(MID)
    }
    /// Punto più rovinato, tra spicchi e nuclei: 1 intero, 0 bucato da parte a parte.
    /// I nuclei tengono insieme l'anello: romperne uno è la via più corta.
    pub fn weakest(&self) -> f32 {
        let now = census(&self.body.grid);
        let left = |k: usize| now[k] as f32 / self.whole[k].max(1) as f32;
        let knot = |k: usize| 1.0 - (1.0 - left(k)) / KNOT * (1.0 - BREAK);
        (0..SLICES).map(left).chain((SLICES..now.len()).map(knot)).fold(1.0, f32::min)
    }

    pub fn damage(&mut self, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        if !self.alive {
            return;
        }
        if self.hole() == 0.0 && !self.pieces.is_empty() {
            return self.chip(at, dir, shot, out);
        }
        let pose = self.body.pose;
        // tubo spesso e teso: le armi grosse strappano più a fondo, non molto più largo
        let radius = 0.10 + shot.radius * 0.4;
        let p = pose.inverse_transform_point(at + dir * radius * 0.5);
        let g = &mut self.body.grid;
        if shot.heat > 0.0 {
            g.warm(p, radius * 3.0, shot.heat);
        }
        let gone = g.strike(p, pose.rotation.inverse() * dir, radius, shot.power * 0.7, shot.pierce);
        if !gone.is_empty() {
            out.ev.push(Ev::Voxels {
                cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: VOX,
                dir,
                force: shot.force.max(1.0),
            });
        }
        self.shed(dir, shot.force, out);
    }

    /// Colpito mentre si compone: il danno resta al pezzo e all'anello che verrà.
    fn chip(&mut self, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let radius = 0.10 + shot.radius * 0.4;
        for p in &mut self.pieces {
            let pose = p.body.pose;
            let (l, d) = (pose.inverse_transform_point(at + dir * radius * 0.5), pose.rotation.inverse() * dir);
            let gone = p.body.grid.strike(l, d, radius, shot.power * 0.7, shot.pierce);
            if gone.is_empty() {
                continue;
            }
            self.body.grid.strike(l, d, radius, shot.power * 0.7, shot.pierce);
            let cells = gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect();
            out.ev.push(Ev::Voxels { cells, size: VOX, dir, force: shot.force.max(1.0) });
        }
        if self.weakest() < BREAK {
            self.close(out);
        }
    }

    /// Schegge rimaste per aria, e controllo dell'anello: se si apre in un punto, il portale si chiude.
    fn shed(&mut self, dir: Vec3, force: f32, out: &mut Out) {
        let pose = self.body.pose;
        let g = &mut self.body.grid;
        for cells in g.components().into_iter().skip(1) {
            if cells.len() < 14 {
                let gone = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
                out.ev.push(Ev::Voxels { cells: gone.collect(), size: VOX, dir, force });
                cells.iter().for_each(|&i| _ = g.remove(i));
            } else {
                let vel = dir * (1.0 + force * 0.4) + Vec3::Y;
                out.groups.push(Group { items: vec![(g.extract(&cells), pose)], links: vec![], vel, ang: dir * 4.0 });
            }
        }
        if self.weakest() < BREAK {
            self.close(out);
        }
    }

    fn close(&mut self, out: &mut Out) {
        self.alive = false;
        let mid = self.mid();
        out.ev.push(Ev::Sound(Snd::Groan, mid, 1.0));
        out.ev.push(Ev::Sound(Snd::Crack, mid, 1.0));
        out.ev.push(Ev::Label("Ring broken: the vortex eats the portal".into()));
        if self.grow < 1.0 {
            // non era ancora aperto: i pezzi ricadono e basta
            self.t = IMPLODE + DT;
            for p in std::mem::take(&mut self.pieces) {
                let vel = Vec3::Y * 1.5;
                out.groups.push(Group { items: vec![(p.body.grid, p.body.pose)], links: vec![], vel, ang: Vec3::ZERO });
            }
            return;
        }
        // comincia a cedere da dove è rotto, e la rottura corre da tutte e due le parti
        let now = census(&self.body.grid);
        let left = |k: usize| now[k] as f32 / self.whole[k].max(1) as f32;
        let worst = (0..SLICES).min_by(|a, b| left(*a).total_cmp(&left(*b))).unwrap();
        let from = part_of(worst) as i32;
        let pose = self.body.pose;
        let g = &mut self.body.grid;
        for (k, cells) in split(g).iter().enumerate().filter(|c| c.1.len() > 60) {
            // i pezzi mai toccati escono dallo stampo: la loro superficie è già pronta
            let fresh = &parts()[k];
            let same = cells.len() == fresh.count && cells.iter().all(|&i| g.wear[i] == 0.0);
            let grid = if same { fresh.clone() } else { g.extract(cells) };
            let far = (k as i32 - from).rem_euclid(PARTS as i32);
            let far = far.min(PARTS as i32 - far) as f32;
            let body = Body::new(self.body.id + 1 + k as u32, grid, pose);
            self.pieces.push(Piece { body, k, start: 0.04 + 0.11 * far });
        }
        self.t = 0.0;
    }
}

// ---------------------------------------------------------------------- mondo

impl World {
    pub fn spawn_flea(&mut self, at: Vec3, yaw: f32, mode: Mode) -> usize {
        let mut f = Flea::new(self.soil.on(at), yaw, mode, &mut self.ids, &mut self.rng);
        let d = at - self.players[self.nearest(at)].pos;
        f.slot = d.x.atan2(d.z);
        self.fleas.push(f);
        self.fleas.len() - 1
    }

    /// Uno sciame che arriva da lontano, davanti a chi gioca.
    pub fn spawn_swarm(&mut self, n: usize, mode: Mode) {
        let front = Quat::from_rotation_y(self.players[0].yaw);
        let c = self.players[0].pos;
        for i in 0..n {
            let (row, col) = ((i / 4) as f32, (i % 4) as f32 - 1.5);
            let j = vec3(self.rng.s(), 0.0, self.rng.s()) * 0.4;
            let mut at = c + front * (vec3(col * 1.3 + row * 0.5, 0.0, -11.0 - row * 1.5) + j);
            at = super::gloom::hold(vec3(at.x, 0.0, at.z), 0.0);
            for _ in 0..12 {
                match self.props.probe(at, 0.4, 0.05, 0.6) {
                    Some((push, _)) => at += push + front * vec3(0.0, 0.0, 0.4),
                    None => break,
                }
            }
            let d = c - at;
            self.spawn_flea(at, (-d.x).atan2(-d.z), mode);
        }
    }

    pub(super) fn run_swarm(&mut self, out: &mut Out) {
        self.herd(out);
        self.run_rite(out);
        self.run_portals(out);
        for i in 0..self.fleas.len() {
            if self.asleep(&self.fleas[i].mind, self.fleas[i].pos) {
                self.fleas[i].bodies_mut().for_each(|b| b.prev = b.pose);
                continue;
            }
            let who = self.nearest(self.fleas[i].pos);
            let target = self.players[who].pos;
            let rival = self.rival(self.fleas[i].id, self.fleas[i].pos);
            let target = rival.map_or(target, |r| r.at.with_y(target.y));
            let f = &mut self.fleas[i];
            f.meek = rival.is_none();
            if rival.is_some() && !matches!(f.goal, Goal::Stake(_)) {
                f.goal = Goal::Strike;
                f.cool = f.cool.min(0.4);
            }
            // tra dentro e fuori di una buca si passa dalla rampa
            let climbing = rival.is_none() && f.grip.on;
            let (at, high) = (f.pos, target.y - f.pos.y > 2.2);
            let way = if rival.is_some() || climbing && !self.soil.aboard(at) { target } else { self.paths.way(&self.soil, at, target, who) };
            let road = way != target && self.soil.aboard(at);
            let way = if climbing || !high || rival.is_some() || road { way } else { self.rung(at, who).unwrap_or(way) };
            let f = &mut self.fleas[i];
            f.road = road.then_some(way.y);
            // da vicino non le serve la strada: non deve arrivargli addosso. Dentro la creatura sì: la sala può essere oltre una parete
            let far = rival.is_some() || road || flat(target - at).length() > super::mind::AWAY + 7.0;
            if way != target && far && !f.mind.aside && !matches!(f.goal, Goal::Stake(_) | Goal::Graze(_) | Goal::Lurk(_)) {
                f.goal = Goal::Ring(way);
            }
            if f.pos.distance(f.jam.0) > 1.2 || f.held() || !f.mind.aware() {
                f.jam = (f.pos, 0.0);
            }
            f.jam.1 += DT;
            if f.jam.1 > 3.0 && !f.airborne() && self.props.probe(f.pos, 0.6, 0.1, 0.8).is_some() {
                // le prime volte un salto verso la meta; se ricade lì è in una fessura, e le pareti annullano ogni spinta
                f.snag = if f.snag.0.distance(f.pos) < 2.5 { (f.snag.0, f.snag.1 + 1) } else { (f.pos, 0) };
                let (at, d) = (f.pos, flat(way - f.pos).normalize_or(Vec3::X));
                f.jam = (at, 0.0);
                let out = if f.snag.1 < 2 { None } else { self.gap(at, d, who) };
                let f = &mut self.fleas[i];
                match out {
                    Some(to) => f.leap_free(to),
                    None => f.burst_out(0.05, d * 4.2 + Vec3::Y * 8.0),
                }
            }
            let f = &mut self.fleas[i];
            let aim = if road && f.grip.on { way } else { target };
            f.update(DT, aim, &Land { props: &self.props, soil: &self.soil }, &mut self.rng, out);
            f.pos = super::gloom::hold(f.pos, 0.0);
            match rival {
                Some(r) => self.betray(r, out),
                None => self.wound(who, out),
            }
        }
        // a terra non si sovrappongono, e chi cammina le sposta
        for i in 0..self.fleas.len() {
            let (a, b) = self.fleas.split_at_mut(i + 1);
            let a = &mut a[i];
            if a.airborne() || a.held() {
                continue;
            }
            for b in b.iter_mut().filter(|b| !b.airborne()) {
                let d = flat(b.pos - a.pos);
                if d.length() < 0.42 && (b.pos.y - a.pos.y).abs() < 0.5 {
                    let push = d.normalize_or(Vec3::X) * (0.42 - d.length()) * 0.25;
                    a.pos -= push;
                    if !b.held() {
                        b.pos += push;
                    }
                }
            }
            let near = self.players.iter().map(|p| (p.pos, 0.45)).chain(self.pack.iter().map(|f| (f.pos, 0.7)));
            for (p, r) in near {
                let d = flat(a.pos - p);
                if d.length() < r && (a.pos.y - p.y).abs() < 1.6 {
                    a.pos += d.normalize_or(Vec3::X) * (r - d.length()) * 0.3;
                }
            }
        }
        let dead: Vec<u32> = self.fleas.iter().filter(|f| !f.alive).map(|f| f.id).collect();
        self.squashed += dead.len();
        let fallen: Vec<Vec3> = self.fleas.iter().filter(|f| !f.alive).map(|f| f.pos).collect();
        fallen.into_iter().for_each(|p| self.grieve(p, false));
        dead.into_iter().for_each(|id| self.alms(id, super::miracle::ALMS[1]));
        self.fleas.retain(|f| f.alive);
    }

    /// Un posto libero per la stella: vicino ma non addosso a chi gioca, lontano dalle strutture.
    fn star_spot(&mut self) -> Option<Vec3> {
        let me = self.players[0].pos;
        let near: Vec<Vec3> = self.fleas.iter().filter(|f| f.mind.aware() && f.pos.distance(me) < CALL).map(|f| f.pos).collect();
        let mid = near.iter().sum::<Vec3>() / near.len().max(1) as f32;
        let p = self.players[self.nearest(mid)].pos;
        let mut best: Option<(f32, Vec3)> = None;
        for _ in 0..24 {
            let (a, r) = (self.rng.f() * TAU, 11.0 + 6.0 * self.rng.f());
            // la quota di chi gioca: in una caverna il suolo è il pavimento, non il prato sopra
            let at = self.soil.on(vec3(p.x + a.sin() * r, p.y, p.z + a.cos() * r));
            let edge = ARENA - STAR - 0.5;
            let clear = at.x.abs() < edge
                && at.z.abs() < edge
                && self.soil.level(at, STAR + 0.6, 0.11)
                && (at.y - mid.y).abs() < 5.0
                && self.props.probe(at, STAR + 0.4, 0.05, 2.5).is_none()
                && self.portals.iter().all(|q| q.mark.at.distance(at) > 7.0);
            let far = at.distance(mid);
            if clear && best.is_none_or(|b| far < b.0) {
                best = Some((far, at));
            }
        }
        best.map(|b| b.1)
    }

    fn run_rite(&mut self, out: &mut Out) {
        let who = self.players[0].pos;
        let able = |f: &Flea| f.alive && f.mode == Mode::Fight && f.legs() == 2 && f.mind.aware() && f.pos.distance(who) < CALL;
        let count = self.fleas.iter().filter(|f| able(f)).count();
        // in un nido ci sono già le gole: lì un portale alla volta
        let deep = self.nests.iter().any(|n| n.pure.is_none() && !n.lone() && n.alive() > 0 && n.inside(who) > -8.0);
        let most = if deep { 1 } else { MAX_PORTALS };
        let Some(mut rite) = self.rite.take() else {
            let open = self.portals.iter().filter(|p| p.alive).count();
            if count < NEED || open >= most {
                self.calm = self.calm.max(CALM);
                return;
            }
            self.calm -= DT;
            if self.calm > 0.0 {
                return;
            }
            self.calm = 1.0;
            if let Some(at) = self.star_spot() {
                self.ids += 1;
                let d = self.players[self.nearest(at)].pos - at;
                let mark = Mark { id: self.ids, at, yaw: (-d.x).atan2(-d.z), cut: 0.0, glow: 0.0 };
                self.rite = Some(Rite { mark, seats: [None; NEED], t: 0.0, broken: false });
                out.ev.push(Ev::Label("The fleas are looking for a place for their rite".into()));
            }
            return;
        };
        rite.t += DT;
        let m = &mut rite.mark;
        if rite.broken {
            m.glow -= DT / 1.2;
            if m.glow > 0.0 {
                self.rite = Some(rite);
            }
            return;
        }
        // chi è caduto lascia il posto a un'altra
        let (mut free, mut swaps) = (vec![], 0);
        for f in &self.fleas {
            if able(f) && !rite.seats.contains(&Some(f.id)) {
                free.push((f.id, f.pos));
            }
        }
        for k in 0..NEED {
            let live = rite.seats[k].is_some_and(|id| self.fleas.iter().any(|f| f.id == id && (able(f) || f.held())));
            if live {
                continue;
            }
            swaps += rite.seats[k].is_some() as usize;
            let seat = if k < 5 { point(m.at, m.yaw, k) } else { m.at };
            let near = (0..free.len()).min_by(|a, b| free[*a].1.distance(seat).total_cmp(&free[*b].1.distance(seat)));
            rite.seats[k] = near.map(|i| free.swap_remove(i).0);
        }
        let seated: usize = rite.seats.iter().flatten().count();
        if seated < NEED || rite.t > 14.0 && m.cut == 0.0 {
            rite.broken = true;
            m.glow = m.glow.max(0.05);
            self.calm = REST * 0.5;
            if m.cut > 0.0 {
                out.ev.push(Ev::Label("Fewer than six left: the pentacle goes out".into()));
                out.ev.push(Ev::Sound(Snd::Groan, m.at, 0.8));
            }
            for f in &mut self.fleas {
                f.release(&mut self.rng);
            }
            // tornano tutte a caccia
            rite.seats = [None; NEED];
            self.rite = Some(rite);
            return;
        }
        if swaps > 0 {
            out.ev.push(Ev::Label("Another flea takes the place of the fallen one".into()));
        }
        let mut held = 0;
        for (k, id) in rite.seats.iter().enumerate() {
            if let Some(f) = self.fleas.iter_mut().find(|f| Some(f.id) == *id) {
                f.goal = Goal::Stake(if k < 5 { point(m.at, m.yaw, k) } else { m.at });
                held += f.held() as usize;
            }
        }
        // si incide solo quando sono tutte piantate; se ne manca una torna indietro piano
        let was = m.cut;
        if held == NEED {
            m.cut = (m.cut + DT / DRAW).min(1.0);
            if self.tick % 5 == 0 {
                // schegge accese dal punto in cui si sta incidendo
                let k = (m.cut * 5.0) as usize;
                let (a, b) = (point(m.at, m.yaw, k * 2 % 5), point(m.at, m.yaw, (k * 2 + 2) % 5));
                let tip = a.lerp(b, (m.cut * 5.0).fract());
                out.ev.push(Ev::Voxels { cells: vec![(tip, mat::HEART); 2], size: 0.03, dir: Vec3::Y, force: 1.5 });
            }
            if was == 0.0 {
                out.ev.push(Ev::Label("Impaled: they are opening a portal".into()));
                out.ev.push(Ev::Sound(Snd::Roar, m.at, 0.8));
            }
        } else {
            m.cut = (m.cut - DT * 0.05).max(0.0);
        }
        let hot = if held == NEED { 1.0 } else { 0.15 + 0.1 * held as f32 };
        m.glow += (hot - m.glow) * 0.06;
        if m.cut > was && (m.cut * 5.0) as u32 > (was * 5.0) as u32 {
            out.ev.push(Ev::Sound(Snd::Crack, m.at, 0.8));
        }
        if m.cut >= 1.0 {
            out.ev.push(Ev::Burst(m.at + Vec3::Y));
            out.ev.push(Ev::Sound(Snd::Boom, m.at, 0.7));
            out.ev.push(Ev::Label("The pentacle is complete: something is coming out".into()));
            let portal = Portal::new(Mark { glow: 1.0, ..*m }, &mut self.ids);
            self.portals.push(portal);
            for f in self.fleas.iter_mut().filter(|f| rite.seats.contains(&Some(f.id))) {
                f.release(&mut self.rng);
            }
            self.calm = REST;
            return;
        }
        self.rite = Some(rite);
    }

    /// Un portale già aperto, per prove e test.
    pub fn open_portal(&mut self, at: Vec3, yaw: f32) {
        self.ids += 1;
        let mark = Mark { id: self.ids, at, yaw, cut: 1.0, glow: 1.0 };
        let p = Portal::new(mark, &mut self.ids);
        self.portals.push(p);
    }

    fn run_portals(&mut self, out: &mut Out) {
        for k in 0..self.portals.len() {
            let c = self.portals[k].mid();
            let fleas = self.fleas.iter().filter(|f| f.pos.distance(c) < ROUND).count();
            let flayed = self.pack.iter().filter(|f| f.pos.distance(c) < ROUND).count();
            let p = &mut self.portals[k];
            p.t += DT;
            p.wave += DT;
            if !p.alive {
                if p.t > IMPLODE + DT * 0.5 && p.pieces.is_empty() {
                    p.mark.glow -= DT * 1.5;
                    continue;
                }
                let (boom, mid, pull) = (p.collapse(out), p.mid(), (p.t / IMPLODE).min(1.0));
                if boom {
                    self.shock(mid, out)
                } else {
                    self.suck(mid, pull, out)
                }
                continue;
            }
            if p.grow < 1.0 {
                p.compose(out);
                continue;
            }
            p.breathe(out);
            p.next -= DT;
            if p.next > 0.0 {
                continue;
            }
            p.next = EVERY;
            // uno scorticato, poi due pulci; se di uno ce n'è già troppi tocca all'altro
            let big = p.sent % 2 == 0;
            let (big, small) = match (fleas < MAX_FLEAS, flayed < MAX_FLAYED) {
                (true, true) => (big, !big),
                (a, b) => (b, a),
            };
            if !big && !small {
                p.next = 1.0;
                continue;
            }
            p.sent += 1;
            let mid = p.mid();
            let to = self.players[self.nearest(mid)].pos;
            let p = &self.portals[k];
            let n = p.body.pose.rotation * Vec3::Z;
            let n = n * if (to - mid).dot(n) < 0.0 { -1.0 } else { 1.0 };
            let yaw = (-n.x).atan2(-n.z);
            out.ev.push(Ev::Sound(Snd::Splat, mid, 0.8));
            out.ev.push(Ev::Sound(Snd::Roar, mid, 0.4));
            if big {
                let kind = self.breed(None);
                let mut f = Flayed::new(kind, self.soil.on(mid + n * 0.2), yaw, Mode::Fight, &mut self.ids, &mut self.rng);
                f.burst_out(1.05, n * 5.0 + Vec3::Y * 2.0);
                self.pack.push(f);
            }
            for i in 0..if small { 2.min(MAX_FLEAS - fleas) } else { 0 } {
                let s = i as f32 * 2.0 - 1.0;
                let across = n.cross(Vec3::Y) * s;
                let i = self.spawn_flea(flat(mid) + across * 0.30, yaw, Mode::Fight);
                let v = n * (4.0 + self.rng.f() * 2.0) + across * 1.5 + Vec3::Y * (2.5 + self.rng.f());
                self.fleas[i].burst_out(0.9, v);
            }
        }
        self.portals.retain(|p| p.alive || p.mark.glow > 0.0);
        // l'anello è solido: ci si passa attraverso solo dal buco
        for q in self.portals.iter().filter(|q| q.alive && q.grow > 0.5) {
            for p in &mut self.players {
                let l = q.body.pose.inverse_transform_point(p.pos);
                let side = l.x.abs() - 1.05;
                if l.z.abs() < 0.55 && side.abs() < 0.55 && l.y < 2.5 {
                    p.pos += q.body.pose.rotation * Vec3::Z * (0.55 - l.z.abs()) * if l.z < 0.0 { -0.5 } else { 0.5 };
                }
            }
        }
    }

    /// Il posto libero più vicino da cui la strada verso chi gioca non si allunga, a cominciare dalla direzione `d`.
    fn gap(&self, at: Vec3, d: Vec3, who: usize) -> Option<Vec3> {
        let now = self.paths.left(&self.soil, at, who).unwrap_or(f32::MAX);
        [1.6, 2.4, 3.2, 4.2].into_iter().find_map(|r| {
            (0..12).find_map(|k: i32| {
                let turn = (k + 1) / 2 * if k % 2 == 0 { 1 } else { -1 };
                let to = self.soil.on(at + Quat::from_rotation_y(turn as f32 * TAU / 12.0) * d * r);
                let free = (to.y - at.y).abs() < 1.5
                    && self.soil.slip(to).is_none()
                    && self.props.probe(to, 0.5, 0.05, 0.9).is_none()
                    && self.paths.left(&self.soil, to, who).is_some_and(|l| l < now + 1.0);
                free.then_some(to)
            })
        })
    }

    /// Il vortice di un portale che cede tira dentro ciò che ha vicino; le pulci che ci arrivano spariscono.
    fn suck(&mut self, mid: Vec3, pull: f32, out: &mut Out) {
        for f in self.fleas.iter_mut().filter(|f| !f.held()) {
            let d = mid - f.center();
            let l = d.length();
            if l < 0.9 {
                f.pulp(d.normalize_or(Vec3::Y), 4.0, &mut self.rng, out);
            } else if l < 5.5 {
                f.pos += flat(d) / l * 5.5 * pull * (1.0 - l / 5.5) * DT;
            }
        }
        for f in &mut self.pack {
            let d = flat(mid - f.pos);
            if d.length() < 5.0 {
                f.pos += d.normalize_or_zero() * 1.6 * pull * (1.0 - d.length() / 5.0) * DT;
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let d = mid - b.center_of_mass();
            let l = d.length();
            if l < 6.0 && b.mass() < 120.0 {
                let k = 34.0 * pull * (1.0 - l / 6.0) * DT;
                b.apply_impulse((d.normalize_or_zero() + Vec3::Y * 0.35) * k * b.mass(), true);
            }
        }
        for p in &mut self.players {
            let d = flat(mid - p.pos);
            if d.length() < 5.0 {
                p.vel += d.normalize_or_zero() * 9.0 * pull * (1.0 - d.length() / 5.0) * DT;
            }
        }
    }
    /// Lo scoppio finale: butta tutti indietro, non ferisce.
    fn shock(&mut self, mid: Vec3, out: &mut Out) {
        let away = |p: Vec3| flat(p - mid).normalize_or(Vec3::X);
        for f in self.fleas.iter_mut().filter(|f| f.center().distance(mid) < 5.0) {
            f.toss(away(f.pos) * 6.0 + Vec3::Y * 4.0, &mut self.rng);
        }
        for f in self.pack.iter_mut().filter(|f| f.center().distance(mid) < 3.6) {
            f.toss(away(f.pos) * 5.0 + Vec3::Y * 4.0, &mut self.rng, out);
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let d = b.center_of_mass() - mid;
            if d.length() < 6.0 {
                let k = 9.0 / (1.0 + d.length() * 0.5);
                b.apply_impulse((d.normalize_or(Vec3::Y) + Vec3::Y * 0.4) * k * b.mass(), true);
            }
        }
        for p in &mut self.players {
            let d = p.pos + Vec3::Y - mid;
            if d.length() < 4.5 {
                p.vel += (flat(d).normalize_or(Vec3::Z) + Vec3::Y * 0.5) * (4.5 - d.length()) * 1.8;
                p.grounded = false;
            }
        }
    }

    /// Segni accesi a terra: quello del rito in corso e quelli sotto i portali.
    pub fn marks(&self) -> impl Iterator<Item = &Mark> {
        self.rite.iter().map(|r| &r.mark).chain(self.portals.iter().map(|p| &p.mark))
    }

    /// Esplosione sullo sciame e sui portali.
    pub(super) fn blast_swarm(&mut self, at: Vec3, shot: &Shot, out: &mut Out) {
        for f in &mut self.fleas {
            let d = f.center() - at;
            let l = d.length();
            let dir = (d + Vec3::Y * 0.3).normalize_or(Vec3::Y);
            if l < 2.3 {
                f.pulp(dir, shot.force * (1.0 - l / 3.5), &mut self.rng, out);
            } else if l < 4.5 && !f.held() {
                let k = 1.0 - l / 4.5;
                f.toss(vec3(dir.x, 0.0, dir.z) * (2.0 + 7.0 * k) + Vec3::Y * (2.5 + 4.0 * k), &mut self.rng);
            }
        }
        self.blast_portals(at, 1.3, shot, out);
    }
    /// Il colpo prende l'anello dei portali entro `reach`.
    pub(super) fn blast_portals(&mut self, at: Vec3, reach: f32, shot: &Shot, out: &mut Out) {
        for p in &mut self.portals {
            // la carne più vicina al centro dello scoppio
            let l = p.body.pose.inverse_transform_point(at);
            let a = (l.x / WIDE).atan2((l.y - MID.y) / TALL);
            let near = p.body.pose.transform_point(on_ring(a));
            let d = near - at;
            if d.length() < reach {
                let dir = d.normalize_or(Vec3::Y);
                p.damage(near - dir * 0.12, dir, shot, out);
            }
        }
    }

    /// Fuoco sullo sciame: si passa dall'una all'altra. Restituisce chi brucia e dove.
    pub(super) fn blaze_swarm(&mut self, out: &mut Out) -> Vec<(u32, Vec<Vec3>)> {
        let mut hot = vec![];
        let lit: Vec<Vec3> = self.fleas.iter().filter(|f| f.burning).map(|f| f.center()).collect();
        let t = self.tick;
        for f in self.fleas.iter_mut().filter(|f| super::turn(f.id, t)) {
            if f.burning {
                hot.push((f.id, vec![f.center()]));
                f.scorch(DT * 6.0, &mut self.rng, out);
            } else if lit.iter().any(|p| p.distance(f.center()) < 0.75) && self.rng.f() < 0.12 {
                f.ignite(out);
            }
        }
        for p in self.portals.iter_mut().filter(|p| p.alive && p.body.grid.burning() && super::turn(p.body.id, t)) {
            let (flames, eaten) = p.body.grid.burn(DT * 6.0, 0.25);
            let pose = p.body.pose;
            hot.push((p.body.id, flames.iter().take(4).map(|l| pose.transform_point(*l)).collect()));
            if eaten && (t + p.body.id) % 24 == 0 {
                p.body.grid.rev += 1;
                p.shed(Vec3::NEG_Y, 0.5, out);
            }
        }
        hot
    }
}
