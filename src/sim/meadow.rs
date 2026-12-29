//! Ciò che cresce per terra: grano, mais, girasoli, vigne, felci. Una casella ogni mezzo metro, e ognuna ricorda che cosa
//! le è successo: calpestata, falciata, bruciata. Dove è passato un branco resta la scia.
use super::soil::{GRAIN, HALF, PATCHES, Soil, lump};
use super::voxel::{hash3, mat};
use super::{DT, Ev, Out, World};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Crop {
    None,
    Wheat,
    Stubble,
    Corn,
    Sun,
    Vine,
    Grass,
    Greens,
    /// Un oliveto: le piante sono vere, qui sotto cresce solo erba.
    Olives,
    Fern,
    Reed,
    /// Qualunque cosa fosse, il nido l'ha seccata.
    Dead,
}
use Crop::*;
impl Crop {
    pub fn of(cell: u8) -> Crop {
        const ALL: [Crop; 12] = [None, Wheat, Stubble, Corn, Sun, Vine, Grass, Greens, Olives, Fern, Reed, Dead];
        ALL[(cell & 15).min(11) as usize]
    }
    /// Metri tra un filare e l'altro; zero se è seminato a tappeto.
    pub fn rows(self) -> f32 {
        match self {
            Corn => 1.0,
            Sun => 1.1,
            Vine => 2.6,
            Greens => 1.2,
            Stubble => 0.9,
            _ => 0.0,
        }
    }
    pub fn tall(self) -> f32 {
        match self {
            None | Olives => 0.0,
            Wheat => 0.95,
            Stubble => 0.16,
            Corn => 2.25,
            Sun => 1.75,
            Vine => 1.75,
            Grass => 0.42,
            Greens => 0.34,
            Fern => 0.62,
            Reed => 1.9,
            Dead => 0.55,
        }
    }
    /// Che cosa schizza quando la si taglia.
    pub fn chaff(self) -> u8 {
        match self {
            Wheat | Stubble | Dead => mat::WHEAT,
            Sun => mat::PETAL,
            _ => mat::STALK,
        }
    }
    /// Quanto facilmente il fuoco passa da una casella all'altra.
    fn dry(self) -> f32 {
        match self {
            Wheat => 0.85,
            Stubble | Dead => 0.75,
            Corn | Sun | Reed => 0.42,
            Grass => 0.36,
            Fern => 0.22,
            Vine => 0.30,
            _ => 0.0,
        }
    }
    /// Cresce proprio in questo punto? `side` sono i metri di traverso ai filari.
    pub fn grows(self, p: Vec2, side: f32, seed: u32) -> bool {
        if self == None || self == Olives {
            return false;
        }
        // qualche buco: nessun campo viene su perfetto
        let bald = lump(p / 5.0, seed + 95) * 0.7 + lump(p / 1.4, seed + 96) * 0.3;
        let step = self.rows();
        let row = step == 0.0 || ((side / step).rem_euclid(1.0) - 0.5).abs() * step < 0.27;
        row && bald > if self == Grass { 0.38 } else { 0.22 }
    }
}

pub const FLAT: u8 = 16;
pub const CUT: u8 = 32;
pub const BURNT: u8 = 64;
/// Caselle lungo il lato di un riquadro da disegnare, e riquadri per lato della zona.
pub const TILE: usize = 16;
pub const TILES: usize = PATCHES / TILE;
/// Caselle che bruciano insieme al massimo, e secondi di fiamma di una casella.
const BLAZE: usize = 220;
const BURN: f32 = 1.9;

#[derive(Default)]
pub struct Meadow {
    /// Che cosa cresce in ogni casella, e in che stato è. Vuoto dove non c'è un bioma.
    pub cells: Vec<u8>,
    /// Quante volte è cambiato ogni riquadro.
    pub revs: Vec<u32>,
    fire: Vec<(u32, f32)>,
}

impl Meadow {
    pub fn new(cells: Vec<u8>) -> Meadow {
        Meadow { cells, revs: vec![0; TILES * TILES], fire: vec![] }
    }
    pub fn at(&self, p: Vec3) -> u8 {
        Soil::patch(vec2(p.x, p.z)).and_then(|i| self.cells.get(i)).copied().unwrap_or(0)
    }
    fn mark(&mut self, i: usize, flag: u8) {
        self.cells[i] |= flag;
        self.revs[i % PATCHES / TILE + i / PATCHES / TILE * TILES] += 1;
    }
    /// Il terreno sotto è cambiato in questo rettangolo: ciò che ci cresce va rimesso alla sua quota.
    pub fn sink(&mut self, lo: Vec2, hi: Vec2) {
        if self.revs.is_empty() {
            return;
        }
        let at = |v: f32| (((v + HALF) / (GRAIN * TILE as f32)).max(0.0) as usize).min(TILES - 1);
        for (x, z) in (at(lo.y)..=at(hi.y)).flat_map(|z| (at(lo.x)..=at(hi.x)).map(move |x| (x, z))) {
            self.revs[x + z * TILES] += 1;
        }
    }
    /// Le caselle entro `r` da un punto.
    fn round(&self, p: Vec3, r: f32) -> impl Iterator<Item = usize> + use<> {
        let q = (vec2(p.x, p.z) + HALF) / GRAIN;
        let k = r / GRAIN;
        let empty = self.cells.is_empty();
        let (lo, hi) = ((q - k).floor().max(Vec2::ZERO).as_uvec2(), (q + k).floor().max(Vec2::ZERO).as_uvec2());
        let top = PATCHES as u32 - 1;
        (lo.y..=hi.y.min(top)).flat_map(move |z| (lo.x..=hi.x.min(top)).map(move |x| (x, z))).filter_map(move |(x, z)| {
            let c = vec2(x as f32 + 0.5, z as f32 + 0.5);
            (!empty && c.distance(q) <= k.max(0.71)).then_some(x as usize + z as usize * PATCHES)
        })
    }
    fn center(i: usize) -> Vec2 {
        vec2((i % PATCHES) as f32 + 0.5, (i / PATCHES) as f32 + 0.5) * GRAIN - HALF
    }
    /// Qualcosa di enorme ci striscia sopra: non resta nemmeno lo stelo.
    pub fn plough(&mut self, p: Vec3) {
        if let Some(i) = Soil::patch(vec2(p.x, p.z)).filter(|i| self.cells.get(*i).is_some_and(|c| *c != 0)) {
            self.cells[i] = 0;
            self.mark(i, 0);
        }
    }
    /// Ci si cammina sopra. Le vigne hanno il filo: restano su.
    pub fn tread(&mut self, p: Vec3, r: f32) {
        for i in self.round(p, r) {
            let c = self.cells[i];
            if c != 0 && c & (FLAT | CUT | BURNT) == 0 && !matches!(Crop::of(c), Vine | Stubble) {
                self.mark(i, FLAT);
            }
        }
    }
    /// Falcia tutto entro `r`, dove `on` dice di sì. Ritorna che cosa ha tagliato.
    pub fn mow(&mut self, p: Vec3, r: f32, on: impl Fn(Vec2) -> bool) -> Vec<(Vec2, Crop)> {
        let mut got = vec![];
        for i in self.round(p, r) {
            let c = self.cells[i];
            if c != 0 && c & (CUT | BURNT) == 0 && on(Meadow::center(i)) {
                got.push((Meadow::center(i), Crop::of(c)));
                self.mark(i, CUT);
            }
        }
        got
    }
    /// Dà fuoco a ciò che c'è entro `r`.
    pub fn kindle(&mut self, p: Vec3, r: f32) {
        for i in self.round(p, r).collect::<Vec<_>>() {
            self.light(i);
        }
    }
    fn light(&mut self, i: usize) {
        let c = self.cells[i];
        if self.fire.len() < BLAZE && c != 0 && c & BURNT == 0 && Crop::of(c).dry() > 0.0 {
            self.mark(i, BURNT);
            self.fire.push((i as u32, 0.0));
        }
    }
    /// Il fuoco avanza. Ritorna dove ci sono fiamme.
    fn blaze(&mut self, soil: &Soil, tick: u32, air: &super::clime::Air) -> Vec<Vec3> {
        const EACH: u32 = 6;
        if self.fire.is_empty() || !tick.is_multiple_of(EACH) {
            return vec![];
        }
        let mut next = vec![];
        for (i, t) in &mut self.fire {
            let was = *t;
            *t += DT * EACH as f32;
            // a metà della sua vita ogni casella prova una volta ad accendere le vicine
            if was < BURN * 0.4 && *t >= BURN * 0.4 {
                let (x, z) = ((*i as usize % PATCHES) as i32, (*i as usize / PATCHES) as i32);
                for (k, d) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)].into_iter().enumerate() {
                    let (x, z) = (x + d.0, z + d.1);
                    let ok = x > 0 && z > 0 && x < PATCHES as i32 - 1 && z < PATCHES as i32 - 1;
                    if ok {
                        let j = x as usize + z as usize * PATCHES;
                        // il fuoco corre col vento e fatica contro; la pioggia lo spegne
                        let with = air.wind.dot(vec2(d.0 as f32, d.1 as f32).normalize());
                        let wind = (0.95 + 0.5 * with).clamp(0.25, 1.75) * (1.0 - 0.9 * air.rain);
                        if hash3(IVec3::new(x, k as i32, z), tick / 97) < Crop::of(self.cells[j]).dry() * wind * 0.55 {
                            next.push(j);
                        }
                    }
                }
            }
        }
        self.fire.retain(|f| f.1 < BURN);
        next.into_iter().for_each(|j| self.light(j));
        let step = (self.fire.len() / 26).max(1);
        let from = (tick / EACH) as usize % step;
        let high = |c: u8| Crop::of(c).tall() * 0.35 + 0.1;
        let at = |i: u32| {
            let p = Meadow::center(i as usize);
            soil.bare_on(vec3(p.x, 0.0, p.y)) + Vec3::Y * high(self.cells[i as usize])
        };
        self.fire.iter().skip(from).step_by(step).map(|f| at(f.0)).collect()
    }
}

impl World {
    /// Taglia ciò che cresce attorno a un punto, e ne fa volare i pezzi.
    pub(super) fn cut_grass(&mut self, at: Vec3, r: f32, dir: Vec3, force: f32, on: impl Fn(Vec2) -> bool, out: &mut Out) {
        if self.meadow.cells.is_empty() || (at.y - self.soil.bare(at)).abs() > r + 1.6 {
            return;
        }
        let got = self.meadow.mow(at, r, on);
        if got.is_empty() {
            return;
        }
        let step = (got.len() / 22).max(1);
        let cells = got.iter().step_by(step).flat_map(|(p, c)| {
            let foot = self.soil.bare_on(vec3(p.x, 0.0, p.y));
            (0..3).map(move |k| (foot + Vec3::Y * c.tall() * (0.3 + 0.3 * k as f32), c.chaff()))
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.065, dir, force });
    }

    /// Passi nell'erba alta, e il fuoco che cammina da solo. Ritorna dove ci sono fiamme.
    pub(super) fn run_meadow(&mut self) -> Vec<Vec3> {
        if self.meadow.cells.is_empty() {
            return vec![];
        }
        let t = self.tick;
        let m = &mut self.meadow;
        // chi pesa poco le piega soltanto (`view/wake.rs`): se le stendesse, dopo un'orda il campo non nasconderebbe più niente
        let mine = |k: usize| (k as u32 + t).is_multiple_of(8);
        let feet = self.hoard.iter().enumerate().filter(|f| mine(f.0)).map(|f| (f.1.pos, 1.3));
        for (p, r) in feet {
            if p.y - self.soil.bare(p) < 0.5 {
                m.tread(p, r);
            }
        }
        m.blaze(&self.soil, t, &self.air)
    }
}
