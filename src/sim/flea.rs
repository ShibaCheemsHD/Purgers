//! La pulce: il piccolo da sciame della Carne.
//!
//! Alta al ginocchio, un colpo e muore: è pericolosa perché sono tante. Non si arrampica: gira attorno
//! alla preda e le salta attraverso. Dentro la pancia tiene uno spillo d'osso che si intuisce sotto la pelle
//! e che esce solo quando si impala a terra per il rito (vedi `swarm`).
use super::demon::{Mode, wrap};
use super::flayed::{along, bend, damp, flat, meat, strands};
use super::model::{self, add, blend, cap, ell, horn};
use super::voxel::{Grid, mat};
use super::{Body, Ev, Group, Out, Rng, Shot, Snd, WallProbe};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Cubetti fini la metà di quelli degli altri: il corpo è lungo mezzo metro.
const VOX: f32 = model::VOX * 0.5;
const THIGH: f32 = 0.30;
const SHIN: f32 = 0.50;
/// Altezza del bacino da terra, in piedi.
const STAND: f32 = 0.27;
const PIN: f32 = 1.45;
/// Altezza del bacino quando è impalata: petto di chi gioca.
const HELD: f32 = 1.08;
/// Quanto spillo entra nel terreno.
const BURIED: f32 = 0.17;
const G: f32 = 13.0;
/// Salto più lungo, in metri.
const JUMP: f32 = 4.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bit {
    Body,
    Thigh(usize),
    Shin(usize),
    Pin,
}
/// Tutto tranne lo spillo; pari = sinistra.
const BITS: [Bit; 5] = [Bit::Body, Bit::Thigh(0), Bit::Thigh(1), Bit::Shin(0), Bit::Shin(1)];
impl Bit {
    fn id(self) -> usize {
        match self {
            Bit::Body => 0,
            Bit::Thigh(k) => 1 + k,
            Bit::Shin(k) => 3 + k,
            Bit::Pin => 5,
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

fn body(p: Vec3) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    // gobba alta dietro, testa bassa davanti
    let rear = ell(p, vec3(0.0, 0.035, 0.085), vec3(0.108, 0.135, 0.165));
    let hump = ell(p, vec3(0.0, 0.075, -0.06), vec3(0.090, 0.115, 0.135));
    let head = ell(p, vec3(0.0, -0.005, -0.20), vec3(0.058, 0.072, 0.095));
    let mut d = blend(blend(rear, hump, 0.03), head, 0.04);
    let wave = strands((p.y - 0.04).atan2(p.x), p.z * 2.0, 9.0);
    d -= wave * 0.005;
    let mut out = (if d < 0.0 { meat(d * 2.0, -wave, 0.02, mat::MUSCLE_Z) } else { mat::AIR }, d);
    // lo spillo spinge da dentro: pelle tesa e chiara sotto la pancia e in cima alla gobba
    for (a, b, r) in [
        (vec3(0.0, -0.04, 0.03), vec3(0.0, -0.165, 0.03), 0.040),
        (vec3(0.0, 0.10, 0.03), vec3(0.0, 0.205, 0.03), 0.034),
    ] {
        let bump = cap(p, a, b, r, 0.014);
        if bump < 0.004 && out.1 > -0.02 {
            out.0 = mat::SINEW;
        }
        out.1 = blend(out.1, bump, 0.022);
        if out.1 < 0.0 && out.0 == mat::AIR {
            out.0 = mat::SINEW;
        }
    }
    out = add(out, mat::BONE, horn(p, vec3(0.0, -0.15, 0.03), vec3(0.0, -0.18, 0.03), vec3(0.0, -0.215, 0.03), 0.014));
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
    let d = cap(p, Vec3::ZERO, vec3(0.0, -THIGH, 0.0), r, r) - wave * 0.006;
    let pull = ((t - 0.55) * 2.4).clamp(0.0, 0.9);
    let mut out = (if d < 0.0 { meat(d * 2.0, -wave, pull, mat::MUSCLE) } else { mat::AIR }, d);
    out = add(out, mat::BONE, p.distance(vec3(0.0, -THIGH, 0.0)) - 0.034);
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

/// Lo spillo: sottile, scanalato, con brandelli attaccati in alto. Da 0 a -PIN.
fn pin(p: Vec3) -> (u8, f32) {
    let t = (-p.y / PIN).clamp(0.0, 1.0);
    let twist = (p.z.atan2(p.x) * 2.0 + p.y * 16.0).sin() * 0.004;
    let d = cap(p, Vec3::ZERO, vec3(0.0, -PIN, 0.0), 0.034 * (1.0 - t.powi(5)) + 0.004, 0.006 + 0.028 * (1.0 - t));
    let mut out = (if d + twist < 0.0 { mat::BONE } else { mat::AIR }, d + twist);
    out = add(out, mat::BONE, p.distance(vec3(0.0, -0.02, 0.0)) - 0.046);
    for k in 0..5 {
        let a = vec3(0.0, -0.10 - 0.05 * k as f32, 0.0);
        let r = Quat::from_rotation_y(k as f32 * 2.4) * Vec3::X;
        out = add(out, mat::BONE, horn(p, a, a + r * 0.04, a + r * 0.075 + Vec3::Y * 0.05, 0.014));
    }
    out
}

fn shapes() -> &'static [Grid; 4] {
    static MODEL: OnceLock<[Grid; 4]> = OnceLock::new();
    MODEL.get_or_init(|| {
        let jobs: [(Vec3, Vec3, fn(Vec3) -> (u8, f32)); 4] = [
            (vec3(-0.16, -0.24, -0.38), vec3(0.16, 0.32, 0.34), body),
            (vec3(-0.10, -0.44, -0.10), vec3(0.10, 0.08, 0.10), thigh),
            (vec3(-0.06, -0.52, -0.06), vec3(0.12, 0.06, 0.06), shin),
            (vec3(-0.12, -PIN - 0.03, -0.12), vec3(0.12, 0.07, 0.12), pin),
        ];
        std::thread::scope(|s| {
            jobs.map(|(lo, hi, f)| s.spawn(move || Grid::sculpt(lo, hi, VOX, f))).map(|j| {
                let mut g = j.join().unwrap();
                g.tidy();
                g
            })
        })
    })
}
pub fn pin_shape() -> Grid {
    shape(Bit::Pin).clone()
}
fn shape(b: Bit) -> &'static Grid {
    &shapes()[match b {
        Bit::Body => 0,
        Bit::Thigh(_) => 1,
        Bit::Shin(_) => 2,
        Bit::Pin => 3,
    }]
}

// ---------------------------------------------------------------------- stato

/// Cosa le chiede lo sciame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// Stare lì attorno, in cerchio.
    Ring(Vec3),
    /// Saltare attraverso la preda.
    Strike,
    /// Impalarsi in quel punto.
    Stake(Vec3),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// A terra: sceglie il prossimo salto.
    Sit,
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
    pin: Body,
    /// Quanto spillo è uscito, 0..1.
    pub out: f32,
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
}

impl Flea {
    pub fn new(pos: Vec3, yaw: f32, mode: Mode, ids: &mut u32, rng: &mut Rng) -> Flea {
        let mut make = |b: Bit| {
            *ids += 1;
            Body::new(*ids, shape(b).clone(), Pose::identity())
        };
        let bits = BITS.map(|b| Some(make(b)));
        let pin = make(Bit::Pin);
        let mut f = Flea {
            id: bits[0].as_ref().unwrap().id,
            bits,
            pin,
            out: 0.0,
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
        };
        f.feet = [0, 1].map(|k| f.stand(k));
        f.place();
        f.bodies_mut().for_each(|b| b.prev = b.pose);
        f
    }
    /// Scagliata fuori dal portale.
    pub fn burst_out(&mut self, y: f32, vel: Vec3) {
        (self.y, self.y_v, self.vel) = (y, vel.y, flat(vel));
        self.set(Act::Hop { bite: false });
        self.place();
        self.bodies_mut().for_each(|b| b.prev = b.pose);
    }

    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.bits.iter().flatten().chain((self.out > 0.0).then_some(&self.pin))
    }
    pub fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        self.bits.iter_mut().flatten().chain([&mut self.pin])
    }
    pub fn part(&self, b: Bit) -> Option<&Body> {
        if b == Bit::Pin { (self.out > 0.0).then_some(&self.pin) } else { self.bits[b.id()].as_ref() }
    }
    pub fn center(&self) -> Vec3 {
        vec3(self.pos.x, self.y + self.high + 0.05, self.pos.z)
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
    fn set(&mut self, a: Act) {
        self.act = a;
        self.t = 0.0;
    }
    fn stand(&self, k: usize) -> Vec3 {
        vec3(self.pos.x, self.y, self.pos.z) + Quat::from_rotation_y(self.yaw) * rest(k)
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
        for b in BITS.into_iter().chain([Bit::Pin]) {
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
            _ if shot.force > 3.0 => self.die(dir, shot.force, rng, out),
            Bit::Body => {
                let b = self.bits[0].as_mut().unwrap();
                let pose = b.pose;
                // il colpo passa vicino al centro anche quando la sfiora
                let c = at + (pose.translation - at) * 0.4;
                let gone = b.grid.strike(
                    pose.inverse_transform_point(c),
                    pose.rotation.inverse() * dir,
                    shot.radius * 0.8,
                    shot.power * 1.5,
                    shot.pierce,
                );
                out.ev.push(Ev::Voxels {
                    cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                    size: VOX * 1.4,
                    dir,
                    force: shot.force + 1.0,
                });
                self.die(dir, shot.force, rng, out);
            }
            Bit::Thigh(k) | Bit::Shin(k) => self.lose_leg(k, dir, rng, out),
            Bit::Pin => self.snap(dir, rng, out),
        }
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
        let msg = if self.legs() == 1 {
            "Pulce con una zampa sola: salta storta"
        } else {
            "Pulce senza zampe: si contorce verso di te"
        };
        out.ev.push(Ev::Label(msg.into()));
        self.roll += side(k) * 0.8;
        if !self.held() {
            self.toss(flat(dir) * 1.6 + Vec3::Y * 2.2, rng);
        }
    }

    /// Lo spillo si spezza: cade, e il rito perde una punta.
    fn snap(&mut self, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        let grid = std::mem::replace(&mut self.pin.grid, shape(Bit::Pin).clone());
        let ang = vec3(rng.s(), rng.s(), rng.s()) * 5.0;
        out.groups.push(Group {
            items: vec![(grid, self.pin.pose)],
            links: vec![],
            vel: dir * 2.0 + Vec3::Y * 1.5,
            ang,
        });
        self.out = 0.0;
        out.ev.push(Ev::Severed(self.center()));
        out.ev.push(Ev::Sound(Snd::Crack, self.center(), 1.0));
        out.ev.push(Ev::Label("Spillo spezzato: la pulce cade dal pentacolo".into()));
        self.toss(flat(dir) * 2.0 + Vec3::Y, rng);
    }

    pub fn toss(&mut self, v: Vec3, rng: &mut Rng) {
        self.vel = flat(v);
        self.y_v = v.y;
        self.out = 0.0;
        self.set(Act::Tumble((9.0 + 5.0 * rng.f()) * if rng.f() < 0.5 { -1.0 } else { 1.0 }));
    }

    /// `force` alta: si disfa del tutto. Bassa: il corpo resta intero attorno al buco.
    pub fn die(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.alive = false;
        let c = self.center();
        out.ev.push(Ev::Severed(c));
        out.ev.push(Ev::Sound(Snd::Splat, c, if force > 3.0 { 0.8 } else { 0.55 }));
        let vel = self.vel * 0.6 + dir * (1.5 + force * 0.8) + Vec3::Y * (1.6 + force * 0.25);
        if self.out > 0.0 {
            let ang = vec3(rng.s(), rng.s(), rng.s()) * 3.0;
            let grid = std::mem::replace(&mut self.pin.grid, shape(Bit::Pin).clone());
            out.groups.push(Group { items: vec![(grid, self.pin.pose)], links: vec![], vel: vel * 0.3, ang });
            self.out = 0.0;
        }
        let mut main = Group { items: vec![], links: vec![], vel, ang: vec3(rng.s(), rng.s(), rng.s()) * 9.0 };
        let mut held = [false; 2];
        if let Some(mut b) = self.bits[0].take() {
            let pose = b.pose;
            let comps = if force > 3.0 { vec![] } else { b.grid.components() };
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
        if self.out > 0.0 || self.act == Act::Spring {
            self.out = 0.0;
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
        self.wait = if bite { 0.30 } else { 0.06 + 0.10 * rng.f() } + if lame { 0.16 } else { 0.0 };
        if d.length() > 0.1 {
            self.yaw = (-d.x).atan2(-d.z);
        }
        if bite {
            self.cool = 2.2 + 2.6 * rng.f();
        }
        self.set(Act::Crouch { to: self.pos + d, bite });
    }

    pub fn update(&mut self, dt: f32, player: Vec3, walls: &dyn WallProbe, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.bodies_mut().for_each(|b| b.prev = b.pose);
        self.t += dt;
        self.cool -= dt;
        let time = self.t + self.seed;
        let legs = self.legs();
        let to = flat(player - self.pos);
        let mut high = if legs == 2 { STAND } else { 0.17 };
        let mut tilt = (0.0, if legs == 1 { side(self.has_leg(0) as usize) * 0.45 } else { 0.0 });

        match self.act {
            Act::Sit => {
                high += 0.012 * (time * 7.0).sin();
                self.vel *= 1.0 - damp(16.0, dt);
                if self.mode == Mode::Fight {
                    let look = (-to.x).atan2(-to.z);
                    self.yaw = wrap(self.yaw + wrap(look - self.yaw) * damp(9.0, dt));
                    if legs == 0 {
                        // senza zampe: scatti di pancia
                        let u = (time * 2.2).fract();
                        let go = if u > 0.5 { ((u - 0.5) * 2.0 * PI).sin() * 1.5 } else { 0.0 };
                        self.vel = to.normalize_or_zero() * go;
                        tilt = ((time * 14.0).sin() * 0.25, (time * 9.0).sin() * 0.3);
                        high = 0.12;
                        if to.length() < 0.7 && self.cool < 0.0 {
                            self.cool = 1.2;
                            out.hurt.push((to.normalize_or_zero() * 0.5, 2.0));
                        }
                    } else if self.t > self.wait {
                        match self.goal {
                            Goal::Strike if to.length() < JUMP - 0.6 => {
                                // punta oltre la preda: la attraversa e atterra dall'altra parte
                                let t = player + to.normalize_or(Vec3::X) * 1.7;
                                self.aim(t, true, rng);
                                out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.35));
                            }
                            Goal::Strike => self.aim(player, false, rng),
                            Goal::Stake(p) if flat(p - self.pos).length() < 0.30 => {
                                self.pos = vec3(p.x, 0.0, p.z);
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
                high *= 0.52;
                tilt.0 = 0.18;
                if self.t > self.wait {
                    let d = flat(to - self.pos);
                    let fly = 0.34 + 0.065 * d.length();
                    self.vel = d / fly;
                    self.y_v = G * fly * 0.5;
                    self.set(Act::Hop { bite });
                    if bite {
                        out.ev.push(Ev::Sound(Snd::Whoosh, self.pos, 0.35));
                    }
                }
            }
            Act::Hop { bite } => {
                tilt.0 = (self.y_v * 0.13).clamp(-0.6, 0.6);
                if bite && to.length() < 0.55 && self.y < player.y + 1.7 && self.y + 0.5 > player.y {
                    self.act = Act::Hop { bite: false };
                    out.hurt.push((flat(self.vel) * 0.25, 3.0));
                }
            }
            Act::Spring => {
                tilt.0 = 0.15;
                if self.y_v < 1.0 && self.out == 0.0 {
                    // lo spillo buca pancia e gobba
                    let c = self.center();
                    out.ev.push(Ev::Sound(Snd::Crack, c, 0.7));
                    out.ev.push(Ev::Sound(Snd::Flesh, c, 0.7));
                    for (y, dir) in [(-0.15, Vec3::NEG_Y), (0.18, Vec3::Y)] {
                        let cells = (0..12).map(|_| (c + vec3(rng.s() * 0.04, y, rng.s() * 0.04), mat::FLESH));
                        out.ev.push(Ev::Voxels { cells: cells.collect(), size: VOX, dir, force: 1.0 });
                    }
                }
                if self.y_v < 1.0 {
                    self.out = (self.out + dt / 0.16).min(1.0);
                }
                if self.y_v < 0.0 && self.y + self.high <= HELD {
                    self.y = HELD - self.high;
                    (self.y_v, self.out) = (0.0, 1.0);
                    self.set(Act::Held);
                    out.ev.push(Ev::Thud(self.pos, 1.0));
                    out.ev.push(Ev::Sound(Snd::Crack, self.pos, 0.9));
                }
            }
            Act::Held => {
                // il contraccolpo dell'impatto, poi solo spasmi
                let s = (-self.t * 5.0).exp();
                tilt = (0.22 + 0.3 * s * (self.t * 30.0).sin(), 0.05 * (time * 13.0).sin());
                high = STAND;
                self.y = HELD - self.high + 0.02 * s * (self.t * 38.0).sin();
                self.vel = Vec3::ZERO;
            }
            Act::Tumble(spin) => self.pitch += spin * dt,
        }

        if self.airborne() {
            self.y_v -= G * dt;
            self.y += self.y_v * dt;
            if self.y <= 0.0 && self.y_v < 0.0 {
                self.y = 0.0;
                self.pitch = wrap(self.pitch);
                self.wait = if matches!(self.act, Act::Tumble(_)) { 0.55 } else { 0.05 };
                self.feet = [0, 1].map(|k| self.stand(k));
                self.high *= 0.6;
                self.set(Act::Sit);
                out.ev.push(Ev::Step(self.pos, 0.3));
            }
        }
        self.pos += self.vel * dt;
        if let Some((push, _)) = walls.probe(self.pos + Vec3::Y * self.y, 0.20, 0.05, 0.45) {
            self.pos += flat(push);
            let n = flat(push).normalize_or_zero();
            self.vel -= n * self.vel.dot(n).min(0.0);
        }
        if !matches!(self.act, Act::Tumble(_)) {
            self.pitch += (tilt.0 - self.pitch) * damp(16.0, dt);
        }
        self.roll += (tilt.1 - self.roll) * damp(12.0, dt);
        self.high += (high - self.high) * damp(22.0, dt);
        self.walk(dt, time);
        self.place();
    }

    /// Piedi: piantati a terra, stesi all'indietro nello slancio, raccolti davanti per l'atterraggio.
    fn walk(&mut self, dt: f32, time: f32) {
        let q = self.turn();
        let root = vec3(self.pos.x, self.y + self.high, self.pos.z);
        for k in 0..2 {
            let s = side(k);
            let w = time * 15.0 + k as f32 * 2.2;
            let (p, pull) = match self.act {
                Act::Sit | Act::Crouch { .. } => {
                    let r = self.stand(k);
                    let off = self.feet[k].distance(r) > 0.10;
                    (if off { r } else { self.feet[k] }, 30.0)
                }
                Act::Held => (root + q * vec3(s * 0.15, -0.42 + 0.05 * w.sin(), 0.14 + 0.06 * (w * 0.7).cos()), 14.0),
                Act::Tumble(_) => (root + q * vec3(s * 0.22, -0.30 + 0.2 * w.sin(), 0.2 * w.cos()), 22.0),
                _ if self.y_v > 0.6 => (root + q * vec3(s * 0.12, -0.56, 0.44), 26.0),
                _ => (root + q * vec3(s * 0.17, -0.36, -0.10), 14.0),
            };
            // in volo i piedi viaggiano col corpo
            if self.airborne() {
                self.feet[k] += (self.vel + Vec3::Y * self.y_v) * dt;
            }
            self.feet[k] += (p - self.feet[k]) * damp(pull, dt);
        }
    }

    fn turn(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.roll) * Quat::from_rotation_x(self.pitch)
    }

    fn place(&mut self) {
        let q = self.turn();
        let root = Pose::from_parts(vec3(self.pos.x, self.y + self.high, self.pos.z), q);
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
            let (knee, tip) = bend(hip, self.feet[k], THIGH, SHIN, pole);
            let out = q * vec3(side(k) * 0.4, 0.5, 1.0);
            set(Bit::Thigh(k), Pose::from_parts(hip, along((knee - hip).normalize_or(Vec3::NEG_Y), out)));
            set(Bit::Shin(k), Pose::from_parts(knee, along((tip - knee).normalize_or(Vec3::NEG_Y), out)));
        }
        // esce scorrendo: prima mezzo sopra e mezzo sotto, poi tutto in basso
        let top = PIN * 0.5 + (PIN - BURIED - HELD - PIN * 0.5) * self.out;
        let lean = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z((self.seed * 9.0).sin() * 0.05);
        let fresh = self.out <= 0.0;
        self.pin.pose = Pose::from_parts(root.translation + lean * vec3(0.0, top, 0.0), lean);
        if fresh {
            self.pin.prev = self.pin.pose;
        }
    }
}
