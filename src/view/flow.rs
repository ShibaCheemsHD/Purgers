//! Il giro del gioco: menu, deposito, caduta, turno, rapporto. E cosa fa ogni voce dei fogli che si aprono sopra, che
//! disegna `sheet.rs`.
use super::load::{Baked, Job, News, Order};
use super::opts::{self, Do, Opts};
use super::sheet::{Row, Track, pick};
use super::{Look, View, prova};
use crate::sim::deck::{self, Wonder};
use crate::sim::depot::{self, Stop};
use crate::sim::miracle::{Element, Piece};
use crate::sim::nest::Kind;
use crate::sim::shift::{End, Phase, SPARES, Zone};
use crate::sim::{Ev, Input, Mode, Snd, World as Sim};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::{CursorGrabMode, CursorOptions};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Menu,
    Depot,
    /// Dentro la botola, finché la zona non è pronta.
    Drop,
    Shift,
    Range,
    Over,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sheet {
    None,
    Main,
    Pause,
    Options,
    Keys,
    /// Una domanda prima di una cosa che non si può disfare.
    Sure(Ask),
    Report,
    /// Il banco dei miracoli, il tavolo con la zona, la rastrelliera.
    Altar,
    /// Tutti i miracoli insieme, e la pagina di `Flow::card`.
    Wonders,
    Wonder,
    Table,
    Rack,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Leave,
    Quit,
    Reset,
}
/// Cosa fa una voce di un foglio.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Play,
    Open(Sheet),
    Quit,
    Resume,
    Depot,
    Menu,
    Back,
    Yes(Ask),
    /// Una voce delle opzioni, e un tasto da cambiare.
    Turn(usize),
    Bind(usize),
    /// Al banco: quale posto si prepara, e cosa ci si mette.
    Slot(usize),
    Element(Element),
    Tie(bool),
    Piece(Piece),
    /// Apre la pagina di un miracolo; lo mette nel posto `k`.
    Card(Wonder),
    Mount(usize),
    /// Al tavolo: un'altra zona.
    Reroll,
}

/// Com'è andato il turno appena finito.
#[derive(Clone, Debug)]
pub struct Tally {
    pub end: End,
    pub pure: usize,
    /// La creatura è morta.
    pub won: bool,
    /// Ogni nido, e se è stato purificato.
    pub nests: Vec<(Kind, bool)>,
    pub flayed: usize,
    pub fleas: usize,
    pub hoard: usize,
    pub spent: u32,
    pub time: f32,
}

#[derive(Resource)]
pub struct Flow {
    pub stage: Stage,
    pub sheet: Sheet,
    /// Da che foglio si è arrivati alle opzioni.
    from: Sheet,
    /// Secondi da quando è cominciata questa fase.
    pub t: f32,
    pub zone: Zone,
    /// Secondi da quando la zona è stata scelta: si comincia a costruirla solo se resta quella.
    picked: f32,
    /// La botola porta al campo prova invece che alla zona.
    pub range: bool,
    /// Si arriva dal menu: la telecamera plana fino alle spalle.
    pub glide: bool,
    job: Option<Job>,
    baked: Option<Box<Baked>>,
    /// Velo bianco sopra tutto, 0..1, e fotogrammi in cui resta mentre la scheda video riceve la zona.
    pub white: f32,
    hold: u8,
    /// Le voci del foglio aperto, come le ha messe `sheet.rs`, e quella scelta.
    pub acts: Vec<Act>,
    pub pick: usize,
    /// Il foglio va ridisegnato.
    pub dirty: bool,
    /// Quale comando sta aspettando un tasto nuovo.
    pub bind: Option<usize>,
    /// La barra che si sta trascinando.
    drag: Option<usize>,
    /// Il posto che si prepara al banco: 0 e 1 gli elementi, poi le quattro cartucce.
    pub slot: usize,
    /// Il miracolo di cui si guarda la pagina.
    pub card: Wonder,
    /// Si è già usata una postazione del deposito.
    pub toured: bool,
    pub tally: Option<Tally>,
    /// Aspetta la costruzione invece di andare avanti: nelle prove automatiche il tempo non è quello vero.
    pub block: bool,
}

/// Quanto dura almeno la caduta.
const PLUNGE: f32 = 2.6;

fn next_seed(s: u32) -> u32 {
    s.wrapping_mul(1664525).wrapping_add(1013904223) >> 3
}

impl Flow {
    pub fn new(scripted: bool, range: bool) -> Flow {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs() as u32);
        Flow {
            stage: if range { Stage::Range } else { Stage::Menu },
            sheet: if range { Sheet::None } else { Sheet::Main },
            from: Sheet::Main,
            t: 0.0,
            zone: if scripted { super::prova::zone() } else { Zone::roll(next_seed(now)) },
            picked: 0.0,
            range: false,
            glide: false,
            job: None,
            baked: None,
            white: 0.0,
            hold: 0,
            acts: vec![],
            pick: 0,
            dirty: true,
            bind: None,
            drag: None,
            slot: 2,
            card: Wonder::Hand,
            toured: false,
            tally: None,
            block: scripted,
        }
    }
    /// Il mondo è fermo?
    pub fn halted(&self) -> bool {
        self.hold > 0
            || matches!(self.sheet, Sheet::Pause | Sheet::Options | Sheet::Keys | Sheet::Sure(_) | Sheet::Report)
                && self.stage != Stage::Menu
    }
    /// Si comanda l'angelo?
    pub fn live(&self) -> bool {
        self.sheet == Sheet::None && matches!(self.stage, Stage::Depot | Stage::Shift | Stage::Range)
    }
    pub fn go(&mut self, s: Stage) {
        (self.stage, self.t) = (s, 0.0);
    }
    pub fn open(&mut self, s: Sheet) {
        (self.sheet, self.pick, self.dirty) = (s, 0, true);
        (self.acts, self.bind, self.drag) = (vec![], None, None);
    }
    /// Torna all'elenco dei miracoli, su quello che si stava guardando.
    fn wonders(&mut self) {
        self.open(Sheet::Wonders);
        self.pick = self.card as usize;
    }
    pub fn choose(&mut self, seed: u32) {
        (self.job, self.baked, self.picked) = (None, None, 0.0);
        self.zone = Zone::roll(seed);
    }
    pub fn title(&self) -> String {
        format!("Zona {:04}", self.zone.seed % 10_000)
    }
    /// Che cielo ci si trova.
    pub fn sky(&self) -> String {
        super::day::Day::roll(self.zone.seed).name()
    }
}

fn home(view: &mut View, look: &mut Look) {
    view.enter(Sim::depot(1));
    (look.yaw, look.pitch, look.aim_t) = (0.0, -0.05, 0.0);
}

/// La voce più vicina a `from` andando verso `d` (y in basso); se da quella parte non c'è niente, si ricomincia dal capo
/// opposto.
fn next(all: &[(usize, Vec2, Vec2)], from: usize, d: Vec2) -> Option<usize> {
    let (_, at, _) = all.iter().find(|r| r.0 == from)?;
    let score = |r: &(usize, Vec2, Vec2)| {
        let q = r.1 - at;
        // quanto è di lato, tolto ciò che la voce copre da sola
        let side = (q.perp_dot(d).abs() - (r.2 * vec2(d.y, d.x)).length() * 0.5).max(0.0);
        (q.dot(d), side)
    };
    let ahead = all.iter().filter(|r| r.0 != from && score(r).0 > 6.0);
    let best = ahead.min_by(|a, b| {
        let cost = |r| score(r).0 + 2.6 * score(r).1;
        cost(a).total_cmp(&cost(b))
    });
    let round = || {
        let back = all.iter().filter(|r| r.0 != from && score(r).1 < 1.0 && score(r).0 < -6.0);
        back.min_by(|a, b| score(a).0.total_cmp(&score(b).0))
    };
    best.or_else(round).map(|r| r.0)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    script: Option<Res<prova::Script>>,
    mut window: Single<(&Window, &mut CursorOptions)>,
    rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>,
    tracks: Query<(&Track, &ComputedNode, &UiGlobalTransform)>,
    mut flow: ResMut<Flow>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    mut opts: ResMut<Opts>,
    mut exit: MessageWriter<AppExit>,
    mut mouse_was: Local<Option<Vec2>>,
) {
    let flow = &mut *flow;
    let dt = time.delta_secs().min(0.1);
    flow.t += dt;
    let scripted = script.is_some();

    // ------------------------------------------------------------- i fogli
    let mut esc = keys.just_pressed(KeyCode::Escape);
    let mut busy = false;
    if let Some(k) = flow.bind {
        // il prossimo tasto è per quel comando, non per il menu
        busy = true;
        if esc {
            (flow.bind, flow.dirty) = (None, true);
        } else if let Some(key) = opts::pressed(&keys) {
            opts.bind(k, key);
            opts.save();
            (flow.bind, flow.dirty) = (None, true);
        }
        esc = false;
    }
    let lost = !window.0.focused && !scripted;
    let hand = flow.t > 0.2 && keys.just_pressed(opts.key(Do::Use));
    match flow.sheet {
        Sheet::None if look.map && esc => look.map = false,
        Sheet::None if (esc || lost) && flow.live() => flow.open(Sheet::Pause),
        Sheet::Pause if esc => flow.sheet = Sheet::None,
        Sheet::Options | Sheet::Keys if esc => {
            opts.save();
            flow.open(flow.from)
        }
        Sheet::Sure(Ask::Reset) if esc => flow.open(Sheet::Options),
        Sheet::Sure(_) if esc => flow.open(Sheet::Pause),
        Sheet::Wonder if esc => flow.wonders(),
        Sheet::Altar | Sheet::Wonders | Sheet::Table | Sheet::Rack if esc || hand => {
            opts.save();
            flow.sheet = Sheet::None;
        }
        _ => {}
    }
    let mut chosen = None;
    if !flow.acts.is_empty() && flow.sheet != Sheet::None && !busy {
        let act = flow.acts[flow.pick.min(flow.acts.len() - 1)];
        let turn = matches!(act, Act::Turn(_));
        let go = |a, b| keys.any_just_pressed([a, b]);
        let spots: Vec<_> = rows.iter().map(|r| (r.0.k, r.2.translation, r.1.size)).collect();
        let mut step = None;
        let (left, right) = (go(KeyCode::ArrowLeft, KeyCode::KeyA), go(KeyCode::ArrowRight, KeyCode::KeyD));
        if go(KeyCode::ArrowDown, KeyCode::KeyS) {
            step = Some(Vec2::Y);
        } else if go(KeyCode::ArrowUp, KeyCode::KeyW) {
            step = Some(Vec2::NEG_Y);
        } else if left || right {
            let by = if right { 1 } else { -1 };
            if turn {
                chosen = Some((act, by));
            } else {
                step = Some(Vec2::X * by as f32);
            }
        }
        let was = flow.pick;
        if let Some(k) = step.and_then(|d| next(&spots, flow.pick, d)) {
            flow.pick = k;
        }
        let at = window.0.physical_cursor_position();
        let under = at.and_then(|p| rows.iter().find(|r| r.1.contains_point(*r.2, p)).map(|r| r.0.k));
        // il mouse fermo non ruba la scelta fatta coi tasti
        if at != *mouse_was
            && let Some(k) = under
        {
            flow.pick = k.min(flow.acts.len() - 1);
        }
        *mouse_was = at;
        if flow.pick != was {
            view.pending.push(Ev::Sound(Snd::Wood, look.cam.translation, 0.10));
        }
        let act = flow.acts[flow.pick];
        // le barre si trascinano
        if !mouse.pressed(MouseButton::Left) {
            if flow.drag.take().is_some() {
                opts.save();
            }
        } else if let Some(p) = at {
            let on = |t: &(&Track, &ComputedNode, &UiGlobalTransform)| {
                // un po' più alta di com'è disegnata, così si prende facilmente
                let q = (p - t.2.translation).abs();
                q.x < t.1.size.x * 0.5 + 8.0 && q.y < t.1.size.y * 0.9
            };
            if mouse.just_pressed(MouseButton::Left) {
                flow.drag = tracks.iter().find(on).map(|t| t.0.0);
            }
            if let Some(t) = tracks.iter().find(|t| Some(t.0.0) == flow.drag) {
                let old = opts.list[t.0.0];
                let x = (p.x - t.2.translation.x) / t.1.size.x + 0.5;
                opts.slide(t.0.0, x);
                flow.dirty |= opts.list[t.0.0] != old;
            }
        }
        let hit = under == Some(flow.pick) && flow.drag.is_none();
        if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space])
            || hit && mouse.just_pressed(MouseButton::Left)
        {
            chosen = Some((act, 1));
        } else if matches!(act, Act::Turn(_)) && hit && mouse.just_pressed(MouseButton::Right) {
            chosen = Some((act, -1));
        }
    }
    // ai miracoli i numeri mettono subito quello che si guarda nel posto con quel numero
    if matches!(flow.sheet, Sheet::Wonders | Sheet::Wonder) {
        let all = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
        if let Some(k) = all.into_iter().position(|k| keys.just_pressed(k)) {
            chosen = Some((Act::Mount(k), 1));
        }
    }
    if let Some((act, by)) = chosen {
        let at = look.cam.translation;
        view.pending.push(Ev::Sound(Snd::Metal, at, 0.35));
        match act {
            Act::Play => {
                flow.sheet = Sheet::None;
                flow.glide = true;
                flow.go(Stage::Depot);
                (look.yaw, look.pitch) = (0.0, -0.05);
            }
            Act::Open(s) => {
                if !matches!(s, Sheet::Sure(_)) {
                    flow.from = flow.sheet;
                }
                flow.open(s);
            }
            Act::Yes(Ask::Reset) => {
                let old = *opts;
                *opts = Opts { set: old.set, tips: old.tips, ..Opts::default() };
                opts.save();
                flow.open(Sheet::Options);
            }
            Act::Quit | Act::Yes(Ask::Quit) => {
                opts.save();
                exit.write(AppExit::Success);
            }
            Act::Resume => flow.sheet = Sheet::None,
            Act::Depot | Act::Yes(Ask::Leave) => {
                home(&mut view, &mut look);
                // la prossima zona è un'altra
                if flow.stage != Stage::Range {
                    flow.choose(next_seed(flow.zone.seed));
                }
                flow.sheet = Sheet::None;
                (flow.white, flow.hold, flow.glide) = (1.0, 4, false);
                flow.go(Stage::Depot);
            }
            Act::Menu => {
                home(&mut view, &mut look);
                flow.open(Sheet::Main);
                flow.go(Stage::Menu);
            }
            Act::Back => {
                opts.save();
                match flow.sheet {
                    Sheet::Altar | Sheet::Wonders | Sheet::Table | Sheet::Rack => flow.sheet = Sheet::None,
                    Sheet::Wonder => flow.wonders(),
                    Sheet::Sure(Ask::Reset) => flow.open(Sheet::Options),
                    Sheet::Sure(_) => flow.open(Sheet::Pause),
                    _ => flow.open(flow.from),
                }
            }
            Act::Turn(k) => {
                opts.turn(k, by);
                flow.dirty = true;
            }
            Act::Bind(k) => (flow.bind, flow.dirty) = (Some(k), true),
            Act::Slot(n) => (flow.slot, flow.dirty) = (n, true),
            Act::Element(_) | Act::Tie(_) | Act::Piece(_) => {
                pick(&mut opts.set, flow.slot, act);
                flow.dirty = true;
            }
            Act::Card(w) => {
                // sfogliando da una pagina all'altra resta scelta la stessa voce
                let pick = if flow.sheet == Sheet::Wonder { flow.pick } else { 0 };
                flow.card = w;
                flow.open(Sheet::Wonder);
                (flow.pick, flow.dirty) = (pick, true);
            }
            Act::Mount(k) => {
                let w = match flow.acts.get(flow.pick) {
                    Some(Act::Card(w)) if flow.sheet == Sheet::Wonders => *w,
                    _ => flow.card,
                };
                opts.deck.put(k, w);
                flow.dirty = true;
            }
            Act::Reroll => {
                flow.choose(next_seed(flow.zone.seed));
                flow.dirty = true;
            }
        }
        look.hush = true;
    }

    // --------------------------------------------------------------- le fasi
    if matches!(flow.stage, Stage::Menu | Stage::Depot) {
        // ciò che si è trovato nel turno prima non resta
        view.sim.players[0].halo.set = opts.set;
        view.sim.players[0].halo.deck = deck::LIVE.then_some(opts.deck);
    }
    if flow.stage == Stage::Depot && matches!(flow.sheet, Sheet::None | Sheet::Altar | Sheet::Wonders | Sheet::Wonder | Sheet::Rack) {
        flow.picked += dt;
        // la zona si costruisce mentre si gira per il deposito
        if flow.picked > 1.0 && flow.job.is_none() && flow.baked.is_none() && !flow.block {
            flow.job = Some(Job::start(Order::Shift(flow.zone.clone())));
        }
        let near = view.sim.stop();
        if std::mem::take(&mut look.hand) {
            match near {
                Some(Stop::Map) => {
                    flow.open(Sheet::Table);
                    (flow.t, flow.toured) = (0.0, true);
                    view.pending.push(Ev::Sound(Snd::Wood, depot::stop(Stop::Map), 0.8));
                }
                Some(Stop::Altar) => {
                    flow.open(if deck::LIVE { Sheet::Wonders } else { Sheet::Altar });
                    (flow.t, flow.toured) = (0.0, true);
                    view.pending.push(Ev::Sound(Snd::Metal, depot::stop(Stop::Altar), 0.8));
                }
                Some(Stop::Rack) => {
                    flow.open(Sheet::Rack);
                    (flow.t, flow.toured) = (0.0, true);
                    view.pending.push(Ev::Sound(Snd::Metal, depot::stop(Stop::Rack), 0.8));
                }
                Some(Stop::Range) => {
                    flow.range = true;
                    (flow.job, flow.baked) = (Some(Job::start(Order::Range)), None);
                    flow.white = 1.0;
                    flow.go(Stage::Drop);
                }
                None => {}
            }
        }
        if flow.stage == Stage::Depot && view.sim.leapt() {
            flow.range = false;
            if flow.job.is_none() && flow.baked.is_none() {
                flow.job = Some(Job::start(Order::Shift(flow.zone.clone())));
            }
            let at = view.sim.players[0].pos;
            view.pending.push(Ev::Sound(Snd::Whoosh, at, 1.4));
            flow.go(Stage::Drop);
        }
    }
    let ready = flow.stage == Stage::Drop && flow.t > PLUNGE;
    if let Some(j) = &flow.job {
        match j.news(flow.block && ready) {
            News::Wait => {}
            News::Ready(b) => (flow.baked, flow.job) = (Some(b), None),
            News::Broken => {
                // non dovrebbe succedere: si prova con un'altra zona invece di lasciare chi gioca a cadere per sempre
                flow.choose(next_seed(flow.zone.seed));
                if flow.stage == Stage::Drop {
                    flow.range = false;
                    flow.job = Some(Job::start(Order::Shift(flow.zone.clone())));
                }
            }
        }
    }
    if ready && flow.baked.is_some() {
        flow.white += dt / 0.22;
        if flow.white >= 1.0 {
            view.enter_baked(*flow.baked.take().unwrap());
            look.yaw = view.sim.players[0].yaw;
            look.mode = Mode::Dummy;
            (look.pitch, look.aim_t) = (if flow.range { 0.0 } else { -0.75 }, 0.0);
            (flow.white, flow.hold) = (1.0, 8);
            flow.go(if flow.range { Stage::Range } else { Stage::Shift });
        }
    } else if flow.hold > 0 {
        flow.hold -= 1;
    } else if flow.stage != Stage::Drop || !flow.range {
        flow.white = (flow.white - dt / 0.7).max(0.0);
    }
    if flow.stage == Stage::Shift
        && let Some(s) = view.sim.shift.as_ref()
        && let Phase::Done(end) = s.phase
    {
        flow.tally = Some(Tally {
            end,
            pure: view.sim.cleansed(),
            won: view.sim.won(),
            nests: view.sim.nests.iter().filter(|n| !n.lone()).map(|n| (n.kind, n.pure.is_some())).collect(),
            flayed: view.sim.kills,
            fleas: view.sim.squashed,
            hoard: view.sim.junked,
            spent: SPARES - s.spares,
            time: s.time,
        });
        flow.open(Sheet::Report);
        flow.go(Stage::Over);
    }

    // ------------------------------------------------------------ il mouse
    if scripted {
        return;
    }
    let grab = flow.sheet == Sheet::None && flow.stage != Stage::Menu;
    look.grabbed = flow.live() || flow.stage == Stage::Drop;
    if !flow.live() {
        look.cmd = Input::default();
    }
    if window.1.visible == grab {
        window.1.visible = !grab;
        window.1.grab_mode = if grab { CursorGrabMode::Locked } else { CursorGrabMode::None };
    }
}

#[test]
fn le_frecce_trovano_la_voce_giusta() {
    let size = vec2(100.0, 30.0);
    // due colonne: 0 1 2 a sinistra, 3 4 a destra
    let at = [(0.0, 0.0), (0.0, 40.0), (0.0, 80.0), (200.0, 0.0), (200.0, 40.0)];
    let all: Vec<_> = at.iter().enumerate().map(|(k, p)| (k, vec2(p.0, p.1), size)).collect();
    assert_eq!(next(&all, 0, Vec2::Y), Some(1));
    assert_eq!(next(&all, 1, Vec2::X), Some(4));
    assert_eq!(next(&all, 4, Vec2::NEG_X), Some(1));
    // in fondo alla colonna si torna in cima
    assert_eq!(next(&all, 2, Vec2::Y), Some(0));
}
