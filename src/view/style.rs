//! Gli stili del gioco: tavolozza, luce, cielo, passata finale e scenografia, cambiabili dal vivo con V.
use super::day::{self, Skies};
use super::opts::Opts;
use super::scene::Scene;
use super::skin::{Beam, Ink, Mood, Plain, Skin, Sky, veil};
use super::{Cam, Look, Mats, View, mesh};
use crate::sim::voxel::{Grid, hash3, mat};
use bevy::light::NotShadowCaster;
use bevy::post_process::bloom::Bloom;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use std::f32::consts::TAU;

/// Passata finale; i campi sono spiegati in finish.wesl.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, Default)]
#[extract_app(bevy::render::RenderApp)]
pub struct Finish {
    pub ink: Vec4,
    pub low: Vec4,
    pub high: Vec4,
    pub dial: Vec4,
    pub wet: Vec4,
    pub eye: Vec4,
    pub clip_from_world: Mat4,
    pub world_from_clip: Mat4,
    pub cell: Vec4,
    pub clip_before: Mat4,
    /// Lo studio sulla grafica: vedi `studio.rs`.
    pub art: Vec4,
    pub air: Vec4,
    pub sun: Vec4,
    pub gold: Vec4,
    pub haze: Vec4,
    pub nests: [Vec4; 8],
}
/// Stile in uso.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Style(pub usize);
pub const NAMES: [&str; 8] = [
    "COM'ERA",
    "CREAZIONE A METÀ",
    "TURNO DI NOTTE",
    "INCHIOSTRO",
    "CANTIERE DELLA CREAZIONE",
    "LACCA E ORO",
    "LUCE NERA",
    "TURNO SPORCO",
];
/// Quelli tra cui passa V; gli altri restano per confronto da riga di comando.
const ROUND: [usize; 4] = [7, 5, 6, 0];

/// Luce principale e controluce.
#[derive(Component)]
pub struct Lamp(pub usize);
/// Scenografia che si vede solo in alcuni stili.
#[derive(Component)]
pub struct Only(&'static [usize]);

/// Luce dell'aureola di chi gioca.
#[derive(Component)]
pub struct Halo;
pub fn halo(view: Res<View>, now: Res<Skies>, halo: Single<(&mut Transform, &mut PointLight), With<Halo>>) {
    let p = &view.sim.players[0];
    let (mut t, mut light) = halo.into_inner();
    // all'aperto la regola `day::shelter`
    if !now.out {
        light.intensity = 420_000.0;
    }
    // un palmo davanti e sopra la testa, così illumina anche le ali
    t.translation = p.prev.lerp(p.pos, view.alpha) + vec3(0.0, 3.15, 0.0);
}

/// Quanto si vedono i quadretti: a ogni cambio di colore, solo sulle sagome, mai.
#[derive(Resource, Clone, Copy, PartialEq, Default)]
pub enum Pixels {
    Full,
    /// Scelto da Marco il 30/12.
    #[default]
    Edges,
    /// Sulle sagome e dove un pezzo del modello finisce sopra un altro.
    Parts,
    Off,
}

/// La passata finale deve sapere da dove si guarda, per i riflessi a terra.
pub fn lens(cam: Single<(&Camera, &Transform, &mut Finish), With<Cam>>, tints: Res<Tints>, style: Res<Style>, pixels: Res<Pixels>, mut was: Local<Option<(Transform, Mat4)>>) {
    let (cam, t, mut f) = cam.into_inner();
    f.clip_from_world = cam.clip_from_view() * t.to_matrix().inverse();
    f.world_from_clip = f.clip_from_world.inverse();
    f.eye = t.translation.extend(0.0);
    let high = cam.physical_viewport_size().map_or(900.0, |s| s.y as f32);
    // da spenta non disegna: il ricordo resta quello di dov'era
    if !cam.is_active {
        return;
    }
    let real = crate::sim::model::real();
    let cell = if tints.0 && style.0 == INKED && real < 3 {
        let full = (high / ROWS).round().clamp(1.0, 6.0);
        match *pixels {
            Pixels::Full => full,
            Pixels::Edges => full + 0.25,
            Pixels::Parts => full + 0.5,
            Pixels::Off => 1.0,
        }
    } else {
        0.0
    };
    // di quanti quadretti si è spostata l'immagine: girando, e camminando per ciò che sta a otto metri
    let (old, before) = was.replace((*t, f.clip_from_world)).unwrap_or((*t, f.clip_from_world));
    f.clip_before = before;
    let turn = old.rotation.angle_between(t.rotation) + old.translation.distance(t.translation) / 8.0;
    let run = turn * cam.clip_from_view().y_axis.y * high * 0.5 / cell.max(1.0);
    // un salto da 0,6 in su è uno stacco: del fotogramma prima non resta niente di buono
    // nel campione realista restano i quadretti ma non i gradini di chiaro
    f.cell = vec4(cell, if real >= 2 { STEPS * 6.0 } else { STEPS }, ((run - 0.5) / 2.0).clamp(0.0, 1.0), (turn > 0.6) as u8 as f32);
}

struct Set {
    sun: (f32, [f32; 3], Vec3),
    rim: (f32, [f32; 3], Vec3),
    /// Luce diffusa dall'alto, di lato, dal basso; intensità.
    air: ([[f32; 3]; 3], f32),
    haze: [f32; 3],
    glare: [f32; 3],
    density: f32,
    bloom: f32,
    mood: Mood,
    finish: Finish,
}

fn set(k: usize) -> Set {
    match k {
        1 => Set {
            sun: (14_000.0, [1.0, 0.90, 0.74], vec3(9.0, 7.5, 6.0)),
            rim: (2_500.0, [0.45, 0.62, 1.0], vec3(-8.0, 5.0, -7.0)),
            air: ([[0.30, 0.42, 0.75], [0.50, 0.44, 0.40], [0.26, 0.18, 0.12]], 900.0),
            haze: [0.44, 0.35, 0.27],
            glare: [0.95, 0.68, 0.36],
            density: 0.011,
            bloom: 0.10,
            mood: Mood {
                air: Vec4::ZERO,
                dial: vec4(1.0, 0.95, 0.75, 0.55),
                shade: vec4(0.30, 0.36, 0.78, 0.055),
                lit: vec4(2.35, 1.95, 1.48, 0.9),
            },
            finish: Finish {
                ink: vec4(0.030, 0.008, 0.010, 0.88),
                low: vec4(0.90, 0.93, 1.12, 1.18),
                high: vec4(1.04, 1.0, 0.94, 0.98),
                dial: vec4(2.3, 0.30, 0.06, 1.0),
                ..default()
            },
        },
        2 => Set {
            sun: (3_200.0, [0.45, 0.72, 1.0], vec3(-6.0, 9.0, -8.0)),
            rim: (1_600.0, [0.30, 0.75, 0.80], vec3(9.0, 3.0, -8.0)),
            air: ([[0.14, 0.27, 0.34], [0.13, 0.18, 0.20], [0.08, 0.07, 0.05]], 900.0),
            haze: [0.016, 0.030, 0.034],
            glare: [0.02, 0.04, 0.05],
            density: 0.020,
            bloom: 0.22,
            mood: Mood { dial: vec4(2.0, 1.0, 0.0, 0.0), ..default() },
            finish: Finish {
                ink: Vec4::ZERO,
                low: vec4(0.80, 1.02, 1.10, 1.12),
                high: vec4(1.06, 1.0, 0.90, 1.12),
                dial: vec4(0.0, 0.40, 0.08, 2.0),
                ..default()
            },
        },
        3 => Set {
            sun: (15_000.0, [1.0, 0.92, 0.80], vec3(10.0, 6.5, -2.0)),
            rim: (0.0, [1.0; 3], vec3(-8.0, 5.0, -7.0)),
            air: ([[0.40, 0.40, 0.44], [0.40, 0.36, 0.34], [0.20, 0.16, 0.14]], 700.0),
            haze: [0.86, 0.56, 0.13],
            glare: [0.95, 0.70, 0.25],
            density: 0.009,
            bloom: 0.05,
            mood: Mood {
                air: Vec4::ZERO,
                dial: vec4(3.0, 0.22, 0.10, 0.60),
                shade: vec4(0.17, 0.12, 0.20, 0.006),
                lit: vec4(2.7, 2.4, 1.9, 0.55),
            },
            finish: Finish {
                ink: vec4(0.004, 0.002, 0.005, 1.0),
                low: vec4(1.0, 1.0, 1.0, 1.05),
                high: vec4(1.0, 1.0, 1.0, 1.15),
                dial: vec4(3.2, 0.10, 0.0, 3.0),
                ..default()
            },
        },
        4 => Set {
            sun: (3_000.0, [0.62, 0.78, 1.0], vec3(-6.0, 9.0, -6.0)),
            rim: (1_500.0, [0.40, 0.62, 1.0], vec3(9.0, 3.5, -8.0)),
            air: ([[0.16, 0.22, 0.40], [0.20, 0.17, 0.17], [0.11, 0.08, 0.05]], 900.0),
            haze: [0.040, 0.034, 0.036],
            glare: [0.05, 0.05, 0.06],
            density: 0.013,
            bloom: 0.20,
            mood: Mood { dial: vec4(4.0, 1.0, 0.0, 0.0), ..default() },
            finish: Finish {
                ink: Vec4::ZERO,
                low: vec4(0.90, 0.97, 1.14, 1.14),
                high: vec4(1.05, 1.0, 0.92, 1.06),
                dial: vec4(0.0, 0.36, 0.07, 4.0),
                ..default()
            },
        },
        5 => Set {
            sun: (15_000.0, [1.0, 0.90, 0.78], vec3(8.0, 7.0, 5.0)),
            rim: (7_000.0, [1.0, 0.62, 0.25], vec3(-5.0, 4.0, -9.0)),
            air: ([[0.20, 0.24, 0.40], [0.20, 0.16, 0.24], [0.14, 0.08, 0.10]], 500.0),
            haze: [0.70, 0.34, 0.065],
            glare: [0.9, 0.5, 0.12],
            density: 0.010,
            bloom: 0.10,
            mood: Mood { dial: vec4(5.0, 0.25, 0.0, 0.0), ..default() },
            finish: Finish {
                ink: vec4(0.001, 0.001, 0.004, 1.0),
                low: vec4(1.0, 1.0, 1.0, 1.05),
                high: vec4(1.0, 1.0, 1.0, 1.10),
                dial: vec4(5.0, 0.15, 0.0, 5.0),
                wet: vec4(1.0, 0.022, 1.0, 1.0),
                ..default()
            },
        },
        6 => Set {
            sun: (1_800.0, [1.0; 3], vec3(-6.0, 9.0, -4.0)),
            rim: (900.0, [1.0; 3], vec3(9.0, 3.5, -8.0)),
            air: ([[0.10, 0.10, 0.10], [0.08, 0.08, 0.08], [0.05, 0.05, 0.05]], 500.0),
            haze: [0.0030, 0.0035, 0.018],
            glare: [0.003, 0.0035, 0.018],
            density: 0.018,
            bloom: 0.24,
            mood: Mood { dial: vec4(6.0, 1.0, 0.0, 0.0), ..default() },
            finish: Finish {
                ink: vec4(0.030, 0.045, 0.42, 0.85),
                low: vec4(1.0, 1.0, 1.0, 1.10),
                high: vec4(1.0, 1.0, 1.0, 1.10),
                dial: vec4(2.0, 0.25, 0.0, 6.0),
                wet: vec4(0.9, 0.022, 0.8, 0.0),
                ..default()
            },
        },
        7 => Set {
            sun: (1_500.0, [0.62, 0.85, 0.80], vec3(-6.0, 9.0, -4.0)),
            rim: (900.0, [0.50, 0.80, 0.72], vec3(9.0, 3.5, -8.0)),
            air: ([[0.14, 0.20, 0.18], [0.12, 0.15, 0.13], [0.07, 0.07, 0.05]], 700.0),
            haze: [0.050, 0.066, 0.056],
            glare: [0.09, 0.08, 0.05],
            density: 0.042,
            bloom: 0.16,
            mood: Mood { dial: vec4(7.0, 0.9, 0.0, 0.0), lit: vec4(0.35, 0.0, 0.0, 0.0), ..default() },
            finish: Finish {
                ink: vec4(0.002, 0.003, 0.003, 1.0),
                low: vec4(0.95, 1.05, 0.95, 1.15),
                high: vec4(1.06, 1.02, 0.86, 0.95),
                dial: vec4(2.6, 0.45, 0.16, 7.0),
                ..default()
            },
        },
        _ => Set {
            sun: (13_000.0, [1.0, 0.86, 0.70], vec3(10.0, 7.0, 5.0)),
            rim: (3_500.0, [0.55, 0.70, 1.0], vec3(-8.0, 5.0, -7.0)),
            air: ([[0.36, 0.46, 0.62], [0.50, 0.44, 0.40], [0.16, 0.13, 0.11]], 900.0),
            haze: [0.27, 0.24, 0.22],
            glare: [0.75, 0.42, 0.20],
            density: 0.0165,
            bloom: 0.12,
            mood: Mood { dial: vec4(0.0, 1.0, 0.0, 0.0), ..default() },
            finish: Finish { ink: Vec4::ZERO, low: Vec4::ONE, high: Vec4::ONE, ..default() },
        },
    }
}

/// Colore e sporco di una materia quando lo stile li cambia.
pub fn tint(m: u8, style: usize) -> Option<(u32, u32)> {
    use super::skin::{GROUND, ROCK};
    Some(match (style, m) {
        // affresco: terre, bianco di calce, rossi pieni
        (1, GROUND) => (0x9c7446, 0x523420),
        (1, ROCK) => (0x94806a, 0x43303e),
        (1, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x9a5844, 0x46222a),
        (1, mat::CONCRETE) => (0xaca08a, 0x4c4050),
        (1, mat::PLATE) => (0xb9a888, 0x3a2838),
        (1, mat::BONE) => (0xcfbb90, 0x5e3426),
        (1, mat::TAR) => (0x2c2440, 0x0c0814),
        (1, mat::FLESH) => (0x8c1614, 0x300410),
        (1, mat::MUSCLE | mat::MUSCLE_Z) => (0x941f16, 0x340612),
        (1, mat::SINEW) => (0xe0a284, 0x7a2a28),
        (1, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) => (0x9a6a38, 0x3c2420),
        (1, mat::IRON) => (0x6f86a0, 0x2c3048),
        (1, mat::SUIT) => (0x1c3f8c, 0x0a1440),
        (1, mat::ARMOR) => (0xc4b89e, 0x4c4050),
        (1, mat::STRIPE) => (0xd89a2a, 0x6a3a12),
        (1, mat::GLUE) => (0xc07818, 0x4a2408),
        // notte: tutto più scuro e saturo, tuta da cantiere
        (2, GROUND) => (0x4a4a44, 0x1c1e1c),
        (2, mat::FLESH) => (0x8c1210, 0x1c0406),
        (2, mat::MUSCLE | mat::MUSCLE_Z) => (0x861a14, 0x1c0408),
        (2, mat::BONE) => (0xc8b88e, 0x3a261a),
        (2, mat::SUIT) => (0xb84a08, 0x2c1004),
        (2, mat::STRIPE) => (0xd8e020, 0x3a3c08),
        (2, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x5e6a68, 0x1a2020),
        // cantiere: terre e calce vere, tuta da lavoro
        (4, GROUND) => (0x8a6a48, 0x402a1c),
        (4, ROCK) => (0x8a7c6c, 0x352c2a),
        (4, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x8a5a48, 0x3a2220),
        (4, mat::CONCRETE) => (0xa09684, 0x443c3c),
        (4, mat::BONE) => (0xc8b88e, 0x4a2c1e),
        (4, mat::FLESH) => (0x821212, 0x1e0406),
        (4, mat::MUSCLE | mat::MUSCLE_Z) => (0x7c1a14, 0x1e0408),
        (4, mat::SUIT) => (0xb84a08, 0x2c1004),
        (4, mat::STRIPE) => (0xd8c020, 0x3a3008),
        (4, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) => (0x8a6840, 0x2e2014),
        // inchiostro: pochi colori piatti
        (3, GROUND) => (0xb39c78, 0x6a4a38),
        (3, ROCK) => (0x9a7a50, 0x2a1810),
        (3, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x3f7a78, 0x102428),
        (3, mat::CONCRETE) => (0x8fb0a2, 0x24403e),
        (3, mat::PLATE) => (0xe0d2aa, 0x2a1c18),
        (3, mat::BONE) => (0xf0e4c0, 0x5a3020),
        (3, mat::TAR) => (0x1c1420, 0x060408),
        (3, mat::FLESH) => (0xc8141a, 0x3a0410),
        (3, mat::MUSCLE | mat::MUSCLE_Z) => (0xcc1c18, 0x4a0612),
        (3, mat::SINEW) => (0xf0b48c, 0x8a1c1c),
        (3, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) => (0xa85a24, 0x34140c),
        (3, mat::IRON) => (0x5e8896, 0x142830),
        (3, mat::SUIT) => (0x14505c, 0x061c22),
        (3, mat::ARMOR) => (0xf0ead6, 0x3a3440),
        (3, mat::STRIPE) => (0xf07a14, 0x5a1c08),
        (3, mat::GLUE) => (0xe89a10, 0x5a2408),
        // lacca: colori da carrozzeria su nero blu
        (5, GROUND) => (0x1a1216, 0x080506),
        (5, ROCK) => (0x2a1c1c, 0x0a0606),
        (5, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x1a6a50, 0x04201c),
        (5, mat::CONCRETE) => (0xc8b48c, 0x3a2418),
        (5, mat::PLATE | mat::BONE) => (0xf6e6bc, 0x7a2410),
        (5, mat::TAR) => (0x1a1030, 0x06030c),
        (5, mat::FLESH) => (0xe41008, 0x480004),
        (5, mat::MUSCLE | mat::MUSCLE_Z) => (0xec180a, 0x520006),
        (5, mat::SINEW) => (0xffa27a, 0xa01830),
        (5, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) => (0x8a2a10, 0x280806),
        (5, mat::EARTH) => (0xd89a20, 0x6a2c06),
        (5, mat::IRON | mat::STEEL) => (0x3a4048, 0x0a0a0e),
        (5, mat::SUIT) => (0x0c7284, 0x04202c),
        (5, mat::ARMOR) => (0xf4ecd8, 0x50402c),
        (5, mat::STRIPE) => (0xffc010, 0x803008),
        (5, mat::GLUE) => (0xffb010, 0x803008),
        // luce nera: spento ciò che è pulito, acceso ciò che è vivo o sporco
        (6, GROUND) => (0x0c0a1c, 0x04030a),
        (6, ROCK) => (0x141028, 0x05040c),
        (6, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x1c1838, 0x080614),
        (6, mat::CONCRETE) => (0x24224a, 0x0a0818),
        (6, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) => (0x2a1a3c, 0x0a0614),
        (6, mat::EARTH) => (0x2e1e44, 0x0c0818),
        (6, mat::IRON | mat::STEEL) => (0x2a2c58, 0x080814),
        (6, mat::GLASS) => (0x28e0a0, 0x0a5040),
        (6, mat::TAR) => (0x120c20, 0x040308),
        (6, mat::PLATE | mat::BONE) => (0x9ae8ff, 0x1c3a90),
        (6, mat::FLESH) => (0xff2448, 0x500018),
        (6, mat::MUSCLE | mat::MUSCLE_Z) => (0xff3014, 0x600020),
        (6, mat::SINEW) => (0xffb020, 0xa02010),
        (6, mat::SUIT) => (0x241c50, 0x080614),
        (6, mat::ARMOR) => (0x6a78e0, 0x181848),
        (6, mat::STRIPE) => (0xc8ff20, 0x306010),
        (6, mat::LEATHER) => (0x1a1230, 0x06040c),
        (6, mat::GLUE) => (0x60ff40, 0x105010),
        // turno sporco: vernici da magazzino, ruggine, un solo rosso
        (7, GROUND) => (0x7c7650, 0x34361e),
        (7, ROCK) => (0x5e6052, 0x22241c),
        (7, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x7a5a48, 0x2a1c18),
        (7, mat::CRUST) => (0x6e5148, 0x20120f),
        (7, mat::CONCRETE) => (0x84887a, 0x303428),
        (7, mat::PLATE | mat::BONE) => (0xd8c898, 0x5a4020),
        (7, mat::FLESH) => (0xb01c18, 0x38080a),
        (7, mat::MUSCLE | mat::MUSCLE_Z) => (0xb4241a, 0x3c080a),
        (7, mat::SINEW) => (0xd09a70, 0x6a2c20),
        (7, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) => (0x8a6234, 0x342010),
        (7, mat::IRON) => (0x566a68, 0x4a2a18),
        (7, mat::STEEL) => (0x7c8a86, 0x4a2a18),
        (7, mat::SUIT | mat::PAINT) => (0xd05a0c, 0x4a1c06),
        (7, mat::ARMOR) => (0xc0bca4, 0x444030),
        (7, mat::STRIPE) => (0xe0c818, 0x4a3c08),
        _ => return None,
    })
}

#[derive(Resource)]
pub struct Airs(Vec<EnvironmentMapLight>);

pub fn setup(
    mut cmd: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<Mats>,
    mut inks: ResMut<Assets<Ink>>,
) {
    cmd.insert_resource(Nib(inks.add(Ink { dents: super::dent::LIVE, ..default() })));
    cmd.insert_resource(Chalk(inks.add(Ink { dents: super::dent::LIVE, ..default() }), vec![]));
    let rgb = |c: [f32; 3]| Color::linear_rgb(c[0], c[1], c[2]);
    let hall = ([[0.26, 0.28, 0.40], [0.34, 0.26, 0.20], [0.22, 0.15, 0.10]], 230.0);
    let airs = (0..=NAMES.len()).map(|k| {
        let (c, v) = if k == NAMES.len() { hall } else { set(k).air };
        EnvironmentMapLight::hemispherical_gradient(&mut images, rgb(c[0]), rgb(c[1]), rgb(c[2])).with_intensity(v)
    });
    cmd.insert_resource(Airs(airs.collect()));
    ruins(&mut cmd, &mut meshes, &mats);
    cmd.insert_resource(Kit {
        ring: meshes.add(Torus { minor_radius: 0.10, major_radius: 1.5 }),
        cone: meshes.add(cone()),
        // stesso materiale di tutto il resto, così anche le lampadine portano la distanza e il tratto non le macchia
    });

    // di notte la tua aureola è la tua lampada
    cmd.spawn((
        Only(&[2, 4, 6, 7]),
        Halo,
        Visibility::Hidden,
        PointLight { color: Color::srgb(1.0, 0.80, 0.52), intensity: 420_000.0, range: 13.0, ..default() },
        Transform::default(),
    ));
}

/// Colori dei fari: caldo e freddo.
pub const WARM: [f32; 3] = [1.0, 0.62, 0.26];
pub const COLD: [f32; 3] = [0.45, 0.95, 1.0];

/// Pezzi di scenografia usati in ogni mondo.
#[derive(Resource)]
pub struct Kit {
    ring: Handle<Mesh>,
    cone: Handle<Mesh>,
}

/// Un faro da cantiere: da dove, verso dove, colore, forza, e se fa ombra.
#[derive(Clone, Copy)]
pub struct Beacon {
    pub at: Vec3,
    pub to: Vec3,
    pub color: [f32; 3],
    pub power: f32,
    pub shade: bool,
    pub dusk: bool,
}
/// I fari sono aureole accese appese in aria. Ognuno ha un gemello con la lampada ultravioletta.
pub fn beacon(cmd: &mut Commands, kit: &Kit, plain: &mut Assets<Plain>, beams: &mut Assets<Beam>, b: Beacon) {
    let turn = Transform::from_translation(b.at).looking_at(b.to, Vec3::X);
    let kinds: [(&'static [usize], [f32; 3], f32); 2] = [(&[2, 4, 7], b.color, 1.0), (&[6], [0.30, 0.10, 1.0], 1.6)];
    for (only, c, more) in kinds {
        let hot = plain.add(veil(StandardMaterial {
            base_color: Color::linear_rgb(c[0] * 26.0, c[1] * 26.0, c[2] * 26.0),
            unlit: true,
            ..default()
        }));
        let light = SpotLight {
            color: Color::linear_rgb(c[0], c[1], c[2]),
            intensity: b.power * more,
            range: 32.0,
            radius: 0.6,
            inner_angle: 0.36,
            outer_angle: 0.52,
            ..default()
        };
        let root = cmd.spawn((Scene, Only(only), Near(70.0), Visibility::Hidden, turn, light, super::lit())).id();
        if b.shade {
            cmd.entity(root).insert(Shady);
        }
        if b.dusk {
            cmd.entity(root).insert(Dusk);
        }
        let flat = Transform::from_rotation(Quat::from_rotation_x(TAU / 4.0));
        cmd.spawn((Mesh3d(kit.ring.clone()), MeshMaterial3d(hot), NotShadowCaster, flat, ChildOf(root)));
        let glow = beams.add(Beam { color: vec4(c[0], c[1], c[2], 0.0) * 0.24 });
        cmd.spawn((Mesh3d(kit.cone.clone()), MeshMaterial3d(glow), NotShadowCaster, ChildOf(root)));
    }
}

/// Si vede solo da vicino: oltre questi metri c'è la nebbia.
#[derive(Component)]
pub struct Near(pub f32);
/// Acceso solo di notte.
#[derive(Component)]
pub struct Dusk;
/// Faro che fa ombra, se le opzioni lo permettono.
#[derive(Component)]
pub struct Shady;

/// Accende e spegne la scenografia secondo lo stile e la distanza.
pub fn show(
    style: Res<Style>,
    opts: Res<Opts>,
    look: Res<Look>,
    mut only: Query<(&Only, Option<&Near>, Has<Dusk>, &Transform, &mut Visibility)>,
    now: Res<Skies>,
    mut spots: Query<(&mut SpotLight, &Transform), With<Shady>>,
) {
    let eye = look.eye();
    // i fari si accendono quando fa buio
    let lit = now.night() > 0.45;
    for (o, near, dusk, t, mut v) in &mut only {
        let on = (lit || !dusk) && o.0.contains(&style.0) && near.is_none_or(|n| t.translation.distance(eye) < n.0);
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (mut s, t) in &mut spots {
        // un'ombra costa come ridisegnare la scena: solo i fari che si hanno davvero intorno
        let on = opts.shades() && t.translation.distance(eye) < [20.0, 38.0, 38.0][opts.detail()];
        if s.shadow_maps_enabled != on {
            s.shadow_maps_enabled = on;
        }
    }
}

/// Cono del fascio lungo -Z: parte largo come l'anello e arriva oltre il terreno.
fn cone() -> Mesh {
    let (r0, len, n) = (1.45, 15.0, 64u32);
    let r1 = r0 + len * 0.42;
    let (mut pos, mut nor, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    for i in 0..=n {
        let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
        let out = vec3(c * len, s * len, r1 - r0).normalize();
        for (r, z, v) in [(r0, 0.0, 0.0), (r1, -len, 1.0)] {
            pos.push([c * r, s * r, z]);
            nor.push(out.to_array());
            uv.push([i as f32 / n as f32, v]);
        }
        if i < n {
            let k = i * 2;
            idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

/// Pezzi giganti della Creazione, mai montati: archi, colonne, scale e massi appesi in attesa. Solo sfondo.
fn ruins(cmd: &mut Commands, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let solid = |d: f32| (if d < 0.0 { mat::CONCRETE } else { mat::AIR }, d);
    let slab = |p: Vec3, half: Vec3| {
        let q = p.abs() - half;
        q.max(Vec3::ZERO).length() + q.max_element().min(0.0)
    };
    let arch = Grid::sculpt(vec3(-3.2, -0.1, -0.7), vec3(3.2, 5.6, 0.7), 0.14, |p| {
        // arco con un fianco non finito, ancora a blocchi
        let ring = ((p.xy() - vec2(0.0, 2.6)).length() - 2.45).abs() - 0.46;
        let legs = slab(vec3(p.x.abs() - 2.45, p.y - 1.2, 0.0), vec3(0.46, 1.45, 9.0));
        let up = if p.y > 2.6 { ring } else { legs };
        let cut = p.x * 0.8 + p.y - 5.6 + 0.35 * (p.y * 2.0).floor().rem_euclid(2.0);
        let rib = 0.05 * ((p.y * 5.0).sin() > 0.75) as i32 as f32;
        solid(up.max(p.z.abs() - 0.5 + rib).max(cut * 0.7))
    });
    let column = Grid::sculpt(vec3(-0.95, -0.1, -0.95), vec3(0.95, 6.2, 0.95), 0.10, |p| {
        let r = p.xz().length();
        let a = p.z.atan2(p.x);
        let flute = 0.055 * (a * 12.0).cos().abs();
        let shaft = r - 0.62 + flute + 0.02 * p.y;
        let base = slab(p - vec3(0.0, 0.2, 0.0), vec3(0.85, 0.25, 0.85));
        let broken = p.y - 5.2 - 0.5 * (p.x * 2.3 + 0.7).sin() - 0.35 * (p.z * 3.1).sin();
        solid(shaft.max(broken * 0.8).min(base))
    });
    let block = Grid::sculpt(vec3(-1.6, -1.6, -1.6), vec3(1.6, 1.6, 1.6), 0.10, |p| {
        // masso squadrato sopra e grezzo sotto, come appena uscito dalla cava
        let rough = 0.45 * hash3((p * 1.7).floor().as_ivec3(), 5) + 0.14 * (p.x * 5.0 + p.z * 3.0).sin();
        let low = (p.length() - 1.35 + rough) * 0.7;
        let top = slab(p - vec3(0.0, 0.45, 0.0), vec3(1.05, 0.75, 0.95));
        solid(top.min(low.max(p.y - 0.1)))
    });
    let stair = Grid::sculpt(vec3(-1.5, -0.1, -2.8), vec3(1.5, 4.6, 2.8), 0.12, |p| {
        let step = ((p.z + 2.5) / 0.55).floor() * 0.42 + 0.42;
        let under = (p.y - step).max(step - 1.3 - p.y);
        solid(under.max(p.x.abs() - 1.2).max(p.z.abs() - 2.5))
    });
    let shapes = [arch, column, block, stair].map(|g| meshes.add(mesh::build(&g, false).unwrap()));
    // forma, direzione in gradi, distanza, quota, grandezza, giro
    for (k, dir, far, y, size, turn) in [
        (0usize, 8.0f32, 62.0f32, -1.0f32, 5.2f32, 0.5f32),
        (1, -14.0, 48.0, -0.5, 3.6, 0.2),
        (1, -21.0, 56.0, -0.5, 4.2, 1.2),
        (1, -27.0, 66.0, -1.0, 4.6, 2.0),
        (3, 31.0, 58.0, -0.5, 4.4, 2.4),
        (2, -4.0, 60.0, 19.0, 3.4, 0.4),
        (2, 19.0, 74.0, 27.0, 4.2, 1.9),
        (2, -34.0, 70.0, 24.0, 5.0, 2.7),
        (2, 40.0, 52.0, 15.0, 2.4, 0.9),
        (0, -58.0, 70.0, -1.0, 6.0, -0.8),
        (0, 78.0, 64.0, -1.0, 5.0, 1.7),
        (1, 62.0, 55.0, -0.5, 4.2, 0.1),
        (2, 90.0, 60.0, 20.0, 4.0, 0.2),
        (3, -100.0, 60.0, -0.5, 5.0, 1.0),
        (0, 150.0, 66.0, -1.0, 5.6, 0.3),
        (1, 172.0, 50.0, -0.5, 4.0, 0.3),
        (2, -160.0, 58.0, 22.0, 4.4, 1.4),
        (2, -75.0, 66.0, 18.0, 3.2, 0.7),
    ] {
        let d = Quat::from_rotation_y(-dir.to_radians()) * Vec3::NEG_Z;
        let tilt = if k == 2 { Quat::from_euler(EulerRot::XYZ, 0.16, 0.0, -0.12) } else { Quat::IDENTITY };
        cmd.spawn((
            Only(&[1, 3]),
            Visibility::Hidden,
            Mesh3d(shapes[k].clone()),
            MeshMaterial3d(mats.0.clone()),
            NotShadowCaster,
            Transform::from_translation(d * far + Vec3::Y * y)
                .with_rotation(Quat::from_rotation_y(turn) * tilt)
                .with_scale(Vec3::splat(size)),
        ));
    }
}

/// Tratto: larghezza massima in ombra e in luce, quanta parte del corpo va in ombra piena.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Pen(pub usize);
pub const PENS: [(&str, f32, f32, f32); 3] =
    [("SOTTILE", 5.0, 1.1, 0.24), ("MARCATO", 7.5, 1.3, 0.32), ("FILO", 2.4, 0.8, 0.14)];
/// Colori a scala, filo di luce e fasce, sopra Turno sporco. Tasto N al campo prova, `--tinte 0|1`.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Tints(pub bool);
/// Quante righe di pixel grossi stanno in altezza: a 1080 fanno quadretti da tre. Solo sui bordi e solo da vicino:
/// su tutta l'immagine i nemici lontani si leggevano a fatica (`finish.wesl`).
const ROWS: f32 = 360.0;
/// Gradini di chiarezza a ogni raddoppio della luce.
const STEPS: f32 = 2.2;
/// Stile che usa il tratto.
pub const INKED: usize = 7;

/// La pelle nera di un oggetto; segue la sua mesh.
#[derive(Component)]
pub struct Line(Entity);
/// Oggetto che non va contornato.
#[derive(Component)]
pub struct Bare;
#[derive(Resource)]
pub struct Nib(pub Handle<Ink>);
/// Il tratto bianco di ciò che il mirino ha raccolto, e chi ce l'ha adesso.
#[derive(Resource)]
pub struct Chalk(pub Handle<Ink>, Vec<Entity>);

/// Fin dove si disegna il tratto: `ink.wesl` lo assottiglia a zero poco prima.
pub const REACH: f32 = 48.0;
/// Attorno ai nemici arriva più lontano: è ciò che li stacca dallo sfondo.
pub const REACH_FOE: f32 = 130.0;

/// Il `MeshTag` dell'angelo e delle sue armi: con i nemici (1) è l'unico a tenere il tratto pieno nella resa naturale.
pub const ANGEL: u32 = 3;
/// Le braccia e l'arma viste dai propri occhi: come `ANGEL`, ma stanno sempre davanti a tutto, o entrerebbero nei muri.
pub const OWN: u32 = ANGEL + 32;
/// In più per Macina e Aquilone: nemici come gli altri, ma con l'osso e la carne loro (`beast` in skin.wesl non li prende).
pub const TITAN: u32 = 16;

/// La forma più semplice su cui passa il tratto, per chi ne ha una.
#[derive(Component)]
pub struct Rough(pub Mesh3d);

/// Chi può allontanarsi dice qui se il tratto gli serve adesso: oltre `REACH` non si vedrebbe, e tenerlo in vita costa
/// quanto un oggetto vero.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Stroke(pub bool);

/// Ogni oggetto con la nostra pelle ha il suo tratto, con la stessa mesh.
#[allow(clippy::type_complexity)]
pub fn outline(
    mut cmd: Commands,
    nib: Res<Nib>,
    style: Res<Style>,
    new: Query<(Entity, &Mesh3d, Option<&Line>, Option<&Rough>, Option<&Stroke>, Option<&MeshTag>), (With<MeshMaterial3d<Skin>>, Without<Bare>, Or<(Changed<Mesh3d>, Changed<Stroke>)>)>,
    mut lines: Query<&mut Visibility, With<MeshMaterial3d<Ink>>>,
) {
    let show = if style.0 == INKED { Visibility::Inherited } else { Visibility::Hidden };
    for (e, mesh, line, rough, stroke, tag) in &new {
        if stroke.is_some_and(|s| !s.0) {
            if let Some(l) = line {
                cmd.entity(l.0).despawn();
                cmd.entity(e).remove::<Line>();
            }
            continue;
        }
        let mesh = rough.map_or(mesh, |r| &r.0);
        if let Some(l) = line {
            cmd.entity(l.0).insert(mesh.clone());
        } else {
            let tag = tag.map_or(0, |t| t.value);
            let far = super::within(if tag == 1 { REACH_FOE } else { REACH });
            let l = cmd.spawn((mesh.clone(), MeshMaterial3d(nib.0.clone()), MeshTag::new(tag), NotShadowCaster, show, far, ChildOf(e))).id();
            cmd.entity(e).insert(Line(l));
        }
    }
    if style.is_changed() {
        lines.iter_mut().for_each(|mut v| *v = show);
    }
}

/// I resti raccolti per Lazzaro: il loro contorno passa da nero a bianco.
pub fn chalk(
    mut cmd: Commands,
    view: Res<super::View>,
    nib: Res<Nib>,
    mut chalk: ResMut<Chalk>,
    mut inks: ResMut<Assets<Ink>>,
    lines: Query<&Line>,
) {
    let heap = &view.sim.players[0].halo.heap;
    if heap.is_empty() && chalk.1.is_empty() {
        return;
    }
    if chalk.1.is_empty()
        && let Some(black) = inks.get(&nib.0).cloned()
        && let Some(mut m) = inks.get_mut(&chalk.0)
    {
        // z zero: il tratto non varia, e `ink.wesl` lo tiene largo anche sui pezzi piccoli
        *m = Ink { ink: vec4(2.4, 2.3, 2.0, 1.0), pen: vec4(6.5, 6.5, 0.0, black.pen.w), dents: super::dent::LIVE };
    }
    let now: Vec<Entity> = heap.iter().flat_map(|id| view.surfaces(*id)).filter_map(|e| lines.get(e).ok()).map(|l| l.0).collect();
    for e in chalk.1.iter().filter(|e| !now.contains(e)) {
        // può essere sparito insieme al pezzo
        if let Ok(mut e) = cmd.get_entity(*e) {
            e.try_insert(MeshMaterial3d(nib.0.clone()));
        }
    }
    for e in now.iter().filter(|e| !chalk.1.contains(e)) {
        cmd.entity(*e).try_insert(MeshMaterial3d(chalk.0.clone()));
    }
    chalk.1 = now;
}

/// V passa allo stile dopo.
pub fn switch(
    keys: Res<ButtonInput<KeyCode>>,
    look: Res<Look>,
    flow: Res<super::flow::Flow>,
    mut style: ResMut<Style>,
    mut pen: ResMut<Pen>,
    mut tints: ResMut<Tints>,
) {
    // confronti utili solo al campo prova: altrove quei tasti sono di chi gioca
    if flow.stage != super::flow::Stage::Range {
        return;
    }
    if look.grabbed && keys.just_pressed(KeyCode::KeyB) {
        pen.0 = (pen.0 + 1) % PENS.len();
    }
    if look.grabbed && keys.just_pressed(KeyCode::KeyN) {
        tints.0 = !tints.0;
    }
    if look.grabbed && keys.just_pressed(KeyCode::KeyV) {
        let at = ROUND.iter().position(|s| *s == style.0).map_or(0, |i| i + 1);
        style.0 = ROUND[at % ROUND.len()];
    }
}

pub fn wear(
    style: Res<Style>,
    pen: Res<Pen>,
    tints: Res<Tints>,
    airs: Res<Airs>,
    mats: Res<Mats>,
    nib: Res<Nib>,
    mut inks: ResMut<Assets<Ink>>,
    mut skins: ResMut<Assets<Skin>>,
    mut skies: ResMut<Assets<Sky>>,
    cam: Single<(&mut DistanceFog, &mut Bloom, &mut EnvironmentMapLight, &mut Finish), With<Cam>>,
    mut lamps: Query<(&Lamp, &mut DirectionalLight, &mut Transform)>,
    now: Res<Skies>,
    mut images: ResMut<Assets<Image>>,
    mut dome: Local<Option<Handle<Image>>>,
) {
    if !style.is_changed() && !pen.is_changed() && !tints.is_changed() {
        return;
    }
    let mut s = set(style.0);
    // all'aperto comanda il cielo della zona
    let day = (now.out && style.0 == INKED).then_some(now.now);
    if let Some(d) = &day {
        let c = d.cast();
        s = Set {
            sun: (c.lux, c.sun.into(), c.to * 10.0),
            // il terreno illuminato rimanda un poco di luce da sotto e di lato
            rim: (c.lux * super::studio::rim(), c.air.into(), vec3(-c.to.x, 0.25, -c.to.z) * 10.0),
            air: s.air,
            haze: c.haze.into(),
            glare: d.glare().into(),
            density: c.density,
            bloom: 0.10,
            // al sole il lucido rimanda il cielo, e basta poco
            mood: Mood { lit: vec4(0.10, 0.0, 0.0, 0.0), air: now.weather(), ..s.mood },
            finish: day::finish(d, s.finish.ink),
        };
    }
    if !now.out && style.0 == INKED {
        // in cattedrale l'aria è chiara e calda: il giorno che entra dalle finestre d'alabastro
        (s.sun.0, s.rim.0) = (0.0, 0.0);
        (s.haze, s.glare, s.density) = ([0.34, 0.27, 0.19], [0.5, 0.4, 0.26], 0.0075);
    }
    if style.0 == INKED {
        let (_, dark, light, fill) = PENS[pen.0];
        s.mood.shade.x = fill;
        if tints.0 {
            // col sole basso il terreno ne prende già poca
            let extra = day.map_or(0.0, |d| {
                let c = d.cast();
                let high = ((c.lux - 3_400.0) / 6_600.0).clamp(0.0, 1.0) * ((c.to.y - 0.2) / 0.25).clamp(0.0, 1.0);
                high + (1.7 - high) * d.night()
            });
            s.mood.lit = vec4(1.0, 1.0, 1.0, extra * 0.9);
            // la grana e la tinta verde spegnevano i colori
            s.finish.dial = vec4(0.0, 0.18, 0.0, 7.0);
            s.finish.low = vec4(1.0, 1.0, 1.04, 1.06);
            s.finish.high = vec4(1.02, 1.0, 0.96, 1.22);
        }
        // il campione realista: dal secondo grado la luce sfuma, le trame si vedono e il tratto si assottiglia; al terzo
        // la luce è quella vera e il tratto non c'è più
        let real = crate::sim::model::real();
        s.mood.shade.w = real as f32;
        if real >= 2 {
            s.mood.shade.x = 0.0;
            s.mood.shade.z = super::studio::on('v') as u8 as f32;
            s.mood.shade.y = super::studio::on('o') as u8 as f32;
            s.mood.lit = vec4(0.30, 0.0, 0.001, s.mood.lit.w);
            s.finish.dial = vec4(0.0, 0.22, 0.03, 7.0);
            s.finish.low = vec4(0.98, 1.0, 1.04, 1.08);
            s.finish.high = vec4(1.03, 1.0, 0.96, if real == 2 { 1.32 - 0.22 * day.map_or(0.0, |d| d.night()) } else { 1.0 });
        }
        const THIN: f32 = 0.60;
        let (dark, light) = [(dark, light), (dark, light), (dark * THIN, light * THIN), (0.0, 0.0)][real.min(3)];
        let bold = if real == 2 { 1.0 / THIN } else { 1.0 };
        if let Some(mut m) = inks.get_mut(&nib.0) {
            *m = Ink { ink: s.finish.ink.truncate().extend(bold), pen: vec4(dark, light, 1.0, (tints.0 && real < 2) as u8 as f32), dents: super::dent::LIVE };
        }
        // il contorno disegnato sull'immagine non serve più
        s.finish.dial.x = 0.0;
    }
    let rgb = |c: [f32; 3]| Color::linear_rgb(c[0], c[1], c[2]);
    let (mut fog, mut glow, mut air, mut finish) = cam.into_inner();
    fog.color = rgb(s.haze);
    fog.directional_light_color = rgb(s.glare);
    fog.falloff = FogFalloff::ExponentialSquared { density: s.density };
    glow.intensity = s.bloom;
    *air = match &day {
        Some(d) => {
            let c = d.cast();
            let ground = c.sun * 0.10 * c.lux / 11_500.0 + c.air * 0.22;
            let rgb = |c: Vec3| Color::linear_rgb(c.x, c.y, c.z);
            let side = c.air.lerp(c.haze, 0.35) * 0.72;
            let fresh = EnvironmentMapLight::hemispherical_gradient(&mut images, rgb(c.air), rgb(side), rgb(ground)).with_intensity(c.lift);
            // una volta nuova arriva alla scheda un fotogramma dopo, e intanto le ombre erano nere: a cielo aperto si
            // riscrive sempre la stessa
            match &*dome {
                Some(old) if old.is_strong() => {
                    if let Some(i) = images.remove(&fresh.diffuse_map) {
                        _ = images.insert(old, i);
                    }
                    EnvironmentMapLight { diffuse_map: old.clone(), specular_map: old.clone(), ..fresh }
                }
                _ => {
                    *dome = Some(fresh.diffuse_map.clone());
                    fresh
                }
            }
        }
        // e la pietra chiara ne rimanda da ogni parte
        None => airs.0[if style.0 == INKED { NAMES.len() } else { style.0 }].clone(),
    };
    *finish = s.finish;
    for (l, mut d, mut t) in &mut lamps {
        let (lux, c, from) = if l.0 == 0 { s.sun } else { s.rim };
        d.illuminance = lux;
        d.color = Color::srgb(c[0], c[1], c[2]);
        *t = Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y);
    }
    if let Some(mut m) = skins.get_mut(&mats.2) {
        m.extension.wear(style.0, s.mood, Some(mat::SALT));
    }
    if let Some(mut m) = skins.get_mut(&mats.0) {
        m.extension.wear(style.0, s.mood, None);
    }
    if let Some(mut m) = skins.get_mut(&mats.5) {
        m.extension.wear(style.0, s.mood, None);
        if style.0 == INKED {
            // laggiù la carne è solo quella dei nidi
            m.extension.dim();
        }
    }
    if let Some(mut m) = skins.get_mut(&mats.4) {
        m.extension.wear(style.0, s.mood, None);
        if style.0 == INKED {
            m.extension.dim();
        }
    }
    if let Some(mut m) = skins.get_mut(&mats.7) {
        m.extension.wear(style.0, s.mood, None);
        if style.0 == INKED {
            m.extension.colossal();
        }
    }
    for (_, sky) in skies.iter_mut() {
        sky.dome = match &day {
            Some(_) => now.dome(),
            None => day::Dome { haze: Vec3::from(s.haze).extend(style.0 as f32), ..default() },
        };
    }
}
