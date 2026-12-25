//! Il terreno: una quota per ogni punto. Piatto quasi ovunque, scavato o rialzato dove servono buche e colline.
//!
//! Chi cammina, i raggi, lo sporco e la fisica leggono tutti la stessa quota.
use super::prop::Prop;
use super::voxel::hash3;
use super::{ARENA, WallProbe};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};

/// Passo della griglia in metri, e metà lato della zona che può avere dislivelli. Fuori è piatto.
pub const GRAIN: f32 = 0.25;
pub const HALF: f32 = 34.0;
pub const NODES: usize = (HALF * 2.0 / GRAIN) as usize + 1;
/// Pendenza (metri di salita per metro) oltre la quale non ci si sta in piedi.
pub const STEEP: f32 = 1.15;

/// Una buca rotonda con una rampa sola.
#[derive(Clone, Copy, Debug)]
pub struct Pit {
    /// Centro, a quota zero.
    pub at: Vec3,
    pub r: f32,
    pub deep: f32,
    /// Verso in cui esce la rampa, quanto è lunga e quanto è larga.
    pub dir: Vec3,
    pub run: f32,
    pub wide: f32,
}
impl Pit {
    pub fn mouth(&self) -> Vec3 {
        self.at + self.dir * (self.r + self.run)
    }
    fn split(&self, p: Vec3) -> (f32, f32) {
        let q = p - self.at;
        (q.dot(self.dir), q.dot(self.dir.cross(Vec3::Y)))
    }
    /// Dentro la buca o sulla rampa.
    fn holds(&self, p: Vec3) -> bool {
        let (u, v) = self.split(p);
        p.y < -0.6 && (vec2(u, v).length() < self.r + 0.6 || u > 0.0 && u < self.r + self.run && v.abs() < self.wide)
    }
    fn depth(&self, p: Vec3) -> f32 {
        let (u, v) = self.split(p);
        let a = v.atan2(u);
        let rough = 0.35 * (a * 5.0 + 1.0).sin() + 0.25 * (a * 9.0).sin();
        let soft = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let hole = self.deep * soft((self.r + rough * 0.6 - vec2(u, v).length()) / 1.5);
        let side = soft(
            (self.wide * 0.5 + 0.9 + 0.22 * (u * 1.3 + v.signum()).sin() + 0.16 * (u * 3.1 - v.signum() * 2.0).sin()
                - v.abs())
                / 0.9,
        );
        let fall = 1.0 - ((u - (self.r - 1.6)) / (self.run + 1.6)).clamp(0.0, 1.0);
        let ramp = if u > 0.0 { self.deep * fall * side } else { 0.0 };
        hole.max(ramp)
    }
}

#[derive(Default)]
pub struct Soil {
    /// Quote dei nodi; vuoto finché è tutto piatto.
    high: Vec<f32>,
    top: f32,
    pub pits: Vec<Pit>,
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
    fn change(&mut self, f: impl Fn(Vec3, f32) -> f32) {
        if self.high.is_empty() {
            self.high = vec![0.0; NODES * NODES];
        }
        for (i, h) in self.high.iter_mut().enumerate() {
            let p = vec3((i % NODES) as f32 * GRAIN - HALF, 0.0, (i / NODES) as f32 * GRAIN - HALF);
            *h = f(p, *h);
        }
        self.top = self.high.iter().copied().fold(0.0, f32::max);
    }
    pub fn dig(&mut self, pit: Pit) {
        self.change(|p, h| {
            let d = pit.depth(p);
            // il fondo non è una pista: gobbe basse
            let bumps = 0.16 * (lump(vec2(p.x, p.z) * 0.9, 31) - 0.5) * (d / pit.deep).powi(2);
            if d > 0.0 { h.min(-d + bumps) } else { h }
        });
        self.pits.push(pit);
    }
    /// Collina larga `r` alla base, con la cima piana.
    pub fn raise(&mut self, at: Vec3, r: f32, high: f32) {
        self.change(|p, h| {
            let q = vec2(p.x - at.x, p.z - at.z);
            let edge = r * (0.92 + 0.10 * (q.y.atan2(q.x) * 4.0).sin());
            let x = ((edge - q.length()) / (r * 0.5)).clamp(0.0, 1.0);
            h + high * x * x * (3.0 - 2.0 * x)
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

    /// Per andare da dentro a fuori di una buca, o viceversa, si passa dalla rampa: la prossima tappa.
    pub fn route(&self, from: Vec3, to: Vec3) -> Vec3 {
        let hole = |p: Vec3| self.pits.iter().position(|q| q.holds(p));
        let (a, b) = (hole(from), hole(to));
        if a == b {
            return to;
        }
        if let Some(q) = a.map(|k| &self.pits[k]) {
            // prima il piede della rampa, poi su fino in cima e oltre
            let (u, v) = q.split(from);
            if u > q.r - 2.2 && v.abs() < q.wide { q.at + q.dir * (u + 7.0) } else { q.at + q.dir * (q.r + 1.8) }
        } else {
            let q = &self.pits[b.unwrap()];
            let (u, v) = q.split(from);
            if u > q.r + q.run - 2.0 && v.abs() < 2.4 || u > q.r - 1.0 && v.abs() < q.wide * 0.5 + 0.6 && from.y < -0.3
            {
                // lungo l'asse della rampa, per non strusciare sui lati
                return q.at + q.dir * (u - 7.0).max(0.0);
            }
            let door = q.mouth() + q.dir * 1.2;
            let side = vec3(from.x - q.at.x, 0.0, from.z - q.at.z);
            // dall'altra parte ci gira attorno
            let turn = side.angle_between(q.dir);
            if turn < 0.7 && u > q.r {
                return door;
            }
            let s = if v > 0.0 { 1.0 } else { -1.0 };
            let across = q.dir.cross(Vec3::Y);
            let a = (turn - 0.6).max(0.0);
            let next = q.at + (q.dir * a.cos() + across * a.sin() * s) * (q.r + 2.6 + (0.8 - a).max(0.0) * 6.0);
            next.clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA))
        }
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
