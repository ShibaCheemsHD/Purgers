//! Costruisce il prossimo mondo in sottofondo, superfici comprese: quando ci si entra è già tutto pronto.
use super::mesh::{self, Fresh, Shape};
use super::{View, nest, warm};
use crate::sim::shift::Zone;
use crate::sim::{Mode, World as Sim};
use bevy::prelude::*;
use bevy::tasks::TaskPoolBuilder;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

pub enum Order {
    Shift(Zone),
    Range,
}
pub struct Baked {
    pub sim: Sim,
    shapes: HashMap<u32, Shape>,
    known: HashSet<usize>,
    fresh: Vec<Fresh>,
    ground: Vec<Option<Mesh>>,
    dirt: Vec<Option<Mesh>>,
    afar: super::afar::Afar,
}
/// Un mondo in costruzione. Se non serve più basta lasciarlo andare: si ferma da solo.
pub struct Job {
    rx: Mutex<Receiver<Baked>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub enum News {
    Wait,
    Ready(Box<Baked>),
    /// La costruzione è andata storta.
    Broken,
}
impl Job {
    pub fn start(order: Order) -> Job {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        std::thread::spawn(move || {
            let sim = match order {
                Order::Shift(z) => Sim::shift(z, 1, &quit),
                Order::Range => Some(Sim::range(Mode::Dummy, 1)),
            };
            if let Some(b) = sim.and_then(|s| bake(s, &quit)) {
                // se nessuno aspetta più, pazienza
                _ = tx.send(b);
            }
        });
        Job { rx: Mutex::new(rx), stop }
    }
    pub fn news(&self, block: bool) -> News {
        let rx = self.rx.lock().unwrap();
        let got = if block { rx.recv().map_err(|_| TryRecvError::Disconnected) } else { rx.try_recv() };
        match got {
            Ok(b) => News::Ready(Box::new(b)),
            Err(TryRecvError::Empty) => News::Wait,
            Err(TryRecvError::Disconnected) => News::Broken,
        }
    }
}

pub(super) fn bake(sim: Sim, stop: &AtomicBool) -> Option<Baked> {
    let quit = || stop.load(Ordering::Relaxed);
    if quit() {
        return None;
    }
    // un processore resta libero per chi intanto gira nel deposito
    let work = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).max(1);
    let pool = TaskPoolBuilder::new().num_threads(work).build();
    let (mut shapes, mut known) = (HashMap::new(), HashSet::new());
    let mut extra = warm();
    // e i nemici che ancora non ci sono: una razza fatta quando compare fermava il gioco anche per mezzo secondo
    let kinds = sim.breeds.iter().flatten().flat_map(|k| k.grids()).chain(crate::sim::flea::shapes());
    let far = rapier3d::prelude::Pose::from_translation(Vec3::Y * -20.0);
    extra.extend(kinds.cloned().zip(500..).map(|(g, k)| crate::sim::Body::new(u32::MAX - k, g, far)));
    // di ogni stampo se ne prepara uno: gli altri lo copiano quando ci si avvicina
    let mut once = HashSet::new();
    let still = sim.props.iter().map(|p| &p.body).filter(|b| b.grid.twin().is_none_or(|t| once.insert(t)));
    let fresh = mesh::refresh(sim.movers().chain(still).chain(&extra), &mut shapes, &mut known, 0.0, &pool);
    if quit() {
        return None;
    }
    let (ground, dirt) = (nest::ground(&sim), nest::tiles(&sim));
    let afar = super::afar::Afar::bake(&sim);
    (!quit()).then_some(Baked { sim, shapes, known, fresh, ground, dirt, afar })
}

impl View {
    /// Passa a un altro mondo.
    pub fn enter(&mut self, sim: Sim) {
        // i miracoli scelti al banco vengono con chi gioca
        let deck = self.sim.players[0].halo.deck;
        self.sim = sim;
        self.sim.players[0].halo.deck = deck;
        self.pending.clear();
        self.epoch += 1;
        self.shapes.clear();
        self.twins.clear();
        self.fine.clear();
        self.known.clear();
        self.fresh.clear();
        (self.ground, self.dirt) = (None, None);
        self.afar = default();
    }
    pub fn enter_baked(&mut self, b: Baked) {
        self.enter(b.sim);
        (self.shapes, self.known, self.fresh) = (b.shapes, b.known, b.fresh);
        (self.ground, self.dirt) = (Some(b.ground), Some(b.dirt));
        self.warm = warm();
        self.afar = b.afar;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quanto costa preparare i modelli delle razze di un nido, in secondi di processore.
    #[test]
    #[ignore]
    fn misura_modelli_delle_razze() {
        let kinds = crate::sim::breed::litter(1, false);
        let mut row = [0.0f32; 4];
        let mut seen = HashSet::new();
        for g in kinds.iter().flat_map(|k| k.grids()).filter(|g| seen.insert(g.twin())) {
            let t = std::time::Instant::now();
            let ms: Vec<_> = mesh::blocks(g).into_iter().filter_map(|(lo, hi)| mesh::region(g, false, lo, hi)).collect();
            row[0] += t.elapsed().as_secs_f32();
            let t = std::time::Instant::now();
            let less: Vec<_> = ms.iter().map(|m| super::super::thin::thin(m, g.size)).collect();
            row[1] += t.elapsed().as_secs_f32();
            (row[2], row[3]) = (row[2] + 1.0, row[3] + ms.iter().map(|m| m.indices().unwrap().len() as f32 / 3000.0).sum::<f32>());
            drop(less);
        }
        println!("RAZZE superfici {:.2} s, versioni leggere {:.2} s, stampi {}, {}k triangoli", row[0], row[1], row[2], row[3]);
    }

    /// Secondi per le superfici di una zona: nemici, cose per famiglia, terreno, lontananza.
    #[test]
    #[ignore]
    fn misura_tempo_delle_superfici() {
        let stop = AtomicBool::new(false);
        let sim = Sim::shift(Zone::roll(3), 1, &stop).unwrap();
        let pool = TaskPoolBuilder::new().num_threads(4).build();
        let far = rapier3d::prelude::Pose::from_translation(Vec3::Y * -20.0);
        let t = std::time::Instant::now();
        let mut last = 0.0;
        let mut lap = |n: String| {
            let now = t.elapsed().as_secs_f32();
            println!("TEMPO {:.1} s {n}", now - last);
            last = now;
        };
        let kinds = sim.breeds.iter().flatten().flat_map(|k| k.grids()).chain(crate::sim::flea::shapes());
        let foes: Vec<_> = kinds.cloned().zip(500..).map(|(g, k)| crate::sim::Body::new(u32::MAX - k, g, far)).collect();
        let (mut shapes, mut known) = (HashMap::new(), HashSet::new());
        mesh::refresh(foes.iter(), &mut shapes, &mut known, 0.0, &pool);
        lap(format!("nemici, {} pezzi", foes.len()));
        mesh::refresh(warm().iter(), &mut shapes, &mut known, 0.0, &pool);
        lap("scorte".into());
        let mut once = HashSet::new();
        let still: Vec<_> = sim.props.iter().map(|p| &p.body).filter(|b| b.grid.twin().is_none_or(|t| once.insert(t))).collect();
        let class = |b: &crate::sim::Body| (b.grid.size * 1000.0).round() as i32;
        let mut sizes: Vec<i32> = still.iter().map(|b| class(b)).collect();
        sizes.sort();
        sizes.dedup();
        for c in sizes {
            let list: Vec<_> = still.iter().filter(|b| class(b) == c).copied().collect();
            mesh::refresh(list.iter().copied(), &mut shapes, &mut known, 0.0, &pool);
            lap(format!("cubetti da {c} mm, {} forme", list.len()));
        }
        nest::ground(&sim);
        lap("terreno".into());
        nest::tiles(&sim);
        lap("sporco".into());
        super::super::afar::Afar::bake(&sim);
        lap("lontananza".into());
    }

    /// Quanto pesa una zona nella memoria della scheda video, per genere di superficie.
    #[test]
    #[ignore]
    fn misura_peso_della_zona() {
        let stop = AtomicBool::new(false);
        let b = bake(Sim::shift(Zone::roll(3), 1, &stop).unwrap(), &stop).unwrap();
        let mut rows: Vec<(String, usize, usize, usize)> = vec![];
        let mut add = |name: String, m: &Mesh| {
            let t = m.indices().map_or(0, |i| i.len());
            let k = rows.iter().position(|r| r.0 == name).unwrap_or_else(|| (rows.push((name, 0, 0, 0)), rows.len() - 1).1);
            let r = &mut rows[k];
            (r.1, r.2, r.3) = (r.1 + 1, r.2 + m.get_vertex_buffer_size() + t * 4, r.3 + t / 3);
        };
        let named: HashMap<u32, String> = b.sim.props.iter().map(|p| {
            let g = &p.body.grid;
            (p.body.id, format!("struttura {}x{}x{} a {:.0} mm, pieni {}", g.dims.x, g.dims.y, g.dims.z, g.size * 1000.0, g.count))
        }).collect();
        let mut by: HashMap<String, (usize, usize)> = HashMap::new();
        for f in &b.fresh {
            let size: usize = f.mesh.iter().chain(f.less.iter().flatten()).map(|m| m.get_vertex_buffer_size() + m.indices().map_or(0, |i| i.len()) * 4).sum();
            let e = by.entry(named.get(&f.id).cloned().unwrap_or("altro".into())).or_default();
            (e.0, e.1) = (e.0 + size, e.1 + 1);
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|b| std::cmp::Reverse(b.1.0));
        println!("in tutto {} forme", by.len());
        by.iter().take(45).for_each(|(n, (s, k))| println!("FORMA {:>5} MB in {k} pezzi: {n}", s / 1_000_000));
        for f in &b.fresh {
            f.mesh.iter().for_each(|m| add("piene".into(), m));
            f.less.iter().enumerate().for_each(|(k, m)| m.iter().for_each(|m| add(format!("ridotte {k}"), m)));
        }
        b.ground.iter().flatten().for_each(|m| add("terreno".into(), m));
        b.dirt.iter().flatten().for_each(|m| add("sporco".into(), m));
        for (name, n, bytes, tris) in rows {
            println!("PESO {name}: {n} superfici, {} MB, {}k triangoli", bytes / 1_000_000, tris / 1000);
        }
    }
}
