//! La sala da ballo accanto alla cupola: una cripta. Pietra annerita, muri di ceri, croci di ferro rovente, un muro di casse
//! sotto le canne d'organo, la ruota di Ezechiele che brucia sopra la pista, e dietro l'altare dei dischi una gloria di
//! raggi. Il pavimento non fa luce. Tutto si muove col brano che suona davvero (`gabber.rs`).
use super::duomo;
use super::gabber::Decks;
use super::scene::Scene;
use super::burst::{Cloud, rgb};
use super::skin::{Beam, Plain, veil};
use super::smith::Smith;
use super::{Mats, ui};
use crate::sim::depot::{self, CLUB, DECKS, DOOR, FLOOR, GATE};
use crate::sim::voxel::mat;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const HIGH: f32 = 11.0;
/// Quanti raggi ha la gloria dietro l'altare dei dischi.
const GLORY: usize = 13;
/// Dove sta in piedi chi mette i dischi.
const DJ: Vec3 = Vec3::new(DECKS.x - 1.05, 0.30, DECKS.z);

#[derive(Component)]
pub enum Part {
    /// Un cerchio della ruota, e il suo verso.
    Wheel(usize),
    /// Un raggio della gloria.
    Blade(usize),
    /// Mezza tenda alla porta: da che parte sta, e quanto è scostata.
    Drape(f32, f32),
    /// La luce rossa dietro una croce.
    Ember,
    /// La colonna di luce su chi balla.
    Shaft,
    /// Un cono che pompa.
    Cone(Vec3),
    /// Un piatto che gira.
    Plate,
    Dj,
    /// Il faro tondo su chi balla.
    Follow,
    /// Un faro: quale, e il suo fascio.
    Ray(usize),
    Shine(usize),
}
/// Sangue e brace. Il bianco è di uno solo: chi balla.
const BLOOD: Vec3 = vec3(1.0, 0.045, 0.015);
const COALS: Vec3 = vec3(1.0, 0.22, 0.04);

fn shell(s: &mut Smith) {
    let (c, h) = CLUB;
    // muri di pietra annerita tra lesene di ferro; quello a levante ha la porta
    for (k, n) in [Vec3::NEG_X, Vec3::X, Vec3::NEG_Z, Vec3::Z].into_iter().enumerate() {
        s.within(duomo::wall(c - n * h, n), |s| {
            if k == 0 {
                duomo::arched(s, h, HIGH, GATE, 2.6, 0.01, mat::VERDE);
                duomo::voussoirs(s, vec2(0.0, 2.6), (GATE, GATE + 0.36), (-0.02, 0.12), 15, [mat::CAST, mat::DARK]);
            } else {
                duomo::rect(s, -h, h, 0.0, HIGH, 0.0, mat::VERDE);
            }
            duomo::block(s, -h, h, HIGH - 0.6, HIGH, 0.40, 0.03, mat::CAST);
            for x in [-7.6f32, -4.6, 4.6, 7.6] {
                duomo::pilaster(s, x, 0.40, 0.0, HIGH - 0.6, 0.34, mat::DARK);
                for y in 0..9 {
                    s.rod(vec3(x, 0.9 + y as f32 * 1.1, 0.33), vec3(x, 0.9 + y as f32 * 1.1, 0.40), 0.07, 8, mat::CAST);
                }
            }
            if k >= 2 {
                altar(s, k);
            }
            if k == 0 {
                // ai lati della porta, due croci più strette: chi esce ce le ha davanti
                for x in [-6.1f32, 6.1] {
                    for (c, w) in [(vec3(x, 4.9, 0.24), vec3(0.20, 2.6, 0.08)), (vec3(x, 5.9, 0.24), vec3(0.85, 0.20, 0.08))] {
                        s.bx(c - Vec3::Z * 0.04, w + vec3(0.05, 0.05, -0.04), 0.0, mat::EMBER);
                        s.bx(c, w, 0.02, mat::CAST);
                    }
                }
            }
        });
    }
    // volta bassa di travi di ferro, e le catene
    s.bx(c + Vec3::Y * (HIGH + 0.05), vec3(h, 0.05, h), 0.0, mat::DARK);
    for k in -3..=3 {
        s.bx(c + vec3(k as f32 * 2.4, HIGH - 0.20, 0.0), vec3(0.14, 0.22, h), 0.01, mat::CAST);
        s.bx(c + vec3(0.0, HIGH - 0.14, k as f32 * 2.4), vec3(h, 0.16, 0.12), 0.01, mat::CAST);
    }
    for k in 0..14 {
        let a = k as f32 * TAU / 14.0 + 0.2;
        let (r, low) = (4.6 + 1.5 * ((k * 5) % 3) as f32 * 0.5, 6.2 + 0.9 * ((k * 7) % 4) as f32);
        chain(s, c + vec3(a.cos() * r, HIGH, a.sin() * r), low);
    }
    for k in 0..4 {
        let a = k as f32 * TAU / 4.0 + PI / 4.0;
        chain(s, c + vec3(a.cos() * 2.5, HIGH, a.sin() * 2.5), WHEEL);
    }
    // lastre nere consumate, e in mezzo la stella di marmo rosso chiusa in due cerchi d'ottone: nessuna luce da sotto
    s.bx(c - Vec3::Y * 0.11, vec3(h + 0.3, 0.05, h + 0.3), 0.0, mat::CAST);
    let (n, step) = (11, h * 2.0 / 11.0);
    for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
        let worn = 0.008 * ((i * 7 + j * 13) % 5) as f32;
        let at = c + vec3((i as f32 + 0.5) * step - h, -0.045 - worn, (j as f32 + 0.5) * step - h);
        s.bx(at, vec3(step * 0.5 - 0.018, 0.045, step * 0.5 - 0.018), 0.012, if (i * 3 + j * 5) % 7 == 0 { mat::VERDE } else { mat::DARK });
    }
    duomo::star(s, c + Vec3::Y * 0.004, Vec3::Y, 2.7, mat::ROSA);
    for (r, w) in [(3.05f32, 0.06f32), (3.75, 0.10)] {
        s.turn(c, &[vec2(r - w, 0.0), vec2(r - w, 0.012), vec2(r + w, 0.012), vec2(r + w, 0.0), vec2(r - w, 0.0)], (0.0, TAU), 72, false, 0.0, mat::BRASS);
    }
    for k in 0..24 {
        // tacche tra i due cerchi, come su una ruota dei mesi
        let q = Quat::from_rotation_y(k as f32 * TAU / 24.0);
        s.within(Transform::from_translation(c + q * vec3(3.40, 0.006, 0.0)).with_rotation(q), |s| s.bx(Vec3::ZERO, vec3(0.18, 0.006, if k % 6 == 0 { 0.09 } else { 0.02 }), 0.0, mat::BRASS));
    }
    let (a, b) = (c.x + h, 0.6 - depot::DOME.1);
    s.bx(vec3((a + b) * 0.5, -0.05, c.z), vec3((b - a) * 0.5, 0.05, GATE), 0.0, mat::MARBLE);
}
/// A che altezza gira la ruota.
const WHEEL: f32 = 7.9;
fn chain(s: &mut Smith, from: Vec3, low: f32) {
    let n = ((from.y - low) / 0.17) as usize;
    for k in 0..n {
        let d = if k % 2 == 0 { Vec3::X } else { Vec3::Z } * 0.045;
        let (a, b) = (from - Vec3::Y * (k as f32 * 0.17), from - Vec3::Y * (k as f32 * 0.17 + 0.20));
        s.rod(a - d, b - d, 0.014, 5, mat::CAST);
        s.rod(a + d, b + d, 0.014, 5, mat::CAST);
    }
}
/// Una parete di lato: la croce di ferro col bordo rovente, e sotto quattro gradini di ceri consumati.
fn altar(s: &mut Smith, k: usize) {
    for (c, w) in [(vec3(0.0, 6.0, 0.30), vec3(0.42, 3.2, 0.12)), (vec3(0.0, 7.0, 0.30), vec3(1.75, 0.42, 0.12))] {
        s.bx(c - Vec3::Z * 0.05, w + vec3(0.07, 0.07, -0.05), 0.0, mat::EMBER);
        s.bx(c, w, 0.03, mat::CAST);
    }
    for (x, y) in [(0.0f32, 7.0f32), (0.0, 3.3), (0.0, 8.7), (-1.4, 7.0), (1.4, 7.0)] {
        s.rod(vec3(x, y, 0.40), vec3(x, y, 0.56), 0.10, 8, mat::BRASS);
    }
    for row in 0..4 {
        let (y, z) = (0.30 + 0.34 * row as f32, 1.05 - 0.27 * row as f32);
        s.bx(vec3(0.0, y * 0.5, z), vec3(3.9, y * 0.5, 0.15), 0.02, mat::DARK);
        for j in 0..27 {
            let r = ((j * 31 + row * 17 + k * 7) % 11) as f32 / 11.0;
            let at = vec3((j as f32 - 13.0) * 0.28 + 0.10 * (r - 0.5), y, z + 0.08 * (r - 0.5));
            let tall = 0.06 + 0.30 * r * r;
            s.rod(at, at + Vec3::Y * tall, 0.032 + 0.02 * (1.0 - r), 7, if (j + row) % 4 == 0 { mat::ROSA } else { mat::TAPE });
            s.blade(&[(at + Vec3::Y * tall, 0.006), (at + Vec3::Y * (tall + 0.04), 0.018), (at + Vec3::Y * (tall + 0.11), 0.001)], Vec3::Z, 0.016, mat::HALO);
        }
    }
}
/// I bracieri davanti alle casse.
fn braziers() -> [Vec3; 4] {
    [-6.9f32, -2.05, 2.05, 6.9].map(|z| vec3(DECKS.x + 1.15, 1.25, CLUB.0.z + z * if z.abs() < 3.0 { 1.25 } else { 1.0 }))
}
/// Un cerchio della ruota: ferro, chiodi, occhi aperti tutt'attorno (Ezechiele 1, 18).
fn wheel(k: usize) -> Mesh {
    let mut s = Smith::default();
    let r = [2.5f32, 1.85, 1.2][k];
    let w = 0.11;
    let p = [vec2(r - 0.05, -w), vec2(r + 0.05, -w), vec2(r + 0.05, w), vec2(r - 0.05, w), vec2(r - 0.05, -w)];
    s.turn(Vec3::ZERO, &p, (0.0, TAU), 56, true, 0.0, mat::CAST);
    for y in [-w, w] {
        let p = [vec2(r - 0.08, y - 0.02), vec2(r + 0.08, y - 0.02), vec2(r + 0.08, y + 0.02), vec2(r - 0.08, y + 0.02), vec2(r - 0.08, y - 0.02)];
        s.turn(Vec3::ZERO, &p, (0.0, TAU), 56, true, 0.0, mat::BRASS);
    }
    let n = [20, 15, 10][k];
    for i in 0..n {
        let d = Quat::from_rotation_y(i as f32 * TAU / n as f32) * Vec3::X;
        if i % 2 == 0 {
            s.rod(d * (r + 0.04), d * (r + 0.09), 0.085, 10, mat::BONE);
            s.rod(d * (r + 0.09), d * (r + 0.11), 0.045, 8, mat::EMBER);
        } else {
            s.blade(&[(d * (r + 0.04), 0.07), (d * (r + 0.36), 0.002)], Vec3::Y, 0.03, mat::CAST);
        }
        if k == 0 {
            let at = d * r + Vec3::Y * 0.13;
            s.rod(at, at + Vec3::Y * 0.16, 0.035, 7, mat::TAPE);
            s.blade(&[(at + Vec3::Y * 0.16, 0.01), (at + Vec3::Y * 0.22, 0.03), (at + Vec3::Y * 0.36, 0.001)], d, 0.03, mat::HALO);
        }
    }
    s.done()
}
/// Consolle, casse, organo.
fn rig(s: &mut Smith) {
    // l'altare dei dischi: di lato alla parete, rivolto alla pista
    s.within(duomo::wall(DECKS, Vec3::X), |s| {
        s.bx(vec3(0.0, 0.10, 0.0), vec3(2.0, 0.10, 0.62), 0.03, mat::DARK);
        s.bx(vec3(0.0, 0.58, 0.0), vec3(1.80, 0.40, 0.46), 0.02, mat::CAST);
        s.bx(vec3(0.0, 1.02, 0.0), vec3(1.98, 0.05, 0.60), 0.03, mat::DARK);
        s.within(Transform::from_xyz(0.0, 0.0, 0.46), |s| {
            for x in [-1.2f32, 0.0, 1.2] {
                duomo::inlay(s, x - 0.52, x + 0.52, 0.26, 0.92, 0.05, mat::BRASS, Some(mat::ROSA));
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
        s.bx(vec3(0.0, DJ.y * 0.5, -1.15), vec3(1.7, DJ.y * 0.5, 0.62), 0.02, mat::DARK);
    });
    // le casse ai lati, e dietro le canne che salgono a mitra
    for z in [-1.0f32, 1.0] {
        for at in cabinets(z) {
            s.within(duomo::wall(at, Vec3::X), |s| {
                s.bx(Vec3::ZERO, vec3(0.92, 0.72, 0.60), 0.04, mat::DARK);
                for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    s.bx(vec3(x * 0.84, y * 0.64, 0.56), vec3(0.10, 0.10, 0.07), 0.01, mat::CAST);
                }
                let rim = [vec2(0.52, 0.60), vec2(0.62, 0.60), vec2(0.62, 0.655), vec2(0.55, 0.665), vec2(0.52, 0.60)];
                s.within(Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)), |s| s.turn(Vec3::ZERO, &rim, (0.0, TAU), 32, true, 0.0, mat::BRASS));
            });
        }
    }
    for k in 0..29 {
        let u = (k as f32 - 14.0) / 14.0;
        let (r, high) = (0.17 + 0.07 * (1.0 - u.abs()), 10.3 - 2.9 * u.abs() + 0.30 * (k % 2) as f32);
        let p = vec3(CLUB.0.x - CLUB.1 + 0.42, 1.2, CLUB.0.z + u * 6.2);
        s.rod(p, p.with_y(high), r, 14, if k % 2 == 0 { mat::BRASS } else { mat::CAST });
        s.bx(vec3(p.x + r, 2.1 + 5.2 * u.abs().min(0.34) / 0.34, p.z), vec3(0.03, 0.09, r * 0.7), 0.0, mat::DARK);
    }
    for at in braziers() {
        let p = [vec2(0.10, -1.25), vec2(0.34, -1.25), vec2(0.30, -1.16), vec2(0.07, -1.05), vec2(0.06, -0.35), vec2(0.20, -0.28), vec2(0.40, -0.02), vec2(0.43, 0.06), vec2(0.36, 0.03), vec2(0.0, -0.10)];
        s.turn(at, &p, (0.0, TAU), 20, true, 0.0, mat::CAST);
        for k in 0..9 {
            let d = Quat::from_rotation_y(k as f32 * 2.4) * Vec3::X * 0.035 * k as f32;
            s.bx(at + d, Vec3::splat(0.07), 0.02, if k % 3 == 0 { mat::COAL } else { mat::EMBER });
        }
    }
}
/// Un muro di casse per parte: due colonne da quattro.
fn cabinets(z: f32) -> Vec<Vec3> {
    (0..8).map(|k| vec3(CLUB.0.x - CLUB.1 + 1.55, 0.72 + 1.46 * (k / 2) as f32, CLUB.0.z + z * (3.55 + 1.88 * (k % 2) as f32))).collect()
}
/// Mezza tenda di panno pesante, appesa al bordo della porta: cade a pieghe, e in fondo è orlata d'ottone.
fn drape() -> Mesh {
    let mut s = Smith::default();
    let (wide, high, n) = (GATE + 0.06, 4.25, 44);
    let at = |k: usize, y: f32| {
        let z = k as f32 / n as f32 * wide;
        vec3((z * 21.0).sin() * (0.045 + 0.035 * (1.0 - y / high)) + 0.02 * (z * 7.0).cos(), y, z)
    };
    for k in 0..n {
        for (a, b, m) in [(0.03f32, 0.16f32, mat::BRASS), (0.16, 1.5, mat::PLASTER_E), (1.5, 2.9, mat::PLASTER_E), (2.9, high, mat::PLASTER_E)] {
            let q = [at(k, a), at(k + 1, a), at(k + 1, b), at(k, b)];
            let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize();
            s.flat(&q, n, m);
            s.flat(&[q[3], q[2], q[1], q[0]], -n, m);
        }
    }
    s.done()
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
    let (c, p) = (meshes.add(cone()), meshes.add(plate()));
    for at in [-1.0f32, 1.0].into_iter().flat_map(cabinets) {
        let t = duomo::wall(at + Vec3::X * 0.60, Vec3::X);
        cmd.spawn((Scene, Part::Cone(t.translation), Mesh3d(c.clone()), skin.clone(), t));
    }
    for z in [-1.15f32, 1.15] {
        cmd.spawn((Scene, Part::Plate, Mesh3d(p.clone()), skin.clone(), Transform::from_translation(DECKS + vec3(0.0, 1.14, z))));
    }
    cmd.spawn((Scene, Part::Dj, Mesh3d(meshes.add(duomo::dj())), skin.clone(), Transform::from_translation(DJ).with_rotation(Quat::from_rotation_y(-FRAC_PI_2))));
    let cloth = meshes.add(drape());
    for x in [-1.0f32, 1.0] {
        cmd.spawn((Scene, Part::Drape(x, 0.0), Mesh3d(cloth.clone()), skin.clone(), Transform::default()));
    }
    for k in 0..3 {
        cmd.spawn((Scene, Part::Wheel(k), Mesh3d(meshes.add(wheel(k))), skin.clone(), Transform::from_translation(CLUB.0 + Vec3::Y * WHEEL)));
    }
    // i fari, coi loro fasci nell'aria
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(20).without_caps());
    for k in 0..4 {
        let h = if k % 2 == 0 { BLOOD } else { COALS };
        let light = SpotLight { color: Color::linear_rgb(h.x, h.y, h.z), intensity: 0.0, range: 24.0, radius: 0.1, inner_angle: 0.16, outer_angle: 0.28, ..default() };
        cmd.spawn((Scene, Part::Ray(k), light, super::lit(), Transform::default()));
        let glow = beams.add(Beam { color: Vec4::ZERO });
        cmd.spawn((Scene, Part::Shine(k), Mesh3d(tube.clone()), MeshMaterial3d(glow), NotShadowCaster, Transform::default()));
    }
    for k in 0..GLORY {
        let glow = beams.add(Beam { color: Vec4::ZERO });
        cmd.spawn((Scene, Part::Blade(k), Mesh3d(tube.clone()), MeshMaterial3d(glow), NotShadowCaster, Transform::default()));
    }
    let glow = beams.add(Beam { color: Vec4::ZERO });
    cmd.spawn((Scene, Part::Shaft, Mesh3d(tube.clone()), MeshMaterial3d(glow), NotShadowCaster, Transform::default()));
    let light = SpotLight { color: Color::linear_rgb(1.0, 0.90, 0.76), intensity: 0.0, range: 24.0, radius: 0.15, inner_angle: 0.10, outer_angle: 0.17, shadow_maps_enabled: true, ..default() };
    cmd.spawn((Scene, Part::Follow, light, super::lit(), Transform::from_translation(CLUB.0 + vec3(2.0, HIGH - 0.6, 3.0))));
    let glow = |c: Vec3, power: f32, range: f32| PointLight { color: Color::linear_rgb(c.x, c.y, c.z), intensity: power, range, ..default() };
    for z in [-1.0f32, 1.0] {
        // i ceri, e il rosso che le croci buttano sul muro
        cmd.spawn((Scene, glow(vec3(1.0, 0.50, 0.18), 1_500_000.0, 9.0), Transform::from_translation(CLUB.0 + vec3(0.0, 2.1, z * 6.0))));
        cmd.spawn((Scene, Part::Ember, glow(BLOOD, 0.0, 10.0), Transform::from_translation(CLUB.0 + vec3(0.0, 6.6, z * 6.6))));
        cmd.spawn((Scene, Part::Ember, glow(COALS, 0.0, 9.0), Transform::from_translation(DECKS + vec3(1.9, 2.6, z * 4.4))));
    }
    cmd.spawn((Scene, Part::Ember, glow(BLOOD, 0.0, 13.0), Transform::from_translation(CLUB.0 + vec3(6.4, 5.2, 0.0))));
    cmd.spawn((Scene, glow(vec3(1.0, 0.60, 0.30), 600_000.0, 6.0), Transform::from_translation(DECKS + vec3(1.3, 3.0, 0.0))));
}

/// Ogni cosa segue il battito: si muove a ogni colpo, ma la luce respira ogni due. A 190 colpi al minuto lampeggiare a ogni
/// battito, e di rosso, sarebbe oltre la soglia che può dare crisi a chi è fotosensibile.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn pulse(
    time: Res<Time>,
    decks: Res<Decks>,
    view: Res<super::View>,
    mut cloud: ResMut<Cloud>,
    mut beams: ResMut<Assets<Beam>>,
    mut parts: Query<(&mut Part, &mut Transform, Option<&MeshMaterial3d<Beam>>, Option<&mut SpotLight>, Option<&mut PointLight>)>,
    mut was: Local<(f32, f32, f32)>,
) {
    let here = view.sim.fence.is_some() && view.sim.players[0].pos.distance(DOOR) < 30.0;
    if !here {
        return;
    }
    let (b, hit, now) = (decks.beat, decks.pulse(), time.elapsed_secs());
    let on = decks.song.is_some() as i32 as f32;
    let hard = decks.hard * on;
    // il respiro della luce: un'onda ogni due battiti
    let heave = (0.5 + 0.5 * (b * PI).cos()).powi(2);
    // ogni faro spazza la pista per otto battiti, poi cambia verso
    let aim = |k: usize| {
        let (x, t) = (k as f32, if on > 0.0 { b * TAU / 8.0 } else { now * 0.5 });
        let from = CLUB.0 + vec3(if k % 2 == 0 { 1.0 } else { -1.0 } * 5.4, HIGH - 0.8, if k < 2 { 5.4 } else { -5.4 });
        let to = CLUB.0 + vec3((t + x * 1.7).sin() * 3.8, 0.0, (t * 0.75 + x * 2.3).cos() * 3.8);
        (from, to)
    };
    flames(&mut cloud, &decks, now, &mut was);
    let me = view.sim.players[0].pos;
    for (mut part, mut t, beam, spot, lamp) in &mut parts {
        match &mut *part {
            Part::Drape(x, open) => {
                // si scosta da sola davanti a chi arriva, e si richiude: dentro resta buio
                let door = vec3(CLUB.0.x + CLUB.1 + 0.45, 0.0, CLUB.0.z);
                let near = 1.0 - super::motion::span(me.distance(door), 2.0, 4.2);
                *open += (near - *open) * (1.0 - (-7.0 * time.delta_secs()).exp());
                let wind = 0.02 * (now * 1.3 + *x).sin();
                let wide = 1.0 - 0.80 * *open;
                *t = Transform::from_translation(door + Vec3::Z * *x * (GATE + 0.05)).with_rotation(Quat::from_rotation_y(if *x > 0.0 { PI } else { 0.0 }) * Quat::from_rotation_x(wind)).with_scale(vec3(1.0 + 1.2 * *open, 1.0, wide));
            }
            Part::Wheel(k) => {
                // ruote dentro ruote: ognuna sul suo asse, e sul colpo scattano avanti di un dente
                let x = *k as f32;
                let turn = if on > 0.0 { (b.floor() + super::motion::span(b.fract(), 0.0, 0.45)) * TAU / 32.0 } else { now * 0.15 };
                let way = if *k % 2 == 0 { 1.0 } else { -1.0 };
                t.rotation = Quat::from_rotation_y(turn * way * 0.5) * Quat::from_rotation_x((0.10 + 0.42 * x) * (0.7 + 0.5 * hard) * (now * (0.35 + 0.1 * x)).sin()) * Quat::from_rotation_y(turn * way);
                t.translation = CLUB.0 + Vec3::Y * (WHEEL - 0.05 * hit * hard);
            }
            Part::Blade(k) => {
                // la gloria: raggi dritti da dietro l'altare. Si aprono a ventaglio, si incrociano, e sul ritornello girano
                let from = vec3(CLUB.0.x - CLUB.1 + 0.9, 5.2, CLUB.0.z);
                let u = *k as f32 / (GLORY - 1) as f32 * 2.0 - 1.0;
                let w = b * TAU / 16.0;
                let wide = 0.50 + 0.45 * hard * (w * 0.5).sin().abs();
                let yaw = u * wide * 1.25 + 0.30 * hard * w.sin();
                let pitch = 0.04 + 0.30 * (u * PI + w * 2.0).cos() * (0.3 + 0.7 * hard);
                let d = Quat::from_rotation_y(-yaw) * vec3(pitch.cos(), pitch.sin(), 0.0);
                let wall = CLUB.0 + Vec3::Y * HIGH * 0.5;
                let half = vec3(CLUB.1, HIGH * 0.5, CLUB.1);
                let long = (0..3).map(|a| if d[a].abs() < 1e-4 { 99.0 } else { ((wall[a] + half[a] * d[a].signum()) - from[a]) / d[a] }).fold(99.0, f32::min);
                let r = 0.022 + 0.012 * heave;
                *t = Transform::from_translation(from + d * long * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)).with_scale(vec3(r, long, r));
                if let Some(mut m) = beam.and_then(|m| beams.get_mut(&m.0)) {
                    let c = BLOOD.lerp(vec3(1.0, 0.55, 0.28), if *k % 4 == 0 { 0.8 } else { 0.0 });
                    m.color = c.extend(0.0) * on * (0.10 + hard * (1.5 + 0.9 * heave));
                }
            }
            Part::Ember => {
                if let Some(mut l) = lamp {
                    l.intensity = 4.2e6 * (0.45 + on * (0.25 + 0.65 * heave * (0.4 + 0.6 * hard)));
                }
            }
            Part::Shaft => {
                *t = Transform::from_translation(me.with_y(HIGH * 0.5)).with_scale(vec3(0.95, HIGH, 0.95));
                if let Some(mut m) = beam.and_then(|m| beams.get_mut(&m.0)) {
                    // quando la cassa tace resta solo lui nella luce
                    m.color = vec4(1.0, 0.84, 0.62, 0.0) * decks.on * (0.16 - 0.10 * decks.hard);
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
            Part::Follow => {
                // tre quarti davanti alla faccia di chi guarda lui: dall'alto della pista, sempre addosso
                let p = view.sim.players[0].pos;
                t.look_at(p + Vec3::Y, Vec3::X);
                if let Some(mut l) = spot {
                    l.intensity = 1.5e8 * decks.on;
                }
            }
            Part::Ray(k) => {
                let (from, to) = aim(*k);
                *t = Transform::from_translation(from).looking_at(to, Vec3::X);
                if let Some(mut l) = spot {
                    l.intensity = 1.5e7 * (0.30 + on * (0.25 + 0.75 * heave * (0.3 + 0.7 * hard)));
                }
            }
            Part::Shine(k) => {
                let (from, to) = aim(*k);
                let long = from.distance(to);
                *t = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (from - to).normalize())).with_scale(vec3(0.38, long, 0.38));
                if let Some(mut m) = beam.and_then(|m| beams.get_mut(&m.0)) {
                    m.color = (if *k % 2 == 0 { BLOOD } else { COALS }).extend(0.0) * (0.05 + on * (0.06 + 0.16 * heave));
                }
            }
        }
    }
}

/// Il fuoco dei bracieri e il fumo basso. Ogni quattro battiti una coppia sputa; quando la cassa riparte, tutti e quattro.
fn flames(cloud: &mut Cloud, decks: &Decks, now: f32, was: &mut (f32, f32, f32)) {
    let (b, hard) = (decks.beat, if decks.song.is_some() { decks.hard } else { 0.0 });
    let (beat, last, tick) = *was;
    let bar = (b / 4.0).floor() != (beat / 4.0).floor() && hard > 0.5;
    let burst = hard > 0.6 && last <= 0.6;
    let step = now - tick > 0.05 || now < tick;
    *was = (b, hard, if step { now } else { tick });
    for (k, at) in braziers().into_iter().enumerate() {
        if step {
            let v = vec3(0.0, 1.4, 0.0) + cloud.s() * 0.4;
            let from = at + cloud.s() * 0.14;
            cloud.fire(from, v, 0.42, 0.45, rgb(0xff7a20, 2.6));
        }
        if burst || bar && (b / 4.0) as usize % 2 == k.min(3 - k) % 2 {
            let tall = if burst { 1.35 } else { 1.0 };
            for j in 0..22 {
                let v = Vec3::Y * (4.0 + 9.0 * j as f32 / 22.0) * tall + cloud.s() * 0.7;
                cloud.fire(at + Vec3::Y * 0.1, v, 0.62 * tall, 0.50, rgb(0xff6a18, 3.4));
            }
            cloud.sparks(at, Vec3::Y, 26, 9.0 * tall, 3.0, vec4(6.0, 2.4, 0.5, 1.0));
        }
    }
    if step {
        // fumo d'incenso: resta alle ginocchia
        let (a, r) = (cloud.r() * TAU, 4.4 + 2.8 * cloud.r());
        let at = CLUB.0 + vec3(a.cos() * r, 0.75, a.sin() * r);
        cloud.smoke(at, vec3(-a.sin(), 0.02, a.cos()) * 0.5, 1.5, 2.4, vec4(0.42, 0.20, 0.16, 0.10));
    }
}
