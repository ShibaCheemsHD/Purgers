//! Movimento dell'angelo: gambe, busto, ali, e le braccia che vanno a prendere le impugnature dell'arma. Le forme sono in `suit.rs`.
use super::tools::{self, Held};
use super::{Look, Mats, View, mesh, suit};
use crate::sim::arms::{REFILL, RELOAD};
use crate::sim::voxel::Grid;
use crate::sim::{Arm, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Component)]
pub struct Angel(usize);
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Limb {
    Body,
    Head,
    Halo,
    ArmL,
    ArmR,
    ForeL,
    ForeR,
    HandL,
    HandR,
    LegL,
    LegR,
    ShinL,
    ShinR,
    WingL,
    WingR,
}
/// Ciò che l'angelo tiene in mano.
#[derive(Component)]
pub struct Grip;
/// Arma vista in prima persona.
#[derive(Component)]
pub struct ViewGun;

/// Dalla spalla al gomito e dal gomito al polso.
const ARM: (f32, f32) = (0.27, 0.25);
/// Dove passa l'impugnatura dentro la mano chiusa.
const PALM: Vec3 = vec3(0.0, -0.090, 0.0);
/// Spalla e gomito per arrivare con la mano in `to`; il gomito piega verso `out`.
fn reach(from: Vec3, to: Vec3, out: Vec3) -> (Transform, Transform) {
    let (a, b) = ARM;
    let far = to - from;
    let l = far.length().clamp(0.08, a + b - 0.004);
    let dir = far.normalize_or(Vec3::NEG_Y);
    let side = (out - dir * out.dot(dir)).normalize_or(Vec3::Z);
    let x = (a * a - b * b + l * l) / (2.0 * l);
    let elbow = from + dir * x + side * (a * a - x * x).max(0.0).sqrt();
    let bone = |p: Vec3, q: Vec3| {
        let y = (p - q).normalize_or(Vec3::Y);
        let z = (side - y * side.dot(y)).normalize_or(Vec3::Z);
        Transform::from_translation(p).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
    };
    (bone(from, elbow), bone(elbow, from + dir * l))
}

const LIMBS: [(Limb, Vec3); 15] = [
    (Limb::Body, vec3(0.0, 0.98, 0.0)),
    (Limb::Head, vec3(0.0, 0.54, 0.0)),
    (Limb::Halo, vec3(0.0, 0.96, 0.17)),
    (Limb::ArmL, vec3(-0.275, 0.42, 0.0)),
    (Limb::ArmR, vec3(0.275, 0.42, 0.0)),
    (Limb::ForeL, Vec3::ZERO),
    (Limb::ForeR, Vec3::ZERO),
    (Limb::HandL, Vec3::ZERO),
    (Limb::HandR, Vec3::ZERO),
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
        attach(cmd, e, suit::limb(l), meshes, mats, true);
        at.insert(l as u8, e);
    }
    let g = cmd.spawn((Grip, Transform::default(), Visibility::default(), ChildOf(root))).id();
    for arm in Arm::KIT.map(Some).into_iter().chain([None]) {
        let h = cmd.spawn((Held(arm), Transform::default(), Visibility::Hidden, ChildOf(g))).id();
        attach(cmd, h, tools::model(arm), meshes, mats, true);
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
        // guanti e avambracci: l'arma non galleggia
        for (k, t) in tools::grips(arm).into_iter().enumerate() {
            let hand = Transform::from_translation(t.translation - t.rotation * PALM).with_rotation(t.rotation);
            let away = if k == 0 { vec3(0.30, -0.55, 0.80) } else { vec3(-0.75, -0.62, 0.62) };
            let elbow = hand.translation + away.normalize() * ARM.1;
            let y = (elbow - hand.translation).normalize();
            let z = (Vec3::NEG_Y - y * Vec3::NEG_Y.dot(y)).normalize();
            let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
            let (a, b) = if k == 0 { (Limb::HandR, Limb::ForeR) } else { (Limb::HandL, Limb::ForeL) };
            for (l, t) in [(a, hand), (b, Transform::from_translation(elbow).with_rotation(turn))] {
                let e = cmd.spawn((t, Visibility::default(), ChildOf(h))).id();
                attach(cmd, e, suit::limb(l), meshes, mats, false);
            }
        }
    }
}

pub fn animate(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    mut roots: Query<(&Angel, &mut Transform, &mut Visibility), Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Transform)>,
    mut guns: Query<(&mut Transform, &mut Visibility), (With<ViewGun>, Without<Limb>, Without<Angel>, Without<Grip>)>,
    mut grip: Query<&mut Transform, (With<Grip>, Without<Limb>, Without<Angel>)>,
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
    // il busto si gira di fianco per portare avanti la mano che regge la canna
    let square = if blade {
        -0.12
    } else if look.arm == Arm::Punch && !nail {
        -0.30
    } else {
        -0.55
    };
    let chest = Transform::from_xyz(0.0, 0.98 + (phase.cos() * w).abs() * 0.04, 0.0).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        twist + square,
        -0.08 - 0.10 * w * dirz + kick * 0.05 - beat * 0.25,
        -vel.x * 0.02,
    ));
    let to_chest = chest.to_matrix().inverse();
    // l'arma, nello spazio dell'angelo
    let gun = if blade {
        let r = chest.rotation * Quat::from_euler(EulerRot::YXZ, turn, lift, 0.0);
        let at = chest.transform_point(vec3(0.24, 0.42, back * 0.5)) + r * vec3(-0.02, -0.46, -0.06);
        Transform::from_translation(at).with_rotation(r * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
    } else {
        let r = Quat::from_euler(EulerRot::YXZ, -load * 0.35, look.pitch + kick * 0.10 + load * 0.45, 0.0);
        let off = if look.arm == Arm::Punch && !nail { vec3(0.0, 0.0, -0.42) } else { vec3(0.05, -0.11, -0.30) };
        let off = off + vec3(0.0, 0.0, kick.min(1.6) * 0.04);
        Transform::from_translation(vec3(0.10, 1.40, 0.0) + r * off).with_rotation(r)
    };
    for mut t in &mut grip {
        *t = gun;
    }
    let held = tools::grips(if nail { None } else { Some(look.arm) });
    let arms = [0, 1].map(|k| {
        let mut g = held[k];
        let from = LIMBS.iter().find(|x| x.0 == if k == 0 { Limb::ArmR } else { Limb::ArmL }).unwrap().1;
        if blade && k == 1 {
            // la seconda mano scorre sul manico fin dove arriva comoda
            let p = gun.compute_affine().inverse().transform_point3(chest.transform_point(from));
            g.translation.z = p.z.clamp(0.16, 0.44);
        }
        let rot = chest.rotation.inverse() * gun.rotation * g.rotation;
        let at = to_chest.transform_point3(gun.transform_point(g.translation)) - rot * PALM;
        let out = if k == 0 { vec3(0.55, -1.0, 0.35) } else { vec3(-0.60, -1.0, 0.15) };
        let (upper, fore) = reach(from, at, out);
        let wrist = fore.transform_point(Vec3::NEG_Y * ARM.1);
        (upper, fore, Transform::from_translation(wrist).with_rotation(rot))
    });
    for (l, mut t) in &mut limbs {
        let base = LIMBS.iter().find(|x| x.0 == *l).unwrap().1;
        t.translation = base;
        if matches!(l, Limb::WingL | Limb::WingR) {
            t.scale = Vec3::splat(0.88);
        }
        t.rotation = match l {
            Limb::Body => {
                *t = chest;
                continue;
            }
            Limb::ArmR | Limb::ArmL | Limb::ForeR | Limb::ForeL | Limb::HandR | Limb::HandL => {
                let a = &arms[matches!(l, Limb::ArmL | Limb::ForeL | Limb::HandL) as usize];
                *t = match l {
                    Limb::ArmR | Limb::ArmL => a.0,
                    Limb::ForeR | Limb::ForeL => a.1,
                    _ => a.2,
                };
                continue;
            }
            Limb::Head => Quat::from_euler(EulerRot::YXZ, -square - twist, look.pitch * 0.7 + 0.1, 0.0),
            Limb::Halo => {
                t.translation.y += (time.elapsed_secs() * 1.7).sin() * 0.015;
                Quat::from_rotation_x(1.05) * Quat::from_rotation_y(time.elapsed_secs() * 0.4)
            }
            Limb::LegL => Quat::from_euler(EulerRot::XYZ, s * 0.75 * dirz + air * 0.5, 0.0, vel.x * -0.03),
            Limb::LegR => Quat::from_euler(EulerRot::XYZ, -s * 0.75 * dirz - air * 0.2, 0.0, vel.x * -0.03),
            Limb::ShinL => Quat::from_rotation_x(-(phase.cos() * w).max(0.0) * 1.1 - 0.12 - air * 0.8),
            Limb::ShinR => Quat::from_rotation_x((phase.cos() * w).min(0.0) * 1.1 - 0.12 - air * 0.5),
            Limb::WingL | Limb::WingR => {
                let side = if *l == Limb::WingL { -1.0 } else { 1.0 };
                let open = 0.35 + air * 0.9 + w * 0.12 + beat * 1.3 + (time.elapsed_secs() * 1.3).sin() * 0.03;
                // il busto si gira, le ali restano simmetriche dietro
                Quat::from_rotation_y(-square - twist)
                    * Quat::from_euler(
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
