//! L'angelo della compagnia di pulizie: modello a cubetti e movimento procedurale.
use super::tools::{self, Held};
use super::{Look, Mats, View, mesh};
use crate::sim::arms::{REFILL, RELOAD};
use crate::sim::voxel::{Grid, mat};
use crate::sim::{Arm, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

const V: f32 = 0.032;

#[derive(Component)]
pub struct Angel(usize);
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Limb {
    Body,
    Head,
    Halo,
    ArmL,
    ArmR,
    LegL,
    LegR,
    ShinL,
    ShinR,
    WingL,
    WingR,
}
/// Arma vista in prima persona.
#[derive(Component)]
pub struct ViewGun;

fn boxed(p: Vec3, c: Vec3, h: Vec3) -> bool {
    ((p - c).abs() - h).max_element() < 0.0
}

fn limb(l: Limb) -> Grid {
    let v = if l == Limb::Halo { 0.024 } else { V };
    let grid = |a: Vec3, b: Vec3, f: &dyn Fn(Vec3) -> u8| Grid::build(a, b, v, |p, _| f(p));
    match l {
        Limb::Body => grid(vec3(-0.30, -0.14, -0.21), vec3(0.30, 0.56, 0.33), &|p| {
            // zaino-serbatoio
            if p.z > 0.12 && vec2(p.x.abs() - 0.11, p.z - 0.21).length() < 0.10 && p.y > 0.08 && p.y < 0.52 {
                return if (p.y * 6.0).rem_euclid(1.0) < 0.2 { mat::STEEL } else { mat::STRIPE };
            }
            let w = if p.y > 0.2 { 0.27 } else { 0.19 };
            if !boxed(p, vec3(0.0, 0.2, 0.0), vec3(w, 0.34, 0.15)) {
                return 0;
            }
            if p.y < 0.0 && p.y > -0.08 {
                return mat::LEATHER;
            }
            if p.y > 0.22 && p.z < -0.08 {
                let s = (p.x.abs() - (p.y - 0.22) * 0.6).abs();
                return if s < 0.035 { mat::STRIPE } else { mat::ARMOR };
            }
            mat::SUIT
        }),
        Limb::Head => grid(vec3(-0.18, 0.0, -0.18), vec3(0.18, 0.36, 0.18), &|p| {
            if (p - vec3(0.0, 0.16, 0.0)).length() > 0.18 {
                return 0;
            }
            if p.z < -0.09 && (p.y - 0.17).abs() < 0.025 && p.x.abs() < 0.12 {
                return mat::VISOR;
            }
            if p.y < 0.07 {
                mat::DARK
            } else if p.x.abs() < 0.03 {
                mat::ARMOR
            } else {
                mat::SUIT
            }
        }),
        Limb::Halo => grid(vec3(-0.27, -0.03, -0.27), vec3(0.27, 0.03, 0.27), &|p| {
            let r = vec2(p.x, p.z).length();
            if r < 0.18 || r > 0.23 || p.y.abs() > 0.024 {
                return 0;
            }
            // quattro attacchi d'acciaio: è una lampada da lavoro
            if p.x.abs().min(p.z.abs()) < 0.03 { mat::STEEL } else { mat::HALO }
        }),
        Limb::ArmL | Limb::ArmR => grid(vec3(-0.14, -0.60, -0.14), vec3(0.14, 0.14, 0.14), &|p| {
            if p.y > -0.12 {
                return if p.length() < 0.15 { mat::ARMOR } else { 0 };
            }
            if vec2(p.x, p.z).length() > 0.09 {
                return 0;
            }
            if p.y > -0.18 {
                mat::STRIPE
            } else if p.y > -0.34 {
                mat::SUIT
            } else {
                mat::LEATHER
            }
        }),
        Limb::LegL | Limb::LegR => grid(vec3(-0.12, -0.45, -0.14), vec3(0.12, 0.05, 0.12), &|p| {
            if p.y < -0.34 && boxed(p, vec3(0.0, -0.4, -0.08), vec3(0.08, 0.07, 0.05)) {
                return mat::ARMOR;
            }
            let r = 0.112 + p.y * 0.05;
            if vec2(p.x, p.z).length() > r {
                0
            } else if p.x.abs() > r * 0.8 && p.y < -0.06 {
                mat::STRIPE
            } else if (p.y + 0.20).abs() < 0.02 {
                mat::LEATHER
            } else {
                mat::SUIT
            }
        }),
        Limb::ShinL | Limb::ShinR => grid(vec3(-0.12, -0.46, -0.21), vec3(0.12, 0.04, 0.12), &|p| {
            if p.y < -0.34 {
                return if boxed(p, vec3(0.0, -0.40, -0.04), vec3(0.105, 0.07, 0.16)) { mat::LEATHER } else { 0 };
            }
            // parastinchi davanti, stivale largo in alto
            if p.z < -0.06 && p.y < -0.04 && p.y > -0.32 && boxed(p, vec3(0.0, -0.18, -0.09), vec3(0.06, 0.14, 0.035)) {
                return mat::ARMOR;
            }
            if vec2(p.x, p.z).length() > if (p.y + 0.21).abs() < 0.035 { 0.112 } else { 0.092 } {
                0
            } else if p.y < -0.18 {
                mat::LEATHER
            } else {
                mat::SUIT
            }
        }),
        Limb::WingL | Limb::WingR => {
            let s = if l == Limb::WingL { -1.0 } else { 1.0 };
            let (a, b) = if s < 0.0 { (-0.9, 0.0) } else { (0.0, 0.9) };
            grid(vec3(a, -1.0, -0.045), vec3(b, 0.36, 0.045), &|p| {
                // tre file di penne sovrapposte: corte e chiare in alto, lame lunghe d'acciaio sotto
                let x = p.x * s;
                let top = 0.30 - (x - 0.45).powi(2) * 0.9;
                if x < 0.03 || p.y > top {
                    return 0;
                }
                let rows = [(0.11, 0.17, 0.015, mat::ARMOR), (0.13, 0.34, 0.0, mat::STEEL)];
                for (w, len, z, m) in rows {
                    let u = (x / w).fract() - 0.5;
                    // punta arrotondata
                    if p.y > top - len + u * u * w * 2.2 && p.z.abs() < 0.03 + z {
                        return m;
                    }
                }
                let w = 0.15;
                let (k, u) = ((x / w).floor(), (x / w).fract() - 0.5);
                let len = 0.52 + k * 0.13 - (k - 3.0).max(0.0) * 0.30;
                if p.z.abs() > 0.02 || u.abs() > 0.44 || p.y < top - len + u * u * 0.55 {
                    0
                } else if p.y < top - len + 0.09 {
                    mat::ARMOR
                } else {
                    mat::STEEL
                }
            })
        }
    }
}

const LIMBS: [(Limb, Vec3); 11] = [
    (Limb::Body, vec3(0.0, 0.98, 0.0)),
    (Limb::Head, vec3(0.0, 0.54, 0.0)),
    (Limb::Halo, vec3(0.0, 0.96, 0.17)),
    (Limb::ArmL, vec3(-0.36, 0.42, 0.0)),
    (Limb::ArmR, vec3(0.36, 0.42, 0.0)),
    (Limb::LegL, vec3(-0.13, 0.90, 0.0)),
    (Limb::LegR, vec3(0.13, 0.90, 0.0)),
    (Limb::ShinL, vec3(0.0, -0.43, 0.0)),
    (Limb::ShinR, vec3(0.0, -0.43, 0.0)),
    (Limb::WingL, vec3(-0.19, 0.42, 0.33)),
    (Limb::WingR, vec3(0.19, 0.42, 0.33)),
];

fn attach(cmd: &mut Commands, e: Entity, g: Grid, meshes: &mut Assets<Mesh>, mats: &Mats, shadow: bool) {
    let Some(m) = mesh::build(&g, false) else { return };
    let c = cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), ChildOf(e))).id();
    if !shadow {
        cmd.entity(c).insert(NotShadowCaster);
    }
}

pub fn spawn(cmd: &mut Commands, player: usize, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let root = cmd.spawn((Angel(player), Transform::default(), Visibility::default())).id();
    let mut at = std::collections::HashMap::new();
    for (l, p) in LIMBS {
        let parent = match l {
            Limb::Body | Limb::LegL | Limb::LegR => root,
            Limb::ShinL => at[&(Limb::LegL as u8)],
            Limb::ShinR => at[&(Limb::LegR as u8)],
            _ => at[&(Limb::Body as u8)],
        };
        let e = cmd.spawn((l, Transform::from_translation(p), Visibility::default(), ChildOf(parent))).id();
        attach(cmd, e, limb(l), meshes, mats, true);
        at.insert(l as u8, e);
        if l == Limb::ArmR {
            // l'arma è in mano: il braccio è puntato in avanti, quindi la giro di 90 gradi
            let g = cmd
                .spawn((
                    Transform::from_xyz(-0.04, -0.52, -0.06)
                        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    Visibility::default(),
                    ChildOf(e),
                ))
                .id();
            for arm in Arm::KIT.map(Some).into_iter().chain([None]) {
                let h = cmd.spawn((Held(arm), Transform::default(), Visibility::Hidden, ChildOf(g))).id();
                attach(cmd, h, tools::model(arm), meshes, mats, true);
            }
        }
    }
}

pub fn spawn_view_gun(cmd: &mut Commands, cam: Entity, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let e = cmd
        .spawn((
            ViewGun,
            Transform::from_xyz(0.19, -0.21, -0.62).with_scale(Vec3::splat(0.6)),
            Visibility::Hidden,
            ChildOf(cam),
        ))
        .id();
    // in prima persona si mira soltanto: il Raschiatoio non serve
    for arm in [Some(Arm::Boiler), Some(Arm::Punch), None] {
        let h = cmd.spawn((Held(arm), Transform::default(), Visibility::Hidden, ChildOf(e))).id();
        attach(cmd, h, tools::model(arm), meshes, mats, false);
    }
}

pub fn animate(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    mut roots: Query<(&Angel, &mut Transform, &mut Visibility), Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Transform)>,
    mut guns: Query<(&mut Transform, &mut Visibility), (With<ViewGun>, Without<Limb>, Without<Angel>)>,
    mut held: Query<(&Held, &mut Visibility), (Without<ViewGun>, Without<Angel>)>,
    mut phase: Local<f32>,
    mut pose: Local<Vec2>,
) {
    let sim: &Sim = &view.sim;
    let first = look.aim_t > 0.72;
    for (a, mut t, mut v) in &mut roots {
        let Some(p) = sim.players.get(a.0) else { continue };
        t.translation = p.prev.lerp(p.pos, view.alpha);
        t.rotation = Quat::from_rotation_y(look.yaw);
        // a pezzi non c'è più niente da vedere, finché non arriva il ricambio
        *v = if first || p.hp <= 0.0 { Visibility::Hidden } else { Visibility::Inherited };
    }
    // Finché c'è un solo giocatore gli arti seguono quello.
    let Some(p) = sim.players.first() else { return };
    let vel = Quat::from_rotation_y(-look.yaw) * vec3(p.vel.x, 0.0, p.vel.z);
    let sp = vel.length();
    let ease = |k: f32| 1.0 - (-k * time.delta_secs()).exp();
    *phase += time.delta_secs() * (2.0 + sp * 1.7);
    let w = (sp / 5.0).min(1.3);
    let s = phase.sin() * w;
    // avanti o indietro: le gambe cambiano verso passando dal centro
    let dirz = (-pose.y * 1.5 + 1.0).clamp(-1.0, 1.0);
    let k = &p.kit;
    // la Chiodatrice resta su un attimo dopo il colpo, anche se il tasto è già lasciato
    let nail = p.nailer.up || p.nailer.since < 0.25 && p.nailer.wait.iter().any(|w| *w > 0.0);
    let blade = look.arm == Arm::Scraper && !nail;
    let kick = match look.arm {
        _ if nail => (1.0 - p.nailer.since * 4.0).max(0.0).powi(2) * 2.8,
        Arm::Scraper => 0.0,
        Arm::Boiler => (1.0 - p.since_shot * 8.0).max(0.0) * (1.0 + k.press),
        _ => (1.0 - p.since_shot * 4.0).max(0.0).powi(2) * 2.4,
    };
    // ricaricare porta l'arma in alto e di lato, poi di nuovo in linea
    let full = if look.arm == Arm::Boiler { REFILL } else { RELOAD };
    let load = ((k.reload / full).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
    let (turn, lift, back, twist) =
        if blade { tools::stance(k, look.pitch) } else { (0.10, 1.57 + look.pitch, 0.0, 0.0) };
    // colpo d'ala: si spalancano, poi sbattono giù
    let beat = (1.0 - k.since_wing / 0.45).clamp(0.0, 1.0);
    for (h, mut v) in &mut held {
        let on = if nail { h.0.is_none() } else { h.0 == Some(look.arm) };
        *v = if on { Visibility::Inherited } else { Visibility::Hidden };
    }
    // in aria e a terra si passa in un attimo, non di scatto: basta uno spigolo per perdere il terreno un istante
    let up = if p.air > 0.09 { 1.0 } else { 0.0 };
    *pose = vec2(pose.x + (up - pose.x) * ease(12.0), pose.y + (vel.z - pose.y) * ease(10.0));
    let air = pose.x;
    for (l, mut t) in &mut limbs {
        let base = LIMBS.iter().find(|x| x.0 == *l).unwrap().1;
        t.translation = base;
        t.rotation = match l {
            Limb::Body => {
                t.translation.y += (phase.cos() * w).abs() * 0.04;
                Quat::from_euler(
                    EulerRot::YXZ,
                    twist - 0.12,
                    -0.08 - 0.10 * w * dirz + kick * 0.05 - beat * 0.25,
                    -vel.x * 0.02,
                )
            }
            Limb::Head => Quat::from_euler(EulerRot::YXZ, 0.12 - twist, look.pitch * 0.7 + 0.1, 0.0),
            Limb::Halo => {
                t.translation.y += (time.elapsed_secs() * 1.7).sin() * 0.015;
                Quat::from_rotation_x(1.05) * Quat::from_rotation_y(time.elapsed_secs() * 0.4)
            }
            Limb::ArmR => {
                t.translation.z += kick.min(1.6) * 0.04 + back * 0.5;
                Quat::from_euler(EulerRot::YXZ, turn - load * 0.35, lift + kick * 0.10 + load * 0.45, 0.0)
            }
            Limb::ArmL if blade => Quat::from_euler(EulerRot::YXZ, turn * 0.8 - 0.55, lift * 0.95 - 0.1, 0.0),
            Limb::ArmL => Quat::from_euler(EulerRot::YXZ, -0.62 + load * 0.3, 1.38 + look.pitch - load * 0.5, 0.0),
            Limb::LegL => Quat::from_euler(EulerRot::XYZ, s * 0.75 * dirz + air * 0.5, 0.0, vel.x * -0.03),
            Limb::LegR => Quat::from_euler(EulerRot::XYZ, -s * 0.75 * dirz - air * 0.2, 0.0, vel.x * -0.03),
            Limb::ShinL => Quat::from_rotation_x(-(phase.cos() * w).max(0.0) * 1.1 - 0.12 - air * 0.8),
            Limb::ShinR => Quat::from_rotation_x((phase.cos() * w).min(0.0) * 1.1 - 0.12 - air * 0.5),
            Limb::WingL | Limb::WingR => {
                let side = if *l == Limb::WingL { -1.0 } else { 1.0 };
                let open = 0.35 + air * 0.9 + w * 0.12 + beat * 1.3 + (time.elapsed_secs() * 1.3).sin() * 0.03;
                Quat::from_euler(
                    EulerRot::YXZ,
                    // ripiegate all'indietro, di taglio per chi guarda da dietro: non coprono l'arma
                    -side * (1.62 - open * 0.60).max(0.0),
                    0.10,
                    side * (open * 0.55 - 0.42 - (beat * 9.0).sin() * 0.5 * beat),
                )
            }
        };
    }
    for (mut t, mut v) in &mut guns {
        *v = if first && p.hp > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        let bob = vec3((*phase * 0.5).sin() * 0.006, phase.sin().abs() * -0.006, 0.0) * w;
        t.translation = vec3(0.21, -0.27, -0.66 + kick * 0.05) + bob;
        t.translation.y -= load * 0.10;
        t.rotation = Quat::from_euler(EulerRot::YXZ, 0.03, 0.02 + kick * 0.05 + load * 0.5, load * 0.3);
    }
}
