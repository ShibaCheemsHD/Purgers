//! Il rotolo di sporco: quello che cresce sulla lama mentre si spinge, e quelli lanciati.
use super::{Look, Mats, View, mesh};
use crate::sim::model::add;
use crate::sim::plow::{BALE, BLADE_AT, girth};
use crate::sim::voxel::{Grid, mat};
use bevy::prelude::*;

/// Il primo è quello sulla lama, gli altri per i rotoli in corsa.
const ROLLS: usize = 5;

#[derive(Component)]
pub struct Roll(usize);

/// Un tappeto arrotolato: strati a spirale che si vedono di testa, creste sul fianco. Raggio e mezza larghezza 1.
fn shape(p: Vec3) -> (u8, f32) {
    let (r, a) = (p.y.hypot(p.z), p.z.atan2(p.y));
    let lump = 0.05 * (a * 5.0 + p.x * 4.0).sin() + 0.04 * (a * 3.0 - p.x * 9.0).sin();
    // lo strato di fuori finisce in un lembo
    let lip = (a / std::f32::consts::TAU + 0.5) * 0.14;
    let side = r - (0.80 + lump + lip);
    // i fianchi sono scavati lungo la spirale
    let coil = ((r / 0.17 - a / std::f32::consts::TAU).fract() - 0.5).abs() * 0.12;
    let end = p.x.abs() - (0.94 - coil + 0.05 * (a * 4.0).sin());
    let vein = (a * 2.0 + p.x * 3.0).sin() > 0.86;
    add((mat::AIR, 9.0), if vein { mat::VEIN } else { mat::FILTH }, side.max(end))
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mats: Res<Mats>) {
    let g = Grid::sculpt(Vec3::splat(-1.05), Vec3::splat(1.05), 0.05, shape);
    let Some(m) = mesh::build(&g, false) else { return };
    let m = meshes.add(m);
    for k in 0..ROLLS {
        cmd.spawn((
            Roll(k),
            Mesh3d(m.clone()),
            MeshMaterial3d(mats.0.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

pub fn update(view: Res<View>, look: Res<Look>, mut rolls: Query<(&Roll, &mut Transform, &mut Visibility)>) {
    let sim = &view.sim;
    let p = &sim.players[0];
    for (r, mut t, mut v) in &mut rolls {
        let found = if r.0 == 0 {
            p.kit.push.as_ref().filter(|k| k.load > 0.01).map(|k| {
                let turn = Quat::from_rotation_y(look.yaw);
                let at = p.prev.lerp(p.pos, view.alpha) + turn * Vec3::NEG_Z * (BLADE_AT + 0.18 + girth(k.load) * 0.8);
                (sim.soil.on(at), turn, k.load, k.spin, k.half() * 0.94)
            })
        } else {
            sim.rolls.get(r.0 - 1).map(|k| {
                let turn = Quat::from_rotation_y((-k.dir.x).atan2(-k.dir.z));
                (k.prev.lerp(k.at, view.alpha), turn, k.load, k.spin, BALE)
            })
        };
        let Some((at, turn, load, spin, wide)) = found else {
            *v = Visibility::Hidden;
            continue;
        };
        *v = Visibility::Inherited;
        let g = girth(load);
        *t = Transform::from_translation(at + Vec3::Y * g * 0.86)
            .with_rotation(turn * Quat::from_rotation_x(-spin))
            .with_scale(vec3(wide * (0.85 + 0.15 * load), g, g));
    }
}
