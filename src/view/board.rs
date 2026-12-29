//! Il tavolo di guerra: mette in scena l'operazione (`sim/war.rs`) con le miniature di `realm.rs`. Le tessere si girano
//! quando cambiano padrone, i paesaggi spuntano in piedi, i demoni saltellano, e ogni `Beat` ha la sua scena.
//!
//! Il tavolo vero sta lontano dal deposito, dieci volte più grande: così contorni, trame e ombre sono quelli del gioco. Sul
//! tavolo del deposito c'è lo stesso modello rimpicciolito, e aprendolo la telecamera ci si tuffa: l'inquadratura
//! d'arrivo è la stessa nei due posti, quindi il passaggio non si vede.
use super::burst::{Cloud, Kind, Lay, Mote, rgb};
use super::flow::Flow;
use super::realm::{self, DEMONS, HALF, Piece, SIDE};
use super::skin::{Plain, veil};
use super::style::Style;
use super::{Cam, Look, Mats, View, style};
use crate::sim::depot::{self, Stop, TABLE};
use crate::sim::voxel::hash3;
use crate::sim::war::{Beat, Cell, Land, Mission, Move, Offer, War, Work};
use crate::sim::{Ev, Snd};
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

/// Metri del tavolo per ogni metro vero delle miniature.
const K: f32 = 0.15;
/// Dove sta il tavolo grande.
/// Lontano da tutto ma dentro la zona: oltre il bordo il Buio annerisce ogni cosa.
const SPOT: Vec3 = vec3(0.0, 120.0, -200.0);
/// Quanto è più piccolo quello del deposito.
const MINI: f32 = 0.066;
/// Quanto sono più grandi del vero le figurine dei demoni.
const PAWN: f32 = 3.0;
/// I posti delle figurine su una tessera, in metri veri: prima quelli davanti.
const SLOTS: [Vec2; 7] = [vec2(-4.5, 11.0), vec2(1.5, 13.0), vec2(-10.5, 7.0), vec2(8.0, 11.5), vec2(-14.0, 0.5), vec2(13.5, 4.0), vec2(-9.0, -9.5)];
/// Quante per ogni grado di affollamento.
const CROWDS: [usize; 4] = [0, 2, 4, 7];
/// Dove cresce la struttura.
const WORK: Vec3 = vec3(5.5, 0.0, 4.0);

// ------------------------------------------------------------------------------ tempo

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ease {
    /// Parte e arriva piano.
    Soft,
    /// Cade.
    Fall,
    /// Arriva di slancio e torna indietro un poco.
    Over,
    /// Oscilla due volte prima di fermarsi.
    Spring,
}
/// Un valore che va da `a` a `b`.
#[derive(Clone, Copy, Debug)]
struct Tw {
    a: f32,
    b: f32,
    from: f32,
    len: f32,
    ease: Ease,
}
impl Default for Tw {
    fn default() -> Tw {
        Tw::at(0.0)
    }
}
impl Tw {
    const fn at(v: f32) -> Tw {
        Tw { a: v, b: v, from: 0.0, len: 0.0, ease: Ease::Soft }
    }
    fn now(&self, t: f32) -> f32 {
        let u = if self.len <= 0.0 { 1.0 } else { ((t - self.from) / self.len).clamp(0.0, 1.0) };
        let e = match self.ease {
            Ease::Soft => u * u * (3.0 - 2.0 * u),
            Ease::Fall => u * u,
            Ease::Over => {
                let v = u - 1.0;
                1.0 + 2.6 * v * v * v + 1.6 * v * v
            }
            Ease::Spring if u >= 1.0 => 1.0,
            Ease::Spring => 1.0 - (-5.5 * u).exp() * (u * 11.0).cos(),
        };
        self.a + (self.b - self.a) * e
    }
    /// Riparte da dove sarà in quel momento.
    fn go(&mut self, b: f32, from: f32, len: f32, ease: Ease) {
        *self = Tw { a: self.now(from), b, from, len, ease };
    }
    fn end(&mut self, t: f32) {
        if self.from + self.len > t {
            *self = Tw::at(self.b);
        }
    }
}
/// Una gobba: su e giù, o un tremito che si spegne.
#[derive(Clone, Copy, Debug, Default)]
struct Bump {
    from: f32,
    len: f32,
    high: f32,
}
impl Bump {
    fn now(&self, t: f32) -> f32 {
        let u = (t - self.from) / self.len.max(1e-3);
        if (0.0..1.0).contains(&u) { 4.0 * u * (1.0 - u) * self.high } else { 0.0 }
    }
    fn fade(&self, t: f32) -> f32 {
        let u = (t - self.from) / self.len.max(1e-3);
        if (0.0..1.0).contains(&u) { (1.0 - u) * self.high } else { 0.0 }
    }
}

// ------------------------------------------------------------------------------ stato

#[derive(Clone, Copy, Debug)]
struct Pawn {
    size: Tw,
    /// Da dove arriva, in metri del tavolo rispetto al suo posto, e quanto ha già fatto.
    from: Vec2,
    walk: Tw,
    /// Corre fin lì e torna.
    rush: (Vec2, Bump),
}
#[derive(Clone, Debug)]
struct Tile {
    /// 0 nostra, mezzo giro loro; continua sempre nello stesso verso.
    turn: Tw,
    drop: Tw,
    hop: Bump,
    shake: Bump,
    /// Quanto sono cresciuti i paesaggi delle due facce, la struttura, lo stendardo, le trincee.
    grow: [Tw; 2],
    work: Tw,
    flag: Tw,
    dig: Tw,
    /// Quanto dormono i demoni che ci stanno sopra.
    sleep: Tw,
    /// La cornice: colore e forza.
    rim: (Vec3, Tw),
    pawns: [Pawn; SLOTS.len()],
}
impl Tile {
    fn new(c: &Cell, down: f32) -> Tile {
        let n = CROWDS[c.crowd as usize];
        let s = |on: bool| Tw::at(on as u8 as f32);
        Tile {
            turn: Tw::at(if c.ours { 0.0 } else { PI }),
            drop: Tw::at(down),
            hop: Bump::default(),
            shake: Bump::default(),
            grow: [s(c.ours), s(!c.ours)],
            work: s(c.work.is_some()),
            flag: s(c.ours && c.col > 0),
            dig: s(c.dug),
            sleep: Tw::at(0.0),
            rim: (Vec3::ONE, Tw::at(0.0)),
            pawns: std::array::from_fn(|k| Pawn { size: s(k < n && !c.heart()), from: Vec2::ZERO, walk: Tw::at(1.0), rush: default() }),
        }
    }
    fn ends(&mut self, t: f32) {
        let all = [&mut self.turn, &mut self.drop, &mut self.work, &mut self.flag, &mut self.rim.1, &mut self.dig, &mut self.sleep];
        all.into_iter().chain(&mut self.grow).for_each(|w| w.end(t));
        for p in &mut self.pawns {
            p.size.end(t);
            p.walk.end(t);
            p.rush.1 = default();
        }
        (self.hop, self.shake) = default();
    }
}

/// Una cosa che succede in un istante: polvere, sangue, suoni.
#[derive(Clone, Copy, Debug)]
enum Cue {
    Dust(usize, f32),
    Gore(usize, f32),
    Ooze(usize),
    Gold(usize),
    Blast(usize),
    /// Piume, e un lampo dove colpisce l'angelo.
    Plume(usize),
    Smite(usize),
    /// Il sangue del Cuore che si apre.
    Surge(f32),
    Shake(f32),
    Say(Snd, usize, f32),
}

/// Un viaggio della nostra figurina: da dove, su quale zona, e come va a finire.
#[derive(Clone, Copy, Debug)]
struct Trip {
    from: Vec3,
    to: usize,
    start: f32,
    kind: Kindly,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kindly {
    /// Cade dal cielo, vince, risale.
    Win,
    /// Cade dal cielo e la ributtano indietro.
    Fail,
    /// Scavalca la linea, colpisce e torna.
    Raid,
}
const TRIP: f32 = 1.9;
const BIRD: f32 = 2.6;

#[derive(Resource, Default)]
pub struct Board {
    meshes: HashMap<Piece, Handle<Mesh>>,
    job: Option<Mutex<Receiver<HashMap<Piece, Mesh>>>>,
    /// Le zone come si vedono adesso.
    cells: Vec<Cell>,
    tiles: Vec<Tile>,
    seed: u32,
    /// Le miniature di questa mappa vanno rifatte.
    fresh: bool,
    epoch: Option<u32>,
    clock: f32,
    queue: VecDeque<Beat>,
    beat: Option<(Beat, f32, f32)>,
    cues: Vec<(f32, Cue)>,
    /// Aperto, e quanto ci si è già tuffati dentro.
    pub open: bool,
    dive: f32,
    /// Quale zona si guarda più da vicino.
    focus: Option<usize>,
    eye: Vec3,
    near: f32,
    lit: bool,
    beat_of_heart: Tw,
    /// Quanto è aperto il Cuore, e quanta luce resta sul tavolo.
    heart: Tw,
    light: Option<Tw>,
    trip: Option<Trip>,
    /// La colomba: su quale zona va, e da quando vola.
    bird: Option<(usize, f32)>,
    /// La cera che resta, e l'ombra che attraversa il tavolo.
    wax: Option<Tw>,
    shadow: Option<f32>,
    /// Le zone accese dal foglio, col colore e la forza; e quella che si sta guardando.
    pub marks: Vec<(usize, Vec3, f32)>,
    pub gaze: Option<usize>,
    /// Le carte coprono la parte bassa dello schermo: la mappa sale.
    pub tray: bool,
    low: f32,
    /// Un fatto è appena cominciato.
    news: bool,
}

/// Un pezzo del tavolo, con quello che serve per muoverlo.
#[derive(Component)]
pub enum Part {
    Root,
    Tile(usize),
    Prop { tile: usize, face: usize, rest: Transform, late: f32 },
    Work { tile: usize, what: Work },
    Flag(usize),
    Pawn { tile: usize, slot: usize },
    Rim(usize),
    Heart,
    Trench(usize),
    Candle(usize),
    Bird,
    /// Un'ala della colomba: -1 o 1.
    Wing(f32),
    Angel,
    /// La sagoma che passa davanti alla lampada: si vede solo la sua ombra.
    Shade,
}
#[derive(Component)]
pub struct Only;

fn rnd(k: u32, s: u32) -> f32 {
    hash3(IVec3::new(k as i32, 8, 3), s)
}
/// Il centro della tessera, in metri del tavolo.
fn at(c: &Cell) -> Vec3 {
    let p = c.at() * SIDE * K;
    vec3(p.x, HALF * K, p.y)
}

const FOV: f32 = 0.72;

impl Board {
    /// Mostra questa operazione così com'è, senza raccontare niente.
    pub fn lay(&mut self, war: &War) {
        // l'aspetto viene dai nomi delle zone: sempre lo stesso per la stessa operazione
        let seed = war.cells.iter().fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c.name().len() as u32 + c.name().as_bytes()[0] as u32)) >> 3;
        let same = self.cells.len() == war.cells.len() && self.seed == seed && self.cells.iter().zip(&war.cells).all(|(a, b)| a.name() == b.name());
        self.cells = war.cells.clone();
        self.tiles = self.cells.iter().map(|c| Tile::new(c, 0.0)).collect();
        (self.seed, self.beat) = (seed, None);
        (self.light, self.wax, self.trip, self.bird, self.shadow) = (None, None, None, None, None);
        self.heart = Tw::at(matches!(war.now, crate::sim::war::Now::Finale(_)) as u8 as f32);
        if war.now == crate::sim::war::Now::Stand {
            self.light = Some(Tw::at(0.22));
        }
        self.queue.clear();
        self.cues.clear();
        self.fresh |= !same;
    }
    /// Mette in fila ciò che è successo.
    pub fn tell(&mut self, beats: impl IntoIterator<Item = Beat>) {
        self.queue.extend(beats);
        let t = self.clock;
        for i in self.tiles.iter_mut().filter(|i| i.sleep.b > 0.0) {
            i.sleep.go(0.0, t, 0.3, Ease::Over);
        }
    }
    /// Tutto a posto e finito, senza guardare niente.
    pub fn skip_all(&mut self) {
        while self.busy() {
            self.skip();
            self.beat = None;
            if let Some(b) = self.queue.pop_front() {
                let len = self.stage(&b);
                self.beat = Some((b, self.clock, len));
            }
        }
    }
    /// La carta di chi gioca si schianta sulla zona.
    pub fn slam(&mut self, k: usize) {
        let t = self.clock;
        let i = &mut self.tiles[k];
        i.hop = Bump { from: t, len: 0.45, high: 0.8 };
        i.shake = Bump { from: t, len: 0.5, high: 0.12 };
        i.rim = (vec3(1.0, 0.62, 0.16), Tw { a: 1.8, b: 0.0, from: t, len: 0.9, ease: Ease::Soft });
        self.cues.extend([(t, Cue::Smite(k)), (t, Cue::Dust(k, 1.3)), (t, Cue::Say(Snd::Boom, k, 0.8)), (t, Cue::Say(Snd::Wood, k, 1.2)), (t, Cue::Shake(0.6))]);
    }
    /// Vero una volta sola per ogni fatto che comincia, o quando finiscono.
    pub fn fresh_beat(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }
    pub fn count(&self) -> usize {
        self.cells.len()
    }
    pub fn name(&self, k: usize) -> &'static str {
        self.cells.get(k).map_or("", |c| c.name())
    }
    /// Da dove si guarda, e quanto largo.
    pub fn shot(&self) -> (Transform, f32) {
        (self.pose(), FOV)
    }
    /// Si sta vedendo dentro il tavolo grande.
    pub fn inside(&self) -> bool {
        self.dive >= 1.0
    }
    /// Il mezzo della tessera, nel mondo.
    pub fn point(&self, k: usize) -> Vec3 {
        SPOT + at(&self.cells[k]) + Vec3::Y * HALF * K
    }
    /// Una colomba parte dalla mano e si posa sulla zona dove si preparano.
    pub fn send_eye(&mut self, k: usize) {
        let t = self.clock;
        self.bird = Some((k, t));
        let i = &mut self.tiles[k];
        i.rim.0 = vec3(0.75, 0.90, 1.0);
        i.rim.1 = Tw { a: 1.3, b: 0.0, from: t + 1.9, len: 1.6, ease: Ease::Soft };
        self.cues.extend([(t + 0.05, Cue::Say(Snd::Whoosh, k, 0.6)), (t + 1.9, Cue::Plume(k)), (t + 1.9, Cue::Say(Snd::Bell, k, 0.5))]);
    }
    /// Si perde tempo a spiare: le candele si consumano di colpo e qualcosa passa davanti alla luce.
    pub fn burn(&mut self, k: usize) {
        let t = self.clock;
        self.wax = Some(Tw { a: 1.0, b: 0.34, from: t, len: 1.7, ease: Ease::Soft });
        self.shadow = Some(t + 0.5);
        let i = &mut self.tiles[k];
        i.rim.0 = vec3(1.0, 0.25, 0.06);
        i.rim.1 = Tw { a: 1.3, b: 0.0, from: t + 2.1, len: 1.6, ease: Ease::Soft };
        self.cues.extend([(t, Cue::Say(Snd::Flame, k, 1.0)), (t + 0.9, Cue::Say(Snd::Groan, k, 0.8)), (t + 2.1, Cue::Say(Snd::Grunt, k, 0.7))]);
    }
    /// Un'altra battaglia sulla stessa terra: si girano solo le tessere che cambiano padrone.
    pub fn morph(&mut self, war: &War) {
        let t = self.clock;
        for (k, c) in war.cells.iter().enumerate() {
            let from = t + 0.055 * c.at().distance(vec2(-3.0, 0.0));
            let was = std::mem::replace(&mut self.cells[k], c.clone());
            let n = if c.ours || c.heart() { 0 } else { CROWDS[c.crowd as usize] };
            self.people(k, n, from + if was.ours == c.ours { 0.0 } else { 0.75 });
            let tile = &mut self.tiles[k];
            if was.ours != c.ours {
                let (new, old) = (!c.ours as usize, c.ours as usize);
                tile.grow[old].go(0.0, from, 0.22, Ease::Fall);
                tile.hop = Bump { from: from + 0.12, len: 0.55, high: 2.2 };
                tile.turn.go(if c.ours { ((tile.turn.b / TAU).floor() + 1.0) * TAU } else { (tile.turn.b / TAU).floor() * TAU + PI }, from + 0.16, 0.46, Ease::Soft);
                tile.grow[new].go(1.0, from + 0.62, 0.55, Ease::Soft);
                tile.flag.go((c.ours && c.col > 0) as u8 as f32, from + 0.8, 0.2, Ease::Fall);
                self.cues.extend([(from + 0.67, Cue::Dust(k, 0.5)), (from + 0.67, Cue::Say(Snd::Wood, k, 0.6))]);
            }
            let tile = &mut self.tiles[k];
            if was.work != c.work {
                tile.work = Tw { a: 0.0, b: c.work.is_some() as u8 as f32, from: from + 0.7, len: 0.8, ease: Ease::Spring };
            }
        }
    }
    /// Verso dove stanno i vicini demoni di `k`, e chi corre: ogni figurina dei vicini parte e torna.
    fn charge(&mut self, k: usize, t: f32, len: f32, deep: f32) {
        let mid = self.cells[k].at();
        for j in 0..self.cells.len() {
            let c = &self.cells[j];
            let d = (mid - c.at()) * SIDE * K;
            if j == k || c.ours || c.heart() || d.length() > 1.9 * SIDE * K {
                continue;
            }
            for (s, p) in self.tiles[j].pawns.iter_mut().enumerate().filter(|p| p.1.size.b > 0.0) {
                p.rush = (d * deep * (0.85 + 0.3 * rnd((j * 9 + s) as u32, 6)), Bump { from: t + 0.05 * s as f32, len, high: 1.0 });
            }
        }
    }
    /// La tessera passa a noi a partire da `t`.
    fn win(&mut self, k: usize, t: f32) {
        (self.cells[k].ours, self.cells[k].crowd, self.cells[k].work) = (true, 0, None);
        self.people(k, 0, t + 0.10);
        let col = self.cells[k].col;
        let tile = &mut self.tiles[k];
        tile.shake = Bump { from: t, len: 0.55, high: 0.05 };
        tile.work.go(0.0, t + 0.15, 0.35, Ease::Fall);
        tile.grow[1].go(0.0, t + 0.12, 0.45, Ease::Fall);
        tile.hop = Bump { from: t + 0.42, len: 0.86, high: 3.4 };
        tile.turn.go(((tile.turn.b / TAU).floor() + 1.0) * TAU, t + 0.50, 0.70, Ease::Soft);
        tile.grow[0].go(1.0, t + 1.24, 0.85, Ease::Soft);
        if col > 0 {
            tile.flag.go(1.0, t + 1.75, 0.20, Ease::Fall);
        }
        tile.rim.0 = vec3(1.0, 0.62, 0.16);
        tile.rim.1 = Tw { a: 1.0, b: 0.0, from: t + 1.28, len: 1.4, ease: Ease::Soft };
        self.cues.extend([
            (t + 0.05, Cue::Gore(k, 0.6)),
            (t + 0.05, Cue::Say(Snd::Flesh, k, 0.9)),
            (t + 0.35, Cue::Gore(k, 1.0)),
            (t + 0.45, Cue::Say(Snd::Whoosh, k, 0.8)),
            (t + 1.28, Cue::Dust(k, 1.0)),
            (t + 1.28, Cue::Say(Snd::Stone, k, 1.0)),
            (t + 1.28, Cue::Shake(0.35)),
            (t + 1.95, Cue::Gold(k)),
            (t + 1.95, Cue::Say(Snd::Bell, k, 0.8)),
        ]);
    }
    /// La tessera se la mangia la carne.
    fn lose(&mut self, k: usize, t: f32) {
        (self.cells[k].ours, self.cells[k].crowd, self.cells[k].dug) = (false, 3, false);
        let tile = &mut self.tiles[k];
        tile.shake = Bump { from: t, len: 0.9, high: 0.08 };
        tile.flag.go(0.0, t + 0.30, 0.35, Ease::Fall);
        tile.dig.go(0.0, t + 0.20, 0.35, Ease::Fall);
        tile.grow[0].go(0.0, t + 0.40, 0.60, Ease::Fall);
        tile.hop = Bump { from: t + 0.95, len: 0.80, high: 2.6 };
        tile.turn.go((tile.turn.b / TAU).floor() * TAU + PI, t + 1.00, 0.68, Ease::Soft);
        tile.grow[1].go(1.0, t + 1.70, 0.80, Ease::Soft);
        tile.rim.0 = vec3(1.0, 0.05, 0.03);
        tile.rim.1 = Tw { a: 1.0, b: 0.0, from: t + 0.9, len: 1.6, ease: Ease::Soft };
        self.people(k, CROWDS[3], t + 1.95);
        self.cues.extend([
            (t + 0.02, Cue::Ooze(k)),
            (t + 0.02, Cue::Say(Snd::Flesh, k, 1.0)),
            (t + 0.30, Cue::Ooze(k)),
            (t + 0.55, Cue::Dust(k, 1.0)),
            (t + 0.55, Cue::Say(Snd::Stone, k, 0.9)),
            (t + 0.95, Cue::Say(Snd::Whoosh, k, 0.7)),
            (t + 1.75, Cue::Gore(k, 1.2)),
            (t + 1.75, Cue::Say(Snd::Flesh, k, 1.3)),
            (t + 1.75, Cue::Shake(0.4)),
        ]);
    }
    pub fn busy(&self) -> bool {
        self.beat.is_some() || !self.queue.is_empty()
    }
    pub fn now(&self) -> Option<&Beat> {
        self.beat.as_ref().map(|b| &b.0)
    }
    /// Salta alla fine di ciò che si sta guardando.
    pub fn skip(&mut self) {
        if let Some((_, from, len)) = self.beat {
            self.clock = self.clock.max(from + len);
            let t = self.clock;
            self.tiles.iter_mut().for_each(|k| k.ends(t));
            self.cues.clear();
        }
    }
    /// Le tessere cadono sul tavolo una dopo l'altra e i paesaggi si alzano in piedi.
    pub fn deal(&mut self) {
        let t = self.clock + 0.15;
        for (k, c) in self.cells.iter().enumerate() {
            let from = t + (c.col as f32 * 0.13) + 0.05 * c.row as f32;
            let tile = &mut self.tiles[k];
            tile.drop = Tw { a: 13.0, b: 0.0, from, len: 0.36, ease: Ease::Fall };
            let face = !c.ours as usize;
            tile.grow[face] = Tw { a: 0.0, b: 1.0, from: from + 0.36, len: 0.75, ease: Ease::Soft };
            if tile.work.b > 0.0 {
                tile.work = Tw { a: 0.0, b: 1.0, from: from + 0.6, len: 0.9, ease: Ease::Spring };
            }
            if tile.flag.b > 0.0 {
                tile.flag = Tw { a: 0.0, b: 1.0, from: from + 0.8, len: 0.25, ease: Ease::Fall };
            }
            for (n, p) in tile.pawns.iter_mut().enumerate().filter(|p| p.1.size.b > 0.0) {
                p.size = Tw { a: 0.0, b: 1.0, from: from + 0.75 + 0.05 * n as f32, len: 0.35, ease: Ease::Over };
            }
            self.cues.extend([(from + 0.36, Cue::Dust(k, 0.6)), (from + 0.36, Cue::Say(Snd::Wood, k, 0.7))]);
        }
        self.beat_of_heart = Tw { a: 0.0, b: 1.0, from: t + 1.0, len: 0.9, ease: Ease::Spring };
    }
    fn people(&mut self, k: usize, n: usize, t: f32) {
        for (s, p) in self.tiles[k].pawns.iter_mut().enumerate() {
            let on = (s < n) as u8 as f32;
            if p.size.b != on {
                p.size.go(on, t + 0.06 * s as f32, 0.30, if on > 0.0 { Ease::Over } else { Ease::Soft });
            }
        }
    }
    /// Comincia la scena di un fatto; rende quanto dura.
    fn stage(&mut self, b: &Beat) -> f32 {
        let t = self.clock;
        self.focus = None;
        match b {
            Beat::Taken(k) => {
                self.focus = Some(*k);
                self.win(*k, t);
                2.9
            }
            Beat::Lost(k) => {
                self.focus = Some(*k);
                // prima corrono contro la linea, poi la zona cede
                self.charge(*k, t, 1.0, 0.75);
                self.cues.extend([(t, Cue::Say(Snd::Roar, *k, 1.0)), (t + 0.45, Cue::Gore(*k, 0.7))]);
                self.lose(*k, t + 0.5);
                3.4
            }
            Beat::Held(k) => {
                let k = *k;
                self.focus = Some(k);
                self.cells[k].dug = false;
                self.charge(k, t, 1.3, 0.62);
                let tile = &mut self.tiles[k];
                tile.shake = Bump { from: t + 0.6, len: 0.5, high: 0.09 };
                tile.dig.go(0.0, t + 1.25, 0.55, Ease::Fall);
                tile.rim.0 = vec3(1.0, 0.70, 0.22);
                tile.rim.1 = Tw { a: 1.3, b: 0.0, from: t + 0.62, len: 1.5, ease: Ease::Soft };
                self.cues.extend([
                    (t, Cue::Say(Snd::Roar, k, 1.0)),
                    (t + 0.62, Cue::Gore(k, 1.2)),
                    (t + 0.62, Cue::Dust(k, 1.0)),
                    (t + 0.62, Cue::Say(Snd::Metal, k, 1.0)),
                    (t + 0.62, Cue::Shake(0.5)),
                    (t + 1.30, Cue::Say(Snd::Wood, k, 0.8)),
                ]);
                2.4
            }
            Beat::Dug(k) => {
                let k = *k;
                self.focus = Some(k);
                self.cells[k].dug = true;
                self.tiles[k].dig = Tw { a: 0.0, b: 1.0, from: t + 0.15, len: 0.8, ease: Ease::Over };
                self.cues.extend([(t + 0.1, Cue::Dust(k, 0.6)), (t + 0.15, Cue::Say(Snd::Stone, k, 0.7)), (t + 0.6, Cue::Dust(k, 0.5)), (t + 0.8, Cue::Say(Snd::Wood, k, 0.9))]);
                1.7
            }
            Beat::Played { offer, won } => {
                let k = offer.cell;
                self.focus = Some(k);
                let raid = offer.mission == Mission::Raid;
                let base = self.cells.iter().filter(|c| c.ours).min_by(|a, b| a.at().distance(self.cells[k].at()).total_cmp(&b.at().distance(self.cells[k].at())));
                let base = base.map_or(vec3(-14.0, 0.0, 4.0), at);
                let kind = if !won { Kindly::Fail } else if raid { Kindly::Raid } else { Kindly::Win };
                let from = if raid { base } else { at(&self.cells[k]) + Vec3::Y * 17.0 };
                self.trip = Some(Trip { from, to: k, start: t, kind });
                let hit = t + TRIP * if raid { 0.42 } else { 0.24 };
                self.cues.extend([(t + 0.1, Cue::Say(Snd::Whoosh, k, 1.0)), (hit, Cue::Smite(k)), (hit, Cue::Say(Snd::Boom, k, 0.6)), (hit, Cue::Shake(0.4))]);
                if *won {
                    // chi sta sulla zona scappa dall'urto
                    for (s, p) in self.tiles[k].pawns.iter_mut().enumerate() {
                        p.rush = (SLOTS[s] * K * 0.35, Bump { from: hit, len: 0.7, high: 1.0 });
                    }
                } else {
                    self.cues.extend([(hit + 0.35, Cue::Gore(k, 1.0)), (hit + 0.35, Cue::Say(Snd::Roar, k, 1.0))]);
                }
                TRIP + 0.1
            }
            Beat::Primed => {
                // tre botti lungo la linea: le cariche sono pronte
                let line: Vec<usize> = (0..self.cells.len()).filter(|k| !self.cells[*k].ours && self.cells.iter().any(|c| c.ours && c.at().distance(self.cells[*k].at()) < 1.9)).collect();
                for (n, k) in line.into_iter().take(3).enumerate() {
                    let at = t + 0.15 + 0.28 * n as f32;
                    self.tiles[k].rim = (vec3(1.0, 0.62, 0.16), Tw { a: 1.2, b: 0.0, from: at, len: 1.3, ease: Ease::Soft });
                    self.cues.extend([(at, Cue::Gold(k)), (at, Cue::Say(Snd::Latch, k, 0.9))]);
                }
                1.6
            }
            Beat::Broken(_, k) => {
                let k = *k;
                self.focus = Some(k);
                let mid = self.cells[k].at();
                for j in 0..self.cells.len() {
                    let away = self.cells[j].at() - mid;
                    if self.cells[j].ours || away.length() > 1.9 {
                        continue;
                    }
                    let away = (away + vec2(0.6, 0.0)).normalize_or(Vec2::X) * 2.6;
                    self.tiles[j].pawns.iter_mut().for_each(|p| p.rush = (away, Bump { from: t + 0.1, len: 1.3, high: 1.0 }));
                }
                self.cues.extend([(t, Cue::Gold(k)), (t, Cue::Say(Snd::Bell, k, 1.0)), (t + 0.15, Cue::Say(Snd::Trill, k, 1.0)), (t, Cue::Shake(0.3))]);
                1.9
            }
            Beat::Mustered(all) => {
                self.focus = all.first().copied();
                for (n, k) in all.iter().enumerate() {
                    self.cells[*k].crowd = 3;
                    let at = t + 0.12 * n as f32;
                    for (s, p) in self.tiles[*k].pawns.iter_mut().enumerate().filter(|p| p.1.size.b < 1.0) {
                        // arrivano dal fondo, dalla parte del Cuore
                        p.from = vec2(5.2, 2.2 * (rnd((s + k * 7) as u32, 4) - 0.5));
                        p.walk = Tw { a: 0.0, b: 1.0, from: at + 0.08 * s as f32, len: 1.0, ease: Ease::Soft };
                        p.size.go(1.0, at + 0.08 * s as f32, 0.15, Ease::Soft);
                    }
                    self.cues.push((at + 1.2, Cue::Dust(*k, 0.5)));
                }
                let k = all.first().copied().unwrap_or(0);
                self.cues.extend([(t, Cue::Say(Snd::Call, k, 1.0)), (t + 1.2, Cue::Say(Snd::Roar, k, 1.1)), (t + 1.2, Cue::Shake(0.35))]);
                2.3
            }
            Beat::Scattered(all) => {
                for (n, k) in all.iter().enumerate() {
                    self.cells[*k].crowd = 1;
                    let at = t + 0.10 * n as f32;
                    for (s, p) in self.tiles[*k].pawns.iter_mut().enumerate().skip(CROWDS[1]).filter(|p| p.1.size.b > 0.0) {
                        p.from = vec2(4.6, 3.0 * (rnd((s + k * 7) as u32, 5) - 0.5));
                        p.walk = Tw { a: 1.0, b: 0.0, from: at, len: 0.8, ease: Ease::Fall };
                        p.size.go(0.0, at + 0.6, 0.25, Ease::Soft);
                    }
                    self.cues.extend([(at, Cue::Dust(*k, 0.4)), (at, Cue::Say(Snd::Trill, *k, 0.7))]);
                }
                1.7
            }
            Beat::Rested => {
                for k in 0..self.cells.len() {
                    if self.cells[k].ours || self.cells[k].heart() {
                        continue;
                    }
                    self.cells[k].crowd = 1;
                    let at = t + 0.09 * self.cells[k].col as f32;
                    self.people(k, CROWDS[1], at);
                    self.tiles[k].sleep.go(1.0, at + 0.2, 0.7, Ease::Soft);
                }
                self.cues.push((t + 0.3, Cue::Say(Snd::Groan, 0, 0.9)));
                1.7
            }
            Beat::Eye => {
                // torna alla mano: due giri sopra la prima linea
                let k = (0..self.cells.len()).filter(|k| self.cells[*k].ours).last().unwrap_or(0);
                self.bird = Some((k, t));
                self.cues.extend([(t, Cue::Say(Snd::Whoosh, k, 0.5)), (t + 1.9, Cue::Plume(k))]);
                2.0
            }
            Beat::Revealed(_) => {
                self.cues.push((t + 0.3, Cue::Say(Snd::Wood, 0, 0.9)));
                1.7
            }
            Beat::Cornered => {
                self.light = Some(Tw { a: 1.0, b: 0.22, from: t + 0.2, len: 1.0, ease: Ease::Soft });
                for k in 0..self.cells.len() {
                    self.tiles[k].shake = Bump { from: t, len: 1.8, high: 0.14 };
                    self.cues.push((t + 0.05 * k as f32, Cue::Dust(k, 0.4)));
                }
                self.cues.extend([(t, Cue::Say(Snd::Crumble, 0, 1.2)), (t, Cue::Shake(0.8)), (t + 1.0, Cue::Say(Snd::Roar, 0, 1.4))]);
                2.6
            }
            Beat::Reckoning => {
                self.light = Some(Tw { a: 1.0, b: 0.55, from: t, len: 0.8, ease: Ease::Soft });
                self.cues.extend([(t, Cue::Say(Snd::Bell, 0, 1.4)), (t + 0.7, Cue::Say(Snd::Bell, 0, 1.4)), (t, Cue::Shake(0.4))]);
                1.8
            }
            Beat::Opened(_) => {
                let k = self.cells.iter().position(|c| c.heart()).unwrap_or(0);
                self.focus = Some(k);
                self.heart.go(1.0, t + 0.3, 1.6, Ease::Spring);
                for k in (0..self.cells.len()).filter(|k| self.cells[*k].heart()) {
                    self.tiles[k].hop = Bump { from: t + 0.2, len: 0.8, high: 0.9 };
                    self.tiles[k].shake = Bump { from: t, len: 1.6, high: 0.12 };
                    self.tiles[k].rim = (vec3(1.0, 0.07, 0.02), Tw { a: 1.6, b: 0.45, from: t + 0.4, len: 2.0, ease: Ease::Soft });
                }
                self.cues.extend([
                    (t + 0.1, Cue::Say(Snd::Groan, k, 1.4)),
                    (t + 0.45, Cue::Surge(1.0)),
                    (t + 0.45, Cue::Say(Snd::Roar, k, 1.6)),
                    (t + 0.45, Cue::Shake(0.9)),
                    (t + 1.1, Cue::Surge(0.6)),
                ]);
                3.0
            }
            Beat::Won(_) => {
                // il Cuore scoppia, e l'oro attraversa il tavolo tornando verso casa
                self.light = Some(Tw { a: self.light.map_or(1.0, |l| l.now(t)), b: 1.25, from: t + 0.4, len: 1.0, ease: Ease::Soft });
                let h = self.cells.iter().position(|c| c.heart()).unwrap_or(0);
                self.beat_of_heart.go(0.0, t + 0.45, 0.2, Ease::Fall);
                self.cues.extend([(t + 0.45, Cue::Surge(1.4)), (t + 0.45, Cue::Blast(h)), (t + 0.45, Cue::Say(Snd::Boom, h, 1.4)), (t + 0.45, Cue::Shake(1.0))]);
                for k in 0..self.cells.len() {
                    let at = t + 0.8 + 0.42 * (4.0 - self.cells[k].col as f32) + 0.07 * self.cells[k].row as f32;
                    if self.cells[k].ours {
                        self.tiles[k].rim = (vec3(1.0, 0.62, 0.16), Tw { a: 1.0, b: 0.0, from: at, len: 1.6, ease: Ease::Soft });
                        self.tiles[k].hop = Bump { from: at, len: 0.5, high: 0.7 };
                        self.cues.push((at, Cue::Gold(k)));
                    } else {
                        self.win(k, at);
                    }
                }
                6.0
            }
            Beat::Beaten(_) => {
                self.light = Some(Tw { a: self.light.map_or(1.0, |l| l.now(t)), b: 0.30, from: t, len: 1.5, ease: Ease::Soft });
                self.heart.go(1.0, t + 0.4, 1.2, Ease::Spring);
                for k in 0..self.cells.len() {
                    let at = t + 0.3 + 0.35 * (4.0 - self.cells[k].col as f32);
                    self.tiles[k].hop = Bump { from: at, len: 0.6, high: 0.8 };
                    self.tiles[k].rim = (vec3(1.0, 0.05, 0.03), Tw { a: 1.3, b: 0.12, from: at, len: 1.6, ease: Ease::Soft });
                    self.cues.push((at, Cue::Ooze(k)));
                }
                self.cues.extend([(t + 0.3, Cue::Surge(1.2)), (t + 0.3, Cue::Say(Snd::Roar, 0, 1.6)), (t + 1.6, Cue::Say(Snd::Roar, 0, 1.6)), (t + 0.3, Cue::Shake(0.9))]);
                4.0
            }
            Beat::Raised(k, w) => {
                let k = *k;
                self.focus = Some(k);
                self.cells[k].work = Some(*w);
                let tile = &mut self.tiles[k];
                tile.shake = Bump { from: t + 0.1, len: 1.1, high: 0.07 };
                tile.work = Tw { a: 0.0, b: 1.0, from: t + 0.75, len: 1.15, ease: Ease::Spring };
                tile.rim.0 = vec3(1.0, 0.07, 0.02);
                tile.rim.1 = Tw { a: 1.2, b: 0.0, from: t + 0.75, len: 1.7, ease: Ease::Soft };
                self.cues.extend([
                    (t + 0.10, Cue::Say(Snd::Stone, k, 0.6)),
                    (t + 0.25, Cue::Dust(k, 0.5)),
                    (t + 0.50, Cue::Gore(k, 0.4)),
                    (t + 0.78, Cue::Gore(k, 1.3)),
                    (t + 0.78, Cue::Say(Snd::Flesh, k, 1.4)),
                    (t + 0.78, Cue::Shake(0.5)),
                    (t + 0.95, Cue::Dust(k, 0.8)),
                ]);
                2.6
            }
            Beat::Razed(k, _) => {
                let k = *k;
                self.focus = Some(k);
                self.cells[k].work = None;
                let tile = &mut self.tiles[k];
                tile.shake = Bump { from: t, len: 0.8, high: 0.12 };
                tile.work.go(0.0, t + 0.10, 0.12, Ease::Fall);
                self.cues.extend([(t + 0.10, Cue::Blast(k)), (t + 0.10, Cue::Gore(k, 1.4)), (t + 0.10, Cue::Say(Snd::Boom, k, 0.8)), (t + 0.10, Cue::Shake(0.7))]);
                1.7
            }
        }
    }
    /// Da dove si guarda il tavolo grande.
    fn pose(&self) -> Transform {
        let tilt = 0.90f32;
        let far = 28.5 - 12.0 * self.near + 4.5 * self.low;
        let sway = vec3((self.clock * 0.23).sin() * 0.25, (self.clock * 0.17).sin() * 0.15, 0.0);
        let to = SPOT + vec3(0.0, 0.2, 1.4 + 5.6 * self.low) + self.eye;
        Transform::from_translation(to + vec3(0.0, tilt.sin(), tilt.cos()) * far + sway).looking_at(to, Vec3::Y)
    }
    fn wanted(&self) -> Vec<Piece> {
        let mut out: Vec<Piece> = (0..DEMONS).map(Piece::Demon).collect();
        out.extend(Work::ALL.iter().map(|w| Piece::Work(*w)));
        out.extend([Piece::Banner, Piece::Heart, Piece::Desk, Piece::Trench, Piece::Eye, Piece::Wing, Piece::Candle, Piece::Dish, Piece::Angel]);
        for (k, c) in self.cells.iter().enumerate() {
            out.extend([Piece::Soil(realm::soil(c), self.look_of(k)), Piece::Flesh(self.look_of(k) % 4)]);
            out.extend(realm::faces(c, self.look_of(k)).into_iter().flatten().map(|p| p.piece));
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|p| !self.meshes.contains_key(p) && seen.insert(*p));
        out
    }
    /// L'aspetto della tessera `k`: sempre lo stesso per la stessa operazione.
    fn look_of(&self, k: usize) -> u32 {
        (self.seed % 5) * 3 + k as u32 % 7
    }
}

// ------------------------------------------------------------------------------ costruzione

/// Fa le miniature in sottofondo e, quando ci sono, apparecchia il tavolo.
#[allow(clippy::too_many_arguments)]
pub fn build(
    mut cmd: Commands,
    mut board: ResMut<Board>,
    view: Res<View>,
    flow: Res<Flow>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<Plain>>,
    old: Query<Entity, With<Only>>,
) {
    let home = view.sim.fence.is_some();
    if board.epoch != Some(view.epoch) {
        board.epoch = Some(view.epoch);
        board.fresh = home;
        old.iter().for_each(|e| cmd.entity(e).despawn());
    }
    if !home || board.cells.is_empty() || !board.fresh {
        return;
    }
    if board.job.is_none() {
        let want = board.wanted();
        if !want.is_empty() {
            let (tx, rx) = channel();
            std::thread::spawn(move || _ = tx.send(realm::carve(want)));
            board.job = Some(Mutex::new(rx));
        }
    }
    if let Some(j) = &board.job {
        let rx = j.lock().unwrap();
        let got = if flow.block { rx.recv().ok() } else { rx.try_recv().ok() };
        drop(rx);
        let Some(got) = got else { return };
        board.job = None;
        for (p, m) in got {
            board.meshes.insert(p, meshes.add(m));
        }
        // intanto può essere cambiata l'operazione
        if !board.wanted().iter().all(|p| matches!(p, Piece::Demon(_))) {
            return;
        }
    }
    (board.fresh, board.lit) = (false, false);
    old.iter().for_each(|e| cmd.entity(e).despawn());
    let skin = MeshMaterial3d(mats.0.clone());
    let root = cmd.spawn((Only, Part::Root, Transform::default(), Visibility::Hidden)).id();
    let rim = meshes.add(realm::frame());
    let spawn = |cmd: &mut Commands, up: Entity, part: Part, piece: Piece| {
        let Some(m) = board.meshes.get(&piece) else { return };
        let foe = matches!(piece, Piece::Demon(_)) as u32;
        cmd.spawn((Only, part, Mesh3d(m.clone()), skin.clone(), MeshTag::new(foe), Transform::default(), Visibility::Inherited, ChildOf(up)));
    };
    if let Some(m) = board.meshes.get(&Piece::Desk) {
        cmd.spawn((Only, style::Bare, Mesh3d(m.clone()), skin.clone(), Transform::from_scale(Vec3::splat(K)), ChildOf(root)));
    }
    spawn(&mut cmd, root, Part::Heart, Piece::Heart);
    spawn(&mut cmd, root, Part::Angel, Piece::Angel);
    spawn(&mut cmd, root, Part::Shade, Piece::Demon(5));
    for (k, p) in CANDLES.into_iter().enumerate() {
        spawn(&mut cmd, root, Part::Candle(k), Piece::Candle);
        if let Some(m) = board.meshes.get(&Piece::Dish) {
            cmd.spawn((Only, Mesh3d(m.clone()), skin.clone(), Transform::from_translation(p).with_scale(Vec3::splat(K)), Visibility::Inherited, ChildOf(root)));
        }
    }
    if let Some(m) = board.meshes.get(&Piece::Eye) {
        let bird = cmd.spawn((Only, Part::Bird, Mesh3d(m.clone()), skin.clone(), Transform::default(), Visibility::Hidden, ChildOf(root))).id();
        [-1.0, 1.0].into_iter().for_each(|x| spawn(&mut cmd, bird, Part::Wing(x), Piece::Wing));
    }
    for (k, c) in board.cells.iter().enumerate() {
        let tile = cmd.spawn((Only, Part::Tile(k), Transform::from_translation(at(c)), Visibility::Inherited, ChildOf(root))).id();
        let seed = board.look_of(k);
        let kind = realm::soil(c);
        let over = Quat::from_rotation_x(PI);
        for (face, piece) in [Piece::Soil(kind, seed), Piece::Flesh(seed % 4)].into_iter().enumerate() {
            let Some(m) = board.meshes.get(&piece) else { continue };
            let t = Transform::from_scale(Vec3::splat(K)).with_rotation(if face == 1 { over } else { Quat::IDENTITY });
            cmd.spawn((Only, Mesh3d(m.clone()), skin.clone(), t, Visibility::Inherited, ChildOf(tile)));
        }
        for (face, list) in realm::faces(c, seed).into_iter().enumerate() {
            for (n, p) in list.into_iter().enumerate() {
                // la stessa terra della tessera: le chiazze di carne ne hanno quattro in tutto
                let s = if face == 1 { seed % 4 } else { seed };
                let y = HALF + realm::rise(face, kind, s, p.at) - 0.05;
                let rest = Transform::from_translation(vec3(p.at.x, y, p.at.y) * K).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::splat(p.size * K));
                let late = 0.55 * rnd(n as u32, seed + face as u32 * 9);
                spawn(&mut cmd, tile, Part::Prop { tile: k, face, rest, late }, p.piece);
            }
        }
        if !c.heart() {
            for w in Work::ALL {
                spawn(&mut cmd, tile, Part::Work { tile: k, what: *w }, Piece::Work(*w));
            }
            for slot in 0..SLOTS.len() {
                // il grosso sta con le folle piene
                let who = if slot == 4 { 5 } else { [0, 3, 1, 4, 0, 2, 3][slot] };
                spawn(&mut cmd, root, Part::Pawn { tile: k, slot }, Piece::Demon(who));
            }
            spawn(&mut cmd, tile, Part::Flag(k), Piece::Banner);
            spawn(&mut cmd, tile, Part::Trench(k), Piece::Trench);
        }
        let glow = plain.add(veil(StandardMaterial { base_color: Color::BLACK, unlit: true, ..default() }));
        cmd.spawn((Only, Part::Rim(k), Mesh3d(rim.clone()), MeshMaterial3d(glow), NotShadowCaster, Transform::default(), Visibility::Hidden, ChildOf(tile)));
    }
    // le luci del tavolo grande: un lume caldo che fa ombra, uno freddo di fronte, il rosso del Cuore
    let lamps = [(vec3(-15.0, 21.0, -9.0), vec3(1.0, 0.78, 0.50), 260.0e6, true), (vec3(11.0, 19.0, 17.0), vec3(0.42, 0.62, 1.0), 95.0e6, false)];
    for (from, c, power, shade) in lamps {
        let light = SpotLight {
            color: Color::linear_rgb(c.x, c.y, c.z),
            intensity: power,
            range: 90.0,
            radius: 0.5,
            inner_angle: 0.36,
            outer_angle: 0.74,
            shadow_maps_enabled: shade,
            ..default()
        };
        cmd.spawn((Only, Lume(power), light, super::lit(), Transform::from_translation(SPOT + from).looking_at(SPOT, Vec3::X), Visibility::Hidden));
    }
    let red = PointLight { color: Color::linear_rgb(1.0, 0.10, 0.05), intensity: 9.0e6, range: 14.0, ..default() };
    cmd.spawn((Only, Lume(red.intensity), red, Transform::from_translation(SPOT + vec3(9.0, 4.4, 0.0)), Visibility::Hidden));
}
/// Una luce del tavolo grande.
#[derive(Component)]
pub struct Lume(f32);

// ------------------------------------------------------------------------------ movimento

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run(
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    mut cloud: ResMut<Cloud>,
    mut style: ResMut<Style>,
    mut plain: ResMut<Assets<Plain>>,
    mut fog: Single<&mut DistanceFog, With<Cam>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&MeshMaterial3d<Plain>>), Without<Lume>>,
    mut lumes: Query<(&Lume, &mut Visibility, Option<&mut SpotLight>, Option<&mut PointLight>)>,
) {
    let board = &mut *board;
    let dt = time.delta_secs().min(0.05);
    board.clock += dt;
    let t = board.clock;

    // ------------------------------------------------------------- il racconto
    if board.dive >= 1.0 {
        if board.beat.as_ref().is_some_and(|b| t >= b.1 + b.2) {
            (board.beat, board.news) = (None, true);
        }
        if board.beat.is_none() {
            match board.queue.pop_front() {
                Some(b) => {
                    let len = board.stage(&b);
                    (board.beat, board.news) = (Some((b, t, len)), true);
                }
                None => board.focus = None,
            }
        }
    }
    let mut due = vec![];
    board.cues.retain(|c| {
        let on = c.0 <= t;
        if on {
            due.push(c.1);
        }
        !on
    });
    if board.dive >= 1.0 {
        for c in due {
            fire(board, c, &mut cloud, &mut view, &mut look);
        }
    }

    // ------------------------------------------------------------- la telecamera
    let seen = board.focus.map(|k| (k, 0.72)).or(board.gaze.map(|k| (k, 0.22)));
    let to = seen.and_then(|(k, w)| Some((board.cells.get(k)?, w))).map_or(Vec3::ZERO, |(c, w)| at(c).with_y(0.0) * w);
    let k = 1.0 - (-3.2 * dt).exp();
    board.eye += (to - board.eye) * k;
    let near = if board.focus.is_some() { 1.0 } else if board.gaze.is_some() { 0.16 } else { 0.0 };
    board.near += (near - board.near) * k;
    board.low += (board.tray as u8 as f32 - board.low) * k;
    let was = board.dive;
    board.dive = if board.open { (board.dive + dt / 0.85).min(1.0) } else { 0.0 };
    let top = depot::stop(Stop::Map) + Vec3::Y * (TABLE.0 + 0.02);
    let big = board.dive >= 1.0;
    let pose = board.pose();
    if big {
        look.fixed = Some((pose, FOV));
    } else if board.dive > 0.0 {
        // si arriva dove il modellino si vede come si vedrà il tavolo grande
        let there = Transform::from_translation(top + (pose.translation - SPOT) * MINI).with_rotation(pose.rotation);
        let u = board.dive * board.dive * (3.0 - 2.0 * board.dive);
        let c = look.cam;
        look.fixed = Some((Transform::from_translation(c.translation.lerp(there.translation, u)).with_rotation(c.rotation.slerp(there.rotation, u)), 1.25 + (FOV - 1.25) * u));
    } else if was > 0.0 {
        look.fixed = None;
    }
    if big != board.lit {
        board.lit = big;
        if big {
            fog.color = Color::linear_rgb(0.004, 0.003, 0.004);
            fog.directional_light_color = Color::BLACK;
            fog.falloff = FogFalloff::ExponentialSquared { density: 0.010 };
        } else {
            style.set_changed();
        }
    }

    // ------------------------------------------------------------- le luci e le candele
    let open = board.heart.now(t);
    let left = board.light.map_or(1.0, |l| l.now(t));
    for (l, mut v, spot, point) in &mut lumes {
        v.set_if_neq(if big { Visibility::Visible } else { Visibility::Hidden });
        if let Some(mut s) = spot {
            s.intensity = l.0 * left * (1.0 + 0.02 * (t * 9.0).sin() * (t * 5.3).sin());
        }
        if let Some(mut p) = point {
            // il rosso del Cuore cresce quando le lampade calano
            p.intensity = l.0 * (1.0 + 5.0 * open) * (0.7 + 0.5 * (t * 6.6).sin().max(0.0)) * (1.6 - 0.6 * left.min(1.0));
            p.range = 14.0 + 12.0 * open;
        }
    }
    let wax = board.wax.map_or(1.0, |w| w.now(t));
    if big && (t * 22.0).floor() != ((t - dt) * 22.0).floor() {
        for p in CANDLES {
            let top = SPOT + p + Vec3::Y * (17.3 * wax * K + 0.10);
            let burn = 1.0 + 1.6 * board.wax.is_some_and(|w| t < w.from + w.len) as u8 as f32;
            cloud.fire(top, vec3(0.0, 0.9 * burn, 0.0), 0.34 * burn, 0.30, rgb(0xffb040, 5.0));
        }
    }
    // ------------------------------------------------------------- i pezzi
    let beat = {
        // due colpi vicini e una pausa
        let u = (t * 1.05).fract();
        let one = |c: f32| (-((u - c) * 13.0).powi(2)).exp();
        one(0.15) + 0.6 * one(0.36)
    };
    for (part, mut to, mut seen, glow) in &mut parts {
        let mut hide = false;
        let new = match part {
            Part::Root => {
                hide = board.cells.is_empty();
                if big { Transform::from_translation(SPOT) } else { Transform::from_translation(top).with_scale(Vec3::splat(MINI)) }
            }
            Part::Tile(k) => {
                let (Some(c), Some(i)) = (board.cells.get(*k), board.tiles.get(*k)) else { continue };
                let s = i.shake.fade(t);
                let j = vec3((t * 71.0 + *k as f32).sin(), (t * 93.0).sin().abs(), (t * 83.0).cos()) * s;
                let turn = i.turn.now(t);
                let up = i.drop.now(t) + i.hop.now(t);
                let lean = Quat::from_rotation_z((t * 60.0).sin() * s * 0.25);
                Transform::from_translation(at(c) + Vec3::Y * up + j).with_rotation(lean * Quat::from_rotation_x(-turn))
            }
            Part::Prop { tile, face, rest, late } => {
                let Some(i) = board.tiles.get(*tile) else { continue };
                let g = &i.grow[*face];
                let u = (g.now(t) * (1.0 + late) - late).clamp(0.0, 1.0);
                hide = u <= 0.001;
                let mut r = *rest;
                if g.b > 0.5 {
                    // si alza come nei libri che si aprono: da sdraiato, oltre la verticale, e torna
                    let v = u - 1.0;
                    let e = 1.0 + 2.6 * v * v * v + 1.6 * v * v;
                    r.rotation *= Quat::from_rotation_x((1.0 - e) * 1.35);
                    r.scale *= vec3(0.6 + 0.4 * e, e.max(0.02), 0.6 + 0.4 * e);
                } else {
                    // crolla: si piega di lato e affonda
                    r.rotation *= Quat::from_rotation_z((1.0 - u) * (0.5 + late));
                    r.translation.y -= (1.0 - u) * 0.35;
                    r.scale *= vec3(1.0, u.max(0.02), 1.0);
                }
                if *face == 1 { Transform::from_rotation(Quat::from_rotation_x(PI)) * r } else { r }
            }
            Part::Work { tile, what } => {
                let (Some(c), Some(i)) = (board.cells.get(*tile), board.tiles.get(*tile)) else { continue };
                let u = i.work.now(t);
                // mentre crolla la zona non ha già più niente: vale l'ultima che c'era
                hide = u <= 0.01 || c.work.is_some_and(|w| w != *what) || c.work.is_none() && i.work.b > 0.0;
                let pulse = 1.0 + 0.030 * (t * 2.6 + *tile as f32).sin();
                let s = K * 0.92 * u.max(0.01);
                let r = Transform::from_translation((WORK + Vec3::Y * HALF) * K).with_scale(vec3(s * pulse, s * (2.0 - pulse), s * pulse));
                Transform::from_rotation(Quat::from_rotation_x(PI)) * r
            }
            Part::Flag(k) => {
                let Some(i) = board.tiles.get(*k) else { continue };
                let u = i.flag.now(t);
                hide = u <= 0.0;
                // cade dall'alto e si pianta
                let high = if i.flag.b > 0.5 { (1.0 - u) * 6.0 } else { 0.0 };
                let fall = if i.flag.b > 0.5 { 0.0 } else { (1.0 - u) * 1.5 };
                Transform::from_translation(vec3(8.5, HALF, 8.0) * K + Vec3::Y * high)
                    .with_rotation(Quat::from_rotation_z(-fall) * Quat::from_rotation_y(0.05 * (t * 1.3 + *k as f32).sin()))
                    .with_scale(Vec3::splat(K * 0.95))
            }
            Part::Pawn { tile, slot } => {
                let (Some(c), Some(i)) = (board.cells.get(*tile), board.tiles.get(*tile)) else { continue };
                let p = &i.pawns[*slot];
                let size = p.size.now(t);
                hide = size <= 0.01;
                let n = (*tile * 7 + *slot) as u32;
                // chi è fermo saltella ogni tanto sul posto; chi viaggia va a balzi
                let w = p.walk.now(t);
                let rush = p.rush.1.now(t);
                let off = p.from * (1.0 - w) + p.rush.0 * rush;
                let moving = p.size.b > 0.5 && w < 1.0 || p.walk.b < 0.5 && w > 0.0 || rush > 0.0;
                let sleep = if moving { 0.0 } else { i.sleep.now(t) };
                let beat = if moving { t * 5.2 } else { t * (0.55 + 0.3 * rnd(n, 1)) + rnd(n, 2) * 9.0 };
                let u = beat.fract();
                let hop = if moving { (u * PI).sin() } else if u < 0.28 { (u / 0.28 * PI).sin() * (1.0 - sleep) } else { 0.0 };
                // chi dorme si accuccia e respira piano
                let low = 1.0 - sleep * (0.42 - 0.05 * (t * 1.7 + n as f32).sin());
                let q = SLOTS[*slot] * K;
                let y = HALF * K + i.drop.now(t) + i.hop.now(t);
                let turn = PI + (rnd(n, 3) - 0.5) * 1.3 + (beat.floor() * 1.7).sin() * 0.22;
                let turn = if moving {
                    let back = rush > 0.0 && t > p.rush.1.from + p.rush.1.len * 0.5;
                    let d = if p.walk.b < 0.5 { p.from } else { p.rush.0 * if back { -1.0 } else { 1.0 } - p.from }; (-d.x).atan2(-d.y)
                } else {
                    turn
                };
                Transform::from_translation(at(c) + vec3(q.x + off.x, y + hop * 0.22, q.y + off.y))
                    .with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.16 * hop))
                    .with_scale(Vec3::splat(K * PAWN * size) * vec3(1.0 + 0.08 * sleep, low * (1.0 + 0.10 * hop), 1.0 + 0.08 * sleep))
            }
            Part::Rim(k) => {
                let Some(i) = board.tiles.get(*k) else { continue };
                let u = i.rim.1.now(t);
                let mark = board.marks.iter().find(|m| m.0 == *k).filter(|_| board.beat.is_none());
                hide = u <= 0.01 && mark.is_none();
                if !hide
                    && let Some(mut m) = glow.and_then(|g| plain.get_mut(&g.0))
                {
                    let pulse = 0.75 + 0.25 * (t * 3.2).sin();
                    let c = i.rim.0 * u * u * 14.0 + mark.map_or(Vec3::ZERO, |m| m.1 * m.2 * pulse * 6.0);
                    m.base.base_color = Color::linear_rgb(c.x, c.y, c.z);
                }
                // sta sempre sulla faccia in vista
                let up = if i.turn.now(t).cos() >= 0.0 { 1.0 } else { -1.0 };
                Transform::from_translation(Vec3::Y * up * HALF * K).with_scale(Vec3::splat(K))
            }
            Part::Heart => {
                let c: Vec<&Cell> = board.cells.iter().filter(|c| c.heart()).collect();
                let gone = c.iter().any(|c| c.ours);
                hide = c.is_empty() || gone;
                let mid = c.iter().map(|c| at(c)).sum::<Vec3>() / c.len().max(1) as f32;
                let u = board.beat_of_heart.now(t).max(0.02);
                let s = K * u * (1.0 + 0.32 * open);
                Transform::from_translation(mid + Vec3::Y * (HALF * K + 0.5 * open)).with_scale(vec3(s * (1.0 + 0.055 * beat), s * (1.0 + 0.03 * beat), s * (1.0 + 0.055 * beat)))
            }
            Part::Trench(k) => {
                let Some(i) = board.tiles.get(*k) else { continue };
                let u = i.dig.now(t);
                hide = u <= 0.01;
                Transform::from_translation(Vec3::Y * (HALF * K - 0.25 * (1.0 - u.min(1.0)))).with_scale(vec3(K, K * u.max(0.01), K))
            }
            Part::Candle(k) => Transform::from_translation(CANDLES[*k] + Vec3::Y * 0.10).with_scale(vec3(K, K * wax, K)),
            Part::Bird => {
                let pose = board.bird.and_then(|(k, from)| Some((at(board.cells.get(k)?), (t - from) / BIRD))).filter(|b| b.1 < 1.0);
                hide = pose.is_none();
                pose.map_or(Transform::default(), |(k, u)| flight(k, u))
            }
            Part::Wing(x) => {
                let flap = (t * 17.0).sin() * 0.75 + 0.15;
                Transform::from_xyz(x * 0.55, 0.45, 0.3).with_rotation(Quat::from_rotation_z(x * flap)).with_scale(vec3(*x, 1.0, 1.0))
            }
            Part::Angel => {
                let go = board.trip.map(|g| (g, (t - g.start) / TRIP)).filter(|g| g.1 < 1.0 && g.0.to < board.cells.len());
                hide = go.is_none();
                go.map_or(Transform::default(), |(g, u)| travel(g, at(&board.cells[g.to]), u))
            }
            Part::Shade => {
                // tra la lampada e il tavolo, fuori dall'inquadratura: ne arriva solo l'ombra, enorme
                let u = board.shadow.map_or(2.0, |s| (t - s) / 1.9);
                hide = !(0.0..1.0).contains(&u);
                let side = vec3(-9.0, 0.0, 15.0).normalize();
                Transform::from_translation(vec3(-15.0, 21.0, -9.0) * 0.74 + side * (u - 0.5) * 13.0 - Vec3::Y * (1.2 + 0.25 * (u * 25.0).sin().abs()))
                    .with_rotation(Quat::from_rotation_y(PI / 2.0 + 0.6) * Quat::from_rotation_x(-0.6))
                    .with_scale(Vec3::splat(1.15))
            }
        };
        if *to != new {
            *to = new;
        }
        let rest = Visibility::Inherited;
        seen.set_if_neq(if hide { Visibility::Hidden } else { rest });
    }
}

/// Dove stanno le candele, attorno alla mappa.
const CANDLES: [Vec3; 4] = [vec3(-13.6, 0.0, -7.2), vec3(-14.6, 0.0, 5.6), vec3(13.4, 0.0, -8.0), vec3(12.2, 0.0, 7.4)];
/// La colomba parte in basso a destra, dalla mano di chi gioca, gira attorno alla zona e ci si posa.
fn flight(to: Vec3, u: f32) -> Transform {
    let hand = vec3(6.0, 9.0, 17.0);
    let path = |u: f32| {
        let a = u * 9.5;
        let r = 3.6 * (1.0 - u).max(0.0) + 0.05;
        let ring = to + vec3(a.cos() * r, 0.7 + 5.5 * (1.0 - u).powf(1.3), a.sin() * r);
        let k = (u / 0.42).min(1.0);
        hand.lerp(ring, k * k * (3.0 - 2.0 * k))
    };
    // si posa a tre quarti, e lì resta
    let v = (u / 0.74).min(1.0);
    let (p, q) = (path(v), path((v + 0.02).min(1.0)));
    let d = if v < 1.0 { (q - p).normalize_or(Vec3::Z) } else { vec3(0.3, 0.0, 1.0).normalize() };
    let bank = if v < 1.0 { 0.45 } else { 0.0 };
    // sull'attenti e poi svanisce rimpicciolendo
    let size = 0.34 * ((1.0 - u) / 0.08).min(1.0);
    Transform::from_translation(p).with_rotation(Transform::default().looking_to(-d, Vec3::Y).rotation * Quat::from_rotation_z(bank)).with_scale(Vec3::splat(size))
}
/// L'angelo sul tavolo: cade e vince, cade e lo ributtano indietro, o salta la linea e torna.
fn travel(g: Trip, to: Vec3, u: f32) -> Transform {
    let ground = to + Vec3::Y * HALF * K;
    let face = |d: Vec3| Transform::default().looking_to(d.with_y(0.0).normalize_or(Vec3::NEG_Z), Vec3::Y).rotation;
    let size = K * 2.9;
    let (p, r) = match g.kind {
        Kindly::Win => {
            let h = if u < 0.24 { 17.0 * (1.0 - (u / 0.24).powi(2)) } else if u < 0.74 { 0.0 } else { 17.0 * ((u - 0.74) / 0.26).powi(2) };
            // appena a terra gira su se stesso con la lama
            let spin = ((u - 0.26) / 0.34).clamp(0.0, 1.0);
            let spin = TAU * 2.0 * (1.0 - (1.0 - spin).powi(2));
            (ground + Vec3::Y * h, Quat::from_rotation_y(PI + 0.5 + spin))
        }
        Kindly::Fail if u < 0.24 => (ground + Vec3::Y * 17.0 * (1.0 - (u / 0.24).powi(2)), Quat::from_rotation_y(PI + 0.5)),
        Kindly::Fail if u < 0.42 => (ground + Vec3::X * ((u * 90.0).sin() * 0.06), Quat::from_rotation_y(PI + 0.5)),
        Kindly::Fail => {
            // via dal tavolo, ruzzolando
            let v = (u - 0.42) / 0.58;
            (ground + vec3(-13.0 * v, 9.0 * v * (1.15 - v), 9.0 * v), Quat::from_euler(EulerRot::YXZ, PI + v * 5.0, v * 13.0, v * 4.0))
        }
        Kindly::Raid => {
            let start = g.from + Vec3::Y * HALF * K;
            let arc = |v: f32| start.lerp(ground, v) + Vec3::Y * 5.5 * 4.0 * v * (1.0 - v) * 0.8;
            let d = ground - start;
            if u < 0.42 {
                let v = u / 0.42;
                (arc(v), face(d) * Quat::from_rotation_x(-0.5 + 0.9 * v))
            } else if u < 0.56 {
                (ground, face(d) * Quat::from_rotation_y((u - 0.42) / 0.14 * TAU))
            } else {
                let v = 1.0 - (u - 0.56) / 0.44;
                (arc(v), face(-d) * Quat::from_rotation_x(-0.4))
            }
        }
    };
    Transform::from_translation(p).with_rotation(r).with_scale(Vec3::splat(size))
}

fn fire(b: &Board, c: Cue, cloud: &mut Cloud, view: &mut View, look: &mut Look) {
    let mid = |k: usize| SPOT + at(&b.cells[k]) + Vec3::Y * HALF * K;
    let side = SIDE * K;
    match c {
        Cue::Say(s, k, v) => view.pending.push(Ev::Sound(s, look.eye().lerp(mid(k), 0.25), v)),
        Cue::Shake(v) => look.shake(v),
        Cue::Dust(k, v) => {
            let land = b.cells[k].land;
            let tone = if b.cells[k].ours { [0xb8a070, 0xa9a49a, 0x8d7a58, 0x7a4038][land as usize] } else { 0x7a4038 };
            for n in 0..(26.0 * v) as u32 {
                let a = (n as f32 + cloud.r()) / (26.0 * v) * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                let (out, up) = (2.0 + 2.6 * cloud.r(), 0.4 + 0.8 * cloud.r());
                let (size, life) = (0.7 + 0.8 * cloud.r(), 0.55 + 0.5 * cloud.r());
                cloud.smoke(mid(k) + d * side * 0.80 - Vec3::Y * 0.2, d * out * v + Vec3::Y * up, size, life, rgb(tone, 0.9).truncate().extend(0.75));
            }
        }
        Cue::Gore(k, v) => {
            let red = rgb(0xa01410, 1.0);
            for _ in 0..(7.0 * v) as u32 {
                let q = cloud.s() * side * 0.62;
                let p = mid(k) + q.with_y(0.25);
                let d = (q.with_y(0.0) * 0.35 + Vec3::Y * 1.4).normalize();
                cloud.blood(p, d, 16, 5.5, red);
                cloud.smoke(p, d * 1.5, 0.9, 0.5, rgb(0x6a0d0c, 1.0).truncate().extend(0.8));
            }
        }
        Cue::Ooze(k) => {
            for n in 0..30 {
                let a = n as f32 / 30.0 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                let p = mid(k) + d * side * 0.86;
                let size = 0.45 + 0.35 * cloud.r();
                cloud.stamp(Kind::Splat, p, Vec3::Y, size, 1.0, rgb(0x8c100d, 1.0));
                cloud.blood(p, (Vec3::Y * 1.2 - d).normalize(), 5, 3.4, rgb(0xa01410, 1.0));
            }
        }
        Cue::Gold(k) => {
            let p = mid(k);
            let gold = rgb(0xffb638, 5.0);
            cloud.ring(p + Vec3::Y * 0.12, Vec3::Y, side * 1.5, 0.75, gold);
            cloud.flare(p + vec3(1.2, 1.9, 1.2), 1.5, 0.35, gold);
            cloud.embers(p + Vec3::Y * 0.3, side * 0.8, 46, 2.4, rgb(0xffc860, 7.0));
            let m = Cloud::plain(Kind::Beam, p + Vec3::Y * 5.0, Vec3::Y * 10.0, (1.6, 0.3), 0.55, rgb(0xffb638, 1.6));
            cloud.add(Mote { lay: Lay::Along(-1.0), heat: 7.0, ..m });
        }
        Cue::Plume(k) => {
            for _ in 0..16 {
                let d = cloud.any();
                let (size, life) = (0.16 + 0.14 * cloud.r(), 0.8 + 0.6 * cloud.r());
                cloud.smoke(mid(k) + Vec3::Y * 0.7 + d * 0.3, d * 1.5 + Vec3::Y * 0.6, size, life, rgb(0xf4efe2, 1.0).truncate().extend(0.95));
            }
            cloud.ring(mid(k) + Vec3::Y * 0.12, Vec3::Y, side * 1.1, 0.8, rgb(0xbfe0ff, 3.0));
        }
        Cue::Smite(k) => {
            let p = mid(k) + Vec3::Y * 0.15;
            cloud.star(p + Vec3::Y * 0.5, 2.6, 0.14, rgb(0xfff0c0, 9.0));
            cloud.ring(p, Vec3::Y, side * 1.25, 0.40, rgb(0xffd070, 5.0));
            cloud.sparks(p, Vec3::Y, 40, 7.0, 5.0, rgb(0xffc060, 8.0));
            for n in 0..12 {
                let a = n as f32 / 12.0 * TAU;
                let d = vec3(a.cos(), 0.12, a.sin());
                cloud.smoke(p + d * 0.5, d * 4.5, 0.9, 0.5, rgb(0x8a5a48, 1.0).truncate().extend(0.8));
            }
        }
        Cue::Surge(v) => {
            let c: Vec<usize> = (0..b.cells.len()).filter(|k| b.cells[*k].col == 4).collect();
            let p = c.iter().map(|k| mid(*k)).sum::<Vec3>() / c.len().max(1) as f32 + Vec3::Y * 1.6;
            cloud.star(p, 5.0 * v, 0.20, rgb(0xff4020, 7.0));
            cloud.ring(p - Vec3::Y * 1.4, Vec3::Y, 9.0 * v, 0.8, rgb(0xff2010, 4.0));
            for _ in 0..(18.0 * v) as u32 {
                let d = cloud.any();
                cloud.blood(p + d * 0.6, (d + Vec3::Y * 0.8).normalize(), 14, 8.0, rgb(0xb01410, 1.4));
                cloud.smoke(p + d, d * 3.0 + Vec3::Y, 1.6, 0.8, rgb(0x5a0a0a, 1.0).truncate().extend(0.85));
            }
        }
        Cue::Blast(k) => {
            let p = mid(k) + vec3(WORK.x, 4.0, WORK.z) * K;
            cloud.star(p, 3.4, 0.16, rgb(0xffe2a0, 9.0));
            cloud.ring(p, Vec3::Y, 4.6, 0.45, rgb(0xff8a30, 4.0));
            for n in 0..18 {
                let d = cloud.any();
                let v = d * 3.6 + Vec3::Y * 1.6;
                cloud.fire(p + d * 0.4, v, 1.3, 0.45, rgb(0xff9a3c, 4.0));
                if n % 3 == 0 {
                    cloud.smoke(p + d * 0.9 + Vec3::Y * 0.6, v * 0.5 + Vec3::Y * 1.6, 1.5, 0.9, rgb(0x8a6656, 1.0).truncate().extend(0.7));
                }
            }
            cloud.sparks(p, Vec3::Y, 60, 9.0, 6.0, rgb(0xffb040, 9.0));
        }
    }
}

/// Le materie di una zona, per il colore della sua scheda.
pub fn tone(l: Land) -> Color {
    [Color::srgb(0.80, 0.62, 0.22), Color::srgb(0.72, 0.42, 0.30), Color::srgb(0.28, 0.42, 0.24), Color::srgb(0.62, 0.10, 0.10)][l as usize]
}

/// `--prova tavolo`: il tavolo da solo. Si apre, poi una zona presa, una struttura che cresce, una zona persa, una struttura
/// distrutta. `--seme n` cambia l'operazione.
pub fn rehearse(script: Option<Res<super::prova::Script>>, mut board: ResMut<Board>) {
    let Some(f) = script.filter(|_| super::prova::scene().as_deref() == Some("tavolo")).map(|s| s.now()) else { return };
    let seed = super::prova::zone().seed;
    if board.cells.is_empty() {
        board.lay(&War::new(1, seed, None));
    }
    let pick = |b: &Board, f: &dyn Fn(&Cell) -> bool, n: usize| (0..b.cells.len()).filter(|k| f(&b.cells[*k])).nth(n);
    match f {
        30 => {
            board.open = true;
        }
        75 => board.deal(),
        240 => {
            let b = &mut *board;
            let take = pick(b, &|c| !c.ours && c.col == 1, 0).unwrap();
            let grow = pick(b, &|c| !c.ours && c.work.is_none() && c.col == 2, 1).unwrap();
            let raze = pick(b, &|c| c.work.is_some(), 0).unwrap();
            let w = b.cells[raze].work.unwrap();
            let home = pick(b, &|c| c.ours, 0).unwrap();
            let offer = |cell, mission| Offer { cell, mission };
            let half = super::prova::part();
            match half {
                0 => b.tell([Beat::Played { offer: offer(take, Mission::Breakthrough), won: true }, Beat::Taken(take), Beat::Raised(grow, Work::Gullet), Beat::Lost(take)]),
                1 => {
                    b.send_eye(grow);
                    b.tell([Beat::Eye, Beat::Played { offer: offer(raze, Mission::Raid), won: true }, Beat::Razed(raze, w), Beat::Dug(home), Beat::Held(home)]);
                }
                2 => {
                    b.burn(grow);
                    b.tell([Beat::Eye, Beat::Played { offer: offer(take, Mission::Breakthrough), won: false }, Beat::Mustered(vec![take, grow]), Beat::Broken(Move::Push, grow), Beat::Scattered(vec![take, grow]), Beat::Rested]);
                }
                _ => b.tell([Beat::Cornered, Beat::Reckoning, Beat::Opened(crate::sim::war::Finale::Mother), Beat::Won(2)]),
            }
        }
        _ => {}
    }
}
