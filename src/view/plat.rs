//! La terra dell'operazione vista dall'alto: un territorio solo, con la costa dello sbarco, un fiume, le strade che vanno di
//! luogo in luogo, i campi, il borgo, i boschi e le montagne in fondo. Le zone sono contrade: hanno la forma che viene dal
//! terreno, non quella di una casella. Qui si calcolano forma, colori e che cosa ci sta sopra; `board.rs` la mette in scena e
//! `plat.wesl` ci fa avanzare la carne.
use super::realm::Piece;
use crate::sim::flora::Kind;
use crate::sim::soil::lump;
use crate::sim::voxel::hash3;
use crate::sim::war::{COLUMNS, Cell, Land};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::shader::ShaderRef;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

/// Mezza larghezza e mezza profondità della terra, in metri.
pub const HALF: Vec2 = vec2(152.0, 96.0);
/// Punti dipinti per ogni metro.
const FINE: f32 = 8.0;
/// Oltre questa distanza dal suo luogo una contrada finisce.
const REACH: f32 = 25.0;
/// Lato di una maglia del terreno.
const MESH: f32 = 0.8;
/// Quante contrade ci sono in tutto.
pub const ZONES: usize = 14;

fn rnd(k: u32, s: u32) -> f32 {
    hash3(IVec3::new(k as i32, 11, 7), s)
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Rumore a più ottave, circa -0,5..0,5.
fn rough(p: Vec2, seed: u32) -> f32 {
    lump(p, seed) * 0.55 + lump(p * 2.1 + 17.0, seed + 1) * 0.29 + lump(p * 4.3 + 5.0, seed + 2) * 0.16 - 0.5
}

/// Dov'è un punto: la contrada, la più vicina delle altre, quanto manca al confine tra le due e quanto al bordo del fronte
/// (negativo fuori).
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub zone: usize,
    pub next: usize,
    pub edge: f32,
    pub rim: f32,
}
#[derive(Clone)]
pub struct Plat {
    seed: u32,
    pub sites: Vec<Vec2>,
    lands: Vec<Land>,
    roads: Vec<(Vec2, Vec2)>,
}
/// Un pezzo di paesaggio posato sulla terra.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub piece: Piece,
    pub at: Vec2,
    pub turn: f32,
    pub size: f32,
    pub when: When,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    /// C'è sempre, chiunque comandi.
    Always,
    /// Solo dove la carne non è arrivata, o solo dove è arrivata.
    Clean,
    Foul,
}

impl Plat {
    pub fn new(cells: &[Cell], seed: u32) -> Plat {
        let sites: Vec<Vec2> = (cells.iter().enumerate())
            .map(|(k, c)| {
                let n = COLUMNS[c.col as usize] as f32;
                let j = vec2(rnd(k as u32, seed) - 0.5, rnd(k as u32, seed + 1) - 0.5) * if c.heart() { 3.0 } else { 9.0 };
                vec2((c.col as f32 - 2.0) * 37.0, (c.row as f32 - (n - 1.0) * 0.5) * 33.0) + j
            })
            .collect();
        // ogni luogo ha una strada verso il più vicino della colonna prima, e qualche volta verso il vicino di fianco
        let mut roads = vec![];
        for (k, c) in cells.iter().enumerate() {
            let near = |col: u8| {
                (0..cells.len()).filter(|j| cells[*j].col == col && *j != k).min_by(|a, b| sites[*a].distance(sites[k]).total_cmp(&sites[*b].distance(sites[k])))
            };
            if c.col > 0
                && let Some(j) = near(c.col - 1)
            {
                roads.push((sites[k], sites[j]));
            }
            if c.row > 0 && !c.heart() && (c.col == 0 || rnd(k as u32, seed + 4) < 0.75) {
                roads.push((sites[k], sites[k - 1]));
            }
        }
        Plat { seed, sites, lands: cells.iter().map(|c| c.land).collect(), roads }
    }
    pub fn zone(&self, p: Vec2) -> Spot {
        let s = self.seed;
        let q = p + vec2(rough(p * 0.045, s + 5), rough(p * 0.045 + 90.0, s + 6)) * 13.0 + vec2(rough(p * 0.22, s + 7), rough(p * 0.22 + 40.0, s + 8)) * 2.4;
        let (mut a, mut b) = ((f32::MAX, 0), (f32::MAX, 0));
        for (k, c) in self.sites.iter().enumerate() {
            let d = c.distance_squared(q);
            if d < a.0 {
                (a, b) = ((d, k), a);
            } else if d < b.0 {
                b = (d, k);
            }
        }
        let edge = (b.0 - a.0) / (2.0 * self.sites[a.1].distance(self.sites[b.1]).max(0.1));
        Spot { zone: a.1, next: b.1, edge, rim: REACH - a.0.sqrt() }
    }
    /// Quanto si è dentro la terra: negativo in mare.
    fn shore(&self, p: Vec2) -> f32 {
        p.x + 110.0 + rough(vec2(p.y * 0.028, 3.0), self.seed + 11) * 34.0 + rough(p * 0.11, self.seed + 12) * 5.0
    }
    fn stream(&self, z: f32) -> f32 {
        -18.5 + 4.5 * (z * 0.060 + rnd(1, self.seed) * TAU).sin() + 11.0 * rough(vec2(z * 0.035, 9.0), self.seed + 13) + 2.6 * (z * 0.17 + 2.0 * (z * 0.05).sin()).sin()
    }
    /// Quanto manca all'acqua del fiume.
    fn river(&self, p: Vec2) -> f32 {
        let slope = (self.stream(p.y + 1.0) - self.stream(p.y - 1.0)) * 0.5;
        (p.x - self.stream(p.y)).abs() / (1.0 + slope * slope).sqrt() - 1.6 - 0.010 * (p.y + 96.0)
    }
    /// Quanto manca al mezzo della strada più vicina.
    fn road(&self, p: Vec2) -> f32 {
        let q = p + vec2(rough(p * 0.06, self.seed + 15), rough(p * 0.06 + 70.0, self.seed + 16)) * 9.0;
        let one = |(a, b): &(Vec2, Vec2)| {
            let d = *b - *a;
            (q - *a - d * ((q - *a).dot(d) / d.length_squared()).clamp(0.0, 1.0)).length()
        };
        self.roads.iter().map(one).fold(f32::MAX, f32::min)
    }
    /// Quanto conta ogni paesaggio in un punto: campi, borgo, boschi, carne.
    fn share(&self, p: Vec2) -> [f32; 4] {
        let mut w = [0.02, 0.0, 0.0, 0.0];
        for (c, l) in self.sites.iter().zip(&self.lands) {
            w[*l as usize] += (-c.distance_squared(p) / (17.0 * 17.0)).exp();
        }
        let all: f32 = w.iter().sum();
        w.map(|v| v / all)
    }
    fn peaks(&self, p: Vec2) -> f32 {
        let n = rough(p * 0.03, self.seed + 21) * 16.0;
        let north = step(60.0, 100.0, -p.y + n) * step(-125.0, -80.0, p.x);
        let ridge = 1.0 - (rough(p * 0.045, self.seed + 22) * 3.2).abs().min(1.0);
        north * (9.0 + 26.0 * ridge * ridge + 7.0 * rough(p * 0.16, self.seed + 23))
    }
    /// La quota, in metri. Il mare è sotto lo zero.
    pub fn high(&self, p: Vec2) -> f32 {
        let w = self.share(p);
        let s = self.seed;
        let tall = w[0] * 3.2 + w[1] * 1.4 + w[2] * 8.5 + w[3] * 5.0;
        let hill = |p: Vec2| 1.4 + tall * (rough(p * 0.040, s + 25) + 0.40) + 0.5 * rough(p * 0.2, s + 26);
        let mut h = hill(p);
        // attorno al luogo è quasi piano
        if let Some(c) = self.sites.iter().min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))) {
            h += (hill(*c) - h) * 0.85 * step(14.0, 7.0, c.distance(p));
        }
        h += self.peaks(p) + 9.0 * step(74.0, 100.0, p.y + rough(p * 0.03 + 50.0, s + 27) * 18.0) * (0.6 + rough(p * 0.05, s + 28));
        let (road, river) = (self.road(p), self.river(p));
        if road > 1.9 {
            h += (-1.1 - h) * step(5.5, 0.4, river) * 0.98;
        } else {
            h += (0.9 - h) * step(9.0, 3.0, river) * 0.9;
        }
        h + (-2.6 - h) * step(7.0, -9.0, self.shore(p))
    }
    fn relief(&self) -> Relief {
        let (nx, nz) = ((HALF.x * 2.0 / MESH) as usize + 1, (HALF.y * 2.0 / MESH) as usize + 1);
        let mut high = vec![0.0; nx * nz];
        std::thread::scope(|s| {
            for (k, part) in high.chunks_mut(nx * 32).enumerate() {
                s.spawn(move || {
                    for (i, h) in part.iter_mut().enumerate() {
                        let i = i + k * nx * 32;
                        *h = self.high(vec2((i % nx) as f32, (i / nx) as f32) * MESH - HALF);
                    }
                });
            }
        });
        Relief { nx, nz, high }
    }
    /// La terra dipinta, e quale contrada sta in ogni punto.
    fn paint(&self, land: &Relief) -> (Image, Image) {
        let (w, h) = ((HALF.x * 2.0 * FINE) as usize, (HALF.y * 2.0 * FINE) as usize);
        let mut color = vec![0u8; w * h * 4];
        let (iw, ih) = (w / 4, h / 4);
        let mut who = vec![0u8; iw * ih * 4];
        const ROWS: usize = 64;
        std::thread::scope(|s| {
            for (k, part) in color.chunks_mut(w * 4 * ROWS).enumerate() {
                s.spawn(move || {
                    for (i, c) in part.chunks_exact_mut(4).enumerate() {
                        let (x, y) = (i % w, i / w + k * ROWS);
                        let p = (vec2(x as f32, y as f32) + 0.5) / FINE - HALF;
                        let (rgb, deep) = self.tint(p, land);
                        for j in 0..3 {
                            c[j] = (rgb[j].clamp(0.0, 1.0) * 255.0) as u8;
                        }
                        c[3] = (deep.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                });
            }
            for (k, part) in who.chunks_mut(iw * 4 * ROWS).enumerate() {
                s.spawn(move || {
                    for (i, c) in part.chunks_exact_mut(4).enumerate() {
                        let p = (vec2((i % iw) as f32, (i / iw + k * ROWS) as f32) + 0.5) / FINE * 4.0 - HALF;
                        let z = self.zone(p);
                        c[0] = z.zone as u8;
                        c[1] = z.next as u8;
                        c[2] = (z.edge * 12.0).clamp(0.0, 255.0) as u8;
                        c[3] = (z.rim * 4.0 + 128.0).clamp(0.0, 255.0) as u8;
                    }
                });
            }
        });
        (picture(color, w, h, TextureFormat::Rgba8UnormSrgb, true), picture(who, iw, ih, TextureFormat::Rgba8Unorm, false))
    }
    /// Il colore di un punto, com'è senza carne, e quanto è profonda l'acqua che ci sta sopra (0 = asciutto).
    fn tint(&self, p: Vec2, land: &Relief) -> (Vec3, f32) {
        let s = self.seed + 40;
        let w = self.share(p);
        let fine = rough(p * 0.9, s) + 0.6 * rough(p * 3.1, s + 1);
        let wide = rough(p * 0.05, s + 2);
        let c = |h: u32| vec3((h >> 16 & 255) as f32, (h >> 8 & 255) as f32, (h & 255) as f32) / 255.0;
        // prato
        let mut out = c(0x74853f).lerp(c(0x55702f), (0.5 + wide * 1.5).clamp(0.0, 1.0)).lerp(c(0xa89a52), step(0.08, 0.30, rough(p * 0.09, s + 3)));
        // i poderi: ognuno la sua coltura, coi solchi nel suo verso e una siepe attorno
        let farm = (w[0] * 1.5 + w[1] * 0.8 - w[2] * 1.4 + 0.9 * rough(p * 0.022, s + 4) + 0.05).clamp(0.0, 1.0);
        let block = 27.0;
        let q = p / block;
        let (mut a, mut b, mut id) = (f32::MAX, f32::MAX, IVec2::ZERO);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let i = q.floor().as_ivec2() + ivec2(dx, dy);
                let j = vec2(hash3(IVec3::new(i.x, i.y, 1), s), hash3(IVec3::new(i.x, i.y, 2), s));
                let d = (i.as_vec2() + 0.15 + 0.7 * j - q).abs();
                // lati dritti e angoli quasi retti
                let d = d.max_element() * 0.75 + d.element_sum() * 0.25;
                if d < a {
                    (b, a, id) = (a, d, i);
                } else if d < b {
                    b = d;
                }
            }
        }
        let own = |n: i32| hash3(IVec3::new(id.x, id.y, n), s);
        let hedge = (b - a) * block * 0.5;
        let on = step(0.40, 0.48, farm + 0.10 * (own(3) - 0.5));
        if on > 0.0 {
            // il podere è diviso in strisce, ognuna seminata a modo suo
            let run = Vec2::from_angle(own(4) * TAU);
            let wide = 5.5 + 6.0 * own(6);
            let (cut, half) = (p.dot(run.perp()) / wide, p.dot(run) / 17.0 + own(7));
            let lot = (cut.floor() as i32) * 7 + half.floor() as i32;
            let gap = ((cut - cut.round()).abs() * wide).min((half - half.round()).abs() * 17.0);
            let own = |n: i32| hash3(IVec3::new(id.x * 31 + lot, id.y, n), s);
            let rows = (p.dot(run.perp()) * TAU / 0.95).sin();
            let dry = own(8) * 0.10 - 0.05;
            let crop = match (own(5) * 9.0) as u32 {
                0 | 1 => c(0xc2a052) + 0.035 * rows,
                2 => c(0x7d5f42) + 0.045 * rows,
                3 | 4 => c(0x74873f) + 0.025 * rows,
                5 => c(0xb3a06c) + 0.025 * rows,
                // la vigna: filari
                6 => c(0x8a7450).lerp(c(0x47602c), step(0.05, 0.55, (p.dot(run.perp()) * TAU / 1.7).sin() + 0.5 * rough(p * 2.4, s + 9))),
                _ => c(0x66793a),
            } + dry;
            let crop = crop.lerp(c(0x59652f), step(0.45, 0.15, gap + 0.2 * fine) * 0.8);
            let crop = crop.lerp(c(0x3a4b22), step(0.80, 0.30, hedge + 0.45 * fine) * step(-0.12, 0.0, rough(p * 0.13, s + 10)));
            out = out.lerp(crop, on);
        }
        // il sottobosco, scuro
        let wood = step(0.42, 0.62, w[2] + 0.22 * rough(p * 0.10, s + 11));
        out = out.lerp(c(0x3b4a24).lerp(c(0x57502a), (0.5 + rough(p * 0.3, s + 12) * 1.8).clamp(0.0, 1.0)), wood * 0.92);
        // la terra riarsa attorno al Cuore
        let ash = step(0.30, 0.75, w[3] + 0.3 * wide).max(step(92.0, 118.0, p.x + 30.0 * wide));
        out = out.lerp(c(0x5b4636).lerp(c(0x3a2d28), (0.5 + rough(p * 0.18, s + 13) * 1.6).clamp(0.0, 1.0)), ash);
        // montagna: roccia dov'è ripido o alto
        let g = land.lean(p);
        let steep = 1.0 / (1.0 + g.length_squared()).sqrt();
        let peak = self.peaks(p);
        let rock = step(0.90, 0.72, steep + 0.10 * fine) * step(1.0, 6.0, peak) + step(15.0, 24.0, peak + 5.0 * fine);
        out = out.lerp(c(0x8d8672).lerp(c(0x5f5b52), (0.5 + rough(vec2(p.x * 0.25, land.at(p) * 0.9), s + 14) * 2.0).clamp(0.0, 1.0)), rock.min(1.0));
        out = out.lerp(c(0xd9d4c2), step(27.0, 33.0, peak + 4.0 * fine));
        // il selciato della piazza, coi cortili
        if let Some(k) = (0..self.sites.len()).min_by(|a, b| self.sites[*a].distance_squared(p).total_cmp(&self.sites[*b].distance_squared(p))) {
            let d = self.sites[k].distance(p) + 1.6 * rough(p * 0.35, s + 15);
            if self.lands[k] == Land::Town {
                let stones = 0.05 * (hash3(IVec3::new((p.x * 2.2) as i32, (p.y * 2.2) as i32, 5), s) - 0.5);
                out = out.lerp(c(0xa99b82) + stones, step(9.5, 8.6, d) * 0.95);
                out = out.lerp(c(0x9b8157), step(16.0, 12.0, d) * step(8.8, 9.6, d) * 0.7);
            } else {
                out = out.lerp(c(0xa38a58), step(8.0, 4.5, d) * 0.65);
            }
        }
        // strade
        let (road, river) = (self.road(p), self.river(p));
        let bridge = road < 1.25 && river < 1.6;
        out = out.lerp(c(0x77623e), step(1.55, 1.2, road + 0.25 * fine) * 0.8);
        out = out.lerp(c(0xd6c196) - 0.10 * step(0.22, 0.10, (road - 0.52).abs()), step(1.15, 0.95, road + 0.15 * fine));
        // il fiume, coi suoi greti
        let shore = self.shore(p);
        let mut deep = 0.0;
        if !bridge {
            out = out.lerp(c(0xb8a679), step(1.4, 0.5, river + 0.8 * fine) * 0.85);
            out = out.lerp(c(0x41747a), step(0.15, -0.15, river));
            deep = step(0.1, -1.6, river) * 0.55 + 0.12 * (river < 0.05) as u8 as f32;
        } else {
            out = c(0x9c9180) - 0.18 * step(0.85, 1.05, road) + 0.04 * (p.dot(vec2(1.0, 0.4)) * 6.0).sin();
        }
        // la spiaggia e il mare
        out = out.lerp(c(0xdcc58f), step(9.0, 5.0, shore + 2.0 * fine));
        out = out.lerp(c(0xa98d5e), step(2.2, 0.8, shore));
        if shore < 1.0 {
            out = out.lerp(c(0x4f8c84).lerp(c(0x1b3f52), step(-2.0, -26.0, shore)), step(1.0, 0.4, shore));
            deep = deep.max(0.10 + 0.9 * step(0.0, -26.0, shore));
        }
        // il sole viene da sinistra, dal fondo: i versanti si leggono anche a colori spenti
        let light = 1.0 + (g.x * 0.55 + g.y * 0.35).clamp(-0.35, 0.35);
        (out * light * (1.0 + 0.16 * fine), deep)
    }
    /// Tutto ciò che si alza dalla terra, tranne figurine e strutture dei demoni.
    pub fn things(&self, cells: &[Cell], land: &Relief) -> Vec<Thing> {
        let s = self.seed + 80;
        let mut out: Vec<Thing> = vec![];
        for (k, c) in cells.iter().enumerate() {
            for p in super::realm::landmark(c.name()) {
                let soft = matches!(p.piece, Piece::Wheat | Piece::Tree(..) | Piece::Made("tenda" | "bivacco" | "balla", _));
                let when = if soft { When::Clean } else { When::Always };
                out.push(Thing { piece: p.piece, at: self.sites[k] + p.at * 0.72, turn: p.turn, size: p.size * 0.78, when });
            }
        }
        let firm = out.len();
        let room = |p: Piece| super::realm::room(p) * 0.6;
        // sparsi su una griglia mossa: mai uno sull'altro, mai in strada o in acqua
        let sow = |out: &mut Vec<Thing>, gap: f32, salt: u32, make: &mut dyn FnMut(Vec2, Spot, u32) -> Option<(Piece, f32, f32, When)>| {
            let (nx, nz) = ((HALF.x * 2.0 / gap) as i32, (HALF.y * 2.0 / gap) as i32);
            let from = out.len();
            for i in 0..nx * nz {
                let r = |n: i32| hash3(IVec3::new(i, n, salt as i32), s);
                let at = (vec2((i % nx) as f32, (i / nx) as f32) + 0.12 + 0.76 * vec2(r(1), r(2))) * gap - HALF;
                if at.x.abs() > HALF.x - 3.0 || at.y.abs() > HALF.y - 3.0 || self.shore(at) < 6.0 || self.river(at) < 1.4 || self.road(at) < 1.9 {
                    continue;
                }
                let z = self.zone(at);
                let Some((piece, turn, size, when)) = make(at, z, (r(3) * 4096.0) as u32) else { continue };
                let wide = super::realm::room(piece) * size * 0.75;
                if out[..firm].iter().any(|o| o.at.distance(at) < room(o.piece) * o.size + wide) || out[firm..from].iter().any(|o| o.at.distance(at) < super::realm::room(o.piece) * o.size * 0.75 + wide) {
                    continue;
                }
                out.push(Thing { piece, at, turn, size, when });
            }
        };
        // le case: fitte attorno alla piazza, coi fronti sulla strada; qualche cascina nei campi
        sow(&mut out, 5.4, 1, &mut |p, z, n| {
            let c = self.sites[z.zone] - p;
            let (d, r) = (c.length(), rnd(n, 9));
            let turn = c.x.atan2(c.y) + (n % 3) as f32 * 0.12;
            match self.lands[z.zone] {
                Land::Town if z.rim > 1.0 && z.edge > 2.0 && r < step(25.0, 10.0, d) * 1.1 => Some((Piece::Home(Kind::House(n % 12)), turn, 0.42 + 0.08 * r, When::Always)),
                Land::Fields if z.rim > 2.0 && d > 11.0 && r < 0.10 => Some((Piece::Home(Kind::Farm(n % 3)), turn, 0.42, When::Always)),
                _ => None,
            }
        });
        let land_ = land;
        // boschi: fitti nelle loro contrade e sulle pendici, radi altrove
        sow(&mut out, 3.3, 2, &mut |p, z, n| {
            let w = self.share(p);
            let peak = self.peaks(p);
            let r = rnd(n, 13);
            let wild = rough(p * 0.045, s + 31);
            let fir = rough(p * 0.05, s + 32) + 0.02 * peak > 0.02;
            let d = self.sites[z.zone].distance(p);
            let far = z.rim < 0.0;
            let thick = step(0.42, 0.60, w[2]) * step(7.0, 11.0, d) + step(1.0, 5.0, peak) * step(24.0, 14.0, peak) * 0.9 + if far { step(0.02, 0.16, wild) * 0.9 } else { 0.0 };
            if w[3] > 0.5 || p.x > 104.0 || r > thick {
                return None;
            }
            let piece = if fir { Piece::Tree(Kind::Fir, n % 5) } else { Piece::Tree(Kind::Beech, n % 5) };
            Some((piece, r * 60.0, 0.36 + 0.14 * rnd(n, 14), When::Clean))
        });
        // cipressi lungo le strade, olivi e pioppi lungo i campi
        sow(&mut out, 5.6, 3, &mut |p, z, n| {
            let w = self.share(p);
            let r = rnd(n, 17);
            let lane = self.road(p) < 4.4;
            if w[2] > 0.45 || w[3] > 0.4 || self.peaks(p) > 1.0 || r > if lane { 0.42 } else { 0.24 } {
                return None;
            }
            let _ = z;
            let (piece, size) = match n % 5 {
                0 | 1 if lane => (Piece::Tree(Kind::Cypress, n % 3), 0.55),
                0 => (Piece::Tree(Kind::Poplar, n % 3), 0.50),
                1 | 2 => (Piece::Tree(Kind::Olive, n % 4), 0.62),
                3 => (Piece::Tree(Kind::Bush, n % 3), 0.62),
                _ => (Piece::Made("balla", 0), 0.75),
            };
            Some((piece, r * 60.0, size, When::Clean))
        });
        // dove è arrivata la carne: costole, bubboni, viticci, alberi morti
        sow(&mut out, 6.4, 4, &mut |p, z, n| {
            let heart = self.lands[z.zone] == Land::Flesh;
            let r = rnd(n, 19);
            let d = self.sites[z.zone].distance(p);
            if self.peaks(p) > 12.0 || z.rim < -4.0 && p.x < 96.0 || r > if heart || p.x > 100.0 { 0.62 } else { 0.50 } || d < 7.0 && !heart {
                return None;
            }
            let v = 0.55 + 0.55 * rnd(n, 20);
            Some(match n % 7 {
                0 | 1 => (Piece::Ribs(n % 2), r * 90.0, v, When::Foul),
                2 => (Piece::Boils(n % 2), r * 90.0, v, When::Foul),
                3 | 4 => (Piece::Vines(n % 2), r * 90.0, v, When::Foul),
                _ => (Piece::Made("albero", n % 4), r * 90.0, 0.55, When::Foul),
            })
        });
        _ = land_;
        out
    }
}

/// Le quote su una griglia.
pub struct Relief {
    nx: usize,
    nz: usize,
    high: Vec<f32>,
}
impl Relief {
    pub fn at(&self, p: Vec2) -> f32 {
        let q = ((p + HALF) / MESH).clamp(Vec2::ZERO, vec2(self.nx as f32 - 1.001, self.nz as f32 - 1.001));
        let (i, f) = (q.floor(), q - q.floor());
        let k = i.y as usize * self.nx + i.x as usize;
        let h = &self.high;
        (h[k] * (1.0 - f.x) + h[k + 1] * f.x) * (1.0 - f.y) + (h[k + self.nx] * (1.0 - f.x) + h[k + self.nx + 1] * f.x) * f.y
    }
    fn lean(&self, p: Vec2) -> Vec2 {
        let e = MESH;
        vec2(self.at(p + Vec2::X * e) - self.at(p - Vec2::X * e), self.at(p + Vec2::Y * e) - self.at(p - Vec2::Y * e)) / (2.0 * e)
    }
    /// La superficie, col bordo tagliato di netto come un plastico.
    fn mesh(&self) -> Mesh {
        let (mut pos, mut nor, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
        for k in 0..self.nx * self.nz {
            let p = vec2((k % self.nx) as f32, (k / self.nx) as f32) * MESH - HALF;
            let g = self.lean(p);
            // l'acqua è piana
            pos.push([p.x, self.high[k].max(-0.55), p.y]);
            nor.push(if self.high[k] < -0.5 { [0.0, 1.0, 0.0] } else { vec3(-g.x, 1.0, -g.y).normalize().to_array() });
            uv.push(((p + HALF) / (HALF * 2.0)).to_array());
        }
        let n = self.nx as u32;
        for z in 0..self.nz as u32 - 1 {
            for x in 0..n - 1 {
                let a = z * n + x;
                idx.extend([a, a + n, a + 1, a + 1, a + n, a + n + 1]);
            }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx))
    }
}
fn picture(data: Vec<u8>, w: usize, h: usize, format: TextureFormat, smooth: bool) -> Image {
    let size = Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
    let mut i = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    let f = if smooth { ImageFilterMode::Linear } else { ImageFilterMode::Nearest };
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: f,
        min_filter: f,
        mipmap_filter: f,
        ..default()
    });
    i
}

/// Ciò che cambia sulla terra, per `plat.wesl`: i campi sono spiegati lì.
#[derive(ShaderType, Clone, Debug)]
pub struct Tides {
    pub tide: [Vec4; ZONES],
    pub tone: [Vec4; ZONES],
    pub glow: [Vec4; ZONES],
    pub path: [Vec4; ARROWS],
    pub dye: [Vec4; ARROWS],
    pub size: Vec4,
    pub dial: Vec4,
}
pub const ARROWS: usize = 6;
impl Default for Tides {
    fn default() -> Tides {
        Tides { tide: default(), tone: default(), glow: default(), path: default(), dye: default(), size: vec4(HALF.x, HALF.y, 400.0, 0.0), dial: vec4(0.0, 1.0, 0.0, 0.0) }
    }
}
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct Sod {
    #[uniform(100)]
    #[reflect(ignore)]
    pub tides: Tides,
    #[texture(101)]
    #[sampler(102)]
    pub paint: Handle<Image>,
    #[texture(103)]
    pub who: Handle<Image>,
}
impl MaterialExtension for Sod {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/plat.wesl".into()
    }
}
/// La terra del tavolo.
pub type Turf = ExtendedMaterial<StandardMaterial, Sod>;

/// Tutto ciò che serve per posare la terra sul tavolo.
pub struct Ground {
    pub plat: Plat,
    pub relief: Relief,
    pub things: Vec<Thing>,
    pub mesh: Option<Mesh>,
    pub color: Option<Image>,
    pub who: Option<Image>,
}
pub fn ground(cells: &[Cell], seed: u32) -> Ground {
    let plat = Plat::new(cells, seed);
    let relief = plat.relief();
    let things = plat.things(cells, &relief);
    let (color, who) = plat.paint(&relief);
    let mesh = relief.mesh();
    Ground { plat, relief, things, mesh: Some(mesh), color: Some(color), who: Some(who) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::war::War;

    /// Ogni contrada è un pezzo solo, abbastanza grande, e tocca le vicine che contano nelle regole.
    #[test]
    fn terra_contrade_come_le_regole() {
        for seed in 0..12 {
            let w = War::new(1, seed * 7 + 1, None);
            let p = Plat::new(&w.cells, seed);
            let mut size = [0; ZONES];
            let mut meet = [[0; ZONES]; ZONES];
            for x in -100..=100 {
                for z in -80..=80 {
                    let s = p.zone(vec2(x as f32, z as f32));
                    if s.rim > 0.0 {
                        size[s.zone] += 1;
                        if s.edge < 1.0 {
                            meet[s.zone][s.next] += 1;
                        }
                    }
                }
            }
            for k in 0..ZONES {
                assert!(size[k] > 650, "seme {seed}: la contrada {k} è di {} metri quadri", size[k]);
                assert_eq!(p.zone(p.sites[k]).zone, k, "seme {seed}: il luogo {k} sta fuori dalla sua contrada");
                for j in w.near(k) {
                    assert!(meet[k][j] + meet[j][k] > 3, "seme {seed}: {k} e {j} sono vicine nelle regole e non sulla terra");
                }
            }
        }
    }
    /// `TERRA=/tmp/terra.ppm SEME=n`: la terra dipinta, senza aprire il gioco.
    #[test]
    #[ignore]
    fn banco_terra() {
        let num = |s: &str| std::env::var(s).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
        let w = War::new(1, num("SEME"), None);
        let t = std::time::Instant::now();
        let g = ground(&w.cells, num("SEME"));
        println!("TERRA {:.2?}, {} cose", t.elapsed(), g.things.len());
        let i = g.color.unwrap();
        let mut out = format!("P6 {} {} 255\n", i.width(), i.height()).into_bytes();
        let mut rgb: Vec<u8> = i.data.unwrap().chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
        let wide = i.texture_descriptor.size.width as usize;
        for t in &g.things {
            let q = (t.at + HALF) * FINE;
            let c = match (t.when, t.piece) { (When::Foul, _) => continue, (_, Piece::Home(_)) => [200, 70, 40], (_, Piece::Tree(..)) => [20, 50, 20], _ => [240, 240, 240] };
            for dx in -5..=5i32 { for dy in -5..=5i32 { if dx * dx + dy * dy < 26 {
                let k = ((q.y as i32 + dy) as usize * wide + (q.x as i32 + dx) as usize) * 3;
                if k + 2 < rgb.len() { rgb[k..k + 3].copy_from_slice(&c); }
            } } }
        }
        out.extend(rgb);
        std::fs::write(std::env::var("TERRA").unwrap_or("/tmp/terra.ppm".into()), out).unwrap();
    }
}
