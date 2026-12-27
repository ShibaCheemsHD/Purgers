//! La Prima Bozza: la creatura enorme che cammina per la zona, con le caverne dentro.
//!
//! Non è un nemico come gli altri: è un pezzo di mondo. Ogni suo pezzo (`Part`: il corpo, e due per zampa) è un volume
//! di distanze a passo largo, con la sua posa; `Soil` la conta come terreno, quindi chi cammina, i raggi e la camera la
//! vedono senza saperlo. Chi le sta sopra o dentro viene portato con lei: vedi `World::run_hulk`.
//!
//! La carne si scava con tutto, l'osso solo coi colpi pesanti, le placche con niente di ciò che c'è ora.
use super::burrow::{Burrow, GATES};
use super::throat::{GREAT, PLAIN, SMALL};
use super::flayed::along;
use super::model::{add, blend, cap, horn};
use super::voxel::{hash3, mat};
use super::{DT, Ev, Out, Rng, Shot, Snd, Way, World, wrap};
use bevy::math::{IVec3, Mat3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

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

// ------------------------------------------------------------------------ la forma

/// Rumore liscio nello spazio, da -1 a 1.
fn fuzz(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let i = i.as_ivec3();
    let h = |x, y, z| hash3(i + IVec3::new(x, y, z), seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let low = mix(mix(h(0, 0, 0), h(1, 0, 0), f.x), mix(h(0, 1, 0), h(1, 1, 0), f.x), f.y);
    let top = mix(mix(h(0, 0, 1), h(1, 0, 1), f.x), mix(h(0, 1, 1), h(1, 1, 1), f.x), f.y);
    mix(low, top, f.z) * 2.0 - 1.0
}
/// Ellissoide con distanze quasi vere anche quando è molto allungato.
fn egg(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = p - c;
    let a = (q / r).length();
    let b = (q / (r * r)).length();
    if b < 1e-6 { -r.min_element() } else { a * (a - 1.0) / b }
}
/// Una stanza: il centro del pavimento, il raggio, l'altezza.
#[derive(Clone, Copy)]
pub struct Hall {
    pub name: &'static str,
    at: Vec3,
    r: f32,
    high: f32,
}
const fn hall(name: &'static str, x: f32, y: f32, z: f32, r: f32, high: f32) -> Hall {
    Hall { name, at: Vec3::new(x, y, z), r, high }
}
/// Le stanze, prima dell'ingrandimento. Il davanti è verso -z.
const HALLS: [Hall; 7] = [
    hall("Stomaco", 0.0, 14.0, -36.0, 19.0, 15.0),
    hall("Polmone sinistro", -25.0, 17.0, 1.0, 13.0, 15.0),
    hall("Polmone destro", 25.0, 16.0, 4.0, 13.0, 15.0),
    hall("Covata", 0.0, 13.0, 34.0, 19.0, 14.0),
    hall("Sacca anteriore", -7.0, 37.0, -18.0, 12.5, 10.0),
    hall("Sacca posteriore", 9.0, 36.5, 35.0, 12.5, 11.0),
    hall("Nucleo", 3.0, 35.0, 8.0, 11.5, 14.0),
];
/// La stanza del nucleo.
pub const CORE: usize = 6;
/// Il nucleo: centro e raggio.
const HEART: (Vec3, f32) = (Vec3::new(3.0, 41.5, 8.0), 3.6);
/// Le gallerie: i punti del pavimento, uno dopo l'altro, e mezza larghezza.
const GUTS: [(&[Vec3], f32); 9] = [
    (&[Vec3::new(0.0, -4.0, -136.0), Vec3::new(0.0, 3.0, -104.0), Vec3::new(0.0, 14.0, -52.0)], 8.0),
    (&[Vec3::new(-10.0, 14.0, -26.0), Vec3::new(-22.0, 17.0, -8.0)], 6.0),
    (&[Vec3::new(10.0, 14.0, -26.0), Vec3::new(22.0, 16.0, -5.0)], 6.0),
    (&[Vec3::new(-22.0, 17.0, 9.0), Vec3::new(-10.0, 13.0, 25.0)], 5.5),
    (&[Vec3::new(22.0, 16.0, 12.0), Vec3::new(10.0, 13.0, 25.0)], 6.0),
    // il budello che sale dalla covata alla sacca posteriore
    (
        &[
            Vec3::new(9.0, 13.0, 41.0),
            Vec3::new(14.5, 13.0, 47.0),
            Vec3::new(24.5, 18.0, 46.5),
            Vec3::new(30.5, 26.5, 32.0),
            Vec3::new(27.5, 32.5, 23.0),
            Vec3::new(20.0, 36.5, 27.0),
            Vec3::new(14.0, 36.5, 31.0),
        ],
        4.8,
    ),
    (&[Vec3::new(8.0, 36.5, 28.0), Vec3::new(6.2, 36.5, 22.8), Vec3::new(5.0, 35.0, 19.6), Vec3::new(4.0, 35.0, 13.0)], 4.4),
    // dal polmone sinistro alla sacca anteriore
    (
        &[
            Vec3::new(-29.0, 17.0, -5.0),
            Vec3::new(-31.5, 17.0, -12.0),
            Vec3::new(-35.0, 23.5, -24.0),
            Vec3::new(-27.0, 30.5, -35.0),
            Vec3::new(-17.0, 37.0, -27.0),
            Vec3::new(-11.0, 37.0, -22.0),
        ],
        4.8,
    ),
    // lo squarcio nel fianco
    (&[Vec3::new(14.0, 13.0, 32.0), Vec3::new(52.0, 12.0, 28.0)], 5.0),
];
/// Gli sfiati: dal soffitto di una sacca al dorso.
const VENTS: [(Vec3, Vec3, f32); 2] = [
    (Vec3::new(-7.0, 42.0, -18.0), Vec3::new(-11.0, 70.0, -21.0), 4.0),
    (Vec3::new(9.0, 43.0, 35.0), Vec3::new(13.0, 72.0, 40.0), 4.4),
];
/// Le anche, e dove il piede vorrebbe stare a terra, visti dal corpo. Le altre tre sono dall'altra parte.
const HIPS: [(Vec3, Vec2); 3] = [
    (Vec3::new(36.0, 27.0, -37.0), Vec2::new(58.0, -50.0)),
    (Vec3::new(41.0, 27.0, 9.0), Vec2::new(63.0, 8.0)),
    (Vec3::new(34.0, 27.0, 50.0), Vec2::new(56.0, 64.0)),
];

/// Il corpo senza pieghe né buchi.
fn hide(q: Vec3) -> f32 {
    let mut d = egg(q, vec3(0.0, 30.0, 6.0), vec3(46.0, 20.0, 66.0));
    let mut put = |e: f32, k: f32| d = blend(d, e, k);
    put(egg(q, vec3(5.0, 41.0, 18.0), vec3(33.0, 20.0, 40.0)), 8.0);
    put(egg(q, vec3(-5.0, 38.0, -30.0), vec3(31.0, 18.0, 28.0)), 8.0);
    put(egg(q, vec3(0.0, 20.0, 10.0), vec3(38.0, 13.0, 56.0)), 7.0);
    // i fianchi pendono, uno più dell'altro
    put(egg(q, vec3(30.0, 19.0, 1.0), vec3(16.0, 13.0, 25.0)), 6.0);
    put(egg(q, vec3(-31.0, 21.0, 3.0), vec3(16.0, 13.5, 27.0)), 6.0);
    put(egg(q, vec3(0.0, 28.0, 56.0), vec3(29.0, 15.0, 24.0)), 8.0);
    // il gozzo, gonfio di ciò che ha inghiottito
    put(egg(q, vec3(-2.0, 21.0, -40.0), vec3(29.0, 15.0, 27.0)), 8.0);
    put(egg(q, vec3(-31.0, 27.0, -22.0), vec3(17.0, 17.0, 24.0)), 7.0);
    // il muso, e sotto la mandibola che ara la terra
    put(cap(q, vec3(0.0, 29.0, -56.0), vec3(0.0, 17.0, -98.0), 20.0, 16.0), 9.0);
    put(cap(q, vec3(0.0, 17.0, -98.0), vec3(-1.0, 13.5, -121.0), 15.0, 8.5), 7.0);
    let s = vec3(0.74, 1.0, 1.0);
    put(cap(q * s, vec3(0.0, 4.0, -74.0), vec3(0.0, -6.0, -126.0), 13.0, 8.5), 6.0);
    // la coda, piatta sopra: striscia a terra, e ci si sale
    put(cap(q, vec3(0.0, 25.0, 66.0), vec3(7.0, 11.0, 104.0), 17.0, 11.0), 8.0);
    put(cap(q, vec3(7.0, 11.0, 104.0), vec3(19.0, -1.0, 142.0), 11.0, 5.5), 6.0);
    put(cap(q, vec3(19.0, -1.0, 142.0), vec3(33.0, -6.0, 170.0), 5.5, 2.5), 4.0);
    for (h, _) in HIPS {
        for e in [-1.0, 1.0] {
            put(q.distance(vec3(h.x * e, h.y, h.z)) - 13.0, 8.0);
        }
    }
    d
}
/// La cresta: quota del dorso lungo l'asse.
fn crest(z: f32) -> f32 {
    let mut y = 70.0;
    while y > 0.0 && hide(vec3(0.0, y, z)) > 0.0 {
        y -= 0.5;
    }
    y
}
/// Tutto ciò che è vuoto dentro: distanza dalle pareti senza contare il pavimento, distanza vera, e la costola più
/// vicina (quanto se ne è lontani lungo la parete).
fn caves(q: Vec3) -> (f32, f32, f32) {
    let (mut wall, mut hole, mut rib) = (f32::MAX, f32::MAX, 9.0f32);
    let bump = 0.45 * fuzz(q / 3.1, 5) + 0.9 * fuzz(q / 8.0, 6);
    let mut put = |w: f32, floor: f32, r: f32| {
        // il pavimento taglia la stanza con uno spigolo tondo, così le pareti ci scendono dentro
        let h = -blend(-w, -(floor + 0.35 * bump - q.y), 1.6);
        if w < wall {
            rib = r;
        }
        wall = blend(wall, w, 2.0);
        hole = blend(hole, h, 1.2);
    };
    for (k, h) in HALLS.iter().enumerate() {
        let c = h.at + Vec3::Y * h.high * 0.28;
        let w = egg(q, c, vec3(h.r, h.high * 0.72, h.r)) + bump;
        if w > 12.0 {
            put(w, h.at.y, 9.0);
            continue;
        }
        // costole che salgono lungo la parete e si chiudono in alto
        let a = (q.x - c.x).atan2(q.z - c.z);
        let n = if k == 0 { 14.0 } else { 10.0 };
        let off = ((a * n / TAU + 0.35 * fuzz(q / 6.0, 8)).fract() + 1.0).fract() - 0.5;
        let round = vec2(q.x - c.x, q.z - c.z).length();
        put(w, h.at.y, if round > 2.5 { off.abs() * TAU / n * round } else { 9.0 });
    }
    for (k, (line, r)) in GUTS.iter().enumerate() {
        // il tratto più vicino visto dall'alto: il pavimento segue quello, senza gradini alle svolte
        let (mut long, mut best) = (0.0, (f32::MAX, Vec3::ZERO, 0.0));
        for s in line.windows(2) {
            let d = s[1] - s[0];
            let flat = vec2(d.x, d.z);
            let t = (vec2(q.x - s[0].x, q.z - s[0].z).dot(flat) / flat.length_squared()).clamp(0.0, 1.0);
            let f = s[0] + d * t;
            let far = vec2(q.x - f.x, q.z - f.z).length() + 0.3 * (q.y - f.y).abs();
            if far < best.0 {
                best = (far, f, long + t * d.length());
            }
            long += d.length();
        }
        let (_, f, long) = best;
        // la gola si allarga verso la bocca
        let r = if k == 0 { r + 3.5 * (((-q.z) - 96.0) / 26.0).clamp(0.0, 1.0) } else { *r };
        let o = q - f;
        let side = vec2(o.x, o.z).length() * if k == 0 { 0.82 } else { 1.0 };
        let w = side.hypot((o.y - r * 0.45) * 1.05) - r + bump * 0.8;
        let bare = k == 8 || k == 0 && q.z < -100.0;
        put(w, f.y, if bare { 9.0 } else { (((long / 5.2).fract() - 0.5) * 5.2).abs() });
    }
    for (a, b, r) in VENTS {
        let w = cap(q, a, b, r, r * 1.25) + bump * 0.7;
        put(w, -99.0, 9.0);
    }
    (wall, hole, rib)
}
/// Le placche di osso duro: distanza. Quasi tutto il nucleo ci sta chiuso dentro.
fn plates(q: Vec3) -> f32 {
    let c = HEART.0 - Vec3::Y * 1.0;
    let o = q - c;
    let mut d = f32::MAX;
    if o.length() < 34.0 {
        // spicchi che si accavallano, con fessure troppo strette per passarci
        let (r, a) = (o.length(), o.x.atan2(o.z));
        let tall = (o.y / r.max(0.1)).clamp(-1.0, 1.0).asin();
        let row = ((tall / 0.62).round()).clamp(-2.0, 2.0);
        let n = [7.0, 6.0, 1.0][row.abs() as usize];
        let u = ((a * n / TAU + row * 0.37).fract() + 1.5).fract() - 0.5;
        let edge = (0.5 - u.abs()) * TAU / n * r * tall.cos().max(0.15);
        let step = 0.9 * u;
        let shell = (r - 17.6 - step).abs() - 1.7;
        d = shell.max(0.45 - if n > 1.0 { edge } else { 9.0 });
    }
    // il piastrone sotto il ventre, a file sfalsate
    let row = ((q.z - 8.0) / 15.0).round();
    let z = q.z - 8.0 - row * 15.0;
    if row.abs() <= 3.0 && q.x.abs() < 60.0 {
        for e in [-1.0f32, 1.0] {
            let wide = 13.5 - 1.4 * row.abs();
            let o = vec3(q.x - e * (wide - 0.4) - 1.4 * (row * 1.9).sin(), q.y - 9.0 - 0.05 * row * row * 6.0, z);
            // si rialza verso il fianco
            let y = o.y - 0.016 * q.x * q.x * 0.6 + 0.9;
            let b = vec2(o.x.abs() - wide + 0.7, o.z.abs() - 6.8);
            let flat = b.max(Vec2::ZERO).length() + b.max_element().min(0.0);
            d = d.min(flat.max(y.abs() - 1.5));
        }
    }
    d
}
/// Il corpo intero, già ingrandito.
fn body(p: Vec3) -> (u8, f32) {
    let q = p / SIZE;
    let smooth = hide(q);
    if smooth > 26.0 {
        return (mat::AIR, smooth * SIZE * 0.8);
    }
    // fuori: pieghe larghe, e fasci di muscolo che corrono verso la coda
    let mut d = smooth;
    let mut m = mat::MUSCLE;
    if smooth.abs() < 9.0 {
        let fold = 1.5 * fuzz(q / 11.0, 1) + 0.7 * fuzz(q / 4.3, 2);
        let s = (q.y * 0.42 + 2.4 * fuzz(q / 17.0, 3) + q.x.abs() * 0.10) * 1.35;
        let cord = (s * PI).sin().abs().sqrt();
        d += fold + 0.9 * (0.6 - cord);
        if cord < 0.42 && fuzz(q / 6.0, 4) > -0.1 {
            m = mat::SINEW;
        }
    }
    let mut out = (m, d);
    let near = (3.0 - smooth.abs() / 3.0).clamp(0.0, 1.0);
    if near > 0.0 {
        // la gabbia che sfonda la pelle: costole storte, qualcuna spezzata, mai due uguali
        for k in 0..13 {
            let h = |s| hash3(IVec3::new(k, 7, 0), s);
            let z = -44.0 + 8.6 * k as f32 + 2.0 * h(1);
            for e in [-1.0f32, 1.0] {
                if q.x * e < -1.0 {
                    continue;
                }
                let low = 15.0 + 15.0 * hash3(IVec3::new(k, e as i32, 3), 2);
                if q.y < low - 3.0 {
                    continue;
                }
                let lean = (q.y - 34.0) * 0.16 + 1.8 * (q.y * 0.09 + k as f32).sin();
                let fat = 1.75 * (0.55 + 0.45 * ((q.y - low) / 14.0).clamp(0.0, 1.0));
                let up = -0.9 + 1.7 * fuzz(vec3(q.y / 9.0, k as f32, e), 12);
                let r = vec2(q.z - z - lean, d.min(smooth) + up).length() - fat;
                out = add(out, mat::BONE, r.max(low - q.y));
            }
        }
        // le spine della schiena, a gruppi, piegate all'indietro
        for k in 0..15 {
            let h = |s| hash3(IVec3::new(k, 9, 0), s);
            let z = -52.0 + 8.0 * k as f32 + 3.0 * h(1);
            let x = 9.0 * (h(2) - 0.5) + if k % 2 == 0 { 3.0 } else { -3.0 };
            if (q.z - z).abs() > 22.0 || (q.x - x).abs() > 18.0 {
                continue;
            }
            let tall = (6.0 + 13.0 * h(3) * h(3)) * if k % 5 == 2 { 1.35 } else { 1.0 };
            let foot = vec3(x, crests()[k as usize] - 3.0, z);
            let lean = vec3(5.0 * (h(4) - 0.5), 0.0, tall * (0.25 + 0.35 * h(5)));
            let e = horn(q, foot, foot + vec3(0.0, tall * 0.7, tall * 0.08), foot + lean + Vec3::Y * (tall + 3.0), 1.5 + 0.10 * tall);
            out = add(out, mat::BONE, e);
        }
        // sulla coda le spine stanno ai lati: in mezzo resta la strada
        for k in 0..18 {
            let t = (k / 2) as f32 / 8.0;
            let e = if k % 2 == 0 { -1.0 } else { 1.0 };
            let mid = vec3(2.0, 24.0, 74.0).lerp(vec3(9.0, 8.0, 111.0), (t * 2.0).min(1.0)).lerp(vec3(26.0, -5.0, 156.0), (t * 2.0 - 1.0).max(0.0));
            let wide = 15.0 - 11.0 * t;
            let foot = mid + vec3(e * wide * 0.85, wide * 0.35, 0.0);
            let tall = 9.0 - 5.0 * t;
            out = add(out, mat::BONE, horn(q, foot, foot + vec3(e * tall * 0.3, tall * 0.6, 0.0), foot + vec3(e * tall * 0.35, tall, tall * 0.4), 1.6 - 0.9 * t));
        }
        // lo sperone d'osso sul muso
        if q.z < -84.0 {
            let e = horn(q, vec3(0.0, 24.0, -108.0), vec3(0.0, 34.0, -118.0), vec3(0.0, 46.0, -119.0), 4.4);
            out = add(out, mat::BONE, e);
            for e in [-1.0, 1.0] {
                let h = horn(q, vec3(e * 11.0, 24.0, -98.0), vec3(e * 24.0, 30.0, -104.0), vec3(e * 27.0, 41.0, -114.0), 3.0);
                out = add(out, mat::BONE, h);
            }
        }
    }
    let hard = plates(q);
    // il vuoto dentro
    let (wall, hole, rib) = caves(q);
    if out.1 > -hole {
    } else {
        out.1 = -hole;
    }
    if hole.abs() < 5.0 && out.1 < 4.0 {
        // dentro la carne cambia colore, le vene corrono sulle pareti, e a terra ristagna il marcio
        if hole > -0.5 && hole < 3.5 && smooth < 0.5 {
            let vein = (fuzz(q / 5.0, 21).abs() * 5.0).min(fuzz(q / 7.5 + 9.0, 22).abs() * 7.5);
            out.0 = if vein < 0.30 {
                mat::VEIN
            } else if wall < -1.2 {
                if fuzz(q / 4.0, 23) > 0.25 { mat::MAW } else { mat::FILTH }
            } else if fuzz(q / 3.0, 24) > 0.35 {
                mat::SINEW
            } else {
                mat::FLESH
            };
        }
        // cartilagini
        let r = rib.hypot(wall + 0.15) - 0.75;
        out = add(out, mat::BONE, r);
    } else if smooth < -3.0 && out.0 != mat::AIR {
        out.0 = mat::FLESH;
    }
    // la placca si scava insieme alle caverne, ma niente la copre
    let hard = hard.max(-hole - 0.4);
    if hard < 0.0 {
        out.0 = mat::PLATE;
    }
    out.1 = out.1.min(hard);
    // colonne di carne nelle sale grandi
    for (k, n) in [(0usize, 3), (3, 4)] {
        let h = &HALLS[k];
        if vec2(q.x - h.at.x, q.z - h.at.z).length() > h.r + 2.0 || q.y < h.at.y - 2.0 || q.y > h.at.y + h.high + 3.0 {
            continue;
        }
        for i in 0..n {
            let a = i as f32 * TAU / n as f32 + 0.7 + k as f32;
            let c = vec2(h.at.x + a.cos() * h.r * 0.52, h.at.z + a.sin() * h.r * 0.52);
            let u = ((q.y - h.at.y) / h.high).clamp(0.0, 1.0);
            let sway = vec2((u * 4.0 + a).sin(), (u * 3.0 - a).cos()) * 1.1;
            let r = 1.15 + 2.2 * (u * 2.0 - 1.0).powi(4) + 0.25 * fuzz(q / 1.7, 30);
            let e = (vec2(q.x, q.z) - c - sway).length() - r;
            if e < out.1 {
                out.0 = if fuzz(q / 2.0, 31) > 0.2 { mat::SINEW } else { mat::FLESH };
            }
            out.1 = blend(out.1, e, 1.4);
        }
    }
    // i denti: di sopra e di sotto, storti, con in mezzo di che passare
    if q.z < -88.0 {
        for k in 0..26 {
            let h = |s| hash3(IVec3::new(k, 13, 0), s);
            let up = k % 2 == 0;
            let a = (k / 2) as f32 / 12.0 * 2.0 - 1.0;
            let x = a * 13.0;
            let z = -119.0 + 15.0 * a * a + 3.0 * h(1);
            let tall = (if up { 6.5 } else { 4.2 }) * (0.65 + 0.7 * h(2));
            let (foot, d) = if up { (vec3(x, 12.5 - 3.4 * a * a, z), -1.0) } else { (vec3(x * 1.06, -1.0 + 1.6 * a * a, z - 3.0), 1.0) };
            let e = horn(q, foot - Vec3::Y * d * 2.0, foot + vec3(0.0, d * tall * 0.6, -0.8), foot + vec3(a * -1.2, d * tall, 0.8), 1.35);
            out = add(out, mat::BONE, e);
        }
    }
    // il nucleo, appeso in mezzo alla sua stanza
    let o = q - HEART.0;
    if o.length() < 16.0 {
        let lobes = (0..5).map(|k| {
            let a = k as f32 * 2.4;
            (o - vec3(a.cos() * 1.9, 1.5 * (k as f32 * 1.7).sin(), a.sin() * 1.9)).length() - HEART.1 * (0.62 + 0.10 * (k % 3) as f32)
        });
        let e = lobes.fold(o.length() - HEART.1 * 0.8, |a, b| blend(a, b, 0.8));
        for k in 0..7 {
            let a = k as f32 * TAU / 7.0 + 0.3;
            let y = if k % 2 == 0 { 7.5 } else { -5.5 };
            let far = HEART.0 + vec3(a.cos() * 11.5, y, a.sin() * 11.5);
            let c = cap(q, HEART.0, far, 0.9, 1.3) + 0.2 * fuzz(q / 0.9, 33);
            out = add(out, if k % 3 == 0 { mat::SINEW } else { mat::VEIN }, c);
        }
        out = add(out, mat::HEART, e);
    }
    // sotto la pelle le distanze vere sono un po' più corte di queste
    (out.0, out.1 * SIZE * 0.9)
}
/// Le quote della cresta alle spine: cercarle costa, e servono a ogni punto.
fn crests() -> &'static [f32; 15] {
    static DONE: OnceLock<[f32; 15]> = OnceLock::new();
    DONE.get_or_init(|| {
        std::array::from_fn(|k| crest(-52.0 + 8.0 * k as f32 + 3.0 * hash3(IVec3::new(k as i32, 9, 0), 1)))
    })
}

/// Lunghezza di coscia e stinco, in metri.
const THIGH: f32 = 31.0;
const SHIN: f32 = 53.0;
/// La coscia: scende lungo -y dall'anca al ginocchio.
fn thigh(p: Vec3) -> (u8, f32) {
    let u = (-p.y / THIGH).clamp(0.0, 1.0);
    let fold = 0.9 * fuzz(p / 7.0, 41) + 0.4 * fuzz(p / 3.0, 42);
    let a = p.x.atan2(p.z);
    let cord = ((a * 4.0 + 1.6 * fuzz(p / 9.0, 43)).sin()).abs().sqrt();
    let r = 10.5 - 3.0 * u + 1.8 * (u * PI).sin();
    let d = cap(p, Vec3::ZERO, Vec3::NEG_Y * THIGH, 0.0, 0.0) - r + fold + 0.9 * (0.6 - cord);
    let mut out = (if cord < 0.45 { mat::SINEW } else { mat::MUSCLE }, d);
    // la rotula, larga abbastanza da starci in piedi
    let knee = egg(p, vec3(1.0, -THIGH, 0.0), vec3(8.5, 8.0, 8.0)) + 0.5 * fuzz(p / 3.5, 44);
    out = add(out, mat::BONE, knee);
    for k in 0..4 {
        let h = |s| hash3(IVec3::new(k, 15, 0), s);
        let y = -7.0 - 5.5 * k as f32;
        let foot = vec3(6.0, y, 5.0 * (h(1) - 0.5));
        out = add(out, mat::BONE, horn(p, foot, foot + vec3(5.0, -1.0, 0.0), foot + vec3(8.0 + 3.0 * h(2), 3.0, 0.0), 1.9));
    }
    (out.0, out.1 * 0.9)
}
/// Lo stinco: una lama d'osso fasciata di carne, con mensole per arrampicarsi, e il piede.
fn shin(p: Vec3) -> (u8, f32) {
    let u = (-p.y / SHIN).clamp(0.0, 1.0);
    let q = p - vec3(3.0 * (u * PI).sin(), 0.0, 0.0);
    let blade = cap(q * vec3(0.72, 1.0, 1.0), Vec3::ZERO, Vec3::NEG_Y * SHIN, 5.2, 3.0) + 0.35 * fuzz(p / 2.6, 51);
    let a = q.x.atan2(q.z);
    let wrap = ((a * 1.0 + q.y * 0.42 + 0.9 * fuzz(p / 5.0, 52)).sin()).abs().sqrt();
    let meat = cap(q, Vec3::ZERO, Vec3::NEG_Y * SHIN * 0.72, 7.0, 3.4) + 0.8 * fuzz(p / 6.0, 53) + 1.3 * (0.55 - wrap);
    let mut out = add((mat::BONE, blade), if wrap < 0.45 { mat::SINEW } else { mat::MUSCLE }, meat);
    // il piede: un ceppo largo con cinque unghioni
    let foot = egg(p, vec3(0.0, -SHIN + 1.5, 0.0), vec3(9.5, 6.5, 9.5)) + 0.7 * fuzz(p / 4.0, 54);
    let was = out;
    out.1 = blend(out.1, foot, 3.0);
    if foot < was.1 {
        out.0 = if fuzz(p / 3.0, 55) > 0.3 { mat::SINEW } else { mat::MUSCLE };
    }
    for k in 0..5 {
        let a = k as f32 * TAU / 5.0 + 0.4;
        let w = vec3(a.cos(), 0.0, a.sin());
        let o = vec3(0.0, -SHIN + 1.0, 0.0);
        out = add(out, mat::BONE, horn(p, o + w * 6.5 + Vec3::Y * 2.0, o + w * 13.0 + Vec3::Y * 2.5, o + w * 15.5 - Vec3::Y * 4.0, 2.5));
    }
    // una scala a chiocciola di speroni: da uno al prossimo si arriva con un salto e un battito d'ali
    for k in 0..15 {
        let a = k as f32 * 1.05;
        let y = -SHIN + 6.5 + 3.0 * k as f32;
        let w = vec3(a.cos(), 0.0, a.sin());
        let c = vec3(3.0 * ((-y / SHIN).clamp(0.0, 1.0) * PI).sin(), y, 0.0);
        let o = p - c;
        let l = o.dot(w);
        // sopra sono piatti
        let side = vec2(o.dot(w.cross(Vec3::Y)), (o.y + 0.5).min(0.0) * 1.2 + (o.y - 0.1).max(0.0) * 2.5).length();
        let e = (side - 1.9 + 0.12 * (l - 4.0).max(0.0)).max(l - 9.0).max(-l);
        out = add(out, mat::BONE, e * 0.8);
    }
    (out.0, out.1 * 0.85)
}

struct Cast {
    body: Volume,
    thigh: Volume,
    shin: Volume,
    /// Cubetti di nucleo da intero.
    heart: usize,
}
fn cast() -> &'static Cast {
    static DONE: OnceLock<Cast> = OnceLock::new();
    DONE.get_or_init(|| {
        let v = |x: f32, y: f32, z: f32| vec3(x, y, z) * SIZE;
        let body = Volume::sculpt(v(-64.0, -18.0, -140.0), v(64.0, 86.0, 178.0), body, |p| hide(p / SIZE) * SIZE);
        let thigh = Volume::sculpt(vec3(-17.0, -THIGH - 11.0, -16.0), vec3(24.0, 14.0, 16.0), thigh, |p| thigh(p).1);
        let shin = Volume::sculpt(vec3(-18.0, -SHIN - 7.0, -18.0), vec3(18.0, 9.0, 18.0), shin, |p| shin(p).1);
        let heart = body.count(mat::HEART);
        Cast { body, thigh, shin, heart }
    })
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
pub fn warm() {
    cast();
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
const LIFT: f32 = 0.26;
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
    /// La prossima casella di terra da spianare.
    rake: usize,
    /// Le strutture che le stanno addosso: si spostano con lei, e col corpo.
    pub riders: Vec<u32>,
    /// A quale struttura è arrivata cercando cosa schiacciare.
    turn: usize,
}

impl Hulk {
    /// `ground` dà la quota della terra nuda.
    pub fn new(route: Vec<Vec2>, ground: impl Fn(Vec2) -> f32) -> Hulk {
        let c = cast();
        let mut parts = vec![Part::new(c.body.clone())];
        for _ in 0..6 {
            parts.extend([Part::new(c.thigh.clone()), Part::new(c.shin.clone())]);
        }
        let legs = (0..6).map(|k| {
            let (h, f) = HIPS[k % 3];
            let e = if k < 3 { 1.0 } else { -1.0 };
            // da una parte dietro, in mezzo, davanti; l'altra sfasata di mezzo giro
            let beat = (2 - k % 3) as f32 / 3.0 + if k < 3 { 0.0 } else { 0.5 };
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
            nav: Burrow::new(&c.body),
            rake: 0,
            riders: vec![],
            turn: 0,
        };
        h.low = h.pos.y;
        for k in 0..6 {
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
        (self.parts[0].pose.transform_point(HALLS[k].at * SIZE), HALLS[k].r * SIZE)
    }
    /// Le luci dentro: dove, fin dove arrivano, quanto forti, di che colore. Verso il nucleo diventano d'ambra.
    pub fn lamps(&self) -> Vec<(Vec3, f32, f32, [f32; 3])> {
        const COLD: [f32; 3] = [0.62, 0.42, 1.0];
        const SICK: [f32; 3] = [0.75, 0.95, 0.45];
        const WARM: [f32; 3] = [1.0, 0.50, 0.20];
        // morta, resta un barlume: chi è dentro deve poter uscire
        let live = self.dying.map_or(1.0, |t| (1.0 - t / 4.0).max(0.35));
        let mut out = vec![];
        for (k, h) in HALLS.iter().enumerate() {
            let tone = [SICK, COLD, COLD, SICK, WARM, WARM, WARM][k];
            let n = if h.r > 15.0 { 3 } else { 2 };
            for i in 0..n {
                let a = (i as f32 + 0.3 * k as f32) * TAU / n as f32;
                let p = h.at + vec3(a.cos() * h.r * 0.5, h.high * 0.5, a.sin() * h.r * 0.5);
                out.push((self.point(p.x, p.y, p.z), 10.0 + h.r * 1.1, 0.17 * h.r * live, tone));
            }
        }
        for (k, (line, _)) in GUTS.iter().enumerate().filter(|g| g.0 != 8) {
            let tone = if k >= 5 { WARM } else { COLD };
            let long: f32 = line.windows(2).map(|s| s[0].distance(s[1])).sum();
            let n = (long / 15.0).ceil();
            for i in 0..n as usize {
                let mut left = (i as f32 + 0.5) * long / n;
                for s in line.windows(2) {
                    let l = s[0].distance(s[1]);
                    if left <= l {
                        let p = s[0].lerp(s[1], left / l) + Vec3::Y * 4.0;
                        out.push((self.point(p.x, p.y, p.z), 17.0, 0.8 * live, tone));
                        break;
                    }
                    left -= l;
                }
            }
        }
        // il nucleo batte
        let beat = ((self.t * 1.25).fract() * 9.0 - 1.5).abs().min(1.5) / 1.5;
        out.push((self.core(), 26.0, (2.6 - 1.4 * beat) * self.heart.max(0.1) * live, [1.0, 0.36, 0.10]));
        out
    }
    pub fn halls() -> impl Iterator<Item = &'static Hall> {
        HALLS.iter()
    }
    pub fn core(&self) -> Vec3 {
        self.parts[0].pose.transform_point(HEART.0 * SIZE)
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
                let gates = GATES.map(|g| self.point(g.x, g.y, g.z));
                let flat = |p: Vec3| p.with_y(0.0).distance(from.with_y(0.0));
                let near = gates.into_iter().min_by(|a, b| flat(*a).total_cmp(&flat(*b)))?;
                // sulla soglia si tira dritto, verso l'interno
                Some(if flat(near) > 6.0 { near } else { near.lerp(self.point(0.0, near.y, 0.0).with_y(near.y), 0.3) })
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

/// Le gole nate dentro di lei: sala, angolo, quanto lontano dal centro (1 = la parete), taglia.
const BROOD: [(usize, f32, f32, f32); 11] = [
    (0, 0.5, 0.66, PLAIN),
    (0, 2.6, 0.66, SMALL),
    (1, 3.1, 0.55, SMALL),
    (2, 0.0, 0.55, SMALL),
    (3, 0.35, 0.62, GREAT),
    (3, 2.5, 0.66, PLAIN),
    (3, 4.6, 0.66, SMALL),
    (4, 3.4, 0.50, PLAIN),
    (5, 1.4, 0.50, PLAIN),
    (6, 2.4, 0.62, SMALL),
    (6, 5.4, 0.62, SMALL),
];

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
                out.ev.push(Ev::Label("IL NUCLEO È DISTRUTTO".into()));
                // le gole vivevano di lui
                for t in self.nests.iter_mut().filter(|n| n.aboard.is_some()).flat_map(|n| &mut n.throats) {
                    t.starve(out);
                }
            }
        }
    }

    /// La creatura fa un passo, e si porta dietro tutto ciò che ha addosso.
    pub(super) fn run_hulk(&mut self, out: &mut Out) {
        let Some(mut h) = self.soil.hulk.take() else { return };
        h.update(|p| self.soil.bare(vec3(p.x, 0.0, p.y)));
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
        for f in &mut self.miracles.finds {
            if let Some(d) = ride(f.at) {
                f.at = d.transform_point(f.at);
            }
        }
        for b in &mut self.boxes {
            if let Some(d) = ride(b.at) {
                b.at = d.transform_point(b.at);
            }
        }
        let d = h.parts[0].drift();
        for id in &h.riders {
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
        let Hulk { nav, parts, .. } = &mut *h;
        nav.update(&parts[0].vol, preys, self.tick);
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
    fn breed(&mut self) {
        for (k, hall) in HALLS.iter().enumerate() {
            let h = self.soil.hulk.as_ref().unwrap();
            let throats: Vec<_> = BROOD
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
            self.nests.push(super::nest::Nest::aboard(k, at, hall.r * SIZE, throats));
        }
    }

    /// Mette al mondo la creatura, su un giro di punti.
    pub fn rouse_hulk(&mut self, route: Vec<Vec2>) {
        let soil = &self.soil;
        let h = Hulk::new(route, |p| soil.bare(vec3(p.x, 0.0, p.y)));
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
        self.breed();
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

    #[test]
    fn creatura_si_scolpisce() {
        let t = std::time::Instant::now();
        let c = cast();
        for (n, v) in [("corpo", &c.body), ("coscia", &c.thigh), ("stinco", &c.shin)] {
            let mixed = v.blocks.iter().filter(|b| matches!(b, Block::Mixed(_))).count();
            println!("{n}: blocchi {} di cui misti {mixed}, {:.0} MB", v.blocks.len(), mixed as f32 * 8192.0 / 1e6);
        }
        println!("scolpita in {:.1} s, nucleo {} nodi", t.elapsed().as_secs_f32(), c.heart);
        assert!(c.heart > 300);
    }

    /// Da dentro si vede il cielo solo dalla bocca, dagli sfiati e dallo squarcio.
    #[test]
    fn creatura_senza_falle() {
        let v = &cast().body;
        let mut bad: Vec<Vec3> = vec![];
        let line = GUTS.iter().take(8).flat_map(|g| g.0.windows(2).flat_map(|s| (0..6).map(|i| s[0].lerp(s[1], i as f32 / 6.0))));
        let mid = HALLS.iter().flat_map(|h| (0..5).map(|k| h.at + vec3((k as f32 * 1.3).cos(), 0.0, (k as f32 * 1.3).sin()) * h.r * 0.55));
        for p in line.chain(mid).filter(|p| p.z > -100.0) {
            let o = (p + Vec3::Y * 3.0) * SIZE;
            for k in 0..900 {
                let y = 1.0 - 2.0 * (k as f32 + 0.5) / 900.0;
                let a = k as f32 * 2.4;
                let d = vec3(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt());
                if v.dist(o) < 0.0 || v.raycast(o, d, 400.0).is_some() {
                    continue;
                }
                let q = (0..400).map(|t| (o + d * t as f32) / SIZE).find(|q| hide(*q) > 0.0).unwrap_or(p);
                let door = q.z < -88.0
                    || q.distance(vec3(38.0, 14.0, 29.0)) < 16.0
                    || VENTS.iter().any(|v| vec2(q.x - v.1.x, q.z - v.1.z).length() < 10.0 && q.y > 45.0);
                if !door {
                    bad.push(q);
                }
            }
        }
        for q in bad.iter().step_by((bad.len() / 20).max(1)) {
            println!("falla a {q:.0}");
        }
        assert!(bad.is_empty(), "{} raggi escono", bad.len());
    }

    /// Chi sta sulla schiena o nello stomaco resta dov'è mentre lei cammina e gira.
    #[test]
    fn creatura_porta_chi_ha_a_bordo() {
        let mut w = World::new(1);
        w.clear();
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3));
        for spot in [vec3(6.0, 70.0, 60.0), vec3(4.0, 17.0, -30.0), vec3(-24.0, 19.0, 2.0)] {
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
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3));
        let h = w.soil.hulk.as_ref().unwrap();
        // verso una parete di carne, non una costola
        let o = h.point(0.0, 17.0, 34.0);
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

    #[test]
    fn creatura_sonda() {
        let mut w = World::new(1);
        w.clear();
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3));
        let p = w.soil.on(w.soil.hulk.as_ref().unwrap().point(-2.0, 36.0, 12.0));
        (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (p, p, Vec3::ZERO);
        w.step(&[Default::default()]);
        let me = w.players[0].pos;
        let h = w.soil.hulk.as_ref().unwrap();
        for (x0, y0, z0) in [(15, 13, 44), (19, 36, 23), (27, 31, 24)] {
            for z in (z0 - 5..z0 + 6).rev() {
                let row: String = (x0 - 7..x0 + 8)
                    .map(|x| {
                        let p = h.point(x as f32, y0 as f32 + 1.5, z as f32);
                        let Some(y) = h.floor(p) else { return "   --  ".into() };
                        let p = p.with_y(y);
                        let hit = h.probe(p, 0.55, 0.12, 1.1).is_some();
                        let left = h.nav.left(h.local(p), Some(0)).unwrap_or(-1.0);
                        let aim = h.way(p, me, 0, |p| w.soil.bare(p)).unwrap();
                        let d = h.local(aim) - h.local(p);
                        let way = ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][((d.x.atan2(d.z) / TAU * 8.0).round() as i32).rem_euclid(8) as usize];
                        format!("{:4.1}{}{:3.0}{way} ", h.local(p).y / SIZE, if hit { '#' } else { ' ' }, left)
                    })
                    .collect();
                println!("{z:3} {row}");
            }
            println!();
        }
    }

    /// Il nucleo cede: le gole si spengono e lei si accascia senza schiacciare chi ha dentro.
    #[test]
    fn creatura_muore() {
        let mut w = World::new(1);
        w.clear();
        w.rouse_hulk(ring(0.0, 1.0, 200.0, 3));
        let at = w.soil.on(w.soil.hulk.as_ref().unwrap().point(0.0, 14.5, 30.0));
        (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (at, at, Vec3::ZERO);
        w.step(&[Default::default()]);
        let mut shots = 0;
        while !w.won() && shots < 1000 {
            let h = w.soil.hulk.as_ref().unwrap();
            let c = h.core();
            let d = vec3(1.0, 0.1, 0.0).normalize();
            let t = h.raycast(c - d * 7.0, d, 20.0).map_or(7.0, |t| t.0);
            w.gore_hulk(c - d * (7.0 - t), d, &crate::sim::BURST, &mut Out::default());
            shots += 1;
        }
        println!("{shots} colpi di Caldaia nel nucleo");
        assert!(w.won() && (200..500).contains(&shots));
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

    /// Nella zona vera: cammina, sfonda ciò che incontra, e le gole si svegliano a chi entra.
    #[test]
    fn creatura_turno() {
        let t = std::time::Instant::now();
        let mut w = World::shift(crate::sim::shift::Zone::roll(3), 1, &Default::default()).unwrap();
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
        };
        run(&mut w, 1200);
        let at = w.soil.on(w.soil.hulk.as_ref().unwrap().point(0.0, 14.5, 30.0));
        (w.players[0].pos, w.players[0].prev, w.players[0].vel, w.players[0].drop) = (at, at, Vec3::ZERO, false);
        run(&mut w, 1200);
        assert!(!w.won() && w.foes_alive() > 5 && w.soil.aboard(w.players[0].pos));
    }

    /// Chi nasce in una sala trova la strada per un'altra, e chi è a terra trova la bocca.
    #[test]
    fn creatura_nemici_trovano_la_strada() {
        let t = std::time::Instant::now();
        let v = &cast().body;
        println!("scolpita {:.1} s", t.elapsed().as_secs_f32());
        let t = std::time::Instant::now();
        Burrow::new(v);
        println!("strade lette in {:.0} ms", t.elapsed().as_secs_f32() * 1e3);
        for (name, a, b, most) in [
            ("covata, stomaco", vec3(0.0, 14.0, 34.0), vec3(0.0, 15.0, -36.0), 45.0),
            ("stomaco, nucleo", vec3(3.0, 15.0, -36.0), vec3(-2.0, 36.0, 12.0), 95.0),
            ("bocca, covata", vec3(-6.0, 1.0, -165.0), vec3(3.0, 14.0, 34.0), 95.0),
        ] {
            let mut w = World::new(1);
            w.clear();
            w.rouse_hulk(ring(0.0, 1.0, 200.0, 3));
            w.nests.clear();
            let at = |w: &World, p: Vec3| w.soil.on(w.soil.hulk.as_ref().unwrap().point(p.x, p.y, p.z));
            let p = at(&w, b);
            (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (p, p, Vec3::ZERO);
            for k in 0..4 {
                let p = at(&w, a + vec3(k as f32 - 1.5, 0.0, 0.0));
                w.spawn_flea(p, 0.0, crate::sim::Mode::Fight);
                if k < 2 {
                    w.spawn_flayed(p + Vec3::Z * 3.0, 0.0, crate::sim::Mode::Fight);
                }
            }
            let mut came: Option<f32> = None;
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
                    println!("  {:3} s: {} vicini di {}; {}", i / 60, near, all.len(), l.join(" "));
                }
                if name.starts_with("stomaco") && (3000..3060).contains(&i) && i % 4 == 0 {
                    let f = &w.fleas[0];
                    let h = w.soil.hulk.as_ref().unwrap();
                    let g = match f.goal {
                        crate::sim::flea::Goal::Ring(p) => h.local(p) / SIZE,
                        _ => Vec3::ZERO,
                    };
                    let q = &w.pack[1];
                    let a = w.paths.way(&w.soil, q.pos, me, 0);
                    println!("     {:.2} y {:.2} aside {} verso {:.1} act {:?} | {:.2} verso {:.1} act {:?} vel {:.1}", h.local(f.pos) / SIZE, f.y, f.mind.aside, g, f.act, h.local(q.pos) / SIZE, h.local(a) / SIZE, q.act, q.vel);
                }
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
        let h = Hulk::new(vec![Vec2::ZERO, vec2(0.0, -900.0)], |_| 0.0);
        let v = &h.parts[0].vol;
        let stand = |p: Vec3| {
            let t = v.raycast(p + Vec3::Y * KNEE, Vec3::NEG_Y, 3.0)?;
            let y = p.y + KNEE - t;
            let clear = (0..4).all(|k| v.dist(vec3(p.x, y + 0.7 + 0.45 * k as f32, p.z)) > 0.35);
            clear.then_some(y)
        };
        let key = |p: Vec3| (p.x.round() as i32, (p.y / 2.0).round() as i32, p.z.round() as i32);
        let from = vec3(0.0, 6.0, -100.0) * SIZE;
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
        for (k, (line, _)) in GUTS.iter().enumerate() {
            for p in line.windows(2).flat_map(|s| (0..5).map(move |i| s[0].lerp(s[1], i as f32 / 5.0))) {
                let c = p * SIZE;
                let n = seen.iter().filter(|k| vec3(k.0 as f32, k.1 as f32 * 2.0, k.2 as f32).distance(c) < 4.0).count();
                if n == 0 {
                    println!("galleria {k}: chiusa a {p:.0?}, corpo {:.1}, suolo {:?}", hide(p), stand(c + Vec3::Y));
                }
            }
        }
        for h in &HALLS {
            let c = h.at * SIZE;
            let got = seen.iter().filter(|k| vec2(k.0 as f32 - c.x, k.2 as f32 - c.z).length() < h.r * SIZE * 0.7 && (k.1 as f32 * 2.0 - c.y).abs() < 4.0);
            let n = got.count();
            println!("{}: {n} punti raggiunti", h.name);
            assert!(n > 60, "{} non si raggiunge", h.name);
        }
    }
}
