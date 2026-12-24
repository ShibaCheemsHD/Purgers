//! Grafica, comandi e telecamera. Legge la simulazione, non decide niente.
mod angel;
mod audio;
mod fx;
mod hud;
mod mesh;
pub mod prova;

use crate::sim::demon::Mode;
use crate::sim::voxel::raycast_world;
use crate::sim::{DT, Ev, Input, World as Sim};
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::{CursorGrabMode, CursorOptions};
use std::collections::HashMap;

/// La simulazione più ciò che serve a mostrarla.
#[derive(Resource)]
pub struct View {
    pub sim: Sim,
    /// Eventi dei passi fatti in questo fotogramma.
    pub pending: Vec<Ev>,
    /// Frazione tra l'ultimo passo e il prossimo.
    pub alpha: f32,
    shown: HashMap<u32, Shown>,
}
struct Shown {
    root: Entity,
    rev: u32,
    parts: [Option<Entity>; 2],
}

#[derive(Resource)]
pub struct Mats {
    pub solid: Handle<StandardMaterial>,
    pub glow: Handle<StandardMaterial>,
}

/// Sguardo e comandi del giocatore locale.
#[derive(Resource)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
    /// 0 = terza persona, 1 = prima persona.
    pub aim_t: f32,
    pub slug: bool,
    pub help: bool,
    pub grabbed: bool,
    pub cam: Transform,
    recoil: f32,
    trauma: f32,
    jump: bool,
    cmd: Input,
    fov_kick: f32,
}
impl Look {
    pub fn kick(&mut self, up: f32, shake: f32) {
        self.recoil += up;
        self.fov_kick += up;
        self.trauma = (self.trauma + shake * 0.5).min(1.0);
    }
    pub fn shake(&mut self, v: f32) {
        self.trauma = (self.trauma + v).min(1.0);
    }
    pub fn shake_at(&mut self, p: Vec3, v: f32) {
        self.shake(v / (1.0 + (p.distance(self.cam.translation) / 7.0).powi(2)));
    }
}

pub struct ViewPlugin;
impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(1.0 / DT as f64))
            .insert_resource(ClearColor(SKY))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.72, 0.80, 1.0), brightness: 650.0, ..default() })
            .insert_resource(View { sim: Sim::new(Mode::Dummy, 1), pending: vec![], alpha: 0.0, shown: default() })
            .insert_resource(Look {
                yaw: 0.0,
                pitch: 0.0,
                aim_t: 0.0,
                slug: false,
                help: true,
                grabbed: false,
                cam: Transform::from_xyz(0.7, 1.9, 11.0),
                recoil: 0.0,
                trauma: 0.0,
                jump: false,
                cmd: Input::default(),
                fov_kick: 0.0,
            })
            .add_systems(Startup, (setup, fx::setup, audio::setup, hud::setup))
            .add_systems(First, |mut v: ResMut<View>| v.pending.clear())
            .add_systems(PreUpdate, controls.after(bevy::input::InputSystems))
            .add_systems(FixedUpdate, step)
            .add_systems(
                Update,
                (camera, sync, angel::animate, fx::spawn, fx::update, audio::play, hud::update).chain(),
            );
    }
}

const SKY: Color = Color::srgb(0.50, 0.60, 0.68);

#[derive(Component)]
pub struct Cam;

fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let m = Mats {
        solid: mats.add(StandardMaterial { perceptual_roughness: 0.88, reflectance: 0.25, ..default() }),
        // il colore dei cubetti moltiplica questa luce: oltre 1 il bagliore si espande
        glow: mats.add(StandardMaterial { base_color: Color::linear_rgb(2.1, 2.1, 2.1), unlit: true, ..default() }),
    };
    let cam = cmd
        .spawn((
            Cam,
            Camera3d::default(),
            Hdr,
            Projection::from(PerspectiveProjection { fov: 1.25, near: 0.05, ..default() }),
            Tonemapping::AcesFitted,
            Bloom { intensity: 0.16, ..Bloom::NATURAL },
            DistanceFog { color: SKY, falloff: FogFalloff::Linear { start: 18.0, end: 65.0 }, ..default() },
            Transform::from_xyz(0.0, 2.0, 11.0),
        ))
        .id();
    cmd.spawn((
        DirectionalLight {
            illuminance: 11_000.0,
            color: Color::srgb(1.0, 0.90, 0.74),
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 7.0,
            maximum_distance: 45.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(7.0, 11.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    angel::spawn(&mut cmd, 0, &mut meshes, &m);
    angel::spawn_view_gun(&mut cmd, cam, &mut meshes, &m);

    // pavimento a lastre, un pixel ogni 6 cm come i cubetti
    let n = 128u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (sx, sy) = (x / 16, y / 16);
            let h = |a: u32, b: u32, s| crate::sim::voxel::hash3(IVec3::new(a as i32, b as i32, 0), s);
            let edge = x % 16 == 0 || y % 16 == 0;
            let v = 0.36 + 0.08 * h(sx, sy, 1) + 0.05 * (h(x, y, 2) - 0.5) - if edge { 0.13 } else { 0.0 };
            let v = if h(x / 2, y / 2, 5) > 0.985 { v - 0.1 } else { v };
            px.extend([(v * 0.94 * 255.0) as u8, (v * 0.98 * 255.0) as u8, (v * 1.06 * 255.0) as u8, 255]);
        }
    }
    let mut img = Image::new(
        Extent3d { width: n, height: n, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    // copie rimpicciolite, altrimenti da lontano il pavimento sfarfalla
    let mut level = img.data.clone().unwrap();
    let (mut w, mut levels) = (n as usize, 1);
    while w > 1 {
        let h = w / 2;
        let mut next = Vec::with_capacity(h * h * 4);
        for y in 0..h {
            for x in 0..h {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| level[((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u32;
                    next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8);
                }
            }
        }
        img.data.as_mut().unwrap().extend(&next);
        level = next;
        w = h;
        levels += 1;
    }
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    let size = 240.0;
    let rep = size / (n as f32 * 0.06);
    cmd.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size, size))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color_texture: Some(images.add(img)),
            perceptual_roughness: 0.95,
            reflectance: 0.15,
            uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(rep)),
            ..default()
        })),
    ));
    cmd.insert_resource(m);
}

#[allow(clippy::too_many_arguments)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
    mut cursor: Single<(&Window, &mut CursorOptions)>,
    mut look: ResMut<Look>,
    mut view: ResMut<View>,
    script: Option<Res<prova::Script>>,
) {
    if script.is_some() {
        return; // comandi scritti dalla prova automatica
    }
    let was = look.grabbed;
    if keys.just_pressed(KeyCode::Escape) || !cursor.0.focused {
        look.grabbed = false;
    } else if mouse.just_pressed(MouseButton::Left) {
        look.grabbed = true;
    }
    if look.grabbed != was {
        cursor.1.visible = !look.grabbed;
        cursor.1.grab_mode = if look.grabbed { CursorGrabMode::Locked } else { CursorGrabMode::None };
    }
    if !look.grabbed {
        look.cmd = Input::default();
        return;
    }
    let sens = 0.0021 * (1.0 - 0.45 * look.aim_t);
    look.yaw -= motion.delta.x * sens;
    look.pitch = (look.pitch - motion.delta.y * sens).clamp(-1.45, 1.45);
    if keys.just_pressed(KeyCode::KeyQ) || wheel.delta.y.abs() > 0.1 {
        look.slug = !look.slug;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        look.help = !look.help;
    }
    if keys.just_pressed(KeyCode::Digit1) {
        view.sim.demon.mode = Mode::Dummy;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        view.sim.demon.mode = Mode::Fight;
    }
    let mode = view.sim.demon.mode;
    if keys.just_pressed(KeyCode::Digit3) {
        if !view.sim.demon.alive {
            view.sim.respawn_demon(mode);
        }
        let p = view.sim.players[0].pos;
        view.sim.demon.order_charge(p);
    }
    if keys.just_pressed(KeyCode::KeyN) {
        view.sim.respawn_demon(mode);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        view.sim = Sim::new(mode, 1);
        (look.yaw, look.pitch) = (0.0, 0.0);
    }
    let ax = |a, b| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
    look.jump |= keys.just_pressed(KeyCode::Space);
    look.cmd = Input {
        mv: vec2(ax(KeyCode::KeyD, KeyCode::KeyA), ax(KeyCode::KeyW, KeyCode::KeyS)),
        sprint: keys.pressed(KeyCode::ShiftLeft),
        aim: mouse.pressed(MouseButton::Right),
        // il clic che cattura il mouse non spara
        fire: mouse.pressed(MouseButton::Left) && was,
        ..default()
    };
}

fn step(mut view: ResMut<View>, mut look: ResMut<Look>) {
    let inp = Input {
        yaw: look.yaw,
        pitch: look.pitch + look.recoil,
        jump: look.jump,
        slug: look.slug,
        ray_o: look.cam.translation,
        ray_d: Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch + look.recoil, 0.0) * Vec3::NEG_Z,
        ..look.cmd
    };
    look.jump = false;
    view.sim.step(&[inp]);
    let mut ev = std::mem::take(&mut view.sim.ev);
    view.pending.append(&mut ev);
}

fn camera(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    mut cam: Single<(&mut Transform, &mut Projection), With<Cam>>,
) {
    let dt = time.delta_secs();
    view.alpha = fixed.overstep_fraction();
    let want = look.cmd.aim as i32 as f32;
    let speed = dt / 0.16;
    look.aim_t = (look.aim_t + (want - look.aim_t).clamp(-speed, speed)).clamp(0.0, 1.0);
    look.recoil *= (-9.0 * dt).exp();
    look.fov_kick *= (-12.0 * dt).exp();
    look.trauma = (look.trauma - 1.7 * dt).max(0.0);

    let p = &view.sim.players[0];
    let eye = p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.62;
    let rot = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch + look.recoil, 0.0);
    let t = look.aim_t * look.aim_t * (3.0 - 2.0 * look.aim_t);
    let shoulder = eye + rot * vec3(0.98, 0.24, 0.0) * (1.0 - t);
    let back = rot * Vec3::Z;
    let mut dist = 2.9 * (1.0 - t);
    for w in &view.sim.walls {
        if let Some(h) = raycast_world(&w.body.grid, &w.body.pose, shoulder, back, dist + 0.25) {
            dist = dist.min((h.t - 0.25).max(0.2));
        }
    }
    let mut at = shoulder + back * dist;
    at.y = at.y.max(0.15);
    // lo sguardo vero, senza scossoni: da qui parte il raggio di mira
    look.cam = Transform::from_translation(at).with_rotation(rot);
    let s = look.trauma * look.trauma;
    let c = time.elapsed_secs() * 31.0;
    let shake = Quat::from_euler(
        EulerRot::YXZ,
        (c.sin() + (c * 1.7).sin()) * 0.013 * s,
        ((c * 1.3).cos() + (c * 2.1).sin()) * 0.013 * s,
        (c * 0.9).sin() * 0.022 * s,
    );
    *cam.0 = look.cam.with_rotation(rot * shake);
    if let Projection::Perspective(q) = cam.1.as_mut() {
        q.fov = 0.98 - 0.28 * t + look.fov_kick * 0.6;
    }
}

/// Allinea le entità ai pezzi della simulazione e ricostruisce solo le mesh cambiate.
fn sync(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tr: Query<&mut Transform, Without<Cam>>,
) {
    let view = &mut *view;
    let mut alive = Vec::new();
    for b in view.sim.bodies() {
        alive.push(b.id);
        let t = Transform::from_translation(b.prev.translation.lerp(b.pose.translation, view.alpha))
            .with_rotation(b.prev.rotation.slerp(b.pose.rotation, view.alpha));
        let s = view.shown.entry(b.id).or_insert_with(|| Shown {
            root: cmd.spawn((t, Visibility::default())).id(),
            rev: 0,
            parts: [None; 2],
        });
        if let Ok(mut q) = tr.get_mut(s.root) {
            *q = t;
        }
        if s.rev != b.grid.rev {
            s.rev = b.grid.rev;
            let (a, g) = mesh::build(&b.grid);
            for (k, m) in [a, g].into_iter().enumerate() {
                match (m, s.parts[k]) {
                    (Some(m), Some(e)) => {
                        cmd.entity(e).insert(Mesh3d(meshes.add(m)));
                    }
                    (Some(m), None) => {
                        let mat = if k == 0 { &mats.solid } else { &mats.glow };
                        let e = cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), ChildOf(s.root))).id();
                        s.parts[k] = Some(e);
                    }
                    (None, Some(e)) => {
                        cmd.entity(e).despawn();
                        s.parts[k] = None;
                    }
                    (None, None) => {}
                }
            }
        }
    }
    alive.sort_unstable();
    view.shown.retain(|id, s| {
        let keep = alive.binary_search(id).is_ok();
        if !keep {
            cmd.entity(s.root).despawn();
        }
        keep
    });
}
