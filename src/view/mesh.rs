//! Dalla griglia nascosta alla superficie che si vede: sfaccettata, come pietra scalpellata.
//! Metodo "surface nets": un vertice per ogni gruppo di otto cubetti attraversato dal bordo.
use super::skin::GROUND;
use crate::sim::matter::{Break, of};
use crate::sim::voxel::{Grid, is_stone, mat};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Quanto la forma segue i cubetti: 0 = curva continua, 1 = tagli netti a 45 e 90 gradi.
/// Le cose lavorate sono squadrate; i corpi seguono la curva vera, a faccette.
const CUT: [f32; 2] = [0.08, 0.55];
/// Quanto restano vivi gli spigoli dove la materia non è lavorata o è rotta.
const EDGE: [f32; 2] = [0.0, 0.4];

fn block(lo: i32, hi: i32) -> impl Iterator<Item = IVec3> {
    (lo..=hi).flat_map(move |z| (lo..=hi).flat_map(move |y| (lo..=hi).map(move |x| IVec3::new(x, y, z))))
}

struct Vert {
    pos: Vec3,
    /// Sta su una rottura.
    torn: bool,
    /// Pienezza attorno: 0.5 in piano, meno sugli spigoli, di più negli incavi.
    occl: f32,
    /// Quanto conta ogni materiale qui attorno.
    mats: [(u8, f32); 4],
}

/// Materie lavorate: da intere hanno spigoli vivi, rotte diventano scheggiate come le altre.
fn crisp(g: &Grid, c: IVec3) -> bool {
    let m = g.get(c);
    m == 0 || g.hurt(c) < 0.02 && made(m)
}
fn made(m: u8) -> bool {
    is_stone(m) || matches!(m, mat::EARTH..=mat::EMBER)
}

/// I vertici stanno nelle coordinate del pezzo intatto: l'entità va spostata di `-g.home`.
/// Il vetro si vede attraverso, quindi ha una mesh a parte (`glass`).
pub fn build(g: &Grid, glass: bool) -> Option<Mesh> {
    let kind = made(g.main()) as usize;
    let (cut, soft) = (CUT[kind], EDGE[kind]);
    // densità con un bordo vuoto di due celle attorno
    let n = g.dims + 4;
    let at = |c: IVec3| (c.x + n.x * (c.y + n.y * c.z)) as usize;
    let mut dens = vec![0.0f32; (n.x * n.y * n.z) as usize];
    for i in 0..g.cells.len() {
        let m = g.cells[i];
        if m == 0 || (m == mat::GLASS) == glass {
            let c = g.cell_of(i);
            dens[at(c + 2)] = g.density(c) * (1.0 - cut) + (m != 0) as u8 as f32 * cut;
        }
    }
    let d = |c: IVec3| dens[at(c)];

    let mut ids = vec![u32::MAX; dens.len()];
    let mut verts: Vec<Vert> = vec![];
    for z in 1..n.z - 2 {
        for y in 1..n.y - 2 {
            for x in 1..n.x - 2 {
                let b = IVec3::new(x, y, z);
                let v: [f32; 8] = std::array::from_fn(|k| d(b + corner(k)));
                let inside = v.iter().filter(|v| **v > 0.5).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut hits) = (Vec3::ZERO, 0.0);
                // media per asse: su una scatola cade esattamente sullo spigolo
                let (mut axis, mut each) = (Vec3::ZERO, Vec3::ZERO);
                for (i, j) in EDGES {
                    if (v[i] > 0.5) != (v[j] > 0.5) {
                        let t = (0.5 - v[i]) / (v[j] - v[i]);
                        sum += corner(i).as_vec3().lerp(corner(j).as_vec3(), t);
                        hits += 1.0;
                        let a = (corner(j) - corner(i)).as_vec3();
                        axis += a * t;
                        each += a;
                    }
                }
                ids[at(b)] = verts.len() as u32;
                let mean = sum / hits;
                let edge = Vec3::from_array([0, 1, 2].map(|a| if each[a] > 0.0 { axis[a] / each[a] } else { mean[a] }));
                let sharp = if (0..8).all(|k| crisp(g, b - 2 + corner(k))) { 1.0 } else { soft };
                let bend = (0..8).map(|k| g.bent(b - 2 + corner(k))).sum::<Vec3>() / inside as f32;
                let torn = (0..8).any(|k| g.hurt(b - 2 + corner(k)) >= 0.02);
                verts.push(Vert {
                    torn,
                    // il centro del cubetto c sta a c + 0.5; qui l'indice è spostato di 2
                    pos: g.origin + (b.as_vec3() - 1.5 + mean.lerp(edge, sharp) + bend) * g.size,
                    occl: occlusion(g, b - 1),
                    mats: blend(g, b - 2),
                });
            }
        }
    }

    // una faccia per ogni coppia di vicini divisi dal bordo
    let mut quads: Vec<[u32; 4]> = vec![];
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let c = IVec3::new(x, y, z);
                let here = d(c) > 0.5;
                for (a, u, w) in
                    [(IVec3::X, IVec3::Y, IVec3::Z), (IVec3::Y, IVec3::Z, IVec3::X), (IVec3::Z, IVec3::X, IVec3::Y)]
                {
                    if c.dot(a) + 1 >= n.dot(a) || here == (d(c + a) > 0.5) {
                        continue;
                    }
                    let q = [c - u - w, c - w, c, c - u].map(|q| ids[at(q)]);
                    quads.push(if here { q } else { [q[0], q[3], q[2], q[1]] });
                }
            }
        }
    }
    if quads.is_empty() {
        return None;
    }

    // le rotture diventano piani inclinati invece di gradini; i bordi intatti non si muovono
    for _ in 0..2 {
        let mut near = vec![(Vec3::ZERO, 0.0f32); verts.len()];
        for q in &quads {
            for k in 0..4 {
                let (a, b) = (q[k] as usize, q[(k + 1) % 4] as usize);
                for (a, b) in [(a, b), (b, a)] {
                    near[a].0 += verts[b].pos;
                    near[a].1 += 1.0;
                }
            }
        }
        for (v, (sum, n)) in verts.iter_mut().zip(near).filter(|(v, _)| v.torn) {
            v.pos = v.pos.lerp(sum / n, 0.6);
        }
    }

    let mut face = Vec::with_capacity(quads.len());
    for q in &quads {
        let p = q.map(|k| verts[k as usize].pos);
        let f = (p[2] - p[0]).cross(p[3] - p[1]);
        face.push(f.normalize_or(Vec3::Y));
    }
    let mut b = Buf::default();
    for (q, f) in quads.iter().zip(face) {
        let v = q.map(|k| &verts[k as usize]);
        let ids = strongest(&v);
        let s = b.pos.len() as u32;
        for v in v {
            if glass {
                b.pane(v.pos + g.home, f);
                continue;
            }
            let w = ids.map(|m| v.mats.iter().find(|x| x.0 == m).map_or(0.0, |x| x.1));
            let sum = (w[0] + w[1] + w[2]).max(1e-4);
            b.vertex(v.pos + g.home, f, ids, [w[1] / sum, w[2] / sum], v.occl);
        }
        // taglio il quadrato lungo la diagonale più corta: meno denti di sega
        let p = v.map(|v| v.pos);
        if p[0].distance_squared(p[2]) <= p[1].distance_squared(p[3]) {
            b.idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]);
        } else {
            b.idx.extend([s + 1, s + 2, s + 3, s + 1, s + 3, s]);
        }
    }
    b.mesh()
}

fn corner(k: usize) -> IVec3 {
    IVec3::new(k as i32 & 1, k as i32 >> 1 & 1, k as i32 >> 2)
}
const EDGES: [(usize, usize); 12] =
    [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];

/// `q` è l'angolo comune agli otto cubetti. Vicino conto tutto; lontano solo qualche punto per gli incavi larghi.
fn occlusion(g: &Grid, q: IVec3) -> f32 {
    let near = block(-2, 1).filter(|o| g.get(q + *o) != 0).count() as f32 / 64.0;
    let far = block(-1, 1).filter(|o| *o != IVec3::ZERO && g.get(q + *o * 5) != 0).count() as f32 / 26.0;
    // le crepe scuriscono la superficie prima che il blocco si stacchi
    let hurt = block(-1, 0).map(|o| g.hurt(q + o).min(1.0)).sum::<f32>() / 8.0;
    near + (far - 0.5).max(0.0) * 0.6 + hurt * 0.14
}

/// I quattro materiali più presenti attorno a un vertice; `b` è il primo degli otto cubetti.
fn blend(g: &Grid, b: IVec3) -> [(u8, f32); 4] {
    let mut out = [(0u8, 0.0f32); 4];
    for o in block(-1, 2) {
        let c = b + o;
        let m = match g.get(c) {
            0 => continue,
            // mattoni e malta li disegna lo shader
            m if is_stone(m) => mat::STONE,
            m => m,
        };
        let w = (-1.1 * (o.as_vec3() - 0.5).length_squared()).exp();
        // attorno alle ferite la corazza è sporca di sangue
        let blood = if matches!(m, mat::PLATE | mat::TAR | mat::BONE) { g.hurt(c).min(0.75) } else { 0.0 };
        for (m, w) in [(m, w * (1.0 - blood)), (mat::FLESH, w * blood)] {
            if w > 0.0
                && let Some(s) = out.iter_mut().find(|s| s.0 == m || s.0 == 0)
            {
                *s = (m, s.1 + w);
            }
        }
    }
    out
}

/// I tre materiali comuni a una faccia, in ordine di numero così le facce vicine concordano.
fn strongest(v: &[&Vert; 4]) -> [u8; 3] {
    let mut sum: Vec<(u8, f32)> = vec![];
    for (m, w) in v.iter().flat_map(|v| v.mats).filter(|x| x.0 != 0) {
        match sum.iter_mut().find(|s| s.0 == m) {
            Some(s) => s.1 += w,
            None => sum.push((m, w)),
        }
    }
    sum.sort_by(|a, b| b.1.total_cmp(&a.1));
    let first = sum.first().map_or(1, |s| s.0);
    let mut ids = std::array::from_fn(|k| sum.get(k).map_or(first, |s| s.0));
    ids.sort_unstable();
    // un numero ripetuto non deve contare due volte
    if ids[1] == ids[2] {
        ids[2] = 0;
    }
    if ids[0] == ids[1] {
        ids[1] = 0;
    }
    ids
}

/// Scheggia irregolare a facce piatte, con le proporzioni della sua materia.
pub fn shard(m: u8, seed: u32) -> Mesh {
    let shape = match of(m).kind {
        Break::Splinter => vec3(3.2, 0.45, 0.35),
        Break::Shatter => vec3(1.3, 1.0, 0.10),
        Break::Bend => vec3(1.2, 0.8, 0.18),
        Break::Crumble => Vec3::splat(0.55),
        _ => vec3(1.0, 0.7, 0.5),
    };
    let r = |k: i32| crate::sim::voxel::hash3(IVec3::new(k, 3, 1), seed) - 0.5;
    let p: [Vec3; 6] = std::array::from_fn(|k| {
        let d = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z][k];
        let k = k as i32 * 3;
        d * (0.55 + 0.5 * r(k + 40)) * shape + vec3(r(k), r(k + 1), r(k + 2)) * 0.35 * shape.min(Vec3::ONE)
    });
    let mut b = Buf::default();
    for (i, j, k) in [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)] {
        let n = (p[j] - p[i]).cross(p[k] - p[i]).normalize_or(Vec3::Y);
        let s = b.pos.len() as u32;
        for v in [p[i], p[j], p[k]] {
            b.vertex(v, n, [m, 0, 0], [0.0; 2], 0.45);
        }
        b.idx.extend([s, s + 1, s + 2]);
    }
    b.mesh().unwrap()
}

/// Il terreno: rilievo e sabbia li fa lo shader.
pub fn ground(size: f32) -> Mesh {
    let mut b = Buf::default();
    let h = size * 0.5;
    for (x, z) in [(-h, -h), (-h, h), (h, h), (h, -h)] {
        b.vertex(vec3(x, 0.0, z), Vec3::Y, [GROUND, 0, 0], [0.0; 2], 0.5);
    }
    b.idx.extend([0, 1, 2, 0, 2, 3]);
    b.mesh().unwrap()
}

#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    /// I tre materiali e la pienezza attorno.
    col: Vec<[f32; 4]>,
    /// Peso del secondo e del terzo materiale.
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
impl Buf {
    /// Vertice di vetro: qui il colore è un colore vero.
    fn pane(&mut self, p: Vec3, n: Vec3) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push([1.0; 4]);
        self.uv.push([0.0; 2]);
    }
    fn vertex(&mut self, p: Vec3, n: Vec3, m: [u8; 3], w: [f32; 2], occl: f32) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push([m[0] as f32, m[1] as f32, m[2] as f32, occl]);
        self.uv.push(w);
    }
    fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::model::{PARTS, build_part};

    /// La superficie deve stare attaccata ai cubetti: quello che si vede è quello che si colpisce.
    #[test]
    fn superficie_aderente() {
        let mut parts = PARTS.map(build_part);
        parts[0].carve(vec3(0.2, 0.6, -0.4), 0.25, 3.0);
        for g in parts {
            let m = build(&g, false).unwrap();
            for v in m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap() {
                let c = ((Vec3::from(*v) - g.origin) / g.size).floor().as_ivec3();
                assert!(block(-1, 1).any(|o| g.get(c + o) != 0), "vertice nel vuoto");
            }
        }
    }
}
