//! Schegge, scie dei colpi, lampi, scossoni.
use super::{Look, View, mesh};
use crate::sim::voxel::{glows, mat};
use crate::sim::{Ev, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashMap;

const MAX_BITS: usize = 1400;

#[derive(Component)]
pub struct Bit {
    vel: Vec3,
    spin: Vec3,
    size: f32,
    life: f32,
    age: f32,
    /// La polvere sale e si allarga, le schegge cadono e rimbalzano.
    dust: bool,
}
#[derive(Component)]
pub struct Flash {
    life: f32,
    max: f32,
    power: f32,
}

#[derive(Resource)]
pub struct BitAssets {
    cube: Handle<Mesh>,
    mats: HashMap<u8, Handle<StandardMaterial>>,
    dust: Handle<StandardMaterial>,
    tracer: Handle<StandardMaterial>,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mut map = HashMap::new();
    for m in 1..20u8 {
        let c = mesh::color(m);
        let col = Color::srgb(c[0], c[1], c[2]);
        let l = col.to_linear();
        map.insert(
            m,
            mats.add(StandardMaterial {
                base_color: col,
                perceptual_roughness: 0.9,
                emissive: if glows(m) || m == mat::FLESH {
                    l * if glows(m) { 5.0 } else { 0.35 }
                } else {
                    LinearRgba::BLACK
                },
                ..default()
            }),
        );
    }
    cmd.insert_resource(BitAssets {
        cube: meshes.add(Cuboid::from_length(1.0)),
        mats: map,
        dust: mats.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.58, 0.52),
            perceptual_roughness: 1.0,
            ..default()
        }),
        tracer: mats.add(StandardMaterial { base_color: Color::linear_rgb(9.0, 6.0, 2.2), unlit: true, ..default() }),
    });
}

struct Spray<'a, 'w, 's> {
    cmd: &'a mut Commands<'w, 's>,
    a: &'a BitAssets,
    seed: &'a mut u32,
}
impl Spray<'_, '_, '_> {
    fn r(&mut self) -> f32 {
        *self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*self.seed >> 8) as f32 / (1 << 24) as f32
    }
    fn s(&mut self) -> Vec3 {
        vec3(self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0)
    }
    fn bit(&mut self, at: Vec3, m: Handle<StandardMaterial>, vel: Vec3, size: f32, life: f32, dust: bool) {
        let spin = self.s() * 14.0;
        let mesh = self.a.cube.clone();
        self.cmd.spawn((
            Bit { vel, spin, size, life, age: 0.0, dust },
            Mesh3d(mesh),
            MeshMaterial3d(m),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
        ));
    }
    fn dust(&mut self, at: Vec3, n: usize, speed: f32, up: f32) {
        for _ in 0..n {
            let mut v = self.s() * speed;
            v.y = v.y.abs() * up;
            let (sz, l) = (0.05 + self.r() * 0.10, 0.5 + self.r() * 0.8);
            let p = at + self.s() * 0.25;
            let m = self.a.dust.clone();
            self.bit(p.max(vec3(-99.0, 0.05, -99.0)), m, v, sz, l, true);
        }
    }
    fn flash(&mut self, at: Vec3, color: Color, power: f32, max: f32) {
        self.cmd.spawn((
            Flash { life: 0.0, max, power },
            PointLight { color, intensity: power, range: 14.0, ..default() },
            Transform::from_translation(at),
        ));
    }
}

/// Punto della bocca dell'arma disegnata, che può differire di poco da quella simulata.
fn muzzle(look: &Look, sim: &Sim, player: usize) -> Vec3 {
    if look.aim_t > 0.72 {
        look.cam.translation + look.cam.rotation * vec3(0.19, -0.19, -1.1)
    } else {
        Sim::muzzle(&sim.players[player])
    }
}

pub fn spawn(
    mut cmd: Commands,
    view: Res<View>,
    assets: Res<BitAssets>,
    mut look: ResMut<Look>,
    bits: Query<(Entity, &Bit)>,
    mut seed: Local<u32>,
) {
    let mut count = bits.iter().len();
    let mut spray = Spray { cmd: &mut cmd, a: &assets, seed: &mut seed };
    for e in &view.pending {
        match e {
            Ev::Voxels { cells, size, dir, force } => {
                let cap = if *force > 3.0 { 90 } else { 26 };
                let step = (cells.len() / cap).max(1);
                for (p, m) in cells.iter().step_by(step) {
                    if count > MAX_BITS {
                        break;
                    }
                    count += 1;
                    let sp = 1.6 + force.min(9.0) * 0.45;
                    // una parte schizza indietro verso chi spara, il resto esce dietro
                    let back = if spray.r() < 0.35 { -0.6 } else { 1.0 };
                    let v = (*dir * back + spray.s() * 0.75 + Vec3::Y * 0.55) * sp * (0.4 + spray.r());
                    let life = 2.0 + spray.r() * 5.0;
                    let h = spray.a.mats.get(m).cloned().unwrap_or_default();
                    let sz = size * (0.7 + 0.5 * spray.r()) * (step as f32).cbrt().min(1.6);
                    spray.bit(*p, h, v, sz, life, false);
                }
            }
            Ev::Tracer { player, to, heavy, hit } => {
                let from = muzzle(&look, &view.sim, *player);
                let d = *to - from;
                let len = d.length().max(0.1);
                let w = if *heavy { 0.06 } else { 0.022 };
                let mesh = spray.a.cube.clone();
                let m = spray.a.tracer.clone();
                spray.cmd.spawn((
                    Flash { life: 0.0, max: if *heavy { 0.11 } else { 0.05 }, power: 0.0 },
                    Mesh3d(mesh),
                    MeshMaterial3d(m.clone()),
                    NotShadowCaster,
                    Transform::from_translation(from + d * 0.5)
                        .looking_to(d / len, Vec3::Y)
                        .with_scale(vec3(w, w, len)),
                ));
                spray.flash(from, Color::srgb(1.0, 0.75, 0.4), if *heavy { 260_000.0 } else { 70_000.0 }, 0.07);
                for _ in 0..if *heavy { 9 } else { 3 } {
                    let v = d / len * (3.0 + spray.r() * 5.0) + spray.s() * 1.6;
                    let s = 0.02 + spray.r() * if *heavy { 0.05 } else { 0.025 };
                    let life = 0.10 + spray.r() * 0.08;
                    spray.bit(from, m.clone(), v, s, life, true);
                }
                if *heavy && *hit {
                    spray.flash(*to - d / len * 0.3, Color::srgb(1.0, 0.3, 0.7), 120_000.0, 0.12);
                }
                look.kick(if *heavy { 0.045 } else { 0.009 }, if *heavy { 0.42 } else { 0.10 });
            }
            Ev::Severed(p) => look.shake_at(*p, 0.35),
            Ev::Burst(p) => {
                spray.flash(*p, Color::srgb(1.0, 0.2, 0.8), 500_000.0, 0.3);
                look.shake_at(*p, 0.6);
            }
            Ev::Died(p, burst) => {
                if *burst {
                    spray.flash(*p, Color::srgb(1.0, 0.2, 0.75), 1_200_000.0, 0.45);
                    let m = spray.a.mats[&mat::CORE].clone();
                    for _ in 0..70 {
                        let v = spray.s().normalize_or(Vec3::Y) * (3.0 + spray.r() * 7.0) + Vec3::Y * 2.0;
                        let life = 1.5 + spray.r() * 2.0;
                        spray.bit(*p, m.clone(), v, 0.05, life, false);
                    }
                }
                look.shake_at(*p, if *burst { 0.9 } else { 0.3 });
            }
            Ev::Dust(p, v) => {
                if count < MAX_BITS {
                    count += 8;
                    spray.dust(*p, (*v as usize).clamp(2, 14), 1.2 + v * 0.12, 0.7);
                }
            }
            Ev::Thud(p, v) => {
                spray.dust(*p, 16, 2.4, 0.35);
                look.shake_at(*p, v * 0.09);
            }
            Ev::Step(p, v) => {
                spray.dust(*p, if *v > 5.0 { 5 } else { 1 }, 1.0, 0.4);
                look.shake_at(*p, v * 0.022);
            }
            Ev::Hurt => look.shake(0.9),
            Ev::Sound(..) | Ev::Label(_) => {}
        }
    }
}

pub fn update(
    mut cmd: Commands,
    time: Res<Time>,
    mut bits: Query<(Entity, &mut Bit, &mut Transform)>,
    mut flashes: Query<(Entity, &mut Flash, Option<&mut PointLight>)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut b, mut t) in &mut bits {
        b.age += dt;
        if b.age > b.life {
            cmd.entity(e).despawn();
            continue;
        }
        let k = b.age / b.life;
        if b.dust {
            b.vel *= 1.0 - (3.0 * dt).min(1.0);
            t.translation += b.vel * dt;
            t.scale = Vec3::splat(b.size * (1.0 - k * k));
        } else {
            b.vel.y -= 13.0 * dt;
            t.translation += b.vel * dt;
            let floor = b.size * 0.5;
            if t.translation.y < floor {
                t.translation.y = floor;
                b.vel = vec3(b.vel.x * 0.55, -b.vel.y * 0.32, b.vel.z * 0.55);
                b.spin *= 0.4;
                if b.vel.length() < 0.5 {
                    b.vel = Vec3::ZERO;
                    b.spin = Vec3::ZERO;
                }
            }
            if b.spin != Vec3::ZERO {
                t.rotate(Quat::from_scaled_axis(b.spin * dt));
            }
            t.scale = Vec3::splat(b.size * ((1.0 - k) * 4.0).min(1.0));
        }
    }
    for (e, mut f, l) in &mut flashes {
        f.life += dt;
        if f.life >= f.max {
            cmd.entity(e).despawn();
        } else if let Some(mut l) = l {
            l.intensity = f.power * (1.0 - f.life / f.max);
        }
    }
}
