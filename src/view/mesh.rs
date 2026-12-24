//! Da griglia di cubetti a mesh: solo le facce visibili, con ombra negli angoli.
use crate::sim::voxel::{DIRS, Grid, glows, hash3, mat};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

pub fn color(m: u8) -> [f32; 3] {
    match m {
        mat::PLATE => [0.80, 0.73, 0.60],
        mat::TAR => [0.15, 0.12, 0.14],
        mat::FLESH => [0.50, 0.06, 0.17],
        mat::BONE => [0.95, 0.90, 0.78],
        mat::CORE => [1.0, 0.16, 0.72],
        mat::EYE => [1.0, 0.22, 0.60],
        mat::SAC => [0.98, 0.20, 0.86],
        mat::MAW => [0.24, 0.02, 0.08],
        mat::STONE => [0.60, 0.57, 0.52],
        mat::STONE_B => [0.50, 0.48, 0.46],
        mat::MORTAR => [0.38, 0.36, 0.33],
        mat::SUIT => [0.10, 0.28, 0.35],
        mat::ARMOR => [0.84, 0.80, 0.71],
        mat::STRIPE => [0.96, 0.48, 0.10],
        mat::LEATHER => [0.34, 0.23, 0.14],
        mat::STEEL => [0.52, 0.54, 0.56],
        mat::HALO => [1.0, 0.72, 0.22],
        mat::VISOR => [1.0, 0.62, 0.18],
        _ => [0.12, 0.12, 0.13],
    }
}

/// (mesh illuminata, mesh che brilla)
pub fn build(g: &Grid) -> (Option<Mesh>, Option<Mesh>) {
    let mut out = [Buf::default(), Buf::default()];
    for i in g.solid() {
        let c = g.cell_of(i);
        let m = g.cells[i];
        let base = color(m);
        // variazione per cubetto, più scura dove è già stato colpito
        let v = 0.86 + 0.24 * hash3(c, 21);
        let v = v * (1.0 - 0.45 * g.wear[i].min(1.0));
        let lin = Color::srgb(base[0] * v, base[1] * v, base[2] * v).to_linear();
        let glow = glows(m);
        let buf = &mut out[glow as usize];
        for d in DIRS {
            if g.get(c + d) != 0 {
                continue;
            }
            let ax = if d.x != 0 {
                0
            } else if d.y != 0 {
                1
            } else {
                2
            };
            let (mut u, mut w) = (IVec3::ZERO, IVec3::ZERO);
            u[(ax + 1) % 3] = 1;
            w[(ax + 2) % 3] = 1;
            if d[ax] < 0 {
                std::mem::swap(&mut u, &mut w);
            }
            let front = c + d;
            let corner = g.origin + (c + d.max(IVec3::ZERO)).as_vec3() * g.size;
            let start = buf.pos.len() as u32;
            let mut ao = [0.0; 4];
            for (k, (a, b)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
                let (su, sw) = (u * (a * 2 - 1), w * (b * 2 - 1));
                let s1 = g.get(front + su) != 0;
                let s2 = g.get(front + sw) != 0;
                let cr = g.get(front + su + sw) != 0;
                let n = if s1 && s2 { 3 } else { s1 as i32 + s2 as i32 + cr as i32 };
                ao[k] = if glow { 1.0 } else { [1.0, 0.74, 0.55, 0.40][n as usize] };
                buf.pos.push((corner + (u * a + w * b).as_vec3() * g.size).to_array());
                buf.nor.push(d.as_vec3().to_array());
                buf.col.push([lin.red * ao[k], lin.green * ao[k], lin.blue * ao[k], 1.0]);
            }
            let q = if ao[0] + ao[2] >= ao[1] + ao[3] { [0, 1, 2, 0, 2, 3] } else { [1, 2, 3, 1, 3, 0] };
            buf.idx.extend(q.map(|k| start + k));
        }
    }
    let [a, b] = out;
    (a.mesh(), b.mesh())
}

#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Buf {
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
