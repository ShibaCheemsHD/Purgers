//! Grafica, comandi e telecamera. Legge la simulazione, non decide niente.
mod afar;
mod angel;
mod bench;
mod board;
mod burst;
mod chart;
mod crowd;
mod dawn;
mod day;
mod dress;
mod dent;
mod fauna;
mod flock;
mod flow;
mod front;
mod fly;
mod foot;
mod forge;
mod furnish;
mod fx;
mod arsenal;
mod brandish;
mod gunsmith;
mod harness;
mod hud;
mod hulk;
mod human;
mod icons;
mod last;
mod lighten;
mod load;
mod mesh;
mod gloom;
pub mod ground;
mod wall;
mod hand;
mod great;
mod miracle;
mod motion;
mod meadow;
mod volume;
mod wake;
mod land;
mod nest;
mod nursery;
mod omen;
mod opts;
mod otre;
mod mitt;
#[cfg(test)]
mod banco;
mod charm;
mod own;
mod pace;
mod plow;
mod plunge;
mod prayer;
mod tide;
pub mod prova;
mod ranges;
mod real;
mod plat;
mod realm;
mod rig;
mod fine;
mod house;
mod works;
mod golem;
mod relic;
mod relic_bank;
mod rite;
mod scene;
mod sheet;
mod skin;
mod sound;
mod smith;
mod style;
mod suit;
mod supply;
mod studio;
mod thin;
mod tier;
mod tools;
mod trees;
mod tumble;
mod ui;
mod weigh;

use crate::sim::Mode;
use crate::sim::depot;
use crate::sim::matter::Break;
use crate::sim::miracle::{Leap, WIND};
use crate::sim::swarm::samples;
use crate::sim::{Arm, Body, DT, Ev, Input, NESTS, Snd, World as Sim};
use bevy::asset::embedded_asset;
use bevy::camera::Hdr;
use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, ShadowFilteringMethod};
use bevy::mesh::MeshTag;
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
    /// Gli stampi che valgono in ogni zona: tenerne uno tiene vivo l'indirizzo che lo riconosce, e le sue superfici in `twins`.
    pins: HashMap<usize, crate::sim::voxel::Grid>,
    /// Gli edifici vicini, con le loro versioni più fini.
    fine: HashMap<usize, fine::Fine>,
    /// Blocchi nascosti perché chi vola ci sta passando attraverso con gli occhi.
    veiled: Vec<(u32, (usize, bool))>,
    /// L'appello di chi c'era nell'ultimo fotogramma, quando nessuno aspettava: se torna uguale non c'è niente da togliere.
    roll: Option<(usize, u64)>,
    known: HashSet<usize>,
    /// Pezzi grandi mostrati un istante sotto terra all'avvio, perché poi non rallentino il gioco comparendo.
    warm: Vec<Body>,
    /// I nemici non si disegnano: serve alla scena `pesi`.
    hidden: bool,
    /// Superfici, terreno e sporco già pronti, se il mondo è stato costruito in sottofondo.
    fresh: Vec<mesh::Fresh>,
    ground: Option<Vec<Option<Mesh>>>,
    /// Il paesaggio lontano, già fuso.
    afar: afar::Afar,
    dirt: Option<Vec<Option<Mesh>>>,
    /// Erba, piedi e terreno fine attorno all'arrivo.
    first: load::First,
}
/// Nemici e gole pronti in anticipo: la prima volta costa cara.
fn warm() -> Vec<Body> {
    let throats = crate::sim::throat::samples().into_iter().zip(60..);
    let far = Pose::from_translation(Vec3::Y * -20.0);
    let hand = crate::sim::hand::grids().iter().cloned().zip(300..);
    let soldier = crate::sim::lazarus::grids().iter().cloned().zip(320..);
    // anche Stella, Organo e Carro: fatti al primo lancio fermerebbero il gioco
    use crate::sim::{chariot, organ, star};
    let great = [star::grid(), organ::rocket()].into_iter().chain(organ::racks()).chain(chariot::grids()).chain(crate::sim::plus::grids()).chain(crate::sim::avalanche::grids()).cloned().zip(340..);
    samples().into_iter().chain(throats.chain(hand).chain(soldier).chain(great).map(|(g, k)| Body::new(u32::MAX - k, g, far))).collect()
}
impl View {
    /// Gli oggetti che disegnano il pezzo `id`.
    pub fn surfaces(&self, id: u32) -> impl Iterator<Item = Entity> + '_ {
        self.shown.get(&id).into_iter().flat_map(|s| s.parts.values().map(|p| p.e))
    }
}

struct Shown {
    root: Entity,
    /// Superfici per blocco e tipo: opaca o vetro.
    parts: HashMap<(usize, bool), Part>,
    /// Dove guardava la telecamera quando ho scelto le versioni, e dov'era il pezzo.
    judged: (Vec3, Vec3, f32),
    /// Dove stava ferma una struttura l'ultima volta che ci si è pensato: se è ancora lì non c'è niente da rifare.
    rest: Option<Pose>,
    /// Com'era quando la sua superficie era tutta finita.
    calm: Option<(u32, u32)>,
    /// È una statua di sale?
    salt: bool,
    /// È una struttura, o un suo pezzo? Vedi `Grid::lair`.
    lair: bool,
    /// Ci si può guardare dentro: vedi `dress::open`.
    open: bool,
    /// È un nemico in piedi.
    foe: bool,
    /// È una Macina o un Aquilone: vedi `style::TITAN`.
    titan: bool,
    /// È un Mantice: vedi `style::HUGE`.
    huge: bool,
}

struct Part {
    e: Entity,
    /// Chi fa ombra al suo posto: una versione più semplice, che la telecamera non vede.
    shade: Option<Entity>,
    coat: Coat,
    /// È abbastanza vicino da avere il tratto?
    inked: bool,
    /// Quale versione si vede: da lontano una più leggera.
    level: usize,
    /// Il centro del pezzo quando è stata messa al suo posto.
    home: Vec3,
}
impl Part {
    /// La forma che fa ombra. Quella dei pezzi lontani non si distingue più.
    fn dark(&self, small: bool) -> Option<Handle<Mesh>> {
        (self.level < if small { 4 } else { thin::LESS }).then(|| self.coat.at((self.level + if small { 1 } else { 2 }).min(thin::LESS)))
    }
    /// Mette alle entità la versione scelta.
    fn wear(&mut self, cmd: &mut Commands, small: bool, glass: bool, root: Entity, dark: &Handle<StandardMaterial>) {
        cmd.entity(self.e).insert((Mesh3d(self.coat.at(self.level)), style::Stroke(self.inked)));
        // chi non fa ombra non ha nemmeno l'oggetto che la farebbe
        match (self.dark(small).filter(|_| !glass), self.shade) {
            (Some(m), Some(e)) => _ = cmd.entity(e).insert(Mesh3d(m)),
            (Some(m), None) => {
                let look = (Mesh3d(m), MeshMaterial3d(dark.clone()), RenderLayers::layer(SHADES));
                self.shade = Some(cmd.spawn((Transform::from_translation(-self.home), look, ChildOf(root))).id());
            }
            (None, Some(e)) => {
                cmd.entity(e).despawn();
                self.shade = None;
            }
            (None, None) => {}
        }
    }
}
/// Le ombre del sole e dei fari le fanno forme semplici su questo piano, che le telecamere non guardano.
const SHADES: usize = 1;
/// Una luce che vede sia il mondo sia le forme delle ombre.
pub fn lit() -> RenderLayers {
    RenderLayers::from_layers(&[0, SHADES])
}

/// Un materiale solo per tutto: quale sostanza è lo dicono i vertici. Il secondo è il vetro, il terzo serve a chi è
/// diventato di sale: la stessa superficie, tutta bianca. Il quinto è la carne dei nidi: viola, così i nemici staccano. Il sesto è
/// per il paesaggio lontano: tinte piatte. Il settimo è la pelle a due lati di ciò che è rotto (`skin::both_sides`).
/// L'ottavo è la creatura enorme.
#[derive(Resource)]
pub struct Mats(pub Handle<Skin>, pub Handle<Plain>, pub Handle<Skin>, Handle<StandardMaterial>, pub Handle<Skin>, pub Handle<Skin>, pub Handle<Skin>, pub Handle<Skin>);

/// Sguardo e comandi del giocatore locale.
#[derive(Resource)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
    /// 0 = terza persona, 1 = prima persona.
    pub aim_t: f32,
    /// Quanto si guarda dai propri occhi senza mirare: la vista di sempre. In volo, sul Carro e a terra si esce.
    pub own: f32,
    /// Per quanto si resta ancora fuori dal corpo, dopo un miracolo che si guarda da lì.
    out: f32,
    /// In questo fotogramma si guarda da lì, e del corpo si vedono solo le gambe.
    pub first: bool,
    /// Come lo sguardo segue i passi e i colpi (`own.rs`), e il campo visivo di adesso, in verticale.
    pub sway: Vec3,
    pub tilt: Vec3,
    pub lens: f32,
    /// Nel mondo: i due palmi, destro e sinistro, con quanto sono accesi; i capi del filo del Raschiatoio.
    pub palms: [(Vec3, f32); 2],
    /// Nel mondo: dove sta l'aureola sulla testa.
    pub crown: Vec3,
    /// Il miracolo che si ha fra le mani.
    pub charm: Option<charm::Held>,
    pub edge: Option<[Vec3; 2]>,
    /// A che punto è la garza che ci si sta avvolgendo, 0..1.
    pub mend: Option<f32>,
    /// Il tasto delle garze, premuto da poco.
    pub bind: bool,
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
    /// Sul Carro di fuoco si guarda da più lontano, 0..1.
    /// Inquadratura imposta dalle prove automatiche.
    fixed: Option<(Transform, f32)>,
    /// Dove sta mirando il tiratore della scena `orda`.
    /// La scena `macina`: da dove la si guarda mentre è aperta, e quanto ci si è avvicinati allo stomaco.
    still: Option<(Vec3, Vec3)>,
    close: f32,
    orda: Option<Vec3>,
    orda_way: Option<Vec3>,
    orda_from: u32,
    eye: Option<Vec3>,
    recoil: f32,
    trauma: f32,
    jump: bool,
    dash: bool,
    reload: bool,
    /// Clic arrivati tra un passo e l'altro.
    fire: bool,
    right: bool,
    /// Q appena premuto.
    halo: bool,
    /// L'arma da fuoco a cui si torna dopo la mischia o l'aureola, e da quanto è fuori la lama.
    pub last: Arm,
    pub blade: Option<f32>,
    hand: bool,
    /// Chiama la stazione di rifornimento.
    call: bool,
    /// Cartuccia premuta, 1-4, finché un passo non la legge.
    digit: u8,
    /// Scatti di rotella che scelgono il miracolo.
    turn: i8,
    /// Il clic o il tasto appena usati in un menu non valgono nel gioco finché non si lasciano.
    hush: bool,
    cmd: Input,
    fov_kick: f32,
    /// Quanto e come sta volando.
    pub soar: fly::Soar,
    /// L'inquadratura in terza persona, e di quanto il corpo è girato rispetto allo sguardo.
    pub rig: rig::Rig,
}
impl Look {
    /// Quanto si guarda dai propri occhi, mirando o no.
    pub fn near(&self) -> f32 {
        self.own.max(self.aim_t)
    }
    /// Da dove si guarda davvero: anche quando l'inquadratura la decide una prova automatica.
    pub fn view(&self) -> Transform {
        self.fixed.map_or(self.cam, |f| f.0)
    }
    /// In volo ciò che passa tra gli occhi e l'angelo sparisce: a quella velocità coprirebbe la strada.
    pub fn veil(&self, at: Vec3) -> f32 {
        1.0 - self.soar.k * (1.0 - motion::span(at.distance(self.view().translation), 2.5, 5.5))
    }
    pub fn kick(&mut self, up: f32, shake: f32) {
        self.recoil += up;
        self.fov_kick += up;
        self.trauma = (self.trauma + shake * 0.5).min(1.0);
    }
    /// Lo sguardo si allarga di colpo, senza che la mira si alzi.
    pub fn lunge(&mut self, v: f32) {
        self.fov_kick += v;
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
        if prova::scene().is_none() {
            relic::ahead();
        }
        embedded_asset!(app, "skin.wesl");
        embedded_asset!(app, "early.wesl");
        embedded_asset!(app, "sky.wesl");
        embedded_asset!(app, "beam.wesl");
        embedded_asset!(app, "volume.wesl");
        embedded_asset!(app, "gloom.wesl");
        embedded_asset!(app, "finish.wesl");
        embedded_asset!(app, "ink.wesl");
        embedded_asset!(app, "burst.wesl");
        embedded_asset!(app, "phantom.wesl");
        embedded_asset!(app, "gullet.wesl");
        // le scene di prova filmano dal primo fotogramma
        if !prova::running() {
            dawn::plugin(app);
        }
        sound::plugin(app);
        embedded_asset!(app, "panel.wesl");
        embedded_asset!(app, "tide.wesl");
        embedded_asset!(app, "plat.wesl");
        app.add_plugins((
            MaterialPlugin::<Skin>::default(),
            MaterialPlugin::<Sky>::default(),
            MaterialPlugin::<Plain>::default(),
            MaterialPlugin::<plat::Turf>::default(),
            MaterialPlugin::<skin::Beam>::default(),
            MaterialPlugin::<skin::Shroud>::default(),
            MaterialPlugin::<skin::Ink>::default(),
            MaterialPlugin::<burst::Sheet>::default(),
            (MaterialPlugin::<omen::Phantom>::default(), MaterialPlugin::<tide::Tide>::default()),
            MaterialPlugin::<rite::Gullet>::default(),
            bevy::ui_render::prelude::UiMaterialPlugin::<ui::Panel>::default(),
            last::plugin,
            tier::plugin,
            nursery::plugin,
            volume::plugin,
        ))
        .init_resource::<ui::Kit>()
        .init_resource::<hud::Tags>()
        .init_resource::<scene::Rocks>()
        .init_resource::<hud::Chart>()
        .insert_resource(prova::style())
        .insert_resource(prova::pen())
        .insert_resource(prova::tints())
        .insert_resource(prova::pixels())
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
            pins: default(),
            fine: default(),
            veiled: vec![],
            roll: None,
            known: default(),
            warm: if prova::old() { warm() } else { vec![] },
            hidden: false,
            fresh: vec![],
            ground: None,
            afar: default(),
            dirt: None,
            first: default(),
        })
        .insert_resource(Flow::new(prova::running(), prova::old()))
        .insert_resource(if prova::running() { Opts::tried() } else { Opts::load() })
        .insert_resource(Look {
            yaw: 0.0,
            pitch: 0.0,
            aim_t: 0.0,
            own: 0.0,
            out: 0.0,
            first: false,
            sway: Vec3::ZERO,
            tilt: Vec3::ZERO,
            lens: 1.0,
            palms: default(),
            crown: default(),
            charm: None,
            edge: None,
            mend: None,
            bind: false,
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
            orda_way: None,
            still: None,
            close: 0.0,
            orda_from: 0,
            eye: None,
            recoil: 0.0,
            trauma: 0.0,
            jump: false,
            dash: false,
            reload: false,
            fire: false,
            right: false,
            halo: false,
            last: Arm::Boiler,
            blade: None,
            hand: false,
            call: false,
            digit: 0,
            turn: 0,
            hush: false,
            cmd: Input::default(),
            fov_kick: 0.0,
            soar: default(),
            rig: default(),
        })
        .add_systems(
            Startup,
            (
                setup,
                dent::start,
                day::setup,
                style::setup,
                fx::setup,
                burst::setup,
                rite::setup,
                nest::setup,
                supply::setup,
                otre::setup,
                plow::setup,
                (miracle::setup, flock::setup, omen::setup),
                sound::setup,
                sheet::setup,
            )
                .chain(),
        )
        .init_resource::<tier::Rows>()
        .init_resource::<board::Board>()
        .init_resource::<flock::Flock>()
        .init_resource::<tier::Trial>()
        .init_resource::<afar::Split>()
        .add_systems(First, |mut v: ResMut<View>| v.pending.clear())
        .add_plugins((pace::plugin, day::plugin, wake::plugin, land::plugin))
        .add_systems(PreUpdate, (flow::run, controls).chain().after(bevy::input::InputSystems))
        .add_systems(FixedUpdate, step)
        .add_systems(PreUpdate, load::serve.after(flow::run))
        .add_systems(PreUpdate, pace::mark::<15>.after(controls))
        .add_systems(Update, pace::mark::<14>.before(opts::apply))
        .add_systems(
            Update,
            (
                ((opts::apply, tier::ease, tier::wear, tier::weave, style::switch, day::run, studio::turn, style::wear, tier::ways, scene::dress, scene::pebbles, board::rehearse, board::build, board::run).chain(), pace::mark::<0>).chain(),
                (plunge, pace::mark::<1>).chain(),
                ((camera, dome).chain(), pace::mark::<2>).chain(),
                ((style::show, style::halo, day::shelter, style::lens, studio::feed, scene::hoops, scene::ride).chain(), pace::mark::<3>).chain(),
                ((afar::update, afar::herd, sync).chain(), pace::mark::<4>).chain(),
                (dent::update, pace::mark::<5>).chain(),
                (skin::follow, pace::mark::<6>).chain(),
                ((hulk::update, rite::update, nest::floor, nest::caves, foot::update).chain(), pace::mark::<7>, (meadow::grow, wake::update).chain(), pace::mark::<13>).chain(),
                ((gloom::show, fauna::show, ranges::show).chain(), pace::mark::<16>, (nest::update, supply::update, otre::update, plow::update).chain(), pace::mark::<17>).chain(),
                ((angel::animate, angel::split, angel::fit, tools::trail, tools::shine, fly::wake).chain(), pace::mark::<8>).chain(),
                ((fx::sweep, fx::spawn, fx::update, (miracle::update, charm::show, flock::show, omen::show, fx::rack::voids, fx::aureole::show, fx::aureole::carpets, tide::show).chain(), miracle::notches, miracle::shade, hand::show, great::star, great::rockets, great::locks, great::chariot, burst::weave, volume::show).chain(), pace::mark::<9>).chain(),
                ((style::outline, style::chalk).chain(), pace::mark::<10>).chain(),
                (sound::play, pace::mark::<11>).chain(),
                ((hud::fit, hud::setup, hud::charted, hud::update, sheet::draw, front::animate).chain(), pace::mark::<12>).chain(),
            )
                .chain(),
        );
    }
}

/// Il nome di questa versione, nel titolo della finestra e nei registri.
pub const NAMED: &str = "Purgers - prova 51";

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
    mut dull: ResMut<Assets<StandardMaterial>>,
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
    // solo sulle cose vive, sul mondo che si rompe e sul terreno la superficie si muove: rientra ai colpi, si alza con l'Onda
    let mut live = skin.clone();
    live.extension.dents = dent::LIVE;
    let m = Mats(skins.add(live.clone()), plain.add(veil(glass)), skins.add(skin.clone()), dull.add(StandardMaterial::default()), skins.add(live), skins.add(skin.clone()), skins.add(skin::both_sides(&skin)), skins.add(skin.clone()));
    let cam = cmd
        .spawn((
            Cam,
            // la distanza la rilegge `last.rs`, per i bordi a quadretti
            Camera3d { depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING).into(), ..default() },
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
            volume::Smog::default(),
            Transform::from_xyz(0.0, 2.0, 11.0),
        ))
        .id();
    cmd.spawn((
        style::Lamp(0),
        lit(),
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
        Mesh3d(meshes.add(Sphere::new(9000.0).mesh().uv(48, 24).with_inverted_winding().unwrap())),
        MeshMaterial3d(skies.add(Sky::default())),
        NotShadowCaster,
        Dome,
    ));
    cmd.insert_resource(m);
}

/// La volta del cielo, dietro alle montagne di `ranges.rs`: sta sempre attorno a chi guarda, o dal bordo della zona se ne vedrebbe la fine.
#[derive(Component)]
struct Dome;
fn dome(cam: Single<&Transform, (With<Cam>, Without<Dome>)>, mut sky: Single<&mut Transform, With<Dome>>) {
    sky.translation = cam.translation;
}

#[allow(clippy::too_many_arguments)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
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
    // mentre il Raggio trasformato esce dalle mani lo sguardo pesa
    let heavy = if view.sim.players[0].halo.beam > 0.0 { 0.16 } else { 1.0 };
    let sens = 0.0021 * heavy * opts.mouse(look.aim_t) * (1.0 - 0.45 * look.aim_t);
    look.yaw -= motion.delta.x * sens.x;
    look.pitch = (look.pitch - motion.delta.y * sens.y).clamp(-1.45, 1.45);
    // le braccia rotte spostano la mira davvero: il mirino dice sempre dove va il colpo
    let sway = view.sim.players[0].hurt.waver(view.sim.time, look.aim_t > 0.5) * time.delta_secs().min(0.05);
    (look.yaw, look.pitch) = (look.yaw + sway.x, (look.pitch + sway.y).clamp(-1.45, 1.45));
    if keys.just_pressed(opts.key(Do::Map)) && flow.stage == Stage::Shift {
        look.map = !look.map;
        look.toured = true;
    }
    look.map &= flow.stage == Stage::Shift;
    // nel deposito non si spara
    let armed = flow.stage != Stage::Depot;
    look.halo |= keys.just_pressed(opts.key(Do::Halo)) && armed;
    let ring = view.sim.players[0].halo.busy();
    // nel lancio rotella e numeri scelgono il miracolo, non l'arma
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
    let load = view.sim.players[0].kit.load;
    // chi ha cambiato dotazione alla rastrelliera si trova in mano l'arma nuova dello stesso posto
    if !load.contains(&look.arm) {
        look.arm = load[look.arm.slot()];
    }
    // ciò che si tiene in mano coi numeri: primaria, secondaria, aureola. La mischia ha il suo tasto
    let [first, second, blade, class] = load;
    if ![first, second].contains(&look.last) {
        look.last = first;
    }
    if [first, second].contains(&look.arm) {
        look.last = look.arm;
    }
    let round = view.sim.players[0].halo.open.is_some();
    // davanti alla stazione con una scelta in attesa i numeri scelgono quella
    let round = round || flow.stage == Stage::Shift && view.sim.choosing(0).is_some();
    if round && let Some(k) = digits.iter().position(|k| keys.just_pressed(*k)) {
        look.digit = k as u8 + 1;
    }
    if view.sim.players[0].halo.open.is_some() && wheel.delta.y.abs() > 0.1 {
        look.turn += if wheel.delta.y < 0.0 { 1 } else { -1 };
    } else if wheel.delta.y.abs() > 0.1 {
        look.arm = if look.last == first { second } else { first };
        look.blade = None;
    }
    for (k, arm) in digits.into_iter().zip([first, second, class]) {
        if !round && keys.just_pressed(k) {
            if arm == class && !view.sim.players[0].kit.ring.ready() {
                view.pending.push(Ev::Dry);
            } else {
                (look.arm, look.blade) = (arm, None);
            }
        }
    }
    // l'aureola usata torna da sola: in mano resta l'arma di prima
    let kit = &view.sim.players[0].kit;
    let over = if class == Arm::Surge { kit.ring.since > 1.15 } else { kit.ring.since > 0.95 };
    if look.arm == class && !kit.ring.ready() && over {
        look.arm = look.last;
    }
    // la mischia: un tocco è un colpo, tenendo il tasto la lama resta in mano coi suoi due clic; lasciandolo torna l'arma
    let melee = opts.key(Do::Melee);
    if keys.just_pressed(melee) && !round && armed {
        (look.arm, look.blade) = (blade, Some(0.0));
    }
    let mut swing = false;
    if let Some(t) = &mut look.blade {
        *t += time.delta_secs();
        let first_blow = *t < 0.24;
        let p = &view.sim.players[0];
        let busy = p.kit.swing.is_some() || p.kit.push.is_some() || p.kit.slam.is_some() || p.kit.rack.hold.is_some() || p.cd > 0.0;
        swing = (first_blow || keys.pressed(melee)) && !mouse.pressed(MouseButton::Right);
        if !first_blow && !busy && !keys.pressed(melee) || round {
            (look.arm, look.blade) = (look.last, None);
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
    look.fire |= (mouse.just_pressed(MouseButton::Left) || look.blade.is_some() && keys.just_pressed(melee)) && !look.hush && armed;
    look.right |= mouse.just_pressed(MouseButton::Right) && armed;
    look.hand |= keys.just_pressed(opts.key(Do::Use));
    look.bind |= keys.just_pressed(opts.key(Do::Mend));
    look.call |= keys.just_pressed(opts.key(Do::Supply));
    look.dash |= keys.just_pressed(opts.key(Do::Wing));
    look.reload |= keys.just_pressed(opts.key(Do::Reload));
    // col Raschiatoio il tasto destro non mira: carica la leva
    let held = mouse.pressed(MouseButton::Right) && armed;
    // nel lancio il destro esce, e non deve portare in prima persona
    let right = held && !ring;
    // col Martello, coi Guanti e con la Presa il destro fa altro
    let blade = look.arm.melee() || look.arm.ring() || look.arm == Arm::Grasp;
    look.cmd = Input {
        mv: vec2(ax(Do::Right, Do::Left), ax(Do::Ahead, Do::Back)),
        sprint: keys.pressed(opts.key(Do::Run)),
        aim: right && !blade,
        heavy: right && blade,
        fire: (mouse.pressed(MouseButton::Left) || swing) && !look.hush && armed,
        wings: keys.pressed(opts.key(Do::Wing)),
        right: held,
        ..default()
    };
}

/// I tasti del campo prova: far comparire nemici, fermarli, ricominciare.
fn drill(keys: &ButtonInput<KeyCode>, round: bool, look: &mut Look, view: &mut View) {
    // qui i miracoli si provano uno dietro l'altro
    let h = &mut view.sim.players[0].halo;
    h.grace = crate::sim::miracle::GRACE;
    h.wait = h.wait.map(|w| w.min(1.5));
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
        mend: look.bind || look.cmd.mend,
        arm: look.arm,
        digit: look.digit.max(look.cmd.digit),
        turn: look.turn + look.cmd.turn,
        ray_o: look.cam.translation,
        ray_d: Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch + look.recoil, 0.0) * Vec3::NEG_Z,
        ..look.cmd
    };
    (look.jump, look.fire, look.dash, look.reload, look.digit) = (false, false, false, false, 0);
    (look.right, look.halo, look.call, look.turn) = (false, false, false, 0);
    (look.bind, look.cmd.mend) = (false, false);
    // anche quelli di una prova: a trenta fotogrammi il secondo passo richiuderebbe il lancio appena aperto
    (look.cmd.halo, look.cmd.digit, look.cmd.turn) = (false, 0, 0);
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
    mut outside: Local<f32>,
) {
    let mut cam = cam.into_inner();
    let dt = time.delta_secs();
    if !flow.halted() {
        view.alpha = fixed.overstep_fraction();
    }
    let want = (look.cmd.aim && view.sim.players[0].limp.is_none()) as i32 as f32;
    let speed = dt / 0.22;
    look.aim_t = (look.aim_t + (want - look.aim_t).clamp(-speed, speed)).clamp(0.0, 1.0);
    // dai propri occhi, tranne quando il corpo fa qualcosa che da dentro non si capirebbe
    let p = &view.sim.players[0];
    let ride = view.sim.chariots.iter().any(|c| c.who == 0 && c.phase != crate::sim::chariot::Phase::Away);
    // l'aureola che si accende o che si lancia: per vedere il gesto bisogna uscire
    let blaze = p.kit.ring.outside() && p.hp > 0.0;
    *outside = (*outside + (blaze as i32 as f32 - *outside).clamp(-dt / 0.45, dt / 0.32)).clamp(0.0, 1.0);
    // la Caduta è il corpo che sale e si schianta, e il Raggio trasformato dagli occhi si vede d'infilata: si guardano da fuori
    let outer = rig::outer(p);
    look.out = if outer { 0.75 } else { (look.out - dt).max(0.0) };
    let mine = !blaze && opts.first() && p.limp.is_none() && p.fly.is_none() && !ride && look.out <= 0.0 && !matches!(flow.stage, Stage::Menu);
    let speed = dt / 0.30;
    look.own = (look.own + (mine as i32 as f32 - look.own).clamp(-speed, speed)).clamp(0.0, 1.0);
    look.recoil *= (-9.0 * dt).exp();
    look.fov_kick *= (-12.0 * dt).exp();
    look.trauma = (look.trauma - 1.7 * dt).max(0.0);

    let p = &view.sim.players[0];
    let eye = p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.62;
    let rot = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch + look.recoil, 0.0);
    let t = look.aim_t * look.aim_t * (3.0 - 2.0 * look.aim_t);
    let (yaw, pitch) = (look.yaw, look.pitch + look.recoil);
    let fell = matches!(p.leap, Some(Leap::Plunge { t, .. }) if t > WIND);
    if fell {
        // chi mirava a piombo si troverebbe a guardarsi i piedi: cadendo lo sguardo si rialza sulla preda
        look.pitch += (LEVEL - look.pitch).max(0.0) * (1.0 - (-9.0 * dt).exp());
        look.fov_kick = look.fov_kick.max(0.30);
    }
    let own = look.own * look.own * (3.0 - 2.0 * look.own);
    let mut at = look.rig.run(&view.sim, p, eye, yaw, pitch, own.max(t), opts.shake(), dt);
    // in volo la telecamera è un'altra: da una all'altra si passa scivolando
    look.soar.run(&view.sim, p, yaw, dt);
    let soar = look.soar.shift;
    if soar > 0.001 {
        let far = look.soar.chase(&view.sim, p, eye, yaw, pitch, dt);
        at = fly::clear(&view.sim, eye, at.lerp(far, soar * soar * (3.0 - 2.0 * soar) * (1.0 - t)));
    }
    if *outside > 0.0 {
        // più alta e più indietro del solito: davanti si deve vedere dove vanno a finire
        // il lancio si guarda con l'angelo da una parte: il mirino resta libero
        let side = if p.kit.load[3] == Arm::Snare { vec3(-1.15, 1.05, 4.3) } else { vec3(0.0, 1.35, 5.0) };
        let far = eye + Quat::from_rotation_y(yaw) * side;
        let k = *outside * *outside * (3.0 - 2.0 * *outside);
        // esce e rientra passando sopra la testa, non attraverso il corpo
        let over = Vec3::Y * (4.0 * k * (1.0 - k) * 0.95);
        at = fly::clear(&view.sim, eye, at.lerp(far, k) + over);
    }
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
    // l'orizzonte si piega con chi vola, e a tutta velocità l'aria fa tremare chi guarda. Il raggio di mira non lo sa
    let (roll, buffet) = look.soar.unrest(opts.shake());
    let roll = Quat::from_rotation_z(look.rig.roll * (1.0 - soar) + roll) * buffet;
    *cam.0 = look.cam.with_rotation(rot * roll * shake);
    // i passi, i fendenti e i gesti si sentono nello sguardo; il raggio di mira non lo sa
    let (sway, tilt) = (look.sway * opts.shake().min(1.0), look.tilt * opts.shake().min(1.0));
    let turn = cam.0.rotation;
    cam.0.translation += turn * sway;
    cam.0.rotation = turn * Quat::from_euler(EulerRot::YXZ, tilt.x, tilt.y, tilt.z);
    // chi guarda incassa col corpo, ma il raggio di mira resta fermo
    cam.0.translation.y -= look.sink * 0.45 * opts.shake();
    if let Projection::Perspective(q) = cam.1.as_mut() {
        let calm = matches!(flow.stage, Stage::Menu);
        q.fov = if calm { 0.98 } else { (opts.fov() + look.rig.wide * (1.0 - soar)) * (1.0 - 0.28 * t) + (look.fov_kick * 0.6 + look.soar.wide()) * opts.shake() };
        if let Some((t, fov)) = look.fixed {
            *cam.0 = t;
            q.fov = fov;
        }
        look.lens = q.fov;
    }
}

/// Quanto si guarda in basso quando la Caduta tocca terra.
const LEVEL: f32 = -0.30;
/// Più in là di così non c'è più mappa.
const SIGHT: f32 = 700.0;
/// Fin dove si vede una cosa di raggio `r`: quando sarebbe un paio di punti sullo schermo sparisce. Le strutture intatte
/// smettono prima, dove comincia il paesaggio di `afar.rs`.
fn sight(r: f32) -> f32 {
    SIGHT.min(35.0 + r * 90.0)
}
/// Solo per misurare (`weigh.rs`): l'orda si disegna tutta, anche fuori dall'inquadratura.
pub static ALL_FOES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Che cosa sta nell'inquadratura, o ci sta per entrare, o ci porta la sua ombra.
struct Sight {
    eye: Vec3,
    /// I quattro lati della vista, girati verso dentro.
    sides: [Vec3; 4],
    ahead: Vec3,
    /// Da che parte va l'ombra, per ogni metro di altezza.
    dark: Vec3,
}
impl Sight {
    /// Attorno a chi guarda vale tutto: i fari possono portarne l'ombra davanti, e girandosi di scatto si vedrebbero arrivare.
    const ROUND: f32 = 14.0;
    /// Di quanto si guarda più largo dell'inquadratura, in radianti: a un fotogramma non ci si gira di più.
    const SPARE: f32 = 0.14;
    fn new(at: &Transform, lens: &Projection, sun: Vec3) -> Sight {
        let (fov, wide) = if let Projection::Perspective(p) = lens { (p.fov, p.aspect_ratio) } else { (1.5, 1.8) };
        let (up, side) = (fov * 0.5 + Self::SPARE, ((fov * 0.5).tan() * wide).atan() + Self::SPARE);
        let (ahead, right, top) = (*at.forward(), *at.right(), *at.up());
        let turn = |out: Vec3, a: f32| ahead * a.sin() - out * a.cos();
        Sight {
            eye: at.translation,
            sides: [turn(right, side), turn(-right, side), turn(top, up), turn(-top, up)],
            ahead,
            dark: if sun.y > 0.02 { -sun / sun.y } else { Vec3::ZERO },
        }
    }
    fn sees(&self, p: Vec3, r: f32) -> bool {
        let l = p - self.eye;
        l.dot(self.ahead) > -r && self.sides.iter().all(|n| l.dot(*n) > -r)
    }
    fn near(&self, p: Vec3, r: f32) -> bool {
        // l'ombra scende almeno fino ai piedi, e su un pendio più in giù; oltre i novanta metri non se ne fanno
        let long = (self.dark * (r * 2.0 + 3.0)).clamp_length_max(90.0);
        p.distance(self.eye) < Self::ROUND + r || (0..=4).any(|k| self.sees(p + long * (k as f32 / 4.0), r + long.length() / 8.0))
    }
}

/// I nemici si vedono sempre da più lontano: sono la cosa da non perdere d'occhio.
fn spotted(r: f32) -> f32 {
    sight(r).max(320.0)
}

/// Ciò che si disegna solo entro questi metri.
pub fn within(far: f32) -> VisibilityRange {
    between(0.0, far)
}
pub fn between(near: f32, far: f32) -> VisibilityRange {
    VisibilityRange { start_margin: near..near, end_margin: far..far, use_aabb: true }
}

/// Quale versione serve al blocco `k` di un pezzo messo in `t`. Una sala intera è un pezzo solo: si guarda il blocco.
/// Chi ha una veste (`dress.rs`) la cambia tutta insieme: ogni versione è tagliata fra i blocchi in modo diverso, e due
/// diverse accostate lasciano buchi a denti.
/// E se è abbastanza vicino da avere il tratto.
fn near(b: &Body, t: &Transform, big: f32, k: usize, eye: Vec3, zoom: f32, now: usize, foe: bool) -> (usize, bool) {
    let (n, side) = ((b.grid.dims + mesh::BLOCK - 1) / mesh::BLOCK, mesh::BLOCK as f32 * b.grid.size);
    let k = k as i32;
    let c = IVec3::new(k % n.x, k / n.x % n.y, k / (n.x * n.y)).as_vec3() + 0.5;
    let d = if dress::suited(&b.grid).is_some() {
        let (p, half) = (t.compute_affine().inverse().transform_point3(eye) - b.grid.origin, b.grid.dims.as_vec3() * b.grid.size * 0.5);
        ((p - half).abs() - half).max(Vec3::ZERO).length() * big
    } else {
        let half = b.grid.dims.as_vec3().max_element().min(mesh::BLOCK as f32) * b.grid.size * 0.5;
        t.transform_point(b.grid.origin + c * side).distance(eye) - half * big
    };
    // alberi e case hanno cubetti grossi e forme larghe: reggono prima le versioni leggere
    let broad = (b.grid.size / 0.13).clamp(1.0, 1.6);
    (thin::level(now, b.grid.size, d * zoom / big * broad), d < if foe { style::REACH_FOE } else { style::REACH } + 1.0)
}

/// Allinea le entità ai pezzi della simulazione e ricostruisce solo le mesh cambiate.
fn sync(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tr: Query<(&mut Transform, &mut Visibility), Without<Cam>>,
    look: Res<Look>,
    opts: Res<Opts>,
    rows: Res<tier::Rows>,
    split: Res<afar::Split>,
    mut pace: ResMut<pace::Pace>,
    lens: Single<(&Transform, &Projection), With<Cam>>,
    skies: Res<day::Skies>,
    lines: Query<&style::Line>,
) {
    if pace.stop.1 {
        return;
    }
    let begun = std::time::Instant::now();
    let view = &mut *view;
    let eye = look.eye();
    // chi mira ingrandisce: da vicino così non si vede il cambio
    // e con meno dettaglio ogni cosa conta come se fosse più lontana
    // e disegnata con meno punti
    let zoom = (1.0 - 0.28 * look.aim_t) * tier::tier(&opts).hurry * rows.coarse();
    let mut alive = Vec::new();
    let warm = std::mem::take(&mut view.warm);
    // nel deposito i cubetti servono solo agli urti: si vede `furnish`
    let depot = view.sim.fence.is_some();
    // una zona ha migliaia di strutture intatte: quelle lontane non esistono nemmeno, e rinascono dal loro stampo
    let mut stage: Vec<&Body> = view.sim.movers().filter(|_| !depot).chain(&warm).collect();
    for p in view.sim.props.iter().filter(|_| !depot) {
        let b = &p.body;
        let r = b.grid.dims.as_vec3().length() * b.grid.size * 0.5;
        let d = b.pose.translation.distance(eye) - r;
        let far = sight(r) + if view.shown.contains_key(&b.id) { 16.0 } else { 6.0 };
        if b.grid.twin().is_none() || d < far && split.real(b.pose.translation) {
            stage.push(b);
        }
    }
    let foes = view.sim.beasts().count();
    let titans = view.sim.kites.iter().flat_map(|k| k.bodies()).chain(view.sim.wheels.iter().flat_map(|w| w.bodies())).count()
        + view.sim.macine.iter().map(|m| m.parts.len()).sum::<usize>()
        + view.sim.bellows.iter().map(|b| b.bodies().count()).sum::<usize>();
    // il Mantice, che sta in fondo, ha la carne degli altri
    let bellows = view.sim.macine.iter().filter(|m| !m.kinds.is_empty()).map(|m| m.parts.len()).sum::<usize>()
        + view.sim.bellows.iter().map(|b| b.bodies().count()).sum::<usize>();
    // i Muri appena chiamati salgono da sotto terra
    let rising: Vec<(u32, f32)> = view
        .sim
        .miracles
        .wires
        .iter()
        .filter_map(|w| match w.what {
            crate::sim::miracle::Line::Wall(id) if w.sunk() != 0.0 => Some((id, w.sunk())),
            _ => None,
        })
        .collect();
    // l'orda fuori dall'inquadratura si simula e basta: la sua figura resta pronta com'era, e torna al passo quando sta per
    // entrare
    let sight_ = Sight::new(lens.0, lens.1, skies.now.cast().to);
    let every = ALL_FOES.load(std::sync::atomic::Ordering::Relaxed);
    let mut idle = vec![false; stage.len()];
    for (n, b) in stage.iter().enumerate() {
        alive.push(b.id);
        if n < foes && !depot && view.shown.get(&b.id).is_some_and(|s| !s.parts.is_empty()) {
            let big = b.lens.map_or(1.0, |l| l.0);
            let r = b.grid.dims.as_vec3().length() * b.grid.size * 0.5 * big;
            let mut mid = b.pose.transform_point(b.grid.origin + b.grid.dims.as_vec3() * b.grid.size * 0.5);
            if let Some((k, base)) = b.lens {
                mid = mid * k + base;
            }
            if !every && !sight_.near(mid, r) {
                idle[n] = true;
                if let Some(Ok((_, mut seen))) = view.shown.get(&b.id).map(|s| tr.get_mut(s.root)) {
                    seen.set_if_neq(Visibility::Hidden);
                }
                continue;
            }
        }
        // quasi tutto ciò che si vede sono case e alberi che non si sono mossi, e chi guarda nemmeno: sono migliaia
        if n >= foes
            && b.prev == b.pose
            && rising.is_empty()
            && let Some(s) = view.shown.get_mut(&b.id)
            && s.rest == Some(b.pose)
            && s.salt == b.salt
            && s.judged.0.distance_squared(eye) < 0.25
            && (s.judged.2 - zoom).abs() < 0.05
        {
            // anche la superficie si guarda solo se il pezzo è cambiato da quando era finita
            let now = (b.grid.rev, b.grid.soot);
            if s.calm != Some(now) && view.shapes.get(&b.id).is_some_and(|o| o.still(&b.grid)) {
                s.calm = Some(now);
            }
            idle[n] = s.calm == Some(now);
            continue;
        }
        // chi è fermo prende la posa com'è: anche la via di mezzo fra due uguali balla sull'ultima cifra, e a ogni
        // fotogramma mille strutture sembrerebbero in moto
        let mut t = if b.prev == b.pose {
            Transform::from_translation(b.pose.translation).with_rotation(b.pose.rotation)
        } else {
            Transform::from_translation(b.prev.translation.lerp(b.pose.translation, view.alpha))
                .with_rotation(b.prev.rotation.slerp(b.pose.rotation, view.alpha))
        };
        // un gigante si muove nella sua misura: qui torna grande
        let big = b.lens.map_or(1.0, |l| l.0);
        if let Some((k, base)) = b.lens {
            t = t.with_translation(t.translation * k + base).with_scale(Vec3::splat(k));
        }
        if let Some((_, k)) = rising.iter().find(|r| r.0 == b.id) {
            t.translation.y -= 1.9 * k;
        }
        let s = view.shown.entry(b.id).or_insert_with(|| Shown {
            root: cmd.spawn((t, Visibility::default())).id(),
            parts: default(),
            judged: (Vec3::NAN, Vec3::NAN, 0.0),
            rest: None,
            calm: None,
            salt: false,
            lair: b.grid.lair,
            open: false,
            foe: false,
            titan: false,
            huge: false,
        });
        s.foe = n < foes;
        s.huge = s.foe && n >= foes - bellows;
        s.titan = s.foe && n >= foes - titans && !s.huge;
        s.rest = (!s.foe && b.lens.is_none()).then_some(b.pose);
        if s.salt != b.salt {
            s.salt = b.salt;
            let skin = if b.salt { &mats.2 } else if s.open { &mats.6 } else if s.lair { &mats.4 } else { &mats.0 };
            for (_, p) in s.parts.iter().filter(|p| !p.0.1) {
                cmd.entity(p.e).insert(MeshMaterial3d(skin.clone()));
            }
        }
        if let Ok((mut q, mut seen)) = tr.get_mut(s.root) {
            // chi sta fermo non va né ricalcolato né rimandato alla scheda video
            q.set_if_neq(t);
            // oltre la nebbia non si vede niente: inutile disegnarlo, e i nidi sono fatti di centinaia di pezzi
            let r = b.grid.dims.as_vec3().length() * b.grid.size * 0.5 * big;
            let mid = t.transform_point(b.grid.origin + b.grid.dims.as_vec3() * b.grid.size * 0.5);
            let far = b.id < u32::MAX - 4096 && mid.distance(eye) > if s.foe { spotted(r) } else { sight(r) } + r;
            seen.set_if_neq(if far || view.hidden && s.foe { Visibility::Hidden } else { Visibility::Inherited });
            // le versioni si riscelgono solo dopo mezzo metro
            let (was, place, close) = s.judged;
            let moved = !(was.distance(eye) + place.distance(mid) < 0.5 && (close - zoom).abs() < 0.05);
            if moved && !far {
                s.judged = (eye, mid, zoom);
                let small = thin::small(b.grid.size);
                for (key, p) in &mut s.parts {
                    let (level, inked) = near(b, &t, big, key.0, eye, zoom, p.level, s.foe);
                    if (level, inked) != (p.level, p.inked) {
                        (p.level, p.inked) = (level, inked);
                        p.wear(&mut cmd, small, key.1, s.root, &mats.3);
                    }
                }
            }
        }
    }
    // chi respira: lo sanno i vertici, dai bit del `MeshTag`. Il tratto è un oggetto a parte, figlio della pelle
    for (id, code) in view.sim.bellows.iter().flat_map(|b| b.puffs(view.alpha)) {
        // l'ombra la fa una forma ferma: il polmone sgonfio stava al buio dentro quella di sé pieno, e a mezzo respiro ne usciva
        // acceso di colpo. L'ombra la fanno le coste
        if code >> 30 < 3 {
            let parts = view.shown.get_mut(&id).into_iter().flat_map(|s| s.parts.values_mut());
            parts.filter_map(|p| p.shade.take()).for_each(|e| cmd.entity(e).despawn());
        }
        for e in view.surfaces(id) {
            let tag = style::HUGE + 1 + code;
            cmd.entity(e).insert(MeshTag::new(tag));
            if let Ok(l) = lines.get(e) {
                cmd.entity(l.0).insert(MeshTag::new(tag));
            }
        }
    }
    let time = view.sim.time;
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    // prima ciò che è stato preparato in sottofondo
    let mut fresh = std::mem::take(&mut view.fresh);
    fresh.extend(mesh::refresh(stage.iter().zip(&idle).filter(|x| !x.1).map(|x| *x.0), &mut view.shapes, &mut view.known, time, pool));
    pace.redone += fresh.iter().filter(|f| f.mesh.is_some() || f.coat.is_some()).count() as u32;
    let by: HashMap<u32, &Body> = if fresh.is_empty() { default() } else { stage.iter().map(|b| (b.id, *b)).collect() };
    // un pezzo grosso appena staccato aspetta qualche fotogramma la sua superficie. Fino ad allora ciò che gli stava
    // attorno resta com'era: se no il muro spariva per un attimo e ricompariva mentre cadeva
    let ids: Vec<u32> = view.shapes.iter().filter(|(id, s)| s.unborn(time) && view.shown.get(id).is_some_and(|s| s.parts.is_empty())).map(|x| *x.0).collect();
    let reach = |b: &Body| (b.pose.transform_point(b.grid.origin + b.grid.dims.as_vec3() * b.grid.size * 0.5), b.grid.dims.as_vec3().length() * b.grid.size * 0.5);
    let unborn: Vec<(Vec3, f32)> = if ids.is_empty() { vec![] } else { stage.iter().filter(|b| ids.contains(&b.id)).map(|b| reach(b)).collect() };
    let mut held = vec![];
    for mut f in fresh {
        let key = (f.block, f.glass);
        // un pezzo appena staccato compare tutto insieme: blocco per blocco, mentre cade, lampeggiava
        if ids.contains(&f.id) {
            held.push(f);
            continue;
        }
        if !unborn.is_empty()
            && view.shown.get(&f.id).is_some_and(|s| !s.foe && !s.parts.is_empty())
            && by.get(&f.id).is_some_and(|b| unborn.iter().any(|(p, r)| p.distance(reach(b).0) < r + reach(b).1))
        {
            held.push(f);
            continue;
        }
        // quelle di una zona intera sono già sulla scheda video: vedi `load::serve`
        let made = f.coat.take().or_else(|| f.take(&mut meshes));
        let coat = match (made, f.twin) {
            (Some(m), twin) => {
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
        // appena si rompe, ogni suo pezzo passa alla pelle a due lati
        if !s.open && by.get(&f.id).is_some_and(|b| dress::open(&b.grid)) {
            s.open = true;
            if !s.salt {
                s.parts.iter().filter(|p| !p.0.1).for_each(|(_, p)| _ = cmd.entity(p.e).insert(MeshMaterial3d(mats.6.clone())));
            }
        }
        let (small, home) = (thin::small(view.shapes[&f.id].size()), view.shapes[&f.id].home());
        match (coat, s.parts.get_mut(&key)) {
            (Some(m), Some(p)) => {
                p.coat = m;
                p.wear(&mut cmd, small, f.glass, s.root, &mats.3);
                // chi cambia taglia può avere il centro altrove
                if p.home != home {
                    p.home = home;
                    let at = Transform::from_translation(-home);
                    cmd.entity(p.e).insert(at);
                    p.shade.iter().for_each(|e| _ = cmd.entity(*e).insert(at));
                }
            }
            (Some(coat), None) => {
                let at = Transform::from_translation(-home);
                // nella nebbia i nemici restano sagome scure: `skin.wesl` li riconosce da qui
                // ciò che scende per un miracolo ha il tratto pieno, come chi l'ha chiamato
                let ours = by.get(&f.id).is_some_and(|b| relic::of(&b.grid).is_some());
                let tag = if ours { style::ANGEL } else { s.foe as u32 + if s.titan { style::TITAN } else if s.huge { style::HUGE } else { 0 } };
                let e = cmd.spawn((at, MeshTag::new(tag), NotShadowCaster, ChildOf(s.root))).id();
                if f.glass {
                    cmd.entity(e).insert(MeshMaterial3d(mats.1.clone()));
                } else {
                    cmd.entity(e).insert(MeshMaterial3d(if s.salt { mats.2.clone() } else if s.open { mats.6.clone() } else if s.lair { mats.4.clone() } else { mats.0.clone() }));
                }
                // la distanza si guarda al prossimo fotogramma
                s.judged.0 = Vec3::NAN;
                let mut p = Part { e, shade: None, coat, inked: true, level: 0, home };
                if let Some(b) = by.get(&f.id) {
                    // subito nella versione giusta: nascere pieno per un fotogramma costa più di tutto il resto
                    let t = Transform::from_translation(b.pose.translation).with_rotation(b.pose.rotation);
                    // vicino alla soglia vale la versione che hanno già gli altri blocchi
                    let now = s.parts.values().next().filter(|_| dress::suited(&b.grid).is_some()).map_or(0, |p| p.level);
                    (p.level, p.inked) = if b.lens.is_none() { near(b, &t, 1.0, f.block, eye, zoom, now, s.foe) } else { (0, true) };
                }
                p.wear(&mut cmd, small, f.glass, s.root, &mats.3);
                s.parts.insert(key, p);
            }
            (None, _) => {
                if let Some(p) = s.parts.remove(&key) {
                    cmd.entity(p.e).despawn();
                    p.shade.iter().for_each(|e| cmd.entity(*e).despawn());
                }
            }
        }
    }
    view.fresh = held;
    // in volo la cima di un albero abbattuto cade tra gli occhi e l'angelo: finché ci si passa dentro non si disegna.
    // L'ombra resta, e così pure la rete di sicurezza di `BULKY`: un varco appena aperto e non ancora ridisegnato
    let mut hide = vec![];
    if look.soar.k > 0.3 || look.soar.rubble(view.sim.players[0].fly.is_some()) {
        let cam = look.view();
        let to = view.sim.players[0].prev.lerp(view.sim.players[0].pos, view.alpha) + Vec3::Y * 1.1;
        let (ahead, far) = (cam.forward(), (cam.translation.distance(to) - 0.8).max(0.5));
        let wide = [Vec3::ZERO, *cam.right(), *cam.left(), *cam.up(), *cam.down()];
        // attorno agli occhi si guarda più largo: dentro una chioma si vedrebbe solo il suo contorno nero
        let round = [1.0, 1.8].into_iter().flat_map(|d| wide.map(|o| cam.translation + o * d));
        let spots: Vec<Vec3> = (0..=(far / 0.25) as usize)
            .flat_map(|k| wide.map(|o| cam.translation + ahead * (k as f32 * 0.25) + o * 0.45))
            .chain(round)
            .collect();
        let line = spots.len() - 10;
        let chunks: HashSet<u32> = view.sim.chunks.iter().map(|c| c.body.id).collect();
        for b in stage.iter().skip(foes) {
            let g = &b.grid;
            let r = g.dims.as_vec3().length() * g.size * 0.5;
            let mid = b.pose.transform_point(g.origin + g.dims.as_vec3() * g.size * 0.5);
            if mid.distance(cam.translation) > r + far + 0.5 {
                continue;
            }
            let (n, loose) = ((g.dims + mesh::BLOCK - 1) / mesh::BLOCK, chunks.contains(&b.id));
            for (at, q) in spots.iter().enumerate() {
                let c = ((b.pose.inverse_transform_point(*q) - g.origin) / g.size).floor().as_ivec3();
                let Some(i) = g.idx(c) else { continue };
                let k = c / mesh::BLOCK;
                let k = (k.x + n.x * (k.y + n.y * k.z)) as usize;
                let leaf = g.cells[i] != 0 && g.matter(i).kind == Break::Tuft;
                let full = leaf || loose && g.cells[i] != 0;
                if at >= line && !leaf {
                    continue;
                }
                if !full && !view.shapes.get(&b.id).is_some_and(|s| s.late(k)) {
                    continue;
                }
                // una chioma sparisce intera: a toglierne un blocco si vedrebbe il nero di dentro. Di un muro non si toglie niente
                if full || g.solid().any(|i| g.matter(i).kind == Break::Tuft) {
                    hide.extend((0..n.element_product() as usize).map(|k| (b.id, (k, false))));
                }
                break;
            }
        }
    }
    let gone = view.veiled.iter().filter(|x| !hide.contains(x)).map(|x| (x, Visibility::Inherited));
    // si ripete ogni volta: la superficie di un pezzo appena staccato può arrivare dopo
    for ((id, key), to) in gone.chain(hide.iter().map(|x| (x, Visibility::Hidden))) {
        if let Some(p) = view.shown.get(id).and_then(|s| s.parts.get(key)) {
            cmd.entity(p.e).insert(to);
        }
    }
    view.veiled = hide;
    pace.bodies = alive.len();
    // quasi sempre sono gli stessi di prima: cercarli a migliaia uno per uno non serve
    let sum = alive.iter().fold(0u64, |a, id| a.wrapping_add((*id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29).wrapping_mul(0xD6E8_FEB8_6659_FD93)));
    let roll = Some((alive.len(), sum)).filter(|_| ids.is_empty());
    if roll.is_none() || roll != view.roll {
        view.roll = roll;
        alive.sort_unstable();
        view.shapes.retain(|id, _| alive.binary_search(id).is_ok());
        // chi non c'è più, se ne è uscito un pezzo che ancora non si vede, resta e si muove con lui: fermo a mezz'aria mentre il
        // teschio di un nido cadeva e si rompeva, compariva e spariva di continuo
        let heirs: Vec<&&Body> = if ids.is_empty() { vec![] } else { stage.iter().filter(|b| ids.contains(&b.id)).collect() };
        view.shown.retain(|id, s| {
            let keep = alive.binary_search(id).is_ok() || !s.foe && !s.parts.is_empty() && !heirs.is_empty() && {
                let was = tr.get(s.root).map_or(Transform::default(), |(t, _)| *t);
                let home = s.parts.values().next().unwrap().home;
                let near = |b: &&&&Body| was.translation.distance(reach(b).0) < reach(b).1 + 4.0;
                heirs.iter().filter(near).max_by_key(|b| b.grid.count).is_some_and(|b| {
                    // le superfici di uno stesso pezzo sono tutte nelle misure dell'intero da cui viene
                    let t = Transform::from_translation(b.prev.translation.lerp(b.pose.translation, view.alpha)).with_rotation(b.prev.rotation.slerp(b.pose.rotation, view.alpha))
                        * Transform::from_translation(home - b.grid.home);
                    if t.translation.distance(was.translation) < 3.0
                        && let Ok((mut q, _)) = tr.get_mut(s.root)
                    {
                        *q = t;
                    }
                    true
                })
            };
            if !keep {
                cmd.entity(s.root).despawn();
            }
            keep
        });
    }
    if !depot {
        let now = view.sim.time;
        fine::tend(&mut cmd, view, &mats, &mut meshes, eye, zoom, now);
    }
    pace.skin.add(begun);
}

#[test]
fn chi_e_dietro_non_si_disegna_ma_la_sua_ombra_si() {
    let lens = Projection::from(PerspectiveProjection { fov: 1.2, aspect_ratio: 1.78, ..default() });
    let at = Transform::from_xyz(0.0, 1.7, 0.0);
    let high = Sight::new(&at, &lens, Vec3::Y);
    assert!(high.near(vec3(0.0, 1.0, -60.0), 0.8), "davanti");
    assert!(!high.near(vec3(0.0, 1.0, 60.0), 0.8), "dietro");
    assert!(!high.near(vec3(90.0, 1.0, -20.0), 0.8), "di lato");
    assert!(high.near(vec3(0.0, 1.0, 9.0), 0.8), "alle spalle ma vicino");
    // sul bordo dell'inquadratura c'è margine
    let edge = ((0.6f32).tan() * 1.78).atan() + 0.1;
    assert!(high.near(vec3(edge.sin() * 50.0, 1.0, -edge.cos() * 50.0), 0.5));
    // il sole basso alle spalle porta davanti l'ombra di chi sta dietro
    let low = Sight::new(&at, &lens, vec3(0.0, 0.15, 1.0).normalize());
    assert!(low.near(vec3(0.0, 1.0, 18.0), 1.0));
}
