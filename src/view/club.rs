//! La sala da ballo accanto alla cupola: marmo nero, una pista di vetro acceso, la consolle fatta ad altare con l'angelo
//! che mette i dischi, le casse sotto le canne d'organo. Tutto si muove col brano che suona davvero (`gabber.rs`).
use super::duomo;
use super::gabber::Decks;
use super::scene::Scene;
use super::skin::{Beam, Plain, veil};
use super::smith::Smith;
use super::{Mats, ui};
use crate::sim::depot::{self, CLUB, DECKS, DOOR, FLOOR, GATE};
use crate::sim::voxel::mat;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const HIGH: f32 = 7.6;
/// Quante piastrelle per lato ha la pista.
const TILES: usize = 6;
/// Dove sta in piedi chi mette i dischi.
const DJ: Vec3 = Vec3::new(DECKS.x - 1.05, 0.30, DECKS.z);

#[derive(Component)]
pub enum Part {
    /// Un terzo delle piastrelle.
    Tiles(usize),
    /// Un cono che pompa.
    Cone(Vec3),
    /// Un piatto che gira.
    Plate,
    Dj,
    Ball,
    /// Il faro tondo su chi balla.
    Follow,
    /// Un faro: quale, e il suo fascio.
    Ray(usize),
    Shine(usize),
}
/// Cinabro, oro, bianco freddo: i colori del gioco, non un arcobaleno.
const HUES: [Vec3; 3] = [vec3(1.0, 0.10, 0.03), vec3(1.0, 0.62, 0.14), vec3(0.55, 0.78, 1.0)];

fn shell(s: &mut Smith) {
    let (c, h) = CLUB;
    // muri: marmo nero tra lesene d'oro; quello a levante ha la porta
    for (k, n) in [Vec3::NEG_X, Vec3::X, Vec3::NEG_Z, Vec3::Z].into_iter().enumerate() {
        s.within(duomo::wall(c - n * h, n), |s| {
            if k == 0 {
                duomo::arched(s, h, HIGH, GATE, 2.6, 0.01, mat::VERDE);
                duomo::voussoirs(s, vec2(0.0, 2.6), (GATE, GATE + 0.36), (-0.02, 0.12), 15, [mat::GILT, mat::VERDE]);
            } else {
                duomo::rect(s, -h, h, 0.0, HIGH, 0.0, mat::VERDE);
            }
            duomo::block(s, -h, h, HIGH - 0.5, HIGH, 0.35, 0.03, mat::GILT);
            for x in [-7.6f32, -3.8, 3.8, 7.6] {
                duomo::pilaster(s, x, 0.34, 0.0, HIGH - 0.5, 0.24, mat::MARBLE);
            }
            if k >= 2 {
                // nicchie con una fila di candele: la luce buona della stanza
                for x in [-1.0f32, 1.0] {
                    duomo::inlay(s, x * 1.9 - 1.3, x * 1.9 + 1.3, 1.0, 5.6, 0.08, mat::GILT, None);
                    duomo::star(s, vec3(x * 1.9, 3.3, 0.05), Vec3::Z, 0.95, mat::GILT);
                    s.bx(vec3(x * 1.9, 0.42, 0.3), vec3(1.2, 0.05, 0.28), 0.02, mat::MARBLE);
                    for j in 0..9 {
                        let at = vec3(x * 1.9 + (j as f32 - 4.0) * 0.25, 0.47, 0.3);
                        let tall = 0.14 + 0.12 * ((j * 7 + k) % 5) as f32 / 5.0;
                        s.rod(at, at + Vec3::Y * tall, 0.035, 8, mat::TAPE);
                        s.blade(&[(at + Vec3::Y * tall, 0.006), (at + Vec3::Y * (tall + 0.04), 0.018), (at + Vec3::Y * (tall + 0.11), 0.001)], Vec3::Z, 0.016, mat::HALO);
                    }
                }
            }
        });
    }
    // soffitto a travi
    s.bx(c + Vec3::Y * (HIGH + 0.05), vec3(h, 0.05, h), 0.0, mat::DARK);
    for k in -3..=3 {
        s.bx(c + vec3(k as f32 * 2.4, HIGH - 0.14, 0.0), vec3(0.12, 0.16, h), 0.01, mat::GILT);
        s.bx(c + vec3(0.0, HIGH - 0.10, k as f32 * 2.4), vec3(h, 0.12, 0.10), 0.01, mat::GILT);
    }
    // pavimento attorno alla pista, con l'orlo d'oro, e il passaggio
    let f = FLOOR;
    for (x, z, a, b) in [(-(h + f) * 0.5, 0.0, (h - f) * 0.5, h), ((h + f) * 0.5, 0.0, (h - f) * 0.5, h), (0.0, -(h + f) * 0.5, f, (h - f) * 0.5), (0.0, (h + f) * 0.5, f, (h - f) * 0.5)] {
        s.bx(c + vec3(x, -0.05, z), vec3(a, 0.05, b), 0.0, mat::MARBLE);
    }
    for x in [-1.0f32, 1.0] {
        s.bx(c + vec3(x * (f + 0.06), 0.006, 0.0), vec3(0.06, 0.008, f + 0.12), 0.0, mat::GILT);
        s.bx(c + vec3(0.0, 0.006, x * (f + 0.06)), vec3(f, 0.008, 0.06), 0.0, mat::GILT);
    }
    s.bx(c - Vec3::Y * 0.10, vec3(f, 0.05, f), 0.0, mat::DARK);
    let (a, b) = (c.x + h, 0.6 - depot::DOME.1);
    s.bx(vec3((a + b) * 0.5, -0.05, c.z), vec3((b - a) * 0.5, 0.05, GATE), 0.0, mat::MARBLE);
}
/// Consolle, casse, organo.
fn rig(s: &mut Smith) {
    // l'altare dei dischi: di lato alla parete, rivolto alla pista
    s.within(duomo::wall(DECKS, Vec3::X), |s| {
        s.bx(vec3(0.0, 0.10, 0.0), vec3(2.0, 0.10, 0.62), 0.03, mat::VERDE);
        s.bx(vec3(0.0, 0.58, 0.0), vec3(1.80, 0.40, 0.46), 0.02, mat::MARBLE);
        s.bx(vec3(0.0, 1.02, 0.0), vec3(1.98, 0.05, 0.60), 0.03, mat::MARBLE);
        s.within(Transform::from_xyz(0.0, 0.0, 0.46), |s| {
            for x in [-1.2f32, 0.0, 1.2] {
                duomo::inlay(s, x - 0.52, x + 0.52, 0.26, 0.92, 0.05, mat::GILT, Some(mat::ROSA));
                duomo::star(s, vec3(x, 0.59, 0.03), Vec3::Z, 0.24, mat::GILT);
            }
        });
        for x in [-1.15f32, 1.15] {
            s.bx(vec3(x, 1.10, 0.0), vec3(0.46, 0.035, 0.42), 0.02, mat::DARK);
            // il braccio col pennino
            s.rod(vec3(x + 0.36, 1.13, -0.30), vec3(x + 0.36, 1.21, -0.30), 0.035, 12, mat::BRASS);
            s.wire(&[vec3(x + 0.36, 1.20, -0.30), vec3(x + 0.34, 1.20, 0.05), vec3(x + 0.20, 1.17, 0.16)], 0.010, 8, mat::BRASS);
        }
        s.bx(vec3(0.0, 1.12, 0.0), vec3(0.34, 0.055, 0.42), 0.02, mat::DARK);
        for (i, j) in (0..4).flat_map(|i| (0..4).map(move |j| (i, j))) {
            let p = vec3((i as f32 - 1.5) * 0.14, 1.175, (j as f32 - 2.2) * 0.12);
            s.rod(p, p + Vec3::Y * 0.035, 0.022, 10, if j == 0 { mat::HALO } else { mat::BRASS });
        }
        for i in 0..3 {
            let x = (i as f32 - 1.0) * 0.18;
            s.bx(vec3(x, 1.178, 0.29), vec3(0.006, 0.004, 0.09), 0.0, mat::STEEL);
            s.bx(vec3(x, 1.190, 0.29 + 0.05 * (i as f32 - 1.0)), vec3(0.028, 0.014, 0.014), 0.003, mat::BRASS);
        }
        // la pedana di chi suona
        s.bx(vec3(0.0, DJ.y * 0.5, -1.15), vec3(1.7, DJ.y * 0.5, 0.62), 0.02, mat::VERDE);
    });
    // le casse ai lati, e dietro le canne che salgono a mitra
    for z in [-1.0f32, 1.0] {
        for at in cabinets(z) {
            s.within(duomo::wall(at, Vec3::X), |s| {
                s.bx(Vec3::ZERO, vec3(0.92, 0.72, 0.60), 0.04, mat::DARK);
                for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    s.bx(vec3(x * 0.84, y * 0.64, 0.56), vec3(0.10, 0.10, 0.07), 0.01, mat::GILT);
                }
                let rim = [vec2(0.52, 0.60), vec2(0.62, 0.60), vec2(0.62, 0.655), vec2(0.55, 0.665), vec2(0.52, 0.60)];
                s.within(Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)), |s| s.turn(Vec3::ZERO, &rim, (0.0, TAU), 32, true, 0.0, mat::BRASS));
            });
        }
    }
    for k in 0..23 {
        let u = (k as f32 - 11.0) / 11.0;
        let (r, high) = (0.15 + 0.06 * (1.0 - u.abs()), 6.9 - 2.6 * u.abs() + 0.25 * (k % 2) as f32);
        let p = vec3(CLUB.0.x - CLUB.1 + 0.42, 1.2, CLUB.0.z + u * 4.9);
        s.rod(p, p.with_y(high), r, 14, if k % 2 == 0 { mat::GILT } else { mat::BRASS });
        s.bx(vec3(p.x + r, 2.1, p.z), vec3(0.03, 0.09, r * 0.7), 0.0, mat::DARK);
    }
}
fn cabinets(z: f32) -> [Vec3; 3] {
    [0.72f32, 2.18, 3.64].map(|y| vec3(CLUB.0.x - CLUB.1 + 1.55, y, CLUB.0.z + z * 4.6))
}
fn cone() -> Mesh {
    let mut s = Smith::default();
    s.within(Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)), |s| {
        let shape = [vec2(0.53, 0.0), vec2(0.48, 0.035), vec2(0.42, 0.0), vec2(0.18, -0.14), vec2(0.17, -0.10), vec2(0.10, -0.03), vec2(0.0, 0.0)];
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), 32, true, 0.0, mat::DARK);
        s.turn(Vec3::ZERO, &[vec2(0.13, -0.05), vec2(0.07, 0.0), vec2(0.0, 0.012)], (0.0, TAU), 20, true, 0.0, mat::GILT);
    });
    s.done()
}
fn plate() -> Mesh {
    let mut s = Smith::default();
    s.turn(Vec3::ZERO, &[vec2(0.35, 0.0), vec2(0.35, 0.02), vec2(0.12, 0.022), vec2(0.0, 0.022)], (0.0, TAU), 40, true, 0.0, mat::DARK);
    s.turn(Vec3::ZERO, &[vec2(0.12, 0.02), vec2(0.12, 0.026), vec2(0.0, 0.026)], (0.0, TAU), 24, true, 0.0, mat::GILT);
    s.bx(vec3(0.23, 0.023, 0.0), vec3(0.09, 0.002, 0.012), 0.0, mat::HALO);
    s.done()
}
/// Una ruota dentro una ruota, e gli specchi al posto degli occhi.
fn ball() -> Mesh {
    let mut s = Smith::default();
    let r = 0.55;
    for i in 0..12 {
        let a = (i as f32 + 0.5) / 12.0 * PI - FRAC_PI_2;
        let n = ((a.cos() * 22.0) as i32).max(3);
        for k in 0..n {
            let t = k as f32 / n as f32 * TAU;
            let d = vec3(a.cos() * t.cos(), a.sin(), a.cos() * t.sin());
            s.within(Transform::from_translation(d * r).looking_to(-d, Vec3::Y), |s| s.bx(Vec3::ZERO, vec3(0.066, 0.066, 0.012), 0.004, if (i * 5 + k) % 9 == 0 { mat::HALO } else { mat::STEEL }));
        }
    }
    for (q, r) in [(Quat::from_rotation_z(0.5), 0.86), (Quat::from_rotation_x(1.25), 1.04)] {
        s.within(Transform::from_rotation(q), |s| {
            let p = [vec2(r - 0.03, -0.05), vec2(r + 0.03, -0.05), vec2(r + 0.03, 0.05), vec2(r - 0.03, 0.05), vec2(r - 0.03, -0.05)];
            s.turn(Vec3::ZERO, &p, (0.0, TAU), 48, true, 0.0, mat::GILT);
        });
    }
    s.done()
}

pub fn build(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>, plain: &mut Assets<Plain>, images: &mut Assets<Image>, mats: &Mats) {
    let skin = MeshMaterial3d(mats.0.clone());
    let mut s = Smith::default();
    shell(&mut s);
    rig(&mut s);
    cmd.spawn((Scene, Mesh3d(meshes.add(s.done())), skin.clone(), Transform::default()));
    // la scritta sopra la porta, dalla parte della cupola
    let stone = plain.add(veil(StandardMaterial {
        base_color_texture: Some(images.add(ui::painting_wide(include_bytes!("../../assets/iscrizione.png")))),
        perceptual_roughness: 0.8,
        ..default()
    }));
    let at = duomo::wall(DOOR + vec3(0.13, 5.35, 0.0), Vec3::X);
    cmd.spawn((Scene, Mesh3d(meshes.add(Rectangle::new(4.8, 2.0))), MeshMaterial3d(stone), at));
    // la pista
    let step = FLOOR * 2.0 / TILES as f32;
    for g in 0..3 {
        let mut all: Option<Mesh> = None;
        for (i, j) in (0..TILES).flat_map(|i| (0..TILES).map(move |j| (i, j))).filter(|(i, j)| (i + j) % 3 == g) {
            let at = CLUB.0 + vec3((i as f32 + 0.5) * step - FLOOR, -0.02, (j as f32 + 0.5) * step - FLOOR);
            let m = Mesh::from(Cuboid::new(step - 0.10, 0.04, step - 0.10)).translated_by(at);
            match &mut all {
                Some(a) => _ = a.merge(&m),
                None => all = Some(m),
            }
        }
        let hot = plain.add(veil(StandardMaterial { unlit: true, base_color: Color::BLACK, ..default() }));
        cmd.spawn((Scene, Part::Tiles(g), Mesh3d(meshes.add(all.unwrap())), MeshMaterial3d(hot), NotShadowCaster, Transform::default()));
    }
    let (c, p) = (meshes.add(cone()), meshes.add(plate()));
    for at in [-1.0f32, 1.0].into_iter().flat_map(cabinets) {
        let t = duomo::wall(at + Vec3::X * 0.60, Vec3::X);
        cmd.spawn((Scene, Part::Cone(t.translation), Mesh3d(c.clone()), skin.clone(), t));
    }
    for z in [-1.15f32, 1.15] {
        cmd.spawn((Scene, Part::Plate, Mesh3d(p.clone()), skin.clone(), Transform::from_translation(DECKS + vec3(0.0, 1.14, z))));
    }
    cmd.spawn((Scene, Part::Dj, Mesh3d(meshes.add(duomo::dj())), skin.clone(), Transform::from_translation(DJ).with_rotation(Quat::from_rotation_y(-FRAC_PI_2))));
    cmd.spawn((Scene, Part::Ball, Mesh3d(meshes.add(ball())), skin.clone(), Transform::from_translation(CLUB.0 + Vec3::Y * (HIGH - 1.7))));
    // i fari, coi loro fasci nell'aria
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(20).without_caps());
    for k in 0..4 {
        let h = HUES[k % 3];
        let light = SpotLight { color: Color::linear_rgb(h.x, h.y, h.z), intensity: 0.0, range: 20.0, radius: 0.1, inner_angle: 0.16, outer_angle: 0.26, ..default() };
        cmd.spawn((Scene, Part::Ray(k), light, super::lit(), Transform::default()));
        let glow = beams.add(Beam { color: Vec4::ZERO });
        cmd.spawn((Scene, Part::Shine(k), Mesh3d(tube.clone()), MeshMaterial3d(glow), NotShadowCaster, Transform::default()));
    }
    let light = SpotLight { color: Color::linear_rgb(1.0, 0.86, 0.66), intensity: 0.0, range: 20.0, radius: 0.15, inner_angle: 0.13, outer_angle: 0.20, shadow_maps_enabled: true, ..default() };
    cmd.spawn((Scene, Part::Follow, light, super::lit(), Transform::from_translation(CLUB.0 + vec3(2.0, HIGH - 0.4, 3.0))));
    let warm = |c: Vec3, power: f32, range: f32| PointLight { color: Color::linear_rgb(c.x, c.y, c.z), intensity: power, range, ..default() };
    cmd.spawn((Scene, warm(vec3(1.0, 0.60, 0.28), 2_200_000.0, 11.0), Transform::from_translation(CLUB.0 + vec3(1.0, 3.4, -6.4))));
    cmd.spawn((Scene, warm(vec3(1.0, 0.60, 0.28), 2_200_000.0, 11.0), Transform::from_translation(CLUB.0 + vec3(1.0, 3.4, 6.4))));
    cmd.spawn((Scene, warm(vec3(1.0, 0.72, 0.42), 700_000.0, 7.0), Transform::from_translation(DECKS + vec3(1.3, 3.2, 0.0))));
}

/// Ogni cosa segue il battito. Le luci pulsano di intensità e non lampeggiano mai al buio pieno: a 190 colpi al minuto uno
/// stroboscopio vero sarebbe oltre la soglia che può dare crisi a chi è fotosensibile.
pub fn pulse(
    time: Res<Time>,
    decks: Res<Decks>,
    view: Res<super::View>,
    mut plain: ResMut<Assets<Plain>>,
    mut beams: ResMut<Assets<Beam>>,
    mut parts: Query<(&Part, &mut Transform, Option<&MeshMaterial3d<Plain>>, Option<&MeshMaterial3d<Beam>>, Option<&mut SpotLight>)>,
) {
    let here = view.sim.fence.is_some() && view.sim.players[0].pos.distance(DOOR) < 30.0;
    if !here {
        return;
    }
    let (b, hit, now) = (decks.beat, decks.pulse(), time.elapsed_secs());
    let on = decks.song.is_some() as i32 as f32;
    let hard = decks.hard * on;
    // ogni faro spazza la pista per otto battiti, poi cambia verso
    let aim = |k: usize| {
        let (x, t) = (k as f32, if on > 0.0 { b * TAU / 8.0 } else { now * 0.5 });
        let from = CLUB.0 + vec3(if k % 2 == 0 { 1.0 } else { -1.0 } * 5.4, HIGH - 0.5, if k < 2 { 5.4 } else { -5.4 });
        let to = CLUB.0 + vec3((t + x * 1.7).sin() * 3.4, 0.0, (t * 0.75 + x * 2.3).cos() * 3.4);
        (from, to)
    };
    for (part, mut t, mine, beam, spot) in &mut parts {
        match part {
            Part::Tiles(g) => {
                // un gruppo solo acceso per volta, gli altri covano: cambia ogni due battiti, mai di scatto
                let turn = if on > 0.0 { b.max(0.0) / 2.0 } else { now * 0.4 };
                let near = ((turn - *g as f32).rem_euclid(3.0) - 1.5).abs() - 0.5;
                let lit = super::motion::span(near, 0.15, 0.85);
                let h = HUES[if (turn / 12.0) as usize % 2 == 0 { *g % 2 } else { 1 + g % 2 }];
                let k = 0.030 + lit * (0.20 + on * (0.12 + 0.16 * hit));
                if let Some(mut m) = mine.and_then(|m| plain.get_mut(&m.0)) {
                    m.base.base_color = Color::linear_rgb(h.x * k, h.y * k, h.z * k);
                }
            }
            Part::Cone(at) => t.translation = *at + Vec3::X * 0.07 * (hit * (0.3 + 0.7 * hard) - 0.25) * on,
            Part::Plate => t.rotation = Quat::from_rotation_y(-now * 3.49 * on),
            Part::Dj => {
                let u = b - b.floor();
                let down = ((1.0 - u).powi(3) + u.powi(5)) * on;
                t.translation = DJ - Vec3::Y * 0.07 * down;
                t.rotation = Quat::from_rotation_y(-FRAC_PI_2 + 0.10 * (b * PI).sin() * on) * Quat::from_rotation_x(-0.10 * down);
            }
            Part::Ball => t.rotation = Quat::from_rotation_y(now * 0.5) * Quat::from_rotation_x((now * 0.3).sin() * 0.2),
            Part::Follow => {
                // tre quarti davanti alla faccia di chi guarda lui: dall'alto della pista, sempre addosso
                let p = view.sim.players[0].pos;
                t.look_at(p + Vec3::Y, Vec3::X);
                if let Some(mut l) = spot {
                    l.intensity = 1.1e8 * decks.on;
                }
            }
            Part::Ray(k) => {
                let (from, to) = aim(*k);
                *t = Transform::from_translation(from).looking_at(to, Vec3::X);
                if let Some(mut l) = spot {
                    l.intensity = 9.0e6 * (0.35 + on * (0.25 + 0.9 * hit));
                }
            }
            Part::Shine(k) => {
                let (from, to) = aim(*k);
                let long = from.distance(to);
                *t = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (from - to).normalize())).with_scale(vec3(0.42, long, 0.42));
                if let Some(mut m) = beam.and_then(|m| beams.get_mut(&m.0)) {
                    m.color = HUES[k % 3].extend(0.0) * (0.05 + on * 0.16 * hit);
                }
            }
        }
    }
}
