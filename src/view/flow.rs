//! Il giro del gioco: menu, deposito, caduta, turno, rapporto. E cosa fa ogni voce dei fogli che si aprono sopra, che
//! disegna `sheet.rs`.
use super::load::{Baked, Job, News, Order};
use super::opts::{self, Do, Opts};
use super::sheet::{Row, Track};
use super::board::Board;
use super::front::Front;
use super::landing::Landing;
use super::{Look, View, prova};
use crate::sim::deck::Wonder;
use crate::sim::depot::{self, Stop};
use crate::sim::nest::Kind;
use crate::sim::arms::Kit;
use crate::sim::deck::Deck;
use crate::sim::pay::{self, Bill, Ledger, Mod};
use crate::sim::quest::Goal;
use crate::sim::shift::{End, Phase, Zone};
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
    /// Tutti i miracoli insieme, e la pagina di `Flow::card`.
    Wonders,
    Wonder,
    Table,
    Rack,
    /// La mappa dall'alto, dove si sceglie il punto di atterraggio.
    Landing,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Leave,
    Quit,
    Reset,
    /// Lasciar perdere l'operazione in corso.
    Retreat,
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
    /// Apre la pagina di un miracolo; lo mette nel posto `k`.
    Card(Wonder),
    Mount(usize),
    /// Al tavolo della guerra: comincia una battaglia, gioca una carta, spia con una colomba o perdendo tempo, salta ciò
    /// che si sta guardando, apparecchia un altro fronte.
    Battle(usize),
    Deploy(usize),
    Eye,
    Linger,
    Skip,
    /// Salta tutto il racconto; sceglie una voce del pannello, senza ancora partire.
    Finish,
    Choose(usize),
    Again,
    /// Compra un miracolo; compra o monta una modifica.
    Buy(Wonder),
    Fit(Mod),
    /// Il punto di atterraggio va bene così.
    Land,
    /// Dal rapporto: al tavolo della guerra, a vedere che cosa è cambiato.
    Front,
}

/// Com'è andato il turno appena finito.
#[derive(Clone, Debug)]
pub struct Tally {
    pub end: End,
    /// L'obiettivo della zona, e se è fatto.
    pub goal: Goal,
    pub won: bool,
    /// Che missione era, il suo conto, per quanto si moltiplica, e quanto è finito in cassa.
    pub errand: Option<String>,
    pub bill: Bill,
    pub stake: f32,
    pub paid: u32,
    /// Medaglie e colombe guadagnate.
    pub medals: u32,
    pub eyes: u32,
    pub rank: u32,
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
    came: Sheet,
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
    pub baked: Option<Box<Baked>>,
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
    /// Il miracolo di cui si guarda la pagina.
    pub card: Wonder,
    /// Si è già usata una postazione del deposito.
    pub toured: bool,
    pub tally: Option<Tally>,
    /// Paga, sblocchi e livello, salvati accanto al gioco.
    pub ledger: Ledger,
    /// Il tavolo della guerra, e quanto rende in più ciò che si è portato via ai demoni.
    pub front: Front,
    /// Un comando dato da una prova automatica, come se l'avesse scelto chi gioca.
    pub force: Option<Act>,
    /// La missione è scelta e confermata: si parte.
    pub launch: bool,
    /// Dove si è scelto di atterrare, e la mappa dall'alto su cui si sceglie; `sudden` = ci si arriva dal tavolo, già in alto.
    pub crash: Option<Vec2>,
    pub landing: Landing,
    pub sudden: bool,
    /// Da quanto si è saltati dal sigillo, e da dove; zero finché si sta chini ad aspettare.
    pub dive: f32,
    pub from: Vec3,
    /// Si cammina sulla mappa della guerra: le scritte stanno attorno a chi cammina.
    pub walk: bool,
    pub spoils: f32,
    /// Il mazzo con cui si è entrati al campo prova, dove si prova anche ciò che non si possiede.
    kept: Option<Deck>,
    /// Nelle prove automatiche il salvataggio di chi gioca non si tocca.
    keeps: bool,
    /// Aspetta la costruzione invece di andare avanti: nelle prove automatiche il tempo non è quello vero.
    pub block: bool,
}

/// Quanto dura almeno la caduta.
const PLUNGE: f32 = 2.6;

pub fn next_seed(s: u32) -> u32 {
    s.wrapping_mul(1664525).wrapping_add(1013904223) >> 3
}

impl Flow {
    pub fn new(scripted: bool, range: bool) -> Flow {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs() as u32);
        let ledger = if scripted { Ledger::default() } else { read() };
        let zone = if scripted { super::prova::zone() } else { Zone::roll(next_seed(now)) };
        let zone_seed = zone.seed;
        Flow {
            stage: if range { Stage::Range } else { Stage::Menu },
            sheet: if range { Sheet::None } else { Sheet::Main },
            came: Sheet::Main,
            t: 0.0,
            zone,
            ledger,
            front: Front::new(if scripted { zone_seed } else { next_seed(now) }),
            spoils: 1.0,
            force: None,
            launch: false,
            crash: None,
            landing: Landing::default(),
            sudden: false,
            dive: 0.0,
            from: Vec3::ZERO,
            walk: false,
            kept: None,
            keeps: !scripted,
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
            || self.stage == Stage::Range && self.sheet != Sheet::None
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
    /// La prossima discesa si fa qui.
    pub fn take_zone(&mut self, zone: Zone) {
        (self.job, self.baked, self.picked, self.zone, self.crash) = (None, None, 0.0, zone, None);
    }
    /// La stessa missione da un'altra parte: questa pianta non riesce.
    fn another(&mut self) {
        let (brief, rank, seed) = (self.zone.brief, self.zone.rank, next_seed(self.zone.seed));
        let mut z = if brief.goal == Goal::Hunt { Zone::hunt(seed, crate::sim::scape::Biome::Fields) } else { Zone::roll(seed) };
        (z.brief, z.rank) = (brief, rank);
        self.take_zone(z);
    }
    /// Si apre la mappa dall'alto.
    pub fn overlook(&mut self, sudden: bool) {
        self.open(Sheet::Landing);
        (self.t, self.toured, self.sudden) = (0.0, true, sudden);
    }
    /// Si sta partendo dal sigillo.
    pub fn leaving(&self) -> bool {
        self.stage == Stage::Drop && !self.range
    }
    /// Via tutti dal sigillo.
    pub fn take_off(&mut self) {
        self.range = false;
        if self.job.is_none() && self.baked.is_none() {
            self.job = Some(Job::start(Order::Shift(self.zone.clone())));
        }
        self.go(Stage::Drop);
    }
    /// La missione è scelta. Nelle prove automatiche la zona c'è già.
    pub fn ready(&self) -> bool {
        self.front.mission.is_some() || !self.keeps
    }
    /// Scrive la paga e gli sblocchi. In una cartella protetta valgono solo finché il gioco è aperto.
    pub fn keep(&self) {
        if self.keeps
            && let Some(f) = file()
        {
            // prima di fianco e poi al suo posto: se salta la corrente non resta un file a metà
            let new = f.with_extension("new");
            if std::fs::write(&new, self.ledger.save()).is_ok() {
                _ = std::fs::rename(&new, &f);
            }
        }
    }
    /// Il miracolo si può portare: è suo, o si è al campo prova.
    pub fn open_to(&self, w: Wonder) -> bool {
        self.stage == Stage::Range || self.ledger.owns(w)
    }
    pub fn title(&self) -> String {
        format!("Zone {:04}", self.zone.seed % 10_000)
    }
    /// Che cielo ci si trova.
    pub fn sky(&self) -> String {
        let c = crate::sim::clime::Clime::over(self.zone.seed);
        let first = super::day::Day::roll(self.zone.seed).name();
        c.later().map_or(first.clone(), |then| format!("{first}, {then}"))
    }
}

fn file() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("purgers-save.txt"))
}
fn read() -> Ledger {
    file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(Ledger::default(), |t| Ledger::load(&t))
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
    mut board: ResMut<Board>,
    mut exit: MessageWriter<AppExit>,
    mut mouse_was: Local<Option<Vec2>>,
) {
    let flow = &mut *flow;
    let dt = time.delta_secs().min(0.1);
    flow.t += dt;
    // (`--prova tavolo` apre il tavolo da sé: qui lo si richiuderebbe subito)
    if super::prova::scene().as_deref() != Some("tavolo") {
        flow.tend(dt, &mut board, &mut view, &look);
    }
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
            flow.open(flow.came)
        }
        Sheet::Sure(Ask::Reset) if esc => flow.open(Sheet::Options),
        Sheet::Sure(Ask::Retreat) if esc => flow.open(Sheet::Table),
        Sheet::Sure(_) if esc => flow.open(Sheet::Pause),
        Sheet::Wonder if esc => flow.wonders(),
        Sheet::Wonders | Sheet::Table | Sheet::Rack | Sheet::Landing if esc || hand => {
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
        if flow.listing() || flow.sheet == Sheet::Landing {
            // qui i tasti li prende il pannello, o spostano la mappa
        } else if go(KeyCode::ArrowDown, KeyCode::KeyS) {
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
        if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) && !flow.listing()
            || hit && mouse.just_pressed(MouseButton::Left)
        {
            chosen = Some((act, 1));
        } else if matches!(act, Act::Turn(_)) && hit && mouse.just_pressed(MouseButton::Right) {
            chosen = Some((act, -1));
        }
    }
    // al tavolo della guerra si sceglie sulla mappa, sul pannello o coi numeri, e si parte con un tasto solo
    let was = flow.front.over.take();
    if flow.listing() && !busy {
        let n = flow.listed();
        let half = vec2(window.0.width(), window.0.height()) * 0.5;
        let free = window.0.cursor_position().filter(|c| c.x < half.x + (super::front::DESK.min.x - 800.0) / 450.0 * half.y);
        let on_row = window.0.physical_cursor_position().is_some_and(|p| rows.iter().any(|r| r.1.contains_point(*r.2, p)));
        flow.front.over = free.filter(|_| !on_row && !scripted).and_then(|c| board.under(vec2(c.x - half.x, half.y - c.y) / half.y));
        if scripted {
            flow.front.over = was;
        }
        // fuori dalle voci torna accesa quella scelta
        if !on_row {
            flow.pick = flow.front.chosen.min(flow.acts.len().saturating_sub(1));
        }
        if let Some(k) = flow.front.over.and_then(|k| flow.offer_at(k))
            && mouse.just_pressed(MouseButton::Left)
        {
            chosen = Some((Act::Choose(k), 1));
        }
        let all = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
        let by = keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) as i32 - keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) as i32;
        if let Some(k) = all.into_iter().position(|k| keys.just_pressed(k)).filter(|k| *k < n) {
            chosen = Some((Act::Choose(k), 1));
        } else if by != 0 && n > 0 {
            chosen = Some((Act::Choose((flow.front.chosen as i32 + by).rem_euclid(n as i32) as usize), 1));
        } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
            chosen = Some((flow.launch(), 1));
        } else if flow.acts.contains(&Act::Eye) && keys.just_pressed(KeyCode::KeyQ) {
            chosen = Some((Act::Eye, 1));
        } else if flow.acts.contains(&Act::Linger) && keys.just_pressed(KeyCode::KeyR) {
            chosen = Some((Act::Linger, 1));
        }
    }
    flow.dirty |= flow.front.over != was;
    // ai miracoli i numeri mettono subito quello che si guarda nel posto con quel numero
    if matches!(flow.sheet, Sheet::Wonders | Sheet::Wonder) {
        let all = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
        if let Some(k) = all.into_iter().position(|k| keys.just_pressed(k)) {
            chosen = Some((Act::Mount(k), 1));
        }
    }
    if let Some(act) = flow.force.take() {
        chosen = Some((act, 1));
    }
    if let Some((act, by)) = chosen {
        let at = look.cam.translation;
        view.pending.push(Ev::Sound(Snd::Metal, at, 0.35));
        match act {
            Act::Play => {
                // un mazzo di prima degli sblocchi: resta ciò che si possiede
                if !scripted {
                    opts.deck = flow.ledger.allow(opts.deck);
                }
                flow.sheet = Sheet::None;
                flow.glide = true;
                flow.go(Stage::Depot);
                (look.yaw, look.pitch) = (0.0, -0.05);
            }
            Act::Open(s) => {
                if !matches!(s, Sheet::Sure(_)) {
                    flow.came = flow.sheet;
                }
                flow.open(s);
            }
            Act::Yes(Ask::Reset) => {
                let old = *opts;
                *opts = Opts { deck: old.deck, tips: old.tips, ..Opts::default() };
                opts.save();
                flow.open(Sheet::Options);
            }
            Act::Quit | Act::Yes(Ask::Quit) => {
                opts.save();
                // chi se ne va a metà missione l'ha persa
                if flow.stage == Stage::Shift {
                    flow.report(false, 0);
                }
                flow.keep();
                exit.write(AppExit::Success);
            }
            Act::Resume => flow.sheet = Sheet::None,
            Act::Yes(Ask::Retreat) => {
                (flow.ledger.war, flow.front.mission) = (None, None);
                flow.keep();
                flow.open(Sheet::Table);
                flow.order(Act::Again, &mut board);
            }
            Act::Battle(_) | Act::Deploy(_) | Act::Eye | Act::Linger | Act::Skip | Act::Finish | Act::Choose(_) | Act::Again => flow.order(act, &mut board),
            Act::Depot | Act::Front | Act::Yes(Ask::Leave) => {
                home(&mut view, &mut look);
                // la prossima zona è un'altra
                if flow.stage == Stage::Range {
                    if let Some(d) = flow.kept.take()
                        && flow.ledger.allow(opts.deck) != opts.deck
                    {
                        opts.deck = d;
                    }
                } else {
                    if flow.stage == Stage::Shift {
                        flow.report(false, 0);
                        flow.keep();
                    }
                }
                flow.sheet = Sheet::None;
                let told = act != Act::Depot && flow.ledger.war.is_some();
                (flow.white, flow.hold, flow.glide) = (1.0, 4, false);
                flow.go(Stage::Depot);
                if told {
                    // davanti al tavolo, già aperto
                    let at = depot::BACK;
                    let p = &mut view.sim.players[0];
                    (p.pos, p.prev) = (at.with_y(p.pos.y), at.with_y(p.pos.y));
                    flow.open(Sheet::Table);
                    flow.toured = true;
                }
            }
            Act::Menu => {
                home(&mut view, &mut look);
                flow.open(Sheet::Main);
                flow.go(Stage::Menu);
            }
            Act::Back => {
                opts.save();
                match flow.sheet {
                    Sheet::Wonders | Sheet::Table | Sheet::Rack => flow.sheet = Sheet::None,
                    Sheet::Wonder => flow.wonders(),
                    Sheet::Sure(Ask::Reset) => flow.open(Sheet::Options),
                    Sheet::Sure(Ask::Retreat) => flow.open(Sheet::Table),
                    Sheet::Sure(_) => flow.open(Sheet::Pause),
                    _ => flow.open(flow.came),
                }
            }
            Act::Land => {
                flow.sheet = Sheet::None;
                view.pending.push(Ev::Sound(Snd::Latch, at, 0.8));
            }
            Act::Turn(k) => {
                opts.turn(k, by);
                flow.dirty = true;
            }
            Act::Bind(k) => (flow.bind, flow.dirty) = (Some(k), true),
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
                if flow.open_to(w) {
                    opts.deck.put(k, w);
                    flow.dirty = true;
                }
            }
            Act::Buy(w) => {
                if flow.ledger.buy(w) {
                    view.pending.push(Ev::Sound(Snd::Bell, at, 0.6));
                    flow.keep();
                }
                flow.dirty = true;
            }
            Act::Fit(m) => {
                if flow.ledger.take(m) {
                    flow.keep();
                }
                flow.dirty = true;
            }
        }
        look.hush = true;
    }

    // --------------------------------------------------------------- le fasi
    if matches!(flow.stage, Stage::Menu | Stage::Depot | Stage::Range) {
        let p = &mut view.sim.players[0];
        (p.halo.deck, p.kit.mods) = (opts.deck, flow.ledger.mods);
    }
    if flow.stage == Stage::Range && flow.live() && keys.just_pressed(KeyCode::KeyB) {
        // al campo prova il banco si apre dovunque: è lì che si provano tutti
        flow.open(Sheet::Wonders);
    }
    if flow.stage == Stage::Depot && matches!(flow.sheet, Sheet::None | Sheet::Wonders | Sheet::Wonder | Sheet::Rack | Sheet::Landing) {
        flow.picked += dt;
        // la zona si costruisce mentre si gira per il deposito
        if flow.ready() && flow.picked > 1.0 && flow.job.is_none() && flow.baked.is_none() && !flow.block {
            flow.job = Some(Job::start(Order::Shift(flow.zone.clone())));
        }
        let near = view.sim.stop();
        if flow.walk && flow.sheet == Sheet::None && keys.just_pressed(opts.key(Do::Map)) {
            if flow.ready() {
                flow.overlook(false);
            } else {
                flow.open(Sheet::Table);
                (flow.t, flow.toured) = (0.0, true);
            }
        }
        if std::mem::take(&mut look.hand) {
            match near {
                // tutti sul sigillo, e si sa dove si va: si parte
                Some(Stop::Seal) => {
                    let (here, all) = view.sim.gathered();
                    let at = depot::SEAL.0;
                    if flow.ready() && flow.crash.is_some() && here == all {
                        flow.take_off();
                    } else {
                        view.pending.push(Ev::Sound(Snd::Wood, at, 0.6));
                    }
                }
                Some(Stop::Map) if let Some(k) = flow.here() => flow.depart(k),
                Some(Stop::Map) => {
                    flow.open(Sheet::Table);
                    (flow.t, flow.toured) = (0.0, true);
                    view.pending.push(Ev::Sound(Snd::Wood, depot::stop(Stop::Map), 0.8));
                }
                Some(Stop::Altar) => {
                    flow.open(Sheet::Wonders);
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
                    flow.kept = Some(opts.deck);
                    (flow.job, flow.baked) = (Some(Job::start(Order::Range)), None);
                    flow.white = 1.0;
                    flow.go(Stage::Drop);
                }
                None => {}
            }
        }
        // la missione è scelta: adesso si sceglie dove atterrare. Le prove automatiche partono e basta
        if flow.stage == Stage::Depot && std::mem::take(&mut flow.launch) && flow.ready() {
            if scripted {
                flow.take_off();
            } else {
                let sudden = flow.sudden;
                flow.overlook(sudden);
            }
        }
        flow.sudden &= flow.sheet == Sheet::Landing;
    }
    let ready = flow.stage == Stage::Drop && if flow.range { flow.t > PLUNGE } else { flow.dive > super::launch::OUT };
    if let Some(j) = &flow.job {
        match j.news(flow.block && flow.stage == Stage::Drop && flow.t > 0.9) {
            News::Wait => {}
            News::Ready(mut b) => {
                // nelle prove si entra subito: le superfici passano tutte insieme
                b.fed = prova::running();
                (flow.baked, flow.job) = (Some(b), None)
            }
            News::Broken => {
                // non dovrebbe succedere: si prova con un'altra zona invece di lasciare chi gioca a cadere per sempre
                flow.another();
                if flow.stage == Stage::Drop {
                    flow.range = false;
                    flow.job = Some(Job::start(Order::Shift(flow.zone.clone())));
                }
            }
        }
    }
    if ready && flow.baked.as_ref().is_some_and(|b| b.fed) {
        flow.white += dt / 0.22;
        if flow.white >= 1.0 {
            view.enter_baked(*flow.baked.take().unwrap());
            let p = &mut view.sim.players[0];
            let endless = p.kit.endless;
            p.kit = Kit::with(flow.ledger.mods);
            p.kit.endless = endless;
            if !flow.range && flow.zone.brief.helped(crate::sim::war::Mission::Groundwork) {
                // i genieri hanno lasciato il doppio dei colpi
                (p.kit.spare_tank, p.kit.spare_drum) = (p.kit.spare_tank * 2, p.kit.spare_drum * 2);
            }
            if let Some(c) = flow.crash.take().filter(|_| !flow.range) {
                // chi arriva con altri atterra accanto a loro, non sopra
                for i in 0..view.sim.players.len() {
                    let side = if i == 0 { Vec2::ZERO } else { Vec2::from_angle(i as f32 * 2.1) * 6.0 };
                    view.sim.launch_fall(i, c + side);
                }
                look.pitch = -0.95;
            }
            look.yaw = view.sim.players[0].yaw;
            look.mode = Mode::Dummy;
            (look.pitch, look.aim_t) = (if flow.range { 0.0 } else { look.pitch }, 0.0);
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
        let (won, pure) = (view.sim.won(), view.sim.cleansed());
        // il nido dell'obiettivo è già pagato con l'obiettivo
        let extra = pure - (won && s.quest.goal == Goal::Purge) as usize;
        let killed = view.sim.kills + view.sim.squashed;
        let macina = s.ground && view.sim.wheels.is_empty();
        let bill = pay::bill(won, extra, macina, view.sim.junked, killed, s.zone.rank);
        let good = won && end == End::Left;
        let (eyes, errand) = (if good { s.eyes } else { 0 }, flow.errand());
        flow.spoils = 1.0;
        let pays = flow.stake();
        let medals = flow.report(good, eyes);
        let stake = pays * flow.spoils;
        // chi fallisce porta a casa la metà
        let paid = (bill.total as f32 * stake * if good { 1.0 } else { 0.5 }).round() as u32;
        flow.ledger.bank += paid;
        flow.ledger.shifts += 1;
        flow.keep();
        flow.tally = Some(Tally {
            end,
            goal: s.quest.goal,
            won: good,
            errand,
            bill,
            stake,
            paid,
            medals,
            eyes,
            rank: s.zone.rank,
            nests: view.sim.nests.iter().filter(|n| !n.lone()).map(|n| (n.kind, n.pure.is_some())).collect(),
            flayed: view.sim.kills,
            fleas: view.sim.squashed,
            hoard: view.sim.junked,
            spent: s.zone.brief.spares.saturating_sub(s.spares),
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
