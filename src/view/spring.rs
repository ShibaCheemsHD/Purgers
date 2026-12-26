//! La Sorgente a schermo: il getto, la pioggia che cura, le gocce addosso ai nemici bagnati, la pozza che si asciuga.
use super::burst::{Card, Cloud, Kind, Lay, Mote};
use super::hand::strip;
use super::{Look, View};
use crate::sim::spring::{POOL, RAIN, SWELL, WET};
use bevy::prelude::*;

#[derive(Component)]
pub struct Glimmer;

const WATER: Vec4 = vec4(0.30, 0.62, 0.66, 1.0);
const SHINE: Vec4 = vec4(0.55, 1.75, 1.85, 1.0);
/// Altezza della colonna.
const HIGH: f32 = 13.0;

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
        let lamp = PointLight { color, intensity: 0.0, range: 32.0, radius: 0.5, ..default() };
        cmd.spawn((Glimmer, lamp, Transform::default()));
        return;
    };
    light.intensity = 0.0;
    let eye = look.eye();
    let still = time.delta_secs() == 0.0;
    for s in &view.sim.springs {
        let floor = view.sim.soil.on(s.at);
        // chi si fa lanciare deve continuare a vedere: attorno ai suoi occhi l'acqua si apre
        let near = (eye - floor).with_y(0.0).length();
        let open = ((near - 2.5) / 4.0).clamp(0.0, 1.0);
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
            // un chiarore che si allarga dove sta per sbucare
            let k = (s.t / SWELL).powi(2);
            c.cards.push(flat(Kind::Glow, 1.5 + 2.0 * k, 0.15, SHINE * 0.5 * k, 0.0));
            (at.translation, light.intensity) = (floor + Vec3::Y * 1.5, 0.6e6 * k);
            continue;
        }
        let jet = s.jet();
        if jet > 0.0 {
            // tre lame d'acqua una dentro l'altra, e il cuore di luce
            let top = floor + Vec3::Y * HIGH * jet;
            for (r, k, seed) in [(1.7, 0.80, 0.0), (1.2, 1.05, 0.4), (0.7, 2.6, 0.8)] {
                let n = c.cards.len();
                strip(&mut c, eye, Kind::Flood, floor - Vec3::Y * 0.3, top - Vec3::Y * r * 0.3, r * (0.7 + 0.3 * jet), (WATER * k * (1.0 + 2.2 * open)).with_w(k * open), 0.0);
                // sopra 9 il getto resta una colonna invece di finire a lingua
                (c.cards[n].seed, c.cards[n].heat) = (seed, c.cards[n].heat.max(11.0));
            }
            if jet > 0.4 {
                strip(&mut c, eye, Kind::Beam, floor, top - Vec3::Y * 1.2, 1.0, SHINE * 0.9 * open, 1.0 - 0.7 * jet);
            }
            if !still {
                // l'acqua che ricade in archi tutto attorno: è questa a dire che è una fontana e non un raggio
                for _ in 0..if jet > 0.6 { 7 } else { 0 } {
                    let out = c.s().with_y(0.0).normalize_or(Vec3::X);
                    let from = floor + Vec3::Y * HIGH * jet * (0.75 + 0.25 * c.r()) + out * 0.7;
                    let vel = out * (2.0 + 6.5 * c.r()) + Vec3::Y * (2.0 + 4.0 * c.r());
                    let size = 0.06 + 0.11 * c.r().powi(2);
                    c.add(Mote {
                        kind: Kind::Spark,
                        lay: Lay::Along(0.09),
                        at: from,
                        vel,
                        size: (size, size * 0.4),
                        life: 1.7,
                        age: 0.0,
                        color: SHINE * 0.7,
                        drag: 0.15,
                        fall: 13.0,
                        heat: 0.0,
                        seed: 0.0,
                    });
                }
                let far = |p: Vec3| p.distance(eye) > 5.0;
                for (at, wide, size) in [(top, 2.6, 1.3), (floor + Vec3::Y * 0.4, 2.2, 1.0)] {
                    let out = c.s().with_y(0.0);
                    if far(at) && c.r() < 0.6 {
                        c.smoke(at + out, out * wide + Vec3::Y, size, 0.7, vec4(0.9, 1.2, 1.25, 0.6));
                    }
                }
            }
        }
        let rain = s.rain();
        if rain > 0.0 {
            // dove finisce la cura si vede per terra
            c.cards.push(flat(Kind::Ring, WET, 0.15, SHINE * 1.6 * rain, 0.86));
            if !still {
                for _ in 0..(16.0 * rain).ceil() as usize {
                    let (r, a) = (WET * c.r().sqrt(), c.r() * std::f32::consts::TAU);
                    let p = view.sim.soil.on(s.at + vec3(a.cos(), 0.0, a.sin()) * r);
                    let vel = vec3(0.6, -17.0 - 5.0 * c.r(), 0.2);
                    let tall = 9.0;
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
        // la pozza si asciuga piano
        let left = ((SWELL + POOL - s.t) / (POOL - RAIN)).clamp(0.0, 1.0);
        c.cards.push(flat(Kind::Glow, 3.4, 0.12, SHINE * 0.35 * left, 0.0));
        at.translation = floor + Vec3::Y * (2.0 + 4.0 * jet);
        light.intensity = (1.6e6 + 3.0e6 * open) * jet + 1.2e6 * rain + 0.25e6 * left;
    }
    if still {
        return;
    }
    // chi è bagnato gocciola, e ogni tanto lascia un cerchio per terra
    let sim = &view.sim;
    let wet = (sim.pack.iter().filter(|f| f.wet > 0.0).map(|f| (f.center(), 0.7)))
        .chain(sim.fleas.iter().filter(|f| f.wet > 0.0).map(|f| (f.pos + Vec3::Y * 0.35, 0.3)))
        .chain(sim.hoard.iter().filter(|f| f.wet > 0.0).map(|f| (f.pos + Vec3::Y * 1.6, 1.3)))
        .chain(sim.otri.iter().filter(|f| f.wet > 0.0).map(|f| (f.center(), 0.6)));
    for (at, r) in wet.filter(|w| w.0.distance(eye) < 45.0) {
        if c.r() < 0.35 {
            let at = at + c.s() * r;
            c.add(Mote {
                kind: Kind::Spark,
                lay: Lay::Along(0.05),
                at,
                vel: Vec3::NEG_Y * 0.6,
                size: (0.035, 0.02),
                life: 0.45,
                age: 0.0,
                color: SHINE * 0.9,
                drag: 0.0,
                fall: 11.0,
                heat: 0.0,
                seed: 0.0,
            });
        }
        if c.r() < 0.03 {
            c.ring(sim.soil.on(at) + Vec3::Y * 0.06, Vec3::Y, 0.5 + r, 0.4, SHINE * 0.7);
        }
    }
}
