//! La scenografia di ogni mondo: deposito sospeso, zona del turno, campo prova. Si rifà da capo a ogni cambio di mondo.
use super::day::Skies;
use super::flow::{Flow, Stage};
use super::skin::{Beam, Plain};
use super::style::{self, Beacon, COLD, Kit, WARM};
use super::{Look, Mats, View, duomo, furnish, mesh, skin, suit, tools};
use crate::sim::depot::{self, BAYS, DOME, FONT, Stop};
use crate::sim::nest::Kind;
use crate::sim::outpost::Spot;
use crate::sim::shift::{DECK, Phase, Zone};
use crate::sim::soil::Soil;
use crate::sim::voxel::{Grid, hash3, mat};
use crate::sim::{ARENA, Arm};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Oggetto che appartiene al mondo di adesso: sparisce con lui.
#[derive(Component)]
pub struct Scene;
/// Anelli lungo la caduta, dal più alto.
#[derive(Component)]
pub struct Hoop(i32);
/// La piattaforma del montacarichi e la colonna di luce che la segnala.
#[derive(Component)]
pub struct Deck;
#[derive(Component)]
pub struct Signal;

const HOOPS: i32 = 16;
const STEP: f32 = 8.0;

type Pole = (Vec3, Vec3, Vec2, u8);
/// Un parallelepipedo in piano: centro, mezze misure.
fn slab(c: Vec3, half: Vec3, m: u8) -> Pole {
    (c - Vec3::X * half.x, c + Vec3::X * half.x, vec2(half.z, half.y), m)
}
fn tube(a: Vec3, b: Vec3, r: f32, m: u8) -> Pole {
    (a, b, Vec2::splat(r), m)
}

#[allow(clippy::too_many_arguments)]
pub fn dress(
    mut cmd: Commands,
    view: Res<View>,
    mats: Res<Mats>,
    kit: Res<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<Plain>>,
    mut beams: ResMut<Assets<Beam>>,
    mut glass: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<Scene>>,
    mut epoch: Local<Option<u32>>,
) {
    if *epoch == Some(view.epoch) {
        return;
    }
    *epoch = Some(view.epoch);
    old.iter().for_each(|e| cmd.entity(e).despawn());
    cmd.insert_resource(Rocks::default());
    let sim = &view.sim;
    let mut lamps = vec![];
    if sim.fence.is_some() {
        cathedral(&mut cmd, &mut meshes, &mut beams, &mut plain, &mut images, &mats);
        // il vetro su cui si cammina: appena un velo, che prende la luce
        let pane = glass.add(StandardMaterial {
            base_color: Color::srgba(0.80, 0.92, 1.0, 0.030),
            perceptual_roughness: 0.25,
            reflectance: 0.3,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let size = depot::BASIN * 2.0;
        cmd.spawn((Scene, super::relief::Glass, Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x, size.y))), MeshMaterial3d(pane), NotShadowCaster, Transform::from_translation(DOME.0 - Vec3::Y * 0.01)));
        // il raggio che fa gli angeli: la luce più forte di tutte cade sull'altare
        let high = duomo::FONT_WALL + 11.5;
        lamps.push(lamp(FONT.0 + Vec3::Y * high, FONT.0, WARM, 105.0e6, true));
    } else if let Some(s) = &sim.shift {
        let z = &s.zone;
        let on = |p: Vec2, up: f32| sim.soil.on(vec3(p.x, 0.0, p.y)) + Vec3::Y * up;
        rocks(&mut cmd, &mut meshes, &sim.soil, ARENA * 2.0 + 30.0, 4200);
        // di giorno la luce è quella del cielo; di notte restano accesi solo i posti da ritrovare
        let mut dusk = |at, to, color, power| lamps.push(Beacon { dusk: true, ..lamp(at, to, color, power, true) });
        dusk(on(z.land, 10.0) + vec3(3.0, 0.0, 3.0), on(z.land, 0.0), WARM, 22.0e6);
        dusk(on(z.lift, 11.0) + vec3(-5.0, 0.0, 5.0), on(z.lift, 0.0), COLD, 26.0e6);
        for (at, turn, _) in z.yards.iter().filter(|y| y.2 == Spot::Mast) {
            let side = Quat::from_rotation_y(*turn) * vec3(6.0, 13.0, 6.0);
            dusk(on(*at, 0.0) + side, on(*at, 0.0), WARM, 44.0e6);
        }
        lift(&mut cmd, &mut meshes, &mut beams, &mats, on(z.lift, 0.0));
    } else {
        rocks(&mut cmd, &mut meshes, &sim.soil, 180.0, 700);
    }
    for b in lamps {
        style::beacon(&mut cmd, &kit, &mut plain, &mut beams, b);
    }
}

fn lamp(at: Vec3, to: Vec3, color: [f32; 3], power: f32, shade: bool) -> Beacon {
    Beacon { at, to, color, power, shade, dusk: false }
}
/// I sassi della zona: le forme, ognuna in tre versioni, e dove sta ogni sasso. Esistono solo quelli attorno a chi guarda.
#[derive(Resource, Default)]
pub struct Rocks {
    shapes: Vec<Option<[Handle<Mesh>; 3]>>,
    all: Vec<(usize, Transform)>,
    /// I vicini: quale versione, quale oggetto.
    near: HashMap<usize, (usize, Entity)>,
    /// Da dove li ho scelti.
    eye: Option<Vec3>,
    /// Quanti scavi c'erano allora.
    cuts: usize,
}
/// Fin dove si vede ogni versione dei sassi.
const PEBBLE: [f32; 3] = [9.0, 26.0, 110.0];

/// Tiene in scena solo i sassi vicini, ognuno nella versione giusta.
pub fn pebbles(mut cmd: Commands, view: Res<View>, look: Res<Look>, mats: Res<Mats>, mut rocks: ResMut<Rocks>) {
    let eye = look.eye();
    let cuts = view.sim.soil.cuts.len();
    if rocks.all.is_empty() || rocks.cuts == cuts && rocks.eye.is_some_and(|e| e.distance(eye) < 1.5) {
        return;
    }
    let rocks = &mut *rocks;
    (rocks.eye, rocks.cuts) = (Some(eye), cuts);
    for (i, (shape, at)) in rocks.all.iter().enumerate() {
        let d = at.translation.distance(eye);
        let was = rocks.near.get(&i).copied();
        // chi aveva la terra sotto e non ce l'ha più è saltato via con lei
        let gone = d < PEBBLE[2] && (view.sim.soil.bare(at.translation) - at.translation.y).abs() > 0.12;
        let Some(k) = PEBBLE.iter().position(|r| d < *r).filter(|_| !gone) else {
            if let Some((_, e)) = was {
                cmd.entity(e).despawn();
                rocks.near.remove(&i);
            }
            continue;
        };
        if was.is_some_and(|w| w.0 == k) {
            continue;
        }
        let Some(m) = &rocks.shapes[*shape] else { continue };
        let e = was.map_or_else(|| cmd.spawn((Scene, MeshMaterial3d(mats.0.clone()), *at)).id(), |w| w.1);
        cmd.entity(e).insert((Mesh3d(m[k].clone()), style::Stroke(d < style::REACH)));
        if k == 2 {
            cmd.entity(e).insert(NotShadowCaster);
        } else {
            cmd.entity(e).remove::<NotShadowCaster>();
        }
        rocks.near.insert(i, (k, e));
    }
}

/// Sassi sparsi, solo scenografia: niente urti.
fn rocks(cmd: &mut Commands, meshes: &mut Assets<Mesh>, soil: &Soil, wide: f32, count: i32) {
    let shapes: Vec<_> = (0..6u32)
        .map(|k| {
            let r = 0.10 + 0.05 * k as f32;
            // spaccato: tante facce piane, ognuna col suo taglio, e uno spigolo appena consumato
            let cuts: Vec<(Vec3, f32)> = (0..15)
                .map(|i| {
                    let h = |s| hash3(IVec3::new(i, k as i32, 4), s);
                    let y = 1.0 - (i as f32 + 0.5) / 7.5 * 0.8;
                    let a = i as f32 * 2.4 + h(1);
                    let flat = (1.0 - y * y).max(0.0).sqrt();
                    (vec3(a.cos() * flat, y, a.sin() * flat), r * (0.62 + 0.30 * h(2)))
                })
                .collect();
            let g = Grid::sculpt(vec3(-r, -0.06, -r) * 1.1, Vec3::splat(r * 1.1), 0.03, |p| {
                let q = p / vec3(1.0, 0.75, 0.85);
                let d = cuts.iter().map(|(n, w)| q.dot(*n) - w).fold(-9.0, f32::max) * 0.75;
                (if d < 0.0 { skin::ROCK } else { 0 }, d)
            });
            // sono centinaia: da pieni pesano più dei nidi, e da qualche metro la versione ridotta è identica
            mesh::build(&g, false).map(|m| {
                let less = super::thin::thin(&m, g.size).map(|m| m.map(|m| meshes.add(m)));
                let all = std::iter::once(Some(meshes.add(m))).chain(less);
                let all = super::thin::Coat(std::array::from_fn(|k| all.clone().nth(k).flatten()));
                [0, 2, 3].map(|k| all.at(k))
            })
        })
        .collect();
    let mut all = vec![];
    for i in 0..count {
        let h = |s| hash3(IVec3::new(i, 7, 0), s);
        let at = soil.on(vec3(h(1) - 0.5, 0.0, h(2) - 0.5) * wide);
        // niente sassi appesi alle pareti delle buche
        if soil.slope(at).length() > 0.7 {
            continue;
        }
        // molti piccoli, pochi grandi
        let at = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(h(4) * TAU));
        all.push(((h(3) * h(3) * 6.0) as usize, at));
    }
    cmd.insert_resource(Rocks { shapes, all, ..default() });
}

// --------------------------------------------------------------------- deposito

/// Le lettere dell'insegna come tratti in una casella larga 0,8 e alta 1,5.
fn letters(word: &str) -> Vec<(Vec2, Vec2)> {
    let (l, r, b, m, t) = (0.0, 0.8, 0.0, 0.75, 1.5);
    let mut out = vec![];
    for (k, c) in word.chars().enumerate() {
        let list: &[[f32; 4]] = match c {
            'P' => &[[l, b, l, t], [l, t, r, t], [r, t, r, m], [r, m, l, m]],
            'U' => &[[l, t, l, b], [l, b, r, b], [r, b, r, t]],
            'R' => &[[l, b, l, t], [l, t, r, t], [r, t, r, m], [r, m, l, m], [0.32, m, r, b]],
            'G' => &[[r, t, l, t], [l, t, l, b], [l, b, r, b], [r, b, r, 0.66], [r, 0.66, 0.42, 0.66]],
            'E' => &[[r, t, l, t], [l, t, l, b], [l, b, r, b], [l, m, 0.62, m]],
            'S' => &[[r, t, l, t], [l, t, l, m], [l, m, r, m], [r, m, r, b], [r, b, l, b]],
            _ => &[],
        };
        let x = k as f32 * 1.22;
        out.extend(list.iter().map(|s| (vec2(s[0] + x, s[1]), vec2(s[2] + x, s[3]))));
    }
    out
}

/// Uno spicchio della cupola, col suo costolone.
#[derive(Component)]
pub struct Petal(pub usize);

/// La cattedrale: i muri di `duomo.rs`, gli arredi, l'insegna sopra il portale e le luci.
fn cathedral(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>, plain: &mut Assets<Plain>, images: &mut Assets<Image>, mats: &Mats) {
    let skin = MeshMaterial3d(mats.0.clone());
    for m in duomo::all() {
        cmd.spawn((Scene, Mesh3d(meshes.add(m)), skin.clone(), Transform::default()));
    }
    // le statue stanno cento metri sopra nella loro forma: così la pietra sa di essere un blocco solo, senza fughe
    let raised = duomo::statues().translated_by(Vec3::Y * 100.0);
    cmd.spawn((Scene, Mesh3d(meshes.add(raised)), skin.clone(), Transform::from_xyz(0.0, -100.0, 0.0)));
    // la cupola: otto spicchi con l'affresco, ognuno per conto suo perché alla partenza si aprono
    let wall = plain.add(super::skin::veil(StandardMaterial {
        base_color_texture: Some(images.add(super::ui::painting(include_bytes!("../../assets/affresco.png"), false))),
        perceptual_roughness: 0.95,
        reflectance: 0.1,
        cull_mode: None,
        double_sided: true,
        ..default()
    }));
    for k in 0..8 {
        let [sheet, rib] = duomo::petal(k);
        cmd.spawn((Scene, Petal(k), Mesh3d(meshes.add(sheet)), MeshMaterial3d(wall.clone()), Transform::default()));
        cmd.spawn((Scene, Petal(k), Mesh3d(meshes.add(rib)), skin.clone(), Transform::default()));
    }
    // l'insegna, sopra il portale del battistero
    let size = 0.62;
    let wide = (6.0 * 1.22 + 0.8) * size;
    let from = vec3(-wide * 0.5, 8.86, FONT.0.z - FONT.1 + 1.24);
    let shine: Vec<Pole> = letters("PURGERS")
        .iter()
        .map(|(a, b)| {
            let along = (*b - *a).normalize() * 0.02;
            let q = |v: Vec2| from + (v * size).extend(0.0);
            (q(*a - along), q(*b + along), Vec2::splat(0.030), mat::HALO)
        })
        .collect();
    // senza tratto nero: su righe così sottili coprirebbe la luce
    let neon = Mesh3d(meshes.add(mesh::poles(&shine)));
    cmd.spawn((Scene, style::Bare, neon, skin.clone(), NotShadowCaster, Transform::default()));
    // penombra: poche candele in basso, il giorno solo dove una finestra lo lascia entrare
    let (candle, day, blue) = (vec3(1.0, 0.58, 0.26), vec3(1.0, 0.86, 0.64), vec3(0.62, 0.76, 1.0));
    let mut glow = |at: Vec3, c: Vec3, power: f32, range: f32| {
        let light = PointLight { color: Color::linear_rgb(c.x, c.y, c.z), intensity: power, range, radius: 0.1, ..default() };
        cmd.spawn((Scene, light, Transform::from_translation(at)));
    };
    for x in [-1.0, 1.0] {
        glow(FONT.0 + vec3(x * 5.6, 2.4, 0.8), candle, 900_000.0, 10.0);
    }
    // i mosaici del battistero: un lume in alto, nascosto dal lampadario
    glow(FONT.0 + Vec3::Y * 12.2, day, 9_000_000.0, 19.0);
    for z in BAYS {
        glow(vec3(0.0, 6.9, z), candle, 1_500_000.0, 15.0);
        for x in [-1.0, 1.0] {
            glow(vec3(x * 10.6, 3.6, z), candle, 1_300_000.0, 9.0);
        }
    }
    for k in 0..4 {
        let t = (k as f32 + 0.5) * FRAC_PI_2;
        glow(DOME.0 + vec3(t.sin() * 14.5, 4.0, t.cos() * 14.5), candle, 2_600_000.0, 16.0);
    }
    // la cupola si vede sempre: la luce che entra dagli occhi del tamburo la bagna dal basso
    glow(DOME.0 + Vec3::Y * 31.0, day, 21_000_000.0, 32.0);
    let mut sun = |from: Vec3, to: Vec3, c: Vec3, power: f32, wide: f32| {
        let light = SpotLight {
            color: Color::linear_rgb(c.x, c.y, c.z),
            intensity: power,
            range: from.distance(to) + 14.0,
            radius: 0.4,
            inner_angle: wide * 0.72,
            outer_angle: wide,
            ..default()
        };
        cmd.spawn((Scene, style::Shady, light, super::lit(), Transform::from_translation(from).looking_at(to, Vec3::X)));
    };
    // il sole di levante: dagli occhi alti della navata, e dal tamburo sulla mappa
    for z in [BAYS[0], BAYS[2]] {
        sun(vec3(depot::AISLE - 0.5, 14.2, z), vec3(-4.6, 1.5, z - 3.0), day, 70.0e6, 0.34);
    }
    sun(DOME.0 + vec3(0.0, duomo::SPRING + duomo::rise() - 1.0, 0.0), DOME.0, blue, 95.0e6, 0.13);
    super::club::build(cmd, meshes, beams, plain, images, mats);
    super::birth::build(cmd, meshes, beams);
    super::launch::build(cmd, meshes, beams, plain, images, mats);
    cmd.spawn((Scene, Mesh3d(meshes.add(furnish::all())), skin.clone(), Transform::default()));
    if let Some(m) = mesh::build(&furnish::overall(), false) {
        cmd.spawn((Scene, Mesh3d(meshes.add(m)), skin.clone(), furnish::hanger()));
    }
    // le armi sulla rastrelliera
    let rack = depot::stop(Stop::Rack);
    for (arm, y, z) in [(Arm::Boiler, 2.12, 0.15), (Arm::Punch, 1.55, 0.15), (Arm::Scraper, 1.0, 0.55)] {
        for m in (0..tools::PARTS).filter(|k| arm != Arm::Punch || *k < 4).filter_map(|k| tools::made(arm, k)) {
            // il Raschiatoio sta di taglio contro il pannello
            let lean = if arm == Arm::Scraper { FRAC_PI_2 } else { 0.0 };
            let at = Transform::from_translation(rack + vec3(-0.06, y, z)).with_rotation(Quat::from_rotation_z(lean));
            cmd.spawn((Scene, Mesh3d(meshes.add(m)), skin.clone(), at));
        }
    }
    // l'armatura di adesso, vuota, sul primo piedistallo
    use super::angel::Limb;
    let stand = duomo::PLINTHS[0] + Vec3::Y * (0.78 - suit::WAIST + 0.12);
    let root = cmd.spawn((Scene, Transform::from_translation(stand).with_rotation(Quat::from_rotation_y(FRAC_PI_2)), Visibility::default())).id();
    let body = Vec3::Y * suit::WAIST;
    for (l, at) in super::angel::LIMBS {
        let at = match l {
            Limb::Body | Limb::Waist | Limb::Hips => at,
            Limb::Head | Limb::PadL | Limb::PadR | Limb::Halo | Limb::Rim => at + body,
            Limb::TassetL | Limb::TassetR | Limb::ApronL | Limb::ApronR => at + Vec3::Y * (suit::WAIST - suit::PELVIS),
            _ => continue,
        };
        if let Some(m) = suit::made(l) {
            cmd.spawn((Mesh3d(meshes.add(m)), skin.clone(), Transform::from_translation(at), ChildOf(root)));
        }
    }
    // il raggio sacro: un fascio largo e uno stretto dentro
    for (r, k) in [(1.35, 0.24), (0.55, 0.50)] {
        let tube = meshes.add(Cylinder::new(r, 1.0).mesh().resolution(32).without_caps());
        let high = duomo::FONT_WALL + 11.0;
        cmd.spawn((
            Scene,
            Mesh3d(tube),
            MeshMaterial3d(beams.add(Beam { color: vec4(1.0, 0.86, 0.55, 0.0) * k })),
            NotShadowCaster,
            Transform::from_translation(FONT.0 + Vec3::Y * high * 0.5).with_scale(vec3(1.0, high, 1.0)),
        ));
    }
    // il giorno che entra di sbieco dalle finestre di levante, e dall'occhio della cupola
    let mut shaft = |from: Vec3, to: Vec3, r: f32, k: f32| {
        let tube = meshes.add(Cylinder::new(r, 1.0).mesh().resolution(24).without_caps());
        let t = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (from - to).normalize()));
        let glow = beams.add(Beam { color: vec4(1.0, 0.84, 0.56, 0.0) * k });
        cmd.spawn((Scene, Mesh3d(tube), MeshMaterial3d(glow), NotShadowCaster, t.with_scale(vec3(1.0, from.distance(to), 1.0))));
    };
    for z in BAYS {
        shaft(vec3(depot::AISLE, 14.2, z), vec3(-3.4, 0.0, z - 3.0), 1.45, 0.085);
    }
    for k in 1..4 {
        let t = k as f32 * TAU / 8.0;
        let out = vec3(t.sin(), 0.0, t.cos());
        shaft(DOME.0 + out * 18.8 + Vec3::Y * 18.0, DOME.0 - out * 4.0, 1.9, 0.06);
    }
    shaft(DOME.0 + Vec3::Y * (duomo::SPRING + duomo::rise()), DOME.0 - Vec3::Y, 2.4, 0.07);
    // gli anelli della caduta: metà bronzo, metà luce
    let round = |r: f32, half: Vec2, n: usize, m: &dyn Fn(usize) -> u8| -> Vec<Pole> {
        let at = |k: usize| Quat::from_rotation_y(k as f32 / n as f32 * TAU) * vec3(r, 0.0, 0.0);
        (0..n).map(|k| (at(k), at(k + 1), half, m(k))).collect()
    };
    let gold = round(3.6, vec2(0.16, 0.22), 24, &|k| if k % 2 == 0 { mat::GILT } else { mat::MARBLE });
    let light = round(3.4, vec2(0.05, 0.07), 24, &|_| mat::HALO);
    let kinds = [gold.clone(), gold.into_iter().chain(light).collect()].map(|l| meshes.add(mesh::poles(&l)));
    for k in 0..HOOPS {
        let look = (Mesh3d(kinds[(k % 2) as usize].clone()), skin.clone(), NotShadowCaster);
        cmd.spawn((Scene, Hoop(k), look, Transform::from_translation(DOME.0 - Vec3::Y * (DEEP + STEP * k as f32))));
    }
}
/// Da dove cominciano gli anelli sopra la cupola.
const UP: f32 = 90.0;
/// Quanto sotto la mappa comincia la caduta.
pub const DEEP: f32 = 16.0;

/// Gli anelli scorrono all'infinito finché dura la caduta.
pub fn hoops(view: Res<View>, flow: Res<Flow>, mut hoops: Query<(&Hoop, &mut Transform)>) {
    if flow.stage == Stage::Drop && !flow.range {
        // si parte dal tetto: gli anelli si infilano salendo, il primo appena fuori dalla cupola
        let gone = ((view.sim.players[0].pos.y - UP - 12.0) / STEP).floor().max(0.0) as i32;
        for (h, mut t) in &mut hoops {
            t.translation.y = UP + STEP * (gone + (h.0 - gone).rem_euclid(HOOPS)) as f32;
        }
        return;
    }
    let y = 0.0f32;
    // quanti se n'è già lasciati sopra la testa
    let past = ((-y - DEEP - 16.0) / STEP).floor().max(0.0) as i32;
    for (h, mut t) in &mut hoops {
        let n = past + (h.0 - past).rem_euclid(HOOPS);
        t.translation.y = -DEEP - STEP * n as f32;
    }
}

// ----------------------------------------------------------------- montacarichi

fn lift(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>, mats: &Mats, at: Vec3) {
    let skin = MeshMaterial3d(mats.0.clone());
    // la piazzola: cornice a strisce e il quadro con la leva
    let mut pad: Vec<Pole> = vec![];
    let r = DECK + 0.45;
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
        for k in 0..8 {
            let x = |k: f32| (k / 8.0 * 2.0 - 1.0) * r;
            let m = if k % 2 == 0 { mat::STRIPE } else { mat::DARK };
            pad.push((q * vec3(x(k as f32), 0.03, r), q * vec3(x(k as f32 + 1.0), 0.03, r), vec2(0.16, 0.05), m));
        }
        let c = q * vec3(r, 0.0, r);
        pad.push(tube(c, c + Vec3::Y * 1.3, 0.07, mat::DARK));
        pad.push(tube(c + Vec3::Y * 1.3, c + Vec3::Y * 1.5, 0.09, mat::HALO));
    }
    let c = vec3(r + 0.9, 0.0, 0.0);
    pad.push(tube(c, c + Vec3::Y * 1.05, 0.08, mat::DARK));
    pad.push(slab(c + Vec3::Y * 1.2, vec3(0.11, 0.22, 0.28), mat::STRIPE));
    pad.push(tube(c + vec3(-0.12, 1.2, 0.1), c + vec3(-0.34, 1.42, 0.1), 0.025, mat::STEEL));
    pad.push(tube(c + vec3(-0.34, 1.40, 0.1), c + vec3(-0.34, 1.50, 0.1), 0.05, mat::HALO));
    let still = Transform::from_translation(at);
    cmd.spawn((Scene, Mesh3d(meshes.add(mesh::poles(&pad))), skin.clone(), still));
    // la piattaforma: assi, telaio, quattro funi che salgono al buio
    let mut deck: Vec<Pole> = vec![];
    for k in 0..7 {
        let x = (k as f32 - 3.0) * DECK * 2.0 / 7.0;
        deck.push((vec3(x, -0.04, -DECK), vec3(x, -0.04, DECK), vec2(DECK / 7.0 - 0.012, 0.03), mat::WOOD_Z));
    }
    for s in [-1.0, 1.0] {
        deck.push((vec3(-DECK, -0.09, s * DECK), vec3(DECK, -0.09, s * DECK), vec2(0.07, 0.10), mat::STEEL));
        deck.push((vec3(s * DECK, -0.09, -DECK), vec3(s * DECK, -0.09, DECK), vec2(0.07, 0.10), mat::STEEL));
        for t in [-1.0, 1.0] {
            let c = vec3(s * DECK, 0.0, t * DECK);
            let top = vec3(0.0, 5.2, 0.0);
            deck.push(tube(c, c + Vec3::Y * 1.05, 0.05, mat::IRON));
            deck.push(tube(c + Vec3::Y, top, 0.025, mat::STEEL));
        }
        deck.push(tube(vec3(s * DECK, 1.05, -DECK), vec3(s * DECK, 1.05, DECK), 0.04, mat::STRIPE));
    }
    deck.push(slab(Vec3::Y * 5.3, vec3(0.16, 0.22, 0.16), mat::DARK));
    deck.push(tube(Vec3::Y * 5.4, Vec3::Y * 70.0, 0.045, mat::STEEL));
    let mesh = Mesh3d(meshes.add(mesh::poles(&deck)));
    cmd.spawn((Scene, Deck, mesh, skin, still, Visibility::Hidden));
    // la colonna di luce, da vedere da lontano
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(32).without_caps());
    cmd.spawn((
        Scene,
        Signal,
        Mesh3d(tube),
        MeshMaterial3d(beams.add(Beam { color: Vec4::ZERO })),
        NotShadowCaster,
        Transform::from_translation(at + Vec3::Y * 30.0).with_scale(vec3(1.0, 60.0, 1.0)),
    ));
}

#[allow(clippy::type_complexity)]
pub fn ride(
    view: Res<View>,
    time: Res<Time>,
    mut beams: ResMut<Assets<Beam>>,
    mut deck: Query<(&mut Transform, &mut Visibility), (With<Deck>, Without<Signal>)>,
    mut signal: Query<(&mut Transform, &MeshMaterial3d<Beam>), With<Signal>>,
    // passo, quota di prima, quota di adesso
    mut was: Local<(u32, f32, f32)>,
) {
    let Some(s) = &view.sim.shift else { return };
    let tick = view.sim.tick as u32;
    if was.0 != tick {
        *was = (tick, was.2, s.deck());
    }
    let ground = view.sim.soil.at(vec3(s.zone.lift.x, 0.0, s.zone.lift.y));
    // mentre sale segue i piedi di chi c'è sopra, e non trema
    let up = if s.riding() {
        let p = &view.sim.players[0];
        p.prev.y.lerp(p.pos.y, view.alpha) - ground
    } else {
        was.1.lerp(was.2, view.alpha)
    };
    for (mut t, mut v) in &mut deck {
        t.translation.y = ground + up + 0.02;
        v.set_if_neq(if up < 150.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (mut t, m) in &mut signal {
        let beat = 0.75 + 0.25 * (time.elapsed_secs() * 5.0).sin();
        let (color, wide) = match s.phase {
            Phase::Work => (vec4(0.45, 0.95, 1.0, 0.0) * 0.16, 0.7),
            Phase::Called(_) => (vec4(1.0, 0.55, 0.15, 0.0) * 0.5 * beat, 1.1),
            Phase::Here(_) => (vec4(1.0, 0.85, 0.5, 0.0) * 0.5, 1.6),
            _ => (Vec4::ZERO, 0.1),
        };
        (t.scale.x, t.scale.z) = (wide, wide);
        if let Some(mut b) = beams.get_mut(&m.0) {
            b.color = color;
        }
    }
}

/// Da dove si guarda la cattedrale nel menu: l'altare col raggio, e dietro il portale la navata. La telecamera respira appena.
pub fn vista(t: f32) -> Transform {
    let sway = vec3((t * 0.21).sin() * 0.25, (t * 0.17).sin() * 0.10, 0.0);
    Transform::from_translation(vec3(1.7, 1.6, 31.2) + sway).looking_at(vec3(-1.3, 5.4, 15.0), Vec3::Y)
}

impl Look {
    /// Da dove si guarda davvero, prove automatiche comprese.
    pub fn eye(&self) -> Vec3 {
        self.fixed.map_or(self.cam, |f| f.0).translation
    }
}
