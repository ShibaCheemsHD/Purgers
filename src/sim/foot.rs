//! Che cosa c'è vicino a ogni punto di terra: muri, tronchi, chiome. Si calcola una volta, a zona montata, e dice a chi
//! disegna dove la terra è nuda contro un muro, dove si ammucchiano le foglie e dove l'erba resta alta. Se poi una
//! struttura crolla la mappa resta com'era.
use super::flora::Kind;
use super::prop::Prop;
use super::soil::{GRAIN, HALF, PATCHES, Soil, soft};
use bevy::math::{IVec3, Vec2, vec2};

/// Fin dove si sentono un muro e un tronco, in metri.
const WALL: f32 = 1.5;
const TRUNK: f32 = 2.0;
/// Che parte di una struttura tocca terra: da poco sotto a mezzo metro sopra.
const LOW: (f32, f32) = (-0.15, 0.55);
/// I punti di contatto si raccolgono su una griglia più fitta di quella della mappa.
const FINE: f32 = 0.25;
const SIDE: usize = (HALF * 2.0 / FINE) as usize;

fn tree(k: Kind) -> bool {
    matches!(k, Kind::Oak | Kind::Olive | Kind::Fir | Kind::Beech | Kind::Rust | Kind::Elder | Kind::Cypress | Kind::Poplar)
}
fn wood(k: Kind) -> bool {
    tree(k) || matches!(k, Kind::Snag | Kind::Bush | Kind::Hedge | Kind::Log | Kind::Stump | Kind::Named("albero" | "cavo"))
}

/// Dove una struttura tocca terra (posto nella griglia fitta), e se è una pianta.
fn touch(soil: &Soil, p: &Prop, out: &mut Vec<(u32, bool)>) {
    let g = &p.body.grid;
    let plant = Kind::of(g).is_some_and(|k| wood(k.0));
    let from = out.len();
    for z in 0..g.dims.z {
        for x in 0..g.dims.x {
            let at = p.body.pose.transform_point(g.center(IVec3::new(x, 0, z)));
            let q = (vec2(at.x, at.z) + HALF) / FINE;
            if q.min_element() < 0.0 || q.max_element() >= SIDE as f32 {
                continue;
            }
            let up = |v: f32| ((soil.at(at) + v - at.y) / g.size).round() as i32;
            let (lo, hi) = (up(LOW.0).max(0), up(LOW.1).min(g.dims.y - 1));
            if (lo..=hi).any(|y| g.get(IVec3::new(x, y, z)) != 0) {
                out.push((q.x as u32 + q.y as u32 * SIDE as u32, plant));
            }
        }
    }
    out[from..].sort_unstable();
    let mut k = from;
    for i in from..out.len() {
        if i == from || out[i] != out[k - 1] {
            out[k] = out[i];
            k += 1;
        }
    }
    out.truncate(k);
}

impl Soil {
    /// Riempie `foot` guardando le strutture già posate.
    pub fn feet(&mut self, props: &[Prop]) {
        let work = std::thread::available_parallelism().map_or(2, |n| n.get());
        let soil = &*self;
        let touched: Vec<(u32, bool)> = std::thread::scope(|s| {
            let jobs: Vec<_> = props
                .chunks(props.len().div_ceil(work * 4).max(1))
                .map(|part| {
                    s.spawn(move || {
                        let mut out = vec![];
                        // i brandelli appesi non toccano terra
                        part.iter().filter(|p| !p.soft).for_each(|p| touch(soil, p, &mut out));
                        out
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        let crowns: Vec<(Vec2, f32)> = props
            .iter()
            .filter(|p| Kind::of(&p.body.grid).is_some_and(|k| tree(k.0)))
            .map(|p| {
                let g = &p.body.grid;
                let size = g.dims.as_vec3() * g.size;
                let mid = p.body.pose.transform_point(g.origin + size * 0.5);
                (vec2(mid.x, mid.z), size.x.max(size.z) * 0.5)
            })
            .collect();
        let mut map = vec![[0u8; 4]; PATCHES * PATCHES];
        let part = PATCHES.div_ceil(work);
        std::thread::scope(|s| {
            for (k, rows) in map.chunks_mut(part * PATCHES).enumerate() {
                let (touched, crowns) = (&touched, &crowns);
                s.spawn(move || {
                    let band = (k * part, k * part + rows.len() / PATCHES);
                    // le caselle entro `r` da `c`, e quanto è lontano il centro di ognuna
                    let mut stamp = |c: Vec2, r: f32, ch: usize, f: &dyn Fn(f32) -> f32| {
                        let cell = |v: f32| ((v + HALF) / GRAIN).max(0.0) as usize;
                        for z in cell(c.y - r).max(band.0)..(cell(c.y + r) + 1).min(band.1) {
                            for x in cell(c.x - r)..(cell(c.x + r) + 1).min(PATCHES) {
                                let p = vec2(x as f32 + 0.5, z as f32 + 0.5) * GRAIN - HALF;
                                let v = (f(p.distance(c)).clamp(0.0, 1.0) * 255.0) as u8;
                                let to = &mut rows[(z - band.0) * PATCHES + x][ch];
                                *to = v.max(*to);
                            }
                        }
                    };
                    for &(i, plant) in touched {
                        let c = (vec2((i % SIDE as u32) as f32, (i / SIDE as u32) as f32) + 0.5) * FINE - HALF;
                        let (r, ch) = if plant { (TRUNK, 1) } else { (WALL, 0) };
                        // chi sta in una casella toccata è a contatto, anche se il suo centro è un po' più in là
                        stamp(c, r, ch, &|d| 1.0 - (d - 0.2).max(0.0) / (r - 0.2));
                    }
                    for &(c, r) in crowns {
                        stamp(c, r * 1.2, 2, &|d| 1.0 - soft((d / r - 0.55) / 0.65));
                    }
                });
            }
        });
        self.foot = map;
    }
    /// Quanto sono vicini un muro (1 a contatto, 0 a un metro e mezzo) e un tronco (0 a due metri), e quanto si sta
    /// sotto una chioma. Il quarto valore è libero.
    pub fn near(&self, p: Vec2) -> [f32; 4] {
        Soil::patch(p).and_then(|i| self.foot.get(i)).map_or([0.0; 4], |c| c.map(|v| v as f32 / 255.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::World;
    use bevy::math::{Vec3, vec3};
    use crate::sim::scape::Biome;
    use crate::sim::shift::Zone;
    use std::sync::atomic::AtomicBool;

    /// Contro ogni casa la mappa dice muro, contro ogni albero tronco e chioma, e in mezzo ai campi niente.
    #[test]
    fn il_piede_sa_chi_c_e_vicino() {
        let mut w = World::shift(Zone::of(3, Biome::ALL[2]), 1, &AtomicBool::new(false)).unwrap();
        let t = std::time::Instant::now();
        w.soil.feet(&w.props);
        println!("piede: {:.2} s", t.elapsed().as_secs_f32());
        let (mut homes, mut trees) = ((0, 0), (0, 0));
        for p in &w.props {
            let g = &p.body.grid;
            let Some((k, _)) = Kind::of(g) else { continue };
            let at = p.body.pose.transform_point(vec3(0.0, 0.0, 0.0));
            if k.home().is_some() {
                // una parete può essere crollata, o avere la porta proprio lì: ne bastano tre su quattro del corpo principale
                let main = &k.home().unwrap().wings[0];
                let sides = [0, 1, 2, 3].map(|s| main.from(main.off(s, Vec3::ZERO)));
                let hit = sides.map(|s| p.body.pose.transform_point(s)).map(|e| w.soil.near(vec2(e.x, e.z))[0]);
                let ok = hit.iter().filter(|h| **h > 0.6).count() >= 3 || k.home().unwrap().fall.is_some();
                if !ok { println!("{k:?} {hit:?}"); }
                homes.0 += ok as i32;
                homes.1 += 1;
            } else if tree(k) {
                let n = w.soil.near(vec2(at.x, at.z));
                trees.0 += (n[1] > 0.7 && n[2] > 0.8) as i32;
                trees.1 += 1;
            }
        }
        println!("case {homes:?}, alberi {trees:?}");
        assert!(homes.1 > 10 && homes.0 * 100 > homes.1 * 95, "{homes:?}");
        assert!(trees.1 > 50 && trees.0 * 100 > trees.1 * 95, "{trees:?}");
        let bare = w.soil.foot.iter().filter(|c| c[0] == 0 && c[1] == 0).count();
        assert!(bare * 10 > w.soil.foot.len() * 7, "liberi solo {bare} di {}", w.soil.foot.len());
    }
}
