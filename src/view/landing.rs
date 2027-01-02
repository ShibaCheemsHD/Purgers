//! Dove atterrare: la zona in miniatura vista dall'alto, i posti che contano con la loro icona, e a destra la scheda di
//! quello sotto il puntatore (che cosa dà, che cosa rischia, in poche parole). Si sceglie e basta: si parte dal sigillo
//! (`launch.rs`).
use super::board::Board;
use super::chart;
use super::flow::{Act, Flow, Sheet, Stage};
use super::front::{DESK, Moves, fly, go, heading, hide, horde, title};
use super::icons::Icon;
use super::launch;
use super::relief::{self, Relief};
use super::sheet::Leaf;
use super::ui::{ALARM, BONE, COLD, GRACE, LAMP, SOOT, Sign, column, free, row, shade};
use super::{Look, View, bench::stage};
use crate::sim::depot::DOME;
use crate::sim::nest::Kind as Lair;
use crate::sim::outpost::Spot;
use crate::sim::places::Place;
use crate::sim::quest::Goal;
use crate::sim::shift::Zone;
use crate::sim::{ARENA, Ev, Snd};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

/// Il campo visivo di chi guarda dall'alto, e da quanto lontano al massimo e al minimo.
pub const FOV: f32 = 1.02;
const FAR: (f32, f32) = (9.0, 27.0);

/// Un posto che conta.
pub struct Poi {
    pub at: Vec2,
    /// Dove si atterra scegliendolo.
    stand: Vec2,
    /// Dov'è sulla miniatura.
    pos: Vec3,
    icon: Icon,
    tone: Color,
    name: String,
    about: String,
    /// Il nome si legge sempre, non solo passandoci sopra.
    loud: bool,
    /// Che cosa ha di particolare: figura e poche parole.
    chips: Vec<(Icon, String, Color)>,
    /// Quanti demoni, 0 = non si sa o non conta.
    crowd: u8,
}
pub struct Landing {
    seed: Option<u32>,
    pub pois: Vec<Poi>,
    hover: Option<usize>,
    /// Dov'è il punto scelto sulla miniatura; da vicino i posti minori hanno la loro figura, da lontano sono un puntino.
    mark: Vec3,
    fine: bool,
    /// Che punto della sala si guarda, e da quanto lontano: dove si vuole, e dove si è.
    want: (Vec2, f32),
    now: (Vec2, f32),
    /// Nelle prove automatiche il puntatore sta su questo punto della zona; e preme.
    pub point: Option<Vec2>,
    pub press: bool,
}
impl Default for Landing {
    fn default() -> Landing {
        let all = (Vec2::ZERO, FAR.1);
        Landing { seed: None, pois: vec![], hover: None, mark: Vec3::ZERO, fine: false, want: all, now: all, point: None, press: false }
    }
}
impl Landing {
    /// Da dove si guarda: quasi a piombo, con la mappa spostata a sinistra perché a destra c'è la scheda.
    pub fn shot(&self) -> Transform {
        let (at, far) = self.now;
        let rot = Quat::from_rotation_x(-1.24);
        let side = (800.0 - DESK.min.x * 0.5) / 450.0 * (FOV * 0.5).tan() * far;
        let eye = DOME.0 + vec3(at.x + side, relief::LOW + 0.3, at.y + 0.5) + rot * Vec3::Z * far;
        Transform::from_translation(eye).with_rotation(rot)
    }
}

fn chips(spot: Spot, k: usize) -> Vec<(Icon, String, Color)> {
    let mut out: Vec<(Icon, &str, Color)> = vec![];
    match spot {
        Spot::Shrine => out.push((Icon::Drop, "The spring heals you", GRACE)),
        Spot::Gorge => out.push((Icon::Portal, "One throat, always spawning", ALARM)),
        Spot::Crags => out.push((Icon::Shield, "Rocks for cover", GRACE)),
        Spot::Carcass => out.push((Icon::Flea, "Swarming with fleas", ALARM)),
        Spot::Only(p) => match p {
            Place::Mill => out.push((Icon::Eye, "Spyglass: marks crates and packs", GRACE)),
            Place::Market => out.push((Icon::Crate, "Stockroom: double ammo", GRACE)),
            Place::Hollow => out.push((Icon::Shield, "Sap: heals, and bark armour", GRACE)),
            Place::Graves => out.extend([(Icon::Eye, "Chapel: wins you an Eye", GRACE), (Icon::Horn, "Opening it wakes the dead", ALARM)]),
            Place::Henge => out.extend([(Icon::Clock, "Miracles recharge fast", GRACE), (Icon::Horn, "The horde hears the stones", ALARM)]),
            _ => {}
        },
        _ => {}
    }
    let mut out: Vec<_> = out.into_iter().map(|(i, s, c)| (i, s.to_string(), c)).collect();
    match spot.crates().len() {
        0 => {}
        1 => out.push((Icon::Crate, "1 ammo crate".into(), BONE)),
        n => out.push((Icon::Crate, format!("{n} ammo crates"), BONE)),
    }
    if spot.guards(k).2 > 0 {
        out.push((Icon::Hoarder, "An armoured brute".into(), ALARM));
    }
    out
}
fn face(spot: Spot) -> Icon {
    match spot {
        Spot::Shrine => Icon::Drop,
        Spot::Pod | Spot::Cistern | Spot::Culvert => Icon::Crate,
        Spot::Mast => Icon::Tower,
        Spot::Carcass => Icon::Flea,
        Spot::Gorge => Icon::Portal,
        Spot::Crags => Icon::Shield,
        Spot::Yard(_) => Icon::Site,
        Spot::Only(Place::Mill) => Icon::Eye,
        Spot::Only(Place::Hollow) => Icon::Shield,
        Spot::Only(Place::Graves) => Icon::Spare,
        Spot::Only(Place::Henge) => Icon::Clock,
        Spot::Only(Place::Market) => Icon::Crate,
        Spot::Only(_) => Icon::Site,
    }
}
fn pois(z: &Zone) -> Vec<Poi> {
    let goal = z.goal();
    let mine = |chips: &mut Vec<(Icon, String, Color)>| chips.insert(0, (Icon::Check, "Your objective".into(), LAMP));
    let mut out = vec![];
    let posts = z.stations();
    for (k, (at, turn, spot)) in z.yards.iter().enumerate() {
        let aim = posts.contains(&k);
        let mut chips = chips(*spot, k);
        if aim {
            mine(&mut chips);
        }
        let (flayed, fleas, brutes) = spot.guards(k);
        let many = flayed * 3 + fleas + brutes * 12;
        // lo spiazzo davanti, non il tetto
        let d = Quat::from_rotation_y(*turn) * vec3(spot.yard().x, 0.0, spot.yard().y);
        out.push(Poi {
            at: *at,
            stand: *at + vec2(d.x, d.z),
            pos: Vec3::ZERO,
            icon: if aim { chart::goal_icon(goal) } else { face(*spot) },
            tone: if aim { LAMP } else if *spot == Spot::Gorge { ALARM } else if matches!(spot, Spot::Shrine | Spot::Only(Place::Mill | Place::Market | Place::Hollow | Place::Graves | Place::Henge)) { GRACE } else { BONE },
            name: spot.short().to_uppercase(),
            about: if aim { goal.name().into() } else { match spot.name().split_once(": ") { Some((_, s)) => s[..1].to_uppercase() + &s[1..], None => "Place of interest".into() } },
            loud: aim,
            chips,
            crowd: 1 + (many > 24) as u8 + (many > 50) as u8,
        });
    }
    let town = [(Icon::Crate, "Shop: ammo and gauze"), (Icon::Portal, "Cellar: slip across town"), (Icon::Bell, "Bell: lures every demon")];
    let town = Poi { at: z.town, stand: z.town, pos: Vec3::ZERO, icon: Icon::Bell, tone: GRACE, name: "TOWN".into(), about: "Houses, streets, supplies".into(), loud: true, chips: town.map(|(i, s)| (i, s.to_string(), GRACE)).to_vec(), crowd: 0 };
    out.push(town);
    for n in &z.nests {
        let aim = goal == Goal::Purge && n.kind == Lair::Womb;
        let plan = n.kind.plan();
        let mut chips = vec![(Icon::Portal, format!("{} throats pouring demons", plan.all_throats().len()), ALARM), (Icon::Wing, "No landing on top of it".into(), ALARM)];
        if aim {
            mine(&mut chips);
        }
        out.push(Poi { at: n.at, stand: n.at, pos: Vec3::ZERO, icon: n.kind.icon(), tone: if aim { LAMP } else { ALARM }, name: n.kind.name().to_uppercase(), about: if aim { goal.name().into() } else { "Demon nest".into() }, loud: true, chips, crowd: 3 });
    }
    if let Some(p) = z.route.first() {
        let mut chips = vec![(Icon::Beast, "Never stops walking".to_string(), ALARM)];
        if goal == Goal::Hunt {
            mine(&mut chips);
        }
        out.push(Poi { at: *p, stand: *p * 0.6, pos: Vec3::ZERO, icon: Icon::Beast, tone: if goal == Goal::Hunt { LAMP } else { ALARM }, name: "THE BEAST".into(), about: "It circles the whole zone".into(), loud: true, chips, crowd: 3 });
    }
    let lift = vec![(Icon::Clock, "Takes a minute to come".to_string(), BONE), (Icon::Horde, "Hold the pad until it does".into(), ALARM)];
    out.push(Poi { at: z.lift, stand: z.lift, pos: Vec3::ZERO, icon: Icon::Lift, tone: GRACE, name: "WAY OUT".into(), about: "The lift home".into(), loud: true, chips: lift, crowd: 0 });
    out
}

/// Il puntatore sulla mappa: che cosa c'è sotto, dove si preme, e come ci si sposta.
#[allow(clippy::too_many_arguments)]
pub fn run(
    time: Res<Time>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
    relief: Res<Relief>,
    look: Res<Look>,
    mut flow: ResMut<Flow>,
    mut view: ResMut<View>,
    mut board: ResMut<Board>,
    mut parts: Query<(&launch::Part, &mut Transform, &mut Visibility)>,
    mut open: Local<f32>,
) {
    let dt = time.delta_secs().min(0.05);
    let ready = relief.ready(&flow.zone);
    let on = flow.sheet == Sheet::Landing && flow.stage == Stage::Depot;
    *open = (*open + if on && ready { dt / 0.55 } else { -dt / 0.25 }).clamp(0.0, 1.0);
    if board.covered != (*open > 0.35) {
        board.covered = *open > 0.35;
    }
    // il segno sulla miniatura, dove si è scelto
    let t = time.elapsed_secs();
    for (part, mut at, mut seen) in &mut parts {
        let Some(c) = flow.crash.filter(|_| on && *open >= 1.0) else {
            if matches!(part, launch::Part::Ring | launch::Part::Column) {
                seen.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        *at = match part {
            launch::Part::Ring => Transform::from_translation(relief.on(c) + Vec3::Y * 0.06).with_rotation(Quat::from_rotation_y(t * 0.9)).with_scale(Vec3::splat(1.0 + 0.06 * (t * 5.0).sin())),
            launch::Part::Column => Transform::from_translation(relief.on(c) + Vec3::Y * 1.3).with_scale(vec3(0.10, 2.6, 0.10)),
            _ => continue,
        };
        seen.set_if_neq(Visibility::Visible);
    }
    if !on {
        return;
    }
    let flow = &mut *flow;
    if flow.landing.seed != Some(flow.zone.seed) {
        flow.landing = Landing { seed: Some(flow.zone.seed), pois: pois(&flow.zone), ..default() };
        flow.dirty = true;
    }
    if flow.crash.is_none() {
        flow.crash = Some(flow.zone.landing(flow.zone.land));
        flow.dirty = true;
    }
    let l = &mut flow.landing;
    if ready {
        let (mark, fine) = (flow.crash.map_or(Vec3::ZERO, |c| relief.on(c.clamp_length_max(ARENA * 0.97))), l.want.1 < 18.0);
        if (mark, fine) != (l.mark, l.fine) {
            (l.mark, l.fine, flow.dirty) = (mark, fine, true);
        }
        for p in &mut l.pois {
            let pos = relief.on(p.at.clamp_length_max(ARENA * 0.97));
            if p.pos != pos {
                p.pos = pos;
                flow.dirty = true;
            }
        }
    }
    let half = vec2(window.width(), window.height()) * 0.5;
    let tan = (FOV * 0.5).tan();
    // avvicinarsi, trascinare, scorrere
    let size = half.y.max(1.0);
    if !flow.block {
        l.want.1 = (l.want.1 * 0.87f32.powf(wheel.delta.y.clamp(-3.0, 3.0))).clamp(FAR.0, FAR.1);
        let pan = |a, b| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
        let mut by = vec2(pan(KeyCode::KeyD, KeyCode::KeyA), pan(KeyCode::KeyS, KeyCode::KeyW)) * l.want.1 * 0.7 * dt;
        if mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle) {
            by -= motion.delta / size * tan * l.want.1;
        }
        l.want.0 += by;
    }
    l.want.0 = l.want.0.clamp_length_max((1.0 - l.want.1 / FAR.1) * 15.0);
    let k = 1.0 - (-11.0 * dt).exp();
    (l.now.0, l.now.1) = (l.now.0.lerp(l.want.0, k), l.now.1 + (l.want.1 - l.now.1) * k);
    if *open < 1.0 {
        return;
    }
    // il puntatore, in parti di mezza altezza dal centro
    let cam = look.cam;
    let screen = |p: Vec3| {
        let v = cam.rotation.inverse() * (p - cam.translation);
        vec2(v.x, -v.y) / (-v.z).max(0.1) / tan
    };
    let edge = (DESK.min.x - 800.0) / 450.0;
    let tip = match l.point {
        Some(p) => Some(screen(relief.on(p))),
        None if flow.block => None,
        None => window.cursor_position().map(|c| (c - half) / size),
    };
    let tip = tip.filter(|c| c.x < edge);
    let over = tip.and_then(|c| {
        let far = |p: &Poi| screen(p.pos).distance(c);
        let near = l.pois.iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        (far(near.1) < 0.062).then_some(near.0)
    });
    if over != l.hover {
        (l.hover, flow.dirty) = (over, true);
        if over.is_some() {
            view.pending.push(Ev::Sound(Snd::Wood, cam.translation, 0.10));
        }
    }
    let press = std::mem::take(&mut l.press) || !flow.block && mouse.just_pressed(MouseButton::Left);
    if let Some(c) = tip.filter(|_| press) {
        let to = if let Some(k) = over {
            Some(l.pois[k].stand)
        } else {
            // dove il raggio tocca la miniatura
            let d = cam.rotation * vec3(c.x * tan, -c.y * tan, -1.0);
            let mut y = relief::LOW + 0.4;
            let mut p = Vec3::ZERO;
            for _ in 0..8 {
                p = cam.translation + d * ((y - cam.translation.y) / d.y);
                y = relief.on(launch::ashore(p)).y;
            }
            (vec2(p.x - DOME.0.x, p.z - DOME.0.z).length() < launch::WIDE).then(|| launch::ashore(p))
        };
        if let Some(p) = to {
            flow.crash = Some(flow.zone.landing(p));
            flow.dirty = true;
            view.pending.push(Ev::Sound(Snd::Metal, cam.translation, 0.45));
        }
    }
}

fn meters(f: f32) -> String {
    format!("{:.0} m", (f / 5.0).round() * 5.0)
}
fn chip(l: &mut Leaf, p: &mut ChildSpawnerCommands, icon: Icon, s: &str, c: Color) {
    p.spawn(row(12.0)).with_children(|p| {
        p.spawn(l.kit.icon(icon, 36.0, c));
        l.say(p, s, 22.0, if c == BONE { BONE } else { c });
    });
}
/// Un segno sulla mappa: la figura in un tondo scuro, e sotto il nome se serve.
fn pin(l: &mut Leaf, p: &mut ChildSpawnerCommands, at: Vec3, icon: Icon, tone: Color, size: f32, name: Option<&str>, big: bool) {
    let root = Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() };
    p.spawn((fly(Moves::Poi(at, big)), root)).with_children(|p| {
        let node = Node { position_type: PositionType::Absolute, left: px(-110), top: px(-size * 0.62), width: px(220), align_items: AlignItems::Center, ..column(1.0) };
        p.spawn(node).with_children(|p| {
            let disc = Node { padding: UiRect::all(px(size * 0.12)), border: UiRect::all(px(2)), border_radius: BorderRadius::all(percent(50)), ..default() };
            p.spawn((disc, BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.84)), BorderColor::all(tone))).with_children(|p| _ = p.spawn(l.kit.icon(icon, size, tone)));
            if let Some(s) = name {
                let tag = Node { padding: UiRect::new(px(7), px(7), px(0), px(2)), border_radius: BorderRadius::all(px(4)), ..default() };
                p.spawn((tag, BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.84)))).with_children(|p| _ = p.spawn((l.kit.head(s, 15.0, tone), TextLayout::no_wrap(), shade())));
            }
        });
    });
}

/// Un posto minore, da lontano.
fn dot(p: &mut ChildSpawnerCommands, at: Vec3) {
    let root = Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() };
    p.spawn((fly(Moves::Poi(at, false)), root)).with_children(|p| {
        let node = Node { position_type: PositionType::Absolute, left: px(-6), top: px(-6), width: px(12), height: px(12), border: UiRect::all(px(2)), border_radius: BorderRadius::all(percent(50)), ..default() };
        p.spawn((node, BackgroundColor(BONE), BorderColor::all(Color::srgba(0.03, 0.02, 0.015, 0.95))));
    });
}

pub fn page(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let flow = l.flow;
    let (z, land) = (&flow.zone, &flow.landing);
    let Some(here) = flow.crash else { return };
    p.spawn(stage()).with_children(|p| {
        // prima i posti minori, poi i grandi, in cima quello sotto il puntatore
        let shown = land.seed == Some(z.seed) && land.pois.iter().all(|q| q.pos != Vec3::ZERO);
        if shown {
            for loud in [false, true] {
                for (_, q) in land.pois.iter().enumerate().filter(|(k, q)| q.loud == loud && land.hover != Some(*k)) {
                    if q.tone == BONE && !land.fine {
                        dot(p, q.pos);
                        continue;
                    }
                    let name = if q.tone == LAMP { "OBJECTIVE" } else { &q.name };
                    pin(l, p, q.pos, q.icon, q.tone, if q.tone == LAMP { 40.0 } else if loud { 30.0 } else { 25.0 }, (loud || land.fine).then_some(name), false);
                }
            }
            pin(l, p, land.mark, Icon::Wing, Color::WHITE, 36.0, Some("YOU LAND HERE"), false);
            if let Some(q) = land.hover.map(|k| &land.pois[k]) {
                pin(l, p, q.pos, q.icon, q.tone, 34.0, Some(&q.name), true);
            }
            if let Some(c) = land.point {
                // nei filmati il puntatore non si vedrebbe
                p.spawn((fly(Moves::Poi(launch::inked(c) + Vec3::Y * (relief::LOW + 0.3), false)), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() }))
                    .with_children(|p| _ = p.spawn((l.kit.icon(Icon::MouseLeft, 40.0, BONE), free(|n| (n.left, n.top) = (px(14), px(8))))));
            }
        }
        title(l, p, "CHOOSE WHERE TO LAND");
        let at = Node { position_type: PositionType::Absolute, left: px(34), bottom: px(22), ..default() };
        p.spawn(at).with_children(|p| l.foot(p, &[("LEFT CLICK", "land here"), ("RIGHT CLICK", "drag the map"), ("WHEEL", "zoom"), ("ESC", "close")]));
        let size = DESK.size();
        let node = Node { position_type: PositionType::Absolute, left: px(DESK.min.x), top: px(DESK.min.y), width: px(size.x), height: px(size.y), padding: UiRect::new(px(46), px(40), px(30), px(20)), ..column(12.0) };
        hide(l, p, node, |l, p| {
            if let Some(q) = land.hover.map(|k| &land.pois[k]) {
                heading(l, p, q.icon, &q.name, &q.about);
                for (icon, s, c) in &q.chips {
                    chip(l, p, *icon, s, *c);
                }
                if q.crowd > 0 {
                    p.spawn(row(12.0)).with_children(|p| {
                        horde(l, p, q.crowd, 32.0, ALARM, SOOT.with_alpha(0.5));
                        l.say(p, ["", "Few demons", "Many demons", "Packed with demons"][q.crowd as usize], 22.0, BONE);
                    });
                }
                l.say(p, format!("{} from your landing point", meters(q.at.distance(here))), 20.0, COLD);
            } else {
                let mut near: Vec<(f32, &Poi)> = land.pois.iter().map(|q| (q.at.distance(here), q)).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                let close = near.first().map_or(String::new(), |q| format!("Near: {}", q.1.name.to_lowercase()));
                heading(l, p, Icon::Wing, "YOUR LANDING", &close);
                let hot = near.iter().any(|(d, q)| *d < 65.0 && q.crowd > 1 || *d < 120.0 && q.crowd == 3);
                let (icon, s, c) = if hot { (Icon::Horde, "Hot landing: demons close by", ALARM) } else { (Icon::Moon, "Quiet landing", GRACE) };
                chip(l, p, icon, s, c);
                let goal = near.iter().find(|q| q.1.tone == LAMP).or(near.iter().find(|q| q.1.tone == ALARM));
                let mut rows: Vec<(Icon, String, f32, Color)> = vec![];
                if let Some(g) = goal {
                    rows.push((g.1.icon, "Objective".into(), g.0, LAMP));
                }
                rows.push((Icon::Lift, "Way out".into(), z.lift.distance(here), GRACE));
                // ciò che si ha attorno, oltre a quei due
                for (d, q) in near.iter().filter(|q| q.1.tone != LAMP && q.1.icon != Icon::Lift).take(4) {
                    rows.push((q.icon, q.name[..1].to_string() + &q.name[1..].to_lowercase(), *d, if q.tone == ALARM { ALARM } else { BONE }));
                }
                p.spawn(Node { margin: UiRect::top(px(6)), ..column(8.0) }).with_children(|p| {
                    for (icon, s, d, c) in rows {
                        p.spawn(row(12.0)).with_children(|p| {
                            p.spawn(l.kit.icon(icon, 32.0, c));
                            p.spawn(Node { width: px(212), ..default() }).with_children(|p| l.say(p, s, 21.0, c));
                            l.head(p, meters(d), 20.0, c);
                        });
                    }
                });
                l.say(p, "Point at a mark to see what is there", 19.0, COLD);
                p.spawn(Node { margin: UiRect::top(px(22)), ..column(4.0) }).with_children(|p| {
                    l.head(p, z.goal().name(), 24.0, LAMP);
                    l.say(p, z.goal().what(), 20.0, BONE);
                });
            }
            go(l, p, Act::Land, "CONFIRM");
            let at = free(|n| (n.left, n.bottom) = (px(38), px(112)));
            p.spawn(at).with_children(|p| l.button(p, Act::Open(Sheet::Table), "CHANGE MISSION", 18.0));
        });
    });
}

#[test]
fn ogni_posto_ha_la_sua_scheda() {
    for seed in 1..6 {
        let z = Zone::roll(seed);
        for q in pois(&z) {
            assert!(!q.name.is_empty() && q.about.len() < 48, "{} {}", q.name, q.about);
            assert!(q.chips.len() <= 5 && q.chips.iter().all(|c| c.1.len() < 36), "{}", q.name);
            let to = z.landing(q.stand);
            assert!(z.nests.iter().all(|n| n.at.distance(to) > n.kind.plan().reach() + 6.0), "{} finisce in un nido", q.name);
        }
    }
}
