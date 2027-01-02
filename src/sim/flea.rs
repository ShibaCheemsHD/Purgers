//! La pulce: il piccolo da sciame della Carne.
//!
//! Alta al ginocchio, un colpo e muore: è pericolosa perché sono tante. Gira attorno alla preda e le salta attraverso;
//! se la preda sta in alto ci arriva a saltelli su per la parete (vedi `climb`), e le salta addosso da lì. Per il rito (vedi `swarm`) si pianta a terra da sola: in volo stringe le
//! due zampe sotto la pancia, le avvita in un palo unico e ci cade sopra.
use super::carnal;
use super::climb::{self, Grip, Hold};
use super::flayed::{along, bend, damp, flat, meat, strands};
use super::gait::{dice, drift};
use super::mind::Mind;
use super::model::{self, add, blend, cap, ell, horn};
use super::voxel::{Grid, mat};
use super::{Body, Ev, Group, Out, Rng, Shot, Snd, WallProbe, Way};
use super::{Mode, wrap};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Cubetti fini la metà di quelli degli altri: il corpo è lungo mezzo metro.
const VOX: f32 = model::VOX * 0.5;
/// Il buco più largo che un colpo le lascia nel corpo, in metri.
const HOLE: f32 = 0.07;
const THIGH: f32 = 0.30;
const SHIN: f32 = 0.50;
/// Altezza del bacino da terra, in piedi.
const STAND: f32 = 0.27;
/// Quanto delle zampe unite entra nel terreno.
const BURIED: f32 = 0.16;
/// Zampe unite in un palo, rispetto al bacino: dove si toccano le ginocchia e dove finiscono le punte.
const KNOT: Vec3 = Vec3::new(0.026, -0.292, 0.04);
const TIP: Vec3 = Vec3::new(0.007, -0.292 - SHIN, 0.04);
/// Altezza del bacino quando è piantata.
const HELD: f32 = -TIP.y - BURIED;
const G: f32 = 13.0;
/// Salto più lungo, in metri.
const JUMP: f32 = 4.2;
/// Quanto è largo ciò che assaggia attorno a sé quando si arrampica.
const FEEL: f32 = 0.30;
/// Quanto in alto arriva con un balzo da terra, e da che altezza sopra di lei la preda va raggiunta arrampicandosi.
const REACH: f32 = 2.6;
const ABOVE: f32 = 0.9;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bit {
    Body,
    Thigh(usize),
    Shin(usize),
}
/// Pari = sinistra.
const BITS: [Bit; 5] = [Bit::Body, Bit::Thigh(0), Bit::Thigh(1), Bit::Shin(0), Bit::Shin(1)];
impl Bit {
    fn id(self) -> usize {
        match self {
            Bit::Body => 0,
            Bit::Thigh(k) => 1 + k,
            Bit::Shin(k) => 3 + k,
        }
    }
}
fn side(k: usize) -> f32 {
    if k == 0 { -1.0 } else { 1.0 }
}
fn hip(k: usize) -> Vec3 {
    vec3(side(k) * 0.085, 0.0, 0.07)
}
/// Dove poggia il piede, rispetto al centro.
fn rest(k: usize) -> Vec3 {
    vec3(side(k) * 0.17, 0.0, -0.03)
}

// ---------------------------------------------------------------------- forma

pub(super) fn body(p: Vec3) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    // gobba alta dietro, testa bassa davanti
    let rear = ell(p, vec3(0.0, 0.035, 0.085), vec3(0.108, 0.135, 0.165));
    let hump = ell(p, vec3(0.0, 0.075, -0.06), vec3(0.090, 0.115, 0.135));
    let head = ell(p, vec3(0.0, -0.005, -0.20), vec3(0.058, 0.072, 0.095));
    let mut d = blend(blend(rear, hump, 0.03), head, 0.04);
    let wave = strands((p.y - 0.04).atan2(p.x), p.z * 2.0, 9.0);
    d -= wave * 0.009;
    let mut out = (if d < 0.0 { meat(d * 2.0, -wave, 0.02, mat::MUSCLE_Z) } else { mat::AIR }, d);
    // sella di tendine sotto la pancia: è lì che le zampe si stringono quando si pianta
    let seat = ell(p, vec3(0.0, -0.075, 0.045), vec3(0.075, 0.045, 0.085));
    if seat < 0.0 && out.1 > -0.02 {
        out.0 = mat::SINEW;
    }
    out.1 = blend(out.1, seat, 0.02);
    if out.1 < 0.0 && out.0 == mat::AIR {
        out.0 = mat::SINEW;
    }
    // setole d'osso piegate all'indietro
    for (y, z, l) in [(0.150, -0.11, 0.10), (0.170, -0.03, 0.14), (0.145, 0.11, 0.12), (0.095, 0.18, 0.09)] {
        let a = vec3(0.026, y, z);
        out = add(out, mat::BONE, horn(q, a, a + vec3(0.012, l * 0.5, l * 0.3), a + vec3(0.02, l * 0.75, l), 0.0135));
    }
    // bocca: tre uncini
    let f = horn(q, vec3(0.034, -0.045, -0.255), vec3(0.046, -0.095, -0.30), vec3(0.016, -0.135, -0.275), 0.0135)
        .min(horn(p, vec3(0.0, -0.02, -0.28), vec3(0.0, -0.05, -0.335), vec3(0.0, -0.115, -0.32), 0.0145));
    out = add(out, mat::BONE, f);
    // uncini del petto, per tenersi alla preda
    let h = horn(q, vec3(0.06, -0.01, -0.12), vec3(0.115, -0.05, -0.17), vec3(0.080, -0.115, -0.215), 0.015);
    add(out, mat::BONE, h)
}

/// Coscia da salto: tutta muscolo. Da 0 a -THIGH lungo y, x = verso l'esterno.
fn thigh(p: Vec3) -> (u8, f32) {
    let t = (-p.y / THIGH).clamp(0.0, 1.0);
    let r = 0.030 + 0.036 * (t * PI).sin().powf(0.8) * (1.15 - 0.5 * t);
    let wave = strands(p.z.atan2(p.x), p.y * 2.5, 5.0);
    let d = cap(p, Vec3::ZERO, vec3(0.0, -THIGH, 0.0), r, r) - wave * 0.008;
    let pull = ((t - 0.55) * 2.4).clamp(0.0, 0.9);
    let mut out = (if d < 0.0 { meat(d * 2.0, -wave, pull, mat::MUSCLE) } else { mat::AIR }, d);
    let joint = vec3(p.x, p.y + THIGH, p.z.abs());
    out = add(out, mat::BONE, joint.distance(vec3(0.0, 0.0, 0.017)) - 0.027);
    let a = vec3(0.0, -THIGH, 0.0);
    add(out, mat::BONE, horn(p, a, a + vec3(0.02, -0.04, 0.0), a + vec3(0.045, -0.10, 0.0), 0.020))
}

/// Stinco: osso nudo con le barbe dietro. Punta in (0, -SHIN, 0).
fn shin(p: Vec3) -> (u8, f32) {
    let d = horn(p, Vec3::ZERO, vec3(0.030, -SHIN * 0.5, 0.0), vec3(0.0, -SHIN, 0.0), 0.027);
    let mut out = (if d < 0.0 { mat::BONE } else { mat::AIR }, d);
    out = add(out, mat::BONE, p.length() - 0.031);
    for t in [0.30, 0.48, 0.66] {
        let a = vec3(0.030 * (t * PI).sin(), -SHIN * t, 0.0);
        out = add(out, mat::BONE, horn(p, a, a + vec3(0.03, 0.01, 0.0), a + vec3(0.055, 0.045, 0.0), 0.012));
    }
    let wave = strands(p.z.atan2(p.x), p.y, 4.0);
    let cuff = cap(p, Vec3::ZERO, vec3(0.014, -0.11, 0.0), 0.034, 0.016) - wave * 0.004;
    if out.1 > -0.008 && cuff < 0.0 {
        out.0 = meat(cuff, -wave, 0.45, mat::MUSCLE);
    }
    out.1 = out.1.min(cuff);
    out
}

pub fn shapes() -> &'static [Grid; 3] {
    static MODEL: OnceLock<[Grid; 3]> = OnceLock::new();
    MODEL.get_or_init(|| {
        type Form = fn(Vec3) -> (u8, f32);
        let jobs: [(Vec3, Vec3, Form, Form); 3] = [
            (vec3(-0.16, -0.24, -0.38), vec3(0.16, 0.32, 0.34), body, |p| carnal::cover(p, 0.36, 500, 0.0, carnal::flea)),
            (vec3(-0.10, -0.44, -0.10), vec3(0.10, 0.08, 0.10), thigh, |p| carnal::cover(p, 0.36, 520, 0.0, |p| carnal::flea_thigh(p, THIGH))),
            (vec3(-0.06, -0.52, -0.06), vec3(0.12, 0.06, 0.06), shin, |p| carnal::flea_shin(p, SHIN)),
        ];
        std::thread::scope(|s| {
            jobs.map(|(lo, hi, f, new)| s.spawn(move || Grid::creature((lo, hi, VOX), 3, f, new))).map(|j| j.join().unwrap())
        })
    })
}
fn shape(b: Bit) -> &'static Grid {
    &shapes()[match b {
        Bit::Body => 0,
        Bit::Thigh(_) => 1,
        Bit::Shin(_) => 2,
    }]
}

// ---------------------------------------------------------------------- stato

/// Cosa le chiede lo sciame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// Stare lì attorno, in cerchio.
    Ring(Vec3),
    /// Pascolare: saltelli corti, senza guardare chi gioca.
    Graze(Vec3),
    /// Arrivarci in fretta, a zig-zag.
    Dart(Vec3),
    /// Andare lì e restarci acquattata, a guardare.
    Lurk(Vec3),
    /// Saltare attraverso la preda.
    Strike,
    /// Impalarsi in quel punto.
    Stake(Vec3),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// A terra: sceglie il prossimo salto.
    Sit,
    /// Si alza in punta e trilla per avvisare le altre.
    Alarm,
    Crouch {
        to: Vec3,
        bite: bool,
    },
    Hop {
        bite: bool,
    },
    /// Salto sul posto da cui ricade impalandosi.
    Spring,
    /// Impalata: ferma finché dura il rito.
    Held,
    Tumble(f32),
}

pub struct Flea {
    pub id: u32,
    bits: [Option<Body>; 5],
    /// Quanto le zampe sono unite in un palo, 0..1, e di quanto si sono avvitate, in radianti.
    join: f32,
    drill: f32,
    pub pos: Vec3,
    /// Altezza dei piedi da terra.
    pub y: f32,
    pub vel: Vec3,
    y_v: f32,
    pub yaw: f32,
    pitch: f32,
    roll: f32,
    high: f32,
    feet: [Vec3; 2],
    pub act: Act,
    pub t: f32,
    /// Quante cose ha già fatto: a ogni salto i dadi cambiano.
    nth: u32,
    pub goal: Goal,
    pub cool: f32,
    wait: f32,
    pub mode: Mode,
    pub burning: bool,
    pool: f32,
    pub alive: bool,
    /// Posto nel cerchio attorno alla preda, in radianti.
    pub slot: f32,
    pub seed: f32,
    /// Secondi che le restano da statua di sale.
    pub still: f32,
    pub mind: Mind,
    /// Lascia stare chi gioca: morde solo i rivali.
    pub meek: bool,
    /// In una folla, 0..1: da lontano salta più lungo e aspetta meno.
    pub rush: f32,
    /// Come si muove la preda: il morso punta dove sta andando.
    pub prey: Vec3,
    /// Da che parte va il prossimo salto a zig-zag.
    zig: f32,
    /// Dove è ferma e da quanto: incastrata tra due cose, ne esce con un salto alto.
    pub jam: (Vec3, f32),
    /// Dove ha già provato a liberarsi, e quante volte: ogni volta salta da un'altra parte.
    pub snag: (Vec3, usize),
    pub grip: Grip,
    /// A che quota porta la strada dentro la creatura: lì non basta che la preda stia in alto per salire una parete.
    pub road: Option<f32>,
    /// Nel salto con cui esce da una fessura le pareti non la fermano, finché non tocca terra.
    pub loose: bool,
}

impl Flea {
    /// Ciò che ha sotto i piedi si è spostato: si sposta anche lei.
    pub fn ferry(&mut self, d: &Pose, yaw: f32) {
        let go = |p: &mut Vec3| *p = d.transform_point(*p);
        if self.grip.on {
            self.grip.ferry(d.rotation);
        } else {
            self.yaw += yaw;
        }
        [&mut self.pos, &mut self.jam.0, &mut self.snag.0].into_iter().chain(&mut self.feet).for_each(go);
        if let Goal::Ring(p) | Goal::Graze(p) | Goal::Dart(p) | Goal::Lurk(p) | Goal::Stake(p) = &mut self.goal {
            go(p);
        }
        if let Act::Crouch { to, .. } = &mut self.act {
            go(to);
        }
        self.bits.iter_mut().flatten().for_each(|b| b.pose = *d * b.pose);
        self.mind.ferry(d);
    }
    pub fn new(pos: Vec3, yaw: f32, mode: Mode, ids: &mut u32, rng: &mut Rng) -> Flea {
        let mut make = |b: Bit| {
            *ids += 1;
            Body::new(*ids, shape(b).clone(), Pose::identity())
        };
        let bits = BITS.map(|b| Some(make(b)));
        let mut f = Flea {
            jam: (pos, 0.0),
            snag: (pos, 0),
            loose: false,
            grip: Grip::default(),
            road: None,
            nth: 0,
            id: bits[0].as_ref().unwrap().id,
            bits,
            join: 0.0,
            drill: 0.0,
            pos,
            y: 0.0,
            vel: Vec3::ZERO,
            y_v: 0.0,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            high: STAND,
            feet: [Vec3::ZERO; 2],
            act: Act::Sit,
            t: rng.f(),
            goal: Goal::Ring(pos),
            cool: 1.0 + 2.5 * rng.f(),
            wait: 0.1,
            mode,
            burning: false,
            pool: 1.0,
            alive: true,
            slot: 0.0,
            seed: rng.f() * 50.0,
            still: 0.0,
            mind: Mind::default(),
            meek: true,
            rush: 0.0,
            prey: Vec3::ZERO,
            zig: if rng.f() < 0.5 { -1.0 } else { 1.0 },
        };
        f.feet = [0, 1].map(|k| f.stand(k));
        f.place();
        f.bodies_mut().for_each(|b| b.prev = b.pose);
        f
    }
    /// Salta fino a `to` passando sopra e in mezzo a tutto.
    pub fn leap_free(&mut self, to: Vec3) {
        let up = 8.0;
        let d = flat(to - self.pos) * G / (2.0 * up);
        self.burst_out(0.05, d + Vec3::Y * up);
        self.loose = true;
    }
    /// Scagliata fuori dal portale.
    pub fn burst_out(&mut self, y: f32, vel: Vec3) {
        self.grip = Grip::default();
        (self.y, self.y_v, self.vel) = (y, vel.y, flat(vel));
        self.mind = Mind::awake();
        self.set(Act::Hop { bite: false });
        self.place();
        self.bodies_mut().for_each(|b| b.prev = b.pose);
    }

    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.bits.iter().flatten()
    }
    pub fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        self.bits.iter_mut().flatten()
    }
    pub fn part(&self, b: Bit) -> Option<&Body> {
        self.bits[b.id()].as_ref()
    }
    pub fn center(&self) -> Vec3 {
        self.root() + self.up() * 0.05
    }
    /// Da che parte è il suo sopra: in parete è di lato.
    fn up(&self) -> Vec3 {
        self.grip.show * Vec3::Y
    }
    fn root(&self) -> Vec3 {
        // il salto va lungo la superficie da cui è partita, il corpo si raddrizza per conto suo
        self.pos + self.grip.n * self.y + self.up() * self.high
    }
    pub fn has_leg(&self, k: usize) -> bool {
        self.bits[Bit::Shin(k).id()].is_some()
    }
    pub fn legs(&self) -> usize {
        self.has_leg(0) as usize + self.has_leg(1) as usize
    }
    pub fn held(&self) -> bool {
        self.act == Act::Held
    }
    pub fn airborne(&self) -> bool {
        matches!(self.act, Act::Hop { .. } | Act::Spring | Act::Tumble(_))
    }
    pub fn biting(&self) -> bool {
        matches!(self.act, Act::Crouch { bite: true, .. } | Act::Hop { bite: true }) || self.goal == Goal::Strike
    }
    /// Avvisa le altre, girata verso chi ha visto.
    pub fn alarm(&mut self, at: Vec3) {
        let d = flat(at - self.pos);
        self.yaw = (-d.x).atan2(-d.z);
        self.set(Act::Alarm);
    }
    /// Scarta di `by`, dopo un attimo accucciata: si fa in tempo a spararle.
    pub fn sidestep(&mut self, by: Vec3) {
        self.wait = 0.20;
        self.set(Act::Crouch { to: self.pos + by, bite: false });
    }
    fn set(&mut self, a: Act) {
        self.act = a;
        self.t = 0.0;
        self.nth += 1;
    }
    fn stand(&self, k: usize) -> Vec3 {
        // non atterra mai due volte con le zampe messe uguali
        let d = |what| dice(self.id, k, self.nth / 4, what) * 0.055;
        self.pos + self.grip.lay * (Vec3::Y * self.y + Quat::from_rotation_y(self.yaw) * (rest(k) + vec3(d(0), 0.0, d(1))))
    }

    // ------------------------------------------------------------------ danni

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Bit, Vec3, u8)> {
        let c = self.center();
        let along = (c - o).dot(d);
        let miss = (o + d * along.max(0.0)).distance(c);
        if miss > 1.6 {
            return None;
        }
        let mut best: Option<(f32, Bit, Vec3, u8)> = None;
        for b in BITS {
            let Some(p) = self.part(b) else { continue };
            if let Some(h) = super::voxel::raycast_world(&p.grid, &p.pose, o, d, best.map_or(max, |b| b.0)) {
                best = Some((h.t, b, p.pose.rotation * h.normal, p.grid.get(h.cell)));
            }
        }
        // è piccola e salta: un colpo che la sfiora vale come preso
        if best.is_none() && miss < 0.21 && along > 0.0 && along < max {
            return Some((along, Bit::Body, -d, mat::MUSCLE));
        }
        best
    }

    pub fn damage(&mut self, bit: Bit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        if self.still > 0.0 && shot.force > 0.5 {
            return self.die(dir, 4.0, rng, out);
        }
        if shot.heat > 0.0 && shot.force < 1.0 {
            // il getto di fuoco la accende: continua a saltare finché non è cotta
            self.ignite(out);
            self.pool -= 0.10;
            if self.pool <= 0.0 {
                self.die(dir, 1.0, rng, out);
            }
            return;
        }
        match bit {
            _ if shot.way == Way::Burst => self.pulp(dir, shot.force, rng, out),
            _ if shot.way == Way::Cut => self.cleave(dir * 4.0, rng, out),
            Bit::Body => {
                let b = self.bits[0].as_mut().unwrap();
                let pose = b.pose;
                // il colpo passa vicino al centro anche quando la sfiora
                let c = at + (pose.translation - at) * 0.4;
                let gone = b.grid.strike(
                    pose.inverse_transform_point(c),
                    pose.rotation.inverse() * dir,
                    // un buco, non di più: il corpo deve restare lì a dire che è morta
                    (shot.radius * 0.8).min(HOLE),
                    shot.power * 1.5,
                    shot.pierce,
                );
                out.ev.push(Ev::Voxels {
                    cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                    size: VOX * 1.4,
                    dir,
                    force: (shot.force + 1.0).min(4.0),
                });
                self.die(dir, shot.force, rng, out);
            }
            Bit::Thigh(k) | Bit::Shin(k) => self.lose_leg(k, dir, rng, out),
        }
    }

    /// Statua di sale: basta toccarla perché vada in pezzi.
    pub fn petrify(&mut self, secs: f32) {
        self.still = self.still.max(secs);
        self.burning = false;
        self.bodies_mut().for_each(|b| b.salt = true);
    }

    pub fn ignite(&mut self, out: &mut Out) {
        if !self.burning && self.alive {
            self.burning = true;
            out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.4));
        }
    }

    /// Un pezzetto di tempo tra le fiamme.
    pub fn scorch(&mut self, dt: f32, rng: &mut Rng, out: &mut Out) {
        self.pool -= dt * 0.55;
        if self.pool <= 0.0 {
            self.die(Vec3::Y, 1.0, rng, out);
        }
    }

    fn leg(&mut self, k: usize) -> Group {
        let mut g = Group { items: vec![], links: vec![], vel: Vec3::ZERO, ang: Vec3::ZERO };
        for b in [Bit::Thigh(k), Bit::Shin(k)] {
            if let Some(b) = self.bits[b.id()].take() {
                g.items.push((b.grid, b.pose));
            }
        }
        if g.items.len() == 2 {
            g.links.push((0, 1, vec3(0.0, -THIGH, 0.0), Vec3::ZERO));
        }
        g
    }

    fn lose_leg(&mut self, k: usize, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        let mut g = self.leg(k);
        if g.items.is_empty() {
            return;
        }
        g.vel = self.vel * 0.5 + dir * 3.0 + Vec3::Y * 2.5;
        g.ang = vec3(rng.s(), rng.s(), rng.s()) * 14.0;
        out.groups.push(g);
        out.ev.push(Ev::Severed(self.center()));
        out.ev.push(Ev::Sound(Snd::Crack, self.center(), 0.6));
        let msg = if self.held() {
            "Stake broken: the flea drops off the pentacle"
        } else if self.legs() == 1 {
            "One-legged flea: it jumps crooked"
        } else {
            "Legless flea: it writhes towards you"
        };
        out.ev.push(Ev::Note(msg.into()));
        self.roll += side(k) * 0.8;
        self.toss(flat(dir) * 1.6 + Vec3::Y * 2.2, rng);
    }

    pub fn toss(&mut self, v: Vec3, rng: &mut Rng) {
        self.vel = flat(v);
        self.y_v = v.y;
        self.set(Act::Tumble((9.0 + 5.0 * rng.f()) * if rng.f() < 0.5 { -1.0 } else { 1.0 }));
    }

    /// Sparisce e basta: non resta niente da far cadere.
    pub fn vanish(&mut self) {
        self.alive = false;
        self.bits.iter_mut().for_each(|b| *b = None);
    }

    /// Qualcosa la tiene per aria e la porta a questa velocità.
    pub fn lift(&mut self, v: Vec3) {
        if !matches!(self.act, Act::Tumble(_)) {
            self.set(Act::Tumble(5.0));
        }
        (self.vel, self.y_v) = (flat(v), v.y + G * super::DT);
    }

    /// `force` alta: si disfa del tutto. Bassa: il corpo resta intero attorno al buco.
    /// Tagliata in due di netto: i pezzi volano dalla parte della lama.
    pub fn cleave(&mut self, v: Vec3, rng: &mut Rng, out: &mut Out) {
        if let Some(b) = self.bits[0].as_mut().filter(|_| self.alive) {
            let (pose, dir) = (b.pose, v.normalize_or(Vec3::X));
            let up = pose.rotation.inverse() * (Vec3::Y + dir * rng.s() * 0.5).normalize();
            let c = b.grid.centroid();
            let g = &mut b.grid;
            let cut: Vec<usize> =
                g.solid().filter(|&i| (g.center(g.cell_of(i)) - c).dot(up).abs() < VOX * 0.95).collect();
            let cells = cut.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
            out.ev.push(Ev::Voxels { cells, size: VOX * 1.4, dir, force: 4.0 });
            cut.into_iter().for_each(|i| _ = g.remove(i));
        }
        self.vel = v / 0.6;
        self.die(v.normalize_or(Vec3::X), 2.0, rng, out);
    }

    /// Muore e il corpo vola via intero.
    pub fn die(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        self.end(dir, force, false, rng, out);
    }
    /// Uno scoppio la riduce in poltiglia.
    pub fn pulp(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        self.end(dir, force, true, rng, out);
    }
    fn end(&mut self, dir: Vec3, force: f32, pulp: bool, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.alive = false;
        let c = self.center();
        if self.still > 0.0 {
            out.ev.push(Ev::Severed(c));
            let parts = self.bits.iter_mut().filter_map(|b| b.take()).collect();
            return super::miracle::shatter(parts, self.vel * 0.4 + dir * 3.0, rng, out);
        }
        out.ev.push(Ev::Severed(c));
        out.ev.push(Ev::Sound(Snd::Splat, c, if pulp { 0.8 } else { 0.55 }));
        let vel = self.vel * 0.6 + dir * (1.5 + force * 0.8) + Vec3::Y * (1.6 + force * 0.25);
        let mut main = Group { items: vec![], links: vec![], vel, ang: vec3(rng.s(), rng.s(), rng.s()) * 9.0 };
        let mut held = [false; 2];
        if let Some(mut b) = self.bits[0].take() {
            let pose = b.pose;
            let comps = if pulp { vec![] } else { b.grid.components() };
            for (i, cells) in comps.iter().enumerate() {
                if cells.len() < 60 {
                    continue;
                }
                let g = b.grid.extract(cells);
                if i == 0 {
                    held = [0, 1].map(|k| g.count_of(|_, p| p.distance(hip(k)) < 0.05) > 6);
                    main.items.push((g, pose));
                } else {
                    let ang = vec3(rng.s(), rng.s(), rng.s()) * 12.0;
                    let vel = vel + vec3(rng.s(), rng.f(), rng.s()) * 1.5;
                    out.groups.push(Group { items: vec![(g, pose)], links: vec![], vel, ang });
                }
            }
            // il resto è poltiglia
            let g = &b.grid;
            out.ev.push(Ev::Voxels {
                cells: g.solid().map(|i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect(),
                size: VOX * 1.4,
                dir: (dir + Vec3::Y * 0.4).normalize_or(Vec3::Y),
                force: force.max(2.0),
            });
        }
        for k in 0..2 {
            let mut g = self.leg(k);
            if g.items.is_empty() {
                continue;
            }
            if held[k] {
                let n = main.items.len();
                main.links.push((0, n, hip(k), Vec3::ZERO));
                main.links.extend(g.links.iter().map(|l| (l.0 + n, l.1 + n, l.2, l.3)));
                main.items.append(&mut g.items);
            } else {
                g.vel = vel + vec3(side(k) * 1.5, 1.5 + rng.f() * 2.0, rng.s());
                g.ang = vec3(rng.s(), rng.s(), rng.s()) * 12.0;
                out.groups.push(g);
            }
        }
        if !main.items.is_empty() {
            out.groups.push(main);
        }
    }

    // ------------------------------------------------------ mente e movimento

    /// Finito il rito: si sfila e torna a caccia.
    pub fn release(&mut self, rng: &mut Rng) {
        if matches!(self.act, Act::Held | Act::Spring) {
            let v = Quat::from_rotation_y(self.yaw + rng.s()) * vec3(0.0, 1.6, 1.8);
            (self.y_v, self.vel) = (v.y, flat(v));
            self.set(Act::Hop { bite: false });
        }
    }

    /// Prepara un salto verso `to`.
    fn aim(&mut self, to: Vec3, bite: bool, rng: &mut Rng) {
        let mut d = flat(to - self.pos);
        let lame = self.legs() == 1;
        if lame {
            // spinge da un lato solo: parte sempre storta
            let s = if self.has_leg(0) { 1.0 } else { -1.0 };
            d = Quat::from_rotation_y(-s * (0.35 + 0.45 * rng.f())) * d;
        }
        let far = if lame { 1.7 } else { JUMP };
        d = d.clamp_length_max(far);
        self.wait = if bite { 0.38 } else { 0.13 + 0.15 * rng.f() } + if lame { 0.16 } else { 0.0 };
        if d.length() > 0.1 {
            self.yaw = (-d.x).atan2(-d.z);
        }
        if bite {
            self.mind.pass = 2.4;
            self.cool = 2.2 + 2.6 * rng.f();
        }
        self.set(Act::Crouch { to: self.pos + d, bite });
    }

    pub fn update(&mut self, dt: f32, player: Vec3, walls: &dyn WallProbe, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.bodies_mut().for_each(|b| b.prev = b.pose);
        // chi viene sbalzata, o diventa di sale, perde la presa
        if self.grip.on && (self.still > 0.0 || matches!(self.act, Act::Tumble(_) | Act::Spring)) {
            self.let_go(walls);
        }
        self.grip.settle(dt);
        if self.still > 0.0 {
            self.still -= dt;
            let soil = walls.ground(self.pos);
            super::follow(&mut self.pos.y, &mut self.y, soil, dt);
            if self.y > 0.0 {
                self.y_v -= 13.0 * dt;
                let was = self.y;
                self.y = (self.y + self.y_v * dt).max(0.0);
                let down = self.y - was;
                self.feet.iter_mut().for_each(|f| f.y += down);
                self.place();
            }
            if self.still <= 0.0 {
                self.bodies_mut().for_each(|b| b.salt = false);
            }
            return;
        }
        self.t += dt;
        self.cool -= dt;
        let time = self.t + self.seed;
        let legs = self.legs();
        let to = flat(player - self.pos);
        let mut high = if legs == 2 { STAND } else { 0.17 };
        let mut tilt = (0.0, if legs == 1 { side(self.has_leg(0) as usize) * 0.45 } else { 0.0 });

        let rest = self.wait;
        match self.act {
            Act::Alarm => {
                self.vel *= 1.0 - damp(16.0, dt);
                high *= 1.45;
                tilt = (0.35 + 0.10 * (self.t * 44.0).sin(), 0.08 * (self.t * 31.0).sin());
                if self.t > 0.95 {
                    self.set(Act::Sit);
                }
            }
            Act::Sit => {
                high += 0.012 * (time * 7.0).sin();
                self.vel *= 1.0 - damp(16.0, dt);
                if self.mode == Mode::Fight {
                    let calm = matches!(self.goal, Goal::Graze(_)) && !self.mind.aware();
                    let to = match self.goal {
                        Goal::Graze(p) => flat(p - self.pos),
                        _ => to,
                    };
                    if !calm {
                        let look = flat(player - self.pos);
                        let look = (-look.x).atan2(-look.z);
                        self.yaw = wrap(self.yaw + wrap(look - self.yaw) * damp(9.0, dt));
                    } else if (time * 0.7).fract() < dt * 0.7 {
                        // un guizzo della testa, di qua o di là
                        self.yaw = wrap(self.yaw + rng.s() * 1.1);
                    }
                    if let Goal::Lurk(p) = self.goal
                        && flat(p - self.pos).length() < 0.7
                    {
                        high *= 0.62;
                    }
                    if self.grip.on && legs == 0 {
                        self.let_go(walls);
                        self.toss(Vec3::Y, rng);
                    } else if self.grip.on {
                        // sulla parete non si ferma a pensare; su un tetto sì
                        if self.t > if self.grip.wall() { 0.05 } else { rest } {
                            self.scale(player, walls, rng, out);
                        }
                    } else if legs == 0 {
                        // senza zampe: scatti di pancia
                        let u = (time * 2.2).fract();
                        let go = if u > 0.5 { ((u - 0.5) * 2.0 * PI).sin() * 1.5 } else { 0.0 };
                        self.vel = to.normalize_or_zero() * go;
                        tilt = ((time * 14.0).sin() * 0.25, (time * 9.0).sin() * 0.3);
                        high = 0.12;
                        if !calm && !self.meek && to.length() < 0.7 && self.cool < 0.0 {
                            self.cool = 1.2;
                            out.hurt.push((to.normalize_or_zero() * 0.5, 2.0));
                        }
                    } else if self.t > rest {
                        match self.goal {
                            Goal::Strike if to.length() < JUMP - 0.6 => {
                                // punta oltre la preda: la attraversa e atterra dall'altra parte
                                let ahead = 0.80 * (0.70 + 0.40 * (self.seed * 5.1).sin());
                                let to = to + self.prey.clamp_length_max(3.6) * ahead;
                                let t = self.pos + to + to.normalize_or(Vec3::X) * 1.7;
                                self.aim(t, true, rng);
                                out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.35));
                            }
                            // si porta a tiro senza finirgli addosso
                            Goal::Strike => self.aim(player - to.normalize_or(Vec3::X) * 2.6, false, rng),
                            Goal::Graze(p) => {
                                if flat(p - self.pos).length() > 0.3 {
                                    self.aim(p + vec3(rng.s(), 0.0, rng.s()) * 0.2, false, rng);
                                    self.wait += 0.3 * rng.f();
                                }
                            }
                            Goal::Lurk(p) => {
                                if flat(p - self.pos).length() > 0.7 {
                                    self.aim(p, false, rng);
                                }
                            }
                            Goal::Dart(p) => {
                                let d = flat(p - self.pos);
                                self.zig = if rng.f() < 0.8 { -self.zig } else { self.zig };
                                let a = self.zig
                                    * (0.30 + 0.45 * rng.f())
                                    * (d.length() / 5.0).min(1.0)
                                    * (1.0 - 0.35 * self.rush);
                                let go = Quat::from_rotation_y(a) * d;
                                self.aim(
                                    self.pos + go.clamp_length_max(2.6 + 1.6 * rng.f() + 1.5 * self.rush),
                                    false,
                                    rng,
                                );
                                self.wait *= 1.0 - 0.75 * self.rush;
                            }
                            Goal::Stake(p) if flat(p - self.pos).length() < 0.30 => {
                                self.pos = vec3(p.x, self.pos.y, p.z);
                                self.vel = Vec3::ZERO; // si pianta qui, non dove scivolava
                                self.y_v = 5.3;
                                self.set(Act::Spring);
                                out.ev.push(Ev::Sound(Snd::Whoosh, self.pos, 0.5));
                            }
                            Goal::Stake(p) => self.aim(p, false, rng),
                            Goal::Ring(p) => {
                                let d = flat(p - self.pos).length();
                                if d > 0.55 {
                                    self.aim(p + vec3(rng.s(), 0.0, rng.s()) * 0.25, false, rng);
                                } else if self.t > 0.9 + 0.8 * (self.seed * 3.0).sin() {
                                    self.aim(p + vec3(rng.s(), 0.0, rng.s()) * 0.7, false, rng);
                                }
                            }
                        }
                    }
                }
            }
            Act::Crouch { to, bite } => {
                // si carica: il sedere dondola come a un gatto prima del balzo, e lei affonda sempre di più
                let u = (self.t / rest.max(0.05)).min(1.0);
                high *= 0.72 - 0.24 * u;
                tilt.0 = 0.10 + 0.12 * u;
                tilt.1 += (self.t * 34.0).sin() * 0.13 * u * dice(self.id, 0, self.nth, 20).signum();
                if self.t > rest {
                    let d = flat(to - self.pos);
                    // se la preda sta più in alto il balzo è più alto: deve arrivarle ai fianchi
                    let rise = if bite { (player.y - self.pos.y).clamp(0.0, REACH) } else { 0.0 };
                    let fly = 0.34 + 0.065 * d.length();
                    (self.vel, self.y_v) = if rise > 0.5 {
                        let v = (2.0 * G * (rise + 0.7)).sqrt();
                        // la incontra quando sta già scendendo
                        (d / (v / G + 0.2), v)
                    } else {
                        (d / fly, G * fly * 0.5)
                    };
                    self.set(Act::Hop { bite });
                    if bite {
                        out.ev.push(Ev::Sound(Snd::Whoosh, self.pos, 0.35));
                    }
                }
            }
            Act::Hop { bite } => {
                tilt.0 = (self.y_v * 0.13).clamp(-0.6, 0.6);
                if bite && to.length() < 0.55 && (-0.5..1.7).contains(&(self.pos.y + self.y - player.y)) {
                    self.act = Act::Hop { bite: false };
                    out.hurt.push((flat(self.vel) * 0.25, 3.0));
                }
            }
            Act::Spring => {
                // sale a zampe larghe, in cima le stringe di scatto, poi gira su se stessa e ci cade sopra
                tilt.0 = 0.12;
                if self.y_v < 1.6 {
                    if self.join == 0.0 {
                        let c = self.center();
                        out.ev.push(Ev::Sound(Snd::Crack, c, 0.7));
                        out.ev.push(Ev::Sound(Snd::Flesh, c, 0.6));
                    }
                    self.join = (self.join + dt / 0.17).min(1.0);
                    self.drill += 26.0 * self.join * dt;
                }
                if self.y_v < 0.0 && self.y + self.high <= HELD {
                    self.y = HELD - self.high;
                    (self.y_v, self.join) = (0.0, 1.0);
                    self.set(Act::Held);
                    out.ev.push(Ev::Thud(self.pos, 1.0));
                    out.ev.push(Ev::Sound(Snd::Crack, self.pos, 0.9));
                }
            }
            Act::Held => {
                // continua ad avvitarsi nella sabbia finché non fa presa, poi solo spasmi
                let s = (-self.t * 4.0).exp();
                self.drill += 26.0 * s * dt;
                if self.t < 0.5 && (self.t * 14.0) as u32 != ((self.t - dt) * 14.0) as u32 {
                    let cells = (0..5).map(|_| (self.pos + vec3(rng.s(), 0.3, rng.s()) * 0.07, mat::EARTH)).collect();
                    out.ev.push(Ev::Voxels { cells, size: VOX * 1.3, dir: Vec3::Y, force: 1.6 });
                }
                tilt = (0.10 + 0.3 * s * (self.t * 30.0).sin(), 0.05 * (time * 13.0).sin());
                high = STAND;
                self.y = HELD - self.high + 0.05 * s + 0.012 * (time * 3.0).sin();
                self.vel = Vec3::ZERO;
            }
            Act::Tumble(spin) => self.pitch += spin * dt,
        }

        if !matches!(self.act, Act::Spring | Act::Held) {
            // le zampe si sciolgono
            self.join = (self.join - dt / 0.12).max(0.0);
            self.drill = 0.0;
        }
        if self.airborne() {
            self.y_v -= G * dt;
            self.y += self.y_v * dt;
            if self.y <= 0.0 && self.y_v < 0.0 {
                self.y = 0.0;
                self.pitch = wrap(self.pitch);
                self.wait = if matches!(self.act, Act::Tumble(_)) { 0.60 } else { 0.10 };
                self.feet = [0, 1].map(|k| self.stand(k));
                self.high *= 0.6;
                self.set(Act::Sit);
                out.ev.push(Ev::Step(self.pos, 0.3));
            }
        }
        self.loose &= self.airborne();
        if self.grip.on {
            let step = self.grip.lay * self.vel * dt;
            let roof = !self.grip.wall();
            match self.grip.crawl(&mut self.pos, step, FEEL, dt, walls) {
                Hold::Ground => {
                    self.vel = flat(self.grip.lay * self.vel);
                    self.grip.free(&mut self.yaw);
                }
                Hold::Lost => self.let_go(walls),
                // saltava su un tetto e il tetto è finito: continua per aria
                Hold::Kept if roof && self.airborne() && self.grip.wall() && self.y > 0.12 => self.let_go(walls),
                Hold::Kept => {}
            }
        } else {
            self.pos += self.vel * dt;
            let foot = self.pos + Vec3::Y * self.y;
            let wall = if self.loose { None } else { walls.probe(foot, 0.20, 0.05, 0.45) };
            if let Some((push, solid)) = wall {
                let n = flat(push).normalize_or_zero();
                if !self.climbs(player, foot, -n, solid, walls) {
                    self.pos += flat(push);
                    self.vel -= n * self.vel.dot(n).min(0.0);
                }
            } else if self.airborne() && !self.loose && self.y_v < 0.0 && self.y > 0.15 && walls.what(foot) != 0 {
                self.perch(foot, walls);
            }
        }
        if !self.grip.on {
            let soil = walls.ground(self.pos);
            super::follow(&mut self.pos.y, &mut self.y, soil, dt);
        }
        if !matches!(self.act, Act::Tumble(_)) {
            self.pitch += (tilt.0 - self.pitch) * damp(16.0, dt);
        }
        self.roll += (tilt.1 - self.roll) * damp(12.0, dt);
        self.high += (high - self.high) * damp(22.0, dt);
        self.walk(dt, time);
        self.place();
    }

    /// Lascia la parete: da qui in poi cade.
    fn let_go(&mut self, walls: &dyn WallProbe) {
        if !self.grip.on {
            return;
        }
        let foot = self.pos + self.grip.n * self.y;
        let v = self.grip.lay * (self.vel + Vec3::Y * self.y_v);
        if self.airborne() && !matches!(self.act, Act::Tumble(_)) {
            (self.vel, self.y_v) = (flat(v), v.y);
        }
        self.grip.free(&mut self.yaw);
        self.pos = foot.with_y(walls.ground(foot));
        self.y = (foot.y - self.pos.y).max(0.02);
        if !self.airborne() {
            (self.vel, self.y_v) = (Vec3::ZERO, 0.0);
            self.set(Act::Hop { bite: false });
        }
    }
    /// Contro una parete: ci si attacca, se è da quella parte che deve andare.
    fn climbs(&mut self, player: Vec3, foot: Vec3, into: Vec3, solid: usize, walls: &dyn WallProbe) -> bool {
        let rise = self.road.unwrap_or(player.y) - foot.y;
        let push = self.vel.dot(into) > 0.3;
        let busy = matches!(self.act, Act::Tumble(_) | Act::Spring | Act::Held);
        if busy || !push || self.legs() < 2 || !self.mind.aware() || matches!(self.goal, Goal::Graze(_) | Goal::Stake(_)) {
            return false;
        }
        // un pendio si sale sempre; un muro solo se la preda sta in alto, o se da un po' non trova da che parte passare
        let want = solid == 0 || !self.meek && rise > ABOVE || self.jam.1 > 0.9 && climb::worth(foot, into, rise, walls);
        if !want || !self.grip.grab(foot + Vec3::Y * 0.1, FEEL, &mut self.yaw, walls) {
            return false;
        }
        (self.pos, self.y, self.y_v, self.vel) = (foot, 0.0, 0.0, Vec3::ZERO);
        self.wait = 0.05;
        self.set(Act::Sit);
        true
    }
    /// Atterra su qualcosa che non è il terreno.
    fn perch(&mut self, foot: Vec3, walls: &dyn WallProbe) {
        let up = (0..9).map(|k| foot + Vec3::Y * 0.06 * k as f32).find(|p| walls.what(*p) == 0);
        if let Some(p) = up {
            (self.pos, self.y) = (p, 0.0);
            self.grip.start();
        }
    }
    /// Il prossimo salto di chi sta aggrappata, o su un tetto.
    fn scale(&mut self, player: Vec3, walls: &dyn WallProbe, rng: &mut Rng, out: &mut Out) {
        let wall = self.grip.wall();
        let foot = self.pos + self.grip.n * 0.15;
        let d = player + Vec3::Y * 0.7 - foot;
        // le salta addosso anche da appesa, se non c'è la parete in mezzo
        let near = d.length() < if wall { 5.5 } else { JUMP } && d.y < 1.6;
        let hot = self.goal == Goal::Strike || self.cool < if wall { 0.0 } else { -1.5 };
        if near && hot && !self.meek && (!wall || d.dot(self.grip.n) > 0.3) {
            let ahead = self.prey.clamp_length_max(3.6) * 0.4;
            self.let_go(walls);
            let go = flat(d + ahead);
            let fly = (go.length() / 7.5).clamp(0.28, 0.75);
            (self.vel, self.y_v) = (go / fly, d.y / fly + G * fly * 0.5);
            self.yaw = (-go.x).atan2(-go.z);
            self.mind.pass = 2.4;
            self.cool = 2.2 + 2.6 * rng.f();
            self.set(Act::Hop { bite: true });
            out.ev.push(Ev::Sound(Snd::Whoosh, self.pos, 0.4));
            return;
        }
        let lost = self.grip.trapped(self.pos, player) > 4.0;
        if lost || self.grip.done(self.pos, player, walls) {
            // scavalcato: si butta di sotto
            let away = flat(self.grip.n).normalize_or(Vec3::X) * 1.6 + flat(player - self.pos).clamp_length_max(2.4);
            self.let_go(walls);
            (self.vel, self.y_v) = (away, 1.2);
            self.set(Act::Hop { bite: false });
            return;
        }
        let goal = match self.goal {
            Goal::Ring(p) | Goal::Dart(p) | Goal::Lurk(p) | Goal::Graze(p) if !wall => {
                // un tetto è piccolo: gli gira attorno da vicino, o cadrebbe di sotto
                player + flat(p - player).clamp_length_max(2.2)
            }
            _ => player,
        };
        let to = self.grip.steer(self.pos, goal);
        let rise = player.y - self.pos.y;
        if !wall && rise > 1.2 && flat(player - self.pos).length() < 1.6 {
            // chi cerca gli sta sopra la testa: un salto in su, dove c'è qualcosa a cui attaccarsi
            let high = climb::sky(foot, rise.min(3.2) + 0.5, walls);
            self.let_go(walls);
            self.y_v = (2.0 * G * high.max(0.4)).sqrt();
            self.vel = flat(player - self.pos) / (self.y_v / G + 0.1) + vec3(rng.s(), 0.0, rng.s()) * 0.5;
            return self.set(Act::Hop { bite: false });
        }
        if !wall && to.length() < 0.7 {
            self.wait = 0.5 + 0.5 * rng.f();
            return self.set(Act::Sit);
        }
        // mai due saltelli uguali, e mai dritta
        let go = Quat::from_rotation_y(rng.s() * 0.55) * to.normalize_or(Vec3::NEG_Z);
        let (far, fly) = if wall {
            (0.55 + 0.35 * rng.f(), 0.17 + 0.05 * rng.f())
        } else {
            let far = to.length().min(1.4 + 1.2 * rng.f());
            (far, 0.30 + 0.05 * far)
        };
        (self.vel, self.y_v) = (go * far / fly, G * fly * 0.5);
        self.yaw = (-go.x).atan2(-go.z);
        self.wait = if wall { 0.05 } else { 0.10 + 0.12 * rng.f() };
        self.set(Act::Hop { bite: false });
    }

    /// Piedi: piantati a terra, stesi all'indietro nello slancio, raccolti davanti per l'atterraggio.
    fn walk(&mut self, dt: f32, time: f32) {
        let q = self.turn();
        let root = self.root();
        for k in 0..2 {
            let s = side(k);
            let d = |what: u32| dice(self.id, k, self.nth, 10 + what);
            let w = time * (14.0 + 4.0 * d(0)) + k as f32 * 2.2;
            // le due zampe non si raccolgono e non si stendono mai insieme
            let loose = vec3(d(1) * 0.05, d(2) * 0.07, d(3) * 0.09);
            let (p, pull) = match self.act {
                Act::Sit | Act::Alarm | Act::Crouch { .. } => {
                    let r = self.stand(k);
                    let off = self.feet[k].distance(r) > 0.10;
                    // tranquilla, ogni tanto si gratta il dorso con una zampa
                    let itch = drift(time * 0.8, k as f32 * 3.0 + self.seed) > 0.72;
                    if itch && self.act == Act::Sit && self.cool > 0.0 && !self.burning {
                        let p = root + q * vec3(s * 0.20, 0.10 + 0.05 * (time * 34.0).sin(), 0.06);
                        self.feet[k] += (p - self.feet[k]) * damp(16.0, dt);
                        continue;
                    }
                    (if off { r } else { self.feet[k] }, 30.0)
                }
                Act::Held => (root + q * vec3(s * 0.15, -0.42 + 0.05 * w.sin(), 0.14 + 0.06 * (w * 0.7).cos()), 14.0),
                Act::Tumble(_) => (root + q * vec3(s * 0.22, -0.30 + 0.2 * w.sin(), 0.2 * w.cos()), 22.0),
                _ if self.y_v > 0.6 => (root + q * (vec3(s * 0.12, -0.56, 0.44) + loose), 24.0 + 6.0 * d(0)),
                _ => (root + q * (vec3(s * 0.17, -0.36, -0.10) + loose), 13.0 + 4.0 * d(0)),
            };
            // in volo i piedi viaggiano col corpo
            if self.airborne() {
                self.feet[k] += self.grip.lay * (self.vel + Vec3::Y * self.y_v) * dt;
            }
            self.feet[k] += (p - self.feet[k]) * damp(pull, dt);
        }
    }

    fn turn(&self) -> Quat {
        self.grip.show * Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.roll) * Quat::from_rotation_x(self.pitch)
    }

    fn place(&mut self) {
        let q = self.turn();
        let root = Pose::from_parts(self.root(), q);
        // il palo resta dritto anche se il corpo si contorce
        let level = Quat::from_rotation_y(self.yaw);
        let mut set = |b: Bit, p: Pose| {
            if let Some(b) = &mut self.bits[b.id()] {
                b.pose = p;
            }
        };
        set(Bit::Body, root);
        for k in 0..2 {
            let hip = root.transform_point(hip(k));
            // ginocchia in alto e in fuori: la sagoma da salto
            let pole = q * vec3(side(k) * 0.55, 1.0, 0.75);
            let (mut knee, mut tip) = bend(hip, self.feet[k], THIGH, SHIN, pole);
            let mut out = q * vec3(side(k) * 0.4, 0.5, 1.0);
            if self.join > 0.0 {
                // le due metà di un palo solo: ginocchia contro ginocchia, punte unite, barbe in fuori
                let e = self.join * self.join * (3.0 - 2.0 * self.join);
                let turn = Quat::from_rotation_y(self.drill);
                let half = |v: Vec3| turn * vec3(side(k) * v.x, 0.0, 0.0) + vec3(0.0, v.y, v.z);
                let up = root.translation;
                knee = knee.lerp(up + level * half(KNOT), e);
                tip = tip.lerp(up + level * half(TIP), e);
                out = out.lerp(level * turn * vec3(side(k), 0.0, 0.0), e);
            }
            set(Bit::Thigh(k), Pose::from_parts(hip, along((knee - hip).normalize_or(Vec3::NEG_Y), out)));
            set(Bit::Shin(k), Pose::from_parts(knee, along((tip - knee).normalize_or(Vec3::NEG_Y), out)));
        }
    }
}

/// Corpo, due cosce, due stinchi.
#[cfg(test)]
pub fn pieces() -> Vec<Grid> {
    [0, 1, 1, 2, 2].map(|k| shapes()[k].clone()).to_vec()
}
