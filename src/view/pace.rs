//! Quanto corre il gioco: ogni pochi secondi una riga in `purgers-prestazioni.txt`, accanto al gioco.
//! Sul computer di chi gioca è l'unico modo di sapere cosa pesa, quindi si scrive da solo e non costa quasi niente.
use super::{Cam, NAMED, View};
use crate::view::opts::Opts;
use bevy::camera::visibility::{CascadesVisibleEntities, VisibleEntities};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::PrimaryWindow;
use std::io::Write;
use std::time::Instant;

/// Durata di una riga, in secondi, e righe al massimo: due ore e mezza.
const ROW: f32 = 5.0;
const ROWS: usize = 1800;

#[derive(Resource)]
pub struct Pace {
    /// Durata di ogni fotogramma della riga aperta, in millisecondi.
    frames: Vec<f32>,
    /// Passi di simulazione e aggiornamento delle superfici: somma, peggiore, quante volte.
    pub sim: Cost,
    pub skin: Cost,
    /// Dall'inizio alla fine del lavoro del processore, scheda video esclusa.
    main: Cost,
    begun: Instant,
    /// Triangoli di ogni superficie: dopo averla mandata alla scheda video il gioco non la tiene più.
    size: HashMap<AssetId<Mesh>, u32>,
    file: Option<std::fs::File>,
    rows: usize,
    foes: usize,
    clock: f32,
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
            begun: Instant::now(),
            size: default(),
            file: None,
            rows: 0,
            foes: 0,
            clock: 0.0,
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

pub fn begin(mut pace: ResMut<Pace>) {
    pace.begun = Instant::now();
}

/// Va dopo tutto il resto del fotogramma, quando si sa cosa si vede.
pub fn close(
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
    let row = format!(
        "{:>5.0} s | {fps:>4.0} fps, lenti {low:>4.0}, peggiore {worst:>4.0} ms | nemici {:>3} | simulazione {:.1} ms \
         (max {:.0}), superfici {:.1} (max {:.0}), processore {:.1} (max {:.0}) | in vista {things} oggetti, {:.2} M \
         triangoli, ombre del sole {:.2} M",
        time.elapsed_secs(),
        pace.foes,
        pace.sim.mean(),
        pace.sim.worst,
        pace.skin.mean(),
        pace.skin.worst,
        pace.main.mean(),
        pace.main.worst,
        tris as f32 / 1e6,
        dark as f32 / 1e6,
    );
    if super::prova::running() {
        println!("RITMO {row}");
    } else {
        if pace.file.is_none() {
            let path = std::env::current_exe().map(|p| p.with_file_name("purgers-prestazioni.txt"));
            pace.file = path.ok().and_then(|p| std::fs::File::create(p).ok());
            if let (Some(f), Some(c)) = (&mut pace.file, &card) {
                let (w, h) = (window.physical_width(), window.physical_height());
                _ = writeln!(f, "{NAMED}\nScheda video: {} ({:?}, {:?})\nFinestra {w} x {h}", c.name, c.device_type, c.backend);
                _ = writeln!(f, "Opzioni: {}\n", opts.brief());
            }
        }
        if let Some(f) = &mut pace.file {
            _ = writeln!(f, "{row}");
        }
    }
    pace.frames.clear();
    (pace.sim, pace.skin, pace.main, pace.foes) = default();
}

#[test]
fn il_ritmo_conta_i_fotogrammi_lenti() {
    let mut f = vec![10.0; 198];
    f.extend([50.0, 50.0]);
    let (mean, low, worst) = sum_up(&mut f);
    assert!((96.0..97.0).contains(&mean) && (low - 20.0).abs() < 0.1 && worst == 50.0, "{mean} {low} {worst}");
    assert_eq!(sum_up(&mut []), (0.0, 0.0, 0.0));
}
