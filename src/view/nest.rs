//! Lo sporco steso attorno al nido, la luce malata delle sacche, e quella pulita che arriva dopo.
use super::skin::Beam;
use super::{Mats, View, mesh, style};
use crate::sim::nest::{CELL, Filth, Nest, TILE};
use crate::sim::soil::Soil;
use crate::sim::voxel::{hash3, mat};
use crate::sim::{NESTS, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// Punti lungo il lato di una casella, e riquadri rifatti al massimo in un fotogramma.
const FINE: usize = 3;
const BUDGET: usize = 10;

/// Luce e colonna di un nido, col suo numero.
#[derive(Component)]
pub struct Sick(usize, bool);
#[derive(Component)]
pub struct Column(usize);
#[derive(Component)]
pub struct Floor;

/// Ciò che è disegnato ora: per ogni nido, revisione e oggetto di ogni riquadro.
#[derive(Default)]
pub struct Drawn {
    /// Passo della simulazione: se torna indietro, il mondo è nuovo.
    tick: u64,
    tiles: Vec<Vec<(u32, Option<Entity>)>>,
    next: usize,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut beams: ResMut<Assets<Beam>>) {
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(40).without_caps());
    for k in 0..NESTS.len() {
        // la seconda sta sulla bocca dei nidi scavati, così l'ingresso si vede da fuori
        for mouth in [false, true] {
            let light = PointLight { intensity: 0.0, range: 30.0, ..default() };
            cmd.spawn((Sick(k, mouth), light, Transform::default()));
        }
        cmd.spawn((
            Column(k),
            Mesh3d(tube.clone()),
            MeshMaterial3d(beams.add(Beam { color: vec4(1.0, 0.80, 0.42, 0.0) * 0.32 })),
            NotShadowCaster,
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Il terreno disegnato segue quello della simulazione: cambia solo quando cambia il mondo.
pub fn floor(
    mut cmd: Commands,
    view: Res<View>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Floor>>,
    mut drawn: Local<Option<(bool, usize)>>,
) {
    let soil = &view.sim.soil;
    let now = Some((soil.flat(), soil.pits.len()));
    if *drawn == now {
        return;
    }
    *drawn = now;
    old.iter().for_each(|e| cmd.entity(e).despawn());
    let m = meshes.add(mesh::ground(300.0, soil));
    cmd.spawn((Floor, Mesh3d(m), MeshMaterial3d(mats.0.clone()), style::Bare));
}

/// Rumore liscio, 0..1.
fn noise(p: Vec2, s: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let h = |x: f32, y: f32| hash3(IVec3::new((i.x + x) as i32, (i.y + y) as i32, 0), s);
    h(0.0, 0.0).lerp(h(1.0, 0.0), f.x).lerp(h(0.0, 1.0).lerp(h(1.0, 1.0), f.x), f.y)
}

/// Un punto della superficie: dov'è, quanto è vena, quanto è incavato.
fn skin(n: &Filth, soil: &Soil, q: Vec2) -> (Vec3, f32, f32, f32) {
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
    let at = soil.on(n.at + vec3(q.x, 0.0, q.y)) + Vec3::Y * h.max(-0.05);
    (at, vein * 0.9, 0.30 + 0.35 * lump, h)
}

fn tile(n: &Filth, soil: &Soil, k: usize) -> Option<Mesh> {
    let step = CELL / FINE as f32;
    let from = vec2((k % n.tiles) as f32, (k / n.tiles) as f32) * TILE as f32 * CELL;
    mesh::sheet(TILE * FINE, [mat::FILTH, mat::VEIN], |x, z| skin(n, soil, from + vec2(x as f32, z as f32) * step))
}

/// Dove sta la luce malata di un nido, quanto arriva lontano e quanto è forte.
fn glow(n: &Nest) -> (Vec3, f32, f32) {
    if n.under() {
        // sotto la volta, vicino a tutto: ne basta molta meno
        (n.at + Vec3::Y * 2.3, 17.0, 1.1)
    } else {
        (n.at + Vec3::Y * (2.6 + n.reach * 0.5), 30.0, 4.0 * (n.reach / 6.6).powi(2))
    }
}

/// Ridisegna i riquadri di sporco cambiati, pochi per volta.
fn dirt(cmd: &mut Commands, sim: &Sim, mats: &Mats, meshes: &mut Assets<Mesh>, drawn: &mut Drawn) {
    let all: Vec<(usize, usize)> =
        sim.nests.iter().enumerate().flat_map(|(i, n)| (0..n.filth.revs.len()).map(move |k| (i, k))).collect();
    if all.is_empty() {
        return;
    }
    let first = drawn.tiles.is_empty();
    if first {
        drawn.tiles = sim.nests.iter().map(|n| vec![(0, None); n.filth.revs.len()]).collect();
        drawn.next = 0;
    }
    let mut left = if first { all.len() } else { BUDGET };
    for _ in 0..all.len() {
        let (i, k) = all[drawn.next % all.len()];
        let n = &sim.nests[i].filth;
        let old = drawn.tiles[i][k];
        if old.0 != n.revs[k] {
            if left == 0 {
                break;
            }
            left -= 1;
            let e = match (tile(n, &sim.soil, k), old.1) {
                (Some(m), Some(e)) => {
                    cmd.entity(e).insert(Mesh3d(meshes.add(m)));
                    Some(e)
                }
                (Some(m), None) => {
                    let skin = (Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()));
                    Some(cmd.spawn((skin, style::Bare, NotShadowCaster, Transform::default())).id())
                }
                (None, Some(e)) => {
                    cmd.entity(e).despawn();
                    None
                }
                (None, None) => None,
            };
            drawn.tiles[i][k] = (n.revs[k], e);
        }
        drawn.next = (drawn.next + 1) % all.len();
    }
}

#[allow(clippy::type_complexity)]
pub fn update(
    mut cmd: Commands,
    view: Res<View>,
    mats: Res<Mats>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Drawn>,
    mut lights: Query<(&Sick, &mut Transform, &mut PointLight), Without<Column>>,
    mut columns: Query<(&Column, &mut Transform, &mut Visibility)>,
) {
    let sim = &view.sim;
    let tick = sim.tick as u64;
    if tick < drawn.tick || sim.nests.len() != drawn.tiles.len() {
        for (_, e) in drawn.tiles.drain(..).flatten() {
            if let Some(e) = e {
                cmd.entity(e).despawn();
            }
        }
    }
    drawn.tick = tick;
    dirt(&mut cmd, sim, &mats, &mut meshes, &mut drawn);

    let t = time.elapsed_secs();
    for (s, mut at, mut light) in &mut lights {
        let Some(n) = sim.nests.get(s.0).filter(|n| !s.1 || n.under()) else {
            light.intensity = 0.0;
            continue;
        };
        let (mut p, mut far, mut power) = glow(n);
        if let Some(q) = sim.soil.pits.iter().find(|q| s.1 && q.at.with_y(n.at.y) == n.at) {
            (p, far, power) = (q.at + q.dir * (q.r + 3.2) + Vec3::Y * 0.4, 16.0, 0.8);
        }
        (at.translation, light.range) = (p, far);
        match n.pure {
            None => {
                // respira, e si spegne sacca dopo sacca
                let live = n.alive() as f32 / n.sacs.len() as f32;
                light.color = Color::srgb(1.0, 0.38, 0.40);
                let beat = 0.8 + 0.2 * (t * 2.1 + s.0 as f32).sin();
                light.intensity = (0.35 + 0.65 * live) * power * 1e6 * beat;
            }
            Some(p) => {
                let (rise, fade) = shine(p);
                light.color = Color::srgb(1.0, 0.84, 0.55);
                light.intensity = (1.5 + 3.5 * rise * fade) * 1e6 * if n.under() { 0.4 } else { 1.0 };
            }
        }
    }
    for (c, mut at, mut seen) in &mut columns {
        let up = sim.nests.get(c.0).and_then(|n| Some((n, shine(n.pure?)))).filter(|(_, s)| s.1 > 0.0);
        *seen = if up.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some((n, (rise, fade))) = up {
            let r = (0.4 + n.reach * 0.6 * rise) * fade.powf(0.6) + 0.02;
            *at = Transform::from_translation(n.at + Vec3::Y * 20.0).with_scale(vec3(r, 40.0, r));
        }
    }
}

/// La colonna di luce dopo la purificazione: quanto è salita e quanto ne resta.
fn shine(p: f32) -> (f32, f32) {
    ((p / 0.35).min(1.0), (1.0 - (p - 2.2) / 2.5).clamp(0.0, 1.0))
}
