//! Nascere sull'altare: il raggio si accende, l'oro gli piove dentro, un lampo, e in ginocchio c'è un angelo con le ali
//! aperte. Si alza da sé (`Step::Land` in `plunge.rs`) e lo sguardo gli entra negli occhi. Chi si muove salta l'attesa.
use super::burst::Cloud;
use super::flow::{Flow, Stage};
use super::scene::Scene;
use super::skin::Beam;
use super::{Look, View, motion::span};
use crate::sim::depot::{FONT, START};
use crate::sim::miracle::{FLIGHT, Leap};
use crate::sim::{Ev, Snd};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Quando c'è, quando ci si stacca da lui, quando il raggio è tornato quello di sempre.
const MADE: f32 = 0.80;
const FREE: f32 = 1.75;
const CALM: f32 = 2.40;

#[derive(Component)]
pub struct Shaft;

pub fn build(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>) {
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(28).without_caps());
    let glow = beams.add(Beam { color: Vec4::ZERO });
    cmd.spawn((Scene, Shaft, Mesh3d(tube), MeshMaterial3d(glow), NotShadowCaster, Visibility::Hidden, Transform::default()));
}

/// Da dove si guarda: dietro di lui e in basso, con la navata davanti a tutti e due.
fn seat(t: f32) -> Transform {
    let near = span(t, 0.0, FREE);
    Transform::from_translation(START + vec3(1.9 - 0.7 * near, 0.55 + 0.35 * near, 5.4 - 1.5 * near)).looking_at(START + vec3(-0.1, 1.45, -1.0), Vec3::Y)
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    time: Res<Time>,
    flow: Res<Flow>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    mut cloud: ResMut<Cloud>,
    mut beams: ResMut<Assets<Beam>>,
    mut shaft: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<Beam>), With<Shaft>>,
    mut was: Local<f32>,
) {
    let t = flow.t;
    // solo entrando dal menu: chi torna da una missione esce dalla mappa
    let on = flow.stage == Stage::Depot && flow.glide && t < CALM;
    if !on {
        *was = 0.0;
        for (_, mut seen, _) in &mut shaft {
            seen.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let p = &mut view.sim.players[0];
    if *was == 0.0 && p.pos.distance(START) > 0.6 {
        // una prova automatica l'ha messo altrove
        return;
    }
    let past = |k: f32| *was < k && t >= k;
    let made = past(MADE);
    if t < MADE {
        // non c'è ancora: aspetta sotto il pavimento
        p.pos = START - Vec3::Y * 9.0;
        (p.prev, p.vel, p.air, p.grounded) = (p.pos, Vec3::ZERO, 1.0, false);
        p.leap = Some(Leap::Dove { from: p.pos - Vec3::Y * 50.0, to: p.pos + Vec3::Y * 50.0, first: p.pos, t: FLIGHT * 0.5, holes: 0 });
    } else if made {
        (p.pos, p.prev, p.vel, p.leap) = (START, START, Vec3::ZERO, None);
    }
    if past(0.01) {
        view.pending.push(Ev::Sound(Snd::Bell, START + Vec3::Y * 8.0, 1.0));
        view.pending.push(Ev::Sound(Snd::Whoosh, START + Vec3::Y * 6.0, 0.8));
    }
    if made {
        view.pending.push(Ev::Sound(Snd::Boom, START, 0.8));
        view.pending.push(Ev::Sound(Snd::Flame, START, 0.8));
        look.shake(0.45);
        cloud.ring(START + Vec3::Y * 0.12, Vec3::Y, 5.5, 0.55, vec4(3.4, 2.5, 1.1, 1.0));
        cloud.sparks(START + Vec3::Y * 1.0, Vec3::Y, 60, 8.0, 7.0, vec4(6.0, 4.0, 1.4, 1.0));
        for k in 0..16 {
            let a = k as f32 * TAU / 16.0;
            cloud.smoke(START + Vec3::Y * 0.2, vec3(a.cos(), 0.10, a.sin()) * 5.0, 1.6, 1.0, vec4(0.95, 0.84, 0.58, 0.45));
        }
    }
    if t < MADE {
        // l'oro scende a spirale e si stringe dove nascerà
        for k in 0..4 {
            let a = t * 9.0 + k as f32 * TAU / 4.0;
            let r = 2.6 * (1.0 - t / MADE) + 0.25;
            let at = START + vec3(a.cos() * r, 4.2 - 3.0 * t / MADE + cloud.r(), a.sin() * r);
            cloud.sparks(at, vec3(-a.sin(), -0.8, a.cos()), 2, 2.5, 0.8, vec4(6.0, 4.2, 1.6, 1.0));
        }
    }
    // il raggio: un filo che si allarga fino al lampo, poi si spegne piano
    let (up, fade) = (span(t, 0.05, MADE), 1.0 - span(t, MADE + 0.08, CALM));
    let high = 22.0;
    for (mut at, mut seen, glow) in &mut shaft {
        seen.set_if_neq(Visibility::Visible);
        let wide = 0.10 + 1.15 * up * up + 0.5 * span(t, MADE, CALM);
        *at = Transform::from_translation(FONT.0 + Vec3::Y * (high * 0.5 + START.y)).with_scale(vec3(wide, high, wide));
        if let Some(mut b) = beams.get_mut(&glow.0) {
            b.color = vec4(1.0, 0.84, 0.50, 0.0) * (0.25 + 1.6 * up * up) * fade;
        }
    }
    // la telecamera scivola qui da quella del menu, e resta finché lui non si alza o chi gioca non si muove
    let hurry = t > MADE + 0.25 && look.cmd.mv.length() > 0.1;
    if t < FREE && !hurry {
        let (menu, k) = (super::scene::vista(time.elapsed_secs()), span(t, 0.0, 0.75));
        let s = seat(t);
        look.dove = (Transform::from_translation(menu.translation.lerp(s.translation, k)).with_rotation(menu.rotation.slerp(s.rotation, k)), 1.18);
    }
    *was = t.max(0.0001);
}
