//! Da griglia di cubetti a mesh dipinta, in tre costruzioni diverse.
use super::paint::{OCHRE, RUST};
use crate::sim::voxel::{DIRS, Grid, glows, hash3, mat};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub enum Style {
    /// Fette piatte su due assi: orizzontali come nel video, più quelle perpendicolari a X.
    Slices2,
    /// Fette su tutti e tre gli assi.
    Slices3,
    /// Fette su tre assi, con quelle orizzontali più in luce: niente buchi e strati leggibili.
    Layers,
    /// Cubetti pieni.
    Solid,
}
impl Style {
    /// `PURGERS_STILE` = a2, a3 oppure b; altrimenti strati in vista.
    pub fn from_env() -> Style {
        match std::env::var("PURGERS_STILE").as_deref() {
            Ok("a2") => Style::Slices2,
            Ok("a3") => Style::Slices3,
            Ok("b") => Style::Solid,
            _ => Style::Layers,
        }
    }
    pub fn next(self) -> Style {
        match self {
            Style::Slices3 => Style::Layers,
            Style::Layers => Style::Solid,
            Style::Solid => Style::Slices2,
            Style::Slices2 => Style::Slices3,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Style::Slices2 => "fette su due assi",
            Style::Slices3 => "fette su tre assi",
            Style::Layers => "fette su tre assi, strati in vista",
            Style::Solid => "cubetti pieni",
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

pub fn build(g: &Grid, style: Style) -> Option<Mesh> {
    // sulle grandi pareti piatte le fette diventano una grata: i muri restano pieni
    let style = if style == Style::Layers && g.size > 0.05 { Style::Solid } else { style };
    let mut b = Buf::default();
    let r = if g.size < 0.05 { 2 } else { 1 };
    for i in g.solid() {
        let c = g.cell_of(i);
        // quanto è esposto il cubetto e verso dove: una normale sola per tutto il cubetto,
        // così ogni cubetto è un pixel di un colore solo e non un cubo illuminato
        let mut open = 0;
        let mut n = Vec3::ZERO;
        let face = exposed(g, c);
        // le fette mostrano anche lo strato sotto la pelle, i cubetti no
        if !face && (style == Style::Solid || !DIRS.iter().any(|d| exposed(g, c + *d))) {
            continue;
        }
        for z in -r..=r {
            for y in -r..=r {
                for x in -r..=r {
                    let o = IVec3::new(x, y, z);
                    if g.get(c + o) == 0 {
                        n += o.as_vec3().normalize_or_zero();
                        open += (o.abs().max_element() == 1) as i32;
                    }
                }
            }
        }
        let n = n.normalize_or(Vec3::Y).to_array();
        let (row, level, fine) = brush(g, c, i, open);
        let col = [row as f32, level, fine, g.size];
        let mid = g.center(c);
        if style == Style::Solid {
            for d in DIRS {
                if g.get(c + d) == 0 {
                    b.quad(mid + d.as_vec3() * g.size * 0.5, d.abs(), g.size, n, col);
                }
            }
        } else {
            // le fette orizzontali prendono più luce: di sbieco si leggono come gradini
            let top = if style == Style::Layers { [col[0], level + 0.5, fine, g.size] } else { col };
            b.quad(mid, IVec3::Y, g.size, n, top);
            b.quad(mid, IVec3::X, g.size, n, col);
            match style {
                Style::Slices3 => b.quad(mid, IVec3::Z, g.size, n, col),
                Style::Layers => b.quad(mid, IVec3::Z, g.size, n, col),
                _ => {}
            }
        }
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
    idx: Vec<u32>,
}
impl Buf {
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
            self.pos.push((mid + u * a + v * b).to_array());
            self.nor.push(n);
            self.col.push(col);
        }
        self.idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]);
    }
    fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}
