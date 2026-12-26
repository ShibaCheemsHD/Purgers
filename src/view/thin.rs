//! Superfici più leggere per ciò che è lontano: con trenta nemici in vista ogni triangolo più piccolo di un pixel è sprecato.
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as Values};
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

/// Da che distanza si usa ogni versione, e quanto è grande il suo dettaglio più fine: tre o quattro pixel a 1080 righe.
const STEPS: [(f32, f32); 3] = [(7.0, 0.026), (14.0, 0.052), (28.0, 0.110)];
/// Lo stesso per muri, colonne e arredi, fatti di cubetti più grandi.
const ROUGH: [(f32, f32); 3] = [(18.0, 0.17), (32.0, 0.29), (50.0, 0.46)];
/// Cubetti fini: nemici, armi e i loro pezzi.
const FINE: f32 = 0.041;
/// Margine per non andare avanti e indietro sulla soglia.
const EDGE: f32 = 0.8;
/// Sotto questi vertici non conviene.
const FEW: usize = 120;

/// Una superficie piena e le sue versioni ridotte. Dove manca, vale quella prima.
#[derive(Clone)]
pub struct Coat(pub [Option<Handle<Mesh>>; 4]);
impl Coat {
    pub fn at(&self, level: usize) -> Handle<Mesh> {
        self.0[..=level].iter().rev().flatten().next().unwrap().clone()
    }
}

fn steps(vox: f32) -> [(f32, f32); 3] {
    if vox <= FINE { STEPS } else { ROUGH }
}

/// Che versione serve a questa distanza, sapendo quale c'è adesso.
pub fn level(now: usize, d: f32, vox: f32) -> usize {
    steps(vox).iter().enumerate().filter(|(k, s)| d > s.0 + if now > *k { -EDGE } else { EDGE }).count()
}

/// Le versioni ridotte di una superficie.
pub fn thin(m: &Mesh, vox: f32) -> [Option<Mesh>; 3] {
    steps(vox).map(|(_, cell)| coarse(m, cell))
}

/// Fonde i vertici che cadono nella stessa casella. Quelli sul bordo restano dove sono: lì si attacca il blocco accanto,
/// e spostarli aprirebbe una fessura.
fn coarse(m: &Mesh, cell: f32) -> Option<Mesh> {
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
    let mut spots = HashMap::with_capacity(pos.len());
    let weld: Vec<u32> = pos
        .iter()
        .enumerate()
        .map(|(i, p)| *spots.entry(p.map(|x| (x * 8000.0).round() as i32)).or_insert(i as u32))
        .collect();
    let mut sides: HashMap<(u32, u32), u8> = HashMap::with_capacity(idx.len());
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
    // una casella per ogni lato in cui guarda la superficie, così le lamine sottili non si incollano
    let mut cells: HashMap<([i32; 3], u32), usize> = HashMap::new();
    let mut sums: Vec<(Vec3, Vec3, f32)> = vec![];
    // i tre materiali di un vertice sono numeri, non colori: chi ne ha di diversi va nello stesso punto ma resta diviso,
    // se no fra l'uno e l'altro spuntano materiali a caso
    let mut kinds: HashMap<(usize, [u8; 3]), usize> = HashMap::new();
    let mut ends: Vec<(usize, usize)> = vec![];
    let to: Vec<usize> = (0..pos.len())
        .map(|i| {
            let (p, n) = (Vec3::from(pos[i]), Vec3::from(nor[i]));
            let w = weld[i] as usize;
            let k = if rim[w] {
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
                (pos[i].map(|x| (x / cell).floor() as i32), axis * 2 + (n[axis as usize] > 0.0) as u32)
            };
            let c = *cells.entry(k).or_insert_with(|| {
                sums.push((Vec3::ZERO, Vec3::ZERO, 0.0));
                sums.len() - 1
            });
            let s = &mut sums[c];
            *s = (s.0 + p, s.1 + n, s.2 + 1.0);
            let m = [col[i][0] as u8, col[i][1] as u8, col[i][2] as u8];
            *kinds.entry((c, m)).or_insert_with(|| {
                ends.push((c, i));
                ends.len() - 1
            })
        })
        .collect();
    let mut out = Vec::with_capacity(idx.len() / 2);
    let mut done = HashSet::new();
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
    if out.is_empty() || out.len() * 10 > idx.len() * 7 {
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
            let mut sum = [0; 4];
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
                    assert!(matches!(l.indices(), Some(Indices::U32(i)) if i.iter().all(|k| (*k as usize) < n)));
                }
            }
            println!("SOTTILE scorticato {big}: triangoli {sum:?}, tutto in {ms:.0} ms");
            assert!(sum[1] * 2 < sum[0] && sum[2] * 5 < sum[0] && sum[3] * 9 < sum[0], "{sum:?}");
        }
    }
}
