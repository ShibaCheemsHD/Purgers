//! Scritte a schermo: stato dei nemici, ultima reazione, mirino, comandi.
use super::flow::{Flow, Stage};
use super::miracle::{hue, sore};
use super::{Cam, Look, View};
use crate::sim::Mode;
use crate::sim::arms::{CHARGE, DRUM, REFILL, RELOAD, TANK};
use crate::sim::depot::Stop;
use crate::sim::miracle::{Gift, NEAR, ROLES, ROUNDS, Role, Sign};
use crate::sim::nest::{ENOUGH, Kind, Nest};
use crate::sim::shift::{GOAL, Phase, REACH, STAY};
use crate::sim::swarm::BREAK;
use crate::sim::{Arm, Ev, Target, matter};
use bevy::prelude::*;

#[derive(Component, PartialEq, Clone, Copy)]
pub enum Slot {
    State,
    Reaction,
    Weapon,
    /// Cosa c'è sotto il mirino.
    Matter,
    Help,
    Fps,
    /// Dove si è e cosa c'è da fare.
    Goal,
    /// Cosa si può fare qui.
    Prompt,
}
/// In quali fasi si vede.
#[derive(Component)]
pub struct When(&'static [Stage]);
const FIGHT: &[Stage] = &[Stage::Shift, Stage::Range];
const DRILL: &[Stage] = &[Stage::Range];
const LIVE: &[Stage] = &[Stage::Depot, Stage::Shift, Stage::Range];
const FALL: &[Stage] = &[Stage::Depot, Stage::Drop, Stage::Shift, Stage::Range];
/// Segnale sopra un nido o sul montacarichi: numero, e se è la scritta.
#[derive(Component)]
pub struct Mark(usize);
/// Quattro nidi, il montacarichi, il pezzo di miracolo più vicino.
const MARKS: usize = 6;
const LIFT: usize = 4;
const FIND: usize = 5;
/// Una parte della cartuccia `0`, a schermo.
#[derive(Component)]
pub struct Cell(usize, Part);
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Card,
    Element,
    Slots,
    Plague,
    Wait,
    Cost,
    Bar,
    /// Il tasto che la lancia.
    Key,
    /// La riserva di Grazia.
    Grace,
    /// Com'è andato l'ultimo lancio, sotto il mirino.
    Beat,
    Purse,
}
#[derive(Resource)]
pub struct Fonts {
    pub bold: Handle<Font>,
    pub semi: Handle<Font>,
}
#[derive(Component)]
pub struct Cross(u8);
#[derive(Component)]
pub struct Veil;
/// Barre che si riempiono.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Gauge {
    Hp,
    Wing,
    /// Pressione della Caldaia, carica della leva, ricarica.
    Arm,
}

#[derive(Resource)]
pub struct Fade {
    reaction: f32,
    hit: f32,
    sever: f32,
}

/// I tasti delle quattro cartucce, nell'ordine in cui stanno.
pub const KEYS: [&str; ROUNDS] = ["CLIC SIN.", "CLIC DES.", "SPAZIO", "CTRL"];

const HELP: &str = "WASD muoviti   SHIFT corri   SPAZIO salta
CTRL colpo d'ala: scatti dove vai, da fermo sali

1  CALDAIA: più spari più la pressione sale
     R ricarica e sfiata il vapore in avanti
2  PUNZONE: il colpo passa da parte a parte
3  RASCHIATOIO: sinistro falcia,
     destro tenuto e rilasciato scardina
MOUSE DESTRO mira in prima persona

Q  MIRACOLO: l'aureola si stringe sul mirino.
     Quando si chiude: CLIC SIN. o DES. attaccano,
     SPAZIO difende, CTRL sposta. A tempo è pieno,
     fuori tempo esce più debole
A SINISTRA per terra: pezzi, Piaghe e Anelli.
     Vicino a uno, 1-4 lo monta in quella cartuccia

8  prossimo NIDO (sono 3): abbatti i telai, poi pulisci
     bucane la carne e chi si forma muore,
     spezza un osso e il telaio crolla
7  rigattiere   6  sciame   5  branco
4  uno scorticato e una pulce fermi
F1  tutti fermi   F2  tutti all'attacco
F5  ricomincia da capo
V  stile grafico   B  tratto
H  nascondi questi comandi   ESC  pausa";
const HELP_DEPOT: &str = "WASD muoviti   SHIFT corri   SPAZIO salta
CTRL colpo d'ala   E  usa
H  nascondi   ESC  menu";
const HELP_SHIFT: &str = "WASD muoviti   SHIFT corri   SPAZIO salta
CTRL colpo d'ala   E  chiama il montacarichi

1 CALDAIA   2 PUNZONE   3 RASCHIATOIO
R ricarica   MOUSE DESTRO mira o scardina

Q  MIRACOLO: quando l'aureola si chiude sul mirino
     CLIC SIN. o DES. attaccano, SPAZIO difende,
     CTRL sposta. Fuori tempo esce più debole
Vicino a un pezzo trovato: 1-4 lo monta

NIDI: abbatti i telai, poi pulisci lo sporco
     bucane la carne e chi si forma muore,
     spezza un osso e il telaio crolla

H  nascondi   ESC  pausa";

pub fn setup(mut cmd: Commands, mut fonts: ResMut<Assets<Font>>) {
    let bold = fonts.add(Font::from_bytes(include_bytes!("../../assets/ChakraPetch-Bold.ttf").to_vec()));
    let semi = fonts.add(Font::from_bytes(include_bytes!("../../assets/ChakraPetch-SemiBold.ttf").to_vec()));
    cmd.insert_resource(Fonts { bold: bold.clone(), semi: semi.clone() });
    cmd.insert_resource(Fade { reaction: 0.0, hit: 0.0, sever: 0.0 });
    let bone = Color::srgb(0.95, 0.91, 0.82);
    let font = |f: &Handle<Font>, s: f32| TextFont { font: f.clone().into(), font_size: FontSize::Px(s), ..default() };
    let shadow = TextShadow { offset: Vec2::splat(2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.75) };
    let abs = |f: &dyn Fn(&mut Node)| {
        let mut n = Node { position_type: PositionType::Absolute, ..default() };
        f(&mut n);
        n
    };
    // ferita: bordo rosso
    cmd.spawn((
        When(FIGHT),
        Veil,
        abs(&|n| {
            n.width = percent(100);
            n.height = percent(100);
        }),
        BackgroundColor(Color::srgba(0.7, 0.0, 0.05, 0.0)),
    ));
    cmd.spawn((
        When(FIGHT),
        abs(&|n| {
            n.width = percent(100);
            n.top = px(82);
            n.justify_content = JustifyContent::Center;
        }),
    ))
    .with_child((
        Slot::State,
        Text::new(""),
        font(&semi, 20.0),
        TextColor(bone),
        TextLayout::justify(Justify::Center),
        shadow,
    ));
    cmd.spawn((
        When(FIGHT),
        abs(&|n| {
            n.width = percent(100);
            n.top = px(160);
            n.justify_content = JustifyContent::Center;
        }),
    ))
    .with_child((
        Slot::Reaction,
        Text::new(""),
        font(&bold, 26.0),
        TextColor(Color::NONE),
        TextLayout::justify(Justify::Center),
        shadow,
        Node { max_width: percent(80), ..default() },
    ));
    cmd.spawn((
        When(FIGHT),
        Slot::Weapon,
        Text::new(""),
        font(&bold, 24.0),
        TextColor(Color::srgb(1.0, 0.62, 0.2)),
        shadow,
        abs(&|n| {
            n.right = px(28);
            n.bottom = px(42);
        }),
    ));
    cmd.spawn((
        When(DRILL),
        abs(&|n| {
            n.width = percent(100);
            n.bottom = px(142);
            n.justify_content = JustifyContent::Center;
        }),
    ))
    .with_child((Slot::Matter, Text::new(""), font(&semi, 18.0), TextColor(bone), shadow));
    cmd.spawn((
        When(LIVE),
        Slot::Help,
        Text::new(HELP),
        font(&semi, 16.0),
        TextColor(bone),
        shadow,
        abs(&|n| {
            n.right = px(16);
            n.top = px(110);
        }),
    ));
    cmd.spawn((
        When(LIVE),
        Slot::Fps,
        Text::new(""),
        font(&semi, 14.0),
        TextColor(bone.with_alpha(0.7)),
        shadow,
        abs(&|n| {
            n.right = px(16);
            n.top = px(12);
        }),
    ));
    for (slot, when, high, f, size) in [(Slot::Goal, FALL, true, &bold, 24.0), (Slot::Prompt, LIVE, false, &semi, 22.0)]
    {
        cmd.spawn((
            When(when),
            GlobalZIndex(30),
            abs(&|n| {
                n.width = percent(100);
                n.justify_content = JustifyContent::Center;
                if high {
                    n.top = px(16);
                } else {
                    n.bottom = percent(20);
                }
            }),
        ))
        .with_child((
            slot,
            Text::new(""),
            BackgroundColor(Color::NONE),
            Node { padding: UiRect::axes(px(14), px(6)), ..default() },
            font(f, size),
            TextColor(bone),
            TextLayout::justify(Justify::Center),
            shadow,
        ));
    }
    for k in 0..MARKS {
        cmd.spawn((
            Mark(k),
            Visibility::Hidden,
            Text::new(""),
            font(&semi, 16.0),
            TextColor(bone),
            TextLayout::justify(Justify::Center),
            shadow,
            abs(&|n| n.width = px(170)),
        ));
    }
    // vita, colpo d'ala, e a destra l'arma
    for (g, bottom, tall, color) in [
        (Gauge::Hp, 28.0, 12.0, Color::srgb(1.0, 0.72, 0.22)),
        (Gauge::Wing, 46.0, 5.0, Color::srgb(0.75, 0.90, 1.0)),
        (Gauge::Arm, 28.0, 8.0, Color::srgb(1.0, 0.45, 0.10)),
    ] {
        cmd.spawn((
            When(FIGHT),
            abs(&|n| {
                if g == Gauge::Arm {
                    n.right = px(28);
                } else {
                    n.left = px(28);
                }
                n.bottom = px(bottom);
                n.width = px(240);
                n.height = px(tall);
            }),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ))
        .with_child((
            g,
            Node { width: percent(100), height: percent(100), ..default() },
            BackgroundColor(color),
        ));
    }
    // la Grazia, larga quanto le cartucce che ci si pagano
    cmd.spawn((
        When(FIGHT),
        abs(&|n| {
            n.width = percent(100);
            n.bottom = px(130);
            n.justify_content = JustifyContent::Center;
        }),
    ))
    .with_children(|row| {
        row.spawn((
            Node { width: px(688), height: px(9), ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        ))
        .with_children(|b| {
            b.spawn((
                Cell(0, Part::Grace),
                Node { height: percent(100), ..default() },
                BackgroundColor(Color::srgb(1.0, 0.90, 0.58)),
            ));
            b.spawn((
                Cell(0, Part::Purse),
                Text::new(""),
                font(&semi, 14.0),
                TextColor(bone),
                shadow,
                abs(&|n| {
                    n.left = percent(100);
                    n.margin = UiRect::left(px(10));
                    n.top = px(-5);
                }),
            ));
        });
    });
    cmd.spawn((
        When(FIGHT),
        abs(&|n| {
            n.width = percent(100);
            n.top = percent(57);
            n.justify_content = JustifyContent::Center;
        }),
    ))
    .with_child((
        Cell(0, Part::Beat),
        Text::new(""),
        font(&bold, 22.0),
        TextColor(bone),
        shadow,
        BackgroundColor(Color::NONE),
    ));
    // le quattro cartucce
    cmd.spawn((
        When(FIGHT),
        abs(&|n| {
            n.width = percent(100);
            n.bottom = px(22);
            n.justify_content = JustifyContent::Center;
            n.column_gap = px(8);
        }),
    ))
    .with_children(|row| {
        for k in 0..ROUNDS {
            row.spawn((
                Cell(k, Part::Card),
                Node {
                    width: px(166),
                    padding: UiRect::axes(px(10), px(6)),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BorderColor::all(Color::NONE),
                BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.62)),
            ))
            .with_children(|c| {
                c.spawn((Cell(k, Part::Key), Text::new(""), font(&semi, 13.0), TextColor(bone)));
                c.spawn((Cell(k, Part::Element), Text::new(""), font(&bold, 17.0), TextColor(bone)));
                c.spawn((
                    Cell(k, Part::Slots),
                    Text::new(""),
                    font(&semi, 14.0),
                    TextColor(bone),
                    // sempre due righe: con quattro pezzi servono, e le cartucce restano pari
                    Node { min_height: px(37), ..default() },
                ));
                c.spawn((Cell(k, Part::Plague), Text::new(""), font(&semi, 14.0), TextColor(bone)));
                c.spawn((
                    Node { height: px(4), margin: UiRect::top(px(4)), ..default() },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                ))
                .with_child((
                    Cell(k, Part::Bar),
                    Node { height: percent(100), ..default() },
                    BackgroundColor(bone),
                ));
                c.spawn((
                    Cell(k, Part::Wait),
                    Text::new(""),
                    font(&bold, 26.0),
                    TextColor(bone),
                    shadow,
                    abs(&|n| {
                        n.right = px(10);
                        n.top = px(20);
                    }),
                ));
                c.spawn((
                    Cell(k, Part::Cost),
                    Text::new(""),
                    font(&bold, 17.0),
                    TextColor(bone),
                    abs(&|n| {
                        n.right = px(10);
                        n.bottom = px(14);
                    }),
                ));
            });
        }
    });
    // mirino: quattro tacche e un punto
    for k in 0..5u8 {
        cmd.spawn((
            When(FIGHT),
            Cross(k),
            abs(&|n| {
                n.left = percent(50);
                n.top = percent(50);
            }),
            BackgroundColor(bone),
        ));
    }
}

#[allow(clippy::type_complexity)]
pub fn update(
    view: Res<View>,
    look: Res<Look>,
    flow: Res<Flow>,
    time: Res<Time>,
    style: Res<super::style::Style>,
    pen: Res<super::style::Pen>,
    mut fade: ResMut<Fade>,
    mut texts: Query<(&Slot, &mut Text, &mut TextColor)>,
    mut cross: Query<(&Cross, &mut Node, &mut BackgroundColor), (Without<Veil>, Without<Gauge>)>,
    mut veil: Single<&mut BackgroundColor, With<Veil>>,
    mut gauges: Query<(&Gauge, &mut Node, &mut BackgroundColor), Without<Veil>>,
    mut fps: Local<(f32, u32, u32)>,
    mut when: Query<(&When, &mut Visibility)>,
) {
    for (w, mut v) in &mut when {
        let on = w.0.contains(&flow.stage) && (flow.live() || flow.stage == Stage::Drop);
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    let drill = flow.stage == Stage::Range;
    let dt = time.delta_secs();
    fade.reaction -= dt;
    fade.hit -= dt;
    fade.sever -= dt;
    let mut line = None;
    for e in &view.pending {
        match e {
            Ev::Label(s) => line = Some(s.clone()),
            Ev::Tracer { hit: true, .. } => fade.hit = 0.12,
            Ev::Cut(_) => fade.hit = 0.12,
            Ev::Severed(_) | Ev::Died(..) => fade.sever = 0.35,
            Ev::Miracle(Sign::React { what, .. }) => {
                line = Some(format!("{}: {}", what.name().to_uppercase(), what.what()))
            }
            _ => {}
        }
    }
    if line.is_some() {
        fade.reaction = 4.5;
    }
    fps.0 += dt;
    fps.1 += 1;
    if fps.0 > 0.5 {
        fps.2 = (fps.1 as f32 / fps.0).round() as u32;
        (fps.0, fps.1) = (0.0, 0);
    }
    let sim = &view.sim;
    let p = &sim.players[0];
    // il nido più vicino tra quelli svegli
    let off = |n: &Nest| n.at.distance(p.pos) - n.reach;
    for (s, mut t, mut c) in &mut texts {
        match s {
            Slot::State => {
                t.0 = match look.mode {
                    _ if !drill => "",
                    Mode::Dummy => "NEMICI FERMI",
                    _ => "NEMICI ALL'ATTACCO",
                }
                .into();
                if let Some(n) = sim
                    .nests
                    .iter()
                    .filter(|n| n.awake && (drill || off(n) < 12.0))
                    .min_by(|a, b| off(a).total_cmp(&off(b)))
                {
                    let name = n.kind.name();
                    t.0 = match (n.pure.is_some(), n.alive()) {
                        (true, _) => format!("{name}  purificato"),
                        (_, 0) => format!(
                            "{name}  telai abbattuti, pulisci: sporco al {:.0}%, basta scendere al {:.0}%",
                            n.filth.left() * 100.0,
                            ENOUGH * 100.0
                        ),
                        (_, k) => format!(
                            "{name}  telai in piedi {k} di {}, sporco al {:.0}%",
                            n.looms.len(),
                            n.filth.left() * 100.0
                        ),
                    };
                }
                if drill && (!sim.pack.is_empty() || sim.kills > 0) {
                    t.0 += &format!("\nSCORTICATI  {} vivi, {} abbattuti", sim.pack.len(), sim.kills);
                }
                if drill && (!sim.fleas.is_empty() || sim.squashed > 0) {
                    t.0 += &format!("\nPULCI  {} vive, {} schiacciate", sim.fleas.len(), sim.squashed);
                }
                for h in sim.hoard.iter().filter(|h| drill || h.pos.distance(p.pos) < 25.0) {
                    let how = if h.load() == 0 { "nudo".into() } else { format!("{} pezzi di corazza", h.load()) };
                    t.0 += &format!("\nRIGATTIERE  {how}, carne al {:.0}%", h.pool.max(0.0) * 100.0);
                }
                if drill && sim.junked > 0 {
                    t.0 += &format!("\nRIGATTIERI ABBATTUTI  {}", sim.junked);
                }
                if let Some(r) = sim.rite.as_ref().filter(|r| !r.broken && r.mark.cut > 0.0) {
                    t.0 += &format!("\nPENTACOLO  {:.0}%", r.mark.cut * 100.0);
                }
                for p in sim.portals.iter().filter(|p| p.alive) {
                    // 100 = anello intatto, 0 = si chiude
                    let hold = ((p.weakest() - BREAK) / (1.0 - BREAK)).max(0.0);
                    t.0 += &format!("\nPORTALE  anello al {:.0}%", hold * 100.0);
                }
            }
            Slot::Reaction => {
                if let Some(l) = &line {
                    t.0 = l.clone();
                }
                c.0 = Color::srgba(1.0, 0.80, 0.42, fade.reaction.clamp(0.0, 1.0));
            }
            Slot::Weapon => {
                let k = &p.kit;
                let busy = k.reload > 0.0;
                t.0 = match look.arm {
                    _ if p.halo.open.is_some() => "AUREOLA".into(),
                    Arm::Boiler if busy => "CALDAIA   sfiata".into(),
                    Arm::Boiler => format!("CALDAIA   {} / {TANK}", k.tank),
                    Arm::Punch if busy => "PUNZONE   ricarica".into(),
                    Arm::Punch => format!("PUNZONE   {} / {DRUM}", k.drum),
                    Arm::Scraper => "RASCHIATOIO".into(),
                    a => format!("{a:?}"),
                }
            }
            Slot::Matter => {
                let (_, target, _, m) = sim.raycast(look.cam.translation, *look.cam.forward(), 60.0);
                t.0 = match target {
                    Target::Nothing | Target::Ground => String::new(),
                    _ => describe(m, look.arm),
                }
            }
            Slot::Help => {
                t.0 = match flow.stage {
                    _ if !look.help => "H  comandi",
                    Stage::Depot => HELP_DEPOT,
                    Stage::Shift => HELP_SHIFT,
                    _ => HELP,
                }
                .into()
            }
            Slot::Fps => {
                t.0 = format!(
                    "{} fps\nV stile: {}\nB tratto: {}",
                    fps.2,
                    super::style::NAMES[style.0],
                    super::style::PENS[pen.0].0
                )
            }
            Slot::Goal => {
                // nel campo prova parla la riga di stato
                (t.0, c.0) = (goal(&view, &flow), Color::srgb(0.95, 0.91, 0.82));
                if flow.stage == Stage::Drop && flow.range {
                    c.0 = Color::srgb(0.12, 0.10, 0.08);
                }
            }
            Slot::Prompt => t.0 = prompt(&view, &flow),
        }
    }
    let ready = 1.0 - (p.cd / look.arm.pause()).clamp(0.0, 1.0);
    let gap = if p.aim { 4.0 } else { 9.0 }
        + if matches!(look.arm, Arm::Punch) { (1.0 - ready) * 16.0 } else { p.cd.max(0.0) * 40.0 };
    let hit = fade.hit > 0.0;
    let sever = fade.sever > 0.0;
    for (k, mut n, mut c) in &mut cross {
        let l = if sever { 14.0 } else { 8.0 };
        let (x, y, w, h) = match k.0 {
            0 => (-1.0, -1.0, 2.0, 2.0),
            1 => (-gap - l, -1.0, l, 2.0),
            2 => (gap, -1.0, l, 2.0),
            3 => (-1.0, -gap - l, 2.0, l),
            _ => (-1.0, gap, 2.0, l),
        };
        n.margin = UiRect { left: px(x), top: px(y), ..default() };
        n.width = px(w);
        n.height = px(h);
        c.0 = if sever {
            Color::srgb(1.0, 0.15, 0.55)
        } else if hit {
            Color::srgb(1.0, 0.65, 0.15)
        } else {
            Color::srgba(0.97, 0.94, 0.88, 0.9)
        };
    }
    veil.0 = Color::srgba(0.7, 0.0, 0.05, (0.45 - p.since_hurt).max(0.0) * 0.8);
    let k = &p.kit;
    for (g, mut n, mut c) in &mut gauges {
        n.width = percent(match g {
            Gauge::Hp => p.hp,
            Gauge::Wing => k.wing * 100.0,
            Gauge::Arm => {
                let (v, color) = match look.arm {
                    Arm::Boiler if k.reload > 0.0 => (1.0 - k.reload / REFILL, Color::srgb(0.8, 0.8, 0.75)),
                    // dall'ottone al rosso
                    Arm::Boiler => (k.press, Color::srgb(1.0, 0.70 - 0.60 * k.press, 0.25 - 0.20 * k.press)),
                    Arm::Punch if k.reload > 0.0 => (1.0 - k.reload / RELOAD, Color::srgb(0.8, 0.8, 0.75)),
                    Arm::Punch => (k.drum as f32 / DRUM as f32, Color::srgb(0.8, 0.8, 0.75)),
                    _ => ((k.charge / CHARGE).min(1.0), Color::srgb(0.75, 0.90, 1.0)),
                };
                c.0 = color;
                v * 100.0
            }
        });
    }
}

/// Le quattro cartucce: elemento, attacchi montati e posti vuoti, Piaga, quanto manca alla ricarica.
#[allow(clippy::type_complexity)]
pub fn rounds(
    view: Res<View>,
    time: Res<Time>,
    mut cells: Query<(
        &Cell,
        &mut Node,
        &mut BackgroundColor,
        Option<&mut Text>,
        Option<&mut TextColor>,
        Option<&mut BorderColor>,
    )>,
    mut empty: Local<(usize, f32)>,
) {
    empty.1 -= time.delta_secs();
    for e in &view.pending {
        if let Ev::Miracle(Sign::Empty(k)) = e {
            *empty = (*k, 0.35);
        }
    }
    let n = &view.sim.players[0].halo;
    let near = view.sim.near_find(0).map(|k| view.sim.miracles.finds[k].gift);
    let bone = Color::srgb(0.95, 0.91, 0.82);
    for (c, mut node, mut back, text, color, border) in &mut cells {
        let (k, r) = (c.0, &n.set.rounds[c.0]);
        let el = n.set.element(k);
        let wait = n.wait[k];
        let (cost, poor) = (n.set.cost(k), n.grace < n.set.cost(k));
        let dim = if wait > 0.0 || poor { 0.45 } else { 1.0 };
        let near = near.is_some_and(|g| g.fits(k));
        // appena lanciata, o tutte quelle pronte mentre l'aureola si stringe
        let last = n.last.filter(|l| l.0 == k && l.2 < 0.6);
        let on = last.is_some() || n.open.is_some() && n.ready(k);
        let no = empty.0 == k && empty.1 > 0.0;
        let (say, tone) = match c.1 {
            Part::Card => {
                if let Some(mut b) = border {
                    *b = BorderColor::all(match () {
                        _ if no => Color::srgb(1.0, 0.15, 0.10),
                        _ if on => hue(el),
                        // qui il pezzo che si ha davanti ci sta
                        _ if near => bone.with_alpha(0.55),
                        _ => Color::NONE,
                    });
                }
                back.0 = Color::srgba(0.01, 0.012, 0.01, if on || near { 0.85 } else { 0.62 });
                continue;
            }
            Part::Grace => {
                node.width = percent(n.grace);
                continue;
            }
            Part::Key => (format!("{}   {}", KEYS[k], ROLES[k].name().to_uppercase()), bone.with_alpha(0.75)),
            Part::Beat => match n.last.filter(|l| l.2 < 0.8) {
                _ if empty.1 > 0.0 => {
                    let dry = n.wait[empty.0] <= 0.0;
                    let say = if dry { "GRAZIA INSUFFICIENTE" } else { "ANCORA IN RICARICA" };
                    (say.into(), Color::srgb(1.0, 0.35, 0.25))
                }
                Some((_, true, t)) => ("A TEMPO".into(), Color::srgb(1.0, 0.82, 0.42).with_alpha(1.6 - 2.0 * t)),
                Some((_, _, t)) => ("fuori tempo".into(), bone.with_alpha(1.2 - 1.5 * t)),
                None => (String::new(), bone),
            },
            Part::Bar => {
                node.width = percent(100.0 * (1.0 - (wait / n.set.wait(k)).clamp(0.0, 1.0)));
                back.0 = hue(el).with_alpha(dim);
                continue;
            }
            Part::Element => (el.name().to_uppercase(), hue(el)),
            Part::Slots => {
                let of = |s: &Option<_>| s.map_or("vuoto", |p: crate::sim::miracle::Piece| p.name());
                (r.slots[..r.open].iter().map(of).collect::<Vec<_>>().join(" + "), bone)
            }
            Part::Plague => match r.plague {
                // i Corvi sono quasi neri: scritti così non si leggerebbero
                Some(crate::sim::miracle::Plague::Crows) => ("Corvi".into(), Color::srgb(0.62, 0.66, 0.78)),
                Some(p) => (p.name().into(), sore(p).mix(&Color::WHITE, 0.25)),
                None => ("nessuna Piaga".into(), bone.with_alpha(0.5)),
            },
            Part::Wait => (if wait > 0.0 { format!("{:.0}", wait.ceil()) } else { String::new() }, bone),
            Part::Purse => (format!("GRAZIA {:.0}", n.grace.floor()), bone),
            Part::Cost => (format!("{cost:.0}"), if poor { Color::srgb(1.0, 0.35, 0.25) } else { bone }),
        };
        if let Some(mut t) = text
            && t.0 != say
        {
            t.0 = say;
        }
        if let Some(mut c2) = color {
            let a = if matches!(c.1, Part::Wait | Part::Cost | Part::Purse | Part::Beat) { 1.0 } else { dim };
            c2.0 = tone.with_alpha(tone.alpha() * a);
        }
    }
}

/// Dietro le scritte lunghe un velo scuro: sul pavimento chiaro non si leggevano.
pub fn plates(mut texts: Query<(&Slot, &Text, &mut BackgroundColor), Changed<Text>>) {
    for (s, t, mut c) in &mut texts {
        let on = *s == Slot::Prompt && !t.0.is_empty();
        c.0 = if on { Color::srgba(0.0, 0.0, 0.0, 0.55) } else { Color::NONE };
    }
}

/// La riga in alto: dove si è e cosa manca.
fn goal(view: &View, flow: &Flow) -> String {
    let sim = &view.sim;
    match (flow.stage, &sim.shift) {
        (Stage::Depot, _) => format!("{}\nsalta nella botola per cominciare il turno", flow.title()),
        (Stage::Drop, _) if flow.range => "\n\n\nPreparo il campo prova".into(),
        (Stage::Drop, _) if flow.t > 4.0 => format!("{}\nla zona si sta ancora formando", flow.title()),
        (Stage::Drop, _) => flow.title(),
        (Stage::Shift, Some(s)) => {
            let pure = sim.cleansed();
            let far = vec2(sim.players[0].pos.x, sim.players[0].pos.z).distance(s.zone.lift);
            let spares = match s.spares {
                0 => "nessun ricambio".into(),
                1 => "1 ricambio".into(),
                n => format!("{n} ricambi"),
            };
            let lift = match s.phase {
                Phase::Called(t) if far > STAY => format!("   montacarichi FERMO a {t:.0} s: torna alla piazzola"),
                Phase::Called(t) => format!("   montacarichi tra {t:.0} s"),
                Phase::Here(_) => "   montacarichi a terra: sali".into(),
                Phase::Rise(_) => "   si torna su".into(),
                _ if pure >= GOAL => "   puoi andartene, o pulire anche gli altri".into(),
                _ => String::new(),
            };
            let lift = lift.trim_start();
            format!("NIDI PURIFICATI {pure} / {GOAL}   {spares}\n{lift}")
        }
        _ => String::new(),
    }
}
/// Cosa si può fare qui.
fn prompt(view: &View, flow: &Flow) -> String {
    let sim = &view.sim;
    if let Some(k) = sim.near_find(0).filter(|_| matches!(flow.stage, Stage::Shift | Stage::Range)) {
        let g = sim.miracles.finds[k].gift;
        let name = g.name().to_uppercase();
        return match g {
            Gift::Piece(p) => {
                let to = match p.role() {
                    Role::Attack => "1  o  2  in quale attacco lo monti",
                    Role::Guard => "3  lo monta nella difesa",
                    Role::Move => "4  lo monta nel movimento",
                };
                format!("{name}: {}\n{to}", p.what())
            }
            Gift::Plague(p) => format!("{name}: {}\n1  2  3  4  in quale cartuccia la monti", p.what()),
            Gift::Ring => format!("{name}: apre un posto in più\n1  2  3  4  in quale cartuccia"),
        };
    }
    match (flow.stage, &sim.shift) {
        (Stage::Depot, _) => match sim.stop() {
            Some(Stop::Map) => {
                let z = &flow.zone;
                let n = |k: Kind, one: &str, many: &str| match z.count(k) {
                    1 => format!("1 {one}"),
                    n => format!("{n} {many}"),
                };
                format!(
                    "{}:  {}, {}, {}\nE  un'altra zona",
                    flow.title(),
                    n(Kind::Womb, "grembo", "grembi"),
                    n(Kind::Ossuary, "ossario", "ossari"),
                    n(Kind::Crypt, "cripta", "cripte")
                )
            }
            Some(Stop::Rack) => "CALDAIA, PUNZONE, RASCHIATOIO\nper ora un'arma sola per ogni posto".into(),
            Some(Stop::Altar) => "BANCO DEI MIRACOLI\nE  prepara le quattro cartucce".into(),
            Some(Stop::Range) => "E  entra nel campo prova".into(),
            None => String::new(),
        },
        (Stage::Shift, Some(s)) => {
            let far = vec2(sim.players[0].pos.x, sim.players[0].pos.z).distance(s.zone.lift);
            match s.phase {
                Phase::Work if far < REACH && s.down.is_none() => {
                    let left = GOAL.saturating_sub(sim.cleansed());
                    let warn = if left > 0 { "\nil turno non è finito: varrà come interrotto" } else { "" };
                    format!("E  chiama il montacarichi{warn}")
                }
                _ => String::new(),
            }
        }
        _ => String::new(),
    }
}

/// Sotto questa larghezza le cartucce, la vita e l'arma non stanno affiancate: si rimpicciolisce tutto insieme.
const WIDE: f32 = 1360.0;

pub fn fit(window: Single<&Window, With<bevy::window::PrimaryWindow>>, mut ui: ResMut<UiScale>) {
    let s = (window.width() / WIDE).clamp(0.4, 1.0);
    if ui.0 != s {
        ui.0 = s;
    }
}

/// Le indicazioni verso i nidi e il montacarichi: sopra il posto se si vede, sul bordo dello schermo se no.
pub fn marks(
    ui: Res<UiScale>,
    view: Res<View>,
    flow: Res<Flow>,
    cam: Single<(&Camera, &Transform), With<Cam>>,
    mut marks: Query<(&Mark, &mut Text, &mut TextColor, &mut Node, &mut Visibility)>,
) {
    let sim = &view.sim;
    let (cam, at) = *cam;
    let size = cam.logical_viewport_size().unwrap_or(vec2(1600.0, 900.0)) / ui.0;
    let shift = sim.shift.as_ref().filter(|s| flow.stage == Stage::Shift && flow.live() && !s.riding());
    // dentro un nido si guarda il nido
    let deep = sim.nests.iter().any(|n| n.pure.is_none() && n.inside(sim.players[0].pos) > 0.0);
    let mut taken: Vec<Vec2> = vec![];
    for (m, mut t, mut c, mut n, mut v) in &mut marks {
        let calm = shift.is_some_and(|s| s.phase == Phase::Work);
        let spot = shift.filter(|_| !(deep && calm)).and_then(|s| {
            if m.0 == LIFT {
                let p = sim.soil.on(vec3(s.zone.lift.x, 0.0, s.zone.lift.y));
                return Some((p + Vec3::Y * 3.4, "MONTACARICHI", Color::srgb(0.55, 0.95, 1.0), 5.0));
            }
            let n = sim.nests.get(m.0).filter(|_| m.0 < LIFT)?;
            let color = if n.pure.is_some() { Color::srgb(0.72, 0.70, 0.62) } else { Color::srgb(1.0, 0.52, 0.40) };
            Some((n.at + Vec3::Y * 5.0, n.kind.name(), color, n.reach))
        });
        let me = sim.players[0].pos;
        // il pezzo più vicino: da lontano solo finché non se n'è montato nessuno
        let bare = sim.players[0].halo.set.rounds.iter().all(|r| r.pieces().len() < 2);
        let spot = spot.or_else(|| {
            shift.filter(|_| m.0 == FIND)?;
            let f = sim.miracles.finds.iter().min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)))?;
            let near = f.at.distance(me) < if bare { 400.0 } else { 40.0 };
            near.then_some((f.at + Vec3::Y * 1.9, f.gift.name(), Color::srgb(1.0, 0.72, 0.30), NEAR))
        });
        let spot = spot.map(|s| (s, (s.0 - me).with_y(0.0).length())).filter(|(s, far)| *far > s.3);
        v.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some(((p, name, color, _), far)) = spot else { continue };
        let pure = m.0 < LIFT && sim.nests[m.0].pure.is_some();
        t.0 = match m.0 {
            _ if pure => format!("{name}\npurificato"),
            FIND => format!("{}\n{far:.0} m", name.to_uppercase()),
            _ => format!("{name}\n{far:.0} m"),
        };
        c.0 = color;
        // nello spazio della telecamera: a destra, in alto, davanti
        let q = at.rotation.inverse() * (p - at.translation);
        let tan = cam.clip_from_view().y_axis.y.recip();
        let half = size * 0.5;
        let edge = half - vec2(110.0, 170.0);
        let mut s = vec2(q.x, -q.y) / (-q.z).abs().max(0.1) / tan * half.y;
        if q.z > 0.0 {
            // alle spalle: sempre sul bordo, dal lato verso cui conviene girarsi
            s = vec2(if q.x < 0.0 { -edge.x } else { edge.x }, s.y.clamp(-60.0, 60.0));
        }
        let mut s = half + s.clamp(-edge, edge);
        // due scritte non stanno mai una sull'altra
        while let Some(o) = taken.iter().find(|o| (o.x - s.x).abs() < 120.0 && (o.y - s.y).abs() < 40.0) {
            s.y = o.y + 41.0;
        }
        taken.push(s);
        (n.left, n.top) = (px(s.x - 85.0), px(s.y - 20.0));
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
    format!("{}   durezza {:.1}   {how}", mt.name.to_uppercase(), mt.hard).replace('.', ",")
}
