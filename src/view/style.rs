//! Gli stili del gioco: tavolozza, luce, cielo, passata finale e scenografia, cambiabili dal vivo con V.
use super::skin::{Beam, Ink, Mood, Plain, Skin, Sky, veil};
use super::{Cam, Look, Mats, View, mesh};
use crate::sim::World as Sim;
use crate::sim::voxel::{Grid, hash3, mat};
use bevy::core_pipeline::fullscreen_material::FullscreenMaterial;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::ecs::schedule::{IntoScheduleConfigs, ScheduleConfigs};
use bevy::ecs::system::BoxedSystem;
use bevy::light::NotShadowCaster;
use bevy::post_process::bloom::{Bloom, bloom};
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use bevy::shader::ShaderRef;
use std::f32::consts::TAU;

/// Passata finale; i campi sono spiegati in finish.wesl.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, Default)]
#[extract_app(bevy::render::RenderApp)]
pub struct Finish {
    ink: Vec4,
    low: Vec4,
    high: Vec4,
    dial: Vec4,
    wet: Vec4,
    eye: Vec4,
    clip_from_world: Mat4,
    world_from_clip: Mat4,
}
impl FullscreenMaterial for Finish {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/finish.wesl".into()
    }
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(bevy::core_pipeline::Core3dSystems::PostProcess).before(bloom).before(tonemapping)
    }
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
pub fn halo(view: Res<View>, mut t: Single<&mut Transform, With<Halo>>) {
    let p = &view.sim.players[0];
    // un palmo davanti e sopra la testa, così illumina anche le ali
    t.translation = p.prev.lerp(p.pos, view.alpha) + vec3(0.0, 2.45, 0.0);
}

/// La passata finale deve sapere da dove si guarda, per i riflessi a terra.
pub fn lens(cam: Single<(&Camera, &Transform, &mut Finish), With<Cam>>) {
    let (cam, t, mut f) = cam.into_inner();
    f.clip_from_world = cam.clip_from_view() * t.to_matrix().inverse();
    f.world_from_clip = f.clip_from_world.inverse();
    f.eye = t.translation.extend(0.0);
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
            mood: Mood { dial: vec4(7.0, 0.9, 0.0, 0.0), ..default() },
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
            density: 0.021,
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
        (1, mat::WOOD | mat::WOOD_X | mat::WOOD_Z) => (0x9a6a38, 0x3c2420),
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
        (4, mat::WOOD | mat::WOOD_X | mat::WOOD_Z) => (0x8a6840, 0x2e2014),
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
        (3, mat::WOOD | mat::WOOD_X | mat::WOOD_Z) => (0xa85a24, 0x34140c),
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
        (5, mat::WOOD | mat::WOOD_X | mat::WOOD_Z) => (0x8a2a10, 0x280806),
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
        (6, mat::WOOD | mat::WOOD_X | mat::WOOD_Z) => (0x2a1a3c, 0x0a0614),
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
        (7, GROUND) => (0x5a5a48, 0x24261c),
        (7, ROCK) => (0x5e6052, 0x22241c),
        (7, mat::STONE | mat::STONE_B | mat::MORTAR) => (0x7a5a48, 0x2a1c18),
        (7, mat::CRUST) => (0x6e5148, 0x20120f),
        (7, mat::CONCRETE) => (0x84887a, 0x303428),
        (7, mat::PLATE | mat::BONE) => (0xd8c898, 0x5a4020),
        (7, mat::FLESH) => (0xb01c18, 0x38080a),
        (7, mat::MUSCLE | mat::MUSCLE_Z) => (0xb4241a, 0x3c080a),
        (7, mat::SINEW) => (0xd09a70, 0x6a2c20),
        (7, mat::WOOD | mat::WOOD_X | mat::WOOD_Z) => (0x8a6234, 0x342010),
        (7, mat::IRON | mat::STEEL) => (0x7c8a86, 0x4a2a18),
        (7, mat::SUIT) => (0xd05a0c, 0x4a1c06),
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
    mut beams: ResMut<Assets<Beam>>,
    mut plain: ResMut<Assets<Plain>>,
    mats: Res<Mats>,
    mut inks: ResMut<Assets<Ink>>,
    view: Res<View>,
) {
    cmd.insert_resource(Nib(inks.add(Ink::default())));
    let rgb = |c: [f32; 3]| Color::linear_rgb(c[0], c[1], c[2]);
    let airs = (0..NAMES.len()).map(|k| {
        let (c, v) = set(k).air;
        EnvironmentMapLight::hemispherical_gradient(&mut images, rgb(c[0]), rgb(c[1]), rgb(c[2])).with_intensity(v)
    });
    cmd.insert_resource(Airs(airs.collect()));
    ruins(&mut cmd, &mut meshes, &mats);
    scaffolds(&mut cmd, &mut meshes, &mats, &view.sim);

    // di notte la tua aureola è la tua lampada
    cmd.spawn((
        Only(&[2, 4, 6, 7]),
        Halo,
        Visibility::Hidden,
        PointLight { color: Color::srgb(1.0, 0.80, 0.52), intensity: 420_000.0, range: 13.0, ..default() },
        Transform::default(),
    ));
    // fari da cantiere: aureole accese appese in aria
    let ring = meshes.add(Torus { minor_radius: 0.10, major_radius: 1.5 });
    let cone = meshes.add(cone());
    let mut lamps = vec![
        (vec3(-5.0, 9.5, -7.5), vec3(-3.2, 0.0, 1.0), [1.0, 0.62, 0.26], 34.0e6),
        (vec3(6.0, 10.5, -8.0), vec3(2.6, 0.0, 0.6), [1.0, 0.70, 0.34], 34.0e6),
        (vec3(-15.0, 11.0, -15.0), vec3(-12.0, 0.0, -8.0), [0.45, 0.95, 1.0], 26.0e6),
        (vec3(16.0, 11.0, -4.0), vec3(11.0, 0.0, 2.0), [0.45, 0.95, 1.0], 22.0e6),
        (vec3(-2.0, 11.0, 17.0), vec3(-1.0, 0.0, 11.0), [1.0, 0.62, 0.26], 26.0e6),
    ];
    // uno puntato sull'ingresso di ogni nido, uno di traverso sopra ciò che sporge da terra
    for (k, n) in view.sim.nests.iter().enumerate().filter(|n| !n.1.plan.ways.is_empty()) {
        let (p, d) = view.sim.doorstep(k);
        let side = d.cross(Vec3::Y);
        lamps.push((p + d * 3.0 + side * 5.0 + Vec3::Y * 9.5, p - d * 6.0, [1.0, 0.62, 0.26], 34.0e6));
        let far = n.at + side * 15.0 - d * 9.0;
        lamps.push((far.with_y(12.5), n.at.with_y(1.0) - side * 2.0, [0.45, 0.95, 1.0], 30.0e6));
    }
    let count = lamps.len();
    // gli stessi fari, con la lampada ultravioletta
    let dark = lamps.clone().into_iter().map(|(at, to, _, power)| (at, to, [0.30, 0.10, 1.0], power * 1.6));
    for (n, (at, to, c, power)) in lamps.into_iter().chain(dark).enumerate() {
        let turn = Transform::from_translation(at).looking_at(to, Vec3::X);
        let hot = plain.add(veil(StandardMaterial {
            base_color: Color::linear_rgb(c[0] * 26.0, c[1] * 26.0, c[2] * 26.0),
            unlit: true,
            ..default()
        }));
        let root = cmd
            .spawn((
                Only(if n < count { &[2, 4, 7] } else { &[6] }),
                Visibility::Hidden,
                turn,
                SpotLight {
                    color: Color::linear_rgb(c[0], c[1], c[2]),
                    intensity: power,
                    range: 32.0,
                    radius: 0.6,
                    inner_angle: 0.36,
                    outer_angle: 0.52,
                    shadow_maps_enabled: [0, 1, 4].contains(&(n % count)),
                    ..default()
                },
            ))
            .id();
        let flat = Transform::from_rotation(Quat::from_rotation_x(TAU / 4.0));
        cmd.spawn((Mesh3d(ring.clone()), MeshMaterial3d(hot), NotShadowCaster, flat, ChildOf(root)));
        let glow = beams.add(Beam { color: vec4(c[0], c[1], c[2], 0.0) * 0.24 });
        cmd.spawn((Mesh3d(cone.clone()), MeshMaterial3d(glow), NotShadowCaster, ChildOf(root)));
    }
}

/// Ponteggi alti fino al buio attorno al cantiere, con le lampade ai piani. Solo sfondo.
fn scaffolds(cmd: &mut Commands, meshes: &mut Assets<Mesh>, mats: &Mats, sim: &Sim) {
    // un piano: 3 campate da 2,6 m, alto 2,8, profondo 1,8
    let (bay, tall, deep, bays) = (2.6f32, 2.8f32, 1.8f32, 3);
    let floor = |seed: u32| {
        let h = |a: i32, b: i32| hash3(IVec3::new(a, b, 9), seed);
        let mut list = vec![];
        let tube = Vec2::splat(0.045);
        for z in [0.0, deep] {
            for i in 0..=bays {
                let x = (i as f32 - bays as f32 * 0.5) * bay;
                list.push((vec3(x, 0.0, z), vec3(x, tall, z), tube, mat::IRON));
                list.push((vec3(x, tall, 0.0), vec3(x, tall, deep), tube, mat::IRON));
            }
            let half = bays as f32 * 0.5 * bay;
            for y in [tall, tall * 0.62, tall * 0.36] {
                list.push((vec3(-half - 0.25, y, z), vec3(half + 0.25, y, z), tube * 0.8, mat::IRON));
            }
        }
        for i in 0..bays {
            let x = (i as f32 - bays as f32 * 0.5) * bay;
            let (a, b) = if h(i, 1) < 0.5 { (0.0, tall) } else { (tall, 0.0) };
            list.push((vec3(x, a, 0.0), vec3(x + bay, b, 0.0), tube * 0.8, mat::IRON));
            // assi posate a mano: qualcuna manca, qualcuna sporge
            for k in 0..5 {
                if h(i, k + 20) < 0.16 {
                    continue;
                }
                let (z, out) = (0.2 + k as f32 * 0.35, 0.35 * h(i, k + 40));
                let y = tall + 0.07;
                list.push((
                    vec3(x - out, y, z),
                    vec3(x + bay + 0.3 * h(i, k + 60), y, z + 0.05 * (h(i, k + 80) - 0.5)),
                    vec2(0.15, 0.025),
                    mat::WOOD_X,
                ));
            }
        }
        list
    };
    let kinds = [1u32, 2, 3].map(|s| meshes.add(mesh::poles(&floor(s))));
    // stesso materiale di tutto il resto, così anche le lampadine portano la distanza e il tratto non le macchia
    let bulb = meshes.add(mesh::poles(&[(vec3(0.0, -0.12, 0.0), vec3(0.0, 0.12, 0.0), Vec2::splat(0.10), mat::HALO)]));
    // direzione in gradi, distanza, piani, giro
    for (n, (dir, far, floors, turn)) in [
        (-31.0f32, 33.0f32, 9, 0.25f32),
        (-17.0, 38.0, 5, -0.1),
        (9.0, 40.0, 11, 0.1),
        (21.0, 34.0, 6, -0.35),
        (39.0, 36.0, 10, -0.6),
        (-58.0, 34.0, 7, 0.9),
        (-84.0, 36.0, 10, 1.5),
        (64.0, 38.0, 5, -1.0),
        (92.0, 35.0, 9, -1.6),
        (122.0, 38.0, 7, -2.1),
        (152.0, 34.0, 10, -2.7),
        (180.0, 38.0, 6, 3.1),
        (-146.0, 35.0, 9, 2.6),
        (-114.0, 38.0, 6, 2.0),
    ]
    .into_iter()
    .enumerate()
    {
        let d = Quat::from_rotation_y(-f32::to_radians(dir)) * Vec3::NEG_Z;
        // dove adesso c'è un nido non ci si costruisce
        if sim.nests.iter().any(|n| n.inside(d * far) > -9.0) {
            continue;
        }
        let root = cmd
            .spawn((
                Only(&[4, 5, 6, 7]),
                Visibility::Hidden,
                Transform::from_translation(d * far).with_rotation(Quat::from_rotation_y(turn)),
            ))
            .id();
        for f in 0..floors {
            let h = |s| hash3(IVec3::new(n as i32, f, 3), s);
            let at = Transform::from_xyz(0.0, f as f32 * tall, 0.0);
            let look = (Mesh3d(kinds[(h(1) * 2.99) as usize].clone()), MeshMaterial3d(mats.0.clone()));
            cmd.spawn((look, NotShadowCaster, at, ChildOf(root)));
            if h(2) < 0.55 {
                let at = vec3((h(3) - 0.5) * 6.5, (f as f32 + 0.80) * tall, 0.1);
                let look = (Mesh3d(bulb.clone()), MeshMaterial3d(mats.0.clone()));
                cmd.spawn((look, NotShadowCaster, Transform::from_translation(at), ChildOf(root)));
            }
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
/// Stile che usa il tratto.
const INKED: usize = 7;

/// La pelle nera di un oggetto; segue la sua mesh.
#[derive(Component)]
pub struct Line(Entity);
/// Oggetto che non va contornato.
#[derive(Component)]
pub struct Bare;
#[derive(Resource)]
pub struct Nib(pub Handle<Ink>);

/// Ogni oggetto con la nostra pelle ha il suo tratto, con la stessa mesh.
#[allow(clippy::type_complexity)]
pub fn outline(
    mut cmd: Commands,
    nib: Res<Nib>,
    style: Res<Style>,
    new: Query<(Entity, &Mesh3d, Option<&Line>), (With<MeshMaterial3d<Skin>>, Without<Bare>, Changed<Mesh3d>)>,
    mut lines: Query<&mut Visibility, With<MeshMaterial3d<Ink>>>,
) {
    let show = if style.0 == INKED { Visibility::Inherited } else { Visibility::Hidden };
    for (e, mesh, line) in &new {
        if let Some(l) = line {
            cmd.entity(l.0).insert(mesh.clone());
        } else {
            let l = cmd.spawn((mesh.clone(), MeshMaterial3d(nib.0.clone()), NotShadowCaster, show, ChildOf(e))).id();
            cmd.entity(e).insert(Line(l));
        }
    }
    if style.is_changed() {
        lines.iter_mut().for_each(|mut v| *v = show);
    }
}

/// V passa allo stile dopo.
pub fn switch(keys: Res<ButtonInput<KeyCode>>, look: Res<Look>, mut style: ResMut<Style>, mut pen: ResMut<Pen>) {
    if look.grabbed && keys.just_pressed(KeyCode::KeyB) {
        pen.0 = (pen.0 + 1) % PENS.len();
    }
    if look.grabbed && keys.just_pressed(KeyCode::KeyV) {
        let at = ROUND.iter().position(|s| *s == style.0).map_or(0, |i| i + 1);
        style.0 = ROUND[at % ROUND.len()];
    }
}

pub fn wear(
    style: Res<Style>,
    pen: Res<Pen>,
    airs: Res<Airs>,
    mats: Res<Mats>,
    nib: Res<Nib>,
    mut inks: ResMut<Assets<Ink>>,
    mut skins: ResMut<Assets<Skin>>,
    mut skies: ResMut<Assets<Sky>>,
    cam: Single<(&mut DistanceFog, &mut Bloom, &mut EnvironmentMapLight, &mut Finish), With<Cam>>,
    mut lamps: Query<(&Lamp, &mut DirectionalLight, &mut Transform)>,
    mut only: Query<(&Only, &mut Visibility)>,
) {
    if !style.is_changed() && !pen.is_changed() {
        return;
    }
    let mut s = set(style.0);
    if style.0 == INKED {
        let (_, dark, light, fill) = PENS[pen.0];
        s.mood.shade.x = fill;
        if let Some(mut m) = inks.get_mut(&nib.0) {
            *m = Ink { ink: s.finish.ink, pen: vec4(dark, light, 1.0, 0.0), dents: m.dents };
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
    *air = airs.0[style.0].clone();
    *finish = s.finish;
    for (l, mut d, mut t) in &mut lamps {
        let (lux, c, from) = if l.0 == 0 { s.sun } else { s.rim };
        d.illuminance = lux;
        d.color = Color::srgb(c[0], c[1], c[2]);
        *t = Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y);
    }
    if let Some(mut m) = skins.get_mut(&mats.0) {
        m.extension.wear(style.0, s.mood);
    }
    for (_, sky) in skies.iter_mut() {
        sky.haze = Vec3::from(s.haze).extend(style.0 as f32);
    }
    for (o, mut v) in &mut only {
        *v = if o.0.contains(&style.0) { Visibility::Inherited } else { Visibility::Hidden };
    }
}
