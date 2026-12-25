//! L'angelo della compagnia di pulizie: modello a cubetti e movimento procedurale.
use super::{Look, Mats, Style, View, mesh};
use crate::sim::World as Sim;
use crate::sim::voxel::{Grid, mat};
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

fn gun() -> Grid {
    Grid::build(vec3(-0.12, -0.2, -0.75), vec3(0.12, 0.17, 0.33), 0.03, |p, _| {
        let r = vec2(p.x, p.y - 0.02).length();
        if p.z < -0.62 && vec2(p.x.abs(), (p.y - 0.02).abs()).max_element() < 0.085 {
            return if vec2(p.x.abs(), (p.y - 0.02).abs()).max_element() < 0.045 {
                if p.z < -0.66 { 0 } else { mat::VISOR }
            } else {
                mat::STEEL
            };
        }
        if p.z < -0.2 && r < 0.055 {
            return if (p.z * 11.0).rem_euclid(1.0) < 0.3 { mat::STRIPE } else { mat::STEEL };
        }
        if boxed(p, vec3(0.0, 0.0, 0.0), vec3(0.075, 0.09, 0.24)) {
            return if p.y > 0.05 { mat::ARMOR } else { mat::SUIT };
        }
        // serbatoio d'ottone sopra
        if vec2(p.x, p.y - 0.10).length() < 0.065 && p.z.abs() < 0.17 {
            return if p.z.abs() > 0.13 { mat::STEEL } else { mat::STRIPE };
        }
        if boxed(p, vec3(0.0, -0.13, 0.12), vec3(0.035, 0.07, 0.045))
            || boxed(p, vec3(0.0, -0.09, -0.24), vec3(0.03, 0.05, 0.03))
        {
            return mat::LEATHER;
        }
        if boxed(p, vec3(0.0, -0.02, 0.27), vec3(0.045, 0.075, 0.05)) {
            return mat::LEATHER;
        }
        0
    })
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
                if p.z.abs() > 0.02 || u.abs() > 0.40 || p.y < top - len + u.abs() * 0.16 {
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
    (Limb::WingL, vec3(-0.08, 0.42, 0.30)),
    (Limb::WingR, vec3(0.08, 0.42, 0.30)),
];

/// Pezzo del corpo o dell'arma, da ridisegnare se cambia lo stile.
#[derive(Component)]
pub struct Piece(Grid);

fn attach(cmd: &mut Commands, e: Entity, g: Grid, meshes: &mut Assets<Mesh>, mats: &Mats, style: Style, shadow: bool) {
    let Some(m) = mesh::build(&g, style) else { return };
    let c = cmd.spawn((Piece(g), Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), ChildOf(e))).id();
    if !shadow {
        cmd.entity(c).insert(NotShadowCaster);
    }
}

pub fn restyle(style: Res<Style>, mut meshes: ResMut<Assets<Mesh>>, mut pieces: Query<(&Piece, &mut Mesh3d)>) {
    if style.is_changed() {
        for (p, mut m) in &mut pieces {
            if let Some(new) = mesh::build(&p.0, *style) {
                m.0 = meshes.add(new);
            }
        }
    }
}

pub fn spawn(cmd: &mut Commands, player: usize, meshes: &mut Assets<Mesh>, mats: &Mats, style: Style) {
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
        attach(cmd, e, limb(l), meshes, mats, style, true);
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
            attach(cmd, g, gun(), meshes, mats, style, true);
        }
    }
}

pub fn spawn_view_gun(cmd: &mut Commands, cam: Entity, meshes: &mut Assets<Mesh>, mats: &Mats, style: Style) {
    let e = cmd
        .spawn((
            ViewGun,
            Transform::from_xyz(0.19, -0.21, -0.62).with_scale(Vec3::splat(0.6)),
            Visibility::Hidden,
            ChildOf(cam),
        ))
        .id();
    attach(cmd, e, gun(), meshes, mats, style, false);
}

pub fn animate(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    mut roots: Query<(&Angel, &mut Transform, &mut Visibility), Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Transform)>,
    mut guns: Query<(&mut Transform, &mut Visibility), (With<ViewGun>, Without<Limb>, Without<Angel>)>,
    mut phase: Local<f32>,
) {
    let sim: &Sim = &view.sim;
    let first = look.aim_t > 0.72;
    for (a, mut t, mut v) in &mut roots {
        let Some(p) = sim.players.get(a.0) else { continue };
        t.translation = p.prev.lerp(p.pos, view.alpha);
        t.rotation = Quat::from_rotation_y(look.yaw);
        *v = if first { Visibility::Hidden } else { Visibility::Inherited };
    }
    // Finché c'è un solo giocatore gli arti seguono quello.
    let Some(p) = sim.players.first() else { return };
    let vel = Quat::from_rotation_y(-look.yaw) * vec3(p.vel.x, 0.0, p.vel.z);
    let sp = vel.length();
    *phase += time.delta_secs() * (2.0 + sp * 1.7);
    let w = (sp / 5.0).min(1.3);
    let s = phase.sin() * w;
    let dirz = if vel.z > 0.5 { -1.0 } else { 1.0 };
    let kick = (1.0 - p.since_shot * 7.0).max(0.0) * if p.slug { 2.2 } else { 1.0 };
    let air = !p.grounded as u8 as f32;
    for (l, mut t) in &mut limbs {
        let base = LIMBS.iter().find(|x| x.0 == *l).unwrap().1;
        t.translation = base;
        t.rotation = match l {
            Limb::Body => {
                t.translation.y += (phase.cos() * w).abs() * 0.04;
                Quat::from_euler(EulerRot::YXZ, -0.12, -0.08 - 0.10 * w * dirz + kick * 0.06, -vel.x * 0.02)
            }
            Limb::Head => Quat::from_euler(EulerRot::YXZ, 0.12, look.pitch * 0.7 + 0.1, 0.0),
            Limb::Halo => {
                t.translation.y += (time.elapsed_secs() * 1.7).sin() * 0.015;
                Quat::from_rotation_x(1.05) * Quat::from_rotation_y(time.elapsed_secs() * 0.4)
            }
            Limb::ArmR => {
                t.translation.z += kick * 0.05;
                Quat::from_euler(EulerRot::YXZ, 0.10, 1.57 + look.pitch + kick * 0.12, 0.0)
            }
            Limb::ArmL => Quat::from_euler(EulerRot::YXZ, -0.62, 1.38 + look.pitch, 0.0),
            Limb::LegL => Quat::from_euler(EulerRot::XYZ, s * 0.75 * dirz + air * 0.5, 0.0, vel.x * -0.03),
            Limb::LegR => Quat::from_euler(EulerRot::XYZ, -s * 0.75 * dirz - air * 0.2, 0.0, vel.x * -0.03),
            Limb::ShinL => Quat::from_rotation_x(-(phase.cos() * w).max(0.0) * 1.1 - 0.12 - air * 0.8),
            Limb::ShinR => Quat::from_rotation_x((phase.cos() * w).min(0.0) * 1.1 - 0.12 - air * 0.5),
            Limb::WingL | Limb::WingR => {
                let side = if *l == Limb::WingL { -1.0 } else { 1.0 };
                let open = 0.35 + air * 0.9 + w * 0.12 + (time.elapsed_secs() * 1.3).sin() * 0.03;
                Quat::from_euler(EulerRot::YXZ, side * (0.95 - open * 0.6), 0.10, side * (open * 0.55 - 0.42))
            }
        };
    }
    for (mut t, mut v) in &mut guns {
        *v = if first { Visibility::Inherited } else { Visibility::Hidden };
        let bob = vec3((*phase * 0.5).sin() * 0.006, phase.sin().abs() * -0.006, 0.0) * w;
        t.translation = vec3(0.19, -0.21, -0.62 + kick * 0.06) + bob;
        t.rotation = Quat::from_euler(EulerRot::YXZ, 0.03, 0.02 + kick * 0.06, 0.0);
    }
}
