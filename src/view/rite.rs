//! Il pentacolo inciso a terra e la membrana dentro il portale. La simulazione dice quanto, qui si vede come.
use super::View;
use super::skin::{Plain, veil};
use crate::sim::swarm::{HOLE, HOLE_AT, STAR, point};
use crate::sim::voxel::hash3;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Archi del cerchio esterno.
const ARCS: usize = 30;
/// Quanto è lunga una linea della stella.
const LINE: f32 = STAR * 1.902;

struct Drawn {
    root: Entity,
    light: Entity,
    hot: Handle<Plain>,
    lines: [Entity; 5],
    arcs: Vec<Entity>,
}
struct Skinned {
    discs: [Entity; 2],
    light: Entity,
    /// Onda d'urto che corre a terra.
    wave: Entity,
    hot: Handle<Plain>,
    spin: f32,
}
#[derive(Resource)]
pub struct RiteAssets {
    line: Handle<Mesh>,
    arc: Handle<Mesh>,
    disc: Handle<Mesh>,
    wave: Handle<Mesh>,
    burnt: Handle<Plain>,
    swirl: [Handle<StandardMaterial>; 2],
}
#[derive(Default)]
pub struct Shown {
    marks: HashMap<u32, Drawn>,
    holes: HashMap<u32, Skinned>,
}

/// Solco nel terreno: striscia dai bordi mossi lungo -Z, da 0 a `len`, che segue `at`.
fn groove(n: usize, wide: f32, seed: u32, at: impl Fn(f32) -> (Vec3, Vec3)) -> Mesh {
    let (mut pos, mut idx) = (vec![], vec![]);
    for i in 0..=n {
        let (c, side) = at(i as f32 / n as f32);
        for s in [-1.0, 1.0] {
            let w = wide * (0.55 + 0.75 * hash3(IVec3::new(i as i32, s as i32, 0), seed));
            pos.push((c + side * s * w).to_array());
        }
        if i > 0 {
            let k = i as u32 * 2;
            idx.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; pos.len()];
    let uv = vec![[0.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Vortice: filamenti chiari che girano verso un centro nero. `thin` = solo i filamenti, il resto trasparente.
fn swirl(thin: bool) -> Image {
    const N: usize = 256;
    let noise = |a: f32, r: f32, s: u32| {
        // rumore liscio in coordinate polari, senza cucitura
        let (u, v) = (a / TAU * 9.0, r * 7.0);
        let (i, j) = (u.floor(), v.floor());
        let (fu, fv) = (u - i, v - j);
        let (fu, fv) = (fu * fu * (3.0 - 2.0 * fu), fv * fv * (3.0 - 2.0 * fv));
        let h = |x: f32, y: f32| hash3(IVec3::new((x as i32).rem_euclid(9), y as i32, 0), s);
        h(i, j).lerp(h(i + 1.0, j), fu).lerp(h(i, j + 1.0).lerp(h(i + 1.0, j + 1.0), fu), fv)
    };
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let p = (vec2(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let r = p.length();
            let a = (p.y.atan2(p.x) + 3.4 * (1.0 - r).powi(2) * 2.0).rem_euclid(TAU);
            let s = 11 + thin as u32 * 7;
            let n = noise(a, r, s) * 0.65 + noise((a * 2.0).rem_euclid(TAU), r * 2.0, s + 1) * 0.35;
            let vein = (1.0 - (n - 0.5).abs() * 9.0).clamp(0.0, 1.0).powi(2);
            let rim = ((r - 0.62) / 0.38).clamp(0.0, 1.0).powi(2);
            let v = (vein * (0.25 + 0.75 * r) + rim * 0.55).clamp(0.0, 1.0);
            let c = [v, v * v * 0.12, v * (0.36 + 0.14 * v)];
            let base = if thin { [0.0; 3] } else { [0.030, 0.002, 0.016] };
            for k in 0..3 {
                data.push(((base[k] + c[k]).min(1.0).powf(1.0 / 2.2) * 255.0) as u8);
            }
            data.push(if thin { (v * 255.0) as u8 } else { 255 });
        }
    }
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    let mut img =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

pub fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<Plain>>,
    mut solid: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut skin = |thin: bool| {
        // qui il tratto non deve passare: dietro il vortice non si vede niente
        solid.add(StandardMaterial {
            base_color: if thin { Color::linear_rgba(5.0, 4.0, 5.0, 0.8) } else { Color::linear_rgb(3.2, 2.6, 3.2) },
            base_color_texture: Some(images.add(swirl(thin))),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            alpha_mode: if thin { AlphaMode::Blend } else { AlphaMode::Opaque },
            ..default()
        })
    };
    let swirl = [skin(false), skin(true)];
    let arc = |t: f32| {
        let a = (t - 0.5) * TAU / ARCS as f32 * 1.06;
        let d = vec3(a.sin(), 0.0, -a.cos());
        (d * STAR * 1.12, -d)
    };
    cmd.insert_resource(RiteAssets {
        line: meshes.add(groove(40, 0.045, 3, |t| (vec3((t * 19.0).sin() * 0.012, 0.0, -t), Vec3::X))),
        arc: meshes.add(groove(5, 0.040, 4, arc)),
        disc: meshes.add(Circle::new(1.0).mesh().resolution(48)),
        wave: meshes.add(Annulus::new(0.86, 1.0).mesh().resolution(72)),
        burnt: plain.add(veil(StandardMaterial {
            base_color: Color::linear_rgb(0.012, 0.004, 0.005),
            perceptual_roughness: 0.55,
            ..default()
        })),
        swirl,
    });
}

fn draw(cmd: &mut Commands, a: &RiteAssets, hot: Handle<Plain>, at: Vec3, yaw: f32) -> Drawn {
    let light = cmd
        .spawn((
            PointLight { color: Color::srgb(1.0, 0.15, 0.55), intensity: 0.0, range: 9.0, ..default() },
            Transform::from_xyz(0.0, 0.7, 0.0),
        ))
        .id();
    let rot = Quat::from_rotation_y(yaw);
    let root = cmd.spawn((Transform::from_translation(at).with_rotation(rot), Visibility::default())).id();
    // il solco bruciato sta sotto ed è più largo, la brace sopra
    let mut strip = |mesh: &Handle<Mesh>| {
        let e = cmd.spawn((Transform::default(), Visibility::Hidden, ChildOf(root))).id();
        for (m, y, w) in [(&a.burnt, 0.006, 2.3), (&hot, 0.012, 1.0)] {
            cmd.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(m.clone()),
                NotShadowCaster,
                Transform::from_xyz(0.0, y, 0.0).with_scale(vec3(if mesh == &a.line { w } else { 1.0 }, 1.0, 1.0)),
                ChildOf(e),
            ));
        }
        e
    };
    let lines = std::array::from_fn(|_| strip(&a.line));
    let arcs = (0..ARCS).map(|_| strip(&a.arc)).collect();
    cmd.entity(light).insert(ChildOf(root));
    Drawn { root, light, hot, lines, arcs }
}

pub fn update(
    mut cmd: Commands,
    view: Res<View>,
    time: Res<Time>,
    a: Res<RiteAssets>,
    mut shown: Local<Shown>,
    mut plain: ResMut<Assets<Plain>>,
    mut tr: Query<(&mut Transform, &mut Visibility)>,
    mut lights: Query<&mut PointLight>,
) {
    let t = time.elapsed_secs();
    let sim = &view.sim;
    let mut alive = vec![];
    for m in sim.marks() {
        alive.push(m.id);
        let d = shown.marks.entry(m.id).or_insert_with(|| {
            let hot = plain.add(veil(StandardMaterial { unlit: true, base_color: Color::BLACK, ..default() }));
            draw(&mut cmd, &a, hot, m.at, m.yaw)
        });
        let beat = 0.82 + 0.18 * (t * 5.0).sin() * (t * 7.3).sin();
        if let Some(mut h) = plain.get_mut(&d.hot) {
            let g = m.glow.clamp(0.0, 1.8) * beat;
            h.base.base_color = Color::linear_rgb(0.02 + 7.0 * g, 0.004 + 0.35 * g, 0.012 + 2.6 * g);
        }
        if let Ok(mut l) = lights.get_mut(d.light) {
            l.intensity = 420_000.0 * m.glow.clamp(0.0, 1.8) * m.cut * beat;
        }
        // chiudendosi il segno si ritira
        let shut = (m.glow * 4.0).clamp(0.0, 1.0);
        for (k, e) in d.lines.iter().enumerate() {
            let Ok((mut q, mut v)) = tr.get_mut(*e) else { continue };
            let far = (m.cut * 5.0 - k as f32).clamp(0.0, 1.0) * shut;
            *v = if far > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
            let (from, to) = (point(Vec3::ZERO, 0.0, k * 2 % 5), point(Vec3::ZERO, 0.0, (k * 2 + 2) % 5));
            *q = Transform::from_translation(from).looking_to(to - from, Vec3::Y);
            q.scale.z = LINE * far.max(0.001);
        }
        for (k, e) in d.arcs.iter().enumerate() {
            let Ok((mut q, mut v)) = tr.get_mut(*e) else { continue };
            let on = m.cut * shut > (k as f32 + 0.5) / ARCS as f32;
            *v = if on { Visibility::Inherited } else { Visibility::Hidden };
            q.rotation = Quat::from_rotation_y(-(k as f32) * TAU / ARCS as f32);
        }
    }
    shown.marks.retain(|id, d| {
        let keep = alive.contains(id);
        if !keep {
            cmd.entity(d.root).despawn();
        }
        keep
    });

    for p in &sim.portals {
        let s = shown.holes.entry(p.mark.id).or_insert_with(|| {
            let mut disc = |k: usize| {
                let look = (Mesh3d(a.disc.clone()), MeshMaterial3d(a.swirl[k].clone()), NotShadowCaster);
                cmd.spawn((look, Transform::from_scale(Vec3::ZERO), Visibility::default())).id()
            };
            let discs = [disc(0), disc(1)];
            let glow = PointLight { color: Color::srgb(1.0, 0.18, 0.55), intensity: 0.0, range: 8.0, ..default() };
            let hot = plain.add(veil(StandardMaterial {
                unlit: true,
                double_sided: true,
                cull_mode: None,
                alpha_mode: AlphaMode::Add,
                ..default()
            }));
            let look = (Mesh3d(a.wave.clone()), MeshMaterial3d(hot.clone()), NotShadowCaster);
            let flat = Transform::from_translation(p.mark.at + Vec3::Y * 0.05)
                .with_rotation(Quat::from_rotation_x(-PI / 2.0))
                .with_scale(Vec3::ZERO);
            let wave = cmd.spawn((look, flat, Visibility::Hidden)).id();
            let light = cmd.spawn((glow, Transform::default(), Visibility::default())).id();
            Skinned { discs, light, wave, hot, spin: 0.0 }
        });
        let open = p.hole();
        s.spin += time.delta_secs() * (1.0 + 9.0 * p.frenzy());
        let fade = (-3.2 * p.wave).exp();
        if let Ok((mut q, mut v)) = tr.get_mut(s.wave) {
            *v = if fade > 0.02 { Visibility::Inherited } else { Visibility::Hidden };
            q.scale = Vec3::splat(0.6 + 9.0 * (1.0 - (-2.6 * p.wave).exp()));
        }
        if let Some(mut h) = plain.get_mut(&s.hot).filter(|_| fade > 0.01) {
            h.base.base_color = Color::linear_rgb(3.4 * fade, 0.35 * fade, 1.5 * fade);
        }
        let pose = p.body.pose;
        for (k, e) in s.discs.iter().enumerate() {
            let Ok((mut q, _)) = tr.get_mut(*e) else { continue };
            let spin = if k == 0 { s.spin * 0.7 } else { -s.spin * 1.3 + 1.0 };
            let breathe = 1.0 + 0.02 * (t * 3.0 + k as f32 * PI).sin();
            // il disco gira dentro un'apertura appena ovale: la differenza sparisce dietro la carne
            let size = HOLE.0.max(HOLE.1) * open * breathe;
            q.translation = pose.transform_point(HOLE_AT + Vec3::Z * 0.03 * k as f32);
            q.rotation = pose.rotation * Quat::from_rotation_z(spin);
            q.scale = Vec3::splat(size.max(0.0001));
        }
        if let Ok((mut q, _)) = tr.get_mut(s.light) {
            q.translation = pose.transform_point(HOLE_AT + Vec3::Z * 0.8);
        }
        if let Ok(mut l) = lights.get_mut(s.light) {
            l.intensity = 260_000.0 * open * (0.85 + 0.15 * (t * 9.0).sin()) + 3_500_000.0 * (-7.0 * p.wave).exp();
        }
    }
    shown.holes.retain(|id, s| {
        let keep = sim.portals.iter().any(|p| p.mark.id == *id);
        if !keep {
            s.discs.iter().chain([&s.light, &s.wave]).for_each(|e| cmd.entity(*e).despawn());
        }
        keep
    });
}
