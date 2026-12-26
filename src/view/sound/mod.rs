//! I suoni: chi suona cosa, quanto forte, da che parte. Le ricette stanno in `synth.rs`, la somma in `mixer.rs`.
mod mixer;
mod synth;

use super::opts::Opts;
use super::{Look, View};
use crate::sim::matter::{self, Break};
use crate::sim::miracle::{CLOSE, Element, Piece, Plague, Sign};
use crate::sim::voxel::mat;
use crate::sim::{Arm, Ev, Snd};
use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use mixer::{Mixer, Order, Play};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use synth::Cue;

/// Quanto dura il suono dell'aureola che si stringe: finisce nell'istante giusto per premere.
const CLOSING: f32 = CLOSE;
/// Secondi entro cui un'altra uccisione continua la serie dei rintocchi.
const STREAK: f32 = 2.6;

type Clips = HashMap<Cue, Vec<Arc<[f32]>>>;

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
        SampleRate::new(synth::RATE as u32).unwrap()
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

/// Tutti i suoni, su più fili: qualche secondo di conti che non deve fermare l'avvio.
fn record() -> Clips {
    let cues = synth::all();
    std::thread::scope(|s| {
        let cues = &cues;
        let hands = (0..3).map(|k| {
            s.spawn(move || {
                let mine = cues.iter().skip(k).step_by(3);
                mine.map(|c| (*c, (0..synth::spec(*c).0).map(|v| synth::render(*c, v).into()).collect()))
                    .collect::<Vec<_>>()
            })
        });
        let hands: Vec<_> = hands.collect();
        hands.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
    })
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
    for _ in 0..synth::RATE as usize / 60 {
        tape.extend(mix.frame().map(|x| (x.clamp(-1.0, 1.0) * 32767.0) as i16));
    }
    let (path, over) = script.reel();
    if over {
        let (rate, size) = (synth::RATE as u32, tape.len() as u32 * 2);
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
        _ = clips.set(record());
        cmd.insert_resource(Reel(Mutex::new(Mixer::new(orders)), vec![]));
        cmd.insert_resource(Desk { line, clips });
        return;
    }
    let shelf = clips.clone();
    std::thread::spawn(move || _ = shelf.set(record()));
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
        Break::Shatter => Cue::Glass,
        Break::Splinter => Cue::Wood,
        Break::Bend => Cue::Metal,
        Break::Pulp if m == mat::FILTH || m == mat::VEIN || m == mat::GLUE => Cue::Goo,
        Break::Pulp if heavy => Cue::Meat,
        Break::Pulp => Cue::Flesh,
        Break::Crumble => Cue::Dirt,
        Break::Chunk if m == mat::PLATE || m == mat::BONE || m == mat::SCORCH => Cue::Bone,
        Break::Chunk if m == mat::CRUST || m == mat::MORTAR => Cue::Dirt,
        Break::Chunk if m == mat::CONCRETE => Cue::Concrete,
        Break::Chunk => Cue::Stone,
    };
    // un colpo più forte suona più grosso, non solo più alto
    (cue, if heavy && cue != Cue::Meat { 0.80 } else { 1.0 })
}

/// Cosa resta in mente da un fotogramma all'altro.
#[derive(Default)]
pub struct Memory {
    /// Ultima volta di ogni suono, e quante di fila.
    last: HashMap<Cue, (f32, u8)>,
    turn: usize,
    kills: usize,
    /// Uccisioni di fila, e quando è stata l'ultima.
    streak: (usize, f32),
    halo: bool,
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
        (mem.kills, mem.streak.0, mem.fire.0) = (sim.kills, 0, 0.0);
    }

    let mut all: Vec<Say> = vec![];
    // a che nota è la serie delle chiazze
    let mut pops = 0;
    let wing = view.pending.iter().any(|e| matches!(e, Ev::Wing(_)));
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
                    all.push(at(cue, mouth, 0.88 + 0.24 * q).speed(0.97 + 0.07 * q));
                    // il bossolo tocca terra dopo mezzo secondo
                    all.push(at(Cue::Casing, p.pos, 1.0).wait(0.42 + 0.02 * (mem.turn % 7) as f32));
                }
            }
            Ev::Impact { at: p, m, force, foe, .. } => {
                let (cue, speed) = knock(*m, *force);
                all.push(at(cue, *p, if *foe { 1.0 } else { 0.85 }).speed(speed));
                // chi colpisce forte sente anche la botta sotto la materia
                if *force > 6.0 && cue != Cue::Meat {
                    all.push(at(Cue::Thud, *p, 0.8).speed(1.25));
                }
            }
            // i bossoli del Punzone che cadono tutti insieme dal tamburo aperto
            Ev::Voxels { cells, .. } if cells.first().is_some_and(|c| c.1 == mat::BRASS) => {
                let p = cells[0].0;
                (0..6).for_each(|k| all.push(at(Cue::Casing, p, 1.3).wait(0.30 + 0.045 * k as f32).speed(0.8)));
            }
            Ev::Dry => all.push(here(Cue::Latch, 0.7).speed(1.7)),
            Ev::Sparks(p, _) => all.push(at(Cue::Ricochet, *p, 0.8)),
            Ev::Severed(p) => all.push(at(Cue::Snap, *p, 0.75)),
            Ev::Died(p, burst) => all.push(at(Cue::Gore, *p, if *burst { 1.0 } else { 0.6 })),
            Ev::Burst(p) => all.push(at(Cue::Gore, *p, 0.9).speed(0.85)),
            Ev::Step(p, v) if *v > 0.5 => all.push(at(Cue::Thud, *p, 0.30).speed(1.1)),
            Ev::Step(p, _) => all.push(at(Cue::Dirt, *p, 0.10).speed(1.5)),
            Ev::Hurt => all.push(here(Cue::Thud, 1.0).speed(0.8)),
            Ev::Wing(p) => all.push(at(Cue::Wing, *p + Vec3::Y, 1.0)),
            Ev::Purified(p) => all.push(at(Cue::Purify, *p + Vec3::Y, 1.6)),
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
            Ev::Slam(p) => all.push(at(Cue::Slam, *p, 1.0)),
            Ev::Peel { at: p, load, .. } => mem.scrape = (1.0, *p, *load),
            Ev::Hurl { at: p, load, .. } => {
                all.push(at(Cue::Heave, *p, 1.1).speed(1.0 - 0.2 * load));
                all.push(at(Cue::Goo, *p, 0.9).speed(0.95 - 0.25 * load));
            }
            Ev::Splat { at: p, load } => all.push(at(Cue::Splash, *p, 0.7 + 0.5 * load).speed(1.15 - 0.3 * load)),
            Ev::Patch { at: p, streak } => {
                pops = streak.saturating_sub(1);
                all.push(at(Cue::Pop, *p, 1.0));
            }
            Ev::Pop(p) => all.push(at(Cue::Burst, *p, 1.0)),
            Ev::Miracle(s) => wonder(s, &mut all),
            Ev::Hand(s) => palm(s, sim.tick, &mut all),
            Ev::Spring(s) => gush(s, &mut all),
            // lo sparo suona col lampo, l'ala e il nido con il loro segno
            Ev::Sound(Snd::Shot | Snd::Slug, ..) => {}
            Ev::Sound(Snd::Whoosh, ..) if wing => {}
            Ev::Sound(Snd::Bell, ..) if pure => {}
            Ev::Sound(s, p, vol) => {
                let lunge = sim.players.iter().any(|p| p.kit.swing.as_ref().is_some_and(|s| s.heavy && s.t < 0.1));
                let cue = match s {
                    Snd::Plate => Cue::Bone,
                    Snd::Flesh => Cue::Flesh,
                    Snd::Stone => Cue::Stone,
                    Snd::Crack => Cue::Snap,
                    Snd::Roar => Cue::Roar,
                    Snd::Grunt => Cue::Grunt,
                    Snd::Groan => Cue::Groan,
                    Snd::Whoosh if lunge => Cue::Heave,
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
                // la catena del Raschiatoio: tre fischi, ognuno più pesante di quello prima
                let step = sim.players[0].kit.swing.as_ref().filter(|s| !s.heavy && s.t < 0.1).map(|s| s.step);
                all.push(match (cue, step) {
                    (Cue::Swish, Some(1)) => at(cue, *p, *vol).speed(0.84),
                    (Cue::Swish, Some(2)) => at(Cue::Heave, *p, *vol * 0.8).speed(0.88),
                    _ => at(cue, *p, *vol),
                });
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
    // ogni uccisione suona una nota più in alto della precedente, finché la serie dura
    if sim.kills > mem.kills {
        if now - mem.streak.1 > STREAK {
            mem.streak.0 = 0;
        }
        for k in 0..(sim.kills - mem.kills).min(4) {
            all.push(here(Cue::Chime, 0.8 + 0.05 * mem.streak.0.min(7) as f32).wait(0.05 + 0.07 * k as f32));
            mem.streak = (mem.streak.0 + 1, now);
        }
    }
    mem.kills = sim.kills;

    let ear = look.cam;
    let place = |p: Vec3| {
        let to = p - ear.translation;
        let d = to.length();
        // vicinissimo non deve saltare tutto da un lato
        let pan = to.normalize_or_zero().dot(*ear.right()) * (d / 2.5).min(1.0);
        (1.0 / (1.0 + (d / 11.0).powi(2)), pan, d)
    };
    let mut note = mem.streak.0.saturating_sub(all.iter().filter(|s| s.cue == Cue::Chime).count());
    for s in all {
        // lo stesso suono due volte nello stesso istante basta: di più è solo rumore
        let (when, times) = mem.last.entry(s.cue).or_insert((-9.0, 0));
        let gap = if matches!(s.cue, Cue::Boom | Cue::Collapse | Cue::El(_, true) | Cue::Gore) { 0.09 } else { 0.035 };
        if now - *when > gap {
            (*when, *times) = (now, 0);
        }
        *times += 1;
        if *times > 2 && s.cue != Cue::Chime {
            continue;
        }
        let Some(list) = clips.get(&s.cue) else { continue };
        mem.turn += 1;
        let n = mem.turn;
        let chime = s.cue == Cue::Chime;
        let pop = s.cue == Cue::Pop;
        let pick = match () {
            _ if chime => note.min(list.len() - 1),
            _ if pop => pops.min(list.len() - 1),
            _ => n * 7 % list.len(),
        };
        note += chime as usize;
        let (far, pan, d) = s.at.map_or((1.0, 0.0, 0.0), place);
        let gain = synth::spec(s.cue).1 * s.vol * far;
        if gain < 0.004 {
            continue;
        }
        let slide = if chime || pop { 1.0 } else { 0.965 + 0.0117 * (n * 5 % 7) as f32 };
        send(Order::Play(Play {
            clip: list[pick].clone(),
            gain,
            pan,
            speed: s.speed * slide,
            cut: 20_000.0 * (-d / 24.0).exp() + 500.0,
            wet: synth::wet(s.cue) * (1.0 + d / 14.0).min(3.0),
            weight: synth::weight(s.cue) * far,
            // il suono è più lento della luce: gli scoppi lontani arrivano dopo
            wait: s.wait + if d > 15.0 { d / 340.0 } else { 0.0 },
        }));
    }

    // ---- i suoni continui
    let hold = |key: u8, cue: Cue, gain: f32, pan: f32, speed: f32| {
        if let Some(c) = clips.get(&cue).and_then(|l| l.first()) {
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

/// I suoni dei miracoli.
/// La Sorgente: la terra che brontola, il tappo che salta, l'acqua.
fn gush(s: &crate::sim::spring::Sign, all: &mut Vec<Say>) {
    use crate::sim::spring::{SWELL, Sign};
    match *s {
        Sign::Call { at: p } => {
            all.push(here(Cue::Bell, 0.9).speed(0.84));
            all.push(at(Cue::Groan, p, 1.2).speed(0.5));
            all.push(at(Cue::Crumble, p, 0.9).speed(0.6).wait(SWELL * 0.5));
        }
        Sign::Burst { at: p } => {
            all.push(here(Cue::Boom, 1.0).speed(0.7));
            all.push(at(Cue::Gulp, p, 1.4).speed(0.5));
            all.push(at(Cue::El(Element::Water as u8, true), p, 1.5).speed(0.6));
            for k in 1..6 {
                let wait = k as f32 * 1.0;
                all.push(at(Cue::El(Element::Water as u8, false), p, 0.8 - 0.1 * k as f32).speed(0.7).wait(wait));
            }
        }
    }
}
/// La Mano: suoni che ci sono già, scesi di due ottave.
fn palm(s: &crate::sim::hand::Sign, tick: u32, all: &mut Vec<Say>) {
    use crate::sim::hand::Sign;
    match *s {
        Sign::Call { at: p } => {
            all.push(here(Cue::Bell, 1.0).speed(0.42));
            all.push(here(Cue::Bell, 0.8).speed(0.315).wait(0.9));
            all.push(here(Cue::Bell, 1.0).speed(0.42).wait(1.8));
            all.push(at(Cue::Groan, p, 1.0).speed(0.35));
        }
        Sign::Slam { at: p, .. } => {
            all.push(here(Cue::Boom, 1.3).speed(0.45));
            all.push(at(Cue::Boom, p, 1.4).speed(0.75));
            all.push(at(Cue::Collapse, p, 1.4).speed(0.6));
            all.push(at(Cue::Slam, p, 1.2).speed(0.5));
        }
        Sign::Drag { at: p, .. } if tick.is_multiple_of(9) => {
            all.push(at(Cue::Crumble, p, 1.0).speed(0.55));
            if tick.is_multiple_of(18) {
                all.push(at(Cue::Collapse, p, 0.7).speed(0.7));
            }
        }
        Sign::Drag { .. } => {}
        Sign::Lift { at: p } => {
            all.push(at(Cue::Swish, p, 1.4).speed(0.4));
            all.push(here(Cue::Bell, 0.7).speed(0.42));
        }
    }
}
fn wonder(s: &Sign, all: &mut Vec<Say>) {
    match *s {
        Sign::Cast { full: true, .. } => all.push(here(Cue::HaloFull, 1.0)),
        Sign::Cast { .. } => all.push(here(Cue::HaloWeak, 1.0)),
        Sign::Hit { at: p, r, el, first: true } => {
            all.push(at(Cue::El(el as u8, true), p, 0.85 + 0.1 * r.min(3.0)));
        }
        Sign::Hit { at: p, el, .. } => all.push(at(Cue::El(el as u8, false), p, 0.8)),
        Sign::Parry { a, el, .. } => {
            all.push(at(Cue::Parry, a, 1.0));
            all.push(at(Cue::El(el as u8, false), a, 1.0));
        }
        Sign::React { at: p, .. } => all.push(at(Cue::React, p, 1.0)),
        Sign::Link { a, el, .. } => all.push(at(Cue::El(el as u8, false), a, 0.6).speed(1.2)),
        Sign::Plague { a, what, .. } => all.push(match what {
            Plague::Locusts => at(Cue::Swarm, a, 0.8),
            Plague::Crows => at(Cue::Caw, a, 0.9),
            Plague::Goliath => at(Cue::Roar, a, 1.0).speed(0.6),
            Plague::Whale => at(Cue::Gulp, a, 0.6),
            Plague::Tares => at(Cue::Wood, a, 0.5).speed(0.8),
            Plague::Blood | Plague::Stigmata => at(Cue::Pulse, a, 0.8),
        }),
        Sign::Gulp(p) => all.push(at(Cue::Gulp, p, 1.1)),
        Sign::Crush(p) => all.push(at(Cue::Collapse, p, 1.2)),
        Sign::Found { at: p } => all.push(at(Cue::Found, p, 1.4)),
        Sign::Empty(_) => all.push(here(Cue::HaloEmpty, 1.0)),
    }
}

#[test]
fn i_suoni_non_sono_vuoti_o_rotti() {
    for c in synth::all() {
        let v = synth::render(c, 0);
        let peak = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(v.iter().all(|x| x.is_finite()) && peak > 0.2 && peak <= 1.0, "{c:?} {peak}");
        // chi finisce di colpo schiocca
        assert!(format!("{c:?}").starts_with("Loop") || v[v.len() - 1].abs() < 0.01, "{c:?} finisce tagliato");
    }
}
#[test]
fn il_mixer_regge_una_strage() {
    let (line, orders) = sync_channel(2048);
    let mut m = Mixer::new(orders);
    let clips = [Cue::Boom, Cue::Punch, Cue::Gore].map(|c| -> Arc<[f32]> { synth::render(c, 0).into() });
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
        }));
    }
    let top = (0..48_000).map(|_| m.frame()).fold(0.0f32, |a, f| a.max(f[0].abs()).max(f[1].abs()));
    assert!(top > 0.5 && top < 1.0, "{top}");
    // poi torna il silenzio
    (0..48_000 * 8).for_each(|_| _ = m.frame());
    let rest = (0..4800).map(|_| m.frame()).fold(0.0f32, |a, f| a.max(f[0].abs()));
    assert!(rest < 1e-3, "{rest}");
}
