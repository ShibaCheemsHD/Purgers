//! Quanto corre il gioco: ogni secondo una riga in `purgers-prestazioni.txt`, accanto al gioco.
//! Sul computer di chi gioca è l'unico modo di sapere cosa pesa, quindi si scrive da solo e non costa quasi niente.
use super::{Cam, NAMED, View};
use crate::view::opts::Opts;
use bevy::camera::visibility::{CascadesVisibleEntities, VisibleEntities};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, PipelineDescriptor};
use bevy::render::renderer::RenderAdapterInfo;
use bevy::render::view::window::prepare_windows;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::PrimaryWindow;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;

/// Durata di una riga, in secondi, e righe al massimo: due ore.
const ROW: f32 = 1.0;
const ROWS: usize = 7200;

#[derive(Resource)]
pub struct Pace {
    /// Durata di ogni fotogramma della riga aperta, in millisecondi.
    frames: Vec<f32>,
    /// Passi di simulazione e aggiornamento delle superfici: somma, peggiore, quante volte.
    pub sim: Cost,
    pub skin: Cost,
    /// Dall'inizio alla fine del lavoro del processore, scheda video esclusa.
    main: Cost,
    /// Lo stesso, solo dell'ultimo fotogramma, in secondi.
    pub last: f32,
    begun: Instant,
    /// Triangoli di ogni superficie: dopo averla mandata alla scheda video il gioco non la tiene più.
    size: HashMap<AssetId<Mesh>, u32>,
    file: Option<std::fs::File>,
    rows: usize,
    foes: usize,
    clock: f32,
    /// Superfici rifatte, e corpi della simulazione nell'ultimo fotogramma.
    pub redone: u32,
    pub bodies: usize,
    /// La tappa della prova `folla`, e cosa tiene fermo: la simulazione, le superfici.
    pub leg: &'static str,
    pub stop: (bool, bool),
}
#[derive(Default, Clone, Copy)]
pub struct Cost {
    sum: f32,
    worst: f32,
    n: u32,
}
impl Cost {
    pub fn add(&mut self, since: Instant) {
        let ms = since.elapsed().as_secs_f32() * 1e3;
        (self.sum, self.worst, self.n) = (self.sum + ms, self.worst.max(ms), self.n + 1);
    }
    fn mean(&self) -> f32 {
        self.sum / self.n.max(1) as f32
    }
}
impl Default for Pace {
    fn default() -> Pace {
        Pace {
            frames: vec![],
            sim: default(),
            skin: default(),
            main: default(),
            last: 0.0,
            begun: Instant::now(),
            size: default(),
            file: None,
            rows: 0,
            foes: 0,
            clock: 0.0,
            redone: 0,
            bodies: 0,
            leg: "",
            stop: (false, false),
        }
    }
}
/// Il disegno va su un altro filo, in un mondo a parte: i suoi tempi passano da qui, in microsecondi. Preparare i dati,
/// aspettare lo schermo libero, finire i preparativi, dare gli ordini alla scheda video.
const STEPS: [&str; 5] = ["dati", "code", "attesa", "gruppi", "ordini"];
static DRAWN: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
static DRAWS: AtomicU32 = AtomicU32::new(0);

#[derive(Resource)]
struct Lap(Instant);
fn lap<const K: usize>(mut l: ResMut<Lap>) {
    DRAWN[K].fetch_add(l.0.elapsed().as_micros() as u32, Relaxed);
    l.0 = Instant::now();
}
pub fn plugin(app: &mut App) {
    app.insert_resource(Tick(Instant::now())).init_resource::<Pace>().add_systems(First, begin).add_systems(Last, close);
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    use RenderSystems::{Cleanup, CreateViews, ExtractCommands, Prepare, PrepareMeshes, Queue};
    render.insert_resource(Lap(Instant::now())).add_systems(
        Render,
        (
            (|mut l: ResMut<Lap>| l.0 = Instant::now()).before(ExtractCommands),
            lap::<0>.after(PrepareMeshes).before(CreateViews),
            lap::<1>.after(CreateViews).before(prepare_windows),
            lap::<2>.after(prepare_windows).before(Queue),
            lap::<3>.after(Prepare).before(RenderSystems::Render),
            (lap::<4>, || _ = DRAWS.fetch_add(1, Relaxed), late).chain().after(RenderSystems::Render).before(Cleanup),
        ),
    );
}

/// Ogni modo di disegnare va preparato dalla scheda video la prima volta che serve, e fino ad allora la cosa non si vede.
/// Qui si scrive quali arrivano tardi: devono stare tutti in `nursery.rs`.
fn late(cache: Res<PipelineCache>, mut n: Local<usize>) {
    let new: Vec<_> = cache.pipelines().skip(*n).collect();
    *n += new.len();
    for p in new {
        if let PipelineDescriptor::RenderPipelineDescriptor(d) = &p.descriptor {
            let defs: Vec<String> = d.fragment.iter().flat_map(|f| &f.shader_defs).map(|d| format!("{d:?}")).filter(|d| !d.contains("MAX_") && !d.contains("Int")).collect();
            let cull = d.primitive.cull_mode;
            crate::diary::note(format!("DISEGNO NUOVO {} cull {cull:?} campioni {} vertici {} {}", d.label.as_deref().unwrap_or("?"), d.multisample.count, d.vertex.buffers.iter().map(|b| b.attributes.len()).sum::<usize>(), if super::prova::running() { defs.join(" ") } else { String::new() }));
        }
    }
}

/// Media, uno per cento più lento e peggiore, in fotogrammi al secondo e millisecondi.
fn sum_up(frames: &mut [f32]) -> (f32, f32, f32) {
    if frames.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    frames.sort_by(f32::total_cmp);
    let slow = &frames[frames.len() - (frames.len() / 100).max(1)..];
    let mean = |l: &[f32]| 1e3 * l.len() as f32 / l.iter().sum::<f32>().max(1e-3);
    (mean(frames), mean(slow), frames[frames.len() - 1])
}

/// I gruppi del fotogramma, nell'ordine di `mod.rs`: quando uno scatto è colpa del processore si sa di chi.
const GROUPS: [&str; 18] = [
    "stile e cielo", "tuffo", "camera", "luce", "pezzi", "ammaccature", "pelle", "terreno", "angelo", "effetti", "tratto", "suoni",
    "interfaccia", "erba", "simulazione", "comandi e fasi", "bestie e monti", "nidi e cose",
];
static MARKS: [AtomicU32; 18] = [const { AtomicU32::new(0) }; 18];
/// Gli stessi, sommati da quando si è letto l'ultima volta, e in quanti fotogrammi.
static SUMS: [AtomicU32; 18] = [const { AtomicU32::new(0) }; 18];
static SEEN: AtomicU32 = AtomicU32::new(0);
static FRAMES: AtomicU32 = AtomicU32::new(1);
/// Quanti fotogrammi sono passati dall'avvio.
pub fn frames() -> u32 {
    FRAMES.load(Relaxed)
}
/// Quanto è costato in media ogni gruppo, dal più caro, e poi si riparte da zero.
pub fn groups() -> String {
    let n = SEEN.swap(0, Relaxed).max(1) as f32 * 1e3;
    let mut all: Vec<(f32, &str)> = SUMS.iter().zip(GROUPS).map(|(m, g)| (m.swap(0, Relaxed) as f32 / n, g)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.iter().filter(|x| x.0 > 0.05).map(|(ms, g)| format!(" {g} {ms:.2}")).collect()
}
#[derive(Resource)]
pub struct Tick(Instant);
pub fn mark<const K: usize>(mut t: ResMut<Tick>) {
    let us = t.0.elapsed().as_micros() as u32;
    MARKS[K].store(us, Relaxed);
    SUMS[K].fetch_add(us, Relaxed);
    t.0 = Instant::now();
}
/// Oltre questi millisecondi uno scatto si scrive.
const JOLT: f32 = 40.0;

fn begin(mut pace: ResMut<Pace>, mut t: ResMut<Tick>) {
    t.0 = Instant::now();
    pace.begun = Instant::now();
}

/// Va dopo tutto il resto del fotogramma, quando si sa cosa si vede.
fn close(
    mut pace: ResMut<Pace>,
    time: Res<Time<Real>>,
    view: Res<View>,
    opts: Res<Opts>,
    card: Option<Res<RenderAdapterInfo>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut news: MessageReader<AssetEvent<Mesh>>,
    meshes: Res<Assets<Mesh>>,
    all: Query<&Mesh3d>,
    seen: Single<&VisibleEntities, With<Cam>>,
    suns: Query<&CascadesVisibleEntities>,
) {
    let pace = &mut *pace;
    for e in news.read() {
        match e {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                if let Some(i) = meshes.get(*id).and_then(|m| m.indices()) {
                    pace.size.insert(*id, i.len() as u32 / 3);
                }
            }
            AssetEvent::Removed { id } => _ = pace.size.remove(id),
            _ => {}
        }
    }
    let begun = pace.begun;
    pace.main.add(begun);
    SEEN.fetch_add(1, Relaxed);
    FRAMES.fetch_add(1, Relaxed);
    pace.last = begun.elapsed().as_secs_f32();
    if pace.last * 1e3 > JOLT {
        let mut all: Vec<(f32, &str)> = MARKS.iter().zip(GROUPS).map(|(m, n)| (m.load(Relaxed) as f32 / 1e3, n)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let who: String = all.iter().take(3).map(|(ms, n)| format!(" {n} {ms:.0}")).collect();
        crate::diary::note(format!("SCATTO di {:.0} ms:{who}", pace.last * 1e3));
    }
    pace.frames.push(time.delta_secs() * 1e3);
    pace.foes = pace.foes.max(view.sim.foes_alive());
    pace.clock += time.delta_secs();
    if pace.clock < ROW || pace.rows >= ROWS {
        return;
    }
    pace.clock = 0.0;
    pace.rows += 1;
    let count = |list: &mut dyn Iterator<Item = &Entity>| {
        list.filter_map(|e| pace.size.get(&all.get(*e).ok()?.0.id()))
            .fold((0u32, 0u64), |(n, t), k| (n + 1, t + *k as u64))
    };
    let (things, tris) = count(&mut seen.entities.values().flatten());
    let (_, dark) = count(&mut suns.iter().flat_map(|s| s.entities.values().flatten().flat_map(|m| &m.entities)));
    let (fps, low, worst) = sum_up(&mut pace.frames);
    let n = DRAWS.swap(0, Relaxed).max(1) as f32;
    let draw: String =
        STEPS.iter().zip(&DRAWN).map(|(s, d)| format!(" {s} {:.1}", d.swap(0, Relaxed) as f32 / 1e3 / n)).collect();
    let notes: String = crate::diary::notes().into_iter().map(|n| format!("        {n}\n")).collect();
    let row = notes + &format!(
        "{:>5.0} s | {fps:>4.0} fps, lenti {low:>4.0}, peggiore {worst:>4.0} ms | nemici {:>3} | simulazione {:.1} ms \
         (max {:.0}), superfici {:.1} (max {:.0}) rifatte {}, gioco in tutto {:.1} (max {:.0}) | disegno:{draw} | corpi {}, in vista {things} oggetti, {:.2} M \
         triangoli, ombre del sole {:.2} M{}{}",
        time.elapsed_secs(),
        pace.foes,
        pace.sim.mean(),
        pace.sim.worst,
        pace.skin.mean(),
        pace.skin.worst,
        pace.redone,
        pace.main.mean(),
        pace.main.worst,
        pace.bodies,
        tris as f32 / 1e6,
        dark as f32 / 1e6,
        if pace.leg.is_empty() { "" } else { " | " },
        pace.leg,
    );
    let row = row + "\n        gruppi:" + &groups();
    // le prove con le immagini hanno un tempo finto
    if super::prova::running() {
        println!("RITMO {row}");
    }
    if !super::prova::running() || !pace.leg.is_empty() {
        if pace.file.is_none() {
            let path = std::env::current_exe().map(|p| {
                let kind = super::crowd::biome().map_or(String::new(), |b| format!("-{b}"));
                p.with_file_name(format!("purgers-prestazioni{kind}.txt"))
            });
            pace.file = path.ok().and_then(|p| std::fs::File::create(p).ok());
            if let (Some(f), Some(c)) = (&mut pace.file, &card) {
                let (w, h) = (window.physical_width(), window.physical_height());
                _ = writeln!(
                    f,
                    "{NAMED}\nScheda video: {} ({:?}, {:?})\nFinestra {w} x {h}",
                    c.name, c.device_type, c.backend
                );
                _ = writeln!(f, "Opzioni: {}\n", opts.brief());
            }
        }
        if let Some(f) = &mut pace.file {
            _ = writeln!(f, "{row}");
        }
    }
    pace.frames.clear();
    (pace.sim, pace.skin, pace.main, pace.foes, pace.redone) = default();
}

#[test]
fn il_ritmo_conta_i_fotogrammi_lenti() {
    let mut f = vec![10.0; 198];
    f.extend([50.0, 50.0]);
    let (mean, low, worst) = sum_up(&mut f);
    assert!((96.0..97.0).contains(&mean) && (low - 20.0).abs() < 0.1 && worst == 50.0, "{mean} {low} {worst}");
    assert_eq!(sum_up(&mut []), (0.0, 0.0, 0.0));
}
