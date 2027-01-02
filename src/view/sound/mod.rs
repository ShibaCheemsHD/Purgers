//! I suoni: chi suona cosa, quanto forte, da che parte. I nomi e i volumi stanno in `cue.rs`, i suoni in `bank.rs`,
//! la somma in `mixer.rs`.
mod bank;
mod cue;
mod mixer;

use super::opts::Opts;
use super::{Look, View};
use crate::sim::matter::{self, Break};
use crate::sim::miracle::{Element, Piece, Plague, Sign};
use crate::sim::voxel::mat;
use crate::sim::{Arm, Ev, Snd};
use bank::{Clip, RATE};
use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use cue::Cue;
use mixer::{Mixer, Order, Play};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// Secondi tra un colpo e l'altro della Caldaia a freddo: chi arriva più fitto suona più piano.
const BEAT: f32 = 0.11667;
/// Secondi che gli angeli aspettano prima di ricantare un elemento.
const CHOIR: f32 = 0.9;

type Clips = HashMap<String, Vec<Clip>>;

/// Il filo verso il mixer, e i suoni man mano che sono pronti.
#[derive(Resource)]
pub struct Desk {
    line: SyncSender<Order>,
    clips: Arc<OnceLock<Clips>>,
}
/// La sorgente accesa per tutta la partita.
#[derive(Asset, TypePath)]
pub struct Radio(Mutex<Option<Receiver<Order>>>);
pub struct Stream(Mixer);
impl Iterator for Stream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.0.next()
    }
}
impl Source for Stream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE as u32).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
impl Decodable for Radio {
    type Decoder = Stream;
    fn decoder(&self) -> Stream {
        // il ricevitore è uno solo: chi chiede una seconda volta avrebbe un mixer muto
        let line = self.0.lock().ok().and_then(|mut l| l.take());
        Stream(Mixer::new(line.unwrap_or_else(|| sync_channel(1).1)))
    }
}

pub fn plugin(app: &mut App) {
    app.add_audio_source::<Radio>();
    if super::prova::film().is_some() {
        app.add_systems(Last, roll);
    }
}
/// Il sonoro di un filmato di prova: niente scheda audio, il mixer avanza di un fotogramma alla volta.
#[derive(Resource)]
struct Reel(Mutex<Mixer>, Vec<i16>);
fn roll(mut reel: ResMut<Reel>, script: Res<super::prova::Script>) {
    let Reel(mix, tape) = &mut *reel;
    let mix = mix.get_mut().unwrap();
    // quanto dura un fotogramma di questo filmato
    for _ in 0..RATE as usize / if super::prova::brisk() { 30 } else { 60 } {
        tape.extend(mix.frame().map(|x| (x.clamp(-1.0, 1.0) * 32767.0) as i16));
    }
    let (path, over) = script.reel();
    if over {
        let (rate, size) = (RATE as u32, tape.len() as u32 * 2);
        let mut b: Vec<u8> = vec![];
        b.extend(b"RIFF");
        b.extend((36 + size).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend([1u16, 2].iter().flat_map(|x| x.to_le_bytes()));
        b.extend([rate, rate * 4].iter().flat_map(|x| x.to_le_bytes()));
        b.extend([4u16, 16].iter().flat_map(|x| x.to_le_bytes()));
        b.extend(b"data");
        b.extend(size.to_le_bytes());
        b.extend(tape.iter().flat_map(|x| x.to_le_bytes()));
        if let Err(e) = std::fs::write(&path, b) {
            error!("sonoro non scritto in {path}: {e}");
        }
    }
}
pub fn setup(mut cmd: Commands, mut radios: ResMut<Assets<Radio>>) {
    let (line, orders) = sync_channel(2048);
    let clips = Arc::new(OnceLock::new());
    if super::prova::film().is_some() {
        // qui il tempo non corre: si aspettano i suoni, così ci sono dal primo fotogramma
        _ = clips.set(bank::open());
        cmd.insert_resource(Reel(Mutex::new(Mixer::new(orders)), vec![]));
        cmd.insert_resource(Desk { line, clips });
        return;
    }
    let shelf = clips.clone();
    std::thread::spawn(move || _ = shelf.set(bank::open()));
    cmd.spawn(AudioPlayer(radios.add(Radio(Mutex::new(Some(orders))))));
    cmd.insert_resource(Desk { line, clips });
}

/// Una richiesta: cosa, dove (niente = nella testa di chi gioca), quanto forte, a che velocità, con che ritardo.
struct Say {
    cue: Cue,
    at: Option<Vec3>,
    vol: f32,
    speed: f32,
    wait: f32,
}
fn at(cue: Cue, at: Vec3, vol: f32) -> Say {
    Say { cue, at: Some(at), vol, speed: 1.0, wait: 0.0 }
}
fn here(cue: Cue, vol: f32) -> Say {
    Say { cue, at: None, vol, speed: 1.0, wait: 0.0 }
}
impl Say {
    fn speed(self, speed: f32) -> Say {
        Say { speed, ..self }
    }
    fn wait(self, wait: f32) -> Say {
        Say { wait, ..self }
    }
}

/// Chi viene colpito, secondo la materia e la forza.
fn knock(m: u8, force: f32) -> (Cue, f32) {
    let heavy = force > 3.2;
    let cue = match matter::of(m).kind {
        Break::Shatter if m == mat::SALT => Cue::Salt,
        Break::Shatter if m == mat::TILE => Cue::Tile,
        Break::Shatter => Cue::Glass,
        Break::Splinter => Cue::Wood,
        Break::Bend => Cue::Metal,
        Break::Pulp if m == mat::FILTH || m == mat::VEIN || m == mat::GLUE => Cue::Goo,
        Break::Pulp if heavy => Cue::Meat,
        Break::Pulp => Cue::Flesh,
        Break::Tuft => Cue::Leaf,
        Break::Crumble => Cue::Dirt,
        Break::Chunk if m == mat::PLATE || m == mat::BONE || m == mat::SCORCH => Cue::Bone,
        Break::Chunk if m == mat::CRUST || m == mat::MORTAR => Cue::Dirt,
        Break::Chunk if m == mat::CONCRETE => Cue::Concrete,
        Break::Chunk => Cue::Stone,
    };
    // un colpo più forte suona più grosso, non solo più alto
    (cue, if heavy && cue != Cue::Meat { 0.86 } else { 1.0 })
}

/// Un pezzo che cade: se è grosso non prende solo un colpo, si rompe.
fn fall(m: u8, vol: f32) -> Cue {
    match knock(m, 1.0).0 {
        Cue::Stone | Cue::Concrete if vol >= 0.95 => Cue::Collapse,
        Cue::Stone | Cue::Concrete => Cue::Crumble,
        // intonaco, crosta dei nidi, terra: un pezzetto fa un soffio, un pezzo grosso frana
        Cue::Dirt if vol >= 0.5 => Cue::Crumble,
        Cue::Glass if vol >= 0.7 => Cue::Shatter,
        Cue::Wood if vol >= 0.7 => Cue::Splinter,
        Cue::Flesh if vol >= 0.7 => Cue::Meat,
        c => c,
    }
}

/// Un numero a caso tra 0 e 65535, sempre lo stesso per lo stesso `n`: così un filmato rifatto suona uguale.
fn hash(n: u32) -> u32 {
    (n.wrapping_mul(0x9E37_79B9) ^ (n >> 5)).wrapping_mul(0x85EB_CA6B) >> 16
}

/// Cosa resta in mente da un fotogramma all'altro.
#[derive(Default)]
pub struct Memory {
    /// Ultima volta di ogni suono, e quante di fila.
    last: HashMap<Cue, (f32, u8)>,
    turn: u32,
    /// L'ultima registrazione presa per ogni suono.
    took: HashMap<Cue, usize>,
    /// Quando è suonato l'ultimo su ogni filo: vedi `cue::line`.
    crowd: HashMap<u8, f32>,
    /// Quando si è rotto l'ultimo ostacolo volando.
    wreck: HashMap<Cue, f32>,
    /// L'ultima volta che gli angeli hanno cantato un elemento.
    sung: f32,
    /// L'ultimo colpo rimbalzato sul ferro.
    clang: f32,
    halo: bool,
    /// L'ultimo battito d'ala sentito.
    stroke: u32,
    fire: (f32, Vec3),
    hiss: f32,
    /// Quanto sta grattando la lama, dove, e quanto è grosso il rotolo.
    scrape: (f32, Vec3, f32),
    epoch: u32,
    volume: f32,
}

pub fn play(
    time: Res<Time<Real>>,
    view: Res<View>,
    look: Res<Look>,
    opts: Res<Opts>,
    desk: Res<Desk>,
    skies: Res<super::day::Skies>,
    mut mem: Local<Memory>,
) {
    let Some(clips) = desk.clips.get() else { return };
    let mem = &mut *mem;
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    let sim = &view.sim;
    // se la coda è piena il suono si perde: meglio che bloccare il gioco
    let send = |o: Order| _ = desk.line.try_send(o);
    if mem.volume != opts.volume() {
        mem.volume = opts.volume();
        send(Order::Master(mem.volume));
    }
    if std::mem::replace(&mut mem.epoch, view.epoch) != view.epoch {
        send(Order::Hush);
        mem.fire.0 = 0.0;
    }

    let mut all: Vec<Say> = vec![];
    let wing = view.pending.iter().any(|e| matches!(e, Ev::Wing(_)));
    let crash = view.pending.iter().any(|e| matches!(e, Ev::Crash { .. }));
    let pure = view.pending.iter().any(|e| matches!(e, Ev::Purified(_)));
    for e in &view.pending {
        match e {
            Ev::Tracer { player, heavy, .. } => {
                let p = &sim.players[*player];
                let mouth = p.pos + Vec3::Y * 1.3;
                if *heavy {
                    all.push(at(Cue::Punch, mouth, 1.0));
                } else {
                    let q = if p.arm == Arm::Boiler { p.kit.press } else { 0.0 };
                    let cue = Cue::Boiler((q * 2.99) as u8);
                    all.push(at(cue, mouth, 0.88 + 0.24 * q));
                }
            }
            Ev::Impact { at: p, m, force, foe, .. } => {
                let (cue, speed) = knock(*m, *force);
                all.push(at(cue, *p, if *foe { 1.0 } else { 0.85 }).speed(speed));
                // il ferro è l'unico che rimbalza, e a raffica una volta ogni tanto basta
                if cue == Cue::Metal && now - mem.clang > 0.25 {
                    mem.clang = now;
                    all.push(at(Cue::Ricochet, *p, 0.8));
                }
            }
            Ev::Dry => all.push(here(Cue::Latch, 0.7).speed(1.7)),
            Ev::Severed(p) => all.push(at(Cue::Snap, *p, 0.75)),
            // scoppia solo ciò che un'esplosione fa scoppiare: gli altri si aprono e basta
            Ev::Died(p, true) => all.push(at(Cue::Gore, *p, 1.0)),
            Ev::Died(p, false) => all.push(at(Cue::Meat, *p, 1.0)),
            Ev::Burst(p) => all.push(at(Cue::Gore, *p, 0.9).speed(0.85)),
            Ev::Step(p, v) if *v > 0.5 => all.push(at(Cue::Thud, *p, 0.30).speed(1.1)),
            Ev::Step(p, _) => all.push(at(Cue::Dirt, *p, 0.10).speed(1.5)),
            // carne e botta insieme, più forti di ogni altro colpo in giro: deve sentirsi che è toccato a te
            Ev::Hurt => {
                all.push(here(Cue::Thud, 1.3).speed(0.8));
                all.push(here(Cue::Meat, 0.9).speed(0.75));
            }
            Ev::Wing(p) => all.push(at(Cue::Wing, *p + Vec3::Y, 1.0)),
            Ev::Dash { clean: true, .. } => all.push(here(Cue::HaloFull, 0.55).speed(1.25)),
            Ev::Unfurl { at: p, .. } => all.push(at(Cue::Unfurl, *p + Vec3::Y, 0.8)),
            // il colpo sulla materia lo dice già `Impact`: qui c'è ciò che cede tutto insieme
            Ev::Smash { at: p, m, .. } => match matter::of(*m).kind {
                Break::Tuft | Break::Pulp => all.push(at(Cue::Leaf, *p, 1.0)),
                Break::Splinter => all.push(at(Cue::Splinter, *p, 0.65)),
                _ => all.push(at(Cue::Crumble, *p, 0.9)),
            },
            Ev::Crash { at: p, .. } => {
                all.push(at(Cue::Crumble, *p, 1.4).speed(0.85));
                all.push(at(Cue::Meat, *p, 0.5));
            }
            Ev::Purified(p) => all.push(at(Cue::Purify, *p + Vec3::Y, 1.6)),
            Ev::Bolt(p) => {
                // il tuono si sente da ogni parte della zona: conta solo il ritardo
                let d = *p - look.cam.translation;
                let far = d.length();
                let near = look.cam.translation + d.normalize_or(Vec3::Y) * (far * 0.05).min(9.0);
                all.push(at(Cue::Thunder, near, 1.25 - 0.6 * (far / 210.0).min(1.0)).speed(1.05 - 0.25 * (far / 210.0).min(1.0)).wait(far / 340.0));
            }
            Ev::Pet(p, b, combo) => {
                use crate::sim::fauna::Breed;
                // a raffica sale di tono, come una trombetta
                let high = 1.0 + 0.055 * (*combo).min(14) as f32;
                let voice = match b {
                    Breed::Sheep => 1.0,
                    Breed::Goat => 1.25,
                    Breed::Deer => 0.74,
                };
                all.push(at(Cue::Squeak, *p, 1.0).speed(voice * high));
                all.push(at(Cue::Fur, *p, 0.9));
            }
            Ev::Ascend(p, who) => {
                use crate::sim::fauna::Breed;
                // il coro, il battito d'ali, e da lassù un ultimo verso
                let up = |h: f32| *p + Vec3::Y * h;
                all.push(at(Cue::Fur, *p, 1.0));
                match who {
                    Some(b) => {
                        let voice = [1.0, 1.25, 0.74][*b as usize];
                        all.push(at(Cue::Squeak, *p, 1.0).speed(voice * 1.1));
                        all.push(at(Cue::Purify, up(1.0), 0.9).speed(1.2).wait(0.08));
                        all.push(at(Cue::Wing, up(1.0), 0.55).speed(1.35).wait(0.35));
                        all.push(at(if *b == Breed::Deer { Cue::Snort } else { Cue::Bleat }, up(9.0), 0.7).speed(voice * 1.18).wait(1.9));
                    }
                    None => {
                        all.push(at(Cue::Caw, *p, 0.6).speed(1.2));
                        all.push(at(Cue::Purify, up(1.0), 0.45).speed(1.5));
                    }
                }
            }
            Ev::Spared(p) => all.push(at(Cue::Fur, *p, 0.35).speed(1.5)),
            Ev::Squish(p, b) => {
                let voice = [1.0, 1.25, 0.74][*b as usize];
                all.push(at(Cue::Squeak, *p, 0.9).speed(voice * 1.7));
                all.push(at(Cue::Gore, *p, 1.2).speed(0.9));
                all.push(at(Cue::Splash, *p, 0.9).speed(1.1).wait(0.04));
            }
            Ev::Bleat(p, b) => {
                use crate::sim::fauna::Breed;
                all.push(match b {
                    Breed::Sheep => at(Cue::Bleat, *p, 0.8),
                    Breed::Goat => at(Cue::Bleat, *p, 0.75).speed(1.28),
                    Breed::Deer => at(Cue::Snort, *p, 0.8),
                })
            }
            Ev::Flock(p) => all.push(at(Cue::Flock, *p + Vec3::Y * 4.0, 1.0)),
            Ev::Landed(p) => all.push(at(Cue::Boom, *p, 0.9)),
            Ev::Fire(list) => {
                if let Some(p) = list.first() {
                    let near = list.iter().min_by(|a, b| {
                        let d = |p: &Vec3| p.distance_squared(look.cam.translation);
                        d(a).total_cmp(&d(b))
                    });
                    mem.fire = ((mem.fire.0 + 0.06 * list.len() as f32).min(1.0), *near.unwrap_or(p));
                }
            }
            Ev::Shove { at: p, .. } => all.push(at(Cue::Slam, *p, 0.6).speed(1.15)),
            Ev::Peel { at: p, load, .. } => mem.scrape = (1.0, *p, *load),
            Ev::Hurl { at: p, load, .. } => {
                all.push(at(Cue::Heave, *p, 1.1).speed(1.0 - 0.2 * load));
                all.push(at(Cue::Goo, *p, 0.9).speed(0.95 - 0.25 * load));
            }
            Ev::Splat { at: p, load } => all.push(at(Cue::Splash, *p, 0.7 + 0.5 * load).speed(1.15 - 0.3 * load)),
            Ev::Patch { at: p, .. } => all.push(at(Cue::Pop, *p, 1.0)),
            Ev::Miracle(s) => wonder(s, &mut all),
            Ev::Hand(s) => palm(s, &mut all),
            Ev::Star(s) => star(s, &mut all),
            Ev::Ball(s) => boulder(s, &mut all),
            Ev::Organ(s) => organ(s, &mut all),
            Ev::Chariot(s) => chariot(s, &mut all),
            Ev::Lazarus(s) => lazarus(s, &mut all),
            // lo sparo suona col lampo, l'ala e il nido con il loro segno
            Ev::Sound(Snd::Shot | Snd::Slug, ..) => {}
            Ev::Sound(Snd::Whoosh, ..) if wing => {}
            // chi vola si avvita con le ali, non con una spada; e chi si pianta contro un muro non esplode
            Ev::Sound(Snd::Whoosh, p, vol) if sim.players[0].fly.is_some() => {
                all.push(at(Cue::Wing, *p, 1.3 * vol).speed(1.15))
            }
            Ev::Sound(Snd::Boom, ..) if crash => {}
            Ev::Sound(Snd::Bell, ..) if pure => {}
            Ev::Sound(s, p, vol) => {
                let cue = match s {
                    Snd::Hit(m) => knock(*m, 1.0).0,
                    Snd::Fall(m) => fall(*m, *vol),
                    Snd::Plate => Cue::Bone,
                    Snd::Flesh => Cue::Flesh,
                    Snd::Stone => Cue::Stone,
                    Snd::Crack => Cue::Snap,
                    Snd::Roar => Cue::Roar,
                    Snd::Grunt => Cue::Grunt,
                    Snd::Groan => Cue::Groan,
                    Snd::Whoosh => Cue::Swish,
                    Snd::Thud => Cue::Thud,
                    Snd::Splat => Cue::Goo,
                    Snd::Boom => Cue::Boom,
                    Snd::Crumble if *vol >= 0.95 => Cue::Collapse,
                    Snd::Crumble => Cue::Crumble,
                    Snd::Glass if *vol >= 0.95 => Cue::Shatter,
                    Snd::Glass => Cue::Glass,
                    Snd::Wood if *vol >= 0.7 => Cue::Splinter,
                    Snd::Wood => Cue::Wood,
                    Snd::Metal => Cue::Metal,
                    Snd::Flame => Cue::Flame,
                    Snd::Steam => Cue::Vent,
                    Snd::Bell => Cue::Bell,
                    Snd::Winch => Cue::Winch,
                    Snd::Trill => Cue::Trill,
                    Snd::Call => Cue::Call,
                    Snd::Latch => Cue::Latch,
                    Snd::Drum => Cue::Drum,
                    Snd::Shot | Snd::Slug => continue,
                };
                // il Raschiatoio va e viene: due fischi appena diversi
                let back = sim.players[0].kit.swing.as_ref().is_some_and(|s| s.side < 0.0 && s.t < 0.1);
                let sound = at(cue, *p, *vol);
                all.push(if back && cue == Cue::Swish { sound.speed(0.90) } else { sound });
            }
            _ => {}
        }
    }

    let me = &sim.players[0];
    // l'aureola lascia la testa: da qui in poi si può andare a orecchio
    let halo = me.halo.open.is_some();
    if halo && !std::mem::replace(&mut mem.halo, halo) {
        all.push(here(Cue::HaloOpen, 1.0));
    }
    mem.halo = halo;
    // ogni battito si sente, forte in partenza; a tutta velocità resta il vento
    let (nth, hard) = look.soar.stroke();
    if std::mem::replace(&mut mem.stroke, nth) != nth && me.fly.is_some() && hard > 0.15 {
        all.push(here(Cue::Wing, 0.55 * hard));
    }
    // nelle scene di prova si ascolta da dove si guarda
    let ear = look.view();
    let place = |p: Vec3| {
        let to = p - ear.translation;
        let d = to.length();
        // vicinissimo non deve saltare tutto da un lato
        let pan = to.normalize_or_zero().dot(*ear.right()) * (d / 2.5).min(1.0);
        (1.0 / (1.0 + (d / 11.0).powi(2)), pan, d)
    };
    for mut s in all {
        if let Cue::El(e, true) = s.cue {
            // un miracolo colpisce anche dieci volte in un secondo: il coro entra una volta sola, poi restano i colpi
            if now - mem.sung < CHOIR && mem.sung > 0.0 {
                s.cue = Cue::Blast(e);
            } else {
                mem.sung = now;
            }
        }
        // lo stesso suono due volte nello stesso istante basta: di più è solo rumore
        let (when, times) = mem.last.entry(s.cue).or_insert((-9.0, 0));
        let gap = if matches!(s.cue, Cue::Boom | Cue::Collapse | Cue::El(..) | Cue::Blast(_) | Cue::Gore) {
            0.09
        } else {
            0.035
        };
        if now - *when > gap {
            (*when, *times) = (now, 0);
        }
        *times += 1;
        if *times > 2 {
            continue;
        }
        let Some(list) = clips.get(&format!("{:?}", s.cue)) else { continue };
        mem.turn += 1;
        let n = mem.turn;
        // mai due volte di fila la stessa registrazione
        let pick =
            (hash(n) as usize % (list.len() - 1).max(1) + 1 + mem.took.get(&s.cue).copied().unwrap_or(0)) % list.len();
        mem.took.insert(s.cue, pick);
        let mut roll = 1.0;
        if let (line @ 1.., _) = cue::line(s.cue) {
            let last = mem.crowd.insert(line, now).unwrap_or(-9.0);
            let late = (now - last) / BEAT;
            // tre volte i colpi non deve voler dire tre volte il volume. E trenta corpi al secondo coprirebbero l'arma
            // che li prende: il primo si sente intero, gli altri stanno sotto
            roll = if line == 1 { late.clamp(0.25, 1.0).powf(0.3) } else { late.clamp(0.12, 1.0).sqrt() };
        }
        if matches!(s.cue, Cue::Splinter | Cue::Crumble | Cue::Collapse) {
            // volando se ne sfondano tre al secondo: interi diventano un rombo solo, e non si distingue più un albero
            // dall'altro
            let last = mem.wreck.insert(s.cue, now).unwrap_or(-9.0);
            if sim.players[0].fly.is_some() {
                roll *= ((now - last) / 0.8).clamp(0.15, 1.0);
            }
        }
        let (far, pan, d) = s.at.map_or((1.0, 0.0, 0.0), place);
        // chi sta dietro non si vede: la sua voce arriva più forte, così ci si gira
        let rear = s.at.map_or(0.0, |p| (p - ear.translation).normalize_or_zero().dot(*ear.back()).max(0.0));
        let voice = matches!(s.cue, Cue::Grunt | Cue::Groan | Cue::Trill | Cue::Roar) && d < 16.0;
        let far = if voice && look.first { far * (1.0 + 0.9 * rear) } else { far };
        let gain = cue::gain(s.cue) * s.vol * far * roll;
        if gain < 0.004 {
            continue;
        }
        let slide = 1.0 + cue::sway(s.cue) * (hash(n + 7919) as f32 / 32_768.0 - 1.0);
        send(Order::Play(Play {
            clip: list[pick].clone(),
            gain,
            pan,
            speed: s.speed * slide,
            cut: 20_000.0 * (-d / 24.0).exp() + 500.0,
            wet: cue::wet(s.cue) * (1.0 + d / 14.0).min(3.0),
            weight: cue::weight(s.cue) * far,
            // il suono è più lento della luce: gli scoppi lontani arrivano dopo
            wait: s.wait + if d > 15.0 { d / 340.0 } else { 0.0 },
            line: cue::line(s.cue),
        }));
    }

    // ---- i suoni continui
    let hold = |key: u8, cue: Cue, gain: f32, pan: f32, speed: f32| {
        if let Some(c) = clips.get(&format!("{cue:?}")).and_then(|l| l.first()) {
            send(Order::Hold { key, clip: c.clone(), gain, pan, speed });
        }
    };
    mem.fire.0 = (mem.fire.0 - 0.5 * dt).max(0.0);
    let (far, pan, _) = place(mem.fire.1);
    hold(0, Cue::LoopFire, 0.40 * mem.fire.0 * far, pan, 1.0);
    // la pressione della Caldaia si sente fischiare prima di leggerla
    let press = if me.arm == Arm::Boiler && me.hp > 0.0 { me.kit.press } else { 0.0 };
    mem.hiss += (press - mem.hiss) * (6.0 * dt).min(1.0);
    hold(1, Cue::LoopHiss, 0.075 * mem.hiss * mem.hiss, 0.15, 0.75 + 0.55 * mem.hiss);
    // il vento addosso: più si va forte più è pieno
    let wind = look.soar.k * (0.25 + 0.75 * look.soar.rush);
    hold(6, Cue::LoopWind, 0.40 * wind * wind, look.soar.bank * 0.4, 0.75 + 0.4 * look.soar.rush);
    // il tempo che fa: al coperto arriva ovattato
    let out = if skies.out { 1.0 - 0.65 * skies.under() } else { 0.0 };
    let blow = skies.air.wind.length();
    hold(7, Cue::LoopRain, 0.34 * skies.air.rain * out, 0.0, 1.0);
    hold(8, Cue::LoopGale, 0.26 * ((blow - 0.6) / 1.5).clamp(0.0, 1.2) * out, 0.0, 0.85 + 0.12 * blow.min(2.0));
    // la lama gratta: più il rotolo è grosso, più è grave
    mem.scrape.0 = (mem.scrape.0 - 6.0 * dt).max(0.0);
    let (far, pan, _) = place(mem.scrape.1);
    hold(5, Cue::LoopScrape, 0.50 * mem.scrape.0.min(1.0) * far, pan, 1.18 - 0.50 * mem.scrape.2);
    // ciò che i miracoli lasciano nel mondo: conta il più vicino
    let wires = sim.miracles.wires.iter().map(|w| (w.el, w.a.lerp(w.b, 0.5)));
    let wards = sim
        .miracles
        .wards
        .iter()
        .map(|w| (w.el, if w.what == Piece::Shield { sim.players[w.who].pos + Vec3::Y } else { w.at }));
    let mut beds = [(0.0f32, 0.0f32); 3];
    for (el, p) in wires.chain(wards) {
        let (far, pan, _) = place(p);
        let k = match el {
            Element::Bolt => 0,
            Element::Fire | Element::Acid => 1,
            _ => 2,
        };
        if far > beds[k].0 {
            beds[k] = (far, pan);
        }
    }
    hold(2, Cue::LoopArc, 0.13 * beds[0].0, beds[0].1, 1.0);
    hold(3, Cue::LoopFire, 0.26 * beds[1].0, beds[1].1, 1.15);
    hold(4, Cue::LoopHum, 0.12 * beds[2].0, beds[2].1, 1.0);
}

/// La Mano: i bassi del coro la annunciano, e quando cala è il suolo a parlare.
fn palm(s: &crate::sim::hand::Sign, all: &mut Vec<Say>) {
    use crate::sim::hand::Sign;
    match *s {
        Sign::Call { at: p } => {
            all.push(here(Cue::Bell, 1.1).speed(0.75));
            all.push(at(Cue::Groan, p, 1.0).speed(0.35));
        }
        Sign::Slam { at: p, .. } => {
            all.push(here(Cue::Boom, 0.7).speed(0.55));
            all.push(at(Cue::Boom, p, 1.2).speed(0.85));
            all.push(at(Cue::Collapse, p, 1.2).speed(0.75).wait(0.1));
            all.push(at(Cue::Slam, p, 1.2).speed(0.5));
        }
        Sign::Jab { at: p } => {
            // ogni pugno un'altezza un po' diversa, o diventa un motore
            let k = (p.x * 7.3 + p.z * 3.1).sin();
            all.push(at(Cue::Slam, p, 0.9).speed(0.85 + 0.15 * k));
            all.push(at(Cue::Boom, p, 0.45).speed(1.25 + 0.2 * k));
        }
        Sign::Lift { at: p } => {
            all.push(at(Cue::Swish, p, 1.4).speed(0.4));
            all.push(here(Cue::Bell, 0.6).speed(0.75));
        }
    }
}
fn boulder(s: &crate::sim::avalanche::Sign, all: &mut Vec<Say>) {
    use crate::sim::avalanche::{CROUCH, Sign};
    match *s {
        Sign::Crack { at: p, .. } => {
            all.push(at(Cue::Groan, p, 1.2).speed(0.45));
            all.push(at(Cue::Collapse, p, 0.7).speed(1.4));
            all.push(at(Cue::Swish, p, 1.3).speed(0.5).wait(CROUCH));
        }
        Sign::Break { at: p, .. } => {
            all.push(here(Cue::Boom, 0.75).speed(0.5));
            all.push(at(Cue::Boom, p, 1.4).speed(0.7));
            all.push(at(Cue::Slam, p, 1.3).speed(0.45));
            all.push(at(Cue::Collapse, p, 1.4).speed(0.7).wait(0.08));
        }
        Sign::Stone { at: p, r } => all.push(at(Cue::Slam, p, 0.8).speed((1.2 - 0.3 * r).max(0.55))),
    }
}
fn star(s: &crate::sim::star::Sign, all: &mut Vec<Say>) {
    use crate::sim::star::{CALL, FALL, Sign};
    match *s {
        Sign::Call { at: p } => {
            all.push(here(Cue::El(Element::Light as u8, true), 0.8).speed(0.5));
            all.push(at(Cue::Groan, p, 1.0).speed(0.25).wait(CALL - FALL - 0.6));
        }
        Sign::Slam { at: p, .. } => {
            // uno schianto secco e poi la coda che si spegne: se resta forte per tre secondi diventa solo un ronzio di bassi
            all.push(here(Cue::Boom, 0.75).speed(0.5));
            all.push(at(Cue::Boom, p, 1.4).speed(0.85));
            all.push(at(Cue::Collapse, p, 1.2).speed(0.75).wait(0.12));
            all.push(here(Cue::El(Element::Light as u8, true), 1.0).speed(0.75).wait(0.35));
        }
    }
}
/// Ogni canna la sua nota, di una scala: insieme fanno l'accordo, e resta sospeso finché arrivano i colpi. Mai più in
/// alto del coro vero, o le voci diventano di topo.
fn organ(s: &crate::sim::organ::Sign, all: &mut Vec<Say>) {
    use crate::sim::organ::Sign;
    const NOTES: [f32; 7] = [0.5, 0.561, 0.667, 0.749, 0.841, 0.891, 1.0];
    match *s {
        Sign::Open { .. } => all.push(here(Cue::Latch, 1.0).speed(0.6)),
        Sign::Shot { at: p, k, .. } => {
            all.push(here(Cue::HaloFull, 0.9).speed(NOTES[k * 3 % 7]));
            all.push(at(Cue::Swish, p, 1.0).speed(0.8));
        }
        Sign::Burst { .. } => {}
    }
}
fn chariot(s: &crate::sim::chariot::Sign, all: &mut Vec<Say>) {
    use crate::sim::chariot::Sign;
    match *s {
        Sign::Call { at: p, .. } => {
            all.push(at(Cue::El(Element::Fire as u8, true), p, 1.3).speed(0.7));
            all.push(at(Cue::Winch, p, 1.0).speed(1.6));
        }
        Sign::Mount { at: p, .. } => {
            all.push(at(Cue::Latch, p, 1.2).speed(0.7));
            all.push(here(Cue::Swish, 1.2).speed(0.5));
        }
        Sign::Leave { at: p, .. } => {
            all.push(at(Cue::Swish, p, 1.4).speed(0.4));
            all.push(at(Cue::Thud, p, 1.0));
        }
    }
}
fn lazarus(s: &crate::sim::lazarus::Sign, all: &mut Vec<Say>) {
    use crate::sim::lazarus::Sign;
    // più è alto più è grave
    let deep = |h: f32| 1.25 - 0.16 * h;
    match *s {
        Sign::Call { at: p, h } => {
            all.push(at(Cue::Pulse, p, 1.2).speed(0.8));
            all.push(at(Cue::Groan, p, 1.1).speed(0.7 * deep(h)));
        }
        Sign::Join { at: p } => all.push(at(Cue::Flesh, p, 0.6).speed(0.9)),
        Sign::Up { at: p, h } => {
            all.push(at(Cue::HaloFull, p, 1.2).speed(0.5));
            all.push(at(Cue::Slam, p, 1.0).speed(deep(h)));
        }
        Sign::Step { at: p, h } => all.push(at(Cue::Thud, p, 0.25 + 0.15 * h).speed(deep(h))),
        Sign::Swing { at: p, h } => all.push(at(Cue::Swish, p, 1.2).speed(0.8 * deep(h))),
        Sign::Slam { at: p, r } => all.push(at(Cue::Slam, p, 0.7 + 0.3 * r).speed(1.1 - 0.2 * r)),
        Sign::Fall { at: p, h } => {
            all.push(at(Cue::Collapse, p, 1.0).speed(deep(h)));
            all.push(at(Cue::Flesh, p, 1.2).speed(0.6));
        }
    }
}
/// I suoni dei miracoli.
fn wonder(s: &Sign, all: &mut Vec<Say>) {
    match *s {
        Sign::Cast { .. } => all.push(here(Cue::HaloFull, 1.0)),
        Sign::Hit { at: p, r, el, first: true } => {
            all.push(at(Cue::El(el as u8, true), p, 0.85 + 0.1 * r.min(3.0)));
        }
        Sign::Hit { at: p, el, .. } => all.push(at(Cue::El(el as u8, false), p, 0.8)),
        Sign::Parry { a, el, .. } => {
            all.push(at(Cue::Parry, a, 1.0));
            all.push(at(Cue::El(el as u8, false), a, 1.0));
        }
        Sign::Curse { at: p, .. } => all.push(at(Cue::React, p, 1.0)),
        Sign::Plague { a, what, .. } => all.push(match what {
            Plague::Locusts => at(Cue::Swarm, a, 0.8),
            Plague::Crows => at(Cue::Caw, a, 0.9),
            Plague::Tares => at(Cue::Wood, a, 0.5).speed(0.8),
            Plague::Blood | Plague::Stigmata => at(Cue::Pulse, a, 0.8),
        }),
        Sign::Empty(_) => all.push(here(Cue::HaloEmpty, 1.0)),
    }
}

#[test]
fn i_suoni_non_sono_vuoti_o_rotti() {
    let all = bank::open();
    for (name, list) in &all {
        assert!(!list.is_empty(), "{name} non ha varianti");
        for side in list.iter().flat_map(|c| [Some(&c.left), c.right.as_ref()]).flatten() {
            let peak = side.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(peak > 0.2 && peak <= 1.0, "{name} {peak}");
            // chi finisce di colpo schiocca
            assert!(name.starts_with("Loop") || side[side.len() - 1].abs() < 0.01, "{name} finisce tagliato");
        }
    }
    for c in cue::ALL.iter().copied().chain((0..8).flat_map(|e| [Cue::El(e, true), Cue::El(e, false), Cue::Blast(e)])) {
        assert!(all.contains_key(&format!("{c:?}")), "{c:?} manca nella banca: va aggiunto in tools/suoni");
    }
}
#[test]
fn il_mixer_regge_una_strage() {
    let (line, orders) = sync_channel(2048);
    let mut m = Mixer::new(orders);
    let all = bank::open();
    let clips = ["Boom", "Punch", "HaloFull"].map(|c| all[c][0].clone());
    for k in 0..200 {
        let clip = clips[k % 3].clone();
        let (pan, wait) = ((k as f32).sin(), k as f32 * 0.004);
        _ = line.try_send(Order::Play(Play {
            clip,
            gain: 1.0,
            pan,
            speed: 1.0,
            cut: 9000.0,
            wet: 0.4,
            weight: 0.5,
            wait,
            line: (0, 0),
        }));
    }
    let top = (0..48_000).map(|_| m.frame()).fold(0.0f32, |a, f| a.max(f[0].abs()).max(f[1].abs()));
    assert!(top > 0.5 && top < 1.0, "{top}");
    // poi torna il silenzio
    (0..48_000 * 8).for_each(|_| _ = m.frame());
    let rest = (0..4800).map(|_| m.frame()).fold(0.0f32, |a, f| a.max(f[0].abs()));
    assert!(rest < 1e-3, "{rest}");
}

/// In rosso la Caldaia fa trenta colpi al secondo: ognuno deve sentirsi da solo, non una pappa sempre uguale.
#[test]
fn la_raffica_in_rosso_non_si_impasta() {
    let (line, orders) = std::sync::mpsc::sync_channel(512);
    let mut m = Mixer::new(orders);
    let clip = bank::open()["Boiler(2)"][0].clone();
    for k in 0..60 {
        _ = line.try_send(Order::Play(Play {
            clip: clip.clone(),
            gain: cue::gain(Cue::Boiler(2)),
            pan: 0.0,
            speed: 1.0,
            cut: 20_000.0,
            wet: cue::wet(Cue::Boiler(2)),
            weight: 0.0,
            wait: 0.01 + k as f32 / 30.0,
            line: cue::line(Cue::Boiler(2)),
        }));
    }
    let out: Vec<f32> = (0..96_000).map(|_| m.frame()[0]).collect();
    let force = |a: usize, b: usize| (out[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt();
    // ogni colpo, dal quinto in poi: l'attacco contro ciò che resta appena prima del prossimo
    let rise: Vec<f32> = (5..55).map(|k| 480 + k * 1600 + 144).map(|a| force(a, a + 400) / force(a - 300, a)).collect();
    let mean = rise.iter().sum::<f32>() / rise.len() as f32;
    assert!(mean > 1.6, "tra un colpo e l'altro non c'è stacco: {mean}");
}
