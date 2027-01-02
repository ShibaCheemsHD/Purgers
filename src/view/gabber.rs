//! Secondo Samuele 6,14: «E Davide danzava davanti al Signore con tutte le sue forze». Nella stanza accanto alla cupola
//! c'è una pista: chi ci mette piede balla hakken, a tempo con ciò che suona davvero.
//! I brani sono gli mp3 nella cartella `music` accanto al gioco. Il ritmo non è scritto da nessuna parte: si misura
//! ascoltando il brano, quindi vale per qualunque canzone. Solo pose e tempo: la stanza è in `club.rs`.
use super::motion::span;
use super::suit::ANKLE;
use super::tumble::Frame;
use bevy::math::{EulerRot, Mat3, Quat, Vec3, vec3};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- il brano

/// Un brano aperto e misurato.
pub struct Song {
    pub name: String,
    /// Stereo intrecciato.
    pub pcm: Vec<[i16; 2]>,
    pub rate: f32,
    pub grid: Grid,
    /// A che campione è arrivato chi suona.
    pub at: AtomicU64,
}
impl Song {
    pub fn seconds(&self) -> f32 {
        self.at.load(Ordering::Relaxed) as f32 / self.rate
    }
}
/// La griglia dei battiti di un brano.
#[derive(Clone, Default, Debug)]
pub struct Grid {
    pub bpm: f32,
    /// Il secondo in cui cade il battito zero.
    pub first: f32,
    /// Per ogni battito, quanto picchia la cassa, 0..1.
    pub hard: Vec<f32>,
    /// I battiti in cui la cassa torna dopo una pausa.
    pub drops: Vec<usize>,
}
impl Grid {
    pub fn beat(&self, t: f32) -> f32 {
        (t - self.first) * self.bpm / 60.0
    }
    pub fn time(&self, beat: f32) -> f32 {
        self.first + beat * 60.0 / self.bpm
    }
    /// Quanto picchia attorno a questo battito: cambia in un paio di colpi, non di scatto.
    pub fn force(&self, beat: f32) -> f32 {
        let at = |k: f32| self.hard.get(k.max(0.0) as usize).copied().unwrap_or(0.0);
        let u = beat - beat.floor();
        at(beat.floor()) * (1.0 - u) + at(beat.floor() + 1.0) * u
    }

    /// Ascolta: dove picchiano i bassi, ogni quanto, da quando.
    pub fn measure(mono: impl Iterator<Item = f32>, rate: f32) -> Grid {
        // solo i bassi, e la loro forza duecento volte al secondo
        const HZ: f32 = 200.0;
        let k = 1.0 - (-TAU * 120.0 / rate).exp();
        // in doppia precisione: dopo tre minuti i campioni sono milioni, e mezzo campione perso a ogni giro sposta il tempo
        let each = rate as f64 / HZ as f64;
        let (mut a, mut b, mut sum, mut n, mut next) = (0.0f32, 0.0f32, 0.0f32, 0u64, each);
        let mut low = vec![];
        for x in mono {
            a += (x - a) * k;
            b += (a - b) * k;
            sum += b * b;
            n += 1;
            if n as f64 >= next {
                low.push((1.0 + 400.0 * (sum / (rate / HZ)).sqrt()).ln());
                sum = 0.0;
                next += each;
            }
        }
        if low.len() < 400 {
            return Grid { bpm: 120.0, ..default() };
        }
        // l'attacco: quanto salgono rispetto a un attimo prima
        let hit: Vec<f32> = (0..low.len()).map(|i| (low[i] - low[i.saturating_sub(4)]).max(0.0)).collect();
        // quanto un ritmo spiega gli attacchi: si fa girare una lancetta e si guarda se puntano tutti dalla stessa parte.
        // A pezzi di dieci secondi: un brano può spostare il battito in una pausa
        let chunk = (HZ * 10.0) as usize;
        let hand = |bpm: f32, part: &[f32], from: usize| {
            let w = TAU * bpm / 60.0 / HZ;
            part.iter().enumerate().fold(Vec2::ZERO, |s, (i, x)| if *x > 0.0 { s + Vec2::from_angle((w as f64 * (from + i) as f64 % TAU as f64) as f32) * *x } else { s })
        };
        let whole = |bpm: f32| hit.chunks(chunk).enumerate().map(|(k, p)| hand(bpm, p, k * chunk).length()).sum::<f32>();
        let (mut best, mut bpm) = (0.0, 120.0);
        for k in 0..=(240 - 84) * 5 {
            let v = 84.0 + k as f32 * 0.2;
            // chi va veloce si riconosce a metà e al doppio: a parità vince ciò che si balla
            let taste = 1.0 - 0.18 * ((v / 165.0).log2()).abs();
            let w = whole(v) * taste;
            if w > best {
                (best, bpm) = (w, v);
            }
        }
        // poi fine, su tutto il brano in un colpo solo: qui un centesimo di battito al minuto si vede
        let fine = |bpm: f32| {
            let all: Vec<Vec2> = hit.chunks(chunk).enumerate().map(|(k, p)| hand(bpm, p, k * chunk)).collect();
            all.windows(2).map(|w| w[0].dot(w[1]) / (w[0].length() * w[1].length()).max(1e-6).sqrt()).sum::<f32>()
        };
        for step in [0.05f32, 0.01, 0.002] {
            let here = (-10..=10).map(|k| bpm + k as f32 * step).max_by(|a, b| fine(*a).total_cmp(&fine(*b)));
            bpm = here.unwrap_or(bpm);
        }
        // un brano scritto al computer va quasi sempre a un numero tondo
        if (bpm - bpm.round()).abs() < 0.04 {
            bpm = bpm.round();
        }
        // da quando: conta la parte che picchia di più
        let loud = hit.chunks(chunk).enumerate().map(|(k, p)| hand(bpm, p, k * chunk));
        let z = loud.fold(Vec2::ZERO, |s, v| s + v * v.length());
        let first = (z.to_angle().rem_euclid(TAU) / TAU) * 60.0 / bpm - 1.5 / HZ;
        // quanto picchia ogni battito, e dove riparte
        let count = ((low.len() as f32 / HZ - first) * bpm / 60.0) as usize;
        let at = |t: f32| ((t * HZ) as usize).min(hit.len() - 1);
        let raw: Vec<f32> = (0..count)
            .map(|k| {
                let t = first + k as f32 * 60.0 / bpm;
                let (a, b) = (at((t - 0.03).max(0.0)), at(t + 0.06));
                hit[a..=b].iter().copied().fold(0.0, f32::max) * low[at(t + 0.05)]
            })
            .collect();
        let mut sorted = raw.clone();
        sorted.sort_by(f32::total_cmp);
        let high = sorted.get(sorted.len() * 7 / 10).copied().unwrap_or(1.0).max(1e-3);
        let strong: Vec<bool> = raw.iter().map(|x| *x > high * 0.45).collect();
        // conta il vicinato: un colpo saltato non è una pausa
        let hard: Vec<f32> = (0..count)
            .map(|k| {
                let r = k.saturating_sub(3)..(k + 5).min(count);
                let n = strong[r.clone()].iter().filter(|x| **x).count() as f32 / r.len() as f32;
                span(n, 0.35, 0.70)
            })
            .collect();
        let drops = (0..count).filter(|k| hard[*k] > 0.5 && hard[k.saturating_sub(12)..*k].iter().all(|x| *x < 0.5)).collect();
        Grid { bpm, first, hard, drops }
    }
}

/// Dove stanno i brani: accanto al gioco, o da dove lo si lancia.
fn shelf() -> Vec<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("music")));
    let mut all: Vec<PathBuf> = [beside, Some(PathBuf::from("music"))]
        .into_iter()
        .flatten()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")))
        .collect();
    all.sort();
    all.dedup_by(|a, b| a.file_name() == b.file_name());
    all
}
fn open(path: &PathBuf) -> Option<Song> {
    use symphonia::core::{audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};
    let file = std::fs::File::open(path).ok()?;
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let how = FormatOptions { enable_gapless: true, ..Default::default() };
    let probed = symphonia::default::get_probe().format(&hint, MediaSourceStream::new(Box::new(file), Default::default()), &how, &MetadataOptions::default()).ok()?;
    let mut format = probed.format;
    let track = format.default_track()?;
    let (id, mut decoder) = (track.id, symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?);
    let (mut pcm, mut rate) = (vec![], 44_100.0);
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        // un pezzo rovinato si salta
        let Ok(sound) = decoder.decode(&packet) else { continue };
        let (spec, n) = (*sound.spec(), sound.capacity() as u64);
        rate = spec.rate as f32;
        let mut buf = SampleBuffer::<i16>::new(n, spec);
        buf.copy_interleaved_ref(sound);
        let c = spec.channels.count().max(1);
        pcm.extend(buf.samples().chunks_exact(c).map(|s| [s[0], s[c.min(2) - 1]]));
    }
    if pcm.len() < rate as usize * 5 {
        return None;
    }
    let grid = Grid::measure(pcm.iter().map(|s| (s[0] as f32 + s[1] as f32) / 65536.0), rate);
    let name = path.file_stem()?.to_string_lossy().into_owned();
    info!("brano «{name}»: {:.2} battiti al minuto, primo a {:.3} s, riparte a {:?}", grid.bpm, grid.first, grid.drops.iter().take(6).map(|k| grid.time(*k as f32)).collect::<Vec<_>>());
    Some(Song { name, pcm, rate, grid, at: AtomicU64::new(0) })
}

/// Chi mette i dischi: quale brano suona, e a che battito si è.
#[derive(Resource)]
pub struct Decks {
    /// I brani da suonare, e quale tocca.
    all: Vec<PathBuf>,
    turn: usize,
    fresh: Arc<Mutex<Option<Arc<Song>>>>,
    busy: bool,
    pub song: Option<Arc<Song>>,
    /// Il battito, liscio: il sonoro avanza a blocchi, questo no.
    pub beat: f32,
    time: f32,
    /// Quanto picchia adesso, e quanto si è presi dal ballo, 0..1.
    pub hard: f32,
    pub on: f32,
    pub dancing: bool,
    /// Da quanto si è fuori dalla pista.
    away: f32,
}
impl Default for Decks {
    fn default() -> Self {
        Decks { all: shelf(), turn: 0, fresh: default(), busy: false, song: None, beat: 0.0, time: 0.0, hard: 0.0, on: 0.0, dancing: false, away: 99.0 }
    }
}
impl Decks {
    /// Il colpo della cassa: 1 quando arriva, poi cala.
    pub fn pulse(&self) -> f32 {
        let u = self.beat - self.beat.floor();
        (1.0 - u).powi(2) * (0.25 + 0.75 * self.hard)
    }
    fn load(&mut self) {
        if self.busy || self.all.is_empty() {
            return;
        }
        self.busy = true;
        let (path, slot) = (self.all[self.turn % self.all.len()].clone(), self.fresh.clone());
        let work = move || {
            let song = open(&path).map(Arc::new);
            if song.is_none() {
                warn!("brano non letto: {}", path.display());
            }
            *slot.lock().unwrap() = song;
        };
        // nei filmati di prova il tempo non corre: si aspetta
        if super::prova::film().is_some() { work() } else { _ = std::thread::spawn(work) }
    }
}
/// Quanto il suono impiega a uscire dalle casse dopo che il mixer l'ha scritto.
const LATE: f32 = 0.045;

/// Tiene il tempo. `floor` = chi gioca è sulla pista, `inside` = è nella stanza, `near` = quanto si sente da dov'è.
pub fn spin(time: Res<Time>, view: Res<super::View>, flow: Res<super::flow::Flow>, desk: Res<super::sound::Desk>, mut decks: ResMut<Decks>) {
    use crate::sim::depot;
    let d = &mut *decks;
    let dt = time.delta_secs().min(0.1);
    let p = &view.sim.players[0];
    let home = view.sim.fence.is_some() && flow.stage == super::flow::Stage::Depot;
    if !home {
        if d.song.is_some() {
            desk.tune(None, 0.0, 1.0);
            (d.song, d.busy, d.dancing, d.on) = (None, false, false, 0.0);
        }
        return;
    }
    // si apre appena si arriva sotto la cupola: quando si entra è già pronto
    if d.song.is_none() && p.pos.z < depot::NAVE.1 {
        d.load();
    }
    if let Some(s) = d.fresh.lock().unwrap().take() {
        desk.tune(Some(s.clone()), 0.0, 1.0);
        (d.time, d.song) = (0.0, Some(s));
    }
    let inside = depot::in_club(p.pos);
    let on = depot::on_floor(p.pos);
    d.dancing = on && d.song.is_some() && p.limp.is_none();
    d.on = (d.on + if d.dancing { dt / 0.25 } else { -dt / 0.35 }).clamp(0.0, 1.0);
    let Some(song) = d.song.clone() else { return };
    // chi mette piede in pista se la merita tutta: si salta a poco prima che la cassa torni
    if on && d.away > 6.0 {
        let now = d.beat.max(0.0) as usize;
        if song.grid.force(d.beat) < 0.5 || d.away > 60.0 {
            let next = song.grid.drops.iter().find(|k| **k > now + 2).or(song.grid.drops.first()).copied().unwrap_or(0);
            let t = song.grid.time(next.saturating_sub(8) as f32).max(0.0);
            desk.seek(t);
            song.at.store((t * song.rate) as u64, Ordering::Relaxed);
            d.time = t;
        }
    }
    d.away = if on { 0.0 } else { d.away + dt };
    // da fuori passa solo la cassa, attraverso il muro
    let far = vec2_xz(p.pos - depot::DOOR).length();
    let (gain, bright) = if inside { (1.0, 1.0) } else { (0.42 * (1.0 - span(far, 1.0, 34.0)).powi(2), 0.10 * (1.0 - span(far, 0.0, 6.0))) };
    desk.tune(None, gain, bright);
    let heard = song.seconds() - LATE;
    d.time += dt;
    let off = heard - d.time;
    if off.abs() > 0.12 { d.time = heard } else { d.time += off * (1.0 - (-3.0 * dt).exp()) }
    d.beat = song.grid.beat(d.time);
    d.hard += (song.grid.force(d.beat) - d.hard) * (1.0 - (-9.0 * dt).exp());
    if song.at.load(Ordering::Relaxed) as usize + 4096 >= song.pcm.len() {
        // finito: il prossimo della pila, o da capo
        d.turn += 1;
        (d.song, d.busy) = (None, false);
        desk.tune(None, 0.0, 1.0);
    }
}
fn vec2_xz(v: Vec3) -> Vec2 {
    vec2(v.x, v.z)
}

// ---------------------------------------------------------------- i passi

/// Ciò che la posa deve sapere del ballo.
#[derive(Clone, Copy, Default, Debug)]
pub struct Dance {
    pub beat: f32,
    pub hard: f32,
    /// Quanto comanda lui, 0..1.
    pub on: f32,
}

fn turn(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
}
fn at(p: Vec3, r: Quat) -> Transform {
    Transform::from_translation(p).with_rotation(r)
}
fn fist(p: Vec3, tips: Vec3, palm: Vec3) -> Transform {
    let y = -tips.normalize();
    let x = (palm - y * palm.dot(y)).normalize();
    at(p, Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}
/// Il calcio: parte un terzo di battito prima, arriva in fondo esatto sul colpo, torna entro mezzo.
fn snap(d: f32) -> f32 {
    if d < 0.0 { span(d, -0.40, -0.02) } else { 1.0 - span(d, 0.10, 0.58) }
}

/// Le figure del hakken. Ogni gamba calcia un battito sì e uno no: mentre una va, l'altra tiene e rimbalza.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    /// Il passo di base: calcio basso in avanti, di tacco, coi pugni che pompano.
    Kick,
    /// Di lato, la punta in fuori, le braccia che falciano.
    Side,
    /// Incrociato davanti all'altra.
    Cross,
    /// Ginocchio alto e pestone, un pugno al cielo.
    Stomp,
    /// Il passo base girando su sé stesso.
    Spin,
    /// Avanti di tacco e subito dietro di punta: due colpi per battito.
    Double,
}
/// Otto battiti per figura; la fila non si ripete prima di un minuto e mezzo.
const ROUTINE: [Move; 16] = {
    use Move::*;
    [Kick, Kick, Side, Kick, Cross, Double, Stomp, Stomp, Kick, Spin, Side, Cross, Double, Double, Spin, Stomp]
};
pub fn figure(beat: f32) -> Move {
    ROUTINE[(beat.max(0.0) / 8.0) as usize % ROUTINE.len()]
}

/// Un piede: dove sta la caviglia e come è girato. `k` = quanto è avanti il calcio, `x` = da che parte sta.
fn foot(m: Move, x: f32, k: f32, d: f32) -> (Transform, Vec3) {
    let rest = vec3(x * 0.17, ANKLE, 0.13);
    let (to, pitch, yaw, knee) = match m {
        Move::Kick | Move::Spin => (vec3(x * 0.14, 0.33, -0.60), 0.62, 0.0, vec3(x * 0.15, 0.3, -1.0)),
        Move::Side => (vec3(x * 0.68, 0.24, -0.16), 0.30, -x * 0.95, vec3(x * 0.9, 0.2, -0.7)),
        Move::Cross => (vec3(x * -0.24, 0.30, -0.52), 0.50, x * 0.45, vec3(x * 0.2, 0.2, -1.0)),
        Move::Stomp => (vec3(x * 0.24, ANKLE, -0.20), 0.0, -x * 0.25, vec3(x * 0.35, 0.2, -1.0)),
        Move::Double => (vec3(x * 0.16, 0.26, -0.55), 0.55, 0.0, vec3(x * 0.15, 0.2, -1.0)),
    };
    let mut p = rest.lerp(to, k);
    // tra un appoggio e l'altro il piede si stacca: mai strisciato
    p.y += 0.17 * (k * PI).sin();
    let mut tilt = pitch * k;
    if m == Move::Stomp {
        // su alto prima del colpo, poi giù di peso
        let up = span(d, -0.95, -0.45) * (1.0 - span(d, -0.22, 0.0));
        p = p.lerp(vec3(x * 0.19, 0.72, -0.30), up);
        tilt = -0.35 * up;
    }
    if m == Move::Double {
        // il secondo colpo: la punta batte dietro
        let back = span(d, 0.28, 0.50) * (1.0 - span(d, 0.60, 0.95));
        p = p.lerp(vec3(x * 0.20, 0.24, 0.34), back);
        tilt -= 1.0 * back;
    }
    (at(p, turn(yaw * k, tilt, 0.0)), knee)
}

/// La posa di questo istante, coi piedi nell'origine e lo sguardo verso -z.
pub fn pose(c: &Dance) -> Frame {
    let b = c.beat.max(0.0);
    let u = b.fract();
    // quanto manca, o da quanto è passato, il colpo di ogni gamba: la destra nei battiti pari
    let since = [0, 1].map(|n| (b - n as f32 + 1.0).rem_euclid(2.0) - 1.0);
    let kick = since.map(snap);
    // ogni gamba tiene la figura del suo colpo: la cambia solo mentre è sotto il corpo, così non salta
    let own = [0, 1].map(|n| figure(b - since[n] + 0.1));
    let legs = [0, 1].map(|n| foot(own[n], 1.0 - 2.0 * n as f32, kick[n], since[n]));
    // busto e braccia scivolano da una figura all'altra nel battito a cavallo del cambio
    let (was, m) = (figure(b - 0.5), figure(b + 0.5));
    let into = span(b - (b / 8.0).round() * 8.0, -0.5, 0.5);
    let is = |k: Move| (was == k) as i32 as f32 * (1.0 - into) + (m == k) as i32 as f32 * into;
    let side = kick[0] - kick[1];
    // cade sul colpo e rimbalza in mezzo
    let drop = (1.0 - u).powi(3) + u.powi(5);
    let hop = (u * PI).sin();
    let crouch = 0.05 * is(Move::Stomp);
    let hips = vec3(-0.075 * side, 0.845 - crouch - 0.085 * drop + 0.060 * hop, 0.08);
    let sway = 1.0 + 0.5 * is(Move::Side);
    let mut f = Frame {
        hips: at(hips, turn(0.38 * side * sway, 0.02, 0.09 * side)),
        chest: turn(-0.52 * side * sway, -0.14 - 0.20 * drop, -0.12 * side),
        feet: legs.map(|l| l.0),
        knees: legs.map(|l| l.1),
        toes: [0, 1].map(|n| if own[n] == Move::Double { 0.7 * span(since[n], 0.28, 0.5) * (1.0 - span(since[n], 0.6, 0.95)) } else { 0.0 }),
        hands: [Transform::IDENTITY; 2],
        elbows: [vec3(0.9, -0.5, 0.5), vec3(-0.9, -0.5, 0.5)],
        gun: at(vec3(0.0, 1.1, 0.2), Quat::IDENTITY),
    };
    let chest = f.chest;
    let core = hips + Vec3::Y * 0.30;
    for n in 0..2 {
        let x = 1.0 - 2.0 * n as f32;
        // il braccio opposto alla gamba va avanti
        let pump = kick[1 - n];
        let shape = |m: Move| match m {
            Move::Kick | Move::Spin | Move::Double => {
                let back = vec3(x * 0.50, 0.04, -0.08);
                let out = vec3(x * 0.16, 0.46, -0.58);
                (back.lerp(out, pump), vec3(-x * 0.3, 0.5 - 0.3 * pump, -1.0), vec3(-x, 0.0, 0.0))
            }
            // le due braccia falciano insieme, dalla parte opposta al piede
            Move::Side => (vec3(x * 0.30 - 0.26 * side, 0.24 + 0.05 * x * side, -0.46), vec3(-side * 0.6, 0.2, -1.0), vec3(-x, 0.0, 0.0)),
            // davanti al petto, uno sopra l'altro, e si scambiano
            Move::Cross => (vec3(x * (0.34 - 0.20 * pump), 0.20 + 0.20 * pump, -0.44 - 0.08 * pump), vec3(-x * 0.9, 0.3, -0.6), vec3(0.0, -1.0, 0.2)),
            Move::Stomp => {
                let low = vec3(x * 0.42, 0.14, -0.28);
                let sky = vec3(x * 0.34, 0.98, -0.20);
                (low.lerp(sky, pump), vec3(-x * 0.1, 0.35 + pump, -1.0 + pump), vec3(-x, 0.0, -0.2))
            }
        };
        let hand = |m: Move| {
            let (p, tips, palm) = shape(m);
            fist(core + chest * p, chest * tips, chest * palm)
        };
        f.hands[n] = super::motion::blend(hand(was), hand(m), into);
        f.elbows[n] = f.elbows[n].lerp(vec3(x, -0.3 + 0.2 * pump, 0.3), is(Move::Stomp));
    }
    if figure(b) == Move::Spin {
        // un giro in otto battiti, a quarti: si gira mentre si è in aria, sul colpo si è già lì
        let k = (b / 8.0).fract() * 8.0;
        let yaw = (k.floor() + span(k.fract(), 0.35, 0.95)) * TAU / 8.0;
        f = super::plunge::about(&f, Quat::from_rotation_y(yaw), Vec3::ZERO);
    }
    // quando la cassa tace: si aspetta a metà tempo, pugni alti e testa che conta, le ali che si aprono
    f.mix(&wait(b), 1.0 - span(c.hard, 0.15, 0.75))
}
fn wait(b: f32) -> Frame {
    let w = (b * 0.5 * TAU).cos();
    let nod = (b * TAU).cos();
    let hips = vec3(0.05 * w, 0.90 + 0.018 * nod, 0.03);
    let chest = turn(0.12 * w, 0.10 + 0.05 * nod, 0.06 * w);
    Frame {
        hips: at(hips, turn(-0.08 * w, -0.04, 0.05 * w)),
        chest,
        feet: [at(vec3(0.27, ANKLE, 0.02), turn(-0.30, 0.0, 0.0)), at(vec3(-0.27, ANKLE, 0.02), turn(0.30, 0.0, 0.0))],
        knees: [vec3(0.30, 0.2, -1.0), vec3(-0.30, 0.2, -1.0)],
        toes: [0.0; 2],
        hands: [1.0f32, -1.0].map(|x| fist(hips + vec3(0.0, 0.30, 0.0) + chest * vec3(x * 0.46, 0.88 + 0.05 * nod, -0.16), vec3(-x * 0.15, 1.0, -0.2), vec3(-x, 0.0, -0.3))),
        elbows: [vec3(1.0, -0.1, 0.2), vec3(-1.0, -0.1, 0.2)],
        gun: at(vec3(0.0, 1.1, 0.2), Quat::IDENTITY),
    }
}
/// Le ali: si aprono quando si aspetta, e sul colpo sbattono.
pub fn wings(c: &Dance) -> (f32, f32) {
    let u = c.beat - c.beat.floor();
    let hit = (1.0 - u).powi(3) + u.powi(6);
    (0.90 - 0.42 * c.hard + 0.10 * hit, 0.20 - (0.25 + 0.45 * c.hard) * hit)
}

/// Le sei ali mentre si balla, a una a una. `x` = da che parte sta: 1 a destra, -1 a sinistra.
/// Le grandi: quanto vanno avanti, quanto su, quanto la punta è ripiegata. Le alte e le basse: quanto in avanti, quanto in fuori.
#[derive(Clone, Copy, Debug)]
pub struct Plume {
    pub main: Vec3,
    pub crest: Vec2,
    pub hem: Vec2,
}
impl Plume {
    fn mix(self, o: Plume, k: f32) -> Plume {
        Plume { main: self.main.lerp(o.main, k), crest: self.crest.lerp(o.crest, k), hem: self.hem.lerp(o.hem, k) }
    }
}
/// Nel picchio ogni figura ha il suo modo di battere le ali. Nel silenzio fanno come i serafini di Isaia 6, 2: due coprono
/// la faccia, due i piedi, e con due si vola. Quando la cassa riparte si spalancano tutte insieme.
pub fn plume(c: &Dance, x: f32) -> Plume {
    let b = c.beat.max(0.0);
    let n = (x < 0.0) as usize;
    let kick = [0, 1].map(|n| snap((b - n as f32 + 1.0).rem_euclid(2.0) - 1.0));
    // come le braccia: va avanti l'ala opposta alla gamba che calcia
    let pump = kick[1 - n];
    let side = (kick[0] - kick[1]) * x;
    // un'onda ogni due battiti: due ali di ferro non sbattono intere a ogni colpo
    let wave = 0.5 + 0.5 * (b * PI).cos();
    let quick = (b * TAU * 2.0).cos();
    let on = |m: Move| match m {
        // pugni d'ala, uno per parte
        Move::Kick => Plume { main: vec3(-0.50 + 0.85 * pump, -0.25 + 1.05 * pump, 0.75 * (1.0 - pump)), crest: vec2(-0.10 - 0.35 * pump, 0.35 + 0.45 * (1.0 - pump)), hem: vec2(0.10 - 0.45 * pump, 0.25 + 0.50 * pump) },
        // pale larghe che tagliano l'aria
        Move::Spin => Plume { main: vec3(-0.12, 0.22 + 0.16 * wave, 0.0), crest: vec2(0.25, 1.05), hem: vec2(-0.35, 0.95) },
        // falciano tutte dalla stessa parte: una in cielo, l'altra a terra
        Move::Side => Plume { main: vec3(0.05 - 0.30 * side, 0.32 + 0.80 * side, 0.28 - 0.28 * side), crest: vec2(-0.10, 0.55 + 0.50 * side), hem: vec2(-0.10, 0.50 - 0.40 * side) },
        // si chiudono davanti come un mantello e si strappano aperte
        Move::Cross => Plume { main: vec3(1.05 - 1.50 * wave, 0.02 + 0.35 * wave, 0.55 * (1.0 - wave)), crest: vec2(-0.45 + 0.50 * wave, 0.20 + 0.70 * wave), hem: vec2(0.30 - 0.50 * wave, 0.15 + 0.65 * wave) },
        // su tutte, poi giù col piede
        Move::Stomp => Plume { main: vec3(-0.05, 1.25 - 1.55 * wave, 0.25 * wave), crest: vec2(-0.25 * wave, 0.15 + 0.90 * wave), hem: vec2(-0.25, 0.25 + 0.75 * (1.0 - wave)) },
        // un tremito fitto, due volte a battito
        Move::Double => Plume { main: vec3(-0.15, 0.55 + 0.20 * quick, 0.35 - 0.25 * quick), crest: vec2(-0.15, 0.60 - 0.22 * quick), hem: vec2(-0.10, 0.45 + 0.22 * quick) },
    };
    let into = span(b - (b / 8.0).round() * 8.0, -0.5, 0.5);
    let hard = on(figure(b - 0.5)).mix(on(figure(b + 0.5)), into);
    let slow = (b * TAU / 8.0).sin();
    let veil = Plume { main: vec3(0.10, 0.58 + 0.26 * slow, 0.12 - 0.11 * slow), crest: vec2(-0.95, -0.30), hem: vec2(0.42, -0.04) };
    veil.mix(hard, span(c.hard, 0.15, 0.75))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::suit::{ARM, LEG};

    /// Una cassa finta a un ritmo dato, con una pausa: la misura deve ritrovare ritmo, inizio e ripartenza.
    #[test]
    fn il_ritmo_si_ritrova() {
        for (bpm, first) in [(190.0f32, 0.11f32), (174.5, 0.05), (128.0, 0.30)] {
            let (rate, t) = (11_025.0f32, 60.0 / bpm);
            let quiet = 24.0..34.0;
            let sound = (0..(60.0 * rate) as usize).map(|i| {
                let s = i as f32 / rate;
                let u = (s - first).rem_euclid(t);
                let beat = ((s - first) / t).floor() * t + first;
                if quiet.contains(&beat) || s < first { 0.0 } else { (TAU * 55.0 * u).sin() * (-u * 18.0).exp() * 0.8 }
            });
            let g = Grid::measure(sound, rate);
            assert!((g.bpm - bpm).abs() < 0.06, "{bpm}: trovati {}", g.bpm);
            let off = ((g.first - first) / t + 0.5).rem_euclid(1.0) - 0.5;
            assert!((off * t).abs() < 0.02, "{bpm}: fuori di {:.3} s", off * t);
            assert!(g.force(g.beat(10.0)) > 0.8 && g.force(g.beat(29.0)) < 0.2, "{bpm}: la pausa non si sente");
            assert!(g.drops.iter().any(|k| (g.time(*k as f32) - 34.0).abs() < 1.5), "{bpm}: {:?}", g.drops);
        }
    }
    /// Il brano vero che c'è in `music/`: a mano, perché non sta nel repository.
    #[test]
    #[ignore]
    fn brano_vero() {
        let s = open(&shelf()[0]).expect("nessun brano in music/");
        let g = &s.grid;
        println!("{} a {:.3}, primo {:.3}, riparte {:?}", s.name, g.bpm, g.first, g.drops.iter().map(|k| g.time(*k as f32)).collect::<Vec<_>>());
        // pezzo per pezzo: di quanto la cassa sta fuori dalla griglia
        let (r, t) = (s.rate as f64, 60.0 / g.bpm as f64);
        for c in 0..(s.pcm.len() as f64 / r / 10.0) as usize {
            let (mut z, mut a, mut b, mut old) = (Vec2::ZERO, 0.0f32, 0.0f32, 0.0f32);
            for i in (c as f64 * 10.0 * r) as usize..((c + 1) as f64 * 10.0 * r) as usize {
                a += (s.pcm[i][0] as f32 / 32768.0 - a) * 0.017;
                b = b.max(a.abs()) * 0.9995;
                if i % 220 == 0 {
                    let u = ((i as f64 / r - g.first as f64) / t).rem_euclid(1.0) as f32;
                    z += Vec2::from_angle(u * TAU) * (b - old).max(0.0);
                    old = b;
                }
            }
            let m = g.beat(c as f32 * 10.0 + 5.0) as usize;
            let hard = (m..m + 1).map(|k| g.force(k as f32)).sum::<f32>();
            println!("{:>4} s  fuori di {:+.3} s  forza {:.2}  picchia {:.2}", c * 10, z.to_angle() / TAU * t as f32, z.length(), hard);
        }
    }
    /// Le ali non scattano mai: fra due fotogrammi girano di poco, anche nel cambio di figura.
    #[test]
    fn le_ali_non_scattano() {
        let dt = 190.0 / 60.0 / 120.0;
        let (mut last, mut worst) = ([None::<Plume>; 2], (0.0f32, 0.0f32));
        for k in 0..(128.0 / dt) as usize {
            let beat = k as f32 * dt;
            for n in 0..2 {
                let p = plume(&Dance { beat, hard: 1.0, on: 1.0 }, 1.0 - 2.0 * n as f32);
                if let Some(l) = last[n] {
                    let d = (p.main - l.main).abs().max_element().max((p.crest - l.crest).abs().max_element()).max((p.hem - l.hem).abs().max_element());
                    if d > worst.0 { worst = (d, beat) }
                }
                last[n] = Some(p);
            }
        }
        println!("scatto più largo {:.3} rad a {:.2}", worst.0, worst.1);
        assert!(worst.0 < 0.22, "{worst:?}");
    }
    /// Nessun osso stirato, nessun piede sotto terra, nessuno strappo tra un fotogramma e l'altro.
    #[test]
    fn il_ballo_sta_nelle_ossa() {
        let (mut last, dt): (Option<Frame>, f32) = (None, 190.0 / 60.0 / 120.0);
        let mut worst = (0.0f32, 0.0f32, 0.0f32, 0.0);
        for k in 0..(128.0 / dt) as usize {
            let beat = k as f32 * dt;
            let f = pose(&Dance { beat, hard: 1.0, on: 1.0 });
            let b = f.solve();
            for n in 0..2 {
                assert!(f.feet[n].translation.y > ANKLE - 0.005, "piede sotto terra a {beat:.2}");
                let leg = b.legs[n].0.translation.distance(f.feet[n].translation) / (LEG.0 + LEG.1);
                let arm = (b.chest * b.arms[n].0.translation).distance(f.hands[n].translation) / (ARM.0 + ARM.1);
                worst = (worst.0.max(leg), worst.1.max(arm), worst.2, worst.3);
                if let Some(l) = &last {
                    let d = l.feet[n].translation.distance(f.feet[n].translation).max(l.hands[n].translation.distance(f.hands[n].translation));
                    if d > worst.2 {
                        (worst.2, worst.3) = (d, beat);
                    }
                }
            }
            last = Some(f);
        }
        println!("gamba {:.3}, braccio {:.3}, passo più lungo {:.3} m a {:.2}", worst.0, worst.1, worst.2, worst.3);
        assert!(worst.0 < 1.02 && worst.1 < 1.02 && worst.2 < 0.14, "{worst:?}");
    }
}
