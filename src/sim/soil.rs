//! Il terreno: una quota per ogni punto. Piatto quasi ovunque, scavato o rialzato dove servono buche e colline.
//!
//! Chi cammina, i raggi, lo sporco e la fisica leggono tutti la stessa quota.
use super::hulk::Hulk;
use super::WallProbe;
use super::site::Props;
use super::voxel::hash3;
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::PI;

/// Passo della griglia in metri, e metà lato della zona che può avere dislivelli. Fuori è piatto.
pub const GRAIN: f32 = 0.5;
pub const HALF: f32 = 576.0;
pub const NODES: usize = (HALF * 2.0 / GRAIN) as usize + 1;
/// Passi di griglia per lato di un riquadro della fisica, e quanti riquadri per lato.
const SLAB: usize = 64;
pub const SLABS: usize = (NODES - 1) / SLAB;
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
                let bend = (0.75 + 0.10 * wide) * (t * PI).sin() * (u * 2.2 / wide + a.x + b.y).sin();
                let v = (p - a).perp_dot(dir) + bend;
                let k = wide / 4.4;
                let edge = wide * 0.5
                    + 0.30 * k * (u * 1.3 / k + v.signum()).sin()
                    + 0.22 * k * (u * 3.1 / k - v.signum() * 2.0).sin();
                let over = (-u).max(u - long).max(0.0);
                // dentro le stanze il fondo resta al loro livello: la salita comincia oltre la soglia, se no fa un gradino
                let flat = |deep: f32| if deep > 0.0 { (long * 0.28).min(2.0 + 0.45 * wide) } else { 0.0 };
                let t = ((u - flat(deep.0)) / (long - flat(deep.0) - flat(deep.1))).clamp(0.0, 1.0);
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
        if deep <= 0.0 {
            return 0.0;
        }
        // la parete: quasi verticale, e nelle stanze profonde una cengia a mezza altezza che va e viene
        let wall = |d: f32, deep: f32| deep * soft((d + 0.35) / (0.60 + 0.19 * deep));
        let room = if let Dig::Room { .. } = self { 1.0 } else { 0.0 };
        let ledge = room * soft((deep - 6.0) / 2.0) * soft((lump(p * 0.075, 35) - 0.42) * 6.0);
        let far = 2.4 * ledge;
        let top = deep * (1.0 - 0.42 * ledge);
        wall(d, top) + wall(d - far, deep - top)
    }
}

/// Com'è mossa la terra aperta, in metri.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    /// Le ondulazioni larghe: ogni quanto e quanto alte.
    pub broad: (f32, f32),
    pub knolls: f32,
    /// Profondità dei letti asciutti.
    pub beds: f32,
    pub rough: f32,
}

#[derive(Default)]
pub struct Soil {
    /// Quote dei nodi; vuoto finché è tutto piatto.
    high: Vec<f32>,
    top: f32,
    /// Cambia a ogni scavo o collina.
    pub rev: usize,
    /// Rettangoli cambiati mentre si gioca, in ordine: chi disegna si ricorda fin dove ha letto.
    pub cuts: Vec<(Vec2, Vec2)>,
    /// Terra rivoltata mentre si gioca, nodo per nodo, 0..1: ha un altro colore.
    fresh: std::collections::HashMap<u32, f32>,
    /// Di che cosa è fatta la superficie, casella per casella (`PATCHES` per lato), e da che parte vanno i solchi, in
    /// 256esimi di mezzo giro. Vuoto dove è terra e basta.
    pub paint: Vec<[u8; 2]>,
    /// La creatura enorme, quando c'è: è terreno che cammina. Le domande sul terreno guardano anche lei, quelle che
    /// cominciano per `bare` solo la terra.
    pub hulk: Option<Box<Hulk>>,
}
/// Caselle di superficie per lato: una ogni passo della griglia.
pub const PATCHES: usize = NODES - 1;

/// Uno scavo fatto mentre si gioca, a passate. Ogni nodo si ricorda com'era: ripassarci sopra non scava due volte.
#[derive(Default, Clone, Debug)]
pub struct Scar {
    /// Per ogni nodo toccato: quota di prima, quanto è scavato e quanto è rialzato, 0..1.
    pub(super) was: std::collections::HashMap<u32, [f32; 3]>,
    pub deep: f32,
    pub rim: f32,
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
    /// Come `change`, ma a strisce su più processori: per quando si rifà tutta la zona.
    fn sweep(&mut self, lo: Vec2, hi: Vec2, f: impl Fn(Vec2, f32) -> f32 + Sync) {
        if self.high.is_empty() {
            self.high = vec![0.0; NODES * NODES];
        }
        let cell = |v: f32| (((v + HALF) / GRAIN).max(0.0) as usize).min(NODES - 1);
        let (x, z) = ((cell(lo.x), cell(hi.x)), (cell(lo.y), cell(hi.y)));
        let work = std::thread::available_parallelism().map_or(2, |n| n.get());
        let rows = &mut self.high[z.0 * NODES..(z.1 + 1) * NODES];
        let part = (z.1 + 1 - z.0).div_ceil(work);
        let tops = std::thread::scope(|s| {
            let f = &f;
            let jobs: Vec<_> = rows
                .chunks_mut(part * NODES)
                .enumerate()
                .map(|(k, rows)| {
                    s.spawn(move || {
                        let mut top = 0.0f32;
                        for (j, row) in rows.chunks_mut(NODES).enumerate() {
                            let pz = (z.0 + k * part + j) as f32 * GRAIN - HALF;
                            for i in x.0..=x.1 {
                                row[i] = f(vec2(i as f32 * GRAIN - HALF, pz), row[i]);
                                top = top.max(row[i]);
                            }
                        }
                        top
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).fold(0.0, f32::max)
        });
        self.top = self.top.max(tops);
        self.rev += 1;
    }
    /// La casella di superficie in cui cade un punto.
    pub fn patch(p: Vec2) -> Option<usize> {
        let q = ((p + HALF) / GRAIN).floor();
        let ok = |v: f32| v >= 0.0 && v < PATCHES as f32;
        (ok(q.x) && ok(q.y)).then(|| q.x as usize + q.y as usize * PATCHES)
    }
    /// Di che cosa è fatta la terra in un punto; zero se è terra e basta.
    pub fn skin(&self, p: Vec3) -> u8 {
        Soil::patch(vec2(p.x, p.z)).and_then(|i| self.paint.get(i)).map_or(0, |c| c[0])
    }
    /// Fossi e torrenti: ogni linea col suo fondo e la sua profondità, le sponde che salgono dolci. Dove due si
    /// incontrano vale il più profondo.
    pub fn trench<'a>(&mut self, lines: impl Iterator<Item = (&'a [Vec2], f32, f32)>, free: impl Fn(Vec2) -> f32 + Sync) {
        let mut cut: std::collections::HashMap<u32, f32> = Default::default();
        let cell = |v: f32| (((v + HALF) / GRAIN).max(0.0) as usize).min(NODES - 1);
        for (line, wide, deep) in lines {
            let r = wide * 0.5 + deep * 1.6;
            for w in line.windows(2) {
                let (lo, hi, d) = (w[0].min(w[1]) - r, w[0].max(w[1]) + r, w[1] - w[0]);
                for z in cell(lo.y)..=cell(hi.y) {
                    for x in cell(lo.x)..=cell(hi.x) {
                        let p = vec2(x as f32, z as f32) * GRAIN - HALF;
                        let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                        let off = p.distance(w[0] + d * t) - wide * 0.5;
                        let k = deep * (1.0 - soft(off / (deep * 1.6)));
                        if k > 0.0 {
                            let e = cut.entry((x + z * NODES) as u32).or_insert(0.0);
                            *e = e.max(k);
                        }
                    }
                }
            }
        }
        if self.high.is_empty() {
            self.high = vec![0.0; NODES * NODES];
        }
        for (i, k) in cut {
            let p = vec2((i as usize % NODES) as f32, (i as usize / NODES) as f32) * GRAIN - HALF;
            self.high[i as usize] -= k * free(p);
        }
        self.rev += 1;
    }
    /// Una passata di `scar` nel rettangolo: `f` dice per ogni punto quanto è scavato e quanto è rialzato, 0..1.
    pub fn gash(&mut self, scar: &mut Scar, lo: Vec2, hi: Vec2, f: impl Fn(Vec2) -> (f32, f32)) {
        // fuori dalla zona coi dislivelli la terra è una lastra: il bordo non si tocca
        let (lo, hi) = (lo.max(Vec2::splat(1.0 - HALF)), hi.min(Vec2::splat(HALF - 1.0)));
        if lo.x >= hi.x || lo.y >= hi.y {
            return;
        }
        let (deep, rim) = (scar.deep, scar.rim);
        let mut fresh = std::mem::take(&mut self.fresh);
        let was = std::cell::RefCell::new((&mut scar.was, &mut fresh));
        self.change(lo, hi, |p, h| {
            let (cut, up) = f(p);
            if cut <= 0.0 && up <= 0.0 {
                return h;
            }
            let q = ((p + HALF) / GRAIN).round();
            let mut was = was.borrow_mut();
            let node = q.x as u32 + q.y as u32 * NODES as u32;
            let old = was.0.entry(node).or_insert([h, 0.0, 0.0]);
            (old[1], old[2]) = (old[1].max(cut), old[2].max(up));
            let turned = (old[1] * 1.4 + old[2] * 0.7).min(1.0);
            let end = old[0] + rim * old[2] * (1.0 - old[1]) - deep * old[1];
            let new = was.1.entry(node).or_insert(0.0);
            *new = new.max(turned);
            end
        });
        self.fresh = fresh;
        self.cuts.push((lo, hi));
    }
    /// Quanto la terra è stata rivoltata in un punto, 0..1.
    pub fn turned(&self, p: Vec3) -> f32 {
        if self.fresh.is_empty() {
            return 0.0;
        }
        let q = (vec2(p.x, p.z) + HALF) / GRAIN;
        let (i, f) = (q.floor(), q - q.floor());
        let at = |x: f32, y: f32| {
            let k = (i.x + x) as u32 + (i.y + y) as u32 * NODES as u32;
            self.fresh.get(&k).copied().unwrap_or(0.0)
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        mix(mix(at(0.0, 0.0), at(1.0, 0.0), f.x), mix(at(0.0, 1.0), at(1.0, 1.0), f.x), f.y)
    }
    /// Scava un nido intero. Attorno agli scavi scoperti resta un argine di terra smossa.
    pub fn dig(&mut self, digs: &[Dig], open: impl Fn(usize) -> bool + Sync) {
        let (lo, hi) = digs.iter().map(Dig::bounds).fold((Vec2::MAX, Vec2::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        self.sweep(lo - 8.0, hi + 8.0, |p, h| {
            let d = digs.iter().map(|d| d.depth(p)).fold(0.0, f32::max);
            if d > 0.0 {
                // il fondo non è una pista: gobbe basse
                let bumps = 1.5 * (lump(p * 0.11, 34) - 0.5)
                    + 0.55 * (lump(p * 0.30, 31) - 0.5)
                    + 0.18 * (lump(p * 0.9, 32) - 0.5);
                return h.min(-d + bumps * (d / 5.0).min(1.0));
            }
            let near = digs.iter().enumerate().map(|(k, g)| {
                let (d, deep) = g.inside(p);
                (-d - 0.35, if open(k) { deep } else { 0.0 })
            });
            let (far, deep) = near.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            let k = (far / 7.0).clamp(0.0, 1.0);
            // dove passa una rampa l'argine si abbassa con lei
            let rim = 1.7 * soft((deep - 0.6) / 4.0) * (0.45 + 1.1 * lump(p * 0.22, 33));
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

    /// Il terreno aperto: ondulazioni larghe, dossi e solchi d'acqua. `calm` dice quanto restare piatti, 0..1.
    pub fn roll(&mut self, seed: u32, lay: Lay, calm: impl Fn(Vec2) -> f32 + Sync) {
        self.sweep(Vec2::splat(-HALF), Vec2::splat(HALF), |p, h| {
            // oltre la linea si scende nel buio
            let h = h - super::gloom::FALL * soft((super::gloom::depth(p) + 4.0) / 52.0);
            let free = (1.0 - calm(p)).clamp(0.0, 1.0);
            if free <= 0.0 {
                return h;
            }
            let wide = lay.broad.1 * (lump(p / lay.broad.0, seed) - 0.42) + lay.knolls * (lump(p / 17.0, seed + 1) - 0.5);
            // letti asciutti: una linea che serpeggia, scavata
            let bed = (lump(p / 38.0, seed + 2) - 0.5).abs() * 38.0 / 1.6;
            let dry = -lay.beds * soft(1.0 - bed / 4.2);
            h + free * (wide + dry + lay.rough * (lump(p / 4.2, seed + 3) - 0.5))
        });
    }

    fn node(&self, x: usize, z: usize) -> f32 {
        self.high[x + z * NODES]
    }
    /// La quota su cui poggia chi ha i piedi in `p`: conta il pavimento più vicino sotto di lui, non quello più alto.
    pub fn at(&self, p: Vec3) -> f32 {
        let y = self.bare(p);
        self.hulk.as_ref().and_then(|h| h.floor(p)).map_or(y, |f| f.max(y))
    }
    pub fn bare(&self, p: Vec3) -> f32 {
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
    pub fn bare_on(&self, p: Vec3) -> Vec3 {
        vec3(p.x, self.bare(p), p.z)
    }
    /// Verso della salita: metri di quota per metro.
    pub fn slope(&self, p: Vec3) -> Vec3 {
        let Some(h) = self.hulk.as_ref().filter(|h| h.over(p, 1.0) && h.floor(p).is_some_and(|y| y > self.bare(p))) else {
            return self.bare_slope(p);
        };
        // sulla carne si sale un gradino alla volta: la pendenza si misura larga quanto un passo, e le pareti non contano
        const E: f32 = 0.7;
        let here = self.at(p);
        let high = |q: Vec3| if h.dist(q + Vec3::Y * super::hulk::KNEE) < 0.0 { None } else { Some(self.at(q)) };
        let d = |a: Vec3| match (high(p + a * E), high(p - a * E)) {
            (Some(x), Some(y)) => (x - y) / (2.0 * E),
            (Some(x), None) => (x - here) / E,
            (None, Some(y)) => (here - y) / E,
            _ => 0.0,
        };
        vec3(d(Vec3::X), 0.0, d(Vec3::Z))
    }
    pub fn bare_slope(&self, p: Vec3) -> Vec3 {
        if self.high.is_empty() {
            return Vec3::ZERO;
        }
        let e = GRAIN * 0.5;
        let d = |a: Vec3| (self.bare(p + a * e) - self.bare(p - a * e)) / (2.0 * e);
        vec3(d(Vec3::X), 0.0, d(Vec3::Z))
    }
    /// Da che parte scostarsi perché un corpo largo `r` non affondi in una parete: zero se c'è posto.
    pub fn berth(&self, p: Vec3, r: f32) -> Vec3 {
        let here = self.at(p);
        let around = (0..8).map(|k| Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X);
        around.map(|d| d * -(self.at(p + d * r) - here - 0.75 * r).clamp(0.0, 1.0)).sum::<Vec3>().clamp_length_max(1.0)
    }
    pub fn normal(&self, p: Vec3) -> Vec3 {
        // sulla carne può guardare ovunque: pareti e soffitti compresi
        if let Some(n) = self.hulk.as_ref().and_then(|h| h.face(p)) {
            return n;
        }
        self.bare_normal(p)
    }
    pub fn bare_normal(&self, p: Vec3) -> Vec3 {
        (Vec3::Y - self.bare_slope(p)).normalize()
    }
    /// Dove è troppo ripido per starci: di quanto si scivola verso il basso.
    pub fn slip(&self, p: Vec3) -> Option<Vec3> {
        let s = self.slope(p);
        let l = s.length();
        (l > STEEP).then(|| -s / l * ((l - STEEP) * 0.10).min(0.10))
    }
    /// Terreno quasi piano entro `r`: sale o scende al massimo di quattro centimetri per metro.
    pub fn even(&self, p: Vec3, r: f32) -> bool {
        let mid = self.at(p);
        self.high.is_empty() && self.hulk.is_none()
            || (0..17).all(|k| {
                let a = k as f32 * 2.4;
                (self.at(p + vec3(a.cos(), 0.0, a.sin()) * r * (k as f32 / 16.0).sqrt()) - mid).abs() < 0.04 * r
            })
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        let earth = self.bare_raycast(o, d, max);
        let flesh = self.hulk.as_ref().and_then(|h| h.raycast(o, d, earth.unwrap_or(max)));
        flesh.map(|f| f.0).or(earth)
    }
    /// Il raggio tocca la creatura prima della terra? Di che materia è lì.
    pub fn flesh(&self, p: Vec3) -> Option<u8> {
        self.hulk.as_ref()?.touched(p)
    }
    /// `p` sta sulla creatura o dentro di lei?
    pub fn aboard(&self, p: Vec3) -> bool {
        self.hulk.as_ref().is_some_and(|h| h.holds(p, self.bare(p)))
    }
    pub fn bare_raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        if self.high.is_empty() {
            let t = if d.y < -1e-4 { -o.y / d.y } else { -1.0 };
            return (t > 0.0 && t < max).then_some(t);
        }
        let over = |t: f32| {
            let p = o + d * t;
            p.y - self.bare(p)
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
            let h = p.y - self.bare(p);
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
    pub props: &'a Props,
    pub soil: &'a Soil,
}
impl WallProbe for Land<'_> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        let walls = self.props.near(pos, r).filter(|w| !w.low).filter_map(|w| w.probe(pos, r, lo, hi));
        // è una parete, non un pendio: ci si arrampica solo se serve
        // nella carne si sale su qualunque gradino basso: conta solo ciò che arriva sopra il ginocchio
        let (lo, hi) = (lo.max(0.5), hi.max(0.8));
        let flesh = || self.soil.hulk.as_ref()?.probe(pos, r, lo, hi).map(|s| (s, 1));
        walls.max_by_key(|h| h.1).or_else(flesh).or_else(|| self.soil.slip(pos).map(|s| (s, 0)))
    }
    fn ground(&self, p: Vec3) -> f32 {
        self.props.floor(p, self.soil.at(p))
    }
    fn what(&self, p: Vec3) -> u8 {
        if p.y < self.soil.bare(p) {
            return super::voxel::mat::EARTH;
        }
        match &self.soil.hulk {
            Some(h) if h.dist(p) < 0.0 => h.touched(p).unwrap_or(super::voxel::mat::FLESH),
            _ => self.props.what(p),
        }
    }
}

impl Soil {
    /// Un riquadro del terreno per la fisica: a pezzi, così scavando se ne rifanno pochi.
    pub fn collider(&self, slab: usize) -> rapier3d::prelude::ColliderBuilder {
        use rapier3d::prelude::*;
        // righe lungo z, colonne lungo x
        let (x, z) = (slab % SLABS * SLAB, slab / SLABS * SLAB);
        let n = SLAB + 1;
        let h = Array2::new(n, n, (0..n * n).map(|i| self.node(x + i / n, z + i % n)).collect());
        let wide = SLAB as f32 * GRAIN;
        let mid = |k: usize| (k as f32 * GRAIN - HALF) + wide * 0.5;
        ColliderBuilder::heightfield(h, vec3(wide, 1.0, wide)).translation(vec3(mid(x), 0.0, mid(z)))
    }
    /// I riquadri della fisica toccati da un rettangolo.
    pub fn slabs(lo: Vec2, hi: Vec2) -> impl Iterator<Item = usize> {
        let at = |v: f32| (((v + HALF) / (SLAB as f32 * GRAIN)).max(0.0) as usize).min(SLABS - 1);
        (at(lo.y)..=at(hi.y)).flat_map(move |z| (at(lo.x)..=at(hi.x)).map(move |x| x + z * SLABS))
    }
}

/// Pendenza oltre la quale chi è molto pesante non va.
const HEAVY: f32 = 0.50;

/// Per chi è troppo pesante: le pareti delle buche e i fianchi delle colline sono un muro.
pub struct Firm<'a> {
    pub props: &'a Props,
    pub soil: &'a Soil,
}
impl WallProbe for Firm<'_> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        self.props.probe(pos, r, lo, hi).or_else(|| {
            let s = self.soil.slope(pos);
            // in salita lo ferma la parete, in discesa il ciglio: sempre dalla parte da cui è venuto
            (s.length() > HEAVY).then(|| {
                let up = self.soil.at(pos) > self.soil.at(pos - s.normalize() * 2.0) + 1.2;
                (s.normalize() * if up { -0.10 } else { 0.10 }, 1)
            })
        })
    }
}
