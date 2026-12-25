//! Da griglia di cubetti a mesh dipinta, con tre gradi di fusione.
use super::paint::{OCHRE, RUST};
use crate::sim::voxel::{DIRS, Grid, glows, hash3, mat};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Quanto si fondono i cubetti tra loro. La simulazione sotto è sempre la stessa.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub enum Style {
    /// Pixel grossi e fette in vista, il più vicino al video.
    Layers,
    /// I cubetti si smussano e si toccano: volume continuo, ma la grana si legge ancora.
    Soft,
    /// Superficie unica, scolpita e dipinta.
    Smooth,
}
impl Style {
    /// `PURGERS_STILE` = strati o piena; altrimenti fusione media.
    pub fn from_env() -> Style {
        match std::env::var("PURGERS_STILE").as_deref() {
            Ok("strati") => Style::Layers,
            Ok("piena") => Style::Smooth,
            _ => Style::Soft,
        }
    }
    pub fn next(self) -> Style {
        match self {
            Style::Soft => Style::Smooth,
            Style::Smooth => Style::Layers,
            Style::Layers => Style::Soft,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Style::Layers => "strati a pixel",
            Style::Soft => "fusione media",
            Style::Smooth => "fusione piena",
        }
    }
    /// 0 pixel, 1 fusione piena: lo legge lo shader.
    pub fn blend(self) -> f32 {
        match self {
            Style::Layers => 0.0,
            Style::Soft => 0.5,
            Style::Smooth => 1.0,
        }
    }
    /// Altezza voluta dell'immagine del mondo, in pixel; infinito vuol dire quella della finestra.
    pub fn lines(self) -> f32 {
        match self {
            Style::Layers => 236.0,
            Style::Soft => 480.0,
            Style::Smooth => f32::INFINITY,
        }
    }
}

fn smooth(p: Vec3, seed: u32) -> f32 {
    let b = p.floor();
    let f = p - b;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let b = b.as_ivec3();
    let mut v = 0.0;
    for k in 0..8 {
        let o = IVec3::new(k & 1, k >> 1 & 1, k >> 2);
        let w = (Vec3::ONE - f) * (IVec3::ONE - o).as_vec3() + f * o.as_vec3();
        v += hash3(b + o, seed) * w.x * w.y * w.z;
    }
    v
}

/// Il pennello: riga della tavolozza, tono di fondo e dettaglio fine di un cubetto
/// (unità: grana e strati; decine: smusso).
/// Il dettaglio sta a parte perché lo shader lo spegne quando un cubetto diventa più piccolo di un pixel:
/// altrimenti da lontano sfarfalla.
fn brush(g: &Grid, c: IVec3, i: usize, open: i32) -> (u8, f32, f32) {
    let m = g.cells[i];
    let q = c.as_vec3();
    let blotch = smooth(q / 6.0, 3) - 0.5;
    let grain = hash3(c, 21);
    if glows(m) {
        // luce propria: +10 dice allo shader di ignorare sole e ombre
        let base = if m == mat::EYE { 2.8 } else { 3.5 };
        return (m, 10.0 + (base + blotch * 2.4).clamp(1.5, 5.0), if grain < 0.12 { -1.0 } else { 0.0 });
    }
    let mut level = 2.5 + blotch * 0.8 - 1.6 * g.wear[i].min(1.0);
    let mut fine = if grain < 0.05 {
        -1.0
    } else if grain > 0.965 {
        1.0
    } else {
        0.0
    };
    // smusso: ogni placca, mattone o pannello ha il bordo alto in luce e quello basso in ombra
    if !matches!(m, mat::TAR | mat::FLESH | mat::MORTAR | mat::DARK | mat::MAW) {
        let other = |d: IVec3| {
            let n = g.get(c + d);
            n != m && !(n == 0 && open >= 17 && d.y < 0)
        };
        if other(IVec3::Y) {
            fine += 10.0;
        } else if other(-IVec3::Y) {
            fine -= 10.0;
        }
    }
    if open <= 6 {
        level -= 0.8;
    } else if open >= 16 {
        level += 0.5;
    }
    // gli strati: una riga scura ogni tre fette, come nella pila di disegni del video
    if g.size < 0.05 && c.y.rem_euclid(3) == 0 {
        fine -= 1.0;
    }
    let stain = smooth(q / 7.0 + 40.0, 9);
    let row = match m {
        mat::PLATE if stain > 0.76 => OCHRE,
        mat::PLATE if stain < 0.17 => RUST,
        mat::STONE if stain > 0.78 => OCHRE,
        mat::TAR if grain > 0.99 => mat::FLESH,
        _ => m,
    };
    (row, level, fine)
}

fn exposed(g: &Grid, c: IVec3) -> bool {
    DIRS.iter().any(|d| g.get(c + *d) == 0)
}

/// Quante delle 26 celle attorno sono vuote.
fn openness(g: &Grid, c: IVec3) -> i32 {
    around(IVec3::NEG_ONE, IVec3::ONE).filter(|o| g.get(c + *o) == 0).count() as i32
}

fn around(lo: IVec3, hi: IVec3) -> impl Iterator<Item = IVec3> {
    (lo.z..=hi.z).flat_map(move |z| (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| IVec3::new(x, y, z))))
}

pub fn build(g: &Grid, style: Style) -> Option<Mesh> {
    if style == Style::Layers { layers(g) } else { fused(g, style) }
}

/// Fette pixel art sui tre assi. Sulle grandi pareti piatte diventerebbero una grata: i muri restano cubetti.
fn layers(g: &Grid) -> Option<Mesh> {
    let solid = g.size > 0.05;
    let mut b = Buf::default();
    let r = if solid { 1 } else { 2 };
    for i in g.solid() {
        let c = g.cell_of(i);
        // le fette mostrano anche lo strato sotto la pelle, i cubetti no
        if !exposed(g, c) && (solid || !DIRS.iter().any(|d| exposed(g, c + *d))) {
            continue;
        }
        // una normale sola per tutto il cubetto, così è un pixel di un colore solo e non un cubo illuminato
        let n: Vec3 = around(IVec3::splat(-r), IVec3::splat(r))
            .filter(|o| g.get(c + *o) == 0)
            .map(|o| o.as_vec3().normalize_or_zero())
            .sum();
        let n = n.normalize_or(Vec3::Y).to_array();
        let (row, level, fine) = brush(g, c, i, openness(g, c));
        let col = [row as f32, level, fine, g.size];
        let mid = g.center(c);
        if solid {
            for d in DIRS {
                if g.get(c + d) == 0 {
                    b.quad(mid + d.as_vec3() * g.size * 0.5, d.abs(), g.size, n, col);
                }
            }
        } else {
            // le fette orizzontali prendono più luce: di sbieco si leggono come gradini
            b.quad(mid, IVec3::Y, g.size, n, [col[0], level + 0.5, fine, g.size]);
            b.quad(mid, IVec3::X, g.size, n, col);
            b.quad(mid, IVec3::Z, g.size, n, col);
        }
    }
    b.mesh()
}

/// Pelle unica: le facce dei cubetti condividono i vertici, e i vertici si rilassano verso i vicini.
fn fused(g: &Grid, style: Style) -> Option<Mesh> {
    struct Face {
        cell: usize,
        dir: Vec3,
        v: [u32; 4],
    }
    let n = g.dims + IVec3::ONE;
    let mut ids = vec![u32::MAX; (n.x * n.y * n.z) as usize];
    let mut at: Vec<IVec3> = vec![];
    let mut faces: Vec<Face> = vec![];
    for i in g.solid() {
        let c = g.cell_of(i);
        for d in DIRS {
            if g.get(c + d) != 0 {
                continue;
            }
            // assi della faccia scelti perché il giro dei vertici sia antiorario visto da fuori
            let (u, v) = (IVec3::new(d.y.abs(), d.z.abs(), d.x.abs()), IVec3::new(d.z.abs(), d.x.abs(), d.y.abs()));
            let (u, v) = if u.cross(v).dot(d) > 0 { (u, v) } else { (v, u) };
            let base = c + d.max(IVec3::ZERO);
            let v = [base, base + u, base + u + v, base + v].map(|q| {
                let k = &mut ids[(q.x + n.x * (q.y + n.y * q.z)) as usize];
                if *k == u32::MAX {
                    *k = at.len() as u32;
                    at.push(q);
                }
                *k
            });
            faces.push(Face { cell: i, dir: d.as_vec3(), v });
        }
    }
    if faces.is_empty() {
        return None;
    }

    let home: Vec<Vec3> = at.iter().map(|q| g.origin + q.as_vec3() * g.size).collect();
    let mut pos = home.clone();
    let (turns, pull) = if style == Style::Soft { (1, 0.45) } else { (4, 0.6) };
    for _ in 0..turns {
        let mut sum = vec![(Vec3::ZERO, 0.0f32); pos.len()];
        for f in &faces {
            for k in 0..4 {
                let (a, b) = (f.v[k] as usize, f.v[(k + 1) % 4] as usize);
                sum[a].0 += pos[b];
                sum[a].1 += 1.0;
                sum[b].0 += pos[a];
                sum[b].1 += 1.0;
            }
        }
        for ((p, h), (s, k)) in pos.iter_mut().zip(&home).zip(sum) {
            // mai lontano da dove sta davvero il cubetto: quello che vedi è quello che colpisci
            *p = h + (p.lerp(s / k, pull) - h).clamp_length_max(g.size * 0.9);
        }
    }

    let mut nor = vec![Vec3::ZERO; pos.len()];
    // tono medio attorno a ogni vertice, per sfumare la pittura da un cubetto all'altro
    let mut tone = vec![(0.0f32, 0.0f32); pos.len()];
    let mut paint: Vec<Option<(u8, f32)>> = vec![None; g.cells.len()];
    for f in &faces {
        let [a, b, c, d] = f.v.map(|k| pos[k as usize]);
        let q = (c - a).cross(d - b);
        let (_, level) = *paint[f.cell].get_or_insert_with(|| {
            let c = g.cell_of(f.cell);
            let (row, level, fine) = brush(g, c, f.cell, openness(g, c));
            (row, level + (fine / 10.0).round())
        });
        for k in f.v {
            nor[k as usize] += q;
            if level < 8.0 {
                tone[k as usize].0 += level;
                tone[k as usize].1 += 1.0;
            }
        }
    }
    // quanto è pieno lo spazio attorno: 0.5 in piano, di più negli incavi
    let mut full = vec![0.0f32; pos.len()];
    for (k, q) in at.iter().enumerate() {
        let mut out = Vec3::ZERO;
        for o in around(IVec3::splat(-2), IVec3::ONE) {
            if g.get(*q + o) != 0 {
                full[k] += 1.0 / 64.0;
                out -= o.as_vec3() + 0.5;
            }
        }
        nor[k] = nor[k].normalize_or_zero() + out.normalize_or_zero() * 0.8;
    }

    let mut b = Buf::default();
    for f in &faces {
        let (row, level) = paint[f.cell].unwrap();
        let s = b.pos.len() as u32;
        for k in f.v.map(|k| k as usize) {
            let t = if level > 8.0 || tone[k].1 == 0.0 {
                level
            } else {
                level + (tone[k].0 / tone[k].1 - level) * if style == Style::Soft { 0.35 } else { 0.85 }
            };
            let face = if style == Style::Soft { 0.7 } else { 0.0 };
            b.vertex(
                pos[k],
                (nor[k].normalize_or(f.dir) + f.dir * face).normalize_or(f.dir),
                [row as f32, t, 0.0, g.size],
                full[k],
            );
        }
        b.idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]);
    }
    b.mesh()
}

/// Un cubetto sciolto, per schegge e scie.
pub fn bit(m: u8, level: f32) -> Mesh {
    let mut b = Buf::default();
    for d in DIRS {
        b.quad(d.as_vec3() * 0.5, d.abs(), 1.0, d.as_vec3().to_array(), [m as f32, level, 0.0, 0.04]);
    }
    b.mesh().unwrap()
}

/// Il terreno: il disegno lo fa lo shader.
pub fn ground(size: f32) -> Mesh {
    let mut b = Buf::default();
    b.quad(Vec3::ZERO, IVec3::Y, size, [0.0, 1.0, 0.0], [super::paint::GROUND as f32, 2.0, 0.0, 0.0]);
    b.mesh().unwrap()
}

/// Il cielo: una scatola enorme, colorata dallo shader secondo la direzione dello sguardo.
pub fn sky() -> Mesh {
    let mut b = Buf::default();
    for d in DIRS {
        b.quad(d.as_vec3() * 400.0, d.abs(), 800.0, [0.0, 1.0, 0.0], [0.0, 0.0, 0.0, -1.0]);
    }
    b.mesh().unwrap()
}

#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    /// Posizione nel pezzo e pienezza attorno: servono alla pittura fine e all'ombra negli incavi.
    uv: Vec<[f32; 2]>,
    uv_b: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
impl Buf {
    fn vertex(&mut self, p: Vec3, n: Vec3, col: [f32; 4], full: f32) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push(col);
        self.uv.push([p.x, p.y]);
        self.uv_b.push([p.z, full]);
    }
    fn quad(&mut self, mid: Vec3, axis: IVec3, size: f32, n: [f32; 3], col: [f32; 4]) {
        let h = size * 0.5;
        let (u, v) = if axis.x != 0 {
            (Vec3::Y, Vec3::Z)
        } else if axis.y != 0 {
            (Vec3::Z, Vec3::X)
        } else {
            (Vec3::X, Vec3::Y)
        };
        let s = self.pos.len() as u32;
        for (a, b) in [(-h, -h), (h, -h), (h, h), (-h, h)] {
            self.vertex(mid + u * a + v * b, n.into(), col, 0.5);
        }
        self.idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]);
    }
    fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.uv_b)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::model::{PARTS, build_part};

    /// La pelle fusa deve restare attaccata ai cubetti: quello che si vede è quello che si colpisce.
    #[test]
    fn pelle_aderente() {
        for style in [Style::Soft, Style::Smooth] {
            let t = std::time::Instant::now();
            for p in PARTS {
                let g = build_part(p);
                let m = fused(&g, style).unwrap();
                let pos = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                for v in pos {
                    let c = ((Vec3::from(*v) - g.origin) / g.size).floor().as_ivec3();
                    assert!(around(IVec3::NEG_ONE, IVec3::ONE).any(|o| g.get(c + o) != 0), "{p:?}: vertice nel vuoto");
                }
                let nor = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
                assert!(nor.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 1e-3));
            }
            println!("{style:?}: demone intero in {:?}", t.elapsed());
        }
    }
}
