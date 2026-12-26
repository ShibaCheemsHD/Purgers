//! Movimento dell'angelo: gambe, busto, ali, e le braccia che vanno a prendere le impugnature dell'arma. Le forme sono in `suit.rs`.
use super::lighten::lighten;
use super::tools::{self, Held};
use super::{Look, Mats, View, mesh, suit};
use crate::sim::arms::{REFILL, RELOAD};
use crate::sim::voxel::Grid;
use crate::sim::{Arm, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Component)]
pub struct Angel(usize);
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Limb {
    Body,
    /// Il grande occhio sospeso al posto della testa.
    Head,
    /// L'occhio sulla schiena: si muove da solo.
    Eye,
    Halo,
    /// Le due ruote che girano attorno all'aureola, una dentro l'altra.
    Wheel,
    Rim,
    /// Il fuoco che esce dal colletto vuoto e regge l'occhio.
    Flame,
    /// Il telo dietro, sotto il cinturone.
    Tail,
    /// Il grembiule da maniscalco: un telo davanti a ogni gamba.
    ApronL,
    ApronR,
    FlapL,
    FlapR,
    /// Il turibolo appeso alla cintura.
    Censer,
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
    FootL,
    FootR,
    WingL,
    WingR,
    /// La parte dell'ala oltre il polso: ripiegata pende lungo la schiena.
    TipL,
    TipR,
    /// Le ali piccole: due in alto accanto alle ruote, due in basso accanto alle gambe.
    CrestL,
    CrestR,
    HemL,
    HemR,
}
/// Ciò che l'angelo tiene in mano.
#[derive(Component)]
pub struct Grip;
/// Arma vista in prima persona.
#[derive(Component)]
pub struct ViewGun;

/// Dalla spalla al gomito e dal gomito al polso.
const ARM: (f32, f32) = (0.29, 0.27);
/// Dove passa l'impugnatura dentro la mano chiusa.
const PALM: Vec3 = vec3(0.0, -0.108, 0.0);
/// Dall'anca al ginocchio e dal ginocchio alla caviglia.
const LEG: (f32, f32) = (0.390, 0.345);
/// Altezza della caviglia quando la suola tocca terra.
const ANKLE: f32 = 0.125;
/// Due ossa lunghe `len` che vanno da `from` a `to`, piegate verso `out`. `back` = da che parte guarda la piega: 1 il
/// gomito (z in avanti nel modello), -1 il ginocchio.
fn reach(from: Vec3, to: Vec3, out: Vec3, len: (f32, f32), back: f32) -> (Transform, Transform) {
    let (a, b) = len;
    let far = to - from;
    let l = far.length().clamp(0.08, a + b - 0.004);
    let dir = far.normalize_or(Vec3::NEG_Y);
    let side = (out - dir * out.dot(dir)).normalize_or(Vec3::Z);
    let x = (a * a - b * b + l * l) / (2.0 * l);
    let mid = from + dir * x + side * (a * a - x * x).max(0.0).sqrt();
    let bone = |p: Vec3, q: Vec3| {
        let y = (p - q).normalize_or(Vec3::Y);
        let z = (side - y * side.dot(y)).normalize_or(Vec3::Z) * back;
        Transform::from_translation(p).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
    };
    (bone(from, mid), bone(mid, from + dir * l))
}

/// Dov'è un piede nel passo: `u` 0..1 nel ciclo, `duty` quanta parte del ciclo sta a terra, `reach` quanto terreno copre.
/// Restituisce avanzamento (positivo in avanti), alzata, inclinazione (positiva: punta in su).
fn step(u: f32, duty: f32, reach: f32, lift: f32) -> (f32, f32, f32) {
    let u = u.rem_euclid(1.0);
    if u < duty {
        return (reach * (0.5 - u / duty), 0.0, 0.0);
    }
    let v = (u - duty) / (1.0 - duty);
    let e = v * v * (3.0 - 2.0 * v);
    let up = (v * std::f32::consts::PI).sin();
    (reach * (e - 0.5), up * lift * (1.35 - 0.7 * v), up * (0.55 * v - 0.75 * (1.0 - v)))
}

/// Il centro dell'occhio, dell'aureola e delle ruote, rispetto al petto.
const HUB: Vec3 = vec3(0.0, 0.86, 0.01);
/// Uno sguardo a scatti: resta fermo, poi si punta altrove. Da -1 a 1 in orizzontale e in verticale.
fn glance(t: f32) -> Vec2 {
    let look_at = |n: f32| {
        let h = |k: f32| ((n * 12.9898 + k).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0;
        vec2(h(1.0), h(2.0))
    };
    look_at(t.floor()).lerp(look_at(t.floor() + 1.0), ((t.fract() - 0.88) / 0.12).clamp(0.0, 1.0))
}

const LEFT: Vec3 = vec3(-1.0, 1.0, 1.0);
pub const LIMBS: [(Limb, Vec3); 33] = [
    (Limb::Body, vec3(0.0, 1.02, 0.0)),
    (Limb::Head, HUB),
    (Limb::Eye, vec3(suit::SOCKET.x, suit::SOCKET.y, suit::SOCKET.z - 0.030)),
    (Limb::Halo, HUB),
    (Limb::Wheel, HUB),
    (Limb::Rim, HUB),
    (Limb::Flame, vec3(0.0, 0.47, 0.0)),
    (Limb::Tail, vec3(0.0, -0.10, 0.235)),
    (Limb::ApronL, suit::APRON),
    (Limb::ApronR, suit::APRON),
    (Limb::FlapL, vec3(0.0, -suit::FOLD, 0.0)),
    (Limb::FlapR, vec3(0.0, -suit::FOLD, 0.0)),
    (Limb::Censer, suit::CENSER),
    (Limb::ArmL, vec3(-0.415, 0.43, 0.0)),
    (Limb::ArmR, vec3(0.415, 0.43, 0.0)),
    (Limb::ForeL, Vec3::ZERO),
    (Limb::ForeR, Vec3::ZERO),
    (Limb::HandL, Vec3::ZERO),
    (Limb::HandR, Vec3::ZERO),
    (Limb::LegL, vec3(-0.175, 0.86, 0.0)),
    (Limb::LegR, vec3(0.175, 0.86, 0.0)),
    (Limb::ShinL, Vec3::ZERO),
    (Limb::ShinR, Vec3::ZERO),
    (Limb::FootL, Vec3::ZERO),
    (Limb::FootR, Vec3::ZERO),
    (Limb::WingL, suit::WING),
    (Limb::WingR, suit::WING),
    (Limb::TipL, vec3(suit::WRIST.x, suit::WRIST.y, 0.0)),
    (Limb::TipR, vec3(suit::WRIST.x, suit::WRIST.y, 0.0)),
    (Limb::CrestL, suit::CREST),
    (Limb::CrestR, suit::CREST),
    (Limb::HemL, suit::HEM),
    (Limb::HemR, suit::HEM),
];
/// Dove sta un pezzo a riposo rispetto a quello che lo regge; per le ali di sinistra è lo specchio della destra.
fn seat(l: Limb) -> Vec3 {
    let at = LIMBS.iter().find(|x| x.0 == l).unwrap().1;
    if matches!(l, Limb::WingL | Limb::TipL | Limb::CrestL | Limb::HemL | Limb::ApronL) { at * LEFT } else { at }
}

/// Ciò che il corpo si ricorda da un fotogramma all'altro.
#[derive(Default)]
pub struct Gait {
    phase: f32,
    air: f32,
    /// Velocità addolcita, nello spazio dell'angelo.
    vel: Vec3,
    /// Il telo: angolo in avanti e di lato, e quanto in fretta cambiano.
    cloth: Vec2,
    whip: Vec2,
    /// Grembiule: per ogni gamba la falda di sopra e quella di sotto, angolo in avanti e velocità.
    apron: [[Vec2; 2]; 2],
    /// Il turibolo: angolo e velocità.
    swing: Vec2,
    rush: Vec2,
    yaw: f32,
}

fn attach(cmd: &mut Commands, e: Entity, g: Grid, meshes: &mut Assets<Mesh>, mats: &Mats, shadow: bool) {
    let Some(m) = mesh::build(&g, false) else { return };
    let m = lighten(m, suit::SLACK);
    let c = cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), ChildOf(e))).id();
    if !shadow {
        cmd.entity(c).insert(NotShadowCaster);
    }
}

pub fn spawn(cmd: &mut Commands, player: usize, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let root = cmd.spawn((Angel(player), Transform::default(), Visibility::default())).id();
    let mut at = std::collections::HashMap::new();
    // i pezzi si scolpiscono tutti insieme, uno per processore
    let mut made: Vec<Option<Mesh>> = std::thread::scope(|s| {
        let jobs = LIMBS.map(|(l, _)| s.spawn(move || Some(lighten(mesh::build(&suit::limb(l), false)?, suit::SLACK))));
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    for (l, _) in LIMBS {
        let parent = match l {
            Limb::Body | Limb::LegL | Limb::LegR | Limb::ShinL | Limb::ShinR | Limb::FootL | Limb::FootR => root,
            Limb::FlapL => at[&(Limb::ApronL as u8)],
            Limb::FlapR => at[&(Limb::ApronR as u8)],
            Limb::TipL => at[&(Limb::WingL as u8)],
            Limb::TipR => at[&(Limb::WingR as u8)],
            _ => at[&(Limb::Body as u8)],
        };
        let e = cmd.spawn((l, Transform::from_translation(seat(l)), Visibility::default(), ChildOf(parent))).id();
        if let Some(m) = made.remove(0) {
            cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), ChildOf(e)));
        }
        at.insert(l as u8, e);
    }
    let g = cmd.spawn((Grip, Transform::default(), Visibility::default(), ChildOf(root))).id();
    for arm in Arm::KIT {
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
    for arm in [Arm::Boiler, Arm::Punch] {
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
    mut gait: Local<Gait>,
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
    let dt = time.delta_secs().min(0.05);
    let ease = |k: f32| 1.0 - (-k * dt).exp();
    let pace = 2.0 + sp * 2.1;
    gait.phase = (gait.phase + dt * pace) % std::f32::consts::TAU;
    let phase = gait.phase;
    let w = (sp / 5.0).min(1.3);
    let k = &p.kit;
    let blade = look.arm == Arm::Scraper;
    let kick = match look.arm {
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
        *v = if h.0 == look.arm { Visibility::Inherited } else { Visibility::Hidden };
    }
    // in aria e a terra si passa in un attimo, non di scatto: basta uno spigolo per perdere il terreno un istante
    let up = if p.air > 0.09 { 1.0 } else { 0.0 };
    gait.air += (up - gait.air) * ease(12.0);
    let k_vel = ease(10.0);
    gait.vel = gait.vel.lerp(vel, k_vel);
    let (air, slow) = (gait.air, gait.vel);
    // il busto si gira di fianco per portare avanti la mano che regge la canna
    let square = if blade {
        -0.12
    } else if look.arm == Arm::Punch {
        -0.22
    } else {
        -0.38
    };
    // le gambe: il piede a terra scorre indietro quanto il corpo avanza, così non pattina
    let go = (sp / 1.2).min(1.0) * (1.0 - air);
    let duty = 0.62 - 0.24 * w.min(1.0);
    let stride = (sp * duty * std::f32::consts::TAU / pace).min(0.86);
    let way = slow.normalize_or(Vec3::NEG_Z);
    let breath = (time.elapsed_secs() * 1.6).sin();
    let bounce = (phase * 2.0 + 0.6).sin() * 0.022 * go * w;
    let dip = 0.030 + go * (0.012 + stride * stride * 0.13) + beat * 0.03;
    let sway = phase.cos() * go;
    let mut behind = 0.0f32;
    let legs = [1.0f32, -1.0].map(|side| {
        let (ahead, lift, tilt) =
            step(phase / std::f32::consts::TAU + if side > 0.0 { 0.0 } else { 0.5 }, duty, stride, 0.09 + 0.15 * w);
        let still = vec3(0.225 * side, 0.0, -0.11 * side + 0.02);
        let walk = way * ahead * vec3(0.75, 0.0, 1.0) + vec3(0.150 * side, lift, 0.02);
        let fly = if side > 0.0 { vec3(0.19, 0.28, -0.14) } else { vec3(-0.20, 0.11, 0.24) };
        let at = still.lerp(walk, go).lerp(fly, air) + Vec3::Y * ANKLE;
        behind = behind.max(at.z);
        let hip = vec3(0.175 * side, 0.86 - dip + bounce, 0.0);
        let (thigh, shin) = reach(hip, at, vec3(0.16 * side, 0.0, -1.0), LEG, -1.0);
        let ankle = shin.transform_point(Vec3::NEG_Y * LEG.1);
        let back = (-way.z).signum();
        let foot = Quat::from_euler(
            EulerRot::YXZ,
            -0.24 * side * (1.0 - go) - 0.06 * side,
            tilt * go * back - 0.55 * air,
            0.0,
        );
        (thigh, shin, Transform::from_translation(ankle).with_rotation(foot))
    });
    let chest = Transform::from_xyz(sway * 0.022, 1.02 - dip + bounce, 0.0).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        twist + square + phase.sin() * 0.05 * go,
        -0.07 - 0.018 * -slow.z.clamp(-6.0, 6.0) + kick * 0.05 - beat * 0.25 + breath * 0.010 * (1.0 - go),
        -slow.x * 0.022 - sway * 0.03,
    ));
    let to_chest = chest.to_matrix().inverse();
    // l'arma, nello spazio dell'angelo
    let gun = if blade {
        let r = chest.rotation * Quat::from_euler(EulerRot::YXZ, turn, lift, 0.0);
        let at = chest.transform_point(vec3(0.24, 0.42, back * 0.5)) + r * vec3(-0.02, -0.46, -0.06);
        Transform::from_translation(at).with_rotation(r * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
    } else {
        let r = Quat::from_euler(EulerRot::YXZ, -load * 0.35, look.pitch + kick * 0.10 + load * 0.45, 0.0);
        let off = if look.arm == Arm::Punch { vec3(-0.04, -0.02, -0.48) } else { vec3(0.04, -0.11, -0.34) };
        let off = off + vec3(0.0, 0.0, kick.min(1.6) * 0.04);
        Transform::from_translation(vec3(0.16, 1.39 - dip * 0.6 + bounce * 0.7, 0.0) + r * off).with_rotation(r)
    };
    for mut t in &mut grip {
        *t = gun;
    }
    let held = tools::grips(look.arm);
    let arms = [0, 1].map(|k| {
        let mut g = held[k];
        let from = seat(if k == 0 { Limb::ArmR } else { Limb::ArmL });
        if blade && k == 1 {
            // la seconda mano scorre sul manico fin dove arriva comoda
            let p = gun.compute_affine().inverse().transform_point3(chest.transform_point(from));
            g.translation.z = p.z.clamp(0.16, 0.44);
        }
        let rot = chest.rotation.inverse() * gun.rotation * g.rotation;
        let at = to_chest.transform_point3(gun.transform_point(g.translation)) - rot * PALM;
        let out = if k == 0 { vec3(0.55, -1.0, 0.35) } else { vec3(-0.60, -1.0, 0.15) };
        let (upper, fore) = reach(from, at, out, ARM, 1.0);
        let wrist = fore.transform_point(Vec3::NEG_Y * ARM.1);
        (upper, fore, Transform::from_translation(wrist).with_rotation(rot))
    });
    // il telo: una molla tirata indietro dalla corsa, spinta dalle gambe, strattonata quando ci si gira
    let spin = (look.yaw - gait.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    gait.yaw = look.yaw;
    let drag = (-slow.z).clamp(-2.0, 7.0) * 0.075 + air * (0.35 - p.vel.y * 0.10).clamp(-0.1, 0.9);
    let flap = (time.elapsed_secs() * 9.0).sin() * 0.035 * (w + air);
    let rest = vec2(-(drag + flap).max(behind * 0.95 - 0.10).clamp(-0.02, 1.25), -slow.x * 0.05 + sway * 0.07);
    let pull = (rest - gait.cloth) * 130.0 - gait.whip * 13.0;
    gait.whip += pull * dt + vec2(0.0, spin.clamp(-0.3, 0.3) * 9.0);
    let whip = gait.whip;
    gait.cloth = (gait.cloth + whip * dt).clamp(vec2(-1.4, -0.6), vec2(0.04, 0.6));
    // il grembiule: ogni telo sta appoggiato alla sua coscia, che lo spinge avanti; quando la gamba torna, ricade in ritardo
    for (k, flaps) in gait.apron.iter_mut().enumerate() {
        let (hip, knee) = (legs[k].0.translation, legs[k].1.translation);
        let mut hinge = suit::APRON;
        // la falda di sopra scavalca metà coscia, quella di sotto il ginocchio
        for (n, over) in [[(0.35, 0.175), (0.50, 0.175)], [(0.75, 0.165), (1.0, 0.145)]].into_iter().enumerate() {
            let push = over.map(|(f, thick)| {
                let p = to_chest.transform_point3(hip.lerp(knee, f));
                let (ahead, down) = (hinge.z - p.z, hinge.y - p.y);
                ahead.atan2(down) + (thick / ahead.hypot(down)).min(1.0).asin()
            });
            let push = push[0].max(push[1]).clamp(0.03, 1.6);
            let a = &mut flaps[n];
            a.y += ((push - a.x) * 90.0 - a.y * 11.0) * dt;
            a.x += a.y * dt;
            if a.x < push {
                *a = vec2(push, a.y.max(0.0));
            }
            hinge -= vec3(0.0, a.x.cos(), a.x.sin()) * suit::FOLD;
        }
    }
    let apron = gait.apron;
    // il turibolo: un pendolo, tirato indietro dalla corsa e scosso da passi, virate e colpi d'ala
    let hang = vec2(-(-slow.z).clamp(-3.0, 7.0) * 0.045 - air * 0.15, 0.06 - slow.x * 0.05);
    let pull = (hang - gait.swing) * 60.0 - gait.rush * 2.4
        + vec2((phase * 2.0).sin() * 5.0 * go * w - beat * 22.0, phase.sin() * 6.0 * go * w);
    gait.rush += pull * dt + vec2(kick * dt * 3.0, spin.clamp(-0.3, 0.3) * 5.0);
    let rush = gait.rush;
    gait.swing = (gait.swing + rush * dt).clamp(vec2(-1.2, 0.02), vec2(0.7, 0.9));
    let swing = gait.swing;
    // le ali: chiuse lungo la schiena, aperte in aria e nel colpo d'ala
    let spread = (air * 0.62 + beat + w * 0.05 + breath * 0.012).clamp(0.0, 1.0);
    let clap = (beat * 9.0).sin() * 0.55 * beat;
    let now = time.elapsed_secs();
    let ring = Quat::from_euler(EulerRot::YXZ, -square - twist, 1.25, 0.0) * Quat::from_rotation_y(now * 0.4);
    let float = Vec3::Y * (now * 1.7).sin() * 0.015;
    for (l, mut t) in &mut limbs {
        t.translation = seat(*l);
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
            Limb::Head => {
                // guarda dove guarda chi gioca, con piccoli scatti; ogni colpo lo fa sobbalzare
                t.translation += float + Vec3::Z * kick.min(1.6) * 0.03;
                let g = glance(now * 0.7 + 40.0) * 0.22;
                Quat::from_euler(EulerRot::YXZ, g.x - square - twist, look.pitch * 0.85 + 0.05 + g.y, 0.0)
            }
            Limb::Halo => {
                t.translation += float;
                // staccata dalla testa la disegna `miracle.rs`, attorno al mirino
                t.scale = if p.halo.open.is_some() { Vec3::ZERO } else { Vec3::ONE };
                ring
            }
            Limb::LegL | Limb::LegR | Limb::ShinL | Limb::ShinR | Limb::FootL | Limb::FootR => {
                let a = &legs[matches!(l, Limb::LegL | Limb::ShinL | Limb::FootL) as usize];
                *t = match l {
                    Limb::LegL | Limb::LegR => a.0,
                    Limb::ShinL | Limb::ShinR => a.1,
                    _ => a.2,
                };
                continue;
            }
            Limb::Tail => Quat::from_euler(EulerRot::XYZ, gait.cloth.x, 0.0, gait.cloth.y),
            Limb::ApronL => Quat::from_rotation_x(apron[1][0].x),
            Limb::ApronR => Quat::from_rotation_x(apron[0][0].x),
            Limb::FlapL => Quat::from_rotation_x(apron[1][1].x - apron[1][0].x),
            Limb::FlapR => Quat::from_rotation_x(apron[0][1].x - apron[0][0].x),
            Limb::Censer => Quat::from_euler(EulerRot::ZXY, swing.y, swing.x, -square),
            Limb::WingL | Limb::WingR => {
                let side = if *l == Limb::WingL { -1.0 } else { 1.0 };
                // il busto si gira, le ali lo seguono solo in parte: da dietro restano pari
                Quat::from_rotation_y(-(square + twist) * 0.75)
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -side * (0.95 - spread * 0.88),
                        0.10,
                        side * (0.12 + spread * 0.26 - clap),
                    )
            }
            Limb::CrestL | Limb::CrestR => {
                let side = if *l == Limb::CrestL { -1.0 } else { 1.0 };
                Quat::from_rotation_y(-(square + twist) * 0.75)
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -side * 0.25,
                        -0.10 + breath * 0.02,
                        -side * (0.42 + spread * 0.35 + breath * 0.025 + clap * 0.5),
                    )
            }
            Limb::HemL | Limb::HemR => {
                let side = if *l == Limb::HemL { -1.0 } else { 1.0 };
                // punta in giù, e nella corsa si alza dietro col telo
                Quat::from_rotation_y(-(square + twist) * 0.75)
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -side * 0.30,
                        (0.02 + gait.cloth.x * 0.75).min(0.0) - spread * 0.15,
                        -side * (2.86 - spread * 0.65 - clap * 0.5),
                    )
            }
            Limb::Eye => {
                let g = glance(now * 0.9) * vec2(0.55, 0.26);
                Quat::from_euler(EulerRot::YXZ, g.x, g.y, 0.0)
            }
            // le ruote girano su assi diversi e a velocità diverse: non tornano mai nella stessa figura
            // Restano al loro posto anche quando l'aureola vola sul mirino.
            Limb::Wheel => {
                t.translation += float;
                ring * Quat::from_rotation_y(now * 0.35)
                    * Quat::from_rotation_z(0.78 + (now * 0.5).sin() * 0.20)
                    * Quat::from_rotation_y(now * -0.8 - beat * 1.5)
            }
            Limb::Rim => {
                t.translation += float;
                ring * Quat::from_rotation_y(now * -0.27 + 1.0)
                    * Quat::from_rotation_x(1.05 + (now * 0.37).sin() * 0.25)
                    * Quat::from_rotation_y(now * 0.5 + beat * 1.5)
            }
            Limb::Flame => {
                let lick = (now * 13.0).sin() * 0.06 + (now * 7.3).sin() * 0.07;
                t.scale = vec3(1.0 - lick * 0.4, 1.0 + lick + kick.min(1.6) * 0.10 + beat * 0.25, 1.0 - lick * 0.4);
                Quat::from_euler(EulerRot::XYZ, gait.cloth.x * -0.25, now * 1.9, 0.0)
            }
            Limb::TipL | Limb::TipR => {
                let side = if *l == Limb::TipL { -1.0 } else { 1.0 };
                Quat::from_rotation_z(-side * ((1.0 - spread) * 1.50 + clap * 0.6))
            }
        };
    }
    for (mut t, mut v) in &mut guns {
        *v = if first && p.hp > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        let bob = vec3(phase.sin() * 0.006, (phase * 2.0).sin() * -0.005, 0.0) * w;
        t.translation = vec3(0.21, -0.27, -0.66 + kick * 0.05) + bob;
        t.translation.y -= load * 0.10;
        t.rotation = Quat::from_euler(EulerRot::YXZ, 0.03, 0.02 + kick * 0.05 + load * 0.5, load * 0.3);
    }
}
