//! Superfici più leggere per ciò che è lontano: con trenta nemici in vista ogni triangolo più piccolo di un pixel è sprecato.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as Values};
use bevy::prelude::*;
use bevy::platform::collections::{HashMap, HashSet};

/// Quante versioni ridotte ha una superficie.
pub const LESS: usize = 4;
pub type Less = [Option<Mesh>; LESS];
/// Da che distanza si usa ogni versione, e quanto è grande il suo dettaglio più fine: quattro o cinque pixel a 1080
/// righe. Chi si muove è fatto di cubetti piccoli e cambia prima; muri e arredi, più grossi, dopo.
const STEPS: [[(f32, f32); LESS]; 2] = [
    [(7.0, 0.026), (14.0, 0.052), (28.0, 0.110), (42.0, 0.170)],
    [(9.0, 0.050), (17.0, 0.100), (28.0, 0.170), (42.0, 0.260)],
];
/// Cubetti di nemici e pezzi piccoli: sopra questa misura è roba ferma.
const FINE: f32 = 0.041;
/// Margine per non andare avanti e indietro sulla soglia.
const EDGE: f32 = 0.8;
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
        let made = coarse(m, steps[k].1, k + 1 == LESS)?;
        let n = made.indices().map_or(0, |i| i.len());
        (n * 10 < last * 6).then(|| {
            last = n;
            made
        })
    })
}

/// Fonde i vertici che cadono nella stessa casella. Quelli sul bordo restano dove sono: lì si attacca il blocco accanto,
/// e spostarli aprirebbe una fessura. Con `far` si raggruppano anche quelli: la nebbia nasconde ormai tutto.
fn coarse(m: &Mesh, cell: f32, far: bool) -> Option<Mesh> {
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
    // una casella per ogni lato in cui guarda la superficie, così le lamine sottili non si incollano
    let mut cells: HashMap<([i32; 3], u32), usize> = HashMap::default();
    let mut sums: Vec<(Vec3, Vec3, f32, usize)> = vec![];
    let to: Vec<usize> = (0..pos.len())
        .map(|i| {
            let (p, n) = (Vec3::from(pos[i]), Vec3::from(nor[i]));
            let w = weld[i] as usize;
            let k = if rim[w] && !far {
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
                sums.push((Vec3::ZERO, Vec3::ZERO, 0.0, i));
                sums.len() - 1
            });
            let s = &mut sums[c];
            *s = (s.0 + p, s.1 + n, s.2 + 1.0, s.3);
            c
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
        if a != b && b != c && a != c && done.insert(t) {
            out.extend(t);
        }
    }
    if out.is_empty() {
        return None;
    }
    // dopo la fusione gli angoli di un triangolo possono portare materiali diversi: mischiare i loro numeri darebbe una
    // terza materia a caso, quindi quel triangolo ne riceve una per angolo
    let main = |s: &(Vec3, Vec3, f32, usize)| {
        let ([a, b], c) = (uv[s.3], col[s.3]);
        let w = [1.0 - a - b, a, b];
        c[(0..3).max_by(|x, y| w[*x].total_cmp(&w[*y])).unwrap()]
    };
    let at = |s: &(Vec3, Vec3, f32, usize)| (s.0 / s.2).to_array();
    let up = |s: &(Vec3, Vec3, f32, usize)| s.1.normalize_or(nor[s.3].into()).to_array();
    let mut p: Vec<_> = sums.iter().map(at).collect();
    let mut n: Vec<_> = sums.iter().map(up).collect();
    let mut c: Vec<_> = sums.iter().map(|s| col[s.3]).collect();
    let mut u: Vec<_> = sums.iter().map(|s| uv[s.3]).collect();
    let mut t: Vec<_> = sums.iter().map(|s| torn[s.3]).collect();
    let mut extra: HashMap<(u32, [u32; 3], usize), u32> = HashMap::default();
    for tri in out.as_chunks_mut::<3>().0 {
        let ids = tri.map(|i| [0, 1, 2].map(|k| c[i as usize][k]));
        if ids[0] == ids[1] && ids[1] == ids[2] {
            continue;
        }
        // in ordine, così i triangoli accanto con le stesse materie usano gli stessi vertici
        let own = tri.map(|i| main(&sums[i as usize]));
        let mut all = own;
        all.sort_unstable_by(f32::total_cmp);
        for (i, m) in tri.iter_mut().zip(own) {
            let k = all.iter().position(|x| *x == m).unwrap();
            *i = *extra.entry((*i, all.map(f32::to_bits), k)).or_insert_with(|| {
                let j = *i as usize;
                p.push(p[j]);
                n.push(n[j]);
                c.push([all[0], all[1], all[2], c[j][3]]);
                u.push([(k == 1) as u8 as f32, (k == 2) as u8 as f32]);
                t.push(t[j]);
                p.len() as u32 - 1
            });
        }
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, u)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, t)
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
                    assert!(matches!(l.indices(), Some(Indices::U32(i)) if i.iter().all(|k| (*k as usize) < n)));
                }
            }
            println!("SOTTILE scorticato {big}: triangoli {sum:?}, tutto in {ms:.0} ms");
            assert!(sum[1] * 2 < sum[0] && sum[2] * 5 < sum[0] && sum[3] * 9 < sum[0], "{sum:?}");
        }
    }
}
