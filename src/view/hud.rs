//! Ciò che si vede mentre si gioca: vita, armi, miracoli, mirino, bussola, obiettivi, avvisi, mappa.
//!
//! Ogni nodo che cambia ha un nome (`Tag`); `Canvas` lo ritrova e lo aggiorna solo se è diverso da prima.
use super::chart::{self, Place, nest_name};
use super::flow::{Flow, Stage};
use super::icons::Icon;
use super::opts::{DOS, Do, Opts};
use super::ui::{self, ALARM, BLOOD, BONE, COAL, COLD, GRACE, Kit, LAMP, Panel, RUST, SKY, SOOT, Sign, alter, column, free, middle, row};
use super::{Cam, Look, View};
use crate::sim::arms::{DRUM, REFILL, RELOAD, SPARE_DRUM, SPARE_TANK, TANK, WING};
use crate::sim::deck::{LIVE, Wonder};
use crate::sim::depot::Stop;
use crate::sim::miracle::{Gift, Piece, ROUNDS, SLOTS, Sign as Mark};
use crate::sim::nest::{ENOUGH, Nest, STREAK};
use crate::sim::shift::{GOAL, Phase, REACH, STAY, WAIT};
use crate::sim::swarm::BREAK;
use crate::sim::{Arm, Ev, Mode, Player, Target, World as Sim, matter};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui_render::prelude::MaterialNode;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// Segni sulla bussola, e sopra i posti nel mondo.
const MARKS: usize = 14;
const PINS: usize = 8;
/// Avvisi uno sotto l'altro, e nemici speciali di cui si vede lo stato.
const LINES: usize = 3;
const THREATS: usize = 3;
/// Segni sulla mappa.
const DOTS: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tag {
    /// Contenitori che si accendono e si spengono a seconda della fase.
    Fight,
    Goal,
    Drill,
    Edges,
    RackKey(usize),
    Soar,
    SoarIcon,
    SoarText,
    Station,
    StationIcon,
    StationText,
    // vita
    Furnace,
    Life,
    Spare(usize),
    WingBar,
    WingIcon,
    // armi
    ArmName,
    Mag,
    Reserve,
    Dial,
    Pipes,
    ArmPost,
    ArmBar,
    Rack(usize),
    RackIcon(usize),
    // miracoli
    Halo,
    Grace,
    /// I quattro posti: la sede, il segno, i secondi che mancano.
    Seat(usize),
    SeatIcon(usize),
    /// La figura del miracolo, che col mazzo prende il posto del segno: lo stesso accanto al mirino e sulla mappa.
    SeatFigure(usize),
    SeatWait(usize),
    // lancio
    Chip(usize),
    ChipSkin(usize),
    ChipIcon(usize),
    ChipFigure(usize),
    ChipCost(usize),
    Beat,
    // mirino
    Cross(usize),
    Hit(usize),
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
    MarkBox,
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
    NestDot(usize),
    NestBox,
    NestIcon,
    NestName,
    Brood,
    BroodBar,
    Filth,
    FilthBar,
    Line(usize),
    LineText(usize),
    // cosa si può fare qui
    Prompt,
    PromptKey,
    PromptText,
    PromptWarn,
    Find,
    FindIcon,
    FindName,
    FindKind,
    FindWhat,
    FindRow(usize),
    FindRowText(usize),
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
    MapRoundIcon(usize),
    MapFigure(usize),
    MapReaction,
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
    /// Se c'è un miracolo del mazzo mostra la sua figura al posto del segno, altrimenti il contrario.
    fn figure(&mut self, icon: Tag, t: Tag, w: Option<Wonder>, c: Color) {
        self.keep(icon, w.is_none());
        self.keep(t, w.is_some());
        let Some(w) = w else { return };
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
        let b = (self.kit.say("", size, c), ui::shade());
        self.put(p, t, b);
    }
    /// Scritte a inchiostro sullo smalto: grandi, e da leggere.
    fn ink(&mut self, p: &mut ChildSpawnerCommands, t: Tag, size: f32) {
        let b = self.kit.head("", size, COAL);
        self.put(p, t, b);
    }
    fn pen(&mut self, p: &mut ChildSpawnerCommands, t: Tag, size: f32) {
        let b = self.kit.say("", size, SOOT);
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
    /// Un tasto disegnato sullo smalto.
    fn dark_key(&mut self, p: &mut ChildSpawnerCommands, name: &str, size: f32) {
        self.kit.key(p, self.panels, name, size, COAL);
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
        b.group(p, Some(Tag::Fight), (full(), Visibility::Hidden), |b, p| {
            // in basso si scurisce appena: i numeri si leggono anche con la carne chiara dei nemici dietro
            let dark = |a: f32, at: f32| ColorStop::new(Color::srgba(0.004, 0.006, 0.005, a), percent(at));
            let fall = LinearGradient::to_top(vec![dark(0.72, 0.0), dark(0.42, 55.0), dark(0.0, 100.0)]);
            p.spawn((
                free(|n| (n.bottom, n.width, n.height) = (px(0), percent(100), px(190))),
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
            let node = free(|n| (n.right, n.top, n.width) = (px(28), px(196), px(330)));
            b.group(p, None, node, |b, p| b.say(p, Tag::DrillText, 17.0, BONE));
            b.group(p, None, across(|n| n.bottom = px(226)), |b, p| b.say(p, Tag::Matter, 18.0, BONE));
        });
        b.group(p, None, free(|n| (n.right, n.top) = (px(12), px(6))), |b, p| b.say(p, Tag::Fps, 16.0, COLD));
        chart_page(&mut b, p);
        falls(&mut b, p);
    });
}

fn life(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let skin = b.skin(Panel::furnace());
    let door = free(|n| (n.left, n.bottom, n.width, n.height) = (px(36), px(26), px(162), px(222)));
    b.put(p, Tag::Furnace, (skin, door));
    let at = free(|n| {
        (n.left, n.bottom) = (px(180), px(16));
        (n.flex_direction, n.row_gap) = (FlexDirection::Column, px(5));
    });
    b.group(p, None, at, |b, p| {
        b.group(p, None, Node { margin: UiRect::left(px(20)), ..row(3.0) }, |b, p| {
            for k in 0..crate::sim::shift::SPARES as usize {
                b.icon(p, Tag::Spare(k), Icon::Spare, 27.0, BONE);
            }
        });
        let skin = b.skin(Panel::sign(1.0));
        b.group(p, None, (skin, middle(134.0, 84.0)), |b, p| b.ink(p, Tag::Life, 58.0));
        b.group(p, None, Node { margin: UiRect::left(px(20)), ..row(6.0) }, |b, p| {
            // il fiato: una tacca per ogni scatto che ci sta dentro
            b.icon(p, Tag::WingIcon, Icon::Wing, 34.0, SKY);
            let skin = b.skin(Panel::bar(SKY, 4));
            b.put(p, Tag::WingBar, (skin, Node { width: px(250), height: px(22), ..default() }));
        });
        b.group(p, Some(Tag::Soar), Node { margin: UiRect::left(px(20)), ..row(6.0) }, |b, p| {
            b.key(p, b.opts.say(Do::Wing), 26.0);
            b.icon(p, Tag::SoarIcon, Icon::Wing, 26.0, COLD);
            b.say(p, Tag::SoarText, 21.0, COLD);
        });
        b.group(p, Some(Tag::Station), Node { margin: UiRect::left(px(20)), ..row(6.0) }, |b, p| {
            b.key(p, b.opts.say(Do::Supply), 26.0);
            b.icon(p, Tag::StationIcon, Icon::Drop, 26.0, COLD);
            b.say(p, Tag::StationText, 21.0, COLD);
        });
    });
}

fn arms(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let place = |right: f32, bottom: f32, w: f32, h: f32| {
        free(|n| (n.right, n.bottom, n.width, n.height) = (px(right), px(bottom), px(w), px(h)))
    };
    // le canne stanno dietro la targa: una per ogni caricatore di scorta
    let skin = b.skin(Panel::pipes());
    b.put(p, Tag::Pipes, (skin, place(112.0, 116.0, 176.0, 104.0)));
    let skin = b.skin(Panel::dial());
    b.put(p, Tag::Dial, (skin, place(24.0, 124.0, 88.0, 88.0)));
    let skin = b.skin(Panel::sign(1.0));
    b.group(p, None, (skin, place(26.0, 24.0, 272.0, 104.0)), |b, p| {
        let left = free(|n| {
            (n.left, n.top) = (px(39), px(21));
            (n.flex_direction, n.row_gap) = (FlexDirection::Column, px(1));
        });
        b.group(p, None, left, |b, p| {
            b.ink(p, Tag::ArmName, 24.0);
            b.pen(p, Tag::ArmPost, 18.0);
        });
        let right = free(|n| {
            (n.right, n.top) = (px(24), px(8));
            (n.align_items, n.column_gap) = (AlignItems::Baseline, px(6));
        });
        b.group(p, None, right, |b, p| {
            b.ink(p, Tag::Mag, 58.0);
            b.ink(p, Tag::Reserve, 21.0);
        });
        let skin = b.skin(Panel::bar(LAMP, 0));
        let node = free(|n| (n.left, n.bottom, n.width, n.height) = (px(22), px(13), px(228), px(12)));
        b.put(p, Tag::ArmBar, (skin, node));
    });
    // le tre armi, una targhetta ciascuna: si accende quella in mano
    let at = free(|n| {
        (n.right, n.bottom) = (px(302), px(26));
        (n.flex_direction, n.row_gap) = (FlexDirection::Column, px(3));
    });
    b.group(p, None, at, |b, p| {
        for (k, arm) in Arm::KIT.into_iter().enumerate() {
            let skin = b.skin(Panel::sign(1.0));
            let node = Node { column_gap: px(5), ..middle(64.0, 32.0) };
            b.group(p, Some(Tag::Rack(k)), (skin, node), |b, p| {
                b.ink(p, Tag::RackKey(k), 15.0);
                b.icon(p, Tag::RackIcon(k), arm.icon(), 27.0, COAL);
            });
        }
    });
}

/// L'aureola è posata sull'orlo basso dello schermo: un arco di tubi al neon, e sotto le quattro sedi. Centro del
/// cerchio sotto lo schermo, raggio dei tubi, raggio delle sedi, mezza apertura in gradi, tubi.
const DEEP: f32 = 290.0;
const NEON: f32 = 484.0;
const SEATS: f32 = 406.0;
const WIDE: f32 = 31.0;
const TUBES: usize = 20;
/// Un nodo largo `w` e alto `h` centrato sul cerchio, ad `a` gradi dalla cima e `down` più in basso.
fn around(r: f32, a: f32, down: f32, w: f32, h: f32) -> Node {
    let (s, c) = a.to_radians().sin_cos();
    Node {
        left: percent(50),
        bottom: px(r * c - DEEP - down - h * 0.5),
        margin: UiRect::left(px(r * s - w * 0.5)),
        position_type: PositionType::Absolute,
        ..middle(w, h)
    }
}
fn halo(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let (above, w, h) = (22.0, 560.0, 118.0);
    let skin = b.skin(Panel::arc(TUBES, NEON, WIDE.to_radians(), above));
    b.put(p, Tag::Halo, (skin, around(NEON + above - h * 0.5, 0.0, 0.0, w, h)));
    for k in 0..ROUNDS {
        let a = (k as f32 - (ROUNDS as f32 - 1.0) * 0.5) * 12.4;
        let skin = b.skin(Panel::socket());
        b.group(p, Some(Tag::Seat(k)), (skin, around(SEATS, a, 0.0, 108.0, 108.0)), |b, p| {
            b.icon(p, Tag::SeatIcon(k), Icon::Pillar, 54.0, BONE);
            b.figure(p, Tag::SeatFigure(k), 62.0, GRACE);
            b.group(p, None, Node { position_type: PositionType::Absolute, ..middle(108.0, 108.0) }, |b, p| {
                b.head(p, Tag::SeatWait(k), 34.0, BONE)
            });
        });
        b.group(p, None, around(SEATS, a, 63.0, 100.0, 28.0), |b, p| b.key(p, ui::trigger(k, &b.opts), 27.0));
    }
    b.group(p, None, around(NEON, -34.6, 6.0, 60.0, 34.0), |b, p| b.key(p, b.opts.say(Do::Halo), 32.0));
    b.group(p, None, around(NEON, 35.0, 0.0, 80.0, 40.0), |b, p| b.head(p, Tag::Grace, 34.0, LAMP));
    // mentre l'aureola si stringe, attorno al mirino: che tasto fa cosa
    for k in 0..ROUNDS {
        let far = 158.0;
        let (x, y) = [(-far, 0.0), (far, 0.0), (0.0, -118.0), (0.0, 118.0)][k];
        let node = free(|n| {
            (n.left, n.top) = (percent(50), percent(50));
            (n.width, n.height) = (px(0), px(0));
            (n.align_items, n.justify_content) = (AlignItems::Center, JustifyContent::Center);
            n.margin = UiRect { left: px(x), top: px(y), ..default() };
        });
        b.group(p, Some(Tag::Chip(k)), (node, Visibility::Hidden), |b, p| {
            let skin = b.skin(Panel::sign(1.0));
            let node = Node { padding: UiRect::axes(px(12), px(7)), flex_shrink: 0.0, ..row(7.0) };
            b.group(p, Some(Tag::ChipSkin(k)), (skin, node), |b, p| {
                b.dark_key(p, ui::trigger(k, &b.opts), 26.0);
                b.icon(p, Tag::ChipIcon(k), Icon::Pillar, 34.0, COAL);
                b.figure(p, Tag::ChipFigure(k), 40.0, BLOOD);
                b.ink(p, Tag::ChipCost(k), 20.0);
            });
        });
    }
    b.group(p, None, across(|n| (n.top, n.margin.top) = (percent(50), px(56))), |b, p| {
        b.head(p, Tag::Beat, 26.0, BONE)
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
    b.group(p, None, across(|n| (n.top, n.margin.top) = (percent(50), px(88))), |b, p| {
        // sulla carne chiara dei nidi l'arancio da solo non si legge
        let skin = b.skin(Panel::plate(0.80));
        let node = Node { padding: UiRect::new(px(13), px(14), px(3), px(6)), ..default() };
        b.group(p, Some(Tag::LowBox), (skin, node), |b, p| b.head(p, Tag::Low, 21.0, ALARM));
    });
    // le chiazze chiuse di fila, e quanto resta per la prossima
    let at = free(|n| {
        (n.right, n.top) = (px(40), px(84));
        (n.flex_direction, n.align_items) = (FlexDirection::Column, AlignItems::End);
    });
    b.group(p, Some(Tag::Streak), (at, Visibility::Hidden, UiTransform::IDENTITY), |b, p| {
        b.head(p, Tag::StreakText, 62.0, BONE);
        let say = b.kit.head("DI FILA", 24.0, LAMP);
        p.spawn((say, ui::shade()));
        let skin = b.skin(Panel::bar(LAMP, 0));
        b.put(p, Tag::StreakBar, (skin, Node { width: px(96), height: px(12), ..default() }));
    });
}

fn tasks(b: &mut Build, p: &mut ChildSpawnerCommands) {
    let at = free(|n| {
        (n.left, n.top, n.width) = (px(30), px(62), px(340));
        (n.flex_direction, n.row_gap) = (FlexDirection::Column, px(5));
    });
    b.group(p, None, at, |b, p| {
        // il mandato è scritto sulla stola, che entra dal bordo dello schermo
        let skin = b.skin(Panel::sash());
        let node = Node {
            height: px(66),
            align_self: AlignSelf::Start,
            align_items: AlignItems::Center,
            margin: UiRect::left(px(-52)),
            padding: UiRect::new(px(50), px(64), px(0), px(3)),
            flex_shrink: 0.0,
            ..default()
        };
        b.group(p, None, (skin, node), |b, p| {
            let text = (b.kit.head("", 27.0, COAL), TextLayout::no_wrap());
            b.put(p, Tag::Title, text);
        });
        b.group(p, None, row(4.0), |b, p| {
            for k in 0..8 {
                b.icon(p, Tag::NestDot(k), Icon::Womb, 30.0, BONE);
            }
        });
        b.say(p, Tag::Task, 19.0, BONE);
        // il nido in cui si è
        let skin = b.skin(Panel::plate(0.80));
        let node = Node {
            width: px(292),
            margin: UiRect::top(px(8)),
            padding: UiRect::new(px(14), px(16), px(9), px(13)),
            ..column(3.0)
        };
        b.group(p, Some(Tag::NestBox), (skin, node), |b, p| {
            b.group(p, None, row(8.0), |b, p| {
                b.icon(p, Tag::NestIcon, Icon::Womb, 30.0, chart::FOUL);
                b.head(p, Tag::NestName, 23.0, BONE);
            });
            b.say(p, Tag::Brood, 17.0, BONE);
            let skin = b.skin(Panel::bar(chart::FOUL, 0));
            b.put(p, Tag::BroodBar, (skin, Node { width: px(260), height: px(15), ..default() }));
            b.say(p, Tag::Filth, 17.0, BONE);
            let skin = b.skin(Panel::bar(Color::srgb(0.62, 0.30, 0.20), 0));
            b.put(p, Tag::FilthBar, (skin, Node { width: px(260), height: px(15), ..default() }));
        });
        let skin = b.skin(Panel::plate(0.80));
        let node = Node { max_width: px(330), padding: UiRect::new(px(16), px(16), px(9), px(14)), ..default() };
        b.group(p, Some(Tag::Tip), (skin, node), |b, p| b.say(p, Tag::TipText, 18.0, BONE));
    });
}

fn top(b: &mut Build, p: &mut ChildSpawnerCommands) {
    b.group(p, Some(Tag::Compass), (across(|n| n.top = px(14)), Visibility::Hidden), |b, p| {
        b.group(p, None, Node { width: px(TAPE), height: px(62), ..default() }, |b, p| {
            let skin = b.skin(Panel::compass());
            b.put(p, Tag::CompassSkin, (skin, free(|n| (n.width, n.height, n.top) = (percent(100), px(46), px(0)))));
            for k in 0..4 {
                let id = b.kit.say(["N", "O", "S", "E"][k], 17.0, BONE);
                b.put(p, Tag::Point(k), (id, ui::shade(), free(|n| n.top = px(4))));
            }
            for k in 0..MARKS {
                let icon = b.kit.icon(Icon::Site, 28.0, BONE);
                let id = b.put(p, Tag::Mark(k), icon);
                p.commands().entity(id).insert(free(|n| (n.top, n.width, n.height) = (px(2), px(28), px(28))));
            }
            // il cartellino appeso alla rotaia: ciò che si sta guardando
            let skin = b.skin(Panel::sign(1.0));
            let node = Node { padding: UiRect::new(px(14), px(14), px(2), px(3)), ..middle(0.0, 32.0) };
            let node = Node { width: Val::Auto, ..node };
            b.group(p, None, across(|n| n.top = px(48)), |b, p| {
                b.group(p, Some(Tag::MarkBox), (skin, node), |b, p| b.ink(p, Tag::MarkText, 17.0))
            });
        });
    });
    // sotto la bussola: il montacarichi in arrivo, poi i nemici speciali, poi gli avvisi
    let at = across(|n| {
        (n.top, n.align_items, n.flex_direction) = (px(92), AlignItems::Center, FlexDirection::Column);
        (n.row_gap, n.justify_content) = (px(6), JustifyContent::Start);
    });
    b.group(p, None, at, |b, p| {
        let skin = b.skin(Panel::plate(0.82));
        let node = Node {
            padding: UiRect::new(px(18), px(20), px(8), px(12)),
            align_items: AlignItems::Center,
            ..column(3.0)
        };
        b.group(p, Some(Tag::LiftBox), (skin, node), |b, p| {
            b.group(p, None, row(9.0), |b, p| {
                let icon = b.kit.icon(Icon::Lift, 32.0, SKY);
                p.spawn(icon);
                b.head(p, Tag::LiftTime, 34.0, SKY);
            });
            let skin = b.skin(Panel::bar(SKY, 0));
            b.put(p, Tag::LiftBar, (skin, Node { width: px(300), height: px(15), ..default() }));
            b.say(p, Tag::LiftSay, 18.0, BONE);
        });
        for k in 0..THREATS {
            b.group(p, Some(Tag::Threat(k)), row(8.0), |b, p| {
                b.icon(p, Tag::ThreatIcon(k), Icon::Hoarder, 32.0, chart::FOUL);
                b.group(p, None, column(0.0), |b, p| {
                    b.say(p, Tag::ThreatName(k), 17.0, BONE);
                    let skin = b.skin(Panel::bar(chart::FOUL, 0));
                    b.put(p, Tag::ThreatBar(k), (skin, Node { width: px(280), height: px(14), ..default() }));
                });
            });
        }
        for k in 0..LINES {
            let skin = b.skin(Panel::plate(0.80));
            let node = Node { padding: UiRect::axes(px(20), px(7)), max_width: px(760), ..default() };
            b.group(p, Some(Tag::Line(k)), (skin, node, UiTransform::IDENTITY), |b, p| {
                b.head(p, Tag::LineText(k), 23.0, BONE)
            });
        }
    });
    for k in 0..PINS {
        let node = free(|n| {
            (n.width, n.flex_direction, n.align_items) = (px(120), FlexDirection::Column, AlignItems::Center);
        });
        b.group(p, Some(Tag::Pin(k)), (node, Visibility::Hidden), |b, p| {
            b.icon(p, Tag::PinIcon(k), Icon::Site, 30.0, BONE);
            b.say(p, Tag::PinText(k), 16.0, BONE);
        });
    }
}

/// Ciò che si può fare qui: il tasto da premere, o il pezzo che si ha davanti.
fn hands(b: &mut Build, p: &mut ChildSpawnerCommands) {
    b.group(p, None, across(|n| n.bottom = px(236)), |b, p| {
        let skin = b.skin(Panel::plate(0.88));
        let node = Node { padding: UiRect::new(px(14), px(20), px(10), px(12)), ..row(12.0) };
        b.group(p, Some(Tag::Prompt), (skin, node), |b, p| {
            b.group(p, Some(Tag::PromptKey), Node::default(), |b, p| b.key(p, b.opts.say(Do::Use), 34.0));
            b.group(p, None, column(0.0), |b, p| {
                b.head(p, Tag::PromptText, 24.0, BONE);
                b.say(p, Tag::PromptWarn, 18.0, COLD);
            });
        });
    });
    let at = free(|n| (n.left, n.top, n.margin.left) = (percent(50), percent(44), px(120)));
    let skin = b.skin(Panel::plate(0.92));
    let node = Node { width: px(400), padding: UiRect::new(px(18), px(20), px(14), px(18)), ..column(8.0) };
    b.group(p, None, at, |b, p| {
        b.group(p, Some(Tag::Find), (skin, node), |b, p| {
            b.group(p, None, row(12.0), |b, p| {
                b.icon(p, Tag::FindIcon, Icon::Ring, 56.0, LAMP);
                b.group(p, None, column(0.0), |b, p| {
                    b.head(p, Tag::FindName, 30.0, BONE);
                    b.say(p, Tag::FindKind, 17.0, COLD);
                });
            });
            b.say(p, Tag::FindWhat, 19.0, BONE);
            for k in 0..ROUNDS {
                b.group(p, Some(Tag::FindRow(k)), row(10.0), |b, p| {
                    b.key(p, &(k + 1).to_string(), 28.0);
                    b.say(p, Tag::FindRowText(k), 19.0, BONE);
                });
            }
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
                b.head(p, Tag::MapTitle, 34.0, BONE);
                for k in 0..ROUNDS {
                    b.group(p, None, Node { align_items: AlignItems::Start, ..row(12.0) }, |b, p| {
                        b.icon(p, Tag::MapRoundIcon(k), Icon::Fire, 44.0, BONE);
                        b.figure(p, Tag::MapFigure(k), 58.0, LAMP);
                        b.group(p, None, Node { width: px(340), ..column(0.0) }, |b, p| {
                            b.head(p, Tag::MapRound(k), 21.0, BONE);
                            b.say(p, Tag::MapRoundWhat(k), 17.0, COLD);
                        });
                    });
                }
                b.say(p, Tag::MapReaction, 18.0, LAMP);
                let legend = Node { column_gap: px(18), row_gap: px(6), flex_wrap: FlexWrap::Wrap, ..default() };
                b.group(p, None, Node { margin: UiRect::top(px(8)), ..legend }, |b, p| {
                    for (icon, c, what) in [
                        (Icon::Me, BONE, "tu"),
                        (Icon::Womb, chart::FOUL, "nido sporco"),
                        (Icon::Womb, GRACE, "nido pulito"),
                        (Icon::Lift, SKY, "montacarichi"),
                        (Icon::Pillar, LAMP, "pezzo di miracolo"),
                        (Icon::Crate, BONE, "cassa di colpi"),
                        (Icon::Site, BONE, "da vedere"),
                        (Icon::Check, COLD, "già visto"),
                    ]
                    .into_iter()
                    // col mazzo non ci sono più pezzi da trovare
                    .filter(|l| !LIVE || l.0 != Icon::Pillar)
                    {
                        b.group(p, None, row(6.0), |b, p| {
                            let (icon, say) = (b.kit.icon(icon, 24.0, c), b.kit.say(what, 17.0, COLD));
                            p.spawn(icon);
                            p.spawn(say);
                        });
                    }
                });
                b.group(p, None, Node { margin: UiRect::top(px(8)), ..row(8.0) }, |b, p| {
                    b.key(p, b.opts.say(Do::Map), 24.0);
                    let say = b.kit.say("chiude la mappa. Intanto il turno va avanti", 17.0, COLD);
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
            margin: UiRect::top(px(420)),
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
    fresh: [f32; ROUNDS],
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
        *b = Brief { epoch: view.epoch, life: p.hp, was: p.pos, fresh: [9.0; ROUNDS], ..default() };
    }
    let live = flow.live();
    let down = sim.shift.as_ref().and_then(|s| s.down);
    let riding = sim.shift.as_ref().is_some_and(|s| s.riding());
    let fight = live && matches!(flow.stage, Stage::Shift | Stage::Range);
    let map = look.map && live && flow.stage == Stage::Shift;
    c.show(Tag::Fight, fight && down.is_none() && !riding && !map);
    c.show(Tag::Goal, live && !map && down.is_none());
    c.show(Tag::Drill, live && flow.stage == Stage::Range);
    c.show(Tag::Edges, fight && down.is_none());
    c.show(Tag::Map, map && down.is_none());
    c.show(Tag::Down, live && down.is_some());
    c.show(Tag::Drop, flow.stage == Stage::Drop && flow.t > 0.4);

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
        body(&mut c, p, &look, &mut b, dt);
        weapon(&mut c, p, &look, &b, &opts);
        soar(&mut c, sim, p);
        station(&mut c, sim);
        streak(&mut c, sim, p, &b);
        rounds(&mut c, p, sim, &mut b, dt);
        cross(&mut c, p, &look, &b, &opts);
    }
    goals(&mut c, sim, &flow, p);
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
        chart_update(&mut c, sim, &places, p, &look);
    }
}

fn events(view: &View, b: &mut Brief, dt: f32) {
    for t in [&mut b.hit, &mut b.kill, &mut b.flash, &mut b.empty.1, &mut b.dry, &mut b.fill, &mut b.patch] {
        *t = (*t - dt).max(0.0);
    }
    for l in &mut b.lines {
        l.2 += dt;
    }
    b.lines.retain(|l| l.2 < 4.5);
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
            Ev::Miracle(Mark::React { what, .. }) => line(format!("{}: {}", what.name(), what.what()), LAMP),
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

fn body(c: &mut Canvas, p: &Player, look: &Look, b: &mut Brief, dt: f32) {
    // la vita persa resta un attimo come brace, poi segue
    b.life =
        if p.hp > b.life || p.since_hurt > 0.5 { b.life + (p.hp - b.life) * (1.0 - (-6.0 * dt).exp()) } else { b.life };
    let hp = p.hp / 100.0;
    let was = b.life.max(p.hp) / 100.0;
    let flash = b.flash / 0.35;
    c.skin(Tag::Furnace, |s| (s.dial.y, s.dial.z, s.more.x) = (hp, was, flash));
    let tone = if p.hp < 35.0 { BLOOD } else { COAL };
    c.say(Tag::Life, format!("{:.0}", p.hp.ceil()), tone);
    // a secco resta rossa finché non si può di nuovo correre; sotto uno scatto si spegne il segno dell'ala
    let (breath, spent) = (p.kit.breath, p.kit.spent);
    c.skin(Tag::WingBar, |s| {
        s.dial.y = breath;
        s.hue(if spent { ALARM } else { SKY });
    });
    c.icon(Tag::WingIcon, Icon::Wing, match () {
        _ if spent => ALARM,
        _ if breath < WING => COLD,
        _ => SKY,
    });
    let right = Quat::from_rotation_y(look.yaw) * Vec3::X;
    let fwd = Quat::from_rotation_y(look.yaw) * Vec3::NEG_Z;
    let side = vec2(p.bite.dot(right), -p.bite.dot(fwd));
    let near = (1.0 - p.since_hurt / 1.1).clamp(0.0, 1.0);
    c.skin(Tag::Edges, |s| {
        s.dial.y = (0.40 - p.since_hurt).max(0.0) * 1.6;
        s.dial.z = ((0.38 - hp) / 0.38).clamp(0.0, 1.0);
        s.more = vec4(side.x, side.y, if side.length() > 0.1 { near } else { 0.0 }, 0.0);
    });
}

/// Il volo: quanto manca a poter aprire le ali, e quando sono pronte.
fn soar(c: &mut Canvas, sim: &Sim, p: &Player) {
    c.keep(Tag::Soar, sim.shift.is_some() && !p.drop && p.hp > 0.0);
    let left = (crate::sim::fly::PEACE - p.since_hurt).ceil();
    let (say, tone) = match () {
        _ if p.fly.is_some() => ("In volo".into(), BONE),
        _ if left > 0.0 => (format!("Ali tra {left:.0}"), COLD),
        _ => ("Tieni premuto: voli".into(), LAMP),
    };
    c.icon(Tag::SoarIcon, Icon::Wing, tone);
    c.say(Tag::SoarText, say, tone);
}

/// La stazione di rifornimento: tra quanto la si può chiamare, e quando arriva.
fn station(c: &mut Canvas, sim: &Sim) {
    c.keep(Tag::Station, sim.shift.is_some());
    let s = &sim.station;
    let (say, tone) = match s.coming {
        Some((_, t)) => (format!("Cade tra {:.0}", t.ceil()), ALARM),
        None if s.wait > 0.0 => {
            let t = s.wait.ceil() as u32;
            (format!("Stazione tra {}:{:02}", t / 60, t % 60), COLD)
        }
        None => ("Chiama la stazione".into(), LAMP),
    };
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
fn weapon(c: &mut Canvas, p: &Player, look: &Look, b: &Brief, opts: &Opts) {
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
    let name = match arm {
        Arm::Punch => "Punzone",
        Arm::Scraper => "Raschiatoio",
        _ => "Caldaia",
    };
    let busy = k.reload > 0.0;
    c.keep(Tag::Dial, !matches!(arm, Arm::Punch | Arm::Scraper));
    c.skin(Tag::Dial, |s| s.dial.y = k.press);
    let left = stock(p, arm);
    c.say(Tag::ArmName, name, COAL);
    let post = match arm {
        _ if busy => "Ricarica...",
        Arm::Punch => "Secondaria",
        Arm::Scraper => "Da mischia",
        _ => "Primaria",
    };
    c.say(Tag::ArmPost, post, if busy { RUST } else { SOOT });
    // quante canne, e quante ancora piene
    let organ = match arm {
        Arm::Boiler => Some((SPARE_TANK.div_ceil(TANK), p.kit.spare_tank as f32 / TANK as f32)),
        Arm::Punch => Some((SPARE_DRUM.div_ceil(DRUM), p.kit.spare_drum as f32 / DRUM as f32)),
        _ => None,
    };
    c.keep(Tag::Pipes, organ.is_some());
    if let Some((n, full)) = organ {
        c.skin(Tag::Pipes, |s| (s.more.x, s.dial.y) = (n as f32, if k.endless { n as f32 } else { full }));
    }
    let mut low = String::new();
    match &left {
        Some(s) => {
            let few = s.mag * 4 <= s.size;
            let tone = match s.mag {
                0 => BLOOD,
                _ if few => RUST,
                _ => COAL,
            };
            c.say(Tag::Mag, s.mag.to_string(), tone);
            let (rest, tone) = match s.spare {
                None => (String::new(), SOOT),
                Some(n) if b.fill > 0.0 => (format!("/ {n}"), RUST),
                Some(n) => (format!("/ {n}"), if n == 0 { BLOOD } else { SOOT }),
            };
            c.say(Tag::Reserve, rest, tone);
            if s.mag == 0 && s.spare == Some(0) {
                low = match next.map(|i| (i + 1, Arm::KIT[i])) {
                    Some((n, Arm::Scraper)) => format!("SENZA COLPI: {n} RASCHIATOIO"),
                    Some((n, Arm::Punch)) => format!("SENZA COLPI: {n} PUNZONE"),
                    Some((n, _)) => format!("SENZA COLPI: {n} CALDAIA"),
                    None => "SENZA COLPI".into(),
                };
            } else if few && !busy && s.spare != Some(0) {
                low = format!("{}  RICARICA", opts.say(Do::Reload));
            }
        }
        None => {
            c.say(Tag::Mag, "", COAL);
            c.say(Tag::Reserve, "", SOOT);
        }
    }
    let roll = k.push.as_ref().map(|r| r.load);
    if let Some(v) = roll {
        c.say(Tag::Mag, format!("{:.0}", v * 100.0), if v >= FULL { RUST } else { COAL });
        c.say(Tag::Reserve, "%", SOOT);
        if v >= FULL {
            low = "ROTOLO PIENO: LASCIA PER LANCIARLO".into();
        }
    }
    let quiet = p.halo.open.is_some() || p.halo.last.is_some_and(|l| l.2 < 0.8);
    c.keep(Tag::LowBox, !quiet && !low.is_empty());
    c.say(Tag::Low, if quiet { "" } else { &low }, if low.starts_with("SENZA") { ALARM } else { LAMP });
    // ricarica, colpi rimasti o rotolo: sempre la stessa barra sotto il numero
    let (v, cells, color) = match (arm, &left) {
        (Arm::Punch, _) if busy => (1.0 - k.reload / RELOAD, 0, BONE),
        (_, Some(_)) if busy => (1.0 - k.reload / REFILL, 0, BONE),
        (Arm::Punch, Some(s)) => (s.mag as f32 / s.size as f32, s.size, LAMP),
        (_, Some(s)) => (s.mag as f32 / s.size as f32, 0, LAMP),
        _ if roll.is_some() => (roll.unwrap_or(0.0), 0, LAMP),
        _ => (0.0, 0, SKY),
    };
    c.skin(Tag::ArmBar, |s| {
        (s.dial.y, s.more.x) = (v, cells as f32);
        s.hue(color);
    });
}

fn rounds(c: &mut Canvas, p: &Player, sim: &Sim, b: &mut Brief, dt: f32) {
    let h = &p.halo;
    let open = h.open.is_some();
    let gift = sim.near_find(0).map(|k| sim.miracles.finds[k].gift);
    let no = b.empty.1 > 0.0;
    c.skin(Tag::Halo, |s| s.dial.y = h.grace / 100.0);
    c.say(Tag::Grace, format!("{:.0}", h.grace.floor()), if no && h.wait[b.empty.0] <= 0.0 { ALARM } else { LAMP });
    for k in 0..ROUNDS {
        let (cost, wait) = (h.cost(k), h.wait[k]);
        let (ready, poor) = (h.ready(k), h.grace < cost);
        b.fresh[k] = if ready { b.fresh[k] + dt } else { 0.0 };
        let done = 1.0 - (wait / h.rest(k)).clamp(0.0, 1.0);
        let just = h.last.is_some_and(|l| l.0 == k && l.2 < 0.35);
        let refused = no && b.empty.0 == k;
        let fits = gift.is_some_and(|g| g.fits(k));
        c.skin(Tag::Seat(k), |s| {
            // pronta = accesa, con un lampo quando torna. In ricarica un quadrante che si riempie
            s.dial.y = if wait > 0.0 { done } else { 0.0 };
            s.glow.w = if ready { 1.0 } else { 0.0 };
            s.more.x = match () {
                _ if refused || just => 0.5,
                _ if ready => 0.7 * (1.0 - b.fresh[k] / 0.5).max(0.0),
                _ if fits => 0.12,
                _ => 0.0,
            };
        });
        let icon = h.set.rounds[k].slots[0].map_or(Icon::Empty, |p| p.icon());
        let tone = match () {
            _ if ready => BONE,
            // manca la Grazia, non il tempo
            _ if wait <= 0.0 => COLD.with_alpha(0.55),
            _ => COLD.with_alpha(0.16),
        };
        let tone = if refused { ALARM } else { tone };
        c.icon(Tag::SeatIcon(k), icon, tone);
        let w = h.deck.map(|d| d.0[k]);
        c.figure(Tag::SeatIcon(k), Tag::SeatFigure(k), w, tone);
        c.say(Tag::SeatWait(k), if wait > 0.0 { format!("{:.0}", wait.ceil()) } else { String::new() }, BONE);
        // attorno al mirino
        c.show(Tag::Chip(k), open);
        c.skin(Tag::ChipSkin(k), |s| s.glow.w = if ready { 1.0 } else { 0.0 });
        let tone = if ready { COAL } else { SOOT.with_alpha(0.5) };
        c.icon(Tag::ChipIcon(k), icon, tone);
        c.figure(Tag::ChipIcon(k), Tag::ChipFigure(k), w, tone);
        c.say(Tag::ChipCost(k), format!("{cost:.0}"), if poor { BLOOD } else { COAL });
    }
    let (say, tone) = match h.last.filter(|l| l.2 < 0.8) {
        _ if no && h.wait[b.empty.0] > 0.0 => ("ANCORA IN RICARICA", ALARM),
        _ if no => ("GRAZIA INSUFFICIENTE", ALARM),
        Some((_, true, t)) => ("A TEMPO", GRACE.with_alpha((1.6 - 2.0 * t).clamp(0.0, 1.0))),
        Some((_, _, t)) => ("FUORI TEMPO", COLD.with_alpha((1.4 - 1.7 * t).clamp(0.0, 1.0))),
        None => ("", BONE),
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

fn goals(c: &mut Canvas, sim: &Sim, flow: &Flow, p: &Player) {
    let pure = sim.cleansed();
    let (title, task) = match (flow.stage, &sim.shift) {
        (Stage::Depot, _) => ("Deposito", format!("Prossimo turno: {}, {}", flow.title(), flow.sky())),
        (Stage::Shift, Some(s)) => {
            let far = format!("{pure} di {GOAL} fatti, {}", flow.title());
            match s.phase {
                Phase::Work if pure == 0 => ("Purifica i nidi", far),
                Phase::Work if pure < GOAL => ("Purifica un altro nido", far),
                Phase::Work => ("Chiama il montacarichi", "Turno compiuto. Se vuoi, pulisci anche gli altri".into()),
                Phase::Called(_) if vec2(p.pos.x, p.pos.z).distance(s.zone.lift) > STAY => {
                    ("Torna alla piazzola", String::new())
                }
                Phase::Called(_) => ("Tieni la piazzola", String::new()),
                _ => ("Si torna su", String::new()),
            }
        }
        _ => ("Campo prova", String::new()),
    };
    c.say(Tag::Title, title, COAL);
    c.say(Tag::Task, task, BONE);
    for k in 0..8 {
        let n = sim.nests.get(k).filter(|n| !n.lone() && flow.stage == Stage::Shift);
        c.keep(Tag::NestDot(k), n.is_some());
        if let Some(n) = n {
            c.icon(Tag::NestDot(k), n.kind.icon(), if n.pure.is_some() { GRACE } else { COLD });
        }
    }
    for k in 0..crate::sim::shift::SPARES as usize {
        let left = sim.shift.as_ref().map_or(0, |s| s.spares as usize);
        c.keep(Tag::Spare(k), sim.shift.is_some());
        c.icon(Tag::Spare(k), Icon::Spare, if k < left { BONE } else { COLD.with_alpha(0.30) });
    }
    let n = here(sim, p);
    c.keep(Tag::NestBox, n.is_some());
    if let Some(n) = n {
        let (alive, all) = brood(n);
        c.icon(Tag::NestIcon, n.kind.icon(), chart::FOUL);
        c.say(Tag::NestName, nest_name(n), BONE);
        let say =
            if alive > 0 { format!("Soffoca le gole: ne restano {alive} su {all}") } else { "Gole soffocate".into() };
        c.say(Tag::Brood, say, if alive > 0 { BONE } else { COLD });
        c.skin(Tag::BroodBar, |s| (s.dial.y, s.more.x) = (alive as f32 / all.max(1) as f32, all as f32));
        let left = n.filth.left();
        let say = format!("Raschia lo sporco: {:.0}%, basta il {:.0}%", left * 100.0, ENOUGH * 100.0);
        c.say(Tag::Filth, say, if alive > 0 { COLD } else { BONE });
        c.skin(Tag::FilthBar, |s| (s.dial.y, s.more.y) = (left, ENOUGH));
    }
}

/// Quanti giri di orizzonte stanno nel nastro.
const SPAN: f32 = 0.42;
const TAPE: f32 = 600.0;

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
        c.show(Tag::Point(k), (30.0..TAPE - 40.0).contains(&x));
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
        let x = put(a).clamp(34.0, TAPE - 34.0);
        let edge = put(a) != x;
        c.node(Tag::Mark(k), |n| {
            let s = if edge { 19.0 } else { 28.0 };
            (n.left, n.top, n.width, n.height) = (px(x - s * 0.5), px(if edge { 8.0 } else { 2.0 }), px(s), px(s));
        });
        c.icon(Tag::Mark(k), q.icon, if edge { q.color.with_alpha(0.75) } else { q.color });
        if far > q.near && a.abs() < 0.16 && near.as_ref().is_none_or(|n| a.abs() < n.0) {
            let pure = if q.done { ", purificato" } else { "" };
            near = Some((a.abs(), format!("{}{pure}   {far:.0} m", q.name)));
        }
    }
    c.keep(Tag::MarkBox, near.is_some());
    c.say(Tag::MarkText, near.map_or(String::new(), |n| n.1), COAL);
}

/// I segni sopra i posti, nel mondo: solo quelli che si hanno davanti.
fn pins(c: &mut Canvas, all: &[Place], p: &Player, cam: &Camera, at: &Transform, size: Vec2, off: bool) {
    let half = size * 0.5;
    let tan = cam.clip_from_view().y_axis.y.recip();
    let mut taken: Vec<Vec2> = vec![];
    // durante un lancio i segni lasciano libero tutto il cerchio dell'aureola
    let clear = if p.halo.open.is_some() { 230.0 } else { 46.0 };
    let mut all = all.iter().filter(|q| !off && !q.done);
    for k in 0..PINS {
        let spot = all.find_map(|q| {
            let far = (q.at - p.pos).with_y(0.0).length();
            if far < q.near || far > q.seen {
                return None;
            }
            let high = if q.near > 6.0 { 5.0 } else { 2.0 };
            let v = at.rotation.inverse() * (q.at + Vec3::Y * high - at.translation);
            let s = vec2(v.x, -v.y) / (-v.z).max(0.1) / tan * half.y;
            let s = vec2(s.x, s.y.clamp(-half.y + 190.0, half.y - 240.0));
            // non sopra la bussola, non sopra il mirino
            let open = v.z < 0.0 && s.x.abs() < half.x - 80.0 && s.length() > clear;
            (open && taken.iter().all(|t| (t.x - s.x).abs() > 70.0 || (t.y - s.y).abs() > 54.0)).then_some((q, s, far))
        });
        c.show(Tag::Pin(k), spot.is_some());
        let Some((q, s, far)) = spot else { continue };
        taken.push(s);
        let dim = if far > 90.0 { 0.65 } else { 1.0 };
        c.icon(Tag::PinIcon(k), q.icon, q.color.with_alpha(dim));
        c.say(Tag::PinText(k), format!("{far:.0} m"), q.color.with_alpha(dim));
        c.node(Tag::Pin(k), |n| (n.left, n.top) = (px(half.x + s.x - 60.0), px(half.y + s.y - 26.0)));
    }
}

fn lift(c: &mut Canvas, sim: &Sim, p: &Player) {
    let s = sim.shift.as_ref().filter(|s| matches!(s.phase, Phase::Called(_) | Phase::Here(_)));
    c.keep(Tag::LiftBox, s.is_some());
    let Some(s) = s else { return };
    let far = vec2(p.pos.x, p.pos.z).distance(s.zone.lift);
    let (time, v, say, tone) = match s.phase {
        Phase::Called(t) => {
            let time = format!("{}:{:02}", t.ceil() as u32 / 60, t.ceil() as u32 % 60);
            if far > STAY {
                (time, 1.0 - t / WAIT, "Fermo: torna alla piazzola", ALARM)
            } else {
                (time, 1.0 - t / WAIT, "Tieni la piazzola", SKY)
            }
        }
        Phase::Here(t) => ("A terra".into(), t / crate::sim::shift::HOLD, "Sali e resta sulla pedana", SKY),
        _ => return,
    };
    c.say(Tag::LiftTime, time, tone);
    c.say(Tag::LiftSay, say, if tone == ALARM { ALARM } else { BONE });
    c.skin(Tag::LiftBar, |s| {
        s.dial.y = v;
        s.hue(tone);
    });
}

/// I nemici che chiedono attenzione: rigattieri, riti, portali.
fn threats(c: &mut Canvas, sim: &Sim, p: &Player, range: bool) {
    let mut all: Vec<(Icon, String, f32)> = vec![];
    if let Some(r) = sim.rite.as_ref().filter(|r| !r.broken && r.mark.cut > 0.0) {
        all.push((Icon::Portal, "Rito delle pulci: spezza i pali".into(), r.mark.cut));
    }
    for q in sim.portals.iter().filter(|q| q.alive) {
        // piena = anello intatto, vuota = si chiude
        let hold = ((q.weakest() - BREAK) / (1.0 - BREAK)).clamp(0.0, 1.0);
        all.push((Icon::Portal, "Portale: spezza l'anello".into(), hold));
    }
    for h in sim.hoard.iter().filter(|h| range || h.pos.distance(p.pos) < 28.0) {
        let how = match h.load() {
            0 => "Rigattiere, senza corazza".into(),
            1 => "Rigattiere, 1 pezzo di corazza".into(),
            n => format!("Rigattiere, {n} pezzi di corazza"),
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
        // mentre l'aureola si stringe, attorno al mirino ci sono i tasti: resta solo l'avviso più nuovo
        let l = b.lines.get(k).filter(|_| k == 0 || !cast);
        c.keep(Tag::Line(k), l.is_some());
        let Some((say, tone, t)) = l else { continue };
        // arriva in fretta, se ne va piano
        let show = (t / 0.12).min(1.0) * ((4.5 - t) / 0.5).clamp(0.0, 1.0);
        c.say(Tag::LineText(k), say, tone.with_alpha(show * if k == 0 { 1.0 } else { 0.7 }));
        c.skin(Tag::Line(k), |s| (s.base.w, s.dial.w) = (0.80 * show, k as f32));
        let slide = -14.0 * (1.0 - (t / 0.12).min(1.0)).powi(2);
        c.pose(Tag::Line(k), UiTransform::from_translation(Val2::px(0.0, slide)));
    }
}

fn prompt(c: &mut Canvas, sim: &Sim, flow: &Flow, p: &Player) {
    let found = sim.near_find(0).filter(|_| flow.stage != Stage::Depot).map(|k| sim.miracles.finds[k].gift);
    c.show(Tag::Find, found.is_some() && p.halo.open.is_none());
    if let Some(g) = found {
        find(c, g, p);
    }
    let far = |s: &crate::sim::shift::Shift| vec2(p.pos.x, p.pos.z).distance(s.zone.lift);
    let near = sim.near_box(0).filter(|_| flow.stage == Stage::Shift && p.hp > 0.0).map(|k| sim.boxes[k].station);
    let full = p.kit.spare_tank == SPARE_TANK && p.kit.spare_drum == SPARE_DRUM;
    let (key, say, warn) = match (flow.stage, &sim.shift) {
        _ if near == Some(true) && full && p.hp >= 100.0 => {
            (true, "Stazione", "Scorte e vita piene: resta qui, torna dopo")
        }
        _ if near == Some(true) => (true, "Usa la stazione", "Riempie tutte le scorte e chiude le ferite"),
        _ if near == Some(false) && full => (true, "Cassa di colpi", "Scorte già piene: resta qui, torna dopo"),
        _ if near == Some(false) => (true, "Apri la cassa", "Colpi per Caldaia e Punzone"),
        (Stage::Depot, _) => match sim.stop() {
            Some(Stop::Map) => (true, "Tavolo della zona", "Guarda dove si va, o scegli un'altra zona"),
            Some(Stop::Rack) => (true, "Rastrelliera", "Che cosa fa ogni arma"),
            Some(Stop::Altar) => (true, "Banco dei miracoli", if LIVE { "Scegli i quattro da portare" } else { "Prepara le quattro cartucce dell'aureola" }),
            Some(Stop::Range) => (true, "Campo prova", "Nemici fermi, nidi e tutti i pezzi da provare"),
            None => (false, "", ""),
        },
        (Stage::Shift, Some(s)) if s.phase == Phase::Work && far(s) < REACH && s.down.is_none() => {
            let less = sim.cleansed() < GOAL;
            let warn = if less {
                "Il turno non è finito: varrà come interrotto"
            } else {
                "Arriva in un minuto. Tieni la piazzola"
            };
            (true, "Chiama il montacarichi", warn)
        }
        _ => (false, "", ""),
    };
    c.show(Tag::Prompt, key && found.is_none());
    c.say(Tag::PromptText, say, BONE);
    c.say(Tag::PromptWarn, warn, if warn.starts_with("Il turno") { ALARM } else { COLD });
}
/// Il pezzo che si ha davanti: cos'è, e cosa succede montandolo in ogni cartuccia in cui ci sta.
fn find(c: &mut Canvas, g: Gift, p: &Player) {
    let (kind, what, tone) = match g {
        Gift::Piece(q) => (ui::role(q.role()), q.what(), LAMP),
        Gift::Plague(q) => ("Piaga", q.what(), ui::sick(q)),
        Gift::Ring => ("Anello", "Apre un posto in più per un pezzo", GRACE),
    };
    c.icon(Tag::FindIcon, g.icon(), tone);
    c.say(Tag::FindName, g.name(), BONE);
    c.say(Tag::FindKind, kind, COLD);
    c.say(Tag::FindWhat, what, BONE);
    let set = &p.halo.set;
    for k in 0..ROUNDS {
        c.keep(Tag::FindRow(k), g.fits(k));
        let r = &set.rounds[k];
        let full = r.pieces().len() >= r.open;
        let last = r.slots[r.open - 1].map_or("", |p| p.name());
        let (say, free) = match g {
            Gift::Ring if r.open == SLOTS => ("ha già tutti i posti".into(), false),
            Gift::Ring => (format!("da {} a {} posti", r.open, r.open + 1), true),
            Gift::Plague(_) => match r.plague {
                Some(old) => (format!("al posto di {}", old.name()), false),
                None => ("senza Piaga".into(), true),
            },
            Gift::Piece(_) if full => (format!("al posto di {last}"), false),
            Gift::Piece(_) => (format!("dopo {}", names(&r.pieces())), true),
        };
        c.say(Tag::FindRowText(k), format!("{}: {say}", ui::title(k)), if free { BONE } else { COLD });
    }
}
fn names(all: &[Piece]) -> String {
    all.iter().map(|p| p.name()).collect::<Vec<_>>().join(" e ")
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
    let all: [(bool, bool, String); 12] = [
        (
            flow.stage == Stage::Depot,
            b.walked > 7.0,
            format!(
                "{} {} {} {} per muoverti, {} per correre",
                k(Do::Ahead),
                k(Do::Left),
                k(Do::Back),
                k(Do::Right),
                k(Do::Run)
            ),
        ),
        (
            flow.stage == Stage::Depot,
            flow.toured,
            format!(
                "Tavolo, rastrelliera e banco dei miracoli si usano con {}. Quando sei pronto salta nella botola",
                k(Do::Use)
            ),
        ),
        (shift, look.toured, format!("{} apre la mappa: nidi, montacarichi e miracoli montati", k(Do::Map))),
        (
            shift && close(26.0),
            p.halo.last.is_some(),
            format!("Miracoli: premi {}, l'aureola si stringe sul mirino. Quando si chiude premi un clic", k(Do::Halo)),
        ),
        (shift, p.kit.since_wing < 0.3, format!("Colpo d'ala con {}: scatti dove vai, da fermo sali", k(Do::Wing))),
        (
            shift && p.kit.press > 0.45,
            p.kit.reload > 0.0,
            format!("Più spari, più la Caldaia sale di pressione. {} la sfiata in avanti e ricarica", k(Do::Reload)),
        ),
        (
            shift && dirty,
            look.arm == Arm::Scraper,
            "Il Raschiatoio, tasto 3, pulisce lo sporco e trancia le zampe".into(),
        ),
        (
            shift && short,
            sim.boxes.iter().any(|b| b.open),
            format!(
                "I colpi finiscono: apri le casse con {}, o chiama la stazione con {} quando è accesa",
                k(Do::Use),
                k(Do::Supply)
            ),
        ),
        (
            shift && here(sim, p).is_some_and(|n| n.throats.iter().any(|t| t.at.distance(p.pos) < 14.0)),
            here(sim, p).is_some_and(|n| n.alive() < n.throats.len()),
            "Le gole: strappa i petali, o spara dentro mentre si aprono. Due volte e soffocano".into(),
        ),
        (
            shift && look.arm == Arm::Scraper && sim.dirt(p.pos) > 0.05,
            p.kit.push.is_some(),
            "Col Raschiatoio tieni premuto il clic destro: carichi, raschi e spingi via tutti. Lascia e lanci il rotolo".into(),
        ),
        (shift && dirty && look.arm != Arm::Scraper, p.aim, "Il clic destro mira in prima persona".into()),
        (
            shift && !dirty && p.since_hurt > crate::sim::fly::PEACE && b.walked > 60.0,
            p.fly.is_some(),
            format!("Lontano dai guai tieni premuto {}: voli e sfondi muri e alberi. In volo, premilo con un lato: ti avviti", k(Do::Wing)),
        ),
    ];
    // ciò che si è fatto da soli non si spiega più
    let mut read = opts.tips;
    for (i, t) in all.iter().enumerate() {
        if t.0 && t.1 {
            read |= 1 << i;
        }
    }
    let shown = b.done.map(|d| d.0).or_else(|| (0..all.len()).find(|i| all[*i].0 && opts.tips & 1 << i == 0));
    if read != opts.tips {
        // resta un attimo, col segno di fatto
        b.done = shown.filter(|i| read & 1 << i != 0).map(|i| (i, 1.0));
        opts.tips = read;
        opts.save();
    }
    b.done = b.done.map(|d| (d.0, d.1 - dt)).filter(|d| d.1 > 0.0);
    let on = shown.filter(|_| opts.hints() && look.fixed.is_none());
    c.keep(Tag::Tip, on.is_some());
    if let Some(i) = on {
        let done = b.done.is_some();
        c.say(Tag::TipText, &all[i].2, if done { COAL } else { BONE });
        c.skin(Tag::Tip, |s| s.glow.w = if done { 1.0 } else { 0.0 });
    }
}

fn drill(c: &mut Canvas, sim: &Sim, look: &Look) {
    let say = if look.help {
        let mode = if look.mode == Mode::Dummy { "fermi" } else { "all'attacco" };
        format!(
            "Nemici {mode}\n\
             F1 fermi, F2 all'attacco, F5 da capo\n\
             4 uno scorticato e una pulce\n\
             5 un branco, 6 uno sciame, 7 un rigattiere\n\
             8 davanti al prossimo nido\n\
             V stile, B tratto\n\n\
             A sinistra, per terra, tutti i pezzi,\n\
             le Piaghe e gli Anelli\n\n\
             Abbattuti: {} scorticati, {} pulci, {} rigattieri\n\n\
             H nasconde queste righe",
            sim.kills, sim.squashed, sim.junked
        )
    } else {
        "H mostra i comandi del campo prova".into()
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
        0 => "Eri l'ultimo ricambio: il turno finisce qui".into(),
        1 => "Arriva l'ultimo ricambio".into(),
        n => format!("Arriva un ricambio, poi ne restano {}", n - 1),
    };
    c.say(Tag::DownTitle, if sim.players[0].gloom > 0.0 { "INGHIOTTITO" } else { "SEI A PEZZI" }, ALARM);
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
    let wait = flow.t > 4.0;
    let (title, say) = match flow.range {
        true => ("Campo prova".into(), "Un attimo che lo preparo".into()),
        false if wait => (flow.title(), "La zona si sta ancora formando".into()),
        false => (flow.title(), format!("Purifica {GOAL} nidi e torna al montacarichi")),
    };
    c.say(Tag::DropTitle, title, BONE);
    c.say(Tag::DropSay, say, BONE);
}

fn chart_update(c: &mut Canvas, sim: &Sim, all: &[Place], p: &Player, look: &Look) {
    let Some(s) = &sim.shift else { return };
    let pct = |at: Vec3| chart::spot(vec2(at.x, at.z)) * 100.0;
    c.say(Tag::MapTitle, format!("Zona {:04}", s.zone.seed % 10_000), BONE);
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
    for k in 0..ROUNDS {
        c.figure(Tag::MapRoundIcon(k), Tag::MapFigure(k), p.halo.deck.map(|d| d.0[k]), BONE);
    }
    if let Some(deck) = p.halo.deck {
        for (k, w) in deck.0.into_iter().enumerate() {
            let q = w.card();
            c.say(Tag::MapRound(k), q.name, BONE);
            c.say(Tag::MapRoundWhat(k), format!("{}. Consumo {:.0}, ricarica {:.0} s", q.brief, q.cost, q.wait), COLD);
        }
        c.say(Tag::MapReaction, "", LAMP);
        return;
    }
    let set = &p.halo.set;
    for k in 0..ROUNDS {
        let (r, el) = (&set.rounds[k], set.element(k));
        c.icon(Tag::MapRoundIcon(k), el.icon(), LAMP);
        let plague = r.plague.map_or(String::new(), |p| format!(", {}", p.name()));
        c.say(Tag::MapRound(k), format!("{}: {}{plague}", ui::title(k), names(&r.pieces())), BONE);
        let free = r.open - r.pieces().len();
        let free = match free {
            0 => String::new(),
            1 => ", un posto libero".into(),
            n => format!(", {n} posti liberi"),
        };
        let say = format!("{}. Consumo {:.0}, ricarica {:.0} s{free}", el.name(), set.cost(k), set.wait(k));
        c.say(Tag::MapRoundWhat(k), say, COLD);
    }
    let say = set.reaction().map_or(String::new(), |r| {
        format!("{} e {} insieme: {}", set.elements[0].name(), set.elements[1].name(), r.what())
    });
    c.say(Tag::MapReaction, say, LAMP);
}

/// Il disegno della zona, rifatto quando si cambia zona.
#[derive(Resource, Default)]
pub struct Chart {
    seed: Option<u32>,
    pub image: Handle<Image>,
    /// Il disegno in corso: ci vuole quasi un secondo, e il gioco non lo aspetta.
    coming: Option<std::sync::Mutex<std::sync::mpsc::Receiver<Vec<u8>>>>,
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
        if mt.burn > 0.0 { "brucia" } else { "non brucia" }
    } else {
        match matter::bite(arm.shot().pierce, mt.hard) {
            b if b >= 1.0 => "entra",
            b if b > 0.2 => "entra a fatica",
            _ => "la scalfisce appena",
        }
    };
    format!("{}, durezza {:.1}: {how}", mt.name, mt.hard).replace('.', ",")
}
