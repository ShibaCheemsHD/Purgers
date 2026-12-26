//! I nidi: grandi grappoli di stanze e gallerie, coperti di sporco, dove la carne tesse i nemici sui telai.
//!
//! Prima si assalta: ogni telaio crollato smette di generare, e lo sporco della sua zona secca. Poi si purifica:
//! quando i telai sono giù e lo sporco è poco, la zona si libera da sola. Finché un telaio è in piedi, attorno a
//! lui lo sporco torna.
//!
//! Sono di tre tipi (`Kind`). Le piante stanno in `plan.rs`, le forme in `lair.rs`, i telai in `loom.rs`.
use super::flayed::flat;
use super::loom::{self, Loom};
use super::plan::{End, Plan, Room};
use super::soil::{Soil, lump};
use super::voxel::{Grid, hash3, mat};
use super::{DT, Ev, Out, Snd, World, lair};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Lato di una casella di sporco, in metri.
pub const CELL: f32 = 0.25;
/// Caselle per lato di un riquadro: la grafica rifà solo i riquadri cambiati.
pub const TILE: usize = 10;
/// Sporco che può restare: sotto questa parte la zona si libera da sola.
pub const ENOUGH: f32 = 0.40;
/// Larghezza di una chiazza, in metri; quanto ne può restare perché il resto salti via; sotto quanto sporco non conta.
const PATCH: f32 = 3.0;
const LEFT: f32 = 0.35;
const WORTH: f32 = 14.0;
/// Un isolotto di tante caselle o meno è un rimasuglio, e sparisce: un metro e mezzo quadro.
const CRUMB: usize = 24;
/// Secondi per chiudere un'altra chiazza e allungare la serie; Grazia per ogni chiazza, e quanta se ne aggiunge.
const STREAK: f32 = 6.0;
const ALMS: (f32, f32, u32) = (1.5, 0.5, 5);
/// Quanto oltre il suo bordo il nido si accorge di chi arriva.
const EARS: f32 = 7.0;
/// Dove un telaio è crollato lo sporco secca fino a questa parte, in tanti secondi.
const DRY: f32 = 0.50;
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
            Kind::Womb => "GREMBO",
            Kind::Ossuary => "OSSARIO",
            Kind::Crypt => "CRIPTA",
        }
    }
}

/// Cosa se n'è andato con una passata.
#[derive(Default)]
pub struct Swept {
    pub cells: Vec<Vec3>,
    /// Spessore tolto, sommato su tutte le caselle.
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
    total: f32,
    /// Di quale telaio è la zona, e quanto spessore ci può ancora stare, 0..1.
    owner: Vec<u8>,
    room: Vec<f32>,
    /// Di quale chiazza fa parte ogni casella; di ogni chiazza quanto ce n'era, quanto ne resta, e se è chiusa.
    patch: Vec<u32>,
    stock: Vec<(f32, f32, bool)>,
    /// Cambia quando cambia il riquadro.
    pub revs: Vec<u32>,
}

impl Filth {
    fn new(mid: Vec3, plan: &Plan, looms: &[Loom], soil: &Soil, seed: u32) -> Filth {
        let tiles = ((plan.reach() + 3.0) * 2.0 / (TILE as f32 * CELL)).ceil() as usize;
        let side = tiles * TILE;
        let half = side as f32 * CELL * 0.5;
        let at = vec3(mid.x - half, 0.0, mid.z - half);
        let spot = |i: usize| (vec2((i % side) as f32, (i / side) as f32) + 0.5) * CELL;
        let low: Vec<f32> = (0..side * side).map(|i| soil.at(at + vec3(spot(i).x, 0.0, spot(i).y))).collect();
        let full: Vec<f32> = (0..side * side)
            .map(|i| {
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
            })
            .collect();
        let owner = (0..side * side)
            .map(|i| {
                let p = at + vec3(spot(i).x, 0.0, spot(i).y);
                let d = |k: &usize| flat(looms[*k].at - p).length_squared();
                (0..looms.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(0) as u8
            })
            .collect();
        // le chiazze: ogni casella va al centro più vicino di una griglia storta
        let wide = (side as f32 * CELL / PATCH).ceil() as i32 + 1;
        let patch = (0..side * side)
            .map(|i| {
                let q = (spot(i) + (vec2(lump(spot(i) * 0.9, seed + 11), lump(spot(i) * 0.9, seed + 12)) - 0.5)) / PATCH;
                let c = q.floor().as_ivec2();
                let heart = |x: i32, y: i32| {
                    let j = |k| hash3(IVec3::new(x, k, y), seed) * 0.7 + 0.15;
                    vec2(x as f32 + j(1), y as f32 + j(2))
                };
                let near = (0..9).map(|k| (c.x + k % 3 - 1, c.y + k / 3 - 1));
                let (x, y) = near.min_by(|a, b| heart(a.0, a.1).distance(q).total_cmp(&heart(b.0, b.1).distance(q))).unwrap();
                ((x + 1) + (y + 1) * (wide + 2)) as u32
            })
            .collect();
        let room = vec![1.0; looms.len()];
        let stock = vec![(0.0, 0.0, false); ((wide + 2) * (wide + 2)) as usize];
        let revs = vec![1; tiles * tiles];
        let mut f = Filth { at, tiles, side, now: full, full: vec![], low, total: 0.0, owner, room, patch, stock, revs };
        // niente schizzi isolati, fin dall'inizio
        let all: Vec<usize> = (0..side * side).collect();
        f.crumbs(&all);
        f.full = f.now.clone();
        f.total = f.full.iter().sum::<f32>().max(1.0);
        for i in 0..f.now.len() {
            let s = &mut f.stock[f.patch[i] as usize];
            (s.0, s.1) = (s.0 + f.full[i], s.1 + f.full[i]);
        }
        f
    }

    fn set(&mut self, i: usize, v: f32) {
        self.stock[self.patch[i] as usize].1 += v - self.now[i];
        self.now[i] = v;
        self.touch((i % self.side) as i32, (i / self.side) as i32);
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

    /// La zona del telaio `k` secca: lo spessore scende a tutta la zona, poco per volta.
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
    fn mid(&self, i: usize) -> Vec3 {
        let p = self.at + vec3((i % self.side) as f32 + 0.5, 0.0, (i / self.side) as f32 + 0.5) * CELL;
        vec3(p.x, self.low[i], p.z)
    }
    /// Spessore sotto i piedi di chi sta in `p`: zero se è più in alto.
    fn under(&self, p: Vec3) -> f32 {
        let q = ((p - self.at) / CELL).floor().as_ivec3();
        let v = self.cell(q.x, q.z);
        if v > 0.0 && (p.y - self.low[q.x as usize + q.z as usize * self.side]).abs() < 0.35 { v } else { 0.0 }
    }
    /// Quanto ne resta, 0..1.
    pub fn left(&self) -> f32 {
        self.now.iter().sum::<f32>() / self.total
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
                    out.much += was - v;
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
            let mid = if rest.is_empty() { at } else { rest.iter().map(|&i| self.mid(i)).sum::<Vec3>() / rest.len() as f32 };
            for &i in &rest {
                out.much += self.now[i];
                out.cells.push(self.mid(i));
                self.set(i, 0.0);
            }
            bare.extend(rest);
            if had > WORTH {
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

/// Un'arteria: dal telaio con lo stesso numero fino al cuore del nido. Si affloscia quando il telaio cade.
pub struct Cord {
    /// Tratti: da, a, nelle coordinate del mondo viste dall'alto.
    pub path: Vec<Vec2>,
}
/// Una luce malata: dove, quanto arriva lontano, quanto è forte, e i telai che la tengono accesa.
pub struct Lamp {
    pub at: Vec3,
    pub far: f32,
    pub power: f32,
    pub looms: Vec<usize>,
}

pub struct Nest {
    pub kind: Kind,
    /// Centro, a terra: per i nidi scavati è il fondo della stanza centrale.
    pub at: Vec3,
    /// Dal centro al punto più lontano.
    pub reach: f32,
    pub plan: Plan,
    pub filth: Filth,
    pub looms: Vec<Loom>,
    pub cords: Vec<Cord>,
    pub lamps: Vec<Lamp>,
    pub awake: bool,
    /// Secondi da quando è stato purificato.
    pub pure: Option<f32>,
    /// Le strutture d'osso e di carne, che crollano alla fine.
    pub ribs: Vec<u32>,
    /// Le volte, che alla fine si disfano e lasciano entrare la luce.
    pub vaults: Vec<u32>,
    t: f32,
}
impl Nest {
    pub fn alive(&self) -> usize {
        self.looms.iter().filter(|s| s.alive).count()
    }
    /// Metri dal bordo del nido, positivi dentro.
    pub fn inside(&self, p: Vec3) -> f32 {
        self.plan.inside(vec2(p.x - self.at.x, p.z - self.at.z)).0
    }
}

/// Dove mettere le cose di un nido mentre lo si costruisce.
struct Site<'a> {
    w: &'a mut World,
    at: Vec3,
    plan: Plan,
    ribs: Vec<u32>,
    looms: Vec<Loom>,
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
    /// Zanna piantata in `q` che si piega verso `lean`.
    fn fang(&mut self, q: Vec2, lean: Vec2, tall: f32, seed: u32) {
        let p = self.on(q);
        self.put(p, lair::RIB_FOOT, (-lean.y).atan2(lean.x), lair::rib(tall, seed % 6));
    }
    fn low(&mut self, q: Vec2, foot: Vec3, yaw: f32, g: Grid) {
        let p = self.on(q);
        let i = self.put(p, foot, yaw, g);
        self.w.props[i].low = true;
    }
    /// Lì il terreno è abbastanza piano da posarci qualcosa? Sulle pareti resterebbe appeso.
    fn level(&self, q: Vec2) -> bool {
        [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].iter().all(|d| {
            let p = self.at + vec3(q.x + d.x * 0.45, 0.0, q.y + d.y * 0.45);
            self.w.soil.slope(p).length() < 0.65
        })
    }
    fn free(&self, q: Vec2, r: f32) -> bool {
        self.taken.iter().all(|(c, w)| c.distance(q) > w + r)
    }
    fn loom(&mut self, (q, out, size): (Vec2, Vec2, f32)) {
        let k = self.looms.len();
        let (p, dir) = (self.on(q), vec3(out.x, 0.0, out.y));
        let mut l = Loom::new(0, p, dir, size, k + self.seed as usize);
        let i = self.w.add(p - Vec3::Y * 0.10, loom::facing(dir), loom::grid(size, l.weave));
        l.prop = self.w.props[i].body.id;
        self.looms.push(l);
        // davanti serve posto per uscire
        self.taken.push((q, 1.7 * size));
        self.taken.push((q + out * 2.0 * size, 1.3 * size));
    }

    /// Una cosa contro la parete, o sul bordo di uno spiazzo: `out` guarda verso il centro.
    fn dress(&mut self, q: Vec2, out: Vec2, deep: f32, k: usize) {
        let s = self.seed + k as u32;
        let back = vec3(out.x, 0.0, out.y);
        match self.h(k, 1) {
            v if v < 0.34 => {
                // costole che seguono la parete, alte quanto lei
                let tall = if deep > 0.0 { (deep * 0.72).clamp(2.0, 4.0) } else { 2.2 + 1.8 * self.h(k, 2) };
                self.fang(q, out, (tall * 4.0).round() / 4.0, s);
                self.taken.push((q, 0.8));
            }
            v if v < 0.62 && deep > 0.0 => {
                let p = self.on(q - out * 0.25);
                self.put(p, lair::PODS_MID, loom::facing(back), lair::pods(s % 4));
                self.taken.push((q, 1.1));
            }
            v if v < 0.76 => {
                self.low(q + out * 0.5, lair::EGGS_MID, v * 40.0, lair::eggs(s % 5));
                self.taken.push((q, 0.9));
            }
            v if v < 0.88 => {
                let p = self.on(q + out * 0.3);
                self.put(p, lair::STALKS_MID, v * 50.0, lair::stalks(s % 4));
                self.taken.push((q, 0.8));
            }
            v => {
                self.low(q + out * 0.6, lair::HEAP_MID, v * 60.0, lair::heap(s % 3));
                self.taken.push((q, 1.1));
            }
        }
    }

    fn fill_room(&mut self, k: usize) {
        let r = self.plan.rooms[k];
        let doors = self.plan.doors(k);
        let n = (TAU * r.r / 1.45) as usize;
        for i in 0..n {
            let id = k * 40 + i;
            let a = (i as f32 + 0.35 * self.h(id, 3)) * TAU / n as f32;
            let off = |b: f32| ((a - b + PI).rem_euclid(TAU) - PI).abs();
            if doors.iter().any(|(b, w)| off(*b) < *w) {
                continue;
            }
            let u = Vec2::from_angle(a);
            // il muro non è un cerchio: lo cerco
            let edge = (0..18).map(|j| r.r + 0.9 - 0.2 * j as f32).find(|l| {
                let q = r.at + u * *l;
                self.plan.inside(q).0 > 0.35 && self.level(q)
            });
            let Some(edge) = edge else { continue };
            let q = r.at + u * edge;
            if self.free(q, 0.7) && (r.deep > 0.0 || self.h(id, 5) < 0.55) {
                self.dress(q, -u, r.deep, id);
            }
        }
        // in mezzo: roba bassa, che non chiude la strada
        for i in 0..(r.r * 1.6) as usize {
            let id = 400 + k * 40 + i;
            let a = i as f32 * 2.4 + self.h(id, 1);
            let q = r.at + Vec2::from_angle(a) * r.r * (0.32 + 0.36 * self.h(id, 2));
            if !self.free(q, 1.1) {
                continue;
            }
            let yaw = self.h(id, 4) * TAU;
            match self.h(id, 3) {
                v if v < 0.38 => self.low(q, lair::EGGS_MID, yaw, lair::eggs(id as u32 % 5)),
                v if v < 0.62 => self.low(q, lair::HEAP_MID, yaw, lair::heap(id as u32 % 3)),
                v if v < 0.82 => self.low(q, lair::SPINE_MID, yaw, lair::spine(id as u32 % 5)),
                _ => {
                    let p = self.on(q);
                    self.put(p, lair::WRECK_MID, yaw, lair::wreck());
                }
            }
            self.taken.push((q, 1.3));
        }
    }

    fn fill_way(&mut self, k: usize) {
        let w = self.plan.ways[k];
        let (a, b, deep) = self.plan.span(&w);
        let long = a.distance(b);
        let d = (b - a) / long;
        let side = d.perp();
        let yaw = loom::facing(vec3(d.x, 0.0, d.y));
        if w.lid {
            // una bocca a ogni capo, e brandelli da scostare in mezzo
            for (q, turn) in [(a + d * 0.9, PI), (b - d * 0.9, 0.0)] {
                let p = self.on(q);
                self.put(p, lair::MAW_MID, yaw + turn, lair::maw());
                self.taken.push((q, 2.0));
            }
            for u in [0.36, 0.68] {
                let p = self.on(a + d * long * u);
                let i = self.put(
                    p,
                    lair::VEIL_MID,
                    yaw + 0.2 * (u - 0.5),
                    lair::veil((k + (u * 10.0) as usize) as u32 % 3),
                );
                self.w.props[i].soft = true;
            }
        }
        let n = (long / if w.lid { 1.7 } else { 2.3 }) as usize;
        for i in 0..n {
            let id = 700 + k * 40 + i;
            let u = (i as f32 + 0.5) / n as f32;
            let c = a + d * long * u;
            let here = deep.0 + (deep.1 - deep.0) * u;
            for e in [-1.0f32, 1.0] {
                let s = side * e;
                if !w.lid && here > 0.9 {
                    // zanne sui due orli, che si chiudono sopra la trincea
                    let far = |j: usize| c + s * (w.wide * 0.5 + 1.15 + 0.3 * self.h(id, 7) + 0.25 * j as f32);
                    let Some(q) = (0..10).map(far).find(|q| self.level(*q)) else { continue };
                    let tall = 1.6 + 0.36 * here + 0.5 * self.h(id, 8);
                    if self.plan.inside(q).0 < -0.3 && self.free(q, 0.4) {
                        self.fang(q, -s, (tall * 4.0).round() / 4.0, (id as f32 + e) as u32);
                    }
                }
                // ai piedi delle pareti, un lato sì e uno no: in mezzo si deve passare
                if here > 1.2 && (i % 2 == 0) == (e > 0.0) {
                    let near = |j: usize| c + s * (w.wide * 0.5 - 0.35 - 0.15 * j as f32);
                    let q = (0..6).map(near).find(|q| self.level(*q)).unwrap_or(c);
                    if q != c && self.free(q, 0.6) {
                        let p = self.on(q);
                        let v = self.h(id, 9);
                        if v < 0.45 && self.free(q, 1.3) {
                            self.put(p, lair::PODS_MID, loom::facing(vec3(-s.x, 0.0, -s.y)), lair::pods(id as u32 % 4));
                        } else if v < 0.8 {
                            self.low(q, lair::EGGS_MID, v * 30.0, lair::eggs(id as u32 % 5));
                        } else {
                            self.low(q, lair::HEAP_MID, v * 30.0, lair::heap(id as u32 % 3));
                        }
                    }
                }
            }
        }
    }

    /// La carcassa dell'ossario: cranio, navata, guglie, coda.
    fn carcass(&mut self, dir: Vec2) {
        let q = Vec2::from_angle(dir.to_angle() - FRAC_PI_2);
        let yaw = loom::facing(vec3(dir.x, 0.0, dir.y));
        for k in 0..9 {
            let c = vec2(0.0, 8.6 - lair::BAY * k as f32);
            let p = self.on(q.rotate(c));
            self.put(p, lair::BAY_MID, yaw, lair::bay(k as u32 % 3));
            for e in [-1.0, 1.0] {
                self.taken.push((q.rotate(c + vec2(e * 3.5, 0.0)), 0.9));
            }
        }
        let p = self.on(q.rotate(vec2(0.0, 13.0)));
        self.put(p, lair::SKULL_MID, yaw, lair::skull());
        self.taken.push((q.rotate(vec2(0.0, 13.0)), 4.0));
        for c in [vec2(16.0, 3.0), vec2(-16.0, -4.0)] {
            let p = self.on(q.rotate(c));
            self.put(p, lair::SPIRE_MID, c.x, lair::spire());
            self.taken.push((q.rotate(c), 2.0));
        }
        // la coda: vertebre sempre più lontane, in curva
        for k in 0..5 {
            let a = -1.62 + 0.13 * k as f32;
            let c = vec2(6.0, -9.0) + Vec2::from_angle(a - 0.55) * (4.0 + 3.6 * k as f32);
            let t = q.rotate(Vec2::from_angle(a - 0.45));
            self.low(q.rotate(c), lair::SPINE_MID, (-t.y).atan2(t.x), lair::spine(k as u32));
            self.taken.push((q.rotate(c), 1.6));
        }
        // le zampe: ossa lunghe piantate ai fianchi, come se fosse crollata su sé stessa
        for (x, z) in [(6.4, 9.5), (-6.4, 9.0), (6.8, -9.0), (-6.8, -9.5)] {
            for i in 0..3 {
                let s = f32::signum(x);
                let c = vec2(x + s * 1.7 * i as f32, z + 0.7 * i as f32);
                self.fang(q.rotate(c), q.rotate(vec2(-s, 0.2)), 4.0 - 0.75 * i as f32, i + 2);
                self.taken.push((q.rotate(c), 0.8));
            }
        }
    }
}

// ----------------------------------------------------------------------- mondo

impl World {
    /// Costruisce un nido col centro in `at` e l'ingresso principale verso `dir`.
    pub fn spawn_nest(&mut self, kind: Kind, at: Vec3, dir: Vec3) {
        let face = vec2(dir.x, dir.z);
        self.build_nest(kind, kind.plan().turn(face), at, face);
    }
    /// Un telaio solo su uno spiazzo, per guardarlo e provarlo.
    pub fn lone_loom(&mut self, at: Vec3, dir: Vec3, size: f32) {
        let yard = Room { at: Vec2::ZERO, r: 5.0, deep: 0.0, lid: None };
        let face = vec2(dir.x, dir.z);
        let plan = Plan {
            rooms: vec![yard],
            ways: vec![],
            looms: vec![],
            free: vec![(Vec2::ZERO, face, size)],
            hills: vec![],
            spin: 0.0,
        };
        self.build_nest(Kind::Womb, plan, at, face);
    }
    fn build_nest(&mut self, kind: Kind, plan: Plan, at: Vec3, face: Vec2) {
        let mid = vec2(at.x, at.z);
        let bare = plan.ways.is_empty();
        plan.hills.iter().for_each(|h| self.soil.raise(mid + h.0, h.1, h.2));
        let digs = plan.digs(mid);
        if !digs.is_empty() {
            let list: Vec<_> = digs.iter().map(|d| d.0).collect();
            self.soil.dig(&list, |k| digs[k].1);
        }
        self.lay();
        let at = self.soil.on(at);
        let seed = 100 * (kind as u32 + 1);
        let mut s = Site { w: self, at, plan: plan.clone(), ribs: vec![], looms: vec![], taken: vec![], seed };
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
            lid.posts.iter().for_each(|c| s.taken.push((q + Vec2::from_angle(-yaw).rotate(*c), 1.2)));
        }
        plan.all_looms().into_iter().for_each(|l| s.loom(l));
        if kind == Kind::Ossuary {
            s.carcass(face);
        } else if !bare {
            let p = s.on(plan.rooms[0].at);
            s.put(p, lair::MOUND_MID, 0.4, lair::mound());
            s.taken.push((plan.rooms[0].at, 1.8));
        }
        // le strade restano libere: i capi delle gallerie e l'asse che attraversa ogni stanza
        for w in plan.ways.iter() {
            let (a, b, _) = plan.span(w);
            s.taken.push((a - (b - a).normalize() * 1.3, 2.0));
            if let End::In(_) = w.to {
                s.taken.push((b + (b - a).normalize() * 1.3, 2.0));
            }
        }
        (0..if bare { 0 } else { plan.rooms.len() }).for_each(|k| s.fill_room(k));
        if kind != Kind::Ossuary {
            (0..plan.ways.len()).for_each(|k| s.fill_way(k));
        }
        let (ribs, looms) = (s.ribs, s.looms);
        let flatten = |p: Vec3| vec2(p.x, p.z);
        let cords = looms.iter().enumerate().map(|(k, l)| {
            let q = flatten(l.at) - mid;
            let r = plan.room_of(q);
            let mut path = vec![flatten(l.at)];
            // passa accanto al centro della stanza, non sopra a tutte le altre
            let off = Vec2::from_angle(k as f32 * 2.4) * 0.9;
            if r != 0 {
                path.push(mid + plan.rooms[r].at + off);
            }
            path.extend(plan.home(r).into_iter().map(|p| mid + p + off * 0.8));
            Cord { path }
        });
        let cords = cords.collect();
        let lamps = plan.rooms.iter().enumerate().map(|(k, r)| {
            let mine = |l: &Loom| plan.room_of(flatten(l.at) - mid) == k;
            let up = match (r.lid.is_some(), r.deep > 0.0) {
                (true, _) => 2.6,
                (_, true) => r.deep * 0.75,
                _ => 4.6,
            };
            let power = if r.deep > 0.0 { 0.55 + (r.r / 10.0).powi(2) } else { 2.4 * (r.r / 8.0).powi(2) };
            Lamp {
                at: self.soil.on(vec3(mid.x + r.at.x, 0.0, mid.y + r.at.y)) + Vec3::Y * up,
                far: r.r * 2.2 + 3.0,
                power,
                looms: (0..looms.len()).filter(|&i| mine(&looms[i])).collect(),
            }
        });
        let lamps = lamps.collect();
        let filth = Filth::new(at, &plan, &looms, &self.soil, 4 + kind as u32 * 20);
        self.nests.push(Nest {
            kind,
            at,
            reach: plan.reach(),
            plan,
            filth,
            looms,
            cords,
            lamps,
            awake: false,
            pure: None,
            ribs,
            vaults,
            t: 0.0,
        });
    }

    /// Dove mettersi per vedere il nido `k` da fuori, e il verso opposto a dove sta.
    pub fn doorstep(&self, k: usize) -> (Vec3, Vec3) {
        let n = &self.nests[k];
        let gate =
            n.plan.ways.iter().find_map(|w| if let End::Out(p) = w.to { Some((p, n.plan.span(w))) } else { None });
        let (p, (a, b, _)) = gate.unwrap();
        let d = (b - a).normalize();
        let q = p + d * 5.0;
        (self.soil.on(n.at + vec3(q.x, 0.0, q.y)), vec3(d.x, 0.0, d.y))
    }

    /// Toglie sporco entro `r` da `at`, tanto quanto dice `f` in quel punto, e lo fa schizzare via.
    pub(super) fn scour(&mut self, at: Vec3, r: f32, dir: Vec3, force: f32, f: impl Fn(Vec3) -> f32, out: &mut Out) -> Swept {
        let mut got = Swept::default();
        for n in self.nests.iter_mut().filter(|n| flat(n.at - at).length() < n.reach + 4.0 + r) {
            let mut one = n.filth.change(at, r, |p| -f(p).max(0.0));
            got.much += one.much;
            got.cells.append(&mut one.cells);
            got.shut.append(&mut one.shut);
        }
        for mid in &got.shut {
            self.streak = (self.streak.0 + 1, STREAK);
            out.ev.push(Ev::Patch { at: *mid, streak: self.streak.0 });
            out.ev.push(Ev::Sound(Snd::Splat, *mid, 0.8));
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

    pub(super) fn run_nests(&mut self, out: &mut Out) {
        self.streak.1 -= DT;
        if self.streak.1 <= 0.0 {
            self.streak.0 = 0;
        }
        for i in 0..self.nests.len() {
            self.stir(i, out);
            for k in self.run_looms(i, out) {
                self.mourn(i, k, out);
            }
            self.run_nest(i, out);
        }
    }

    /// Il nido si sveglia, e lo sporco cresce attorno ai telai vivi e secca dove sono caduti.
    fn stir(&mut self, i: usize, out: &mut Out) {
        let n = &mut self.nests[i];
        n.t += DT;
        let close = self.players.iter().map(|p| n.inside(p.pos)).fold(f32::MIN, f32::max);
        if !n.awake && n.pure.is_none() && close > -EARS {
            n.awake = true;
            out.ev.push(Ev::Sound(Snd::Roar, n.at, 1.0));
            let k = n.looms.len();
            out.ev.push(Ev::Label(format!("{}: il nido si è svegliato, abbatti i {k} telai", n.kind.name())));
        }
        let tick = self.tick as usize;
        for (k, l) in n.looms.iter().enumerate().filter(|(k, _)| tick % 20 == k * 3 % 20) {
            if l.alive && n.awake {
                n.filth.change(l.at, 2.8 + 0.8 * l.size, |_| 0.02 * DT * 20.0);
            } else if !l.alive && n.pure.is_none() && n.filth.room[k] > DRY {
                n.filth.wither(k, (1.0 - DRY) * DT * 20.0 / DRYING);
            }
        }
    }

    /// Un telaio è crollato.
    fn mourn(&mut self, i: usize, k: usize, out: &mut Out) {
        let n = &self.nests[i];
        let (at, size) = (n.looms[k].at, n.looms[k].size);
        out.ev.push(Ev::Label(match n.alive() {
            0 => "Ultimo telaio abbattuto: ora ripulisci".into(),
            1 => "Telaio abbattuto: ne resta uno".to_string(),
            n => format!("Telaio abbattuto: ne restano {n}"),
        }));
        self.scour(at, 2.0 * size, Vec3::Y, 4.0, |p| 1.0 - 0.4 * flat(p - at).length(), out);
    }

    /// La purificazione, quando i telai sono giù e lo sporco è poco.
    fn run_nest(&mut self, i: usize, out: &mut Out) {
        let n = &mut self.nests[i];
        if n.pure.is_none() && n.alive() == 0 && self.tick % 10 == 0 && n.filth.left() < ENOUGH {
            n.pure = Some(0.0);
            out.ev.push(Ev::Purified(n.at));
            out.ev.push(Ev::Sound(Snd::Bell, n.at, 1.0));
            out.ev.push(Ev::Label("ZONA PURIFICATA".into()));
            self.players.iter_mut().for_each(|p| p.hp = 100.0);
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
        let ribs: Vec<u32> = n.ribs.iter().copied().chain(n.looms.iter().map(|l| l.prop)).collect();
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
        let big = self.props.iter().map(|p| p.body.grid.mass()).fold(0.0, f32::max) * 0.15;
        for (k, w) in fallen {
            let heavy = self.props[w].body.grid.mass() > big;
            if self.chunks.len() < 90 && (heavy || k % 3 == 0) {
                self.topple(w, at, out);
            }
            self.crumble(w, out);
        }
    }

    /// Una struttura perde l'appoggio e cade in fuori.
    fn topple(&mut self, w: usize, at: Vec3, out: &mut Out) {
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
