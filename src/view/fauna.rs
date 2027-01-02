//! Corvi e bestie da vedere (`sim/fauna.rs`). Tutti gli stormi sono una superficie sola, rifatta a ogni fotogramma: poche
//! centinaia di triangoli e un oggetto. Le bestie sono poche sagome riusate per quelle più vicine.
use super::mesh::Buf;
use super::real::Work;
use super::{Cam, Mats, View, style};
use crate::sim::World;
use crate::sim::fauna::{BIRDS, Beast, Breed, End, PAT, RISE, climb};
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Fin dove si disegnano gli stormi, e quante bestie al massimo.
const SEE: f32 = 340.0;
const BEASTS: usize = 14;
const NEAR: f32 = 170.0;

#[derive(Component)]
pub struct Birds;
#[derive(Component)]
pub struct Part {
    of: usize,
    what: What,
}
#[derive(Clone, Copy, PartialEq)]
enum What {
    Body,
    Head,
    /// Avanti o dietro, destra o sinistra.
    Leg(f32, f32),
    /// Solo di chi sale in cielo: un'ala per parte, e l'aureola.
    Wing(f32),
    Halo,
}

/// Un corvo: `f` avanti, `u` in su, `wing` -1..1 a che punto è il battito, `open` 0 ali chiuse, 1 aperte.
/// I vertici di un corvo: quindici triangoli.
const CROW: usize = 45;
fn crow(b: &mut Buf, at: Vec3, f: Vec3, u: Vec3, wing: f32, open: f32, big: f32) {
    let r = f.cross(u).normalize_or(Vec3::X);
    let u = r.cross(f);
    let on = |x: f32, y: f32, z: f32| at + (r * x + u * y + f * z) * big;
    let m = [mat::COAL, 0, 0];
    let mut tri = |p: [Vec3; 3], n: Vec3| {
        let k = b.pos.len() as u32;
        p.iter().for_each(|p| b.vertex(*p, n, m, [0.0; 2], 0.45, 0.0));
        b.idx.extend([k, k + 1, k + 2]);
    };
    // corpo a fuso: becco, spalle, coda
    let (beak, tail) = (on(0.0, 0.03, 0.30), on(0.0, 0.0, -0.20));
    let ring = [(0.07, 0.0), (0.0, 0.08), (-0.07, 0.0), (0.0, -0.07)].map(|(x, y)| on(x, y, 0.05));
    for k in 0..4 {
        let (p, q) = (ring[k], ring[(k + 1) % 4]);
        let n = ((p + q) * 0.5 - on(0.0, 0.0, 0.05)).normalize_or(Vec3::Y);
        tri([p, q, beak], n);
        tri([q, p, tail], n);
    }
    tri([on(0.0, 0.01, -0.12), on(-0.09, 0.0, -0.38), on(0.09, 0.0, -0.38)], u);
    // ali: braccio e mano, che piega in ritardo
    for s in [-1.0f32, 1.0] {
        let (a, c) = (wing * 0.75 * open, (wing * 0.75 - 0.45 * (1.0 - wing.abs())) * open);
        let arm = 0.08 + 0.24 * open;
        let e = vec2(arm * a.cos(), arm * a.sin());
        let hand = 0.05 + 0.36 * open;
        let t = e + vec2(hand * c.cos(), hand * c.sin());
        let n = (u - r * s * a.sin()).normalize();
        let (root, back) = (on(s * 0.05, 0.05, 0.13), on(s * 0.05, 0.05, -0.12));
        let (wrist, trail) = (on(s * e.x, 0.05 + e.y, 0.17 * open), on(s * e.x, 0.05 + e.y, -0.16));
        let tip = on(s * t.x, 0.05 + t.y, -0.10 - 0.18 * (1.0 - open));
        tri([root, back, wrist], n);
        tri([wrist, back, trail], n);
        tri([wrist, trail, tip], n);
    }
}

/// Un corpo di pelo: un tubo gonfiato, con ciocche se è lana.
fn pelt(w: &mut Work, path: &[(Vec3, f32)], n: usize, m: u8, shag: f32) {
    let from = w.b.pos.len();
    w.limb(path, n, m, 0.0, 0.47);
    for i in from..w.b.pos.len() {
        let (p, d) = (Vec3::from(w.b.pos[i]), Vec3::from(w.b.nor[i]));
        let k = lump(vec2(p.x * 1.3 + p.y, p.z + p.y * 0.4) * 11.0, 7) - 0.5;
        w.b.pos[i] = (p + d * k * shag).to_array();
        w.b.nor[i] = (d + vec3(0.6, 0.4, 0.8) * k * shag * 9.0).normalize_or(d).to_array();
    }
}
/// Le tre superfici di una bestia: corpo, testa col collo (zero alla spalla), zampa (zero all'anca). Guardano verso -z.
fn forms(b: Breed) -> [Mesh; 3] {
    let v = vec3;
    let done = |f: &dyn Fn(&mut Work)| {
        let mut w = Work::at(0);
        f(&mut w);
        // il pelo dei cervi è pelle schiarita, senza arrivare a metà: oltre, prende la trama dell'intonaco
        if b == Breed::Deer {
            for (c, u) in w.b.col.iter_mut().zip(&mut w.b.uv).filter(|(c, _)| c[0] == super::mesh::id(mat::HIDE)) {
                c[1] = super::mesh::id(mat::PLASTER);
                u[0] = 0.22;
            }
        }
        if b == Breed::Sheep {
            for (c, u) in w.b.col.iter_mut().zip(&mut w.b.uv).filter(|(c, _)| c[0] == super::mesh::id(mat::PLASTER_C)) {
                c[1] = super::mesh::id(mat::PLASTER);
                u[0] = 0.40;
            }
        }
        w.done()
    };
    let cap = |w: &mut Work, a: Vec3, b: Vec3, r: f32, s: f32, m: u8| w.limb(&[(a, r), (a.lerp(b, 0.5), (r + s) * 0.52), (b, s)], 8, m, 0.0, 0.46);
    match b {
        Breed::Sheep => {
            let body = done(&|w| {
                let p = [(-0.56, 0.02), (-0.52, 0.16), (-0.38, 0.25), (-0.12, 0.29), (0.18, 0.30), (0.42, 0.26), (0.54, 0.16), (0.58, 0.02)];
                pelt(w, &p.map(|(z, r)| (v(0.0, 0.66 + 0.02 * (z * 5.0f32).cos(), z), r)), 22, mat::PLASTER_C, 0.075);
                pelt(w, &[(v(0.0, 0.66, 0.55), 0.05), (v(0.0, 0.52, 0.62), 0.045), (v(0.0, 0.42, 0.62), 0.01)], 8, mat::PLASTER_C, 0.02);
            });
            let head = done(&|w| {
                pelt(w, &[(v(0.0, -0.04, 0.10), 0.17), (v(0.0, 0.04, -0.08), 0.15), (v(0.0, 0.10, -0.20), 0.11), (v(0.0, 0.12, -0.26), 0.03)], 14, mat::PLASTER_C, 0.05);
                w.limb(&[(v(0.0, 0.10, -0.16), 0.085), (v(0.0, 0.06, -0.28), 0.082), (v(0.0, -0.02, -0.40), 0.058), (v(0.0, -0.06, -0.46), 0.02)], 10, mat::LEATHER, 0.0, 0.46);
                for s in [-1.0, 1.0] {
                    w.leaf(v(s * 0.07, 0.11, -0.20), v(s, -0.15, 0.1).normalize(), Vec3::Y, 0.15, 0.035, Vec3::Y, [mat::LEATHER, 0, 0], 0.0, 0.45);
                }
            });
            [body, head, done(&|w| cap(w, Vec3::Y * 0.02, v(0.0, -0.50, 0.0), 0.055, 0.032, mat::LEATHER))]
        }
        Breed::Goat => {
            let body = done(&|w| {
                let p = [(-0.50, 0.02), (-0.46, 0.13), (-0.30, 0.20), (0.0, 0.225), (0.25, 0.215), (0.42, 0.15), (0.48, 0.02)];
                pelt(w, &p.map(|(z, r)| (v(0.0, 0.72, z), r)), 18, mat::PLASTER, 0.03);
                w.limb(&[(v(0.0, 0.80, 0.44), 0.035), (v(0.0, 0.93, 0.52), 0.03), (v(0.0, 0.96, 0.56), 0.005)], 6, mat::PLASTER, 0.0, 0.46);
            });
            let head = done(&|w| {
                w.limb(&[(v(0.0, -0.10, 0.10), 0.13), (v(0.0, 0.10, -0.06), 0.09), (v(0.0, 0.22, -0.14), 0.08), (v(0.0, 0.26, -0.18), 0.03)], 10, mat::PLASTER, 0.0, 0.46);
                w.limb(&[(v(0.0, 0.24, -0.12), 0.075), (v(0.0, 0.20, -0.26), 0.068), (v(0.0, 0.12, -0.38), 0.045), (v(0.0, 0.09, -0.42), 0.01)], 10, mat::PLASTER, 0.0, 0.46);
                // la barba e le corna all'indietro
                w.limb(&[(v(0.0, 0.10, -0.33), 0.03), (v(0.0, -0.04, -0.33), 0.004)], 5, mat::HAY, 0.0, 0.46);
                for s in [-1.0, 1.0] {
                    w.limb(&[(v(s * 0.035, 0.29, -0.14), 0.026), (v(s * 0.06, 0.42, -0.06), 0.020), (v(s * 0.10, 0.45, 0.08), 0.004)], 6, mat::BONE, 0.0, 0.46);
                    w.leaf(v(s * 0.06, 0.25, -0.13), v(s, -0.2, 0.2).normalize(), Vec3::Y, 0.15, 0.03, Vec3::Y, [mat::PLASTER, 0, 0], 0.0, 0.45);
                }
            });
            [body, head, done(&|w| cap(w, Vec3::Y * 0.02, v(0.0, -0.58, 0.0), 0.055, 0.026, mat::PLASTER))]
        }
        Breed::Deer => {
            let body = done(&|w| {
                let p = [(-0.66, 0.02), (-0.60, 0.17), (-0.40, 0.25), (-0.05, 0.235), (0.30, 0.225), (0.56, 0.20), (0.68, 0.11), (0.72, 0.02)];
                pelt(w, &p.map(|(z, r)| (v(0.0, 1.08 - 0.03 * z, z), r)), 18, mat::HIDE, 0.012);
                w.limb(&[(v(0.0, 1.14, 0.66), 0.05), (v(0.0, 1.06, 0.76), 0.035), (v(0.0, 1.0, 0.77), 0.004)], 6, mat::PLASTER_C, 0.0, 0.46);
            });
            let head = done(&|w| {
                w.limb(&[(v(0.0, -0.14, 0.14), 0.20), (v(0.0, 0.12, -0.08), 0.13), (v(0.0, 0.36, -0.22), 0.095), (v(0.0, 0.50, -0.28), 0.085), (v(0.0, 0.55, -0.30), 0.02)], 12, mat::HIDE, 0.0, 0.46);
                w.limb(&[(v(0.0, 0.50, -0.22), 0.085), (v(0.0, 0.47, -0.40), 0.070), (v(0.0, 0.41, -0.56), 0.044), (v(0.0, 0.39, -0.61), 0.01)], 10, mat::HIDE, 0.0, 0.46);
                for s in [-1.0f32, 1.0] {
                    w.leaf(v(s * 0.06, 0.55, -0.24), v(s, 0.5, 0.2).normalize(), Vec3::Z, 0.18, 0.045, Vec3::Y, [mat::HIDE, 0, 0], 0.0, 0.45);
                    // il palco: una stanga e tre punte
                    let beam = [v(s * 0.04, 0.57, -0.26), v(s * 0.20, 0.78, -0.12), v(s * 0.30, 1.00, -0.14), v(s * 0.26, 1.18, -0.26)];
                    w.limb(&[(beam[0], 0.026), (beam[1], 0.022), (beam[2], 0.016), (beam[3], 0.004)], 6, mat::BONE, 0.0, 0.46);
                    for (a, tip) in [(beam[0].lerp(beam[1], 0.3), v(s * 0.10, 0.76, -0.44)), (beam[1], v(s * 0.24, 0.98, -0.36)), (beam[2], v(s * 0.46, 1.14, -0.14))] {
                        w.limb(&[(a, 0.018), (a.lerp(tip, 0.6) - Vec3::Y * 0.03, 0.013), (tip, 0.003)], 5, mat::BONE, 0.0, 0.46);
                    }
                }
            });
            [body, head, done(&|w| w.limb(&[(Vec3::Y * 0.04, 0.085), (v(0.0, -0.36, 0.03), 0.050), (v(0.0, -0.55, -0.01), 0.034), (v(0.0, -0.98, 0.0), 0.024)], 7, mat::HIDE, 0.0, 0.46))]
        }
    }
}
/// Le ali di chi va in cielo (questa è la destra) e l'aureola: uguali per tutte.
fn blessed() -> [Mesh; 3] {
    let wing = |s: f32| {
        let mut w = Work::at(0);
        let v = |x: f32, y: f32, z: f32| vec3(s * x, y, z);
        let m = [mat::PLASTER_C, 0, 0];
        w.limb(&[(Vec3::ZERO, 0.045), (v(0.26, 0.20, -0.06), 0.040), (v(0.50, 0.26, 0.02), 0.014)], 7, mat::PLASTER_C, 0.0, 0.47);
        // penne lunghe a ventaglio, e sopra una fila corta
        for (n, long, up) in [(8, 0.62, 0.0), (6, 0.32, 0.02)] {
            for k in 0..n {
                let t = (k as f32 + 0.5) / n as f32;
                let at = v(0.06 + 0.44 * t, 0.07 + 0.19 * t.sqrt() + up, 0.02 - 0.05 * t);
                let dir = v((-0.15 + 1.25 * t * t).sin(), 0.18 * t, 1.0 - 0.75 * t).normalize();
                w.leaf(at, dir, Vec3::Y, long * (0.75 + 0.45 * t), 0.075, Vec3::Y, m, 0.0, 0.48);
            }
        }
        w.done()
    };
    let mut h = Work::at(0);
    let hoop: Vec<(Vec3, f32)> = (0..=28).map(|k| Vec2::from_angle(k as f32 / 28.0 * TAU)).map(|p| (vec3(p.x, 0.0, p.y) * 0.21, 0.022)).collect();
    h.limb(&hoop, 7, mat::HALO, 0.0, 0.5);
    [wing(1.0), wing(-1.0), h.done()]
}
/// Dove si attaccano testa e zampe: altezza e distanza della spalla, altezza dell'anca, mezza larghezza, avanti e dietro.
fn joints(b: Breed) -> (Vec3, f32, f32, f32) {
    match b {
        Breed::Sheep => (vec3(0.0, 0.78, -0.46), 0.50, 0.13, 0.34),
        Breed::Goat => (vec3(0.0, 0.82, -0.42), 0.58, 0.10, 0.32),
        Breed::Deer => (vec3(0.0, 1.18, -0.50), 0.98, 0.12, 0.46),
    }
}

/// Quanto indietro stanno le ali, e quanto è alta la testa sopra il suo attacco.
fn z_wing(b: Breed) -> f32 {
    if b == Breed::Deer { -0.30 } else { -0.16 }
}
fn crown(b: Breed) -> f32 {
    match b {
        Breed::Sheep => 0.17,
        Breed::Goat => 0.42,
        Breed::Deer => 1.0,
    }
}

/// Come sta una bestia in questo istante.
struct Stance {
    root: Transform,
    head: Transform,
    phase: f32,
    run: f32,
    fall: f32,
    /// Quanto sono aperte le ali di chi sale in cielo, 0..1.
    holy: f32,
}
fn stance(sim: &World, k: usize, alpha: f32, breed: Breed) -> Stance {
    let b: &Beast = &sim.fauna.beasts[k];
    let (neck, ..) = joints(breed);
    let own = hash3(IVec3::new(k as i32, 1, 1), 3);
    let size = 0.90 + 0.22 * own;
    let run = (b.speed / 5.0).min(1.0);
    let now = sim.time - crate::sim::DT * (1.0 - alpha);
    let phase = b.gait / (if breed == Breed::Deer { 2.6 } else { 1.5 }) * TAU;
    let bound = run * (phase.sin().max(-0.2)) * if breed == Breed::Deer { 0.34 } else { 0.13 };
    let fall = if let Some((End::Bitten, t)) = b.down { (t / 0.45).min(1.0).powi(2) } else { 0.0 };
    let rise = if let Some((End::Risen, t)) = b.down { t - crate::sim::DT * (1.0 - alpha) } else { 0.0 };
    let holy = ((rise - 0.12) / 0.35).clamp(0.0, 1.0);
    // in alto si fa piccola e sparisce nella luce
    let size = size * ((RISE - rise) / 0.8).clamp(0.02, 1.0);
    let ahead = vec3(-b.yaw.sin(), 0.0, -b.yaw.cos());
    let tilt = sim.soil.slope(b.at).dot(ahead).atan() * (1.0 - fall);
    let flat_ = 1.0 + b.squash.0;
    let root = Transform::from_translation(b.prev.lerp(b.at, alpha) + Vec3::Y * (bound * (1.0 - fall) + 0.14 * fall * size + climb(rise.max(0.0))))
        .with_rotation(
            Quat::from_rotation_y(b.yaw + 0.9 * (rise - 0.35).max(0.0))
                * Quat::from_rotation_x(tilt + 0.42 * holy + 0.16 * run * (phase + 0.9).cos() * (1.0 - fall))
                * Quat::from_rotation_z(fall * PI * 0.48 * if own > 0.5 { 1.0 } else { -1.0 }),
        )
        // schiacciata si allarga, allungata si stringe: resta grande uguale
        .with_scale(vec3(size / flat_.sqrt(), size * flat_, size / flat_.sqrt()));
    // bruca finché è tranquilla; se guarda qualcuno tiene la testa su, poi corre
    let calm = 1.0 - (b.speed * 1.2).min(1.0);
    let eat = calm * ((now * 0.35 + own * 9.0).sin() * 2.5 + 0.8).clamp(0.0, 1.0) * (1.0 - fall) * if b.gaze || holy > 0.0 { 0.0 } else { 1.0 };
    let down = if breed == Breed::Sheep { 0.95 } else { 1.75 };
    let nod = 0.05 * (now * 5.0 + own * 9.0).sin() * eat;
    let head = Transform::from_translation(neck).with_rotation(Quat::from_rotation_x(-eat * down + nod + 0.9 * b.squash.0 - 0.35 * run + 0.5 * fall + 0.25 * holy));
    Stance { root, head, phase, run, fall, holy }
}
/// Dove batte la mano: il punto più vicino fra la testa e la schiena, e da che parte è fuori. Niente se non sta dando pacche.
pub fn scalp(sim: &World, alpha: f32) -> Option<(Vec3, Vec3)> {
    let (pet, breed) = (sim.fauna.pet.filter(|p| p.age < PAT)?, sim.fauna.breed?);
    let s = stance(sim, pet.beast, alpha, breed);
    let (brow, back) = match breed {
        Breed::Sheep => (vec3(0.0, 0.19, -0.16), 0.97),
        Breed::Goat => (vec3(0.0, 0.29, -0.23), 0.94),
        Breed::Deer => (vec3(0.0, 0.52, -0.44), 1.32),
    };
    let p = &sim.players[0];
    let from = p.pos + Vec3::Y * 1.45;
    let spots = [(s.root * s.head).transform_point(brow), s.root.transform_point(vec3(0.0, back, -0.30)), s.root.transform_point(vec3(0.0, back, 0.0)), s.root.transform_point(vec3(0.0, back, 0.35))];
    let at = spots.into_iter().min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))?;
    // la mano parte già sul pelo, poi si rialza: la prossima pacca la ributta giù
    let up = 0.17 * ((pet.age - 0.09) / 0.2).clamp(0.0, 1.0);
    Some((at + Vec3::Y * up, Vec3::Y))
}

#[derive(Default)]
pub struct Was {
    breed: Option<Breed>,
    birds: Option<Handle<Mesh>>,
    /// Per quanti corvi c'è posto nella mesh.
    room: usize,
}
#[allow(clippy::too_many_arguments)]
pub fn show(
    mut cmd: Commands,
    view: Res<View>,
    mats: Res<Mats>,
    (mut meshes, mut fluid): (ResMut<Assets<Mesh>>, ResMut<super::fluid::Fluid>),
    cam: Single<(&Transform, &Projection), (With<Cam>, Without<Part>)>,
    mut birds: Query<&mut Visibility, (With<Birds>, Without<Part>)>,
    mut parts: Query<(Entity, &Part, &mut Transform, &mut Visibility)>,
    mut was: Local<Was>,
) {
    let (sim, f) = (&view.sim, &view.sim.fauna);
    let eye = cam.0.translation;
    if was.breed != f.breed {
        was.breed = f.breed;
        parts.iter().for_each(|p| cmd.entity(p.0).despawn());
        if let Some(b) = f.breed {
            let [body, head, leg] = forms(b).map(|m| meshes.add(m));
            let [right, left, halo] = blessed().map(|m| meshes.add(m));
            for of in 0..BEASTS {
                let legs = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(z, x)| (What::Leg(z, x), &leg));
                for (what, m) in [(What::Body, &body), (What::Head, &head), (What::Wing(1.0), &right), (What::Wing(-1.0), &left), (What::Halo, &halo)].into_iter().chain(legs) {
                    cmd.spawn((Part { of, what }, Mesh3d(m.clone()), MeshMaterial3d(mats.0.clone()), Transform::default(), Visibility::Hidden, style::Stroke(false), super::lit()));
                }
            }
        }
        return;
    }
    let Some(breed) = f.breed else {
        birds.iter_mut().for_each(|mut v| _ = v.set_if_neq(Visibility::Hidden));
        return;
    };
    // ------------------------------------------------------------ corvi
    let t = sim.time - crate::sim::DT * (1.0 - view.alpha);
    let mut b = Buf::default();
    let land = |p: Vec3| sim.soil.on(p);
    // chi è fuori dall'inquadratura si simula e basta; non fanno ombra
    let frame = super::Sight::new(cam.0, cam.1, Vec3::Y);
    for o in &f.flocks {
        let c = o.prev.lerp(o.at, view.alpha);
        let far = c.distance(eye);
        if far > SEE || o.up == 0.0 && far > 150.0 {
            continue;
        }
        // lontano si ingrandiscono un poco: un puntino solo non lo legge nessuno
        let big = 1.35 + (far / 130.0).min(1.6);
        for k in o.left() {
            let p = o.bird(k, c, t, land);
            if !frame.sees(p, 2.5) {
                continue;
            }
            let q = o.bird(k, c + (o.at - o.prev) * 6.0, t + 0.1, land);
            let lift = o.lift(k);
            let h = |n| hash3(IVec3::new(k as i32, n, 8), o.seed);
            let v = q - p;
            if lift <= 0.0 {
                // a terra: becca, si guarda attorno, ogni tanto saltella
                let a = h(1) * TAU + ((t * 0.4 + h(2) * 9.0).floor() * 2.4).sin();
                let peck = ((t * 1.7 + h(3) * TAU).sin() * 3.0 - 1.6).clamp(0.0, 1.0);
                let f = vec3(a.cos(), 0.25 - 0.9 * peck, a.sin()).normalize();
                let hop = (((t * 0.9 + h(4) * 7.0).fract() - 0.88).max(0.0) * 26.0).sin().max(0.0) * 0.06;
                crow(&mut b, p + Vec3::Y * (0.14 + hop), f, Vec3::Y, -0.2, 0.0, 1.15);
                continue;
            }
            let climb = v.y > 0.12 || lift < 1.0;
            // salendo batte forte, in giro plana a tratti
            let glide = !climb && ((t * 0.5 + h(5) * TAU).sin() > 0.1);
            let beat = if glide { 0.18 } else { (t * (15.0 + 4.0 * h(6)) + h(7) * TAU).sin() };
            let f = v.normalize_or(Vec3::X);
            let lean = Vec3::Y + (c - p).with_y(0.0).normalize_or_zero() * 0.45;
            crow(&mut b, p, f, lean, beat, 1.0, big);
        }
    }
    for (p, t) in &f.risen {
        // sale in vite con le ali che battono piano
        let (p, a) = (*p + Vec3::Y * climb(*t), *t * 3.0);
        let small = ((RISE - t) / 0.8).clamp(0.02, 1.0);
        crow(&mut b, p, vec3(a.cos(), 0.7, a.sin()).normalize(), Vec3::Y, (t * 11.0).sin(), 1.0, 1.4 * small);
    }
    let some = !b.idx.is_empty();
    if some {
        // il posto cresce a scatti: chi avanza sta tutto in un punto e non si vede
        let n = b.pos.len();
        let need = (n / CROW).next_power_of_two().max(32);
        // girandosi il numero va su e giù: si stringe solo se ne avanza tanto
        if need > was.room || need * 4 < was.room {
            was.room = need;
        }
        let room = was.room * CROW;
        for _ in n..room {
            b.vertex(eye, Vec3::Y, [mat::COAL, 0, 0], [0.0; 2], 0.45, 0.0);
        }
        b.idx.extend(n as u32..room as u32);
    }
    match &was.birds {
        Some(h) if some => fluid.pour(&mut meshes, h, b.mesh().unwrap()),
        None if some => {
            let h = meshes.add(b.mesh().unwrap());
            cmd.spawn((Birds, Mesh3d(h.clone()), MeshMaterial3d(mats.6.clone()), NoFrustumCulling, NotShadowCaster, style::Stroke(false)));
            was.birds = Some(h);
        }
        _ => {}
    }
    birds.iter_mut().for_each(|mut v| _ = v.set_if_neq(if some { Visibility::Visible } else { Visibility::Hidden }));

    // ------------------------------------------------------------ bestie
    let mut near: Vec<(f32, usize)> = f.beasts.iter().enumerate().filter(|(_, b)| !matches!(b.down, Some((End::Crushed, _))) && !matches!(b.down, Some((End::Risen, t)) if t >= RISE)).map(|(k, b)| (b.at.distance(eye), k)).filter(|x| x.0 < NEAR).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (_, hip, wide, long) = joints(breed);
    for (_, part, mut at, mut seen) in &mut parts {
        let Some((_, k)) = near.get(part.of) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let b = &f.beasts[*k];
        let up = matches!(b.down, Some((End::Risen, _)));
        if matches!(part.what, What::Wing(_) | What::Halo) && !up {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        }
        seen.set_if_neq(Visibility::Inherited);
        // al galoppo le zampe davanti e dietro vanno a coppie, al passo in diagonale
        let Stance { root, head, phase, run, fall, holy } = stance(sim, *k, view.alpha, breed);
        let local = match part.what {
            What::Body => Transform::IDENTITY,
            What::Head => head,
            What::Wing(s) => {
                let beat = (t * 13.0).sin() * 0.55 + 0.25;
                Transform::from_xyz(s * wide * 0.7, breed.tall() * 1.22, z_wing(breed)).with_rotation(Quat::from_rotation_z(s * beat)).with_scale(Vec3::splat(0.05 + 1.25 * holy))
            }
            // sopra la testa, sempre in piano
            What::Halo => {
                let brow = head.transform_point(vec3(0.0, crown(breed), -0.18));
                Transform::from_translation(brow + Vec3::Y * (0.16 + 0.02 * (t * 4.0).sin())).with_scale(Vec3::splat(0.05 + holy))
            }
            What::Leg(z, x) => {
                let lag = if run > 0.5 { 1.2 * (z + 1.0) + 0.35 * x } else if z * x < 0.0 { 0.0 } else { PI };
                let swing = (phase + lag).sin() * (0.16 + 0.62 * run) * (b.speed * 3.0).min(1.0) * (1.0 - fall) + 0.35 * fall * z + holy * 0.45 * (t * 7.0 + z * 1.4 + x).sin();
                Transform::from_xyz(x * wide, hip, z * long).with_rotation(Quat::from_rotation_x(swing))
            }
        };
        *at = root * local;
    }
}
const _: () = assert!(BIRDS <= 32);

/// Lo spazio dei corvi sulla scheda si conta in corvi interi, e gli indici sono sempre gli stessi: vedi `fluid.rs`.
#[test]
fn ogni_corvo_ha_gli_stessi_vertici() {
    let mut b = Buf::default();
    for (k, open) in [0.0, 1.0, 1.0].into_iter().enumerate() {
        crow(&mut b, Vec3::X * k as f32, Vec3::Z, Vec3::Y, 0.4 * k as f32, open, 1.2);
        assert_eq!(b.pos.len(), (k + 1) * CROW);
    }
    assert!(b.idx.iter().enumerate().all(|(k, i)| k as u32 == *i));
}
