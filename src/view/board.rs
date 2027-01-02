//! Il tavolo di guerra: mette in scena l'operazione (`sim/war.rs`) sulla terra di `plat.rs`, con le miniature di `realm.rs`.
//! La carne avanza e si ritira sul terreno, i boschi cadono e ricrescono, i demoni si spostano a balzi, e ogni `Beat` ha la sua
//! scena.
//!
//! La mappa sta nel pavimento della cattedrale, sotto un vetro: ci si cammina sopra, e da una certa quota la si guarda
//! tutta. Le misure qui dentro sono quelle del vecchio tavolo; `SCALE` le porta alla grandezza della vasca.
use super::burst::{Cloud, Kind, Lay, Mote, rgb};
use super::flow::Flow;
use super::plat::{self, ARROWS, Ground, Plat, Relief, Sod, Spot, Turf, When, ZONES};
use super::realm::{self, DEMONS, Piece};
use super::skin::Beam;
use super::style::Style;
use super::{Cam, Look, Mats, View, style};
use crate::sim::depot;
use crate::sim::voxel::hash3;
use crate::sim::war::{Beat, Cell, Land, Mission, Move, Offer, War, Work};
use crate::sim::{Ev, Snd};
use bevy::camera::visibility::NoFrustumCulling;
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
/// Dove sta la mappa: sotto la cupola, abbastanza giù perché i boschi non buchino il vetro.
const SPOT: Vec3 = vec3(depot::DOME.0.x, -1.42, depot::DOME.0.z);
/// Quanto è grande rispetto alle misure di questo file.
const SCALE: f32 = 0.622;
/// Dalle misure di questo file al mondo.
fn out(p: Vec3) -> Vec3 {
    SPOT + p * SCALE
}
/// Quanto sono più grandi del vero le figurine dei demoni.
const PAWN: f32 = 2.3;
/// I posti delle figurine attorno al luogo, in metri veri: prima quelli davanti.
const SLOTS: [Vec2; 7] = [vec2(-4.0, 9.5), vec2(1.5, 11.0), vec2(-9.0, 5.5), vec2(6.0, 9.5), vec2(-11.0, 0.0), vec2(1.0, 14.0), vec2(-7.5, 11.0)];
/// Quante per ogni grado di affollamento.
const CROWDS: [usize; 4] = [0, 2, 4, 7];
/// Dove cresce la struttura.
const WORK: Vec2 = vec2(10.5, 1.5);
/// Quanto è larga una contrada, a spanne, in unità del tavolo.
const WIDE: f32 = 15.0 * K;
/// Quanto ci mette la carne a prendersi una contrada, o a lasciarla.
const TIDE: f32 = 1.7;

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
/// Dove è arrivata la carne in una contrada: si allarga, o si ritira, a partire da un punto.
#[derive(Clone, Copy, Debug)]
struct Tide {
    from: Vec2,
    was: f32,
    to: f32,
    far: Tw,
}
impl Tide {
    fn at(v: f32) -> Tide {
        Tide { from: Vec2::ZERO, was: v, to: v, far: Tw::at(900.0) }
    }
    /// La stessa riga sta in `plat.wesl`.
    fn now(&self, p: Vec2, t: f32) -> f32 {
        let gone = ((self.far.now(t) - p.distance(self.from)) / 7.0).clamp(0.0, 1.0);
        self.was + (self.to - self.was) * gone
    }
    fn go(&mut self, to: f32, from: Vec2, start: f32, len: f32) {
        *self = Tide { from, was: self.to, to, far: Tw { a: 0.0, b: 62.0, from: start, len, ease: Ease::Soft } };
    }
}
#[derive(Clone, Debug)]
struct Tile {
    tide: Tide,
    shake: Bump,
    /// Quanto sono cresciuti la struttura, lo stendardo, le trincee.
    work: Tw,
    flag: Tw,
    dig: Tw,
    /// Quanto dormono i demoni che ci stanno sopra.
    sleep: Tw,
    /// Il lampo del bordo: colore e forza.
    rim: (Vec3, Tw),
    /// La luce che le dà il foglio, inseguita piano: colore, forza, riempimento, righe.
    glow: (Vec3, f32, f32, f32),
    pawns: [Pawn; SLOTS.len()],
}
impl Tile {
    fn new(c: &Cell) -> Tile {
        let n = CROWDS[c.crowd as usize];
        let s = |on: bool| Tw::at(on as u8 as f32);
        Tile {
            tide: Tide::at(!c.ours as u8 as f32),
            shake: Bump::default(),
            work: s(c.work.is_some()),
            flag: s(c.ours && c.col > 0),
            dig: s(c.dug),
            sleep: Tw::at(0.0),
            rim: (Vec3::ONE, Tw::at(0.0)),
            glow: default(),
            pawns: std::array::from_fn(|k| Pawn { size: s(k < n && !c.heart()), from: Vec2::ZERO, walk: Tw::at(1.0), rush: default() }),
        }
    }
    fn ends(&mut self, t: f32) {
        let all = [&mut self.tide.far, &mut self.work, &mut self.flag, &mut self.rim.1, &mut self.dig, &mut self.sleep];
        all.into_iter().for_each(|w| w.end(t));
        for p in &mut self.pawns {
            p.size.end(t);
            p.walk.end(t);
            p.rush.1 = default();
        }
        self.shake = default();
    }
}
/// Una freccia sulla mappa: da una contrada a un'altra, nostra o loro.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Aim {
    pub from: usize,
    pub to: usize,
    pub ours: bool,
}
/// Come il foglio accende una contrada.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub zone: usize,
    pub hue: Vec3,
    pub power: f32,
    pub fill: f32,
    pub hatch: bool,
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

/// La terra già fatta: tornando al deposito si rimette giù com'era.
struct Laid {
    seed: u32,
    mesh: Handle<Mesh>,
    turf: Handle<Turf>,
    things: Vec<plat::Thing>,
}
#[derive(Resource, Default)]
pub struct Board {
    /// Sul tavolo grande, e sul modellino.
    meshes: HashMap<Piece, [Handle<Mesh>; 2]>,
    /// Le miniature sono quelle del tavolo grande.
    fine: bool,
    job: Option<Mutex<Receiver<(HashMap<Piece, realm::Pair>, Ground, u32)>>>,
    land: Option<Laid>,
    /// La nebbia si aprirà quando la terra nuova è pronta.
    wait: bool,
    /// La terra di questa operazione, le sue quote e la sua materia.
    plat: Option<Plat>,
    relief: Option<Relief>,
    /// La nebbia che si apre: fin dove è arrivata, in metri da sinistra.
    veil: Option<Tw>,
    /// Quanto è notte: perdere tempo la fa scendere.
    dusk: Option<Tw>,
    /// Le frecce che vuole il foglio, quelle del racconto, e quanto sono cresciute quelle che si vedono.
    pub aims: Vec<Aim>,
    story: Vec<(Aim, f32)>,
    grown: Vec<(Aim, f32)>,
    /// Fino a quando le cose sulla terra si muovono.
    stir: f32,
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
    /// Sopra c'è stesa la pianta di una zona: le miniature la bucherebbero.
    pub covered: bool,
    dive: f32,
    /// Quale zona si guarda più da vicino.
    focus: Option<usize>,
    eye: Vec3,
    near: f32,
    beat_of_heart: Tw,
    /// Quanto è aperto il Cuore, e quanta luce resta sul tavolo.
    heart: Tw,
    light: Option<Tw>,
    trip: Option<Trip>,
    /// La colomba: su quale zona va, e da quando vola.
    bird: Option<(usize, f32)>,
    /// L'ombra che attraversa il tavolo.
    shadow: Option<f32>,
    /// Le zone accese dal foglio, e quella che si sta guardando.
    pub marks: Vec<Mark>,
    pub gaze: Option<usize>,
    /// Dove si alza una colonna di luce per chi cammina: contrada, colore, forza.
    pub posts: Vec<(usize, Vec3, f32)>,
    /// Il foglio copre la parte destra dello schermo: la mappa si sposta.
    pub tray: bool,
    low: f32,
    /// Un fatto è appena cominciato.
    news: bool,
}

/// Un pezzo del tavolo, con quello che serve per muoverlo.
#[derive(Component)]
pub enum Part {
    Root,
    /// Un pezzo di paesaggio: che posto è, quando si vede, e com'è da fermo.
    Thing { spot: Spot, at: Vec2, when: When, rest: Transform, late: f32 },
    Work { tile: usize, what: Work },
    Flag(usize),
    Pawn { tile: usize, slot: usize },
    Heart,
    Trench(usize),
    Bird,
    /// Un'ala della colomba: -1 o 1.
    Wing(f32),
    Angel,
    /// La sagoma che passa davanti alla lampada: si vede solo la sua ombra.
    Shade,
}
#[derive(Component)]
pub struct Only;
/// Una colonna di luce sopra una missione, per chi cammina sulla mappa: quale, e quanto è accesa.
#[derive(Component)]
pub struct Pillar(usize, f32);

fn rnd(k: u32, s: u32) -> f32 {
    hash3(IVec3::new(k as i32, 8, 3), s)
}
/// Quanta carne c'è in un punto, 0..1: come `flesh` in `plat.wesl`, senza le sfrangiature.
fn foul(tiles: &[Tile], s: &Spot, p: Vec2, t: f32) -> f32 {
    let of = |k: usize| tiles.get(k).map_or(0.0, |i| i.tide.now(p, t));
    let (a, b) = (of(s.zone), of(s.next));
    let f = a + (b - a) * (0.5 - s.edge / 9.0).clamp(0.0, 0.5);
    let f = f * (1.0 + (s.rim + 4.0) / 16.0).clamp(0.0, 1.0);
    let east = ((p.x - 84.0) / 24.0).clamp(0.0, 1.0);
    f.max(east * east * (3.0 - 2.0 * east) * of(ZONES - 1).max(of(ZONES - 2)))
}

const FOV: f32 = 0.72;

impl Board {
    /// Mostra questa operazione così com'è, senza raccontare niente.
    pub fn lay(&mut self, war: &War) {
        // l'aspetto viene dai nomi delle zone: sempre lo stesso per la stessa operazione
        let seed = war.cells.iter().fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c.name().len() as u32 + c.name().as_bytes()[0] as u32)) >> 3;
        let same = self.cells.len() == war.cells.len() && self.seed == seed && self.cells.iter().zip(&war.cells).all(|(a, b)| a.name() == b.name());
        self.cells = war.cells.clone();
        self.tiles = self.cells.iter().map(Tile::new).collect();
        if !same || self.plat.is_none() {
            self.plat = Some(Plat::new(&self.cells, seed));
            self.relief = None;
        }
        (self.seed, self.beat) = (seed, None);
        (self.light, self.veil, self.dusk, self.trip, self.bird, self.shadow) = (None, None, None, None, None, None);
        if war.ambush.is_some() {
            self.dusk = Some(Tw::at(DUSK));
        }
        self.story.clear();
        self.stir = self.clock + 0.5;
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
    /// Un punto della terra, in unità del tavolo.
    fn on(&self, p: Vec2) -> Vec3 {
        vec3(p.x, self.relief.as_ref().map_or(1.5, |r| r.at(p)).max(-0.55), p.y) * K
    }
    fn site(&self, k: usize) -> Vec2 {
        self.plat.as_ref().and_then(|p| p.sites.get(k).copied()).unwrap_or(Vec2::ZERO)
    }
    fn at(&self, k: usize) -> Vec3 {
        self.on(self.site(k))
    }
    /// Il luogo della contrada, nel mondo.
    pub fn point(&self, k: usize) -> Vec3 {
        out(self.at(k))
    }
    /// La contrada sotto i piedi di chi cammina sul vetro.
    pub fn foot(&self, p: Vec3) -> Option<usize> {
        let q = (vec2(p.x, p.z) - vec2(SPOT.x, SPOT.z)) / (SCALE * K);
        if q.abs().cmpgt(plat::HALF).any() {
            return None;
        }
        self.plat.as_ref().map(|l| l.zone(q).zone).filter(|k| *k < self.cells.len())
    }
    /// La contrada sotto il mouse: `at` va da -1 a 1 in mezzi schermi d'altezza, col mezzo nell'origine e y in su.
    pub fn under(&self, at: Vec2) -> Option<usize> {
        if self.dive < 1.0 {
            return None;
        }
        let pose = self.pose();
        let tan = (FOV * 0.5).tan();
        let ray = pose.rotation * vec3(at.x * tan, at.y * tan, -1.0);
        let from = (pose.translation - SPOT) / SCALE;
        // si scende fino alla quota di quel punto, che cambia un poco a ogni passo
        let mut high = 2.0 * K;
        let mut p = Vec2::ZERO;
        for _ in 0..4 {
            let q = from + ray * ((high - from.y) / ray.y);
            p = vec2(q.x, q.z) / K;
            high = self.on(p.clamp(-plat::HALF, plat::HALF)).y;
        }
        let s = self.plat.as_ref()?.zone(p);
        (s.rim > 0.0 && ray.y < 0.0).then_some(s.zone)
    }
    /// Da dove si attacca `k`: la contrada più vicina di chi non la tiene.
    pub fn gate(&self, k: usize, ours: bool) -> Option<usize> {
        let to = self.cells.get(k)?.at();
        let d = |j: &usize| self.cells[*j].at().distance(to);
        (0..self.cells.len()).filter(|j| *j != k && self.cells[*j].ours == ours).min_by(|a, b| d(a).total_cmp(&d(b)))
    }
    /// Dove sta il Cuore: a cavallo delle ultime due contrade.
    fn heart_at(&self) -> Vec3 {
        self.on((self.site(ZONES - 1) + self.site(ZONES - 2)) * 0.5) - Vec3::Y * 0.1
    }
    fn tell_arrow(&mut self, k: usize, ours: bool, from: f32) {
        if let Some(j) = self.gate(k, ours) {
            self.story.push((Aim { from: j, to: k, ours }, from));
        }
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
        // il sole scende: quando torna un po' di luce loro si sono già mossi
        self.dusk = Some(Tw { a: 0.0, b: 1.0, from: t, len: 1.5, ease: Ease::Soft });
        self.shadow = Some(t + 0.5);
        let i = &mut self.tiles[k];
        i.rim.0 = vec3(1.0, 0.25, 0.06);
        i.rim.1 = Tw { a: 1.3, b: 0.0, from: t + 2.1, len: 1.6, ease: Ease::Soft };
        self.cues.extend([(t, Cue::Say(Snd::Flame, k, 1.0)), (t + 0.9, Cue::Say(Snd::Groan, k, 0.8)), (t + 2.1, Cue::Say(Snd::Grunt, k, 0.7))]);
    }
    /// Un'altra battaglia sulla stessa terra: la carne arretra o avanza solo dove cambia padrone.
    pub fn morph(&mut self, war: &War) {
        let t = self.clock;
        for (k, c) in war.cells.iter().enumerate() {
            let from = t + 0.05 * c.at().distance(vec2(-3.0, 0.0));
            let was = std::mem::replace(&mut self.cells[k], c.clone());
            let n = if c.ours || c.heart() { 0 } else { CROWDS[c.crowd as usize] };
            self.people(k, n, from + if was.ours == c.ours { 0.0 } else { 0.45 });
            let site = self.site(k);
            let tile = &mut self.tiles[k];
            if was.ours != c.ours {
                tile.tide.go(!c.ours as u8 as f32, site, from, 1.0);
                tile.flag.go((c.ours && c.col > 0) as u8 as f32, from + 0.6, 0.2, Ease::Fall);
                self.cues.push((from + 0.1, Cue::Say(if c.ours { Snd::Whoosh } else { Snd::Flesh }, k, 0.5)));
            }
            let tile = &mut self.tiles[k];
            if was.work != c.work {
                tile.work = Tw { a: 0.0, b: c.work.is_some() as u8 as f32, from: from + 0.5, len: 0.8, ease: Ease::Spring };
            }
        }
        self.stir = t + 2.2;
    }
    /// Verso dove stanno i vicini demoni di `k`, e chi corre: ogni figurina dei vicini parte e torna.
    fn charge(&mut self, k: usize, t: f32, len: f32, deep: f32) {
        let mid = self.cells[k].at();
        for j in 0..self.cells.len() {
            let c = &self.cells[j];
            let d = (self.site(k) - self.site(j)) * K;
            if j == k || c.ours || c.heart() || mid.distance(c.at()) > 1.9 {
                continue;
            }
            for (s, p) in self.tiles[j].pawns.iter_mut().enumerate().filter(|p| p.1.size.b > 0.0) {
                p.rush = (d * deep * (0.85 + 0.3 * rnd((j * 9 + s) as u32, 6)), Bump { from: t + 0.05 * s as f32, len, high: 1.0 });
            }
        }
    }
    /// La contrada passa a noi a partire da `t`: la carne si ritira dal punto dove è caduto l'angelo e la terra torna.
    fn win(&mut self, k: usize, t: f32) {
        (self.cells[k].ours, self.cells[k].crowd, self.cells[k].work) = (true, 0, None);
        self.people(k, 0, t + 0.10);
        let (col, site) = (self.cells[k].col, self.site(k));
        let tile = &mut self.tiles[k];
        tile.shake = Bump { from: t, len: 0.55, high: 0.05 };
        tile.work.go(0.0, t + 0.15, 0.35, Ease::Fall);
        tile.tide.go(0.0, site, t + 0.35, TIDE);
        if col > 0 {
            tile.flag.go(1.0, t + 1.75, 0.20, Ease::Fall);
        }
        tile.rim = (vec3(1.0, 0.62, 0.16), Tw { a: 1.0, b: 0.0, from: t + 1.2, len: 1.6, ease: Ease::Soft });
        self.stir = self.stir.max(t + TIDE + 1.0);
        self.cues.extend([
            (t + 0.05, Cue::Gore(k, 0.8)),
            (t + 0.05, Cue::Say(Snd::Flesh, k, 0.9)),
            (t + 0.35, Cue::Smite(k)),
            (t + 0.45, Cue::Say(Snd::Whoosh, k, 0.8)),
            (t + 0.80, Cue::Dust(k, 0.8)),
            (t + 0.80, Cue::Say(Snd::Stone, k, 0.7)),
            (t + 1.95, Cue::Gold(k)),
            (t + 1.95, Cue::Say(Snd::Bell, k, 0.8)),
        ]);
    }
    /// La contrada se la mangia la carne, dal confine da cui arrivano.
    fn lose(&mut self, k: usize, t: f32) {
        let from = self.gate(k, false).map_or(vec2(140.0, 0.0), |j| self.site(j).lerp(self.site(k), 0.35));
        (self.cells[k].ours, self.cells[k].crowd, self.cells[k].dug) = (false, 3, false);
        let tile = &mut self.tiles[k];
        tile.shake = Bump { from: t + 0.3, len: 1.2, high: 0.08 };
        tile.flag.go(0.0, t + 0.80, 0.35, Ease::Fall);
        tile.dig.go(0.0, t + 0.60, 0.35, Ease::Fall);
        tile.tide.go(1.0, from, t + 0.10, TIDE + 0.4);
        tile.rim = (vec3(1.0, 0.05, 0.03), Tw { a: 1.0, b: 0.0, from: t + 0.4, len: 1.8, ease: Ease::Soft });
        self.stir = self.stir.max(t + TIDE + 1.4);
        self.people(k, CROWDS[3], t + 1.55);
        self.cues.extend([
            (t + 0.02, Cue::Ooze(k)),
            (t + 0.02, Cue::Say(Snd::Flesh, k, 1.0)),
            (t + 0.55, Cue::Dust(k, 1.0)),
            (t + 0.55, Cue::Say(Snd::Stone, k, 0.9)),
            (t + 1.35, Cue::Gore(k, 1.2)),
            (t + 1.35, Cue::Say(Snd::Flesh, k, 1.3)),
            (t + 1.35, Cue::Shake(0.4)),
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
            self.story.clear();
            self.stir = t + 0.3;
        }
    }
    /// La nebbia si apre dalla costa verso il Cuore, e al suo passaggio case e alberi si alzano in piedi.
    pub fn deal(&mut self) {
        if self.fresh {
            // la terra non è pronta: intanto è tutto nebbia
            (self.wait, self.veil) = (true, Some(Tw::at(-220.0)));
            return;
        }
        let t = self.clock + 0.15;
        let len = 2.4;
        self.veil = Some(Tw { a: -190.0, b: 210.0, from: t, len, ease: Ease::Soft });
        self.stir = t + len + 0.6;
        for k in 0..self.cells.len() {
            let from = t + len * (0.30 + 0.42 * (self.site(k).x + 95.0) / 190.0);
            let tile = &mut self.tiles[k];
            if tile.work.b > 0.0 {
                tile.work = Tw { a: 0.0, b: 1.0, from: from + 0.4, len: 0.9, ease: Ease::Spring };
            }
            if tile.flag.b > 0.0 {
                tile.flag = Tw { a: 0.0, b: 1.0, from: from + 0.5, len: 0.25, ease: Ease::Fall };
            }
            for (n, p) in tile.pawns.iter_mut().enumerate().filter(|p| p.1.size.b > 0.0) {
                p.size = Tw { a: 0.0, b: 1.0, from: from + 0.35 + 0.05 * n as f32, len: 0.35, ease: Ease::Over };
            }
            if k % 3 == 0 {
                self.cues.push((from, Cue::Say(if tile.tide.to > 0.5 { Snd::Flesh } else { Snd::Wood }, k, 0.5)));
            }
        }
        self.cues.push((t, Cue::Say(Snd::Whoosh, 0, 1.0)));
        self.beat_of_heart = Tw { a: 0.0, b: 1.0, from: t + 1.8, len: 0.9, ease: Ease::Spring };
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
        self.story.clear();
        match b {
            Beat::Taken(k) => {
                self.focus = Some(*k);
                self.tell_arrow(*k, true, t);
                self.win(*k, t);
                2.7
            }
            Beat::Lost(k) => {
                self.focus = Some(*k);
                // prima corrono contro la linea, poi la zona cede
                self.tell_arrow(*k, false, t);
                self.charge(*k, t, 1.0, 0.75);
                self.cues.extend([(t, Cue::Say(Snd::Roar, *k, 1.0)), (t + 0.45, Cue::Gore(*k, 0.7))]);
                self.lose(*k, t + 0.5);
                3.4
            }
            Beat::Held(k) => {
                let k = *k;
                self.focus = Some(k);
                self.cells[k].dug = false;
                self.tell_arrow(k, false, t);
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
                let near = |j: &usize| self.cells[*j].at().distance(self.cells[k].at());
                let base = (0..self.cells.len()).filter(|j| self.cells[*j].ours).min_by(|a, b| near(a).total_cmp(&near(b)));
                let base = base.map_or(vec3(-14.0, 0.0, 4.0), |j| self.at(j));
                let kind = if !won { Kindly::Fail } else if raid { Kindly::Raid } else { Kindly::Win };
                let from = if raid { base } else { self.at(k) + Vec3::Y * 17.0 };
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
                    let site = self.site(k);
                    if self.cells[k].ours {
                        self.tiles[k].tide.go(1.0, site + vec2(14.0, 0.0), at, TIDE);
                        self.stir = self.stir.max(at + TIDE + 0.5);
                    }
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
        let tilt = 0.93f32;
        let far = 37.5 - 17.0 * self.near;
        let sway = vec3((self.clock * 0.23).sin() * 0.25, (self.clock * 0.17).sin() * 0.15, 0.0);
        let to = vec3(6.6 * self.low, 0.2, 0.9) + self.eye;
        Transform::from_translation(out(to + vec3(0.0, tilt.sin(), tilt.cos()) * far + sway)).looking_at(out(to), Vec3::Y)
    }
    /// Le miniature che servono sempre, più quelle di questa terra.
    fn wanted(land: &Ground) -> Vec<Piece> {
        let mut out: Vec<Piece> = (0..DEMONS).map(Piece::Demon).collect();
        out.extend(Work::ALL.iter().map(|w| Piece::Work(*w)));
        out.extend([Piece::Banner, Piece::Heart, Piece::Trench, Piece::Eye, Piece::Wing, Piece::Angel]);
        out.extend(land.things.iter().map(|t| t.piece));
        out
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
    mut turfs: ResMut<Assets<Turf>>,
    mut images: ResMut<Assets<Image>>,
    mut beams: ResMut<Assets<Beam>>,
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
    let board = &mut *board;
    // la terra di questa operazione, se non c'è già
    if board.land.as_ref().is_none_or(|l| l.seed != board.seed) {
        if board.job.is_none() {
            let (tx, rx) = channel();
            let (cells, seed) = (board.cells.clone(), board.seed);
            let have: std::collections::HashSet<Piece> = board.meshes.keys().copied().collect();
            std::thread::spawn(move || {
                let land = plat::ground(&cells, seed);
                let mut seen = have;
                let mut want = Board::wanted(&land);
                want.retain(|p| seen.insert(*p));
                _ = tx.send((realm::carve(want), land, seed));
            });
            board.job = Some(Mutex::new(rx));
        }
        let rx = board.job.as_ref().unwrap().lock().unwrap();
        let got = if flow.block { rx.recv().ok() } else { rx.try_recv().ok() };
        drop(rx);
        let Some((made, mut land, seed)) = got else { return };
        board.job = None;
        for (p, m) in made {
            board.meshes.insert(p, m.map(|m| meshes.add(m)));
        }
        // intanto può essere cambiata l'operazione
        if seed != board.seed {
            return;
        }
        let sod = Sod { paint: images.add(land.color.take().unwrap()), who: images.add(land.who.take().unwrap()), ..default() };
        let turf = turfs.add(Turf { base: StandardMaterial::default(), extension: sod });
        board.land = Some(Laid { seed, mesh: meshes.add(land.mesh.take().unwrap()), turf, things: land.things });
        (board.plat, board.relief) = (Some(land.plat), Some(land.relief));
    }
    board.fresh = false;
    board.stir = board.clock + 1.0;
    old.iter().for_each(|e| cmd.entity(e).despawn());
    let skin = MeshMaterial3d(mats.0.clone());
    let root = cmd.spawn((Only, Part::Root, Transform::default(), Visibility::Hidden)).id();
    let spawn = |cmd: &mut Commands, up: Entity, part: Part, piece: Piece| {
        let Some(m) = board.meshes.get(&piece) else { return };
        let foe = matches!(piece, Piece::Demon(_)) as u32;
        cmd.spawn((Only, part, Mesh3d(m[1].clone()), Sizes(m.clone()), skin.clone(), MeshTag::new(foe), Transform::default(), Visibility::Inherited, ChildOf(up)));
    };
    board.fine = false;
    let Some(land) = &board.land else { return };
    cmd.spawn((Only, style::Bare, Mesh3d(land.mesh.clone()), MeshMaterial3d(land.turf.clone()), NotShadowCaster, NoFrustumCulling, Transform::from_scale(Vec3::splat(K)), ChildOf(root)));
    let plat = board.plat.as_ref().unwrap();
    for (n, i) in land.things.iter().enumerate() {
        let turn = Quat::from_rotation_y(i.turn);
        let rest = Transform::from_translation(board.on(i.at) - Vec3::Y * 0.02).with_rotation(turn).with_scale(Vec3::splat(i.size * K));
        spawn(&mut cmd, root, Part::Thing { spot: plat.zone(i.at), at: i.at, when: i.when, rest, late: rnd(n as u32, 31) }, i.piece);
    }
    spawn(&mut cmd, root, Part::Heart, Piece::Heart);
    spawn(&mut cmd, root, Part::Angel, Piece::Angel);
    spawn(&mut cmd, root, Part::Shade, Piece::Demon(5));
    if let Some(m) = board.meshes.get(&Piece::Eye) {
        let bird = cmd.spawn((Only, Part::Bird, Mesh3d(m[0].clone()), skin.clone(), Transform::default(), Visibility::Hidden, ChildOf(root))).id();
        [-1.0, 1.0].into_iter().for_each(|x| spawn(&mut cmd, bird, Part::Wing(x), Piece::Wing));
    }
    for (k, c) in board.cells.iter().enumerate().filter(|c| !c.1.heart()) {
        for w in Work::ALL {
            spawn(&mut cmd, root, Part::Work { tile: k, what: *w }, Piece::Work(*w));
        }
        for slot in 0..SLOTS.len() {
            // il grosso sta con le folle piene
            let who = if slot == 4 { 5 } else { [0, 3, 1, 4, 0, 2, 3][slot] };
            spawn(&mut cmd, root, Part::Pawn { tile: k, slot }, Piece::Demon(who));
        }
        if c.col > 0 {
            spawn(&mut cmd, root, Part::Flag(k), Piece::Banner);
        }
        spawn(&mut cmd, root, Part::Trench(k), Piece::Trench);
    }
    // le luci del tavolo grande: un sole basso che fa ombra, il cielo di fronte, il rosso del Cuore
    let lamps = [(SUN, vec3(1.0, 0.86, 0.66), 1150.0e6, true), (vec3(16.0, 34.0, 26.0), vec3(0.50, 0.66, 1.0), 330.0e6, false)];
    for (from, c, power, shade) in lamps {
        let power = power * SCALE * SCALE;
        let light = SpotLight {
            color: Color::linear_rgb(c.x, c.y, c.z),
            intensity: power,
            range: 140.0 * SCALE,
            radius: 0.3,
            inner_angle: 0.60,
            outer_angle: 0.80,
            shadow_maps_enabled: shade,
            ..default()
        };
        cmd.spawn((Only, Lume { power, hue: c, sun: shade }, light, super::lit(), Transform::from_translation(out(from)).looking_at(SPOT, Vec3::X), Visibility::Hidden));
    }
    let hue = vec3(1.0, 0.10, 0.05);
    let red = PointLight { color: Color::linear_rgb(hue.x, hue.y, hue.z), intensity: 9.0e6 * SCALE * SCALE, range: 16.0 * SCALE, ..default() };
    let heart = board.heart_at();
    cmd.spawn((Only, Lume { power: red.intensity, hue, sun: false }, red, Transform::from_translation(out(heart + Vec3::Y * 4.0)), Visibility::Hidden));
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24).without_caps());
    for k in 0..3 {
        let glow = MeshMaterial3d(beams.add(Beam { color: Vec4::ZERO }));
        cmd.spawn((Only, Pillar(k, 0.0), Mesh3d(tube.clone()), glow, NotShadowCaster, Transform::default(), Visibility::Hidden));
    }
    if std::mem::take(&mut board.wait) {
        board.deal();
    }
}
/// Le due misure di una miniatura: per il tavolo grande e per il modellino.
#[derive(Component)]
pub struct Sizes([Handle<Mesh>; 2]);
/// Una luce del tavolo grande.
#[derive(Component)]
pub struct Lume {
    power: f32,
    hue: Vec3,
    sun: bool,
}
/// Da dove viene il sole sul tavolo.
const SUN: Vec3 = vec3(-21.0, 31.0, -13.0);
/// Quanto resta sera dopo aver perso tempo a spiare.
const DUSK: f32 = 0.55;

// ------------------------------------------------------------------------------ movimento

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run(
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    mut cloud: ResMut<Cloud>,
    mut turfs: ResMut<Assets<Turf>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility), Without<Lume>>,
    mut worn: Query<(&Sizes, &mut Mesh3d)>,
    mut lumes: Query<(&Lume, &mut Transform, &mut Visibility, Option<&mut SpotLight>, Option<&mut PointLight>)>,
) {
    let board = &mut *board;
    let dt = time.delta_secs().min(0.05);
    board.clock += dt;
    let t = board.clock;

    // ------------------------------------------------------------- il racconto
    if board.dive >= 1.0 && !board.fresh {
        if board.beat.as_ref().is_some_and(|b| t >= b.1 + b.2) {
            (board.beat, board.news) = (None, true);
            board.story.clear();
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
            cloud.lens = Some((SPOT, SCALE));
            fire(board, c, &mut cloud, &mut view, &mut look);
            cloud.lens = None;
        }
    }

    // ------------------------------------------------------------- la telecamera
    let seen = board.focus.map(|k| (k, 0.80)).or(board.gaze.map(|k| (k, 0.10)));
    let to = seen.map_or(Vec3::ZERO, |(k, w)| board.at(k).with_y(0.0) * w);
    let k = 1.0 - (-3.2 * dt).exp();
    board.eye += (to - board.eye) * k;
    let near = if board.focus.is_some() { 1.0 } else if board.gaze.is_some() { 0.06 } else { 0.0 };
    board.near += (near - board.near) * k;
    board.low += (board.tray as u8 as f32 - board.low) * k;
    let was = board.dive;
    board.dive = if board.open { (board.dive + dt / 0.85).min(1.0) } else { 0.0 };
    let big = board.dive >= 1.0;
    let pose = board.pose();
    if big {
        look.fixed = Some((pose, FOV));
    } else if board.dive > 0.0 {
        let there = pose;
        let u = board.dive * board.dive * (3.0 - 2.0 * board.dive);
        let c = look.cam;
        look.fixed = Some((Transform::from_translation(c.translation.lerp(there.translation, u)).with_rotation(c.rotation.slerp(there.rotation, u)), 1.25 + (FOV - 1.25) * u));
    } else if was > 0.0 {
        look.fixed = None;
    }
    // chi è già in fondo alla navata la vede da vicino
    let here = view.sim.fence.is_some() && view.sim.players[0].pos.z < depot::NAVE.0 + 3.0;
    let fine = board.dive > 0.0 || here;
    if fine != board.fine {
        board.fine = fine;
        worn.iter_mut().for_each(|(s, mut m)| m.0 = s.0[!fine as usize].clone());
    }
    // ------------------------------------------------------------- le luci
    let open = board.heart.now(t);
    let left = board.light.map_or(1.0, |l| l.now(t));
    let dusk = board.dusk.map_or(0.0, |l| l.now(t));
    if board.dusk.is_some_and(|d| d.b == 1.0 && t > d.from + d.len) {
        board.dusk = Some(Tw { a: 1.0, b: DUSK, from: t, len: 1.4, ease: Ease::Soft });
    }
    for (l, mut to, mut v, spot, point) in &mut lumes {
        v.set_if_neq(if view.sim.fence.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(mut s) = spot {
            s.intensity = l.power * left * if board.covered { 0.42 } else { 1.0 } * if l.sun { 1.0 - 0.72 * dusk } else { 1.0 - 0.35 * dusk };
            if l.sun {
                // scendendo il sole gira, si arrossa e allunga le ombre
                let c = l.hue.lerp(vec3(1.0, 0.36, 0.14), dusk);
                s.color = Color::linear_rgb(c.x, c.y, c.z);
                let from = SUN * vec3(1.0 + 0.30 * dusk, 1.0 - 0.45 * dusk, 1.0 - 1.5 * dusk);
                let new = Transform::from_translation(out(from)).looking_at(SPOT, Vec3::X);
                if *to != new {
                    *to = new;
                }
            }
        }
        if let Some(mut p) = point {
            // il rosso del Cuore cresce quando la luce cala
            p.intensity = l.power * (1.0 + 5.0 * open) * (0.7 + 0.5 * (t * 6.6).sin().max(0.0)) * (1.6 - 0.6 * left.min(1.0)) * (1.0 + 1.5 * dusk) * if board.covered { 0.0 } else { 1.0 };
            p.range = (16.0 + 12.0 * open) * SCALE;
        }
    }
    let beat = {
        // due colpi vicini e una pausa
        let u = (t * 1.05).fract();
        let one = |c: f32| (-((u - c) * 13.0).powi(2)).exp();
        one(0.15) + 0.6 * one(0.36)
    };

    // ------------------------------------------------------------- le frecce e le luci sulla terra
    let story: Vec<Aim> = board.story.iter().filter(|s| t >= s.1).map(|s| s.0).collect();
    let want = if board.beat.is_some() { story } else { board.aims.clone() };
    board.grown.retain(|g| want.contains(&g.0));
    for a in want.into_iter().take(ARROWS) {
        match board.grown.iter_mut().find(|g| g.0 == a) {
            Some(g) => g.1 = (g.1 + dt / 0.45).min(1.0),
            None => board.grown.push((a, 0.0)),
        }
    }
    let lay = board.veil.map_or(400.0, |v| v.now(t));
    let busy = board.beat.is_some();
    let k = 1.0 - (-11.0 * dt).exp();
    for (n, i) in board.tiles.iter_mut().enumerate() {
        let to = board.marks.iter().find(|m| m.zone == n).filter(|_| !busy).map_or((i.glow.0, 0.0, 0.0, i.glow.3), |m| (m.hue, m.power, m.fill, m.hatch as u8 as f32));
        let g = &mut i.glow;
        // appena accesa prende subito il suo colore, poi lo cambia piano
        g.0 = if g.1 < 0.02 { to.0 } else { g.0.lerp(to.0, k) };
        (g.1, g.2, g.3) = (g.1 + (to.1 - g.1) * k, g.2 + (to.2 - g.2) * k, to.3);
    }
    if let Some(l) = &board.land
        && let Some(mut m) = turfs.get_mut(&l.turf)
    {
        let sites: Vec<Vec2> = (0..board.tiles.len()).map(|k| board.site(k)).collect();
        let s = &mut m.extension.tides;
        for (k, i) in board.tiles.iter().enumerate().take(ZONES) {
            s.tide[k] = vec4(i.tide.from.x, i.tide.from.y, i.tide.far.now(t), 0.0);
            // prima della sua ora il lampo non c'è: se no copre ciò che succede sotto
            let flash = if t < i.rim.1.from { 0.0 } else { i.rim.1.now(t) };
            let (hue, power) = if flash > 0.01 { (i.rim.0, flash * 1.6) } else { (i.glow.0, i.glow.1) };
            s.tone[k] = vec4(i.tide.was, i.tide.to, i.glow.2.max(flash * 0.8), i.glow.3);
            s.glow[k] = hue.extend(power);
        }
        for k in 0..ARROWS {
            let Some((a, u)) = board.grown.get(k) else {
                s.dye[k] = Vec4::ZERO;
                continue;
            };
            let (from, to) = (sites[a.from], sites[a.to]);
            let d = (to - from).normalize_or(Vec2::X);
            let (from, to) = (from + d * 2.0, to - d * 5.0);
            s.path[k] = vec4(from.x, from.y, to.x, to.y);
            let c = if a.ours { vec3(1.0, 0.62, 0.14) } else { vec3(1.0, 0.07, 0.03) };
            s.dye[k] = c.extend(u * u * (3.0 - 2.0 * u));
        }
        s.size = vec4(plat::HALF.x, plat::HALF.y, lay, beat);
        s.dial = vec4(dusk, 1.0, open, 0.0);
    }

    // ------------------------------------------------------------- i pezzi
    let stir = t < board.stir || lay < 200.0;
    for (part, mut to, mut seen) in &mut parts {
        let mut hide = false;
        let new = match part {
            Part::Root => {
                hide = board.cells.is_empty() || board.land.is_none();
                Transform::from_translation(SPOT).with_scale(Vec3::splat(SCALE))
            }
            Part::Thing { spot, at, when, rest, late } => {
                let shake = board.tiles.get(spot.zone).map_or(0.0, |i| i.shake.fade(t));
                // sono tante: quando la terra è ferma non si toccano
                if !stir && shake <= 0.0 {
                    continue;
                }
                let f = foul(&board.tiles, spot, *at, t);
                let on = match when {
                    When::Always => 1.0,
                    When::Clean => (0.62 - f + 0.16 * late) / 0.30,
                    When::Foul => (f - 0.42 - 0.16 * late) / 0.30,
                };
                let on = on.min((lay - at.x - 14.0 * late) / 22.0).clamp(0.0, 1.0);
                hide = on <= 0.0;
                let mut r = *rest;
                // si alza di slancio, passa la misura e torna
                let v = on - 1.0;
                let e = 1.0 + 2.6 * v * v * v + 1.6 * v * v;
                r.scale *= vec3(0.5 + 0.5 * e, e.max(0.02), 0.5 + 0.5 * e);
                if *when == When::Clean && on < 1.0 {
                    // un albero cade di lato
                    r.rotation = Quat::from_rotation_z((1.0 - on) * (late - 0.5).signum() * 1.1) * r.rotation;
                }
                r.translation += vec3((t * 71.0 + late * 9.0).sin(), (t * 93.0 + late * 5.0).sin().abs(), (t * 83.0).cos()) * shake * 0.8;
                r
            }
            Part::Work { tile, what } => {
                let (Some(c), Some(i)) = (board.cells.get(*tile), board.tiles.get(*tile)) else { continue };
                let u = i.work.now(t);
                // mentre crolla la zona non ha già più niente: vale l'ultima che c'era
                hide = u <= 0.01 || c.work.is_some_and(|w| w != *what) || c.work.is_none() && i.work.b > 0.0;
                if hide {
                    seen.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let pulse = 1.0 + 0.030 * (t * 2.6 + *tile as f32).sin();
                let s = K * 0.88 * u.max(0.01);
                Transform::from_translation(board.on(board.site(*tile) + WORK) - Vec3::Y * 0.05).with_scale(vec3(s * pulse, s * (2.0 - pulse), s * pulse))
            }
            Part::Flag(k) => {
                let Some(i) = board.tiles.get(*k) else { continue };
                let u = i.flag.now(t);
                hide = u <= 0.0;
                // cade dall'alto e si pianta
                let high = if i.flag.b > 0.5 { (1.0 - u) * 6.0 } else { 0.0 };
                let fall = if i.flag.b > 0.5 { 0.0 } else { (1.0 - u) * 1.5 };
                Transform::from_translation(board.on(board.site(*k) + vec2(8.0, 6.0)) + Vec3::Y * high)
                    .with_rotation(Quat::from_rotation_z(-fall) * Quat::from_rotation_y(0.05 * (t * 1.3 + *k as f32).sin()))
                    .with_scale(Vec3::splat(K * 0.85))
            }
            Part::Pawn { tile, slot } => {
                let Some(i) = board.tiles.get(*tile) else { continue };
                let p = &i.pawns[*slot];
                let size = p.size.now(t);
                hide = size <= 0.01;
                if hide {
                    seen.set_if_neq(Visibility::Hidden);
                    continue;
                }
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
                let turn = PI + (rnd(n, 3) - 0.5) * 1.3 + (beat.floor() * 1.7).sin() * 0.22;
                let turn = if moving {
                    let back = rush > 0.0 && t > p.rush.1.from + p.rush.1.len * 0.5;
                    let d = if p.walk.b < 0.5 { p.from } else { p.rush.0 * if back { -1.0 } else { 1.0 } - p.from };
                    (-d.x).atan2(-d.y)
                } else {
                    turn
                };
                let ground = board.on(board.site(*tile) + SLOTS[*slot] + off / K);
                Transform::from_translation(ground + Vec3::Y * hop * 0.22)
                    .with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.16 * hop))
                    .with_scale(Vec3::splat(K * PAWN * size) * vec3(1.0 + 0.08 * sleep, low * (1.0 + 0.10 * hop), 1.0 + 0.08 * sleep))
            }
            Part::Heart => {
                hide = !board.cells.iter().any(|c| c.heart() && !c.ours);
                let u = board.beat_of_heart.now(t).max(0.02) * ((lay - 60.0) / 20.0).clamp(0.02, 1.0);
                let s = K * 1.35 * u * (1.0 + 0.32 * open);
                Transform::from_translation(board.heart_at() + Vec3::Y * 0.5 * open).with_scale(vec3(s * (1.0 + 0.055 * beat), s * (1.0 + 0.03 * beat), s * (1.0 + 0.055 * beat)))
            }
            Part::Trench(k) => {
                let Some(i) = board.tiles.get(*k) else { continue };
                let u = i.dig.now(t);
                hide = u <= 0.01;
                let s = K * 0.72;
                Transform::from_translation(board.at(*k) - Vec3::Y * 0.25 * (1.0 - u.min(1.0))).with_scale(vec3(s, s * 1.2 * u.max(0.01), s))
            }
            Part::Bird => {
                let pose = board.bird.map(|(k, from)| (board.at(k), (t - from) / BIRD)).filter(|b| b.1 < 1.0);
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
                go.map_or(Transform::default(), |(g, u)| travel(g, board.at(g.to), u))
            }
            Part::Shade => {
                // tra la lampada e il tavolo, fuori dall'inquadratura: ne arriva solo l'ombra, enorme
                let u = board.shadow.map_or(2.0, |s| (t - s) / 1.9);
                hide = !(0.0..1.0).contains(&u);
                let side = vec3(-9.0, 0.0, 15.0).normalize();
                Transform::from_translation(SUN * vec3(1.2, 0.7, 0.2) * 0.62 + side * (u - 0.5) * 16.0 - Vec3::Y * (1.2 + 0.25 * (u * 25.0).sin().abs()))
                    .with_rotation(Quat::from_rotation_y(PI / 2.0 + 0.6) * Quat::from_rotation_x(-0.6))
                    .with_scale(Vec3::splat(1.6))
            }
        };
        hide |= board.covered;
        if *to != new {
            *to = new;
        }
        seen.set_if_neq(if hide { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Le colonne di luce delle missioni: si alzano dal vetro dove c'è da fare, e quella sotto i piedi si allarga.
pub fn pillars(time: Res<Time>, board: Res<Board>, mut beams: ResMut<Assets<Beam>>, mut all: Query<(&mut Pillar, &MeshMaterial3d<Beam>, &mut Transform, &mut Visibility)>) {
    let k = 1.0 - (-6.0 * time.delta_secs()).exp();
    for (mut p, m, mut t, mut v) in &mut all {
        let post = board.posts.get(p.0).copied();
        p.1 += (post.map_or(0.0, |p| p.2) - p.1) * k;
        v.set_if_neq(if p.1 > 0.02 { Visibility::Visible } else { Visibility::Hidden });
        let Some((zone, hue, _)) = post else { continue };
        let beat = 0.9 + 0.1 * (time.elapsed_secs() * 2.2 + p.0 as f32).sin();
        let (high, wide) = (7.0, 0.16 + 0.34 * p.1 * p.1);
        let at = board.point(zone);
        *t = Transform::from_translation(at + Vec3::Y * high * 0.5).with_scale(vec3(wide, high, wide));
        if let Some(mut b) = beams.get_mut(&m.0) {
            b.color = (hue * 0.55 * p.1 * beat).extend(0.0);
        }
    }
}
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
    let ground = to;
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
            let start = g.from;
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
    // sono misure del tavolo: `Cloud::lens` le porta nella vasca
    let mid = |k: usize| b.at(k) + Vec3::Y * 0.1;
    let side = WIDE;
    match c {
        Cue::Say(s, k, v) => view.pending.push(Ev::Sound(s, look.eye().lerp(b.point(k), 0.25), v)),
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
            let p = mid(k) + vec3(WORK.x, 4.0, WORK.y) * K;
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
    if board.cells.is_empty() {
        board.lay(&War::new(1, super::prova::zone().seed, None));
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
