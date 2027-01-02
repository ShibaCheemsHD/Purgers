//! Il paese che c'è sopra la terra: ogni zona ha un borgo dove si incrociano le strade, i campi attorno e il bosco sulle
//! alture più lontane. `Biome` dice solo quale dei tre pesa di più, e lo decide la casella attaccata; `Cover` dice in ogni
//! punto quanto bosco c'è, e i confini sono sfumati. In più ogni zona ha un fiume oppure una strada maestra.
//!
//! La campagna nasce tagliando la zona in due, poi ogni pezzo in due, finché restano campi: i primi tagli diventano
//! strade, i successivi canali e siepi. Il bosco nasce dal rumore: fitto, rado, radure, e un torrente che lo attraversa.
//! Il borgo cresce ad anelli attorno a una piazza, con la campagna intorno.
//!
//! `Plan` è solo linee e punti e costa poco: lo disegna anche la mappa. A posare tutto ci pensa `World::settle_land`.
use super::Rng;
use super::flora::Kind;
use super::meadow::Crop;
use super::soil::{HALF, Lay, PATCHES, Soil, lump};
use super::voxel::{hash3, mat};
use bevy::math::{IVec3, Vec2, vec2};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Fields,
    Wood,
    Town,
}
impl Biome {
    pub const ALL: [Biome; 3] = [Biome::Fields, Biome::Wood, Biome::Town];
    pub fn name(self) -> &'static str {
        ["Fields", "Forest", "Village"][self as usize]
    }
    /// Come ondula la terra aperta.
    pub fn lay(self) -> Lay {
        match self {
            // dossi lunghi e dolci: si vede la strada salire e i campi piegarsi
            Biome::Fields => Lay { broad: (120.0, 13.0), knolls: 0.8, hills: (215.0, 42.0, 0.25), beds: 0.0, rough: 0.10 },
            Biome::Wood => Lay { broad: (62.0, 11.0), knolls: 2.2, hills: (180.0, 48.0, 0.60), beds: 0.0, rough: 0.30 },
            Biome::Town => Lay { broad: (110.0, 9.0), knolls: 0.7, hills: (205.0, 38.0, 0.35), beds: 0.0, rough: 0.08 },
        }
    }
    /// Raggio del borgo: grande dove la guerra è arrivata in paese, altrove quattro vie attorno a una piazza.
    pub fn span(self) -> f32 {
        if self == Biome::Town { 150.0 } else { 96.0 }
    }
    /// Quello che nidi e punti di interesse lasciano libero attorno alla piazza.
    pub fn core(self) -> f32 {
        if self == Biome::Town { 92.0 } else { 66.0 }
    }
    /// Colline tonde in più: quante e quanto ripide.
    pub fn hills(self) -> (usize, f32) {
        [(26, 0.75), (90, 1.0), (22, 0.7)][self as usize]
    }
}

/// Dove sta il bosco, in una griglia rada: tutti lo chiedono, milioni di volte.
#[derive(Clone, Debug, Default)]
pub struct Cover(std::sync::Arc<Vec<u8>>);
/// Metri tra due punti di `Cover`, e punti per lato.
const LEAF: f32 = 4.0;
const LEAVES: usize = (HALF * 2.0 / LEAF) as usize + 1;
impl Cover {
    pub fn new(lean: Biome, town: Vec2, seed: u32) -> Cover {
        let seed = seed % 5000 + 340;
        // quanta parte della zona è bosco, qualunque cosa dica il rumore
        let share = [0.30, 0.62, 0.28][lean as usize];
        let at = |i: usize| {
            let p = vec2((i % LEAVES) as f32, (i / LEAVES) as f32) * LEAF - HALF;
            // il punto da leggere è spostato, o si vedrebbe la griglia del rumore
            let q = p + (vec2(lump(p / 110.0, seed + 1), lump(p / 110.0, seed + 2)) - 0.5) * 120.0;
            let v = 0.68 * lump(q / 260.0, seed) + 0.22 * lump(q / 92.0, seed + 3) + 0.10 * lump(p / 26.0, seed + 4);
            let d = p.distance(town);
            // il bosco sta lontano dalle case, e si infittisce verso i bordi
            let far = 0.16 * (d / HALF - 0.6).clamp(-0.6, 0.5);
            let near = 0.6 * (1.0 - super::soil::soft((d - lean.span() * 0.9) / 150.0));
            v + far - near
        };
        let all: Vec<f32> = (0..LEAVES * LEAVES).map(at).collect();
        let play = |i: usize| (i % LEAVES).abs_diff(LEAVES / 2).max((i / LEAVES).abs_diff(LEAVES / 2)) as f32 * LEAF < super::gloom::LINE;
        let mut some: Vec<f32> = (0..LEAVES * LEAVES).step_by(7).filter(|i| play(*i)).map(|i| all[i]).collect();
        let k = (some.len() as f32 * (1.0 - share)) as usize;
        let cut = *some.select_nth_unstable_by(k, f32::total_cmp).1;
        Cover(std::sync::Arc::new(all.into_iter().map(|v| (super::soil::soft((v - cut) / 0.13 + 0.5) * 255.0) as u8).collect()))
    }
    /// Quanto bosco c'è in un punto: 0 niente, 1 fitto, in mezzo i due si mescolano.
    pub fn wood(&self, p: Vec2) -> f32 {
        if self.0.is_empty() {
            return 0.0;
        }
        let q = ((p + HALF) / LEAF).clamp(Vec2::ZERO, Vec2::splat(LEAVES as f32 - 1.001));
        let (i, f) = (q.floor(), q - q.floor());
        let at = |x: usize, y: usize| self.0[i.x as usize + x + (i.y as usize + y) * LEAVES] as f32 / 255.0;
        (at(0, 0) * (1.0 - f.x) + at(1, 0) * f.x) * (1.0 - f.y) + (at(0, 1) * (1.0 - f.x) + at(1, 1) * f.x) * f.y
    }
}

/// Un cerchio da lasciare libero.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec2,
    pub r: f32,
    /// È un nido: attorno la terra muore.
    pub foul: bool,
}
/// I posti già presi, in una griglia rada: sono centinaia, e chi chiede lo fa milioni di volte.
pub struct Keep {
    cells: Vec<Vec<Ring>>,
    n: i32,
}
const S: f32 = 24.0;
/// Oltre questi metri `Keep` non distingue più.
pub const FAR: f32 = 40.0;
impl Keep {
    pub fn new(list: &[Ring]) -> Keep {
        let n = (HALF / S).ceil() as i32 + 1;
        let mut cells = vec![vec![]; (4 * n * n) as usize];
        for r in list {
            let k = |v: f32| ((v / S).floor() as i32 + n).clamp(0, 2 * n - 1);
            let reach = r.r + FAR;
            for z in k(r.at.y - reach)..=k(r.at.y + reach) {
                for x in k(r.at.x - reach)..=k(r.at.x + reach) {
                    cells[(x + z * 2 * n) as usize].push(*r);
                }
            }
        }
        Keep { cells, n }
    }
    /// Metri liberi tra un punto e il più vicino posto preso, e tra lui e il nido più vicino.
    pub fn gap(&self, p: Vec2) -> (f32, f32) {
        let c = ((p / S).floor().as_ivec2() + self.n).clamp(bevy::math::IVec2::ZERO, bevy::math::IVec2::splat(2 * self.n - 1));
        let list = &self.cells[(c.x + c.y * 2 * self.n) as usize];
        list.iter().fold((FAR, FAR), |g, r| {
            let d = p.distance(r.at) - r.r;
            (g.0.min(d), if r.foul { g.1.min(d) } else { g.1 })
        })
    }
}

#[derive(Clone, Debug)]
pub struct Road {
    pub line: Vec<Vec2>,
    pub wide: f32,
    pub skin: u8,
}
#[derive(Clone, Debug)]
pub struct Brook {
    pub line: Vec<Vec2>,
    pub wide: f32,
    pub deep: f32,
}
/// Un campo: il suo contorno, che cosa ci cresce, da che parte vanno i filari.
#[derive(Clone, Debug)]
pub struct Plot {
    pub edge: Vec<Vec2>,
    pub skin: u8,
    pub crop: Crop,
    pub run: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub at: Vec2,
    pub turn: f32,
    pub kind: Kind,
}
#[derive(Default)]
pub struct Plan {
    /// Che cosa c'è dove non c'è altro.
    pub base: u8,
    pub roads: Vec<Road>,
    pub water: Vec<Brook>,
    pub plots: Vec<Plot>,
    pub items: Vec<Item>,
    /// Il centro del borgo e il suo raggio, se c'è.
    pub town: Option<Vec2>,
    pub span: f32,
    /// Dove sta il bosco.
    pub cover: Cover,
}
/// I pezzi di una linea dove `ok` è vero.
fn parts(line: &[Vec2], ok: impl Fn(Vec2) -> bool) -> Vec<Vec<Vec2>> {
    line.split(|p| !ok(*p)).filter(|l| l.len() > 1).map(|l| l.to_vec()).collect()
}

pub(super) fn inside(edge: &[Vec2], p: Vec2) -> f32 {
    // metri dal lato più vicino: positivo dentro. I contorni sono sempre convessi e girano nello stesso verso
    let n = edge.len();
    (0..n).map(|k| {
        let (a, b) = (edge[k], edge[(k + 1) % n]);
        (b - a).normalize_or(Vec2::X).perp_dot(p - a)
    }).fold(f32::MAX, f32::min)
}
fn area(edge: &[Vec2]) -> f32 {
    let n = edge.len();
    (0..n).map(|k| edge[k].perp_dot(edge[(k + 1) % n])).sum::<f32>() * 0.5
}
fn mid(edge: &[Vec2]) -> Vec2 {
    edge.iter().sum::<Vec2>() / edge.len() as f32
}
/// La parte di un contorno dal lato `n` della retta che passa per `o`.
fn clip(edge: &[Vec2], o: Vec2, n: Vec2) -> Vec<Vec2> {
    let mut out = vec![];
    for k in 0..edge.len() {
        let (a, b) = (edge[k], edge[(k + 1) % edge.len()]);
        let (u, v) = ((a - o).dot(n), (b - o).dot(n));
        if u >= 0.0 {
            out.push(a);
        }
        if (u > 0.0) != (v > 0.0) && (u - v).abs() > 1e-6 {
            out.push(a.lerp(b, u / (u - v)));
        }
    }
    out
}
/// Una linea dritta resa a mano: un punto ogni pochi metri, spostato di poco.
fn wobble(a: Vec2, b: Vec2, amp: f32, seed: u32) -> Vec<Vec2> {
    let n = (a.distance(b) / 9.0).ceil().max(1.0);
    let side = (b - a).normalize_or(Vec2::X).perp();
    (0..=n as usize)
        .map(|k| {
            let t = k as f32 / n;
            let p = a.lerp(b, t);
            p + side * amp * 2.0 * (lump(p / 38.0, seed) - 0.5) * (t * PI).sin().min(0.4) * 2.5
        })
        .collect()
}
/// Punti lungo una linea ogni `step` metri, col verso.
pub fn along(line: &[Vec2], step: f32) -> Vec<(Vec2, Vec2)> {
    let mut out = vec![];
    let mut left = step * 0.5;
    for w in line.windows(2) {
        let (d, long) = ((w[1] - w[0]).normalize_or(Vec2::X), w[0].distance(w[1]));
        while left < long {
            out.push((w[0] + d * left, d));
            left += step;
        }
        left -= long;
    }
    out
}

/// Che cosa separa due campi.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    Road,
    Canal,
    Lane,
    Hedge,
    Wall,
    Balk,
}

struct Farm<'a> {
    r: &'a mut Rng,
    seed: u32,
    /// Il seme della zona, intero.
    whole: u32,
    keep: &'a Keep,
    cover: &'a Cover,
    /// Attorno al borgo, fin qui, olivi, vigne e orti al posto del grano, in campi più piccoli.
    town: Vec2,
    grove: f32,
}
impl Farm<'_> {
    fn split(&mut self, edge: Vec<Vec2>, depth: usize, out: &mut Plan) {
        let (a, c) = (area(&edge), mid(&edge));
        let grove = c.distance(self.town) < self.grove;
        // sotto il bosco fitto non serve dividere oltre
        if depth > 4 && a < 30000.0 && edge.iter().chain([&c]).all(|p| self.cover.wood(*p) > 0.9) {
            return;
        }
        if a < if grove { 3900.0 } else { 6200.0 } * (0.75 + 0.9 * self.r.f()) {
            return self.sow(edge, a, out);
        }
        // si taglia di traverso al lato più lungo, mai proprio a metà
        let (n, mut long) = (edge.len(), Vec2::X);
        for k in 0..n {
            let d = edge[(k + 1) % n] - edge[k];
            if d.length() > long.length() {
                long = d;
            }
        }
        let long = long.normalize();
        let span = edge.iter().map(|p| p.dot(long));
        let (lo, hi) = span.fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v), s.1.max(v)));
        let skew = if depth < 3 { 0.34 } else { 0.10 };
        let dir = Vec2::from_angle(self.r.s() * skew).rotate(long);
        let o = c + long * (lo + (hi - lo) * (0.38 + 0.24 * self.r.f()) - c.dot(long));
        let across = dir.perp();
        let ends: Vec<Vec2> = {
            let mut e = vec![];
            for k in 0..n {
                let (p, q) = (edge[k], edge[(k + 1) % n]);
                let (u, v) = ((p - o).dot(dir), (q - o).dot(dir));
                if (u > 0.0) != (v > 0.0) {
                    e.push(p.lerp(q, u / (u - v)));
                }
            }
            e.sort_by(|a, b| a.dot(across).total_cmp(&b.dot(across)));
            e
        };
        let x = self.r.f();
        let cut = match depth {
            0..=2 => Cut::Road,
            3 | 4 if x < 0.34 && !grove => Cut::Canal,
            3 | 4 if x < 0.66 => Cut::Lane,
            _ if grove && x < 0.60 => Cut::Wall,
            _ if x < 0.42 => Cut::Hedge,
            _ if x < 0.56 => Cut::Wall,
            _ => Cut::Balk,
        };
        let half = match cut {
            Cut::Road => 4.6,
            Cut::Canal => 4.4,
            Cut::Lane => 2.4,
            Cut::Hedge => 1.7,
            Cut::Wall => 1.3,
            Cut::Balk => 0.9,
        };
        if let [a, .., b] = ends[..] {
            self.line(cut, a, b, out);
        }
        for s in [1.0, -1.0] {
            self.split(clip(&edge, o + dir * half * s, dir * s), depth + 1, out);
        }
    }

    fn line(&mut self, cut: Cut, a: Vec2, b: Vec2, out: &mut Plan) {
        let seed = self.seed + out.plots.len() as u32 * 7;
        let open = |s: &Farm, p: Vec2, m: f32| s.keep.gap(p).0 > m;
        match cut {
            Cut::Road | Cut::Lane => {
                let big = cut == Cut::Road;
                let line = wobble(a, b, if big { 1.6 } else { 0.7 }, seed);
                // lungo le strade grandi due file: cipressi, pioppi o niente
                let row = match self.r.f() {
                    x if !big && x < 0.72 => None,
                    x if x < 0.45 => Some((Kind::Cypress, 7.5)),
                    x if x < 0.82 => Some((Kind::Poplar, 10.5)),
                    _ => None,
                };
                if let Some((kind, step)) = row {
                    for (k, (p, d)) in along(&line, step).into_iter().enumerate() {
                        for s in if big { &[1.0, -1.0][..] } else { &[1.0][..] } {
                            let q = p + d.perp() * s * if big { 4.1 } else { 2.3 } + vec2(self.r.s(), self.r.s()) * 0.25;
                            // qualcuno manca, come in ogni viale vero
                            if self.r.f() > 0.10 && open(self, q, 3.0) {
                                out.items.push(Item { at: q, turn: k as f32 * 2.1, kind });
                            }
                        }
                    }
                }
                out.roads.push(Road { line, wide: if big { 5.0 } else { 2.6 }, skin: mat::TRACK });
            }
            Cut::Canal => {
                let line = wobble(a, b, 0.8, seed);
                for (k, (p, d)) in along(&line, 8.5).into_iter().enumerate() {
                    let q = p + d.perp() * 4.0;
                    if self.r.f() > 0.25 && open(self, q, 3.0) {
                        let kind = if k % 7 == 3 { Kind::Oak } else { Kind::Poplar };
                        out.items.push(Item { at: q, turn: k as f32 * 1.7, kind });
                    }
                }
                out.water.push(Brook { line, wide: 1.6, deep: 1.0 });
            }
            Cut::Hedge | Cut::Wall => {
                let (kind, step) = if cut == Cut::Hedge { (Kind::Hedge, 2.3) } else { (Kind::Drywall, 3.0) };
                // un varco ogni tanto, largo abbastanza per un branco
                let gate = self.r.f() * 20.0;
                for (p, d) in along(&wobble(a, b, 0.5, seed), step) {
                    let way = ((p - a).length() + gate) % 34.0 < 6.0;
                    if !way && self.r.f() > 0.05 && open(self, p, 2.5) {
                        out.items.push(Item { at: p, turn: -d.to_angle(), kind });
                    }
                    if cut == Cut::Hedge && self.r.f() < 0.07 && open(self, p, 4.0) {
                        out.items.push(Item { at: p + d.perp() * 0.4, turn: gate, kind: Kind::Oak });
                    }
                }
            }
            Cut::Balk => {}
        }
    }

    /// Un campo finito: che cosa ci cresce.
    fn sow(&mut self, edge: Vec<Vec2>, a: f32, out: &mut Plan) {
        if a < 300.0 {
            return;
        }
        let c = mid(&edge);
        let grove = c.distance(self.town) < self.grove;
        // i filari vanno lungo il lato più lungo
        let n = edge.len();
        let long = (0..n).map(|k| edge[(k + 1) % n] - edge[k]).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
        let run = long.to_angle();
        let near = |is: &dyn Fn(Kind) -> bool, r: f32| out.items.iter().any(|i| is(i.kind) && i.at.distance(c) < r);
        let x = self.r.f();
        let table: &[(f32, u8, Crop)] = if grove {
            &[
                (0.34, mat::GRASS, Crop::Olives),
                (0.58, mat::PLOW, Crop::Vine),
                (0.72, mat::PLOW, Crop::Greens),
                (0.86, mat::GRASS, Crop::Grass),
                (0.94, mat::GRASS, Crop::Wheat),
                (1.01, mat::PLOW, Crop::None),
            ]
        } else {
            &[
                (0.27, mat::GRASS, Crop::Wheat),
                (0.40, mat::GRASS, Crop::Stubble),
                (0.54, mat::PLOW, Crop::Corn),
                (0.68, mat::PLOW, Crop::Sun),
                (0.79, mat::PLOW, Crop::Vine),
                (0.88, mat::GRASS, Crop::Grass),
                (0.95, mat::PLOW, Crop::None),
                (1.01, mat::GRASS, Crop::Olives),
            ]
        };
        let (_, skin, mut crop) = *table.iter().find(|t| x < t.0).unwrap();
        let free = if self.cover.wood(c) < 0.25 { self.keep.gap(c).0 } else { 0.0 };
        // una cascina ogni tanto, mai due vicine, mai addosso a un nido
        if a > 3400.0 && free > 26.0 && !near(&|k| matches!(k, Kind::Farm(_)), 210.0) && self.r.f() < if grove { 0.25 } else { 0.55 } {
            self.farm(c, run, out);
            out.plots.push(Plot { edge, skin: mat::GRASS, crop: Crop::None, run });
            return;
        }
        let u = Vec2::from_angle(run);
        let reach = edge.iter().map(|p| p.distance(c)).fold(0.0, f32::max);
        let grid = |step: f32| {
            let m = (reach / step) as i32;
            (-m..=m).flat_map(move |i| (-m..=m).map(move |j| c + u * i as f32 * step + u.perp() * j as f32 * step))
        };
        let mut put = |r: &mut Rng, at: Vec2, turn: f32, kind: Kind, lip: f32| {
            if inside(&edge, at) > lip && self.keep.gap(at).0 > 2.5 && r.f() > 0.08 {
                out.items.push(Item { at, turn, kind });
            }
        };
        match crop {
            Crop::Stubble => {
                for p in grid(13.0) {
                    let q = p + vec2(self.r.s(), self.r.s()) * 3.0;
                    if self.r.f() < 0.55 {
                        let turn = run + self.r.s() * 0.6;
                        put(self.r, q, turn, Kind::Bale, 3.0);
                    }
                }
            }
            Crop::Olives => {
                for p in grid(8.5) {
                    let (q, turn) = (p + vec2(self.r.s(), self.r.s()) * 0.6, self.r.f() * TAU);
                    put(self.r, q, turn, Kind::Olive, 3.0);
                }
                crop = Crop::Grass;
            }
            Crop::Wheat | Crop::Sun if self.r.f() < 0.4 => {
                let turn = self.r.f() * TAU;
                put(self.r, c + u * reach * 0.2, turn, Kind::Scarecrow, 4.0);
            }
            Crop::Grass | Crop::None if self.r.f() < 0.6 => {
                let (q, turn) = (c + vec2(self.r.s(), self.r.s()) * 9.0, self.r.f() * TAU);
                put(self.r, q, turn, Kind::Oak, 5.0);
            }
            _ => {}
        }
        out.plots.push(Plot { edge, skin, crop, run });
    }

    /// Casa, fienile, pozzo e balle attorno a un'aia.
    fn farm(&mut self, c: Vec2, run: f32, out: &mut Plan) {
        let u = Vec2::from_angle(run);
        let at = |x: f32, z: f32| c + u * x + u.perp() * z;
        let turn = -run;
        // ogni cascina è diversa anche dalle altre della stessa zona
        let farm = super::home::farm(self.whole, out.items.len() as u32);
        let barn = self.whole.wrapping_mul(31) ^ out.items.len() as u32;
        out.roads.push(Road { line: vec![at(-13.0, 0.0), at(13.0, 0.0)], wide: 17.0, skin: mat::TRACK });
        let mut put = |x, z, turn, kind| out.items.push(Item { at: at(x, z), turn, kind });
        put(0.0, -13.0, turn, farm);
        put(-13.5, 6.0, turn + PI * 0.5, Kind::Barn(barn));
        put(9.0, 3.5, 0.3, Kind::Well);
        for k in 0..6 {
            put(11.0 + (k % 3) as f32 * 1.9, 11.0 + (k / 3) as f32 * 1.9, turn + 0.1 * k as f32, Kind::Bale);
        }
        put(17.0, -9.0, 1.0, Kind::Oak);
        put(-17.0, -14.0, 2.0, Kind::Cypress);
        put(-20.0, -11.0, 4.0, Kind::Cypress);
        for k in 0..7 {
            put(-9.0 + k as f32 * 3.0, 15.0, turn, Kind::Drywall);
        }
    }
}

fn square() -> Vec<Vec2> {
    let e = HALF - 6.0;
    vec![vec2(-e, -e), vec2(e, -e), vec2(e, e), vec2(-e, e)]
}

/// Una strada storta da un punto a un altro, che gira al largo dei nidi.
fn ramble(a: Vec2, b: Vec2, amp: f32, seed: u32, keep: &Keep) -> Vec<Vec2> {
    let n = (a.distance(b) / 6.0).ceil().max(2.0) as usize;
    let side = (b - a).normalize_or(Vec2::X).perp();
    let mut line: Vec<Vec2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let p = a.lerp(b, t);
            let bend = (lump(p / 70.0, seed) - 0.5) * 2.0 + 0.4 * (lump(p / 24.0, seed + 1) - 0.5);
            p + side * amp * bend * (t * PI).sin().max(0.0).sqrt()
        })
        .collect();
    // si scosta dai nidi a piccoli passi, e a ogni passo si liscia
    for _ in 0..30 {
        for k in 1..n {
            let p = line[k];
            let g = keep.gap(p).1;
            if g < 14.0 {
                let e = 3.0;
                let d = vec2(
                    keep.gap(p + Vec2::X * e).1 - keep.gap(p - Vec2::X * e).1,
                    keep.gap(p + Vec2::Y * e).1 - keep.gap(p - Vec2::Y * e).1,
                );
                line[k] += d.normalize_or(side) * 3.0;
            }
        }
        for k in 1..n {
            line[k] = line[k] * 0.5 + (line[k - 1] + line[k + 1]) * 0.25;
        }
    }
    line
}

/// Il torrente e i sentieri del bosco. Se la zona ha un fiume, la attraversa tutta passando al largo del borgo.
fn wild(r: &mut Rng, seed: u32, keep: &Keep, stops: &[Vec2], out: &mut Plan) {
    let e = HALF - 5.0;
    let river = river(seed);
    let turn = |p: Vec2| if seed.is_multiple_of(2) { p } else { p.perp() };
    if river {
        // passa dal lato della zona dove il borgo non c'è
        let c = turn_back(out.town.unwrap_or_default(), seed);
        let side = if c.y > 0.0 { -1.0 } else { 1.0 };
        // tra qualche corso possibile quello che sta più lontano da nidi e case
        let clear = |l: &[Vec2]| l.iter().map(|p| keep.gap(*p).1).fold(FAR, f32::min);
        let mut main: Vec<Vec2> = vec![];
        for k in 0..14 {
            let y = |r: &mut Rng| side * e * (0.10 + 0.74 * r.f());
            let (a, b) = (turn(vec2(-e, y(r))), turn(vec2(e, y(r))));
            let line = ramble(a, b, 90.0, seed + 60 + k * 100, keep);
            if main.is_empty() || clear(&line) > clear(&main) + 0.5 {
                main = line;
            }
            if clear(&main) > 9.0 {
                break;
            }
        }
        let join = main[main.len() / 3 + (r.f() * main.len() as f32 * 0.3) as usize];
        let far = turn(vec2(e * 0.6 * r.s(), side * e));
        out.water.push(Brook { line: ramble(far, join, 45.0, seed + 63, keep), wide: 2.6, deep: 1.1 });
        out.water.push(Brook { line: main, wide: 9.0, deep: 1.9 });
    } else {
        // un torrente solo dentro il bosco: nasce sulle alture e muore nel bosco dalla parte opposta
        let (a, b) = (turn(vec2(-e, e * 0.6 * r.s())), turn(vec2(e, e * 0.6 * r.s())));
        let line = ramble(a, b, 95.0, seed + 60, keep);
        let long = parts(&line, |p| out.cover.wood(p) > 0.45).into_iter().filter(|l| l.len() > 14).max_by_key(|l| l.len());
        out.water.extend(long.map(|line| Brook { line, wide: 3.8, deep: 1.5 }));
    }
    // sentieri: ogni posto nel bosco col vicino più vicino già raggiunto, più qualche scorciatoia
    let mut todo: Vec<Vec2> = stops.iter().copied().filter(|p| out.cover.wood(*p) > 0.35).collect();
    if todo.is_empty() {
        return;
    }
    let mut done = vec![todo.swap_remove(0)];
    let mut ways = vec![];
    while !todo.is_empty() {
        let pairs = (0..todo.len()).flat_map(|i| done.iter().map(move |d| (i, *d)));
        let (i, d) = pairs.min_by(|a, b| todo[a.0].distance(a.1).total_cmp(&todo[b.0].distance(b.1))).unwrap();
        let p = todo.swap_remove(i);
        ways.push((d, p));
        if done.len() % 4 == 2 {
            let far = done.iter().filter(|q| (60.0..190.0).contains(&q.distance(p)) && **q != d);
            ways.extend(far.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).map(|q| (*q, p)));
        }
        done.push(p);
    }
    for (k, (a, b)) in ways.into_iter().enumerate() {
        let line = ramble(a, b, (a.distance(b) * 0.16).min(16.0), seed + 70 + k as u32, keep);
        // il sentiero esce nei campi per poco: lì ci sono già le strade
        for line in parts(&line, |p| out.cover.wood(p) > 0.15) {
            out.roads.push(Road { line, wide: if k % 3 == 0 { 3.4 } else { 2.2 }, skin: mat::TRACK });
        }
    }
}
/// Una zona ha il fiume oppure la strada maestra.
pub fn river(seed: u32) -> bool {
    (seed / 2).is_multiple_of(2)
}
fn turn_back(p: Vec2, seed: u32) -> Vec2 {
    if seed.is_multiple_of(2) { p } else { -p.perp() }
}

/// Gli alberi, dove `Cover` dice che c'è bosco: al margine radi e in mezzo ai campi, dentro fitti.
fn grow(r: &mut Rng, seed: u32, keep: &Keep, out: &mut Plan) {
    let e = HALF - 5.0;
    // le linee in caselle da due metri: agli alberi serve sapere in fretta se sono in mezzo alla strada
    let n = HALF as usize;
    let mut near = vec![false; n * n];
    let lines = out.roads.iter().map(|w| (&w.line, w.wide * 0.5 + 0.8));
    for (line, half) in lines.chain(out.water.iter().map(|w| (&w.line, w.wide * 0.5 + 1.6))) {
        for (p, _) in along(line, 1.0) {
            let m = (half / 2.0).ceil() as i32;
            let c = ((p + HALF) / 2.0).as_ivec2();
            for i in 0..(2 * m + 1).pow(2) {
                let q = c + bevy::math::ivec2(i % (2 * m + 1) - m, i / (2 * m + 1) - m);
                let ok = q.cmpge(bevy::math::IVec2::ZERO).all() && q.max_element() < n as i32;
                if ok && ((q.as_vec2() + 0.5) * 2.0 - HALF).distance(p) < half + 0.7 {
                    near[q.x as usize + q.y as usize * n] = true;
                }
            }
        }
    }
    let busy = |p: Vec2| {
        let q = ((p + HALF) / 2.0).as_ivec2().clamp(bevy::math::IVec2::ZERO, bevy::math::IVec2::splat(n as i32 - 1));
        near[q.x as usize + q.y as usize * n]
    };
    // prima i patriarchi: uno ogni tanto, e sotto di loro non cresce altro
    let mut old: Vec<Vec2> = vec![];
    for _ in 0..1600 {
        let p = vec2(r.s(), r.s()) * (e - 14.0);
        if old.len() < 46 && out.cover.wood(p) > 0.75 && old.iter().all(|q| q.distance(p) > 90.0) && keep.gap(p).0 > 12.0 && !busy(p) {
            old.push(p);
            out.items.push(Item { at: p, turn: r.f() * TAU, kind: Kind::Elder });
        }
    }
    let shade = Keep::new(&old.iter().map(|p| Ring { at: *p, r: 8.5, foul: false }).collect::<Vec<_>>());
    const STEP: f32 = 4.7;
    let m = (e / STEP) as i32;
    for z in -m..=m {
        for x in -m..=m {
            let p = vec2(x as f32, z as f32) * STEP + vec2(r.s(), r.s()) * STEP * 0.42;
            let rate = super::soil::soft((out.cover.wood(p) - 0.22) / 0.55);
            if rate <= 0.0 {
                continue;
            }
            let (free, foul) = keep.gap(p);
            if free < 2.5 || busy(p) || shade.gap(p).0 < 0.0 {
                continue;
            }
            // al margine ogni albero sta per conto suo
            let thick = rate * (dense(p, seed) * rate + 0.42 * (1.0 - rate));
            let (luck, turn) = (r.f(), r.f() * TAU);
            let mut put = |kind| out.items.push(Item { at: p, turn, kind });
            // attorno ai nidi il bosco è morto: tronchi spogli, e pochi
            if foul < 26.0 {
                match luck {
                    v if v < 0.16 => put(Kind::Snag),
                    v if v < 0.20 => put(Kind::Stump),
                    v if v < 0.24 => put(Kind::Log),
                    _ => {}
                }
                continue;
            }
            let sick = foul < FAR - 1.0;
            // abeti a macchie sulle alture, faggi altrove
            let firs = lump(p / 95.0, seed + 41) > 0.55;
            let tree = match (firs, r.f()) {
                _ if sick => Kind::Rust,
                (true, v) if v < 0.86 => Kind::Fir,
                (false, v) if v < 0.10 => Kind::Fir,
                (false, v) if v < 0.24 => Kind::Oak,
                (_, v) if v > 0.95 => Kind::Rust,
                _ => Kind::Beech,
            };
            let base = 0.74 * thick;
            match (luck - base) / rate {
                _ if luck < base => put(tree),
                v if v < 0.045 => put(Kind::Bush),
                v if v < 0.057 => put(Kind::Log),
                v if v < 0.067 => put(Kind::Stump),
                v if v < 0.079 => put(Kind::Mossy),
                _ => {}
            }
        }
    }
}
/// Quanto è fitto il bosco: radure larghe, tratti radi, muri di tronchi.
pub fn dense(p: Vec2, seed: u32) -> f32 {
    let v = lump(p / 58.0, seed + 40) * 0.72 + lump(p / 21.0, seed + 44) * 0.28;
    ((v - 0.34) / 0.17).clamp(0.0, 1.0)
}

/// Quante case diverse disegna una zona. Un borgo ne ha circa duecento: ognuna torna poche volte e mai vicino a sé stessa.
/// Ogni progetto si scolpisce, si veste e resta in memoria: è il numero che decide quanto pesano.
/// Un borgo piccolo ha meno case, e se ne disegnano meno.
const DRAWN: (u32, u32) = (38, 20);
/// Le case della zona, da dare una alla volta.
struct Homes {
    all: Vec<Kind>,
    /// Le ultime date.
    last: std::collections::VecDeque<usize>,
}
impl Homes {
    fn new(zone: u32, big: bool) -> Homes {
        Homes { all: (0..if big { DRAWN.0 } else { DRAWN.1 }).map(|n| super::home::house(zone, n)).collect(), last: Default::default() }
    }
    fn next(&mut self, luck: f32) -> Kind {
        let free: Vec<usize> = (0..self.all.len()).filter(|k| !self.last.contains(k)).collect();
        let k = free[(luck * free.len() as f32) as usize % free.len()];
        self.last.push_back(k);
        if self.last.len() > self.all.len() * 2 / 3 {
            self.last.pop_front();
        }
        self.all[k]
    }
}

fn town(r: &mut Rng, seed: u32, keep: &Keep, c: Vec2, homes: &mut Homes, out: &mut Plan) {
    // quanti anelli di case: cinque, o tre nei borghi piccoli
    let many = if out.span > 120.0 { 5 } else { 3 };
    // gli anelli non sono cerchi: il borgo si è adattato alla terra
    let warp = |a: f32| 1.0 + 0.085 * (a * 2.0 + seed as f32).sin() + 0.05 * (a * 3.0 + seed as f32 * 1.7).sin();
    let on = |a: f32, r: f32| c + Vec2::from_angle(a) * r * warp(a);
    let rays: Vec<f32> = (0..8).map(|k| (k as f32 + 0.32 * r.s()) * TAU / 8.0).collect();
    const RINGS: [f32; 5] = [21.0, 47.0, 74.0, 102.0, 131.0];
    let ray = |a: f32, d: f32| a + 0.13 * (d * 0.045 + a * 3.0).sin();
    // tra una via e l'altra l'anello si sposta: cresciuto un pezzo per volta, non si allinea mai
    let shove = |k: usize, s: usize| match (k, s) {
        (0, _) => 0.0,
        // dietro la chiesa la via gira più larga
        (1, 0 | 1) => 10.0,
        _ => 13.0 * (hash3(IVec3::new(k as i32, s as i32, 1), seed) - 0.5),
    };
    let sector = |a: f32, d: f32| {
        let off = |b: &f32| (a - ray(*b, d)).rem_euclid(TAU);
        (0..rays.len()).min_by(|x, y| off(&rays[*x]).total_cmp(&off(&rays[*y]))).unwrap()
    };
    for (k, a) in rays.iter().enumerate() {
        // metà delle vie arriva fuori e prosegue nei campi, le altre finiscono sull'ultimo anello
        let end = if k % 2 == 0 { out.span + 55.0 } else { RINGS[many - 1] };
        // in piazza ne arrivano quattro: le altre nascono dal primo anello, così le facciate la chiudono
        let from = if k % 2 == 0 { 14.0 } else { RINGS[1] + if k == 1 { 10.0 } else { 0.0 } };
        let mut line: Vec<Vec2> = (0..=30).map(|i| from + (end - from) * i as f32 / 30.0).map(|d| on(ray(*a, d), d)).collect();
        if k % 4 == 0 && !river(seed) {
            // la strada maestra: entra da un capo della zona, attraversa la piazza ed esce dall'altro
            let (last, d) = (line[30], (line[30] - line[28]).normalize());
            // fin dove la retta tocca il bordo della zona
            let reach = |p: f32, d: f32| if d.abs() < 1e-3 { f32::MAX } else { (HALF - 6.0 - p * d.signum()) / d.abs() };
            let far = last + d * reach(last.x, d.x).min(reach(last.y, d.y)).max(1.0);
            let way = ramble(last, far, 34.0, seed + 90 + k as u32, keep);
            for (i, (p, d)) in along(&way, 11.0).into_iter().enumerate() {
                for s in [1.0, -1.0] {
                    let q = p + d.perp() * s * 6.6;
                    if r.f() > 0.12 && keep.gap(q).0 > 3.0 {
                        out.items.push(Item { at: q, turn: i as f32 * 2.1, kind: Kind::Poplar });
                    }
                }
            }
            out.roads.push(Road { line: way, wide: 8.4, skin: mat::COBBLE });
            line.truncate(31);
        }
        out.roads.push(Road { line, wide: if k % 2 == 0 { 6.0 } else { 5.0 }, skin: mat::COBBLE });
    }
    for (k, d) in RINGS.iter().enumerate().take(many).skip(1) {
        for s in 0..rays.len() {
            let r = d + shove(k, s);
            let (a, b) = (ray(rays[s], r), ray(rays[(s + 1) % rays.len()], r));
            let turn = (b - a).rem_euclid(TAU);
            let line = (0..=12).map(|i| on(a + turn * i as f32 / 12.0, r)).collect();
            out.roads.push(Road { line, wide: if k == 2 { 5.0 } else { 4.2 }, skin: mat::COBBLE });
        }
    }
    // la piazza
    out.roads.push(Road { line: vec![c - Vec2::X * 0.1, c + Vec2::X * 0.1], wide: 2.0 * RINGS[0] * 1.06, skin: mat::COBBLE });
    let mut put = |at: Vec2, turn: f32, kind: Kind| out.items.push(Item { at, turn, kind });
    // la chiesa chiude un lato, col campanile accanto: si vede da ovunque
    // di fronte a una via che in piazza non arriva: ai lati c'è posto
    let gate = ray(rays[1], 34.0);
    let u = Vec2::from_angle(gate);
    let face = |d: Vec2| (-d.x).atan2(-d.y);
    let church = Kind::Church(seed);
    let long = church.plot().1;
    // la facciata resta sempre allo stesso posto, sulla piazza
    put(c + u * (22.0 + long * 0.5), face(u), church);
    put(c + u * 27.0 + u.perp() * 11.5, face(u), Kind::Belfry(seed));
    put(c, 0.4, Kind::Fountain);
    for k in 0..7 {
        let a = gate + PI + (k as f32 - 3.0) * 0.42;
        put(c + Vec2::from_angle(a) * (13.0 + 3.0 * r.f()), -a, Kind::Stall);
    }
    let block = |p: Vec2, half: f32| {
        // niente case in mezzo alle vie che vanno in fuori, né sulla chiesa
        let q = p - c;
        let d = q.length();
        let a = q.to_angle();
        let far = rays.iter().enumerate().filter(|(k, _)| k % 2 == 0 || d > RINGS[1] - 4.0).map(|(_, b)| {
            let off = (a - ray(*b, d) + PI).rem_euclid(TAU) - PI;
            off.abs() * d
        });
        let church = (q.dot(u) - 34.0).abs() < 18.0 && q.dot(u.perp()).abs() < 19.0;
        far.fold(f32::MAX, f32::min) < half + 2.9 || church
    };
    let mut made: Vec<(Vec2, f32)> = vec![];
    for (k, d) in RINGS.iter().enumerate().take(many) {
        for side in [-1.0f32, 1.0] {
            if k == 0 && side < 0.0 || k == 4 && side > 0.0 && seed.is_multiple_of(3) {
                continue;
            }
            // verso l'esterno le case si diradano e tra l'una e l'altra ci sono orti
            let sparse = [0.0, 0.03, 0.08, 0.20, 0.38][k];
            let mut a = r.f() * 0.3;
            let end = a + TAU - 0.02;
            while a < end {
                let kind = homes.next(r.f());
                let (wide, deep) = kind.plot();
                let d = d + shove(k, sector(a, *d));
                let mid = d * warp(a) + side * (2.6 + deep * 0.5);
                let turn = wide / mid.max(8.0);
                let b = a + turn * 0.5;
                let p = c + Vec2::from_angle(b) * (d * warp(b) + side * (2.6 + deep * 0.5));
                let out = Vec2::from_angle(b);
                if !block(p, wide * 0.5) && keep.gap(p).0 > 7.0 {
                    if r.f() > sparse {
                        // la facciata guarda la via
                        put(p, face(out * side), kind);
                        made.push((p, wide.max(deep)));
                    } else if k > 1 && r.f() < 0.6 {
                        put(p, r.f() * TAU, [Kind::Olive, Kind::Oak, Kind::Well][(r.f() * 2.3) as usize]);
                    }
                }
                // di solito muro contro muro, ogni tanto un vicolo
                a += turn + if r.f() < 0.22 { 2.6 } else { 0.1 } / mid.max(8.0);
            }
        }
    }
    // le vie che salgono alla piazza hanno le loro case: chiudono le teste degli isolati
    for (k, a) in rays.iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let mut d = if k % 2 == 0 { RINGS[0] + 5.0 } else { RINGS[1] + 6.0 };
            while d < RINGS[many - 2] {
                let kind = homes.next(r.f());
                let (wide, deep) = kind.plot();
                let way = |d: f32| on(ray(*a, d), d);
                let along = (way(d + 1.0) - way(d - 1.0)).normalize();
                let n = along.perp() * side;
                let p = way(d) + n * (3.1 + deep * 0.5);
                let q = p - c;
                let ring = |r: usize| (d - RINGS[r] - shove(r, sector(q.to_angle(), RINGS[r]))).abs();
                let crossing = (1..many).any(|r| ring(r) < wide * 0.5 + 2.4);
                let church = (q.dot(u) - 34.0).abs() < 18.0 && q.dot(u.perp()).abs() < 19.0;
                let taken = made.iter().any(|(o, w)| o.distance(p) < (w + wide) * 0.5 - 0.6);
                if crossing || church || taken || keep.gap(p).0 < 7.0 {
                    d += 1.2;
                    continue;
                }
                put(p, face(n), kind);
                made.push((p, wide.max(deep)));
                d += wide;
            }
        }
    }
}

/// Un gruppo di case lungo una strada, fuori dal borgo.
fn hamlet(r: &mut Rng, keep: &Keep, homes: &mut Homes, out: &mut Plan) {
    let mut made: Vec<Vec2> = out.town.into_iter().collect();
    let ways: Vec<Vec<Vec2>> = out.roads.iter().filter(|w| w.wide == 5.0).map(|w| w.line.clone()).collect();
    for _ in 0..400 {
        let Some(line) = ways.get((r.f() * ways.len() as f32) as usize) else { return };
        let list = along(line, 9.5);
        if list.len() < 12 {
            continue;
        }
        let from = (r.f() * (list.len() - 9) as f32) as usize;
        let c = list[from + 4].0;
        if out.cover.wood(c) > 0.25 || made.len() > 4 || made.iter().any(|m| m.distance(c) < 260.0) || keep.gap(c).0 < 38.0 {
            continue;
        }
        made.push(c);
        for (p, d) in &list[from..from + 9] {
            for s in [1.0, -1.0] {
                let kind = homes.next(r.f());
                let q = *p + d.perp() * s * (4.0 + kind.plot().1 * 0.5);
                out.items.retain(|i| i.at.distance(q) > 6.5);
                if r.f() > 0.22 {
                    let n = d.perp() * s;
                    out.items.push(Item { at: q, turn: (-n.x).atan2(-n.y), kind });
                }
            }
        }
    }
}

impl Plan {
    pub fn new(lean: Biome, seed: u32, rings: &[Ring], stops: &[Vec2], town_at: Vec2, cover: Cover) -> Plan {
        let keep = Keep::new(rings);
        let mut r = Rng::new(seed as u64 * 977 + 13);
        (0..9).for_each(|_| _ = r.f());
        let whole = seed;
        let seed = seed % 5000 + 300;
        let span = lean.span();
        let mut out = Plan { base: mat::GRASS, town: Some(town_at), span, cover: cover.clone(), ..Plan::default() };
        let grove = span + if lean == Biome::Town { 190.0 } else { 90.0 };
        Farm { r: &mut r, seed, whole, keep: &keep, cover: &cover, town: town_at, grove }.split(square(), 0, &mut out);
        // il borgo copre i campi, e dove comincia il bosco finiscono siepi, muretti e balle
        out.items.retain(|i| i.at.distance(town_at) > span + 22.0 && cover.wood(i.at) < 0.45);
        out.plots.retain(|p| mid(&p.edge).distance(town_at) > span);
        for w in std::mem::take(&mut out.roads) {
            // le strade di campagna si fermano all'ultimo giro di case; nel bosco vanno avanti solo le grandi
            let ok = |p: Vec2| p.distance(town_at) > span - 8.0 && (w.wide > 4.0 || cover.wood(p) < 0.55);
            out.roads.extend(parts(&w.line, ok).into_iter().map(|line| Road { line, ..w }));
        }
        for w in std::mem::take(&mut out.water) {
            let ok = |p: Vec2| p.distance(town_at) > span + 14.0 && cover.wood(p) < 0.6;
            out.water.extend(parts(&w.line, ok).into_iter().map(|line| Brook { line, ..w }));
        }
        let mut homes = Homes::new(whole, span > 120.0);
        hamlet(&mut r, &keep, &mut homes, &mut out);
        town(&mut r, seed, &keep, town_at, &mut homes, &mut out);
        // chi gira al largo dei nidi gira al largo anche delle case
        let mut shy = rings.to_vec();
        shy.push(Ring { at: town_at, r: span + 6.0, foul: true });
        shy.extend(out.items.iter().filter(|i| i.kind.solid() && i.kind.plot().0 > 3.0 && i.at.distance(town_at) > span).map(|i| Ring { at: i.at, r: 4.0, foul: true }));
        wild(&mut r, seed, &Keep::new(&shy), stops, &mut out);
        // niente alberi e case in mezzo alle strade e all'acqua altrui
        let big = |k: Kind| k.plot().0.max(k.plot().1) * 0.5;
        let lines: Vec<(Vec2, Vec2, f32)> = (out.roads.iter().filter(|w| w.wide < 16.0).map(|w| (&w.line, w.wide)))
            .chain(out.water.iter().map(|w| (&w.line, w.wide + 1.0)))
            .flat_map(|(l, w)| l.windows(2).map(move |s| (s[0], s[1], w * 0.5)))
            .collect();
        {
            // per caselle: i segmenti sono migliaia
            const G: f32 = 16.0;
            let n = (2.0 * HALF / G) as usize + 2;
            let cell = |p: Vec2| ((p + HALF) / G).max(Vec2::ZERO).as_uvec2().min(bevy::math::UVec2::splat(n as u32 - 1));
            let mut grid = vec![vec![]; n * n];
            for (k, (a, b, _)) in lines.iter().enumerate() {
                let (lo, hi) = (cell(a.min(*b) - 12.0), cell(a.max(*b) + 12.0));
                for z in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        grid[(x + z * n as u32) as usize].push(k);
                    }
                }
            }
            out.items.retain(|i| {
                let c = cell(i.at);
                grid[(c.x + c.y * n as u32) as usize].iter().all(|k: &usize| {
                    let (a, b, half) = lines[*k];
                    let d = b - a;
                    let t = ((i.at - a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                    i.at.distance(a + d * t) > half + big(i.kind).min(4.0) * 0.8
                })
            });
        }
        // il bosco viene dopo: i suoi alberi si chiudono sopra i sentieri
        grow(&mut r, seed, &keep, &mut out);
        // al bordo il buio ha già mangiato le chiome: restano tronchi secchi, sempre più radi
        out.items.retain_mut(|i| {
            let d = super::gloom::depth(i.at) + 9.0 * (lump(i.at / 9.0, seed + 60) - 0.5);
            if d < -16.0 || i.kind.solid() {
                return true;
            }
            let luck = hash3(IVec3::new(i.at.x as i32, i.at.y as i32, 6), seed);
            i.kind = if luck < 0.8 { Kind::Snag } else { Kind::Stump };
            luck < 0.62 || i.kind == Kind::Stump && luck < 0.9
        });
        // e niente due cose nello stesso posto: restano le prime più grandi
        out.items.sort_by(|a, b| big(b.kind).total_cmp(&big(a.kind)));
        let mut held: std::collections::HashMap<(i32, i32), Vec<(Vec2, f32)>> = Default::default();
        out.items.retain(|i| {
            let half = big(i.kind);
            let free = keep.gap(i.at).0 > half * 0.6 && super::gloom::depth(i.at) < if i.kind.solid() { -half - 3.0 } else { 26.0 };
            let c = (i.at / 12.0).floor().as_ivec2();
            let clash = |o: &(Vec2, f32)| {
                // case in fila si toccano: contano solo cose di misura diversa
                let close = if half > 2.6 && o.1 > 2.6 { 0.62 } else { 0.86 };
                o.0.distance(i.at) < (o.1 + half) * close
            };
            let line = i.kind == Kind::Hedge || i.kind == Kind::Drywall;
            let ok = free
                && (0..9).all(|k| {
                    let list = held.get(&(c.x + k % 3 - 1, c.y + k / 3 - 1));
                    list.is_none_or(|l| !l.iter().any(|o| (!line || o.1 > 2.0) && clash(o)))
                });
            if ok {
                held.entry((c.x, c.y)).or_default().push((i.at, half));
            }
            ok
        });
        out
    }

    /// Stende strade, campi e acqua sulla superficie, e dice che cosa cresce in ogni casella.
    pub fn paint(&self, soil: &mut Soil, seed: u32, rings: &[Ring]) -> Vec<u8> {
        let keep = Keep::new(rings);
        let seed = seed % 5000 + 300;
        let n = PATCHES;
        let mut skin = vec![[self.base, 0u8]; n * n];
        let mut crop = vec![0u8; n * n];
        let turn = |a: f32| ((a / PI).rem_euclid(1.0) * 256.0) as u8;
        let cell = |v: f32| ((v + HALF) * 2.0).clamp(0.0, n as f32 - 1.0) as usize;
        let point = |x: usize, z: usize| vec2(x as f32 + 0.5, z as f32 + 0.5) * 0.5 - HALF;
        for f in &self.plots {
            let lo = f.edge.iter().fold(Vec2::MAX, |a, b| a.min(*b));
            let hi = f.edge.iter().fold(Vec2::MIN, |a, b| a.max(*b));
            let side = Vec2::from_angle(f.run).perp();
            for z in cell(lo.y)..=cell(hi.y) {
                for x in cell(lo.x)..=cell(hi.x) {
                    let p = point(x, z);
                    let d = inside(&f.edge, p);
                    // al margine del bosco il campo si sfrangia
                    if self.cover.wood(p) + 0.22 * (lump(p / 5.0, seed + 83) - 0.5) > 0.42 {
                        continue;
                    }
                    if d > 0.6 {
                        skin[x + z * n] = [f.skin, turn(f.run)];
                    }
                    if d > 1.3 && f.crop.grows(p, p.dot(side), seed) {
                        crop[x + z * n] = f.crop as u8;
                    }
                }
            }
        }
        // sottobosco e prati selvatici dove non c'è un campo
        for z in 0..n {
            for x in 0..n {
                let i = x + z * n;
                if skin[i][0] != self.base || crop[i] != 0 {
                    continue;
                }
                let p = point(x, z);
                let v = lump(p / 7.0, seed + 80) * 0.6 + lump(p / 1.7, seed + 81) * 0.4;
                let wood = self.cover.wood(p) + 0.30 * (lump(p / 4.0, seed + 84) - 0.5);
                if wood > 0.45 {
                    skin[i][0] = mat::LITTER;
                    let open = 1.0 - dense(p, seed) * super::soil::soft((wood - 0.45) / 0.35);
                    if open > 0.65 {
                        skin[i][0] = mat::GRASS;
                        if v > 0.44 {
                            crop[i] = Crop::Grass as u8;
                        }
                    } else if v > 0.56 {
                        crop[i] = Crop::Fern as u8;
                    }
                } else if v > 0.40 && self.town.is_none_or(|c| p.distance(c) > self.span - 20.0) {
                    crop[i] = Crop::Grass as u8;
                }
            }
        }
        let mut stroke = |line: &[Vec2], half: f32, clear: f32, m: Option<u8>, crown: bool| {
            for w in line.windows(2) {
                let d = w[1] - w[0];
                let (lo, hi) = (w[0].min(w[1]) - clear, w[0].max(w[1]) + clear);
                for z in cell(lo.y)..=cell(hi.y) {
                    for x in cell(lo.x)..=cell(hi.x) {
                        let p = point(x, z);
                        let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                        let off = p.distance(w[0] + d * t);
                        if off < clear {
                            crop[x + z * n] = 0;
                        }
                        if let Some(m) = m.filter(|_| off < half) {
                            // tra i due solchi delle ruote resta l'erba
                            let m = if crown && off < 0.45 { mat::GRASS } else { m };
                            skin[x + z * n] = [m, turn(d.to_angle())];
                        }
                    }
                }
            }
        };
        if let Some(c) = self.town {
            stroke(&[c, c + Vec2::X * 0.1], self.span + 10.0, self.span + 8.0, Some(mat::GRASS), false);
        }
        // i torrenti si guadano, i fossi passano sotto la strada
        for w in self.water.iter().filter(|w| w.wide <= 2.0) {
            stroke(&w.line, w.wide * 0.5 + 0.2, w.wide * 0.5 + 0.8, Some(mat::WATER), false);
        }
        for w in &self.roads {
            stroke(&w.line, w.wide * 0.5, w.wide * 0.5 + 0.5, Some(w.skin), w.skin == mat::TRACK && w.wide < 6.0);
        }
        for w in self.water.iter().filter(|w| w.wide > 2.0) {
            stroke(&w.line, w.wide * 0.5 + 0.2, w.wide * 0.5 + 0.8, Some(mat::WATER), false);
        }
        // canne sulle rive
        for w in &self.water {
            for (p, d) in along(&w.line, 0.5) {
                for s in [1.0, -1.0] {
                    let q = p + d.perp() * s * (w.wide * 0.5 + 0.9);
                    if lump(q / 5.0, seed + 85) > 0.52
                        && let Some(i) = Soil::patch(q)
                        && skin[i][0] != mat::TRACK
                        && skin[i][0] != mat::WATER
                    {
                        crop[i] = Crop::Reed as u8;
                    }
                }
            }
        }
        // sotto case e tronchi non cresce niente
        for i in &self.items {
            let (w, d) = i.kind.plot();
            let half = vec2(w, d) * 0.5 + 0.3;
            let half = if i.kind.solid() { half } else { Vec2::splat(0.5) };
            let r = half.length();
            for z in cell(i.at.y - r)..=cell(i.at.y + r) {
                for x in cell(i.at.x - r)..=cell(i.at.x + r) {
                    let q = Vec2::from_angle(i.turn).rotate(point(x, z) - i.at).abs();
                    if q.cmplt(half).all() {
                        crop[x + z * n] = 0;
                    }
                }
            }
        }
        // attorno a nidi e punti di interesse
        for z in 0..n {
            for x in 0..n {
                let i = x + z * n;
                let p = point(x, z);
                let (free, foul) = keep.gap(p);
                // il buio al bordo guasta la terra come un nido
                let foul = foul.min(2.0 - super::gloom::depth(p));
                if free >= FAR && foul >= FAR {
                    continue;
                }
                let rag = 5.0 * (lump(p / 6.0, seed + 90) - 0.5);
                if free + rag * 0.5 < 0.0 {
                    crop[i] = 0;
                }
                if foul + rag < 12.0 {
                    // dove arriva il nido la terra è nuda e scura, e quello che c'era si interrompe
                    skin[i] = [if foul + rag < 3.0 { 0 } else { mat::ASH }, 0];
                    crop[i] = 0;
                } else if foul + rag < 27.0 && crop[i] != 0 {
                    crop[i] = if lump(p / 2.2, seed + 91) > 0.45 { Crop::Dead as u8 } else { 0 };
                }
            }
        }
        soil.paint = skin;
        crop
    }
}
