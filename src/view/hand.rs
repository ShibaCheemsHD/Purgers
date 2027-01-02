//! La Mano a schermo: la luce che apre le nuvole, l'avviso a terra, il chiarore del palmo. I dodici pezzi li disegna
//! `sync` come ogni altro corpo; polvere, onde e schegge degli urti stanno in `fx.rs`.
use super::burst::{Card, Cloud, Kind};
use super::{Look, View};
use crate::sim::hand::{HARM, Phase, R, S};
use crate::sim::soil::Soil;
use bevy::prelude::*;

#[derive(Component)]
pub struct Ember;
/// Il raggio che scende con lei: dà forma al dorso e al solco, che da sotto resterebbero neri.
#[derive(Component)]
pub struct Sun;

/// Striscia da `a` a `b` larga `r`, girata verso chi guarda.
pub fn strip(c: &mut Cloud, eye: Vec3, kind: Kind, a: Vec3, b: Vec3, r: f32, color: Vec4, age: f32) {
    let (mid, x) = ((a + b) * 0.5, (b - a) * 0.5);
    let y = x.cross(eye - mid).normalize_or(Vec3::X) * r;
    c.cards.push(Card { kind, at: mid, x, y, color, age, heat: x.length() / r, seed: 0.37 });
}

pub fn show(
    mut cmd: Commands,
    time: Res<Time>,
    view: Res<View>,
    look: Res<Look>,
    mut c: ResMut<Cloud>,
    mut lamp: Query<(&mut Transform, &mut PointLight), (With<Ember>, Without<Sun>)>,
    mut above: Query<(&mut Transform, &mut SpotLight), With<Sun>>,
) {
    let (Ok((mut at, mut light)), Ok((mut high, mut sun))) = (lamp.single_mut(), above.single_mut()) else {
        let color = Color::srgb(1.0, 0.86, 0.62);
        let (inner_angle, outer_angle) = (0.35, 0.72);
        cmd.spawn((
            Sun,
            SpotLight { color, intensity: 0.0, range: 120.0, inner_angle, outer_angle, ..default() },
            Transform::default(),
        ));
        cmd.spawn((
            Ember,
            PointLight { color: Color::srgb(1.0, 0.72, 0.36), intensity: 0.0, range: 64.0, radius: 0.6, ..default() },
            Transform::default(),
        ));
        return;
    };
    light.intensity = 0.0;
    // quando se ne va, la sua luce resta ancora un poco sull'impronta
    sun.intensity *= (-0.35 * time.delta_secs()).exp();
    if sun.intensity < 1.0e6 {
        sun.intensity = 0.0;
    }
    let eye = look.eye();
    let gold = |k: f32, a: f32| vec4(3.4 * k, 2.1 * k, 0.75 * k, a);
    for h in &view.sim.hands {
        let (mouth, up) = h.sleeve();
        if h.jab.is_some() {
            // un pugno della raffica: solo la luce da cui scende. Il resto lo fa la manata che la chiude
            strip(&mut c, eye, Kind::Shaft, mouth - up * 1.0, mouth + up * 60.0, 2.4 * R, gold(0.45, 1.0), 0.2);
            continue;
        }
        let soil = view.sim.soil.on(h.at);
        // mentre la raffica picchia lei aspetta sopra le nuvole, ma la luce sta già sulla zona
        let palm = if h.t < 0.0 { soil + Vec3::Y * 11.0 } else { h.heart() };
        let fade = match h.phase {
            Phase::Lift => (1.0 - h.t / 0.9).max(0.0),
            _ => 1.0,
        };
        // la colonna di luce che tiene la Mano, fino alle nuvole
        let sky = mouth + up * 90.0;
        let wide = up.cross(eye - mouth).normalize_or(Vec3::X);
        for (k, (off, r, much)) in [(0.0, 3.4, 0.80), (-1.6, 1.9, 0.55), (1.7, 2.1, 0.55), (-2.9, 1.2, 0.35), (3.1, 1.1, 0.35)].into_iter().enumerate() {
            // lame larghe che scendono dalle nuvole e si stringono attorno alla manica
            let (low, high) = (mouth + wide * off * 0.55 * R - up * 1.5, sky + wide * off * 3.0 * R);
            strip(&mut c, eye, Kind::Shaft, low, high, r * R, gold(much, 1.0), 1.0 - fade * 0.90 + 0.02 * k as f32);
        }
        let shine = match h.phase {
            Phase::Call | Phase::Fall => {
                let k = 1.0 - h.dread();
                // il foro del palmo illumina chi ci sta sotto
                for (off, r) in [(0.0, 1.5), (-0.9, 0.7), (1.0, 0.8)] {
                    let (low, high) = (soil + wide * off * 1.6, palm + wide * off * 0.5);
                    strip(&mut c, eye, Kind::Shaft, low, high, r, gold(0.5 + 0.8 * k, 1.0), 0.6 - 0.5 * k);
                }
                // la sua ombra si stringe e si fa nera mentre arriva: dice da sola dove cade e quanto manca
                shadow(&mut c, &view.sim.soil, soil, h.dir, k);
                // il cerchio fermo dice dove non stare
                let (at, color) = (soil + Vec3::Y * 0.12, gold(2.2, 0.9));
                let (x, y) = (Vec3::X * HARM, Vec3::Z * HARM);
                c.cards.push(Card { kind: Kind::Ring, at, x, y, color, age: 0.85, heat: 0.0, seed: 0.2 });
                0.4 + 1.6 * k
            }
            Phase::Press => 1.4,
            Phase::Lift => fade * 0.6,
        };
        let out = if matches!(h.phase, Phase::Call | Phase::Fall) { palm - Vec3::Y * 3.2 * R } else { palm + h.dir * 3.8 * R };
        c.cards.push(Card {
            kind: Kind::Glow,
            at: out,
            x: (eye - out).cross(Vec3::Y).normalize_or(Vec3::X) * 6.5 * R,
            y: Vec3::Y * 6.5 * R,
            color: gold(0.35 * shine, 0.8),
            age: 0.0,
            heat: 0.0,
            seed: 0.0,
        });
        let low = view.sim.soil.at(out) + 1.6;
        at.translation = out.with_y(out.y.max(low));
        light.intensity = 9.0e6 * shine;
        if h.phase == Phase::Lift {
            // e per ultima cosa il raggio si allarga su tutta l'impronta
            let mid = view.sim.soil.on(h.at);
            let to = Transform::from_translation(mid + Vec3::Y * 40.0 - h.dir * 16.0).looking_at(mid, Vec3::Y);
            let k = 1.0 - (-3.0 * time.delta_secs()).exp();
            (high.translation, high.rotation) =
                (high.translation.lerp(to.translation, k), high.rotation.slerp(to.rotation, k));
            sun.intensity = 420.0e6;
            continue;
        }
        // da dietro chi guarda, in alto: così si vede il lato della Mano che ha davanti
        let back = (eye - palm).with_y(0.0).normalize_or(Vec3::Z);
        *high = Transform::from_translation(palm + Vec3::Y * 34.0 + back * 21.0).looking_at(palm, Vec3::Y);
        sun.intensity = 340.0e6;
    }
}

/// L'ombra della Mano, stesa sul terreno a piastrelle perché ne segua le gobbe. `k` va da 0 a 1 mentre cade.
fn shadow(c: &mut Cloud, soil: &Soil, at: Vec3, dir: Vec3, k: f32) {
    const HALF: f32 = 1.25;
    let d = dir.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let far = 9.6 * S;
    let n = (far / (2.0 * HALF)).ceil() as i32;
    for (i, j) in (-n..n).flat_map(|i| (-n..n).map(move |j| (i, j))) {
        let p = at + vec3((i as f32 + 0.5) * 2.0 * HALF, 0.0, (j as f32 + 0.5) * 2.0 * HALF);
        if (p - at).with_y(0.0).length() > far + HALF {
            continue;
        }
        let on = |x: f32, z: f32| soil.on(p + vec3(x, 0.0, z));
        let (x, y) = ((on(HALF, 0.0) - on(-HALF, 0.0)) * 0.5, (on(0.0, HALF) - on(0.0, -HALF)) * 0.5);
        let q = soil.on(p) + Vec3::Y * 0.09;
        let color = vec4(d.x, d.z, S, k);
        c.cards.push(Card { kind: Kind::Palm, at: q, x, y, color, age: 0.0, heat: at.z, seed: at.x });
    }
}
