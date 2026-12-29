//! I fogli che si aprono sopra al gioco: menu, pausa, opzioni, comandi, tavolo della zona, rastrelliera, banco dei
//! miracoli, rapporto. Qui si disegnano; cosa fa ogni voce lo decide `flow.rs`.
use super::{bench, chart};
use super::flow::{Act, Ask, Flow, Sheet, Stage};
use super::hud::Chart;
use super::icons::Icon;
use super::opts::{KEYS, LIST, Opts, name};
use super::ui::{self, ALARM, BONE, COAL, COLD, GRACE, Kit, LAMP, Panel, RUST, SKY, SOOT, Sign, alter, column, free, middle, row};
use crate::sim::arms::{DRUM, SPARE_DRUM, SPARE_TANK, TANK};
use crate::sim::nest::Kind;
use crate::sim::pay::PARTS;
use crate::sim::quest::{RANKS, rank_name, worth};
use crate::sim::shift::{End, SPARES};
use crate::sim::Arm;
use bevy::prelude::*;
use bevy::ui_render::prelude::MaterialNode;

/// La voce `k` del foglio aperto, e quanto è accesa quando non è scelta.
#[derive(Component)]
pub struct Row {
    pub k: usize,
    rest: f32,
}
/// Il binario di una barra: trascinandolo si cambia la voce `0` delle opzioni.
#[derive(Component)]
pub struct Track(pub usize);
/// Cambia colore quando la sua voce è scelta.
#[derive(Component)]
pub struct Dye(usize, Color);
#[derive(Component)]
pub struct Page(f32);
#[derive(Component)]
pub struct White;
/// La spiegazione della voce scelta.
#[derive(Component)]
pub struct Hint;
/// Un numero del rapporto che sale fino a `to`, partendo dopo `wait` secondi.
#[derive(Component)]
pub struct Count {
    to: f32,
    wait: f32,
    clock: bool,
}

pub fn setup(mut cmd: Commands) {
    cmd.spawn((White, free(|n| (n.width, n.height) = (percent(100), percent(100))), BackgroundColor(Color::NONE)))
        .insert(GlobalZIndex(20));
}

/// Il foglio che si sta disegnando.
pub struct Leaf<'a> {
    pub kit: Kit,
    panels: &'a mut Assets<Panel>,
    acts: Vec<Act>,
    pub flow: &'a Flow,
    pub opts: &'a Opts,
}
impl Leaf<'_> {
    pub fn skin(&mut self, p: Panel) -> MaterialNode<Panel> {
        MaterialNode(self.panels.add(p))
    }
    pub fn head(&self, p: &mut ChildSpawnerCommands, s: impl Into<String>, size: f32, c: Color) {
        p.spawn((self.kit.head(s, size, c), ui::shade()));
    }
    pub fn say(&self, p: &mut ChildSpawnerCommands, s: impl Into<String>, size: f32, c: Color) {
        p.spawn(self.kit.say(s, size, c));
    }
    pub fn key(&mut self, p: &mut ChildSpawnerCommands, s: &str, size: f32) {
        self.kit.key(p, self.panels, s, size, BONE);
    }
    /// Un foglio di cuoio appeso alla sua stecca d'ottone.
    pub fn plate(
        &mut self,
        p: &mut ChildSpawnerCommands,
        node: Node,
        f: impl FnOnce(&mut Self, &mut ChildSpawnerCommands),
    ) {
        let (skin, rod) = (self.skin(Panel::plate(1.0)), self.skin(Panel::rod()));
        let at = free(|n| (n.left, n.right, n.top, n.height) = (px(-26), px(-26), px(-22), px(42)));
        p.spawn((skin, node)).with_children(|c| {
            c.spawn((rod, at));
            f(self, c);
        });
    }
    /// Un titolo sulla stola, che sporge dal foglio a sinistra.
    pub fn sash(&mut self, p: &mut ChildSpawnerCommands, s: impl Into<String>, size: f32, out: f32) {
        let skin = self.skin(Panel::sash());
        let node = Node {
            height: px(size * 1.9),
            align_self: AlignSelf::Start,
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            margin: UiRect::left(px(-out)),
            padding: UiRect::new(px(out), px(size * 2.0), px(0), px(size * 0.08)),
            ..default()
        };
        p.spawn((skin, node)).with_child((self.kit.head(s, size, COAL), TextLayout::no_wrap()));
    }
    /// Una voce che si può scegliere: con `thick` 1 è una targhetta di smalto, con 0 si vede solo da scelta. `rest` è
    /// quanto resta accesa quando non lo è.
    pub fn hot(
        &mut self,
        p: &mut ChildSpawnerCommands,
        act: Act,
        node: Node,
        thick: f32,
        rest: f32,
        f: impl FnOnce(&mut Self, &mut ChildSpawnerCommands, usize),
    ) {
        let k = self.acts.len();
        self.acts.push(act);
        let on = k == self.flow.pick;
        let skin = self.skin(Panel::sign(thick).lit(if on { 1.0 } else { rest }));
        p.spawn((Row { k, rest }, skin, node)).with_children(|c| f(self, c, k));
    }
    pub fn dyed(&self, k: usize, c: Color) -> (Dye, Color) {
        (Dye(k, c), if k == self.flow.pick { COAL } else { c })
    }
    pub fn hot_head(&self, p: &mut ChildSpawnerCommands, k: usize, s: impl Into<String>, size: f32, c: Color) {
        let (dye, now) = self.dyed(k, c);
        p.spawn((dye, self.kit.head(s, size, now)));
    }
    pub fn hot_say(&self, p: &mut ChildSpawnerCommands, k: usize, s: impl Into<String>, size: f32, c: Color) {
        let (dye, now) = self.dyed(k, c);
        p.spawn((dye, self.kit.say(s, size, now)));
    }
    /// Un pulsante con una scritta.
    pub fn button(&mut self, p: &mut ChildSpawnerCommands, act: Act, s: &str, size: f32) {
        let node = Node {
            padding: UiRect::new(px(size * 0.7), px(size * 0.8), px(size * 0.26), px(size * 0.34)),
            align_self: AlignSelf::Start,
            ..default()
        };
        self.hot(p, act, node, 1.0, 0.0, |l, p, k| l.hot_head(p, k, s, size, COAL));
    }
    /// In fondo al foglio: che tasti servono.
    pub fn foot(&mut self, p: &mut ChildSpawnerCommands, all: &[(&str, &str)]) {
        p.spawn(row(8.0)).with_children(|p| {
            for (key, what) in all {
                self.key(p, key, 23.0);
                p.spawn((self.kit.say(*what, 17.0, COLD), Node { margin: UiRect::right(px(12)), ..default() }));
            }
        });
    }
    pub fn hint(&self, p: &mut ChildSpawnerCommands, size: f32, c: Color) {
        p.spawn((Hint, self.kit.say(explain(self.acts.get(self.flow.pick)), size, c)));
    }
}

/// Ridisegna il foglio quando cambia, e tiene accesa la voce scelta.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    mut cmd: Commands,
    time: Res<Time>,
    mut flow: ResMut<Flow>,
    opts: Res<Opts>,
    kit: Res<Kit>,
    chart: Res<Chart>,
    mut panels: ResMut<Assets<Panel>>,
    mut pages: Query<(Entity, &mut Page, &mut UiTransform)>,
    rows: Query<(&Row, &MaterialNode<Panel>)>,
    mut dyes: Query<(&Dye, Option<&mut TextColor>, Option<&mut ImageNode>), Without<Hint>>,
    mut white: Single<&mut BackgroundColor, With<White>>,
    mut shown: Local<Option<Sheet>>,
    mut hints: Query<&mut Text, (With<Hint>, Without<Count>)>,
    mut counts: Query<(&Count, &mut Text), Without<Hint>>,
) {
    white.0 = Color::srgba(1.0, 0.97, 0.88, flow.white.clamp(0.0, 1.0));
    if *shown != Some(flow.sheet) || flow.dirty {
        let fresh = *shown != Some(flow.sheet);
        *shown = Some(flow.sheet);
        flow.dirty = false;
        pages.iter().for_each(|p| cmd.entity(p.0).despawn());
        let mut l = Leaf { kit: kit.clone(), panels: &mut panels, acts: vec![], flow: &flow, opts: &opts };
        if flow.sheet != Sheet::None {
            page(&mut cmd, &mut l, &chart, if fresh { 0.0 } else { 1.0 });
        }
        flow.acts = l.acts;
        flow.pick = flow.pick.min(flow.acts.len().saturating_sub(1));
        return;
    }
    let dt = time.delta_secs();
    for (_, mut p, mut t) in &mut pages {
        if p.0 < 1.0 {
            p.0 = (p.0 + dt / 0.16).min(1.0);
            t.translation = Val2::px(-34.0 * (1.0 - p.0).powi(3), 0.0);
        }
    }
    let k = 1.0 - (-26.0 * dt).exp();
    for (r, h) in &rows {
        let on = r.k == flow.pick;
        alter(&mut panels, &h.0, |s| {
            let to = if on { 1.0 } else { r.rest };
            s.glow.w += (to - s.glow.w) * k;
            if (s.glow.w - to).abs() < 0.01 {
                s.glow.w = to;
            }
        });
    }
    for (d, text, image) in &mut dyes {
        let c = if d.0 == flow.pick { COAL } else { d.1 };
        if let Some(mut t) = text {
            t.set_if_neq(TextColor(c));
        }
        if let Some(mut i) = image
            && i.color != c
        {
            i.color = c;
        }
    }
    let say = explain(flow.acts.get(flow.pick));
    for mut t in &mut hints {
        if t.0 != say {
            t.0 = say.into();
        }
    }
    for (c, mut t) in &mut counts {
        let u = ((flow.t - c.wait) / 0.55).clamp(0.0, 1.0);
        let v = c.to * (1.0 - (1.0 - u).powi(3));
        let s = if c.clock { clock(v) } else { format!("{v:.0}") };
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// Cosa fa la voce scelta.
fn explain(act: Option<&Act>) -> &'static str {
    match act {
        Some(Act::Turn(k)) => LIST[*k].what,
        Some(Act::Card(w)) => w.card().brief,
        _ => "",
    }
}

fn clock(t: f32) -> String {
    format!("{}:{:02}", t as u32 / 60, t as u32 % 60)
}

fn page(cmd: &mut Commands, l: &mut Leaf, chart: &Chart, t: f32) {
    let sheet = l.flow.sheet;
    // il deposito resta in vista dietro al menu; altrove si scurisce, perché ciò che si legge venga prima
    let dark = match sheet {
        Sheet::Main => 0.0,
        Sheet::Wonders | Sheet::Wonder => 0.80,
        _ => 0.66,
    };
    let node = Node {
        width: percent(100),
        height: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..free(|_| {})
    };
    cmd.spawn((Page(t), UiTransform::IDENTITY, node, GlobalZIndex(10))).with_children(|p| {
        // più largo dello schermo: scivolando non scopre il bordo
        let veil = free(|n| (n.left, n.width, n.height) = (percent(-10), percent(120), percent(100)));
        p.spawn((veil, BackgroundColor(Color::srgba(0.006, 0.010, 0.008, dark))));
        match sheet {
            Sheet::Main => main(l, p),
            Sheet::Pause => pause(l, p),
            Sheet::Options => options(l, p),
            Sheet::Keys => keys(l, p),
            Sheet::Sure(a) => sure(l, p, a),
            Sheet::Report => report(l, p),
            Sheet::Wonders => bench::all(l, p),
            Sheet::Wonder => bench::one(l, p),
            Sheet::Table => table(l, p, chart),
            Sheet::Rack => rack(l, p),
            Sheet::None => {}
        }
    });
}

/// Voci grandi senza targa sotto: si accende solo quella scelta.
fn list(l: &mut Leaf, p: &mut ChildSpawnerCommands, all: &[(Act, &str)], size: f32) {
    for (act, s) in all {
        let node = Node {
            // la stola entra dal bordo dello schermo, e a destra ha la coda
            margin: UiRect::left(px(-84)),
            padding: UiRect::new(px(84), px(size * 1.9), px(size * 0.26), px(size * 0.34)),
            align_self: AlignSelf::Start,
            ..default()
        };
        l.hot(p, *act, node, 0.0, 0.0, |l, p, k| {
            let (dye, now) = l.dyed(k, BONE);
            p.spawn((dye, l.kit.head(*s, size, now), ui::shade()));
        });
    }
}

fn main(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let at = free(|n| {
        (n.left, n.bottom, n.flex_direction, n.row_gap) = (px(64), px(56), FlexDirection::Column, px(4));
    });
    p.spawn(at).with_children(|p| {
        let all = [
            (Act::Play, "PLAY"),
            (Act::Open(Sheet::Keys), "CONTROLS"),
            (Act::Open(Sheet::Options), "OPTIONS"),
            (Act::Quit, "QUIT"),
        ];
        list(l, p, &all, 46.0);
    });
}

fn pause(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let at = free(|n| {
        (n.left, n.top, n.height) = (px(64), px(0), percent(100));
        (n.flex_direction, n.justify_content, n.row_gap) = (FlexDirection::Column, JustifyContent::Center, px(4));
    });
    let stage = l.flow.stage;
    p.spawn(at).with_children(|p| {
        l.head(p, "PAUSED", 76.0, BONE);
        let leave = match stage {
            Stage::Depot => (Act::Menu, "MAIN MENU"),
            Stage::Shift => (Act::Open(Sheet::Sure(Ask::Leave)), "ABANDON SHIFT"),
            _ => (Act::Depot, "BACK TO DEPOT"),
        };
        let quit = if stage == Stage::Shift { Act::Open(Sheet::Sure(Ask::Quit)) } else { Act::Quit };
        let all = [
            (Act::Resume, "RESUME"),
            (Act::Open(Sheet::Keys), "CONTROLS"),
            (Act::Open(Sheet::Options), "OPTIONS"),
            leave,
            (quit, "QUIT"),
        ];
        list(l, p, &all, 42.0);
    });
}

fn sure(l: &mut Leaf, p: &mut ChildSpawnerCommands, a: Ask) {
    let (title, what, yes) = match a {
        Ask::Leave => ("Abandon the shift?", "This zone pays nothing, and you lose half of what you earned below.", "ABANDON"),
        Ask::Quit => ("Quit the game?", "This zone pays nothing, and you lose half of what you earned below.", "QUIT"),
        Ask::Reset => {
            ("Reset everything?", "Options and keys go back to default. Your miracles stay.", "RESET")
        }
    };
    let node = Node { padding: UiRect::new(px(46), px(56), px(36), px(48)), ..column(14.0) };
    l.plate(p, node, |l, p| {
        l.sash(p, title, 36.0, 60.0);
        l.say(p, what, 24.0, BONE);
        p.spawn(Node { margin: UiRect::top(px(10)), ..row(14.0) }).with_children(|p| {
            // si parte da quella che non fa danni
            l.button(p, Act::Back, "NO, STAY", 30.0);
            l.button(p, Act::Yes(a), yes, 30.0);
        });
    });
}

/// Un foglio grande: titolo, contenuto, e in fondo i tasti.
fn board(
    l: &mut Leaf,
    p: &mut ChildSpawnerCommands,
    title: &str,
    foot: &[(&str, &str)],
    f: impl FnOnce(&mut Leaf, &mut ChildSpawnerCommands),
) {
    let node = Node { padding: UiRect::new(px(46), px(48), px(34), px(44)), ..column(14.0) };
    l.plate(p, node, |l, p| {
        l.sash(p, title, 38.0, 64.0);
        f(l, p);
        l.foot(p, foot);
    });
}

/// La licenza delle voci chiede che si legga nel gioco: il resto dei suoni non lo chiede. Vedi `tools/suoni/FONTI.md`.
const VOICES: &str =
    "Choirs derived from VocalSet (Wilkins, Seetharaman, Wahl, Pardo 2018), licensed CC BY 4.0, modified";
fn options(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let foot = [("LEFT", "less"), ("RIGHT", "more"), ("ESC", "back")];
    board(l, p, "OPTIONS", &foot, |l, p| {
        p.spawn(Node { column_gap: px(44), ..default() }).with_children(|p| {
            for half in [["MOUSE", "VIEW", "SOUND"], ["DISPLAY", "INTERFACE", ""]] {
                p.spawn(Node { width: px(524), ..column(3.0) }).with_children(|p| {
                    for g in half.into_iter().filter(|g| !g.is_empty()) {
                        p.spawn((l.kit.head(g, 20.0, LAMP), Node { margin: UiRect::top(px(8)), ..default() }));
                        for k in (0..LIST.len()).filter(|k| LIST[*k].group == g) {
                            entry(l, p, k);
                        }
                    }
                });
            }
        });
        p.spawn(Node { height: px(26), ..default() }).with_children(|p| l.hint(p, 20.0, COLD));
        p.spawn(row(14.0)).with_children(|p| {
            l.button(p, Act::Back, "DONE", 28.0);
            l.button(p, Act::Open(Sheet::Sure(Ask::Reset)), "RESET TO DEFAULT", 28.0);
        });
        l.say(p, VOICES, 14.0, COLD);
    });
}
fn entry(l: &mut Leaf, p: &mut ChildSpawnerCommands, k: usize) {
    let node = Node {
        width: px(524),
        height: px(40),
        padding: UiRect::new(px(14), px(38), px(0), px(0)),
        justify_content: JustifyContent::SpaceBetween,
        ..row(10.0)
    };
    l.hot(p, Act::Turn(k), node, 0.0, 0.0, |l, p, i| {
        l.hot_say(p, i, LIST[k].name, 23.0, BONE);
        p.spawn(row(12.0)).with_children(|p| {
            if let Some(v) = l.opts.level(k) {
                let skin = l.skin(Panel::bar(BONE, 0).level(v));
                p.spawn((Track(k), skin, Node { width: px(170), height: px(20), ..default() }));
            }
            let wide = Node { width: px(62), justify_content: JustifyContent::End, ..default() };
            p.spawn(wide).with_children(|p| l.hot_head(p, i, l.opts.show(k), 23.0, BONE));
        });
    });
}

fn keys(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let foot = [("ENTER", "change the key"), ("ESC", "back")];
    board(l, p, "CONTROLS", &foot, |l, p| {
        p.spawn(Node { column_gap: px(44), ..default() }).with_children(|p| {
            p.spawn(Node { width: px(470), ..column(1.0) }).with_children(|p| {
                l.say(p, "Pick a row and press the key you want", 19.0, COLD);
                for k in 0..KEYS.len() {
                    let node = Node {
                        width: px(470),
                        height: px(38),
                        padding: UiRect::new(px(14), px(38), px(0), px(0)),
                        justify_content: JustifyContent::SpaceBetween,
                        ..row(10.0)
                    };
                    l.hot(p, Act::Bind(k), node, 0.0, 0.0, |l, p, i| {
                        l.hot_say(p, i, KEYS[k].2, 22.0, BONE);
                        if l.flow.bind == Some(k) {
                            l.hot_head(p, i, "press a key...", 20.0, BONE);
                        } else {
                            l.key(p, name(l.opts.keys[k]), 28.0);
                        }
                    });
                }
            });
            p.spawn(Node { width: px(520), ..column(9.0) }).with_children(|p| {
                l.say(p, "These are fixed", 19.0, COLD);
                let halo = l.opts.say(super::opts::Do::Halo);
                for (all, what) in [
                    (vec!["LEFT CLICK"], "Fire. With the Scraper, swing as often as you like"),
                    (vec!["RIGHT CLICK"], "Aim in first person. Scraper: hold to shovel, tap to smash"),
                    (vec!["1", "2", "3"], "Boiler, Punch, Scraper. The wheel works too"),
                    (vec!["1", "2", "3", "4"], "While casting: which miracle. The wheel works too"),
                    (vec!["ESC"], "Pause"),
                ]
                .into_iter()
                {
                    p.spawn(row(6.0)).with_children(|p| {
                        for k in all {
                            l.key(p, k, 27.0);
                        }
                        l.say(p, what, 19.0, BONE);
                    });
                }
                p.spawn((l.kit.head("HOW TO CAST A MIRACLE", 20.0, LAMP), Node { margin: UiRect::top(px(10)), ..default() }));
                let how = "Press the halo key to start casting: you see right away where the miracle will land. Pick one, \
                           aim and click. Right click, or the same key, takes you out.";
                p.spawn((l.kit.say(how, 19.0, BONE), Node { max_width: px(510), ..default() }));
                p.spawn(row(6.0)).with_children(|p| {
                    for (k, what) in [(halo, "goes in"), ("1", ""), ("4", "choose"), ("LEFT CLICK", "cast"), ("RIGHT CLICK", "leave")] {
                        l.key(p, k, 27.0);
                        if k == "1" {
                            l.say(p, "-", 19.0, COLD);
                        } else {
                            l.say(p, what, 18.0, BONE);
                        }
                    }
                });
            });
        });
        l.button(p, Act::Back, "DONE", 28.0);
    });
}

// ----------------------------------------------------------------------------------------------- il deposito

fn table(l: &mut Leaf, p: &mut ChildSpawnerCommands, chart: &Chart) {
    let zone = l.flow.zone.clone();
    let (goal, rank) = (zone.goal(), l.flow.ledger.rank);
    let foot = [("ENTER", "choose"), ("ESC", "close")];
    let title = format!("{}, {}", l.flow.title(), l.flow.sky());
    board(l, p, &title, &foot, |l, p| {
        p.spawn(Node { column_gap: px(30), ..default() }).with_children(|p| {
            let image = ImageNode { image: chart.image.clone(), ..default() };
            p.spawn((image, Node { width: px(540), height: px(540), ..default() })).with_children(|p| {
                for (at, icon, c) in chart::plan(&zone) {
                    let q = chart::spot(at) * 100.0;
                    let id = p.spawn(l.kit.icon(icon, 36.0, c)).id();
                    p.commands().entity(id).insert(free(|n| {
                        (n.width, n.height, n.left, n.top) = (px(36), px(36), percent(q.x), percent(q.y));
                        n.margin = UiRect { left: px(-18), top: px(-18), ..default() };
                    }));
                }
            });
            p.spawn(Node { width: px(400), ..column(12.0) }).with_children(|p| {
                l.head(p, goal.name(), 32.0, LAMP);
                l.say(p, goal.what(), 21.0, BONE);
                for (kind, one, many, what) in [
                    (Kind::Womb, "womb", "wombs", "Dug-out rooms and tunnels, the biggest of all"),
                    (Kind::Ossuary, "ossuary", "ossuaries", "The carcass of a beast, above ground"),
                    (Kind::Crypt, "crypt", "crypts", "A cave held up by pillars"),
                ] {
                    let n = zone.count(kind);
                    if n == 0 {
                        continue;
                    }
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(l.kit.icon(kind.icon(), 44.0, chart::FOUL));
                        p.spawn(column(0.0)).with_children(|p| {
                            l.head(p, format!("{n} {}", if n == 1 { one } else { many }), 25.0, BONE);
                            l.say(p, what, 18.0, COLD);
                        });
                    });
                }
                for (icon, c, what) in
                    [(Icon::Me, BONE, "Where you land"), (Icon::Lift, SKY, "Where the lift comes down")]
                {
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(l.kit.icon(icon, 32.0, c));
                        l.say(p, what, 20.0, BONE);
                    });
                }
                // quanto dev'essere dura: più lo è, più paga
                p.spawn(Node { height: px(2), ..default() });
                let say = format!("Level {rank}, {}: pay x{:.2}", rank_name(rank), worth(rank));
                l.say(p, say, 21.0, BONE);
                p.spawn(row(8.0)).with_children(|p| {
                    for n in 1..=RANKS.len() as u32 {
                        let node = Node { ..middle(60.0, 46.0) };
                        let mine = if n == rank { 0.8 } else { 0.0 };
                        l.hot(p, Act::Level(n), node, 1.0, mine, |l, p, i| l.hot_head(p, i, n.to_string(), 24.0, COAL));
                    }
                });
                p.spawn(row(12.0)).with_children(|p| {
                    l.button(p, Act::Back, "TAKE IT", 28.0);
                    l.button(p, Act::Reroll, "ANOTHER ZONE", 28.0);
                });
            });
        });
    });
}

fn rack(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let foot = [("ESC", "close")];
    board(l, p, "WEAPON RACK", &foot, |l, p| {
        let bank = l.flow.ledger.bank;
        p.spawn(row(30.0)).with_children(|p| {
            l.say(p, "One mod per weapon. Once bought it is yours: fit it or take it off for free.", 21.0, COLD);
            l.head(p, format!("{bank} obols"), 26.0, LAMP);
        });
        p.spawn(Node { column_gap: px(18), ..default() }).with_children(|p| {
            for (arm, icon, key, name, post, what, how) in [
                (
                    Arm::Boiler,
                    Icon::Boiler,
                    "1",
                    "Boiler",
                    "Primary",
                    "The more you fire, the faster it gets. In the red, every shot goes from body to body.",
                    format!("{TANK} rounds and {SPARE_TANK} spare. Reloading vents steam forward: it pushes back and cleans."),
                ),
                (
                    Arm::Punch,
                    Icon::Punch,
                    "2",
                    "Punch",
                    "Secondary",
                    "A single shot that opens a corridor through the crowd, up to 45 metres. Pierces armour.",
                    format!("{DRUM} shells in the drum and {SPARE_DRUM} spare."),
                ),
                (
                    Arm::Scraper,
                    Icon::Scraper,
                    "3",
                    "Scraper",
                    "Melee",
                    "Light swings for as long as you like. Hold right click: the blade grows and shovels everything up and away. Tap it: an overhead smash.",
                    "Never runs out. Shovel and smash cost breath, like running and wing beats.".into(),
                ),
            ] {
                let skin = l.skin(Panel::sign(1.0));
                let node = Node { width: px(340), padding: UiRect::new(px(20), px(22), px(14), px(20)), ..column(8.0) };
                p.spawn((skin, node)).with_children(|p| {
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(0.0) }).with_children(|p| {
                        // grande, e un po' fuori dal suo spazio: attorno alla figura c'è già del vuoto
                        let air = Node { height: px(96), margin: UiRect::left(px(-10)), align_items: AlignItems::Center, ..default() };
                        p.spawn(air).with_children(|p| drop(p.spawn(l.kit.icon(icon, 128.0, COAL))));
                        l.key(p, key, 36.0);
                    });
                    p.spawn(l.kit.head(name, 34.0, COAL));
                    l.say(p, post, 19.0, RUST);
                    l.say(p, what, 21.0, COAL);
                    l.say(p, how, 19.0, SOOT);
                    for m in PARTS.iter().filter(|m| m.arm == arm) {
                        let (has, on) = (l.flow.ledger.has(m.part), l.flow.ledger.mods.has(m.part));
                        let node = Node {
                            width: px(298),
                            padding: UiRect::new(px(14), px(16), px(5), px(8)),
                            ..column(0.0)
                        };
                        l.hot(p, Act::Fit(m.part), node, 0.0, if on { 0.8 } else { 0.0 }, |l, p, i| {
                            let state = match (on, has) {
                                (true, _) => "FITTED".into(),
                                (_, true) => "FIT".into(),
                                _ => format!("{} obols", m.price),
                            };
                            let poor = !has && bank < m.price;
                            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, width: percent(100), ..row(8.0) }).with_children(|p| {
                                l.hot_head(p, i, m.name, 21.0, COAL);
                                l.hot_head(p, i, state, 18.0, if poor { SOOT.with_alpha(0.55) } else { RUST });
                            });
                            l.hot_say(p, i, m.what, 17.0, SOOT);
                        });
                    }
                });
            }
        });
        l.button(p, Act::Back, "DONE", 28.0);
    });
}

// ------------------------------------------------------------------------------------------------ il rapporto

fn report(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let Some(t) = l.flow.tally.clone() else { return };
    let (title, say, tone) = match t.end {
        End::Lost => ("SHIFT FAILED", "You fell, and there were no spares left", ALARM),
        _ if t.won => ("SHIFT COMPLETE", "Objective done, and you made it to the lift", GRACE),
        _ => ("SHIFT CUT SHORT", "You came up before the objective was done", BONE),
    };
    let node = Node { width: px(820), padding: UiRect::new(px(50), px(54), px(36), px(48)), ..column(12.0) };
    l.plate(p, node, |l, p| {
        l.sash(p, title, 50.0, 72.0);
        l.say(p, say, 26.0, tone);
        l.say(p, format!("{}, {}. Level {}, {}", l.flow.title(), t.goal.name(), t.rank, rank_name(t.rank)), 20.0, COLD);
        // i nidi, uno per uno: accesi quelli purificati
        p.spawn(Node { margin: UiRect::vertical(px(6)), ..row(12.0) }).with_children(|p| {
            for (kind, pure) in &t.nests {
                let skin = l.skin(Panel::sign(1.0).lit(if *pure { 1.0 } else { 0.0 }));
                let node = Node {
                    width: px(96),
                    height: px(84),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                p.spawn((skin, node)).with_children(|p| {
                    p.spawn(l.kit.icon(kind.icon(), 44.0, if *pure { COAL } else { SOOT }));
                    l.say(p, if *pure { "pure" } else { "foul" }, 18.0, if *pure { COAL } else { SOOT });
                });
            }
            let pure = t.nests.iter().filter(|n| n.1).count();
            l.head(p, format!("{pure} of {}", t.nests.len()), 34.0, BONE);
        });
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(10), ..default() }).with_children(|p| {
            let all = [
                (Icon::Flayed, "Flayed killed", t.flayed as f32, false),
                (Icon::Flea, "Fleas squashed", t.fleas as f32, false),
                (Icon::Hoarder, "Hoarders killed", t.hoard as f32, false),
                (Icon::Clock, "Shift length", t.time, true),
            ];
            for (k, (icon, what, to, time)) in all.into_iter().enumerate() {
                p.spawn(Node { width: px(322), ..row(12.0) }).with_children(|p| {
                    p.spawn(l.kit.icon(icon, 42.0, COLD));
                    p.spawn(column(0.0)).with_children(|p| {
                        p.spawn((Count { to, wait: 0.25 + 0.16 * k as f32, clock: time }, l.kit.head("0", 30.0, BONE)));
                        l.say(p, what, 18.0, COLD);
                    });
                });
            }
        });
        // la paga di questa zona, voce per voce, e quella che si ha addosso
        p.spawn(Node { width: percent(100), margin: UiRect::top(px(4)), ..column(2.0) }).with_children(|p| {
            let line = |l: &Leaf, p: &mut ChildSpawnerCommands, what: String, n: String, size: f32, c: Color| {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, width: px(660), ..row(0.0) }).with_children(|p| {
                    l.say(p, what, size, c);
                    l.head(p, n, size, c);
                });
            };
            for (what, n) in &t.bill.lines {
                line(l, p, what.clone(), n.to_string(), 20.0, COLD);
            }
            let k = worth(t.rank);
            line(l, p, format!("This zone, level {} pays x{k:.2}", t.rank), t.bill.total.to_string(), 23.0, BONE);
            match t.paid {
                Some(n) => line(l, p, format!("You drop half of the {} obols you carried. Banked", t.held), n.to_string(), 26.0, ALARM),
                None => line(l, p, "Obols you are carrying".into(), t.held.to_string(), 28.0, LAMP),
            }
        });
        let on = t.paid.is_none();
        let spares = (SPARES - t.spent + 1).min(SPARES);
        p.spawn(row(6.0)).with_children(|p| {
            l.say(p, if on { "Spares if you go deeper" } else { "Spares left" }, 19.0, COLD);
            for k in 0..SPARES {
                let left = k < if on { spares } else { SPARES - t.spent };
                p.spawn(l.kit.icon(Icon::Spare, 32.0, if left { BONE } else { COLD.with_alpha(0.3) }));
            }
        });
        if on {
            let next = l.flow.ledger.rank + l.flow.deep + 1;
            let say = format!("Go up and bank all of it, or ride straight into a level {next} zone. Fail there and half is gone.");
            l.say(p, say, 20.0, BONE);
        }
        p.spawn(Node { margin: UiRect::top(px(6)), ..row(14.0) }).with_children(|p| {
            if on {
                l.button(p, Act::Depot, "BANK IT", 32.0);
                l.button(p, Act::Deeper, "GO DEEPER", 32.0);
            } else {
                l.button(p, Act::Depot, "BACK TO DEPOT", 32.0);
            }
            l.button(p, Act::Quit, "QUIT", 32.0);
        });
    });
}
