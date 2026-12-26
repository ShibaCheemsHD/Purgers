//! Strade: come arrivare a chi si insegue passando per stanze, gallerie e rampe.
//!
//! Dalla preda si allarga un'onda su una griglia larga; ogni casella sa quanto manca. Chi insegue scende lungo i
//! numeri. L'onda si rifà di continuo ma un pezzo per volta, così nessun passo della simulazione costa di più.
use super::flayed::flat;
use super::prop::Prop;
use super::soil::{HALF, STEEP, Soil};
use bevy::math::{IVec2, Vec3, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Lato di una casella e caselle per lato.
const CELL: f32 = 1.0;
const SIDE: usize = (HALF * 2.0 / CELL) as usize;
/// Caselle guardate in un passo.
const SLICE: usize = 5000;
/// Oltre questa strada, in metri, non si cerca.
const FAR: f32 = 400.0;
/// Quanto pesa passare dove c'è una struttura, e buttarsi giù da una parete.
const CROWD: f32 = 5.0;
const JUMP: f32 = 3.0;
/// Quanto lontano punta chi segue una strada: se la tappa fosse vicina, morderebbe l'aria.
const AHEAD: f32 = 7.0;

const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];

#[derive(Default)]
struct Field {
    /// Metri di strada fino alla preda, dall'ultima onda finita.
    left: Vec<f32>,
    /// L'onda in corso.
    next: Vec<f32>,
    edge: BinaryHeap<Reverse<(u32, u32)>>,
    from: Option<usize>,
}

#[derive(Default)]
pub struct Paths {
    high: Vec<f32>,
    steep: Vec<bool>,
    /// Quante strutture coprono ogni casella.
    crowd: Vec<u8>,
    /// Le caselle di ogni struttura, e com'era quando le ho contate.
    held: Vec<(u32, u32, Vec<u32>)>,
    fields: Vec<Field>,
    turn: usize,
}

fn cell(p: Vec3) -> Option<usize> {
    let q = ((p + HALF) / CELL).floor();
    let ok = |v: f32| v >= 1.0 && v < (SIDE - 1) as f32;
    (ok(q.x) && ok(q.z)).then(|| q.x as usize + q.z as usize * SIDE)
}
fn center(i: usize) -> Vec3 {
    vec3((i % SIDE) as f32 + 0.5, 0.0, (i / SIDE) as f32 + 0.5) * CELL - vec3(HALF, 0.0, HALF)
}
fn beside(i: usize, d: (i32, i32)) -> Option<usize> {
    let c = IVec2::new((i % SIDE) as i32 + d.0, (i / SIDE) as i32 + d.1);
    let n = SIDE as i32;
    (c.x > 0 && c.y > 0 && c.x < n - 1 && c.y < n - 1).then(|| (c.x + c.y * n) as usize)
}

impl Paths {
    /// Rilegge il terreno.
    pub fn lay(&mut self, soil: &Soil) {
        self.fields.clear();
        self.held.clear();
        if soil.flat() {
            (self.high, self.steep, self.crowd) = Default::default();
            return;
        }
        self.high = (0..SIDE * SIDE).map(|i| soil.at(center(i))).collect();
        self.steep = (0..SIDE * SIDE).map(|i| soil.slope(center(i)).length() > STEEP * 0.95).collect();
        self.crowd = vec![0; SIDE * SIDE];
    }
    /// Il terreno è cambiato in questo rettangolo mentre si gioca.
    pub fn dig(&mut self, lo: bevy::math::Vec2, hi: bevy::math::Vec2, soil: &Soil) {
        if self.high.is_empty() {
            return;
        }
        let at = |v: f32| (((v + HALF) / CELL).max(0.0) as usize).min(SIDE - 1);
        for z in at(lo.y - CELL)..=at(hi.y + CELL) {
            for x in at(lo.x - CELL)..=at(hi.x + CELL) {
                let i = x + z * SIDE;
                self.high[i] = soil.at(center(i));
                self.steep[i] = soil.slope(center(i)).length() > STEEP * 0.95;
            }
        }
    }
    fn count(&mut self, p: &Prop) -> Vec<u32> {
        let g = &p.body.grid;
        let half = g.dims.as_vec3() * g.size * 0.5;
        let mid = p.body.pose.transform_point(g.origin + half);
        let r = half.with_y(0.0).length();
        let n = (r / CELL).ceil() as i32;
        let Some(c) = cell(mid).filter(|_| !p.low && !p.soft && g.count > 0) else { return vec![] };
        let all = (-n..=n).flat_map(|z| (-n..=n).filter_map(move |x| beside(c, (x, z))));
        // conta solo ciò che sbarra la strada a chi cammina, non le volte sopra la testa
        let hits = |i: &usize| p.probe(center(*i).with_y(self.high[*i]), 0.52, 0.35, 1.1).is_some_and(|h| h.1 > 3);
        all.filter(hits).map(|i| i as u32).collect()
    }
    /// Una struttura per volta: chi è cambiato, chi è nuovo, chi non c'è più.
    fn watch(&mut self, props: &[Prop], all: bool) {
        self.held.retain(|h| {
            let keep = props.iter().any(|p| p.body.id == h.0);
            if !keep {
                h.2.iter().for_each(|&i| self.crowd[i as usize] -= 1);
            }
            keep
        });
        for _ in 0..if all { props.len() } else { 1.min(props.len()) } {
            self.turn += 1;
            let p = &props[self.turn % props.len()];
            let (id, rev) = (p.body.id, p.body.grid.rev);
            let at = self.held.iter().position(|h| h.0 == id);
            if at.is_some_and(|k| self.held[k].1 == rev) {
                continue;
            }
            let now = self.count(p);
            now.iter().for_each(|&i| self.crowd[i as usize] = self.crowd[i as usize].saturating_add(1));
            if let Some(k) = at {
                let old = self.held.swap_remove(k);
                old.2.iter().for_each(|&i| self.crowd[i as usize] -= 1);
            }
            self.held.push((id, rev, now));
        }
    }

    /// Si passa da `a` alla casella accanto `b`? Quanto costa in più. Giù da una parete ci si butta, su no.
    fn step(&self, a: usize, b: usize, long: f32) -> Option<f32> {
        let rise = self.high[b] - self.high[a];
        let walk = rise.abs() < STEEP * 0.95 * long && !self.steep[b] && !self.steep[a];
        let base = if walk {
            0.0
        } else if rise < -0.02 {
            JUMP * long
        } else if rise < 0.22 && !self.steep[b] {
            // ai piedi di una parete
            0.2
        } else {
            return None;
        };
        Some(base + if self.crowd[b] > 0 { CROWD * long } else { 0.0 })
    }

    pub fn update(&mut self, goals: impl Iterator<Item = Vec3>, props: &[Prop], tick: u32) {
        if self.high.is_empty() {
            return;
        }
        if self.held.is_empty() {
            self.watch(props, true);
        } else if tick.is_multiple_of(2) {
            self.watch(props, false);
        }
        for (k, p) in goals.enumerate() {
            if self.fields.len() <= k {
                self.fields.push(Field::default());
            }
            let mut f = std::mem::take(&mut self.fields[k]);
            self.spread(&mut f, p);
            // la prima volta fino in fondo: senza numeri nessuno sa dove andare
            while f.left.is_empty() && f.from.is_some() {
                self.spread(&mut f, p);
            }
            self.fields[k] = f;
        }
    }
    fn spread(&self, f: &mut Field, goal: Vec3) {
        if f.edge.is_empty() {
            if f.from.is_some() {
                std::mem::swap(&mut f.left, &mut f.next);
            }
            f.from = cell(goal);
            let Some(c) = f.from else { return };
            f.next.clear();
            f.next.resize(SIDE * SIDE, f32::MAX);
            f.next[c] = 0.0;
            f.edge.push(Reverse((0, c as u32)));
        }
        for _ in 0..SLICE {
            let Some(Reverse((d, i))) = f.edge.pop() else { break };
            let (d, i) = (d as f32 * 1e-3, i as usize);
            if d > f.next[i] + 2e-3 {
                continue;
            }
            for a in AROUND {
                // chi insegue va da `j` a `i`
                let Some(j) = beside(i, a) else { continue };
                let long = if a.0 != 0 && a.1 != 0 { CELL * 1.414 } else { CELL };
                let Some(more) = self.step(j, i, long) else { continue };
                let t = d + long + more;
                if t < f.next[j] - 1e-3 && t < FAR {
                    f.next[j] = t;
                    f.edge.push(Reverse(((t * 1e3) as u32, j as u32)));
                }
            }
        }
    }

    /// Ci si va dritti, camminando, senza niente in mezzo?
    fn clear(&self, from: Vec3, to: Vec3) -> bool {
        let d = flat(to - from);
        let n = (d.length() / 0.35).ceil();
        let Some(mut last) = cell(from) else { return true };
        (1..=n as usize).all(|k| {
            let Some(c) = cell(from + d * (k as f32 / n)) else { return true };
            let ok = c == last || self.step(last, c, CELL * 1.2).is_some_and(|m| m == 0.0);
            last = c;
            ok
        })
    }
    /// Metri di strada fino alla preda `who`, se la si può raggiungere.
    #[cfg(test)]
    pub fn left(&self, from: Vec3, who: usize) -> Option<f32> {
        let f = self.fields.get(who)?;
        f.left.get(cell(from)?).copied().filter(|d| *d < f32::MAX)
    }
    /// Dove puntare per andare da `from` alla preda `who`, che sta in `to`.
    pub fn way(&self, from: Vec3, to: Vec3, who: usize) -> Vec3 {
        if self.high.is_empty() || flat(to - from).length() < 15.0 && self.clear(from, to) {
            return to;
        }
        let Some(f) = self.fields.get(who).filter(|f| !f.left.is_empty()) else { return to };
        let Some(start) = cell(from) else { return to };
        let (mut at, mut aim) = (start, None);
        for k in 0..12 {
            let next = AROUND
                .iter()
                .filter_map(|&a| {
                    let j = beside(at, a)?;
                    let long = if a.0 != 0 && a.1 != 0 { CELL * 1.414 } else { CELL };
                    // spinto contro una parete, riparte dalla casella buona più vicina
                    let more = if f.left[at] == f32::MAX { 0.0 } else { self.step(at, j, long)? };
                    Some((f.left[j] + long + more, j))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((d, j)) = next.filter(|n| n.0 < f32::MAX) else { break };
            if f.left[at] < f32::MAX && f.left[j] >= f.left[at] || d == f32::MAX {
                break;
            }
            if k > 1 && !self.clear(from, center(j)) {
                break;
            }
            (at, aim) = (j, Some(center(j)));
        }
        match aim {
            Some(p) => {
                let d = flat(p - from);
                let q = from + d.normalize_or(Vec3::X) * d.length().max(AHEAD);
                vec3(q.x, to.y, q.z)
            }
            None => to,
        }
    }
}
