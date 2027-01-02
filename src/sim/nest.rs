//! I nidi: grandi grappoli di stanze e gallerie, coperti di sporco, dove i nemici risalgono dalle gole.
//!
//! Prima si assalta: ogni gola morta smette di generare, e lo sporco della sua zona secca. Poi si purifica:
//! quando le gole sono morte e lo sporco è poco, la zona si libera da sola. Finché una gola è viva, attorno a
//! lei lo sporco torna.
//!
//! Sono di tre tipi (`Kind`). Le piante stanno in `plan.rs`, le forme in `lair.rs`, le gole in `throat.rs`.
use super::flayed::flat;
use super::lair::Thing;
use super::plan::{End, Plan, Room};
use super::soil::{Soil, lump};
use super::throat::{Throat, facing};
use super::voxel::{Grid, hash3, mat};
use super::{DT, Ev, Mode, Out, Snd, World, lair};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Lato di una casella di sporco, in metri.
pub const CELL: f32 = 0.25;
/// Caselle per lato di un riquadro: la grafica rifà solo i riquadri cambiati.
pub const TILE: usize = 20;
/// Chi sta in pieno sullo sporco: quanto più corre, e quanta parte di ogni colpo gli scivola via.
pub const FED: (f32, f32) = (0.35, 0.40);
/// Il colpo che arriva a chi lo sporco nutre.
pub(super) fn dulled(shot: &super::Shot, fed: f32) -> super::Shot {
    super::Shot { power: shot.power * (1.0 - FED.1 * fed), ..*shot }
}
/// Larghezza di una chiazza, in metri; quanto ne può restare perché il resto salti via; sotto quanto sporco, in metri
/// quadri, non conta.
const PATCH: f32 = 2.4;
const LEFT: f32 = 0.50;
const WORTH: f32 = 0.9;
/// Un isolotto di tante caselle o meno è un rimasuglio, e sparisce: un metro e mezzo quadro.
const CRUMB: usize = (1.5 / (CELL * CELL)) as usize;
/// Secondi per chiudere un'altra chiazza e allungare la serie; Grazia per ogni chiazza, e quanta se ne aggiunge.
pub const STREAK: f32 = 6.0;
const ALMS: (f32, f32, u32) = (1.5, 0.5, 5);
/// Quanto oltre il suo bordo il nido si accorge di chi arriva.
const EARS: f32 = 12.0;
/// Dove una gola è morta lo sporco secca fino a questa parte, in tanti secondi.
const DRY: f32 = 0.43;
const DRYING: f32 = 22.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Grembo: sette stanze attorno a una caverna, trincee, gallerie. Il più grande.
    Womb,
    /// Ossario: la carcassa di una bestia enorme, in superficie.
    Ossuary,
    /// Cripta: una caverna grande retta da colonne, con due stanze di lato.
    Crypt,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Womb => "WOMB",
            Kind::Ossuary => "OSSUARY",
            Kind::Crypt => "CRYPT",
        }
    }
}

/// Cosa se n'è andato con una passata.
#[derive(Default)]
pub struct Swept {
    pub cells: Vec<Vec3>,
    /// Spessore tolto, per i metri quadri da cui viene.
    pub much: f32,
    /// Centri delle chiazze finite con questa passata.
    pub shut: Vec<Vec3>,
}

/// Lo strato di sporco sul terreno.
pub struct Filth {
    /// Angolo del campo, a quota zero.
    pub at: Vec3,
    /// Riquadri e caselle per lato.
    pub tiles: usize,
    side: usize,
    /// Spessore di ogni casella, 0..1, e com'era all'inizio.
    now: Vec<f32>,
    full: Vec<f32>,
    /// Quota del terreno sotto ogni casella.
    low: Vec<f32>,
    /// Quanto ce n'era in tutto, e quanto ne resta.
    total: f32,
    sum: f64,
    /// Di quale gola è la zona, e quanto spessore ci può ancora stare, 0..1.
    owner: Vec<u8>,
    room: Vec<f32>,
    /// Di quale chiazza fa parte ogni casella; di ogni chiazza quanto ce n'era, quanto ne resta, e se è chiusa.
    patch: Vec<u32>,
    stock: Vec<(f32, f32, bool)>,
    /// Cambia quando cambia il riquadro.
    pub revs: Vec<u32>,
}

/// Riempie un campo di `side` per `side` caselle dividendo le righe tra i processori.
fn spread<T: Send>(side: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let work = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let rows = side.div_ceil(work).max(1);
    std::thread::scope(|s| {
        let f = &f;
        let jobs: Vec<_> = (0..side)
            .step_by(rows)
            .map(|a| s.spawn(move || (a * side..(a + rows).min(side) * side).map(f).collect::<Vec<T>>()))
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}

impl Filth {
    /// Nessuno sporco, per `n` gole.
    fn none(n: usize) -> Filth {
        Filth {
            at: Vec3::ZERO,
            tiles: 0,
            side: 0,
            now: vec![],
            full: vec![],
            low: vec![],
            total: 1.0,
            sum: 0.0,
            owner: vec![],
            room: vec![DRY; n],
            patch: vec![],
            stock: vec![],
            revs: vec![],
        }
    }
    fn new(mid: Vec3, plan: &Plan, throats: &[Throat], soil: &Soil, seed: u32) -> Filth {
        let tiles = ((plan.reach() + 3.0) * 2.0 / (TILE as f32 * CELL)).ceil() as usize;
        let side = tiles * TILE;
        let half = side as f32 * CELL * 0.5;
        let at = vec3(mid.x - half, 0.0, mid.z - half);
        let spot = |i: usize| (vec2((i % side) as f32, (i / side) as f32) + 0.5) * CELL;
        let low: Vec<f32> = spread(side, |i| soil.bare(at + vec3(spot(i).x, 0.0, spot(i).y)));
        let full: Vec<f32> = spread(side, |i| {
            let q = spot(i) - half;
            let (d, hall) = plan.inside(q);
            if d < -1.6 {
                return 0.0;
            }
            let bare = lump(q * 0.42, seed + 5);
            // le stanze ne sono piene, nelle gallerie va a chiazze, fuori ne escono lingue
            let edge = d + 1.7 * (lump(q * 0.8, seed + 1) - 0.62);
            let gap = if hall { 0.16 } else { 0.42 };
            let v = (edge / 1.1).clamp(0.0, 1.0) * ((bare - gap) * 5.0).clamp(0.0, 1.0);
            let v = v * (0.62 + 0.38 * lump(q * 1.7, seed + 9));
            if v < 0.12 { 0.0 } else { v }
        });
        let owner = spread(side, |i| {
            let p = at + vec3(spot(i).x, 0.0, spot(i).y);
            let d = |k: &usize| flat(throats[*k].at - p).length_squared();
            (0..throats.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(0) as u8
        });
        // le chiazze: ogni casella va al centro più vicino di una griglia storta
        let wide = (side as f32 * CELL / PATCH).ceil() as i32 + 1;
        let patch = spread(side, |i| {
            let q =
                (spot(i) + (vec2(lump(spot(i) * 0.9, seed + 11), lump(spot(i) * 0.9, seed + 12)) - 0.5)) / PATCH;
            let c = q.floor().as_ivec2();
            let heart = |x: i32, y: i32| {
                let j = |k| hash3(IVec3::new(x, k, y), seed) * 0.7 + 0.15;
                vec2(x as f32 + j(1), y as f32 + j(2))
            };
            let near = (0..9).map(|k| (c.x + k % 3 - 1, c.y + k / 3 - 1));
            let (x, y) =
                near.min_by(|a, b| heart(a.0, a.1).distance(q).total_cmp(&heart(b.0, b.1).distance(q))).unwrap();
            ((x + 1) + (y + 1) * (wide + 2)) as u32
        });
        let room = vec![1.0; throats.len()];
        let stock = vec![(0.0, 0.0, false); ((wide + 2) * (wide + 2)) as usize];
        let revs = vec![1; tiles * tiles];
        let mut f = Filth {
            at,
            tiles,
            side,
            now: full,
            full: vec![],
            low,
            total: 0.0,
            sum: 0.0,
            owner,
            room,
            patch,
            stock,
            revs,
        };
        // niente schizzi isolati, fin dall'inizio
        f.sift();
        f.full = f.now.clone();
        f.stock.fill((0.0, 0.0, false));
        f.sum = f.full.iter().map(|v| *v as f64).sum();
        f.total = f.sum.max(1.0) as f32;
        for i in 0..f.now.len() {
            let s = &mut f.stock[f.patch[i] as usize];
            (s.0, s.1) = (s.0 + f.full[i], s.1 + f.full[i]);
        }
        f
    }

    fn set(&mut self, i: usize, v: f32) {
        self.stock[self.patch[i] as usize].1 += v - self.now[i];
        // a precisione doppia: sono centinaia di migliaia di variazioni piccolissime
        self.sum += v as f64 - self.now[i] as f64;
        self.now[i] = v;
        self.touch((i % self.side) as i32, (i / self.side) as i32);
    }

    /// Come `crumbs`, ma su tutto il campo appena fatto.
    fn sift(&mut self) {
        let n = self.side;
        let mut seen: Vec<bool> = self.now.iter().map(|v| *v <= 0.0).collect();
        let mut isle = vec![];
        for start in 0..seen.len() {
            if std::mem::replace(&mut seen[start], true) {
                continue;
            }
            isle.clear();
            isle.push(start);
            let mut k = 0;
            while k < isle.len() {
                let i = isle[k];
                k += 1;
                let (x, z) = (i % n, i / n);
                let sides = [(x > 0, i.wrapping_sub(1)), (x + 1 < n, i + 1), (z > 0, i.wrapping_sub(n)), (z + 1 < n, i + n)];
                for (_, j) in sides.into_iter().filter(|s| s.0) {
                    if !std::mem::replace(&mut seen[j], true) {
                        isle.push(j);
                    }
                }
            }
            if isle.len() <= CRUMB {
                isle.iter().for_each(|&i| self.now[i] = 0.0);
            }
        }
    }

    /// Toglie i rimasugli: gli isolotti troppo piccoli tra quelli che toccano queste caselle. Dice cosa ha tolto.
    fn crumbs(&mut self, near: &[usize]) -> Vec<usize> {
        let (n, mut gone) = (self.side as i32, vec![]);
        let mut seen = std::collections::HashSet::new();
        let next = |i: usize| {
            let (x, z) = (i as i32 % n, i as i32 / n);
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .map(move |(a, b)| (x + a, z + b))
                .filter(move |(x, z)| (0..n).contains(x) && (0..n).contains(z))
                .map(move |(x, z)| (x + z * n) as usize)
        };
        for &i in near {
            for start in next(i).chain([i]) {
                if self.now[start] <= 0.0 || seen.contains(&start) {
                    continue;
                }
                let (mut isle, mut k) = (vec![start], 0);
                let mut mine = std::collections::HashSet::from([start]);
                while k < isle.len() && isle.len() <= CRUMB {
                    for j in next(isle[k]) {
                        if self.now[j] > 0.0 && mine.insert(j) {
                            isle.push(j);
                        }
                    }
                    k += 1;
                }
                if isle.len() <= CRUMB {
                    gone.extend(isle);
                    seen.extend(mine);
                } else {
                    // grande: chi ne fa parte non va ricontrollato
                    seen.extend(isle);
                }
            }
        }
        for &i in &gone {
            self.set(i, 0.0);
        }
        gone
    }

    /// La zona della gola `k` secca: lo spessore scende a tutta la zona, poco per volta.
    fn wither(&mut self, k: usize, by: f32) {
        self.room[k] = (self.room[k] - by).max(DRY);
        let most = self.room[k];
        for i in 0..self.now.len() {
            if self.owner[i] as usize == k && self.now[i] > self.full[i] * most {
                self.set(i, self.full[i] * most);
            }
        }
    }
    /// Il bordo di un riquadro si vede anche da quello accanto.
    fn touch(&mut self, x: i32, z: i32) {
        let t = TILE as i32;
        let mut last = usize::MAX;
        for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (a, b) = ((x + dx).div_euclid(t), (z + dz).div_euclid(t));
            if (0..self.tiles as i32).contains(&a) && (0..self.tiles as i32).contains(&b) {
                let k = a as usize + b as usize * self.tiles;
                if k != last {
                    self.revs[k] = self.revs[k].wrapping_add(1);
                }
                last = k;
            }
        }
    }

    pub fn cell(&self, x: i32, z: i32) -> f32 {
        let n = self.side as i32;
        if x < 0 || z < 0 || x >= n || z >= n { 0.0 } else { self.now[(x + z * n) as usize] }
    }
    /// Il terreno sotto è cambiato in questo rettangolo.
    pub(super) fn sink(&mut self, lo: Vec2, hi: Vec2, soil: &Soil) {
        let n = self.side as i32;
        let cell = |v: f32, o: f32, up: i32| (((v - o) / CELL).floor() as i32 + up).clamp(0, n - 1);
        if hi.x < self.at.x || hi.y < self.at.z || lo.x > self.at.x + n as f32 * CELL || lo.y > self.at.z + n as f32 * CELL {
            return;
        }
        for z in cell(lo.y, self.at.z, -1)..=cell(hi.y, self.at.z, 1) {
            for x in cell(lo.x, self.at.x, -1)..=cell(hi.x, self.at.x, 1) {
                let i = (x + z * n) as usize;
                self.low[i] = soil.bare(self.mid(i));
                if self.now[i] > 0.0 {
                    let t = x as usize / TILE + z as usize / TILE * self.tiles;
                    self.revs[t] = self.revs[t].wrapping_add(1);
                }
            }
        }
    }
    fn mid(&self, i: usize) -> Vec3 {
        let p = self.at + vec3((i % self.side) as f32 + 0.5, 0.0, (i / self.side) as f32 + 0.5) * CELL;
        vec3(p.x, self.low[i], p.z)
    }
    /// Spessore sotto i piedi di chi sta in `p`: zero se è più in alto.
    fn under(&self, p: Vec3) -> f32 {
        let q = ((p - self.at) / CELL).floor().as_ivec3();
        let v = self.cell(q.x, q.z);
        if v > 0.0 && (p.y - self.low[q.x as usize + q.z as usize * self.side]).abs() < 0.5 { v } else { 0.0 }
    }
    /// Quanto ne resta, 0..1.
    pub fn left(&self) -> f32 {
        (self.sum / self.total as f64) as f32
    }

    /// Cambia lo spessore entro `r` da `at`: `f` dà la variazione in quel punto. Dice cosa se n'è andato.
    fn change(&mut self, at: Vec3, r: f32, f: impl Fn(Vec3) -> f32) -> Swept {
        let lo = ((at - r - self.at) / CELL).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((at + r - self.at) / CELL).ceil().as_ivec3().min(IVec3::splat(self.side as i32));
        let (mut out, mut worn, mut bare) = (Swept::default(), vec![], vec![]);
        for z in lo.z..hi.z {
            for x in lo.x..hi.x {
                let i = x as usize + z as usize * self.side;
                let p = self.mid(i);
                // chi pulisce sopra la volta non pulisce anche sotto
                if flat(p - at).length() > r || (p.y - at.y).abs() > r + 0.8 {
                    continue;
                }
                let was = self.now[i];
                let mut v = (was + f(p)).clamp(0.0, self.full[i] * self.room[self.owner[i] as usize]);
                if v < was && v < 0.10 {
                    v = 0.0;
                }
                // dove una chiazza è chiusa non ricresce niente
                if v == was || v > was && self.stock[self.patch[i] as usize].2 {
                    continue;
                }
                self.set(i, v);
                if v < was {
                    out.much += (was - v) * CELL * CELL;
                    out.cells.push(p);
                    worn.push(self.patch[i]);
                    if v == 0.0 {
                        bare.push(i);
                    }
                }
            }
        }
        // una chiazza quasi finita salta via tutta, e resta chiusa
        worn.sort_unstable();
        worn.dedup();
        for k in worn {
            let (had, left, shut) = self.stock[k as usize];
            if shut || left > had * LEFT {
                continue;
            }
            self.stock[k as usize].2 = true;
            let rest: Vec<usize> = self.about(at, k);
            let mid =
                if rest.is_empty() { at } else { rest.iter().map(|&i| self.mid(i)).sum::<Vec3>() / rest.len() as f32 };
            for &i in &rest {
                out.much += self.now[i] * CELL * CELL;
                out.cells.push(self.mid(i));
                self.set(i, 0.0);
            }
            bare.extend(rest);
            if had * CELL * CELL > WORTH {
                out.shut.push(mid);
            }
        }
        for i in self.crumbs(&bare) {
            out.cells.push(self.mid(i));
        }
        out
    }

    /// Le caselle ancora sporche della chiazza `k`, che passa vicino ad `at`.
    fn about(&self, at: Vec3, k: u32) -> Vec<usize> {
        let far = PATCH * 3.0 + 4.0;
        let lo = ((at - far - self.at) / CELL).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((at + far - self.at) / CELL).ceil().as_ivec3().min(IVec3::splat(self.side as i32));
        let all = (lo.z..hi.z).flat_map(|z| (lo.x..hi.x).map(move |x| (x, z)));
        all.map(|(x, z)| x as usize + z as usize * self.side)
            .filter(|&i| self.patch[i] == k && self.now[i] > 0.0)
            .collect()
    }
    /// Quante caselle ha ogni isolotto di sporco: per i test.
    #[cfg(test)]
    pub fn isles(&self) -> Vec<usize> {
        let (n, mut seen, mut out) = (self.side, vec![false; self.now.len()], vec![]);
        for i in 0..self.now.len() {
            if seen[i] || self.now[i] <= 0.0 {
                continue;
            }
            let (mut todo, mut size) = (vec![i], 0);
            seen[i] = true;
            while let Some(k) = todo.pop() {
                size += 1;
                for j in [k + 1, k.wrapping_sub(1), k + n, k.wrapping_sub(n)] {
                    if j < self.now.len() && !seen[j] && self.now[j] > 0.0 {
                        seen[j] = true;
                        todo.push(j);
                    }
                }
            }
            out.push(size);
        }
        out
    }
    /// Casella che era sporca e ora è pulita.
    pub fn washed(&self, x: i32, z: i32) -> bool {
        let n = self.side as i32;
        let i = (x + z * n) as usize;
        x >= 0 && z >= 0 && x < n && z < n && self.full[i] > 0.0 && self.now[i] <= 0.0
    }
}

impl Filth {
    /// Toglie tutto entro `r` dal centro, a qualunque quota.
    fn fade(&mut self, at: Vec3, r: f32) {
        for i in 0..self.now.len() {
            if self.now[i] > 0.0 && flat(self.mid(i) - at).length() < r {
                self.set(i, 0.0);
            }
        }
    }
}

/// Un'arteria: dalla gola con lo stesso numero fino al cuore del nido. Si affloscia quando la gola muore.
pub struct Cord {
    /// Tratti: da, a, nelle coordinate del mondo viste dall'alto.
    pub path: Vec<Vec2>,
}
/// Una luce malata: dove, quanto arriva lontano, quanto è forte, e le gole che la tengono accesa.
pub struct Lamp {
    pub at: Vec3,
    pub far: f32,
    pub power: f32,
    pub throats: Vec<usize>,
    pub tone: [f32; 3],
}

pub struct Nest {
    pub kind: Kind,
    /// Centro, a terra: per i nidi scavati è il fondo della stanza centrale.
    pub at: Vec3,
    /// Dal centro al punto più lontano.
    pub reach: f32,
    /// La sala della creatura in cui sta, se è cresciuto dentro di lei: si muove con lei.
    pub aboard: Option<&'static str>,
    pub plan: Plan,
    pub filth: Filth,
    pub throats: Vec<Throat>,
    pub cords: Vec<Cord>,
    pub lamps: Vec<Lamp>,
    /// Il punto riparato di ogni stanza, e lo stesso con chi ci dorme: vero se si è già svegliato.
    pub nooks: Vec<Vec3>,
    dens: Vec<(Vec3, bool)>,
    pub awake: bool,
    /// Il nido dorato: chi ci sta dentro è più forte, e chiuderlo trasforma un miracolo. Vedi `plus.rs`.
    pub gilded: bool,
    /// Secondi da quando è stato purificato.
    pub pure: Option<f32>,
    /// Le strutture d'osso e di carne, che crollano alla fine.
    pub ribs: Vec<u32>,
    /// Le volte, che alla fine si disfano e lasciano entrare la luce.
    pub vaults: Vec<u32>,
    t: f32,
}
impl Nest {
    /// Le gole di una sala della creatura. La carne è sua: niente sporco da raschiare, basta chiuderle.
    pub(super) fn aboard(hall: &'static str, at: Vec3, r: f32, throats: Vec<Throat>) -> Nest {
        let yard = Room { at: Vec2::ZERO, r, deep: 0.0, lid: None };
        let plan = Plan { rooms: vec![yard], ways: vec![], throats: vec![], free: vec![], hills: vec![], bores: vec![], spin: 0.0 };
        Nest {
            kind: Kind::Womb,
            at,
            reach: r,
            aboard: Some(hall),
            plan,
            filth: Filth::none(throats.len()),
            throats,
            cords: vec![],
            lamps: vec![],
            nooks: vec![],
            dens: vec![],
            awake: false,
            gilded: false,
            pure: None,
            ribs: vec![],
            vaults: vec![],
            t: 0.0,
        }
    }
    pub fn alive(&self) -> usize {
        self.throats.iter().filter(|s| s.alive).count()
    }
    /// Una gola cresciuta da sola: non è un nido da purificare per finire il turno.
    pub fn lone(&self) -> bool {
        self.plan.ways.is_empty()
    }
    pub fn name(&self) -> &'static str {
        match self.aboard {
            Some(name) => name,
            None if self.lone() => "Lone throat",
            None if self.gilded => "The Gilded Nest",
            None => self.kind.name(),
        }
    }
    /// Metri dal bordo del nido, positivi dentro.
    pub fn inside(&self, p: Vec3) -> f32 {
        if self.aboard.is_some() && !(-4.0..self.reach).contains(&(p.y - self.at.y)) {
            return -99.0;
        }
        self.plan.inside(vec2(p.x - self.at.x, p.z - self.at.z)).0
    }
}

/// Dove mettere le cose di un nido mentre lo si costruisce.
struct Site<'a> {
    w: &'a mut World,
    at: Vec3,
    plan: Plan,
    ribs: Vec<u32>,
    throats: Vec<Throat>,
    /// Posti già presi: centro e raggio.
    taken: Vec<(Vec2, f32)>,
    seed: u32,
}
impl Site<'_> {
    fn on(&self, q: Vec2) -> Vec3 {
        self.w.soil.on(self.at + vec3(q.x, 0.0, q.y))
    }
    fn h(&self, k: usize, s: u32) -> f32 {
        hash3(IVec3::new(k as i32, 40, s as i32), self.seed)
    }
    /// Una struttura con l'origine della griglia in `foot`, girata di `yaw`, appoggiata in `p`.
    fn put(&mut self, p: Vec3, foot: Vec3, yaw: f32, g: Grid) -> usize {
        // affonda un poco, così in pendenza non resta sollevata da un lato
        let sunk = (0.10 * self.w.soil.slope(p).length() / 0.4).min(0.25) + 0.02;
        let corner = p - Quat::from_rotation_y(yaw) * foot - Vec3::Y * sunk;
        let i = self.w.add(corner, yaw, g);
        self.ribs.push(self.w.props[i].body.id);
        i
    }
    /// Una zanna alta `tall` piantata in `q` che si piega verso `lean`.
    fn fang(&mut self, q: Vec2, lean: Vec2, tall: f32, seed: u32) {
        let (g, foot) = lair::tusk(tall, seed % 6);
        self.put(self.on(q), foot, (-lean.y).atan2(lean.x), g);
    }
    /// Una cosa qualunque, che si può scavalcare se è bassa.
    fn lay(&mut self, t: Thing, q: Vec2, yaw: f32, s: f32, id: usize) {
        let (g, foot) = lair::thing(t, id as u32 + self.seed, s);
        let i = self.put(self.on(q), foot, yaw, g);
        self.w.props[i].low = matches!(t, Thing::Eggs | Thing::Heap | Thing::Spine | Thing::Husk);
    }
    /// Lì il terreno è abbastanza piano da posarci qualcosa largo `r`? Sulle pareti resterebbe appeso.
    fn level(&self, q: Vec2, r: f32) -> bool {
        [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].iter().all(|d| {
            let p = self.at + vec3(q.x + d.x * r, 0.0, q.y + d.y * r);
            self.w.soil.slope(p).length() < 0.62
        })
    }
    fn free(&self, q: Vec2, r: f32) -> bool {
        self.taken.iter().all(|(c, w)| c.distance(q) > w + r)
    }
    fn throat(&mut self, (q, out, size): (Vec2, Vec2, f32)) {
        let k = self.throats.len();
        let (p, dir) = (self.on(q), vec3(out.x, 0.0, out.y));
        let t = self.w.add_throat(p, dir, size, k);
        self.throats.push(t);
        // davanti serve posto per uscire
        self.taken.push((q, 2.6 * size));
        self.taken.push((q + out * 3.4 * size, 1.6 * size));
    }

    /// Una cosa contro la parete, o sul bordo di uno spiazzo: `out` guarda verso il centro.
    fn dress(&mut self, q: Vec2, out: Vec2, deep: f32, mood: Mood, k: usize) {
        let back = facing(vec3(out.x, 0.0, out.y));
        let turn = self.h(k, 6) * TAU;
        let s = 1.4 + 0.2 * (self.h(k, 2) * 4.0).floor();
        let what = mood.wall(self.h(k, 1));
        match what {
            None => {
                // costole che seguono la parete e reggono la volta, a coppie
                let tall = if deep > 0.0 { (deep * 0.74).clamp(4.0, 8.5) } else { 4.0 + 3.0 * self.h(k, 2) };
                self.fang(q, out, tall, k as u32);
                let two = q + out.perp() * 1.5;
                if self.free(two, 0.3) && self.level(two, 0.5) {
                    self.fang(two, out, (tall * 0.68).max(2.5), k as u32 + 1);
                }
                self.taken.push((q, 1.9));
            }
            Some(Thing::Pods) if deep > 0.0 => {
                self.lay(Thing::Pods, q - out * 0.3, back, s.clamp(1.6, 1.8), k);
                self.taken.push((q, 1.9));
            }
            Some(Thing::Spur) => {
                self.lay(Thing::Spur, q, turn, if deep > 7.0 { 1.4 } else { 1.0 }, k);
                self.taken.push((q, 1.9));
            }
            Some(t) => {
                let t = if t == Thing::Pods { Thing::Eggs } else { t };
                self.lay(t, q + out * 0.6, turn, s, k);
                self.taken.push((q, 1.8));
            }
        }
        // davanti, qualcosa di piccolo: il dettaglio da vicino
        if self.h(k, 7) < 0.55 {
            let q = q + out * (2.7 + 0.8 * self.h(k, 8)) + out.perp() * (self.h(k, 9) - 0.5) * 2.4;
            if self.free(q, 0.5) && self.level(q, 0.5) {
                self.lay(mood.small(self.h(k, 10)), q, turn * 2.0, 1.0, k + 1);
                self.taken.push((q, 0.9));
            }
        }
    }

    fn fill_room(&mut self, k: usize) {
        let r = self.plan.rooms[k];
        let mood = Mood::of(k, self.seed);
        let doors = self.plan.doors(k);
        let n = (TAU * r.r / 4.1) as usize;
        for i in 0..n {
            let id = k * 60 + i;
            let a = (i as f32 + 0.35 * self.h(id, 3)) * TAU / n as f32;
            let off = |b: f32| ((a - b + PI).rem_euclid(TAU) - PI).abs();
            if doors.iter().any(|(b, w)| off(*b) < *w) {
                continue;
            }
            let u = Vec2::from_angle(a);
            // il muro non è un cerchio: lo cerco
            let edge = (0..26).map(|j| r.r + 0.6 - 0.25 * j as f32).find(|l| {
                let q = r.at + u * *l;
                self.plan.inside(q).0 > 0.6 && self.level(q, 0.8)
            });
            let Some(edge) = edge else { continue };
            let q = r.at + u * edge;
            if self.free(q, 1.3) && (r.deep > 0.0 || self.h(id, 5) < 0.7) {
                self.dress(q, -u, r.deep, mood, id);
            }
        }
        self.landmark(k, mood);
        // in mezzo resta un'arena: attorno, isole di roba dietro cui girare, con strade larghe tra l'una e l'altra
        for i in 0..(r.r * 1.3) as usize {
            let id = 700 + k * 40 + i;
            let a = i as f32 * 2.4 + self.h(id, 1);
            let q = r.at + Vec2::from_angle(a) * r.r * (0.52 + 0.28 * self.h(id, 2));
            if !self.free(q, 2.6) || !self.level(q, 1.2) {
                continue;
            }
            let yaw = self.h(id, 4) * TAU;
            let big = mood.middle(self.h(id, 3));
            let s = 1.2 + 0.2 * (self.h(id, 5) * 4.0).floor();
            self.lay(big, q, yaw, s, id);
            self.taken.push((q, 2.0));
            for j in 0..4 {
                let c = q + Vec2::from_angle(yaw + 1.6 * j as f32) * (2.6 + 0.9 * self.h(id + j, 6));
                if self.free(c, 0.35) && self.level(c, 0.5) {
                    self.lay(mood.small(self.h(id + j, 7)), c, yaw * 3.0 + j as f32, 1.0, id + j);
                    self.taken.push((c, 0.8));
                }
            }
        }
    }

    /// La cosa per cui una stanza si riconosce da lontano, di lato: il centro è di chi combatte.
    fn landmark(&mut self, k: usize, mood: Mood) {
        let r = self.plan.rooms[k];
        if mood == Mood::Heart || r.r < 11.0 {
            return;
        }
        let wide = if mood == Mood::Bones && r.r > 15.0 { 7.0 } else { 4.6 };
        let spot = (0..60).map(|i| r.at + Vec2::from_angle(i as f32 * 2.4) * r.r * (0.46 + 0.003 * i as f32));
        let Some(q) = { spot }.find(|q| self.free(*q, wide) && self.level(*q, 1.6)) else { return };
        let turn = self.h(900 + k, 2) * TAU;
        let u = |i: usize, n: usize, l: f32| q + Vec2::from_angle(turn + i as f32 * TAU / n as f32) * l;
        match mood {
            // un cumulo di carne che cova, con le uova tutto intorno
            Mood::Hatch => {
                self.lay(Thing::Mound, q, turn, 1.6, k);
                for i in 0..6 {
                    self.lay(Thing::Eggs, u(i, 6, 3.6), i as f32, 1.4, k + i);
                }
            }
            Mood::Bones if wide > 5.0 => {
                let (g, foot) = lair::great_skull();
                self.put(self.on(q), foot, turn, g);
            }
            Mood::Bones => {
                self.lay(Thing::Husk, q, turn, 2.0, k);
                self.lay(Thing::Heap, u(0, 3, 3.6), turn, 1.4, k);
                self.lay(Thing::Heap, u(1, 3, 3.6), turn, 1.2, k + 1);
            }
            // un traliccio inghiottito a metà, e ciò che ci è cresciuto addosso
            Mood::Gut => {
                let g = super::prop::tower();
                let foot = (g.origin + g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
                self.put(self.on(q), foot, turn, g);
                self.lay(Thing::Wreck, u(0, 4, 3.6), turn, 1.6, k);
                self.lay(Thing::Stalks, u(1, 4, 3.0), turn, 2.0, k);
                self.lay(Thing::Pods, u(2, 4, 3.2), turn, 1.6, k);
                self.lay(Thing::Stalks, u(3, 4, 3.2), turn, 1.4, k + 1);
            }
            _ => {
                self.lay(Thing::Spur, q, turn, 2.0, k);
                self.lay(Thing::Spur, u(0, 3, 2.7), turn + 2.0, 1.6, k + 1);
                self.lay(Thing::Spur, u(1, 3, 2.6), turn + 4.0, 1.4, k + 2);
                self.lay(Thing::Boulder, u(2, 3, 3.0), turn, 1.6, k);
            }
        }
        self.taken.push((q, wide));
    }

    fn fill_way(&mut self, k: usize) {
        let w = self.plan.ways[k];
        let (a, b, deep) = self.plan.span(&w);
        let long = a.distance(b);
        let d = (b - a) / long;
        let side = d.perp();
        let yaw = facing(vec3(d.x, 0.0, d.y));
        if w.lid {
            // una bocca a ogni capo, e brandelli da scostare in mezzo
            for (q, turn) in [(a + d * 1.4, PI), (b - d * 1.4, 0.0)] {
                let (g, foot) = lair::gate(w.wide);
                self.put(self.on(q), foot, yaw + turn, g);
                self.taken.push((q, w.wide * 0.5));
            }
            for u in [0.36, 0.68] {
                let (g, foot) = lair::drape(w.wide, (k + (u * 10.0) as usize) as u32);
                let i = self.put(self.on(a + d * long * u), foot, yaw + 0.2 * (u - 0.5), g);
                self.w.props[i].soft = true;
            }
        }
        let n = (long / if w.lid { 3.6 } else { 3.3 }) as usize;
        for i in 0..n {
            let id = 1200 + k * 40 + i;
            let u = (i as f32 + 0.5) / n as f32;
            let c = a + d * long * u;
            let here = deep.0 + (deep.1 - deep.0) * u;
            for e in [-1.0f32, 1.0] {
                let s = side * e;
                if !w.lid && here > 1.2 {
                    // zanne sui due orli, che si chiudono sopra la trincea
                    let far = |j: usize| c + s * (w.wide * 0.5 + 1.6 + 0.4 * self.h(id, 7) + 0.3 * j as f32);
                    let Some(q) = (0..14).map(far).find(|q| self.level(*q, 0.7)) else { continue };
                    let tall = 2.6 + 0.42 * here + 1.2 * self.h(id, 8);
                    if self.plan.inside(q).0 < -0.3 && self.free(q, 0.7) {
                        self.fang(q, -s, tall, (id as f32 + e) as u32);
                    }
                }
                // ai piedi delle pareti, un lato sì e uno no: in mezzo si deve passare
                if here > 1.2 && (i % 2 == 0) == (e > 0.0) {
                    let near = |j: usize| c + s * (w.wide * 0.5 - 0.6 - 0.2 * j as f32);
                    let Some(q) = (0..9).map(near).find(|q| self.level(*q, 0.7)) else { continue };
                    if !self.free(q, 1.0) {
                        continue;
                    }
                    match self.h(id, 9) {
                        v if v < 0.35 => self.lay(Thing::Pods, q, facing(vec3(-s.x, 0.0, -s.y)), 1.6, id),
                        v if v < 0.55 => self.lay(Thing::Eggs, q, v * 30.0, 1.4, id),
                        v if v < 0.72 => self.lay(Thing::Boulder, q, v * 30.0, 1.0, id),
                        v if v < 0.86 => self.lay(Thing::Stalks, q, v * 30.0, 1.6, id),
                        v => self.lay(Thing::Heap, q, v * 30.0, 1.2, id),
                    }
                    self.taken.push((q, 1.4));
                }
            }
        }
    }

    /// La carcassa dell'ossario: cranio, navata, guglie, coda.
    fn carcass(&mut self, dir: Vec2) {
        let q = Vec2::from_angle(dir.to_angle() - FRAC_PI_2);
        let yaw = facing(vec3(dir.x, 0.0, dir.y));
        let step = lair::BAY * lair::BEAST;
        for k in 0..8 {
            let c = vec2(0.0, 18.0 - step * k as f32);
            let (g, foot) = lair::great_bay(k as u32 % 3);
            self.put(self.on(q.rotate(c)), foot, yaw, g);
            for e in [-1.0, 1.0] {
                self.taken.push((q.rotate(c + vec2(e * 7.6, 0.0)), 1.9));
            }
        }
        let head = q.rotate(vec2(0.0, 28.0));
        let (g, foot) = lair::great_skull();
        self.put(self.on(head), foot, yaw, g);
        self.taken.push((head, 9.0));
        for c in [vec2(36.0, 22.0), vec2(-38.0, 9.0), vec2(14.0, -56.0)] {
            if self.free(q.rotate(c), 2.0) {
                self.lay(Thing::Spire, q.rotate(c), c.x, 2.0, 0);
                self.taken.push((q.rotate(c), 4.0));
            }
        }
        // la coda: vertebre sempre più lontane, in curva
        for k in 0..7 {
            let a = -1.62 + 0.12 * k as f32;
            let c = vec2(12.0, -21.0) + Vec2::from_angle(a - 0.40) * (6.0 + 6.8 * k as f32);
            let t = q.rotate(Vec2::from_angle(a - 0.30));
            if self.free(q.rotate(c), 1.6) {
                self.lay(Thing::Spine, q.rotate(c), (-t.y).atan2(t.x), 2.4 - 0.2 * (k as f32), k);
                self.taken.push((q.rotate(c), 3.0));
            }
        }
        // le zampe: ossa lunghe piantate ai fianchi, come se fosse crollata su sé stessa
        for (x, z) in [(14.0, 20.0), (-14.0, 19.0), (15.0, -20.0), (-15.0, -21.0)] {
            for i in 0..3 {
                let s = f32::signum(x);
                let c = vec2(x + s * 3.6 * i as f32, z + 1.5 * i as f32);
                if self.free(q.rotate(c), 0.8) {
                    self.fang(q.rotate(c), q.rotate(vec2(-s, 0.2)), 8.5 - 1.75 * i as f32, i + 2);
                    self.taken.push((q.rotate(c), 1.6));
                }
            }
        }
    }

    /// Il cuore di un nido scavato: il cumulo sotto il buco della volta, dentro un cerchio di zanne.
    fn heart(&mut self) {
        let r = self.plan.rooms[0];
        self.lay(Thing::Mound, r.at, 0.4, 2.2, 0);
        self.taken.push((r.at, 4.0));
        for k in 0..9 {
            let a = k as f32 * TAU / 9.0 + 0.2;
            let q = r.at + Vec2::from_angle(a) * 6.2;
            if self.free(q, 0.6) {
                // si aprono verso fuori, come una corona
                self.fang(q, Vec2::from_angle(a), 3.5 + 2.5 * self.h(k, 60), k as u32);
                self.taken.push((q, 1.0));
            }
        }
    }

    /// Un angolo riparato della stanza `k`: lontano dalle gole e dalle porte. Lì sta ciò che vale il viaggio.
    fn nook(&self, k: usize) -> Vec3 {
        let r = self.plan.rooms[k];
        let doors = self.plan.doors(k);
        let far = |a: f32| {
            let q = r.at + Vec2::from_angle(a) * r.r * 0.74;
            let t = self.throats.iter().map(|t| vec2(t.at.x - self.at.x, t.at.z - self.at.z).distance(q));
            let d = doors.iter().map(|(b, _)| (r.at + Vec2::from_angle(*b) * r.r).distance(q));
            let ok = self.level(q, 0.8) && self.free(q, 0.2);
            t.chain(d).fold(30.0, f32::min) - if ok { 0.0 } else { 40.0 }
        };
        let a = (0..48).map(|i| i as f32 * TAU / 48.0).max_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap();
        self.on(r.at + Vec2::from_angle(a) * r.r * 0.74)
    }
}

/// Di che cosa è piena una stanza.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mood {
    /// La sala centrale.
    Heart,
    /// Covata: uova ovunque.
    Hatch,
    /// Mattatoio: ossa e carogne.
    Bones,
    /// Ciò che il nido ha inghiottito: cemento, ferri, e dita che ci crescono sopra.
    Gut,
    /// Roccia che la carne non ha ancora coperto.
    Rock,
}
impl Mood {
    fn of(k: usize, seed: u32) -> Mood {
        if k == 0 {
            return Mood::Heart;
        }
        [Mood::Hatch, Mood::Bones, Mood::Gut, Mood::Rock][(k + seed as usize / 100) % 4]
    }
    /// Il colore dell'aria di una stanza: da fuori si capisce che cosa c'è dentro.
    pub(super) fn tone(self) -> [f32; 3] {
        match self {
            Mood::Heart => [1.0, 0.36, 0.38],
            Mood::Hatch => [1.0, 0.52, 0.22],
            Mood::Bones => [1.0, 0.72, 0.52],
            Mood::Gut => [0.70, 0.84, 0.36],
            Mood::Rock => [0.95, 1.10, 1.35],
        }
    }
    fn pick(v: f32, of: &[(f32, Thing)]) -> Option<Thing> {
        let mut v = v;
        for (w, t) in of {
            if v < *w {
                return Some(*t);
            }
            v -= w;
        }
        None
    }
    /// Contro le pareti; niente vuol dire una coppia di costole.
    fn wall(self, v: f32) -> Option<Thing> {
        use Thing::*;
        Mood::pick(
            v,
            match self {
                Mood::Heart => &[(0.24, Pods), (0.10, Spur), (0.10, Stalks)],
                Mood::Hatch => &[(0.50, Pods), (0.20, Eggs), (0.08, Stalks)],
                Mood::Bones => &[(0.10, Pods), (0.22, Heap), (0.12, Husk)],
                Mood::Gut => &[(0.28, Wreck), (0.26, Stalks), (0.12, Pods)],
                Mood::Rock => &[(0.46, Spur), (0.16, Boulder), (0.10, Pods)],
            },
        )
    }
    fn middle(self, v: f32) -> Thing {
        use Thing::*;
        let of: &[(f32, Thing)] = match self {
            Mood::Heart => &[(0.30, Eggs), (0.25, Heap), (0.20, Spine), (0.25, Spur)],
            Mood::Hatch => &[(0.70, Eggs), (0.15, Stalks), (0.15, Husk)],
            Mood::Bones => &[(0.35, Husk), (0.30, Heap), (0.35, Spine)],
            Mood::Gut => &[(0.55, Wreck), (0.25, Stalks), (0.20, Heap)],
            Mood::Rock => &[(0.40, Boulder), (0.35, Spur), (0.25, Spine)],
        };
        Mood::pick(v, of).unwrap_or(Boulder)
    }
    fn small(self, v: f32) -> Thing {
        use Thing::*;
        let of: &[(f32, Thing)] = match self {
            Mood::Hatch | Mood::Heart => &[(0.60, Eggs), (0.25, Stalks)],
            Mood::Bones => &[(0.50, Heap), (0.35, Spine)],
            Mood::Gut => &[(0.45, Stalks), (0.35, Heap)],
            Mood::Rock => &[(0.60, Boulder), (0.20, Stalks)],
        };
        Mood::pick(v, of).unwrap_or(Eggs)
    }
}

// ----------------------------------------------------------------------- mondo

impl World {
    /// Costruisce un nido col centro in `at` e l'ingresso principale verso `dir`.
    pub fn spawn_nest(&mut self, kind: Kind, at: Vec3, dir: Vec3) {
        self.raise_nest(kind, at, dir);
        self.lay();
    }
    /// Come `spawn_nest`, ma il terreno va poi rimesso nella fisica con `lay`: una zona ne alza tanti e lo fa una volta sola.
    pub(super) fn raise_nest(&mut self, kind: Kind, at: Vec3, dir: Vec3) {
        let face = vec2(dir.x, dir.z);
        self.build_nest(kind, kind.plan().turn(face), at, face);
    }
    /// Una gola sola su uno spiazzo, per guardarla e provarla.
    pub fn lone_throat(&mut self, at: Vec3, dir: Vec3, size: f32) {
        self.raise_throat(at, dir, size);
        self.lay();
    }
    pub(super) fn raise_throat(&mut self, at: Vec3, dir: Vec3, size: f32) {
        let yard = Room { at: Vec2::ZERO, r: 8.0, deep: 0.0, lid: None };
        let face = vec2(dir.x, dir.z);
        let plan = Plan {
            rooms: vec![yard],
            ways: vec![],
            throats: vec![],
            free: vec![(Vec2::ZERO, face, size)],
            hills: vec![],
            bores: vec![],
            spin: 0.0,
        };
        self.build_nest(Kind::Womb, plan, at, face);
    }
    pub(super) fn build_nest(&mut self, kind: Kind, plan: Plan, at: Vec3, face: Vec2) {
        let mid = vec2(at.x, at.z);
        let bare = plan.ways.is_empty();
        plan.hills.iter().for_each(|h| self.soil.raise(mid + h.0, h.1, h.2));
        let digs = plan.digs(mid);
        if !digs.is_empty() {
            let list: Vec<_> = digs.iter().map(|d| d.0).collect();
            self.soil.dig(&list, |k| digs[k].1);
        }
        let at = self.soil.on(at);
        let seed = 100 * (kind as u32 + 1);
        let mut s = Site { w: self, at, plan: plan.clone(), ribs: vec![], throats: vec![], taken: vec![], seed };
        // davanti a una galleria non si mette niente
        s.taken.extend(plan.bores.iter().map(|q| (*q, 4.6)));
        let mut vaults = vec![];
        for (q, yaw, lid) in plan.lids() {
            let (g, mid) = lair::roof(&lid);
            let p = vec3(at.x + q.x, 0.0, at.z + q.y);
            let i = s.w.add(p - Quat::from_rotation_y(yaw) * mid, yaw, g);
            // le frange che non arrivano a un appoggio, o che ne schiacciano uno, cadrebbero al primo colpo
            for _ in 0..6 {
                let c = s.w.props[i].check();
                if c.loose.is_empty() && c.crushed.is_empty() {
                    break;
                }
                let g = &mut s.w.props[i].body.grid;
                c.loose.into_iter().chain(c.crushed).for_each(|i| _ = g.remove(i));
                g.rev = 1;
            }
            s.w.sync_shape(i);
            vaults.push(s.w.props[i].body.id);
            let fat = 1.3 * (lid.wide / 12.0).max(1.0);
            lid.posts.iter().for_each(|c| s.taken.push((q + Vec2::from_angle(-yaw).rotate(*c), fat)));
        }
        plan.all_throats().into_iter().for_each(|l| s.throat(l));
        if kind == Kind::Ossuary {
            s.carcass(face);
        } else if !bare {
            s.heart();
        }
        // le strade restano libere: i capi delle gallerie e l'asse che attraversa ogni stanza
        for w in plan.ways.iter() {
            let (a, b, _) = plan.span(w);
            s.taken.push((a - (b - a).normalize() * 2.0, w.wide * 0.45));
            if let End::In(_) = w.to {
                s.taken.push((b + (b - a).normalize() * 2.0, w.wide * 0.45));
            }
        }
        // prima i nascondigli, così niente ci finisce sopra
        let all = 0..if bare { 0 } else { plan.rooms.len() };
        let nooks: Vec<Vec3> = all.clone().map(|k| s.nook(k)).collect();
        nooks.iter().for_each(|p| s.taken.push((vec2(p.x - at.x, p.z - at.z), 1.2)));
        all.for_each(|k| s.fill_room(k));
        if kind != Kind::Ossuary {
            (0..plan.ways.len()).for_each(|k| s.fill_way(k));
        }
        let (ribs, throats) = (s.ribs, s.throats);
        let flatten = |p: Vec3| vec2(p.x, p.z);
        let cords = throats.iter().enumerate().map(|(k, l)| {
            let q = flatten(l.at) - mid;
            let r = plan.room_of(q);
            let mut path = vec![flatten(l.at)];
            // passa accanto al centro della stanza, non sopra a tutte le altre
            let off = Vec2::from_angle(k as f32 * 2.4) * 2.4;
            if r != 0 {
                path.push(mid + plan.rooms[r].at + off);
            }
            path.extend(plan.home(r).into_iter().map(|p| mid + p + off * 0.8));
            Cord { path }
        });
        let cords = cords.collect();
        // una luce al centro, e nelle sale grandi un giro attorno
        let lamps = plan.rooms.iter().enumerate().flat_map(|(k, r)| {
            let mine: Vec<usize> =
                (0..throats.len()).filter(|&i| plan.room_of(flatten(throats[i].at) - mid) == k).collect();
            let n = if r.r > 18.0 { 6 } else { 3 };
            let ring = (0..n).map(move |i| Vec2::from_angle((i as f32 + 0.3 * k as f32) * TAU / n as f32) * r.r * 0.62);
            let up = if r.deep > 0.0 { (r.deep * 0.5).max(4.0) } else { 4.5 };
            let soil = &self.soil;
            [Vec2::ZERO].into_iter().chain(ring).enumerate().map(move |(i, o)| {
                let q = mid + r.at + o;
                Lamp {
                    at: soil.on(vec3(q.x, 0.0, q.y)) + Vec3::Y * if i == 0 { up * 1.3 } else { up },
                    // più è larga la stanza, più lontano deve arrivare
                    far: 9.0 + 0.72 * r.r,
                    power: 1.9 * (r.r / 15.0).max(1.0).powf(1.7),
                    tone: if bare { Mood::Heart } else { Mood::of(k, seed) }.tone(),
                    throats: mine.clone(),
                }
            })
        });
        let mut lamps: Vec<Lamp> = lamps.collect();
        // e una ogni tanto nelle gallerie coperte
        for w in plan.ways.iter().filter(|w| w.lid && !bare) {
            let (a, b, _) = plan.span(w);
            for u in [0.3, 0.7] {
                let q = mid + a.lerp(b, u);
                let at = self.soil.on(vec3(q.x, 0.0, q.y)) + Vec3::Y * 2.6;
                lamps.push(Lamp { at, far: 9.0, power: 0.06 * w.wide, tone: Mood::Heart.tone(), throats: vec![] });
            }
        }
        let filth = Filth::new(at, &plan, &throats, &self.soil, 4 + kind as u32 * 20);
        self.nests.push(Nest {
            kind,
            at,
            reach: plan.reach(),
            aboard: None,
            plan,
            filth,
            throats,
            cords,
            lamps,
            dens: nooks.iter().enumerate().map(|(k, p)| (*p, k == 0)).collect(),
            nooks,
            awake: false,
            gilded: false,
            pure: None,
            ribs,
            vaults,
            t: 0.0,
        });
    }

    /// Da dove esce all'aperto un'orda del nido `k` diretta verso `to`: punto e verso, dall'uscita più vicina in poi.
    pub fn outlets(&self, k: usize, to: Vec3) -> Vec<(Vec3, Vec3)> {
        let n = &self.nests[k];
        let on = |q: Vec2| self.soil.on(vec3(n.at.x + q.x, 0.0, n.at.z + q.y));
        let gates = n.plan.ways.iter().filter(|w| matches!(w.to, End::Out(_))).map(|w| {
            let (a, b, _) = n.plan.span(w);
            let d = (b - a).normalize();
            (on(b + d * 4.0), vec3(d.x, 0.0, d.y))
        });
        // uno spiazzo in superficie è già all'aperto
        let yards = n.plan.rooms.iter().filter(|r| r.deep == 0.0).map(|r| {
            let d = (r.at.normalize_or(Vec2::Y) + vec2(to.x - n.at.x, to.z - n.at.z).normalize_or_zero()).normalize_or(Vec2::Y);
            (on(r.at + d * (r.r + 3.0)), vec3(d.x, 0.0, d.y))
        });
        // le gallerie: dal fondo della rampa, così si vedono uscire dalla terra
        let holes = self.warrens.get(k).into_iter().flat_map(|w| &w.mouths).copied();
        let mut all: Vec<_> = gates.chain(yards).chain(holes).collect();
        if all.is_empty() {
            let d = flat(to - n.at).normalize_or(Vec3::Z);
            all.push((self.soil.on(n.at + d * 5.0), d));
        }
        all.sort_by(|a, b| a.0.distance(to).total_cmp(&b.0.distance(to)));
        all
    }

    /// Dove mettersi per vedere il nido `k` da fuori, e il verso opposto a dove sta.
    pub fn doorstep(&self, k: usize) -> (Vec3, Vec3) {
        let n = &self.nests[k];
        let gate =
            n.plan.ways.iter().find_map(|w| if let End::Out(p) = w.to { Some((p, n.plan.span(w))) } else { None });
        let (p, (a, b, _)) = gate.unwrap();
        let d = (b - a).normalize();
        let q = p + d * 8.0;
        (self.soil.on(vec3(n.at.x + q.x, 0.0, n.at.z + q.y)), vec3(d.x, 0.0, d.y))
    }

    /// Toglie sporco entro `r` da `at`, tanto quanto dice `f` in quel punto, e lo fa schizzare via.
    pub(super) fn scour(
        &mut self,
        at: Vec3,
        r: f32,
        dir: Vec3,
        force: f32,
        f: impl Fn(Vec3) -> f32,
        out: &mut Out,
    ) -> Swept {
        // si falcia solo dove passa davvero la lama: `f` è la sua forma
        self.cut_grass(at, r, dir, force.max(1.5), |p| f(Vec3::new(p.x, at.y, p.y)) > 0.0, out);
        let mut got = Swept::default();
        for n in self.nests.iter_mut().filter(|n| flat(n.at - at).length() < n.reach + 4.0 + r) {
            let mut one = n.filth.change(at, r, |p| -f(p).max(0.0));
            got.much += one.much;
            got.cells.append(&mut one.cells);
            got.shut.append(&mut one.shut);
        }
        for mid in &got.shut {
            self.streak = (self.streak.0 + 1, STREAK);
            out.ev.push(Ev::Patch { at: *mid, streak: self.streak.0 as usize });
        }
        // con la lama spinta lo sporco si arrotola: a schizzare è solo ciò che salta via da solo
        if got.cells.is_empty() || force <= 0.0 && got.shut.is_empty() {
            return got;
        }
        let (dir, force) = if force <= 0.0 { (Vec3::Y, 4.0) } else { (dir, force) };
        let step = (got.cells.len() / 14).max(1);
        let cells = got.cells.iter().step_by(step).map(|p| (*p + Vec3::Y * 0.08, mat::FILTH)).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.06, dir, force });
        got
    }

    /// Chiazze chiuse con le armi: rendono Grazia a tutti, di più se di fila. Non vita, o pulire diventerebbe la cura.
    pub(super) fn reward(&mut self, shut: Vec<Vec3>) {
        let more = self.streak.0.saturating_sub(shut.len() as u32).min(ALMS.2) as f32;
        let worth = shut.len() as f32 * (ALMS.0 + ALMS.1 * more);
        for p in &mut self.players {
            p.halo.grace = (p.halo.grace + worth).min(super::miracle::GRACE);
        }
    }

    /// Per le prove automatiche: una passata di pulizia.
    pub fn wash(&mut self, at: Vec3, r: f32, out: &mut Out) {
        self.scour(at, r, Vec3::Y, 3.0, |_| 2.0, out);
    }

    /// Quanto è spesso lo sporco sotto un punto, 0..1.
    pub fn dirt(&self, p: Vec3) -> f32 {
        self.nests.iter().map(|n| n.filth.under(p)).fold(0.0, f32::max)
    }

    /// Lo sporco nutre chi ci sta sopra. Ogni tanto gliene cola di dosso, così si vede chi è più forte.
    fn feed(&mut self, out: &mut Out) {
        let me = self.players[0].pos;
        let t = self.tick as usize;
        for k in (t % 12..self.pack.len()).step_by(12) {
            let p = self.pack[k].pos;
            let gilt = self.nests.iter().any(|n| n.gilded && n.pure.is_none() && n.inside(p) > -14.0);
            let fed = self.dirt(p).min(1.0).max(if gilt { super::plus::FED } else { 0.0 });
            // la Fornace li corazza un poco, il Fittone li nutre ovunque
            self.pack[k].fed = fed.max(if self.curse.0 { 0.8 } else if self.curse.1 { 0.45 } else { 0.0 });
            if self.pack[k].fed > 0.3 && t / 12 % 3 == 0 && p.distance(me) < 30.0 {
                let cells = (0..6).map(|i| (p + vec3((i as f32 * 2.1).cos() * 0.5, 0.25 + 0.12 * i as f32, (i as f32 * 2.1).sin() * 0.5), if gilt { mat::HALO } else { mat::FILTH }));
                out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.05, dir: Vec3::Y, force: 1.6 });
            }
        }
        for k in (t % 12..self.hoard.len()).step_by(12) {
            let p = self.hoard[k].pos;
            let gilt = self.nests.iter().any(|n| n.gilded && n.pure.is_none() && n.inside(p) > -14.0);
            self.hoard[k].fed = self.dirt(p).min(1.0).max(if gilt { super::plus::FED } else { 0.0 });
        }
    }
    pub(super) fn run_nests(&mut self, out: &mut Out) {
        self.feed(out);
        self.streak.1 -= DT;
        if self.streak.1 <= 0.0 {
            self.streak.0 = 0;
        }
        for i in 0..self.nests.len() {
            self.stir(i, out);
            self.stand_up(i);
            for k in self.run_throats(i, out) {
                self.mourn(i, k, out);
            }
            self.run_nest(i, out);
        }
    }

    /// Il nido si sveglia, e lo sporco cresce attorno alle gole vive e secca dove sono morte.
    fn stir(&mut self, i: usize, out: &mut Out) {
        let n = &mut self.nests[i];
        n.t += DT;
        let close = self.players.iter().map(|p| n.inside(p.pos)).fold(f32::MIN, f32::max);
        if !n.awake && n.pure.is_none() && close > -EARS {
            n.awake = true;
            out.ev.push(Ev::Sound(Snd::Roar, n.at, 1.0));
            let k = n.throats.len();
            out.ev.push(Ev::Label(match k {
                1 if n.aboard.is_none() => "A throat grown on its own: close it".into(),
                1 => format!("{}: one throat to close", n.name()),
                _ if n.aboard.is_some() => format!("{}: {k} throats to close", n.name()),
                _ if n.gilded => format!("The Gilded Nest is awake, and well guarded. Close all {k} throats to transform a miracle"),
                _ => format!("{}: the nest is awake, close all {k} throats", n.name()),
            }));
            if n.gilded {
                self.guard(i, out);
            }
        }
        let tick = self.tick as usize;
        let n = &mut self.nests[i];
        for (k, l) in n.throats.iter().enumerate().filter(|(k, _)| tick % 20 == k * 3 % 20) {
            if l.alive && n.awake {
                n.filth.change(l.at, 3.4 + 1.6 * l.size, |_| 0.02 * DT * 20.0);
            } else if !l.alive && n.pure.is_none() && n.filth.room[k] > DRY {
                n.filth.wither(k, (1.0 - DRY) * DT * 20.0 / DRYING);
            }
        }
    }

    /// Chi dorme in una stanza si alza quando qualcuno sta per entrarci.
    fn stand_up(&mut self, i: usize) {
        if self.tick % 15 != 0 || !self.nests[i].awake || self.nests[i].pure.is_some() || self.shift.is_none() {
            return;
        }
        let who = self.players[0].pos;
        let k = self.nests[i].dens.iter().enumerate().position(|(k, d)| {
            let r = self.nests[i].plan.rooms[k].r;
            !d.1 && d.0.distance(who) < r * 1.7 + 14.0 && d.0.distance(who) > 14.0
        });
        let Some(k) = k else { return };
        self.nests[i].dens[k].1 = true;
        let (at, big) = (self.nests[i].dens[k].0, self.nests[i].plan.rooms[k].r > 15.5);
        let yaw = (at.x - who.x).atan2(at.z - who.z);
        for j in 0..if big { 2 } else { 1 } {
            self.spawn_bred(Some(i), at + vec3(1.6 * j as f32 - 0.8, 0.0, 0.0), yaw, Mode::Fight);
        }
        for j in 0..if big { 0 } else { 3 } {
            let a = j as f32 * 2.1;
            self.spawn_flea(at + vec3(a.cos(), 0.0, a.sin()) * 1.3, yaw, Mode::Fight);
        }
    }

    /// Una gola è morta.
    fn mourn(&mut self, i: usize, k: usize, out: &mut Out) {
        let n = &self.nests[i];
        let (at, size) = (n.throats[k].at, n.throats[k].size);
        out.ev.push(Ev::Label(match n.alive() {
            0 if n.aboard.is_some() => format!("{}: chamber clear", n.name()),
            0 => "Last throat closed".into(),
            1 => "Throat closed: one left".to_string(),
            n => format!("Throat closed: {n} left"),
        }));
        self.scour(at, 3.2 * size, Vec3::Y, 4.0, |p| 1.0 - 0.25 * flat(p - at).length(), out);
    }

    /// La purificazione, quando le gole sono morte. Lo sporco se ne va con l'onda: raschiarlo serve a combatterci sopra.
    fn run_nest(&mut self, i: usize, out: &mut Out) {
        let mut n = &mut self.nests[i];
        if n.pure.is_none() && n.alive() == 0 && !n.throats.is_empty() {
            n.pure = Some(0.0);
            out.ev.push(Ev::Purified(n.at));
            out.ev.push(Ev::Sound(Snd::Bell, n.at, 1.0));
            out.ev.push(Ev::Label(if n.lone() { "Throat uprooted" } else { "NEST PURIFIED" }.into()));
            let seed = (n.kind == Kind::Womb && n.aboard.is_none() && !n.lone()).then(|| (n.at.x * 31.0 + n.at.z) as i32 as u32);
            self.players.iter_mut().for_each(|p| p.hp = 100.0);
            if let Some(seed) = seed {
                self.lend(seed, out);
            }
            if self.nests[i].gilded {
                let at = self.nests[i].at;
                self.bestow((at.x * 31.0 + at.z) as i32 as u32, out);
            }
            n = &mut self.nests[i];
        }
        // l'onda attraversa tutto il nido in cinque secondi
        const SWEEP: f32 = 5.0;
        let Some(was) = n.pure.filter(|t| *t < SWEEP + 1.0) else { return };
        let t = was + DT;
        n.pure = Some(t);
        let speed = (n.reach + 3.0) / SWEEP;
        let (at, r0, r1) = (n.at, was * speed, t * speed);
        if self.tick % 6 == 0 || t > SWEEP {
            // sotto e sopra le volte: qui la quota non conta
            n.filth.fade(at, r1);
        }
        let lids = n.vaults.clone();
        let ribs: Vec<u32> = n.ribs.iter().copied().chain(n.throats.iter().map(|l| l.prop)).collect();
        // a turno, una volta ogni due decimi di secondo
        for (k, id) in lids.iter().enumerate() {
            if self.tick as usize % 12 == k % 12 {
                self.melt(*id, at, r1, out);
            }
        }
        let mut fallen = vec![];
        for (k, id) in ribs.iter().enumerate() {
            let Some(w) = self.props.iter().position(|p| p.body.id == *id) else { continue };
            let b = &self.props[w].body;
            let mid = b.pose.transform_point(b.grid.origin + b.grid.dims.as_vec3() * b.grid.size * 0.5);
            let d = flat(mid - at).length();
            if d >= r0 && d < r1 || t > SWEEP {
                fallen.push((k, w));
            }
        }
        fallen.sort_by_key(|f| std::cmp::Reverse(f.1));
        // pesare costa: si guarda solo ciò che cade adesso
        let big = fallen.iter().map(|f| self.props[f.1].body.grid.mass()).fold(0.0, f32::max) * 0.15;
        for (k, w) in fallen {
            let heavy = self.props[w].body.grid.mass() > big;
            if self.chunks.len() < 90 && (heavy || k % 3 == 0) {
                self.topple(w, at, out);
            }
            self.crumble(w, out);
        }
    }

    /// Una struttura perde l'appoggio e cade in fuori.
    pub(super) fn topple(&mut self, w: usize, at: Vec3, out: &mut Out) {
        let old = self.chunks.len();
        let g = &mut self.props[w].body.grid;
        let feet: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y < 3).collect();
        feet.into_iter().for_each(|i| _ = g.remove(i));
        let foot = self.props[w].body.pose.translation;
        self.settle(w, foot, out);
        for c in self.chunks.iter().skip(old) {
            let b = &mut self.phys.bodies[c.rb];
            let away = flat(b.center_of_mass() - at).normalize_or(Vec3::X);
            b.set_angvel(Vec3::Y.cross(away) * 2.0, true);
            b.set_linvel(away * 1.4 + Vec3::Y * 0.6, true);
        }
        self.wake(foot);
    }

    /// Ciò che resta di una struttura va in polvere.
    pub(super) fn crumble(&mut self, w: usize, out: &mut Out) {
        let p = self.props.remove(w);
        if let Some(c) = p.collider {
            self.phys.remove_collider(c);
        }
        let (g, pose) = (&p.body.grid, p.body.pose);
        let step = (g.count / 26).max(1);
        let cells: Vec<_> =
            g.solid().step_by(step).map(|i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
        if !cells.is_empty() {
            out.ev.push(Ev::Voxels { cells, size: 0.08, dir: Vec3::Y, force: 3.0 });
        }
    }

    /// Una volta si disfa in polvere dal centro del nido verso fuori: nessun masso cade in testa a chi è sotto.
    fn melt(&mut self, id: u32, mid: Vec3, r: f32, out: &mut Out) {
        let Some(w) = self.props.iter().position(|p| p.body.id == id) else { return };
        let b = &mut self.props[w].body;
        let (pose, g) = (b.pose, &mut b.grid);
        let gone: Vec<usize> =
            g.solid().filter(|&i| flat(pose.transform_point(g.center(g.cell_of(i))) - mid).length() < r).collect();
        if gone.is_empty() {
            return;
        }
        let step = (gone.len() / 60).max(1);
        let cells = gone.iter().step_by(step).map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.09, dir: Vec3::Y, force: 3.0 });
        gone.into_iter().for_each(|i| _ = g.remove(i));
        if g.count == 0 {
            self.crumble(w, out);
        } else {
            self.sync_shape(w);
        }
    }
}
