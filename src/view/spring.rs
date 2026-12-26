//! La Sorgente a schermo: la terra che trema, la colonna d'acqua, la pioggia di luce, lo specchio che resta nella buca.
use super::burst::{Card, Cloud, Kind, Lay, Mote};
use super::hand::strip;
use super::{Look, View};
use crate::sim::spring::{RAIN, SWELL, WET};
use bevy::prelude::*;

#[derive(Component)]
pub struct Glimmer;

const WATER: Vec4 = vec4(0.30, 0.62, 0.66, 1.0);
const SHINE: Vec4 = vec4(0.55, 1.75, 1.85, 1.0);
/// Altezza della colonna.
const HIGH: f32 = 30.0;

pub fn show(
    mut cmd: Commands,
    time: Res<Time>,
    view: Res<View>,
    look: Res<Look>,
    mut c: ResMut<Cloud>,
    mut lamp: Query<(&mut Transform, &mut PointLight), With<Glimmer>>,
) {
    let Ok((mut at, mut light)) = lamp.single_mut() else {
        let color = Color::srgb(0.55, 0.92, 1.0);
        let lamp = PointLight { color, intensity: 0.0, range: 44.0, radius: 0.8, ..default() };
        cmd.spawn((Glimmer, lamp, Transform::default()));
        return;
    };
    light.intensity = 0.0;
    let eye = look.eye();
    let still = time.delta_secs() == 0.0;
    for s in &view.sim.springs {
        let floor = view.sim.soil.on(s.at);
        let flat = |k: Kind, r: f32, up: f32, color: Vec4, age: f32| Card {
            kind: k,
            at: floor + Vec3::Y * up,
            x: Vec3::X * r,
            y: Vec3::Z * r,
            color,
            age,
            heat: 0.0,
            seed: 0.3,
        };
        if s.t < SWELL {
            // luce che filtra dalle crepe della gobba, sempre più forte
            let k = (s.t / SWELL).powi(2);
            c.cards.push(flat(Kind::Glow, 7.0 + 3.0 * k, 0.25, SHINE * (0.4 + 1.6 * k), 0.0));
            c.cards.push(flat(Kind::Crack, 6.5 * (0.4 + 0.6 * k), 0.06, SHINE * 2.0, 0.02));
            let (dust, off) = (vec4(0.42, 0.36, 0.28, 0.8), c.s() * 6.0);
            if !still && c.r() < 0.5 {
                let p = view.sim.soil.on(s.at + off) + Vec3::Y * 0.3;
                c.smoke(p, Vec3::Y * (1.0 + 3.0 * k), 0.9, 0.7, dust);
            }
            (at.translation, light.intensity) = (floor + Vec3::Y * 2.5, 7.0e6 * k);
            continue;
        }
        let jet = s.jet();
        if jet > 0.0 {
            // tre lame d'acqua una dentro l'altra, e il cuore di luce
            let top = floor + Vec3::Y * HIGH * jet;
            for (r, k, seed) in [(3.6, 0.80, 0.0), (2.5, 1.05, 0.4), (1.5, 1.35, 0.8)] {
                let n = c.cards.len();
                strip(&mut c, eye, Kind::Flood, floor - Vec3::Y, top - Vec3::Y * r, r * (0.7 + 0.3 * jet), WATER * k, 0.0);
                c.cards[n].seed = seed;
            }
            strip(&mut c, eye, Kind::Beam, top, floor, 1.6, SHINE * 0.9, 1.0 - 0.7 * jet);
            if !still {
                // in cima si apre a fungo, alla base ribolle
                for _ in 0..5 {
                    let out = c.s().with_y(0.0);
                    let v = out * (6.0 + 9.0 * c.r()) + Vec3::Y * (3.0 + 5.0 * c.r());
                    let size = 2.0 + 2.4 * c.r();
                    c.smoke(top + out * 1.5, v, size, 0.9 + 0.5 * size * 0.3, vec4(0.62, 0.80, 0.82, 0.75));
                }
                for _ in 0..3 {
                    let out = c.s().with_y(0.0).normalize_or(Vec3::X);
                    let v = out * (5.0 + 6.0 * c.r()) + Vec3::Y * 3.0;
                    c.smoke(floor + out * 3.0 + Vec3::Y * 0.6, v, 1.8, 0.7, vec4(0.62, 0.80, 0.82, 0.8));
                }
            }
        }
        let rain = s.rain();
        if rain > 0.0 {
            // dove finisce la cura si vede per terra
            c.cards.push(flat(Kind::Ring, WET, 0.15, SHINE * 3.0 * rain, 0.86));
            if !still {
                for _ in 0..(16.0 * rain) as usize {
                    let (r, a) = (WET * c.r().sqrt(), c.r() * std::f32::consts::TAU);
                    let p = view.sim.soil.on(s.at + vec3(a.cos(), 0.0, a.sin()) * r);
                    let vel = vec3(0.6, -23.0 - 6.0 * c.r(), 0.2);
                    let tall = 15.0;
                    c.add(Mote {
                        kind: Kind::Spark,
                        lay: Lay::Along(0.06),
                        at: p + Vec3::Y * tall,
                        vel,
                        size: (0.022, 0.022),
                        life: tall / -vel.y,
                        age: 0.0,
                        color: SHINE * 0.9,
                        drag: 0.0,
                        fall: 0.0,
                        heat: 0.0,
                        seed: 0.0,
                    });
                    if c.r() < 0.35 {
                        c.ring(p + Vec3::Y * 0.06, Vec3::Y, 0.55, 0.35, SHINE * 0.8);
                    }
                }
            }
        }
        // l'acqua ferma sul fondo si spegne piano
        let left = (1.0 - (s.t - SWELL - RAIN) / 38.0).clamp(0.0, 1.0);
        c.cards.push(flat(Kind::Glow, 4.6, 0.9, SHINE * 0.55 * left, 0.0));
        let beat = (time.elapsed_secs() * 0.45).fract();
        c.cards.push(flat(Kind::Ring, 0.6 + 2.6 * beat, 0.92, SHINE * 1.5 * left, 0.4 + 0.6 * beat));
        at.translation = floor + Vec3::Y * (3.0 + 9.0 * jet);
        light.intensity = 16.0e6 * jet + 5.0e6 * rain + 1.5e6 * left;
    }
}
