//! Dalla griglia nascosta alla superficie che si vede.
//! Metodo "surface nets": un vertice per ogni gruppo di otto cubetti attraversato dal bordo. Poi la forma si
//! distende e la luce scorre continua da una faccia all'altra; si interrompe solo sugli spigoli veri.
use super::skin::GROUND;
use crate::sim::Body;
use crate::sim::matter::{Break, of};
use crate::sim::voxel::{Grid, is_stone, mat};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool};
use std::collections::HashMap;

/// Quanto la forma delle cose lavorate segue i cubetti: 0 = curva continua, 1 = tagli netti a 45 e 90 gradi.
const CUT: f32 = 0.55;
/// Quanto restano vivi gli spigoli delle cose lavorate dove sono rotte.
const EDGE: f32 = 0.4;
/// Passate che distendono la superficie; la sabbia ne prende una in più.
const RELAX: usize = 4;
/// Cubetti attorno a un blocco che possono cambiarne la superficie; la sabbia sfumata ne guarda qualcuno in più.
fn reach(g: &Grid) -> i32 {
    RELAX as i32 + if g.cells.contains(&mat::EARTH) { 7 } else { 4 }
}
/// Lato, in cubetti, dei blocchi rifatti uno per uno.
pub const BLOCK: i32 = 20;

fn block(lo: i32, hi: i32) -> impl Iterator<Item = IVec3> {
    (lo..=hi).flat_map(move |z| (lo..=hi).flat_map(move |y| (lo..=hi).map(move |x| IVec3::new(x, y, z))))
}

struct Vert {
    pos: Vec3,
    /// Primo degli otto cubetti attorno.
    cell: IVec3,
    /// Quanto si distende: 0 = fermo, sta su qualcosa di intatto e squadrato.
    soft: f32,
    sand: bool,
    /// Coseno dell'angolo oltre il quale uno spigolo resta vivo.
    crease: f32,
    /// Quanto è rotto qui, 0..1: lo shader ci mette la grana della frattura.
    torn: f32,
}
struct Paint {
    /// Pienezza attorno: 0.5 in piano, meno sugli spigoli, di più negli incavi.
    occl: f32,
    /// Quanto conta ogni materiale qui attorno.
    mats: [(u8, f32); 4],
}

/// Materie lavorate: da intere hanno spigoli vivi.
fn made(m: u8) -> bool {
    is_stone(m) || matches!(m, mat::CONCRETE..=mat::IRON)
}
fn crisp(g: &Grid, c: IVec3) -> bool {
    let m = g.get(c);
    // anche il vuoto conta: se lì c'era qualcosa, questo è un taglio
    g.hurt(c) < 0.02 && (m == 0 || made(m))
}

/// Tutta la superficie in una mesh sola.
pub fn build(g: &Grid, glass: bool) -> Option<Mesh> {
    region(g, glass, IVec3::ZERO, g.dims)
}

/// I blocchi in cui si divide una griglia: angolo e fine.
pub fn blocks(g: &Grid) -> Vec<(IVec3, IVec3)> {
    let n = (g.dims + BLOCK - 1) / BLOCK;
    (0..n.x * n.y * n.z)
        .map(|k| IVec3::new(k % n.x, k / n.x % n.y, k / (n.x * n.y)) * BLOCK)
        .map(|lo| (lo, (lo + BLOCK).min(g.dims)))
        .collect()
}

/// Quali blocchi sono cambiati rispetto a prima.
pub fn stale(g: &Grid, old: &Grid) -> Vec<bool> {
    let list = blocks(g);
    if g.dims != old.dims {
        return vec![true; list.len()];
    }
    let mut out = vec![false; list.len()];
    let n = (g.dims + BLOCK - 1) / BLOCK;
    let reach = reach(g);
    let mut last = IVec3::MIN;
    for i in g.changes(old) {
        // cubetti cambiati in fila toccano gli stessi blocchi
        let c = g.cell_of(i) / 2;
        if c == last {
            continue;
        }
        last = c;
        let lo = (c * 2 - reach).max(IVec3::ZERO) / BLOCK;
        let hi = ((c * 2 + 1 + reach) / BLOCK).min(n - 1);
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    out[(x + n.x * (y + n.y * z)) as usize] = true;
                }
            }
        }
    }
    out
}

/// La superficie di un blocco. I vertici stanno nelle coordinate del pezzo intatto: l'entità va spostata di `-g.home`.
/// Attorno al blocco si calcola un margine, così i blocchi vicini combaciano senza giunture.
/// Il vetro si vede attraverso, quindi ha una mesh a parte (`glass`).
pub fn region(g: &Grid, glass: bool, lo: IVec3, hi: IVec3) -> Option<Mesh> {
    let reach = reach(g);
    let base = lo - reach;
    let n = hi - lo + 2 * reach;
    let at = |c: IVec3| (c.x + n.x * (c.y + n.y * c.z)) as usize;
    let mut dens = vec![0.0f32; (n.x * n.y * n.z) as usize];
    let (from, to) = (base.max(IVec3::ZERO), (base + n).min(g.dims));
    let mut any = false;
    for z in from.z..to.z {
        for y in from.y..to.y {
            for x in from.x..to.x {
                let c = IVec3::new(x, y, z);
                let m = g.get(c);
                if m == 0 || (m == mat::GLASS) == glass {
                    // il vuoto accanto a una cosa lavorata è vuoto e basta
                    let cut = if m == 0 && !square(g, c) || m != 0 && !made(m) { 0.0 } else { CUT };
                    dens[at(c - base)] = g.density(c) * (1.0 - cut) + (m != 0) as u8 as f32 * cut;
                    any |= m != 0;
                }
            }
        }
    }
    if !any {
        return None;
    }
    if !glass && g.cells.contains(&mat::EARTH) {
        heap(g, base, n, &mut dens);
    }
    let d = |c: IVec3| dens[at(c)];

    let mut ids = vec![u32::MAX; dens.len()];
    let mut verts: Vec<Vert> = vec![];
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let b = IVec3::new(x, y, z);
                let v: [f32; 8] = std::array::from_fn(|k| d(b + corner(k)));
                let inside = v.iter().filter(|v| **v > 0.5).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                ids[at(b)] = verts.len() as u32;
                verts.push(vert(g, b + base, &v, inside));
            }
        }
    }

    // una faccia per ogni coppia di vicini divisi dal bordo; `mine` se tocca a questo blocco
    let first = IVec3::from_array([0, 1, 2].map(|a| if lo[a] == 0 { -1 } else { lo[a] }));
    let mut quads: Vec<[u32; 4]> = vec![];
    let mut mine: Vec<bool> = vec![];
    let mut own = false;
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let c = IVec3::new(x, y, z);
                let here = d(c) > 0.5;
                for (a, u, w) in
                    [(IVec3::X, IVec3::Y, IVec3::Z), (IVec3::Y, IVec3::Z, IVec3::X), (IVec3::Z, IVec3::X, IVec3::Y)]
                {
                    if here == (d(c + a) > 0.5) {
                        continue;
                    }
                    let q = [c - u - w, c - w, c, c - u].map(|q| ids[at(q)]);
                    if q.contains(&u32::MAX) {
                        continue;
                    }
                    quads.push(if here { q } else { [q[0], q[3], q[2], q[1]] });
                    let c = c + base;
                    mine.push(c.cmpge(first).all() && c.cmplt(hi).all());
                    own |= mine[mine.len() - 1];
                }
            }
        }
    }
    if !own {
        return None;
    }

    relax(&mut verts, &quads);
    let flat: Vec<Vec3> = quads
        .iter()
        .map(|q| {
            let p = q.map(|k| verts[k as usize].pos);
            (p[2] - p[0]).cross(p[3] - p[1])
        })
        .collect();
    let fan = Fan::new(&quads, verts.len());
    let crease: Vec<f32> =
        quads.iter().map(|q| q.iter().map(|&k| verts[k as usize].crease).sum::<f32>() / 4.0).collect();
    // ogni faccia si allinea alle vicine che guardano quasi dove guarda lei: spariscono i gradini, restano gli spigoli
    let even: Vec<Vec3> = (0..quads.len())
        .map(|f| {
            let mut sum = Vec3::ZERO;
            for k in quads[f] {
                sum += fan.blend(k, f, &flat, &crease);
            }
            sum.normalize_or(flat[f].normalize_or(Vec3::Y)) * flat[f].length()
        })
        .collect();

    let mut paint: Vec<Option<Paint>> = verts.iter().map(|_| None).collect();
    let mut b = Buf::default();
    for (f, q) in quads.iter().enumerate().filter(|(f, _)| mine[*f]) {
        let nor = q.map(|k| fan.blend(k, f, &even, &crease).normalize_or(Vec3::Y));
        let v = q.map(|k| &verts[k as usize]);
        let s = b.pos.len() as u32;
        if glass {
            for (v, n) in v.iter().zip(nor) {
                b.pane(v.pos + g.home, n);
            }
        } else {
            for k in q {
                let c = verts[*k as usize].cell;
                paint[*k as usize].get_or_insert_with(|| Paint {
                    // tra i granelli non ci sono incavi: le ombre le fa la forma del mucchio
                    occl: if verts[*k as usize].sand { 0.5 } else { occlusion(g, c + 1) },
                    mats: blend(g, c),
                });
            }
            let coat = q.map(|k| paint[k as usize].as_ref().unwrap());
            let ids = strongest(&coat);
            for k in 0..4 {
                let w = ids.map(|m| coat[k].mats.iter().find(|x| x.0 == m).map_or(0.0, |x| x.1));
                let sum = (w[0] + w[1] + w[2]).max(1e-4);
                b.vertex(v[k].pos + g.home, nor[k], ids, [w[1] / sum, w[2] / sum], coat[k].occl, v[k].torn);
            }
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

/// Il vuoto `c` confina con qualcosa di lavorato.
fn square(g: &Grid, c: IVec3) -> bool {
    crate::sim::voxel::DIRS.iter().any(|d| made(g.get(c + *d)))
}

/// I cubetti di sabbia sono pieni o vuoti: un pendio sarebbe una scala. Sfumando il pieno diventa un mucchio.
fn heap(g: &Grid, base: IVec3, n: IVec3, dens: &mut [f32]) {
    let cell = |i: usize| {
        let i = i as i32;
        base + IVec3::new(i % n.x, i / n.x % n.y, i / (n.x * n.y))
    };
    // sotto la struttura c'è il terreno: la sabbia ci si appoggia senza ritirarsi
    let mut full: Vec<f32> = (0..dens.len())
        .map(|i| {
            let c = cell(i);
            (g.get(c) != 0 || c.y < 0) as i32 as f32
        })
        .collect();
    let mut near: Vec<f32> = (0..dens.len()).map(|i| (g.get(cell(i)) == mat::EARTH) as i32 as f32).collect();
    for step in [1, n.x, n.x * n.y].map(|s| s as usize) {
        for v in [&mut full, &mut near] {
            for _ in 0..3 {
                let old = v.clone();
                for i in step..old.len() - step {
                    v[i] = 0.25 * old[i - step] + 0.5 * old[i] + 0.25 * old[i + step];
                }
            }
        }
    }
    for i in 0..dens.len() {
        let m = g.get(cell(i));
        if m == mat::EARTH || m == 0 && near[i] > 0.05 && cell(i).y >= 0 {
            dens[i] = full[i];
        }
    }
}

fn vert(g: &Grid, cell: IVec3, v: &[f32; 8], inside: usize) -> Vert {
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
    let mean = sum / hits;
    let edge = Vec3::from_array([0, 1, 2].map(|a| if each[a] > 0.0 { axis[a] / each[a] } else { mean[a] }));
    let around: [IVec3; 8] = std::array::from_fn(|k| cell + corner(k));
    let whole = around.iter().all(|c| crisp(g, *c));
    let solid = around.iter().any(|c| made(g.get(*c)));
    let sand = around.iter().any(|c| g.get(*c) == mat::EARTH);
    let torn = around.iter().map(|c| (g.hurt(*c) * 3.0).min(1.0)).sum::<f32>() / 8.0;
    let sharp = if whole { 1.0 } else { EDGE * solid as i32 as f32 };
    let bend = around.iter().map(|c| g.bent(*c)).sum::<Vec3>() / inside as f32;
    // le rotture della pietra tengono qualche spigolo, la carne e la sabbia quasi nessuno
    let (soft, crease) = match (whole, solid) {
        (true, _) => (0.0, 0.80),
        (_, true) => (0.6, 0.45),
        _ => (0.55, if sand { -0.3 } else { 0.10 }),
    };
    Vert {
        pos: g.origin + (cell.as_vec3() + 0.5 + mean.lerp(edge, sharp) + bend) * g.size,
        cell,
        soft,
        sand,
        crease,
        torn,
    }
}

/// Distende la superficie. Le passate pari spingono in fuori quanto le dispari tirano in dentro: le punte non si ritirano.
fn relax(verts: &mut [Vert], quads: &[[u32; 4]]) {
    if verts.iter().all(|v| v.soft == 0.0) {
        return;
    }
    for pass in 0..RELAX {
        let mut near = vec![(Vec3::ZERO, 0.0f32); verts.len()];
        for q in quads {
            for k in 0..4 {
                let (a, b) = (q[k] as usize, q[(k + 1) % 4] as usize);
                for (a, b) in [(a, b), (b, a)] {
                    near[a].0 += verts[b].pos;
                    near[a].1 += 1.0;
                }
            }
        }
        for (v, (sum, n)) in verts.iter_mut().zip(near) {
            // la sabbia non ha punte da salvare: si stende e basta
            let k = if v.sand || pass % 2 == 0 { v.soft } else { -v.soft * 0.92 };
            if n > 0.0 {
                v.pos += (sum / n - v.pos) * k;
            }
        }
    }
}

/// Le facce attorno a ogni vertice.
struct Fan {
    start: Vec<u32>,
    faces: Vec<u32>,
}
impl Fan {
    fn new(quads: &[[u32; 4]], verts: usize) -> Fan {
        let mut start = vec![0u32; verts + 1];
        quads.iter().flatten().for_each(|&k| start[k as usize + 1] += 1);
        for k in 0..verts {
            start[k + 1] += start[k];
        }
        let mut next = start.clone();
        let mut faces = vec![0; quads.len() * 4];
        for (f, q) in quads.iter().enumerate() {
            for &k in q {
                faces[next[k as usize] as usize] = f as u32;
                next[k as usize] += 1;
            }
        }
        Fan { start, faces }
    }
    /// Verso medio delle facce attorno a `k` che non formano uno spigolo con la faccia `f`.
    fn blend(&self, k: u32, f: usize, nor: &[Vec3], crease: &[f32]) -> Vec3 {
        let me = nor[f].normalize_or_zero();
        let around = &self.faces[self.start[k as usize] as usize..self.start[k as usize + 1] as usize];
        let mut sum = Vec3::ZERO;
        for &j in around {
            let n = nor[j as usize];
            let c = n.normalize_or_zero().dot(me);
            let lim = (crease[f] + crease[j as usize]) * 0.5;
            // pesa meno chi è vicino al limite: niente scatti tra un punto e il prossimo
            sum += n * ((c - lim) / (0.25 * (1.0 - lim))).clamp(0.0, 1.0);
        }
        sum
    }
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
fn strongest(v: &[&Paint; 4]) -> [u8; 3] {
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
    let round = match of(m).kind {
        Break::Crumble | Break::Pulp => 1.0,
        Break::Chunk => 0.6,
        _ => 0.0,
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
            // granelli e brandelli sono tondi, i sassi smussati, schegge e lastre hanno facce
            let n = n.lerp((v / shape).normalize_or(n), round).normalize_or(n);
            b.vertex(v, n, [m, 0, 0], [0.0; 2], 0.45, 1.0);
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
        b.vertex(vec3(x, 0.0, z), Vec3::Y, [GROUND, 0, 0], [0.0; 2], 0.5, 0.0);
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
    /// x quanto è rotto.
    torn: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
impl Buf {
    /// Vertice di vetro: qui il colore è un colore vero.
    fn pane(&mut self, p: Vec3, n: Vec3) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push([1.0; 4]);
        self.uv.push([0.0; 2]);
        self.torn.push([0.0; 2]);
    }
    fn vertex(&mut self, p: Vec3, n: Vec3, m: [u8; 3], w: [f32; 2], occl: f32, torn: f32) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push([m[0] as f32, m[1] as f32, m[2] as f32, occl]);
        self.uv.push(w);
        self.torn.push([torn, 0.0]);
    }
    fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.torn)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}

/// Com'era un pezzo l'ultima volta che ne ho fatto la superficie.
pub struct Shape {
    grid: Grid,
    /// Quando.
    time: f32,
}
impl Shape {
    pub fn home(&self) -> Vec3 {
        self.grid.home
    }
}
/// Una superficie nuova: pezzo, blocco, vetro, mesh (niente se il blocco è rimasto vuoto).
pub struct Fresh {
    pub id: u32,
    pub block: usize,
    pub glass: bool,
    pub mesh: Option<Mesh>,
}

/// Rifà solo i blocchi cambiati, tutti insieme su più processori.
pub fn refresh<'a>(bodies: impl Iterator<Item = &'a Body>, seen: &mut HashMap<u32, Shape>, time: f32) -> Vec<Fresh> {
    let mut jobs = vec![];
    for b in bodies {
        let g = &b.grid;
        let old = seen.get(&b.id);
        if let Some(o) = old {
            // braci e cenere possono aspettare qualche fotogramma, i colpi no
            let slow = g.soot != o.grid.soot && (time - o.time).abs() > 0.12;
            if g.rev == o.grid.rev && !slow {
                continue;
            }
        }
        let stale = old.map(|o| stale(g, &o.grid));
        for (k, (lo, hi)) in blocks(g).into_iter().enumerate() {
            if stale.as_ref().is_none_or(|s| s[k]) {
                jobs.push((b.id, k, false, g, lo, hi));
                if g.cells.contains(&mat::GLASS) || old.is_some_and(|o| o.grid.cells.contains(&mat::GLASS)) {
                    jobs.push((b.id, k, true, g, lo, hi));
                }
            }
        }
        seen.insert(b.id, Shape { grid: g.clone(), time });
    }
    ComputeTaskPool::get_or_init(TaskPool::default).scope(|s| {
        for (id, block, glass, g, lo, hi) in jobs {
            s.spawn(async move { Fresh { id, block, glass, mesh: region(g, glass, lo, hi) } });
        }
    })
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

    /// I blocchi, messi insieme, devono dare la stessa superficie della mesh intera: niente giunture.
    #[test]
    fn i_blocchi_combaciano() {
        let points = |m: Option<Mesh>| -> Vec<[i32; 6]> {
            let Some(m) = m else { return vec![] };
            let get = |a| m.attribute(a).unwrap().as_float3().unwrap().to_vec();
            let (p, n) = (get(Mesh::ATTRIBUTE_POSITION), get(Mesh::ATTRIBUTE_NORMAL));
            p.iter()
                .zip(n)
                .map(|(p, n)| std::array::from_fn(|k| if k < 3 { p[k] * 2e3 } else { n[k - 3] * 50.0 }.round() as i32))
                .collect()
        };
        for mut g in [crate::sim::prop::shed(), crate::sim::prop::sandbox()] {
            g.carve(vec3(1.6, 1.7, 1.6), 0.4, 3.0);
            g.carve(vec3(1.6, 0.5, 2.6), 0.4, 3.0);
            let mut whole = points(build(&g, false));
            let mut parts: Vec<_> = blocks(&g).into_iter().flat_map(|(a, b)| points(region(&g, false, a, b))).collect();
            assert!(blocks(&g).len() > 4);
            whole.sort_unstable();
            parts.sort_unstable();
            assert_eq!(whole.len(), parts.len());
            let off = whole.iter().zip(&parts).filter(|(a, b)| (0..3).any(|k| (a[k] - b[k]).abs() > 1)).count();
            assert!(off * 1000 < whole.len(), "{off} punti diversi su {}", whole.len());
        }
    }

    /// Un solo numero rotto in una mesh annerisce tutto lo schermo.
    #[test]
    fn niente_numeri_rotti() {
        use crate::sim::{BLAST, Input, Out, SLUG, World, demon::Mode};
        let mut w = World::range(Mode::Dummy, 1);
        for x in [4.0, 4.4, 4.8] {
            w.strike(11, vec3(x, 0.5, -8.9), Vec3::NEG_Z, &SLUG);
        }
        for k in 0..8 {
            w.strike(
                k,
                vec3(-9.3 + k as f32 * 2.4 + 0.6, 0.6, -2.1),
                Vec3::NEG_Z,
                if k % 2 == 0 { &SLUG } else { &BLAST },
            );
        }
        w.blast(vec3(10.0, 1.0, -9.0), &mut Out::default());
        for s in 0..6 {
            for b in w.bodies() {
                for m in [build(&b.grid, false), build(&b.grid, true)].into_iter().flatten() {
                    for a in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
                        for v in m.attribute(a).unwrap().as_float3().unwrap() {
                            let v = Vec3::from(*v);
                            let ok =
                                v.is_finite() && (a.id != Mesh::ATTRIBUTE_NORMAL.id || (v.length() - 1.0).abs() < 0.01);
                            assert!(ok, "passo {s}, pezzo {} ({:?}): {} {v}", b.id, b.grid.main(), a.name);
                        }
                    }
                }
            }
            for _ in 0..30 {
                w.step(&[Input::default()]);
            }
        }
    }

    /// Quanto costa il fuoco a ogni fotogramma: simulazione, e superfici da rifare.
    #[test]
    fn costo_del_fuoco() {
        use crate::sim::{FLAME, World, demon::Mode};
        let mut w = World::range(Mode::Dummy, 1);
        let mut seen: HashMap<u32, Shape> = default();
        for s in 0..5 {
            let (mut sim, mut worst, mut draw, mut peak, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0);
            for f in 0..120 {
                if f % 3 == 0 && s < 3 {
                    w.strike(8, vec3(-8.6 + f as f32 * 0.01, 2.4, -8.15), Vec3::NEG_Z, &FLAME);
                }
                let t = std::time::Instant::now();
                w.step(&[crate::sim::Input::default()]);
                let a = t.elapsed().as_secs_f32() * 1000.0;
                let t = std::time::Instant::now();
                n += refresh(w.bodies(), &mut seen, w.time).len() * ((s, f) != (0, 0)) as usize;
                let b = t.elapsed().as_secs_f32() * 1000.0;
                (sim, worst, draw, peak) = (sim + a, worst.max(a), draw + b, peak.max(b));
            }
            println!(
                "FUOCO {}-{} s: simulazione {:.1} ms (picco {worst:.1}), superfici {:.1} ms (picco {peak:.1}), rifatte {n}, eventi {}",
                s * 2,
                s * 2 + 2,
                sim / 120.0,
                draw / 120.0,
                w.ev.len()
            );
            w.ev.clear();
        }
    }
}
