//! La Prima Bozza: la creatura enorme che cammina per la zona, con le caverne dentro.
//!
//! Non è un nemico come gli altri: è un pezzo di mondo. Ogni suo pezzo (`Part`: il corpo, e due per zampa) è un volume
//! di distanze a passo largo, con la sua posa; `Soil` la conta come terreno, quindi chi cammina, i raggi e la camera la
//! vedono senza saperlo. Chi le sta sopra o dentro viene portato con lei: vedi `World::run_hulk`.
//!
//! La carne si scava con tutto, l'osso solo coi colpi pesanti, le placche con niente di ciò che c'è ora.
use super::anatomy::{Anatomy, along as along_line, Duct, HIPS, Hall, Organ, SHIN, THIGH, hide, shin, thigh};
use super::burrow::{Burrow, Map};
use super::flayed::along;
use super::voxel::mat;
use super::{DT, Ev, Out, Shot, Snd, Way, World, wrap};
use bevy::math::{IVec3, Mat3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

/// Quanto è grande: tutte le misure del corpo sono moltiplicate per questo.
pub const SIZE: f32 = 1.25;
/// Passo della griglia in metri, e nodi per lato di un blocco.
pub const STEP: f32 = 0.5;
pub const SIDE: i32 = 16;
const CUBE: usize = (SIDE * SIDE * SIDE) as usize;
/// Le distanze si tengono in sessantesimi di metro: oltre due metri basta sapere che si è lontani.
const UNIT: f32 = 60.0;
pub const FAR: f32 = 127.0 / UNIT;
/// Quanto sopra i piedi si cerca il pavimento: i gradini più bassi di così si salgono.
pub const KNEE: f32 = 0.9;

// ------------------------------------------------------------------------ il volume

#[derive(Clone)]
pub struct Cells {
    d: [i8; CUBE],
    m: [u8; CUBE],
}
/// Un cubo di otto metri: quasi tutti sono vuoti o pieni di una materia sola.
#[derive(Clone)]
pub enum Block {
    Air,
    Full(u8),
    Mixed(Arc<Cells>),
}
#[derive(Clone)]
pub struct Volume {
    pub lo: Vec3,
    /// Blocchi per lato.
    pub dims: IVec3,
    pub blocks: Vec<Block>,
    /// Cambia quando il blocco viene scavato: chi disegna rifà solo quello.
    pub revs: Vec<u32>,
    /// Blocchi che da fuori non si vedono.
    pub inner: Vec<bool>,
}

fn node(c: IVec3) -> usize {
    (c.x + SIDE * (c.y + SIDE * c.z)) as usize
}

impl Volume {
    /// Scolpisce una forma: `shape` dà materia e distanza, `skin` la distanza dalla pelle di fuori.
    fn sculpt(lo: Vec3, hi: Vec3, shape: impl Fn(Vec3) -> (u8, f32) + Sync, skin: impl Fn(Vec3) -> f32 + Sync) -> Volume {
        let wide = SIDE as f32 * STEP;
        let dims = ((hi - lo) / wide).ceil().as_ivec3();
        let many = (dims.x * dims.y * dims.z) as usize;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = std::thread::available_parallelism().map_or(2, |n| n.get());
        let make = |k: usize| -> (Block, bool) {
            let at = lo + place(k, dims).as_vec3() * wide;
            let mid = at + wide * 0.5;
            let inner = skin(mid) < -wide * 0.95;
            let mut c = Box::new(Cells { d: [0; CUBE], m: [0; CUBE] });
            // prima una griglia larga: se è tutto lontano dalla superficie non serve guardare i nodi uno per uno
            let rough = (0..64).map(|i| shape(at + (vec3((i % 4) as f32, (i / 4 % 4) as f32, (i / 16) as f32) + 0.5) * wide / 4.0));
            let (mut near, mut kinds) = (f32::MAX, [false; 256]);
            let mut deep = 0.0;
            for (m, d) in rough {
                near = near.min(d.abs());
                deep = d;
                kinds[if d < 0.0 { m as usize } else { 0 }] = true;
            }
            if near > 1.7 + FAR && kinds.iter().filter(|k| **k).count() == 1 {
                return (if deep > 0.0 { Block::Air } else { Block::Full(kinds.iter().position(|k| *k).unwrap() as u8) }, inner);
            }
            for i in 0..CUBE as i32 {
                let q = IVec3::new(i % SIDE, i / SIDE % SIDE, i / SIDE / SIDE);
                let (m, d) = shape(at + q.as_vec3() * STEP);
                c.d[i as usize] = (d * UNIT).clamp(-127.0, 127.0) as i8;
                c.m[i as usize] = m;
            }
            (Block::Mixed(Arc::from(c)), inner)
        };
        let mut all: Vec<(usize, (Block, bool))> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..work)
                .map(|_| {
                    s.spawn(|| {
                        let mut mine = vec![];
                        loop {
                            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if k >= many {
                                return mine;
                            }
                            mine.push((k, make(k)));
                        }
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        all.sort_unstable_by_key(|a| a.0);
        let (blocks, inner) = all.into_iter().map(|a| a.1).unzip();
        Volume { lo, dims, blocks, revs: vec![1; many], inner }
    }
    pub fn index(&self, b: IVec3) -> Option<usize> {
        let ok = b.cmpge(IVec3::ZERO).all() && b.cmplt(self.dims).all();
        ok.then(|| (b.x + self.dims.x * (b.y + self.dims.y * b.z)) as usize)
    }
    pub fn place(&self, k: usize) -> IVec3 {
        place(k, self.dims)
    }
    /// Distanza e materia di un nodo, in sessantesimi di metro.
    pub fn node(&self, c: IVec3) -> (i8, u8) {
        let Some(k) = self.index(c.div_euclid(IVec3::splat(SIDE))) else { return (127, 0) };
        match &self.blocks[k] {
            Block::Air => (127, 0),
            Block::Full(m) => (-127, *m),
            Block::Mixed(b) => {
                let i = node(c.rem_euclid(IVec3::splat(SIDE)));
                (b.d[i], b.m[i])
            }
        }
    }
    fn hi(&self) -> Vec3 {
        self.lo + self.dims.as_vec3() * SIDE as f32 * STEP
    }
    /// Distanza dalla superficie, negativa dentro la carne; mai oltre `FAR`.
    pub fn dist(&self, p: Vec3) -> f32 {
        let q = (p - self.lo) / STEP;
        let c = q.floor();
        let (f, c) = (q - c, c.as_ivec3());
        let (b, r) = (c.div_euclid(IVec3::splat(SIDE)), c.rem_euclid(IVec3::splat(SIDE)));
        let mut v = [0.0f32; 8];
        if r.max_element() < SIDE - 1 {
            // quasi sempre gli otto nodi stanno nello stesso blocco
            match self.index(b).map(|k| &self.blocks[k]) {
                None | Some(Block::Air) => return FAR,
                Some(Block::Full(_)) => return -FAR,
                Some(Block::Mixed(b)) => {
                    let i = node(r);
                    let s = SIDE as usize;
                    let all = [0, 1, s, s + 1, s * s, s * s + 1, s * s + s, s * s + s + 1];
                    v = all.map(|o| b.d[i + o] as f32);
                }
            }
        } else {
            for (k, v) in v.iter_mut().enumerate() {
                let k = k as i32;
                *v = self.node(c + IVec3::new(k & 1, k >> 1 & 1, k >> 2)).0 as f32;
            }
        }
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let low = mix(mix(v[0], v[1], f.x), mix(v[2], v[3], f.x), f.y);
        let top = mix(mix(v[4], v[5], f.x), mix(v[6], v[7], f.x), f.y);
        mix(low, top, f.z) / UNIT
    }
    /// Verso fuori dalla carne.
    pub fn normal(&self, p: Vec3) -> Vec3 {
        let e = STEP * 0.8;
        let d = |a: Vec3| self.dist(p + a * e) - self.dist(p - a * e);
        vec3(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)).normalize_or(Vec3::Y)
    }
    /// Di che cosa è fatta la superficie in `p`.
    pub fn matter(&self, p: Vec3) -> u8 {
        let c = ((p - self.lo) / STEP).floor().as_ivec3();
        let around = (0..8).map(|k| self.node(c + IVec3::new(k & 1, k >> 1 & 1, k >> 2)));
        around.min_by_key(|n| n.0).map_or(mat::FLESH, |n| if n.1 == 0 { mat::FLESH } else { n.1 })
    }
    /// Il primo punto pieno lungo il raggio. Chi parte da dentro la carne non colpisce niente.
    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        let inv = d.map(|v| if v.abs() < 1e-7 { 1e7_f32.copysign(v) } else { 1.0 / v });
        let (a, b) = ((self.lo - o) * inv, (self.hi() - o) * inv);
        let (mut t, end) = (a.min(b).max_element().max(0.0), a.max(b).min_element().min(max));
        if t >= end || self.dist(o + d * t) < 0.0 && t == 0.0 {
            return None;
        }
        while t < end {
            let h = self.dist(o + d * t);
            if h <= 0.0 {
                // l'ultimo passo sopra la superficie è vicino: lo ritrovo dimezzando
                let (mut a, mut b) = ((t - 0.5).max(0.0), t);
                for _ in 0..12 {
                    let m = (a + b) * 0.5;
                    if self.dist(o + d * m) > 0.0 { a = m } else { b = m }
                }
                return Some(b);
            }
            t += (h * 0.8).max(0.04);
        }
        None
    }
    /// Allontana la superficie: `bite` dice, punto per punto e materia per materia, di quanti metri. Dice quanta roba è
    /// venuta via (metri cubi) e qualche punto da cui è saltata.
    pub fn carve(&mut self, at: Vec3, r: f32, bite: impl Fn(Vec3, u8) -> f32) -> (f32, Vec<(Vec3, u8)>) {
        let lo = ((at - r - self.lo) / STEP).floor().as_ivec3();
        let hi = ((at + r - self.lo) / STEP).ceil().as_ivec3();
        let side = IVec3::splat(SIDE);
        let (a, b) = (lo.div_euclid(side).max(IVec3::ZERO), hi.div_euclid(side).min(self.dims - 1));
        let (mut much, mut bits, mut touched) = (0.0, vec![], vec![]);
        for z in a.z..=b.z {
            for y in a.y..=b.y {
                for x in a.x..=b.x {
                    let here = IVec3::new(x, y, z);
                    let k = self.index(here).unwrap();
                    if matches!(self.blocks[k], Block::Air) {
                        continue;
                    }
                    if let Block::Full(m) = self.blocks[k] {
                        self.blocks[k] = Block::Mixed(Arc::new(Cells { d: [-127; CUBE], m: [m; CUBE] }));
                    }
                    let base = here * SIDE;
                    let Block::Mixed(cells) = &mut self.blocks[k] else { unreachable!() };
                    let (from, to) = ((lo - base).max(IVec3::ZERO), (hi - base).min(side - 1));
                    let mut hit = false;
                    for cz in from.z..=to.z {
                        for cy in from.y..=to.y {
                            for cx in from.x..=to.x {
                                let c = IVec3::new(cx, cy, cz);
                                let i = node(c);
                                let p = self.lo + (base + c).as_vec3() * STEP;
                                let (was, m) = (cells.d[i], cells.m[i]);
                                if was == 127 || p.distance_squared(at) > r * r {
                                    continue;
                                }
                                let by = bite(p, m);
                                if by <= 0.0 {
                                    continue;
                                }
                                let now = (was as f32 + (by * UNIT).max(1.0)).min(127.0) as i8;
                                Arc::make_mut(cells).d[i] = now;
                                hit = true;
                                if was < 0 {
                                    much += (now.min(0) - was) as f32 / 127.0 * STEP.powi(3);
                                    if now >= 0 {
                                        bits.push((p, m));
                                    }
                                }
                            }
                        }
                    }
                    if hit {
                        touched.push(here);
                    }
                }
            }
        }
        // la superficie di un blocco si appoggia anche ai nodi dei vicini
        for t in touched {
            for k in 0..27 {
                let n = t + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
                if let Some(k) = self.index(n) {
                    self.revs[k] = self.revs[k].wrapping_add(1);
                }
            }
        }
        (much, bits)
    }
}
fn place(k: usize, dims: IVec3) -> IVec3 {
    let k = k as i32;
    IVec3::new(k % dims.x, k / dims.x % dims.y, k / dims.x / dims.y)
}

// ------------------------------------------------------------------------ lo stampo

/// Una creatura appena scolpita: chi la mette al mondo ne prende una copia.
pub struct Cast {
    pub plan: Anatomy,
    body: Volume,
    nav: Arc<Map>,
}
fn limbs() -> &'static (Volume, Volume) {
    static DONE: OnceLock<(Volume, Volume)> = OnceLock::new();
    DONE.get_or_init(|| {
        let thigh = Volume::sculpt(vec3(-20.0, -THIGH - 13.0, -20.0), vec3(22.0, 19.0, 20.0), thigh, |p| thigh(p).1);
        let shin = Volume::sculpt(vec3(-18.0, -SHIN - 8.0, -24.0), vec3(28.0, 14.0, 24.0), shin, |p| shin(p).1);
        (thigh, shin)
    })
}
fn warn(seed: u32) {
    println!("creatura {seed}: una sala è murata, ne scolpisco un'altra");
}
/// La creatura di un seme. Se ne tengono poche: scolpirla costa, tenerla pesa.
pub fn cast(seed: u32) -> Arc<Cast> {
    static DONE: Mutex<Vec<(u32, Arc<Cast>)>> = Mutex::new(vec![]);
    let mut all = DONE.lock().unwrap();
    if let Some(c) = all.iter().find(|c| c.0 == seed) {
        return c.1.clone();
    }
    let v = |x: f32, y: f32, z: f32| vec3(x, y, z) * SIZE;
    let make = |skip: u32| {
        let plan = Anatomy::reroll(seed, skip);
        let body = Volume::sculpt(v(-64.0, -18.0, -142.0), v(64.0, 86.0, 178.0), |p| plan.body(p), |p| hide(p / SIZE) * SIZE);
        let nav = Arc::new(Map::read(&body));
        Cast { plan, body, nav }
    };
    // la carne si gonfia dove vuole: prima di darla per buona si guarda che dalla bocca si arrivi in ogni sala
    let good = |c: &Cast| {
        let halls = c.plan.halls.iter().map(|h| (h.at + vec3(h.r * 0.3, 0.5, 0.0)) * SIZE);
        let ok = c.nav.joins(vec3(0.0, 5.0, -96.0) * SIZE, halls);
        if !ok {
            warn(seed);
        }
        ok
    };
    let c = Arc::new((0..5).map(make).find(good).unwrap_or_else(|| make(0)));
    if all.len() > 1 {
        all.remove(0);
    }
    all.push((seed, c.clone()));
    c
}
impl Volume {
    /// Quanti nodi pieni di una materia.
    pub fn count(&self, m: u8) -> usize {
        let of = |b: &Block| match b {
            Block::Mixed(c) => (0..CUBE).filter(|&i| c.m[i] == m && c.d[i] < 0).count(),
            Block::Full(f) if *f == m => CUBE,
            _ => 0,
        };
        self.blocks.iter().map(of).sum()
    }
}
/// La prepara in anticipo: ci vuole qualche secondo.
pub fn warm(seed: u32) {
    limbs();
    cast(seed);
}

// ------------------------------------------------------------------------ la bestia

pub struct Part {
    pub vol: Volume,
    pub pose: Pose,
    pub prev: Pose,
    /// Ingombro nel mondo.
    pub lo: Vec3,
    pub hi: Vec3,
}
impl Part {
    fn new(vol: Volume) -> Part {
        Part { vol, pose: Pose::identity(), prev: Pose::identity(), lo: Vec3::ZERO, hi: Vec3::ZERO }
    }
    /// Di quanto si è mossa in questo passo.
    fn drift(&self) -> Pose {
        self.pose * self.prev.inverse()
    }
    fn put(&mut self, pose: Pose) {
        self.pose = pose;
        let half = (self.vol.hi() - self.vol.lo) * 0.5;
        let mid = pose.transform_point(self.vol.lo + half);
        let r = Mat3::from_quat(pose.rotation);
        let ext = r.x_axis.abs() * half.x + r.y_axis.abs() * half.y + r.z_axis.abs() * half.z;
        (self.lo, self.hi) = (mid - ext, mid + ext);
    }
    fn covers(&self, p: Vec3, pad: f32) -> bool {
        p.x > self.lo.x - pad && p.x < self.hi.x + pad && p.z > self.lo.z - pad && p.z < self.hi.z + pad
    }
    fn near(&self, p: Vec3, r: f32) -> bool {
        let q = self.pose.inverse_transform_point(p);
        (q - q.clamp(self.vol.lo, self.vol.hi())).length_squared() <= r * r
    }
}

struct Leg {
    hip: Vec3,
    home: Vec2,
    /// Dove poggia, o dove poggiava prima di alzarsi, e dove sta andando.
    foot: Vec3,
    from: Vec3,
    to: Vec3,
    /// Quanta parte del passo in aria è fatta; 1 = a terra.
    swing: f32,
    /// Quando tocca a lei, nel giro comune.
    beat: f32,
}

/// Metri al secondo, secondi di un giro di passi, e quanta parte del giro una zampa sta in aria.
pub const PACE: f32 = 1.0;
const ROUND: f32 = 17.0;
const LIFT: f32 = 0.22;
/// Quanto può girare, in radianti al secondo.
const TURN: f32 = 0.013;
/// Quanto resta in piedi dopo la morte del nucleo, e quanto dura la caduta.
pub const FALL: f32 = 6.0;

pub struct Hulk {
    /// Il corpo, poi coscia e stinco di ogni zampa.
    pub parts: Vec<Part>,
    legs: Vec<Leg>,
    pub pos: Vec3,
    pub yaw: f32,
    /// Dove passa: un anello di punti.
    pub route: Vec<Vec2>,
    goal: usize,
    phase: f32,
    low: f32,
    pub t: f32,
    /// Quanto nucleo resta, 1..0.
    pub heart: f32,
    /// Secondi da quando il nucleo è distrutto.
    pub dying: Option<f32>,
    /// Piedi che hanno toccato terra in questo passo.
    pub stomps: Vec<Vec3>,
    /// Le strade dentro e sopra di lei.
    pub nav: Burrow,
    cast: Arc<Cast>,
    /// La prossima casella di terra da spianare.
    rake: usize,
    /// Le strutture che le stanno addosso: si spostano con lei, e col corpo.
    pub riders: Vec<u32>,
    /// A quale struttura è arrivata cercando cosa schiacciare.
    turn: usize,
}

impl Hulk {
    /// `ground` dà la quota della terra nuda.
    pub fn new(route: Vec<Vec2>, seed: u32, ground: impl Fn(Vec2) -> f32) -> Hulk {
        let c = cast(seed);
        let (thigh, shin) = limbs();
        let mut parts = vec![Part::new(c.body.clone())];
        for _ in 0..4 {
            parts.extend([Part::new(thigh.clone()), Part::new(shin.clone())]);
        }
        let legs = (0..4).map(|k| {
            let (h, f) = HIPS[k % 2];
            let e = if k < 2 { 1.0 } else { -1.0 };
            // il passo dei rettili pesanti: dietro, davanti dalla stessa parte, poi l'altra. Una sola zampa in aria
            let beat = (1 - k % 2) as f32 * 0.25 + if k < 2 { 0.0 } else { 0.5 };
            Leg {
                hip: vec3(h.x * e, h.y, h.z) * SIZE,
                home: vec2(f.x * e, f.y) * SIZE,
                foot: Vec3::ZERO,
                from: Vec3::ZERO,
                to: Vec3::ZERO,
                swing: 1.0,
                beat: beat.fract(),
            }
        });
        let at = route[0];
        let d = route[1 % route.len()] - at;
        let mut h = Hulk {
            parts,
            legs: legs.collect(),
            pos: vec3(at.x, ground(at), at.y),
            yaw: (-d.x).atan2(-d.y),
            route,
            goal: 1,
            phase: 0.0,
            low: 0.0,
            t: 0.0,
            heart: 1.0,
            dying: None,
            stomps: vec![],
            nav: Burrow::new(c.nav.clone()),
            cast: c,
            rake: 0,
            riders: vec![],
            turn: 0,
        };
        h.low = h.pos.y;
        for k in 0..4 {
            // parte già a metà di un giro, ogni piede dove dovrebbe essere
            let since = (h.phase - h.legs[k].beat).rem_euclid(1.0);
            let off = PACE * ROUND * (0.5 - (since - LIFT) / (1.0 - LIFT)) * (1.0 - LIFT);
            let p = h.stand(k) + h.ahead() * if since > LIFT { off } else { 0.0 };
            let p = vec3(p.x, ground(vec2(p.x, p.z)), p.z);
            (h.legs[k].foot, h.legs[k].from, h.legs[k].to) = (p, p, p);
        }
        h.pose();
        h.pose();
        h
    }
    pub fn ahead(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }
    /// Dove starebbe il piede di una zampa a metà del suo appoggio.
    fn stand(&self, k: usize) -> Vec3 {
        let h = self.legs[k].home;
        self.pos + Quat::from_rotation_y(self.yaw) * vec3(h.x, 0.0, h.y)
    }

    /// Un passo. La terra la vede com'è, senza contare sé stessa.
    pub fn update(&mut self, ground: impl Fn(Vec2) -> f32) {
        self.stomps.clear();
        self.t += DT;
        let slow = match &mut self.dying {
            Some(t) => {
                *t += DT;
                (1.0 - *t / 2.5).max(0.0)
            }
            None => 1.0,
        };
        let at = vec2(self.pos.x, self.pos.z);
        while self.route.len() > 1 && at.distance(self.route[self.goal]) < 70.0 {
            self.goal = (self.goal + 1) % self.route.len();
        }
        let d = self.route[self.goal] - at;
        let want = (-d.x).atan2(-d.y);
        let off = wrap(want - self.yaw);
        self.yaw = wrap(self.yaw + (off * 0.2).clamp(-TURN, TURN) * DT * slow);
        self.pos += self.ahead() * PACE * DT * slow;
        self.phase += DT / ROUND * slow;
        // la quota media di ciò che ha sotto
        let q = Quat::from_rotation_y(self.yaw);
        let under = (0..15).map(|k| {
            let o = q * (vec3((k % 3) as f32 - 1.0, 0.0, (k / 3) as f32 - 2.0) * vec3(34.0, 0.0, 34.0));
            ground(at + vec2(o.x, o.z))
        });
        let mean = under.sum::<f32>() / 15.0;
        self.low += (mean - self.low) * (1.0 - (-0.12 * DT).exp());
        // respira, e a ogni passo il peso passa da una parte all'altra
        let breath = 0.45 * (self.t * TAU / 9.0).sin() * slow;
        self.pos.y = self.low + breath;
        if let Some(t) = self.dying {
            // le zampe cedono e il ventre tocca terra
            let k = ((t - 1.5) / (FALL - 1.5)).clamp(0.0, 1.0);
            self.pos.y -= 9.0 * k * k;
        }
        for k in 0..self.legs.len() {
            let since = (self.phase - self.legs[k].beat).rem_euclid(1.0);
            let stand = self.stand(k) + self.ahead() * PACE * ROUND * (1.0 - LIFT) * 0.5;
            let ahead = self.ahead();
            let l = &mut self.legs[k];
            if since < LIFT && slow > 0.0 {
                if l.swing >= 1.0 && since < 0.05 {
                    (l.swing, l.from) = (0.0, l.foot);
                }
                if l.swing < 1.0 {
                    let left = (LIFT - since) * ROUND;
                    // dove sarà il corpo quando il piede tocca
                    let to = stand + ahead * PACE * left;
                    l.to = vec3(to.x, ground(vec2(to.x, to.z)), to.z);
                    l.swing = (since / LIFT).max(l.swing);
                }
            } else if l.swing < 1.0 {
                l.swing = 1.0;
                l.foot = l.to;
                self.stomps.push(l.to);
            }
            if l.swing < 1.0 {
                // si stacca piano, passa alta, e cade di peso
                let u = l.swing;
                let run = u * u * (3.0 - 2.0 * u);
                let up = if u < 0.72 { (u / 0.72 * PI * 0.5).sin() } else { 1.0 - ((u - 0.72) / 0.28).powi(2) };
                l.foot = l.from.lerp(l.to, run) + Vec3::Y * 9.0 * up;
            }
        }
        self.pose();
    }
    fn pose(&mut self) {
        self.parts.iter_mut().for_each(|p| p.prev = p.pose);
        let turn = Quat::from_rotation_y(self.yaw);
        self.parts[0].put(Pose::from_parts(self.pos, turn));
        for (k, l) in self.legs.iter().enumerate() {
            let hip = self.pos + turn * l.hip;
            // il fondo del ceppo sta cinque metri sotto la caviglia
            let ankle = l.foot + Vec3::Y * 3.4;
            let d = ankle - hip;
            let far = d.length().clamp(SHIN - THIGH + 1.0, SHIN + THIGH - 0.5);
            let dir = d.normalize_or(Vec3::NEG_Y);
            let out = (turn * vec3(l.hip.x.signum(), 0.0, 0.0) + Vec3::Y * 0.8).reject_from_normalized(dir).normalize_or(Vec3::Y);
            let cos = ((THIGH * THIGH + far * far - SHIN * SHIN) / (2.0 * THIGH * far)).clamp(-1.0, 1.0);
            let knee = hip + (dir * cos + out * (1.0 - cos * cos).sqrt()) * THIGH;
            self.parts[1 + 2 * k].put(Pose::from_parts(hip, along((knee - hip).normalize(), out)));
            self.parts[2 + 2 * k].put(Pose::from_parts(knee, along((ankle - knee).normalize(), out)));
        }
    }

    /// `p` sta sopra, sotto o dentro l'ingombro di un suo pezzo, visto dall'alto?
    pub fn over(&self, p: Vec3, pad: f32) -> bool {
        self.parts.iter().any(|a| a.covers(p, pad))
    }
    /// La quota su cui poggia chi ha i piedi in `p`. Niente se sotto non c'è lei. Chi è finito nella carne ne esce verso
    /// l'alto.
    pub fn floor(&self, p: Vec3) -> Option<f32> {
        let mut best: Option<f32> = None;
        for part in self.parts.iter().filter(|a| a.covers(p, 0.0) && p.y + KNEE > a.lo.y) {
            let o = part.pose.inverse_transform_point(p + Vec3::Y * KNEE);
            let up = part.pose.rotation.inverse() * Vec3::Y;
            let y = if part.vol.dist(o) < 0.0 {
                // sotto un gradino troppo alto, o dentro una parete
                let free = (1..=8).map(|k| k as f32 * 0.25).find(|t| part.vol.dist(o + up * *t) > 0.0);
                p.y + KNEE + free.unwrap_or(2.0)
            } else {
                let Some(t) = part.vol.raycast(o, -up, 130.0) else { continue };
                p.y + KNEE - t
            };
            best = Some(best.map_or(y, |b| b.max(y)));
        }
        best
    }
    /// Chi è finito nel pieno della carne, senza aria sopra entro due metri: il pavimento più vicino da cui riemergere.
    /// `floor` lo farebbe risalire attraverso tutto il corpo, fin sulla schiena.
    pub fn sunk(&self, p: Vec3) -> Option<Vec3> {
        let part = &self.parts[0];
        let o = self.local(p) + Vec3::Y * KNEE;
        let deep = part.covers(p, 0.0) && (0..=8).all(|k| part.vol.dist(o + Vec3::Y * 0.25 * k as f32) < 0.0);
        if !deep {
            return None;
        }
        self.nav.back(self.local(p)).map(|q| part.pose.transform_point(q))
    }
    /// Verso fuori dalla superficie, se `p` ci sta sopra.
    pub fn face(&self, p: Vec3) -> Option<Vec3> {
        let near = self.parts.iter().enumerate().filter(|a| a.1.covers(p, 0.3) && a.1.near(p, 0.3));
        let far = near.map(|(k, a)| (a.vol.dist(a.pose.inverse_transform_point(p)).abs(), k));
        let (d, k) = far.min_by(|a, b| a.0.total_cmp(&b.0))?;
        (d < 0.35).then(|| self.normal(k, p))
    }
    /// Verso fuori dalla superficie del pezzo `k` in un punto del mondo.
    pub fn normal(&self, k: usize, p: Vec3) -> Vec3 {
        let part = &self.parts[k];
        part.pose.rotation * part.vol.normal(part.pose.inverse_transform_point(p))
    }
    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, usize)> {
        let mut best = None;
        let mut max = max;
        for (k, part) in self.parts.iter().enumerate() {
            let (q, e) = (part.pose.inverse_transform_point(o), part.pose.rotation.inverse() * d);
            if let Some(t) = part.vol.raycast(q, e, max) {
                (max, best) = (t, Some((t, k)));
            }
        }
        best
    }
    pub fn matter(&self, k: usize, p: Vec3) -> u8 {
        let part = &self.parts[k];
        part.vol.matter(part.pose.inverse_transform_point(p))
    }
    /// La distanza dalla carne più vicina; mai oltre `FAR`.
    pub fn dist(&self, p: Vec3) -> f32 {
        let near = self.parts.iter().filter(|a| a.near(p, 0.0));
        near.map(|a| a.vol.dist(a.pose.inverse_transform_point(p))).fold(FAR, f32::min)
    }
    /// Quanto e verso dove spingere di lato un cilindro perché esca dalla carne.
    pub fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<Vec3> {
        let mut push = Vec3::ZERO;
        let n = ((hi - lo) / 0.45).ceil().max(1.0) as i32;
        let mid = pos + Vec3::Y * (lo + hi) * 0.5;
        for part in self.parts.iter().filter(|a| a.covers(pos, r) && a.near(mid, r + (hi - lo) * 0.5)) {
            for k in 0..=n {
                let p = pos + Vec3::Y * (lo + (hi - lo) * k as f32 / n as f32);
                let q = part.pose.inverse_transform_point(p);
                let d = part.vol.dist(q);
                if d >= r {
                    continue;
                }
                let out = part.pose.rotation * part.vol.normal(q);
                // un soffitto o un pavimento non spingono di lato, nemmeno se è in salita: ci si cammina sopra
                if out.y > 0.64 {
                    continue;
                }
                let side = out.with_y(0.0);
                let l = side.length();
                if l > 0.35 {
                    let v = side / l * (r - d).min(0.6);
                    if v.length() > push.length() {
                        push = v;
                    }
                }
            }
        }
        (push != Vec3::ZERO).then_some(push)
    }
    /// Chi sta in `p` è portato da un suo pezzo? Lo spostamento di questo passo, già compreso il giro.
    pub fn carries(&self, p: Vec3, soil: f32) -> Option<Pose> {
        // prima del passo: è lì che chi è a bordo si trova ancora
        for part in &self.parts {
            if !part.covers(p, 1.0) || p.y + KNEE < part.lo.y - 1.0 {
                continue;
            }
            let q = part.prev.inverse_transform_point(p + Vec3::Y * KNEE);
            let d = part.prev.rotation.inverse() * Vec3::NEG_Y;
            if let Some(t) = part.vol.raycast(q, d, 16.0)
                && p.y + KNEE - t > soil - 0.3
            {
                return Some(part.drift());
            }
        }
        None
    }
    /// Di quanto si è mosso, in questo passo, il pezzo a cui è attaccato chi sta in `p`.
    pub fn clings(&self, p: Vec3) -> Option<Pose> {
        let near = |a: &&Part| a.covers(p, 1.0) && a.vol.dist(a.prev.inverse_transform_point(p)) < 1.2;
        self.parts.iter().find(near).map(Part::drift)
    }
    pub fn touched(&self, p: Vec3) -> Option<u8> {
        let near = self.parts.iter().filter(|a| a.covers(p, 0.3) && a.near(p, 0.3));
        let far = near.map(|a| (a, a.pose.inverse_transform_point(p))).map(|(a, q)| (a.vol.dist(q).abs(), a, q));
        let (d, a, q) = far.min_by(|a, b| a.0.total_cmp(&b.0))?;
        (d < 0.2).then(|| a.vol.matter(q))
    }
    /// Il centro del pavimento di una stanza e il suo raggio, nel mondo.
    pub fn hall(&self, k: usize) -> (Vec3, f32) {
        (self.parts[0].pose.transform_point(self.plan().halls[k].at * SIZE), self.plan().halls[k].r * SIZE)
    }
    /// Le luci dentro: dove, fin dove arrivano, quanto forti, di che colore. Verso il nucleo diventano d'ambra.
    pub fn lamps(&self) -> Vec<(Vec3, f32, f32, [f32; 3])> {
        const COLD: [f32; 3] = [0.72, 0.62, 1.0];
        const SICK: [f32; 3] = [1.0, 0.82, 0.58];
        const WARM: [f32; 3] = [1.0, 0.60, 0.34];
        // morta, resta un barlume: chi è dentro deve poter uscire
        let live = self.dying.map_or(1.0, |t| (1.0 - t / 4.0).max(0.35));
        let mut out = vec![];
        for (k, h) in self.plan().halls.iter().enumerate() {
            let tone = match h.organ {
                Organ::Lung => COLD,
                Organ::Liver | Organ::Heart => WARM,
                _ => SICK,
            };
            let n = if h.r > 14.5 { 3 } else { 2 };
            for i in 0..n {
                let a = (i as f32 + 0.3 * k as f32) * TAU / n as f32;
                let p = h.at + vec3(a.cos() * h.r * 0.45, h.high * 0.34, a.sin() * h.r * 0.45);
                out.push((self.point(p.x, p.y, p.z), 12.0 + h.r * 1.4, 0.36 * h.r * live, tone));
            }
        }
        for g in self.plan().guts.iter().filter(|g| g.kind != Duct::Gash) {
            let tone = match g.kind {
                Duct::Windpipe => COLD,
                Duct::Vein => WARM,
                _ => SICK,
            };
            let long: f32 = g.line.windows(2).map(|s| s[0].distance(s[1])).sum();
            let n = (long / 15.0).ceil();
            for i in 0..n as usize {
                let (p, _) = along_line(&g.line, (i as f32 + 0.5) * long / n);
                out.push((self.point(p.x, p.y + g.r * 0.8, p.z), 18.0, 1.5 * live, tone));
            }
        }
        // il nucleo batte
        let beat = ((self.t * 1.25).fract() * 9.0 - 1.5).abs().min(1.5) / 1.5;
        out.push((self.core(), 26.0, (2.6 - 1.4 * beat) * self.heart.max(0.1) * live, [1.0, 0.36, 0.10]));
        out
    }
    /// Com'è fatta dentro.
    pub fn plan(&self) -> &Anatomy {
        &self.cast.plan
    }
    pub fn core(&self) -> Vec3 {
        self.parts[0].pose.transform_point(self.plan().heart.0 * SIZE)
    }
    /// Un punto del corpo, dalle misure del disegno al mondo.
    /// Una struttura si trova dove adesso c'è lei?
    fn meets(&self, p: &super::prop::Prop) -> bool {
        let b = &p.body;
        let half = b.grid.dims.as_vec3() * b.grid.size * 0.5;
        let mid = b.pose.transform_point(b.grid.origin + half);
        self.over(mid, half.x.max(half.z))
            && !self.riders.contains(&b.id)
            && (0..5).any(|k| self.dist(mid + Vec3::Y * half.y * (k as f32 * 0.45 - 0.9)) < 0.4)
    }
    /// Un punto del mondo visto dal corpo.
    pub fn local(&self, p: Vec3) -> Vec3 {
        self.parts[0].pose.inverse_transform_point(p)
    }
    /// `p` sta sulla creatura o dentro di lei, e non per terra?
    pub fn holds(&self, p: Vec3, soil: f32) -> bool {
        self.over(p, 0.0) && self.floor(p).is_some_and(|y| y > soil && p.y > soil - 0.5 && p.y - y < 12.0)
    }
    /// Dove puntare per andare da `from` a chi sta in `to`, se almeno uno dei due è a bordo.
    pub fn way(&self, from: Vec3, to: Vec3, who: usize, soil: impl Fn(Vec3) -> f32) -> Option<Vec3> {
        match (self.holds(from, soil(from)), self.holds(to, soil(to))) {
            (false, false) => None,
            (true, there) => {
                let (a, b) = (self.local(from), self.local(to));
                let aim = self.nav.way(a, b, there.then_some(who));
                Some(if aim == b { to } else { self.parts[0].pose.transform_point(aim) })
            }
            // da terra si va alla porta più comoda; da lì in poi ci pensa la strada di dentro
            (false, true) => {
                let gates = self.plan().gates.map(|g| self.point(g.x, g.y, g.z));
                let flat = |p: Vec3| p.with_y(0.0).distance(from.with_y(0.0));
                let near = gates.into_iter().min_by(|a, b| flat(*a).total_cmp(&flat(*b)))?;
                // sulla soglia si tira dritto, verso l'interno
                let mid = self.point(0.0, 0.0, 0.0).with_y(near.y);
                let into = (mid - near).with_y(0.0).normalize_or(Vec3::Z);
                let o = (from - near).with_y(0.0);
                let past = o.dot(into);
                let inside = past > -2.0 && past < 25.0 && (o - into * past).length() < 9.0;
                Some(if inside || flat(near) < 6.0 { near.lerp(mid, 0.3) } else { near })
            }
        }
    }
    pub fn point(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.parts[0].pose.transform_point(vec3(x, y, z) * SIZE)
    }
    /// Scava attorno a un punto del mondo. `bite` riceve la distanza dal centro e la materia.
    pub fn carve(&mut self, at: Vec3, r: f32, bite: impl Fn(f32, u8) -> f32) -> (f32, Vec<(Vec3, u8)>) {
        let (mut much, mut bits) = (0.0, vec![]);
        for (k, part) in self.parts.iter_mut().enumerate().filter(|a| a.1.near(at, r)) {
            let c = part.pose.inverse_transform_point(at);
            if k == 0 {
                self.nav.dug(c, r);
            }
            let (n, b) = part.vol.carve(c, r, |p, m| bite(p.distance(c), m));
            much += n;
            bits.extend(b.into_iter().map(|(p, m)| (part.pose.transform_point(p), m)));
        }
        (much, bits)
    }
}

/// Quanto un colpo consuma la creatura in un punto: di quanti metri arretra la superficie.
fn erode(shot: &Shot, far: f32, m: u8) -> f32 {
    let burst = shot.way == Way::Burst;
    // quanto è largo il morso, e quanto è profondo
    let (r, deep) = match () {
        _ if burst => (3.4, 3.2),
        _ if shot.heat > 0.0 => (0.8, 0.05),
        _ => (0.75 + 0.05 * shot.force, 0.13 * shot.power.sqrt() * (1.0 + 0.10 * shot.force)),
    };
    let hard = match m {
        // le placche: finché non c'è un'arma fatta apposta non le scalfisce niente
        mat::PLATE => 0.0,
        mat::BONE => if burst { 0.55 } else if shot.pierce > 2.0 { 0.30 } else { 0.0 },
        // il nucleo è denso
        mat::HEART => if burst { 0.5 } else { 0.45 },
        mat::SINEW => 0.7,
        _ => 1.0,
    };
    deep * hard * (1.0 - (far / r).powi(2)).max(0.0)
}
/// La vita del nucleo: circa trecento colpi di Caldaia, cento di Punzone, una decina di scoppi.
const TOUGH: f32 = 430.0;
fn cells_of_heart(bits: &[(Vec3, u8)]) -> bool {
    bits.iter().any(|b| b.1 == mat::HEART)
}
/// Quanto lontano arriva il morso.
fn reach(shot: &Shot) -> f32 {
    if shot.way == Way::Burst { 3.4 } else { 0.75 + 0.05 * shot.force }
}

impl World {
    /// Un colpo arriva sulla creatura.
    pub(super) fn gore_hulk(&mut self, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let Some(h) = &mut self.soil.hulk else { return };
        if h.dist(at) > reach(shot) {
            return;
        }
        let was = h.heart;
        let (much, bits) = h.carve(at, reach(shot), |far, m| erode(shot, far, m));
        if much <= 0.0 {
            return;
        }
        let n = h.face(at).unwrap_or(-dir);
        let m = h.touched(at).unwrap_or(mat::FLESH);
        // il nucleo ha una vita sua: conta quanto colpisce l'arma, non quanta materia ne viene via
        if m == mat::HEART || cells_of_heart(&bits) {
            let much = shot.power * (1.0 + 0.1 * shot.force) * if shot.way == Way::Burst { 4.0 } else { 1.0 };
            h.heart = (h.heart - much / TOUGH).max(0.0);
        }
        let many = if shot.way == Way::Burst { 46 } else if shot.force > 4.0 { 16 } else { 5 };
        // schizza ciò che è venuto via; se la buca è appena cominciata, un po' della superficie
        let step = (bits.len() / many).max(1);
        let mut cells: Vec<(Vec3, u8)> = bits.into_iter().step_by(step).collect();
        cells.extend((cells.len()..many).map(|_| (at + n * 0.1, m)));
        let size = if shot.way == Way::Burst { 0.16 } else { 0.07 };
        let dir = if dir == Vec3::ZERO { n } else { (n - dir * 0.3).normalize_or(n) };
        out.ev.push(Ev::Voxels { cells, size, dir, force: 1.5 + shot.force * 0.5 });
        if h.heart < was && h.dying.is_none() {
            out.ev.push(Ev::Sound(Snd::Groan, at, 1.0));
            if h.heart <= 0.0 {
                h.dying = Some(0.0);
                out.ev.push(Ev::Sound(Snd::Roar, at, 1.0));
                out.ev.push(Ev::Burst(at));
                out.ev.push(Ev::Label("CORE DESTROYED".into()));
            }
        }
    }

    /// La creatura fa un passo, e si porta dietro tutto ciò che ha addosso.
    pub(super) fn run_hulk(&mut self, out: &mut Out) {
        let Some(mut h) = self.soil.hulk.take() else { return };
        h.update(|p| self.soil.bare(vec3(p.x, 0.0, p.y)));
        if let Some(t) = h.dying {
            // le gole vivevano del nucleo: si spengono una dopo l'altra
            let last = (t / 0.2) as usize;
            let all = self.nests.iter_mut().filter(|n| n.aboard.is_some()).flat_map(|n| &mut n.throats);
            all.enumerate().filter(|(k, _)| *k + 1 == last && (t / 0.2).fract() * 0.2 < DT).for_each(|(_, g)| g.starve(out));
        }
        let soil = &self.soil;
        let turn = |d: &Pose| {
            let v = d.rotation * Vec3::NEG_Z;
            (-v.x).atan2(-v.z)
        };
        let ride = |p: Vec3| h.carries(p, soil.bare(p));
        for p in &mut self.players {
            let Some(d) = ride(p.pos) else { continue };
            p.pos = d.transform_point(p.pos);
            if let Some(l) = &mut p.limp {
                l.now.iter_mut().for_each(|n| *n = d * *n);
            }
        }
        // chi è aggrappato a una parete o a una volta non ha niente sotto i piedi: va con ciò che tocca
        let cling = |p: Vec3, on: bool| ride(p).or_else(|| if on { h.clings(p) } else { None });
        for f in &mut self.pack {
            if let Some(d) = cling(f.pos, f.grip.on) {
                f.ferry(&d, turn(&d));
            }
        }
        for f in &mut self.fleas {
            if let Some(d) = cling(f.pos, f.grip.on) {
                f.ferry(&d, turn(&d));
            }
        }
        for f in &mut self.hoard {
            if let Some(d) = ride(f.pos) {
                f.ferry(&d, turn(&d));
            }
        }
        for o in &mut self.otri {
            if let Some(d) = ride(o.pos) {
                o.ferry(&d);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let at = *b.position();
            if let Some(d) = ride(at.translation) {
                b.set_position(d * at, false);
            }
        }
        for b in &mut self.pools {
            if let Some(d) = ride(b.at) {
                b.at = d.transform_point(b.at);
                b.body.pose = d * b.body.pose;
            }
        }
        let mut loads = vec![];
        for b in &mut self.boxes {
            if let Some(d) = ride(b.at) {
                b.at = d.transform_point(b.at);
                loads.push(b.prop);
            }
        }
        let d = h.parts[0].drift();
        for id in h.riders.iter().chain(&loads) {
            let Some(w) = self.props.iter().position(|p| p.body.id == *id) else { continue };
            let pose = self.props[w].body.pose;
            self.props[w].body.prev = pose;
            self.props.carry(w, d * pose);
            if let Some(c) = self.props[w].collider {
                self.phys.colliders[c].set_position(d * pose);
            }
        }
        for n in self.nests.iter_mut().filter(|n| n.aboard.is_some()) {
            n.at = d.transform_point(n.at);
            n.throats.iter_mut().for_each(|t| t.ferry(&d));
        }
        let preys = self.players.iter().map(|p| h.holds(p.pos, self.soil.bare(p.pos)).then(|| h.local(p.pos))).collect();
        let Hulk { nav, parts, cast, .. } = &mut *h;
        nav.update(&parts[0].vol, preys, &cast.plan.gates, self.tick);
        for p in &h.stomps {
            out.ev.push(Ev::Thud(*p, 26.0));
            out.ev.push(Ev::Sound(Snd::Boom, *p, 1.0));
            for k in 0..14 {
                let a = k as f32 * TAU / 14.0;
                out.ev.push(Ev::Dust(*p + vec3(a.cos(), 0.05, a.sin()) * 13.0, 14.0));
            }
        }
        self.rake_up(&mut h, 1500);
        // ciò che incontra lo sfonda: si guarda un po' per volta, tanto è lenta
        let n = self.props.len();
        let mut hit = None;
        for _ in 0..(n / 16).max(40).min(n) {
            h.turn = (h.turn + 1) % n;
            if h.meets(&self.props[h.turn]) {
                hit = Some(h.turn);
                break;
            }
        }
        if let Some(w) = hit {
            let b = &self.props[w].body;
            let (at, heavy) = (b.pose.translation, b.grid.count as f32 * b.grid.size.powi(3));
            out.ev.push(Ev::Dust(at + Vec3::Y, 14.0));
            out.ev.push(Ev::Dust(at + Vec3::Y * 3.0, 10.0));
            if heavy > 1.0 {
                out.ev.push(Ev::Sound(Snd::Crumble, at, 1.0));
            }
            self.crumble(w, out);
        }
        self.soil.hulk = Some(h);
    }

    /// Dove il ventre, il muso o un piede toccano terra non cresce più niente: ne guarda `n` caselle per volta.
    fn rake_up(&mut self, h: &mut Hulk, n: usize) {
        let lo = h.parts.iter().fold(Vec3::MAX, |a, p| a.min(p.lo));
        let hi = h.parts.iter().fold(Vec3::MIN, |a, p| a.max(p.hi));
        let (wide, deep) = (((hi.x - lo.x) / 0.5) as usize + 1, ((hi.z - lo.z) / 0.5) as usize + 1);
        for _ in 0..n {
            // un passo primo rispetto alla griglia: presto o tardi le tocca tutte, senza far vedere una fila
            h.rake = (h.rake + 7919) % (wide * deep);
            let p = vec3(lo.x + (h.rake % wide) as f32 * 0.5, 0.0, lo.z + (h.rake / wide) as f32 * 0.5);
            if self.meadow.at(p) == 0 {
                continue;
            }
            let p = p.with_y(self.soil.bare(p));
            if h.dist(p + Vec3::Y * 0.4) < 0.5 || h.dist(p + Vec3::Y * 1.4) < 0.3 {
                self.meadow.plough(p);
            }
        }
    }

    /// Le gole che le crescono dentro: un covo per sala, attorno a dove si passa.
    fn infest(&mut self) {
        let c = self.soil.hulk.as_ref().unwrap().cast.clone();
        for (k, hall) in c.plan.halls.iter().enumerate() {
            let h = self.soil.hulk.as_ref().unwrap();
            let throats: Vec<_> = c
                .plan
                .brood
                .iter()
                .filter(|b| b.0 == k)
                .map(|&(_, turn, far, size)| {
                    let o = vec3(turn.cos(), 0.0, turn.sin()) * hall.r * far;
                    let at = h.point(hall.at.x + o.x, hall.at.y + 1.0, hall.at.z + o.z);
                    let mid = h.point(hall.at.x, hall.at.y + 1.0, hall.at.z);
                    (self.soil.on(at), (mid - at).with_y(0.0).normalize_or(Vec3::Z), size)
                })
                .collect();
            if throats.is_empty() {
                continue;
            }
            let at = self.soil.on(h.point(hall.at.x, hall.at.y + 1.0, hall.at.z));
            let throats = throats.into_iter().enumerate();
            let throats: Vec<_> = throats.map(|(i, (at, dir, size))| self.add_throat(at, dir, size, k + 3 * i)).collect();
            self.soil.hulk.as_mut().unwrap().riders.extend(throats.iter().map(|t| t.prop));
            self.nests.push(super::nest::Nest::aboard(hall.name, at, hall.r * SIZE, throats));
        }
    }

    /// Casse di colpi nelle sale dove non passa chi va dritto al nucleo: un motivo per cercarle.
    pub(super) fn supply_hulk(&mut self) {
        for (k, organ) in [Organ::Liver, Organ::Bowel, Organ::Womb, Organ::Lung].into_iter().enumerate() {
            let h = self.soil.hulk.as_ref().unwrap();
            let (i, hall) = h.plan().halls.iter().enumerate().find(|a| a.1.organ == organ).unwrap();
            // dalla parte opposta alle gole
            let busy = h.plan().brood.iter().find(|b| b.0 == i).map_or(0.0, |b| b.1);
            let p = hall.at + Quat::from_rotation_y(-busy - 2.4) * Vec3::X * hall.r * 0.45 + Vec3::Y;
            let at = self.soil.on(h.point(p.x, p.y, p.z));
            self.leave_box(at, k as f32 * 1.7);
        }
    }

    /// Mette al mondo la creatura, su un giro di punti.
    pub fn rouse_hulk(&mut self, route: Vec<Vec2>, seed: u32) {
        let soil = &self.soil;
        let h = Hulk::new(route, seed, |p| soil.bare(vec3(p.x, 0.0, p.y)));
        let mut h = Box::new(h);
        // dove si trova adesso non può esserci in piedi niente
        for w in (0..self.props.len()).rev().filter(|w| h.meets(&self.props[*w])).collect::<Vec<_>>() {
            let p = self.props.remove(w);
            if let Some(c) = p.collider {
                self.phys.remove_collider(c);
            }
        }
        self.rake_up(&mut h, 400_000);
        self.soil.hulk = Some(h);
        self.infest();
    }
}

/// Un giro attorno al centro della zona, a partire dall'angolo `from` e nel verso `turn`: un ovale appena mosso.
pub fn ring(from: f32, turn: f32, r: f32, seed: u32) -> Vec<Vec2> {
    (0..28)
        .map(|i| {
            let t = from + turn * i as f32 * TAU / 28.0;
            Vec2::from_angle(t) * r * (1.0 + 0.03 * (t * 2.0 + seed as f32).sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::scape::Biome;

    /// Il seme delle prove che ne guardano una sola.
    const SEED: u32 = 3;
    fn hall(plan: &Anatomy, o: Organ) -> Hall {
        *plan.halls.iter().find(|h| h.organ == o).unwrap()
    }

    /// Ogni seme trova la sua anatomia, e non ce ne sono due uguali.
    #[test]
    fn creatura_sempre_diversa() {
        let t = std::time::Instant::now();
        let all: Vec<Anatomy> = (0..24).map(Anatomy::roll).collect();
        println!("{:.0} ms l'una", t.elapsed().as_secs_f32() * 1e3 / 24.0);
        for p in &all {
            let at = |o| hall(p, o).at.as_ivec3().to_string();
            let long: f32 = p.guts.iter().flat_map(|g| g.line.windows(2)).map(|s| s[0].distance(s[1])).sum();
            println!("{:2}: stomaco {} nucleo {} gallerie {} per {long:.0}", p.seed(), at(Organ::Stomach), at(Organ::Heart), p.guts.len());
        }
        // con `POSE=cartella` scrive anche le piante, per disegnarle
        if let Ok(dir) = std::env::var("POSE") {
            let dot = |p: &Vec3, r: f32| format!("{:.1},{:.1},{:.1},{r:.1}", p.x, p.y, p.z);
            let rows = all.iter().map(|a| {
                let halls: Vec<_> = a.halls.iter().map(|h| format!("{}:{}", h.name, dot(&h.at, h.r))).collect();
                let guts: Vec<_> = a.guts.iter().map(|g| g.line.iter().map(|p| dot(p, g.r)).collect::<Vec<_>>().join(" ")).collect();
                format!("{}|{}", halls.join(";"), guts.join(";"))
            });
            std::fs::write(format!("{dir}/piante.txt"), rows.collect::<Vec<_>>().join("\n")).unwrap();
        }
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                // quanto distano le gallerie dell'una da quelle dell'altra, in media
                let all = || b.guts.iter().flat_map(|g| &g.line);
                let own: Vec<f32> = a.guts.iter().flat_map(|g| &g.line).map(|p| all().map(|q| p.distance(*q)).fold(f32::MAX, f32::min)).collect();
                let far = own.iter().sum::<f32>() / own.len() as f32;
                assert!(far > 3.0, "{} e {} sono la stessa bestia", a.seed(), b.seed());
            }
        }
    }

    /// Disegna la forma senza aprire il gioco: `POSE=cartella`, e volendo `SEME=n`.
    #[test]
    #[ignore]
    fn creatura_provino() {
        let dir = std::env::var("POSE").unwrap();
        let seed = std::env::var("SEME").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED);
        let t = std::time::Instant::now();
        let h = Hulk::new(vec![Vec2::ZERO, vec2(0.0, -900.0)], seed, |_| 0.0);
        println!("scolpita in {:.1} s", t.elapsed().as_secs_f32());
        let tint = |m: u8| match m {
            mat::BONE => vec3(0.66, 0.60, 0.47),
            mat::PLATE => vec3(0.62, 0.60, 0.66),
            mat::SINEW => vec3(0.52, 0.35, 0.29),
            mat::HEART => vec3(1.0, 0.65, 0.1),
            mat::TAR => vec3(0.05, 0.04, 0.05),
            mat::MAW => vec3(0.62, 0.20, 0.24),
            mat::FILTH => vec3(0.35, 0.10, 0.10),
            mat::VEIN => vec3(0.75, 0.05, 0.10),
            mat::GLUE => vec3(0.85, 0.65, 0.25),
            mat::FLESH => vec3(0.30, 0.06, 0.06),
            _ => vec3(0.42, 0.14, 0.11),
        };
        let p = h.plan();
        let (st, w, c) = (hall(p, Organ::Stomach), hall(p, Organ::Womb), hall(p, Organ::Heart));
        let (l, b, f) = (hall(p, Organ::Lung), hall(p, Organ::Bowel), hall(p, Organ::Liver));
        let inside = |h: Hall, a: f32| (h.at + vec3(a.cos() * h.r * 0.75, 4.0, a.sin() * h.r * 0.75), h.at + vec3(0.0, h.high * 0.4, 0.0));
        let views = [
            ("fianco", vec3(-260.0, 40.0, 10.0), vec3(0.0, 24.0, 14.0)),
            ("trequarti", vec3(-120.0, 38.0, -210.0), vec3(0.0, 22.0, -40.0)),
            ("muso", vec3(-46.0, 16.0, -168.0), vec3(0.0, 17.0, -104.0)),
            ("muso-basso", vec3(12.0, 3.0, -168.0), vec3(0.0, 16.0, -106.0)),
            ("muso-lato", vec3(-80.0, 22.0, -104.0), vec3(0.0, 18.0, -98.0)),
            ("spalla", vec3(-105.0, 34.0, -70.0), vec3(-30.0, 24.0, -36.0)),
            ("costato", vec3(-120.0, 30.0, 4.0), vec3(0.0, 27.0, 6.0)),
            ("anca", vec3(-105.0, 38.0, 90.0), vec3(-22.0, 22.0, 52.0)),
            ("zampa", vec3(-108.0, 14.0, -88.0), vec3(-48.0, 12.0, -44.0)),
            ("alto", vec3(-10.0, 260.0, 12.0), vec3(0.0, 0.0, 11.9)),
            ("dietro", vec3(110.0, 70.0, 190.0), vec3(0.0, 24.0, 10.0)),
            ("gola", vec3(0.0, 9.0, -108.0), vec3(0.0, 14.0, -70.0)),
            ("stomaco", inside(st, 0.6).0, inside(st, 0.6).1),
            ("covata", inside(w, 2.0).0, inside(w, 2.0).1),
            ("nucleo", inside(c, 1.0).0, p.heart.0),
            ("polmone", inside(l, 1.0).0, inside(l, 1.0).1),
            ("intestino", inside(b, 1.0).0, inside(b, 1.0).1),
            ("fegato", inside(f, 1.0).0, inside(f, 1.0).1),
        ];
        let only = std::env::var("VISTE").unwrap_or_default();
        let (wide, high) = (640usize, 400usize);
        for (name, eye, to) in views.into_iter().filter(|v| only.is_empty() || only.split(',').any(|o| v.0.starts_with(o))) {
            let [eye, to] = [eye, to].map(|p| h.point(p.x, p.y, p.z));
            let ahead = (to - eye).normalize();
            let right = ahead.cross(Vec3::Y).normalize();
            let up = right.cross(ahead);
            let sun = vec3(-0.45, 0.75, -0.45).normalize();
            let deep = h.dist(eye) < FAR || p.halls.iter().any(|a| h.point(a.at.x, a.at.y, a.at.z).distance(eye) < 40.0);
            let mut img = vec![0u8; wide * high * 3];
            std::thread::scope(|s| {
                for (k, rows) in img.chunks_mut(wide * 3 * high.div_ceil(4)).enumerate() {
                    let h = &h;
                    s.spawn(move || {
                        for (i, px) in rows.chunks_mut(3).enumerate() {
                            let (x, y) = (i % wide, i / wide + k * high.div_ceil(4));
                            let v = vec2(x as f32 - wide as f32 * 0.5, high as f32 * 0.5 - y as f32) / high as f32 * 1.25;
                            let d = (ahead + right * v.x + up * v.y).normalize();
                            let earth = if d.y < 0.0 { -eye.y / d.y } else { 1e9 };
                            let c = match h.raycast(eye, d, 700.0) {
                                Some((t, part)) if t < earth => {
                                    let q = eye + d * t;
                                    let n = h.normal(part, q);
                                    let c = tint(h.matter(part, q));
                                    let light = if deep {
                                        (0.25 + 0.75 * n.dot(-d).max(0.0)) * 22.0 / (14.0 + t)
                                    } else {
                                        let dark = h.raycast(q + n * 0.8, sun, 200.0).is_some();
                                        0.30 + 0.12 * n.y + if dark { 0.0 } else { 0.85 * n.dot(sun).max(0.0) }
                                    };
                                    c * light
                                }
                                _ if earth < 1e4 => vec3(0.50, 0.46, 0.30) * if h.raycast(eye + d * earth + Vec3::Y * 0.3, sun, 250.0).is_some() { 0.5 } else { 1.0 },
                                _ => vec3(0.72, 0.76, 0.74),
                            };
                            for (o, v) in px.iter_mut().zip(c.to_array()) {
                                *o = (v.clamp(0.0, 1.0).powf(0.75) * 255.0) as u8;
                            }
                        }
                    });
                }
            });
            let mut file = format!("P6\n{wide} {high}\n255\n").into_bytes();
            file.extend(img);
            std::fs::write(format!("{dir}/{name}.ppm"), file).unwrap();
        }
        println!("disegnata in {:.1} s", t.elapsed().as_secs_f32());
    }

    /// Da dentro si vede il cielo solo dalla bocca, dagli sfiati e dallo squarcio.
    #[test]
    fn creatura_senza_falle() {
        for seed in [SEED, 8] {
            let c = cast(seed);
            let (p, v) = (&c.plan, &c.body);
            let mut bad: Vec<Vec3> = vec![];
            let line = p.guts.iter().filter(|g| g.kind != Duct::Gash).flat_map(|g| g.line.iter().copied());
            let mid = p.halls.iter().flat_map(|h| (0..5).map(|k| h.at + vec3((k as f32 * 1.3).cos(), 0.0, (k as f32 * 1.3).sin()) * h.r * 0.55));
            for p0 in line.chain(mid).filter(|p| p.z > -86.0) {
                let o = (p0 + Vec3::Y * 3.0) * SIZE;
                for k in 0..500 {
                    let y = 1.0 - 2.0 * (k as f32 + 0.5) / 500.0;
                    let a = k as f32 * 2.4;
                    let d = vec3(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt());
                    if v.dist(o) < 0.0 || v.raycast(o, d, 400.0).is_some() {
                        continue;
                    }
                    let q = (0..400).map(|t| (o + d * t as f32) / SIZE).find(|q| hide(*q) > 0.0).unwrap_or(p0);
                    let door = q.z < -80.0
                        || q.distance(p.gates[1]) < 18.0
                        || p.vents.iter().any(|v| vec2(q.x - v.1.x, q.z - v.1.z).length() < 13.0 && q.y > 42.0);
                    if !door {
                        bad.push(q);
                    }
                }
            }
            for q in bad.iter().step_by((bad.len() / 12).max(1)) {
                println!("seme {seed}, falla a {q:.0}");
            }
            assert!(bad.len() < 4, "{} raggi escono", bad.len());
        }
    }

    /// Chi sta sulla schiena o nello stomaco resta dov'è mentre lei cammina e gira.
    #[test]
    fn creatura_porta_chi_ha_a_bordo() {
        let mut w = World::new(1);
        w.clear();
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3), SEED);
        // senza gole: chi spinge farebbe sembrare che scivoli
        w.nests.clear();
        let c = cast(SEED);
        let [a, b] = [Organ::Stomach, Organ::Lung].map(|o| hall(&c.plan, o).at + vec3(2.0, 2.0, 1.0));
        for spot in [vec3(12.0, 70.0, 50.0), a, b] {
            let local = |w: &World| {
                let h = w.soil.hulk.as_ref().unwrap();
                h.parts[0].pose.inverse_transform_point(w.players[0].pos)
            };
            let at = w.soil.on(w.soil.hulk.as_ref().unwrap().point(spot.x, spot.y, spot.z));
            (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (at, at, Vec3::ZERO);
            w.spawn_flea(at + Vec3::X, 0.0, crate::sim::Mode::Dummy);
            let n = w.fleas.len() - 1;
            (0..60).for_each(|_| w.step(&[Default::default()]));
            let (a, p0) = (local(&w), w.players[0].pos);
            let t = std::time::Instant::now();
            (0..1200).for_each(|_| w.step(&[Default::default()]));
            let (b, p1) = (local(&w), w.players[0].pos);
            let flea = w.soil.hulk.as_ref().unwrap().parts[0].pose.inverse_transform_point(w.fleas[n].pos);
            println!(
                "{spot}: nel mondo {:.1} m, sul corpo {:.2} m, pulce a {:.1} m, {:.2} ms a passo",
                p0.distance(p1),
                a.distance(b),
                flea.distance(b),
                t.elapsed().as_secs_f32() / 1.2
            );
            assert!(p0.distance(p1) > 12.0, "non cammina");
            assert!(a.distance(b) < 0.8, "scivola: da {a} a {b}");
            assert!(flea.distance(b) < 4.0);
        }
    }

    /// La carne cede alle armi normali, le placche no nemmeno agli scoppi.
    #[test]
    fn creatura_si_scava_ma_non_le_placche() {
        let mut w = World::new(1);
        w.clear();
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3), SEED);
        let h = w.soil.hulk.as_ref().unwrap();
        // verso una parete di carne, non una costola
        let o = hall(h.plan(), Organ::Womb).at + Vec3::Y * 4.0;
        let o = h.point(o.x, o.y, o.z);
        let d = (0..64)
            .map(|k| Quat::from_rotation_y(k as f32 * 0.1) * vec3(1.0, 0.1, 0.0).normalize())
            .find(|d| {
                let soft = |e: Vec3| {
                    h.raycast(o + e, *d, 200.0)
                        .is_some_and(|t| ![mat::BONE, mat::PLATE].contains(&h.touched(o + e + *d * t.0).unwrap_or(mat::BONE)))
                };
                [Vec3::ZERO, Vec3::Y * 1.5, Vec3::NEG_Y * 1.5, d.cross(Vec3::Y) * 1.5, d.cross(Vec3::NEG_Y) * 1.5].into_iter().all(soft)
            })
            .expect("nessuna parete di carne");
        let mut out = Out::default();
        let deep = |w: &World| w.soil.hulk.as_ref().unwrap().raycast(o, d, 200.0).map(|t| t.0);
        let was = deep(&w).unwrap();
        for _ in 0..60 {
            let Some(t) = deep(&w) else { break };
            w.gore_hulk(o + d * t, d, &crate::sim::BURST, &mut out);
        }
        let now = deep(&w).unwrap();
        println!("materia {:?}", w.soil.hulk.as_ref().unwrap().touched(o + d * now));
        println!("sessanta colpi di Caldaia: {:.1} m di carne", now - was);
        assert!(now - was > 2.0 && now - was < 14.0);
        w.gore_hulk(o + d * now, d, &crate::sim::BLAST, &mut out);
        println!("uno scoppio: {:.1} m", deep(&w).unwrap_or(99.0) - now);
        let plates = w.soil.hulk.as_ref().unwrap().parts[0].vol.count(mat::PLATE);
        for k in 0..40 {
            let at = w.soil.hulk.as_ref().unwrap().core() + Quat::from_rotation_y(k as f32) * vec3(21.0, 3.0, 0.0);
            w.gore_hulk(at, Vec3::ZERO, &crate::sim::BLAST, &mut out);
        }
        assert_eq!(plates, w.soil.hulk.as_ref().unwrap().parts[0].vol.count(mat::PLATE));
    }

    /// In piedi nel mezzo di una sala.
    fn room(w: &World, o: Organ) -> Vec3 {
        let h = w.soil.hulk.as_ref().unwrap();
        let a = hall(h.plan(), o).at;
        w.soil.on(h.point(a.x, a.y + 1.5, a.z))
    }
    fn shoot_heart(w: &mut World) {
        let h = w.soil.hulk.as_ref().unwrap();
        let c = h.core();
        let d = vec3(1.0, 0.1, 0.0).normalize();
        let t = h.raycast(c - d * 7.0, d, 20.0).map_or(7.0, |t| t.0);
        w.gore_hulk(c - d * (7.0 - t), d, &crate::sim::BURST, &mut Out::default());
    }

    /// Il nucleo cede: le gole si spengono e lei si accascia senza schiacciare chi ha dentro.
    #[test]
    fn creatura_muore() {
        let mut w = World::new(1);
        w.clear();
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3), SEED);
        let at = room(&w, Organ::Womb);
        (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (at, at, Vec3::ZERO);
        w.step(&[Default::default()]);
        let mut shots = 0;
        while !w.hunted().unwrap() && shots < 1000 {
            shoot_heart(&mut w);
            shots += 1;
        }
        println!("{shots} colpi di Caldaia nel nucleo");
        assert!(w.hunted().unwrap() && (200..500).contains(&shots));
        let high = w.soil.hulk.as_ref().unwrap().pos.y;
        let mut most = 0.0f32;
        for k in 0..600 {
            w.players[0].hp = 100.0;
            let t = std::time::Instant::now();
            w.step(&[Default::default()]);
            most = most.max(t.elapsed().as_secs_f32() * 1e3);
            if k % 60 == 0 {
                println!("{k}: peggiore {most:.1} ms");
            }
            w.ev.clear();
        }
        let h = w.soil.hulk.as_ref().unwrap();
        println!("scende di {:.1} m", high - h.pos.y);
        assert!(high - h.pos.y > 6.0 && w.soil.aboard(w.players[0].pos));
        assert!(w.nests.iter().filter(|n| n.aboard.is_some()).all(|n| n.alive() == 0));
    }

    /// Lungo tutto il giro la terra le resta sotto il ventre: nessun colle entra nelle sale.
    #[test]
    fn creatura_strada_libera() {
        for (seed, biome) in [(3, Biome::Fields), (4, Biome::Wood), (6, Biome::Town)] {
            let zone = crate::sim::shift::Zone::hunt(seed, biome);
            let mut soil = crate::sim::soil::Soil::default();
            zone.shape(&mut soil);
            let ground = |p: Vec2| soil.earth(vec3(p.x, 0.0, p.y));
            let (mut most, mut head) = (0.0f32, 0.0f32);
            for k in 0..180 {
                let out = Vec2::from_angle(k as f32 * TAU / 180.0);
                let (at, on) = (out * 230.0, out.perp());
                let under = |x: f32, z: f32| ground(at + out * x + on * z);
                let mean = (0..15).map(|k| under((k % 3) as f32 * 34.0 - 34.0, (k / 3) as f32 * 34.0 - 68.0)).sum::<f32>() / 15.0;
                for (x, z) in (-14..=14).flat_map(|z| (-3..=3).map(move |x| (x as f32 * 8.0, z as f32 * 8.0))) {
                    most = most.max(under(x, z) - mean);
                }
                // la bocca sfiora terra: se il colle è alto lì davanti non si entra più
                for z in 15..=20 {
                    head = head.max(under(0.0, z as f32 * 8.0) - mean).max(under(0.0, z as f32 * -8.0) - mean);
                }
            }
            println!("{biome:?} {seed}: la terra sale al più di {most:.1} m sotto il ventre e {head:.1} davanti alla bocca");
            // i pavimenti delle sale stanno a 16 m
            assert!(most < 10.0 && head < 7.0);
        }
    }

    /// Nella zona vera: cammina, sfonda ciò che incontra, e le gole si svegliano a chi entra.
    #[test]
    fn creatura_turno() {
        let t = std::time::Instant::now();
        let mut w = World::shift(crate::sim::shift::Zone::hunt(3, crate::sim::scape::Biome::Fields), 1, &Default::default()).unwrap();
        println!("zona pronta in {:.1} s", t.elapsed().as_secs_f32());
        let far = w.soil.hulk.as_ref().unwrap().pos.distance(w.players[0].pos);
        println!("parte a {far:.0} m da chi atterra");
        let run = |w: &mut World, n: usize| {
            let (mut all, mut most) = (0.0, 0.0f32);
            for _ in 0..n {
                w.players[0].hp = 100.0;
                let t = std::time::Instant::now();
                w.step(&[Default::default()]);
                let ms = t.elapsed().as_secs_f32() * 1e3;
                (all, most) = (all + ms, most.max(ms));
                w.ev.clear();
            }
            println!("  {:.2} ms a passo, peggiore {most:.1}; {} nemici, {} strutture", all / n as f32, w.foes_alive(), w.props.len());
            println!("    scorticati {}, pulci {}, altri {}, a bordo {}", w.pack.len(), w.fleas.len(), w.foes_alive() - w.pack.len() - w.fleas.len(), w.fleas.iter().map(|f| f.pos).chain(w.pack.iter().map(|f| f.pos)).filter(|p| w.soil.aboard(*p)).count());
        };
        run(&mut w, 1200);
        let at = room(&w, Organ::Womb);
        (w.players[0].pos, w.players[0].prev, w.players[0].vel, w.players[0].drop) = (at, at, Vec3::ZERO, false);
        run(&mut w, 1200);
        assert!(!w.hunted().unwrap() && w.foes_alive() > 5 && w.soil.aboard(w.players[0].pos));
        while !w.hunted().unwrap() {
            shoot_heart(&mut w);
        }
        (0..8).for_each(|_| run(&mut w, 60));
    }

    /// Chi nasce in una sala trova la strada per un'altra, e chi è a terra trova la bocca.
    #[test]
    fn creatura_nemici_trovano_la_strada() {
        for (name, a, b, most) in [
            ("covata, stomaco", Some(Organ::Womb), Organ::Stomach, 75.0),
            ("stomaco, nucleo", Some(Organ::Stomach), Organ::Heart, 95.0),
            ("bocca, covata", None, Organ::Womb, 110.0),
        ] {
            let mut w = World::new(1);
            w.clear();
            w.rouse_hulk(ring(0.0, 1.0, 200.0, 3), SEED);
            w.nests.clear();
            let p = room(&w, b);
            (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (p, p, Vec3::ZERO);
            for k in 0..4 {
                let p = a.map_or_else(|| w.soil.on(w.soil.hulk.as_ref().unwrap().point(-6.0, 1.0, -172.0)), |a| room(&w, a));
                let p = p + Vec3::X * (k as f32 - 1.5) * 1.25;
                w.spawn_flea(p, 0.0, crate::sim::Mode::Fight);
                if k < 2 {
                    w.spawn_flayed(p + Vec3::Z * 3.0, 0.0, crate::sim::Mode::Fight);
                }
            }
            let mut came: Option<f32> = None;
            let mut deep = 0;
            let t = std::time::Instant::now();
            for i in 0..(most * 60.0) as usize {
                w.rouse();
                w.players[0].hp = 100.0;
                w.step(&[Default::default()]);
                let me = w.players[0].pos;
                let all: Vec<Vec3> = w.fleas.iter().map(|f| f.pos).chain(w.pack.iter().map(|f| f.pos)).collect();
                let near = all.iter().filter(|p| p.distance(me) < 9.0).count();
                if i % 600 == 0 {
                    let h = w.soil.hulk.as_ref().unwrap();
                    let l: Vec<_> = all.iter().map(|p| (h.local(*p) / SIZE).as_ivec3().to_string()).collect();
                    println!("  {:3} s, chi gioca {}: {} vicini di {}; {}", i / 60, (h.local(me) / SIZE).as_ivec3(), near, all.len(), l.join(" "));
                }
                // nessuno resta sepolto nella carne, né ci passa attraverso
                let h = w.soil.hulk.as_ref().unwrap();
                deep = if w.pack.iter().any(|f| h.sunk(f.pos).is_some()) { deep + 1 } else { 0 };
                assert!(deep < 60, "{name}: uno scorticato sepolto nella carne da un secondo");
                if near >= 4 {
                    came = Some(i as f32 / 60.0);
                    break;
                }
            }
            println!("{name}: arrivano in {came:?} s, {:.2} ms a passo", t.elapsed().as_secs_f32() * 1e3 / (came.unwrap_or(most) * 60.0));
            assert!(came.is_some(), "{name}: persi per strada");
        }
    }

    /// Dal muso al nucleo si arriva camminando, senza scavare.
    #[test]
    fn creatura_si_attraversa() {
        let one = std::env::var("SEME").ok().and_then(|s| s.parse().ok());
        for seed in one.map_or(vec![SEED, 8, 11, 20], |s| vec![s]) {
            crossing(seed);
        }
    }
    fn crossing(seed: u32) {
        let h = Hulk::new(vec![Vec2::ZERO, vec2(0.0, -900.0)], seed, |_| 0.0);
        let v = &h.parts[0].vol;
        let stand = |p: Vec3| {
            let t = v.raycast(p + Vec3::Y * KNEE, Vec3::NEG_Y, 3.0)?;
            let y = p.y + KNEE - t;
            let clear = (0..4).all(|k| v.dist(vec3(p.x, y + 0.7 + 0.45 * k as f32, p.z)) > 0.35);
            clear.then_some(y)
        };
        let key = |p: Vec3| (p.x.round() as i32, (p.y / 2.0).round() as i32, p.z.round() as i32);
        let from = vec3(0.0, 6.0, -96.0) * SIZE;
        let start = v.raycast(from + Vec3::Y * 3.0, Vec3::NEG_Y, 20.0).map(|t| from + Vec3::Y * (3.0 - t)).unwrap();
        let (mut seen, mut todo) = (std::collections::HashSet::from([key(start)]), vec![start]);
        while let Some(p) = todo.pop() {
            for d in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                let q = p + d;
                if q.length() > 300.0 {
                    continue;
                }
                if let Some(y) = stand(q).filter(|y| (y - p.y).abs() < 0.95) {
                    let q = vec3(q.x, y, q.z);
                    if seen.insert(key(q)) {
                        todo.push(q);
                    }
                }
            }
        }
        for (k, g) in h.plan().guts.iter().enumerate().filter(|g| g.1.kind != Duct::Gash) {
            for p in g.line.windows(2).flat_map(|s| (0..5).map(move |i| s[0].lerp(s[1], i as f32 / 5.0))) {
                let c = p * SIZE;
                let n = seen.iter().filter(|k| vec3(k.0 as f32, k.1 as f32 * 2.0, k.2 as f32).distance(c) < 4.0).count();
                if n == 0 {
                    println!("seme {seed}, galleria {k} {:?}: chiusa a {p:.0?}, corpo {:.1}, suolo {:?}", g.kind, hide(p), stand(c + Vec3::Y));
                }
            }
        }
        for h in &h.plan().halls {
            let c = h.at * SIZE;
            let got = seen.iter().filter(|k| vec2(k.0 as f32 - c.x, k.2 as f32 - c.z).length() < h.r * SIZE * 0.7 && (k.1 as f32 * 2.0 - c.y).abs() < 4.0);
            let n = got.count();
            println!("seme {seed}, {}: {n} punti raggiunti", h.name);
            assert!(n > 60, "{} non si raggiunge", h.name);
        }
    }
}
