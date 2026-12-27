//! I miracoli grandi a schermo: ciò che dura. La Stella che si accende in cielo e la scia con cui cade, i razzi
//! dell'Organo. I corpi li disegna `sync`, gli urti stanno in `fx.rs`.
use super::burst::{Card, Cloud, Kind};
use super::hand::strip;
use super::{Look, View};
use crate::sim::star::{CALL, FALL, R};
use bevy::prelude::*;

#[derive(Component)]
pub struct Glare;

pub fn star(
    mut cmd: Commands,
    view: Res<View>,
    look: Res<Look>,
    mut c: ResMut<Cloud>,
    mut lamp: Query<(&mut Transform, &mut PointLight), With<Glare>>,
) {
    let Ok((mut at, mut light)) = lamp.single_mut() else {
        let color = Color::srgb(1.0, 0.78, 0.46);
        cmd.spawn((Glare, PointLight { color, intensity: 0.0, range: 160.0, radius: 1.0, ..default() }, Transform::default()));
        return;
    };
    light.intensity = 0.0;
    let eye = look.eye();
    let gold = |k: f32, a: f32| vec4(3.8 * k, 2.4 * k, 0.9 * k, a);
    for s in view.sim.stars.iter().filter(|s| s.t < CALL) {
        let k = 1.0 - s.dread();
        let fall = ((s.t - (CALL - FALL)) / FALL).clamp(0.0, 1.0);
        let p = s.body.prev.translation.lerp(s.body.pose.translation, view.alpha);
        // in attesa è una stella e basta: una croce di luce che cresce
        let far = eye.distance(p);
        let big = far * (0.020 + 0.05 * k) * (1.0 + 0.08 * (s.t * 17.0).sin());
        let side = (eye - p).cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(eye - p).normalize_or(Vec3::Y);
        for (x, y) in [(side * big, up * big), (side * big * 0.45, up * big * 0.45)] {
            c.cards.push(Card { kind: Kind::Glow, at: p, x, y, color: gold(0.7 + k, 0.9), age: 0.0, heat: 0.0, seed: 0.0 });
        }
        let ray = big * (1.6 + 0.3 * (s.t * 9.0).sin());
        for d in [side, up] {
            strip(&mut c, eye, Kind::Beam, p, p + d * ray, big * 0.13, gold(1.6, 1.0), 0.25);
            strip(&mut c, eye, Kind::Beam, p, p - d * ray, big * 0.13, gold(1.6, 1.0), 0.25);
        }
        if fall > 0.0 {
            // la scia: dove è passata nell'ultimo mezzo secondo
            for (back, wide, much) in [(0.75, 5.0, 0.35), (0.40, 2.6, 1.2)] {
                let tail = s.place(s.t - back) + (Vec3::Y * 12.0 - s.dir * 7.0) * (1.0 - fall);
                strip(&mut c, eye, Kind::Beam, p, tail, wide, gold(much, 0.9), 0.15);
            }
        }
        // il cerchio fermo dice dove non stare, quello che si stringe quanto manca
        let mid = view.sim.soil.on(s.at) + Vec3::Y * 0.3;
        for (r, much) in [(R, 2.4), (R * (1.0 - 0.92 * k), 1.5 + 3.0 * k)] {
            let (x, y, color) = (Vec3::X * r, Vec3::Z * r, gold(much, 0.95));
            c.cards.push(Card { kind: Kind::Ring, at: mid, x, y, color, age: 0.9, heat: 0.0, seed: 0.2 });
        }
        at.translation = p.lerp(s.at, 0.0);
        light.intensity = 3.0e7 * k * k + 2.2e8 * fall;
    }
}

/// Le scie dei razzi: corte e accese, più un filo di fumo che resta un attimo.
pub fn rockets(view: Res<View>, look: Res<Look>, mut c: ResMut<Cloud>) {
    let eye = look.eye();
    for r in view.sim.organs.iter().flat_map(|o| &o.rockets).filter(|r| r.vel != Vec3::ZERO) {
        let p = r.body.prev.translation.lerp(r.body.pose.translation, view.alpha);
        let d = r.vel.normalize_or(Vec3::Y);
        let tail = p - d * 0.25;
        strip(&mut c, eye, Kind::Beam, tail, tail - d * 3.4, 0.30, vec4(4.2, 1.9, 0.5, 0.9), 0.1);
        strip(&mut c, eye, Kind::Beam, tail, tail - d * 1.3, 0.14, vec4(6.0, 4.6, 2.4, 1.0), 0.0);
        let side = (eye - tail).cross(Vec3::Y).normalize_or(Vec3::X) * 0.45;
        let up = Vec3::Y * 0.45;
        c.cards.push(Card { kind: Kind::Glow, at: tail, x: side, y: up, color: vec4(3.0, 1.7, 0.6, 0.9), age: 0.0, heat: 0.0, seed: 0.0 });
    }
}

/// Le fiamme del Carro: dai cerchioni e dietro, lunghe quanto corre.
pub fn chariot(view: Res<View>, look: Res<Look>, mut c: ResMut<Cloud>) {
    let eye = look.eye();
    for k in &view.sim.chariots {
        let (a, b) = (&k.bodies[0].prev, &k.bodies[0].pose);
        let at = a.translation.lerp(b.translation, view.alpha);
        let on = |p: Vec3| at + b.rotation * p;
        let flick = |s: f32| 1.0 + 0.22 * ((k.far * 3.1 + s * 5.0).sin() + (k.far * 1.7 + s).sin());
        for (n, (from, long, wide)) in [
            (vec3(-1.28, 0.45, 0.6), 4.6, 0.75),
            (vec3(1.28, 0.45, 0.6), 4.6, 0.75),
            (vec3(-1.28, 1.7, 0.7), 2.6, 0.45),
            (vec3(1.28, 1.7, 0.7), 2.6, 0.45),
            (vec3(0.0, 0.7, 0.9), 5.8, 1.0),
        ]
        .into_iter()
        .enumerate()
        {
            let f = flick(n as f32);
            let (p, q) = (on(from), on(from + vec3(0.0, 0.5 * f, long * f)));
            strip(&mut c, eye, Kind::Beam, p, q, wide * f, vec4(3.4, 1.15, 0.22, 0.9), 0.15);
            strip(&mut c, eye, Kind::Beam, p, p.lerp(q, 0.55), wide * 0.45 * f, vec4(5.0, 3.0, 1.0, 1.0), 0.05);
        }
        let mid = on(vec3(0.0, 1.2, 0.0));
        let side = (eye - mid).cross(Vec3::Y).normalize_or(Vec3::X) * 3.4;
        c.cards.push(Card { kind: Kind::Glow, at: mid, x: side, y: Vec3::Y * 3.0, color: vec4(1.5, 0.7, 0.2, 0.6), age: 0.0, heat: 0.0, seed: 0.0 });
    }
}
