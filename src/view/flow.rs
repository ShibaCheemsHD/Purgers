//! Il giro del gioco: menu, deposito, caduta, turno, rapporto. E i fogli di menu che si aprono sopra.
use super::hud::Fonts;
use super::load::{Baked, Job, News, Order};
use super::miracle::{hue, sore};
use super::opts::{LIST, Opts};
use super::{Look, View, prova};
use crate::sim::depot::{self, Stop};
use crate::sim::miracle::{Loadout, ROUNDS};
use crate::sim::shift::{End, GOAL, Phase, SPARES, Zone};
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
    Report,
    /// Il banco dei miracoli.
    Altar,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Play,
    Options,
    Quit,
    Resume,
    Depot,
    Menu,
    Back,
    Turn(usize),
    /// Una voce del banco, come le conta `Loadout::turn`.
    Set(usize),
}

/// Com'è andato il turno appena finito.
#[derive(Clone, Debug)]
pub struct Tally {
    pub end: End,
    pub pure: usize,
    pub nests: usize,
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
    pick: usize,
    dirty: bool,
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
            zone: Zone::roll(if scripted { 3 } else { next_seed(now) }),
            picked: 0.0,
            range: false,
            glide: false,
            job: None,
            baked: None,
            white: 0.0,
            hold: 0,
            pick: 0,
            dirty: true,
            tally: None,
            block: scripted,
        }
    }
    /// Il mondo è fermo?
    pub fn halted(&self) -> bool {
        self.hold > 0
            || matches!(self.sheet, Sheet::Pause | Sheet::Options | Sheet::Report) && self.stage != Stage::Menu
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
    }
    pub fn choose(&mut self, seed: u32) {
        (self.job, self.baked, self.picked) = (None, None, 0.0);
        self.zone = Zone::roll(seed);
    }
    pub fn title(&self) -> String {
        format!("ZONA {:04}", self.zone.seed % 10_000)
    }
    fn acts(&self) -> Vec<(Act, String)> {
        let list = |l: &[(Act, &str)]| l.iter().map(|(a, s)| (*a, s.to_string())).collect();
        match self.sheet {
            Sheet::None => vec![],
            Sheet::Main => {
                list(&[(Act::Play, "INIZIA PARTITA"), (Act::Options, "OPZIONI"), (Act::Quit, "CHIUDI IL GIOCO")])
            }
            Sheet::Pause if self.stage == Stage::Depot => list(&[
                (Act::Resume, "RIPRENDI"),
                (Act::Options, "OPZIONI"),
                (Act::Menu, "MENU INIZIALE"),
                (Act::Quit, "CHIUDI IL GIOCO"),
            ]),
            Sheet::Pause => list(&[
                (Act::Resume, "RIPRENDI"),
                (Act::Options, "OPZIONI"),
                (Act::Depot, if self.stage == Stage::Shift { "ABBANDONA IL TURNO" } else { "TORNA AL DEPOSITO" }),
                (Act::Quit, "CHIUDI IL GIOCO"),
            ]),
            Sheet::Options => (0..LIST.len())
                .map(|k| (Act::Turn(k), LIST[k].name.to_string()))
                .chain([(Act::Back, "INDIETRO".to_string())])
                .collect(),
            Sheet::Altar => (0..2 + 3 * ROUNDS)
                .map(|k| (Act::Set(k), String::new()))
                .chain([(Act::Back, "FATTO".to_string())])
                .collect(),
            Sheet::Report => list(&[(Act::Depot, "TORNA AL DEPOSITO"), (Act::Quit, "CHIUDI IL GIOCO")]),
        }
    }
}

fn home(view: &mut View, look: &mut Look) {
    view.enter(Sim::depot(1));
    (look.yaw, look.pitch, look.aim_t) = (0.0, -0.05, 0.0);
}

/// Una riga del foglio aperto.
#[derive(Component)]
pub struct Row(usize);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    script: Option<Res<prova::Script>>,
    mut window: Single<(&Window, &mut CursorOptions)>,
    rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>,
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
    let esc = keys.just_pressed(KeyCode::Escape);
    let lost = !window.0.focused && !scripted;
    match flow.sheet {
        Sheet::None if (esc || lost) && flow.live() => flow.open(Sheet::Pause),
        Sheet::Pause if esc => flow.sheet = Sheet::None,
        Sheet::Options if esc => {
            opts.save();
            flow.open(flow.from)
        }
        Sheet::Altar if esc || flow.t > 0.2 && keys.just_pressed(KeyCode::KeyE) => {
            opts.save();
            flow.sheet = Sheet::None;
        }
        _ => {}
    }
    let acts = flow.acts();
    let mut chosen = None;
    if !acts.is_empty() {
        let n = acts.len();
        if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) {
            flow.pick = (flow.pick + 1) % n;
        }
        if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) {
            flow.pick = (flow.pick + n - 1) % n;
        }
        let at = window.0.physical_cursor_position();
        let under = at.and_then(|p| rows.iter().find(|r| r.1.contains_point(*r.2, p)).map(|r| r.0.0));
        // il mouse fermo non ruba la scelta fatta coi tasti
        if at != *mouse_was
            && let Some(k) = under
        {
            flow.pick = k.min(n - 1);
        }
        *mouse_was = at;
        let act = acts[flow.pick].0;
        if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space])
            || under == Some(flow.pick) && mouse.just_pressed(MouseButton::Left)
        {
            chosen = Some((act, 1));
        } else if let Act::Turn(_) | Act::Set(_) = act {
            if keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) {
                chosen = Some((act, 1));
            } else if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA])
                || under == Some(flow.pick) && mouse.just_pressed(MouseButton::Right)
            {
                chosen = Some((act, -1));
            }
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
            Act::Options => {
                flow.from = flow.sheet;
                flow.open(Sheet::Options);
            }
            Act::Quit => {
                opts.save();
                exit.write(AppExit::Success);
            }
            Act::Resume => flow.sheet = Sheet::None,
            Act::Depot => {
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
            Act::Back if flow.sheet == Sheet::Altar => {
                opts.save();
                flow.sheet = Sheet::None;
            }
            Act::Set(k) => {
                opts.1.turn(k, by);
                flow.dirty = true;
            }
            Act::Back => {
                opts.save();
                flow.open(flow.from);
            }
            Act::Turn(k) => {
                opts.turn(k, by);
                flow.dirty = true;
            }
        }
        look.hush = true;
    }

    // --------------------------------------------------------------- le fasi
    if matches!(flow.stage, Stage::Menu | Stage::Depot) {
        // ciò che si è trovato nel turno prima non resta
        view.sim.players[0].nailer.set = opts.1;
    }
    if flow.stage == Stage::Depot && flow.sheet == Sheet::None {
        flow.picked += dt;
        // la zona si costruisce mentre si gira per il deposito
        if flow.picked > 1.0 && flow.job.is_none() && flow.baked.is_none() && !flow.block {
            flow.job = Some(Job::start(Order::Shift(flow.zone.clone())));
        }
        let near = view.sim.stop();
        if std::mem::take(&mut look.hand) {
            match near {
                Some(Stop::Map) => {
                    let s = next_seed(flow.zone.seed);
                    flow.choose(s);
                    view.pending.push(Ev::Sound(Snd::Wood, depot::stop(Stop::Map), 0.8));
                }
                Some(Stop::Altar) => {
                    flow.open(Sheet::Altar);
                    flow.t = 0.0;
                    view.pending.push(Ev::Sound(Snd::Metal, depot::stop(Stop::Altar), 0.8));
                }
                Some(Stop::Range) => {
                    flow.range = true;
                    (flow.job, flow.baked) = (Some(Job::start(Order::Range)), None);
                    flow.white = 1.0;
                    flow.go(Stage::Drop);
                }
                _ => {}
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
            nests: view.sim.nests.len(),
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

// ----------------------------------------------------------------------- a schermo

const BONE: Color = Color::srgb(0.95, 0.91, 0.82);
const LAMP: Color = Color::srgb(1.0, 0.62, 0.2);

#[derive(Component)]
pub struct Page;
#[derive(Component)]
pub struct Tick(usize);
#[derive(Component)]
pub struct White;
/// La spiegazione della voce scelta al banco.
#[derive(Component)]
pub struct Hint;

pub fn setup(mut cmd: Commands) {
    cmd.spawn((
        White,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::NONE),
        GlobalZIndex(20),
    ));
}

fn clock(t: f32) -> String {
    format!("{}:{:02}", t as u32 / 60, t as u32 % 60)
}

/// Ridisegna il foglio quando cambia, e accende la riga scelta.
#[allow(clippy::type_complexity)]
pub fn draw(
    mut cmd: Commands,
    mut flow: ResMut<Flow>,
    opts: Res<Opts>,
    fonts: Res<Fonts>,
    pages: Query<Entity, With<Page>>,
    mut words: Query<(&Row, &Children)>,
    mut colors: Query<&mut TextColor>,
    mut ticks: Query<(&Tick, &mut BackgroundColor), Without<White>>,
    mut white: Single<&mut BackgroundColor, With<White>>,
    mut shown: Local<Option<Sheet>>,
    mut hint: Query<(&Hint, &mut Text)>,
) {
    white.0 = Color::srgba(1.0, 0.97, 0.88, flow.white.clamp(0.0, 1.0));
    if *shown != Some(flow.sheet) || flow.dirty {
        *shown = Some(flow.sheet);
        flow.dirty = false;
        pages.iter().for_each(|e| cmd.entity(e).despawn());
        if flow.sheet == Sheet::Altar {
            bench(&mut cmd, &flow, &opts.1, &fonts);
        } else {
            page(&mut cmd, &flow, &opts, &fonts);
        }
        return;
    }
    if let Ok((_, mut t)) = hint.single_mut() {
        let say = explain(&opts.1, flow.pick);
        if t.0 != say {
            t.0 = say;
        }
    }
    for (r, kids) in &mut words {
        for k in kids.iter() {
            if let Ok(mut c) = colors.get_mut(k) {
                c.0 = if r.0 == flow.pick { LAMP } else { BONE };
            }
        }
    }
    for (t, mut c) in &mut ticks {
        c.0 = if t.0 == flow.pick { LAMP } else { Color::NONE };
    }
}

fn page(cmd: &mut Commands, flow: &Flow, opts: &Opts, fonts: &Fonts) {
    let acts = flow.acts();
    if acts.is_empty() {
        return;
    }
    let main = flow.sheet == Sheet::Main;
    let shadow = TextShadow { offset: Vec2::splat(2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.8) };
    let bold = |s: f32| TextFont { font: fonts.bold.clone().into(), font_size: FontSize::Px(s), ..default() };
    let semi = |s: f32| TextFont { font: fonts.semi.clone().into(), font_size: FontSize::Px(s), ..default() };
    let title = match flow.sheet {
        Sheet::Pause => "PAUSA",
        Sheet::Options => "OPZIONI",
        Sheet::Report => match &flow.tally {
            Some(t) if t.end == End::Lost => "TURNO FALLITO",
            Some(t) if t.pure >= GOAL => "TURNO COMPLETATO",
            _ => "TURNO INTERROTTO",
        },
        _ => "",
    };
    // nel menu iniziale il titolo è l'insegna accesa del deposito: qui bastano le voci
    let dark = if main { Color::NONE } else { Color::srgba(0.008, 0.012, 0.010, 0.90) };
    cmd.spawn((
        Page,
        Node {
            position_type: PositionType::Absolute,
            height: percent(100),
            width: if main { Val::Auto } else { px(620) },
            padding: UiRect { left: px(72), right: px(40), top: px(64), bottom: px(64) },
            flex_direction: FlexDirection::Column,
            justify_content: if main { JustifyContent::FlexEnd } else { JustifyContent::Center },
            row_gap: px(6),
            ..default()
        },
        BackgroundColor(dark),
        GlobalZIndex(10),
    ))
    .with_children(|p| {
        if !title.is_empty() {
            p.spawn((
                Text::new(title),
                bold(52.0),
                TextColor(BONE),
                Node { margin: UiRect::bottom(px(22)), ..default() },
            ));
        }
        if let (Sheet::Report, Some(t)) = (flow.sheet, &flow.tally) {
            for (name, v) in [
                ("Nidi purificati", format!("{} su {}, ne servivano {GOAL}", t.pure, t.nests)),
                ("Scorticati abbattuti", t.flayed.to_string()),
                ("Pulci schiacciate", t.fleas.to_string()),
                ("Rigattieri abbattuti", t.hoard.to_string()),
                ("Ricambi usati", format!("{} su {SPARES}", t.spent)),
                ("Durata", clock(t.time)),
            ] {
                p.spawn(Node { height: px(34), ..default() }).with_children(|r| {
                    let wide = Node { width: px(270), ..default() };
                    r.spawn((Text::new(name), semi(21.0), TextColor(BONE.with_alpha(0.75)), wide));
                    r.spawn((Text::new(v), semi(21.0), TextColor(BONE)));
                });
            }
            p.spawn(Node { height: px(26), ..default() });
        }
        for (k, (act, name)) in acts.iter().enumerate() {
            let turn = if let Act::Turn(i) = act { Some(*i) } else { None };
            let size = if main {
                38.0
            } else if turn.is_some() {
                24.0
            } else {
                30.0
            };
            if *act == Act::Back {
                p.spawn(Node { height: px(20), ..default() });
            }
            p.spawn((
                Row(k),
                Node {
                    align_items: AlignItems::Center,
                    padding: UiRect::vertical(px(if turn.is_some() { 5 } else { 4 })),
                    min_width: px(420),
                    ..default()
                },
            ))
            .with_children(|r| {
                let on = k == flow.pick;
                r.spawn((
                    Tick(k),
                    Node { width: px(7), height: px(size * 0.86), margin: UiRect::right(px(16)), ..default() },
                    BackgroundColor(if on { LAMP } else { Color::NONE }),
                ));
                let color = TextColor(if on { LAMP } else { BONE });
                let font = if turn.is_some() { semi(size) } else { bold(size) };
                let wide = if turn.is_some() { px(320) } else { Val::Auto };
                r.spawn((Text::new(name.clone()), font, color, shadow, Node { width: wide, ..default() }));
                if let Some(i) = turn {
                    r.spawn((Text::new(opts.show(i)), bold(size), color, shadow));
                }
            });
        }
        if flow.sheet == Sheet::Options {
            p.spawn((
                Text::new("Clic o frecce per cambiare, tasto destro per tornare indietro di uno"),
                semi(16.0),
                TextColor(BONE.with_alpha(0.6)),
                Node { margin: UiRect::top(px(18)), ..default() },
            ));
        }
    });
}

/// Un numero scritto all'italiana.
fn comma(x: f32) -> String {
    x.to_string().replace('.', ",")
}
/// Cosa fa la voce `k` del banco.
fn explain(l: &Loadout, k: usize) -> String {
    let of = |name: &str, what: &str| format!("{}: {what}", name.to_uppercase());
    if k < 2 {
        return of(l.elements[k].name(), l.elements[k].what());
    }
    let Some(r) = l.rounds.get((k - 2) / 3) else { return "Torna nel deposito".into() };
    match (k - 2) % 3 {
        0 => {
            let e = l.element((k - 2) / 3);
            format!("{}. Moltiplica il costo degli attacchi per {}", of(e.name(), e.what()), comma(e.worth()))
        }
        1 => r.slots[0].map_or(String::new(), |p| {
            format!("{}. Consumo +{:.0}", of(p.name(), p.what()), p.cost(l.element((k - 2) / 3)))
        }),
        _ => r.plague.map_or("Senza Piaga la cartuccia costa meno e si ricarica prima".into(), |p| {
            format!("{}. Consumo +{:.0}", of(p.name(), p.what()), p.cost())
        }),
    }
}

/// Il banco dei miracoli: i due elementi in alto, sotto le quattro cartucce una accanto all'altra.
fn bench(cmd: &mut Commands, flow: &Flow, l: &Loadout, fonts: &Fonts) {
    let bold = |s: f32| TextFont { font: fonts.bold.clone().into(), font_size: FontSize::Px(s), ..default() };
    let semi = |s: f32| TextFont { font: fonts.semi.clone().into(), font_size: FontSize::Px(s), ..default() };
    let soft = TextColor(BONE.with_alpha(0.62));
    // una voce che si può cambiare: tacca di scelta, etichetta piccola, valore nel suo colore
    let entry = |p: &mut ChildSpawnerCommands, k: usize, name: &str, value: &str, color: Color, wide: f32| {
        p.spawn((
            Row(k),
            Node { width: px(wide), align_items: AlignItems::Stretch, padding: UiRect::vertical(px(5)), ..default() },
        ))
        .with_children(|r| {
            r.spawn((
                Tick(k),
                Node { width: px(5), margin: UiRect::right(px(11)), ..default() },
                BackgroundColor(if k == flow.pick { LAMP } else { Color::NONE }),
            ));
            r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                t.spawn((Text::new(name), semi(14.0), soft));
                t.spawn((Text::new(value), bold(25.0), TextColor(color)));
            });
        });
    };
    let done = 2 + 3 * ROUNDS;
    cmd.spawn((
        Page,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgba(0.008, 0.012, 0.010, 0.88)),
        GlobalZIndex(40),
    ))
    .with_children(|p| {
        let wide = 1080.0;
        p.spawn(Node { width: px(wide), align_items: AlignItems::End, column_gap: px(24), ..default() }).with_children(
            |h| {
                h.spawn((Text::new("BANCO DEI MIRACOLI"), bold(42.0), TextColor(BONE)));
            },
        );
        p.spawn(Node { width: px(wide), align_items: AlignItems::Center, ..default() }).with_children(|h| {
            for (k, e) in l.elements.iter().enumerate() {
                entry(h, k, ["Primo elemento", "Secondo elemento"][k], e.name(), hue(*e), 230.0);
            }
            h.spawn(Node { flex_direction: FlexDirection::Column, max_width: px(600), ..default() }).with_children(
                |t| {
                    t.spawn((Text::new("Quando si incontrano sullo stesso nemico"), semi(14.0), soft));
                    let (say, c) = match l.reaction() {
                        Some(r) => (format!("{}: {}", r.name(), r.what()), LAMP),
                        None => ("Questi due non reagiscono".into(), BONE.with_alpha(0.5)),
                    };
                    t.spawn((Text::new(say), semi(21.0), TextColor(c)));
                },
            );
        });
        p.spawn(Node { column_gap: px(16), ..default() }).with_children(|row| {
            for (n, r) in l.rounds.iter().enumerate() {
                let el = l.element(n);
                row.spawn((
                    Node {
                        width: px(258),
                        padding: UiRect { left: px(12), right: px(12), top: px(0), bottom: px(12) },
                        flex_direction: FlexDirection::Column,
                        border: UiRect::top(px(5)),
                        ..default()
                    },
                    BorderColor::all(hue(el)),
                    BackgroundColor(Color::srgba(1.0, 0.97, 0.88, 0.055)),
                ))
                .with_children(|c| {
                    c.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|t| {
                        t.spawn((Text::new(format!("{}", n + 1)), bold(40.0), TextColor(BONE)));
                        t.spawn((
                            Text::new(format!("consumo {:.0}   ricarica {:.0} s", l.cost(n), l.wait(n))),
                            semi(15.0),
                            soft,
                        ));
                    });
                    entry(c, 2 + 3 * n, "Elemento", el.name(), hue(el), 230.0);
                    entry(c, 3 + 3 * n, "Primo attacco", r.slots[0].map_or("", |p| p.name()), BONE, 230.0);
                    c.spawn(Node {
                        padding: UiRect { left: px(16), ..UiRect::vertical(px(5)) },
                        flex_direction: FlexDirection::Column,
                        ..default()
                    })
                    .with_children(|t| {
                        t.spawn((Text::new("Secondo attacco"), semi(14.0), soft));
                        t.spawn((Text::new("da trovare in zona"), semi(20.0), TextColor(BONE.with_alpha(0.38))));
                    });
                    let (name, color) = match r.plague {
                        Some(p) => (p.name(), sore(p).mix(&Color::WHITE, 0.25)),
                        None => ("nessuna", BONE.with_alpha(0.5)),
                    };
                    entry(c, 4 + 3 * n, "Piaga", name, color, 230.0);
                });
            }
        });
        p.spawn((
            Hint,
            Text::new(explain(l, flow.pick)),
            semi(21.0),
            TextColor(BONE),
            Node { width: px(wide), ..default() },
        ));
        p.spawn(Node {
            width: px(wide),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|f| {
            f.spawn((Text::new("Clic per cambiare, tasto destro per tornare indietro di uno"), semi(16.0), soft));
            f.spawn((Row(done), Node { align_items: AlignItems::Center, ..default() })).with_children(|r| {
                r.spawn((
                    Tick(done),
                    Node { width: px(7), height: px(28), margin: UiRect::right(px(14)), ..default() },
                    BackgroundColor(if done == flow.pick { LAMP } else { Color::NONE }),
                ));
                r.spawn((Text::new("FATTO"), bold(32.0), TextColor(if done == flow.pick { LAMP } else { BONE })));
            });
        });
    });
}
