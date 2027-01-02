//! Come ci si orienta dentro e sopra la creatura: la griglia si muove con lei, e ogni colonna ha più pavimenti.
//!
//! È la stessa idea di `path.rs`: dalla preda si allarga un'onda, e chi insegue scende lungo i numeri. L'onda gira su un
//! altro processore e si legge dopo un numero fisso di passi. Una galleria scavata dai giocatori diventa una strada.
use super::hulk::{SIZE, STEP, Volume};
use super::path::post;
use bevy::math::{IVec2, Vec2, Vec3, ivec3, vec2, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

/// Lato di una colonna, in metri, e pavimenti che può avere uno sopra l'altro.
const CELL: f32 = 1.0;
const FLOORS: usize = 6;
/// Spazio libero che serve sopra la testa, gradino che si sale, salto che si fa volentieri in giù.
const CLEAR: f32 = 2.0;
const RISE: f32 = 1.05;
const DROP: f32 = 7.0;
/// Passi tra quando un'onda parte e quando si legge.
const WAIT: u32 = 24;
const FAR: f32 = 400.0;
/// Quanto lontano punta chi segue la strada.
const AHEAD: f32 = 7.0;
/// Entro quanti metri chi è fuori strada cerca un pavimento.
const LOST: i32 = 7;
const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
const NONE: i16 = i16::MIN;

/// Un pavimento: la quota in trentaduesimi di metro, e quanto spazio ha sopra in quarti.
#[derive(Clone, Copy, PartialEq)]
struct Floor(i16, u8);
impl Floor {
    fn y(self) -> f32 {
        self.0 as f32 / 32.0
    }
    fn top(self) -> f32 {
        self.y() + self.1 as f32 * 0.25
    }
}
#[derive(Clone)]
pub struct Map {
    lo: Vec2,
    dims: IVec2,
    floors: Vec<[Floor; FLOORS]>,
    /// Quante pareti ha accanto ogni pavimento, sulle otto colonne attorno.
    tight: Vec<[u8; FLOORS]>,
}
impl Map {
    pub fn read(v: &Volume) -> Map {
        let dims = vec2(v.dims.x as f32, v.dims.z as f32) * super::hulk::SIDE as f32 * STEP / CELL;
        let dims = dims.as_ivec2();
        let mut m = Map { lo: vec2(v.lo.x, v.lo.z), dims, floors: vec![], tight: vec![] };
        m.floors = (0..dims.x * dims.y).map(|i| m.column(v, i as usize)).collect();
        m.tight = (0..m.floors.len()).map(|i| m.walls(i)).collect();
        m
    }
    fn mid(&self, i: usize) -> Vec2 {
        self.lo + (vec2((i as i32 % self.dims.x) as f32, (i as i32 / self.dims.x) as f32) + 0.5) * CELL
    }
    /// I pavimenti di una colonna, dal basso.
    fn column(&self, v: &Volume, i: usize) -> [Floor; FLOORS] {
        let mut out = [Floor(NONE, 0); FLOORS];
        let q = self.mid(i);
        let c = ((vec3(q.x, 0.0, q.y) - v.lo.with_y(0.0)) / STEP).round().as_ivec3();
        let (mut n, mut last, mut open) = (0, v.node(ivec3(c.x, 0, c.z)).0, None::<Floor>);
        let top = v.dims.y * super::hulk::SIDE;
        for y in 1..top {
            let d = v.node(ivec3(c.x, y, c.z)).0;
            if last < 0 && d >= 0 {
                let t = last as f32 / (last as f32 - d as f32);
                let at = v.lo.y + (y as f32 - 1.0 + t) * STEP;
                open = Some(Floor((at * 32.0) as i16, 0));
            } else if last >= 0 && d < 0 || y == top - 1 {
                if let Some(f) = open.take() {
                    let high = v.lo.y + y as f32 * STEP - f.y();
                    if high >= CLEAR && n < FLOORS {
                        out[n] = Floor(f.0, (high * 4.0).min(255.0) as u8);
                        n += 1;
                    }
                }
            }
            last = d;
        }
        out
    }
    fn walls(&self, i: usize) -> [u8; FLOORS] {
        std::array::from_fn(|k| {
            let n = i * FLOORS + k;
            if self.get(n).is_none() {
                return 8;
            }
            let shut = AROUND.iter().filter(|a| {
                let Some(j) = self.beside(i, **a) else { return true };
                !(0..FLOORS).any(|k| self.step(n, j * FLOORS + k, CELL * 1.2).is_some())
            });
            shut.count() as u8
        })
    }
    fn get(&self, n: usize) -> Option<Floor> {
        Some(self.floors[n / FLOORS][n % FLOORS]).filter(|f| f.0 != NONE)
    }
    fn spot(&self, n: usize) -> Vec3 {
        let q = self.mid(n / FLOORS);
        vec3(q.x, self.get(n).map_or(0.0, Floor::y), q.y)
    }
    fn beside(&self, i: usize, d: (i32, i32)) -> Option<usize> {
        let c = IVec2::new(i as i32 % self.dims.x + d.0, i as i32 / self.dims.x + d.1);
        (c.cmpge(IVec2::ZERO).all() && c.cmplt(self.dims).all()).then(|| (c.x + c.y * self.dims.x) as usize)
    }
    /// Il pavimento sotto i piedi di chi sta in `p`.
    fn find(&self, p: Vec3) -> Option<usize> {
        let q = ((vec2(p.x, p.z) - self.lo) / CELL).floor().as_ivec2();
        if q.cmplt(IVec2::ZERO).any() || q.cmpge(self.dims).any() {
            return None;
        }
        let i = (q.x + q.y * self.dims.x) as usize;
        let near = |i: usize| {
            let of = |k: &usize| (self.floors[i][*k].y() - p.y).abs();
            let k = (0..FLOORS).filter(|k| self.floors[i][*k].0 != NONE).min_by(|a, b| of(a).total_cmp(&of(b)))?;
            Some((of(&k), i * FLOORS + k))
        };
        // chi rasenta una parete può stare su una colonna senza pavimento: vale quello accanto
        let here = near(i).filter(|n| n.0 < 1.6);
        let around = || {
            let all = AROUND.iter().filter_map(|a| near(self.beside(i, *a)?));
            all.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 < 2.2)
        };
        here.or_else(around).map(|n| n.1)
    }
    /// Il pavimento più vicino a chi ne è finito lontano: in cima a una parete, o dentro la carne.
    fn near(&self, p: Vec3) -> Option<usize> {
        let q = ((vec2(p.x, p.z) - self.lo) / CELL).floor().as_ivec2();
        let all = (-LOST..=LOST).flat_map(|z| (-LOST..=LOST).map(move |x| q + IVec2::new(x, z)));
        let here = all.filter(|c| c.cmpge(IVec2::ZERO).all() && c.cmplt(self.dims).all()).map(|c| (c.x + c.y * self.dims.x) as usize);
        let floors = here.flat_map(|i| (0..FLOORS).map(move |k| i * FLOORS + k)).filter(|n| self.get(*n).is_some());
        floors.map(|n| (self.spot(n).distance(p), n)).filter(|n| n.0 < LOST as f32 + 2.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
    }
    /// Quanto costa passare dal pavimento `a` a `b`, che sta nella colonna accanto. Giù ci si butta, su no.
    fn step(&self, a: usize, b: usize, long: f32) -> Option<f32> {
        let (p, q) = (self.get(a)?, self.get(b)?);
        let up = q.y() - p.y();
        // in mezzo dev'esserci aria per passare
        if p.top().min(q.top()) - p.y().max(q.y()) < CLEAR * 0.85 {
            return None;
        }
        match () {
            _ if up.abs() <= RISE * long => Some(long + 0.6 * up.max(0.0)),
            _ if up < 0.0 && up > -DROP => Some(long * 3.0),
            _ => None,
        }
    }
    fn nexts(&self, n: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        AROUND.iter().filter_map(move |&a| {
            let long = if a.0 != 0 && a.1 != 0 { CELL * 1.414 } else { CELL };
            Some((self.beside(n / FLOORS, a)?, long))
        })
        .flat_map(|(i, long)| (0..FLOORS).map(move |k| (i * FLOORS + k, long)))
        .filter(|(m, _)| self.get(*m).is_some())
    }
    /// Da `from` si arriva a piedi, e si torna, vicino a tutti questi punti?
    pub fn joins(&self, from: Vec3, to: impl Iterator<Item = Vec3>) -> bool {
        let Some(start) = self.find(from) else { return false };
        let mut seen = vec![false; self.floors.len() * FLOORS];
        let mut todo = vec![start];
        seen[start] = true;
        while let Some(i) = todo.pop() {
            for (j, long) in self.nexts(i) {
                let flat = (self.spot(i).y - self.spot(j).y).abs() <= RISE * long;
                if !seen[j] && flat && self.step(i, j, long).is_some() {
                    seen[j] = true;
                    todo.push(j);
                }
            }
        }
        to.into_iter().all(|p| self.find(p).is_some_and(|i| seen[i]))
    }
    /// Metri di strada da ogni pavimento fino al più vicino dei traguardi.
    fn spread(&self, goals: &[usize]) -> Vec<f32> {
        let mut left = vec![f32::MAX; self.floors.len() * FLOORS];
        let mut edge = BinaryHeap::new();
        for g in goals {
            left[*g] = 0.0;
            edge.push(Reverse((0u32, *g as u32)));
        }
        while let Some(Reverse((d, i))) = edge.pop() {
            let (d, i) = (d as f32 * 1e-3, i as usize);
            if d > left[i] + 2e-3 {
                continue;
            }
            // accanto a una parete si passa malvolentieri: chi è grosso ci striscia contro
            let tight = self.tight[i / FLOORS][i % FLOORS] as f32 * 0.9;
            for (j, long) in self.nexts(i) {
                let Some(more) = self.step(j, i, long) else { continue };
                let t = d + more + tight;
                if t < left[j] - 1e-3 && t < FAR {
                    left[j] = t;
                    edge.push(Reverse(((t * 1e3) as u32, j as u32)));
                }
            }
        }
        left
    }
}

#[derive(Default)]
struct Wave {
    left: Vec<f32>,
    from: Option<(usize, u32)>,
    run: Option<(u32, Mutex<Receiver<Vec<f32>>>)>,
}
impl Wave {
    /// Rifà l'onda se i traguardi o le gallerie sono cambiati.
    fn update(&mut self, map: &Arc<Map>, age: u32, goals: Vec<usize>, tick: u32) {
        if let Some((_, end)) = self.run.take_if(|w| w.0 <= tick) {
            self.left = end.into_inner().unwrap().recv().unwrap();
        }
        let now = goals.first().map(|g| (*g, age));
        if self.run.is_some() || now.is_none() || self.from == now {
            return;
        }
        self.from = now;
        let map = map.clone();
        if self.left.is_empty() {
            self.left = map.spread(&goals);
            return;
        }
        let (tx, end) = channel();
        post().send(Box::new(move || _ = tx.send(map.spread(&goals)))).unwrap();
        self.run = Some((tick + WAIT, Mutex::new(end)));
    }
}

pub struct Burrow {
    map: Arc<Map>,
    age: u32,
    /// Una per chi gioca, e l'ultima verso le uscite.
    preys: Vec<Wave>,
    out: Wave,
    /// Colonne da rileggere: ci hanno scavato.
    dirty: Option<(Vec2, Vec2)>,
}
impl Burrow {
    pub fn new(map: Arc<Map>) -> Burrow {
        Burrow { map, age: 0, preys: vec![], out: Wave::default(), dirty: None }
    }
    /// Scavato attorno a `at`.
    pub fn dug(&mut self, at: Vec3, r: f32) {
        let (lo, hi) = (vec2(at.x, at.z) - r - CELL, vec2(at.x, at.z) + r + CELL);
        self.dirty = Some(self.dirty.map_or((lo, hi), |d| (d.0.min(lo), d.1.max(hi))));
    }
    /// `preys`: dove sta chi gioca, visto dal corpo; niente se è a terra.
    pub fn update(&mut self, v: &Volume, preys: Vec<Option<Vec3>>, gates: &[Vec3], tick: u32) {
        if tick.is_multiple_of(20)
            && let Some((lo, hi)) = self.dirty.take()
        {
            let dims = self.map.dims;
            let at = |p: Vec2| ((p - self.map.lo) / CELL).floor().as_ivec2().clamp(IVec2::ZERO, dims - 1);
            let (lo, hi) = (at(lo), at(hi));
            let all = (lo.y..=hi.y).flat_map(|z| (lo.x..=hi.x).map(move |x| (x + z * dims.x) as usize));
            let new: Vec<_> = all.map(|i| (i, self.map.column(v, i))).filter(|(i, f)| self.map.floors[*i] != *f).collect();
            if !new.is_empty() {
                let map = Arc::make_mut(&mut self.map);
                let some: Vec<usize> = new.iter().map(|n| n.0).collect();
                new.into_iter().for_each(|(i, f)| map.floors[i] = f);
                for i in some {
                    for a in AROUND.into_iter().chain([(0, 0)]) {
                        if let Some(j) = map.beside(i, a) {
                            map.tight[j] = map.walls(j);
                        }
                    }
                }
                self.age += 1;
            }
        }
        self.preys.resize_with(preys.len(), Wave::default);
        for (w, p) in self.preys.iter_mut().zip(preys) {
            let goal: Vec<usize> = p.and_then(|p| self.map.find(p)).into_iter().collect();
            if goal.is_empty() {
                continue;
            }
            w.update(&self.map, self.age, goal, tick);
        }
        let gates = gates.iter().filter_map(|g| self.map.find(*g * SIZE)).collect();
        self.out.update(&self.map, self.age, gates, tick);
    }
    /// Ci si va dritti, senza pareti né salti in mezzo?
    pub fn clear(&self, from: Vec3, to: Vec3) -> bool {
        let (Some(mut last), Some(end)) = (self.map.find(from), self.map.find(to)) else { return false };
        let d = vec2(to.x - from.x, to.z - from.z);
        let n = (d.length() / 0.35).ceil();
        for k in 1..=n as usize {
            let q = vec2(from.x, from.z) + d * (k as f32 / n);
            let c = ((q - self.map.lo) / CELL).floor().as_ivec2();
            let i = (c.x + c.y * self.map.dims.x) as usize;
            if i == last / FLOORS {
                continue;
            }
            if c.cmplt(IVec2::ZERO).any() || c.cmpge(self.map.dims).any() {
                return false;
            }
            let near = (0..FLOORS).map(|f| i * FLOORS + f).filter(|m| {
                let Some(rise) = self.map.get(*m).zip(self.map.get(last)).map(|(a, b)| a.y() - b.y()) else { return false };
                rise.abs() <= RISE * 1.42 && self.map.step(last, *m, 1.42).is_some()
            });
            let Some(m) = near.min_by_key(|m| (self.map.get(*m).unwrap().0 - self.map.get(last).unwrap().0).abs()) else {
                return false;
            };
            // rasente a una parete non è una strada dritta, a meno di esserci già
            if k as f32 > 5.0 && self.map.tight[m / FLOORS][m % FLOORS] > 2 && i != end / FLOORS {
                return false;
            }
            last = m;
        }
        (self.map.spot(last).y - self.map.spot(end).y).abs() < 1.5
    }
    /// Metri di strada fino a `who`, o fino alla prima uscita.
    pub fn left(&self, from: Vec3, who: Option<usize>) -> Option<f32> {
        let w = who.map_or(Some(&self.out), |k| self.preys.get(k))?;
        w.left.get(self.map.find(from)?).copied().filter(|d| *d < f32::MAX)
    }
    /// Il pavimento più vicino a chi ha perso la strada.
    pub fn back(&self, from: Vec3) -> Option<Vec3> {
        self.map.near(from).map(|n| self.map.spot(n))
    }
    /// Dove puntare per andare da `from` a `to`, dove sta `who`; senza `who`, verso l'uscita più vicina.
    pub fn way(&self, from: Vec3, to: Vec3, who: Option<usize>) -> Vec3 {
        let flat = |v: Vec3| v.with_y(0.0);
        if who.is_some() && flat(to - from).length() < 15.0 && self.clear(from, to) {
            return to;
        }
        let Some(w) = who.map_or(Some(&self.out), |k| self.preys.get(k)).filter(|w| !w.left.is_empty()) else { return to };
        // chi è in cima a una parete torna prima sulla strada: dritto verso la preda finirebbe nella carne
        let Some(mut at) = self.map.find(from) else { return self.back(from).unwrap_or(to) };
        let mut aim = None;
        for k in 0..12 {
            let next = self.map.nexts(at).filter(|(j, long)| self.map.step(at, *j, *long).is_some());
            let Some(j) = next.map(|n| n.0).min_by(|a, b| w.left[*a].total_cmp(&w.left[*b])) else { break };
            if w.left[j] >= w.left[at] || k > 1 && !self.clear(from, self.map.spot(j)) {
                break;
            }
            (at, aim) = (j, Some(self.map.spot(j)));
        }
        let Some(p) = aim else { return to };
        let d = flat(p - from);
        (from + d.normalize_or(Vec3::X) * d.length().max(AHEAD)).with_y(p.y)
    }
}
