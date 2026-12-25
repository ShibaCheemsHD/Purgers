//! Il terreno: una quota per ogni punto. Piatto quasi ovunque, scavato o rialzato dove servono buche e colline.
//!
//! Chi cammina, i raggi, lo sporco e la fisica leggono tutti la stessa quota.
use super::WallProbe;
use super::prop::Prop;
use super::voxel::hash3;
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::PI;

/// Passo della griglia in metri, e metà lato della zona che può avere dislivelli. Fuori è piatto.
pub const GRAIN: f32 = 0.25;
pub const HALF: f32 = 144.0;
pub const NODES: usize = (HALF * 2.0 / GRAIN) as usize + 1;
/// Pendenza (metri di salita per metro) oltre la quale non ci si sta in piedi.
pub const STEEP: f32 = 1.15;

/// Uno scavo: una stanza rotonda o un corridoio che ne unisce due. Più scavi vicini diventano un nido solo.
#[derive(Clone, Copy, Debug)]
pub enum Dig {
    Room {
        at: Vec2,
        r: f32,
        deep: f32,
    },
    /// Da `a` a `b`, profondo `deep` ai due capi. Con zero a un capo è una rampa che esce.
    Way {
        a: Vec2,
        b: Vec2,
        deep: (f32, f32),
        wide: f32,
    },
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Dig {
    /// Quanto un punto è dentro (positivo) o fuori, in metri dal bordo, e quanto è profondo lì il fondo.
    pub fn inside(&self, p: Vec2) -> (f32, f32) {
        match *self {
            Dig::Room { at, r, deep } => {
                let q = p - at;
                let a = q.y.atan2(q.x);
                // mai un cerchio perfetto: lobi larghi, più marcati nelle stanze grandi
                let k = r * 0.055;
                let edge = r + k * ((a * 3.0 + at.x).sin() + 0.6 * (a * 5.0 + at.y).sin() + 0.35 * (a * 9.0).sin());
                (edge - q.length(), deep)
            }
            Dig::Way { a, b, deep, wide } => {
                let long = a.distance(b);
                let dir = (b - a) / long;
                let u = (p - a).dot(dir);
                let t = (u / long).clamp(0.0, 1.0);
                // serpeggia, ma ai capi sta dove deve stare
                let bend = 0.75 * (t * PI).sin() * (u * 0.55 + a.x + b.y).sin();
                let v = (p - a).perp_dot(dir) + bend;
                let edge = wide * 0.5 + 0.22 * (u * 1.3 + v.signum()).sin() + 0.16 * (u * 3.1 - v.signum() * 2.0).sin();
                let over = (-u).max(u - long).max(0.0);
                (edge - v.abs() - over, deep.0 + (deep.1 - deep.0) * t)
            }
        }
    }
    /// Angoli del rettangolo che contiene lo scavo.
    fn bounds(&self) -> (Vec2, Vec2) {
        match *self {
            Dig::Room { at, r, .. } => (at - r * 1.2, at + r * 1.2),
            Dig::Way { a, b, wide, .. } => (a.min(b) - wide, a.max(b) + wide),
        }
    }
    fn depth(&self, p: Vec2) -> f32 {
        let (d, deep) = self.inside(p);
        // la parete: quasi verticale, un po' più dolce dove è alta
        deep * soft((d + 0.35) / (0.55 + 0.17 * deep))
    }
}

#[derive(Default)]
pub struct Soil {
    /// Quote dei nodi; vuoto finché è tutto piatto.
    high: Vec<f32>,
    top: f32,
    /// Cambia a ogni scavo o collina.
    pub rev: usize,
}

/// Rumore liscio, 0..1.
pub fn lump(p: Vec2, seed: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let h = |x: f32, y: f32| hash3(IVec3::new((i.x + x) as i32, (i.y + y) as i32, 0), seed);
    let (a, b) = (h(0.0, 0.0), h(1.0, 0.0));
    let (c, d) = (h(0.0, 1.0), h(1.0, 1.0));
    (a + (b - a) * f.x) * (1.0 - f.y) + (c + (d - c) * f.x) * f.y
}

impl Soil {
    pub fn flat(&self) -> bool {
        self.high.is_empty()
    }
    /// Cambia le quote nel rettangolo tra `lo` e `hi`.
    fn change(&mut self, lo: Vec2, hi: Vec2, f: impl Fn(Vec2, f32) -> f32) {
        if self.high.is_empty() {
            self.high = vec![0.0; NODES * NODES];
        }
        let cell = |v: f32| (((v + HALF) / GRAIN).max(0.0) as usize).min(NODES - 1);
        for z in cell(lo.y)..=cell(hi.y) {
            for x in cell(lo.x)..=cell(hi.x) {
                let h = &mut self.high[x + z * NODES];
                *h = f(vec2(x as f32, z as f32) * GRAIN - HALF, *h);
                self.top = self.top.max(*h);
            }
        }
        self.rev += 1;
    }
    /// Scava un nido intero. Attorno agli scavi scoperti resta un argine di terra smossa.
    pub fn dig(&mut self, digs: &[Dig], open: impl Fn(usize) -> bool) {
        let (lo, hi) = digs.iter().map(Dig::bounds).fold((Vec2::MAX, Vec2::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        self.change(lo - 5.0, hi + 5.0, |p, h| {
            let d = digs.iter().map(|d| d.depth(p)).fold(0.0, f32::max);
            if d > 0.0 {
                // il fondo non è una pista: gobbe basse
                let bumps = 0.34 * (lump(p * 0.55, 31) - 0.5) + 0.14 * (lump(p * 1.4, 32) - 0.5);
                return h.min(-d + bumps * (d / 3.0).min(1.0));
            }
            let near = digs.iter().enumerate().map(|(k, g)| {
                let (d, deep) = g.inside(p);
                (-d - 0.35, if open(k) { deep } else { 0.0 })
            });
            let (far, deep) = near.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            let k = (far / 4.0).clamp(0.0, 1.0);
            // dove passa una rampa l'argine si abbassa con lei
            let rim = 1.15 * soft((deep - 0.6) / 2.6) * (0.55 + 0.9 * lump(p * 0.45, 33));
            h + rim * soft(k * 4.0) * (1.0 - soft((k - 0.25) / 0.75))
        });
    }
    /// Collina larga `r` alla base, con la cima piana.
    pub fn raise(&mut self, at: Vec2, r: f32, high: f32) {
        self.change(at - r * 1.1, at + r * 1.1, |p, h| {
            let q = p - at;
            let edge = r * (0.92 + 0.10 * (q.y.atan2(q.x) * 4.0 + at.x).sin());
            h + high * soft((edge - q.length()) / (r * 0.5).max(high * 1.9))
        });
    }

    fn node(&self, x: usize, z: usize) -> f32 {
        self.high[x + z * NODES]
    }
    pub fn at(&self, p: Vec3) -> f32 {
        if self.high.is_empty() {
            return 0.0;
        }
        let q = vec2(p.x + HALF, p.z + HALF) / GRAIN;
        let last = (NODES - 1) as f32;
        if !(q.x >= 0.0 && q.y >= 0.0 && q.x < last && q.y < last) {
            return 0.0;
        }
        let (x, z) = (q.x as usize, q.y as usize);
        let (u, v) = (q.x.fract(), q.y.fract());
        let (a, b) = (self.node(x, z), self.node(x + 1, z));
        let (c, d) = (self.node(x, z + 1), self.node(x + 1, z + 1));
        (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
    }
    /// Lo stesso punto, appoggiato a terra.
    pub fn on(&self, p: Vec3) -> Vec3 {
        vec3(p.x, self.at(p), p.z)
    }
    /// Verso della salita: metri di quota per metro.
    pub fn slope(&self, p: Vec3) -> Vec3 {
        if self.high.is_empty() {
            return Vec3::ZERO;
        }
        let e = 0.15;
        let d = |a: Vec3| (self.at(p + a * e) - self.at(p - a * e)) / (2.0 * e);
        vec3(d(Vec3::X), 0.0, d(Vec3::Z))
    }
    pub fn normal(&self, p: Vec3) -> Vec3 {
        (Vec3::Y - self.slope(p)).normalize()
    }
    /// Dove è troppo ripido per starci: di quanto si scivola verso il basso.
    pub fn slip(&self, p: Vec3) -> Option<Vec3> {
        let s = self.slope(p);
        let l = s.length();
        (l > STEEP).then(|| -s / l * ((l - STEEP) * 0.10).min(0.10))
    }
    /// Terreno piano entro `r`.
    pub fn even(&self, p: Vec3, r: f32) -> bool {
        self.high.is_empty()
            || (0..17).all(|k| {
                let a = k as f32 * 2.4;
                self.at(p + vec3(a.cos(), 0.0, a.sin()) * r * (k as f32 / 16.0).sqrt()).abs() < 0.02
            })
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        if self.high.is_empty() {
            let t = if d.y < -1e-4 { -o.y / d.y } else { -1.0 };
            return (t > 0.0 && t < max).then_some(t);
        }
        let over = |t: f32| {
            let p = o + d * t;
            p.y - self.at(p)
        };
        let mut t = 0.0;
        if o.y > self.top + 0.01 {
            if d.y > -1e-4 {
                return None;
            }
            t = (self.top + 0.01 - o.y) / d.y;
        }
        while t < max {
            let p = o + d * t;
            if p.y > self.top + 0.02 && d.y >= 0.0 {
                return None;
            }
            let h = p.y - self.at(p);
            if h <= 0.0 {
                if t == 0.0 {
                    return None;
                }
                let (mut a, mut b) = ((t - 2.0).max(0.0), t);
                // l'ultimo passo sopra la terra è più vicino di così: lo ritrovo dimezzando
                for _ in 0..18 {
                    let m = (a + b) * 0.5;
                    if over(m) > 0.0 { a = m } else { b = m }
                }
                return Some(b);
            }
            t += (h * 0.22).clamp(0.05, 1.8);
        }
        None
    }
}

/// Ciò contro cui si cammina: strutture e terreno.
pub struct Land<'a> {
    pub props: &'a Vec<Prop>,
    pub soil: &'a Soil,
}
impl WallProbe for Land<'_> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        let walls = self.props.iter().filter(|w| !w.low).filter_map(|w| w.probe(pos, r, lo, hi));
        walls.max_by_key(|h| h.1).or_else(|| self.soil.slip(pos).map(|s| (s, 0)))
    }
    fn ground(&self, p: Vec3) -> f32 {
        let y = self.soil.at(p);
        let at = vec3(p.x, y, p.z);
        self.props.iter().filter(|w| w.low).filter_map(|w| w.floor(at, 0.08, 0.0, 1.0)).fold(y, f32::max)
    }
}

impl Soil {
    /// Lo stesso terreno per la fisica.
    pub fn collider(&self) -> rapier3d::prelude::ColliderBuilder {
        use rapier3d::prelude::*;
        // righe lungo z, colonne lungo x
        let h = Array2::new(NODES, NODES, (0..NODES * NODES).map(|i| self.node(i / NODES, i % NODES)).collect());
        ColliderBuilder::heightfield(h, vec3(HALF * 2.0, 1.0, HALF * 2.0))
    }
}

/// Per chi è troppo pesante per rampe e colline: il bordo di ogni dislivello è un muro.
pub struct Firm<'a> {
    pub props: &'a Vec<Prop>,
    pub soil: &'a Soil,
}
impl WallProbe for Firm<'_> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        self.props.probe(pos, r, lo, hi).or_else(|| {
            let h = self.soil.at(pos);
            (h.abs() > 0.04).then(|| (self.soil.slope(pos).normalize_or(Vec3::X) * -h.signum() * 0.10, 1))
        })
    }
}
