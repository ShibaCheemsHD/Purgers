//! Superfici più leggere per ciò che è lontano: con trenta nemici in vista ogni triangolo più piccolo di un pixel è sprecato.
use crate::sim::voxel::mat;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as Values};
use bevy::prelude::*;
use bevy::platform::collections::{HashMap, HashSet};

/// Quante versioni ridotte ha una superficie.
pub const LESS: usize = 5;
pub type Less = [Option<Mesh>; LESS];
/// Da che distanza si usa ogni versione, e quanto è grande il suo dettaglio più fine: quattro o cinque pixel a 1080
/// righe. Chi si muove è fatto di cubetti piccoli e cambia prima; muri e arredi, più grossi, dopo.
const STEPS: [[(f32, f32); LESS]; 2] = [
    [(7.0, 0.026), (14.0, 0.052), (28.0, 0.110), (42.0, 0.170), (80.0, 0.300)],
    [(10.0, 0.090), (18.0, 0.170), (32.0, 0.290), (50.0, 0.460), (85.0, 0.800)],
];
/// Cubetti di nemici e pezzi piccoli: sopra questa misura è roba ferma.
const FINE: f32 = 0.041;
/// Margine per non andare avanti e indietro sulla soglia.
const EDGE: f32 = 0.8;
/// Travi e pali sono più sottili delle caselle grandi: ci perderebbero una faccia, e si vedrebbe il rovescio delle altre.
const BEAM: f32 = 0.11;
/// Sotto questi vertici non conviene.
const FEW: usize = 60;

/// Una superficie piena e le sue versioni ridotte. Dove manca, vale quella prima.
#[derive(Clone)]
pub struct Coat(pub [Option<Handle<Mesh>>; LESS + 1]);
impl Coat {
    pub fn at(&self, level: usize) -> Handle<Mesh> {
        self.0[..=level].iter().rev().flatten().next().unwrap().clone()
    }
}

/// Nemici e pezzi piccoli?
pub fn small(size: f32) -> bool {
    size <= FINE
}

/// Che versione serve a questa distanza a un pezzo con cubetti di questa misura, sapendo quale c'è adesso.
pub fn level(now: usize, size: f32, d: f32) -> usize {
    let steps = &STEPS[!small(size) as usize];
    steps.iter().enumerate().filter(|(k, s)| d > s.0 + if now > *k { -EDGE } else { EDGE }).count()
}

/// Le versioni ridotte di una superficie. Quelle che toglierebbero poco non valgono la memoria che occupano.
pub fn thin(m: &Mesh, size: f32) -> Less {
    let steps = STEPS[!small(size) as usize];
    let mut last = m.indices().map_or(0, |i| i.len());
    std::array::from_fn(|k| {
        let made = coarse(m, steps[k].1, !small(size) || k + 2 >= LESS)?;
        let n = made.indices().map_or(0, |i| i.len());
        (n * 10 < last * 6).then(|| {
            last = n;
            made
        })
    })
}

/// Fonde i vertici che cadono nella stessa casella. Sul bordo si attacca il blocco accanto, e spostarne uno solo aprirebbe
/// una fessura: restano dove sono, oppure con `snap` vanno al centro di una casella più piccola, la stessa per i due blocchi.
pub fn coarse(m: &Mesh, cell: f32, snap: bool) -> Option<Mesh> {
    let floats = |a| m.attribute(a).and_then(Values::as_float3);
    let (pos, nor) = (floats(Mesh::ATTRIBUTE_POSITION)?, floats(Mesh::ATTRIBUTE_NORMAL)?);
    let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
    let Some(Values::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else { return None };
    let Some(Values::Float32x2(torn)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { return None };
    let Some(Indices::U32(idx)) = m.indices() else { return None };
    if pos.len() < FEW {
        return None;
    }
    // i vertici doppi nello stesso punto contano come uno
    let mut spots: HashMap<[i32; 3], u32> = HashMap::default();
    let weld: Vec<u32> = pos
        .iter()
        .enumerate()
        .map(|(i, p)| *spots.entry(p.map(|x| (x * 8000.0).round() as i32)).or_insert(i as u32))
        .collect();
    let mut sides: HashMap<(u32, u32), u8> = HashMap::default();
    for t in idx.as_chunks::<3>().0 {
        for k in 0..3 {
            let (a, b) = (weld[t[k] as usize], weld[t[(k + 1) % 3] as usize]);
            *sides.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut rim = vec![false; pos.len()];
    for ((a, b), _) in sides.iter().filter(|s| *s.1 == 1) {
        (rim[*a as usize], rim[*b as usize]) = (true, true);
    }
    // spostata di un po' perché i confini fra i blocchi non cadano proprio su una riga
    let (tight, off) = (cell * 0.4, 0.137);
    // una casella per ogni lato in cui guarda la superficie, così le lamine sottili non si incollano
    let mut cells: HashMap<([i32; 3], u32), usize> = HashMap::default();
    let mut sums: Vec<(Vec3, Vec3, f32)> = vec![];
    // i tre materiali di un vertice sono numeri, non colori: chi ne ha di diversi va nello stesso punto ma resta diviso,
    // se no fra l'uno e l'altro spuntano materiali a caso
    let mut kinds: HashMap<(usize, [u32; 3]), usize> = HashMap::default();
    let mut ends: Vec<(usize, usize)> = vec![];
    let to: Vec<usize> = (0..pos.len())
        .map(|i| {
            let (p, n) = (Vec3::from(pos[i]), Vec3::from(nor[i]));
            let w = weld[i] as usize;
            let k = if rim[w] && snap {
                (pos[w].map(|x| (x / tight + off).floor() as i32), u32::MAX)
            } else if rim[w] {
                ([w as i32, -1, 0], u32::MAX)
            } else {
                let a = n.abs();
                let axis = if a.x > a.y && a.x > a.z {
                    0
                } else if a.y > a.z {
                    1
                } else {
                    2
                };
                let wood = matches!((col[i][0] * 255.0).round() as u8, mat::WOOD | mat::BEAM);
                let (cell, own) = if wood && cell > BEAM { (BEAM, 8) } else { (cell, 0) };
                (pos[i].map(|x| (x / cell).floor() as i32), own + axis * 2 + (n[axis as usize] > 0.0) as u32)
            };
            let c = *cells.entry(k).or_insert_with(|| {
                sums.push((Vec3::ZERO, Vec3::ZERO, 0.0));
                sums.len() - 1
            });
            let p = if rim[w] && snap { (IVec3::from(k.0).as_vec3() + 0.5 - off) * tight } else { p };
            let s = &mut sums[c];
            *s = (s.0 + p, s.1 + n, s.2 + 1.0);
            let m = [0, 1, 2].map(|k| col[i][k].to_bits());
            *kinds.entry((c, m)).or_insert_with(|| {
                ends.push((c, i));
                ends.len() - 1
            })
        })
        .collect();
    let mut out = Vec::with_capacity(idx.len() / 2);
    let mut done: HashSet<[u32; 3]> = HashSet::default();
    for t in idx.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| to[i as usize] as u32);
        // girato perché cominci dal più piccolo: così lo stesso triangolo si riconosce, e il verso non cambia
        let t = if a < b && a < c {
            [a, b, c]
        } else if b < c {
            [b, c, a]
        } else {
            [c, a, b]
        };
        let at = t.map(|k| ends[k as usize].0);
        if at[0] != at[1] && at[1] != at[2] && at[0] != at[2] && done.insert(t) {
            out.extend(t);
        }
    }
    if out.is_empty() {
        return None;
    }
    let pick = |f: &dyn Fn(usize) -> [f32; 2]| ends.iter().map(|e| f(e.1)).collect::<Vec<_>>();
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, super::mesh::usage())
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_POSITION,
                ends.iter().map(|e| (sums[e.0].0 / sums[e.0].2).to_array()).collect::<Vec<_>>(),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_NORMAL,
                ends.iter().map(|e| sums[e.0].1.normalize_or(nor[e.1].into()).to_array()).collect::<Vec<_>>(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, ends.iter().map(|e| col[e.1]).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pick(&|i| uv[i]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, pick(&|i| torn[i]))
            .with_inserted_indices(Indices::U32(out)),
    )
}

#[cfg(test)]
mod tests {
    use super::super::mesh;
    use super::*;

    /// Quanto dimagriscono, senza buchi nuovi e senza spostarsi.
    #[test]
    fn da_lontano_pesano_molto_meno() {
        let pool = bevy::tasks::ComputeTaskPool::get_or_init(Default::default);
        let mut w = crate::sim::World::new(1);
        for big in [true, false] {
            (w.pack.clear(), w.fleas.clear());
            if big {
                w.spawn_flayed(Vec3::ZERO, 0.0, crate::sim::Mode::Dummy)
            } else {
                _ = w.spawn_flea(Vec3::ZERO, 0.0, crate::sim::Mode::Dummy)
            }
            let mine = w.pack.iter().flat_map(|f| f.bodies()).chain(w.fleas.iter().flat_map(|f| f.bodies()));
            let t = std::time::Instant::now();
            let fresh = mesh::refresh(mine, &mut default(), &mut default(), 0.0, pool);
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            let size = |m: &Mesh| m.indices().unwrap().len() / 3;
            let mut sum = [0; LESS + 1];
            for f in &fresh {
                let Some(m) = &f.mesh else { continue };
                let mut last = size(m);
                sum[0] += last;
                for (k, l) in f.less.iter().enumerate() {
                    last = l.as_ref().map_or(last, size);
                    sum[k + 1] += last;
                }
                for l in f.less.iter().flatten() {
                    let n = l.count_vertices();
                    assert!(l.indices().unwrap().iter().all(|k| k < n));
                }
            }
            println!("SOTTILE scorticato {big}: triangoli {sum:?}, tutto in {ms:.0} ms");
            assert!(sum[1] * 2 < sum[0] && sum[2] * 5 < sum[0] && sum[3] * 9 < sum[0], "{sum:?}");
        }
    }

    /// Due blocchi vicini, ridotti ognuno per conto suo, devono ancora toccarsi in ogni punto del bordo comune.
    #[test]
    fn i_blocchi_ridotti_combaciano() {
        let half = |from: i32| {
            let (mut pos, mut idx) = (vec![], vec![]);
            let at = |i: i32, k: i32| [i as f32 * 0.05, ((i + k * 3) as f32 * 0.17).sin() * 0.2, k as f32 * 0.05];
            for (i, k) in (0..40).flat_map(|i| (0..40).map(move |k| (from + i, k))) {
                let n = pos.len() as u32;
                pos.extend([at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)]);
                idx.extend([0, 1, 2, 0, 2, 3].map(|j| n + j));
            }
            let n = pos.len();
            Mesh::new(PrimitiveTopology::TriangleList, mesh::usage())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0; 4]; n])
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0; 2]; n])
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0; 2]; n])
                .with_inserted_indices(Indices::U32(idx))
        };
        for (_, cell) in STEPS[1].into_iter().skip(1) {
            let [a, b] = [half(0), half(40)].map(|m| coarse(&m, cell, true).unwrap());
            let spots = |m: &Mesh| -> HashSet<[i32; 3]> {
                let p = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(Values::as_float3).unwrap();
                p.iter().map(|p| p.map(|x| (x * 1000.0).round() as i32)).collect()
            };
            let (a, b) = (spots(&a), spots(&b));
            let shared = a.intersection(&b).count();
            // sul bordo comune, a x = 2, ogni casella che ha un blocco la deve avere anche l'altro
            assert!(shared as f32 >= 2.0 / (cell * 0.4) - 1.0, "dettaglio {cell}: {shared} punti in comune");
        }
    }
}
