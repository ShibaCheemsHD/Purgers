//! Il buio al bordo della zona, da vedere: cortine una dietro l'altra, braccia d'ombra che spuntano da terra.
use super::skin::Shroud;
use super::{Cam, View};
use crate::sim::gloom::{depth, hold};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Quante braccia si muovono insieme: le prime prendono chi gioca, le altre ondeggiano lungo la linea.
const GRAB: usize = 12;
const ARMS: usize = 64;
/// Cortine: metri oltre la linea, e altezza.
const VEILS: [(f32, f32); 4] = [(7.0, 9.0), (15.0, 20.0), (26.0, 36.0), (40.0, 60.0)];

#[derive(Component)]
pub struct Arm(usize);
#[derive(Component)]
pub struct Veil;

#[derive(Default)]
struct Form {
    pos: Vec<Vec3>,
    norm: Vec<Vec3>,
    uv: Vec<Vec2>,
    more: Vec<Vec2>,
    idx: Vec<u32>,
}
impl Form {
    fn put(&mut self, p: Vec3, n: Vec3, uv: Vec2, more: Vec2) -> u32 {
        self.pos.push(p);
        self.norm.push(n);
        self.uv.push(uv);
        self.more.push(more);
        self.pos.len() as u32 - 1
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.norm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.more)
            .with_inserted_indices(Indices::U32(self.idx))
    }
    /// Tubo che si assottiglia lungo una curva da `a` a `c` passando vicino a `b`.
    fn tube(&mut self, a: Vec3, b: Vec3, c: Vec3, r: f32, tip: f32) {
        const N: u32 = 7;
        const M: u32 = 9;
        let on = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
        let from = self.pos.len() as u32;
        for i in 0..=M {
            let t = i as f32 / M as f32;
            let d = (on((t + 0.05).min(1.0)) - on((t - 0.05).max(0.0))).normalize();
            let u = d.cross(vec3(0.3, 0.1, 1.0)).normalize();
            let v = d.cross(u);
            // nocche e tendini: non è un tubo liscio
            let wide = (r + (tip - r) * t) * (1.0 + 0.16 * (t * 17.0).sin());
            for k in 0..N {
                let g = k as f32 / N as f32 * TAU;
                let n = u * g.cos() + v * g.sin();
                self.put(on(t) + n * wide, n, vec2(0.0, -100.0), Vec2::ZERO);
            }
        }
        for i in 0..M {
            for k in 0..N {
                let (p, q) = (from + i * N + k, from + i * N + (k + 1) % N);
                self.idx.extend([p, q, p + N, q, q + N, p + N]);
            }
        }
    }
}
/// Un braccio alto un metro, che si piega verso +x con le dita aperte.
fn arm() -> Mesh {
    let mut f = Form::default();
    let palm = vec3(0.26, 0.80, 0.0);
    f.tube(vec3(0.0, -0.15, 0.0), vec3(-0.16, 0.55, 0.03), palm, 0.10, 0.045);
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.40;
        let long = [0.17, 0.25, 0.28, 0.25, 0.19][k];
        let side = vec3(0.35, a.cos(), a.sin()).normalize();
        let mid = palm + side * long * 0.62;
        f.tube(palm - Vec3::Y * 0.02, mid, mid + vec3(0.75, 0.05, a.sin() * 0.3) * long * 0.8, 0.032, 0.005);
    }
    f.mesh()
}
/// Una cortina lungo tutto il bordo, `off` metri oltre la linea.
fn veil(view: &View, off: f32, high: f32) -> Mesh {
    let soil = &view.sim.soil;
    let mut f = Form::default();
    const N: u32 = 720;
    let (mut run, mut was) = (0.0, None);
    for k in 0..=N {
        let d = Vec2::from_angle(k as f32 / N as f32 * TAU);
        let (mut lo, mut hi) = (300.0, 900.0);
        for _ in 0..18 {
            let r = (lo + hi) * 0.5;
            if depth(d * r) < off { lo = r } else { hi = r }
        }
        let p = d * lo;
        run += was.map_or(0.0, |w: Vec2| w.distance(p));
        was = Some(p);
        let y = soil.at(vec3(p.x, 0.0, p.y));
        let n = vec3(-d.x, 0.0, -d.y);
        let a = f.put(vec3(p.x, y - 2.0, p.y), n, vec2(run, -2.0), vec2(high, 0.0));
        f.put(vec3(p.x, y + high, p.y), n, vec2(run, high), vec2(high, 0.0));
        if k < N {
            f.idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    f.mesh()
}

/// Dove e quanto è spuntato ogni braccio.
#[allow(clippy::too_many_arguments)]
pub fn show(
    mut cmd: Commands,
    time: Res<Time>,
    view: Res<View>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Shroud>>,
    cam: Single<&Transform, (With<Cam>, Without<Arm>)>,
    veils: Query<Entity, With<Veil>>,
    mut arms: Query<(&Arm, &mut Transform, &mut Visibility)>,
    mut done: Local<Option<u32>>,
) {
    let zone = view.sim.shift.is_some();
    if *done != Some(view.epoch) {
        *done = Some(view.epoch);
        veils.iter().for_each(|e| cmd.entity(e).despawn());
        if zone {
            let m = mats.add(Shroud {});
            for (off, high) in VEILS {
                cmd.spawn((Veil, Mesh3d(meshes.add(veil(&view, off, high))), MeshMaterial3d(m.clone()), NoFrustumCulling, NotShadowCaster));
            }
            if arms.is_empty() {
                let mesh = meshes.add(arm());
                for k in 0..ARMS {
                    cmd.spawn((Arm(k), Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
                }
            }
        }
    }
    let t = time.elapsed_secs();
    let p = &view.sim.players[0];
    let me = p.prev.lerp(p.pos, view.alpha);
    let eye = cam.translation;
    let near = depth(vec2(eye.x, eye.z)) > -70.0;
    // il punto della linea più vicino a chi guarda
    let edge = hold(eye, 0.0).with_y(0.0);
    let side = eye.with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y);
    for (a, mut at, mut seen) in &mut arms {
        let k = a.0;
        let h = |n: u32| crate::sim::voxel::hash3(IVec3::new(k as i32, n as i32, 5), 77);
        let (foot, face, tall, grow) = if k < GRAB {
            // si chiudono addosso: spuntano larghe, poi stringono
            let g = p.gloom.min(1.0);
            let turn = k as f32 / GRAB as f32 * TAU + 0.4 * h(1);
            let d = vec3(turn.cos(), 0.0, turn.sin());
            let late = 0.10 + 0.55 * h(2);
            let grow = ((g - late) / 0.22).clamp(0.0, 1.0);
            (me + d * (1.55 - 0.85 * g + 0.3 * h(3)), -d, 1.5 + 1.0 * h(4), grow)
        } else {
            // ondeggiano sulla linea, legate al posto: chi cammina non se le porta dietro
            let step = 2.3;
            let slot = (side.dot(edge) / step).round() + (k - GRAB) as f32 - (ARMS - GRAB) as f32 * 0.5;
            let r = |n: i32| crate::sim::voxel::hash3(IVec3::new(slot as i32, n, 9), 31);
            let q = edge + side * (slot * step - side.dot(edge));
            let d = q.normalize_or(Vec3::X);
            let q = hold(q + d * 40.0, 0.0) + d * (1.0 + 13.0 * r(1));
            let beat = (t * (0.35 + 0.3 * r(2)) + r(3) * TAU).sin();
            let look = Quat::from_rotation_y((r(4) - 0.5) * 1.6) * -d;
            (q, look, 1.4 + 2.6 * r(5), (beat * 0.6 + 0.65).clamp(0.0, 1.0))
        };
        let show = zone && near && grow > 0.01 && (k >= GRAB || p.gloom > 0.0);
        *seen = if show { Visibility::Visible } else { Visibility::Hidden };
        if !show {
            continue;
        }
        let foot = view.sim.soil.on(foot);
        let sway = Quat::from_rotation_x(0.16 * (t * 1.9 + h(6) * TAU).sin()) * Quat::from_rotation_z(0.12 * (t * 1.4 + h(7) * PI).sin());
        *at = Transform::from_translation(foot)
            .with_rotation(Quat::from_rotation_y((-face.z).atan2(face.x)) * sway)
            .with_scale(vec3(tall * 0.9, tall * grow, tall * 0.9));
    }
}
