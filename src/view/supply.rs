//! Le luci dei rifornimenti: nella foschia una cassa piena si riconosce dalla spia accesa, e una vuota è spenta.
//! Un fascio dal cielo segna dove sta per cadere la stazione.
use super::View;
use super::skin::Beam;
use crate::sim::boon::State;
use crate::sim::places::Place;
use crate::sim::supply::FALL;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// Luci che si dividono le casse più vicine.
const LAMPS: usize = 4;
/// Oltre questa distanza la foschia le nasconde comunque.
const FAR: f32 = 55.0;

#[derive(Component)]
pub struct Lamp;
#[derive(Component)]
pub struct Aim;
/// La luce di ciò che offre un luogo unico, finché c'è.
#[derive(Component)]
pub struct Glow;

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut beams: ResMut<Assets<Beam>>) {
    for _ in 0..LAMPS {
        cmd.spawn((Lamp, PointLight { intensity: 0.0, range: 1.0, ..default() }, Transform::default()));
    }
    cmd.spawn((Glow, PointLight { intensity: 0.0, range: 1.0, ..default() }, Transform::default()));
    cmd.spawn((
        Aim,
        Mesh3d(meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(40).without_caps())),
        MeshMaterial3d(beams.add(Beam { color: vec4(1.0, 0.55, 0.20, 0.0) * 0.38 })),
        NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub fn update(
    view: Res<View>,
    mut lamps: Query<(&mut Transform, &mut PointLight), With<Lamp>>,
    glow: Single<(&mut Transform, &mut PointLight), (With<Glow>, Without<Lamp>, Without<Aim>)>,
    aim: Single<(&mut Transform, &mut Visibility), (With<Aim>, Without<Lamp>)>,
) {
    let sim = &view.sim;
    let me = sim.players[0].pos;
    let far = |b: &crate::sim::supply::Crate| b.at.distance(me);
    let mut near: Vec<_> = sim.boxes.iter().filter(|b| !b.open && far(b) < FAR).collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let mut near = near.into_iter();
    for (mut t, mut l) in &mut lamps {
        let Some(b) = near.next() else {
            l.intensity = 0.0;
            continue;
        };
        // davanti al vano della stazione, appena sopra il coperchio della cassa
        let (off, power, range) =
            if b.station { (vec3(0.0, 1.7, 1.25), 150_000.0, 9.0) } else { (vec3(0.0, 1.05, 0.5), 110_000.0, 7.0) };
        t.translation = b.at + Quat::from_rotation_y(b.yaw) * off;
        // la spia pulsa piano, ognuna per conto suo
        let beat = 0.85 + 0.15 * (sim.time * 2.6 + b.at.x).sin();
        (l.color, l.intensity, l.range) = (Color::srgb(1.0, 0.62, 0.28), power * beat, range);
    }
    let (mut t, mut l) = glow.into_inner();
    l.intensity = 0.0;
    let all = sim.shift.iter().flat_map(|s| &s.boons).filter(|b| b.state != State::Spent && b.at.distance(me) < FAR);
    if let Some(b) = all.min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me))) {
        let (up, power, range) = match (b.place, b.state) {
            // le pietre cantano: tutto il cerchio si accende
            (Place::Henge, State::Busy(_)) => (3.2, 900_000.0, 16.0),
            (Place::Graves, State::Ripe(_)) => (2.0, 260_000.0, 8.0),
            (Place::Hollow, _) => (1.7, 240_000.0, 8.0),
            (Place::Mill, _) => (1.9, 50_000.0, 4.0),
            _ => (1.8, 120_000.0, 7.0),
        };
        t.translation = b.at + Vec3::Y * up;
        (l.color, l.range) = (Color::srgb(1.0, 0.74, 0.34), range);
        l.intensity = power * (0.85 + 0.15 * (sim.time * 3.1).sin());
    }
    let (mut t, mut v) = aim.into_inner();
    *v = Visibility::Hidden;
    if let Some((at, left)) = sim.station.coming {
        let k = 1.0 - left / FALL;
        // si stringe man mano che arriva
        let wide = 1.9 - 1.1 * k;
        *t = Transform::from_translation(at + Vec3::Y * 20.0).with_scale(vec3(wide, 40.0, wide));
        *v = Visibility::Inherited;
    }
}
