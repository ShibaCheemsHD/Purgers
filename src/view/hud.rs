//! Scritte a schermo: stato del demone, ultima reazione, mirino, comandi.
use super::{Look, View};
use crate::sim::demon::Mode;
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
    Pause,
}
#[derive(Component)]
pub struct Cross(u8);
#[derive(Component)]
pub struct Veil;
#[derive(Component)]
pub struct Hp;

#[derive(Resource)]
pub struct Fade {
    reaction: f32,
    hit: f32,
    sever: f32,
}

const HELP: &str = "WASD muoviti   SHIFT corri   SPAZIO salta
MOUSE SINISTRO spara   MOUSE DESTRO mira in prima persona
Q o ROTELLA cambia arma:
raffica, colpo pieno, fuoco, esplosivo

7  arriva un RIGATTIERE: nudo, si fa la corazza da solo
6  arriva uno SCIAME di otto pulci
5  arriva un BRANCO di scorticati
4  uno scorticato e una pulce fermi, da studiare
1  tutti fermi   2  tutti all'attacco
3  il demone grosso carica
N  nuovo demone   R  ricomincia da capo
B  cambia effetto pixel   V  cambia stile
H  nascondi questi comandi   ESC  libera il mouse";

pub fn setup(mut cmd: Commands, mut fonts: ResMut<Assets<Font>>) {
    let bold = fonts.add(Font::from_bytes(include_bytes!("../../assets/ChakraPetch-Bold.ttf").to_vec()));
    let semi = fonts.add(Font::from_bytes(include_bytes!("../../assets/ChakraPetch-SemiBold.ttf").to_vec()));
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
        Veil,
        abs(&|n| {
            n.width = percent(100);
            n.height = percent(100);
        }),
        BackgroundColor(Color::srgba(0.7, 0.0, 0.05, 0.0)),
    ));
    cmd.spawn(abs(&|n| {
        n.width = percent(100);
        n.top = px(18);
        n.justify_content = JustifyContent::Center;
    }))
    .with_child((Slot::State, Text::new(""), font(&semi, 20.0), TextColor(bone), shadow));
    cmd.spawn(abs(&|n| {
        n.width = percent(100);
        n.top = px(52);
        n.justify_content = JustifyContent::Center;
    }))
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
        Slot::Weapon,
        Text::new(""),
        font(&bold, 24.0),
        TextColor(Color::srgb(1.0, 0.62, 0.2)),
        shadow,
        abs(&|n| {
            n.right = px(28);
            n.bottom = px(24);
        }),
    ));
    cmd.spawn(abs(&|n| {
        n.width = percent(100);
        n.bottom = px(24);
        n.justify_content = JustifyContent::Center;
    }))
    .with_child((Slot::Matter, Text::new(""), font(&semi, 18.0), TextColor(bone), shadow));
    cmd.spawn((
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
    cmd.spawn(abs(&|n| {
        n.width = percent(100);
        n.top = percent(40);
        n.justify_content = JustifyContent::Center;
    }))
    .with_child((Slot::Pause, Text::new(""), font(&bold, 34.0), TextColor(bone), shadow));
    // vita
    cmd.spawn((
        abs(&|n| {
            n.left = px(28);
            n.bottom = px(28);
            n.width = px(240);
            n.height = px(12);
        }),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
    ))
    .with_child((
        Hp,
        Node { width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::srgb(1.0, 0.72, 0.22)),
    ));
    // mirino: quattro tacche e un punto
    for k in 0..5u8 {
        cmd.spawn((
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
    time: Res<Time>,
    style: Res<super::style::Style>,
    effect: Res<super::effect::Effect>,
    mut fade: ResMut<Fade>,
    mut texts: Query<(&Slot, &mut Text, &mut TextColor)>,
    mut cross: Query<(&Cross, &mut Node, &mut BackgroundColor), (Without<Veil>, Without<Hp>)>,
    mut veil: Single<&mut BackgroundColor, With<Veil>>,
    mut hp: Single<&mut Node, With<Hp>>,
    mut fps: Local<(f32, u32, u32)>,
) {
    let dt = time.delta_secs();
    fade.reaction -= dt;
    fade.hit -= dt;
    fade.sever -= dt;
    let mut line = None;
    for e in &view.pending {
        match e {
            Ev::Label(s) => line = Some(s.clone()),
            Ev::Tracer { hit: true, .. } => fade.hit = 0.12,
            Ev::Severed(_) | Ev::Died(..) => fade.sever = 0.35,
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
    for (s, mut t, mut c) in &mut texts {
        match s {
            Slot::State => {
                let m = if sim.demon.mode == Mode::Dummy { "FERMO" } else { "COMBATTE" };
                t.0 = format!("DEMONE [{m}]  {}", sim.demon.status());
                if !sim.pack.is_empty() || sim.kills > 0 {
                    t.0 += &format!("\nSCORTICATI  {} vivi, {} abbattuti", sim.pack.len(), sim.kills);
                }
                if !sim.fleas.is_empty() || sim.squashed > 0 {
                    t.0 += &format!("\nPULCI  {} vive, {} schiacciate", sim.fleas.len(), sim.squashed);
                }
                for h in &sim.hoard {
                    let how = if h.load() == 0 { "nudo".into() } else { format!("{} pezzi di corazza", h.load()) };
                    t.0 += &format!("\nRIGATTIERE  {how}, carne al {:.0}%", h.pool.max(0.0) * 100.0);
                }
                if sim.junked > 0 {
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
                t.0 = match look.arm {
                    Arm::Burst => "RAFFICA",
                    Arm::Slug => "COLPO PIENO",
                    Arm::Flame => "FUOCO",
                    Arm::Blast => "ESPLOSIVO",
                }
                .into()
            }
            Slot::Matter => {
                let (_, target, _, m) = sim.raycast(look.cam.translation, *look.cam.forward(), 60.0);
                t.0 = match target {
                    Target::Nothing | Target::Ground => String::new(),
                    _ => describe(m, look.arm),
                }
            }
            Slot::Help => t.0 = if look.help { HELP } else { "H  comandi" }.into(),
            Slot::Fps => {
                t.0 = format!(
                    "{} fps\nV stile: {}\nB effetto: {}",
                    fps.2,
                    super::style::NAMES[style.0],
                    super::effect::NAMES[effect.kind]
                )
            }
            Slot::Pause => t.0 = if look.grabbed { "" } else { "CLICCA PER GIOCARE" }.into(),
        }
    }
    let ready = 1.0 - (p.cd / look.arm.pause()).clamp(0.0, 1.0);
    let gap = if p.aim { 4.0 } else { 9.0 }
        + if matches!(look.arm, Arm::Slug | Arm::Blast) { (1.0 - ready) * 16.0 } else { p.cd.max(0.0) * 40.0 };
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
    hp.width = percent(p.hp);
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
