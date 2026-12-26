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
    ground: Mesh,
    dirt: Vec<Option<Mesh>>,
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

fn bake(sim: Sim, stop: &AtomicBool) -> Option<Baked> {
    let quit = || stop.load(Ordering::Relaxed);
    if quit() {
        return None;
    }
    // un processore resta libero per chi intanto gira nel deposito
    let work = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).max(1);
    let pool = TaskPoolBuilder::new().num_threads(work).build();
    let (mut shapes, mut known) = (HashMap::new(), HashSet::new());
    let extra = warm();
    let fresh = mesh::refresh(sim.bodies().chain(&extra), &mut shapes, &mut known, 0.0, &pool);
    if quit() {
        return None;
    }
    let t = std::time::Instant::now();
    let (ground, dirt) = (nest::ground(&sim), nest::tiles(&sim));
    println!("PASSO terreno {:?} {}", t.elapsed(), ground.indices().map_or(0, |i| i.len()) / 3);
    (!quit()).then_some(Baked { sim, shapes, known, fresh, ground, dirt })
}

impl View {
    /// Passa a un altro mondo.
    pub fn enter(&mut self, sim: Sim) {
        // i miracoli scelti al banco vengono con chi gioca
        let set = self.sim.players[0].nailer.set;
        self.sim = sim;
        self.sim.players[0].nailer.set = set;
        self.pending.clear();
        self.epoch += 1;
        self.shapes.clear();
        self.twins.clear();
        self.known.clear();
        self.fresh.clear();
        (self.ground, self.dirt) = (None, None);
    }
    pub fn enter_baked(&mut self, b: Baked) {
        self.enter(b.sim);
        (self.shapes, self.known, self.fresh) = (b.shapes, b.known, b.fresh);
        (self.ground, self.dirt) = (Some(b.ground), Some(b.dirt));
        self.warm = warm();
    }
}
