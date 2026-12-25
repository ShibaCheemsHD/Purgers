//! Lo sporco steso attorno al nido, la luce malata delle sacche, e quella pulita che arriva dopo.
use super::skin::Beam;
use super::{Mats, View, mesh, style};
use crate::sim::nest::{CELL, Filth, TILE, TILES};
use crate::sim::voxel::{hash3, mat};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// Punti lungo il lato di una casella, e riquadri rifatti al massimo in un fotogramma.
const FINE: usize = 3;
const BUDGET: usize = 10;

#[derive(Component)]
pub struct Sick;
#[derive(Component)]
pub struct Column;

/// Ciò che è disegnato ora.
#[derive(Default)]
pub struct Drawn {
    /// Passo della simulazione: se torna indietro, il mondo è nuovo.
    tick: u64,
    tiles: Vec<(u32, Option<Entity>)>,
    next: usize,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut beams: ResMut<Assets<Beam>>) {
    cmd.spawn((Sick, PointLight { intensity: 0.0, range: 30.0, ..default() }, Transform::default()));
    cmd.spawn((
        Column,
        Mesh3d(meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(40).without_caps())),
        MeshMaterial3d(beams.add(Beam { color: vec4(1.0, 0.80, 0.42, 0.0) * 0.32 })),
        NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// Rumore liscio, 0..1.
fn noise(p: Vec2, s: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let h = |x: f32, y: f32| hash3(IVec3::new((i.x + x) as i32, (i.y + y) as i32, 0), s);
    h(0.0, 0.0).lerp(h(1.0, 0.0), f.x).lerp(h(0.0, 1.0).lerp(h(1.0, 1.0), f.x), f.y)
}

/// Un punto della superficie: dov'è, quanto è vena, quanto è incavato.
fn skin(n: &Filth, q: Vec2) -> (Vec3, f32, f32) {
    // le caselle sfumano tra loro
    let c = q / CELL - 0.5;
    let (i, f) = (c.floor(), c - c.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let g = |x: f32, y: f32| n.cell((i.x + x) as i32, (i.y + y) as i32);
    let v = g(0.0, 0.0).lerp(g(1.0, 0.0), f.x).lerp(g(0.0, 1.0).lerp(g(1.0, 1.0), f.x), f.y);
    // bolle e colate
    let lump = noise(q * 1.6, 3) * 0.6 + noise(q * 4.1, 4) * 0.4;
    let ridge = |p: Vec2, s: u32| 1.0 - (noise(p, s) - 0.5).abs() * 2.0;
    let bent = q + vec2(noise(q * 1.3, 7), noise(q * 1.3, 8)) * 0.9;
    let vein = ((ridge(bent * 0.75, 5) - 0.90) / 0.09).clamp(0.0, 1.0) * ((v - 0.35) * 3.0).clamp(0.0, 1.0);
    let h = v * (0.07 + 0.26 * lump) - 0.030 - vein * 0.025;
    let at = n.at + vec3(q.x, h.max(-0.05), q.y);
    (at, vein * 0.9, 0.30 + 0.35 * lump)
}

fn tile(n: &Filth, k: usize) -> Option<Mesh> {
    let step = CELL / FINE as f32;
    let from = vec2((k % TILES) as f32, (k / TILES) as f32) * TILE as f32 * CELL;
    mesh::sheet(TILE * FINE, [mat::FILTH, mat::VEIN], |x, z| skin(n, from + vec2(x as f32, z as f32) * step))
}

#[allow(clippy::type_complexity)]
pub fn update(
    mut cmd: Commands,
    view: Res<View>,
    mats: Res<Mats>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Drawn>,
    light: Single<(&mut Transform, &mut PointLight), (With<Sick>, Without<Column>)>,
    column: Single<(&mut Transform, &mut Visibility), With<Column>>,
) {
    let (mut lt, mut light) = light.into_inner();
    let (mut ct, mut cv) = column.into_inner();
    let tick = view.sim.tick as u64;
    if tick < drawn.tick || view.sim.nest.is_none() {
        for (_, e) in drawn.tiles.drain(..) {
            if let Some(e) = e {
                cmd.entity(e).despawn();
            }
        }
    }
    drawn.tick = tick;
    let Some(n) = &view.sim.nest else {
        light.intensity = 0.0;
        *cv = Visibility::Hidden;
        return;
    };
    let first = drawn.tiles.is_empty();
    drawn.tiles.resize(TILES * TILES, (0, None));
    let mut left = if first { TILES * TILES } else { BUDGET };
    for _ in 0..TILES * TILES {
        let k = drawn.next;
        drawn.next = (k + 1) % (TILES * TILES);
        if drawn.tiles[k].0 == n.filth.revs[k] {
            continue;
        }
        if left == 0 {
            drawn.next = k;
            break;
        }
        left -= 1;
        let old = drawn.tiles[k].1;
        let e = match (tile(&n.filth, k), old) {
            (Some(m), Some(e)) => {
                cmd.entity(e).insert(Mesh3d(meshes.add(m)));
                Some(e)
            }
            (Some(m), None) => Some(
                cmd.spawn((
                    Mesh3d(meshes.add(m)),
                    MeshMaterial3d(mats.0.clone()),
                    style::Bare,
                    NotShadowCaster,
                    Transform::default(),
                ))
                .id(),
            ),
            (None, Some(e)) => {
                cmd.entity(e).despawn();
                None
            }
            (None, None) => None,
        };
        drawn.tiles[k] = (n.filth.revs[k], e);
    }

    let t = time.elapsed_secs();
    lt.translation = n.at + Vec3::Y * 6.0;
    *cv = Visibility::Hidden;
    match n.pure {
        None => {
            // respira, e si spegne sacca dopo sacca
            let live = n.alive() as f32 / n.sacs.len() as f32;
            light.color = Color::srgb(1.0, 0.38, 0.40);
            light.intensity = (0.35 + 0.65 * live) * 4_000_000.0 * (0.8 + 0.2 * (t * 2.1).sin());
        }
        Some(p) => {
            let rise = (p / 0.35).min(1.0);
            let fade = (1.0 - (p - 2.2) / 2.5).clamp(0.0, 1.0);
            light.color = Color::srgb(1.0, 0.84, 0.55);
            light.intensity = 1_500_000.0 + 3_500_000.0 * rise * fade;
            if fade > 0.0 {
                *cv = Visibility::Inherited;
                let r = (0.4 + 4.0 * rise) * fade.powf(0.6) + 0.02;
                *ct = Transform::from_translation(n.at + Vec3::Y * 20.0).with_scale(vec3(r, 40.0, r));
            }
        }
    }
}
