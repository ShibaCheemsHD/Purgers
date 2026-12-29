//! Le strutture di una zona, e come trovare in fretta quelle vicine.
//!
//! Una zona ne ha un migliaio: chiederlo a tutte, per ogni piede di ogni nemico, costa più di tutto il resto della
//! simulazione. Le strutture non si spostano e possono solo rimpicciolirsi, quindi basta segnare una volta sola in quali
//! caselle di una griglia larga cade l'ingombro di ognuna.
use super::WallProbe;
use super::prop::Prop;
use super::soil::HALF;
use super::voxel::raycast_world;
use bevy::math::{Vec3, vec3};
use std::ops::{Deref, DerefMut};

/// Lato di una casella, in metri.
const CELL: f32 = 4.0;
const SIDE: usize = (HALF * 2.0 / CELL) as usize;
/// Quanto è allargato ogni ingombro: chi cerca entro questo raggio guarda una casella sola.
const PAD: f32 = 1.5;

/// L'elenco si legge e si modifica come una fetta; per aggiungere e togliere si passa da qui.
#[derive(Default)]
pub struct Props {
    all: Vec<Prop>,
    /// Ingombro di ognuna nel mondo.
    span: Vec<(Vec3, Vec3)>,
    /// Quali strutture toccano ogni casella, in ordine.
    grid: Vec<Vec<u32>>,
    /// Cambia quando una struttura arriva o se ne va.
    pub age: u32,
}

impl Deref for Props {
    type Target = [Prop];
    fn deref(&self) -> &[Prop] {
        &self.all
    }
}
impl DerefMut for Props {
    fn deref_mut(&mut self) -> &mut [Prop] {
        &mut self.all
    }
}
impl<'a> IntoIterator for &'a Props {
    type Item = &'a Prop;
    type IntoIter = std::slice::Iter<'a, Prop>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.iter()
    }
}
impl IntoIterator for Props {
    type Item = Prop;
    type IntoIter = std::vec::IntoIter<Prop>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.into_iter()
    }
}

fn at(v: f32) -> usize {
    // chi sta fuori dalla zona cade nella casella del bordo, sia le strutture sia chi le cerca
    (((v + HALF) / CELL) as i32).clamp(0, SIDE as i32 - 1) as usize
}
fn span(p: &Prop) -> (Vec3, Vec3) {
    let g = &p.body.grid;
    let half = g.dims.as_vec3() * g.size * 0.5;
    let mid = p.body.pose.transform_point(g.origin + half);
    let r = p.body.pose.rotation;
    let ext = (r * Vec3::X * half.x).abs() + (r * Vec3::Y * half.y).abs() + (r * Vec3::Z * half.z).abs();
    (mid - ext, mid + ext)
}

impl Props {
    pub fn push(&mut self, p: Prop) {
        if self.grid.is_empty() {
            self.grid = vec![vec![]; SIDE * SIDE];
        }
        let (lo, hi) = span(&p);
        for z in at(lo.z - PAD)..=at(hi.z + PAD) {
            for x in at(lo.x - PAD)..=at(hi.x + PAD) {
                self.grid[x + z * SIDE].push(self.all.len() as u32);
            }
        }
        self.span.push((lo, hi));
        self.all.push(p);
        self.age += 1;
    }
    /// Sposta una struttura che sta addosso alla creatura.
    pub fn carry(&mut self, w: usize, pose: super::Pose) {
        let was = self.span[w];
        self.all[w].body.pose = pose;
        let now = span(&self.all[w]);
        self.span[w] = now;
        let cells = |s: &(Vec3, Vec3)| [at(s.0.z - PAD), at(s.1.z + PAD), at(s.0.x - PAD), at(s.1.x + PAD)];
        let (a, b) = (cells(&was), cells(&now));
        if a == b {
            return;
        }
        for z in a[0]..=a[1] {
            for x in a[2]..=a[3] {
                self.grid[x + z * SIDE].retain(|i| *i as usize != w);
            }
        }
        for z in b[0]..=b[1] {
            for x in b[2]..=b[3] {
                let c = &mut self.grid[x + z * SIDE];
                let k = c.partition_point(|i| (*i as usize) < w);
                c.insert(k, w as u32);
            }
        }
    }
    /// Toglie la struttura `w`; le altre scalano di un posto, come in un `Vec`.
    pub fn remove(&mut self, w: usize) -> Prop {
        for c in self.grid.iter_mut().filter(|c| c.last().is_some_and(|l| *l as usize >= w)) {
            c.retain(|i| *i as usize != w);
            c.iter_mut().filter(|i| **i as usize > w).for_each(|i| *i -= 1);
        }
        self.span.remove(w);
        self.age += 1;
        self.all.remove(w)
    }
    #[cfg(test)]
    pub fn pop(&mut self) -> Option<Prop> {
        (!self.is_empty()).then(|| self.remove(self.len() - 1))
    }

    /// Le strutture che possono arrivare entro `r` da `p`, guardando dall'alto, nell'ordine dell'elenco.
    pub fn near(&self, p: Vec3, r: f32) -> impl Iterator<Item = &Prop> {
        // oltre il margine le caselle non bastano: si guardano gli ingombri di tutte
        let (few, all) = if r > PAD {
            (&[][..], &self.span[..])
        } else {
            (self.grid.get(at(p.x) + at(p.z) * SIDE).map_or(&[][..], |c| &c[..]), &[][..])
        };
        let hit = move |s: &(Vec3, Vec3)| p.x > s.0.x - r && p.x < s.1.x + r && p.z > s.0.z - r && p.z < s.1.z + r;
        let few = few.iter().map(|i| *i as usize).filter(move |i| hit(&self.span[*i]));
        let all = all.iter().enumerate().filter(move |s| hit(s.1)).map(|s| s.0);
        few.chain(all).map(|i| &self.all[i])
    }
    /// Il posto nell'elenco delle strutture il cui ingombro arriva entro `r` da `p`.
    pub fn touched(&self, p: Vec3, r: f32) -> Vec<usize> {
        let hit = |s: &(Vec3, Vec3)| (s.0 - r).cmplt(p).all() && (s.1 + r).cmpgt(p).all();
        if r <= PAD {
            let list = self.grid.get(at(p.x) + at(p.z) * SIDE).map_or(&[][..], |c| &c[..]);
            return list.iter().map(|i| *i as usize).filter(|i| hit(&self.span[*i])).collect();
        }
        self.span.iter().enumerate().filter(|s| hit(s.1)).map(|s| s.0).collect()
    }
    /// Le strutture il cui ingombro è attraversato dal raggio, con il loro posto nell'elenco.
    pub fn along(&self, o: Vec3, d: Vec3, max: f32) -> impl Iterator<Item = (usize, &Prop)> {
        // casella per casella lungo il raggio: ogni ingombro si guarda una volta sola
        let mut seen: Vec<u32> = vec![];
        if !self.grid.is_empty() && max.is_finite() {
            let long = max.min(4.0 * HALF);
            let (a, b) = (o, o + d * long);
            // le caselle sono allargate di `PAD`: a passi di tre metri non se ne salta nessuna
            let n = ((b - a).with_y(0.0).length() / (2.0 * PAD)).ceil().max(1.0);
            let mut last = usize::MAX;
            for k in 0..=n as usize {
                let p = a.lerp(b, k as f32 / n);
                let c = at(p.x) + at(p.z) * SIDE;
                if c != last {
                    seen.extend(&self.grid[c]);
                    last = c;
                }
            }
            seen.sort_unstable();
            seen.dedup();
        }
        let inv = d.map(|v| if v.abs() < 1e-7 { 1e7_f32.copysign(v) } else { 1.0 / v });
        let hit = move |s: &(Vec3, Vec3)| {
            // un filo di margine: dentro la struttura il conto si fa in un altro sistema di riferimento
            let (a, b) = ((s.0 - 0.01 - o) * inv, (s.1 + 0.01 - o) * inv);
            a.min(b).max_element().max(0.0) <= a.max(b).min_element().min(max)
        };
        seen.into_iter().map(|i| i as usize).filter(move |i| hit(&self.span[*i])).map(|i| (i, &self.all[i]))
    }
    /// C'è una struttura fra `o` e `o + d * max`?
    pub fn blocks(&self, o: Vec3, d: Vec3, max: f32) -> bool {
        self.along(o, d, max).any(|(_, w)| raycast_world(&w.body.grid, &w.body.pose, o, d, max).is_some())
    }
    /// Quanto e verso dove spingere un cilindro fuori dalle strutture: vince quella che tocca di più.
    pub fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        self.near(pos, r).filter_map(|w| w.probe(pos, r, lo, hi)).max_by_key(|h| h.1)
    }
    /// La materia di cui è fatto un punto, tra le strutture che reggono qualcuno; 0 è aria.
    pub fn what(&self, p: Vec3) -> u8 {
        let list = self.grid.get(at(p.x) + at(p.z) * SIDE).map_or(&[][..], |c| &c[..]);
        let hit = |i: &u32| {
            let (s, w) = (&self.span[*i as usize], &self.all[*i as usize]);
            if w.low || w.soft || !(s.0.cmple(p).all() && s.1.cmpge(p).all()) {
                return None;
            }
            let g = &w.body.grid;
            let q = (w.body.pose.inverse_transform_point(p) - g.origin) / g.size;
            Some(g.get(q.floor().as_ivec3())).filter(|m| *m != 0)
        };
        list.iter().find_map(hit).unwrap_or(0)
    }
    /// Quota più alta su cui poggiano i piedi, solo tra la roba bassa del nido.
    pub fn floor(&self, p: Vec3, y: f32) -> f32 {
        let on = vec3(p.x, y, p.z);
        self.near(p, 0.08).filter(|w| w.low).filter_map(|w| w.floor(on, 0.08, 0.0, 1.0)).fold(y, f32::max)
    }
}

impl WallProbe for Props {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        Props::probe(self, pos, r, lo, hi)
    }
}
