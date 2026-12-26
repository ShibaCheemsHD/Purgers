//! Alleggerisce una superficie finita: dove è quasi piana e di un solo materiale bastano pochi triangoli grandi.
use bevy::math::{DMat3, DVec3};
use bevy::mesh::{Indices, VertexAttributeValues as Values};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// Gli spigoli di un vertice della mesh: tutto tranne la posizione.
#[derive(Clone, Copy)]
struct Corner {
    nor: Vec3,
    col: [f32; 4],
    uv: [f32; 2],
    torn: [f32; 2],
}
impl Corner {
    fn pure(&self) -> bool {
        let w = [1.0 - self.uv[0] - self.uv[1], self.uv[0], self.uv[1]];
        w.iter().any(|w| *w > 0.98)
    }
    /// Gli stessi pesi, ma scritti per i tre materiali di un altro triangolo. Niente se ne ha uno che lì non c'è.
    fn seen(&self, col: &[f32; 4]) -> Option<[f32; 3]> {
        let mut out = [0.0; 3];
        for (k, w) in [1.0 - self.uv[0] - self.uv[1], self.uv[0], self.uv[1]].into_iter().enumerate() {
            if w > 0.01 {
                out[(0..3).find(|n| col[*n] == self.col[k])?] += w;
            }
        }
        Some(out)
    }
    /// Il materiale che conta di più.
    fn main(&self) -> f32 {
        let w = [1.0 - self.uv[0] - self.uv[1], self.uv[0], self.uv[1]];
        self.col[(0..3).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap()]
    }
}

/// Somma di distanze al quadrato da un insieme di piani. A 64 bit: a 32 l'errore d'arrotondamento supera la soglia.
#[derive(Clone, Copy)]
struct Quadric {
    a: DMat3,
    b: DVec3,
    c: f64,
}
impl Quadric {
    // non `default`: la matrice predefinita è l'identità
    const ZERO: Quadric = Quadric { a: DMat3::ZERO, b: DVec3::ZERO, c: 0.0 };
    fn plane(n: DVec3, d: f64) -> Quadric {
        Quadric { a: DMat3::from_cols(n * n.x, n * n.y, n * n.z), b: n * d, c: d * d }
    }
    fn add(&mut self, o: &Quadric) {
        self.a += o.a;
        self.b += o.b;
        self.c += o.c;
    }
    fn at(&self, p: DVec3) -> f64 {
        p.dot(self.a * p) + 2.0 * self.b.dot(p) + self.c
    }
}

/// Toglie i vertici che si possono togliere senza spostare la superficie più di `slack` metri.
/// Gli spigoli vivi restano dove sono; un confine tra materiali si accorcia solo lungo sé stesso, dove va dritto.
pub fn lighten(mut mesh: Mesh, slack: f32) -> Mesh {
    let (
        Some(Values::Float32x3(pos)),
        Some(Values::Float32x3(nor)),
        Some(Values::Float32x4(col)),
        Some(Values::Float32x2(uv)),
        Some(Values::Float32x2(torn)),
        Some(Indices::U32(idx)),
    ) = (
        mesh.remove_attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.remove_attribute(Mesh::ATTRIBUTE_NORMAL),
        mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR),
        mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0),
        mesh.remove_attribute(Mesh::ATTRIBUTE_UV_1),
        mesh.remove_indices(),
    )
    else {
        panic!("mesh senza gli attributi di Buf");
    };
    // la mesh arriva a quadrati staccati: riunisco i vertici che stanno nello stesso punto
    let mut home: HashMap<[u32; 3], u32> = HashMap::default();
    let mut spot: Vec<Vec3> = vec![];
    let weld: Vec<u32> = pos
        .iter()
        .map(|p| {
            *home.entry(p.map(|x| (x + 0.0).to_bits())).or_insert_with(|| {
                spot.push(Vec3::from(*p));
                spot.len() as u32 - 1
            })
        })
        .collect();
    let corner = |i: u32| Corner {
        nor: nor[i as usize].into(),
        col: col[i as usize],
        uv: uv[i as usize],
        torn: torn[i as usize],
    };
    let mut tris: Vec<([u32; 3], [Corner; 3])> = idx
        .chunks_exact(3)
        .map(|t| ([0, 1, 2].map(|k| weld[t[k] as usize]), [0, 1, 2].map(|k| corner(t[k]))))
        .filter(|t| t.0[0] != t.0[1] && t.0[1] != t.0[2] && t.0[2] != t.0[0])
        .collect();
    let n = spot.len();
    let face = |t: &[u32; 3], spot: &[Vec3]| {
        let p = t.map(|k| spot[k as usize]);
        (p[1] - p[0]).cross(p[2] - p[0])
    };
    let mut q = vec![Quadric::ZERO; n];
    for (t, _) in &tris {
        let m = face(t, &spot).as_dvec3().normalize_or_zero();
        let e = Quadric::plane(m, -m.dot(spot[t[0] as usize].as_dvec3()));
        t.iter().for_each(|k| q[*k as usize].add(&e));
    }
    let limit = (slack * slack) as f64;
    for _ in 0..14 {
        // facce attorno a ogni vertice
        let mut start = vec![0u32; n + 1];
        tris.iter().for_each(|t| t.0.iter().for_each(|k| start[*k as usize + 1] += 1));
        (0..n).for_each(|k| start[k + 1] += start[k]);
        let mut fill = start.clone();
        let mut fan = vec![0u32; tris.len() * 3];
        for (f, t) in tris.iter().enumerate() {
            for k in t.0 {
                fan[fill[k as usize] as usize] = f as u32;
                fill[k as usize] += 1;
            }
        }
        let around = |k: u32| &fan[start[k as usize] as usize..start[k as usize + 1] as usize];
        // i vertici per cui passa un confine tra materiali
        let line: Vec<bool> = (0..n as u32)
            .map(|u| {
                let mut main = None;
                around(u).iter().any(|f| {
                    let t = &tris[*f as usize];
                    let c = &t.1[t.0.iter().position(|k| *k == u).unwrap()];
                    !c.pure() || *main.get_or_insert(c.main()) != c.main()
                })
            })
            .collect();
        let mut still = vec![false; n];
        let mut gone = vec![false; tris.len()];
        let mut cut = 0;
        for u in 0..n as u32 {
            let ring = around(u);
            if ring.is_empty() || still[u as usize] {
                continue;
            }
            let mine = |f: u32| {
                let t = &tris[f as usize];
                t.1[t.0.iter().position(|k| *k == u).unwrap()]
            };
            // qui passa un confine
            let edge = line[u as usize];
            let mut near: Vec<u32> = ring.iter().flat_map(|f| tris[*f as usize].0).filter(|k| *k != u).collect();
            near.sort_unstable();
            let whole = near.chunk_by(|a, b| a == b).all(|c| c.len() == 2);
            near.dedup();
            if !whole || near.iter().any(|k| still[*k as usize]) {
                continue;
            }
            let mut best: Option<(f64, u32, Vec<(u32, usize, Corner)>)> = None;
            for &v in &near {
                let to = spot[v as usize];
                let mut e = q[u as usize];
                e.add(&q[v as usize]);
                let e = e.at(to.as_dvec3()).max(0.0);
                if e > limit || best.as_ref().is_some_and(|b| b.0 <= e) {
                    continue;
                }
                if edge {
                    // il confine deve continuare dritto dall'altra parte
                    let (from, d) = (spot[u as usize], to - spot[u as usize]);
                    let on = near.iter().filter(|k| line[**k as usize]).any(|k| {
                        let b = spot[*k as usize] - from;
                        b.dot(d) < -0.86 * b.length() * d.length() && b.cross(d).length() < (b - d).length() * slack * 1.5
                    });
                    if !line[v as usize] || !on {
                        continue;
                    }
                }
                // due vicini in comune, non di più, o la superficie si pizzica
                let common = near
                    .iter()
                    .filter(|k| **k != v && around(**k).iter().any(|f| tris[*f as usize].0.contains(&v)))
                    .count();
                if common != 2 {
                    continue;
                }
                let fits: Option<Vec<(u32, usize, Corner)>> = ring
                    .iter()
                    .filter(|f| !tris[**f as usize].0.contains(&v))
                    .map(|&f| {
                        let (t, c) = &tris[f as usize];
                        let k = t.iter().position(|k| *k == u).unwrap();
                        let mut new = *t;
                        new[k] = v;
                        let (a, b) = (face(t, &spot), face(&new, &spot));
                        let p = new.map(|k| spot[k as usize]);
                        let long = p[0]
                            .distance_squared(p[1])
                            .max(p[1].distance_squared(p[2]))
                            .max(p[2].distance_squared(p[0]));
                        // né ribaltata né ridotta a un ago
                        if a.dot(b) < 0.90 * a.length() * b.length() || b.length() < long * 0.10 {
                            return None;
                        }
                        let there = around(v).iter().map(|g| {
                            let t = &tris[*g as usize];
                            t.1[t.0.iter().position(|k| *k == v).unwrap()]
                        });
                        let near = |w: &Corner| w.nor.dot(c[k].nor) > 0.90 && (w.col[3] - c[k].col[3]).abs() < 0.24;
                        if edge {
                            let old = c[k].seen(&c[k].col)?;
                            return there
                                .filter(near)
                                .filter_map(|w| {
                                    let m = w.seen(&c[k].col)?;
                                    let gap: f32 = (0..3).map(|n| (m[n] - old[n]).abs()).sum();
                                    let col = [c[k].col[0], c[k].col[1], c[k].col[2], w.col[3]];
                                    (gap < 0.5).then_some((gap - w.nor.dot(c[k].nor), Corner { col, uv: [m[1], m[2]], ..w }))
                                })
                                .min_by(|x, y| x.0.total_cmp(&y.0))
                                .map(|w| (f, k, w.1));
                        }
                        there
                            .filter(|w| w.pure() && w.main() == c[k].main())
                            .filter(near)
                            .max_by(|x, y| x.nor.dot(c[k].nor).total_cmp(&y.nor.dot(c[k].nor)))
                            .map(|w| {
                                // i tre materiali devono restare quelli del triangolo
                                let old = &c[k].col;
                                let col = [old[0], old[1], old[2], w.col[3]];
                                (f, k, Corner { col, uv: c[k].uv, ..w })
                            })
                    })
                    .collect();
                if let Some(fits) = fits {
                    best = Some((e, v, fits));
                }
            }
            let Some((_, v, fits)) = best else { continue };
            for &f in ring {
                gone[f as usize] |= tris[f as usize].0.contains(&v);
            }
            for (f, k, c) in fits {
                tris[f as usize].0[k] = v;
                tris[f as usize].1[k] = c;
            }
            let e = q[u as usize];
            q[v as usize].add(&e);
            still[u as usize] = true;
            near.iter().for_each(|k| still[*k as usize] = true);
            cut += 1;
        }
        let mut f = 0;
        tris.retain(|_| {
            f += 1;
            !gone[f - 1]
        });
        if cut * 200 < n {
            break;
        }
    }
    // ricompongo, un vertice solo per ogni angolo uguale
    let mut same: HashMap<[u32; 11], u32> = HashMap::default();
    let (mut pos, mut nor, mut col, mut uv, mut torn, mut idx) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for (t, c) in &tris {
        for (k, c) in t.iter().zip(c) {
            let p = spot[*k as usize];
            // normali e ombre quasi uguali nello stesso punto contano come una
            let r = |x: f32| (x * 64.0).round() as i32 as u32;
            let m = c.nor;
            let key = [
                *k,
                r(m.x),
                r(m.y),
                r(m.z),
                c.col[0].to_bits(),
                c.col[1].to_bits(),
                c.col[2].to_bits(),
                r(c.col[3]),
                r(c.uv[0]),
                r(c.uv[1]),
                c.torn[0].to_bits(),
            ];
            idx.push(*same.entry(key).or_insert_with(|| {
                pos.push(p.to_array());
                nor.push(m.to_array());
                col.push(c.col);
                uv.push(c.uv);
                torn.push(c.torn);
                pos.len() as u32 - 1
            }));
        }
    }
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, torn)
        .with_inserted_indices(Indices::U32(idx))
}
