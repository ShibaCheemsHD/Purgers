//! I fogli che si aprono sopra al gioco: menu, pausa, opzioni, comandi, tavolo della zona, rastrelliera, banco dei
//! miracoli, rapporto. Qui si disegnano; cosa fa ogni voce lo decide `flow.rs`.
use super::{bench, chart};
use super::flow::{Act, Ask, Flow, Sheet, Stage};
use super::hud::Chart;
use super::icons::Icon;
use super::opts::{KEYS, LIST, Opts, name};
use super::ui::{self, ALARM, BONE, COAL, COLD, GRACE, Kit, LAMP, Panel, RUST, SKY, SOOT, Sign, alter, column, free, row};
use crate::sim::deck::LIVE;
use crate::sim::arms::{DRUM, SPARE_DRUM, SPARE_TANK, TANK};
use crate::sim::miracle::{Element, Loadout, ROLES, ROUNDS};
use crate::sim::nest::Kind;
use crate::sim::shift::{End, SPARES};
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
/// La spiegazione della voce scelta: titolo, testo, numeri.
#[derive(Component)]
pub struct Hint(usize);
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
    pub fn hint(&self, p: &mut ChildSpawnerCommands, k: usize, size: f32, c: Color) {
        let s = explain(self.acts.get(self.flow.pick), self.flow, self.opts);
        if k == 0 {
            p.spawn((Hint(k), self.kit.head(s[k].clone(), size, c)));
        } else {
            p.spawn((Hint(k), self.kit.say(s[k].clone(), size, c)));
        }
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
    mut hints: Query<(&Hint, &mut Text), Without<Count>>,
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
    let say = explain(flow.acts.get(flow.pick), &flow, &opts);
    for (h, mut t) in &mut hints {
        if t.0 != say[h.0] {
            t.0 = say[h.0].clone();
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
            Sheet::Altar => altar(l, p),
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
            (Act::Play, "INIZIA PARTITA"),
            (Act::Open(Sheet::Keys), "COMANDI"),
            (Act::Open(Sheet::Options), "OPZIONI"),
            (Act::Quit, "CHIUDI IL GIOCO"),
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
        l.head(p, "PAUSA", 76.0, BONE);
        let leave = match stage {
            Stage::Depot => (Act::Menu, "MENU INIZIALE"),
            Stage::Shift => (Act::Open(Sheet::Sure(Ask::Leave)), "ABBANDONA IL TURNO"),
            _ => (Act::Depot, "TORNA AL DEPOSITO"),
        };
        let quit = if stage == Stage::Shift { Act::Open(Sheet::Sure(Ask::Quit)) } else { Act::Quit };
        let all = [
            (Act::Resume, "RIPRENDI"),
            (Act::Open(Sheet::Keys), "COMANDI"),
            (Act::Open(Sheet::Options), "OPZIONI"),
            leave,
            (quit, "CHIUDI IL GIOCO"),
        ];
        list(l, p, &all, 42.0);
    });
}

fn sure(l: &mut Leaf, p: &mut ChildSpawnerCommands, a: Ask) {
    let (title, what, yes) = match a {
        Ask::Leave => ("Abbandoni il turno?", "Torni al deposito e ciò che hai trovato resta giù.", "ABBANDONA"),
        Ask::Quit => ("Chiudi il gioco?", "Il turno in corso va perso.", "CHIUDI"),
        Ask::Reset => {
            ("Rimetti tutto com'era?", "Opzioni e tasti tornano quelli di partenza. I miracoli restano.", "RIMETTI")
        }
    };
    let node = Node { padding: UiRect::new(px(46), px(56), px(36), px(48)), ..column(14.0) };
    l.plate(p, node, |l, p| {
        l.sash(p, title, 36.0, 60.0);
        l.say(p, what, 24.0, BONE);
        p.spawn(Node { margin: UiRect::top(px(10)), ..row(14.0) }).with_children(|p| {
            // si parte da quella che non fa danni
            l.button(p, Act::Back, "NO, RESTA", 30.0);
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
    "Cori ricavati da VocalSet (Wilkins, Seetharaman, Wahl, Pardo 2018), licenza CC BY 4.0, modificati";
fn options(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let foot = [("SINISTRA", "meno"), ("DESTRA", "più"), ("ESC", "indietro")];
    board(l, p, "OPZIONI", &foot, |l, p| {
        p.spawn(Node { column_gap: px(44), ..default() }).with_children(|p| {
            for half in [["MOUSE", "VISUALE", "SUONO"], ["SCHERMO", "INTERFACCIA", ""]] {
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
        p.spawn(Node { height: px(26), ..default() }).with_children(|p| l.hint(p, 1, 20.0, COLD));
        p.spawn(row(14.0)).with_children(|p| {
            l.button(p, Act::Back, "FATTO", 28.0);
            l.button(p, Act::Open(Sheet::Sure(Ask::Reset)), "COM'ERA ALL'INIZIO", 28.0);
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
    let foot = [("INVIO", "cambia il tasto"), ("ESC", "indietro")];
    board(l, p, "COMANDI", &foot, |l, p| {
        p.spawn(Node { column_gap: px(44), ..default() }).with_children(|p| {
            p.spawn(Node { width: px(470), ..column(1.0) }).with_children(|p| {
                l.say(p, "Scegli una riga e premi il tasto che vuoi", 19.0, COLD);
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
                            l.hot_head(p, i, "premi un tasto...", 20.0, BONE);
                        } else {
                            l.key(p, name(l.opts.keys[k]), 28.0);
                        }
                    });
                }
            });
            p.spawn(Node { width: px(520), ..column(9.0) }).with_children(|p| {
                l.say(p, "Questi restano fissi", 19.0, COLD);
                let (halo, jump, wing) =
                    (l.opts.say(super::opts::Do::Halo), l.opts.say(super::opts::Do::Jump), l.opts.say(super::opts::Do::Wing));
                for (all, what) in [
                    (vec!["CLIC SIN"], "Spara. Col Raschiatoio colpisci, quante volte vuoi"),
                    (vec!["CLIC DES"], "Mira in prima persona. Col Raschiatoio carichi: raschi e spingi via tutti"),
                    (vec!["1", "2", "3"], "Caldaia, Punzone, Raschiatoio. Anche con la rotella"),
                    (vec!["1", "2", "3", "4"], "Vicino a un pezzo trovato: in quale cartuccia va"),
                    (vec!["ESC"], "Pausa"),
                ]
                .into_iter()
                .filter(|l| !LIVE || l.0.len() < 4)
                {
                    p.spawn(row(6.0)).with_children(|p| {
                        for k in all {
                            l.key(p, k, 27.0);
                        }
                        l.say(p, what, 19.0, BONE);
                    });
                }
                p.spawn((l.kit.head("COME SI LANCIA UN MIRACOLO", 20.0, LAMP), Node { margin: UiRect::top(px(10)), ..default() }));
                let how = "L'aureola lascia la testa e si stringe sul mirino. Quando si chiude, premi il tasto del miracolo: a tempo \
                           il colpo è pieno e torna parte della Grazia, fuori tempo esce più debole.";
                p.spawn((l.kit.say(how, 19.0, BONE), Node { max_width: px(510), ..default() }));
                p.spawn(row(6.0)).with_children(|p| {
                    l.key(p, halo, 27.0);
                    l.say(p, "poi", 19.0, COLD);
                    let seats = if LIVE {
                        ["posto 1", "posto 2", "posto 3", "posto 4"]
                    } else {
                        ["attacco 1", "attacco 2", "difesa", "movimento"]
                    };
                    for (k, what) in ["CLIC SIN", "CLIC DES", jump, wing].into_iter().zip(seats) {
                        l.key(p, k, 27.0);
                        l.say(p, what, 18.0, BONE);
                    }
                });
            });
        });
        l.button(p, Act::Back, "FATTO", 28.0);
    });
}

// ----------------------------------------------------------------------------------------------- il deposito

fn table(l: &mut Leaf, p: &mut ChildSpawnerCommands, chart: &Chart) {
    let zone = l.flow.zone.clone();
    let foot = [("INVIO", "scegli"), ("ESC", "chiudi")];
    board(l, p, &l.flow.title(), &foot, |l, p| {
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
                l.say(p, "Entra nella Prima Bozza e distruggi il nucleo, poi torna col montacarichi. I nidi sono in più.", 21.0, BONE);
                p.spawn(row(12.0)).with_children(|p| {
                    p.spawn(l.kit.icon(Icon::Beast, 52.0, chart::FOUL));
                    p.spawn(column(0.0)).with_children(|p| {
                        l.head(p, "La Prima Bozza", 25.0, BONE);
                        l.say(p, "Cammina in tondo. Si entra dalla bocca o si sale dalla coda", 18.0, COLD);
                    });
                });
                for (kind, one, many, what) in [
                    (Kind::Womb, "grembo", "grembi", "Stanze e gallerie scavate, è il più grande"),
                    (Kind::Ossuary, "ossario", "ossari", "La carcassa di una bestia, in superficie"),
                    (Kind::Crypt, "cripta", "cripte", "Una caverna retta da colonne"),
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
                    [(Icon::Me, BONE, "Dove si atterra"), (Icon::Lift, SKY, "Dove arriva il montacarichi")]
                {
                    p.spawn(row(12.0)).with_children(|p| {
                        p.spawn(l.kit.icon(icon, 32.0, c));
                        l.say(p, what, 20.0, BONE);
                    });
                }
                p.spawn(Node { height: px(8), ..default() });
                l.button(p, Act::Back, "VA BENE QUESTA", 30.0);
                l.button(p, Act::Reroll, "UN'ALTRA ZONA", 30.0);
            });
        });
    });
}

fn rack(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let foot = [("ESC", "chiudi")];
    board(l, p, "RASTRELLIERA", &foot, |l, p| {
        l.say(p, "Per ora c'è un'arma sola per ogni posto: le porti tutte e tre.", 21.0, COLD);
        p.spawn(Node { column_gap: px(18), ..default() }).with_children(|p| {
            for (icon, key, name, post, what, how) in [
                (
                    Icon::Boiler,
                    "1",
                    "Caldaia",
                    "Primaria",
                    "Più spari, più accelera. In rosso ogni colpo passa da un corpo all'altro.",
                    format!("{TANK} colpi e {SPARE_TANK} di scorta. Ricaricando sfiata vapore in avanti: respinge e pulisce."),
                ),
                (
                    Icon::Punch,
                    "2",
                    "Punzone",
                    "Secondaria",
                    "Un colpo solo che apre un corridoio nella folla, fino a 45 metri. Buca le corazze.",
                    format!("{DRUM} colpi nel tamburo e {SPARE_DRUM} di scorta."),
                ),
                (
                    Icon::Scraper,
                    "3",
                    "Raschiatoio",
                    "Da mischia",
                    "Un colpo leggero che si ripete finché vuoi. Il clic destro carica a lama bassa: raschia, spinge via chi hai davanti e lancia il rotolo.",
                    "Non finisce mai i colpi. La carica consuma fiato, come la corsa e il colpo d'ala.".into(),
                ),
            ] {
                let skin = l.skin(Panel::sign(1.0));
                let node = Node { width: px(340), padding: UiRect::new(px(20), px(22), px(14), px(20)), ..column(8.0) };
                p.spawn((skin, node)).with_children(|p| {
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(0.0) }).with_children(|p| {
                        // grande, e un po' fuori dal suo spazio: attorno alla figura c'è già del vuoto
                        let air = Node { height: px(134), margin: UiRect::left(px(-10)), align_items: AlignItems::Center, ..default() };
                        p.spawn(air).with_children(|p| drop(p.spawn(l.kit.icon(icon, 176.0, COAL))));
                        l.key(p, key, 36.0);
                    });
                    p.spawn(l.kit.head(name, 34.0, COAL));
                    l.say(p, post, 19.0, RUST);
                    l.say(p, what, 21.0, COAL);
                    l.say(p, how, 21.0, SOOT);
                });
            }
        });
        l.button(p, Act::Back, "FATTO", 28.0);
    });
}

/// Il banco: a sinistra l'aureola coi suoi quattro bossoli e i due elementi in mezzo, a destra ciò che si può mettere
/// nel posto scelto.
fn altar(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let foot = [("INVIO", "scegli"), ("ESC", "fatto")];
    board(l, p, "BANCO DEI MIRACOLI", &foot, |l, p| {
        p.spawn(Node { column_gap: px(40), ..default() }).with_children(|p| {
            wheel(l, p);
            p.spawn(Node { width: px(560), ..column(10.0) }).with_children(|p| shelf(l, p));
        });
    });
}
fn wheel(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let set = l.opts.set;
    let (w, h) = (590.0, 520.0);
    p.spawn(Node { width: px(w), height: px(h), ..default() }).with_children(|p| {
        let r = 218.0;
        let skin = l.skin(Panel::halo(GRACE).level(1.0));
        p.spawn((
            skin,
            free(|n| {
                (n.width, n.height) = (px(2.0 * r), px(2.0 * r));
                (n.left, n.top) = (px(w * 0.5 - r), px(h * 0.5 - r));
            }),
        ));
        // i due elementi, e che cosa fanno insieme
        for (k, e) in set.elements.into_iter().enumerate() {
            let on = l.flow.slot == k;
            let node = free(|n| {
                (n.width, n.height) = (px(118), px(118));
                (n.left, n.top) = (px(w * 0.5 - 124.0 + 130.0 * k as f32), px(h * 0.5 - 100.0));
                (n.flex_direction, n.align_items) = (FlexDirection::Column, AlignItems::Center);
                (n.justify_content, n.row_gap) = (JustifyContent::Center, px(2));
            });
            l.hot(p, Act::Slot(k), node, 1.0, if on { 0.6 } else { 0.0 }, |l, p, i| {
                p.spawn(l.kit.icon(e.icon(), 58.0, COAL));
                l.hot_head(p, i, e.name(), 21.0, COAL);
            });
        }
        let (say, c) = match set.reaction() {
            Some(r) => (format!("{}: {}", r.name(), r.what()), LAMP),
            None => ("Insieme non reagiscono".into(), COLD),
        };
        let mid = free(|n| {
            (n.left, n.top, n.width) = (px(w * 0.5 - 115.0), px(h * 0.5 + 28.0), px(230));
            n.justify_content = JustifyContent::Center;
        });
        p.spawn(mid).with_children(|p| {
            p.spawn((l.kit.say(say, 18.0, c), TextLayout::justify(Justify::Center)));
        });
        for k in 0..ROUNDS {
            let (el, r) = (set.element(k), &set.rounds[k]);
            let on = l.flow.slot == k + 2;
            let (cw, ch) = (212.0, 92.0);
            let (x, y) = ([0.0, w - cw][k % 2], [14.0, h - ch - 14.0][k / 2]);
            let node = free(|n| {
                (n.width, n.height, n.left, n.top) = (px(cw), px(ch), px(x), px(y));
                n.padding = UiRect::axes(px(12), px(8));
                (n.align_items, n.column_gap) = (AlignItems::Center, px(10));
            });
            l.hot(p, Act::Slot(k + 2), node, 1.0, if on { 0.6 } else { 0.0 }, |l, p, i| {
                p.spawn(l.kit.icon(el.icon(), 50.0, COAL));
                p.spawn(column(0.0)).with_children(|p| {
                    p.spawn(row(6.0)).with_children(|p| l.hot_head(p, i, ui::title(k), 20.0, COAL));
                    p.spawn(row(6.0)).with_children(|p| {
                        if let Some(q) = r.slots[0] {
                            p.spawn(l.kit.icon(q.icon(), 26.0, COAL));
                            l.hot_say(p, i, q.name(), 20.0, SOOT);
                        }
                    });
                });
            });
        }
    });
}
fn shelf(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let (slot, set) = (l.flow.slot, l.opts.set);
    let grid = || Node { column_gap: px(8), row_gap: px(8), flex_wrap: FlexWrap::Wrap, ..default() };
    if slot < 2 {
        l.head(p, ["Primo elemento", "Secondo elemento"][slot], 30.0, BONE);
        l.say(
            p,
            "Ogni cartuccia porta uno dei due. Se si incontrano sullo stesso nemico, possono reagire.",
            19.0,
            COLD,
        );
        p.spawn(grid()).with_children(|p| {
            for e in Element::ALL {
                let (mine, other) = (set.elements[slot] == e, set.elements[1 - slot] == e);
                tile(
                    l,
                    p,
                    Act::Element(e),
                    134.0,
                    e.icon(),
                    e.name(),
                    mine,
                    if other { "l'altro" } else { "" },
                );
            }
        });
    } else {
        let k = slot - 2;
        p.spawn(row(12.0)).with_children(|p| {
            l.head(p, ui::title(k), 30.0, BONE);
            l.key(p, ui::trigger(k, l.opts), 30.0);
        });
        l.say(p, "Elemento", 19.0, COLD);
        p.spawn(grid()).with_children(|p| {
            for (i, e) in set.elements.into_iter().enumerate() {
                let mine = set.rounds[k].second as usize == i;
                tile(l, p, Act::Tie(i == 1), 134.0, e.icon(), e.name(), mine, "");
            }
        });
        l.say(p, "Primo pezzo. Il secondo, e la Piaga, si trovano in zona", 19.0, COLD);
        p.spawn(grid()).with_children(|p| {
            for q in ROLES[k].pieces() {
                let mine = set.rounds[k].slots[0] == Some(q);
                tile(l, p, Act::Piece(q), 104.0, q.icon(), q.name(), mine, "");
            }
        });
    }
    // che cosa succede scegliendo la voce sotto il cursore
    let skin = l.skin(Panel::sign(1.0));
    let node = Node {
        width: px(560),
        min_height: px(118),
        padding: UiRect::new(px(42), px(36), px(14), px(18)),
        ..column(2.0)
    };
    p.spawn((skin, node)).with_children(|p| {
        l.hint(p, 0, 25.0, COAL);
        l.hint(p, 1, 20.0, COAL);
        l.hint(p, 2, 20.0, RUST);
    });
    l.button(p, Act::Back, "FATTO", 28.0);
}
/// Una casella con segno e nome; quella montata ha la spunta.
#[allow(clippy::too_many_arguments)]
fn tile(
    l: &mut Leaf,
    p: &mut ChildSpawnerCommands,
    act: Act,
    wide: f32,
    icon: Icon,
    name: &str,
    mine: bool,
    note: &str,
) {
    let node = Node {
        width: px(wide),
        height: px(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    l.hot(p, act, node, 1.0, if mine { 0.55 } else { 0.0 }, |l, p, i| {
        p.spawn(l.kit.icon(icon, 50.0, COAL));
        l.hot_say(p, i, name, 20.0, COAL);
        let corner = free(|n| (n.right, n.top) = (px(9), px(6)));
        p.spawn(corner).with_children(|p| {
            if mine {
                p.spawn(l.kit.icon(Icon::Check, 24.0, COAL));
            } else if !note.is_empty() {
                l.hot_say(p, i, note, 15.0, SOOT);
            }
        });
    });
}

/// Titolo, spiegazione e numeri della voce scelta.
fn explain(act: Option<&Act>, flow: &Flow, opts: &Opts) -> [String; 3] {
    let set = &opts.set;
    let none = || String::new();
    let shift = |new: &Loadout, k: usize| {
        let arrow = |a: f32, b: f32, unit: &str| {
            if a.round() == b.round() { format!("{b:.0}{unit}") } else { format!("da {a:.0} a {b:.0}{unit}") }
        };
        format!("Consumo {}, ricarica {}", arrow(set.cost(k), new.cost(k), ""), arrow(set.wait(k), new.wait(k), " s"))
    };
    let mut new = *set;
    match act {
        Some(Act::Turn(k)) => [LIST[*k].name.into(), LIST[*k].what.into(), none()],
        Some(Act::Element(e)) => {
            pick(&mut new, flow.slot, *act.unwrap());
            let r = new.reaction().map_or("Non reagisce con l'altro".into(), |r| format!("{}: {}", r.name(), r.what()));
            [e.name().into(), e.what().into(), r]
        }
        Some(Act::Tie(second)) => {
            let k = flow.slot.saturating_sub(2);
            pick(&mut new, flow.slot, *act.unwrap());
            let e = set.elements[*second as usize];
            [e.name().into(), e.what_in(ROLES[k]).into(), shift(&new, k)]
        }
        Some(Act::Piece(q)) => {
            pick(&mut new, flow.slot, *act.unwrap());
            [q.name().into(), q.what().into(), shift(&new, flow.slot.saturating_sub(2))]
        }
        Some(Act::Slot(n)) if *n < 2 => {
            let e = set.elements[*n];
            [e.name().into(), e.what().into(), none()]
        }
        Some(Act::Slot(n)) => {
            let (k, r) = (n - 2, &set.rounds[n - 2]);
            let q = r.slots[0];
            let title = format!("{} di {}", q.map_or("", |q| q.name()), set.element(k).name());
            [title, q.map_or(none(), |q| q.what().into()), shift(set, k)]
        }
        _ if flow.sheet == Sheet::Altar => {
            ["Tutto pronto".into(), "In zona: l'aureola, poi il tasto della cartuccia".into(), none()]
        }
        _ => [none(), none(), none()],
    }
}
/// Monta una scelta del banco nel posto `slot`: 0 e 1 gli elementi, poi le cartucce.
pub fn pick(set: &mut Loadout, slot: usize, act: Act) {
    match act {
        Act::Element(e) if slot < 2 => {
            // prendendo quello dell'altro posto, i due si scambiano
            if set.elements[1 - slot] == e {
                set.elements[1 - slot] = set.elements[slot];
            }
            set.elements[slot] = e;
        }
        Act::Tie(second) if slot >= 2 => set.rounds[slot - 2].second = second,
        Act::Piece(q) if slot >= 2 && q.role() == ROLES[slot - 2] => set.rounds[slot - 2].slots[0] = Some(q),
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------ il rapporto

fn report(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let Some(t) = l.flow.tally.clone() else { return };
    let (title, say, tone) = match t.end {
        End::Lost => ("TURNO FALLITO", "Sei caduto senza più ricambi", ALARM),
        _ if t.won => ("TURNO COMPLETATO", "La Prima Bozza è morta", GRACE),
        _ => ("TURNO INTERROTTO", "Sei tornato su prima di finire", BONE),
    };
    let node = Node { width: px(760), padding: UiRect::new(px(50), px(54), px(36), px(48)), ..column(12.0) };
    l.plate(p, node, |l, p| {
        l.sash(p, title, 50.0, 72.0);
        l.say(p, say, 26.0, tone);
        l.say(p, format!("{}, rapporto di fine turno", l.flow.title()), 20.0, COLD);
        // i nidi, uno per uno: accesi quelli purificati
        p.spawn(Node { margin: UiRect::vertical(px(6)), ..row(12.0) }).with_children(|p| {
            for (kind, pure) in &t.nests {
                let skin = l.skin(Panel::sign(1.0).lit(if *pure { 1.0 } else { 0.0 }));
                let node = Node {
                    width: px(104),
                    height: px(96),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                p.spawn((skin, node)).with_children(|p| {
                    p.spawn(l.kit.icon(kind.icon(), 50.0, if *pure { COAL } else { SOOT }));
                    l.say(p, if *pure { "pulito" } else { "sporco" }, 18.0, if *pure { COAL } else { SOOT });
                });
            }
            l.head(p, format!("{} su {}", t.pure, t.nests.len()), 34.0, BONE);
        });
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(10), ..default() }).with_children(|p| {
            let all = [
                (Icon::Flayed, "Scorticati abbattuti", t.flayed as f32, false),
                (Icon::Flea, "Pulci schiacciate", t.fleas as f32, false),
                (Icon::Hoarder, "Rigattieri abbattuti", t.hoard as f32, false),
                (Icon::Clock, "Durata del turno", t.time, true),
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
        p.spawn(row(6.0)).with_children(|p| {
            l.say(p, "Ricambi rimasti", 19.0, COLD);
            for k in 0..SPARES {
                let left = k < SPARES - t.spent;
                p.spawn(l.kit.icon(Icon::Spare, 32.0, if left { BONE } else { COLD.with_alpha(0.3) }));
            }
        });
        p.spawn(Node { margin: UiRect::top(px(10)), ..row(14.0) }).with_children(|p| {
            l.button(p, Act::Depot, "TORNA AL DEPOSITO", 32.0);
            l.button(p, Act::Quit, "CHIUDI IL GIOCO", 32.0);
        });
    });
}

#[test]
fn al_banco_ogni_scelta_resta_valida() {
    let mut l = Loadout::default();
    for slot in 0..2 + ROUNDS {
        let all = Element::ALL.map(Act::Element).into_iter().chain([Act::Tie(true), Act::Tie(false)]);
        for act in all.chain(crate::sim::miracle::Piece::ALL.map(Act::Piece)) {
            pick(&mut l, slot, act);
            // mai due elementi uguali, mai un attacco al posto della difesa
            assert_ne!(l.elements[0], l.elements[1]);
            assert!(Loadout::load(&l.save()) == Some(l), "posto {slot}, {act:?}");
        }
    }
}
