//! I miracoli grandi a schermo: ciò che dura. La Stella che si accende in cielo e la scia con cui cade, i razzi
//! dell'Organo. I corpi li disegna `sync`, gli urti stanno in `fx.rs`.
use super::burst::{Card, Cloud, Kind};
use super::hand::strip;
use super::{Look, View};
use crate::sim::star::{CALL, FALL};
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
            c.cards.push(Card { kind: Kind::Glow, at: p, x, y, color: gold((0.7 + k) * (1.0 - 0.8 * fall), 0.9), age: 0.0, heat: 0.0, seed: 0.0 });
        }
        // quando cade non è più una stella ma un sasso che brucia: la croce si spegne
        let ray = big * (1.0 - fall * 6.0).max(0.0) * (1.6 + 0.3 * (s.t * 9.0).sin());
        for d in [side, up] {
            strip(&mut c, eye, Kind::Beam, p, p + d * ray, big * 0.13, gold(1.6, 1.0), 0.25);
            strip(&mut c, eye, Kind::Beam, p, p - d * ray, big * 0.13, gold(1.6, 1.0), 0.25);
        }
        if fall > 0.0 {
            // la scia: dove è passata nell'ultimo mezzo secondo
            let up = (s.place(s.t - 0.1) - s.place(s.t)).normalize_or(Vec3::Y);
            let tail = s.place(s.t - 0.75) + (Vec3::Y * 12.0 - s.dir * 7.0) * (1.0 - fall);
            strip(&mut c, eye, Kind::Beam, p + up * 9.0, tail, 3.0, vec4(1.5, 0.55, 0.14, 0.8), 0.15);
            // l'aria che si incendia: lingue che nascono dai fianchi della roccia, si allargano e si strappano dietro
            let side = up.cross(eye - p).normalize_or(Vec3::X);
            for (k, (off, out, wide, long, color)) in [
                (0.0, 0.3, 1.9, 23.0, vec4(2.2, 0.55, 0.09, 1.0)),
                (-1.15, -2.9, 1.25, 12.0, vec4(2.6, 0.72, 0.12, 1.0)),
                (1.15, 2.6, 1.25, 14.0, vec4(2.6, 0.72, 0.12, 1.0)),
                (-0.55, -1.0, 1.15, 16.0, vec4(3.4, 1.20, 0.22, 1.0)),
                (0.55, 0.9, 1.15, 10.0, vec4(3.6, 1.45, 0.30, 1.0)),
            ]
            .into_iter()
            .enumerate()
            {
                let long = long * (1.0 + 0.10 * (s.t * 23.0 + k as f32 * 2.1).sin());
                let (from, to) = (p + up * 0.2 + side * off, p + up * long + side * out);
                let (at, x) = ((from + to) * 0.5, (to - from) * 0.5);
                let y = x.cross(eye - at).normalize_or(side) * wide;
                c.cards.push(Card { kind: Kind::Blaze, at, x, y, color, age: 0.0, heat: x.length() / wide, seed: 0.13 + 0.19 * k as f32 });
            }
            // il muso rovente
            let hot = p - up * 1.0;
            c.cards.push(Card { kind: Kind::Glow, at: hot, x: side * 5.0, y: up * 5.0, color: vec4(2.4, 0.75, 0.14, 0.9), age: 0.0, heat: 0.0, seed: 0.0 });
            // e ciò che perde per strada: fuoco, poi fumo che resta nel cielo
            let last = s.body.prev.translation;
            for k in 0..4 {
                let at = last.lerp(p, k as f32 / 4.0) + up * 2.5;
                let v = c.s() * 3.0 + up * 6.0;
                c.fire(at + v * 0.1, v, 2.6, 0.45, vec4(3.4, 1.3, 0.35, 1.0));
                if k % 2 == 0 {
                    let v = c.s() * 1.6;
                    c.smoke(at + up * 3.0, v, 3.2, 1.8, vec4(0.16, 0.13, 0.12, 0.8));
                }
            }
            c.sparks(p, up, 3, 26.0, 9.0, vec4(6.0, 3.0, 0.8, 1.0));
        }
        at.translation = p;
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
        // appena uscito la scia non è più lunga della strada fatta
        let run = r.vel.length() * r.t;
        strip(&mut c, eye, Kind::Pyre, tail, tail - d * run.min(3.8), 0.30, vec4(3.0, 1.0, 0.18, 1.0), 0.0);
        strip(&mut c, eye, Kind::Beam, tail, tail - d * run.min(1.3), 0.14, vec4(6.0, 4.6, 2.4, 1.0), 0.0);
        let side = (eye - tail).cross(Vec3::Y).normalize_or(Vec3::X) * 0.45;
        let up = Vec3::Y * 0.45;
        c.cards.push(Card { kind: Kind::Glow, at: tail, x: side, y: up, color: vec4(3.0, 1.7, 0.6, 0.9), age: 0.0, heat: 0.0, seed: 0.0 });
    }
}

/// I nemici agganciati dall'Organo: quattro angoli che si stringono addosso, e restano finché il razzo arriva.
pub fn locks(view: Res<View>, look: Res<Look>, mut c: ResMut<Cloud>) {
    let eye = look.eye();
    let mut mark = |at: Vec3, t: f32, hot: bool| {
        let side = (eye - at).cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(eye - at).normalize_or(Vec3::Y);
        let far = eye.distance(at);
        // davanti al corpo, se no gli angoli bassi ci spariscono dentro
        let at = at + (eye - at).normalize_or(Vec3::Y) * 1.3_f32.min(far * 0.3) + Vec3::Y * 0.1;
        // da lontano resta grande abbastanza da vedersi
        let big = 0.62_f32.max(far * 0.022) * (1.0 + 1.6 * (1.0 - t / 0.22).max(0.0).powi(2));
        let color = if hot { vec4(6.0, 0.9, 0.2, 1.0) } else { vec4(5.5, 4.4, 2.2, 1.0) };
        for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            let p = at + (side * x + up * y) * big;
            for d in [side * x, up * y] {
                strip(&mut c, eye, Kind::Beam, p, p - d * big * 0.55, 0.055_f32.max(far * 0.0034), color, 0.0);
            }
        }
    };
    for o in &view.sim.organs {
        o.locks.iter().for_each(|l| mark(l.at, l.t, false));
        o.rockets.iter().filter(|r| r.vel != Vec3::ZERO).for_each(|r| mark(r.goal, 1.0, true));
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
            strip(&mut c, eye, Kind::Pyre, p, q, wide * 0.95 * f, vec4(2.5, 0.72, 0.10, 1.0), 0.0);
            strip(&mut c, eye, Kind::Pyre, p, p.lerp(q, 0.62), wide * 0.50 * f, vec4(3.6, 1.7, 0.40, 1.0), 0.0);
        }
        let mid = on(vec3(0.0, 1.2, 0.0));
        let side = (eye - mid).cross(Vec3::Y).normalize_or(Vec3::X) * 3.4;
        c.cards.push(Card { kind: Kind::Glow, at: mid, x: side, y: Vec3::Y * 3.0, color: vec4(1.5, 0.7, 0.2, 0.6), age: 0.0, heat: 0.0, seed: 0.0 });
    }
}
