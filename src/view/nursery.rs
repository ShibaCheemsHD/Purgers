//! La scheda video prepara ogni modo di disegnare la prima volta che serve, e finché non ha finito la cosa non si vede: il
//! primo muro che si rompeva spariva per un attimo. Qui ce n'è un campione per ogni materia e ogni forma di vertici, tanto
//! piccolo da non vedersi, sempre davanti alla telecamera: è tutto pronto già dal menu, e anche dopo un cambio di qualità.
//! Che cosa arriva ancora tardi lo scrive `pace.rs` in `purgers-prestazioni.txt`, alla voce "DISEGNO NUOVO".
use super::{Cam, Mats, SHADES, mesh, style, within};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::erased_render_asset::prepare_erased_assets;
use bevy::render::render_asset::prepare_assets;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp};

pub fn stand(mut cmd: Commands, cam: Single<Entity, With<Cam>>, mats: Res<Mats>, inks: (Res<style::Nib>, Res<style::Chalk>), kit: Res<super::miracle::Kit>, sky: Single<&MeshMaterial3d<super::Sky>>, mut gloom: ResMut<Assets<super::skin::Shroud>>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut b = mesh::Buf::default();
    for p in [Vec3::ZERO, Vec3::X, Vec3::Y] {
        b.vertex(p, Vec3::Z, [1, 0, 0], [0.0; 2], 0.5, 0.0);
    }
    b.idx.extend([0, 1, 2]);
    let raw = b.mesh().unwrap();
    let both = [meshes.add(mesh::pressed(raw.clone())), meshes.add(raw)];
    let dot = (Transform::from_xyz(0.0, 0.0, -2.0).with_scale(Vec3::splat(1e-5)), NoFrustumCulling, ChildOf(*cam));
    for m in &both {
        let one = (Mesh3d(m.clone()), dot.clone());
        for skin in [&mats.0, &mats.2, &mats.4, &mats.5, &mats.6, &mats.7, &mats.8] {
            cmd.spawn((one.clone(), MeshMaterial3d(skin.clone()), style::Bare, NotShadowCaster));
            cmd.spawn((one.clone(), MeshMaterial3d(skin.clone()), style::Bare, NotShadowCaster, within(1e6)));
        }
        cmd.spawn((one.clone(), MeshMaterial3d(mats.1.clone()), NotShadowCaster));
        for ink in [&inks.0.0, &inks.1.0] {
            cmd.spawn((one.clone(), MeshMaterial3d(ink.clone()), NotShadowCaster));
            cmd.spawn((one.clone(), MeshMaterial3d(ink.clone()), NotShadowCaster, within(1e6)));
        }
        let dark = (MeshMaterial3d(mats.3.clone()), RenderLayers::layer(SHADES));
        cmd.spawn((one.clone(), dark.clone()));
        cmd.spawn((one, dark, within(1e6)));
    }
    // le montagne e il buio ai bordi, che al deposito non ci sono
    let bare = |a: bevy::mesh::MeshVertexAttribute, v: bevy::mesh::VertexAttributeValues| {
        let m = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, mesh::usage())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0; 2]; 3]);
        m.with_inserted_attribute(a, v).with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 1, 2]))
    };
    let far = meshes.add(bare(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; 3].into()));
    let dim = meshes.add(bare(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32; 2]; 3].into()));
    cmd.spawn((Mesh3d(far), MeshMaterial3d(sky.0.clone()), style::Bare, NotShadowCaster, dot.clone()));
    cmd.spawn((Mesh3d(dim), MeshMaterial3d(gloom.add(super::skin::Shroud {})), NotShadowCaster, dot.clone()));
    let cube = meshes.add(Cuboid::default());
    for p in kit.paints.values() {
        cmd.spawn((Mesh3d(cube.clone()), MeshMaterial3d(p.clone()), NotShadowCaster, dot.clone()));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostStartup, stand);
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    // Bevy toglie una materia cambiata e la rifà subito, ma se una sua figura nuova non è ancora arrivata alla scheda la
    // rifà il fotogramma dopo: il cielo lampeggiava ogni volta che il sole ridisegnava le ombre sulle montagne
    render.add_systems(Render, (after::<super::skin::Skin>(), after::<super::Sky>(), after::<super::skin::Plain>(), after::<super::skin::Ink>()));
}
/// Prima le figure, poi la materia che le usa.
fn after<M: Material>() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem>
where
    M::Data: PartialEq + Eq + std::hash::Hash + Clone,
{
    (|| {}).after(prepare_assets::<GpuImage>).before(prepare_erased_assets::<MeshMaterial3d<M>>).into_configs()
}
