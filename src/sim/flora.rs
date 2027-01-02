//! Alberi, case e tutto ciò che un bioma mette sopra la terra. Ogni forma si fa una volta sola in poche varianti: le
//! migliaia di copie di una zona la condividono finché nessuno le rompe.
//!
//! Niente qui è scenografia: un tronco si taglia e l'albero cade, un muro si sfonda, il fieno brucia.
use super::home::Design;
use super::lair::{self, sound};
use super::model::{add, both, bx, cap, disc, ell, groove, horn, tube};
use super::outpost;
use super::parish::{Barn, Belfry, Church};
use super::prop::Prop;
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
    /// Le case del borgo e le cascine: quale progetto (`home.rs`).
    House(u32),
    Farm(u32),
    /// Fienile, chiesa e campanile: il numero sceglie le misure (`parish.rs`).
    Barn(u32),
    Church(u32),
    Belfry(u32),
    /// Una struttura dei luoghi (`places.rs`), col nome che ha in `outpost::kept`.
    Named(&'static str),
    /// Una traccia di chi c'era (`traces.rs`): quale, e in che stato.
    Trace(&'static str, u8),
}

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
/// Quanto è buona la muratura di ogni casa, perché da intatta stia su: vedi `Kind::grid`.
static FIRMS: std::sync::LazyLock<Mutex<HashMap<(Kind, u32), f32>>> = std::sync::LazyLock::new(Default::default);
const FIRM: [f32; 6] = [1.0, 1.25, 1.6, 2.0, 2.6, 3.5];
/// Quante volte più del solito regge la muratura di questa casa.
pub fn firm(g: &Grid) -> f32 {
    let firms = FIRMS.lock().unwrap_or_else(|e| e.into_inner());
    Kind::of(g).and_then(|k| firms.get(&k).copied()).unwrap_or(1.0)
}

impl Kind {
    /// Quanto spazio occupa a terra: larghezza e profondità.
    pub fn plot(self) -> (f32, f32) {
        match self {
            Kind::House(_) | Kind::Farm(_) => Design::of(self).unwrap().plot.into(),
            Kind::Barn(n) => Barn::of(n).plot(),
            Kind::Church(n) => Church::of(n).plot(),
            Kind::Belfry(n) => Belfry::of(n).plot(),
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
            Kind::House(_) | Kind::Farm(_) | Kind::Barn(_) | Kind::Church(_) | Kind::Belfry(_) | Kind::Fountain | Kind::Well | Kind::Stall | Kind::Bale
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
            Kind::House(_) | Kind::Farm(_) | Kind::Barn(_) | Kind::Church(_) | Kind::Belfry(_) => 1.0,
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
        if let Some(g) = DONE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().get(&(self, seed)) {
            return g.clone();
        }
        // si modella senza tenere chiusa la porta: `warm` ne fa molte insieme
        let raw = self.make(seed);
        // ciò che non regge si toglie da solo: se è tanto, la forma è disegnata male
        #[cfg(test)]
        let whole = raw.count;
        let mut g = sound(raw);
        // le case sono sempre diverse e nessuno le ha guardate prima. Chi le ha costruite i muri li ha scelti perché reggessero:
        // dove il progetto è ardito la pietra è migliore, quel tanto che basta. Solo ciò che non regge nemmeno così si leva
        for k in 0..if self.own() { FIRM.len() + 3 } else { 0 } {
            let mut p = Prop::new(0, Vec3::ZERO, 0.0, g.clone());
            p.firm = FIRM[k.min(FIRM.len() - 1)];
            let c = p.check();
            if c.loose.is_empty() && c.crushed.is_empty() {
                FIRMS.lock().unwrap_or_else(|e| e.into_inner()).insert((self, seed), p.firm);
                break;
            }
            if k < FIRM.len() - 1 {
                continue;
            }
            c.loose.into_iter().chain(c.crushed).for_each(|i| _ = g.remove(i));
            g = sound(g);
        }
        let g = g.stamp();
        #[cfg(test)]
        assert!(g.count as f32 > whole as f32 * 0.93, "{self:?} {seed}: restano {} cubetti su {whole}", g.count);
        let g = DONE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().entry((self, seed)).or_insert(g).clone();
        // finché sta in `DONE` lo stampo è vivo: il suo indirizzo lo riconosce
        self.born(seed, &g);
        g
    }
    /// Da che stampo viene un pezzo, anche rotto o staccato.
    pub fn of(g: &Grid) -> Option<(Kind, u32)> {
        let (f, _) = g.form.as_ref()?;
        BORN.lock().unwrap_or_else(|e| e.into_inner()).get(&(Arc::as_ptr(f) as usize)).copied()
    }
    /// Da adesso i pezzi di `g` si riconoscono. Lo stampo deve restare vivo finché sta in `BORN`: è il suo indirizzo che conta.
    pub(super) fn born(self, seed: u32, g: &Grid) {
        if let Some((f, _)) = &g.form {
            BORN.lock().unwrap_or_else(|e| e.into_inner()).insert(Arc::as_ptr(f) as usize, (self, seed));
        }
    }
    /// Di quelli che ogni zona si fa da sé.
    pub fn own(self) -> bool {
        matches!(self, Kind::House(_) | Kind::Farm(_) | Kind::Barn(_) | Kind::Church(_) | Kind::Belfry(_))
    }
    /// Il progetto, se è una casa.
    pub fn home(self) -> Option<&'static Design> {
        Design::of(self)
    }
    /// Nelle case nate crollate: quanto `p` sta oltre la rottura, in metri. Sotto zero la casa c'è ancora.
    pub fn fallen(self, p: Vec3) -> Option<f32> {
        self.home()?.gone(p)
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
            Kind::House(_) | Kind::Farm(_) => self.home().unwrap().grid(),
            Kind::Barn(n) => Barn::of(n).grid(),
            Kind::Church(n) => Church::of(n).grid(),
            Kind::Belfry(n) => Belfry::of(n).grid(),
            Kind::Snag | Kind::Mossy | Kind::Named(_) | Kind::Trace(..) => unreachable!(),
        }
    }
}
/// Gli stampi già fatti.
static DONE: Mutex<Option<HashMap<(Kind, u32), Grid>>> = Mutex::new(None);

/// Butta le case delle zone passate, che non torneranno: ogni zona ha le sue, e tenerle tutte riempirebbe la memoria.
/// Quelle di cui in giro c'è ancora un pezzo restano, o il pezzo non saprebbe più da dove viene.
fn forget(keep: &[(Kind, u32)]) {
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut born = BORN.lock().unwrap_or_else(|e| e.into_inner());
    done.get_or_insert_default().retain(|who, g| {
        let Some((f, _)) = &g.form else { return true };
        let stay = !who.0.own() || keep.contains(who) || Arc::strong_count(f) > 1;
        if !stay {
            born.remove(&(Arc::as_ptr(f) as usize));
        }
        stay
    });
}

/// Piante, cose e posti che tornano in ogni zona, case escluse. Dopo, le forme dei posti stanno in `outpost::all`.
pub fn common(work: usize) -> Vec<Grid> {
    use Kind::*;
    let kinds = [
        Cypress, Poplar, Oak, Olive, Fir, Beech, Rust, Elder, Snag, Bush, Hedge, Log, Stump, Mossy, Bale, Drywall, Scarecrow, Well, Stall, Fountain,
    ];
    let todo: Vec<(Kind, u32)> = kinds.into_iter().flat_map(|k| (0..k.many()).map(move |s| (k, s))).collect();
    carve_all(&todo, work);
    for (name, many, _) in super::traces::TRACES {
        (0..many).for_each(|s| _ = super::traces::sample(name, s));
    }
    for s in outpost::MIX.into_iter().map(|m| m.0).chain((1..5).map(outpost::Spot::Yard)) {
        s.build(0);
    }
    for p in super::scape::Biome::ALL.into_iter().flat_map(super::places::Place::of) {
        p.build(0);
    }
    todo.into_iter().map(|(k, s)| k.grid(s)).collect()
}
/// Prepara su tutti i processori le forme che servono.
pub fn warm(kinds: impl Iterator<Item = Kind>) {
    let mut todo: Vec<(Kind, u32)> = kinds.flat_map(|k| (0..k.many()).map(move |s| (k, s))).collect();
    forget(&todo);
    todo.sort_by_key(|t| std::cmp::Reverse((t.0.plot().0 * 10.0) as i32));
    carve_all(&todo, std::thread::available_parallelism().map_or(2, |n| n.get()));
}
fn carve_all(todo: &[(Kind, u32)], work: usize) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..work {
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
        let top = 0.70 + 0.06 * h(2);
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

