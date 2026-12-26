//! Grafica, comandi e telecamera. Legge la simulazione, non decide niente.
mod angel;
mod bench;
mod burst;
mod chart;
mod day;
mod dent;
mod flow;
mod forge;
mod fx;
mod hud;
mod icons;
mod lighten;
mod load;
mod mesh;
mod miracle;
mod motion;
mod nest;
mod crowd;
mod opts;
mod pace;
mod plow;
pub mod prova;
mod rite;
mod scene;
mod sheet;
mod skin;
mod sound;
mod style;
mod suit;
mod supply;
mod thin;
mod tools;
mod ui;

use crate::sim::Mode;
use crate::sim::depot;
use crate::sim::swarm::samples;
use crate::sim::voxel::raycast_world;
use crate::sim::{Arm, Body, DT, Ev, Input, NESTS, Snd, World as Sim};
use bevy::asset::embedded_asset;
use bevy::camera::Hdr;
use bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, ShadowFilteringMethod};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool};
use flow::{Flow, Stage};
use opts::{Do, Opts};
use rapier3d::prelude::Pose;
use skin::{Plain, Skin, Sky, veil};
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use thin::Coat;

/// La simulazione più ciò che serve a mostrarla.
#[derive(Resource)]
pub struct View {
    pub sim: Sim,
    /// Eventi dei passi fatti in questo fotogramma.
    pub pending: Vec<Ev>,
    /// Frazione tra l'ultimo passo e il prossimo.
    pub alpha: f32,
    /// Cambia a ogni mondo nuovo: chi disegna sa che deve ripartire da capo.
    pub epoch: u32,
    shown: HashMap<u32, Shown>,
    shapes: HashMap<u32, mesh::Shape>,
    /// Superfici dei pezzi intatti, per stampo e blocco.
    twins: HashMap<(usize, usize), Coat>,
    known: HashSet<usize>,
    /// Pezzi grandi mostrati un istante sotto terra all'avvio, perché poi non rallentino il gioco comparendo.
    warm: Vec<Body>,
    /// Superfici, terreno e sporco già pronti, se il mondo è stato costruito in sottofondo.
    fresh: Vec<mesh::Fresh>,
    ground: Option<Vec<Mesh>>,
    dirt: Option<Vec<Option<Mesh>>>,
}
/// Nemici e gole pronti in anticipo: la prima volta costa cara.
fn warm() -> Vec<Body> {
    let throats = crate::sim::throat::samples().into_iter().zip(60..);
    let far = Pose::from_translation(Vec3::Y * -20.0);
    samples().into_iter().chain(throats.map(|(g, k)| Body::new(u32::MAX - k, g, far))).collect()
}
struct Part {
    seen: Entity,
    /// Chi fa ombra al posto suo: la stessa superficie, più leggera.
    shade: Option<Entity>,
    coat: Coat,
}
struct Shown {
    root: Entity,
    /// Superfici per blocco e tipo: opaca o vetro.
    parts: HashMap<(usize, bool), Part>,
    /// Quale versione si vede: da lontano una più leggera.
    level: usize,
    /// È una statua di sale?
    salt: bool,
    /// Cubetti grandi, da muri e arredi?
    rough: bool,
}

/// Un materiale solo per tutto: quale sostanza è lo dicono i vertici. Il secondo è il vetro, il terzo serve a chi è
/// diventato di sale: la stessa superficie, tutta bianca.
#[derive(Resource)]
pub struct Mats(pub Handle<Skin>, pub Handle<Plain>, pub Handle<Skin>);

/// Sguardo e comandi del giocatore locale.
#[derive(Resource)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
    /// 0 = terza persona, 1 = prima persona.
    pub aim_t: f32,
    pub arm: Arm,
    pub help: bool,
    /// La mappa è aperta, e lo è stata almeno una volta.
    pub map: bool,
    pub toured: bool,
    /// Nemici fermi o all'attacco: vale anche dopo aver ricominciato.
    pub mode: Mode,
    pub grabbed: bool,
    /// Prossimo nido davanti a cui ricominciare col tasto 8.
    pub tour: usize,
    pub cam: Transform,
    /// Bocca dell'arma disegnata, da cui partono scie e vampe.
    pub muzzle: Option<Vec3>,
    /// Quanto il corpo incassa: chi guarda scende un poco con lui.
    pub sink: f32,
    /// Inquadratura imposta dalle prove automatiche.
    fixed: Option<(Transform, f32)>,
    /// Dove sta mirando il tiratore della scena `orda`.
    orda: Option<Vec3>,
    recoil: f32,
    trauma: f32,
    /// Quanto resta del fermo immagine, e da quanto non ce n'è uno.
    frozen: f32,
    rested: f32,
    jump: bool,
    dash: bool,
    reload: bool,
    /// Clic arrivati tra un passo e l'altro.
    fire: bool,
    right: bool,
    /// Q appena premuto.
    halo: bool,
    hand: bool,
    /// Chiama la stazione di rifornimento.
    call: bool,
    /// Cartuccia premuta, 1-4, finché un passo non la legge.
    digit: u8,
    /// Il clic o il tasto appena usati in un menu non valgono nel gioco finché non si lasciano.
    hush: bool,
    cmd: Input,
    fov_kick: f32,
}
impl Look {
    /// Da dove si guarda davvero: anche quando l'inquadratura la decide una prova automatica.
    pub fn view(&self) -> Transform {
        self.fixed.map_or(self.cam, |f| f.0)
    }
    pub fn kick(&mut self, up: f32, shake: f32) {
        self.recoil += up;
        self.fov_kick += up;
        self.trauma = (self.trauma + shake * 0.5).min(1.0);
    }
    /// Ferma il mondo per un attimo. In uno sciame i colpi sono tanti: tra un fermo e l'altro deve passare del tempo,
    /// o il gioco sembra andare a scatti.
    pub fn freeze(&mut self, secs: f32) {
        if self.rested > 0.22 {
            (self.frozen, self.rested) = (secs, 0.0);
        } else {
            self.frozen = self.frozen.max(if self.frozen > 0.0 { secs } else { 0.0 });
        }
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
        embedded_asset!(app, "burst.wesl");
        sound::plugin(app);
        embedded_asset!(app, "panel.wesl");
        app.add_plugins((
            MaterialPlugin::<Skin>::default(),
            MaterialPlugin::<Sky>::default(),
            MaterialPlugin::<Plain>::default(),
            MaterialPlugin::<skin::Beam>::default(),
            MaterialPlugin::<skin::Ink>::default(),
            MaterialPlugin::<burst::Sheet>::default(),
            bevy::ui_render::prelude::UiMaterialPlugin::<ui::Panel>::default(),
            FullscreenMaterialPlugin::<style::Finish>::default(),
        ))
        .init_resource::<ui::Kit>()
        .init_resource::<hud::Tags>()
        .init_resource::<hud::Chart>()
        .insert_resource(prova::style())
        .insert_resource(prova::pen())
        .insert_resource(Time::<Fixed>::from_hz(1.0 / DT as f64))
        // dopo uno scatto recupera pochi passi: recuperarli tutti insieme ne provocava un altro
        .insert_resource(Time::<Virtual>::from_max_delta(std::time::Duration::from_millis(80)))
        // ombre abbastanza fini per la risoluzione piena
        .insert_resource(DirectionalLightShadowMap { size: 4096 })
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(View {
            sim: if prova::old() { Sim::range(Mode::Dummy, 1) } else { Sim::depot(1) },
            pending: vec![],
            alpha: 0.0,
            epoch: 0,
            shown: default(),
            shapes: default(),
            twins: default(),
            known: default(),
            warm: if prova::old() { warm() } else { vec![] },
            fresh: vec![],
            ground: None,
            dirt: None,
        })
        .insert_resource(Flow::new(prova::running(), prova::old()))
        .insert_resource(if prova::running() { Opts::default() } else { Opts::load() })
        .insert_resource(Look {
            yaw: 0.0,
            pitch: 0.0,
            aim_t: 0.0,
            arm: Arm::Boiler,
            help: true,
            map: false,
            toured: false,
            mode: Mode::Dummy,
            grabbed: false,
            tour: 0,
            cam: Transform::from_xyz(0.7, 1.9, 11.0),
            muzzle: None,
            sink: 0.0,
            fixed: None,
            orda: None,
            recoil: 0.0,
            trauma: 0.0,
            frozen: 0.0,
            rested: 1.0,
            jump: false,
            dash: false,
            reload: false,
            fire: false,
            right: false,
            halo: false,
            hand: false,
            call: false,
            digit: 0,
            hush: false,
            cmd: Input::default(),
            fov_kick: 0.0,
        })
        .add_systems(
            Startup,
            (
                setup,
                day::setup,
                style::setup,
                fx::setup,
                burst::setup,
                rite::setup,
                nest::setup,
                supply::setup,
                plow::setup,
                miracle::setup,
                sound::setup,
                sheet::setup,
            )
                .chain(),
        )
        .add_systems(First, |mut v: ResMut<View>| v.pending.clear())
        .add_plugins((pace::plugin, day::plugin))
        .add_systems(PreUpdate, (flow::run, controls).chain().after(bevy::input::InputSystems))
        .add_systems(FixedUpdate, step)
        .add_systems(
            Update,
            (
                (opts::apply, style::switch, day::run, style::wear, scene::dress, scene::mini).chain(),
                plunge,
                camera,
                (style::show, style::halo, day::shelter, style::lens, scene::hoops, scene::ride).chain(),
                sync,
                dent::update,
                (rite::update, nest::floor, nest::update, supply::update, plow::update).chain(),
                (angel::animate, tools::trail).chain(),
                (fx::sweep, fx::freeze, fx::spawn, fx::update, miracle::update, miracle::notches, burst::weave).chain(),
                style::outline,
                sound::play,
                (hud::fit, hud::setup, hud::charted, hud::update, sheet::draw).chain(),
            )
                .chain(),
        );
    }
}

/// Il nome di questa versione, nel titolo della finestra e nei registri.
pub const NAMED: &str = "Purgers - prova 32";

#[derive(Component)]
pub struct Cam;

/// Le facce piatte si facevano ombra da sole.
const BIAS: f32 = 0.06;

fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skins: ResMut<Assets<Skin>>,
    mut plain: ResMut<Assets<Plain>>,
    mut skies: ResMut<Assets<Sky>>,
    mut images: ResMut<Assets<Image>>,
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
    let skin = skin::material(&mut images);
    let m = Mats(skins.add(skin.clone()), plain.add(veil(glass)), skins.add(skin));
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
        shady(),
        DirectionalLight {
            shadow_maps_enabled: true,
            shadow_depth_bias: BIAS,
            shadow_normal_bias: 2.6,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 10.0,
            maximum_distance: 90.0,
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
        MeshMaterial3d(skies.add(Sky::default())),
        NotShadowCaster,
    ));
    cmd.insert_resource(m);
}

#[allow(clippy::too_many_arguments)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
    flow: Res<Flow>,
    opts: Res<Opts>,
    mut look: ResMut<Look>,
    mut view: ResMut<View>,
    script: Option<Res<prova::Script>>,
) {
    if script.is_some() || !flow.live() {
        return; // comandi scritti dalla prova automatica, o presi dal menu
    }
    look.hush &=
        mouse.pressed(MouseButton::Left) || keys.any_pressed([KeyCode::Space, KeyCode::Enter, opts.key(Do::Jump)]);
    let sens = 0.0021 * opts.mouse(look.aim_t) * (1.0 - 0.45 * look.aim_t);
    look.yaw -= motion.delta.x * sens.x;
    look.pitch = (look.pitch - motion.delta.y * sens.y).clamp(-1.45, 1.45);
    if keys.just_pressed(opts.key(Do::Map)) && flow.stage == Stage::Shift {
        look.map = !look.map;
        look.toured = true;
    }
    look.map &= flow.stage == Stage::Shift;
    // nel deposito non si spara
    let armed = flow.stage != Stage::Depot;
    look.halo |= keys.just_pressed(opts.key(Do::Halo)) && armed;
    let ring = view.sim.players[0].halo.busy();
    // vicino a un pezzo da montare i numeri scelgono la cartuccia
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4];
    let round = armed && view.sim.near_find(0).is_some();
    if round && let Some(k) = digits.iter().position(|k| keys.just_pressed(*k)) {
        look.digit = k as u8 + 1;
    }
    if wheel.delta.y.abs() > 0.1 {
        let step = if wheel.delta.y < -0.1 { 2 } else { 1 };
        let now = Arm::KIT.iter().position(|a| *a == look.arm).unwrap_or(0);
        look.arm = Arm::KIT[(now + step) % 3];
    }
    for (k, arm) in digits.into_iter().zip(Arm::KIT) {
        if !round && keys.just_pressed(k) {
            look.arm = arm;
        }
    }
    if keys.just_pressed(KeyCode::KeyH) && flow.stage == Stage::Range {
        look.help = !look.help;
    }
    if flow.stage == Stage::Range {
        drill(&keys, round, &mut look, &mut view);
    }
    let ax = |a, b| keys.pressed(opts.key(a)) as i32 as f32 - keys.pressed(opts.key(b)) as i32 as f32;
    look.jump |= keys.just_pressed(opts.key(Do::Jump)) && !look.hush;
    look.fire |= mouse.just_pressed(MouseButton::Left) && !look.hush && armed;
    look.right |= mouse.just_pressed(MouseButton::Right) && armed;
    look.hand |= keys.just_pressed(opts.key(Do::Use));
    look.call |= keys.just_pressed(opts.key(Do::Supply));
    look.dash |= keys.just_pressed(opts.key(Do::Wing));
    look.reload |= keys.just_pressed(opts.key(Do::Reload));
    // col Raschiatoio il tasto destro non mira: carica la leva
    let held = mouse.pressed(MouseButton::Right) && armed;
    // mentre l'aureola si stringe il destro lancia, e non deve portare in prima persona
    let right = held && !ring;
    let blade = look.arm == Arm::Scraper;
    look.cmd = Input {
        mv: vec2(ax(Do::Right, Do::Left), ax(Do::Ahead, Do::Back)),
        sprint: keys.pressed(opts.key(Do::Run)),
        aim: right && !blade,
        heavy: right && blade,
        fire: mouse.pressed(MouseButton::Left) && !look.hush && armed,
        right: held,
        ..default()
    };
}

/// I tasti del campo prova: far comparire nemici, fermarli, ricominciare.
fn drill(keys: &ButtonInput<KeyCode>, round: bool, look: &mut Look, view: &mut View) {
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
    if keys.just_pressed(KeyCode::Digit4) && !round {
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
        view.enter(Sim::range(look.mode, 1));
        (look.yaw, look.pitch) = (0.0, 0.0);
    }
    if keys.just_pressed(KeyCode::Digit8) {
        // da capo, davanti al prossimo nido e appena fuori dalla sua portata
        view.enter(Sim::range(look.mode, 1));
        let k = look.tour % NESTS.len();
        look.tour += 1;
        let (at, dir) = view.sim.doorstep(k);
        let p = &mut view.sim.players[0];
        (p.pos, p.yaw) = (at, dir.x.atan2(dir.z));
        p.prev = p.pos;
        (look.yaw, look.pitch) = (p.yaw, 0.0);
    }
}

fn step(flow: Res<Flow>, mut view: ResMut<View>, mut look: ResMut<Look>, mut pace: ResMut<pace::Pace>) {
    if flow.halted() || flow.stage == Stage::Drop || pace.stop.0 {
        return;
    }
    let inp = Input {
        yaw: look.yaw,
        pitch: look.pitch + look.recoil,
        jump: look.jump || look.cmd.jump,
        dash: look.dash || look.cmd.dash,
        reload: look.reload || look.cmd.reload,
        fire: look.fire || look.cmd.fire,
        right: look.right || look.cmd.right,
        halo: look.halo || look.cmd.halo,
        hand: look.hand && flow.stage == Stage::Shift || look.cmd.hand,
        call: look.call || look.cmd.call,
        arm: look.arm,
        digit: look.digit.max(look.cmd.digit),
        ray_o: look.cam.translation,
        ray_d: Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch + look.recoil, 0.0) * Vec3::NEG_Z,
        ..look.cmd
    };
    (look.jump, look.fire, look.dash, look.reload, look.digit) = (false, false, false, false, 0);
    (look.right, look.halo, look.call) = (false, false, false);
    // nel deposito la mano la usa il giro del gioco
    look.hand &= flow.stage == Stage::Depot;
    let t = std::time::Instant::now();
    view.sim.step(&[inp]);
    pace.sim.add(t);
    let mut ev = std::mem::take(&mut view.sim.ev);
    view.pending.append(&mut ev);
}

/// La caduta dentro la botola: qui il mondo è fermo e si muove solo chi cade, finché la zona non è pronta.
fn plunge(time: Res<Time>, flow: Res<Flow>, mut view: ResMut<View>, mut wind: Local<f32>) {
    if flow.stage != Stage::Drop || flow.range {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let view = &mut *view;
    let p = &mut view.sim.players[0];
    p.vel.y = (p.vel.y - 26.0 * dt).max(-34.0);
    p.pos = (p.pos + p.vel.with_x(0.0).with_z(0.0) * dt).lerp(depot::HATCH.with_y(p.pos.y), 1.0 - (-4.0 * dt).exp());
    (p.prev, p.air, p.grounded) = (p.pos, 1.0, false);
    *wind -= dt;
    if *wind < 0.0 {
        *wind = 0.28;
        view.pending.push(Ev::Sound(Snd::Whoosh, p.pos, 0.9));
    }
}

fn camera(
    time: Res<Time>,
    flow: Res<Flow>,
    opts: Res<Opts>,
    fixed: Res<Time<Fixed>>,
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    cam: Single<(&mut Transform, &mut Projection), With<Cam>>,
) {
    let mut cam = cam.into_inner();
    let dt = time.delta_secs();
    if !flow.halted() {
        view.alpha = fixed.overstep_fraction();
    }
    let want = look.cmd.aim as i32 as f32;
    let speed = dt / 0.22;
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
    let drop = flow.stage == Stage::Drop;
    if !drop {
        at.y = at.y.max(view.sim.soil.at(at) + 0.15);
    }
    // lo sguardo vero, senza scossoni: da qui parte il raggio di mira
    look.cam = Transform::from_translation(at).with_rotation(rot);
    // le inquadrature che non decide chi gioca, e il passaggio da una all'altra
    let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
    let mix = |a: Transform, b: Transform, k: f32| {
        Transform::from_translation(a.translation.lerp(b.translation, k)).with_rotation(a.rotation.slerp(b.rotation, k))
    };
    let menu = scene::vista(time.elapsed_secs());
    if flow.stage == Stage::Menu {
        look.cam = menu;
    } else if flow.stage == Stage::Depot && flow.glide {
        look.cam = mix(menu, look.cam, ease(flow.t / 1.1));
    } else if drop && !flow.range {
        // dall'alto, girando piano: sotto si vedono scorrere gli anelli
        let turn = Quat::from_rotation_y(look.yaw + flow.t * 0.35);
        let up = eye + turn * vec3(0.0, 3.6, 1.7);
        let down = Transform::from_translation(up).looking_at(eye - Vec3::Y * 1.2, turn * Vec3::NEG_Z);
        look.cam = mix(look.cam, down, ease(flow.t / 0.7));
    }
    let rot = look.cam.rotation;
    let s = look.trauma * look.trauma * opts.shake();
    let c = time.elapsed_secs() * 31.0;
    let shake = Quat::from_euler(
        EulerRot::YXZ,
        (c.sin() + (c * 1.7).sin()) * 0.013 * s,
        ((c * 1.3).cos() + (c * 2.1).sin()) * 0.013 * s,
        (c * 0.9).sin() * 0.022 * s,
    );
    *cam.0 = look.cam.with_rotation(rot * shake);
    // chi guarda incassa col corpo, ma il raggio di mira resta fermo
    cam.0.translation.y -= look.sink * 0.45 * opts.shake();
    if let Projection::Perspective(q) = cam.1.as_mut() {
        let calm = matches!(flow.stage, Stage::Menu);
        q.fov = if calm { 0.98 } else { opts.fov() * (1.0 - 0.28 * t) + look.fov_kick * 0.6 * opts.shake() };
        if let Some((t, fov)) = look.fixed {
            *cam.0 = t;
            q.fov = fov;
        }
    }
}

/// Oltre questi metri la nebbia ha già coperto tutto.
const SIGHT: f32 = 170.0;
/// Ciò che si disegna solo entro questi metri.
pub fn within(far: f32) -> VisibilityRange {
    between(0.0, far)
}
pub fn between(near: f32, far: f32) -> VisibilityRange {
    VisibilityRange { start_margin: near..near, end_margin: far..far, use_aabb: true }
}

/// Le ombre di muri, ossa e arredi le fa una copia leggera che si vede solo dai lumi: il sole ridisegna la scena tre volte,
/// e in un'ombra il dettaglio pieno non si distingue.
const SHADE: usize = 1;
pub fn shady() -> RenderLayers {
    RenderLayers::from_layers(&[0, SHADE])
}
fn dim(level: usize) -> usize {
    if level < 2 { 1 } else { (level + 1).min(4) }
}

/// Allinea le entità ai pezzi della simulazione e ricostruisce solo le mesh cambiate.
fn sync(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tr: Query<(&mut Transform, &mut Visibility), Without<Cam>>,
    look: Res<Look>,
    mut pace: ResMut<pace::Pace>,
) {
    if pace.stop.1 {
        return;
    }
    let begun = std::time::Instant::now();
    let view = &mut *view;
    let eye = look.eye();
    // chi mira ingrandisce: da vicino così non si vede il cambio
    let zoom = 1.0 - 0.28 * look.aim_t;
    let mut alive = Vec::new();
    let warm = std::mem::take(&mut view.warm);
    for b in view.sim.bodies().chain(&warm) {
        alive.push(b.id);
        let mut t = Transform::from_translation(b.prev.translation.lerp(b.pose.translation, view.alpha))
            .with_rotation(b.prev.rotation.slerp(b.pose.rotation, view.alpha));
        // un gigante si muove nella sua misura: qui torna grande
        let big = b.lens.map_or(1.0, |l| l.0);
        if let Some((k, base)) = b.lens {
            t = t.with_translation(t.translation * k + base).with_scale(Vec3::splat(k));
        }
        let s = view.shown.entry(b.id).or_insert_with(|| Shown {
            root: cmd.spawn((t, Visibility::default())).id(),
            parts: default(),
            level: 0,
            salt: false,
            rough: !thin::fine(b.grid.size),
        });
        if s.salt != b.salt {
            s.salt = b.salt;
            let skin = if b.salt { &mats.2 } else { &mats.0 };
            for (_, p) in s.parts.iter().filter(|p| !p.0.1) {
                cmd.entity(p.seen).insert(MeshMaterial3d(skin.clone()));
            }
        }
        if let Ok((mut q, mut seen)) = tr.get_mut(s.root) {
            *q = t;
            // oltre la nebbia non si vede niente: inutile disegnarlo, e i nidi sono fatti di centinaia di pezzi
            let r = b.grid.dims.as_vec3().length() * b.grid.size * 0.5 * big;
            let mid = t.transform_point(b.grid.origin + b.grid.dims.as_vec3() * b.grid.size * 0.5);
            let far = b.id < u32::MAX - 4096 && mid.distance(eye) > SIGHT.min(35.0 + r * 90.0) + r;
            seen.set_if_neq(if far { Visibility::Hidden } else { Visibility::Inherited });
            let level = thin::level(s.level, (mid.distance(eye) - r * 0.6).max(0.0) * zoom / big, b.grid.size);
            if level != s.level {
                for p in s.parts.values() {
                    let mut swap = |e: Entity, from: usize, to: usize| {
                        if p.coat.at(to) != p.coat.at(from) {
                            cmd.entity(e).insert(Mesh3d(p.coat.at(to)));
                        }
                    };
                    swap(p.seen, s.level, level);
                    if let Some(e) = p.shade {
                        swap(e, dim(s.level), dim(level));
                    }
                }
                s.level = level;
            }
        }
    }
    let time = view.sim.time;
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    // prima ciò che è stato preparato in sottofondo
    let mut fresh = std::mem::take(&mut view.fresh);
    fresh.extend(mesh::refresh(view.sim.bodies().chain(&warm), &mut view.shapes, &mut view.known, time, pool));
    pace.redone += fresh.iter().filter(|f| f.mesh.is_some()).count() as u32;
    for f in fresh {
        let key = (f.block, f.glass);
        let mesh = match (f.mesh, f.twin) {
            (Some(m), twin) => {
                let [a, b, c, e] = f.less;
                let m = Coat([Some(m), a, b, c, e].map(|m| m.map(|m| meshes.add(m))));
                if let Some(t) = twin {
                    view.twins.insert((t, f.block), m.clone());
                }
                Some(m)
            }
            (None, Some(t)) if f.copy => view.twins.get(&(t, f.block)).cloned(),
            _ => None,
        };
        // può essere già sparito, se il mondo ha fatto un passo prima di essere mostrato
        let Some(s) = view.shown.get_mut(&f.id) else { continue };
        match (mesh, s.parts.get(&key)) {
            (Some(m), Some(p)) => {
                let (seen, shade) = (p.seen, p.shade);
                cmd.entity(seen).insert(Mesh3d(m.at(s.level)));
                if let Some(e) = shade {
                    cmd.entity(e).insert(Mesh3d(m.at(dim(s.level))));
                }
                s.parts.insert(key, Part { seen, shade, coat: m });
            }
            (Some(m), None) => {
                let at = Transform::from_translation(-view.shapes[&f.id].home());
                let seen = cmd.spawn((Mesh3d(m.at(s.level)), at, ChildOf(s.root))).id();
                let mut shade = None;
                if f.glass {
                    cmd.entity(seen).insert((MeshMaterial3d(mats.1.clone()), NotShadowCaster));
                } else {
                    let skin = if s.salt { &mats.2 } else { &mats.0 };
                    cmd.entity(seen).insert(MeshMaterial3d(skin.clone()));
                    if s.rough {
                        cmd.entity(seen).insert(NotShadowCaster);
                        let skin = MeshMaterial3d(mats.0.clone());
                        let only = RenderLayers::layer(SHADE);
                        let mesh = Mesh3d(m.at(dim(s.level)));
                        shade = Some(cmd.spawn((mesh, skin, style::Bare, only, ChildOf(seen))).id());
                    }
                }
                s.parts.insert(key, Part { seen, shade, coat: m });
            }
            (None, _) => {
                if let Some(p) = s.parts.remove(&key) {
                    cmd.entity(p.seen).despawn();
                }
            }
        }
    }
    pace.bodies = alive.len();
    alive.sort_unstable();
    view.shapes.retain(|id, _| alive.binary_search(id).is_ok());
    view.shown.retain(|id, s| {
        let keep = alive.binary_search(id).is_ok();
        if !keep {
            cmd.entity(s.root).despawn();
        }
        keep
    });
    pace.skin.add(begun);
}
