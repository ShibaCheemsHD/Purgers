//! Griglie di cubetti: scavo, raggi, pezzi che si staccano. Nessuna dipendenza dalla grafica.
use bevy::math::{IVec3, Vec3};
use rapier3d::prelude::Pose;

/// Materiali. 0 = vuoto.
pub mod mat {
    pub const AIR: u8 = 0;
    pub const PLATE: u8 = 1; // placca d'osso esterna
    pub const TAR: u8 = 2; // pelle nera
    pub const FLESH: u8 = 3; // interno
    pub const BONE: u8 = 4; // osso portante
    pub const CORE: u8 = 5; // nucleo
    pub const EYE: u8 = 6;
    pub const SAC: u8 = 7; // sacche sulla schiena
    pub const MAW: u8 = 8;
    pub const STONE: u8 = 9;
    pub const STONE_B: u8 = 10;
    pub const MORTAR: u8 = 11;
    pub const SUIT: u8 = 12;
    pub const ARMOR: u8 = 13;
    pub const STRIPE: u8 = 14;
    pub const LEATHER: u8 = 15;
    pub const STEEL: u8 = 16;
    pub const HALO: u8 = 17;
    pub const VISOR: u8 = 18;
    pub const DARK: u8 = 19;
}

/// Quanto danno assorbe un cubetto prima di staccarsi.
fn hardness(m: u8) -> f32 {
    match m {
        mat::PLATE => 1.5,
        mat::BONE => 1.7,
        mat::TAR | mat::MAW => 0.75,
        mat::STONE | mat::STONE_B => 1.0,
        mat::MORTAR => 0.7,
        mat::EYE | mat::SAC => 0.35,
        mat::CORE => 3.0,
        _ => 0.6,
    }
}

pub fn is_stone(m: u8) -> bool {
    matches!(m, mat::STONE | mat::STONE_B | mat::MORTAR)
}

/// Rumore deterministico 0..1 per cella.
pub fn hash3(p: IVec3, seed: u32) -> f32 {
    let mut h = (p.x as u32).wrapping_mul(0x8da6_b343)
        ^ (p.y as u32).wrapping_mul(0xd816_3841)
        ^ (p.z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

#[derive(Clone)]
pub struct Grid {
    pub dims: IVec3,
    /// Lato di un cubetto in metri.
    pub size: f32,
    /// Angolo della griglia nel sistema locale del pezzo.
    pub origin: Vec3,
    /// Spostamento verso il pezzo intatto da cui viene: le venature non scivolano quando un pezzo si stacca.
    pub home: Vec3,
    pub cells: Vec<u8>,
    /// Quanto di ogni cubetto è davvero pieno, 0..1. La fisica usa `cells`; da qui esce la superficie liscia.
    dens: Vec<f32>,
    /// Danno accumulato, 0..1 della durezza.
    pub wear: Vec<f32>,
    pub count: usize,
    /// Cambia a ogni modifica: la grafica ricostruisce la mesh solo se serve.
    pub rev: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub cell: IVec3,
    pub t: f32,
    pub normal: Vec3,
}

pub const DIRS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

impl Grid {
    /// Riempie il volume min..max (metri, locali) chiedendo il materiale al centro di ogni cubetto.
    pub fn build(min: Vec3, max: Vec3, size: f32, f: impl Fn(Vec3, IVec3) -> u8) -> Grid {
        let dims = ((max - min) / size).ceil().as_ivec3().max(IVec3::ONE);
        let n = (dims.x * dims.y * dims.z) as usize;
        let mut g = Grid {
            dims,
            size,
            origin: min,
            home: Vec3::ZERO,
            cells: vec![0; n],
            dens: vec![0.0; n],
            wear: vec![0.0; n],
            count: 0,
            rev: 1,
        };
        for i in 0..n {
            let c = g.cell_of(i);
            let m = f(g.center(c), c);
            g.cells[i] = m;
            g.count += (m != 0) as usize;
        }
        // Dove passa il bordo conto quanti punti attorno sono pieni: la superficie cade tra un cubetto e l'altro.
        let step = |k: i32| (k % 3 - 1) as f32 * 0.6;
        for i in 0..n {
            let c = g.cell_of(i);
            let solid = g.cells[i] != 0;
            let mixed = (0..27).any(|k| (g.get(c + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1)) != 0) != solid);
            let v = if mixed {
                let full = (0..27)
                    .filter(|&k| {
                        let p = g.center(c) + Vec3::new(step(k), step(k / 3), step(k / 9)) * size;
                        f(p, ((p - min) / size).floor().as_ivec3()) != 0
                    })
                    .count();
                full as f32 / 27.0
            } else {
                solid as i32 as f32
            };
            g.dens[i] = if solid { v.max(0.54) } else { v.min(0.46) };
        }
        g
    }

    /// Pienezza con i danni: sopra 0.5 è dentro. L'usura è continua, quindi i crateri non sono a gradini.
    pub fn density(&self, c: IVec3) -> f32 {
        self.idx(c).map_or(0.0, |i| self.dens[i].min(1.0 - 0.5 * self.wear[i].min(2.0)))
    }

    pub fn idx(&self, c: IVec3) -> Option<usize> {
        (c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims).all())
            .then(|| (c.x + self.dims.x * (c.y + self.dims.y * c.z)) as usize)
    }
    /// Danno accumulato da un cubetto ancora attaccato.
    pub fn hurt(&self, c: IVec3) -> f32 {
        self.idx(c).map_or(0.0, |i| self.wear[i])
    }
    pub fn cell_of(&self, i: usize) -> IVec3 {
        let i = i as i32;
        IVec3::new(i % self.dims.x, (i / self.dims.x) % self.dims.y, i / (self.dims.x * self.dims.y))
    }
    pub fn get(&self, c: IVec3) -> u8 {
        self.idx(c).map_or(0, |i| self.cells[i])
    }
    pub fn center(&self, c: IVec3) -> Vec3 {
        self.origin + (c.as_vec3() + 0.5) * self.size
    }
    pub fn solid(&self) -> impl Iterator<Item = usize> + '_ {
        self.cells.iter().enumerate().filter(|(_, m)| **m != 0).map(|(i, _)| i)
    }
    pub fn count_of(&self, f: impl Fn(u8, Vec3) -> bool) -> usize {
        self.solid().filter(|&i| f(self.cells[i], self.center(self.cell_of(i)))).count()
    }
    pub fn remove(&mut self, i: usize) -> u8 {
        let m = std::mem::take(&mut self.cells[i]);
        if m != 0 {
            self.count -= 1;
            self.wear[i] = self.wear[i].max(1.5);
            self.rev += 1;
        }
        m
    }
    pub fn centroid(&self) -> Vec3 {
        let s: Vec3 = self.solid().map(|i| self.center(self.cell_of(i))).sum();
        s / self.count.max(1) as f32
    }

    /// Primo cubetto pieno lungo il raggio (coordinate locali, direzione normalizzata).
    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<RayHit> {
        let hi = self.origin + self.dims.as_vec3() * self.size;
        let inv = d.map(|v| if v.abs() < 1e-7 { 1e7_f32.copysign(v) } else { 1.0 / v });
        let (a, b) = ((self.origin - o) * inv, (hi - o) * inv);
        let (near, far) = (a.min(b), a.max(b));
        let enter = near.max_element().max(0.0);
        if enter > far.min_element().min(max) {
            return None;
        }
        let mut normal = if near.x >= near.y && near.x >= near.z {
            Vec3::X * -d.x.signum()
        } else if near.y >= near.z {
            Vec3::Y * -d.y.signum()
        } else {
            Vec3::Z * -d.z.signum()
        };
        let p = (o + d * (enter + 1e-4) - self.origin) / self.size;
        let mut c = p.floor().as_ivec3().clamp(IVec3::ZERO, self.dims - 1);
        let step = d.signum().as_ivec3();
        let delta = (inv * self.size).abs();
        let bound = self.origin + (c + step.max(IVec3::ZERO)).as_vec3() * self.size;
        let mut tm = (bound - o) * inv;
        let mut t = enter;
        loop {
            match self.idx(c) {
                None => return None,
                Some(i) if self.cells[i] != 0 => return Some(RayHit { cell: c, t, normal }),
                _ => {}
            }
            let ax = if tm.x < tm.y && tm.x < tm.z {
                0
            } else if tm.y < tm.z {
                1
            } else {
                2
            };
            t = tm[ax];
            if t > max {
                return None;
            }
            c[ax] += step[ax];
            tm[ax] += delta[ax];
            normal = Vec3::ZERO;
            normal[ax] = -(step[ax] as f32);
        }
    }

    /// Scava una sfera. Restituisce i cubetti saltati (posizione locale, materiale).
    pub fn carve(&mut self, center: Vec3, radius: f32, power: f32) -> Vec<(Vec3, u8)> {
        let lo = ((center - radius - self.origin) / self.size).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((center + radius - self.origin) / self.size).ceil().as_ivec3().min(self.dims);
        let mut out = Vec::new();
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let c = IVec3::new(x, y, z);
                    let i = self.idx(c).unwrap();
                    let m = self.cells[i];
                    if m == 0 {
                        continue;
                    }
                    let p = self.center(c);
                    let k = p.distance(center) / radius + (hash3(c, 7) - 0.5) * 0.35;
                    if k >= 1.0 {
                        continue;
                    }
                    self.wear[i] += power * (1.0 - k * k) / hardness(m);
                    if self.wear[i] >= 1.0 {
                        self.remove(i);
                        out.push((p, m));
                    }
                }
            }
        }
        self.rev += 1;
        out
    }

    /// Gruppi di cubetti attaccati per una faccia, dal più grande.
    pub fn components(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.cells.len()];
        let mut out: Vec<Vec<usize>> = Vec::new();
        for s in 0..self.cells.len() {
            if self.cells[s] == 0 || seen[s] {
                continue;
            }
            seen[s] = true;
            let mut comp = vec![s];
            let mut k = 0;
            while k < comp.len() {
                let c = self.cell_of(comp[k]);
                k += 1;
                for d in DIRS {
                    if let Some(j) = self.idx(c + d) {
                        if self.cells[j] != 0 && !seen[j] {
                            seen[j] = true;
                            comp.push(j);
                        }
                    }
                }
            }
            out.push(comp);
        }
        out.sort_by_key(|c| std::cmp::Reverse(c.len()));
        out
    }

    /// Toglie i cubetti indicati e li restituisce come griglia a sé, nello stesso sistema locale.
    pub fn extract(&mut self, cells: &[usize]) -> Grid {
        let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
        for &i in cells {
            let c = self.cell_of(i);
            lo = lo.min(c);
            hi = hi.max(c);
        }
        let dims = hi - lo + 1;
        let n = (dims.x * dims.y * dims.z) as usize;
        let mut g = Grid {
            dims,
            size: self.size,
            origin: self.origin + lo.as_vec3() * self.size,
            home: self.home,
            cells: vec![0; n],
            dens: vec![0.0; n],
            wear: vec![0.0; n],
            count: 0,
            rev: 1,
        };
        for j in 0..n {
            // il vuoto attorno tiene la sua sfumatura; ciò che resta di là dal taglio no
            let c = lo + g.cell_of(j);
            if self.get(c) == 0 {
                g.dens[j] = self.density(c).min(0.46);
            }
        }
        for &i in cells {
            let j = g.idx(self.cell_of(i) - lo).unwrap();
            g.dens[j] = self.dens[i];
            g.wear[j] = self.wear[i];
            g.cells[j] = self.remove(i);
            g.count += 1;
        }
        g
    }

    /// Divide i cubetti indicati in blocchi irregolari di circa `block` metri.
    pub fn shatter(&self, cells: &[usize], block: f32, seed: u32) -> Vec<Vec<usize>> {
        let mut map: std::collections::BTreeMap<[i32; 3], Vec<usize>> = Default::default();
        for &i in cells {
            let p = self.center(self.cell_of(i)) / block;
            let b = p.floor().as_ivec3();
            let mut best = (f32::MAX, b);
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let q = b + IVec3::new(dx, dy, dz);
                        let j = Vec3::new(hash3(q, seed), hash3(q, seed + 1), hash3(q, seed + 2));
                        let d = p.distance_squared(q.as_vec3() + j);
                        if d < best.0 {
                            best = (d, q);
                        }
                    }
                }
            }
            map.entry(best.1.to_array()).or_default().push(i);
        }
        map.into_values().collect()
    }

    /// Pochi parallelepipedi che approssimano la forma, per la fisica.
    pub fn boxes(&self) -> Vec<(Vec3, Vec3)> {
        let s = ((self.dims.max_element() + 5) / 6).max(1);
        let d = (self.dims + s - 1) / s;
        let id = |c: IVec3| (c.x + d.x * (c.y + d.y * c.z)) as usize;
        let mut fill = vec![0i32; (d.x * d.y * d.z) as usize];
        for i in self.solid() {
            fill[id(self.cell_of(i) / s)] += 1;
        }
        let need = (s * s * s * 35 / 100).max(1);
        let mut full: Vec<bool> = fill.iter().map(|&f| f >= need).collect();
        let mut out = Vec::new();
        for z in 0..d.z {
            for y in 0..d.y {
                for x in 0..d.x {
                    let a = IVec3::new(x, y, z);
                    if !full[id(a)] {
                        continue;
                    }
                    let mut e = IVec3::ONE;
                    for ax in [0usize, 1, 2] {
                        loop {
                            let mut e2 = e;
                            e2[ax] += 1;
                            if (a + e2).cmpgt(d).any() {
                                break;
                            }
                            let mut ok = true;
                            for k in 0..e2.x * e2.y * e2.z {
                                let q = IVec3::new(k % e2.x, (k / e2.x) % e2.y, k / (e2.x * e2.y));
                                ok &= full[id(a + q)];
                            }
                            if !ok {
                                break;
                            }
                            e = e2;
                        }
                    }
                    for k in 0..e.x * e.y * e.z {
                        let q = IVec3::new(k % e.x, (k / e.x) % e.y, k / (e.x * e.y));
                        full[id(a + q)] = false;
                    }
                    let lo = (a * s).as_vec3() * self.size;
                    let hi = ((a + e) * s).min(self.dims).as_vec3() * self.size;
                    out.push((self.origin + (lo + hi) * 0.5, (hi - lo) * 0.5));
                }
            }
        }
        if out.is_empty() {
            let h = self.dims.as_vec3() * self.size * 0.5;
            out.push((self.origin + h, h * 0.8));
        }
        out
    }

    /// Punti estremi in 14 direzioni: bastano per sapere dove il pezzo tocca terra.
    pub fn extremes(&self) -> Vec<Vec3> {
        let mut dirs: Vec<Vec3> = DIRS.iter().map(|d| d.as_vec3()).collect();
        for k in 0..8 {
            let s = |b: i32| if k & b == 0 { -1.0 } else { 1.0 };
            dirs.push(Vec3::new(s(1), s(2), s(4)));
        }
        let mut best = vec![(f32::MIN, Vec3::ZERO); dirs.len()];
        for i in self.solid() {
            let p = self.center(self.cell_of(i));
            for (b, d) in best.iter_mut().zip(&dirs) {
                let v = p.dot(*d);
                if v > b.0 {
                    *b = (v, p);
                }
            }
        }
        if self.count == 0 { vec![] } else { best.into_iter().map(|b| b.1).collect() }
    }
}

/// Raggio in coordinate mondo contro una griglia con una certa posa.
pub fn raycast_world(g: &Grid, pose: &Pose, o: Vec3, d: Vec3, max: f32) -> Option<RayHit> {
    let inv = pose.rotation.inverse();
    g.raycast(inv * (o - pose.translation), inv * d, max)
}
