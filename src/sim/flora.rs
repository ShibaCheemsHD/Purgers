//! Alberi, case e tutto ciò che un bioma mette sopra la terra. Ogni forma si fa una volta sola in poche varianti: le
//! migliaia di copie di una zona la condividono finché nessuno le rompe.
//!
//! Niente qui è scenografia: un tronco si taglia e l'albero cade, un muro si sfonda, il fieno brucia.
use super::lair::{self, sound};
use super::model::{add, both, bx, cap, disc, ell, groove, horn, tube};
use super::outpost;
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Cypress,
    Poplar,
    Oak,
    Olive,
    Fir,
    Beech,
    /// Un albero malato: chioma rada e color ruggine.
    Rust,
    /// Un patriarca del bosco.
    Elder,
    Snag,
    Bush,
    Hedge,
    Log,
    Stump,
    Mossy,
    Bale,
    Drywall,
    Scarecrow,
    Well,
    Stall,
    Fountain,
    /// Le case del borgo: quale forma.
    House(u8),
    Farm,
    Barn,
    Church,
    Belfry,
    /// Una struttura dei luoghi (`places.rs`), col nome che ha in `outpost::kept`.
    Named(&'static str),
    /// Una traccia di chi c'era (`traces.rs`): quale, e in che stato.
    Trace(&'static str, u8),
}

/// Le forme delle case: larghezza, profondità, piani, e se il tetto è crollato.
const HOUSES: [(f32, f32, i32, bool); 7] = [
    (7.0, 8.0, 2, false),
    (8.6, 8.0, 2, false),
    (6.2, 7.4, 3, false),
    (9.4, 8.6, 1, false),
    (7.4, 8.0, 2, true),
    (6.6, 8.6, 1, false),
    (8.6, 7.6, 1, true),
];

/// L'ossatura di un albero a chioma tonda: la usano i cubetti e la veste (`view/trees.rs`).
pub struct Canopy {
    /// Dove il tronco si apre nei rami.
    pub fork: Vec3,
    /// Le masse di foglie, una in cima a ogni ramo.
    pub balls: Vec<(Vec3, f32)>,
    /// Quanto il tronco si piega a metà altezza.
    pub bend: Vec3,
    pub thick: f32,
    /// Spessore dei rami grossi.
    pub arm: f32,
}

static BORN: std::sync::LazyLock<Mutex<HashMap<usize, (Kind, u32)>>> = std::sync::LazyLock::new(Default::default);

impl Kind {
    pub fn house(luck: f32) -> Kind {
        Kind::House((luck * 21.0) as u8 % 21)
    }
    /// Quanto spazio occupa a terra: larghezza e profondità.
    pub fn plot(self) -> (f32, f32) {
        match self {
            Kind::House(k) => (HOUSES[k as usize % 7].0, HOUSES[k as usize % 7].1),
            Kind::Farm => (17.0, 9.0),
            Kind::Barn => (13.0, 8.0),
            Kind::Church => (13.0, 24.0),
            Kind::Belfry => (5.6, 5.6),
            Kind::Fountain => (6.0, 6.0),
            Kind::Elder => (6.0, 6.0),
            Kind::Well => (2.4, 2.4),
            Kind::Stall => (3.4, 2.4),
            Kind::Hedge | Kind::Drywall => (3.0, 1.0),
            Kind::Trace(n, _) => {
                let r = super::traces::TRACES.iter().find(|t| t.0 == n).unwrap().2;
                (r * 2.0, r * 2.0)
            }
            Kind::Log => (5.0, 1.0),
            Kind::Bale => (1.7, 1.7),
            Kind::Bush => (2.4, 2.4),
            Kind::Beech | Kind::Fir | Kind::Oak | Kind::Olive | Kind::Rust => (3.0, 3.0),
            _ => (1.6, 1.6),
        }
    }
    /// Occupa davvero tutto quel rettangolo?
    pub fn solid(self) -> bool {
        matches!(
            self,
            Kind::House(_) | Kind::Farm | Kind::Barn | Kind::Church | Kind::Belfry | Kind::Fountain | Kind::Well | Kind::Stall | Kind::Bale
        )
    }
    /// Ci si passa in mezzo come niente.
    pub fn soft(self) -> bool {
        matches!(self, Kind::Bush | Kind::Hedge)
    }
    /// Bassa: chi arriva di corsa la scavalca.
    pub fn low(self) -> bool {
        matches!(self, Kind::Drywall | Kind::Log | Kind::Stump | Kind::Trace("fagotti" | "bivacco" | "croci", _))
    }
    /// Quanto affonda nel terreno, per non restare sospesa su un pendio.
    pub fn sunk(self) -> f32 {
        match self {
            Kind::House(_) | Kind::Farm | Kind::Barn | Kind::Church | Kind::Belfry => 1.0,
            Kind::Drywall | Kind::Fountain | Kind::Well => 0.3,
            Kind::Hedge | Kind::Bush | Kind::Log | Kind::Mossy => 0.2,
            Kind::Bale | Kind::Stall | Kind::Snag | Kind::Scarecrow | Kind::Trace(..) => 0.05,
            _ => 0.35,
        }
    }
    /// Quante varianti ha.
    pub fn many(self) -> u32 {
        match self {
            Kind::Beech | Kind::Fir => 5,
            Kind::Oak | Kind::Olive | Kind::Snag => 4,
            Kind::Poplar | Kind::Cypress | Kind::Rust | Kind::Hedge | Kind::Drywall | Kind::Bush | Kind::Mossy => 3,
            Kind::Elder | Kind::Log | Kind::Stump | Kind::Stall => 2,
            _ => 1,
        }
    }
    /// Alto quanto: abeti, cipressi e pioppi non sono tutti uguali.
    pub fn tall(self, s: u32) -> f32 {
        match self {
            Kind::Fir => 12.0 + 3.0 * rnd(1, s + 70),
            Kind::Cypress => 8.4 + 1.4 * rnd(1, s),
            Kind::Poplar => 11.0 + 1.8 * rnd(1, s),
            _ => 0.0,
        }
    }
    pub fn canopy(self, s: u32) -> Option<Canopy> {
        Some(match self {
            Kind::Oak => {
                let h = |k| rnd(k, s + 20);
                let fork = vec3(0.3 * h(1), 2.7 + 0.5 * h(2), 0.3 * h(3));
                let balls = (0..8).map(|k| {
                    let a = k as f32 * 2.4 + h(4);
                    let out = if k == 0 { 0.0 } else { 1.5 + 0.8 * h(k + 5) };
                    let c = fork + vec3(a.cos() * out, if k == 0 { 3.0 } else { 0.9 + 1.7 * h(k + 15) }, a.sin() * out);
                    (c, 1.35 + 0.45 * h(k + 25))
                });
                Canopy { fork, balls: balls.collect(), bend: vec3(0.25, 0.0, 0.1), thick: 0.40, arm: 0.27 }
            }
            Kind::Olive => {
                let h = |k| rnd(k, s + 50);
                let fork = vec3(0.5 * h(1) - 0.2, 1.35, 0.5 * h(3) - 0.2);
                let balls = (0..6).map(|k| {
                    let a = k as f32 * 2.4 + h(4) * 3.0;
                    let out = 0.65 + 0.8 * h(k + 5);
                    (fork + vec3(a.cos() * out, 1.15 + 0.8 * h(k + 15), a.sin() * out), 0.72 + 0.32 * h(k + 25))
                });
                Canopy { fork, balls: balls.collect(), bend: vec3(0.05, 0.0, 0.02), thick: 0.30, arm: 0.21 }
            }
            Kind::Beech => woodland(s, false),
            Kind::Rust => woodland(s + 10, true),
            Kind::Elder => {
                let h = |k| rnd(k, s + 130);
                let fork = vec3(0.4, 6.4, 0.2);
                let balls = (0..11).map(|k| {
                    let a = k as f32 * 2.4 + h(4);
                    let out = if k < 2 { 0.8 } else { 3.0 + 1.6 * h(k + 5) };
                    let up = if k < 2 { 6.5 + k as f32 } else { 1.8 + 4.6 * h(k + 15) };
                    (fork + vec3(a.cos() * out, up, a.sin() * out), 2.0 + 0.9 * h(k + 25))
                });
                Canopy { fork, balls: balls.collect(), bend: Vec3::ZERO, thick: 1.15, arm: 0.55 }
            }
            _ => return None,
        })
    }
    /// La forma, con lo zero in altezza dove tocca terra.
    pub fn grid(self, seed: u32) -> Grid {
        if let Kind::Named(n) = self {
            return outpost::known(n, seed);
        }
        if let Kind::Trace(n, s) = self {
            return outpost::known(n, s as u32);
        }
        let seed = seed % self.many();
        match self {
            Kind::Snag => return outpost::snag(seed),
            Kind::Mossy => return lair::boulder(seed),
            _ => {}
        }
        static DONE: Mutex<Option<HashMap<(Kind, u32), Grid>>> = Mutex::new(None);
        if let Some(g) = DONE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().get(&(self, seed)) {
            return g.clone();
        }
        // si modella senza tenere chiusa la porta: `warm` ne fa molte insieme
        let raw = self.make(seed);
        // ciò che non regge si toglie da solo: se è tanto, la forma è disegnata male
        #[cfg(test)]
        let whole = raw.count;
        let g = sound(raw).stamp();
        #[cfg(test)]
        assert!(g.count as f32 > whole as f32 * 0.93, "{self:?} {seed}: restano {} cubetti su {whole}", g.count);
        let g = DONE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().entry((self, seed)).or_insert(g).clone();
        // lo stampo resta vivo in `DONE`: il suo indirizzo lo riconosce per sempre
        self.born(seed, &g);
        g
    }
    /// Da che stampo viene un pezzo, anche rotto o staccato.
    pub fn of(g: &Grid) -> Option<(Kind, u32)> {
        let (f, _) = g.form.as_ref()?;
        BORN.lock().unwrap_or_else(|e| e.into_inner()).get(&(Arc::as_ptr(f) as usize)).copied()
    }
    /// Da adesso i pezzi di `g` si riconoscono. Lo stampo deve restare vivo per sempre: è il suo indirizzo che conta.
    pub(super) fn born(self, seed: u32, g: &Grid) {
        if let Some((f, _)) = &g.form {
            BORN.lock().unwrap_or_else(|e| e.into_inner()).insert(Arc::as_ptr(f) as usize, (self, seed));
        }
    }
    /// Misure di una casa: larghezza, profondità, piani, se è crollata e il seme delle sue finestre.
    pub fn home(self) -> Option<(f32, f32, i32, bool, u32)> {
        match self {
            Kind::House(k) => {
                let (wide, deep, floors, fallen) = HOUSES[k as usize % 7];
                Some((wide, deep, floors, fallen, k as u32 * 3))
            }
            Kind::Farm => Some((16.0, 8.6, 2, false, 77)),
            _ => None,
        }
    }
    /// Nelle case nate crollate: quanto `p` sta oltre la rottura, in metri. Sotto zero la casa c'è ancora.
    pub fn fallen(self, p: Vec3) -> Option<f32> {
        self.home().filter(|h| h.3).map(|(wide, _, floors, _, seed)| fall(p, wide, floors, seed))
    }
    fn make(self, s: u32) -> Grid {
        match self {
            Kind::Cypress => cypress(s),
            Kind::Poplar => poplar(s),
            Kind::Oak => oak(s),
            Kind::Olive => olive(s),
            Kind::Fir => fir(s),
            Kind::Beech => beech(s, mat::LEAF),
            Kind::Rust => beech(s + 10, mat::LEAF_C),
            Kind::Elder => elder(s),
            Kind::Bush => bush(s, vec3(1.15, 1.0, 1.05)),
            Kind::Hedge => bush(s + 5, vec3(1.45, 1.25, 0.62)),
            Kind::Log => log(s),
            Kind::Stump => stump(s),
            Kind::Bale => bale(),
            Kind::Drywall => drywall(s),
            Kind::Scarecrow => scarecrow(),
            Kind::Well => well(),
            Kind::Stall => stall(s),
            Kind::Fountain => fountain(),
            Kind::House(k) => house(k as u32),
            Kind::Farm => farm(),
            Kind::Barn => barn(),
            Kind::Church => church(),
            Kind::Belfry => belfry(),
            Kind::Snag | Kind::Mossy | Kind::Named(_) | Kind::Trace(..) => unreachable!(),
        }
    }
}

/// Prepara su tutti i processori le forme che servono.
pub fn warm(kinds: impl Iterator<Item = Kind>) {
    let mut todo: Vec<(Kind, u32)> = kinds.flat_map(|k| (0..k.many()).map(move |s| (k, s))).collect();
    todo.sort_by_key(|t| std::cmp::Reverse((t.0.plot().0 * 10.0) as i32));
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(|| {
                while let Some((k, v)) = todo.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    k.grid(*v);
                }
            });
        }
    });
}

fn carve(lo: Vec3, hi: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    Grid::sculpt(lo, hi, size, |p| {
        let (m, d) = f(p);
        (if d < 0.0 { m } else { mat::AIR }, d)
    })
}
fn rnd(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 17, 5), s)
}
/// Gobbe di una chioma: masse grosse coi solchi in mezzo, non rumore fine.
fn tufts(p: Vec3, step: f32, s: u32) -> f32 {
    let q = p / step;
    let a = lump(vec2(q.x + q.y * 0.7, q.z - q.y * 0.4), s);
    let b = lump(vec2(q.y * 1.3 + q.x * 0.3, q.z + q.x * 0.6), s + 1);
    (a + b - 1.0) * step
}
/// Una chioma attorno al legno: dentro le foglie i rami continuano, se no cadendo l'albero non avrebbe ossa.
fn clad(wood: (u8, f32), m: u8, leaf: f32) -> (u8, f32) {
    if wood.1 < 0.0 { (wood.0, wood.1.min(leaf)) } else { add(wood, m, leaf) }
}
/// Un albero: i limiti li danno le palle della chioma, così nessuna resta tagliata.
fn tree(low: f32, balls: &[(Vec3, f32)], step: f32, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    let pad = |r: f32| Vec3::splat(r + 0.62 * step);
    let lo = balls.iter().map(|(c, r)| *c - pad(*r)).fold(Vec3::splat(low), Vec3::min);
    let hi = balls.iter().map(|(c, r)| *c + pad(*r)).fold(Vec3::splat(1.0), Vec3::max);
    carve(lo.with_y(low), hi, size, f)
}
/// Una nuvola di foglie: palle fuse tra loro.
fn crown(p: Vec3, balls: &[(Vec3, f32)], step: f32, s: u32) -> f32 {
    let d = balls.iter().map(|(c, r)| ell(p, *c, vec3(*r, *r * 0.82, *r))).fold(f32::MAX, f32::min);
    if d > step { d } else { d + 0.55 * tufts(p, step, s) + 0.45 * tufts(p, step * 0.42, s + 7) }
}
/// Tronco con le radici che si allargano.
fn trunk(p: Vec3, top: Vec3, bend: Vec3, r: f32) -> f32 {
    let (d, _) = tube(p, -Vec3::Y * 0.4, top * 0.5 + bend, top, r, r * 0.55);
    // dove partono i rami si ingrossa: più sottile di un cubetto si staccherebbe la chioma
    let d = d.min((p - top).length() - r * 0.95);
    let foot = (1.0 - (p.y / (r * 2.6)).clamp(0.0, 1.0)).powi(2);
    let a = p.z.atan2(p.x);
    d - r * 0.55 * foot * (0.6 + 0.4 * (a * 5.0).sin()) + 0.03 * (a * 9.0 + p.y).sin()
}

fn cypress(s: u32) -> Grid {
    let tall = Kind::Cypress.tall(s);
    carve(vec3(-1.3, -0.4, -1.3), vec3(1.3, tall + 0.4, 1.3), 0.16, |p| {
        let t = ((p.y - 0.8) / (tall - 0.8)).clamp(0.0, 1.0);
        // un fuso: pancia bassa, punta lunga
        let r = 0.98 * (1.0 - t).powf(0.62) * (0.62 + 0.38 * (t * 6.0).min(1.0));
        let c = vec2(0.12 * (p.y * 0.8 + s as f32).sin(), 0.10 * (p.y * 0.6).cos());
        let a = (p.z - c.y).atan2(p.x - c.x);
        let flame = 0.07 * (a * 6.0 + p.y * 1.4).sin() + 0.35 * tufts(p, 0.55, s + 3);
        let leaf = ((vec2(p.x, p.z) - c).length() - r + flame).max(0.8 - p.y).max(p.y - tall);
        clad((mat::WOOD, trunk(p, Vec3::Y * 4.0, Vec3::ZERO, 0.20)), mat::LEAF_B, leaf)
    })
}
fn poplar(s: u32) -> Grid {
    let tall = Kind::Poplar.tall(s);
    carve(vec3(-1.9, -0.4, -1.9), vec3(1.9, tall + 0.5, 1.9), 0.19, |p| {
        let t = ((p.y - 1.8) / (tall - 1.8)).clamp(0.0, 1.0);
        let r = 1.45 * (t * PI * 0.92 + 0.22).sin().max(0.0).powf(0.75);
        let c = vec2(0.22 * (p.y * 0.5 + s as f32).sin(), 0.2 * (p.y * 0.43).cos());
        let leaf = ((vec2(p.x, p.z) - c).length() - r + 0.8 * tufts(p, 0.95, s + 3)).max(1.7 - p.y).max(p.y - tall);
        clad((mat::WOOD, trunk(p, Vec3::Y * 8.0, Vec3::ZERO, 0.27)), mat::LEAF, leaf * 0.9)
    })
}
/// Rami che escono dal tronco verso le palle della chioma.
fn limbs(p: Vec3, from: Vec3, balls: &[(Vec3, f32)], r: f32) -> f32 {
    // la punta del corno si assottiglia a zero prima della chioma: la seconda metà resta spessa
    let arm = |c: &Vec3| {
        let mid = from.lerp(*c, 0.5) - Vec3::Y * 0.125;
        horn(p, from, from.lerp(*c, 0.5) - Vec3::Y * 0.25, *c, r).min(cap(p, mid, *c, r * 0.65, r * 0.6))
    };
    balls.iter().map(|(c, _)| arm(c)).fold(f32::MAX, f32::min)
}
fn oak(s: u32) -> Grid {
    let Canopy { fork, balls, bend, thick, arm } = Kind::Oak.canopy(s).unwrap();
    tree(-0.4, &balls, 0.95, 0.20, |p| {
        let wood = trunk(p, fork, bend, thick).min(limbs(p, fork - Vec3::Y * 0.2, &balls, arm));
        clad((mat::WOOD, wood), mat::LEAF, crown(p, &balls, 0.95, s + 31))
    })
}
fn olive(s: u32) -> Grid {
    let Canopy { fork, balls, .. } = Kind::Olive.canopy(s).unwrap();
    tree(-0.4, &balls, 0.55, 0.14, |p| {
        // tronco contorto, spaccato in due
        let a = p.y * 2.2;
        let twist = vec3(a.cos(), 0.0, a.sin()) * 0.11;
        let split = trunk(p - twist, fork, vec3(0.2, 0.0, -0.15), 0.30).min(trunk(p + twist, fork, vec3(-0.1, 0.0, 0.2), 0.26));
        let wood = split.min(limbs(p, fork - Vec3::Y * 0.1, &balls, 0.21));
        clad((mat::WOOD, wood), mat::LEAF_B, crown(p, &balls, 0.55, s + 61))
    })
}
fn fir(s: u32) -> Grid {
    let tall = Kind::Fir.tall(s);
    let floors = 6;
    carve(vec3(-2.7, -0.4, -2.7), vec3(2.7, tall + 0.3, 2.7), 0.20, |p| {
        let far = vec2(p.x, p.z).length();
        let a = p.z.atan2(p.x);
        let mut leaf = f32::MAX;
        for k in 0..floors {
            // palchi a ombrello, sempre più stretti, coi rami che pendono
            let t = k as f32 / floors as f32;
            let base = 2.6 + (tall - 3.4) * t;
            let high = (tall - 2.6) / floors as f32 * 1.75;
            let r = 2.5 * (1.0 - t * 0.80);
            let u = ((p.y - base) / high).clamp(0.0, 1.0);
            let scallop = 0.16 * r * (a * 7.0 + k as f32 * 1.7 + s as f32).sin();
            let cone = (far - (r + scallop) * (1.0 - u).powf(0.9)) * 0.75;
            leaf = leaf.min(cone.max(base - 0.12 * far - p.y).max(p.y - base - high));
        }
        clad((mat::WOOD, trunk(p, Vec3::Y * (tall - 1.0), Vec3::ZERO, 0.34)), mat::LEAF_B, leaf + 0.25 * tufts(p, 0.6, s + 74))
    })
}
/// Albero da bosco: tronco lungo e nudo, chioma in alto. Sotto si cammina e si spara.
fn beech(s: u32, m: u8) -> Grid {
    let Canopy { fork, balls, bend, thick, arm } = woodland(s, m == mat::LEAF_C);
    tree(-0.4, &balls, 0.9, 0.20, |p| {
        let wood = trunk(p, fork, bend, thick).min(limbs(p, fork - Vec3::Y * 0.3, &balls, arm));
        clad((mat::WOOD, wood), m, crown(p, &balls, 0.9, s + 101))
    })
}
fn woodland(s: u32, sick: bool) -> Canopy {
    let h = |k| rnd(k, s + 90);
    let fork = vec3(1.2 * h(1) - 0.6, 5.6 + 1.6 * h(2), 1.2 * h(3) - 0.6);
    let balls: Vec<(Vec3, f32)> = (0..7)
        .map(|k| {
            let a = k as f32 * 2.4 + h(4) * 4.0;
            let out = if k == 0 { 0.2 } else { 1.2 + 0.9 * h(k + 5) };
            let up = if k == 0 { 3.4 } else { 0.5 + 2.4 * h(k + 15) };
            (fork + vec3(a.cos() * out, up, a.sin() * out), (1.25 + 0.45 * h(k + 25)) * if sick { 0.90 } else { 1.0 })
        })
        .collect();
    // la chioma pesa in mezzo al tronco, o l'albero si rovescia da solo
    let heavy: f32 = balls.iter().map(|b| b.1.powi(3)).sum();
    let off = (balls.iter().map(|b| (b.0 - fork) * b.1.powi(3)).sum::<Vec3>() / heavy).with_y(0.0);
    let balls = balls.into_iter().map(|(c, r)| (c - off, r)).collect();
    let bend = vec3(0.8 * h(6) - 0.4, 0.0, 0.8 * h(7) - 0.4);
    Canopy { fork, balls, bend, thick: 0.42 + 0.08 * h(8) + if sick { 0.05 } else { 0.0 }, arm: 0.27 }
}
/// Il patriarca: tronco che tre persone non abbracciano, radici come muri, chioma larga dodici metri.
fn elder(s: u32) -> Grid {
    let Canopy { fork, balls, arm, .. } = Kind::Elder.canopy(s).unwrap();
    tree(-0.6, &balls, 1.4, 0.30, |p| {
        let a = p.z.atan2(p.x);
        let far = vec2(p.x, p.z).length();
        // contrafforti
        let fin = (a * 3.0 + 0.4 * (p.y * 0.8).sin()).cos().abs().powi(3);
        let foot = (1.0 - p.y / 3.6).clamp(0.0, 1.0).powi(2);
        let body = far - (1.15 - 0.055 * p.y) - 1.9 * foot * fin;
        let body = body.max(p.y - fork.y).max(-0.6 - p.y) * 0.7;
        let hollow = ell(p, vec3(0.0, 1.4, 1.5), vec3(0.62, 1.15, 1.2));
        let wood = both(body, -hollow).min(limbs(p, fork - Vec3::Y * 0.6, &balls, arm));
        let leaf = crown(p, &balls, 1.4, s + 141);
        // muschio sul lato in ombra
        let bark = if p.x > 0.3 && p.y < 4.5 && lump(vec2(a * 3.0, p.y), 9) > 0.45 { mat::LEAF_B } else { mat::WOOD };
        clad((bark, wood), mat::LEAF, leaf)
    })
}
fn bush(s: u32, r: Vec3) -> Grid {
    let size = if r.x > 1.3 { 0.15 } else { 0.13 };
    carve(vec3(-r.x - 0.3, -0.2, -r.z - 0.3), vec3(r.x + 0.3, r.y * 1.25 + 0.3, r.z + 0.3), size, |p| {
        let c = Vec3::Y * r.y * 0.45;
        // la siepe è un parallelepipedo tosato male, il cespuglio una palla
        let d = if r.z < 0.8 { bx(p, c, r - vec3(0.0, r.y * 0.35, 0.0), 0.28) } else { ell(p, c, r * vec3(1.0, 0.8, 1.0)) };
        let stem = cap(p, -Vec3::Y * 0.2, Vec3::Y * r.y * 0.6, 0.12, 0.05);
        let leaf = d + 0.75 * tufts(p, 0.5, s + 150);
        clad((mat::WOOD, stem), if s.is_multiple_of(3) { mat::LEAF_B } else { mat::LEAF }, leaf)
    })
}
fn log(s: u32) -> Grid {
    carve(vec3(-2.7, -0.07, -0.75), vec3(2.7, 1.3, 0.75), 0.11, |p| {
        let a = (p.y - 0.36).atan2(p.z);
        let (d, _) = tube(p, vec3(-2.5, 0.36, 0.1), vec3(0.0, 0.42, -0.15), vec3(2.5, 0.30, 0.1), 0.44, 0.32);
        let d = (d + 0.03 * (a * 8.0).sin()).max(p.x.abs() - 2.45 + 0.3 * lump(vec2(p.y, p.z) * 5.0, s));
        let hollow = if s == 1 { cap(p, vec3(-3.0, 0.38, 0.1), vec3(-1.2, 0.4, 0.0), 0.26, 0.20) } else { 9.0 };
        let twig = horn(p, vec3(0.9, 0.5, 0.0), vec3(1.1, 0.9, 0.2), vec3(1.5, 1.15, 0.4), 0.12);
        let moss = both(d - 0.05, 0.62 - p.y + 0.25 * lump(vec2(p.x, p.z) * 1.7, s + 4));
        add((mat::WOOD_X, both(d, -hollow).min(twig)), mat::LEAF_B, both(moss, -hollow))
    })
}
fn stump(s: u32) -> Grid {
    carve(vec3(-1.0, -0.35, -1.0), vec3(1.0, 1.1, 1.0), 0.09, |p| {
        let cut = p.y - 0.62 - 0.25 * lump(vec2(p.x, p.z) * 4.0, s + 160) - 0.18 * p.x;
        (mat::WOOD, trunk(p, Vec3::Y * 2.0, Vec3::ZERO, 0.42).max(cut))
    })
}
fn bale() -> Grid {
    carve(vec3(-0.75, 0.0, -0.85), vec3(0.75, 1.6, 0.85), 0.10, |p| {
        let c = Vec3::Y * 0.78;
        let q = p - c;
        let far = vec2(q.x, q.y).length();
        // arrotolata: la spirale si legge sulle facce
        let roll = groove(((far * 5.0 + q.y.atan2(q.x) / TAU).fract() - 0.5) * 0.2, 0.03, 0.03);
        let d = disc(p, c, Vec3::Z, 0.76, 0.66, 0.08) + if q.z.abs() > 0.5 { roll } else { 0.0 };
        (mat::HAY, d.max(-p.y))
    })
}
fn drywall(s: u32) -> Grid {
    carve(vec3(-1.55, -0.3, -0.42), vec3(1.55, 1.05, 0.42), 0.10, |p| {
        // sassi posati a corsi, ognuno grande a modo suo
        let row = ((p.y + 0.3) / 0.24).floor();
        let x = p.x / 0.42 + 0.5 * (row as i32 % 2) as f32;
        let id = x.floor();
        let h = |k| hash3(IVec3::new(id as i32, row as i32, k), s + 170);
        let edge = (0.5 - (x - id - 0.5).abs()).min(0.0 + (0.5 - ((p.y + 0.3) / 0.24 - row - 0.5).abs()) * 0.6);
        let thick = 0.30 - 0.06 * p.y + 0.06 * h(1);
        let top = 0.72 + 0.16 * h(2) - if h(3) > 0.8 && row > 2.0 { 0.3 } else { 0.0 };
        let d = (p.z.abs() - thick).max(p.y - top).max(p.x.abs() - 1.5);
        (mat::ROCK, d + 0.05 * (1.0 - (edge * 8.0).min(1.0)))
    })
}
fn scarecrow() -> Grid {
    carve(vec3(-1.1, 0.0, -0.45), vec3(1.1, 2.6, 0.45), 0.07, |p| {
        let mut o = (mat::WOOD, cap(p, Vec3::ZERO, Vec3::Y * 2.0, 0.07, 0.06));
        o = add(o, mat::WOOD_X, cap(p, vec3(-1.0, 1.55, 0.0), vec3(1.0, 1.62, 0.0), 0.055, 0.055));
        let rag = 0.05 * (p.x * 14.0).sin();
        o = add(o, mat::SUIT, both(bx(p, vec3(0.0, 1.25, 0.0), vec3(0.34 + 0.12 * (1.5 - p.y), 0.5, 0.18), 0.08), 0.85 + rag * 2.0 - p.y));
        o = add(o, mat::SUIT, bx(p, vec3(0.0, 1.58, 0.0), vec3(0.82, 0.12 + rag * 0.5, 0.13), 0.06));
        o = add(o, mat::HAY, ell(p, vec3(0.0, 1.98, 0.02), vec3(0.23, 0.26, 0.23)));
        o = add(o, mat::LEATHER, disc(p, vec3(0.0, 2.14, 0.0), Vec3::Y, 0.42, 0.04, 0.02));
        add(o, mat::LEATHER, disc(p, vec3(0.0, 2.28, 0.0), Vec3::Y, 0.22, 0.15, 0.06))
    })
}
fn well() -> Grid {
    carve(vec3(-1.3, -0.3, -1.3), vec3(1.3, 3.1, 1.3), 0.10, |p| {
        let far = vec2(p.x, p.z).length();
        let ring = both((far - 1.0).abs() - 0.18, (p.y - 0.3).abs() - 0.62);
        let mut o = (mat::ROCK, ring + 0.03 * (p.z.atan2(p.x) * 11.0).sin());
        for x in [-0.98f32, 0.98] {
            o = add(o, mat::WOOD, bx(p, vec3(x, 1.55, 0.0), vec3(0.09, 1.28, 0.09), 0.02));
        }
        o = add(o, mat::WOOD_X, cap(p, vec3(-1.0, 1.75, 0.0), vec3(1.0, 1.75, 0.0), 0.10, 0.10));
        let y = 2.85 - 0.62 * p.z.abs();
        add(o, mat::TILE, both((p.y - y).abs() - 0.10, both(p.x.abs() - 1.2, p.z.abs() - 1.1)))
    })
}
fn stall(s: u32) -> Grid {
    carve(vec3(-1.7, 0.0, -1.2), vec3(1.7, 2.7, 1.2), 0.09, |p| {
        let mut o = (mat::WOOD_X, bx(p, vec3(0.0, 0.92, 0.25), vec3(1.5, 0.06, 0.70), 0.02));
        for (x, z, h) in [(-1.45, -0.9, 2.45), (1.45, -0.9, 2.45), (-1.45, 0.9, 2.05), (1.45, 0.9, 2.05)] {
            o = add(o, mat::WOOD, bx(p, vec3(x, h * 0.5, z), vec3(0.06, h * 0.5, 0.06), 0.01));
        }
        for x in [-1.3f32, 1.3] {
            o = add(o, mat::WOOD, bx(p, vec3(x, 0.45, 0.25), vec3(0.05, 0.47, 0.5), 0.01));
        }
        // tenda a righe, che pende sul davanti
        let y = 2.28 - 0.22 * p.z - 0.10 * (p.x * 2.1).cos().abs();
        // il telaio sotto la tenda: senza, il telo non arriverebbe da un palo all'altro
        let bars = ((p.z.abs() - 0.45).abs() - 0.45).abs().min((p.x.abs() - 1.45).abs()) - 0.055;
        o = add(o, mat::WOOD_X, both(both(bars, (p.y - y + 0.09).abs() - 0.055), both(p.x.abs() - 1.5, p.z.abs() - 0.96)));
        let cloth = both((p.y - y).abs() - 0.055, both(p.x.abs() - 1.6, p.z.abs() - 1.05));
        let stripe = (p.x * 2.4 + 0.5).floor() as i32 % 2 == 0;
        o = add(o, if stripe { mat::PLASTER_C } else if s == 0 { mat::SUIT } else { mat::STRIPE }, cloth);
        for k in 0..3 {
            let x = k as f32 - 1.0;
            o = add(o, mat::WOOD, bx(p, vec3(x, 1.10, 0.25), vec3(0.34, 0.13, 0.36), 0.02));
            o = add(o, [mat::HAY, mat::TILE, mat::LEAF][(k + s as usize) % 3], ell(p, vec3(x, 1.22, 0.25), vec3(0.30, 0.16, 0.32)));
        }
        o
    })
}
fn fountain() -> Grid {
    carve(vec3(-3.1, -0.3, -3.1), vec3(3.1, 4.3, 3.1), 0.16, |p| {
        let far = vec2(p.x, p.z).length();
        let a = p.z.atan2(p.x);
        // vasca a otto lati
        let k = (a / TAU * 8.0).round() * TAU / 8.0;
        let side = p.x * k.cos() + p.z * k.sin();
        let bowl = both(both(side - 2.75, 2.35 - side), (p.y - 0.25).abs() - 0.58);
        let mut o = (mat::CONCRETE, bowl);
        o = add(o, mat::CONCRETE, both(side - 2.6, (p.y + 0.10).abs() - 0.20));
        o = add(o, mat::WATER, both(side - 2.40, (p.y - 0.36).abs() - 0.16));
        o = add(o, mat::CONCRETE, both(far - (0.42 + 0.10 * (p.y * 3.0).sin()), (p.y - 1.2).abs() - 1.3));
        let cup = both((p.y - 2.04 - 0.47 * ((far - 0.3).max(0.0) / 1.1).powi(2)).abs() - 0.21, far - 1.46);
        // tazza e angelo sporgono: di pietra squadrata, se no l'orlo cade appena nato
        o = add(o, mat::ASHLAR, cup);
        // sopra c'era un angelo: resta fino al petto
        o = add(o, mat::ASHLAR, both(cap(p, vec3(0.0, 2.4, 0.0), vec3(0.1, 3.5, 0.0), 0.36, 0.30), p.y - 3.5 - 0.3 * p.x));
        for s in [-1.0f32, 1.0] {
            let wing = ell(p, vec3(s * 0.62, 3.2, -0.25), vec3(0.46, 0.82, 0.17));
            o = add(o, mat::ASHLAR, if s > 0.0 { wing.max(p.y - 3.3 - 0.4 * p.z) } else { wing });
        }
        o
    })
}

// ------------------------------------------------------------------------ case

/// Che cosa distingue una casa: misure interne del progetto, in metri.
struct Build {
    wide: f32,
    deep: f32,
    floors: i32,
    paint: u8,
    /// Tetto e piani crollati da un lato.
    fallen: bool,
    seed: u32,
}
const STOREY: f32 = 3.0;
const THICK: f32 = 0.42;

/// Un angolo intero manca: si vedono i solai.
fn fall(p: Vec3, wide: f32, floors: i32, seed: u32) -> f32 {
    let (hx, eaves) = (wide * 0.5 - 0.25, floors as f32 * STOREY + 0.2);
    let bite = 0.9 * (lump(vec2(p.x + p.z, p.y) * 0.8, seed + 9) - 0.5) + 0.3 * (lump(vec2(p.x - p.z, p.y) * 2.5, 8) - 0.5);
    vec3(0.62, 0.70, 0.36).normalize().dot(p - vec3(hx * 0.35, eaves * 0.62, 0.0)) + bite
}
impl Build {
    fn eaves(&self) -> f32 {
        self.floors as f32 * STOREY + 0.2
    }
    fn form(&self, p: Vec3) -> (u8, f32) {
        let (hx, hz) = (self.wide * 0.5 - 0.25, self.deep * 0.5 - 0.25);
        let eaves = self.eaves();
        let ridge = eaves + hz * 0.52;
        let slope = ridge - 0.52 * p.z.abs();
        // muri: la scatola meno il dentro, coi timpani sotto il tetto
        let outer = both(p.x.abs() - hx, p.z.abs() - hz);
        let inner = both(p.x.abs() - hx + THICK, p.z.abs() - hz + THICK);
        let wall = both(both(outer, -inner), both(-1.0 - p.y, (p.y - slope) * 0.88));
        // un muro in mezzo, con la sua porta
        let part = both(both((p.x - 0.12 * self.wide).abs() - 0.2, inner), both(p.y - eaves, -1.0 - p.y));
        let part = both(part, -bx(p, vec3(p.x, 1.2, 0.6), vec3(1.0, 1.25, 0.85), 0.0));
        let mut shell = if self.wide > 7.2 { wall.min(part) } else { wall };

        // porte davanti e dietro: larghe quanto basta a uno scorticato
        let front = p.z > 0.0;
        let door = if front { -self.wide * 0.16 } else { self.wide * 0.14 };
        let hole = both(both((p.x - door).abs() - 0.85, p.y - 2.45), -0.15 - p.y);
        let arch = both((vec2(p.x - door, p.y - 1.75).length() - 0.98).max(p.y - 2.75), (p.x - door).abs() - 0.85);
        let gate = both(hole.min(arch), hz - THICK - 0.35 - p.z.abs());
        shell = both(shell, -gate);
        // finestre, a file, con davanzale e persiane
        let n = if self.wide > 8.0 { 3 } else { 2 };
        let step = (self.wide - 1.2) / n as f32;
        let k = ((p.x / step + n as f32 * 0.5).floor()).clamp(0.0, n as f32 - 1.0);
        let wx = (k + 0.5 - n as f32 * 0.5) * step;
        let level = ((p.y - 0.2) / STOREY).floor().clamp(0.0, self.floors as f32 - 1.0);
        let wy = level * STOREY + 1.75;
        let clash = level == 0.0 && (wx - door).abs() < 1.75;
        let blind = hash3(IVec3::new(k as i32, level as i32, front as i32), self.seed + 200) < 0.12;
        let out = p.z.abs() - hz;
        let mut o = (self.paint, shell);
        if !clash && !blind {
            let win = both((p.x - wx).abs() - 0.46, (p.y - wy).abs() - 0.68);
            o.1 = both(o.1, -both(win, hz - THICK - 0.35 - p.z.abs()));
            let sill = bx(vec3(p.x - wx, p.y - wy + 0.76, out), Vec3::ZERO, vec3(0.62, 0.09, 0.14), 0.02);
            o = add(o, mat::CONCRETE, sill);
            let open = hash3(IVec3::new(k as i32, level as i32, 7 + front as i32), self.seed + 210) < 0.7;
            for s in [-1.0f32, 1.0] {
                let x = wx + s * if open { 0.74 } else { 0.23 };
                let slat = 0.02 * (p.y * 28.0).sin();
                let leaf = bx(vec3(p.x - x, p.y - wy, out - 0.05), Vec3::ZERO, vec3(0.23, 0.70, 0.07 + slat), 0.01);
                o = add(o, mat::WOOD, leaf);
            }
        }
        // finestrelle sui fianchi
        for l in 0..self.floors {
            let y = l as f32 * STOREY + 1.9;
            let slit = both((p.z - 0.8).abs() - 0.34, (p.y - y).abs() - 0.45);
            o.1 = both(o.1, -both(slit, hx - THICK - 0.2 - p.x.abs()));
        }
        // pietra allo zoccolo, agli spigoli e attorno alla porta; intonaco caduto a chiazze
        if o.0 == self.paint && o.1 < 0.0 {
            let bare = lump(vec2(p.x + p.z, p.y) * 0.75, self.seed + 5) * 0.65 + lump(vec2(p.x - p.z, p.y) * 2.2, 6) * 0.35;
            let quoin = (p.x.abs() - hx).abs().max((p.z.abs() - hz).abs()) < 0.62 + 0.2 * ((p.y * 2.0).floor() as i32 % 2) as f32;
            let frame = (p.z.abs() - hz).abs() < 0.6 && (p.x - door).abs() < 1.15 && p.y < 2.95;
            if p.y < 0.55 + 0.3 * bare || quoin || frame || bare > 0.70 {
                o.0 = if quoin || frame { mat::CONCRETE } else { mat::STONE };
            }
        }
        // solai di legno sulle travi
        for l in 1..=self.floors {
            let y = l as f32 * STOREY - 0.05;
            let beam = both(((p.x + 40.0) % 1.3 - 0.65).abs() - 0.12, (p.y - y + 0.2).abs() - 0.14);
            let slab = both(beam.min((p.y - y).abs() - 0.10), inner - 0.12);
            // la botola della scala
            let hatch = both((p.x + hx - 1.5).abs() - 0.9, (p.z + hz - 1.6).abs() - 0.9);
            if o.1 > 0.0 {
                o = add(o, mat::WOOD_Z, both(slab, -hatch));
            }
        }
        // le case profonde hanno una fila di pali in mezzo, o i solai cadrebbero
        if self.deep > 7.0 && o.1 > 0.0 {
            let x = ((p.x / 2.6).round() * 2.6).clamp(-hx + 1.0, hx - 1.0);
            o = add(o, mat::WOOD, bx(p, vec3(x, eaves * 0.5 - 0.5, 0.0), vec3(0.16, eaves * 0.5 + 0.5, 0.16), 0.0));
        }
        // tetto a due falde: coppi a file su tavole, che sporgono
        let run = p.y - slope;
        let tile = 0.05 * (p.x * TAU / 0.45).cos() + 0.03 * ((p.z.abs() * 2.2).fract() - 0.5);
        let over = both(p.x.abs() - hx - 0.35, p.z.abs() - hz - 0.55);
        o = add(o, mat::TILE, both((run * 0.88 - 0.20 - tile).abs() - 0.15, over));
        if o.1 > 0.0 {
            let rafter = both(((p.x + 40.0) % 1.3 - 0.65).abs() - 0.10, (run * 0.88 + 0.08).abs() - 0.13);
            o = add(o, mat::WOOD_Z, both(rafter, over + 0.1));
        }
        o = add(o, mat::TILE, both(cap(p, vec3(-hx - 0.35, ridge + 0.32, 0.0), vec3(hx + 0.35, ridge + 0.32, 0.0), 0.17, 0.17), over));
        // comignolo
        let c = vec3(hx * 0.55, ridge + 0.2, -hz * 0.35);
        o = add(o, mat::STONE, bx(p, c, vec3(0.38, 1.0, 0.32), 0.03));
        o = add(o, mat::TILE, bx(p, c + Vec3::Y * 1.1, vec3(0.50, 0.09, 0.44), 0.02));
        if self.fallen {
            o.1 = both(o.1, fall(p, self.wide, self.floors, self.seed));
        }
        o
    }
    fn grid(&self) -> Grid {
        let (x, z) = (self.wide * 0.5 + 0.4, self.deep * 0.5 + 0.5);
        let high = self.eaves() + z * 0.52 + 1.9;
        carve(vec3(-x, -1.0, -z), vec3(x, high, z), 0.20, |p| self.form(p))
    }
}

fn house(k: u32) -> Grid {
    let (wide, deep, floors, fallen) = HOUSES[k as usize % 7];
    let paint = [mat::PLASTER, mat::PLASTER_B, mat::PLASTER_C][(k / 7 + k) as usize % 3];
    Build { wide, deep, floors, paint, fallen, seed: k * 3 }.grid()
}
fn farm() -> Grid {
    Build { wide: 16.0, deep: 8.6, floors: 2, paint: mat::PLASTER, fallen: false, seed: 77 }.grid()
}
/// Fienile: pilastri di mattoni, tetto, e il fieno dentro fino al soffitto.
fn barn() -> Grid {
    let (hx, hz) = (6.0, 3.6);
    carve(vec3(-6.9, -1.0, -4.5), vec3(6.9, 8.2, 4.5), 0.20, |p| {
        let slope = 7.2 - 0.58 * p.z.abs();
        let px = ((p.x / 4.0).round().clamp(-1.0, 1.0) * 4.0 + p.x.signum() * 2.0).clamp(-hx, hx);
        let post = both(both((p.x - px).abs() - 0.46, (p.z.abs() - hz).abs() - 0.46), both(p.y - slope, -1.0 - p.y));
        let back = both(both((p.z + hz).abs() - 0.22, p.x.abs() - hx), both(p.y - slope, -1.0 - p.y));
        // muro a gelosia: mattoni un sì e un no
        let lattice = both(((p.x * 2.5).rem_euclid(1.0) - 0.5).abs() * 0.4 - 0.11, ((p.y * 2.5).rem_euclid(1.0) - 0.5).abs() * 0.4 - 0.11);
        let back = if (1.6..4.4).contains(&p.y) { both(back, -lattice) } else { back };
        let mut o = (mat::STONE, post.min(back));
        for y in [4.75f32] {
            o = add(o, mat::WOOD_X, both(both((p.y - y).abs() - 0.17, (p.z.abs() - hz).abs() - 0.18), p.x.abs() - hx - 0.2));
        }
        // il colmo sta a più di tre metri dai pilastri: senza ritti in mezzo cadrebbe
        for x in [-6.0f32, -2.0, 2.0, 6.0] {
            o = add(o, mat::WOOD_Z, both(both((p.x - x).abs() - 0.16, (p.y - 4.8).abs() - 0.18), p.z.abs() - hz - 0.1));
            o = add(o, mat::WOOD, both(bx(p, vec3(x, 3.2, 0.0), vec3(0.16, 4.2, 0.16), 0.0), p.y - slope));
        }
        let over = both(p.x.abs() - hx - 0.6, p.z.abs() - hz - 0.7);
        let tile = 0.05 * (p.x * TAU / 0.45).cos();
        o = add(o, mat::TILE, both(((p.y - slope) * 0.9 - 0.16 - tile).abs() - 0.16, over));
        o = add(o, mat::WOOD_X, both(((p.y - slope) * 0.9 + 0.08).abs() - 0.12, both(over, ((p.z.abs() + 0.4) % 1.2 - 0.6).abs() - 0.12)));
        let heap = 3.3 - 0.8 * lump(vec2(p.x, p.z) * 0.7, 7) - 0.10 * (p.z + 3.2).powi(2);
        add(o, mat::HAY, both(both((p.x + 1.9).abs() - 3.6, (p.z + 1.6).abs() - 1.9), both(p.y - heap, -1.0 - p.y)))
    })
}
/// Chiesa di campagna: navata alta, facciata a capanna, rosone, portone e abside. Dentro è vuota e grande.
fn church() -> Grid {
    let (hx, hz) = (5.6, 10.4);
    carve(vec3(-6.4, -1.0, -11.8), vec3(6.4, 14.4, 11.4), 0.25, |p| {
        let slope = 12.0 - 0.72 * p.x.abs();
        let outer = both(p.x.abs() - hx, p.z.abs() - hz);
        let inner = both(p.x.abs() - hx + 0.65, p.z.abs() - hz + 0.65);
        // la facciata sale sopra il tetto
        let lift = if p.z > hz - 0.8 { 0.9 } else { 0.0 };
        let mut wall = both(both(outer, -inner), both(-1.0 - p.y, (p.y - slope - lift) * 0.8));
        let door = both(p.x.abs() - 1.35, p.y - 3.0).min(vec2(p.x, p.y - 3.0).length() - 1.35);
        wall = both(wall, -both(both(door, hz - 1.4 - p.z), -0.15 - p.y));
        let rose = vec2(p.x, p.y - 7.4).length();
        let spokes = (p.x.atan2(p.y - 7.4) * 4.0).cos().abs() * rose - 0.10;
        let eye = both(both(rose - 1.35, hz - 1.4 - p.z), -(spokes.min(rose - 0.3)));
        wall = both(wall, -eye);
        // finestre alte sui fianchi, e una porta laterale
        let k = ((p.z / 4.0).round()).clamp(-2.0, 2.0) * 4.0;
        let tall = both((p.z - k).abs() - 0.5, (p.y - 5.4).abs() - 1.6).min(vec2(p.z - k, p.y - 7.0).length() - 0.5);
        wall = both(wall, -both(tall, hx - 1.4 - p.x.abs()));
        let side = both(both((p.z + 6.0).abs() - 0.9, p.y - 2.5), both(-0.15 - p.y, hx - 1.4 - p.x.abs()));
        wall = both(wall, -side);
        // abside tonda
        let q = vec2(p.x, p.z + hz);
        let apse = both(both((q.length() - 1.6).abs() - 0.35, p.z + hz), both(p.y - 5.0, -1.0 - p.y));
        // lesene
        let rib = both(both((p.z - k - 2.0).abs() - 0.35, (p.x.abs() - hx - 0.1).abs() - 0.28), both(p.y - 7.4, if p.z < -4.0 { 3.0 } else { -1.0 } - p.y));
        let bare = lump(vec2(p.x + p.z, p.y) * 0.5, 12) * 0.7 + lump(vec2(p.x - p.z, p.y) * 1.8, 13) * 0.3;
        let skin = if p.y < 0.9 + bare || bare > 0.68 || rose < 1.75 && p.z > hz - 1.0 { mat::STONE } else { mat::PLASTER_C };
        let mut o = (skin, wall.min(apse));
        o = add(o, mat::CONCRETE, rib);
        o = add(o, mat::CONCRETE, both(both((p.z - hz).abs() - 0.35, (door - 0.25).abs() - 0.25), both(-1.0 - p.y, p.y - 4.8)));
        // capriate e tetto
        let truss = both((p.z - k).abs() - 0.18, both(inner - 0.3, (p.y - 7.9).abs() - 0.22));
        let king = both(both((p.z - k).abs() - 0.16, p.x.abs() - 0.18), both(7.8 - p.y, p.y - slope));
        // lunghe dieci metri: di legno comune cederebbero in mezzo appena nate
        o = add(o, mat::BEAM, truss);
        o = add(o, mat::BEAM, king);
        let over = both(p.x.abs() - hx - 0.6, both(p.z - hz + 0.6, -hz - 0.5 - p.z));
        let tile = 0.06 * (p.z * TAU / 0.6).cos();
        o = add(o, mat::TILE, both(((p.y - slope) * 0.81 - 0.2 - tile).abs() - 0.20, over));
        if o.1 > 0.0 {
            o = add(o, mat::WOOD_X, both(((p.y - slope) * 0.81 + 0.10).abs() - 0.14, both(over, ((p.z + 40.0) % 1.6 - 0.8).abs() - 0.14)));
        }
        // croce sulla facciata
        o = add(o, mat::IRON, bx(p, vec3(0.0, 13.4, hz - 0.35), vec3(0.13, 0.95, 0.13), 0.0));
        o = add(o, mat::IRON, bx(p, vec3(0.0, 13.6, hz - 0.35), vec3(0.5, 0.13, 0.13), 0.0));
        // banchi
        if o.1 > 0.0 && p.z < 6.5 && p.z > -4.5 {
            let z = (p.z + 40.0) % 1.7 - 0.85;
            let seat = both((p.y - 0.5).abs() - 0.10, z.abs() - 0.28).min(both((p.y - 0.75).abs() - 0.40, (z + 0.28).abs() - 0.09));
            let legs = both((p.x.abs() - 2.6).abs() - 1.5, both(z.abs() - 0.28, (p.y - 0.15).abs() - 0.4));
            let ends = both(((p.x.abs() - 2.6).abs() - 1.4).abs() - 0.12, legs);
            o = add(o, mat::WOOD_X, both(seat, (p.x.abs() - 2.6).abs() - 1.5).min(ends));
        }
        o
    })
}
/// Campanile: ventisei metri. Da lontano è l'unica cosa che esce dalla nebbia.
fn belfry() -> Grid {
    carve(vec3(-3.1, -1.0, -3.1), vec3(3.1, 27.4, 3.1), 0.25, |p| {
        let half = 2.5 - 0.012 * p.y;
        let far = p.x.abs().max(p.z.abs());
        let shell = both(both(far - half, half - 0.7 - far), both(-1.0 - p.y, p.y - 21.6));
        // la cella delle campane: archi sui quattro lati
        let (u, v) = if p.x.abs() > p.z.abs() { (p.z, p.x) } else { (p.x, p.z) };
        let arch = both(u.abs() - 1.05, (p.y - 18.2).abs() - 1.5).min(vec2(u, p.y - 19.7).length() - 1.05);
        let mut wall = both(shell, -both(arch, half - 1.2 - v.abs()));
        let slit = both(u.abs() - 0.22, ((p.y - 1.5).rem_euclid(5.0) - 2.5).abs() - 0.7);
        wall = both(wall, -both(both(slit, half - 1.2 - v.abs()), both(p.y - 15.0, 3.5 - p.y)));
        let door = both(both(p.x.abs() - 0.75, p.y - 2.4), both(-0.15 - p.y, half - 1.2 - p.z));
        wall = both(wall, -door);
        let bare = lump(vec2(p.x + p.z, p.y) * 0.45, 22) * 0.65 + lump(vec2(p.x - p.z, p.y) * 1.6, 23) * 0.35;
        let mut o = (if p.y < 5.0 + 3.0 * bare || bare > 0.66 { mat::ROCK } else { mat::PLASTER }, wall);
        // cornici
        for y in [5.4f32, 10.6, 15.8, 21.6] {
            o = add(o, mat::CONCRETE, both(both(far - half - 0.22, half - 0.6 - far), (p.y - y).abs() - 0.22));
        }
        // cuspide a quattro falde
        let r = (2.75 * (1.0 - (p.y - 21.8) / 4.6)).max(0.0);
        let roof = both(far - r, both(21.7 - p.y, p.y - 26.2)) * 0.85;
        o = add(o, mat::TILE, both(roof, -(roof + 0.45)));
        for y in [5.4f32, 10.6, 15.9] {
            let plank = both((p.y - y).abs() - 0.13, both(far - half + 0.5, -both((p.x - 1.0).abs() - 0.6, (p.z - 1.0).abs() - 0.6)));
            o = add(o, mat::WOOD_X, plank);
        }
        // la campana, appesa a una trave
        o = add(o, mat::WOOD_X, both(both((p.y - 20.3).abs() - 0.18, p.z.abs() - 0.18), p.x.abs() - half + 0.4));
        let b = vec2(p.x, p.z).length();
        let lip = 0.42 + 0.42 * ((20.0 - p.y) / 1.7).clamp(0.0, 1.0).powi(2);
        o = add(o, mat::BRASS, both(both((b - lip).abs() - 0.14, (p.y - 19.2).abs() - 0.95), -9.0).min(both(b - 0.45, (p.y - 20.05).abs() - 0.15)));
        o = add(o, mat::IRON, cap(p, vec3(0.0, 25.9, 0.0), vec3(0.0, 27.2, 0.0), 0.12, 0.12));
        o
    })
}
