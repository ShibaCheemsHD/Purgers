//! Il mare di luce dell'Onda: una superficie vera, distesa sul terreno, con una cresta che corre in fuori e l'acqua bassa che
//! le resta dietro e si ritira a chiazze. È trasparente apposta: dentro si devono vedere i corpi che volano e la terra.
use super::{View, skin::keep_distance};
use crate::sim::aureole::{FAR, SLICES, Wave};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::f32::consts::TAU;

/// Quanto resta a terra la luce dopo che la cresta è arrivata in fondo.
const EBB: f32 = 1.1;
/// Giri e spicchi della superficie.
const RINGS: usize = 72;
const SIDES: usize = 144;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Sea {
    /// Centro, e raggio della cresta.
    at: Vec4,
    /// Altezza della cresta, secondi, quanto si è ritirata 0..1, seme.
    how: Vec4,
    /// Fin dove arriva ogni spicchio.
    stop: [Vec4; SLICES / 4],
}
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct Tide {
    #[uniform(0)]
    sea: Sea,
}
impl Material for Tide {
    fn vertex_shader() -> ShaderRef {
        "embedded://purgers/view/tide.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/tide.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn specialize(_: &MaterialPipeline, desc: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        keep_distance(desc);
        desc.primitive.cull_mode = None;
        desc.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), Mesh::ATTRIBUTE_UV_0.at_shader_location(1)])?];
        Ok(())
    }
}

#[derive(Component)]
pub struct Pool {
    at: Vec3,
    r: f32,
    t: f32,
    /// Secondi da quando la cresta non corre più.
    still: f32,
    stop: [f32; SLICES],
}

/// La superficie posata sul terreno vero: nella uv la distanza dal centro e lo spicchio.
fn bed(sim: &crate::sim::World, w: &Wave) -> Mesh {
    let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
    for n in 0..=RINGS {
        // più fitta vicino, dove la si guarda
        let r = FAR * 1.06 * (n as f32 / RINGS as f32).powf(1.15);
        for k in 0..=SIDES {
            let s = k as f32 / SIDES as f32;
            let p = w.at + Quat::from_rotation_y(s * TAU) * w.dir * r;
            pos.push(sim.soil.on(p + Vec3::Y * 0.5).to_array());
            uv.push([r, s * SLICES as f32]);
        }
    }
    let row = SIDES as u32 + 1;
    for n in 0..RINGS as u32 {
        for k in 0..SIDES as u32 {
            let a = n * row + k;
            idx.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

pub fn show(mut cmd: Commands, view: Res<View>, time: Res<Time>, mut meshes: ResMut<Assets<Mesh>>, mut tides: ResMut<Assets<Tide>>, mut all: Query<(Entity, &mut Pool, &MeshMaterial3d<Tide>)>, mut epoch: Local<u32>) {
    let sim = &view.sim;
    let dt = time.delta_secs().min(0.05);
    let fresh = std::mem::replace(&mut *epoch, view.epoch) != view.epoch;
    for (e, mut p, look) in &mut all {
        p.t += dt;
        match sim.yard.waves.iter().find(|w| w.at == p.at) {
            Some(w) => (p.r, p.stop) = (w.r, w.stop),
            None => {
                p.still += dt;
                p.r += 6.0 * dt * (1.0 - p.still / EBB).max(0.0);
            }
        }
        if fresh || p.still > EBB {
            cmd.entity(e).despawn();
            continue;
        }
        let Some(mut m) = tides.get_mut(&look.0) else { continue };
        let u = (p.r / FAR).min(1.0);
        // nasce alta e si abbassa correndo
        let high = 1.75 * (p.r / 5.5).min(1.0) * (1.0 - 0.72 * u * u) * (1.0 - p.still / EBB);
        m.sea.at = p.at.extend(p.r);
        m.sea.how = vec4(high, p.t, p.still / EBB, (p.at.x * 0.37).fract());
        for (q, s) in m.sea.stop.iter_mut().zip(p.stop.chunks(4)) {
            *q = vec4(s[0], s[1], s[2], s[3]).min(Vec4::splat(99.0));
        }
    }
    for w in &sim.yard.waves {
        if !fresh && all.iter().any(|p| p.1.at == w.at) {
            continue;
        }
        let look = MeshMaterial3d(tides.add(Tide::default()));
        cmd.spawn((Pool { at: w.at, r: w.r, t: 0.0, still: 0.0, stop: w.stop }, Mesh3d(meshes.add(bed(sim, w))), look, NotShadowCaster, NoFrustumCulling, super::style::Bare, Transform::default()));
    }
}
