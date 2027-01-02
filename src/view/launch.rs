//! Il Tuffo: scelta la missione l'angelo si alza in volo sulla miniatura, si butta di testa, rimpicciolisce finché la mappa
//! diventa il mondo vero, e da lì la simulazione lo fa cadere dove guarda (`Leap::Fall` in `sim/miracle.rs`). Qui stanno la
//! parte sotto la cupola, da dove si guarda, e il segno a terra che dice dove si finisce e quando aprire le ali.
use super::burst::Cloud;
use super::flow::{Flow, Stage};
use super::relief::Relief;
use super::scene::Scene;
use super::skin::Beam;
use super::smith::Smith;
use super::{Look, Mats, View, duomo, motion::span};
use crate::sim::depot::DOME;
use crate::sim::miracle::{BRINK, Leap, SKY};
use crate::sim::voxel::mat;
use crate::sim::{ARENA, Ev, Player, Snd};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Quanto è larga la pianta della zona stesa sul vetro.
pub const WIDE: f32 = 13.2;
/// Quanto in alto si sta sopra la miniatura, e quanto ci si mette a salirci.
const HOVER: f32 = 7.4;
const RISE: f32 = 0.75;
/// Il Tuffo sotto la cupola: quanto dura, e quanto si è piccoli in fondo.
pub const DIVE: f32 = 1.35;
const SMALL: f32 = 0.07;

#[derive(Component)]
pub enum Part {
    /// Il cerchio e la colonna sulla miniatura, sotto chi sceglie.
    Ring,
    Column,
}
/// Ciò che vive anche in zona: dove si cade, e il cerchio che si stringe finché è ora di aprire le ali.
#[derive(Component)]
pub enum Kept {
    Mark,
    Close,
}

/// Dal pavimento della cupola alla zona, e ritorno.
pub fn ashore(p: Vec3) -> Vec2 {
    (vec2(p.x - DOME.0.x, p.z - DOME.0.z) * ARENA / WIDE).clamp(Vec2::splat(-ARENA + 14.0), Vec2::splat(ARENA - 14.0))
}
pub fn inked(p: Vec2) -> Vec3 {
    DOME.0 + vec3(p.x, 0.0, p.y) * WIDE / ARENA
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


pub fn build(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>, mats: &Mats) {
    let skin = MeshMaterial3d(mats.0.clone());
    cmd.spawn((Scene, Part::Ring, Mesh3d(meshes.add(ring(0.55, 0.035))), skin.clone(), NotShadowCaster, Visibility::Hidden, Transform::default()));
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24).without_caps());
    let glow = beams.add(Beam { color: vec4(1.0, 0.62, 0.20, 0.0) * 0.45 });
    cmd.spawn((Scene, Part::Column, Mesh3d(tube), MeshMaterial3d(glow), NotShadowCaster, Visibility::Hidden, Transform::default()));
    cmd.spawn((Scene, Mesh3d(meshes.add(duomo::crown())), skin, Transform::default()));
}

/// Il segno sulla miniatura, sotto chi sta scegliendo.
pub fn scope(
    time: Res<Time>,
    flow: Res<Flow>,
    relief: Res<Relief>,
    mut board: ResMut<super::board::Board>,
    view: Res<View>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
    mut open: Local<f32>,
) {
    let dt = time.delta_secs();
    let on = flow.scope && flow.stage == Stage::Depot && relief.ready(&flow.zone) || *open > 0.0 && flow.leaving();
    *open = (*open + if on { dt / 0.55 } else { -dt / 0.25 }).clamp(0.0, 1.0);
    if board.covered != (*open > 0.35) {
        board.covered = *open > 0.35;
    }
    let here = ashore(view.sim.players[0].pos);
    let now = time.elapsed_secs();
    for (part, mut at, mut seen) in &mut parts {
        *at = match part {
            Part::Ring => Transform::from_translation(relief.on(here) + Vec3::Y * 0.06).with_rotation(Quat::from_rotation_y(now * 0.9)).with_scale(Vec3::splat(1.0 + 0.06 * (now * 5.0).sin())),
            Part::Column => Transform::from_translation(relief.on(here).with_y(1.1)).with_scale(vec3(0.10, 2.2, 0.10)),
        };
        seen.set_if_neq(if *open > 0.5 && flow.dive <= 0.0 { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// Sospeso sulla miniatura, poi giù: sotto la cupola chi gioca lo muove lei, finché non si è nella zona.
pub fn leave(time: Res<Time>, mut flow: ResMut<Flow>, relief: Res<Relief>, mut view: ResMut<View>, mut cloud: ResMut<Cloud>, mut look: ResMut<Look>, mut from: Local<Vec3>, mut t: Local<f32>) {
    let dt = time.delta_secs().min(0.05);
    let down = flow.stage == Stage::Drop && !flow.range;
    if !down && !(flow.scope && flow.stage == Stage::Depot) {
        if *t > 0.0 && flow.stage == Stage::Depot {
            // ci ha ripensato: di nuovo a terra
            let p = &mut view.sim.players[0];
            (p.pos, p.leap) = (p.pos.with_y(from.y), None);
            p.prev = p.pos;
        }
        *t = 0.0;
        if flow.dive != 0.0 {
            flow.dive = 0.0;
        }
        look.small = 1.0;
        return;
    }
    let view = &mut *view;
    let p = &mut view.sim.players[0];
    let was = flow.dive;
    if *t == 0.0 {
        *from = p.pos;
        // ci si alza già con gli occhi sulla mappa
        look.pitch = look.pitch.min(-0.95);
        view.pending.push(Ev::Wing(p.pos));
    }
    *t += dt;
    // giù appena la zona è pronta; prima si resta appesi alle ali
    if down && (was > 0.0 || *t > RISE && flow.baked.as_ref().is_some_and(|b| b.fed)) {
        flow.dive += dt;
    }
    let yaw = Quat::from_rotation_y(look.yaw);
    if flow.dive <= 0.0 {
        let mv = look.cmd.mv.clamp_length_max(1.0);
        let go = p.pos + yaw * vec3(mv.x, 0.0, -mv.y) * 7.5 * dt;
        let lim = WIDE * (1.0 - 14.0 / ARENA);
        let flat = (go - DOME.0).clamp(Vec3::splat(-lim), Vec3::splat(lim)) + DOME.0;
        let u = (*t / RISE).min(1.0);
        let sway = 0.14 * (*t * 2.4).sin();
        p.pos = flat.with_y(from.y + (HOVER + sway) * (1.0 - (1.0 - u).powi(3)));
        p.leap = Some(Leap::Fall { at: p.pos, vel: Vec3::ZERO, t: *t, open: Some((0.0, *t)) });
        flow.crash = Some(ashore(p.pos));
        look.pitch = look.pitch.clamp(-1.45, -0.55);
    } else {
        let past = |k: f32| was < k && flow.dive >= k;
        let u = (flow.dive / DIVE).min(1.0);
        // un soffio in su mentre si raccoglie, poi giù sempre più svelto fino all'altezza da cui comincia la zona
        let to = relief.on(ashore(p.pos)).y + SKY * WIDE / ARENA;
        let (k, top) = (((u - 0.14) / 0.86).max(0.0), from.y + HOVER);
        p.pos.y = (top + 0.5 * (u / 0.14).min(1.0)).lerp(to, k * k);
        p.leap = Some(Leap::Fall { at: p.pos, vel: yaw * vec3(0.0, -50.0, -14.0), t: flow.dive, open: None });
        look.small = SMALL.powf(k.powf(1.3));
        look.pitch += (-1.25 - look.pitch) * (1.0 - (-3.0 * dt).exp());
        look.fov_kick = look.fov_kick.max(0.34 * k);
        if was <= 0.0 {
            view.pending.push(Ev::Sound(Snd::Whoosh, p.pos, 1.5));
            view.pending.push(Ev::Sound(Snd::Bell, p.pos, 1.0));
        }
        if past(0.32 * DIVE) {
            view.pending.push(Ev::Wing(p.pos));
        }
        // le nuvole della miniatura gli vengono incontro: dietro l'ultima c'è il mondo vero
        if k > 0.45 {
            let ahead = yaw * Quat::from_rotation_x(look.pitch) * Vec3::NEG_Z;
            // più vicino di un metro e mezzo il fumo svanisce da sé: si buca senza sbatterci
            for _ in 0..3 {
                let off = cloud.s() * vec3(1.7, 0.3, 1.4) * (1.15 - 0.6 * k);
                cloud.smoke(p.pos + ahead * 2.7 + off, -ahead * 2.2, 0.55 + 0.6 * k, 0.7, vec4(1.0, 0.97, 0.90, 0.5 + 0.4 * k));
            }
        }
    }
    (p.prev, p.vel, p.air, p.grounded) = (p.pos, Vec3::ZERO, 1.0, false);
}

/// Dov'è chi si tuffa adesso, e verso dove va.
pub fn course(p: &Player, alpha: f32) -> Option<(Vec3, Vec3)> {
    let Some(Leap::Fall { vel, .. }) = p.leap else { return None };
    Some((p.prev.lerp(p.pos, alpha), vel.normalize_or(Vec3::NEG_Y)))
}

/// Il segno a terra, e le nuvole che si bucano scendendo.
#[allow(clippy::too_many_arguments)]
pub fn show(
    mut cmd: Commands,
    time: Res<Time>,
    flow: Res<Flow>,
    view: Res<View>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cloud: ResMut<Cloud>,
    mut kept: Query<(&Kept, &mut Transform, &mut Visibility)>,
    mut begun: Local<bool>,
) {
    if !*begun {
        *begun = true;
        let skin = MeshMaterial3d(mats.0.clone());
        let mark = meshes.add(ring(1.0, 0.07));
        for k in [Kept::Mark, Kept::Close] {
            cmd.spawn((k, Mesh3d(mark.clone()), skin.clone(), super::style::Bare, NotShadowCaster, Visibility::Hidden, Transform::default()));
        }
        return;
    }
    let p = &view.sim.players[0];
    let fall = match p.leap {
        Some(Leap::Fall { at, vel, t, open }) if flow.stage == Stage::Shift => Some((at, vel, t, open)),
        _ => None,
    };
    let Some((at, vel, t, open)) = fall else {
        kept.iter_mut().for_each(|(_, _, mut v)| _ = v.set_if_neq(Visibility::Hidden));
        return;
    };
    let to = view.sim.footfall(at, vel);
    let high = at.y - to.y;
    // grande abbastanza da leggersi da ogni altezza
    let wide = 3.2 + look.cam.translation.distance(to) * 0.045;
    let lie = Quat::from_rotation_arc(Vec3::Y, view.sim.soil.normal(to));
    for (k, mut pose, mut seen) in &mut kept {
        let (size, on) = match k {
            Kept::Mark => (1.0, true),
            // tocca l'altro quando è il momento
            Kept::Close => (1.0 + ((high - BRINK) / 55.0).max(0.0), open.is_none() && high > BRINK * 0.4),
        };
        let spin = if matches!(k, Kept::Mark) { 0.8 } else { -0.5 };
        *pose = Transform::from_translation(to + Vec3::Y * (0.6 + wide * 0.05)).with_rotation(lie * Quat::from_rotation_y(time.elapsed_secs() * spin)).with_scale(vec3(wide * size, wide, wide * size));
        seen.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
    }
    let d = vel.normalize_or(Vec3::NEG_Y);
    if t < 1.1 {
        for _ in 0..2 {
            let off = cloud.s() * 9.0;
            cloud.smoke(at + d * 42.0 + off, Vec3::ZERO, 7.0, 1.0, vec4(1.0, 0.98, 0.94, 0.5));
        }
    }
    if open.is_none() {
        // l'aria si accende sulla punta del pugno
        let hot = span(t, 1.0, 3.0);
        for k in 0..3 {
            let a = k as f32 * TAU / 3.0 + t * 9.0;
            let round = Quat::from_rotation_arc(Vec3::Y, d) * vec3(a.cos(), 0.0, a.sin());
            cloud.sparks(at + Vec3::Y * 1.15 + d * 1.5 + round * 0.3, -d + round * 0.35, 1, 16.0, 1.5, vec4(6.0, 3.6, 1.2, 1.0) * (0.3 + 0.7 * hot));
        }
    }
}

/// Alle spalle di chi si tuffa, guardando dove guarda lui: la stessa vista sulla miniatura e nel mondo vero.
pub fn behind(at: Vec3, yaw: f32, pitch: f32, small: f32) -> Transform {
    let rot = Quat::from_euler(EulerRot::YXZ, yaw, pitch.clamp(-1.50, -0.20), 0.0);
    Transform::from_translation(at + (Vec3::Y * 1.15 + rot * vec3(0.0, 1.95, 5.2)) * small).with_rotation(rot)
}

#[test]
fn la_pianta_sul_pavimento_torna() {
    for p in [vec2(40.0, -120.0), vec2(-200.0, 10.0), Vec2::ZERO] {
        assert!(ashore(inked(p)).distance(p) < 0.01);
    }
    assert!(ashore(DOME.0 + Vec3::X * 90.0).x < ARENA - 10.0);
}
