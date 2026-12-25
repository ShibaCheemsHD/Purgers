//! I nidi: sporco che copre il terreno, sacche che lo nutrono e sfornano nemici, ossa e carne attorno.
//!
//! Prima si assalta: ogni sacca rotta smette di generare. Poi si purifica: senza sacche lo sporco non ricresce
//! più, e quando ne resta poco la zona si libera da sola. Finché una sacca è viva, attorno a lei lo sporco torna.
//!
//! Sono di cinque tipi (`Kind`), tre in superficie e due sotto terra. La taglia di una sacca dice cosa ne esce:
//! piccola solo pulci, grande solo scorticati. Una sacca appesa cade e scoppia se perde ciò che la regge.
use super::flayed::{Flayed, flat};
use super::lair;
use super::soil::{Pit, Soil, lump};
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Group, Mode, Out, Shot, Snd, World};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};

/// Lato di una casella di sporco, in metri.
pub const CELL: f32 = 0.25;
/// Caselle per lato di un riquadro: la grafica rifà solo i riquadri cambiati.
pub const TILE: usize = 10;
/// Sporco che può restare: sotto questa parte la zona si libera da sola.
pub const ENOUGH: f32 = 0.15;
/// Quanto oltre il suo bordo il nido si accorge di chi arriva; sotto terra sente solo chi gli è sopra o dentro.
const EARS: f32 = 7.5;
const DEAF: f32 = 1.5;
/// Secondi tra un'uscita e l'altra dalla stessa sacca.
const EVERY: f32 = 6.0;
/// Vivi oltre i quali il nido aspetta. Le pulci restano sotto le sei: da solo non arriva a un rito.
const MAX_FLEAS: usize = 5;
const MAX_FLAYED: usize = 7;
/// Le tre taglie di sacca.
const SMALL: f32 = 0.65;
const GREAT: f32 = 1.45;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Covo: due sacche e tre artigli, si pulisce in un attimo.
    Den,
    /// Ossario: costole giganti in cerchio, sopra una collina.
    Ossuary,
    /// Guglia: una torre di carne con le sacche appese. Se la torre cade, cadono anche loro.
    Spire,
    /// Tana: una buca piccola sotto una crosta.
    Burrow,
    /// Cripta: una caverna grande, la volta poggia su quattro colonne.
    Crypt,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Den => "COVO",
            Kind::Ossuary => "OSSARIO",
            Kind::Spire => "GUGLIA",
            Kind::Burrow => "TANA",
            Kind::Crypt => "CRIPTA",
        }
    }
    /// Raggio dello sporco.
    fn reach(self) -> f32 {
        match self {
            Kind::Den => 3.4,
            Kind::Ossuary => 6.6,
            Kind::Spire => 5.4,
            Kind::Burrow => 4.6,
            Kind::Crypt => 8.4,
        }
    }
    pub fn pit(self, at: Vec3, dir: Vec3) -> Option<Pit> {
        match self {
            Kind::Burrow => Some(Pit { at, r: 4.2, deep: 3.5, dir, run: 8.5, wide: 2.8 }),
            Kind::Crypt => Some(Pit { at, r: 7.4, deep: 4.8, dir, run: 9.5, wide: 3.6 }),
            _ => None,
        }
    }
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
    /// Cambia quando cambia il riquadro.
    pub revs: Vec<u32>,
}

impl Filth {
    fn new(mid: Vec3, reach: f32, under: bool, soil: &Soil, seed: u32) -> Filth {
        let tiles = (reach * 1.45 * 2.0 / (TILE as f32 * CELL)).ceil() as usize;
        let side = tiles * TILE;
        let half = side as f32 * CELL * 0.5;
        let at = vec3(mid.x - half, 0.0, mid.z - half);
        let spot = |i: usize| (vec2((i % side) as f32, (i / side) as f32) + 0.5) * CELL;
        let low: Vec<f32> = (0..side * side).map(|i| soil.at(at + vec3(spot(i).x, 0.0, spot(i).y))).collect();
        let full: Vec<f32> = (0..side * side)
            .map(|i| {
                let q = spot(i) - half;
                let a = q.y.atan2(q.x);
                // lingue che si allungano, e qualche chiazza staccata
                let edge = 1.0 + 0.17 * (a * 3.0 + 0.5).sin() + 0.12 * (a * 7.0 + 2.0).sin();
                let edge = reach * edge + 1.6 * (lump(q * 0.8, seed + 1) - 0.5);
                let core = ((edge - q.length()) / 1.4).clamp(0.0, 1.0);
                let far = q.length() < reach * 1.4;
                let spot = if far { ((lump(q * 0.9, seed + 5) - 0.76) * 6.0).clamp(0.0, 0.6) } else { 0.0 };
                let v = core.max(spot) * (0.62 + 0.38 * lump(q * 1.7, seed + 9));
                // sotto terra non esce dal bordo della buca
                if v < 0.12 || under && low[i] > -0.5 { 0.0 } else { v }
            })
            .collect();
        let total = full.iter().sum();
        Filth { at, tiles, side, now: full.clone(), full, low, total, revs: vec![1; tiles * tiles] }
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

    /// Cambia lo spessore entro `r` da `at`: `f` dà la variazione in quel punto. Restituisce le caselle consumate.
    fn change(&mut self, at: Vec3, r: f32, f: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
        let lo = ((at - r - self.at) / CELL).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((at + r - self.at) / CELL).ceil().as_ivec3().min(IVec3::splat(self.side as i32));
        let mut gone = vec![];
        for z in lo.z..hi.z {
            for x in lo.x..hi.x {
                let i = x as usize + z as usize * self.side;
                let p = self.mid(i);
                // chi pulisce sopra la volta non pulisce anche sotto
                if flat(p - at).length() > r || (p.y - at.y).abs() > r + 0.8 {
                    continue;
                }
                let was = self.now[i];
                let mut v = (was + f(p)).clamp(0.0, self.full[i]);
                if v < was && v < 0.10 {
                    v = 0.0;
                }
                if v == was {
                    continue;
                }
                self.now[i] = v;
                if v < was {
                    gone.push(p);
                }
                // il bordo di un riquadro si vede anche da quello accanto
                for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let (a, b) = ((x + dx) / TILE as i32, (z + dz) / TILE as i32);
                    if (0..self.tiles as i32).contains(&a) && (0..self.tiles as i32).contains(&b) {
                        let r = &mut self.revs[a as usize + b as usize * self.tiles];
                        *r = r.wrapping_add(1);
                    }
                }
            }
        }
        gone
    }
}

pub struct Sac {
    pub body: Body,
    /// Quanto manca allo scoppio: 1 intera, 0 scoppia.
    pub pool: f32,
    pub alive: bool,
    pub size: f32,
    /// Verso della bocca: in su se poggia a terra, in giù se pende da un soffitto.
    up: Vec3,
    /// Struttura che la regge e il punto in cui è attaccata.
    hung: Option<(u32, Vec3)>,
    /// Velocità di caduta, quando ha perso l'appiglio.
    fall: f32,
    yaw: f32,
    /// Secondi alla prossima uscita.
    pub next: f32,
    sent: usize,
    /// Dondolio: posizione e velocità.
    sway: Vec2,
    sway_v: Vec2,
}
impl Sac {
    pub fn at(&self) -> Vec3 {
        self.body.pose.translation
    }
    pub fn center(&self) -> Vec3 {
        self.at() + self.up * 0.62 * self.size
    }
    pub fn hangs(&self) -> bool {
        self.hung.is_some()
    }
    fn pose(&self, at: Vec3, tilt: Quat) -> Pose {
        Pose::from_parts(at, tilt * Quat::from_rotation_arc(Vec3::Y, self.up) * Quat::from_rotation_y(self.yaw))
    }
}

pub struct Nest {
    pub kind: Kind,
    /// Centro, a terra: per i nidi scavati è il fondo della buca.
    pub at: Vec3,
    /// Raggio dello sporco.
    pub reach: f32,
    pub filth: Filth,
    pub sacs: Vec<Sac>,
    pub awake: bool,
    /// Secondi da quando è stato purificato.
    pub pure: Option<f32>,
    /// Le strutture d'osso e di carne, che crollano alla fine.
    pub ribs: Vec<u32>,
    /// La volta dei nidi scavati, che alla fine si disfa e lascia entrare la luce.
    pub vault: Option<u32>,
    t: f32,
}
impl Nest {
    pub fn alive(&self) -> usize {
        self.sacs.iter().filter(|s| s.alive).count()
    }
    pub fn under(&self) -> bool {
        self.vault.is_some()
    }
}

/// Dove mettere le cose di un nido mentre lo si costruisce.
struct Site<'a> {
    w: &'a mut World,
    at: Vec3,
    ribs: Vec<u32>,
    sacs: Vec<Sac>,
}
impl Site<'_> {
    /// Un punto a terra, in giro attorno al centro.
    fn spot(&self, a: f32, r: f32) -> Vec3 {
        self.w.soil.on(self.at + vec3(a.cos(), 0.0, a.sin()) * r)
    }
    /// Una struttura con l'origine della griglia in `foot`, girata di `yaw`, appoggiata in `p`.
    fn put(&mut self, p: Vec3, foot: Vec3, yaw: f32, g: Grid) -> u32 {
        // affonda un poco, così in pendenza non resta sollevata da un lato
        let sunk = (0.10 * self.w.soil.slope(p).length() / 0.4).min(0.25) + 0.02;
        let corner = p - Quat::from_rotation_y(yaw) * foot - Vec3::Y * sunk;
        let i = self.w.add(corner, yaw, g);
        let id = self.w.props[i].body.id;
        self.ribs.push(id);
        id
    }
    /// Costola che si curva verso il centro.
    fn rib(&mut self, a: f32, r: f32, tall: f32, seed: u32) {
        let p = self.spot(a, r);
        self.put(p, lair::RIB_FOOT, -a + PI, lair::rib(tall, seed));
    }
    /// Artiglio che si curva in fuori o di lato, girato di `yaw`.
    fn claw(&mut self, p: Vec3, yaw: f32, tall: f32, seed: u32) {
        let p = self.w.soil.on(p);
        self.put(p, lair::RIB_FOOT, yaw, lair::rib(tall, seed));
    }
    fn spine(&mut self, a: f32, r: f32, turn: f32, seed: u32) {
        let p = self.spot(a, r);
        self.put(p, lair::SPINE_MID, -a + turn, lair::spine(seed));
        self.w.props.last_mut().unwrap().low = true;
    }
    fn eggs(&mut self, a: f32, r: f32, seed: u32) {
        let p = self.spot(a, r);
        self.put(p, lair::EGGS_MID, a * 3.1, lair::eggs(seed));
        self.w.props.last_mut().unwrap().low = true;
    }
    fn wreck(&mut self, a: f32, r: f32, yaw: f32) {
        let p = self.spot(a, r);
        self.put(p, lair::WRECK_MID, yaw, lair::wreck());
    }
    fn sac(&mut self, at: Vec3, up: Vec3, size: f32, hung: Option<(u32, Vec3)>) {
        let k = self.sacs.len();
        self.w.ids += 1;
        let mut s = Sac {
            pool: 1.0,
            body: Body::new(self.w.ids, lair::sac(size), Pose::from_translation(at)),
            alive: true,
            size,
            up,
            hung,
            fall: 0.0,
            yaw: k as f32 * 2.3 + at.x,
            next: 0.6 + 1.5 * k as f32,
            sent: k,
            sway: Vec2::ZERO,
            sway_v: Vec2::ZERO,
        };
        s.body.pose = s.pose(at, Quat::IDENTITY);
        s.body.prev = s.body.pose;
        self.sacs.push(s);
    }
    fn sac_down(&mut self, a: f32, r: f32, size: f32) {
        let p = self.spot(a, r);
        self.sac(p, Vec3::Y, size, None);
    }
}

// ----------------------------------------------------------------------- mondo

impl World {
    pub fn spawn_nest(&mut self, kind: Kind, at: Vec3, dir: Vec3) {
        let pit = kind.pit(at, dir);
        if let Some(p) = pit {
            self.soil.dig(p);
        } else if kind == Kind::Ossuary {
            self.soil.raise(at, 7.0, 0.9);
        }
        self.lay();
        let at = self.soil.on(at);
        let mut s = Site { w: self, at, ribs: vec![], sacs: vec![] };
        let mut vault = None;
        // da che parte guarda, come angolo
        let face = dir.z.atan2(dir.x);
        match kind {
            Kind::Den => {
                for k in 0..3 {
                    s.rib(face + 1.0 + k as f32 * TAU / 3.0, 1.75, 1.5 + 0.3 * k as f32, 20 + k);
                }
                s.sac_down(face + 0.3, 0.5, 1.0);
                s.sac_down(face + 2.6, 1.35, SMALL);
                s.eggs(face - 0.6, 2.5, 1);
                s.eggs(face + 3.6, 2.2, 2);
                s.spine(face + 1.6, 3.6, 0.5, 1);
            }
            Kind::Ossuary => {
                for k in 0..6 {
                    // alte dietro, basse davanti: da fuori si vede dentro
                    let a = (k as f32 + 0.5) * TAU / 6.0;
                    let back = 0.5 - 0.5 * (a - face).cos();
                    s.rib(a, 2.8, 2.0 + 1.7 * back, k);
                }
                s.put(at, lair::MOUND_MID, 0.0, lair::mound());
                for (k, size) in [GREAT, 1.0, SMALL, 1.0].into_iter().enumerate() {
                    s.sac_down((k as f32 + 0.5) * TAU / 4.0 + 0.25, 3.9, size);
                }
                s.spine(0.25, 6.3, 0.2, 1);
                s.spine(2.5, 6.0, -0.4, 2);
                s.spine(4.3, 6.2, 0.3, 3);
                for (k, r) in [5.2, 5.6, 2.0, 5.0].into_iter().enumerate() {
                    s.eggs(k as f32 * 1.6 + 0.4, r, k as u32);
                }
                s.wreck(5.5, 5.6, 0.7);
            }
            Kind::Spire => {
                let id = s.put(at, lair::SPIRE_MID, 0.0, lair::spire());
                for (k, (y, size)) in
                    [(1.75, 1.0), (2.7, SMALL), (3.3, 1.0), (4.15, SMALL), (2.35, SMALL)].into_iter().enumerate()
                {
                    let a = face + 0.35 + k as f32 * 2.2;
                    let out = vec3(a.cos(), 0.0, a.sin());
                    let r = lair::spire_r(y);
                    let hook = at + out * (r - 0.18) + Vec3::Y * y;
                    let up = (out + Vec3::Y * 0.30).normalize();
                    s.sac(at + out * (r - 0.12) + Vec3::Y * y, up, size, Some((id, hook)));
                }
                s.sac_down(face - 0.5, 3.1, GREAT);
                for k in 0..5 {
                    s.spine(k as f32 * TAU / 5.0 + 0.6, 4.2 + 0.5 * (k % 2) as f32, 0.15, k);
                }
                s.eggs(face + 0.5, 2.5, 3);
                s.eggs(face + 2.2, 2.7, 4);
                s.eggs(face + 4.0, 2.4, 1);
                s.wreck(face + 3.1, 4.6, 1.9);
            }
            Kind::Burrow | Kind::Crypt => {
                let pit = pit.unwrap();
                let big = kind == Kind::Crypt;
                let (g, mid) = lair::vault(&pit, big);
                let i = s.w.add(pit.at - mid, 0.0, g);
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
                let id = s.w.props[i].body.id;
                vault = Some(id);
                // appese alla volta: la cerco con un raggio verso l'alto
                let hang = |s: &mut Site, a: f32, r: f32, size: f32| {
                    let p = s.spot(a, r) + Vec3::Y * 0.5;
                    let b = &s.w.props[i].body;
                    let Some(h) = super::voxel::raycast_world(&b.grid, &b.pose, p, Vec3::Y, 9.0) else { return };
                    let top = p + Vec3::Y * h.t;
                    s.sac(top + Vec3::Y * 0.06, Vec3::NEG_Y, size, Some((id, top + Vec3::Y * 0.2)));
                };
                if big {
                    s.put(at, lair::MOUND_MID, 0.4, lair::mound());
                    s.sac_down(face + PI, 4.6, GREAT);
                    s.sac_down(face + 1.5, 5.0, 1.0);
                    s.sac_down(face - 1.5, 5.0, 1.0);
                    hang(&mut s, face + 0.5, 3.1, 1.0);
                    hang(&mut s, face + 2.4, 2.4, SMALL);
                    hang(&mut s, face - 2.3, 5.2, SMALL);
                    hang(&mut s, face - 0.55, 3.0, SMALL);
                    for k in 0..7 {
                        // costole lungo la parete, come dentro un torace
                        s.rib(face + 0.85 + k as f32 * 0.763, 5.9, 2.5 + 0.35 * (k % 3) as f32, k % 6);
                    }
                    for (a, r) in [(0.9, 5.0), (2.2, 5.3), (-2.0, 3.4), (-0.9, 5.2), (2.9, 2.6)] {
                        s.eggs(face + a, r, (a * 7.0) as i32 as u32 % 5);
                    }
                    s.wreck(face - 2.6, 3.7, 0.4);
                } else {
                    s.sac_down(face + PI, 2.0, 1.0);
                    s.sac_down(face + 1.7, 2.2, SMALL);
                    hang(&mut s, face - 1.3, 1.7, SMALL);
                    s.eggs(face - 2.0, 2.4, 2);
                    s.eggs(face + 2.4, 2.6, 3);
                    s.eggs(face - 0.8, 2.6, 0);
                }
                // la gola: artigli ai lati della rampa, sempre più grandi verso il buio
                let side = dir.cross(Vec3::Y);
                for k in 0..if big { 4 } else { 3 } {
                    let u = pit.r + 1.9 + k as f32 * 2.1;
                    for e in [-1.0, 1.0] {
                        let p = pit.at + dir * u + side * e * (pit.wide * 0.5 + 0.75);
                        let tall = if big { 3.0 } else { 2.2 } - 0.35 * k as f32;
                        let lean = side * -e;
                        s.claw(p, (-lean.z).atan2(lean.x), tall, 30 + k);
                    }
                }
                s.spine(face + 0.45, pit.r + pit.run, 0.3, 2);
                s.eggs(face - 0.25, pit.r + pit.run + 0.6, 1);
            }
        }
        let (ribs, sacs) = (s.ribs, s.sacs);
        let filth = Filth::new(at, kind.reach(), vault.is_some(), &self.soil, 4 + kind as u32 * 20);
        self.nests.push(Nest {
            kind,
            at,
            reach: kind.reach(),
            filth,
            sacs,
            awake: false,
            pure: None,
            ribs,
            vault,
            t: 0.0,
        });
    }

    pub(super) fn all_sacs(&self) -> impl Iterator<Item = ((usize, usize), &Sac)> {
        self.nests
            .iter()
            .enumerate()
            .flat_map(|(i, n)| n.sacs.iter().enumerate().map(move |(k, s)| ((i, k), s)))
            .filter(|s| s.1.alive)
    }

    /// Dove mettersi per vedere il nido `k` da fuori, e il verso opposto a dove sta.
    pub fn doorstep(&self, k: usize) -> (Vec3, Vec3) {
        let n = &self.nests[k];
        let dir = super::NESTS[k].2;
        let far = match n.kind.pit(n.at, dir) {
            Some(p) => p.r + p.run + 3.0,
            None => n.reach + EARS + 1.5,
        };
        (self.soil.on(n.at + dir * far), dir)
    }

    /// Toglie sporco entro `r` da `at`, tanto quanto dice `f` in quel punto, e lo fa schizzare via.
    pub(super) fn scour(&mut self, at: Vec3, r: f32, dir: Vec3, force: f32, f: impl Fn(Vec3) -> f32, out: &mut Out) {
        let mut gone = vec![];
        for n in self.nests.iter_mut().filter(|n| flat(n.at - at).length() < n.reach * 1.5 + r) {
            gone.append(&mut n.filth.change(at, r, |p| -f(p).max(0.0)));
        }
        if gone.is_empty() {
            return;
        }
        let step = (gone.len() / 14).max(1);
        let cells = gone.iter().step_by(step).map(|p| (*p + Vec3::Y * 0.08, mat::FILTH)).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.06, dir, force });
    }

    /// Per le prove automatiche: un colpo a una sacca, e una passata di pulizia.
    pub fn strike_sac(&mut self, k: (usize, usize), at: Vec3, out: &mut Out) {
        self.hit_sac(k, at, Vec3::NEG_X, &super::SLUG, out);
    }
    pub fn wash(&mut self, at: Vec3, r: f32, out: &mut Out) {
        self.scour(at, r, Vec3::Y, 3.0, |_| 2.0, out);
    }

    /// Quanto è spesso lo sporco sotto un punto, 0..1.
    pub fn dirt(&self, p: Vec3) -> f32 {
        self.nests.iter().map(|n| n.filth.under(p)).fold(0.0, f32::max)
    }

    pub(super) fn hit_sac(&mut self, (i, k): (usize, usize), at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let n = &mut self.nests[i];
        let s = &mut n.sacs[k];
        if !s.alive {
            return;
        }
        n.awake = true;
        let pose = s.body.pose;
        let radius = 0.10 + shot.radius * 0.8;
        let g = &mut s.body.grid;
        let size = g.size;
        let local = pose.inverse_transform_point(at + dir * radius * 0.45);
        let gone = g.strike(local, pose.rotation.inverse() * dir, radius, shot.power * 0.8, shot.pierce);
        let mut dust: Vec<(Vec3, u8)> = gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect();
        for cells in g.components().into_iter().skip(1) {
            dust.extend(cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])));
            cells.iter().for_each(|&i| _ = g.remove(i));
        }
        out.ev.push(Ev::Voxels { cells: dust, size, dir, force: shot.force.max(1.0) });
        s.sway_v += vec2(dir.x, dir.z) * shot.force.powf(0.6) * 0.9;
        s.pool -= (shot.power * 0.028 + shot.force * 0.010) / s.size.powf(1.7);
        if s.pool <= 0.0 {
            self.pop_sac((i, k), dir, out);
        }
    }

    fn pop_sac(&mut self, (i, k): (usize, usize), dir: Vec3, out: &mut Out) {
        let n = &mut self.nests[i];
        let s = &mut n.sacs[k];
        s.alive = false;
        let (pose, c, size) = (s.body.pose, s.center(), s.size);
        // si apre a spicchi
        let g = &mut s.body.grid;
        let mut parts = vec![vec![]; 7];
        for i in g.solid() {
            let p = g.center(g.cell_of(i));
            let a = ((p.z.atan2(p.x) / TAU).rem_euclid(1.0) * 6.0) as usize % 6;
            parts[if p.y > 1.05 * size { 6 } else { a }].push(i);
        }
        for cells in parts.iter().filter(|c| c.len() > 20) {
            let piece = g.extract(cells);
            let mid = pose.transform_point(piece.centroid());
            let away = (flat(mid - c).normalize_or(Vec3::X) + Vec3::Y * 0.7).normalize();
            let r = &mut self.rng;
            let ang = vec3(r.s(), r.s(), r.s()) * 7.0;
            let vel = away * (3.0 + 2.0 * r.f()) + dir * 1.5;
            out.groups.push(Group { items: vec![(piece, pose)], links: vec![], vel, ang });
        }
        let r = &mut self.rng;
        let goo = (0..80).map(|k| {
            let p = c + vec3(r.s(), r.s(), r.s()) * 0.35 * size;
            (p, if k % 4 == 0 { mat::FILTH } else { mat::FLESH })
        });
        out.ev.push(Ev::Voxels { cells: goo.collect(), size: 0.07, dir: Vec3::Y, force: 6.0 });
        out.ev.push(Ev::Died(c, false));
        out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Groan, c, 0.9));
        out.ev.push(Ev::Dust(c, 8.0));
        let left = n.alive();
        let (at, base) = (self.soil.on(c), 1.0);
        out.ev.push(Ev::Label(match left {
            0 => "Ultima sacca scoppiata: ora ripulisci la zona".into(),
            1 => "Sacca scoppiata: ne resta una".to_string(),
            n => format!("Sacca scoppiata: ne restano {n}"),
        }));
        self.scour(at, 1.5 * size, Vec3::Y, 4.0, |p| base - 0.5 * flat(p - at).length(), out);
    }

    /// Dove una sacca può essere colpita dal raggio.
    #[allow(clippy::type_complexity)]
    pub(super) fn ray_sacs(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, (usize, usize), Vec3, u8)> {
        let mut best: Option<(f32, (usize, usize), Vec3, u8)> = None;
        for (i, s) in self.all_sacs() {
            let lim = best.map_or(max, |b| b.0);
            let to = s.center() - o;
            let t = to.dot(d);
            let miss = (to - d * t.max(0.0)).length();
            if miss > 1.4 * s.size {
                continue;
            }
            let b = &s.body;
            if let Some(h) = super::voxel::raycast_world(&b.grid, &b.pose, o, d, lim) {
                best = Some((h.t, i, b.pose.rotation * h.normal, b.grid.get(h.cell)));
            } else if t > 0.0 && t < lim && miss < 0.36 * s.size {
                // attraverso un buco si colpisce ciò che c'è dentro
                best = Some((t, i, -d, mat::FILTH));
            }
        }
        best
    }

    pub(super) fn run_nests(&mut self, out: &mut Out) {
        for i in 0..self.nests.len() {
            self.run_sacs(i, out);
            self.run_nest(i, out);
        }
    }

    /// Le sacche: respirano, sfornano, cadono se perdono l'appiglio.
    fn run_sacs(&mut self, i: usize, out: &mut Out) {
        let n = &mut self.nests[i];
        n.t += DT;
        let near = |p: Vec3| flat(p - n.at).length() - n.reach;
        let close = self.players.iter().map(|p| near(p.pos)).fold(f32::MAX, f32::min);
        if !n.awake && n.pure.is_none() && close < if n.under() { DEAF } else { EARS } {
            n.awake = true;
            out.ev.push(Ev::Sound(Snd::Roar, n.at, 1.0));
            out.ev.push(Ev::Label(format!("{}: il nido si è svegliato, fai scoppiare le sacche", n.kind.name())));
        }
        let (awake, time, mid) = (n.awake, n.t, n.at);
        for k in 0..self.nests[i].sacs.len() {
            let n = &mut self.nests[i];
            let s = &mut n.sacs[k];
            if !s.alive {
                continue;
            }
            // chi sta per uscire la fa tremare
            s.next -= if awake && close < EARS * 2.0 { DT } else { 0.0 };
            let load = if awake { (1.0 - s.next / 0.8).clamp(0.0, 1.0) } else { 0.0 };
            s.sway_v += (-s.sway * 90.0 - s.sway_v * 7.0) * DT;
            s.sway += s.sway_v * DT;
            let t = time * 1.6 + k as f32 * 1.7;
            let shake = vec2((time * 57.0).sin(), (time * 49.0).cos()) * 0.035 * load;
            let l = s.sway.clamp_length_max(0.35) + vec2(t.sin(), (t * 0.8).cos()) * 0.02 + shake;
            let l = l * s.up.y.signum();
            let mut at = s.at();
            if let Some((id, hook)) = s.hung.filter(|_| s.fall == 0.0 && (self.tick + k as u32).is_multiple_of(6)) {
                let holds = self.props.iter().find(|p| p.body.id == id).is_some_and(|p| {
                    let g = &p.body.grid;
                    let c = ((p.body.pose.inverse_transform_point(hook) - g.origin) / g.size).floor().as_ivec3();
                    let r = (0.30 / g.size).ceil() as i32;
                    let span = || -r..=r;
                    span().any(|x| span().any(|y| span().any(|z| g.get(c + IVec3::new(x, y, z)) != 0)))
                });
                s.fall = if holds { 0.0 } else { 0.01 };
            }
            if s.fall > 0.0 {
                s.fall += 13.0 * DT;
                at.y -= s.fall * DT;
            }
            s.body.prev = s.body.pose;
            s.body.pose = s.pose(at, Quat::from_scaled_axis(vec3(l.y, 0.0, -l.x)));
            let low = self.soil.at(at);
            if s.fall > 0.0 && s.center().y < low + 0.45 * s.size {
                out.ev.push(Ev::Label("Persa la presa: la sacca si schianta a terra".into()));
                self.pop_sac((i, k), Vec3::NEG_Y * 0.5, out);
                continue;
            }
            if self.tick % 20 == k as u32 * 3 % 20 {
                n.filth.change(vec3(at.x, low, at.z), 2.6 + 0.6 * s.size, |_| 0.02 * DT * 20.0);
            }
            if s.next <= 0.0 && s.fall == 0.0 {
                self.hatch(i, k, mid, out);
            }
        }
        // chi gioca non le attraversa
        for s in self.nests[i].sacs.iter().filter(|s| s.alive) {
            let c = s.center();
            for p in self.players.iter_mut().filter(|p| (-0.5..1.9).contains(&(c.y - p.pos.y))) {
                let (d, r) = (flat(p.pos - c), 0.80 * s.size);
                if d.length() < r {
                    p.pos += d.normalize_or(Vec3::X) * (r - d.length()) * 0.6;
                }
            }
        }
    }

    /// La purificazione, quando le sacche sono rotte e lo sporco è poco.
    fn run_nest(&mut self, i: usize, out: &mut Out) {
        let n = &mut self.nests[i];
        if n.pure.is_none() && n.alive() == 0 && self.tick % 10 == 0 && n.filth.left() < ENOUGH {
            n.pure = Some(0.0);
            out.ev.push(Ev::Purified(n.at));
            out.ev.push(Ev::Sound(Snd::Bell, n.at, 1.0));
            out.ev.push(Ev::Label("ZONA PURIFICATA".into()));
            self.players.iter_mut().for_each(|p| p.hp = 100.0);
        }
        let Some(was) = n.pure.filter(|t| *t < 9.0) else { return };
        let t = was + DT;
        n.pure = Some(t);
        {
            // un'onda dal centro si porta via il resto, e quando passa le ossa cedono
            if t < 2.0 {
                let r = t * n.reach;
                let at = n.at;
                n.filth.change(at, r, |_| -4.0 * DT);
            } else if was < 2.0 {
                n.filth.change(n.at, n.reach * 2.0, |_| -1.0);
            }
            let (at, ribs, vault) = (n.at, n.ribs.clone(), n.vault);
            if let Some(id) = vault {
                self.melt(id, at, was, t, out);
            }
            if was < 0.5 && t >= 0.5 {
                let old = self.chunks.len();
                for id in &ribs {
                    let Some(w) = self.props.iter().position(|p| p.body.id == *id) else { continue };
                    let g = &mut self.props[w].body.grid;
                    let feet: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y < 2).collect();
                    feet.into_iter().for_each(|i| _ = g.remove(i));
                    let foot = self.props[w].body.pose.translation;
                    self.settle(w, foot, out);
                }
                // cadono in fuori, ognuna dal suo lato
                for c in self.chunks.iter().skip(old) {
                    let b = &mut self.phys.bodies[c.rb];
                    let away = flat(b.center_of_mass() - at).normalize_or(Vec3::X);
                    b.set_angvel(Vec3::Y.cross(away) * 2.2, true);
                    b.set_linvel(away * 1.5 + Vec3::Y * 0.8, true);
                }
                self.wake(at);
            }
        }
    }

    /// La volta si disfa in polvere dal centro verso il bordo: nessun masso cade in testa a chi è sotto.
    fn melt(&mut self, id: u32, mid: Vec3, was: f32, t: f32, out: &mut Out) {
        const BEAT: f32 = 0.12;
        if t < 0.4 || (t / BEAT) as u32 == (was / BEAT) as u32 {
            return;
        }
        let Some(w) = self.props.iter().position(|p| p.body.id == id) else { return };
        let r = (t - 0.4) * 5.0;
        let b = &mut self.props[w].body;
        let (pose, g) = (b.pose, &mut b.grid);
        let gone: Vec<usize> =
            g.solid().filter(|&i| flat(pose.transform_point(g.center(g.cell_of(i))) - mid).length() < r).collect();
        let step = (gone.len() / 60).max(1);
        let cells = gone.iter().step_by(step).map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.09, dir: Vec3::Y, force: 3.0 });
        gone.into_iter().for_each(|i| _ = g.remove(i));
        if g.count == 0 {
            let p = self.props.remove(w);
            if let Some(c) = p.collider {
                self.phys.remove_collider(c);
            }
        } else {
            self.sync_shape(w);
        }
    }

    fn hatch(&mut self, i: usize, k: usize, mid: Vec3, out: &mut Out) {
        let (fleas, flayed) = (self.fleas.len(), self.pack.len());
        let s = &mut self.nests[i].sacs[k];
        let want = if s.size > 1.2 { true } else { s.size > 0.9 && s.sent % 3 == 1 };
        // la taglia decide cosa esce; solo quella media ripiega su ciò che c'è posto per fare
        let (big, small) = match (fleas < MAX_FLEAS, flayed < MAX_FLAYED) {
            (true, true) => (want, !want),
            (a, b) => (b && s.size > 0.9, a && s.size < 1.2),
        };
        if !big && !small {
            s.next = 1.0;
            return;
        }
        s.next = EVERY;
        s.sent += 1;
        let c = s.center();
        let top = c + s.up * 0.7 * s.size;
        let n = flat(if s.hangs() { s.up * 9.0 + c - mid } else { c - mid }).normalize_or(Vec3::X);
        let yaw = (-n.x).atan2(-n.z);
        let at = self.soil.on(c);
        let high = (top.y - at.y + 0.2).max(0.6);
        // chi pende dal soffitto si lascia cadere, chi sta a terra lancia in alto
        let lift = if s.up.y < 0.0 { 0.0 } else { 1.0 };
        out.ev.push(Ev::Sound(Snd::Splat, top, 0.8));
        out.ev.push(Ev::Voxels { cells: vec![(top, mat::FLESH); 14], size: 0.05, dir: Vec3::Y, force: 3.0 });
        if big {
            let mut f = Flayed::new(at, yaw, Mode::Fight, &mut self.ids, &mut self.rng);
            f.burst_out(high.max(1.2), n * 4.0 + Vec3::Y * (0.8 + 2.4 * lift));
            self.pack.push(f);
        }
        for i in 0..if small { 2.min(MAX_FLEAS - fleas) } else { 0 } {
            let side = n.cross(Vec3::Y) * (i as f32 * 2.0 - 1.0);
            let i = self.spawn_flea(at + side * 0.2, yaw, Mode::Fight);
            let v = n * (2.5 + self.rng.f() * 2.0) + side * 1.6 + Vec3::Y * (0.5 + (3.0 + self.rng.f()) * lift);
            self.fleas[i].burst_out(high, v);
        }
    }
}
