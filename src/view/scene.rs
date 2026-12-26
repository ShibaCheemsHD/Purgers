//! La scenografia di ogni mondo: deposito sospeso, zona del turno, campo prova. Si rifà da capo a ogni cambio di mondo.
use super::flow::{Flow, Stage};
use super::skin::{Beam, Plain};
use super::style::{self, Beacon, COLD, Kit, WARM};
use super::{Look, Mats, View, furnish, mesh, skin, tools};
use crate::sim::depot::{self, HALF, HATCH, HATCH_R, Stop, TABLE};
use crate::sim::nest::Kind;
use crate::sim::shift::{DECK, Phase, Zone};
use crate::sim::soil::Soil;
use crate::sim::voxel::{Grid, hash3, mat};
use crate::sim::{ARENA, Arm, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Oggetto che appartiene al mondo di adesso: sparisce con lui.
#[derive(Component)]
pub struct Scene;
/// La zona in miniatura sul tavolo.
#[derive(Component)]
pub struct Mini;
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
    old: Query<Entity, With<Scene>>,
    mut epoch: Local<Option<u32>>,
) {
    if *epoch == Some(view.epoch) {
        return;
    }
    *epoch = Some(view.epoch);
    old.iter().for_each(|e| cmd.entity(e).despawn());
    let sim = &view.sim;
    let mut lamps = vec![];
    if sim.fence.is_some() {
        platform(&mut cmd, &mut meshes, &mats);
        let to = |k: Stop, up: f32| depot::stop(k) + Vec3::Y * up;
        lamps.extend([
            // la botola è il punto più illuminato: è lì che si va
            lamp(HATCH + vec3(0.6, 9.0, 1.2), HATCH, WARM, 34.0e6, true),
            lamp(to(Stop::Map, 8.0) + Vec3::Z, to(Stop::Map, 0.0), COLD, 8.0e6, true),
            lamp(to(Stop::Rack, 7.5) + Vec3::X * 3.0, to(Stop::Rack, 1.2), WARM, 13.0e6, false),
            lamp(to(Stop::Altar, 7.5) - Vec3::X * 3.0, to(Stop::Altar, 0.8), COLD, 11.0e6, false),
            lamp(to(Stop::Range, 7.0) + vec3(-3.0, 0.0, 1.0), to(Stop::Range, 1.0), WARM, 11.0e6, false),
        ]);
    } else if let Some(s) = &sim.shift {
        let z = &s.zone;
        let on = |p: Vec2, up: f32| sim.soil.on(vec3(p.x, 0.0, p.y)) + Vec3::Y * up;
        rocks(&mut cmd, &mut meshes, &mats, &sim.soil, ARENA * 2.0 + 30.0, 1500);
        lamps.push(lamp(on(z.land, 10.0) + vec3(3.0, 0.0, 3.0), on(z.land, 0.0), WARM, 30.0e6, true));
        lamps.push(lamp(on(z.lift, 11.0) + vec3(-5.0, 0.0, 5.0), on(z.lift, 0.0), COLD, 34.0e6, true));
        for (k, (at, turn, _)) in z.yards.iter().enumerate() {
            let side = Quat::from_rotation_y(*turn) * vec3(5.0, 10.5, 5.0);
            let color = if k % 3 == 1 { COLD } else { WARM };
            lamps.push(lamp(on(*at, 0.0) + side, on(*at, 0.0), color, 28.0e6, k % 2 == 0));
        }
        gates(&mut lamps, sim);
        // fuori dal confine, tutto intorno
        let n = 34;
        for k in 0..n {
            let u = (k as f32 + 0.6 * hash3(IVec3::new(k, 0, 0), 71)) / n as f32 * 4.0;
            let along = (u.fract() * 2.0 - 1.0) * (ARENA + 8.0);
            let far = ARENA + 9.0 + 8.0 * hash3(IVec3::new(k, 1, 0), 71);
            let turn = u.floor() * FRAC_PI_2;
            let at = Quat::from_rotation_y(turn) * vec3(along, 0.0, -far);
            let floors = 5 + (6.0 * hash3(IVec3::new(k, 2, 0), 71)) as i32;
            let skew = 0.5 * (hash3(IVec3::new(k, 3, 0), 71) - 0.5);
            style::scaffold(&mut cmd, &kit, &mats, at, turn + skew, floors, k);
        }
        lift(&mut cmd, &mut meshes, &mut beams, &mats, on(z.lift, 0.0));
    } else {
        rocks(&mut cmd, &mut meshes, &mats, &sim.soil, 180.0, 700);
        lamps.extend([
            lamp(vec3(-5.0, 9.5, -7.5), vec3(-3.2, 0.0, 1.0), WARM, 34.0e6, true),
            lamp(vec3(6.0, 10.5, -8.0), vec3(2.6, 0.0, 0.6), [1.0, 0.70, 0.34], 34.0e6, true),
            lamp(vec3(-15.0, 11.0, -15.0), vec3(-12.0, 0.0, -8.0), COLD, 26.0e6, false),
            lamp(vec3(16.0, 11.0, -4.0), vec3(11.0, 0.0, 2.0), COLD, 22.0e6, false),
            lamp(vec3(-2.0, 11.0, 17.0), vec3(-1.0, 0.0, 11.0), WARM, 26.0e6, true),
        ]);
        gates(&mut lamps, sim);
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
            let at = Quat::from_rotation_y(-f32::to_radians(dir)) * Vec3::NEG_Z * far;
            // dove adesso c'è un nido non ci si costruisce
            if !sim.nests.iter().any(|n| n.inside(at) > -9.0) {
                style::scaffold(&mut cmd, &kit, &mats, at, turn, floors, n as i32);
            }
        }
    }
    for b in lamps {
        style::beacon(&mut cmd, &kit, &mut plain, &mut beams, b);
    }
}

fn lamp(at: Vec3, to: Vec3, color: [f32; 3], power: f32, shade: bool) -> Beacon {
    Beacon { at, to, color, power, shade }
}
/// Per ogni nido un faro sull'ingresso, e uno di traverso sopra ciò che sporge da terra.
fn gates(lamps: &mut Vec<Beacon>, sim: &Sim) {
    for (k, n) in sim.nests.iter().enumerate().filter(|n| !n.1.plan.ways.is_empty()) {
        let (p, d) = sim.doorstep(k);
        let side = d.cross(Vec3::Y);
        lamps.push(lamp(p + d * 3.0 + side * 5.0 + Vec3::Y * 9.5, p - d * 6.0, WARM, 34.0e6, false));
        let far = n.at + side * 15.0 - d * 9.0;
        lamps.push(lamp(far.with_y(12.5), n.at.with_y(1.0) - side * 2.0, COLD, 30.0e6, false));
    }
}

/// Sassi sparsi, solo scenografia: niente urti.
fn rocks(cmd: &mut Commands, meshes: &mut Assets<Mesh>, mats: &Mats, soil: &Soil, wide: f32, count: i32) {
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
            mesh::build(&g, false).map(|m| meshes.add(m))
        })
        .collect();
    for i in 0..count {
        let h = |s| hash3(IVec3::new(i, 7, 0), s);
        let at = soil.on(vec3(h(1) - 0.5, 0.0, h(2) - 0.5) * wide);
        // niente sassi appesi alle pareti delle buche
        if soil.slope(at).length() > 0.7 {
            continue;
        }
        // molti piccoli, pochi grandi
        let Some(m) = &shapes[(h(3) * h(3) * 6.0) as usize] else { continue };
        cmd.spawn((
            Scene,
            Mesh3d(m.clone()),
            MeshMaterial3d(mats.0.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(h(4) * TAU)),
        ));
    }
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

fn platform(cmd: &mut Commands, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let mut p: Vec<Pole> = vec![];
    let hole = |x: f32, z: f32| vec2(x - HATCH.x, z - HATCH.z).length() < HATCH_R + 0.14;
    // lastre da un metro; attorno alla botola pezzi piccoli tagliati a misura
    let (nx, nz) = (HALF.x as i32, HALF.z as i32);
    for i in -nx..nx {
        for k in -nz..nz {
            let c = vec3(i as f32 + 0.5, 0.0, k as f32 + 0.5);
            let h = hash3(IVec3::new(i.div_euclid(2), k, 0), 81);
            let m = if h < 0.12 { mat::STEEL } else { mat::IRON };
            if vec2(c.x - HATCH.x, c.z - HATCH.z).length() > HATCH_R + 1.0 {
                p.push(slab(c - Vec3::Y * 0.05, vec3(0.488, 0.05, 0.488), m));
                // viti negli angoli; ogni tanto una lastra è una grata
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    p.push(slab(c + vec3(sx * 0.42, 0.004, sz * 0.42), vec3(0.022, 0.006, 0.022), mat::DARK));
                }
                if hash3(IVec3::new(i, k, 1), 82) < 0.07 {
                    for j in 0..7 {
                        let z = (j as f32 - 3.0) * 0.11;
                        p.push(slab(c + vec3(0.0, 0.002, z), vec3(0.36, 0.006, 0.028), mat::DARK));
                    }
                }
                continue;
            }
            for j in 0..64 {
                let q = c + vec3((j % 8) as f32 - 3.5, 0.0, (j / 8) as f32 - 3.5) * 0.125;
                if !hole(q.x, q.z) {
                    p.push(slab(q - Vec3::Y * 0.05, vec3(0.063, 0.05, 0.063), mat::IRON));
                }
            }
        }
    }
    // frecce di vernice da dove si compare fino alla botola
    for k in 0..4 {
        let z = 3.2 - k as f32 * 1.05;
        for s in [-1.0, 1.0] {
            let tip = vec3(0.0, 0.006, z);
            p.push((tip + vec3(s * 0.55, 0.0, 0.5), tip, vec2(0.09, 0.006), mat::STRIPE));
        }
    }
    // travi sotto e bordo a strisce
    for z in [-HALF.z, -5.9, -0.9, 3.6, HALF.z] {
        p.push((vec3(-HALF.x, -0.4, z), vec3(HALF.x, -0.4, z), vec2(0.12, 0.28), mat::DARK));
    }
    for x in [-HALF.x, -2.6, 2.6, HALF.x] {
        p.push((vec3(x, -0.4, -HALF.z), vec3(x, -0.4, HALF.z), vec2(0.12, 0.28), mat::DARK));
    }
    // parapetto su tre lati
    let rail = |p: &mut Vec<Pole>, a: Vec3, b: Vec3| {
        let n = (a.distance(b) / 2.0).round() as i32;
        for k in 0..=n {
            let c = a.lerp(b, k as f32 / n as f32);
            p.push(tube(c, c + Vec3::Y * 1.1, 0.04, mat::IRON));
        }
        for (y, r, m) in [(1.1, 0.05, mat::STRIPE), (0.6, 0.028, mat::IRON), (0.12, 0.05, mat::IRON)] {
            p.push(tube(a + Vec3::Y * y, b + Vec3::Y * y, r, m));
        }
    };
    let (x, z) = (HALF.x - 0.08, HALF.z - 0.08);
    rail(&mut p, vec3(-x, 0.0, z), vec3(x, 0.0, z));
    rail(&mut p, vec3(-x, 0.0, -z), vec3(-x, 0.0, z));
    rail(&mut p, vec3(x, 0.0, -z), vec3(x, 0.0, z));
    // la parete di fondo: montanti, correnti e pannelli, con due finestre sul vuoto
    let back = -HALF.z - 0.12;
    for k in 0..=8 {
        let x = (k as f32 - 4.0) * HALF.x / 4.0;
        p.push(tube(vec3(x, -0.4, back), vec3(x, 6.4, back), 0.09, mat::DARK));
        if k < 8 && k != 3 && k != 4 {
            let mid = x + HALF.x / 8.0;
            let m = if k % 3 == 1 { mat::CONCRETE } else { mat::IRON };
            for j in 0..5 {
                let y = 0.32 + j as f32 * 0.58;
                p.push(slab(vec3(mid, y, back), vec3(HALF.x / 8.0 - 0.10, 0.275, 0.035), m));
                for s in [-1.0, 1.0] {
                    let at = vec3(mid + s * (HALF.x / 8.0 - 0.18), y, back + 0.04);
                    p.push(slab(at, vec3(0.028, 0.028, 0.012), mat::DARK));
                }
            }
        }
    }
    for y in [3.2, 6.4] {
        p.push(tube(vec3(-HALF.x, y, back), vec3(HALF.x, y, back), 0.11, mat::DARK));
    }
    // tubi lungo la parete, con le fascette, e due cassette elettriche
    for (y, r, m) in [(2.86, 0.075, mat::SUIT), (3.02, 0.045, mat::STEEL), (0.16, 0.06, mat::STEEL)] {
        let z = back + 0.16;
        p.push(tube(vec3(-HALF.x + 0.2, y, z), vec3(HALF.x - 0.2, y, z), r, m));
        for k in 0..14 {
            let x = (k as f32 - 6.5) * 1.55;
            p.push(slab(vec3(x, y, z - 0.02), vec3(0.035, r + 0.022, r + 0.03), mat::DARK));
        }
    }
    for x in [-3.0, 3.0] {
        p.push(slab(vec3(x, 1.5, back + 0.14), vec3(0.24, 0.34, 0.09), mat::STRIPE));
        p.push(slab(vec3(x, 1.5, back + 0.235), vec3(0.19, 0.28, 0.012), mat::DARK));
        p.push(slab(vec3(x + 0.12, 1.5, back + 0.26), vec3(0.018, 0.07, 0.02), mat::STEEL));
        p.push(tube(vec3(x, 1.84, back + 0.14), vec3(x, 2.80, back + 0.14), 0.03, mat::DARK));
    }
    // l'insegna
    let size = 1.42;
    let word = letters("PURGERS");
    let wide = (6.0 * 1.22 + 0.8) * size;
    let from = vec3(-wide * 0.5, 3.75, back + 0.42);
    p.push(slab(vec3(0.0, 4.82, back + 0.12), vec3(wide * 0.5 + 0.5, 1.36, 0.05), mat::DARK));
    let shine: Vec<Pole> = word
        .iter()
        .map(|(a, b)| {
            let along = (*b - *a).normalize() * 0.045;
            let q = |v: Vec2| from + (v * size).extend(0.0);
            (q(*a - along), q(*b + along), Vec2::splat(0.062), mat::HALO)
        })
        .collect();
    // cavi che tengono tutto appeso al buio
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            let c = vec3(sx * HALF.x, 0.0, sz * HALF.z);
            p.push(tube(c - Vec3::Y * 0.6, c + Vec3::Y * 1.3, 0.13, mat::DARK));
            p.push(tube(c + Vec3::Y, c + vec3(-sx * 1.5, 60.0, -sz * 1.0), 0.045, mat::STEEL));
        }
    }
    let skin = MeshMaterial3d(mats.0.clone());
    cmd.spawn((Scene, Mesh3d(meshes.add(mesh::poles(&p))), skin.clone(), Transform::default()));
    // senza tratto nero: su righe così sottili coprirebbe la luce
    let neon = Mesh3d(meshes.add(mesh::poles(&shine)));
    cmd.spawn((Scene, style::Bare, neon, skin.clone(), NotShadowCaster, Transform::default()));
    for x in [-3.2, 3.2] {
        let glow = PointLight { color: Color::srgb(1.0, 0.66, 0.34), intensity: 420_000.0, range: 13.0, ..default() };
        cmd.spawn((Scene, glow, Transform::from_xyz(x, 4.6, back + 2.2)));
    }
    cmd.spawn((Scene, Mesh3d(meshes.add(furnish::all())), skin.clone(), Transform::default()));
    if let Some(m) = mesh::build(&furnish::overall(), false) {
        cmd.spawn((Scene, Mesh3d(meshes.add(m)), skin.clone(), furnish::hanger()));
    }
    for at in furnish::bulkheads() {
        let glow = PointLight { color: Color::srgb(1.0, 0.74, 0.46), intensity: 190_000.0, range: 6.5, ..default() };
        cmd.spawn((Scene, glow, Transform::from_translation(at + vec3(0.0, -0.10, 0.75))));
    }
    // le armi sulla rastrelliera
    let rack = depot::stop(Stop::Rack);
    for (arm, y, z) in [(Arm::Boiler, 2.12, 0.15), (Arm::Punch, 1.55, 0.15), (Arm::Scraper, 1.0, 0.55)] {
        if let Some(m) = mesh::build(&tools::model(arm), false) {
            // il Raschiatoio sta di taglio contro il pannello
            let lean = if arm == Arm::Scraper { FRAC_PI_2 } else { 0.0 };
            let at = Transform::from_translation(rack + vec3(-0.06, y, z)).with_rotation(Quat::from_rotation_z(lean));
            cmd.spawn((Scene, Mesh3d(meshes.add(m)), skin.clone(), at));
        }
    }
    // gli anelli della caduta: metà ferro, metà lampade
    let round = |r: f32, half: Vec2, n: usize, m: &dyn Fn(usize) -> u8| -> Vec<Pole> {
        let at = |k: usize| Quat::from_rotation_y(k as f32 / n as f32 * TAU) * vec3(r, 0.0, 0.0);
        (0..n).map(|k| (at(k), at(k + 1), half, m(k))).collect()
    };
    let mut iron = round(3.6, vec2(0.16, 0.22), 24, &|k| if k % 2 == 0 { mat::STRIPE } else { mat::DARK });
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * FRAC_PI_2) * vec3(3.75, 0.0, 0.0);
        iron.push(tube(q, q - Vec3::Y * STEP, 0.09, mat::IRON));
    }
    let light = round(3.4, vec2(0.05, 0.07), 24, &|_| mat::HALO);
    let kinds = [iron.clone(), iron.into_iter().chain(light).collect()].map(|l| meshes.add(mesh::poles(&l)));
    for k in 0..HOOPS {
        let look = (Mesh3d(kinds[(k % 2) as usize].clone()), skin.clone(), NotShadowCaster);
        cmd.spawn((Scene, Hoop(k), look, Transform::from_translation(HATCH - Vec3::Y * (4.0 + STEP * k as f32))));
    }
}

/// Gli anelli scorrono all'infinito finché dura la caduta.
pub fn hoops(view: Res<View>, flow: Res<Flow>, mut hoops: Query<(&Hoop, &mut Transform)>) {
    let y = if flow.stage == Stage::Drop { view.sim.players[0].pos.y } else { 0.0 };
    // quanti se n'è già lasciati sopra la testa
    let past = ((-y - 20.0) / STEP).floor().max(0.0) as i32;
    for (h, mut t) in &mut hoops {
        let n = past + (h.0 - past).rem_euclid(HOOPS);
        t.translation.y = -4.0 - STEP * n as f32;
    }
}

/// La zona scelta, in miniatura sul tavolo: si rifà quando se ne sceglie un'altra.
pub fn mini(
    mut cmd: Commands,
    view: Res<View>,
    flow: Res<Flow>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Mini>>,
    mut shown: Local<Option<(u32, u32)>>,
) {
    let now = Some((view.epoch, flow.zone.seed));
    if *shown == now {
        return;
    }
    *shown = now;
    old.iter().for_each(|e| cmd.entity(e).despawn());
    if view.sim.fence.is_none() {
        return;
    }
    let at = depot::stop(Stop::Map) + Vec3::Y * TABLE.0;
    cmd.spawn((
        Scene,
        Mini,
        style::Bare,
        Mesh3d(meshes.add(mesh::poles(&model(&flow.zone)))),
        MeshMaterial3d(mats.0.clone()),
        Transform::from_translation(at),
    ));
}
fn model(z: &Zone) -> Vec<Pole> {
    let k = 0.0058;
    let on = |p: Vec2, y: f32| vec3(p.x * k, y, p.y * k);
    let base = 0.045;
    let mut out = vec![slab(Vec3::Y * 0.022, vec3(ARENA * k, 0.022, ARENA * k), mat::EARTH)];
    // un disco: quattro scatole girate
    let disc = |out: &mut Vec<Pole>, c: Vec3, r: f32, high: f32, m: u8| {
        for i in 0..4 {
            let d = Quat::from_rotation_y(i as f32 * PI / 4.0) * Vec3::X * r;
            out.push((c - d, c + d, vec2(r * 0.414, high * 0.5), m));
        }
    };
    for (p, wide, high) in &z.hills {
        for (r, y) in [(0.95, 0.25), (0.65, 0.6), (0.35, 0.95)] {
            let tall = high * k * 2.0 * y;
            disc(&mut out, on(*p, base + tall * 0.5), wide * k * r, tall, mat::CONCRETE);
        }
    }
    for n in &z.nests {
        let plan = n.kind.plan().turn(n.dir);
        let tall = if n.kind == Kind::Ossuary { 0.07 } else { 0.03 };
        for r in &plan.rooms {
            disc(&mut out, on(n.at + r.at, base + tall * 0.5), r.r * k, tall, mat::FLESH);
        }
        for w in &plan.ways {
            let (a, b, _) = plan.span(w);
            let (a, b) = (on(n.at + a, base + 0.012), on(n.at + b, base + 0.012));
            if a.distance(b) > 0.005 {
                out.push((a, b, vec2(w.wide * 0.5 * k, 0.012), mat::MUSCLE));
            }
        }
    }
    for (p, turn, _) in &z.yards {
        for i in 0..4 {
            let off = Quat::from_rotation_y(turn + i as f32 * 1.7) * vec3(0.026, 0.0, 0.0);
            let tall = 0.03 + 0.016 * ((i * 7 + 3) % 4) as f32;
            out.push(slab(on(*p, base + tall * 0.5) + off, vec3(0.013, tall * 0.5, 0.011), mat::STEEL));
        }
    }
    // dove si cade e da dove si riparte
    let land = on(z.land, base);
    disc(&mut out, land + Vec3::Y * 0.006, 0.045, 0.012, mat::STRIPE);
    let lift = on(z.lift, base);
    out.push(tube(lift, lift + Vec3::Y * 0.30, 0.008, mat::HALO));
    disc(&mut out, lift + Vec3::Y * 0.31, 0.022, 0.04, mat::HALO);
    out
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

/// Da dove si guarda il deposito nel menu: la telecamera respira appena.
pub fn vista(t: f32) -> Transform {
    let sway = vec3((t * 0.21).sin() * 0.35, (t * 0.17).sin() * 0.12, 0.0);
    Transform::from_translation(vec3(-0.7, 1.9, 8.9) + sway).looking_at(vec3(-2.0, 2.75, -8.0), Vec3::Y)
}

impl Look {
    /// Da dove si guarda davvero, prove automatiche comprese.
    pub fn eye(&self) -> Vec3 {
        self.fixed.map_or(self.cam, |f| f.0).translation
    }
}
