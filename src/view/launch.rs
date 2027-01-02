//! La partenza: sul pavimento della cupola si sceglie dove schiantarsi, la Colombina arriva lungo la navata come quella del
//! Duomo il giorno di Pasqua, la cupola si apre a petali e si esce dal tetto appesi a lei. Poi in zona si vola fino al punto
//! (`Leap::Dove` in `sim/miracle.rs`): qui stanno ciò che si vede e da dove lo si guarda.
use super::burst::{Cloud, rgb};
use super::flow::{Flow, Stage};
use super::scene::{Petal, Scene};
use super::skin::{Beam, Plain, veil};
use super::smith::Smith;
use super::{Look, Mats, View, duomo, hud, motion::span};
use crate::sim::depot::DOME;
use crate::sim::miracle::{FLIGHT, Leap, swoop};
use crate::sim::shift::Zone;
use crate::sim::voxel::mat;
use crate::sim::{ARENA, DT, Ev, Snd};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Quanto è larga la pianta della zona stesa sul vetro.
const WIDE: f32 = 13.2;
/// Quando la mano prende la Colombina, e quando la cupola è aperta.
const CATCH: f32 = 0.95;
/// Più vicino di così all'orlo di un nido non si atterra: lì sotto è scavato.
const CLEAR: f32 = 10.0;

#[derive(Component)]
pub enum Part {
    /// La pianta sul vetro.
    Chart,
    /// Il cerchio e la colonna sotto i piedi di chi sceglie.
    Ring,
    Column,
    /// La luce oltre la cupola.
    Sky,
    /// La lanterna in cima.
    Crown,
}
/// Ciò che vive anche in zona: la Colombina, il segno a terra.
#[derive(Component)]
pub enum Kept {
    Bird,
    Mark,
}

/// Dal pavimento della cupola alla zona, e ritorno.
pub fn ashore(p: Vec3) -> Vec2 {
    (vec2(p.x - DOME.0.x, p.z - DOME.0.z) * ARENA / WIDE).clamp(Vec2::splat(-ARENA + 14.0), Vec2::splat(ARENA - 14.0))
}
pub fn inked(p: Vec2) -> Vec3 {
    DOME.0 + vec3(p.x, 0.0, p.y) * WIDE / ARENA
}
/// Qui non si può cadere: quale nido lo impedisce.
pub fn barred(z: &Zone, p: Vec2) -> Option<&'static str> {
    z.nests.iter().find(|n| n.at.distance(p) < n.kind.plan().reach() + CLEAR).map(|n| n.kind.name())
}

/// La Colombina: un razzo d'oro a forma di colomba, il becco verso -z.
fn bird() -> Mesh {
    let mut s = Smith::default();
    let nose = Quat::from_rotation_x(-FRAC_PI_2);
    s.within(Transform::from_rotation(nose), |s| {
        // ventre, collo, testa, becco
        let body = [(0.0, -0.72), (0.07, -0.70), (0.15, -0.45), (0.235, -0.10), (0.24, 0.15), (0.17, 0.40), (0.115, 0.52), (0.145, 0.64), (0.13, 0.76), (0.05, 0.86), (0.0, 1.02)];
        let shape: Vec<Vec2> = body.iter().rev().map(|(r, y)| vec2(*r, *y)).collect();
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), 28, true, 0.0, mat::GILT);
        for x in [-1.0f32, 1.0] {
            s.bx(vec3(x * 0.125, 0.69, 0.055), vec3(0.025, 0.030, 0.030), 0.01, mat::HALO);
            // i due razzi sotto le ali, con la miccia
            s.rod(vec3(x * 0.27, -0.66, -0.13), vec3(x * 0.27, 0.22, -0.13), 0.085, 16, mat::STRIPE);
            s.rod(vec3(x * 0.27, 0.22, -0.13), vec3(x * 0.27, 0.34, -0.13), 0.055, 14, mat::BRASS);
            s.rod(vec3(x * 0.27, -0.78, -0.13), vec3(x * 0.27, -0.66, -0.13), 0.105, 16, mat::BRASS);
            for y in [-0.45f32, 0.05] {
                s.rod(vec3(x * 0.27, y, -0.13), vec3(x * 0.27, y + 0.05, -0.13), 0.097, 16, mat::BRASS);
            }
            // le ali, penna per penna, tirate indietro
            for k in 0..8 {
                let u = k as f32 / 7.0;
                let root = vec3(x * (0.17 + 0.50 * u), 0.32 - 0.16 * u, 0.06 + 0.10 * u);
                let way = vec3(x * (0.25 + 0.75 * u), -1.0 + 0.45 * u, 0.02).normalize();
                let long = 0.52 + 0.50 * u;
                let tip = root + way * long;
                s.blade(&[(root, 0.055), (root + way * long * 0.5, 0.085), (root + way * long * 0.85, 0.060), (tip, 0.006)], Vec3::Z, 0.022, if k % 2 == 0 { mat::GILT } else { mat::BRASS });
            }
            s.rod(vec3(x * 0.14, 0.36, 0.05), vec3(x * 0.72, 0.18, 0.17), 0.055, 12, mat::GILT);
        }
        // la coda a ventaglio
        for k in -3..=3 {
            let way = vec3(k as f32 * 0.16, -1.0, 0.04).normalize();
            let root = vec3(k as f32 * 0.03, -0.58, 0.02);
            s.blade(&[(root, 0.04), (root + way * 0.34, 0.075), (root + way * 0.52, 0.05), (root + way * 0.56, 0.006)], Vec3::Z, 0.018, mat::GILT);
        }
        // la maniglia sotto il petto: ci si appende a questa
        s.wire(&[vec3(0.0, 0.34, -0.17), vec3(0.0, 0.30, -0.34), vec3(0.0, 0.02, -0.36), vec3(0.0, -0.06, -0.20)], 0.025, 10, mat::BRASS);
    });
    s.done()
}
fn ring(r: f32, w: f32) -> Mesh {
    let mut s = Smith::default();
    let p = [vec2(r - w, 0.0), vec2(r + w, 0.0), vec2(r + w, 0.05), vec2(r - w, 0.05), vec2(r - w, 0.0)];
    s.turn(Vec3::ZERO, &p, (0.0, TAU), 48, true, 0.0, mat::HALO);
    for k in 0..4 {
        let d = Quat::from_rotation_y(k as f32 * FRAC_PI_2) * Vec3::Z;
        s.rod(d * (r + w) + Vec3::Y * 0.025, d * (r * 1.45) + Vec3::Y * 0.025, w * 0.7, 6, mat::HALO);
    }
    s.done()
}

/// Il cielo oltre la cupola: bianco al centro, poi oro, poi azzurro, a raggi come quelli dell'affresco.
fn glory() -> Vec<u8> {
    let n = 256;
    (0..n * n).flat_map(|i| {
        let p = (vec2((i % n) as f32, (i / n) as f32) + 0.5) / n as f32 * 2.0 - 1.0;
        let (r, a) = (p.length() * 3.2, p.y.atan2(p.x));
        let ray = ((a * 12.0).sin() > 0.0) as u8 as f32;
        let edge = r + 0.10 * ray;
        let c = if edge < 0.16 { vec3(255.0, 246.0, 214.0) } else if edge < 0.42 { vec3(248.0, 214.0, 132.0) } else if edge < 0.80 { vec3(224.0, 166.0, 74.0) } else { vec3(70.0, 112.0, 158.0).lerp(vec3(96.0, 140.0, 180.0), ray) };
        [c.x as u8, c.y as u8, c.z as u8, 255]
    }).collect()
}

pub fn build(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>, plain: &mut Assets<Plain>, images: &mut Assets<Image>, mats: &Mats) {
    let skin = MeshMaterial3d(mats.0.clone());
    let lie = Quat::from_rotation_x(-FRAC_PI_2);
    let map = plain.add(veil(StandardMaterial { unlit: true, ..default() }));
    cmd.spawn((Scene, Part::Chart, Mesh3d(meshes.add(Circle::new(WIDE).mesh().resolution(96))), MeshMaterial3d(map), NotShadowCaster, Visibility::Hidden, Transform::from_translation(DOME.0 + Vec3::Y * 0.015).with_rotation(lie)));
    cmd.spawn((Scene, Part::Ring, Mesh3d(meshes.add(ring(0.55, 0.035))), skin.clone(), NotShadowCaster, Visibility::Hidden, Transform::default()));
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24).without_caps());
    let glow = beams.add(Beam { color: vec4(1.0, 0.62, 0.20, 0.0) * 0.30 });
    cmd.spawn((Scene, Part::Column, Mesh3d(tube), MeshMaterial3d(glow), NotShadowCaster, Visibility::Hidden, Transform::default()));
    // oltre la cupola c'è solo luce
    let sky = plain.add(veil(StandardMaterial { unlit: true, base_color: Color::linear_rgb(2.0, 2.0, 2.0), base_color_texture: Some(images.add(super::ui::sheet(glory(), 256))), cull_mode: None, double_sided: true, ..default() }));
    cmd.spawn((Scene, Part::Sky, Mesh3d(meshes.add(Circle::new(260.0).mesh().resolution(48))), MeshMaterial3d(sky), NotShadowCaster, Visibility::Hidden, Transform::from_xyz(DOME.0.x, 120.0, DOME.0.z).with_rotation(lie)));
    cmd.spawn((Scene, Part::Crown, Mesh3d(meshes.add(duomo::crown())), skin, Transform::default()));
}

/// La pianta che si stende sul vetro quando la missione è scelta, e il segno sotto i piedi.
#[allow(clippy::type_complexity)]
pub fn scope(
    time: Res<Time>,
    flow: Res<Flow>,
    chart: Res<hud::Chart>,
    mut board: ResMut<super::board::Board>,
    view: Res<View>,
    mut plain: ResMut<Assets<Plain>>,
    mut beams: ResMut<Assets<Beam>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&MeshMaterial3d<Plain>>, Option<&MeshMaterial3d<Beam>>)>,
    mut open: Local<f32>,
) {
    let dt = time.delta_secs();
    let on = flow.scope && flow.stage == Stage::Depot && chart.ready(&flow.zone);
    *open = (*open + if on { dt / 0.55 } else { -dt / 0.25 }).clamp(0.0, 1.0);
    if board.covered != (*open > 0.35) {
        board.covered = *open > 0.35;
    }
    let t = (flow.stage == Stage::Drop && !flow.range).then_some(flow.t);
    let p = &view.sim.players[0];
    let here = ashore(p.pos);
    let no = barred(&flow.zone, here).is_some();
    for (part, mut at, mut seen, map, glow) in &mut parts {
        let shown = match part {
            Part::Chart => {
                if *open > 0.0
                    && let Some(h) = map
                    && plain.get(&h.0).is_some_and(|m| m.base.base_color_texture.as_ref() != Some(&chart.image))
                    && let Some(mut m) = plain.get_mut(&h.0)
                {
                    m.base.base_color_texture = Some(chart.image.clone());
                    m.base.base_color = Color::linear_rgb(1.6, 1.6, 1.6);
                }
                // si srotola dal centro
                let k = 1.0 - (1.0 - *open).powi(3);
                at.scale = Vec3::splat(k.max(0.001));
                *open > 0.0
            }
            Part::Ring => {
                *at = Transform::from_translation(inked(here).with_y(0.03)).with_rotation(Quat::from_rotation_y(time.elapsed_secs() * 0.9)).with_scale(Vec3::splat(1.0 + 0.06 * (time.elapsed_secs() * 5.0).sin()));
                *open > 0.5
            }
            Part::Column => {
                *at = Transform::from_translation(inked(here).with_y(4.0)).with_scale(vec3(0.42, 8.0, 0.42));
                if let Some(mut b) = glow.and_then(|g| beams.get_mut(&g.0)) {
                    b.color = if no { vec4(1.0, 0.08, 0.02, 0.0) * 0.40 } else { vec4(1.0, 0.62, 0.20, 0.0) * 0.26 };
                }
                *open > 0.5
            }
            Part::Sky => {
                at.translation.y = (p.pos.y + 90.0).max(120.0);
                t.is_some()
            }
            Part::Crown => {
                let u = (t.unwrap_or(0.0) - 0.55).max(0.0);
                let mid = DOME.0 + Vec3::Y * (duomo::SPRING + duomo::rise());
                let q = Quat::from_euler(EulerRot::XYZ, u * 1.7, u * 2.3, u * 0.9);
                // la prima a saltare via, di lato
                *at = Transform::from_translation(mid - q * mid + vec3(26.0 * u, 46.0 * u - 5.0 * u * u, -18.0 * u)).with_rotation(q);
                true
            }
        };
        seen.set_if_neq(if shown { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// Gli spicchi della cupola si aprono in fuori, uno dietro l'altro, attorno al tamburo.
pub fn petals(flow: Res<Flow>, mut all: Query<(&Petal, &mut Transform)>) {
    let t = if flow.stage == Stage::Drop && !flow.range { flow.t } else { 0.0 };
    for (p, mut at) in &mut all {
        // ogni spicchio scatta, passa il segno e torna
        let u = ((t - 0.60 - 0.045 * (p.0 * 3 % 8) as f32) / 0.95).clamp(0.0, 1.0);
        let v = u - 1.0;
        let k = if u <= 0.0 { 0.0 } else { 1.0 + 1.9 * v * v * v + 0.9 * v * v };
        let side = duomo::side(DOME, p.0);
        let (pin, axis) = (side * vec3(0.0, duomo::SPRING, 0.0), side.rotation * Vec3::X);
        let q = Quat::from_axis_angle(axis, -1.28 * k);
        at.set_if_neq(Transform::from_translation(pin - q * pin).with_rotation(q));
    }
}

/// La partenza sotto la cupola: chi gioca lo muove lei, finché la zona non è pronta.
pub fn leave(time: Res<Time>, flow: Res<Flow>, mut view: ResMut<View>, mut cloud: ResMut<Cloud>, mut look: ResMut<Look>, mut from: Local<Vec3>, mut was: Local<f32>) {
    if flow.stage != Stage::Drop || flow.range {
        *was = 0.0;
        return;
    }
    let (dt, t) = (time.delta_secs().min(0.05), flow.t);
    let view = &mut *view;
    let p = &mut view.sim.players[0];
    let first = *was == 0.0;
    if first {
        *from = p.pos;
        // la faccia alla navata: da lì arriva la Colombina
    }
    let past = |k: f32| *was < k && t >= k;
    let u = (t - CATCH).max(0.0);
    // su come un tappo: cento metri in un paio di secondi, e al centro per passare dall'occhio
    let high = if u < 1.15 { 27.0 * u * u } else { 27.0 * 1.15 * 1.15 + 62.0 * (u - 1.15) };
    let mid = from.lerp(DOME.0, span(u, 0.05, 0.75));
    p.pos = mid.with_y(from.y + high);
    (p.prev, p.vel, p.air, p.grounded) = (p.pos, Vec3::ZERO, 1.0, false);
    p.leap = (u > 0.0).then(|| Leap::Dove { from: p.pos - Vec3::Y * 50.0, to: p.pos + Vec3::Y * 50.0, first: p.pos, t: FLIGHT * 0.5, holes: 0 });
    let at = p.pos;
    let mut say = |s: Snd, at: Vec3, v: f32| view.pending.push(Ev::Sound(s, at, v));
    if first {
        say(Snd::Bell, *from + Vec3::Y * 9.0, 1.3);
        say(Snd::Whoosh, *from + Vec3::Z * 20.0, 1.2);
    }
    if past(0.55) {
        say(Snd::Boom, DOME.0 + Vec3::Y * 30.0, 0.8);
        look.shake(0.5);
    }
    if past(0.62) {
        say(Snd::Winch, DOME.0 + Vec3::Y * 20.0, 1.4);
        // la polvere dei secoli viene giù dal tamburo
        for k in 0..28 {
            let a = k as f32 * TAU / 28.0;
            let d = vec3(a.cos(), 0.0, a.sin());
            let v = d * -1.5 - Vec3::Y * (2.0 + 3.0 * cloud.r());
            cloud.smoke(DOME.0 + d * (DOME.1 - 1.0) + Vec3::Y * duomo::SPRING, v, 3.2, 1.8, vec4(0.62, 0.54, 0.42, 0.55));
        }
    }
    if past(CATCH) {
        say(Snd::Metal, at, 1.2);
        say(Snd::Boom, at, 0.7);
        say(Snd::Flame, at, 1.4);
        look.shake(0.7);
        cloud.ring(*from + Vec3::Y * 0.1, Vec3::Y, 7.0, 0.5, vec4(3.0, 2.0, 0.8, 1.0));
        cloud.sparks(at + Vec3::Y * 2.0, Vec3::NEG_Y, 40, 9.0, 7.0, vec4(6.0, 3.4, 1.0, 1.0));
        for k in 0..14 {
            let a = k as f32 * TAU / 14.0;
            cloud.smoke(*from + Vec3::Y * 0.3, vec3(a.cos(), 0.12, a.sin()) * 7.0, 2.2, 1.1, vec4(0.66, 0.58, 0.46, 0.6));
        }
    }
    if u > 0.0 && (t / 0.28) as u32 != (*was / 0.28) as u32 {
        say(Snd::Whoosh, at, 1.0);
    }
    *was = t.max(dt * 0.01);
}

/// Dov'è la Colombina prima che la si prenda, e da che parte va.
fn coming(from: Vec3, t: f32) -> (Vec3, Vec3) {
    let hand = from + Vec3::Y * 2.55;
    let at = |k: f32| {
        let (a, b) = (DOME.0 + vec3(0.0, 9.5, 46.0), hand + vec3(-2.2, 3.4, 10.0));
        a * (1.0 - k) * (1.0 - k) + b * 2.0 * k * (1.0 - k) + hand * k * k
    };
    let k = (t / CATCH).clamp(0.0, 1.0);
    (at(k), (at(k + 0.01) - at(k - 0.01)).normalize_or(Vec3::NEG_Z))
}
/// Dov'è chi vola adesso, e verso dove va.
pub fn course(l: &Leap, late: f32) -> Option<(Vec3, Vec3)> {
    let Leap::Dove { from, to, t, .. } = l else { return None };
    let k = ((t - late) / FLIGHT).clamp(0.0, 0.995);
    Some((swoop(*from, *to, k), (swoop(*from, *to, k + 0.005) - swoop(*from, *to, k)).normalize_or(Vec3::NEG_Y)))
}

/// La Colombina coi suoi fuochi, e il segno a terra di dove si cade.
#[allow(clippy::too_many_arguments)]
pub fn show(
    mut cmd: Commands,
    time: Res<Time>,
    flow: Res<Flow>,
    view: Res<View>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cloud: ResMut<Cloud>,
    mut kept: Query<(&Kept, &mut Transform, &mut Visibility)>,
    mut begun: Local<bool>,
    mut floor: Local<Vec3>,
) {
    if !*begun {
        *begun = true;
        let skin = MeshMaterial3d(mats.0.clone());
        cmd.spawn((Kept::Bird, Mesh3d(meshes.add(bird())), skin.clone(), Visibility::Hidden, Transform::default()));
        cmd.spawn((Kept::Mark, Mesh3d(meshes.add(ring(4.5, 0.22))), skin, NotShadowCaster, Visibility::Hidden, Transform::default()));
        return;
    }
    let p = &view.sim.players[0];
    let hub = flow.stage == Stage::Drop && !flow.range;
    if !hub && flow.stage == Stage::Depot {
        *floor = p.pos;
    }
    let late = (1.0 - view.alpha) * DT;
    let held = p.leap.as_ref().and_then(|l| course(l, if hub { 0.0 } else { late })).map(|(at, d)| {
        let at = if hub { p.pos } else { at };
        // sta sopra il pugno: la posa la tiene a due metri e mezzo dai piedi, lungo la corsa
        (at + Vec3::Y * 1.15 + d * 1.62, d)
    });
    let bird = held.or_else(|| hub.then(|| coming(*floor, flow.t)));
    for (k, mut at, mut seen) in &mut kept {
        let on = match k {
            Kept::Bird => bird.map(|(p, d)| {
                let up = if d.y.abs() > 0.97 { Vec3::Z } else { Vec3::Y };
                let roll = Quat::from_rotation_z(0.10 * (time.elapsed_secs() * 9.0).sin());
                Transform::from_translation(p).looking_to(d, up) * Transform::from_rotation(roll)
            }),
            Kept::Mark => match p.leap {
                Some(Leap::Dove { to, .. }) if !hub => Some(Transform::from_translation(to + Vec3::Y * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, view.sim.soil.normal(to)) * Quat::from_rotation_y(time.elapsed_secs()))),
                _ => None,
            },
        };
        seen.set_if_neq(if on.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(t) = on {
            *at = t;
        }
    }
    let Some((at, d)) = bird else { return };
    // due getti di fuoco, scintille d'oro, e il fumo che resta a segnare la strada
    let hot = if hub { 0.55 } else if held.is_some() { 1.0 } else { 0.5 };
    let side = d.cross(if d.y.abs() > 0.97 { Vec3::Z } else { Vec3::Y }).normalize();
    for x in [-0.27f32, 0.27] {
        let tail = at - d * 0.85 + side * x;
        let v = -d * (9.0 + 6.0 * cloud.r()) + cloud.s();
        cloud.fire(tail, v, 0.75 * hot, 0.26, rgb(0xffb040, 3.4));
        let v = -d * 2.0 + cloud.s() * 0.6;
        cloud.smoke(tail - d * 0.8, v, 1.5 * hot, 1.5, vec4(0.80, 0.74, 0.64, 0.45));
    }
    cloud.sparks(at - d * 0.9, -d, 3, 10.0, 3.0, vec4(6.0, 3.6, 1.2, 1.0));
}

/// Da dove si guarda la partenza.
pub fn watch(t: f32, me: Vec3) -> Transform {
    let u = (t - CATCH).max(0.0);
    // ai piedi di chi aspetta, verso la navata; poi si resta un attimo a terra a guardarlo salire, e gli si va dietro
    let chase = span(u, 0.10, 0.95);
    let low = vec3(me.x + 2.7, 0.75, me.z - 4.4);
    let tail = me + vec3(3.4, -3.4, -3.6);
    let at = low.lerp(tail, chase);
    let to = me + Vec3::Y * (1.9 + 2.0 * span(t, 0.2, CATCH) + 2.2 * span(u, 0.0, 0.5));
    let d = (to - at).normalize();
    // girata con imbardata e beccheggio: guardando in su a piombo non si capovolge
    Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, (-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin(), 0.0))
}
/// Dietro alla Colombina in zona: si vede chi è appeso e, davanti, dove si finisce.
pub fn chase(at: Vec3, d: Vec3) -> Transform {
    let flat = d.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let from = at - d * 7.2 + Vec3::Y * 2.4 + flat.cross(Vec3::Y) * 1.1;
    Transform::from_translation(from).looking_at(at + d * 16.0, flat.lerp(Vec3::Y, 0.5))
}

#[test]
fn la_pianta_sul_pavimento_torna() {
    for p in [vec2(40.0, -120.0), vec2(-200.0, 10.0), Vec2::ZERO] {
        assert!(ashore(inked(p)).distance(p) < 0.01);
    }
    assert!(ashore(DOME.0 + Vec3::X * 90.0).x < ARENA - 10.0);
}
