//! Costruisce il prossimo mondo in sottofondo, superfici comprese: quando ci si entra è già tutto pronto.
use super::mesh::{self, Fresh, Shape};
use super::{View, foot, meadow, nest, warm};
use crate::sim::shift::Zone;
use crate::sim::voxel::Grid;
use crate::sim::{Mode, World as Sim};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool, TaskPoolBuilder};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

pub enum Order {
    Shift(Zone),
    Range,
}
pub struct Baked {
    pub sim: Sim,
    /// Tutte le superfici sono sulla scheda video.
    pub fed: bool,
    shapes: HashMap<u32, Shape>,
    fresh: Vec<Fresh>,
    /// Gli stampi uguali in ogni zona: le loro superfici restano sulla scheda video per le prossime.
    pins: Vec<(usize, Grid)>,
    ground: Vec<Option<Mesh>>,
    dirt: Vec<Option<Mesh>>,
    afar: super::afar::Afar,
    early: Vec<Early>,
    first: First,
}
/// Ciò che si vede solo da vicino, fatto prima attorno al punto d'arrivo: farlo appena atterrati faceva andare a scatti.
enum Early {
    Lawn(usize, usize, Option<Mesh>),
    Foot(u32, Vec2, Vec2, [Option<Mesh>; 2]),
    Land(usize, Option<Mesh>),
    Cave(usize, bool, Option<Mesh>),
}
/// Lo stesso, già sulla scheda video.
#[derive(Default)]
pub struct First {
    /// Riquadri d'erba: numero e dettaglio.
    pub lawn: Vec<(usize, usize, Option<Handle<Mesh>>)>,
    /// Il piede di ogni struttura e il suo ingombro.
    pub feet: Vec<(u32, Vec2, Vec2, [Option<Handle<Mesh>>; 2])>,
    /// Zone di terreno pieno.
    pub land: HashMap<usize, Option<Handle<Mesh>>>,
    /// Cubi di galleria, e se da vicino.
    pub caves: HashMap<usize, (bool, Option<Handle<Mesh>>)>,
}
/// Quanta erba vuole la qualità scelta, in centesimi: chi costruisce in sottofondo non vede le opzioni.
static GRASS: AtomicU32 = AtomicU32::new(100);
fn early(sim: &Sim, pool: &TaskPool) -> Vec<Early> {
    let eye = sim.players[0].pos.xz();
    let lawn = meadow::around(sim, eye, GRASS.load(Ordering::Relaxed) as f32 / 100.0);
    let feet = foot::around(sim, eye, |_| false);
    let land = nest::fine(sim, eye);
    let caves = nest::pits(sim, sim.players[0].pos);
    pool.scope(|s| {
        for (k, level) in lawn {
            s.spawn(async move { Early::Lawn(k, level, meadow::tile(sim, k, level)) });
        }
        for (_, p, lo, hi) in feet {
            s.spawn(async move { Early::Foot(p.body.id, lo, hi, foot::make(p, &sim.soil)) });
        }
        for k in land {
            s.spawn(async move { Early::Land(k, nest::plot(sim, k)) });
        }
        for (k, near) in caves {
            s.spawn(async move { Early::Cave(k, near, nest::cave(sim, k, near)) });
        }
    })
}
/// Fa una fila di lavori finché dura il tempo, in millisecondi, pochi alla volta su tutti i processori: i primi, almeno
/// una mandata. Quelli che restano aspettano il prossimo fotogramma.
pub fn spell<T: Sync, R: Send + 'static>(name: &str, todo: &[T], ms: f32, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if todo.is_empty() || !turn(name, ms) {
        return vec![];
    }
    let (start, f, mut made) = (std::time::Instant::now(), &f, vec![]);
    for few in todo.chunks(hands().min(6)) {
        let from = std::time::Instant::now();
        let some = ComputeTaskPool::get_or_init(default).scope(|s| {
            for t in few {
                s.spawn(async move {
                    let from = std::time::Instant::now();
                    (f(t), from.elapsed().as_millis())
                });
            }
        });
        let all = from.elapsed().as_millis();
        if all > 20 {
            let each: Vec<_> = some.iter().map(|r| r.1).collect();
            crate::diary::note(format!("LENTO {name}: {all} ms per {each:?}"));
        }
        made.extend(some.into_iter().map(|r| r.0));
        if start.elapsed().as_secs_f32() * 1000.0 > ms {
            break;
        }
    }
    made
}
/// A ogni fotogramma tocca a uno solo: erba, piedi, terreno e gallerie insieme ne riempivano uno intero. Chi è rimasto
/// indietro passa davanti; chi ha fretta (tanto tempo chiesto) non aspetta nessuno.
fn turn(name: &str, ms: f32) -> bool {
    static LAST: std::sync::Mutex<(u32, Vec<(String, u32)>)> = std::sync::Mutex::new((0, vec![]));
    let now = super::pace::frames();
    let mut l = LAST.lock().unwrap();
    let k = l.1.iter().position(|x| x.0 == name).unwrap_or_else(|| {
        l.1.push((name.into(), 0));
        l.1.len() - 1
    });
    let mine = l.1[k].1;
    // chi ha appena chiesto e non ha avuto il turno da più tempo di me passa per primo
    let late = now.wrapping_sub(mine) > 4;
    if ms < 5.0 && l.0 == now && !late {
        return false;
    }
    (l.0, l.1[k].1) = (now, now);
    true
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
            // la dispensa del menu prepara proprio ciò che serve qui: farlo in due sarebbe farlo due volte
            let _turn = KITCHEN.lock().unwrap_or_else(|e| e.into_inner());
            let sim = match order {
                Order::Shift(z) => Sim::shift(z, 1, &quit),
                Order::Range => Some(Sim::range(Mode::Dummy, 1)),
            };
            if let Some(b) = sim.and_then(|s| bake(s, STOCK.lock().unwrap().clone().unwrap_or_default(), &quit)) {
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

static KITCHEN: Mutex<()> = Mutex::new(());
/// Gli stampi che la scheda video ha già, o avrà prima di entrare: chi cuoce non li rifà.
static STOCK: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
/// Quanti processori si prende chi lavora in sottofondo: due restano a chi intanto disegna.
fn hands() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).max(1)
}
/// Il menu: le superfici che servono in ogni zona, prima ancora di scegliere la missione.
pub struct Pantry(Mutex<Receiver<(Vec<Fresh>, Vec<(usize, Grid)>)>>);
impl Pantry {
    pub fn open() -> Pantry {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _turn = KITCHEN.lock().unwrap_or_else(|e| e.into_inner());
            let mut clock = crate::diary::Laps::new("DISPENSA");
            let work = hands();
            crate::sim::lair::early(work);
            clock.lap("nidi");
            let far = rapier3d::prelude::Pose::from_translation(Vec3::Y * -20.0);
            let all: Vec<Grid> = crate::sim::flora::common(work).into_iter().chain(crate::sim::lair::common()).collect();
            clock.lap("piante e cose");
            let all: Vec<_> = warm().into_iter().chain(all.into_iter().zip(1..).map(|(g, k)| crate::sim::Body::new(SHELF + k, g, far))).collect();
            let pool = TaskPoolBuilder::new().num_threads(work).build();
            let fresh = mesh::refresh(all.iter(), &mut HashMap::new(), &mut HashSet::new(), 0.0, &pool);
            clock.lap("superfici");
            super::afar::early(&all);
            clock.lap("lontananza");
            let pins: Vec<_> = all.into_iter().filter_map(|b| Some((b.grid.twin()?, b.grid))).collect();
            STOCK.lock().unwrap().get_or_insert_default().extend(pins.iter().map(|p| p.0));
            _ = tx.send((fresh, pins));
        });
        Pantry(Mutex::new(rx))
    }
    pub fn take(&self) -> Option<(Vec<Fresh>, Vec<(usize, Grid)>)> {
        self.0.lock().unwrap().try_recv().ok()
    }
}
/// Numeri dei pezzi della dispensa: non esistono in nessun mondo.
const SHELF: u32 = 3_900_000_000;

/// Quanti byte di superfici si passano alla scheda video in un fotogramma: tutte insieme fermavano il gioco per secondi.
const SPOON: usize = 5_000_000;
impl Baked {
    /// Passa alla scheda video un altro cucchiaio di superfici. Vero quando sono finite.
    pub fn feed(&mut self, meshes: &mut Assets<Mesh>, much: usize) -> bool {
        if !spoon(&mut self.fresh, meshes, much) {
            return false;
        }
        let mut left = much as isize;
        while left > 0 {
            let Some(e) = self.early.pop() else { return true };
            let mut put = |m: Option<Mesh>| {
                left -= 2000 + m.as_ref().map_or(0, weight) as isize;
                m.map(|m| meshes.add(m))
            };
            match e {
                Early::Lawn(k, level, m) => self.first.lawn.push((k, level, put(m))),
                Early::Foot(id, lo, hi, m) => self.first.feet.push((id, lo, hi, m.map(put))),
                Early::Cave(k, near, m) => _ = self.first.caves.insert(k, (near, put(m))),
                Early::Land(k, m) => _ = self.first.land.insert(k, put(m)),
            }
        }
        false
    }
}
fn weight(m: &Mesh) -> usize {
    m.get_vertex_buffer_size() + m.indices().map_or(0, |i| i.len() * 4)
}
fn spoon(fresh: &mut [Fresh], meshes: &mut Assets<Mesh>, much: usize) -> bool {
    let mut left = much as isize;
    for f in fresh.iter_mut().filter(|f| f.mesh.is_some()) {
        if left <= 0 {
            return false;
        }
        left -= f.mesh.iter().chain(f.less.iter().flatten()).map(weight).sum::<usize>() as isize;
        f.coat = f.take(meshes);
    }
    true
}
/// Un cucchiaio per fotogramma: prima la dispensa del menu, poi la zona che aspetta. Mentre si cade si può correre.
pub fn serve(
    mut flow: ResMut<super::flow::Flow>,
    mut view: ResMut<View>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut pantry: Local<Option<Pantry>>,
    mut shelf: Local<Option<(Vec<Fresh>, Vec<(usize, Grid)>)>>,
    mut open: Local<bool>,
    opts: Res<super::opts::Opts>,
) {
    GRASS.store((super::tier::tier(&opts).grass * 100.0) as u32, Ordering::Relaxed);
    if !super::prova::running() || super::prova::pantry() {
        if !std::mem::replace(&mut *open, true) {
            *pantry = Some(Pantry::open());
        }
        if let Some(got) = pantry.as_ref().and_then(|p| p.take()) {
            (*shelf, *pantry) = (Some(got), None);
        }
    }
    if let Some((fresh, _)) = &mut *shelf {
        if !spoon(fresh, &mut meshes, SPOON) {
            return;
        }
        let (fresh, pins) = shelf.take().unwrap();
        for f in fresh {
            if let (Some(t), Some(c)) = (f.twin, f.coat) {
                view.twins.entry((t, f.block)).or_insert(c);
            }
        }
        view.pins.extend(pins);
    }
    let dive = flow.stage == super::flow::Stage::Drop;
    if let Some(b) = flow.baked.as_mut()
        && !b.fed
    {
        b.fed = b.feed(&mut meshes, if dive { SPOON * 4 } else { SPOON });
    }
}

pub(super) fn bake(sim: Sim, mut known: HashSet<usize>, stop: &AtomicBool) -> Option<Baked> {
    let quit = || stop.load(Ordering::Relaxed);
    if quit() {
        return None;
    }
    // un processore resta libero per chi intanto gira nel deposito
    let work = hands();
    let pool = TaskPoolBuilder::new().num_threads(work).build();
    let mut clock = crate::diary::Laps::new("SUPERFICI");
    let mut shapes = HashMap::new();
    let mut extra = warm();
    // e i nemici che ancora non ci sono: una razza fatta quando compare fermava il gioco anche per mezzo secondo
    let kinds = sim.breeds.iter().flatten().flat_map(|k| k.grids()).chain(crate::sim::flea::shapes()).chain(crate::sim::kite::shapes());
    let far = rapier3d::prelude::Pose::from_translation(Vec3::Y * -20.0);
    extra.extend(kinds.cloned().zip(500..).map(|(g, k)| crate::sim::Body::new(u32::MAX - k, g, far)));
    extra.extend((0..crate::sim::mantice::KINDS as u32).map(|k| crate::sim::Body::new(u32::MAX - 900 - k, crate::sim::mantice::mould(k as usize).clone(), far)));
    // di ogni stampo se ne prepara uno: gli altri lo copiano quando ci si avvicina
    let mut once = HashSet::new();
    let still: Vec<_> = sim.props.iter().map(|p| &p.body).filter(|b| b.grid.twin().is_none_or(|t| once.insert(t))).collect();
    let still = still.into_iter();
    // le case sono di una zona sola: quelle non si tengono
    let own = |g: &Grid| crate::sim::flora::Kind::of(g).is_some_and(|k| k.0.own());
    let pins = still.clone().chain(&warm()).filter(|b| !own(&b.grid)).filter_map(|b| Some((b.grid.twin()?, b.grid.clone()))).collect();
    let fresh = mesh::refresh(sim.movers().chain(still).chain(&extra), &mut shapes, &mut known, 0.0, &pool);
    clock.lap("forme");
    if quit() {
        return None;
    }
    let (ground, dirt) = (nest::ground(&sim), nest::tiles(&sim));
    clock.lap("terreno");
    let afar = super::afar::Afar::bake(&sim);
    clock.lap("lontananza");
    let early = early(&sim, &pool);
    clock.lap(&format!("{} riquadri attorno all'arrivo", early.len()));
    (!quit()).then_some(Baked { sim, shapes, fresh, pins, fed: false, ground, dirt, afar, early, first: default() })
}

impl View {
    /// Gli stampi che la scheda video ha già e che valgono in ogni zona.
    pub fn stock(&self) -> HashSet<usize> {
        self.pins.keys().copied().collect()
    }
    /// Passa a un altro mondo.
    pub fn enter(&mut self, sim: Sim) {
        // i miracoli scelti al banco vengono con chi gioca
        let (deck, gifts) = (self.sim.players[0].halo.deck, self.sim.players[0].halo.gifts);
        self.sim = sim;
        (self.sim.players[0].halo.deck, self.sim.players[0].halo.gifts) = (deck, gifts);
        self.pending.clear();
        self.epoch += 1;
        self.shapes.clear();
        // le versioni fini erano di chi stava vicino: gli stampi che restano tornano come prima
        for (t, f) in std::mem::take(&mut self.fine) {
            if let super::fine::Fine::Ready(old, _) = f {
                self.twins.insert((t, 0), old);
            }
        }
        self.twins.retain(|k, _| self.pins.contains_key(&k.0));
        self.known = self.stock();
        self.fresh.clear();
        (self.ground, self.dirt) = (None, None);
        self.afar = default();
        self.first = default();
    }
    pub fn enter_baked(&mut self, b: Baked) {
        self.enter(b.sim);
        STOCK.lock().unwrap().get_or_insert_default().extend(b.pins.iter().map(|p| p.0));
        self.pins.extend(b.pins);
        self.known.extend(b.fresh.iter().filter_map(|f| f.twin));
        (self.shapes, self.fresh) = (b.shapes, b.fresh);
        (self.ground, self.dirt) = (Some(b.ground), Some(b.dirt));
        self.warm = warm();
        self.afar = b.afar;
        self.first = b.first;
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
        let b = bake(Sim::shift(Zone::roll(3), 1, &stop).unwrap(), HashSet::new(), &stop).unwrap();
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
