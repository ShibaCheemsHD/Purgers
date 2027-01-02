//! Ciò che si vede mentre si gioca: vita, armi, miracoli, mirino, bussola, obiettivi, avvisi, mappa.
//!
//! Ogni cosa si nota per la forma e per i numeri grandi, non per il pannello che ha attorno: niente targhe, solo strisce
//! basse lungo i bordi. A sinistra il corpo (vita, fiato, ali), in mezzo i miracoli, a destra armi e scorte, in alto dove
//! andare. Ciò che cambia mentre si spara si vede anche attorno al mirino (`Sight`); i pezzi che servono di rado entrano
//! ed escono da sé (`Drawer`).
//!
//! Ogni nodo che cambia ha un nome (`Tag`); `Canvas` lo ritrova e lo aggiorna solo se è diverso da prima.
use super::chart::{self, Place};
use super::flow::{Flow, Stage};
use super::icons::Icon;
use super::opts::{DOS, Do, Opts};
use super::ui::{self, ALARM, BLOOD, BONE, COAL, COLD, GRACE, Kit, LAMP, Panel, SKY, SOOT, Sign, alter, column, free, middle, row};
use super::{Cam, Look, View};
use crate::sim::arms::{DRUM, REFILL, RELOAD, SPARE_DRUM, SPARE_TANK, TANK};
use crate::sim::deck::{SEATS as DECK, Wonder};
use crate::sim::depot::Stop;
use crate::sim::miracle::{PERCH, Sign as Mark};
use crate::sim::nest::{Kind, Nest, STREAK};
use crate::sim::quest::Goal;
use crate::sim::shift::{Phase, REACH, STAY, WAIT};
use crate::sim::swarm::BREAK;
use crate::sim::{Arm, Ev, Mode, Player, Target, World as Sim, matter};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui_render::prelude::MaterialNode;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// Segni sulla bussola, e sopra i posti nel mondo.
const MARKS: usize = 14;
const PINS: usize = 5;
/// Avvisi uno sotto l'altro, per quanti secondi, e nemici speciali di cui si vede lo stato.
const LINES: usize = 2;
const STAND: f32 = 3.5;
const THREATS: usize = 3;
/// Nidi segnati in alto a sinistra.
const NESTS: usize = 8;
/// Segni sulla mappa.
const DOTS: usize = 110;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tag {
    /// Contenitori che si accendono e si spengono a seconda della fase.
    Fight,
    Goal,
    Drill,
    Edges,
    /// Il buio di quando si scende in cantina.
    Hood,
    RackKey(usize),
    Station,
    StationIcon,
    StationText,
    // vita
    Quills,
    Life,
    /// Quanto ha tolto l'ultimo colpo; se no, il tasto della garza quando serve.
    Lost,
    WingBar,
    WingIcon,
    WingWait,
    Spare(usize),
    /// Vita e colpi attorno al mirino.
    Sight,
    // armi
    Mag,
    Reserve,
    ArmBar,
    ArmIcon,
    Racks,
    /// La pressione della Caldaia.
    Press,
    SeatKey(usize),
    Mandate,
    MapTask,
    MapSpare(usize),
    Rack(usize),
    RackIcon(usize),
    // miracoli
    Halo,
    Grace,
    /// I quattro posti: la sede, il segno, i secondi che mancano.
    Seat(usize),
    /// La figura del miracolo, che col mazzo prende il posto del segno: lo stesso accanto al mirino e sulla mappa.
    SeatFigure(usize),
    SeatWait(usize),
    // lancio
    Beat,
    // mirino
    Cross(usize),
    Hit(usize),
    /// Chi arriva da fuori del quadro: due tacche a punta per ogni direzione.
    Rear(usize),
    Low,
    LowBox,
    Streak,
    StreakText,
    StreakBar,
    // in alto
    Compass,
    CompassSkin,
    Point(usize),
    Mark(usize),
    MarkText,
    Pin(usize),
    PinIcon(usize),
    PinText(usize),
    Threat(usize),
    ThreatIcon(usize),
    ThreatName(usize),
    ThreatBar(usize),
    LiftBox,
    LiftTime,
    LiftBar,
    LiftSay,
    // cosa c'è da fare
    Title,
    Task,
    NestDots,
    NestDot(usize),
    NestBox,
    NestIcon,
    Brood,
    BroodBar,
    Line(usize),
    LineText(usize),
    // cosa si può fare qui
    Prompt,
    PromptKey,
    PromptText,
    PromptWarn,
    Tip,
    TipText,
    // schermate intere senza menu
    Down,
    DownTitle,
    DownText,
    DownSpare(usize),
    DownBar,
    Drop,
    DropTitle,
    DropSay,
    // campo prova
    DrillText,
    Matter,
    Fps,
    // mappa
    Map,
    MapImage,
    MapTitle,
    MapMe,
    MapDot(usize),
    MapRound(usize),
    MapRoundWhat(usize),
    MapFigure(usize),
}
/// Dove sta ogni nodo.
#[derive(Resource, Default)]
pub struct Tags(HashMap<Tag, Entity>);

/// La radice, da buttare e rifare quando cambiano i tasti.
#[derive(Component)]
pub struct Root;

#[derive(SystemParam)]
pub struct Canvas<'w, 's> {
    tags: Res<'w, Tags>,
    texts: Query<'w, 's, (&'static mut Text, &'static mut TextColor)>,
    nodes: Query<'w, 's, &'static mut Node>,
    seen: Query<'w, 's, &'static mut Visibility, With<Node>>,
    images: Query<'w, 's, &'static mut ImageNode>,
    skins: Query<'w, 's, &'static MaterialNode<Panel>>,
    backs: Query<'w, 's, &'static mut BackgroundColor>,
    poses: Query<'w, 's, &'static mut UiTransform>,
    panels: ResMut<'w, Assets<Panel>>,
    kit: Res<'w, Kit>,
}
impl Canvas<'_, '_> {
    fn id(&self, t: Tag) -> Entity {
        self.tags.0.get(&t).copied().unwrap_or(Entity::PLACEHOLDER)
    }
    fn say(&mut self, t: Tag, s: impl AsRef<str>, c: Color) {
        let Ok((mut text, mut color)) = self.texts.get_mut(self.id(t)) else { return };
        if text.0 != s.as_ref() {
            text.0 = s.as_ref().into();
        }
        color.set_if_neq(TextColor(c));
    }
    fn show(&mut self, t: Tag, on: bool) {
        if let Ok(mut v) = self.seen.get_mut(self.id(t)) {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    /// Come `show`, ma da spento non occupa posto.
    fn keep(&mut self, t: Tag, on: bool) {
        self.node(t, |n| n.display = if on { Display::Flex } else { Display::None });
    }
    fn node(&mut self, t: Tag, f: impl FnOnce(&mut Node)) {
        let Ok(mut n) = self.nodes.get_mut(self.id(t)) else { return };
        let mut new = n.clone();
        f(&mut new);
        n.set_if_neq(new);
    }
    fn skin(&mut self, t: Tag, f: impl FnOnce(&mut Panel)) {
        if let Ok(h) = self.skins.get(self.id(t)) {
            alter(&mut self.panels, &h.0, f);
        }
    }
    /// Un miracolo: la sua figura.
    fn figure(&mut self, t: Tag, w: Wonder, c: Color) {
        self.skin(t, |s| {
            let l = c.to_linear();
            (s.base, s.dial.y) = (vec4(l.red, l.green, l.blue, l.alpha), w as u8 as f32);
        });
    }
    fn icon(&mut self, t: Tag, i: Icon, c: Color) {
        let image = self.kit.image(i, 0.0, c);
        let Ok(mut n) = self.images.get_mut(self.id(t)) else { return };
        if n.image != image {
            n.image = image;
        }
        if n.color != c {
            n.color = c;
        }
    }
    fn back(&mut self, t: Tag, c: Color) {
        if let Ok(mut b) = self.backs.get_mut(self.id(t)) {
            b.set_if_neq(BackgroundColor(c));
        }
    }
    fn pose(&mut self, t: Tag, p: UiTransform) {
        if let Ok(mut q) = self.poses.get_mut(self.id(t)) {
            q.set_if_neq(p);
        }
    }
}

// --------------------------------------------------------------------------------------------- la costruzione

struct Build<'a> {
    kit: Kit,
    panels: &'a mut Assets<Panel>,
    tags: &'a mut HashMap<Tag, Entity>,
    opts: Opts,
}
impl Build<'_> {
    fn put(&mut self, p: &mut ChildSpawnerCommands, t: Tag, b: impl Bundle) -> Entity {
        let id = p.spawn(b).id();
        self.tags.insert(t, id);
        id
    }
    fn head(&mut self, p: &mut ChildSpawnerCommands, t: Tag, size: f32, c: Color) {
        let b = (self.kit.head("", size, c), ui::shade());
        self.put(p, t, b);
    }
    fn say(&mut self, p: &mut ChildSpawnerCommands, t: Tag, size: f32, c: Color) {
        // sotto le lettere piccole un'ombra larga come quella dei titoli sembra una cancellatura
        let shade = TextShadow { offset: Vec2::splat(1.1), ..ui::shade() };
        let b = (self.kit.say("", size, c), shade);
        self.put(p, t, b);
    }
    /// Scritte a inchiostro sullo smalto: grandi, e da leggere.
    fn ink(&mut self, p: &mut ChildSpawnerCommands, t: Tag, size: f32) {
        let b = self.kit.head("", size, COAL);
        self.put(p, t, b);
    }
    fn icon(&mut self, p: &mut ChildSpawnerCommands, t: Tag, i: Icon, size: f32, c: Color) {
        let b = self.kit.icon(i, size, c);
        self.put(p, t, b);
    }
    /// La figura di un miracolo: quale, e di che colore, lo dice l'aggiornamento.
    fn figure(&mut self, p: &mut ChildSpawnerCommands, t: Tag, size: f32, force: Color) {
        let skin = self.skin(Panel::figure(Wonder::Hand, BONE, force));
        self.put(p, t, (skin, Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() }));
    }
    fn skin(&mut self, p: Panel) -> MaterialNode<Panel> {
        MaterialNode(self.panels.add(p))
    }
    /// Un contenitore, e ciò che ci sta dentro.
    fn group(
        &mut self,
        p: &mut ChildSpawnerCommands,
        t: Option<Tag>,
        b: impl Bundle,
        f: impl FnOnce(&mut Self, &mut ChildSpawnerCommands),
    ) {
        let mut e = p.spawn(b);
        if let Some(t) = t {
            self.tags.insert(t, e.id());
        }
        e.with_children(|c| f(self, c));
    }
    fn key(&mut self, p: &mut ChildSpawnerCommands, name: &str, size: f32) {
        self.kit.key(p, self.panels, name, size, BONE);
    }
}
fn full() -> Node {
    free(|n| (n.width, n.height) = (percent(100), percent(100)))
}
/// Una fascia larga tutto lo schermo, col contenuto in mezzo.
fn across(f: impl FnOnce(&mut Node)) -> Node {
    free(|n| {
        n.width = percent(100);
        n.justify_content = JustifyContent::Center;
        f(n);
    })
}

/// Costruisce tutto, e lo rifà quando chi gioca sposta un tasto.
pub fn setup(
    mut cmd: Commands,
    kit: Res<Kit>,
    opts: Res<Opts>,
    mut panels: ResMut<Assets<Panel>>,
    mut tags: ResMut<Tags>,
    old: Query<Entity, With<Root>>,
    mut keys: Local<Option<[KeyCode; DOS]>>,
) {
    if super::prova::bare() {
        return;
    }
    if keys.replace(opts.keys) == Some(opts.keys) {
        return;
    }
    old.iter().for_each(|e| cmd.entity(e).despawn());
    tags.0.clear();
    let mut b = Build { kit: kit.clone(), panels: &mut panels, tags: &mut tags.0, opts: *opts };
    cmd.spawn((Root, full())).with_children(|p| {
        let skin = b.skin(Panel::edges());
        b.put(p, Tag::Edges, (skin, full(), Visibility::Hidden));
        b.put(p, Tag::Hood, (full(), BackgroundColor(Color::NONE)));
        b.group(p, Some(Tag::Fight), (full(), Visibility::Hidden), |b, p| {
            // in basso si scurisce appena: i numeri si leggono anche con la carne chiara dei nemici dietro
            let dark = |a: f32, at: f32| ColorStop::new(Color::srgba(0.004, 0.006, 0.005, a), percent(at));
            let fall = LinearGradient::to_top(vec![dark(0.55, 0.0), dark(0.26, 50.0), dark(0.0, 100.0)]);
            p.spawn((
                free(|n| (n.bottom, n.width, n.height) = (px(0), percent(100), px(120))),
                BackgroundGradient::from(fall),
            ));
            life(b, p);
            arms(b, p);
            halo(b, p);
            aim(b, p);
        });
        b.group(p, Some(Tag::Goal), (full(), Visibility::Hidden), |b, p| {
            tasks(b, p);
            top(b, p);
            hands(b, p);
        });
        b.group(p, Some(Tag::Drill), (full(), Visibility::Hidden), |b, p| {
            let node = free(|n| (n.right, n.top, n.width) = (px(24), px(110), px(330)));
            b.group(p, None, node, |b, p| b.say(p, Tag::DrillText, 17.0, BONE));
            b.group(p, None, across(|n| n.bottom = px(150)), |b, p| b.say(p, Tag::Matter, 18.0, BONE));
        });
        b.group(p, None, free(|n| (n.right, n.top) = (px(12), px(6))), |b, p| b.say(p, Tag::Fps, 16.0, COLD));
        chart_page(&mut b, p);
        falls(&mut b, p);
    });
}

/// In basso a sinistra, il corpo: la sagoma dell'angelo dice quali parti sono ferite, i rotoli quante garze restano; sotto il fiato, le ali e
/// i ricambi.
fn life(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let at = free(|n| (n.left, n.bottom, n.width, n.justify_content) = (px(16), px(28), px(92), JustifyContent::End));
    b.group(p, None, at, |b, p| b.head(p, Tag::Life, 56.0, BONE));
    let at = free(|n| (n.left, n.bottom) = (px(24), px(132)));
    b.group(p, None, at, |b, p| b.head(p, Tag::Lost, 30.0, ALARM));
    let at = free(|n| {
        (n.left, n.bottom, n.width, n.column_gap) = (px(120), px(14), px(322), px(8));
        n.align_items = AlignItems::Center;
    });
    b.group(p, None, at, |b, p| {
        b.icon(p, Tag::WingIcon, Icon::Wing, 26.0, SKY);
        // il fiato: una tacca per ogni scatto che ci sta dentro
        let skin = b.skin(Panel::bar(SKY, 4));
        b.put(p, Tag::WingBar, (skin, Node { width: px(184), height: px(12), ..default() }));
        b.head(p, Tag::WingWait, 20.0, COLD);
        let node = Node { margin: UiRect::left(auto()), column_gap: px(1), ..default() };
        b.group(p, None, node, |b, p| {
            for k in 0..crate::sim::shift::SPARES as usize {
                b.icon(p, Tag::Spare(k), Icon::Spare, 24.0, BONE);
            }
        });
    });
    let skin = b.skin(Panel::quills());
    let wing = free(|n| (n.left, n.bottom, n.width, n.height) = (px(112), px(34), px(340), px(96)));
    b.put(p, Tag::Quills, (skin, wing));
}

/// In basso a destra: l'arma in mano e i colpi, e le scorte che si possono chiamare. Le altre armi entrano dal bordo
/// quando si cambia.
fn arms(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let at = free(|n| {
        (n.right, n.bottom) = (px(24), px(9));
        (n.flex_direction, n.align_items, n.row_gap) = (FlexDirection::Column, AlignItems::End, px(4));
    });
    b.group(p, None, at, |b, p| {
        b.group(p, Some(Tag::Racks), (row(5.0), UiTransform::IDENTITY), |b, p| {
            for (k, arm) in Arm::KIT.into_iter().enumerate() {
                let skin = b.skin(Panel::sign(1.0));
                let node = Node { column_gap: px(6), ..middle(66.0, 33.0) };
                b.group(p, Some(Tag::Rack(k)), (skin, node), |b, p| {
                    b.ink(p, Tag::RackKey(k), 17.0);
                    b.icon(p, Tag::RackIcon(k), arm.icon(), 29.0, COAL);
                });
            }
        });
        b.group(p, Some(Tag::Station), row(7.0), |b, p| {
            b.key(p, b.opts.say(Do::Supply), 23.0);
            b.icon(p, Tag::StationIcon, Icon::Drop, 24.0, COLD);
            b.say(p, Tag::StationText, 18.0, COLD);
        });
        b.group(p, None, row(14.0), |b, p| {
            b.icon(p, Tag::ArmIcon, Icon::Boiler, 58.0, BONE);
            b.group(p, None, Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }, |b, p| {
                b.head(p, Tag::Mag, 62.0, BONE);
                b.head(p, Tag::Reserve, 30.0, COLD);
            });
        });
        for (t, c, h) in [(Tag::ArmBar, LAMP, 15.0), (Tag::Press, ALARM, 9.0)] {
            let skin = b.skin(Panel::bar(c, 0));
            b.put(p, t, (skin, Node { width: px(250), height: px(h), ..default() }));
        }
    });
}

/// I miracoli in fila, e sotto la Grazia larga quanto loro: lato di una sede, spazio tra due (quella scelta cresce di
/// `PICK` e non deve toccare le vicine), tubi.
const SEAT: f32 = 62.0;
const GAP: f32 = 15.0;
const PICK: f32 = 1.24;
const TUBES: usize = 20;
/// La corteccia che copre la vita.
const MOSS: Color = Color::srgb(0.56, 0.86, 0.36);
fn halo(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let wide = SEAT * DECK as f32 + GAP * (DECK as f32 - 1.0);
    let at = across(|n| (n.bottom, n.column_gap, n.align_items) = (px(12), px(10), AlignItems::End));
    b.group(p, None, at, |b, p| {
        let side = |end| Node { width: px(56), justify_content: end, ..default() };
        b.group(p, None, side(JustifyContent::End), |b, p| b.key(p, b.opts.say(Do::Halo), 25.0));
        b.group(p, None, Node { width: px(wide), ..column(7.0) }, |b, p| {
            b.group(p, None, Node { justify_content: JustifyContent::Center, ..row(GAP) }, |b, p| {
                // la quinta, per un miracolo in prestito, c'è solo quando serve
                for k in 0..=DECK {
                    let skin = b.skin(Panel::socket());
                    b.group(p, Some(Tag::Seat(k)), (skin, Node { flex_shrink: 0.0, ..middle(SEAT, SEAT) }, UiTransform::IDENTITY), |b, p| {
                        b.figure(p, Tag::SeatFigure(k), 38.0, GRACE);
                        let over = Node { position_type: PositionType::Absolute, ..middle(SEAT, SEAT) };
                        b.group(p, None, over, |b, p| b.head(p, Tag::SeatWait(k), 27.0, BONE));
                        // il tasto che lo sceglie, all'orlo
                        let node = free(|n| (n.left, n.top) = (px(0), px(-6)));
                        let text = (b.kit.head(ui::trigger(k), 20.0, LAMP), ui::shade(), node);
                        b.put(p, Tag::SeatKey(k), text);
                    });
                }
            });
            let skin = b.skin(Panel::tubes(TUBES));
            b.put(p, Tag::Halo, (skin, Node { width: px(wide), height: px(21), ..default() }));
        });
        b.group(p, None, side(JustifyContent::Start), |b, p| b.head(p, Tag::Grace, 28.0, LAMP));
    });
    // nel lancio, sotto il mirino: il nome e la Grazia di quello che partirebbe
    b.group(p, None, across(|n| (n.top, n.margin.top) = (percent(50), px(74))), |b, p| {
        b.head(p, Tag::Beat, 27.0, BONE)
    });
}
fn aim(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let mid = || free(|n| (n.left, n.top) = (percent(50), percent(50)));
    let edge = || Outline::new(px(1.2), px(0), Color::srgba(0.0, 0.0, 0.0, 0.65));
    for k in 0..5 {
        b.put(p, Tag::Cross(k), (mid(), BackgroundColor(BONE), edge()));
    }
    for k in 0..4 {
        b.put(p, Tag::Hit(k), (mid(), BackgroundColor(Color::NONE), UiTransform::IDENTITY));
    }
    for k in 0..2 * REARS {
        b.put(p, Tag::Rear(k), (mid(), BackgroundColor(Color::NONE), edge(), UiTransform::IDENTITY, Visibility::Hidden));
    }
    let skin = b.skin(Panel::sight());
    let ring = Node { margin: UiRect::new(px(-66), px(0), px(-66), px(0)), ..mid() };
    b.put(p, Tag::Sight, (skin, Node { width: px(132), height: px(132), ..ring }));
    b.group(p, None, across(|n| (n.top, n.margin.top) = (percent(50), px(74))), |b, p| {
        // sulla carne chiara dei nidi l'arancio da solo non si legge
        let skin = b.skin(Panel::plate(0.80));
        let node = Node { padding: UiRect::new(px(12), px(13), px(2), px(5)), ..default() };
        b.group(p, Some(Tag::LowBox), (skin, node), |b, p| b.head(p, Tag::Low, 21.0, ALARM));
    });
    // le chiazze chiuse di fila, e quanto resta per la prossima
    let at = free(|n| {
        (n.right, n.top) = (px(30), px(60));
        (n.flex_direction, n.align_items) = (FlexDirection::Column, AlignItems::End);
    });
    b.group(p, Some(Tag::Streak), (at, Visibility::Hidden, UiTransform::IDENTITY), |b, p| {
        b.head(p, Tag::StreakText, 54.0, BONE);
        let say = b.kit.head("IN A ROW", 20.0, LAMP);
        p.spawn((say, ui::shade()));
        let skin = b.skin(Panel::bar(LAMP, 0));
        b.put(p, Tag::StreakBar, (skin, Node { width: px(84), height: px(11), ..default() }));
    });
}

/// In alto a sinistra: il mandato entra quando cambia e se ne va; nel nido resta solo quanto manca.
fn tasks(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let at = free(|n| {
        (n.left, n.top, n.width) = (px(22), px(18), px(400));
        (n.flex_direction, n.row_gap) = (FlexDirection::Column, px(9));
    });
    b.group(p, None, at, |b, p| {
        // scritto sulla stola, che entra dal bordo dello schermo
        b.group(p, Some(Tag::Mandate), (column(2.0), UiTransform::IDENTITY), |b, p| {
            let skin = b.skin(Panel::sash());
            let node = Node {
                height: px(52),
                align_self: AlignSelf::Start,
                align_items: AlignItems::Center,
                margin: UiRect::left(px(-40)),
                padding: UiRect::new(px(40), px(42), px(0), px(2)),
                flex_shrink: 0.0,
                ..default()
            };
            b.group(p, None, (skin, node), |b, p| {
                let text = (b.kit.head("", 23.0, COAL), TextLayout::no_wrap());
                b.put(p, Tag::Title, text);
            });
            b.say(p, Tag::Task, 18.0, BONE);
        });
        // i nidi della zona: spenti quelli ancora da pulire
        b.group(p, Some(Tag::NestDots), row(5.0), |b, p| {
            for k in 0..NESTS {
                b.icon(p, Tag::NestDot(k), Icon::Womb, 29.0, COLD);
            }
        });
        // il nido in cui si è: le gole che restano
        b.group(p, Some(Tag::NestBox), row(10.0), |b, p| {
            b.icon(p, Tag::NestIcon, Icon::Womb, 46.0, chart::FOUL);
            b.group(p, None, column(3.0), |b, p| {
                b.group(p, None, row(8.0), |b, p| {
                    let skin = b.skin(Panel::bar(chart::FOUL, 0));
                    b.put(p, Tag::BroodBar, (skin, Node { width: px(180), height: px(13), ..default() }));
                    b.say(p, Tag::Brood, 18.0, BONE);
                });
            });
        });
        let skin = b.skin(Panel::plate(0.80));
        let node = Node { max_width: px(320), padding: UiRect::new(px(13), px(14), px(7), px(10)), ..default() };
        b.group(p, Some(Tag::Tip), (skin, node), |b, p| b.say(p, Tag::TipText, 17.5, BONE));
    });
}

fn top(b: &mut Build, p: &mut ChildSpawnerCommands) {
    b.group(p, Some(Tag::Compass), (across(|n| n.top = px(8)), Visibility::Hidden), |b, p| {
        b.group(p, None, Node { width: px(TAPE), height: px(38), ..default() }, |b, p| {
            let skin = b.skin(Panel::compass());
            b.put(p, Tag::CompassSkin, (skin, free(|n| (n.width, n.height, n.top) = (percent(100), px(34), px(0)))));
            for k in 0..4 {
                let id = b.kit.say(["N", "O", "S", "E"][k], 16.0, BONE);
                b.put(p, Tag::Point(k), (id, ui::shade(), free(|n| n.top = px(6))));
            }
            for k in 0..MARKS {
                let icon = b.kit.icon(Icon::Site, 24.0, BONE);
                let id = b.put(p, Tag::Mark(k), icon);
                p.commands().entity(id).insert(free(|n| (n.top, n.width, n.height) = (px(4), px(24), px(24))));
            }
            // appeso alla rotaia: ciò che si sta guardando
            b.group(p, None, across(|n| n.top = px(35)), |b, p| b.say(p, Tag::MarkText, 19.0, BONE));
        });
    });
    // sotto la bussola: il montacarichi in arrivo, poi i nemici speciali, poi gli avvisi
    let at = across(|n| {
        (n.top, n.align_items, n.flex_direction) = (px(74), AlignItems::Center, FlexDirection::Column);
        (n.row_gap, n.justify_content) = (px(6), JustifyContent::Start);
    });
    b.group(p, None, at, |b, p| {
        b.group(p, Some(Tag::LiftBox), Node { align_items: AlignItems::Center, ..column(1.0) }, |b, p| {
            b.group(p, None, row(6.0), |b, p| {
                let icon = b.kit.icon(Icon::Lift, 31.0, SKY);
                p.spawn(icon);
                b.head(p, Tag::LiftTime, 32.0, SKY);
                let skin = b.skin(Panel::bar(SKY, 0));
                b.put(p, Tag::LiftBar, (skin, Node { width: px(170), height: px(13), ..default() }));
            });
            b.say(p, Tag::LiftSay, 19.0, BONE);
        });
        for k in 0..THREATS {
            b.group(p, Some(Tag::Threat(k)), row(6.0), |b, p| {
                b.icon(p, Tag::ThreatIcon(k), Icon::Hoarder, 32.0, chart::FOUL);
                b.group(p, None, column(0.0), |b, p| {
                    b.say(p, Tag::ThreatName(k), 18.5, BONE);
                    let skin = b.skin(Panel::bar(chart::FOUL, 0));
                    b.put(p, Tag::ThreatBar(k), (skin, Node { width: px(240), height: px(12), ..default() }));
                });
            });
        }
        for k in 0..LINES {
            let skin = b.skin(Panel::plate(0.80));
            let node = Node { padding: UiRect::new(px(15), px(15), px(3), px(6)), max_width: px(720), ..default() };
            b.group(p, Some(Tag::Line(k)), (skin, node, UiTransform::IDENTITY), |b, p| {
                b.head(p, Tag::LineText(k), 20.5, BONE)
            });
        }
    });
    for k in 0..PINS {
        let node = free(|n| {
            (n.width, n.flex_direction, n.align_items) = (px(80), FlexDirection::Column, AlignItems::Center);
        });
        b.group(p, Some(Tag::Pin(k)), (node, Visibility::Hidden), |b, p| {
            b.icon(p, Tag::PinIcon(k), Icon::Site, 27.0, BONE);
            b.say(p, Tag::PinText(k), 16.5, BONE);
        });
    }
}

/// Ciò che si può fare qui: il tasto da premere, o il pezzo che si ha davanti.
fn hands(b: &mut Build, p: &mut ChildSpawnerCommands) {
    b.group(p, None, across(|n| n.bottom = px(150)), |b, p| {
        let skin = b.skin(Panel::plate(0.88));
        let node = Node { padding: UiRect::new(px(12), px(17), px(8), px(10)), ..row(11.0) };
        b.group(p, Some(Tag::Prompt), (skin, node), |b, p| {
            b.group(p, Some(Tag::PromptKey), Node::default(), |b, p| b.key(p, b.opts.say(Do::Use), 31.0));
            b.group(p, None, column(0.0), |b, p| {
                b.head(p, Tag::PromptText, 22.0, BONE);
                b.say(p, Tag::PromptWarn, 17.5, COLD);
            });
        });
    });
}

fn chart_page(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let mid = Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..full() };
    b.group(p, Some(Tag::Map), (mid, Visibility::Hidden, GlobalZIndex(6)), |b, p| {
        let (skin, rod) = (b.skin(Panel::plate(1.0)), b.skin(Panel::rod()));
        let node = Node { padding: UiRect::new(px(50), px(52), px(40), px(62)), column_gap: px(28), ..default() };
        b.group(p, None, (skin, node), |b, p| {
            p.spawn((rod, free(|n| (n.left, n.right, n.top, n.height) = (px(-26), px(-26), px(-22), px(42)))));
            let side = Node { width: px(620), height: px(620), overflow: Overflow::clip(), ..default() };
            b.group(p, Some(Tag::MapImage), (ImageNode::default(), side), |b, p| {
                for k in 0..DOTS {
                    let icon = b.kit.icon(Icon::Site, 30.0, BONE);
                    let id = b.put(p, Tag::MapDot(k), icon);
                    p.commands().entity(id).insert(dot(30.0));
                }
                let icon = b.kit.icon(Icon::Me, 30.0, BONE);
                let id = b.put(p, Tag::MapMe, icon);
                p.commands().entity(id).insert((dot(30.0), UiTransform::IDENTITY));
            });
            b.group(p, None, Node { width: px(400), ..column(10.0) }, |b, p| {
                b.group(p, None, row(12.0), |b, p| {
                    b.head(p, Tag::MapTitle, 34.0, BONE);
                    b.group(p, None, row(2.0), |b, p| {
                        for k in 0..crate::sim::shift::SPARES as usize {
                            b.icon(p, Tag::MapSpare(k), Icon::Spare, 30.0, BONE);
                        }
                    });
                });
                b.say(p, Tag::MapTask, 19.0, LAMP);
                for k in 0..DECK {
                    b.group(p, None, Node { align_items: AlignItems::Start, ..row(12.0) }, |b, p| {
                        b.figure(p, Tag::MapFigure(k), 58.0, LAMP);
                        b.group(p, None, Node { width: px(340), ..column(0.0) }, |b, p| {
                            b.head(p, Tag::MapRound(k), 21.0, BONE);
                            b.say(p, Tag::MapRoundWhat(k), 17.0, COLD);
                        });
                    });
                }
                let legend = Node { column_gap: px(18), row_gap: px(6), flex_wrap: FlexWrap::Wrap, ..default() };
                b.group(p, None, Node { margin: UiRect::top(px(8)), ..legend }, |b, p| {
                    for (icon, c, what) in [
                        (Icon::Me, BONE, "you"),
                        (Icon::Womb, chart::FOUL, "nest"),
                        (Icon::Womb, GRACE, "purified"),
                        (Icon::Lift, SKY, "lift"),
                        (Icon::Crate, BONE, "ammo crate"),
                        (Icon::Site, BONE, "unexplored"),
                        (Icon::Check, COLD, "explored"),
                    ]
                    .into_iter()
                    {
                        b.group(p, None, row(6.0), |b, p| {
                            let (icon, say) = (b.kit.icon(icon, 24.0, c), b.kit.say(what, 17.0, COLD));
                            p.spawn(icon);
                            p.spawn(say);
                        });
                    }
                    let say = b.kit.say("in orange: your objective", 17.0, LAMP);
                    p.spawn(say);
                });
                b.group(p, None, Node { margin: UiRect::top(px(8)), ..row(8.0) }, |b, p| {
                    b.key(p, b.opts.say(Do::Map), 24.0);
                    let say = b.kit.say("closes the map. The shift goes on meanwhile", 17.0, COLD);
                    p.spawn(say);
                });
            });
        });
    });
}
/// Un segno centrato sul punto dove si mette.
fn dot(size: f32) -> Node {
    free(|n| {
        (n.width, n.height) = (px(size), px(size));
        n.margin = UiRect { left: px(-size * 0.5), top: px(-size * 0.5), ..default() };
    })
}

/// Caduto, e in caduta: due momenti in cui non si comanda niente, e serve sapere che cosa succede.
fn falls(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let mid = || Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_direction: FlexDirection::Column,
        row_gap: px(10),
        ..full()
    };
    let dark = BackgroundColor(Color::srgba(0.03, 0.0, 0.0, 0.55));
    b.group(p, Some(Tag::Down), (mid(), dark, Visibility::Hidden, GlobalZIndex(5)), |b, p| {
        b.head(p, Tag::DownTitle, 86.0, ALARM);
        b.head(p, Tag::DownText, 28.0, BONE);
        b.group(p, None, row(8.0), |b, p| {
            for k in 0..crate::sim::shift::SPARES as usize {
                b.icon(p, Tag::DownSpare(k), Icon::Spare, 52.0, BONE);
            }
        });
        let skin = b.skin(Panel::bar(LAMP, 0));
        b.put(p, Tag::DownBar, (skin, Node { width: px(330), height: px(17), ..default() }));
    });
    // sopra al velo bianco, che copre l'arrivo
    b.group(p, Some(Tag::Drop), (mid(), Visibility::Hidden, GlobalZIndex(30)), |b, p| {
        let skin = b.skin(Panel::plate(0.86));
        let node = Node {
            padding: UiRect::new(px(40), px(42), px(16), px(22)),
            align_items: AlignItems::Center,
            margin: UiRect::top(px(700)),
            ..column(4.0)
        };
        b.group(p, None, (skin, node), |b, p| {
            b.head(p, Tag::DropTitle, 50.0, BONE);
            b.say(p, Tag::DropSay, 23.0, BONE);
        });
    });
}

// ------------------------------------------------------------------------------------------- l'aggiornamento

/// Cose che durano un attimo.
#[derive(Default)]
pub struct Brief {
    hit: f32,
    kill: f32,
    /// Vita e Grazia com'erano un attimo fa.
    life: f32,
    flash: f32,
    /// Cartuccia che non si è potuta lanciare, e da quanto.
    empty: (usize, f32),
    /// Da quanto ogni cartuccia è tornata pronta.
    fresh: [f32; DECK + 1],
    /// Si è appena sparato a vuoto, o preso una scorta.
    dry: f32,
    fill: f32,
    /// Una chiazza è appena saltata via.
    patch: f32,
    lines: Vec<(String, Color, f32)>,
    epoch: u32,
    fps: (f32, u32, u32),
    /// Metri fatti e suggerimento in vista, da quanto è stato seguito.
    walked: f32,
    was: Vec3,
    done: Option<(usize, f32)>,
    /// Suggerimento in corso, e da quanto.
    tip: (usize, f32),
    racks: Drawer,
    /// Gli archi attorno al mirino: vita e colpi.
    hurt: Drawer,
    shot: Drawer,
    mandate: Drawer,
    /// Com'erano l'arma in mano e il mandato, per accorgersi che cambiano.
    held: Option<Arm>,
    told: String,
    /// Chi arriva da destra, da dietro, da sinistra: quanto si vede, da che angolo, quanto è acceso.
    rear: [Vec3; REARS],
}

/// Un pezzo dell'HUD che entra quando serve, resta un poco e poi esce dal bordo.
#[derive(Default)]
struct Drawer {
    /// Secondi che restano, e quanto è entrato: 0 fuori, 1 al suo posto.
    left: f32,
    at: f32,
}
impl Drawer {
    /// Con `want` resta aperto ancora per `stay` secondi. Entra in fretta ed esce piano.
    fn pull(&mut self, want: bool, stay: f32, dt: f32) -> f32 {
        self.left = if want { stay } else { (self.left - dt).max(0.0) };
        let (to, pace) = if self.left > 0.0 { (1.0, 16.0) } else { (0.0, 7.0) };
        self.at += (to - self.at) * (1.0 - (-pace * dt).exp());
        if (to - self.at).abs() < 0.004 {
            self.at = to;
        }
        self.at
    }
}

/// Quanti colpi restano: nel caricatore, quanti ce ne stanno, e di riserva se non sono infiniti.
struct Stock {
    mag: u32,
    size: u32,
    spare: Option<u32>,
}
fn stock(p: &Player, arm: Arm) -> Option<Stock> {
    let spare = |n: u32| (!p.kit.endless).then_some(n);
    match arm {
        Arm::Boiler => Some(Stock { mag: p.kit.tank, size: TANK, spare: spare(p.kit.spare_tank) }),
        Arm::Punch => Some(Stock { mag: p.kit.drum, size: DRUM, spare: spare(p.kit.spare_drum) }),
        _ => None,
    }
}

/// Da quanto in su il rotolo di sporco si dà per pieno.
const FULL: f32 = 0.98;

/// Lo schermo di riferimento: a queste misure ogni numero qui sopra è un pixel.
const SCREEN: Vec2 = vec2(1600.0, 900.0);

pub fn fit(window: Single<&Window, With<bevy::window::PrimaryWindow>>, opts: Res<Opts>, mut ui: ResMut<UiScale>) {
    let s = (window.size() / SCREEN).min_element() * opts.scale();
    let s = s.clamp(0.3, 4.0);
    if (ui.0 - s).abs() > 0.001 {
        ui.0 = s;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut c: Canvas,
    view: Res<View>,
    look: Res<Look>,
    flow: Res<Flow>,
    time: Res<Time>,
    mut opts: ResMut<Opts>,
    ui: Res<UiScale>,
    cam: Single<(&Camera, &Transform), With<Cam>>,
    mut b: Local<Brief>,
) {
    let dt = time.delta_secs();
    let sim = &view.sim;
    let p = &sim.players[0];
    if b.epoch != view.epoch {
        *b = Brief { epoch: view.epoch, life: p.hp, was: p.pos, fresh: [9.0; DECK + 1], ..default() };
    }
    let live = flow.live();
    let down = sim.shift.as_ref().and_then(|s| s.down);
    let riding = sim.shift.as_ref().is_some_and(|s| s.riding());
    let dove = sim.players[0].leap.is_some_and(|l| l.flies());
    let fight = live && !dove && matches!(flow.stage, Stage::Shift | Stage::Range);
    let map = look.map && live && flow.stage == Stage::Shift;
    c.show(Tag::Fight, fight && down.is_none() && !riding && !map);
    // chi balla non legge: lo schermo resta pulito
    c.show(Tag::Goal, live && !map && down.is_none() && !look.rig.free);
    c.show(Tag::Drill, live && flow.stage == Stage::Range);
    c.show(Tag::Edges, fight && down.is_none());
    // resta nero un momento, poi si sbuca
    c.back(Tag::Hood, Color::srgba(0.0, 0.0, 0.0, (p.dark * 1.7).min(1.0)));
    c.show(Tag::Map, map && down.is_none());
    c.show(Tag::Down, live && down.is_some());
    c.show(Tag::Drop, flow.stage == Stage::Drop && flow.t > if flow.range { 0.4 } else { 1.5 } && flow.dive <= 0.0);

    events(&view, &mut b, dt);
    b.fps.0 += dt;
    b.fps.1 += 1;
    if b.fps.0 > 0.5 {
        b.fps = (0.0, 0, (b.fps.1 as f32 / b.fps.0).round() as u32);
    }
    let fps = if opts.frames() { format!("{} fps", b.fps.2) } else { String::new() };
    c.say(Tag::Fps, fps, COLD);

    drop_page(&mut c, &flow);
    if !live {
        return;
    }
    let places = if flow.stage == Stage::Shift { chart::places(sim) } else { vec![] };
    if fight {
        body(&mut c, p, &look, &opts, &mut b, dt);
        weapon(&mut c, p, &look, &mut b, &opts, dt);
        station(&mut c, sim);
        streak(&mut c, sim, p, &b);
        rounds(&mut c, sim, p, &mut b, dt);
        cross(&mut c, p, &look, &b, &opts);
        behind(&mut c, sim, p, &look, &mut b, dt);
    }
    goals(&mut c, sim, &flow, p, &mut b, dt);
    let size = cam.0.logical_viewport_size().unwrap_or(SCREEN) / ui.0;
    compass(&mut c, &places, p, &look, &opts, flow.stage == Stage::Shift && !riding);
    pins(&mut c, &places, p, cam.0, cam.1, size, riding || sim.shift.is_none());
    lift(&mut c, sim, p);
    threats(&mut c, sim, p, flow.stage == Stage::Range);
    feed(&mut c, &b, p.halo.open.is_some());
    prompt(&mut c, sim, &flow, p);
    tips(&mut c, sim, &flow, p, &look, &mut opts, &mut b, dt);
    if flow.stage == Stage::Range {
        drill(&mut c, sim, &look);
    }
    if let Some(t) = down {
        fallen(&mut c, sim, t);
    }
    if map {
        chart_update(&mut c, sim, &places, p, &look, &b.told);
    }
}

fn events(view: &View, b: &mut Brief, dt: f32) {
    for t in [&mut b.hit, &mut b.kill, &mut b.flash, &mut b.empty.1, &mut b.dry, &mut b.fill, &mut b.patch] {
        *t = (*t - dt).max(0.0);
    }
    for l in &mut b.lines {
        l.2 += dt;
    }
    b.lines.retain(|l| l.2 < STAND);
    let mut line = |s: String, c: Color| {
        // lo stesso avviso ripetuto si rinnova, non si accumula
        b.lines.retain(|l| l.0 != s);
        b.lines.insert(0, (s, c, 0.0));
        b.lines.truncate(LINES);
    };
    let range = view.sim.shift.is_none();
    for e in &view.pending {
        match e {
            Ev::Label(s) => line(s.clone(), BONE),
            Ev::Note(s) if range => line(s.clone(), COLD),
            Ev::Miracle(Mark::Empty(k)) => b.empty = (*k, 0.45),
            Ev::Tracer { hit: true, .. } | Ev::Cut(_) => b.hit = 0.12,
            Ev::Severed(_) => b.hit = 0.25,
            Ev::Died(..) => b.kill = 0.40,
            Ev::Hurt => b.flash = 0.35,
            Ev::Dry => b.dry = 0.6,
            Ev::Patch { .. } => b.patch = 0.25,
            Ev::Supplied(_) => b.fill = 1.2,
            _ => {}
        }
    }
}

/// Fuori dallo schermo di `far` pixel quando è chiuso, al suo posto quando è aperto.
fn slide(c: &mut Canvas, t: Tag, at: f32, far: Vec2) {
    c.show(t, at > 0.0);
    let off = far * (1.0 - at);
    c.pose(t, UiTransform::from_translation(Val2::px(off.x, off.y)));
}

fn body(c: &mut Canvas, p: &Player, look: &Look, opts: &Opts, b: &mut Brief, dt: f32) {
    // la vita persa resta un attimo come brace, poi segue
    b.life =
        if p.hp > b.life || p.since_hurt > 0.5 { b.life + (p.hp - b.life) * (1.0 - (-6.0 * dt).exp()) } else { b.life };
    let hp = p.hp / 100.0;
    let was = b.life.max(p.hp) / 100.0;
    let low = if p.bark > 0.0 { 0.0 } else { ((0.38 - hp) / 0.06).clamp(0.0, 1.0) };
    c.skin(Tag::Quills, |s| {
        let [legs, arms, torso, head] = p.hurt.part;
        s.more = vec4(legs, arms, torso, head);
        s.dial.y = (1.0 - p.since_hurt / 0.3).clamp(0.0, 1.0);
        let wrap = p.hurt.mend.map_or(0.0, |t| t / crate::sim::hurt::MEND);
        // a metà la garza è già spesa, ma si finisce di srotolare quella
        (s.dial.z, s.dial.w) = (p.hurt.gauze as f32 + (wrap > 0.5) as u8 as f32, wrap);
        s.base = if p.bark > 0.0 { MOSS } else { BONE }.to_linear().to_vec4();
    });
    // al colpo il numero sobbalza
    // la corteccia si somma: finché c'è, numero e penne sono verdi
    let tone = if p.bark > 0.0 { MOSS } else if low > 0.0 { ALARM } else { BONE };
    c.say(Tag::Life, format!("{:.0}", (p.hp + p.bark).ceil()), tone);
    c.pose(Tag::Life, UiTransform::from_scale(Vec2::splat(1.0 + 0.22 * (b.flash / 0.35).powi(2))));
    let broken = p.hurt.part.iter().any(|k| *k >= 1.0);
    let (say, tone) = match p.since_hurt {
        t if t < 1.4 && p.hurt.last >= 0.5 => (format!("-{:.0}", p.hurt.last), ALARM.with_alpha(((1.4 - t) / 0.5).min(1.0))),
        _ if p.hurt.mend.is_some() => ("Wrapping".into(), LAMP),
        _ if hp >= 0.5 && !broken => (String::new(), BONE),
        _ if p.hurt.gauze == 0 => ("No gauze: call the station".into(), COLD),
        _ => (format!("{}  heal", opts.say(Do::Mend)), LAMP),
    };
    c.say(Tag::Lost, say, tone);
    // a secco resta rossa finché non si può di nuovo correre
    let (breath, spent) = (p.kit.breath, p.kit.spent);
    c.skin(Tag::WingBar, |s| {
        s.dial.y = breath;
        // un lampo quando una schivata all'ultimo ridà fiato
        s.hue(if spent { ALARM } else if p.kit.since_clean < 0.6 { LAMP } else { SKY });
    });
    // l'ala accesa vuol dire che si può volare; se no, tra quanto
    let left = (crate::sim::fly::PEACE - p.since_hurt).ceil();
    c.icon(Tag::WingIcon, Icon::Wing, if left > 0.0 { COLD.with_alpha(0.55) } else { LAMP });
    c.say(Tag::WingWait, if left > 0.0 { format!("{left:.0}") } else { String::new() }, COLD);
    // attorno al mirino la vita si vede quando cala, e resta finché è poca
    let see = b.hurt.pull(p.since_hurt < 0.3 || low > 0.0, 2.2, dt);
    let see = if p.halo.open.is_some() { 0.0 } else { see };
    c.skin(Tag::Sight, |s| {
        (s.dial.z, s.more.y) = (hp, see);
        s.base = if low > 0.0 { ALARM } else { BONE }.to_linear().to_vec4();
    });
    let right = Quat::from_rotation_y(look.yaw) * Vec3::X;
    let fwd = Quat::from_rotation_y(look.yaw) * Vec3::NEG_Z;
    let side = vec2(p.bite.dot(right), -p.bite.dot(fwd));
    // più toglie, più si vede: un morso è un guizzo sul bordo, una mazzata copre un lato intero
    let hard = (0.35 + p.hurt.last / 28.0).min(1.0);
    let near = (1.0 - p.since_hurt / 1.6).clamp(0.0, 1.0);
    c.skin(Tag::Edges, |s| {
        s.dial.y = (1.0 - p.since_hurt / 0.9).max(0.0) * hard;
        s.dial.z = ((0.38 - hp) / 0.38).clamp(0.0, 1.0);
        s.more = vec4(side.x, side.y, if side.length() > 0.1 { near } else { 0.0 }, hard);
    });
}

/// Tra quanto si può chiamare la stazione di rifornimento.
fn supply(sim: &Sim) -> (String, Color) {
    let s = &sim.station;
    match s.coming {
        Some((_, t)) => (format!("Lands in {:.0}", t.ceil()), ALARM),
        None if s.wait > 0.0 => {
            let t = s.wait.ceil() as u32;
            (format!("{}:{:02}", t / 60, t % 60), COLD)
        }
        None => ("Ready".into(), LAMP),
    }
}
fn station(c: &mut Canvas, sim: &Sim) {
    c.keep(Tag::Station, sim.shift.is_some());
    let (say, tone) = supply(sim);
    c.icon(Tag::StationIcon, Icon::Drop, tone);
    c.say(Tag::StationText, say, tone);
}
/// Le chiazze di sporco chiuse una dopo l'altra: si vede dalla seconda, e si spegne quando scade il tempo.
fn streak(c: &mut Canvas, sim: &Sim, p: &Player, b: &Brief) {
    let (n, left) = sim.streak;
    c.show(Tag::Streak, n > 1 && p.halo.open.is_none());
    c.say(Tag::StreakText, n.to_string(), if b.patch > 0.0 { LAMP } else { BONE });
    c.skin(Tag::StreakBar, |s| s.dial.y = left / STREAK);
    // più la fila è lunga più è grande, e a ogni chiazza dà un colpo
    let big = 1.0 + 0.05 * n.min(8) as f32 + 0.35 * (b.patch / 0.25).powi(2);
    c.pose(Tag::Streak, UiTransform::from_scale(Vec2::splat(big)));
}
fn weapon(c: &mut Canvas, p: &Player, look: &Look, b: &mut Brief, opts: &Opts, dt: f32) {
    let k = &p.kit;
    let arm = look.arm;
    let dry = |a: Arm| stock(p, a).is_some_and(|s| s.mag == 0 && s.spare == Some(0));
    // finita un'arma, si accende quella con cui andare avanti
    let next = Arm::KIT.into_iter().position(|a| a != arm && !dry(a)).filter(|_| dry(arm));
    for (i, a) in Arm::KIT.into_iter().enumerate() {
        let on = a == arm;
        let dry = dry(a);
        let call = if next == Some(i) { 0.35 + b.dry } else { 0.0 };
        c.skin(Tag::Rack(i), |s| s.glow.w = if on { 1.0 } else { call.min(0.9) });
        let ink = if on { COAL } else { SOOT };
        c.say(Tag::RackKey(i), (i + 1).to_string(), ink);
        c.icon(Tag::RackIcon(i), a.icon(), if dry { BLOOD } else { ink });
    }
    // le altre armi si vedono quando si cambia, e quando quella in mano è a secco
    let new = b.held.replace(arm) != Some(arm);
    let at = b.racks.pull(new || next.is_some(), 1.8, dt);
    slide(c, Tag::Racks, at, vec2(280.0, 0.0));
    let busy = k.reload > 0.0;
    c.icon(Tag::ArmIcon, arm.icon(), if busy { LAMP } else { BONE });
    // la pressione conta solo quando sale
    c.show(Tag::Press, !matches!(arm, Arm::Punch | Arm::Scraper) && k.press > 0.03);
    c.skin(Tag::Press, |s| {
        s.dial.y = k.press;
        s.hue(if k.press > 0.75 { ALARM } else { LAMP });
    });
    let left = stock(p, arm);
    let mut low = String::new();
    match &left {
        Some(s) => {
            let few = s.mag * 4 <= s.size;
            let tone = match s.mag {
                0 => ALARM,
                _ if few => LAMP,
                _ => BONE,
            };
            c.say(Tag::Mag, s.mag.to_string(), tone);
            let (rest, tone) = match s.spare {
                None => (String::new(), COLD),
                Some(n) if b.fill > 0.0 => (format!("/{n}"), LAMP),
                Some(n) => (format!("/{n}"), if n == 0 { ALARM } else { COLD }),
            };
            c.say(Tag::Reserve, rest, tone);
            if s.mag == 0 && s.spare == Some(0) {
                low = match next.map(|i| (i + 1, Arm::KIT[i])) {
                    Some((n, Arm::Scraper)) => format!("NO AMMO: {n} SCRAPER"),
                    Some((n, Arm::Punch)) => format!("NO AMMO: {n} PUNCH"),
                    Some((n, _)) => format!("NO AMMO: {n} BOILER"),
                    None => "NO AMMO".into(),
                };
            } else if few && !busy && s.spare != Some(0) {
                low = format!("{}  RELOAD", opts.say(Do::Reload));
            }
        }
        None => {
            c.say(Tag::Mag, "", BONE);
            c.say(Tag::Reserve, "", COLD);
        }
    }
    let roll = k.push.as_ref().map(|r| r.load);
    if let Some(v) = roll {
        c.say(Tag::Mag, format!("{:.0}", v * 100.0), if v >= FULL { LAMP } else { BONE });
        c.say(Tag::Reserve, "%", COLD);
    }
    let quiet = p.halo.open.is_some() || p.halo.last.is_some_and(|l| l.1 < 0.8);
    c.keep(Tag::LowBox, !quiet && !low.is_empty());
    c.say(Tag::Low, if quiet { "" } else { &low }, if low.starts_with("NO AMMO") { ALARM } else { LAMP });
    // ricarica, colpi rimasti o rotolo: sempre la stessa barra sotto il numero
    let (v, cells, color) = match (arm, &left) {
        (Arm::Punch, _) if busy => (1.0 - k.reload / RELOAD, 0, BONE),
        (_, Some(_)) if busy => (1.0 - k.reload / REFILL, 0, BONE),
        (Arm::Punch, Some(s)) => (s.mag as f32 / s.size as f32, s.size, LAMP),
        (_, Some(s)) => (s.mag as f32 / s.size as f32, 0, LAMP),
        _ if roll.is_some() => (roll.unwrap_or(0.0), 0, LAMP),
        _ => (0.0, 0, SKY),
    };
    c.keep(Tag::ArmBar, left.is_some() || roll.is_some());
    // attorno al mirino: i colpi mentre si spara, la ricarica mentre si carica
    let want = busy || roll.is_some() || left.is_some() && (p.cd > 0.0 || b.dry > 0.0 || v <= 0.25);
    let see = if p.halo.open.is_some() { 0.0 } else { b.shot.pull(want, 1.2, dt) };
    let tone = if !busy && left.is_some() && v <= 0.25 { ALARM } else { color };
    c.skin(Tag::Sight, |s| {
        (s.dial.y, s.more.x) = (v, see);
        s.hue(tone);
    });
    c.skin(Tag::ArmBar, |s| {
        (s.dial.y, s.more.x) = (v, cells as f32);
        s.hue(color);
    });
}

fn rounds(c: &mut Canvas, sim: &Sim, p: &Player, b: &mut Brief, dt: f32) {
    let h = &p.halo;
    let open = h.open.is_some();
    let no = b.empty.1 > 0.0;
    // scelto un miracolo, lampeggia ciò che costa
    let cost = if open && h.ready(h.pick) { h.cost(h.pick) / 100.0 } else { 0.0 };
    c.skin(Tag::Halo, |s| (s.dial.y, s.dial.z) = (h.grace / 100.0, cost));
    c.say(Tag::Grace, format!("{:.0}", h.grace.floor()), if no && h.left(b.empty.0) <= 0.0 { ALARM } else { LAMP });
    c.keep(Tag::Seat(DECK), h.loan);
    for k in 0..h.seats() {
        let wait = h.left(k);
        let ready = h.ready(k);
        b.fresh[k] = if ready { b.fresh[k] + dt } else { 0.0 };
        let done = 1.0 - (wait / h.rest(k)).clamp(0.0, 1.0);
        let just = h.last.is_some_and(|l| l.0 == k && l.1 < 0.35);
        let refused = no && b.empty.0 == k;
        c.skin(Tag::Seat(k), |s| {
            // pronta = accesa, con un lampo quando torna. Se no un quadrante che si riempie: in ricarica coi secondi, e
            // senza secondi è la Grazia che manca
            s.dial.y = if wait > 0.0 { done } else { (h.grace / h.cost(k)).min(0.998) };
            s.glow.w = if ready { 1.0 } else { 0.0 };
            s.more.x = match () {
                _ if refused || just => 0.5,
                _ if ready => 0.7 * (1.0 - b.fresh[k] / 0.5).max(0.0),
                _ => 0.0,
            };
        });
        let tone = match () {
            _ if ready && open && h.pick != k => BONE.with_alpha(0.45),
            _ if ready => BONE,
            // manca la Grazia, non il tempo
            _ if wait <= 0.0 => COLD.with_alpha(0.55),
            _ => COLD.with_alpha(0.16),
        };
        let tone = if refused { ALARM } else { tone };
        let w = h.at(k);
        c.figure(Tag::SeatFigure(k), w, tone);
        c.say(Tag::SeatWait(k), if wait > 0.0 { format!("{:.0}", wait.ceil()) } else { String::new() }, BONE);
        // nel lancio quello scelto cresce verso l'alto: non tocca la Grazia né i vicini
        let on = open && h.pick == k;
        let (size, up) = if on { (PICK, SEAT * (1.0 - PICK) * 0.5) } else { (1.0, 0.0) };
        c.pose(Tag::Seat(k), UiTransform { scale: Vec2::splat(size), ..UiTransform::from_translation(Val2::px(0.0, up)) });
        c.show(Tag::SeatKey(k), open);
    }
    let k = h.pick;
    let (say, tone) = match () {
        _ if no && h.left(b.empty.0) > 0.0 => ("STILL RECHARGING".into(), ALARM),
        _ if no && h.grace < h.cost(b.empty.0) => ("NOT ENOUGH GRACE".into(), ALARM),
        _ if no && h.at(b.empty.0) == Wonder::Lazarus => ("NEEDS MORE REMAINS".into(), ALARM),
        _ if no => ("NOT THERE".into(), ALARM),
        _ if p.leap.is_some_and(|l| l.aloft().is_some()) => {
            let left = p.leap.and_then(|l| l.aloft()).unwrap_or(0.0);
            (format!("CLICK WHERE TO FALL  {:.0}", left.min(PERCH).ceil()), LAMP)
        }
        _ if !open => (String::new(), BONE),
        _ if h.left(k) > 0.0 => (format!("{}  IN {:.0} S", h.chosen().card().name, h.left(k).ceil()), COLD),
        _ if h.chosen() == Wonder::Lazarus && h.ready(k) => match sim.muster(0) {
            Some((_, tall)) => (format!("{:.1} METRE SOLDIER  {:.0}", tall, h.cost(k)), BONE),
            None => ("WALK OVER ENEMY REMAINS".into(), LAMP),
        },
        _ => (format!("{}  {:.0}", h.chosen().card().name, h.cost(k)), if h.ready(k) { BONE } else { ALARM }),
    };
    c.say(Tag::Beat, say, tone);
}

fn cross(c: &mut Canvas, p: &Player, look: &Look, b: &Brief, opts: &Opts) {
    let ready = 1.0 - (p.cd / look.arm.pause()).clamp(0.0, 1.0);
    let gap = if p.aim { 4.0 } else { 9.0 }
        + if matches!(look.arm, Arm::Punch) { (1.0 - ready) * 16.0 } else { p.cd.max(0.0) * 40.0 };
    // mentre si lancia un miracolo il mirino è l'aureola
    let color = if p.halo.open.is_some() { Color::NONE } else { opts.cross() };
    for k in 0..5 {
        let l = 9.0;
        let (x, y, w, h) = match k {
            0 => (-1.2, -1.2, 2.4, 2.4),
            1 => (-gap - l, -1.2, l, 2.4),
            2 => (gap, -1.2, l, 2.4),
            3 => (-1.2, -gap - l, 2.4, l),
            _ => (-1.2, gap, 2.4, l),
        };
        c.node(Tag::Cross(k), |n| {
            n.margin = UiRect { left: px(x), top: px(y), ..default() };
            (n.width, n.height) = (px(w), px(h));
        });
        c.back(Tag::Cross(k), color);
        c.show(Tag::Cross(k), p.halo.open.is_none());
    }
    // colpito: quattro tacche in diagonale; ucciso: più lunghe e rosse
    let (on, long, tone) = match () {
        _ if b.kill > 0.0 => (true, 16.0, ALARM),
        _ if b.hit > 0.0 => (true, 9.0, BONE),
        _ => (false, 9.0, BONE),
    };
    for k in 0..4 {
        c.show(Tag::Hit(k), on);
        if !on {
            continue;
        }
        let a = FRAC_PI_4 + k as f32 * PI * 0.5;
        let far = 12.0 + long * 0.5 + if b.kill > 0.0 { (0.40 - b.kill) * 26.0 } else { 0.0 };
        let at = Vec2::from_angle(a) * far;
        c.node(Tag::Hit(k), |n| {
            n.margin = UiRect { left: px(at.x - long * 0.5), top: px(at.y - 1.5), ..default() };
            (n.width, n.height) = (px(long), px(3));
        });
        c.back(Tag::Hit(k), tone);
        c.pose(Tag::Hit(k), UiTransform::from_rotation(Rot2::radians(a)));
    }
}

/// Quante direzioni si segnalano insieme: destra, dietro, sinistra. Di più sarebbe un cerchio rosso che non dice niente.
const REARS: usize = 3;
/// Chi sta per colpire da dove non si vede. In terza persona bastava la telecamera; da questi occhi serve un segno.
/// Conta solo chi ha già visto chi gioca ed è vicino: uno per direzione, il più pericoloso.
fn stalkers(sim: &Sim, me: Vec3) -> Vec<(Vec3, f32, bool)> {
    use crate::sim::{Mode, flayed, flea, hoarder, mind::Mood, otre, wheel};
    let mut all: Vec<(Vec3, f32, bool)> = vec![];
    let mut add = |at: Vec3, far: f32, hot: bool| {
        let d = at.distance(me);
        if d < far {
            all.push((at, 1.0 - d / far, hot));
        }
    };
    for e in sim.pack.iter().filter(|e| e.mode == Mode::Fight && e.pool > 0.0 && e.mind.mood == Mood::Hunt) {
        use flayed::Act::*;
        let spits = matches!(e.act, Spit(_));
        add(e.pos, if spits { 30.0 } else { 9.0 }, spits || matches!(e.act, Raise(_) | Stab { .. } | Coil | Leap { .. }));
    }
    for e in sim.fleas.iter().filter(|e| e.mode == Mode::Fight && e.mind.mood == Mood::Hunt) {
        use flea::Act::*;
        add(e.pos, 7.0, matches!(e.act, Crouch { bite: true, .. } | Hop { bite: true }));
    }
    for e in sim.hoard.iter().filter(|e| e.mode == Mode::Fight && e.pool > 0.0) {
        use hoarder::Act::*;
        let hurls = matches!(e.act, Hurl(_));
        add(e.pos, if hurls { 40.0 } else { 15.0 }, hurls || matches!(e.act, Slam { .. }));
    }
    for e in sim.otri.iter().filter(|e| e.mode == Mode::Fight && e.pool > 0.0) {
        add(e.pos, 14.0, matches!(e.act, otre::Act::Dive(_) | otre::Act::Swell));
    }
    for e in sim.wheels.iter().filter(|e| e.mode == Mode::Fight && e.pool > 0.0) {
        add(e.pos, 26.0, matches!(e.act, wheel::Act::Roll));
    }
    all
}
fn behind(c: &mut Canvas, sim: &Sim, p: &Player, look: &Look, b: &mut Brief, dt: f32) {
    // il bordo del quadro, meno un poco: chi si vede di striscio non ha bisogno di segni
    let edge = ((look.lens * 0.5).tan() * 16.0 / 9.0).atan() - 0.06;
    let on = look.first && p.halo.open.is_none();
    let mut worst = [(0.0f32, 0.0f32, false); REARS];
    for (at, near, hot) in if on { stalkers(sim, p.pos) } else { vec![] } {
        let a = off(p, look, at);
        if a.abs() < edge {
            continue;
        }
        let k = if a.abs() > 2.25 { 1 } else if a > 0.0 { 0 } else { 2 };
        let much = near + hot as i32 as f32;
        if much > worst[k].0 {
            worst[k] = (much, a, hot);
        }
    }
    for k in 0..REARS {
        let (much, a, hot) = worst[k];
        let r = &mut b.rear[k];
        let seen = r.x > 0.02;
        r.x += ((much > 0.0) as i32 as f32 - r.x) * (1.0 - (-dt * if much > 0.0 { 18.0 } else { 7.0 }).exp());
        if much > 0.0 {
            // gira per la via più corta, o passando dietro farebbe tutto il giro
            r.y = if seen { r.y + crate::sim::wrap(a - r.y) * (1.0 - (-dt * 14.0).exp()) } else { a };
            r.z += (0.35 * much.min(1.0) + if hot { 0.65 } else { 0.0 } - r.z) * (1.0 - (-dt * 16.0).exp());
        }
        let r = b.rear[k];
        for s in 0..2 {
            let t = Tag::Rear(2 * k + s);
            c.show(t, r.x > 0.02);
            if r.x <= 0.02 {
                continue;
            }
            // chi colpisce adesso: più grande, più vicino al mirino, rosso pieno
            let side = s as f32 * 2.0 - 1.0;
            let (long, wide) = (30.0 + 18.0 * r.z, 8.0 + 4.0 * r.z);
            // fuori dall'arco che dice da dove è arrivato il colpo
            let far = 196.0 - 22.0 * r.z;
            let turn = Rot2::radians(r.y);
            let at = turn * vec2(side * long * 0.40, long * 0.26 - far);
            c.node(t, |n| {
                n.margin = UiRect { left: px(at.x - long * 0.5), top: px(at.y - wide * 0.5), ..default() };
                (n.width, n.height) = (px(long), px(wide));
            });
            c.back(t, BONE.mix(&ALARM, (r.z * 1.6).min(1.0)).with_alpha(r.x * (0.70 + 0.30 * r.z)));
            c.pose(t, UiTransform::from_rotation(turn * Rot2::radians(side * 0.58)));
        }
    }
}

/// Il nido di cui si vede lo stato: il più vicino tra quelli svegli.
fn here<'a>(sim: &'a Sim, p: &Player) -> Option<&'a Nest> {
    let off = |n: &Nest| -n.inside(p.pos);
    let near = sim.nests.iter().filter(|n| n.awake && n.pure.is_none() && off(n) < 12.0);
    near.min_by(|a, b| off(a).total_cmp(&off(b)))
}
/// Ciò da cui nascono i nemici di un nido: quanti ne restano, quanti erano.
fn brood(n: &Nest) -> (usize, usize) {
    (n.alive(), n.throats.len())
}

/// L'obiettivo in una riga, e a che punto è.
fn duty(sim: &Sim, s: &crate::sim::shift::Shift) -> (String, String) {
    let (goal, posts) = (s.quest.goal, s.quest.posts.len());
    let going = s.quest.busy().is_some();
    let done = s.quest.count();
    match goal {
        Goal::Purge => {
            let left: usize = sim.nests.iter().filter(|n| n.kind == Kind::Womb && !n.lone()).map(|n| n.alive()).sum();
            (goal.name().into(), format!("Close every throat in it: {left} to go"))
        }
        Goal::Close => {
            let pure = sim.nests.iter().filter(|n| !n.lone() && n.pure.is_some()).count();
            (format!("{}: {pure} of 2", goal.name()), "Any two will do. Do not stop halfway".into())
        }
        Goal::Hold if going => (goal.name().into(), "Keep them off it, and do not leave".into()),
        Goal::Hold => (goal.name().into(), "Reach the beacon and light it".into()),
        Goal::Belfry if going => (goal.name().into(), "Hold until the choir ends".into()),
        Goal::Belfry => (goal.name().into(), "Get ready, then ring the bell".into()),
        Goal::Souls => (format!("{}: {done} of {posts}", goal.name()), "Open the cages, keep them off the souls".into()),
        Goal::Plant => (format!("{}: {done} of {posts}", goal.name()), "Plant them, keep them off until armed".into()),
        Goal::Ashes => (format!("{}: {done} of {posts}", goal.name()), "Tear down every work they have grown".into()),
        Goal::Raze if going => (goal.name().into(), "Stay close until it goes off".into()),
        Goal::Raze => (goal.name().into(), "Reach it and plant the charge at its foot".into()),
        Goal::Raid if s.quest.done => ("Run for the lift".into(), "The zone is waking up".into()),
        Goal::Raid => (goal.name().into(), "Get in quietly and plant the charge".into()),
        Goal::Mother if going => ("GET OUT".into(), "It all comes down with the charge".into()),
        Goal::Mother => (goal.name().into(), "Take the charge to the bottom of the nest".into()),
        Goal::Hunt => {
            let Some(h) = &sim.soil.hulk else { return (goal.name().into(), String::new()) };
            if h.heart < 1.0 {
                ("Destroy the core".into(), format!("{:.0}% left", (h.heart * 100.0).ceil()))
            } else if sim.soil.aboard(sim.players[0].pos) {
                ("Find the core".into(), "Flesh can be dug, bone plates can't".into())
            } else {
                ("Kill the First Draft".into(), "Get in through the mouth or climb the tail".into())
            }
        }
    }
}

fn goals(c: &mut Canvas, sim: &Sim, flow: &Flow, p: &Player, b: &mut Brief, dt: f32) {
    let (title, task): (String, String) = match (flow.stage, &sim.shift) {
        (Stage::Depot, _) => {
            match flow.errand() {
                Some(what) => {
                    let next = if flow.crash.is_some() { "Gather on the golden seal to take off" } else { "Choose where to land, on the map" };
                    (what, format!("{}. {}. {next}", flow.zone.goal().name(), flow.sky()))
                }
                None => ("Cathedral".into(), format!("Pick a mission on the war map, under the dome. {} obols, {} medals", flow.ledger.bank, flow.ledger.medals)),
            }
        }
        (Stage::Shift, Some(s)) => match s.phase {
            _ if s.quest.lost.is_some() => ("Mission failed".into(), "Hold on, we are pulling you out".into()),
            Phase::Work if s.quest.done && s.quest.goal != Goal::Raid => ("Call the lift".into(), "Objective complete. Stay if you want the extra pay".into()),
            Phase::Work => duty(sim, s),
            Phase::Called(_) if vec2(p.pos.x, p.pos.z).distance(s.zone.lift) > STAY => ("Back to the pad".into(), String::new()),
            Phase::Called(_) => ("Hold the pad".into(), String::new()),
            _ => ("Going up".into(), String::new()),
        },
        _ => ("Test range".into(), String::new()),
    };
    c.say(Tag::Title, &title, COAL);
    c.say(Tag::Task, task, BONE);
    // si legge quando cambia, poi lascia libero lo schermo: resta sulla mappa. Nel deposito non si combatte, e resta
    let new = b.told != title;
    if new {
        b.told = title;
    }
    // la piazzola la racconta già il conto del montacarichi
    let called = sim.shift.as_ref().is_some_and(|s| matches!(s.phase, Phase::Called(_) | Phase::Here(_)));
    let stay = new && !called || flow.stage == Stage::Depot;
    let at = b.mandate.pull(stay, 6.0, dt);
    c.keep(Tag::Mandate, at > 0.0 && flow.sheet != super::flow::Sheet::Table && !flow.walk);
    slide(c, Tag::Mandate, at, vec2(-330.0, 0.0));
    c.keep(Tag::NestDots, flow.stage == Stage::Shift);
    for k in 0..NESTS {
        let n = sim.nests.get(k).filter(|n| !n.lone());
        c.keep(Tag::NestDot(k), n.is_some());
        if let Some(n) = n {
            c.icon(Tag::NestDot(k), n.kind.icon(), if n.pure.is_some() { GRACE } else { COLD });
        }
    }
    for k in 0..crate::sim::shift::SPARES as usize {
        let left = sim.shift.as_ref().map_or(0, |s| s.spares as usize);
        c.keep(Tag::Spare(k), sim.shift.is_some());
        c.icon(Tag::Spare(k), Icon::Spare, if k < left { BONE } else { COLD.with_alpha(0.25) });
    }
    let n = here(sim, p);
    c.keep(Tag::NestBox, n.is_some());
    if let Some(n) = n {
        let (alive, all) = brood(n);
        c.icon(Tag::NestIcon, n.kind.icon(), chart::FOUL);
        let say = if alive > 0 { format!("{alive} throats") } else { "All closed".into() };
        let say = if alive == 1 { "1 throat".into() } else { say };
        c.say(Tag::Brood, say, if alive > 0 { BONE } else { COLD });
        c.skin(Tag::BroodBar, |s| (s.dial.y, s.more.x) = (alive as f32 / all.max(1) as f32, all as f32));
    }
}

/// Quanti giri di orizzonte stanno nel nastro.
const SPAN: f32 = 0.42;
const TAPE: f32 = 480.0;

/// Di quanto girarsi per guardare un punto, in radianti, positivo a destra.
fn off(p: &Player, look: &Look, at: Vec3) -> f32 {
    let d = at - p.pos;
    crate::sim::wrap(look.yaw - (-d.x).atan2(-d.z))
}
fn compass(c: &mut Canvas, all: &[Place], p: &Player, look: &Look, opts: &Opts, on: bool) {
    let on = on && opts.compass();
    c.show(Tag::Compass, on);
    if !on {
        return;
    }
    c.skin(Tag::CompassSkin, |s| (s.dial.y, s.dial.z) = ((-look.yaw / TAU).rem_euclid(1.0), SPAN));
    let put = |a: f32| (0.5 + a / TAU / SPAN) * TAPE;
    for k in 0..4 {
        let a = crate::sim::wrap(look.yaw - k as f32 * PI * 0.5);
        let x = put(a);
        c.show(Tag::Point(k), (26.0..TAPE - 34.0).contains(&x));
        c.node(Tag::Point(k), |n| n.left = px(x - 5.0));
    }
    let mut near: Option<(f32, String)> = None;
    let seen: Vec<&Place> = all.iter().filter(|q| q.at.distance(p.pos) < q.seen).take(MARKS).collect();
    for k in 0..MARKS {
        let Some(q) = seen.get(k) else {
            c.show(Tag::Mark(k), false);
            continue;
        };
        let far = (q.at - p.pos).with_y(0.0).length();
        c.show(Tag::Mark(k), far > q.near);
        let a = off(p, look, q.at);
        // chi è fuori dal nastro resta appoggiato al bordo dalla parte giusta
        let x = put(a).clamp(28.0, TAPE - 28.0);
        let edge = put(a) != x;
        c.node(Tag::Mark(k), |n| {
            let s = if edge { 18.0 } else { 24.0 };
            (n.left, n.top, n.width, n.height) = (px(x - s * 0.5), px(if edge { 7.0 } else { 4.0 }), px(s), px(s));
        });
        c.icon(Tag::Mark(k), q.icon, if edge { q.color.with_alpha(0.75) } else { q.color });
        if far > q.near && a.abs() < 0.16 && near.as_ref().is_none_or(|n| a.abs() < n.0) {
            let pure = if q.done { ", purified" } else { "" };
            near = Some((a.abs(), format!("{}{pure}   {far:.0} m", q.name)));
        }
    }
    c.say(Tag::MarkText, near.map_or(String::new(), |n| n.1), BONE);
}

/// I segni sopra i posti, nel mondo: solo quelli che si hanno davanti.
fn pins(c: &mut Canvas, all: &[Place], p: &Player, cam: &Camera, at: &Transform, size: Vec2, off: bool) {
    let half = size * 0.5;
    let tan = cam.clip_from_view().y_axis.y.recip();
    let mut taken: Vec<Vec2> = vec![];
    // durante un lancio i segni lasciano libero il mirino e ciò che ci sta sotto
    let clear = if p.halo.open.is_some() { 150.0 } else { 74.0 };
    // dal cielo contano solo i posti grandi: l'obiettivo, i nidi, il montacarichi
    let fall = matches!(p.leap, Some(crate::sim::miracle::Leap::Fall { .. }));
    let mut all = all.iter().filter(|q| !off && !q.done && !(fall && q.seen < f32::MAX));
    for k in 0..PINS {
        let spot = all.find_map(|q| {
            let far = (q.at - p.pos).with_y(0.0).length();
            if far < q.near || far > q.seen {
                return None;
            }
            let high = if q.near > 6.0 { 5.0 } else { 2.0 };
            let v = at.rotation.inverse() * (q.at + Vec3::Y * high - at.translation);
            let s = vec2(v.x, -v.y) / (-v.z).max(0.1) / tan * half.y;
            let s = vec2(s.x, s.y.clamp(-half.y + 150.0, half.y - 160.0));
            // non sopra la bussola, non sopra il mirino
            let open = v.z < 0.0 && s.x.abs() < half.x - 80.0 && s.length() > clear;
            (open && taken.iter().all(|t| (t.x - s.x).abs() > 66.0 || (t.y - s.y).abs() > 50.0)).then_some((q, s, far))
        });
        c.show(Tag::Pin(k), spot.is_some());
        let Some((q, s, far)) = spot else { continue };
        taken.push(s);
        let dim = if far > 90.0 { 0.65 } else { 1.0 };
        c.icon(Tag::PinIcon(k), q.icon, q.color.with_alpha(dim));
        c.say(Tag::PinText(k), format!("{far:.0} m"), q.color.with_alpha(dim));
        c.node(Tag::Pin(k), |n| (n.left, n.top) = (px(half.x + s.x - 40.0), px(half.y + s.y - 24.0)));
    }
}

fn lift(c: &mut Canvas, sim: &Sim, p: &Player) {
    let clock = |t: f32| format!("{}:{:02}", t.ceil() as u32 / 60, t.ceil() as u32 % 60);
    let shown = sim.shift.as_ref().and_then(|s| {
        let far = vec2(p.pos.x, p.pos.z).distance(s.zone.lift);
        Some(match s.phase {
            Phase::Called(t) if far > STAY => (clock(t), 1.0 - t / s.wait(), "Stopped: get back to the pad", ALARM),
            Phase::Called(t) => (clock(t), 1.0 - t / s.wait(), "Hold the pad", SKY),
            Phase::Here(t) => ("Landed".into(), t / crate::sim::shift::HOLD, "Step on and stay on", SKY),
            // il faro che arde, l'anima che sale
            Phase::Work => {
                let (at, left, long, reach) = s.quest.busy()?;
                let away = (p.pos - at).with_y(0.0).length() > reach;
                let say = match (away, s.quest.goal) {
                    (_, Goal::Mother) => "Until it blows",
                    (true, _) => "Stopped: get back there",
                    (_, Goal::Hold) => "Hold the beacon",
                    (_, Goal::Belfry) => "Until the choir ends",
                    (_, Goal::Souls) => "The soul is rising",
                    (_, Goal::Plant) => "The charge is arming",
                    _ => "The charge is about to blow",
                };
                (clock(left), 1.0 - left / long, say, if away { ALARM } else { LAMP })
            }
            _ => return None,
        })
    });
    c.keep(Tag::LiftBox, shown.is_some());
    let Some((time, v, say, tone)) = shown else { return };
    c.say(Tag::LiftTime, time, tone);
    c.say(Tag::LiftSay, say, BONE);
    c.skin(Tag::LiftBar, |s| {
        s.dial.y = v;
        s.hue(tone);
    });
}

/// I nemici che chiedono attenzione: rigattieri, riti, portali.
fn threats(c: &mut Canvas, sim: &Sim, p: &Player, range: bool) {
    let mut all: Vec<(Icon, String, f32)> = vec![];
    // quanto manca a perdere la missione: sta sempre per prima, appena comincia a salire
    if let Some(s) = sim.shift.as_ref().filter(|s| !s.quest.done && s.quest.lost.is_none() && s.quest.doom > 0.01) {
        all.push((Icon::Horde, s.quest.goal.doom().0.into(), s.quest.doom.min(1.0)));
    }
    if let Some(r) = sim.rite.as_ref().filter(|r| !r.broken && r.mark.cut > 0.0) {
        all.push((Icon::Portal, "Flea rite: break the stakes".into(), r.mark.cut));
    }
    for q in sim.portals.iter().filter(|q| q.alive) {
        // piena = anello intatto, vuota = si chiude
        let hold = ((q.weakest() - BREAK) / (1.0 - BREAK)).clamp(0.0, 1.0);
        all.push((Icon::Portal, "Portal: break the ring".into(), hold));
    }
    for h in sim.hoard.iter().filter(|h| range || h.pos.distance(p.pos) < 28.0) {
        let how = match h.load() {
            0 => "Hoarder, no armour".into(),
            1 => "Hoarder, 1 piece of armour".into(),
            n => format!("Hoarder, {n} pieces of armour"),
        };
        all.push((Icon::Hoarder, how, h.pool.clamp(0.0, 1.0)));
    }
    for k in 0..THREATS {
        c.keep(Tag::Threat(k), k < all.len());
        let Some((icon, name, v)) = all.get(k) else { continue };
        c.icon(Tag::ThreatIcon(k), *icon, chart::FOUL);
        c.say(Tag::ThreatName(k), name, BONE);
        c.skin(Tag::ThreatBar(k), |s| s.dial.y = *v);
    }
}

fn feed(c: &mut Canvas, b: &Brief, cast: bool) {
    for k in 0..LINES {
        // nel lancio, sotto il mirino, ci sono i miracoli: resta solo l'avviso più nuovo
        let l = b.lines.get(k).filter(|_| k == 0 || !cast);
        c.keep(Tag::Line(k), l.is_some());
        let Some((say, tone, t)) = l else { continue };
        // arriva in fretta, se ne va piano
        let show = (t / 0.12).min(1.0) * ((STAND - t) / 0.5).clamp(0.0, 1.0);
        c.say(Tag::LineText(k), say, tone.with_alpha(show * if k == 0 { 1.0 } else { 0.7 }));
        c.skin(Tag::Line(k), |s| (s.base.w, s.dial.w) = (0.80 * show, k as f32));
        let slide = -14.0 * (1.0 - (t / 0.12).min(1.0)).powi(2);
        c.pose(Tag::Line(k), UiTransform::from_translation(Val2::px(0.0, slide)));
    }
}

fn prompt(c: &mut Canvas, sim: &Sim, flow: &Flow, p: &Player) {
    let far = |s: &crate::sim::shift::Shift| vec2(p.pos.x, p.pos.z).distance(s.zone.lift);
    let near = sim.near_box(0).filter(|_| flow.stage == Stage::Shift && p.hp > 0.0).map(|k| sim.boxes[k].station);
    let full = p.kit.spare_tank >= p.kit.most().0 && p.kit.spare_drum >= p.kit.most().1;
    let post = sim.shift.as_ref().filter(|_| flow.stage == Stage::Shift && p.hp > 0.0).filter(|s| s.near_post(p.pos).is_some());
    let boon = sim.shift.as_ref().filter(|_| flow.stage == Stage::Shift && p.hp > 0.0).and_then(|s| Some(&s.boons[s.near_boon(p.pos)?]));
    let house = sim.shift.as_ref().filter(|_| flow.stage == Stage::Shift && p.hp > 0.0).and_then(|s| Some(&s.town[s.near_house(p.pos)?]));
    let (key, say, warn) = match (flow.stage, &sim.shift) {
        _ if flow.stage == Stage::Shift && let Some(crate::sim::miracle::Leap::Fall { open, .. }) = p.leap => match open {
            None => (true, "Open your wings", "The later you open, the harder you hit"),
            Some(_) => (false, "", ""),
        },
        _ if let Some(s) = post => {
            let (say, warn) = s.quest.goal.verb();
            (true, say, warn)
        }
        _ if sim.shift.as_ref().is_some_and(|s| flow.stage == Stage::Shift && p.hp > 0.0 && s.near_cote(p.pos)) => (true, "Open the cage", "The Eye will spy on the demons for you"),
        _ if let Some(b) = boon => {
            let (say, warn) = b.say();
            (true, say, warn)
        }
        _ if let Some(h) = house => {
            let (say, warn) = h.say();
            (true, say, warn)
        }
        _ if near == Some(true) && full && p.hp >= 100.0 && p.hurt.full() => {
            (true, "Station", "Ammo and health full: it stays here, come back later")
        }
        _ if near == Some(true) => (true, "Use the station", "Refills ammo and gauze, closes your wounds"),
        _ if near == Some(false) && full => (true, "Ammo crate", "Ammo already full: it stays here, come back later"),
        _ if near == Some(false) => (true, "Open the crate", "Rounds for Boiler and Punch"),
        (Stage::Depot, _) => match sim.stop() {
            Some(Stop::Seal) if !flow.ready() => (false, "No mission yet: choose one on the map", ""),
            Some(Stop::Seal) if flow.crash.is_none() => (false, "Choose where to land, on the map", ""),
            Some(Stop::Seal) => match sim.gathered() {
                (here, all) if here < all => (false, "Waiting for the other angels", "Everyone must stand on the seal"),
                _ => (true, "Take off", "Spread your wings and leap through the dome"),
            },
            Some(Stop::Map) if flow.here().is_some() => (true, "Choose where to land", "Or walk onto another mission"),
            Some(Stop::Map) if flow.crash.is_some() => (true, "See the whole war", "Ready: gather on the golden seal, by the doors"),
            Some(Stop::Map) => (true, "Rise to the dome", "See the whole war from above, and choose"),
            Some(Stop::Rack) => (true, "Weapon rack", "What each weapon does, and its mods"),
            Some(Stop::Altar) => (true, "Miracle bench", "Choose the four to carry, and unlock more"),
            Some(Stop::Range) => (true, "Test range", "Still enemies, nests, and every miracle to try with B"),
            None => (false, "", ""),
        },
        (Stage::Shift, Some(s)) if s.phase == Phase::Work && far(s) < REACH && s.down.is_none() => {
            let warn = if !s.quest.done {
                "Objective not done: the mission will count as failed"
            } else {
                "It takes a minute. Hold the pad"
            };
            (true, "Call the lift", warn)
        }
        (Stage::Shift, Some(_)) if let (Some(k), Some(b)) = (sim.near_beast(0), sim.fauna.breed) => {
            (true, b.stroke(), if sim.fauna.beasts[k].fond > 0.0 { "It follows you" } else { "" })
        }
        _ => (false, "", ""),
    };
    c.show(Tag::Prompt, !say.is_empty());
    c.show(Tag::PromptKey, key);
    // chi è in aria sta in mezzo allo schermo: la scritta gli lascia il posto
    let low = p.leap.is_some_and(|l| l.flies());
    c.pose(Tag::Prompt, UiTransform::from_translation(Val2::px(0.0, if low { 105.0 } else { 0.0 })));
    c.say(Tag::PromptText, say, BONE);
    c.say(Tag::PromptWarn, warn, if warn.starts_with("Objective not") { LAMP } else { COLD });
}
/// I suggerimenti: uno alla volta, quando servono, finché non si è fatto ciò che dicono.
#[allow(clippy::too_many_arguments)]
fn tips(
    c: &mut Canvas,
    sim: &Sim,
    flow: &Flow,
    p: &Player,
    look: &Look,
    opts: &mut ResMut<Opts>,
    b: &mut Brief,
    dt: f32,
) {
    b.walked += (p.pos - b.was).with_y(0.0).length().min(0.5);
    b.was = p.pos;
    let k = |d: Do| opts.say(d);
    let ground = p.grounded && !p.drop;
    let shift = flow.stage == Stage::Shift && ground;
    let close = |far: f32| sim.pack.iter().any(|f| f.pos.distance(p.pos) < far);
    let dirty = here(sim, p).is_some();
    let short = !p.kit.endless && (p.kit.spare_tank * 2 < SPARE_TANK || p.kit.spare_drum * 2 < SPARE_DRUM);
    let all: [(bool, bool, String); 13] = [
        (
            flow.stage == Stage::Depot && !flow.walk,
            b.walked > 7.0,
            format!(
                "{} {} {} {} to move, {} to run",
                k(Do::Ahead),
                k(Do::Left),
                k(Do::Back),
                k(Do::Right),
                k(Do::Run)
            ),
        ),
        (
            flow.stage == Stage::Depot && !flow.walk,
            flow.toured,
            format!(
                "Weapons and miracles are in the chapels: use them with {}. The war is on the floor under the dome",
                k(Do::Use)
            ),
        ),
        (shift, look.toured, format!("{} opens the map: objective, nests, lift and your four miracles", k(Do::Map))),
        (
            shift && close(26.0),
            p.halo.last.is_some(),
            format!("Miracles: {} starts casting. Pick with the wheel or 1-4, aim and click", k(Do::Halo)),
        ),
        (shift, p.kit.since_wing < 0.3, format!("Wing beat with {}: dash the way you move, or where you look, even upwards. Chain them while you have breath", k(Do::Wing))),
        (
            shift && p.kit.press > 0.45,
            p.kit.reload > 0.0,
            format!("The more you fire, the more the Boiler builds pressure. {} vents it forward and reloads", k(Do::Reload)),
        ),
        (
            shift && dirty,
            look.arm == Arm::Scraper,
            "On filth they are faster and tougher. The Scraper, key 3, clears it".into(),
        ),
        (
            shift && short,
            sim.boxes.iter().any(|b| b.open),
            format!(
                "Ammo runs out: open crates with {}, or call the station with {} when it is lit",
                k(Do::Use),
                k(Do::Supply)
            ),
        ),
        (
            shift && here(sim, p).is_some_and(|n| n.throats.iter().any(|t| t.at.distance(p.pos) < 14.0)),
            here(sim, p).is_some_and(|n| n.alive() < n.throats.len()),
            "Throats: tear off the petals, or shoot inside as they open. Twice and they choke".into(),
        ),
        (
            shift && look.arm == Arm::Scraper && sim.dirt(p.pos) > 0.05,
            p.kit.push.is_some(),
            "Scraper: hold right click to shovel a huge clean patch and throw them all. Tap it to smash what is in front".into(),
        ),
        (shift && dirty && look.arm != Arm::Scraper, p.aim, "Right click aims down the sights".into()),
        (
            shift && !dirty && p.since_hurt > crate::sim::fly::PEACE && b.walked > 60.0,
            p.fly.is_some(),
            format!("Away from trouble, hold {}: you fly, right through walls and trees. In flight, press it with a side key to roll", k(Do::Wing)),
        ),
        (
            shift && p.hurt.gauze > 0 && (p.hp < 45.0 || p.hurt.part.iter().any(|k| *k >= 1.0)),
            p.hurt.mend.is_some(),
            format!("On its own your health only comes back to half. {} wraps a gauze: two seconds, and it closes every wound", k(Do::Mend)),
        ),
    ];
    // ciò che si è fatto da soli non si spiega più
    let mut read = opts.tips;
    for (i, t) in all.iter().enumerate() {
        if t.0 && t.1 {
            read |= 1 << i;
        }
    }
    let shown = b.done.map(|d| d.0).or_else(|| [12].into_iter().chain(0..12).find(|i| all[*i].0 && opts.tips & 1 << i == 0));
    if read != opts.tips {
        // resta un attimo, col segno di fatto
        b.done = shown.filter(|i| read & 1 << i != 0).map(|i| (i, 1.0));
        opts.tips = read;
        opts.save();
    }
    b.done = b.done.map(|d| (d.0, d.1 - dt)).filter(|d| d.1 > 0.0);
    // si legge, poi lascia libero lo schermo; se serve ancora torna dopo un minuto
    let i = shown.unwrap_or(usize::MAX);
    b.tip = if b.tip.0 == i { (i, (b.tip.1 + dt) % 70.0) } else { (i, 0.0) };
    let on = shown.filter(|_| opts.hints() && look.fixed.is_none() && (b.tip.1 < 9.0 || b.done.is_some()));
    c.keep(Tag::Tip, on.is_some());
    if let Some(i) = on {
        let done = b.done.is_some();
        c.say(Tag::TipText, &all[i].2, if done { COAL } else { BONE });
        c.skin(Tag::Tip, |s| s.glow.w = if done { 1.0 } else { 0.0 });
    }
}

fn drill(c: &mut Canvas, sim: &Sim, look: &Look) {
    let say = if look.help {
        let mode = if look.mode == Mode::Dummy { "still" } else { "attacking" };
        format!(
            "Enemies {mode}\n\
             F1 still, F2 attacking, F5 start over\n\
             4 a flayed and a flea\n\
             5 a pack, 6 a swarm, 7 a hoarder\n\
             8 in front of the next nest\n\
             V style, B every miracle\n\n\
             Killed: {} flayed, {} fleas, {} hoarders\n\n\
             H hides these lines",
            sim.kills, sim.squashed, sim.junked
        )
    } else {
        "H shows the test range commands".into()
    };
    c.say(Tag::DrillText, say, BONE);
    let (_, target, _, m) = sim.raycast(look.cam.translation, *look.cam.forward(), 60.0);
    let what = match target {
        Target::Nothing | Target::Ground => String::new(),
        _ => describe(m, look.arm),
    };
    c.say(Tag::Matter, what, BONE);
}

fn fallen(c: &mut Canvas, sim: &Sim, t: f32) {
    let Some(s) = &sim.shift else { return };
    let say = match s.spares {
        0 => "Your halo is spent: they are pulling you out".into(),
        1 => "Your halo raises you one last time".to_string(),
        n => format!("Your halo raises you. {} more after this", n - 1),
    };
    c.say(Tag::DownTitle, if sim.players[0].gloom > 0.0 { "SWALLOWED" } else { "YOU ARE DOWN" }, ALARM);
    c.say(Tag::DownText, say, BONE);
    for k in 0..crate::sim::shift::SPARES as usize {
        // quello che sta per essere usato è acceso
        let tone = match k as u32 + 1 {
            n if n == s.spares => LAMP,
            n if n < s.spares => BONE,
            _ => COLD.with_alpha(0.30),
        };
        c.icon(Tag::DownSpare(k), Icon::Spare, tone);
    }
    c.skin(Tag::DownBar, |s| s.dial.y = 1.0 - t / crate::sim::shift::DOWN);
}

fn drop_page(c: &mut Canvas, flow: &Flow) {
    if flow.stage != Stage::Drop {
        return;
    }
    let wait = !flow.range && flow.t > 1.5;
    let (title, say) = match flow.range {
        true => ("Test range".into(), "One moment, getting it ready".into()),
        false if wait => (flow.title(), "The zone is still taking shape".into()),
        false => (flow.title(), format!("{}. {}", flow.zone.goal().name(), flow.zone.goal().what())),
    };
    c.say(Tag::DropTitle, title, BONE);
    c.say(Tag::DropSay, say, BONE);
}

fn chart_update(c: &mut Canvas, sim: &Sim, all: &[Place], p: &Player, look: &Look, told: &str) {
    let Some(s) = &sim.shift else { return };
    let pct = |at: Vec3| chart::spot(vec2(at.x, at.z)) * 100.0;
    c.say(Tag::MapTitle, format!("Zone {:04}", s.zone.seed % 10_000), BONE);
    let task = if s.quest.done { "Objective complete. Call the lift when you want".to_string() } else { format!("{told}. {}", duty(sim, s).1) };
    c.say(Tag::MapTask, task, LAMP);
    for k in 0..crate::sim::shift::SPARES as usize {
        c.icon(Tag::MapSpare(k), Icon::Spare, if k < s.spares as usize { BONE } else { COLD.with_alpha(0.30) });
    }
    let seen: Vec<&Place> = all.iter().filter(|q| q.drawn || q.at.distance(p.pos) < q.seen).collect();
    for k in 0..DOTS {
        let q = seen.get(k);
        c.show(Tag::MapDot(k), q.is_some());
        let Some(q) = q else { continue };
        let at = pct(q.at);
        c.icon(Tag::MapDot(k), q.icon, q.color);
        c.node(Tag::MapDot(k), |n| (n.left, n.top) = (percent(at.x), percent(at.y)));
    }
    let at = pct(p.pos);
    c.node(Tag::MapMe, |n| (n.left, n.top) = (percent(at.x), percent(at.y)));
    c.pose(Tag::MapMe, UiTransform::from_rotation(Rot2::radians(-look.yaw)));
    for k in 0..DECK {
        let w = p.halo.deck.0[k];
        let q = w.card();
        c.figure(Tag::MapFigure(k), w, BONE);
        c.say(Tag::MapRound(k), q.name, BONE);
        c.say(Tag::MapRoundWhat(k), format!("{}. Costs {:.0}, recharges in {:.0} s", q.brief, q.cost, q.wait), COLD);
    }
}

/// Il disegno della zona, rifatto quando si cambia zona.
#[derive(Resource, Default)]
pub struct Chart {
    seed: Option<u32>,
    pub image: Handle<Image>,
    /// Il disegno in corso: ci vuole quasi un secondo, e il gioco non lo aspetta.
    coming: Option<std::sync::Mutex<std::sync::mpsc::Receiver<Vec<u8>>>>,
}
impl Chart {
    /// Il disegno di questa zona è arrivato?
    pub fn ready(&self, z: &crate::sim::shift::Zone) -> bool {
        self.seed == Some(z.seed) && self.coming.is_none()
    }
}
pub fn charted(
    flow: Res<Flow>,
    tags: Res<Tags>,
    mut chart: ResMut<Chart>,
    mut images: ResMut<Assets<Image>>,
    mut nodes: Query<&mut ImageNode>,
) {
    if chart.seed != Some(flow.zone.seed) {
        chart.seed = Some(flow.zone.seed);
        let (tx, rx) = std::sync::mpsc::channel();
        let zone = flow.zone.clone();
        std::thread::spawn(move || _ = tx.send(chart::draw(&zone)));
        chart.coming = Some(std::sync::Mutex::new(rx));
    }
    let done = chart.coming.as_ref().and_then(|c| c.lock().unwrap().try_recv().ok());
    if let Some(px) = done {
        chart.coming = None;
        chart.image = images.add(ui::sheet(px, chart::SIDE));
    }
    if let Some(mut n) = tags.0.get(&Tag::MapImage).and_then(|e| nodes.get_mut(*e).ok())
        && n.image != chart.image
    {
        n.image = chart.image.clone();
    }
}

/// Materia sotto il mirino e che effetto le fa l'arma in mano.
fn describe(m: u8, arm: Arm) -> String {
    let mt = matter::of(m);
    let how = if arm == Arm::Flame {
        if mt.burn > 0.0 { "burns" } else { "does not burn" }
    } else {
        match matter::bite(arm.shot().pierce, mt.hard) {
            b if b >= 1.0 => "goes in",
            b if b > 0.2 => "barely goes in",
            _ => "only scratches it",
        }
    };
    format!("{}, hardness {:.1}: {how}", mt.name, mt.hard)
}
