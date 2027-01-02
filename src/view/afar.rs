//! Il paesaggio lontano. Vicino a chi gioca ogni struttura è un pezzo vero, che si rompe; oltre, la mappa è divisa in
//! riquadri e ognuno è una maglia sola: terreno, campi e strutture già fusi e ridotti a poche facce, preparati quando si
//! costruisce la zona. Così si vede fino al bordo e la scheda video ha meno lavoro, non di più.
use super::mesh::{self, Buf};
use super::real::LEAFY;
use super::skin::{GROUND, ROCK};
use super::{Look, Mats, View, style};
use crate::sim::flora::Kind;
use crate::sim::home::{BALCONY, Cover, Cut, Design, Extra, FLIGHT};
use crate::sim::meadow::{BURNT, CUT, Crop};
use crate::sim::soil::{GRAIN, HALF, PATCHES, Soil};
use crate::sim::voxel::{hash3, mat};
use crate::sim::{Body, Mode, World as Sim};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshTag, VertexAttributeValues as Values};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

/// Lato di un riquadro, in metri: due zone di terreno.
pub const SIDE: f32 = 48.0;
pub const ROW: usize = (HALF * 2.0 / SIDE) as usize;
/// Un riquadro è vero quando il suo punto più vicino sta entro questi metri; torna finto solo un po' più in là.
pub const NEAR: (f32, f32) = (84.0, 96.0);
/// Oltre questi metri basta una forma ancora più semplice.
const PLAIN: f32 = 220.0;
/// Le due forme: quanto è grande una casella rispetto al pezzo, e ogni quanti metri c'è un punto di terreno.
const FORMS: [(f32, f32); 2] = [(0.27, 4.0), (0.51, 8.0)];
/// Le strutture più piccole di così, in raggio, da lontano non si noterebbero.
const SMALL: f32 = 1.5;

/// Una superficie con i numeri in chiaro, da copiare nel mondo.
#[derive(Default)]
pub struct Raw {
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Raw {
    fn of(m: &Mesh) -> Option<Raw> {
        let list = |a| m.attribute(a).and_then(Values::as_float3).map(|v| v.iter().map(|p| Vec3::from(*p)).collect());
        let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
        let Some(Indices::U32(idx)) = m.indices() else { return None };
        Some(Raw { pos: list(Mesh::ATTRIBUTE_POSITION)?, nor: list(Mesh::ATTRIBUTE_NORMAL)?, col: col.clone(), idx: idx.clone() })
    }
    /// Un pezzo ridotto a poche facce: più è grande, più grosse. Case e alberi, che di lontano sono quasi tutto, hanno una
    /// forma disegnata apposta: ridotti alla cieca verrebbero scatole storte e ombrelli.
    fn body(b: &Body) -> Option<[Raw; 2]> {
        let who = super::dress::suited(&b.grid);
        if let Some((kind, _)) = who
            && let Some(d) = kind.home()
        {
            return Some([0, 1].map(|form| home(d, form)));
        }
        let near = mesh::build(&b.grid, false).and_then(|m| Raw::of(&m))?;
        if let Some((kind, seed)) = who
            && super::trees::has(kind)
            && let Some(r) = tree(&near, kind, seed)
        {
            return Some(r);
        }
        // ciò che ha una veste e di cui ce n'è pochi si riduce da quella, e meno
        let rare = who.is_some_and(|(k, _)| !matches!(k, Kind::Drywall | Kind::Snag | Kind::Log | Kind::Stump | Kind::Named("albero" | "muro")));
        let worn = if rare { super::dress::plain(&b.grid, super::thin::LESS).and_then(|m| Raw::join(m.iter().filter_map(Raw::of))) } else { None };
        // la chiesa e il suo campanile: due per zona, e si guardano da tutta la mappa. Ridotti a caselle perderebbero mezza facciata
        if matches!(who, Some((Kind::Church(_) | Kind::Belfry(_), _)))
            && let Some(r) = worn
        {
            let (lo, hi) = r.bounds();
            let less = r.coarse((lo + hi) * 0.5, Vec3::splat(0.35));
            return Some([r, less]);
        }
        let (r, parts) = match worn {
            Some(r) => (r, [0.075, 0.17]),
            None => (near, FORMS.map(|f| f.0)),
        };
        // quattro caselle per lato, con un confine nel mezzo: un tronco sta a cavallo e resta un tronco, un cipresso
        // resta stretto e alto
        let (lo, hi) = r.bounds();
        Some(parts.map(|part| r.coarse((lo + hi) * 0.5, ((hi - lo) * part).clamp(Vec3::splat(0.4), Vec3::splat(part * 12.6)))))
    }
    fn bounds(&self) -> (Vec3, Vec3) {
        self.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)))
    }
    fn join(all: impl Iterator<Item = Raw>) -> Option<Raw> {
        all.reduce(|mut a, b| {
            let k = a.pos.len() as u32;
            a.pos.extend(b.pos);
            a.nor.extend(b.nor);
            a.col.extend(b.col);
            a.idx.extend(b.idx.iter().map(|i| i + k));
            a
        })
    }
    fn dot(&mut self, p: Vec3, n: Vec3, m: [u8; 3], occl: f32) -> u32 {
        self.pos.push(p);
        self.nor.push(n);
        let [a, b, c] = m.map(|m| m as f32 / 255.0);
        self.col.push([a, b, c, occl]);
        self.pos.len() as u32 - 1
    }
    /// Un poligono piatto che guarda verso `n`. `both` = si vede anche da dietro.
    fn flat(&mut self, ring: &[Vec3], n: Vec3, m: u8, occl: impl Fn(Vec3) -> f32, both: bool) {
        let front = (ring[1] - ring[0]).cross(ring[2] - ring[0]).dot(n) > 0.0;
        for back in [false, true].into_iter().take(1 + both as usize) {
            let v: Vec<u32> = ring.iter().map(|p| self.dot(*p, if back { -n } else { n }, [m, 0, 0], occl(*p) + if back { 0.2 } else { 0.0 })).collect();
            for k in 2..v.len() {
                self.idx.extend(if front != back { [v[0], v[k - 1], v[k]] } else { [v[0], v[k], v[k - 1]] });
            }
        }
    }
    /// Un punto solo per casella. `thin.rs` tiene divisi lati e materiali perché si guarda da vicino: qui no, vince il
    /// materiale più diffuso, e restano dieci volte meno facce.
    fn coarse(&self, mid: Vec3, cell: Vec3) -> Raw {
        struct Spot {
            pos: Vec3,
            n: f32,
            kinds: Vec<([u32; 3], [f32; 4], f32)>,
        }
        let mut at: bevy::platform::collections::HashMap<IVec3, u32> = default();
        let mut spots: Vec<Spot> = vec![];
        let to: Vec<u32> = (0..self.pos.len())
            .map(|i| {
                let k = *at.entry(((self.pos[i] - mid) / cell).floor().as_ivec3()).or_insert_with(|| {
                    spots.push(Spot { pos: Vec3::ZERO, n: 0.0, kinds: vec![] });
                    spots.len() as u32 - 1
                });
                let (s, c) = (&mut spots[k as usize], self.col[i]);
                (s.pos, s.n) = (s.pos + self.pos[i], s.n + 1.0);
                let id = [0, 1, 2].map(|k| c[k].to_bits());
                match s.kinds.iter_mut().find(|x| x.0 == id) {
                    Some(x) => (x.1[3], x.2) = (x.1[3] + c[3], x.2 + 1.0),
                    None => s.kinds.push((id, c, 1.0)),
                }
                k
            })
            .collect();
        let pos: Vec<Vec3> = spots.iter().map(|s| s.pos / s.n).collect();
        let kind: Vec<([f32; 3], f32)> = spots
            .iter()
            .map(|s| {
                let k = s.kinds.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
                ([k.1[0], k.1[1], k.1[2]], k.1[3] / k.2)
            })
            .collect();
        let mut done = std::collections::HashSet::new();
        let (mut idx, mut nor) = (vec![], vec![Vec3::ZERO; pos.len()]);
        // il materiale è un numero: fra due punti diversi la scheda video passerebbe per tutti quelli in mezzo, e la
        // faccia si riempirebbe di righe colorate. Ogni faccia ne ha uno solo, e il punto sul confine si raddoppia.
        let mut ends: Vec<(u32, [f32; 3])> = vec![];
        let mut end: bevy::platform::collections::HashMap<(u32, [u32; 3]), u32> = default();
        for t in self.idx.as_chunks::<3>().0 {
            let t = t.map(|i| to[i as usize]);
            let mut key = t;
            key.sort_unstable();
            if key[0] == key[1] || key[1] == key[2] || !done.insert(key) {
                continue;
            }
            let [a, b, c] = t.map(|i| pos[i as usize]);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|i| nor[*i as usize] += n);
            let [a, b, c] = t.map(|i| kind[i as usize].0);
            let one = if b == c { b } else { a };
            idx.extend(t.map(|i| {
                *end.entry((i, one.map(f32::to_bits))).or_insert_with(|| {
                    ends.push((i, one));
                    ends.len() as u32 - 1
                })
            }));
        }
        let at = |e: &(u32, [f32; 3])| e.0 as usize;
        Raw {
            nor: ends.iter().map(|e| nor[at(e)].normalize_or(Vec3::Y)).collect(),
            col: ends.iter().map(|e| [e.1[0], e.1[1], e.1[2], kind[at(e)].1]).collect(),
            pos: ends.iter().map(|e| pos[at(e)]).collect(),
            idx,
        }
    }
    fn add(&self, b: &mut Buf, body: &Body) {
        let k = b.pos.len() as u32;
        for ((p, n), c) in self.pos.iter().zip(&self.nor).zip(&self.col) {
            b.like(body.pose.transform_point(*p), body.pose.rotation * *n, *c);
        }
        b.idx.extend(self.idx.iter().map(|i| i + k));
    }
}
/// La stessa casa da sola, per la miniatura della zona.
pub fn cot(d: &Design) -> Option<Mesh> {
    let r = home(d, 1);
    let mut b = Buf::default();
    for ((p, n), c) in r.pos.iter().zip(&r.nor).zip(&r.col) {
        b.like(*p, *n, *c);
    }
    b.idx = r.idx;
    b.mesh().map(mesh::pressed)
}
/// Una casa: i suoi corpi, coi muri dritti, il tetto che ha e i buchi dove li ha quella vera (`sim/home.rs`).
fn home(d: &Design, form: usize) -> Raw {
    let there = |p: Vec3| d.gone(p).is_none_or(|g| g < 0.0);
    let fallen = d.fall.is_some();
    let paint = |m: u8| if d.peel >= 1.0 { mat::STONE_B } else { m };
    let mut r = Raw::default();
    for (k, w) in d.wings.iter().enumerate() {
        let turn = |n: Vec3| w.from(n) - w.from(Vec3::ZERO);
        // sepolto in un altro corpo non si vede
        let hid = |p: Vec3| d.wings.iter().enumerate().any(|(j, o)| j != k && o.hollow(o.into(p), 0.3) < 0.0);
        let eaves = w.eaves();
        // sotto la gronda e contro terra è più scuro
        let dim = |p: Vec3| 0.50 + 0.16 * (1.0 - p.y / 1.2).clamp(0.0, 1.0) + 0.14 * ((p.y - eaves + 0.7) / 0.7).clamp(0.0, 1.0);
        for side in 0..4u8 {
            let half = w.wide(side) - 0.02;
            let n = turn(w.off(side, Vec3::Z) - w.off(side, Vec3::ZERO));
            let at = |x: f32, y: f32, z: f32| w.from(w.off(side, vec3(x, y, z)));
            // la parete; quella di una casa crollata, o in parte coperta da un altro corpo, è a pezzi
            let split = fallen || d.wings.len() > 1;
            let (many, tall) = if split { ([6, 4][form], [6, 4][form]) } else { (2, 1) };
            let hip = w.cover == Cover::Hip;
            for i in 0..many {
                let x = [i, i + 1].map(|i| (i as f32 / many as f32 * 2.0 - 1.0) * half);
                for j in 0..tall {
                    let top = |x: f32| if hip { eaves } else { w.top(side, x) };
                    let y = [j, j + 1].map(|j| x.map(|x| -0.6 + (top(x) + 0.6) * j as f32 / tall as f32));
                    let ring = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| at(x[a], y[b][a], -0.02));
                    let mid = ring.iter().sum::<Vec3>() * 0.25;
                    if there(mid) && !hid(mid) {
                        r.flat(&ring, n, paint(w.paint), dim, split);
                    }
                }
            }
            for h in d.holes.iter().filter(|h| (h.wing, h.side) == (k, side)) {
                let (c, e) = (h.at.center(), h.at.half_size());
                let small = e.x < 0.4;
                if !there(at(c.x, c.y, 0.0)) || small && form > 0 {
                    continue;
                }
                let ring = |x: f32, e: Vec2| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| at(x + a * e.x, c.y + b * e.y, 0.05));
                let shut = !h.open && d.shutter.is_some();
                r.flat(&ring(c.x, e + 0.03), n, if shut { d.shutter.unwrap() } else { mat::DARK }, |_| 0.6, false);
                if form == 0 && !shut && matches!(h.cut, Cut::Window | Cut::French) && let Some(m) = d.shutter {
                    // le persiane aperte ai lati
                    for s in [-1.0, 1.0] {
                        r.flat(&ring(c.x + s * e.x * 1.5, vec2(e.x * 0.46, e.y)), n, m, |_| 0.55, false);
                    }
                }
            }
        }
        // il tetto: ogni falda in due strisce, perché la luce la veda appena curva
        let o = w.over();
        let (ox, oz) = (w.half.x + o.x - 0.03, w.half.y + o.y - 0.1);
        let many = if fallen || d.wings.len() > 1 { 6 } else { 1 };
        let up = |x: f32, z: f32| vec3(x, w.roof(vec2(x, z)) + 0.20, z);
        // (da che parte guarda, mezza larghezza in gronda e al colmo, distanza della gronda e del colmo)
        let falls: &[(f32, bool, f32, f32, f32, f32)] = match w.cover {
            Cover::Gable => &[(1.0, false, ox, ox, oz, 0.0), (-1.0, false, ox, ox, oz, 0.0)],
            Cover::Shed => &[(1.0, false, ox, ox, oz, -oz)],
            Cover::Hip => {
                let e = w.half.x - w.half.y;
                &[(1.0, false, ox, e, oz, 0.0), (-1.0, false, ox, e, oz, 0.0), (1.0, true, oz, 0.01, ox, e), (-1.0, true, oz, 0.01, ox, e)]
            }
            Cover::Flat => &[],
        };
        for &(s, across, low, high, foot, top) in falls {
            let at = |u: f32, t: f32| {
                let (x, z) = (u * (low + (high - low) * t), (foot + (top - foot) * t) * s);
                if across { up(z, x) } else { up(x, z) }
            };
            let n = turn((at(0.5, 0.0) - at(-0.5, 0.0)).cross(at(0.0, 1.0) - at(0.0, 0.0)));
            let n = if n.y < 0.0 { -n } else { n }.normalize();
            for i in 0..many {
                let u = [i, i + 1].map(|i| i as f32 / many as f32 * 2.0 - 1.0);
                for t in [[0.0, 0.5], [0.5, 1.0]] {
                    let ring = [at(u[0], t[0]), at(u[1], t[0]), at(u[1], t[1]), at(u[0], t[1])].map(|p| w.from(p));
                    let mid = ring.iter().sum::<Vec3>() * 0.25;
                    if there(mid) && !hid(mid) {
                        r.flat(&ring, n, mat::TILE, |_| 0.58 - 0.16 * t[0], true);
                    }
                }
                // lo spessore della gronda
                let ring = [at(u[0], 0.0), at(u[1], 0.0), at(u[1], 0.0) - Vec3::Y * 0.26, at(u[0], 0.0) - Vec3::Y * 0.26].map(|p| w.from(p));
                if form == 0 && there(ring[0]) && !hid(ring[0]) {
                    r.flat(&ring, turn(if across { Vec3::X } else { Vec3::Z } * s), mat::BEAM, |_| 0.7, false);
                }
            }
        }
        if w.cover == Cover::Flat {
            let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| w.from(vec3(x * w.half.x, w.ridge() - 0.15, z * w.half.y)));
            if there(ring.iter().sum::<Vec3>() * 0.25) {
                r.flat(&ring, Vec3::Y, mat::ASHLAR, |_| 0.5, false);
            }
        }
    }
    for c in d.smoke.iter().filter(|c| there(**c)) {
        for n in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
            let s = Vec3::Y.cross(n) * 0.36;
            let (a, b) = (*c + n * 0.36 - Vec3::Y * 0.5, *c + n * 0.36 + Vec3::Y * 1.6);
            r.flat(&[a - s, a + s, b + s, b - s], n, mat::STONE_B, |_| 0.5, false);
        }
    }
    for (k, side, e) in d.extras.iter().filter(|_| form == 0) {
        let w = &d.wings[*k];
        let at = |x: f32, y: f32, z: f32| w.from(w.off(*side, vec3(x, y, z)));
        let n = at(0.0, 0.0, 1.0) - at(0.0, 0.0, 0.0);
        match *e {
            Extra::Stair { x, down } => {
                let (a, b, c) = (x - down * FLIGHT.3, x + down * FLIGHT.3, x + down * (FLIGHT.3 + FLIGHT.1 as f32 * FLIGHT.2));
                r.flat(&[at(a, -0.5, FLIGHT.0), at(c, -0.5, FLIGHT.0), at(b, 3.0, FLIGHT.0), at(a, 3.0, FLIGHT.0)], n, mat::STONE_B, |_| 0.5, false);
                r.flat(&[at(b, 3.0, 0.0), at(b, 3.0, FLIGHT.0), at(c, 0.0, FLIGHT.0), at(c, 0.0, 0.0)], Vec3::Y, mat::CONCRETE, |_| 0.45, false);
                r.flat(&[at(a, 3.0, 0.0), at(a, 3.0, FLIGHT.0), at(b, 3.0, FLIGHT.0), at(b, 3.0, 0.0)], Vec3::Y, mat::CONCRETE, |_| 0.45, false);
            }
            Extra::Balcony { x, y, half } => {
                r.flat(&[at(x - half, y - 0.25, BALCONY), at(x + half, y - 0.25, BALCONY), at(x + half, y, BALCONY), at(x - half, y, BALCONY)], n, mat::CONCRETE, |_| 0.5, false);
                r.flat(&[at(x - half, y, 0.0), at(x + half, y, 0.0), at(x + half, y, BALCONY), at(x - half, y, BALCONY)], Vec3::Y, mat::CONCRETE, |_| 0.5, false);
            }
            Extra::Ivy { x, half, y } => r.flat(&[at(x - half * 0.8, 0.0, 0.12), at(x + half * 0.8, 0.0, 0.12), at(x + half * 0.5, y * 0.85, 0.12), at(x - half * 0.6, y * 0.8, 0.12)], n, mat::LEAF, |_| 0.55, false),
            _ => {}
        }
    }
    r
}

/// Un albero: il tronco, e una chioma che ha la sagoma di quella vera. Si divide la chioma in fasce e in spicchi, e ognuno
/// arriva fin dove arrivano le foglie; da vicino in più qualche ciuffo che rompe il bordo.
fn tree(near: &Raw, kind: Kind, seed: u32) -> Option<[Raw; 2]> {
    let id = |i: usize| (near.col[i][0] * 255.0).round() as u8;
    let leaf = |m: u8| (mat::LEAF..=mat::LEAF_C).contains(&m);
    let leaves: Vec<usize> = (0..near.pos.len()).filter(|i| leaf(id(*i))).collect();
    if leaves.len() < 40 {
        return None;
    }
    let (lo, hi) = leaves.iter().fold((f32::MAX, f32::MIN), |(a, b), i| (a.min(near.pos[*i].y), b.max(near.pos[*i].y)));
    let foot = near.bounds().0.y;
    let most = |m: &[u8]| m.iter().copied().max_by_key(|m| leaves.iter().filter(|i| id(**i) == *m).count()).unwrap();
    let main = most(&[mat::LEAF, mat::LEAF_B, mat::LEAF_C]);
    let slim = matches!(kind, Kind::Cypress | Kind::Poplar | Kind::Fir);
    Some([0, 1].map(|form| {
        let sides = if slim { [6, 5][form] } else { [9, 6][form] };
        let rows = if slim { [5, 3][form] } else { [4, 2][form] };
        let h = |a: usize, b: usize, s: u32| hash3(IVec3::new(a as i32, b as i32, form as i32), seed + s);
        let mut r = Raw::default();
        let mut mids = vec![];
        let mut rings: Vec<Vec<Vec3>> = vec![];
        for j in 0..rows {
            let y = |k: f32| lo + (hi - lo) * k;
            let (a, b) = (y(j as f32 / rows as f32), y((j + 1) as f32 / rows as f32));
            let here: Vec<Vec3> = leaves.iter().map(|i| near.pos[*i]).filter(|p| (a - 0.2..b + 0.2).contains(&p.y)).collect();
            let mid = here.iter().sum::<Vec3>() / here.len().max(1) as f32;
            // il raggio di ogni spicchio: dove arriva la parte più fuori delle foglie
            let ring = (0..sides).map(|k| {
                let to = (k as f32 + 0.5 * (j % 2) as f32) / sides as f32 * TAU;
                let d = Vec2::from_angle(to);
                let mut far: Vec<f32> = here.iter().map(|p| (p.xz() - mid.xz(), p)).filter(|(q, _)| q.normalize_or_zero().dot(d) > 0.72).map(|(q, _)| q.length()).collect();
                far.sort_by(f32::total_cmp);
                let out = far.get(far.len() * 9 / 10).copied().unwrap_or(0.3) * (0.92 + 0.22 * h(j, k, 1));
                vec3(mid.x + d.x * out, mid.y + (b - a) * 0.30 * (h(j, k, 2) - 0.5), mid.z + d.y * out)
            });
            rings.push(ring.collect());
            mids.push(mid);
        }
        let heart = (lo + hi) * 0.5;
        // scura sotto e in dentro, chiara in cima
        let shade = |p: Vec3, k: f32| 0.70 - 0.38 * ((p.y - lo) / (hi - lo)).clamp(0.0, 1.0) + 0.16 * (k - 0.5);
        let core = |p: Vec3| vec3(mids[0].x, heart + (p.y - heart) * if slim { 0.95 } else { 0.35 }, mids[0].z);
        let dress = [main, if main == mat::LEAF { mat::LEAF_B } else { mat::LEAF }, LEAFY];
        let top = r.dot(vec3(mids[rows - 1].x, hi + 0.1, mids[rows - 1].z), Vec3::Y, dress, 0.34);
        let low = r.dot(vec3(mids[0].x, lo + (mids[0].y - lo) * if slim { 0.0 } else { 0.7 }, mids[0].z), -Vec3::Y, dress, 0.95);
        let at: Vec<Vec<u32>> = rings
            .iter()
            .enumerate()
            .map(|(j, ring)| ring.iter().enumerate().map(|(k, p)| r.dot(*p, (*p - core(*p)).normalize_or(Vec3::Y), dress, shade(*p, h(j, k, 3)))).collect())
            .collect();
        for k in 0..sides {
            let n = (k + 1) % sides;
            r.idx.extend([low, at[0][k], at[0][n], top, at[rows - 1][n], at[rows - 1][k]]);
            for j in 1..rows {
                // le file sono sfalsate di mezzo spicchio, una sì e una no
                let (a, b, c, d) = (at[j - 1][k], at[j - 1][n], at[j][k], at[j][n]);
                if j % 2 == 1 { r.idx.extend([a, c, b, b, c, d]) } else { r.idx.extend([a, c, d, a, d, b]) }
            }
        }
        if form == 0 {
            for (j, ring) in rings.iter().enumerate() {
                for (k, p) in ring.iter().enumerate() {
                    let n = (*p - core(*p)).normalize_or(Vec3::Y);
                    let side = n.cross(Vec3::Y).normalize_or(Vec3::X);
                    let wide = p.xz().distance(mids[j].xz()) * 0.34 + 0.08;
                    let q = *p - n * 0.15 + side * wide * (h(j, k, 4) - 0.5) * 2.0;
                    let up = Vec3::Y * wide * if slim { 0.5 + 1.4 * h(j, k, 5) } else { 0.5 * (h(j, k, 5) - 0.35) };
                    let v = [q - side * wide * 0.6, q + side * wide * 0.6, q + n * wide * 0.8 + up].map(|p| r.dot(p, n, dress, shade(p, h(j, k, 6)) - 0.05));
                    r.idx.extend([v[0], v[1], v[2], v[0], v[2], v[1]]);
                }
            }
        }
        // il tronco: largo com'è in basso, fin dentro la chioma
        let wood: Vec<usize> = (0..near.pos.len()).filter(|i| !leaf(id(*i))).collect();
        let base: Vec<Vec3> = wood.iter().map(|i| near.pos[*i]).filter(|p| p.y < foot + 0.9 + (lo - foot).max(0.0) * 0.4).collect();
        if let Some(first) = wood.first()
            && !base.is_empty()
        {
            let c = base.iter().sum::<Vec3>() / base.len() as f32;
            let wide = base.iter().map(|p| p.xz().distance(c.xz())).sum::<f32>() / base.len() as f32;
            let end = vec3(mids[0].x, lo + (mids[0].y - lo) * 1.1 + 0.2, mids[0].z);
            let m = [id(*first), 0, 0];
            let n = 4 - form;
            let v: Vec<[u32; 2]> = (0..n)
                .map(|k| {
                    let d = Vec2::from_angle(k as f32 / n as f32 * TAU);
                    let d = vec3(d.x, 0.0, d.y);
                    [r.dot(vec3(c.x, foot - 0.3, c.z) + d * wide * 1.25, d, m, 0.7), r.dot(end + d * wide * 0.7, d, m, 0.85)]
                })
                .collect();
            for k in 0..n {
                let (a, b) = (v[k], v[(k + 1) % n]);
                r.idx.extend([a[0], a[1], b[0], b[0], a[1], b[1]]);
            }
        }
        // ogni faccia guarda in fuori, come i suoi vertici; i ciuffi hanno già tutte e due
        for t in r.idx.as_chunks_mut::<3>().0 {
            let [a, b, c] = t.map(|i| r.pos[i as usize]);
            let n: Vec3 = t.iter().map(|i| r.nor[*i as usize]).sum();
            let tuft = r.nor[t[0] as usize] == r.nor[t[1] as usize];
            if !tuft && (b - a).cross(c - a).dot(n) < 0.0 {
                t.swap(1, 2);
            }
        }
        r
    }))
}

fn radius(b: &Body) -> f32 {
    b.grid.dims.as_vec3().length() * b.grid.size * 0.5
}
/// Il riquadro in cui cade un punto.
fn tile(p: Vec3) -> usize {
    let at = |v: f32| (((v + HALF) / SIDE).max(0.0) as usize).min(ROW - 1);
    at(p.x) + at(p.z) * ROW
}
/// Quanto dista in piano il bordo di un riquadro; zero per chi ci sta sopra.
pub fn gap(k: usize, eye: Vec2) -> f32 {
    ((corner(k) + SIDE * 0.5 - eye).abs() - SIDE * 0.5).max(Vec2::ZERO).length()
}
fn corner(k: usize) -> Vec2 {
    vec2((k % ROW) as f32, (k / ROW) as f32) * SIDE - HALF
}

/// Le strutture di un riquadro: chi c'è adesso, in un numero solo.
type Sign = Vec<u64>;
fn signs(sim: &Sim) -> Sign {
    let mut out = vec![0; ROW * ROW];
    for b in sim.props.iter().map(|p| &p.body).filter(|b| b.grid.twin().is_some()) {
        out[tile(b.pose.translation)] ^= (b.id as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    out
}

/// Ciò che si prepara insieme alla zona.
#[derive(Default)]
pub struct Afar {
    /// Ogni stampo, ridotto.
    casts: Arc<HashMap<usize, Arc<[Raw; 2]>>>,
    tiles: Vec<[Option<Mesh>; 2]>,
    signs: Sign,
    /// Uno scorticato e una pulce, in una maglia sola.
    herd: [Option<Mesh>; 2],
}
impl Afar {
    pub fn bake(sim: &Sim) -> Afar {
        if sim.soil.flat() || sim.fence.is_some() {
            return Afar::default();
        }
        let begun = std::time::Instant::now();
        let mut once: HashMap<usize, &Body> = HashMap::new();
        for b in sim.props.iter().map(|p| &p.body).filter(|b| radius(b) > SMALL) {
            if let Some(t) = b.grid.twin() {
                once.entry(t).or_insert(b);
            }
        }
        let once: Vec<_> = once.into_iter().collect();
        // quelle comuni a ogni zona le ha già fuse la dispensa del menu
        let mut casts: HashMap<_, _> = {
            let old = CASTS.lock().unwrap();
            once.iter().filter_map(|(t, _)| Some((*t, old.as_ref()?.get(t)?.clone()))).collect()
        };
        let once: Vec<_> = once.into_iter().filter(|(t, _)| !casts.contains_key(t)).collect();
        casts.extend(spread(&once, |(t, b)| Raw::body(b).map(|r| (*t, Arc::new(r)))).into_iter().flatten());
        let mut per = vec![vec![]; ROW * ROW];
        sim.props.iter().map(|p| &p.body).for_each(|b| per[tile(b.pose.translation)].push(b));
        let list: Vec<usize> = (0..ROW * ROW).collect();
        let tiles = spread(&list, |k| [0, 1].map(|form| fuse(sim, &casts, &per[*k], *k, form)));
        if std::env::args().any(|a| a == "--conta") {
            let size = |k: usize| tiles.iter().filter_map(|t| t[k].as_ref()?.indices()).map(|i| i.len() / 3).sum::<usize>();
            println!("LONTANO: triangoli in tutta la mappa {} e {}, pronto in {:?}", size(0), size(1), begun.elapsed());
        }
        Afar { casts: Arc::new(casts), tiles, signs: signs(sim), herd: [beast(true, sim), beast(false, sim)] }
    }
}
/// Le forme lontane degli stampi che valgono in ogni zona.
static CASTS: Mutex<Option<HashMap<usize, Arc<[Raw; 2]>>>> = Mutex::new(None);
/// Le prepara. Gli stampi devono restare vivi per sempre: li riconosce il loro indirizzo.
pub fn early(all: &[Body]) {
    let big: Vec<_> = all.iter().filter(|b| radius(b) > SMALL).filter_map(|b| Some((b.grid.twin()?, b))).collect();
    let made = spread(&big, |(t, b)| Raw::body(b).map(|r| (*t, Arc::new(r))));
    CASTS.lock().unwrap().get_or_insert_default().extend(made.into_iter().flatten());
}
/// Un nemico in piedi, tutto d'un pezzo e semplice.
fn beast(big: bool, sim: &Sim) -> Option<Mesh> {
    let mut w = Sim::new(1);
    w.clear();
    // da così lontano uno vale l'altro: basta che sia uno di quelli della zona
    w.breeds = sim.breeds.clone();
    if big {
        w.spawn_flayed(Vec3::ZERO, 0.0, Mode::Dummy);
    } else {
        w.spawn_flea(Vec3::ZERO, 0.0, Mode::Dummy);
    }
    let up = Vec3::Y * w.soil.at(Vec3::ZERO);
    let mut b = Buf::default();
    for body in w.beasts() {
        let Some(full) = mesh::build(&body.grid, false) else { continue };
        if let Some(r) = Raw::of(&full) {
            r.coarse(Vec3::splat(0.07), Vec3::splat(if big { 0.24 } else { 0.17 })).add(&mut b, body);
        }
    }
    b.pos.iter_mut().for_each(|p| *p = (Vec3::from(*p) - up).to_array());
    b.mesh().map(mesh::pressed)
}
/// Lo stesso lavoro su ogni voce, diviso fra i processori; l'ordine resta.
fn spread<T: Sync, R: Send>(list: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let work = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let run = || {
            let mut mine = vec![];
            while let Some((k, t)) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|k| Some((k, list.get(k)?))) {
                mine.push((k, f(t)));
            }
            mine
        };
        let jobs: Vec<_> = (0..work).map(|_| s.spawn(run)).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    out.sort_by_key(|r| r.0);
    out.into_iter().map(|r| r.1).collect()
}

/// Un riquadro intero in una maglia sola.
fn fuse(sim: &Sim, casts: &HashMap<usize, Arc<[Raw; 2]>>, bodies: &[&Body], k: usize, form: usize) -> Option<Mesh> {
    let mut b = Buf::default();
    land(&mut b, sim, corner(k), FORMS[form].1);
    for body in bodies {
        if let Some(r) = body.grid.twin().and_then(|t| casts.get(&t)) {
            r[form].add(&mut b, body);
        }
    }
    b.mesh().map(mesh::pressed)
}
/// Il campo alto che copre il terreno attorno a un punto: di che materia è, e quanto è alto.
pub fn crop(sim: &Sim, at: Vec2) -> Option<(u8, f32)> {
    let p = ((at + HALF) / GRAIN).as_ivec2();
    if p.min_element() < 0 || p.max_element() >= PATCHES as i32 || sim.meadow.cells.is_empty() {
        return None;
    }
    let c = sim.meadow.cells[p.x as usize + p.y as usize * PATCHES];
    if c & (CUT | BURNT) != 0 {
        return None;
    }
    let crop = Crop::of(c);
    let m = match crop {
        Crop::Wheat => mat::WHEAT,
        Crop::Dead => mat::HAY,
        Crop::Sun => mat::PETAL,
        Crop::Corn | Crop::Reed => mat::STALK,
        _ => return None,
    };
    Some((m, crop.tall() * 0.7))
}
/// I filari delle viti: siepi basse e strette lungo ogni fila, dove le mette `tile` in meadow.rs.
fn vines(b: &mut Buf, sim: &Sim, from: Vec2, step: f32) {
    if sim.meadow.cells.is_empty() {
        return;
    }
    let rows = Crop::Vine.rows();
    let long = step * 0.5;
    let n = (SIDE / long) as i32;
    let across = (SIDE / rows * 1.5) as i32;
    let is = |at: Vec2| {
        let p = ((at + HALF) / GRAIN).as_ivec2();
        (p.min_element() >= 0 && p.max_element() < PATCHES as i32).then(|| p.x as usize + p.y as usize * PATCHES).filter(|k| {
            let c = sim.meadow.cells[*k];
            Crop::of(c) == Crop::Vine && c & (CUT | BURNT | crate::sim::meadow::FLAT) == 0
        })
    };
    // il verso delle file del campo, preso dalla prima casella che si trova
    let mut runs: Vec<u8> = (0..64).filter_map(|k| is(from + vec2((k % 8) as f32 + 0.5, (k / 8) as f32 + 0.5) * SIDE / 8.0)).map(|k| sim.soil.paint[k][1]).collect();
    runs.sort_unstable();
    runs.dedup();
    for run in runs {
        let d = Vec2::from_angle(run as f32 / 256.0 * std::f32::consts::PI);
        let side = d.perp();
        let mid = from + SIDE * 0.5;
        let (first, along) = ((mid.dot(side) / rows).floor(), (mid.dot(d) / long).floor());
        for j in -across..=across {
            let s = (first + j as f32 + 0.5) * rows;
            for i in -n..=n {
                let t = (along + i as f32 + 0.5) * long;
                let at = side * s + d * t;
                if (at - from).min_element() < 0.0 || (at - from).max_element() >= SIDE || is(at).is_none_or(|k| sim.soil.paint[k][1] != run) {
                    continue;
                }
                let h = |k: u32| hash3(IVec3::new((at.x * 4.0) as i32, (at.y * 4.0) as i32, 9), k);
                if h(1) < 0.10 {
                    continue;
                }
                let end = [-0.52, 0.52].map(|e| sim.soil.on(vec3(at.x + d.x * long * e, 0.0, at.y + d.y * long * e)));
                let side = vec3(side.x, 0.0, side.y);
                let first = b.pos.len() as u32;
                for (e, p) in end.iter().enumerate() {
                    let top = 1.35 + 0.45 * h(2 + e as u32);
                    let m = [mat::LEAF, mat::LEAF_B, LEAFY];
                    b.vertex(*p + side * 0.34 + Vec3::Y * 0.55, (side + Vec3::Y * 0.4).normalize(), m, [0.4 * h(5), 0.0], 0.72, 0.0);
                    b.vertex(*p + Vec3::Y * top, Vec3::Y, m, [0.4 * h(5), 0.0], 0.42, 0.0);
                    b.vertex(*p - side * 0.34 + Vec3::Y * 0.55, (Vec3::Y * 0.4 - side).normalize(), m, [0.4 * h(5), 0.0], 0.72, 0.0);
                }
                b.idx.extend([0, 1, 4, 0, 4, 3, 1, 2, 5, 1, 5, 4].map(|i| first + i));
                b.idx.extend([0, 4, 1, 0, 3, 4, 1, 5, 2, 1, 4, 5].map(|i| first + i));
            }
        }
    }
}
fn land(b: &mut Buf, sim: &Sim, from: Vec2, step: f32) {
    let n = (SIDE / step) as usize;
    let soil: &Soil = &sim.soil;
    let normal = |p: Vec3| {
        let d = |a: Vec3| (soil.at(p + a * step * 0.5) - soil.at(p - a * step * 0.5)) / step;
        vec3(d(Vec3::X), 0.0, d(Vec3::Z))
    };
    let spot = |i: usize, j: usize| {
        let p = soil.on(vec3(from.x + i as f32 * step, 0.0, from.y + j as f32 * step));
        (p, normal(p))
    };
    let spots: Vec<_> = (0..(n + 1) * (n + 1)).map(|k| spot(k % (n + 1), k / (n + 1))).collect();
    let put = |b: &mut Buf, (p, slope): (Vec3, Vec3), m: Option<(u8, f32)>| {
        let wall = ((slope.length() - 0.75) / 0.9).clamp(0.0, 1.0);
        let up = (Vec3::Y - slope).normalize();
        match m {
            Some((m, h)) => {
                // tra i girasoli si vede il verde delle foglie: tutto petali sarebbe una lastra arancione
                let leaves = if m == mat::PETAL { 0.48 } else { 0.0 };
                b.vertex(p + Vec3::Y * h, up, [m, if leaves > 0.0 { mat::STALK } else { m }, 0], [leaves, 0.0], 0.62, 0.0);
                // il grano è anche il segno del vento (vedi `put` in meadow.rs): senza questo zero volerebbe via
                b.torn.last_mut().unwrap()[1] = 0.0;
            }
            None => b.vertex(p, up, [GROUND, ROCK, 0], [wall, 0.0], 0.5, 0.0),
        }
    };
    // che campo c'è in un punto: si guarda nel tondo attorno. Chi sta in fila lascia vuoti, e in mezzo al suo campo ne
    // copre meno di metà: basta un quinto. Le viti sono così rade che da lontano resta la terra (vedi `crop`)
    let field = |at: Vec2| {
        let mut all: Vec<((u8, f32), u32)> = vec![];
        for k in 0..24 {
            let o = Vec2::from_angle(k as f32 * 2.4) * 0.45 * (k as f32).sqrt();
            let Some(m) = crop(sim, at + o) else { continue };
            match all.iter_mut().find(|a| a.0.0 == m.0) {
                Some(a) => a.1 += 1,
                None => all.push((m, 1)),
            }
        }
        all.into_iter().max_by_key(|a| a.1).filter(|a| a.1 >= if a.0.0 == mat::PETAL || a.0.0 == mat::STALK { 5 } else { 12 }).map(|a| a.0)
    };
    let fields: Vec<_> = spots.iter().map(|s| field(s.0.xz())).collect();
    for k in 0..n * n {
        let (i, j) = (k % n, k / n);
        // il bordo passa dove il campo finisce davvero e taglia la casella di traverso: a caselle intere verrebbe a scaletta
        let ring = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)].map(|c| c.0 + c.1 * (n + 1));
        for (q, m) in ring.iter().enumerate().filter_map(|(q, r)| Some((q, fields[*r]?))) {
            if ring[..q].iter().any(|r| fields[*r].is_some_and(|f| f.0 == m.0)) {
                continue;
            }
            let is = |f: Option<(u8, f32)>| f.is_some_and(|f| f.0 == m.0);
            // i punti in giro, e quali stanno sul bordo
            let mut line: Vec<((Vec3, Vec3), bool)> = vec![];
            for q in 0..4 {
                let (a, c) = (ring[q], ring[(q + 1) % 4]);
                if is(fields[a]) {
                    line.push((spots[a], false));
                }
                if is(fields[a]) != is(fields[c]) {
                    let (mut yes, mut no) = if is(fields[a]) { (spots[a].0.xz(), spots[c].0.xz()) } else { (spots[c].0.xz(), spots[a].0.xz()) };
                    for _ in 0..5 {
                        let mid = (yes + no) * 0.5;
                        if is(field(mid)) { yes = mid } else { no = mid }
                    }
                    let p = soil.on(vec3(yes.x, 0.0, yes.y));
                    line.push(((p, normal(p)), true));
                }
            }
            let first = b.pos.len() as u32;
            line.iter().for_each(|l| put(b, l.0, Some(m)));
            b.idx.extend((2..line.len() as u32).flat_map(|q| [first, first + q - 1, first + q]));
            // dove il campo finisce serve il fianco, o sotto le spighe si vedrebbe il cielo
            for q in 0..line.len() {
                let (a, c) = (line[q], line[(q + 1) % line.len()]);
                if !(a.1 && c.1) {
                    continue;
                }
                let first = b.pos.len() as u32;
                for (p, s) in [a.0, c.0] {
                    put(b, (p, s), Some(m));
                    put(b, (p - Vec3::Y * (m.1 + 0.4), s), Some(m));
                }
                b.idx.extend([0, 1, 3, 0, 3, 2].map(|i| first + i));
            }
        }
        // sotto il campo la terra c'è lo stesso: il riquadro accanto può avere caselle di un'altra misura
        let first = b.pos.len() as u32;
        ring.iter().for_each(|r| put(b, spots[*r], None));
        b.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    vines(b, sim, from, step);
    // un orlo che scende: chiude le fessure col terreno vero
    let edge = |b: &mut Buf, line: Vec<usize>| {
        let first = b.pos.len() as u32;
        for k in &line {
            let (p, s) = spots[*k];
            put(b, (p, s), None);
            put(b, (p - Vec3::Y * 3.0, s), None);
        }
        for k in 0..line.len() as u32 - 1 {
            let a = first + k * 2;
            b.idx.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    };
    let w = n + 1;
    edge(b, (0..w).collect());
    edge(b, (0..w).rev().map(|k| k + n * w).collect());
    edge(b, (0..w).rev().map(|k| k * w).collect());
    edge(b, (0..w).map(|k| k * w + n).collect());
}

/// Quali riquadri sono veri adesso.
#[derive(Resource, Default)]
pub struct Split {
    near: Vec<bool>,
}
impl Split {
    /// Qui le cose si disegnano una per una?
    pub fn real(&self, p: Vec3) -> bool {
        self.near.is_empty() || self.near[tile(p)]
    }
}
#[derive(Component)]
pub struct Far;
#[derive(Default)]
pub struct Shown {
    epoch: Option<u32>,
    age: u32,
    tiles: Vec<Entity>,
    /// Le due forme di ogni riquadro, e se ora c'è la più semplice.
    forms: Vec<([Handle<Mesh>; 2], bool)>,
}

pub fn update(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mut split: ResMut<Split>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Far>>,
    mut seen: Query<&mut Visibility, With<Far>>,
    mut shown: Local<Shown>,
    mut lawn: ResMut<super::meadow::Lawn>,
) {
    if shown.epoch != Some(view.epoch) {
        old.iter().for_each(|e| cmd.entity(e).despawn());
        let tiles = std::mem::take(&mut view.afar.tiles);
        split.near = vec![false; tiles.len()];
        if !view.sim.meadow.cells.is_empty() {
            lawn.wipe();
        }
        *shown = Shown { epoch: Some(view.epoch), age: view.sim.props.age, ..default() };
        for t in tiles {
            let t = t.map(|m| m.map_or(default(), |m| meshes.add(m)));
            let look = (Mesh3d(t[1].clone()), MeshMaterial3d(mats.5.clone()));
            let e = cmd.spawn((Far, style::Bare, NotShadowCaster, NotShadowReceiver, Visibility::Hidden, look)).id();
            shown.tiles.push(e);
            shown.forms.push((t, true));
        }
    }
    if shown.tiles.is_empty() {
        return;
    }
    let eye = look.eye().xz();
    for k in 0..shown.tiles.len() {
        let d = gap(k, eye);
        // quello vero prende il posto del finto solo quando i suoi campi sono cresciuti
        let near = if split.near[k] { d < NEAR.1 } else { d < NEAR.0 && (d <= 0.0 && look.eye().y < view.sim.soil.at(look.eye()) + 12.0 || lawn.ready(k)) };
        if split.near[k] != near {
            split.near[k] = near;
        }
        let (e, plain) = (shown.tiles[k], d > PLAIN);
        if shown.forms[k].1 != plain {
            shown.forms[k].1 = plain;
            cmd.entity(e).insert(Mesh3d(shown.forms[k].0[plain as usize].clone()));
        }
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(if near { Visibility::Hidden } else { Visibility::Visible });
        }
    }
    // qualcosa è crollato laggiù, o sta per tornare finto un riquadro dove si è combattuto
    if shown.age != view.sim.props.age {
        let view = &mut *view;
        let now = signs(&view.sim);
        let old = &mut view.afar.signs;
        let far = |k: &usize| !split.near[*k];
        let Some(k) = (0..now.len()).filter(|k| now[*k] != old[*k]).find(far) else {
            // i vicini cambiati si rifanno quando ci si allontana
            if now == *old {
                shown.age = view.sim.props.age;
            }
            return;
        };
        old[k] = now[k];
        let sim = &view.sim;
        let bodies: Vec<_> = sim.props.iter().map(|p| &p.body).filter(|b| tile(b.pose.translation) == k).collect();
        let t = [0, 1].map(|form| fuse(sim, &view.afar.casts, &bodies, k, form).map_or(default(), |m| meshes.add(m)));
        cmd.entity(shown.tiles[k]).insert(Mesh3d(t[shown.forms[k].1 as usize].clone()));
        shown.forms[k].0 = t;
    }
}

/// Oltre questi metri un gruppo in marcia non si distingue più.
const HERD: f32 = 420.0;
#[derive(Component)]
pub struct Herd;
#[derive(Default)]
pub struct Drove {
    epoch: Option<u32>,
    looks: [Handle<Mesh>; 2],
    /// Scorticati e pulci già in scena; quelli che avanzano aspettano nascosti.
    all: [Vec<Entity>; 2],
}
/// Le pattuglie e le guardie che la simulazione non ha ancora creato si vedono lo stesso: ferme o in marcia dove stanno
/// davvero, disposte come compariranno. Quando ci si avvicina, o ci si spara, prendono corpo nello stesso punto.
pub fn herd(
    mut cmd: Commands,
    mut view: ResMut<View>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Herd>>,
    mut tr: Query<(&mut Transform, &mut Visibility), With<Herd>>,
    mut drove: Local<Drove>,
) {
    if drove.epoch != Some(view.epoch) {
        old.iter().for_each(|e| cmd.entity(e).despawn());
        let looks = std::mem::take(&mut view.afar.herd).map(|m| m.map_or(default(), |m| meshes.add(m)));
        *drove = Drove { epoch: Some(view.epoch), looks, ..default() };
        return;
    }
    let sim = &view.sim;
    let Some(s) = &sim.shift else { return };
    let eye = look.eye();
    let mut spots: [Vec<Transform>; 2] = default();
    let mut put = |big: bool, at: Vec2, to: Vec2, i: usize, walks: bool| {
        let d = to - at;
        let p = sim.soil.on(vec3(at.x, 0.0, at.y));
        let t = sim.time * 7.0 + i as f32 * 2.1;
        let (hop, roll) = if walks { (t.sin().abs() * 0.10, (t * 0.5).sin() * 0.10) } else { (0.0, 0.0) };
        let turn = Quat::from_rotation_y((-d.x).atan2(-d.y)) * Quat::from_rotation_z(roll);
        spots[!big as usize].push(Transform::from_translation(p + Vec3::Y * hop).with_rotation(turn));
    };
    for (at, to, (big, small)) in s.distant() {
        // troppo vicina si vedrebbe che è una sagoma: capita solo a chi le corre incontro mentre non può prendere corpo
        if !(40.0..HERD).contains(&at.distance(eye.xz())) {
            continue;
        }
        for i in 0..big + small {
            // la stessa spirale di `berth`
            let p = at + Vec2::from_angle(i as f32 * 2.4) * 1.15 * (i as f32).sqrt();
            put(i < big, p, to.unwrap_or(eye.xz()), i, to.is_some());
        }
    }
    for (p, big) in sim.coming() {
        put(big, p.xz(), eye.xz(), 0, false);
    }
    let Drove { looks, all, .. } = &mut *drove;
    for ((look, all), spots) in looks.iter().zip(all).zip(&spots) {
        for (k, t) in spots.iter().enumerate() {
            match all.get(k).map(|e| tr.get_mut(*e)) {
                Some(Ok((mut q, mut v))) => {
                    *q = *t;
                    v.set_if_neq(Visibility::Visible);
                }
                Some(Err(_)) => {}
                None => {
                    let skin = (Mesh3d(look.clone()), MeshMaterial3d(mats.0.clone()), MeshTag::new(1));
                    all.push(cmd.spawn((Herd, style::Bare, NotShadowCaster, NotShadowReceiver, skin, *t)).id());
                }
            }
        }
        for e in &all[spots.len().min(all.len())..] {
            if let Ok((_, mut v)) = tr.get_mut(*e) {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Una faccia, un materiale: mischiarne due riempie di righe colorate le strutture lontane.
#[test]
fn da_lontano_ogni_faccia_ha_un_materiale_solo() {
    let mut w = Sim::new(1);
    w.clear();
    w.spawn_flayed(Vec3::ZERO, 0.0, Mode::Dummy);
    let mut mixed = 0;
    for body in w.beasts() {
        let Some(r) = mesh::build(&body.grid, false).and_then(|m| Raw::of(&m)) else { continue };
        let r = r.coarse(Vec3::ZERO, Vec3::splat(0.24));
        let id = |i: u32| r.col[i as usize][..3].to_vec();
        mixed += r.idx.as_chunks::<3>().0.iter().filter(|t| id(t[0]) != id(t[1]) || id(t[1]) != id(t[2])).count();
    }
    assert_eq!(mixed, 0);
}

/// Quanto pesa ogni stampo da lontano, e quanti ce ne sono.
#[test]
#[ignore]
fn pesi_lontani() {
    use crate::sim::{scape::Biome, shift::Zone};
    for biome in Biome::ALL {
        let w = Sim::shift(Zone::of(5, biome), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
        let mut all: HashMap<usize, (usize, &Body)> = HashMap::new();
        for b in w.props.iter().map(|p| &p.body).filter(|b| radius(b) > SMALL) {
            if let Some(t) = b.grid.twin() {
                all.entry(t).or_insert((0, b)).0 += 1;
            }
        }
        let mut kinds: std::collections::BTreeMap<String, [usize; 8]> = default();
        for (n, b) in all.values() {
            let name = super::dress::suited(&b.grid).map_or("nuda".into(), |k| format!("{:?}", k.0));
            let e = kinds.entry(name).or_default();
            let c = Raw::body(b).map_or([0; 2], |r| r.map(|r| r.idx.len() / 3));
            let v = [3, 4, 5].map(|l| super::dress::plain(&b.grid, l).map_or(0, |m| m.iter().map(super::real::weight).sum()));
            for (k, v) in [*n, n * c[0], n * c[1], n * v[0], n * v[1], n * v[2]].into_iter().enumerate() {
                e[k] += v;
            }
        }
        println!("{biome:?}: nome [quanti, vicino, lontano, veste 3, 4, 5]");
        kinds.iter().for_each(|(k, v)| println!("  {k}: {:?} per uno {:?}", &v[..6], [1, 2, 3, 4, 5].map(|i| v[i] / v[0].max(1))));
    }
}
