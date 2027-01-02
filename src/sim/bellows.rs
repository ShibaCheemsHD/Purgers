//! Come vive il Mantice. Cammina piano verso chi gioca, passando attraverso le case. A tiro si punta sulle zampe, apre il
//! petto e inspira: trascina chi gioca, i compagni, le macerie, e strappa i muri dietro cui ci si ripara. Poi risputa
//! tutto addosso. Le armi lo aprono: le pustole sgonfiano i polmoni, una metà del petto strappata non chiude più, un
//! ginocchio rotto lo fa zoppicare. Lo uccide solo un miracolo in gola, cioè quando il petto è aperto.
mod sway;

use super::flayed::{damp, flat};
use super::mantice::{ARM, Breath, FULL, LEGS, LIMP, SHIN, STRIDE, Stance, REST, joints, mould, sized};
use super::voxel::{Grid, mat, raycast_world};
use super::{G_DEBRIS, Body, DT, Ev, Group, Mode, Out, RAM, Rng, Shot, Snd, Target, World, wrap};
use bevy::prelude::default;
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};

/// Metri al secondo: vicino, e quando chi gioca è lontano.
const PACE: (f32, f32) = (1.9, 3.0);
/// Radianti al secondo camminando e mentre inspira.
const TURN: (f32, f32) = (0.42, 0.22);
/// Fin dove arriva il risucchio, e il coseno di mezza apertura del ventaglio.
pub const REACH: f32 = 27.0;
const WIDE: f32 = 0.78;
/// Quanto tira, in m/s: in bocca e al limite.
const PULL: (f32, f32) = (6.6, 2.2);
/// Durata delle fasi.
const PLANT: f32 = 1.7;
const SUCK: f32 = 4.6;
const HOLD: f32 = 0.95;
const BLAST: f32 = 0.9;
const SHUT: f32 = 1.5;
const GASP: f32 = 5.0;
const FALL: f32 = 3.1;
/// Danni: masticato in gola, soffiato via, pestato.
const PAIN: (f32, f32, f32) = (30.0, 26.0, 14.0);
/// La spallata: quando cala, quando ha finito, danno.
const SLAM: (f32, f32, f32) = (1.05, 2.0, 20.0);
/// Quanto toglie un colpo pesante, uno di Caldaia, un istante di fiamma: a una pustola, a una metà del petto, a un ginocchio.
const BOIL: (f32, f32, f32) = (0.50, 0.034, 0.016);
const DOOR: (f32, f32, f32) = (0.17, 0.011, 0.005);
const KNEE: (f32, f32, f32) = (0.20, 0.014, 0.006);
/// Miracoli sul petto chiuso: quanto serve perché tossisca e si apra.
const COUGH: f32 = 0.9;
/// Da quanto aperto si arriva alla gola.
const BARE: f32 = 0.45;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Stalk,
    /// Si tira indietro e cala il petto su chi gli sta davanti ai piedi.
    Slam,
    Plant,
    Suck,
    /// Pieno, prende la mira: da qui non gira più.
    Hold,
    Blast,
    Shut,
    /// Senza fiato: a petto aperto e fermo.
    Gasp,
    Dying,
}
/// Dove prende un colpo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// Un pezzo qualunque, nell'ordine di `parts`.
    Shell(usize),
    /// Lato, e quale delle due: 0 davanti, 1 dietro.
    Boil(usize, usize),
    Door(usize),
    /// Lato, e 0 = zampa davanti, 1 = dietro; il pezzo colpito.
    Knee(usize, usize, usize),
    Gut,
}

/// I pezzi stanno nell'ordine di `World::pose_mantice`: tronco, fermaglio, poi per ogni lato petto, polmone, gerla e le
/// due zampe (braccio, avambraccio, piede).
const SIDE: usize = 9;
const fn slot(side: usize, k: usize) -> usize {
    2 + SIDE * side + k
}

pub struct Bellows {
    pub id: u32,
    parts: Vec<Option<Body>>,
    /// Scolpiti pieni: quanto sono gonfi lo dice `Breath`.
    lungs: [Body; 2],
    /// Il respiro di ogni polmone, un passo fa e adesso.
    puff: [[Breath; 2]; 2],
    pub pos: Vec3,
    /// Verso dove guarda: 0 = -z.
    pub way: f32,
    pub speed: f32,
    pub act: Act,
    pub t: f32,
    age: f32,
    how: Stance,
    sway: sway::Sway,
    /// Secondi prima di poter risucchiare ancora.
    pub wind: f32,
    /// Vita di pustole, metà del petto, ginocchia: zero = perso.
    pub boil: [[f32; 2]; 2],
    pub door: [f32; 2],
    pub knee: [[f32; 2]; 2],
    /// Vita: la tolgono solo i miracoli in gola.
    pub pool: f32,
    jolt: f32,
    rest: f32,
    sore: f32,
    bit: f32,
    pub eaten: usize,
    pub rubble: usize,
    pub alive: bool,
    pub mode: Mode,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Bellows {
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.parts.iter().flatten().chain(&self.lungs)
    }
    #[cfg(test)]
    pub fn respiro(&self) -> Breath {
        self.puff[1][0]
    }
    #[cfg(test)]
    pub fn lung(&self, odd: usize) -> Pose {
        self.lungs[odd].pose
    }
    /// Quali pezzi si deformano, e come: il pezzo, e i bit per il suo `MeshTag`.
    pub fn puffs(&self, alpha: f32) -> impl Iterator<Item = (u32, u32)> + '_ {
        [0, 1].into_iter().flat_map(move |odd| {
            let (a, b) = (self.puff[0][odd], self.puff[1][odd]);
            let mix = |a: f32, b: f32| a + (b - a) * alpha;
            let now = Breath { full: mix(a.full, b.full), beat: mix(a.beat, b.beat), gust: mix(a.gust, b.gust) };
            let cage = self.parts[slot(odd, 2)].as_ref().map(|c| (c.id, now.code(3)));
            std::iter::once((self.lungs[odd].id, now.code(1 + odd as u32))).chain(cage)
        })
    }
    pub fn ahead(&self) -> Vec3 {
        vec3(-self.way.sin(), 0.0, -self.way.cos())
    }
    fn set(&mut self, act: Act) {
        (self.act, self.t) = (act, 0.0);
    }
    /// La gola, quando si vede.
    pub fn gola(&self) -> Vec3 {
        self.parts[0].as_ref().map_or(self.pos + Vec3::Y * 4.7, |b| b.pose.transform_point(vec3(0.0, 4.6, -2.3)))
    }
    fn heart(&self) -> Vec3 {
        self.parts[0].as_ref().map_or(self.pos + Vec3::Y * 5.0, |b| b.pose.transform_point(vec3(0.0, 5.4, 0.4)))
    }
    /// Si vede la gola: un miracolo adesso arriva dentro.
    pub fn bare(&self) -> bool {
        self.how.gape > BARE || self.door.iter().any(|d| *d <= 0.0)
    }
    /// Il punto che i miracoli vedono, e quanto è grande.
    pub fn target(&self) -> (Vec3, f32) {
        if self.bare() { (self.gola(), 1.8) } else { (self.heart(), 3.4) }
    }
    /// Quanti polmoni tengono ancora, da 0 a 1: ogni pustola persa ne toglie un quarto.
    pub fn breath(&self) -> f32 {
        self.boil.iter().flatten().filter(|b| **b > 0.0).count() as f32 / 4.0
    }
    fn lame(&self) -> usize {
        self.knee.iter().flatten().filter(|k| **k <= 0.0).count()
    }
    pub fn on_boil(&self, side: usize, k: usize) -> Vec3 {
        self.lungs[side].pose.transform_point(self.puff[1][side].sore(side, k).0)
    }
    pub fn part(&self, k: usize) -> Option<&Body> {
        self.parts[k].as_ref()
    }
    /// Il ginocchio, per chi ci mira.
    pub fn on_knee(&self, side: usize, leg: usize) -> Vec3 {
        self.parts[slot(side, 4 + 3 * leg)].as_ref().map_or(self.pos, |b| b.pose.translation)
    }
    /// Ciò che non si attraversa a piedi.
    pub fn girth(&self) -> impl Iterator<Item = (Vec3, f32)> {
        let on = self.act != Act::Dying;
        let feet = [slot(0, 5), slot(0, 8), slot(1, 5), slot(1, 8)];
        let feet = feet.into_iter().filter_map(|k| self.parts[k].as_ref()).map(|b| (b.pose.translation, 1.3));
        feet.chain([(self.pos + Vec3::Y * 2.0 + self.ahead() * 0.4, 1.9)]).filter(move |_| on)
    }

    // ------------------------------------------------------------- i colpi

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Hit, Vec3, u8)> {
        let mut best: Option<(f32, Hit, Vec3, u8)> = None;
        if self.act == Act::Dying {
            return None;
        }
        let mut test = |b: &Body, hit: Hit| {
            // la sfera che contiene il pezzo
            let half = b.grid.dims.as_vec3() * b.grid.size * 0.5;
            let c = b.pose.transform_point(b.grid.origin + half);
            let t = (c - o).dot(d).max(0.0);
            if (o + d * t).distance_squared(c) > half.length_squared() {
                return;
            }
            if let Some(h) = raycast_world(&b.grid, &b.pose, o, d, best.map_or(max, |b| b.0)) {
                best = Some((h.t, hit, b.pose.rotation * h.normal, b.grid.get(h.cell)));
            }
        };
        for (k, b) in self.parts.iter().enumerate() {
            let Some(b) = b else { continue };
            let hit = match k {
                0 | 1 => Hit::Shell(k),
                _ => match ((k - 2) / SIDE, (k - 2) % SIDE) {
                    (s, 0) => Hit::Door(s),
                    (s, i @ 3..) => Hit::Knee(s, (i - 3) / 3, k),
                    _ => Hit::Shell(k),
                },
            };
            test(b, hit);
        }
        for (s, l) in self.lungs.iter().enumerate() {
            let how = self.puff[1][s];
            // le pustole prima, ognuna dov'è adesso
            for k in (0..2).filter(|k| self.boil[s][*k] > 0.0) {
                let (c, r) = how.sore(s, k);
                let c = l.pose.transform_point(c) - o;
                let (t, off) = (c.dot(d), c.length_squared() - c.dot(d).powi(2));
                let t = t - (r * r - off).max(0.0).sqrt();
                if off < r * r && t > 0.0 && t < best.map_or(max, |b| b.0) {
                    best = Some((t, Hit::Boil(s, k), (d * t - c).normalize_or(-d), mat::HEART));
                }
            }
            // la pelle: il raggio si piega come il polmone, e si prova su quello pieno
            let back = l.pose.rotation.inverse();
            let (at, way) = how.ray(s, back * (o - l.pose.translation), back * d);
            let long = way.length();
            if let Some(h) = l.grid.raycast(at, way / long, best.map_or(max, |b| b.0) * long) {
                best = Some((h.t / long, Hit::Gut, l.pose.rotation * h.normal, l.grid.get(h.cell)));
            }
        }
        best.map(|(t, hit, n, m)| (t, if matches!(hit, Hit::Shell(0)) && m == mat::MAW { Hit::Gut } else { hit }, n, m))
    }
    pub fn damage(&mut self, hit: Hit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        if !self.alive || self.act == Act::Dying {
            return;
        }
        let of = |h: (f32, f32, f32)| {
            if shot.force > 4.5 {
                h.0
            } else if shot.heat > 0.0 {
                h.2
            } else {
                h.1 * (shot.power / 1.3)
            }
        };
        // un colpo pesante lo sente tutto il corpo, una raffica appena
        self.flinch(dir, if shot.force > 4.5 { 0.6 } else if shot.heat > 0.0 { 0.0 } else { 0.05 });
        match hit {
            Hit::Boil(s, k) => {
                let id = self.lungs[s].id;
                out.ev.push(Ev::Dent { body: id, at, dir, deep: super::dent(shot.force) });
                if self.boil[s][k] > 0.0 {
                    self.boil[s][k] -= of(BOIL);
                    if self.boil[s][k] <= 0.0 {
                        self.pop(s, k, out);
                    }
                }
            }
            Hit::Gut => splash(at, -dir, mat::MUSCLE, 4, out),
            Hit::Door(s) => {
                chip(&mut self.parts[slot(s, 0)], at, dir, shot, out);
                self.door[s] -= of(DOOR);
                self.sway.doors[s].v += if shot.force > 4.5 { 0.9 } else { 0.05 };
                if self.door[s] <= 0.0 {
                    self.unhinge(s, dir, rng, out);
                }
            }
            Hit::Knee(s, l, k) => {
                chip(&mut self.parts[k], at, dir, shot, out);
                // non si possono togliere tutte: con due zampe cade
                if self.knee[s][l] > 0.0 && self.lame() < 2 {
                    self.knee[s][l] -= of(KNEE);
                    if self.knee[s][l] <= 0.0 {
                        self.snap(s, l, dir, rng, out);
                    }
                }
            }
            Hit::Shell(k) => chip(&mut self.parts[k], at, dir, shot, out),
        }
    }
    /// Il polmone della carcassa: sgonfio davvero, con gli stessi buchi.
    fn limp(&self, s: usize) -> Body {
        let mut g = mould(LIMP + s).clone();
        for k in (0..2).filter(|k| self.boil[s][*k] <= 0.0) {
            let cells: Vec<usize> = pustule(&g, k).collect();
            if !cells.is_empty() {
                g.extract(&cells);
            }
        }
        Body::new(self.lungs[s].id, g, self.lungs[s].pose)
    }
    /// Una pustola scoppia: da lì il polmone perde aria, e il risucchio con lui.
    fn pop(&mut self, s: usize, k: usize, out: &mut Out) {
        self.boil[s][k] = 0.0;
        self.wince(s);
        let at = self.on_boil(s, k);
        let b = &mut self.lungs[s];
        let cells: Vec<usize> = pustule(&b.grid, k).collect();
        if !cells.is_empty() {
            b.grid.extract(&cells);
        }
        splash(at, Vec3::Y, mat::HEART, 14, out);
        out.ev.push(Ev::Burst(at));
        out.ev.push(Ev::Severed(at));
        out.ev.push(Ev::Sound(Snd::Splat, at, 2.0));
        out.ev.push(Ev::Sound(Snd::Steam, at, 1.6));
        let left = (self.breath() * 4.0) as usize;
        out.ev.push(Ev::Label(match left {
            0 => "Lungs burst: its chest hangs open".into(),
            n => format!("Pustule burst: {n} left"),
        }));
        // colto a metà del respiro lo perde
        if left == 0 || matches!(self.act, Act::Suck | Act::Hold) && self.boil[s] == [0.0; 2] {
            self.choke(out);
        }
    }
    /// Il fiato gli va di traverso: resta fermo a petto aperto.
    fn choke(&mut self, out: &mut Out) {
        if matches!(self.act, Act::Gasp | Act::Dying) {
            return;
        }
        self.set(Act::Gasp);
        out.ev.push(Ev::Sound(Snd::Groan, self.gola(), 2.2));
        out.ev.push(Ev::Label("The Bellows is out of breath: a miracle down its throat kills it".into()));
    }
    fn unhinge(&mut self, s: usize, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        self.door[s] = 0.0;
        self.flinch(dir, 1.6);
        self.sway.nod.v += 2.0;
        let Some(b) = self.parts[slot(s, 0)].take() else { return };
        let at = b.pose.translation;
        out.ev.push(Ev::Severed(at));
        out.ev.push(Ev::Sound(Snd::Crack, at, 2.0));
        out.ev.push(Ev::Sound(Snd::Roar, at, 1.6));
        out.ev.push(Ev::Label("Half its chest is gone: the throat stays open".into()));
        let ang = vec3(rng.s(), rng.s(), rng.s()) * 1.5;
        out.groups.push(Group { items: vec![(b.grid, b.pose)], links: vec![], vel: dir * 1.5 + self.ahead() * 2.0, ang });
    }
    /// Un ginocchio cede: perde lo stinco, e da lì in poi zoppica su quel lato.
    fn snap(&mut self, s: usize, l: usize, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        self.knee[s][l] = 0.0;
        self.buckle(s, l);
        let k = slot(s, 4 + 3 * l);
        let (Some(a), Some(b)) = (self.parts[k].take(), self.parts[k + 1].take()) else { return };
        let at = a.pose.translation;
        out.ev.push(Ev::Severed(at));
        out.ev.push(Ev::Sound(Snd::Crack, at, 2.2));
        out.ev.push(Ev::Sound(Snd::Groan, at, 1.8));
        out.ev.push(Ev::Thud(at, 1.5));
        let big = LEGS[l].2;
        let ang = vec3(rng.s(), rng.s(), rng.s());
        let items = vec![(a.grid, a.pose), (b.grid, b.pose)];
        out.groups.push(Group { items, links: vec![(0, 1, Vec3::NEG_Y * SHIN * big, Vec3::ZERO)], vel: dir * 1.5, ang });
        self.speed = 0.0;
    }
    /// Un miracolo. In gola toglie vita; sul petto chiuso lo fa tossire, e allora si apre.
    pub fn smite(&mut self, by: f32, dir: Vec3, out: &mut Out) {
        if !self.alive || self.act == Act::Dying {
            return;
        }
        if self.bare() {
            self.pool -= by;
            splash(self.gola(), -dir, mat::MUSCLE, 8, out);
            if self.pool <= 0.0 {
                self.die(out);
            }
            return;
        }
        self.jolt += by;
        if self.jolt > COUGH {
            self.jolt = 0.0;
            self.choke(out);
        }
    }
    fn die(&mut self, out: &mut Out) {
        let at = self.gola();
        self.set(Act::Dying);
        out.ev.push(Ev::Died(at, false));
        out.ev.push(Ev::Burst(at));
        out.ev.push(Ev::Sound(Snd::Roar, at, 2.0));
        out.ev.push(Ev::Sound(Snd::Groan, at, 2.2));
    }

    /// Quanto si apre al massimo una caviglia.
    #[cfg(test)]
    pub fn gap(&self) -> f32 {
        let one = |s: usize, l: usize| {
            let (shin, foot) = (self.parts[slot(s, 4 + 3 * l)].as_ref()?, self.parts[slot(s, 5 + 3 * l)].as_ref()?);
            Some(shin.pose.transform_point(Vec3::NEG_Y * SHIN * LEGS[l].2).distance(foot.pose.translation))
        };
        (0..4).filter_map(|k| one(k / 2, k % 2)).fold(0.0, f32::max)
    }
}

/// I cubetti di una pustola: 0 = quella davanti.
fn pustule(g: &Grid, k: usize) -> impl Iterator<Item = usize> + '_ {
    let heart = move || g.solid().filter(|i| g.cells[*i] == mat::HEART);
    // le due stanno a più di due metri: il taglio è a metà del polmone, che ha l'origine nel suo snodo
    let cut = 1.55;
    heart().filter(move |i| (g.center(g.cell_of(*i)).z > cut) == (k == 1))
}
/// Un colpo sull'osso: lo scheggia un poco.
fn chip(to: &mut Option<Body>, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
    let Some(b) = to else { return };
    if shot.heat > 0.0 && shot.force < 1.0 {
        return;
    }
    let back = b.pose.rotation.inverse();
    let gone = b.grid.strike(b.pose.inverse_transform_point(at + dir * 0.02), back * dir, shot.radius, shot.power * 0.7, shot.pierce);
    if !gone.is_empty() {
        let cells = gone.iter().map(|(l, m)| (b.pose.transform_point(*l), *m)).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.09, dir, force: shot.force.max(1.0) });
    }
}
/// Una scheggia di casa masticata: un blocco a cui mancano angoli e spigoli, mai due uguali.
fn wad(m: u8, size: Vec3, rng: &mut Rng) -> Grid {
    let cuts = [0; 9].map(|_| (vec3(rng.s(), rng.s(), rng.s()).normalize_or(Vec3::Y), 0.52 + 0.30 * rng.f()));
    Grid::build(Vec3::ZERO, size, 0.06, |p, _| {
        let q = (p / size - 0.5) * 2.0;
        if cuts.iter().all(|(n, far)| q.dot(*n) < *far) { m } else { mat::AIR }
    })
}
fn splash(at: Vec3, dir: Vec3, m: u8, n: usize, out: &mut Out) {
    let cells = (0..n).map(|k| (at + vec3((k as f32 * 2.4).sin(), 0.8 * k as f32 / n as f32 - 0.4, (k as f32 * 2.4).cos()) * 0.35, m)).collect();
    out.ev.push(Ev::Voxels { cells, size: 0.10, dir, force: 3.0 });
}

impl World {
    pub fn spawn_bellows(&mut self, at: Vec3, mode: Mode) {
        let at = self.soil.on(at);
        let d = self.players[self.nearest(at)].pos - at;
        let how = Stance::default();
        let way = (-d.x).atan2(-d.z);
        let all = self.pose_mantice(at, way, how);
        let mut make = |kind: usize, pos: Vec3, rot: Quat, big: f32| {
            self.ids += 1;
            Body::new(self.ids, sized(mould(kind), big), Pose::from_parts(pos, rot))
        };
        let lungs = [0, 1].map(|odd| {
            let (_, pos, rot, _) = all[slot(odd, 1)];
            make(FULL + odd, pos, rot, 1.0)
        });
        let parts: Vec<_> = all.iter().enumerate().map(|(i, a)| (i < 2 || (i - 2) % SIDE != 1).then(|| make(a.0, a.1, a.2, a.3))).collect();
        self.bellows.push(Bellows {
            id: parts[0].as_ref().unwrap().id,
            parts,
            lungs,
            puff: default(),
            pos: at,
            way,
            speed: 0.0,
            act: Act::Stalk,
            t: 0.0,
            age: 0.0,
            how,
            sway: default(),
            wind: 1.5,
            boil: [[1.0; 2]; 2],
            door: [1.0; 2],
            knee: [[1.0; 2]; 2],
            pool: 1.0,
            jolt: 0.0,
            rest: 0.0,
            sore: 0.0,
            bit: 0.0,
            eaten: 0,
            rubble: 0,
            alive: true,
            mode,
        });
    }
    /// Botte ad area e lama: vedi `prick`.
    pub(super) fn prick_bellows(&mut self, hit: impl Fn(Vec3) -> Option<(f32, Vec3)>, out: &mut Out) {
        for i in 0..self.bellows.len() {
            let w = &self.bellows[i];
            if !w.alive || w.sore > 0.0 || w.act == Act::Dying {
                continue;
            }
            let all = [(0, 0), (0, 1), (1, 0), (1, 1)];
            if let Some((s, k)) = all.into_iter().find(|(s, k)| w.boil[*s][*k] > 0.0 && hit(w.on_boil(*s, *k)).is_some()) {
                self.touch(w.id);
                let w = &mut self.bellows[i];
                (w.sore, w.boil[s][k]) = (0.35, w.boil[s][k] - 0.5);
                if w.boil[s][k] <= 0.0 {
                    w.pop(s, k, out);
                }
            } else if let Some((s, l, dir)) = all.into_iter().filter(|(s, l)| w.knee[*s][*l] > 0.0 && w.lame() < 2).find_map(|(s, l)| {
                let foot = w.parts[slot(s, 5 + 3 * l)].as_ref().map(|b| b.pose.translation + Vec3::Y * 0.6)?;
                hit(w.on_knee(s, l)).or(hit(foot)).map(|h| (s, l, h.1))
            }) {
                self.touch(w.id);
                let w = &mut self.bellows[i];
                (w.sore, w.knee[s][l]) = (0.35, w.knee[s][l] - 0.25);
                if w.knee[s][l] <= 0.0 {
                    w.snap(s, l, dir, &mut self.rng, out);
                }
            }
        }
    }

    pub(super) fn run_bellows(&mut self, out: &mut Out) {
        let mut all = std::mem::take(&mut self.bellows);
        for w in &mut all {
            w.parts.iter_mut().flatten().chain(&mut w.lungs).for_each(|b| b.prev = b.pose);
            if w.mode == Mode::Fight && w.alive {
                self.run_bellow(w, out);
            }
        }
        let dead: Vec<u32> = all.iter().filter(|w| !w.alive).map(|w| w.id).collect();
        dead.into_iter().for_each(|id| self.alms(id, super::miracle::ALMS[2]));
        all.retain(|w| w.alive);
        all.append(&mut self.bellows);
        self.bellows = all;
    }
    fn run_bellow(&mut self, w: &mut Bellows, out: &mut Out) {
        (w.t, w.age) = (w.t + DT, w.age + DT);
        (w.rest, w.sore, w.wind) = (w.rest - DT, w.sore - DT, w.wind - DT);
        w.jolt = (w.jolt - 0.10 * DT).max(0.0);
        let who = self.nearest(w.pos);
        let p = &self.players[who];
        let (goal, there) = (p.pos, p.hp > 0.0 && !p.drop);
        let d = flat(goal - w.pos);
        let off = if there { wrap((-d.x).atan2(-d.z) - w.way) } else { 0.0 };
        let gola = w.gola();
        let (from, faced) = (w.pos, w.way);
        match w.act {
            Act::Stalk => {
                self.tread(w, d.length(), off, there, out);
                // a tiro, di fronte, e con ancora fiato
                if there && w.wind <= 0.0 && w.breath() > 0.0 && d.length() < REACH * 0.75 && off.abs() < 0.35 {
                    w.set(Act::Plant);
                    out.ev.push(Ev::Sound(Snd::Groan, gola, 1.8));
                } else if there && w.rest <= 0.0 && w.lame() < 2 && self.beneath(w, goal) {
                    w.set(Act::Slam);
                    out.ev.push(Ev::Sound(Snd::Groan, gola, 1.3));
                }
            }
            Act::Slam => {
                w.speed *= 0.9;
                if w.t >= SLAM.0 && w.t - DT < SLAM.0 {
                    let at = self.soil.on(w.pos + w.ahead() * 5.6);
                    out.ev.push(Ev::Thud(at, 6.5));
                    out.ev.push(Ev::Dust(at, 4.0));
                    // la polvere scappa in cerchio da sotto le zampe
                    for i in 0..9 {
                        let a = i as f32 / 9.0 * TAU;
                        out.ev.push(Ev::Dust(self.soil.on(at + vec3(a.cos() * 3.6, 0.0, a.sin() * 2.6)), 2.4));
                    }
                    out.ev.push(Ev::Sound(Snd::Thud, at, 2.2));
                    for i in 0..self.players.len() {
                        let p = &self.players[i];
                        if p.hp > 0.0 && !p.drop && p.leap.is_none() && self.beneath(w, p.pos) {
                            let away = flat(p.pos - w.pos).normalize_or(w.ahead());
                            out.hurt.push((away * 8.0 + Vec3::Y * 3.0, SLAM.2));
                            self.wound(i, out);
                        }
                    }
                }
                if w.t > SLAM.1 {
                    w.rest = 2.2;
                    w.set(Act::Stalk);
                }
            }
            Act::Plant => {
                w.way = wrap(w.way + off.clamp(-TURN.1, TURN.1) * DT);
                if w.t > PLANT {
                    w.set(Act::Suck);
                    out.ev.push(Ev::Sound(Snd::Whoosh, gola, 2.4));
                    out.ev.push(Ev::Label("The Bellows breathes in: a miracle down its throat, now".into()));
                }
            }
            Act::Suck => {
                w.way = wrap(w.way + off.clamp(-TURN.1, TURN.1) * DT);
                self.inhale(w, out);
                if w.t > SUCK {
                    w.set(Act::Hold);
                    out.ev.push(Ev::Sound(Snd::Groan, gola, 2.0));
                }
            }
            Act::Hold => {
                if w.t > HOLD {
                    w.set(Act::Blast);
                    self.exhale(w, goal, out);
                }
            }
            Act::Blast => {
                if w.t > BLAST {
                    w.set(Act::Shut);
                }
            }
            Act::Shut => {
                if w.t > SHUT {
                    w.wind = 5.5 + 2.0 * self.rng.f();
                    w.set(Act::Stalk);
                }
            }
            Act::Gasp => {
                if self.tick % 40 == 0 {
                    out.ev.push(Ev::Sound(Snd::Steam, gola, 0.8));
                    splash(gola, w.ahead(), mat::MAW, 5, out);
                }
                if w.t > GASP {
                    w.set(Act::Shut);
                }
            }
            Act::Dying => {}
        }
        let vel = flat(w.pos - from) / DT;
        w.sway(&self.soil, vel, wrap(w.way - faced) / DT, off, out);
        w.puff = [w.puff[1], [0, 1].map(|odd| w.how.breath(odd))];
        let all = self.pose_mantice(w.pos, w.way, w.how);
        for (i, (_, pos, rot, _)) in all.into_iter().enumerate() {
            let pose = Pose::from_parts(pos, rot);
            if let Some(b) = &mut w.parts[i] {
                b.pose = pose;
            } else if i > 2 && (i - 2) % SIDE == 1 {
                w.lungs[(i - 2) / SIDE].pose = pose;
            }
        }
        if w.act == Act::Dying && w.t > FALL {
            self.sag_down(w, out);
        }
    }

    /// Sta dove cade la spallata: davanti alle zampe, a terra.
    fn beneath(&self, w: &Bellows, p: Vec3) -> bool {
        flat(p - w.pos - w.ahead() * 6.0).length() < 3.8 && p.y < w.pos.y + 3.0
    }
    /// Cammina verso chi gioca: piano, ma le case non lo fermano.
    fn tread(&mut self, w: &mut Bellows, far: f32, off: f32, there: bool, out: &mut Out) {
        let limp = [1.0, 0.62, 0.35][w.lame().min(2)];
        let go = if !there || far < 9.0 { 0.0 } else if far > 45.0 { PACE.1 } else { PACE.0 };
        // prima si gira, poi va
        let go = go * limp * (1.0 - (off.abs() - 0.5).clamp(0.0, 1.0));
        w.speed += (go - w.speed) * damp(1.6, DT);
        w.way = wrap(w.way + off.clamp(-TURN.0, TURN.0) * limp * DT);
        let ahead = w.ahead();
        w.pos = self.soil.on(w.pos + ahead * w.speed * DT);
        let side = ahead.cross(Vec3::Y);
        if self.tick % 4 == 0 && w.speed > 0.4 {
            let high = [1.0, 3.0, 5.2, 7.4][(self.tick / 4 % 4) as usize];
            let mut hit = false;
            for s in [-2.0, 0.0, 2.0] {
                let at = w.pos + Vec3::Y * high + ahead * 4.6 + side * s;
                for i in self.props.touched(at, 1.2) {
                    if self.chisel(i, at, ahead, &Shot { force: 6.0, ..RAM }, out) {
                        self.ask(i, at);
                        hit = true;
                    }
                }
            }
            if hit {
                w.speed *= 0.89;
                out.ev.push(Ev::Sound(Snd::Crumble, w.pos + ahead * 4.6 + Vec3::Y * high, 1.2));
            }
        }
        // chi gli sta fra le zampe
        if w.speed > 0.8 && w.rest <= 0.0 {
            let feet: Vec<Vec3> = w.girth().map(|c| c.0).collect();
            for i in 0..self.players.len() {
                let p = &self.players[i];
                let near = feet.iter().map(|f| flat(p.pos - *f)).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec3::X * 9.0);
                if p.hp > 0.0 && p.pos.y < w.pos.y + 3.0 && near.length() < 1.75 {
                    w.rest = 1.3;
                    out.hurt.push((near.normalize_or(side) * 5.0 + Vec3::Y * 2.0, PAIN.2));
                    self.wound(i, out);
                }
            }
        }
    }

    /// Fra la gola e `at` non c'è un muro in piedi. Se c'è, dice quale e dove.
    fn draught(&self, gola: Vec3, at: Vec3) -> Option<(usize, Vec3)> {
        let d = at - gola;
        let l = d.length().max(0.1);
        match self.look(gola + d / l * 2.0, d / l, (l - 2.6).max(0.1)) {
            (t, Target::Prop(i), ..) => Some((i, gola + d / l * (2.0 + t))),
            _ => None,
        }
    }
    /// Il risucchio. `pull` a un metro è pieno, al limite è un vento forte; ogni pustola scoppiata ne toglie.
    fn inhale(&mut self, w: &mut Bellows, out: &mut Out) {
        let (gola, ahead) = (w.gola(), w.ahead());
        let might = (0.35 + 0.65 * w.breath()) * smooth(w.t / 0.6);
        let inside = |p: Vec3| {
            let d = p - gola;
            let l = flat(d).length();
            (l < REACH && (l < 3.0 || flat(d).dot(ahead) > WIDE * l) && d.y < 7.0).then_some(l)
        };
        // chi gioca: camminando via lontano si scappa, vicino serve un muro, le ali o uscire di lato
        w.bit -= DT;
        for i in 0..self.players.len() {
            let p = &self.players[i];
            let at = p.pos + Vec3::Y;
            let Some(l) = inside(at).filter(|_| p.hp > 0.0 && !p.drop && p.leap.is_none() && p.limp.is_none()) else { continue };
            if self.draught(gola, at).is_some() {
                continue;
            }
            let to = flat(gola - p.pos).normalize_or(-ahead);
            if l < 2.6 && w.bit <= 0.0 {
                // in gola: lo mastica e lo sputa fuori
                w.bit = 1.6;
                out.hurt.push((ahead * 9.0 + Vec3::Y * 3.5, PAIN.0));
                self.wound(i, out);
                out.ev.push(Ev::Sound(Snd::Crack, gola, 1.8));
                continue;
            }
            if w.bit > 0.0 {
                continue;
            }
            let v = (PULL.0 + (PULL.1 - PULL.0) * (l / REACH)) * might;
            let (moved, _) = self.walk(i, self.players[i].pos, to * v * DT, false);
            self.players[i].pos += flat(moved);
        }
        // i compagni volano dentro, e lì restano
        if self.tick % 6 == 0 {
            let me = w.id;
            for f in self.foes().into_iter().filter(|f| f.id != me && f.r < 0.8) {
                let Some(l) = inside(f.at) else { continue };
                let d = gola - f.at;
                if l < 3.0 && d.length() < 4.6 {
                    w.eaten += 1;
                    w.gulp(1.0);
                    self.harm(f, 3.0, -ahead, 5.0, out);
                    out.ev.push(Ev::Sound(Snd::Splat, gola, 1.2));
                } else if l < REACH * 0.8 * might && self.draught(gola, f.at).is_none() {
                    let v = flat(d).normalize_or_zero() * (6.0 + 6.0 * (1.0 - l / REACH));
                    self.fling(f, v + Vec3::Y * (2.6 + 0.35 * d.y.max(0.0)), out);
                }
            }
        }
        // macerie sciolte
        if self.tick % 3 == 0 {
            let mut gone = vec![];
            for (k, c) in self.chunks.iter().enumerate() {
                let at = c.body.pose.translation;
                let Some(l) = inside(at) else { continue };
                let Some(b) = self.phys.bodies.get_mut(c.rb) else { continue };
                let m = b.mass();
                if m > 900.0 {
                    continue;
                }
                let d = gola - at;
                if d.length() < 2.8 {
                    if c.body.grid.dims.max_element() as f32 * c.body.grid.size < 2.6 {
                        gone.push(k);
                    }
                    continue;
                }
                let quick = (5.0 + 11.0 * (1.0 - l / REACH)) * might * (1.0 - 0.6 * m / 900.0);
                let v = b.linvel().lerp(d.normalize() * quick + Vec3::Y * 0.8, 0.25);
                b.set_linvel(v, true);
            }
            for k in gone.into_iter().rev() {
                w.rubble += 1;
                w.gulp(0.6);
                self.remove_chunk(k);
            }
        }
        // i muri: li strappa verso di sé, prima quello che copre chi gioca
        if self.tick % 22 == 0 {
            let who = self.nearest(w.pos);
            let me = self.players[who].pos + Vec3::Y * (0.6 + 1.6 * self.rng.f());
            let side = ahead.cross(Vec3::Y);
            let any = gola + ahead * 15.0 + side * 8.0 * self.rng.s() + Vec3::Y * (1.5 * self.rng.s() - 2.0);
            let aim = if self.tick % 44 == 0 && inside(me).is_some() { me } else { any };
            if let Some((i, at)) = self.draught(gola, aim) {
                let dir = (gola - at).normalize_or(-ahead);
                if self.chisel(i, at, dir, &Shot { force: 6.0 * might, radius: 0.7, wide: 0.7, ..RAM }, out) {
                    self.ask(i, at);
                    w.rubble += 1;
                    out.ev.push(Ev::Sound(Snd::Crumble, at, 1.0));
                }
            }
        }
        // si vede dove tira: terra e sterpi che corrono verso la gola
        if self.tick % 2 == 0 {
            let side = ahead.cross(Vec3::Y);
            let mut cells = vec![];
            let l = 3.0 + (REACH - 5.0) * self.rng.f();
            let from = self.soil.on(gola + ahead * l + side * l * 0.75 * self.rng.s()) + Vec3::Y * (0.2 + 2.5 * self.rng.f());
            for _ in 0..4 {
                let m = if self.rng.f() < 0.5 { mat::EARTH } else { mat::LEAF };
                cells.push((from + vec3(self.rng.s(), 0.4 * self.rng.s(), self.rng.s()) * 0.6, m));
            }
            let dir = (gola - from).normalize_or(-ahead) + Vec3::Y * 0.12;
            out.ev.push(Ev::Voxels { cells, size: 0.07, dir, force: 11.0 });
            if self.tick % 16 == 0 {
                out.ev.push(Ev::Dust(self.soil.on(from), 0.8));
            }
        }
        // e l'aria: lingue che si stringono verso la gola
        if self.rng.f() < 0.35 + 0.65 * might {
            let l = 6.0 + (REACH - 6.0) * self.rng.f();
            let a = 0.62 * self.rng.s();
            let from = gola + (ahead * a.cos() + ahead.cross(Vec3::Y) * a.sin()) * l;
            let from = self.soil.on(from) + Vec3::Y * (0.4 + 5.0 * self.rng.f());
            let to = gola + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.7;
            out.ev.push(Ev::Draft { from, to, time: l / (17.0 + 13.0 * might), wide: 0.10 + 0.12 * self.rng.f() });
        }
        if self.tick % 45 == 0 {
            out.ev.push(Ev::Sound(Snd::Whoosh, gola, 1.6));
        }
    }

    /// Fuori tutto in un colpo: vento, macerie e chi ha ingoiato, che è ancora vivo.
    fn exhale(&mut self, w: &mut Bellows, goal: Vec3, out: &mut Out) {
        let (gola, ahead) = (w.gola(), w.ahead());
        let (side, might) = (ahead.cross(Vec3::Y), 0.4 + 0.6 * w.breath());
        out.ev.push(Ev::Sound(Snd::Boom, gola, 1.4));
        out.ev.push(Ev::Sound(Snd::Roar, gola, 2.2));
        out.ev.push(Ev::Sound(Snd::Whoosh, gola, 2.4));
        out.ev.push(Ev::Thud(gola, 2.0));
        for k in 0..14 {
            let l = 3.0 + 1.4 * k as f32;
            out.ev.push(Ev::Dust(self.soil.on(gola + ahead * l + side * l * 0.3 * self.rng.s()), 1.6));
            splash(gola + ahead * 1.5, (ahead + side * 0.25 * self.rng.s() + Vec3::Y * 0.1 * self.rng.s()) * 4.0, mat::MAW, 3, out);
        }
        for _ in 0..46 {
            let from = gola + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 1.2;
            let to = gola + (ahead + side * 0.42 * self.rng.s()) * REACH * (0.5 + 0.5 * self.rng.f()) + Vec3::Y * (3.0 * self.rng.s() - 2.2);
            out.ev.push(Ev::Draft { from, to, time: 0.40 + 0.45 * self.rng.f(), wide: 0.30 + 0.40 * self.rng.f() });
        }
        // mira dove sta chi gioca, ma solo davanti a sé: a girare ha smesso prima
        let far = flat(goal - gola).length().clamp(8.0, REACH);
        let aim = |s: f32, up: f32, v: f32| {
            // la gola è alta: il lancio scende da solo
            (ahead + side * s) * v + Vec3::Y * up
        };
        for k in 0..(5 + w.rubble).min(14) {
            let m = [mat::STONE, mat::WOOD, mat::BONE, mat::STONE_B][k % 4];
            let size = vec3(0.30 + 0.45 * self.rng.f(), 0.20 + 0.25 * self.rng.f(), 0.25 + 0.35 * self.rng.f());
            let v = (13.0 + 0.35 * far + 4.0 * self.rng.s()) * might;
            let vel = aim(0.20 * self.rng.s(), 1.0 + 1.5 * self.rng.s(), v);
            let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 9.0;
            let at = gola + ahead * (1.4 + 0.25 * (k / 3) as f32) + side * 0.5 * (k % 3) as f32 - side * 0.5 + Vec3::Y * 0.4 * ((k / 2) % 3) as f32;
            out.groups.push(Group { items: vec![(wad(m, size * 1.25, &mut self.rng), Pose::from_parts(at, Quat::from_rotation_y(k as f32)))], links: vec![], vel, ang });
        }
        for k in 0..w.eaten.min(6) {
            let s = 0.22 * (k as f32 - 0.5 * (w.eaten.min(6) - 1) as f32);
            self.spawn_flea(self.soil.on(gola + ahead * 2.5) + Vec3::Y * 2.0, w.way + PI, Mode::Fight);
            if let Some(f) = self.fleas.last_mut() {
                f.toss(aim(s, 4.0, 11.0), &mut self.rng);
            }
        }
        (w.eaten, w.rubble) = (0, 0);
        // il vento
        let blown = |p: Vec3| {
            let d = flat(p - gola);
            let l = d.length();
            (l < REACH * 0.85 && d.dot(ahead) > 0.90 * l).then_some(l)
        };
        for i in 0..self.players.len() {
            let p = &self.players[i];
            let at = p.pos + Vec3::Y;
            let Some(l) = blown(at).filter(|_| p.hp > 0.0 && !p.drop && p.leap.is_none()) else { continue };
            if self.draught(gola, at).is_none() {
                let k = (1.0 - 0.5 * l / REACH) * might;
                out.hurt.push((ahead * 10.0 * k + Vec3::Y * 4.0 * k, PAIN.1 * k));
                self.wound(i, out);
            }
        }
        for f in self.foes().into_iter().filter(|f| f.id != w.id && f.r < 0.8) {
            if let Some(l) = blown(f.at) {
                self.fling(f, ahead * (13.0 - 7.0 * l / REACH) + Vec3::Y * 4.0, out);
            }
        }
        // i muri sul davanti prendono la botta
        for s in [-0.35, 0.0, 0.35] {
            let to = self.soil.on(gola + (ahead + side * s) * 16.0) + Vec3::Y * 1.6;
            if let Some((i, at)) = self.draught(gola, to)
                && self.chisel(i, at, ahead, &Shot { force: 9.0, ..RAM }, out)
            {
                self.ask(i, at);
            }
        }
    }

    /// Morto: si è già seduto sulle zampe; ora va giù tutto, tenuto insieme dalle sue giunture.
    fn sag_down(&mut self, w: &mut Bellows, out: &mut Out) {
        w.alive = false;
        let mut items = vec![];
        let mut place = [usize::MAX; 2 + 2 * SIDE];
        for (k, spot) in place.iter_mut().enumerate() {
            let b = if k > 2 && (k - 2) % SIDE == 1 { Some(w.limp((k - 2) / SIDE)) } else { w.parts[k].take() };
            if let Some(b) = b {
                *spot = items.len();
                items.push((b.grid, b.pose));
            }
        }
        let mut links = vec![];
        for (k, at) in joints() {
            if place[k] != usize::MAX {
                // il petto si spalanca e il collo si affloscia: rigidi la reggevano in piedi come un treppiede
                let give = if k == 1 { 0.7 } else if (k - 2) % SIDE == 0 { 1.1 } else { 0.35 };
                links.push((place[0], place[k], at, Vec3::ZERO, give));
            }
        }
        for s in 0..2 {
            for (l, leg) in LEGS.iter().enumerate() {
                let k = slot(s, 3 + 3 * l);
                for (a, long) in [(k, ARM), (k + 1, SHIN)] {
                    if place[a] != usize::MAX && place[a + 1] != usize::MAX {
                        links.push((place[a], place[a + 1], Vec3::NEG_Y * long * leg.2, Vec3::ZERO, 0.35));
                    }
                }
            }
        }
        let at = w.pos;
        out.ev.push(Ev::Sound(Snd::Crumble, at, 2.0));
        out.ev.push(Ev::Sound(Snd::Steam, at, 2.0));
        out.ev.push(Ev::Thud(at, 3.0));
        for k in 0..10 {
            let a = TAU * k as f32 / 10.0;
            out.ev.push(Ev::Dust(self.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * 4.0), 2.0));
        }
        self.carcass(items, links);
        // chi aveva ancora dentro scappa fuori
        for k in 0..w.eaten.min(4) {
            let a = k as f32 * 1.6;
            self.spawn_flea(at + w.ahead() * 5.0 + vec3(a.cos(), 0.5, a.sin()), a, Mode::Fight);
        }
    }

    /// Una bestia grossa cade com'è, senza scoppiare: ogni giuntura parte dalla posa che ha e cede solo un poco, e i suoi
    /// pezzi, che da vivi si compenetrano, non si spingono via tra loro.
    fn carcass(&mut self, items: Vec<(Grid, Pose)>, links: Vec<(usize, usize, Vec3, Vec3, f32)>) {
        let heart = items.iter().map(|i| i.1.translation).sum::<Vec3>() / items.len().max(1) as f32;
        let made: Vec<(u32, Vec3, Quat)> = items
            .into_iter()
            .map(|(g, pose)| {
                let mid = g.centroid();
                (self.spawn_chunk(g, pose, Vec3::NEG_Y * 0.5, Vec3::ZERO, 0), mid, pose.rotation)
            })
            .collect();
        for (id, ..) in &made {
            let Some(k) = self.chunk(*id) else { continue };
            for c in self.phys.bodies[self.chunks[k].rb].colliders().to_vec() {
                let own = self.phys.colliders[c].collision_groups();
                self.phys.colliders[c].set_collision_groups(super::groups(own.memberships, own.filter & !G_DEBRIS));
            }
        }
        // le zampe perse prima, rimaste sotto: schiacciate dal peso tremavano senza fermarsi mai
        let under = self.chunks.iter().filter(|c| c.body.grid.count > 800 && c.tips.is_empty() && self.phys.bodies[c.rb].translation().distance(heart) < 9.0);
        let under: Vec<u32> = under.map(|c| c.body.id).filter(|id| made.iter().all(|m| m.0 != *id)).collect();
        // è già a terra, ce l'ha portata l'animazione: dorme subito, e si muove solo se qualcosa la urta. Lasciata cadere
        // dal motore, coi pezzi incastrati uno nell'altro, strisciava via di qualche metro
        self.hulls.push((made.iter().map(|m| m.0).collect(), Vec3::ZERO, 9.0));
        // ognuna per conto suo: svegliate insieme a lei la sollevavano
        self.hulls.extend(under.into_iter().map(|id| (vec![id], Vec3::ZERO, 0.0)));
        for (a, b, la, lb, give) in links {
            let ((a, ma, ra), (b, mb, rb)) = (made[a], made[b]);
            self.splice((a, la - ma), (b, lb - mb), ra.inverse() * rb, give);
        }
    }
}
