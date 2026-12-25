//! Grafica, comandi e telecamera. Legge la simulazione, non decide niente.
mod angel;
mod audio;
mod dent;
mod fx;
mod hud;
mod mesh;
mod nest;
pub mod prova;
mod rite;
mod skin;
mod style;
mod tools;

use crate::sim::Mode;
use crate::sim::soil::Soil;
use crate::sim::swarm::samples;
use crate::sim::voxel::{Grid, hash3, raycast_world};
use crate::sim::{Arm, Body, DT, Ev, Input, NESTS, World as Sim};
use bevy::asset::embedded_asset;
use bevy::camera::Hdr;
use bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, ShadowFilteringMethod};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};
use rapier3d::prelude::Pose;
use skin::{Plain, Skin, Sky, veil};
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

/// La simulazione più ciò che serve a mostrarla.
#[derive(Resource)]
pub struct View {
    pub sim: Sim,
    /// Eventi dei passi fatti in questo fotogramma.
    pub pending: Vec<Ev>,
    /// Frazione tra l'ultimo passo e il prossimo.
    pub alpha: f32,
    shown: HashMap<u32, Shown>,
    shapes: HashMap<u32, mesh::Shape>,
    /// Superfici dei pezzi intatti, per stampo e blocco.
    twins: HashMap<(usize, usize), Handle<Mesh>>,
    known: HashSet<usize>,
    /// Pezzi grandi mostrati un istante sotto terra all'avvio, perché poi non rallentino il gioco comparendo.
    warm: Vec<Body>,
}
struct Shown {
    root: Entity,
    /// Superfici per blocco e tipo: opaca o vetro.
    parts: HashMap<(usize, bool), Entity>,
}

/// Un materiale solo per tutto: quale sostanza è lo dicono i vertici.
#[derive(Resource)]
pub struct Mats(pub Handle<Skin>, pub Handle<Plain>);

/// Sguardo e comandi del giocatore locale.
#[derive(Resource)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
    /// 0 = terza persona, 1 = prima persona.
    pub aim_t: f32,
    pub arm: Arm,
    pub help: bool,
    /// Nemici fermi o all'attacco: vale anche dopo aver ricominciato.
    pub mode: Mode,
    pub grabbed: bool,
    /// Prossimo nido davanti a cui ricominciare col tasto 8.
    pub tour: usize,
    pub cam: Transform,
    /// Inquadratura imposta dalle prove automatiche.
    fixed: Option<(Transform, f32)>,
    recoil: f32,
    trauma: f32,
    jump: bool,
    dash: bool,
    reload: bool,
    /// Clic arrivato tra un passo e l'altro.
    fire: bool,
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
        embedded_asset!(app, "skin.wesl");
        embedded_asset!(app, "sky.wesl");
        embedded_asset!(app, "beam.wesl");
        embedded_asset!(app, "finish.wesl");
        embedded_asset!(app, "ink.wesl");
        app.add_plugins((
            MaterialPlugin::<Skin>::default(),
            MaterialPlugin::<Sky>::default(),
            MaterialPlugin::<Plain>::default(),
            MaterialPlugin::<skin::Beam>::default(),
            MaterialPlugin::<skin::Ink>::default(),
            FullscreenMaterialPlugin::<style::Finish>::default(),
        ))
        .insert_resource(prova::style())
        .insert_resource(prova::pen())
        .insert_resource(Time::<Fixed>::from_hz(1.0 / DT as f64))
        // ombre abbastanza fini per la risoluzione piena
        .insert_resource(DirectionalLightShadowMap { size: 4096 })
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(View {
            sim: Sim::range(Mode::Dummy, 1),
            pending: vec![],
            alpha: 0.0,
            shown: default(),
            shapes: default(),
            twins: default(),
            known: default(),
            warm: samples()
                .into_iter()
                .chain(
                    crate::sim::loom::samples()
                        .into_iter()
                        .zip(60..)
                        .map(|(g, k)| Body::new(u32::MAX - k, g, Pose::from_translation(Vec3::Y * -20.0))),
                )
                .collect(),
        })
        .insert_resource(Look {
            yaw: 0.0,
            pitch: 0.0,
            aim_t: 0.0,
            arm: Arm::Boiler,
            help: true,
            mode: Mode::Dummy,
            grabbed: false,
            tour: 0,
            cam: Transform::from_xyz(0.7, 1.9, 11.0),
            fixed: None,
            recoil: 0.0,
            trauma: 0.0,
            jump: false,
            dash: false,
            reload: false,
            fire: false,
            cmd: Input::default(),
            fov_kick: 0.0,
        })
        .add_systems(
            Startup,
            (setup, style::setup, fx::setup, rite::setup, nest::setup, tools::setup, audio::setup, hud::setup).chain(),
        )
        .add_systems(First, |mut v: ResMut<View>| v.pending.clear())
        .add_systems(PreUpdate, controls.after(bevy::input::InputSystems))
        .add_systems(FixedUpdate, step)
        .add_systems(
            Update,
            (
                style::switch,
                style::wear,
                camera,
                style::halo,
                style::lens,
                sync,
                dent::update,
                (rite::update, nest::floor, nest::update).chain(),
                (angel::animate, tools::trail).chain(),
                fx::spawn,
                fx::update,
                style::outline,
                audio::play,
                hud::update,
            )
                .chain(),
        );
    }
}

#[derive(Component)]
pub struct Cam;

fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skins: ResMut<Assets<Skin>>,
    mut plain: ResMut<Assets<Plain>>,
    mut skies: ResMut<Assets<Sky>>,
    mut images: ResMut<Assets<Image>>,
    view: Res<View>,
) {
    let glass = StandardMaterial {
        base_color: Color::srgba(0.62, 0.80, 0.76, 0.30),
        perceptual_roughness: 0.06,
        reflectance: 0.9,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    };
    let m = Mats(skins.add(skin::material(&mut images)), plain.add(veil(glass)));
    let cam = cmd
        .spawn((
            Cam,
            Camera3d::default(),
            Hdr,
            Msaa::Sample4,
            ShadowFilteringMethod::Gaussian,
            Projection::from(PerspectiveProjection { fov: 1.25, near: 0.05, ..default() }),
            Tonemapping::AcesFitted,
            Bloom { intensity: 0.12, ..Bloom::NATURAL },
            // colori e quantità li mette lo stile
            DistanceFog::default(),
            EnvironmentMapLight::default(),
            style::Finish::default(),
            Transform::from_xyz(0.0, 2.0, 11.0),
        ))
        .id();
    cmd.spawn((
        style::Lamp(0),
        DirectionalLight {
            shadow_maps_enabled: true,
            // le facce piatte si facevano ombra da sole
            shadow_depth_bias: 0.06,
            shadow_normal_bias: 2.6,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 9.0,
            maximum_distance: 45.0,
            ..default()
        }
        .build(),
    ));
    // controluce freddo senza ombre: stacca le sagome dallo sfondo
    cmd.spawn((style::Lamp(1), DirectionalLight::default()));
    angel::spawn(&mut cmd, 0, &mut meshes, &m);
    angel::spawn_view_gun(&mut cmd, cam, &mut meshes, &m);
    cmd.spawn((
        Mesh3d(meshes.add(Sphere::new(700.0).mesh().uv(48, 24).with_inverted_winding().unwrap())),
        MeshMaterial3d(skies.add(Sky { haze: Vec4::ZERO })),
        NotShadowCaster,
    ));
    rocks(&mut cmd, &mut meshes, &m, &view.sim.soil);
    cmd.insert_resource(m);
}

/// Sassi sparsi, solo scenografia: niente urti.
fn rocks(cmd: &mut Commands, meshes: &mut Assets<Mesh>, mats: &Mats, soil: &Soil) {
    let shapes: Vec<_> = (0..6u32)
        .map(|k| {
            let r = 0.10 + 0.05 * k as f32;
            let g = Grid::build(vec3(-r, -0.06, -r), vec3(r, r, r), 0.03, |p, _| {
                let bump = hash3((p / 0.12).floor().as_ivec3(), k) * 0.3;
                if (p / vec3(1.0, 0.75, 0.8)).length() < r * (1.0 - bump) { skin::ROCK } else { 0 }
            });
            mesh::build(&g, false).map(|m| meshes.add(m))
        })
        .collect();
    for i in 0..700 {
        let h = |s| hash3(IVec3::new(i, 7, 0), s);
        let at = soil.on(vec3(h(1) - 0.5, 0.0, h(2) - 0.5) * 180.0);
        // niente sassi appesi alle pareti delle buche
        if soil.slope(at).length() > 0.7 {
            continue;
        }
        // molti piccoli, pochi grandi
        let Some(m) = &shapes[(h(3) * h(3) * 6.0) as usize] else { continue };
        cmd.spawn((
            Mesh3d(m.clone()),
            MeshMaterial3d(mats.0.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(h(4) * 6.28)),
        ));
    }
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
        let step = if wheel.delta.y < -0.1 { 2 } else { 1 };
        let now = Arm::KIT.iter().position(|a| *a == look.arm).unwrap_or(0);
        look.arm = Arm::KIT[(now + step) % 3];
    }
    for (k, arm) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().zip(Arm::KIT) {
        if keys.just_pressed(k) {
            look.arm = arm;
        }
    }
    if keys.just_pressed(KeyCode::KeyH) {
        look.help = !look.help;
    }
    if keys.just_pressed(KeyCode::F1) {
        look.mode = Mode::Dummy;
        view.sim.pack.iter_mut().for_each(|f| f.mode = Mode::Dummy);
        view.sim.fleas.iter_mut().for_each(|f| f.mode = Mode::Dummy);
        view.sim.hoard.iter_mut().for_each(|h| h.mode = Mode::Dummy);
    }
    if keys.just_pressed(KeyCode::F2) {
        look.mode = Mode::Fight;
        view.sim.pack.iter_mut().for_each(|f| f.mode = Mode::Fight);
        view.sim.fleas.iter_mut().for_each(|f| f.mode = Mode::Fight);
        view.sim.hoard.iter_mut().for_each(|h| h.mode = Mode::Fight);
    }
    if keys.just_pressed(KeyCode::Digit4) {
        let p = &view.sim.players[0];
        let at = p.pos + Quat::from_rotation_y(look.yaw) * vec3(0.0, 0.0, -6.0);
        view.sim.spawn_flayed(vec3(at.x, 0.0, at.z), look.yaw + PI, Mode::Dummy);
        let at = at + Quat::from_rotation_y(look.yaw) * vec3(-1.9, 0.0, 1.6);
        view.sim.spawn_flea(vec3(at.x, 0.0, at.z), look.yaw + PI, Mode::Dummy);
    }
    if keys.just_pressed(KeyCode::Digit5) {
        view.sim.players[0].yaw = look.yaw;
        view.sim.spawn_pack(6, Mode::Fight);
    }
    if keys.just_pressed(KeyCode::Digit6) {
        view.sim.players[0].yaw = look.yaw;
        view.sim.spawn_swarm(8, Mode::Fight);
    }
    if keys.just_pressed(KeyCode::Digit7) {
        let p = view.sim.players[0].pos;
        let at = p + Quat::from_rotation_y(look.yaw) * vec3(0.0, 0.0, -9.0);
        view.sim.spawn_hoarder(vec3(at.x, 0.0, at.z), look.yaw + PI, Mode::Fight);
    }
    if keys.just_pressed(KeyCode::F5) {
        view.sim = Sim::range(look.mode, 1);
        (look.yaw, look.pitch) = (0.0, 0.0);
    }
    if keys.just_pressed(KeyCode::Digit8) {
        // da capo, davanti al prossimo nido e appena fuori dalla sua portata
        view.sim = Sim::range(look.mode, 1);
        let k = look.tour % NESTS.len();
        look.tour += 1;
        let (at, dir) = view.sim.doorstep(k);
        let p = &mut view.sim.players[0];
        (p.pos, p.yaw) = (at, dir.x.atan2(dir.z));
        p.prev = p.pos;
        (look.yaw, look.pitch) = (p.yaw, 0.0);
    }
    let ax = |a, b| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
    look.jump |= keys.just_pressed(KeyCode::Space);
    look.fire |= mouse.just_pressed(MouseButton::Left) && was;
    look.dash |= keys.just_pressed(KeyCode::ControlLeft);
    look.reload |= keys.just_pressed(KeyCode::KeyR);
    // col Raschiatoio il tasto destro non mira: carica la leva
    let right = mouse.pressed(MouseButton::Right);
    let blade = look.arm == Arm::Scraper;
    look.cmd = Input {
        mv: vec2(ax(KeyCode::KeyD, KeyCode::KeyA), ax(KeyCode::KeyW, KeyCode::KeyS)),
        sprint: keys.pressed(KeyCode::ShiftLeft),
        aim: right && !blade,
        heavy: right && blade,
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
        dash: look.dash || look.cmd.dash,
        reload: look.reload || look.cmd.reload,
        fire: look.fire || look.cmd.fire,
        arm: look.arm,
        ray_o: look.cam.translation,
        ray_d: Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch + look.recoil, 0.0) * Vec3::NEG_Z,
        ..look.cmd
    };
    (look.jump, look.fire, look.dash, look.reload) = (false, false, false, false);
    view.sim.step(&[inp]);
    let mut ev = std::mem::take(&mut view.sim.ev);
    view.pending.append(&mut ev);
}

fn camera(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    cam: Single<(&mut Transform, &mut Projection), With<Cam>>,
) {
    let mut cam = cam.into_inner();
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
    let big = view.sim.chunks.iter().map(|c| &c.body).filter(|b| b.grid.count > 400);
    for w in view.sim.props.iter().map(|p| &p.body).chain(big) {
        if let Some(h) = raycast_world(&w.grid, &w.pose, shoulder, back, dist + 0.25) {
            dist = dist.min((h.t - 0.25).max(0.2));
        }
    }
    if let Some(t) = view.sim.soil.raycast(shoulder, back, dist + 0.25) {
        dist = dist.min((t - 0.25).max(0.2));
    }
    let mut at = shoulder + back * dist;
    at.y = at.y.max(view.sim.soil.at(at) + 0.15);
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
        if let Some((t, fov)) = look.fixed {
            *cam.0 = t;
            q.fov = fov;
        }
    }
}

/// Oltre questi metri la nebbia ha già coperto tutto.
const SIGHT: f32 = 58.0;

/// Allinea le entità ai pezzi della simulazione e ricostruisce solo le mesh cambiate.
fn sync(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tr: Query<(&mut Transform, &mut Visibility), Without<Cam>>,
    look: Res<Look>,
) {
    let view = &mut *view;
    let eye = look.fixed.map_or(look.cam, |f| f.0).translation;
    let mut alive = Vec::new();
    let warm = std::mem::take(&mut view.warm);
    for b in view.sim.bodies().chain(&warm) {
        alive.push(b.id);
        let t = Transform::from_translation(b.prev.translation.lerp(b.pose.translation, view.alpha))
            .with_rotation(b.prev.rotation.slerp(b.pose.rotation, view.alpha));
        let s = view
            .shown
            .entry(b.id)
            .or_insert_with(|| Shown { root: cmd.spawn((t, Visibility::default())).id(), parts: default() });
        if let Ok((mut q, mut seen)) = tr.get_mut(s.root) {
            *q = t;
            // oltre la nebbia non si vede niente: inutile disegnarlo, e i nidi sono fatti di centinaia di pezzi
            let r = b.grid.dims.as_vec3().length() * b.grid.size * 0.5;
            let mid = t.transform_point(b.grid.origin + b.grid.dims.as_vec3() * b.grid.size * 0.5);
            let far = b.id < u32::MAX - 4096 && mid.distance(eye) > SIGHT + r;
            seen.set_if_neq(if far { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
    let time = view.sim.time;
    for f in mesh::refresh(view.sim.bodies().chain(&warm), &mut view.shapes, &mut view.known, time) {
        let s = view.shown.get_mut(&f.id).unwrap();
        let key = (f.block, f.glass);
        let mesh = match (f.mesh, f.twin) {
            (Some(m), twin) => {
                let m = meshes.add(m);
                if let Some(t) = twin {
                    view.twins.insert((t, f.block), m.clone());
                }
                Some(m)
            }
            (None, Some(t)) if f.copy => view.twins.get(&(t, f.block)).cloned(),
            _ => None,
        };
        match (mesh, s.parts.get(&key)) {
            (Some(m), Some(e)) => {
                cmd.entity(*e).insert(Mesh3d(m));
            }
            (Some(m), None) => {
                let at = Transform::from_translation(-view.shapes[&f.id].home());
                let mut e = cmd.spawn((Mesh3d(m), at, ChildOf(s.root)));
                if f.glass {
                    e.insert((MeshMaterial3d(mats.1.clone()), NotShadowCaster));
                } else {
                    e.insert(MeshMaterial3d(mats.0.clone()));
                }
                s.parts.insert(key, e.id());
            }
            (None, _) => {
                if let Some(e) = s.parts.remove(&key) {
                    cmd.entity(e).despawn();
                }
            }
        }
    }
    alive.sort_unstable();
    view.shapes.retain(|id, _| alive.binary_search(id).is_ok());
    view.shown.retain(|id, s| {
        let keep = alive.binary_search(id).is_ok();
        if !keep {
            cmd.entity(s.root).despawn();
        }
        keep
    });
}
