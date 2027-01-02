//! La zona in miniatura, viva, dentro la vasca sotto il vetro: terra vera (`Zone::shape`), case, alberi, luoghi e nidi, per
//! scegliere dove schiantarsi guardando un paese e non un disegno. Si prepara in sottofondo appena la missione è scelta.
use super::burst::Cloud;
use super::flow::{Flow, Stage};
use super::realm::{self, Piece};
use super::scene::Scene;
use super::smith::Smith;
use super::skin::{Beam, Plain, veil};
use super::{Look, Mats, View, afar, chart, launch, mesh, motion::span, style, thin, trees, ui};
use crate::sim::ARENA;
use crate::sim::depot::DOME;
use crate::sim::flora::Kind;
use crate::sim::meadow::Crop;
use crate::sim::nest::Kind as Lair;
use crate::sim::outpost::Spot;
use crate::sim::places::Place;
use crate::sim::quest::Goal;
use crate::sim::shift::Zone;
use crate::sim::soil::{GRAIN, HALF, PATCHES, Soil};
use crate::sim::voxel::{hash3, mat};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::TAU;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

/// Metri della vasca per ogni metro della zona.
const S: f32 = launch::WIDE / ARENA;
/// Il fondo della miniatura, e fin dove possono salire le cime: il vetro sta a zero.
const LOW: f32 = -1.28;
const TALL: f32 = 0.86;
/// Case e alberi sono più grandi del vero, o dall'alto sarebbero briciole.
const BIG: f32 = 2.7;
/// Punti per lato della terra, e del suo disegno.
const N: usize = 240;
const FINE: u32 = 2048;

struct Model {
    seed: u32,
    land: Mesh,
    paint: Vec<u8>,
    high: Vec<f32>,
    things: Vec<(Piece, Transform)>,
    made: HashMap<Piece, Mesh>,
}
#[derive(Resource, Default)]
pub struct Relief {
    seed: Option<u32>,
    job: Option<Mutex<Receiver<Model>>>,
    root: Option<Entity>,
    high: Vec<f32>,
    /// Quanto è sorta dal fondo.
    up: f32,
    was: f32,
    puff: f32,
}
impl Relief {
    pub fn ready(&self, z: &Zone) -> bool {
        self.seed == Some(z.seed) && self.root.is_some()
    }
    /// Un punto della zona sulla miniatura.
    pub fn on(&self, p: Vec2) -> Vec3 {
        launch::inked(p).with_y(LOW + level(&self.high, p))
    }
}
/// La quota in un punto, tra i nodi della griglia.
fn level(high: &[f32], p: Vec2) -> f32 {
    if high.is_empty() {
        return TALL;
    }
    let q = ((p / ARENA + 1.0) * 0.5 * (N - 1) as f32).clamp(Vec2::ZERO, Vec2::splat(N as f32 - 1.001));
    let (i, f) = (q.as_ivec2(), q.fract());
    let at = |x: i32, y: i32| high[(i.x + x) as usize + (i.y + y) as usize * N];
    (at(0, 0) * (1.0 - f.x) + at(1, 0) * f.x) * (1.0 - f.y) + (at(0, 1) * (1.0 - f.x) + at(1, 1) * f.x) * f.y
}
/// Il vetro su cui si cammina: quando sotto c'è la miniatura sparisce, o la velerebbe.
#[derive(Component)]
pub struct Glass;
#[derive(Component)]
pub enum Part {
    /// Una colonna di luce: dove, quanto è alta e larga, colore. `beam.wesl` la mostra solo sopra il pavimento.
    Pole(Vec2, f32, f32, Vec3),
    /// La carne dei nidi respira.
    Flesh(Transform, f32),
    /// Un pezzo della creatura, quanti metri dietro la testa.
    Beast(f32, f32),
    Dove,
}

fn rnd(k: usize, s: u32) -> f32 {
    hash3(IVec3::new(k as i32, 17, 3), s)
}
fn place(z: &Zone, spot: Spot, k: usize) -> Option<(Piece, f32)> {
    Some(match spot {
        Spot::Yard(n) => (Piece::Made("gru", n as u32 % 2), 1.0),
        Spot::Cistern => (Piece::Made("silo", 1), 0.8),
        Spot::Pod => (Piece::Made("capsula", 0), 1.5),
        Spot::Shrine => (Piece::Made("sepolcro", 0), 1.5),
        Spot::Mast => (Piece::Made("torre", 0), 1.0),
        Spot::Carcass => (Piece::Ribs(k as u32 % 2), 1.0),
        Spot::Gorge => (Piece::Boils(k as u32 % 2), 1.2),
        Spot::Crags => (Piece::Made("trilite", 0), 1.1),
        Spot::Culvert => return None,
        Spot::Only(p) => match p {
            Place::Mill => (Piece::Made("mulino", 0), 1.0),
            Place::Silos => (Piece::Made("elevatore", 0), 1.0),
            Place::Harvester => (Piece::Made("mietitrebbia", 0), 1.3),
            Place::Graves => (Piece::Made("tombe", 0), 1.1),
            Place::Market => (Piece::Made("mercato", 0), 1.0),
            Place::Aqueduct => (Piece::Made("arcate", 0), 1.0),
            Place::Sawmill => (Piece::Made("segheria", 0), 1.0),
            Place::Henge => (Piece::Made("ara", 0), 1.6),
            Place::Hollow => (Piece::Made("cavo", 0), 0.9),
        },
    })
    .filter(|_| !z.nests.is_empty())
}

/// Tutto il lavoro lungo, fuori dal gioco: qualche secondo.
fn sculpt(z: &Zone) -> Model {
    let mut soil = Soil::default();
    let (plan, crop) = z.shape(&mut soil);
    let zone = |i: usize| (i as f32 / (N - 1) as f32 * 2.0 - 1.0) * ARENA;
    let bare = |p: Vec2| soil.bare(vec3(p.x, 0.0, p.y));
    let raw: Vec<f32> = (0..N * N).map(|k| bare(vec2(zone(k % N), zone(k / N)))).collect();
    // oltre la linea la zona sprofonda nel buio: non conta per le misure
    let mut seen: Vec<f32> = (0..N * N).filter(|k| vec2(zone(k % N), zone(k / N)).length() < ARENA * 0.86).map(|k| raw[k]).collect();
    seen.sort_by(f32::total_cmp);
    let (lo, hi) = (seen[seen.len() / 50], *seen.last().unwrap());
    // i dossi si vedono, e le cime più alte si schiacciano piano sotto il vetro; verso l'orlo tutto scende al cerchio d'oro
    let v = (S * 3.4).min(2.2 * TALL / (hi - lo).max(1.0));
    let high: Vec<f32> = (0..N * N)
        .map(|k| {
            let h = (raw[k] - lo) * v;
            let h = if h > 0.0 { TALL * (1.0 - (-h / TALL).exp()) } else { h.max(-0.06) };
            h * (1.0 - span(vec2(zone(k % N), zone(k / N)).length() / ARENA, 0.90, 0.995))
        })
        .collect();
    let on = |p: Vec2| launch::inked(p).with_y(level(&high, p)) - DOME.0.with_y(0.0);

    // la terra
    let mut land = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    let wide = launch::WIDE - 0.04;
    let pos: Vec<[f32; 3]> = (0..N * N)
        .map(|k| {
            let p = vec2(zone(k % N), zone(k / N));
            let q = p.clamp_length_max(ARENA * wide / launch::WIDE);
            on(q).to_array()
        })
        .collect();
    let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] / launch::WIDE * 0.5 + 0.5, p[2] / launch::WIDE * 0.5 + 0.5]).collect();
    let idx: Vec<u32> = (0..(N - 1) * (N - 1))
        .flat_map(|k| {
            let a = (k % (N - 1) + k / (N - 1) * N) as u32;
            let n = N as u32;
            let (x, y) = (k % (N - 1), k / (N - 1));
            let out = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().all(|c| vec2(zone(c.0), zone(c.1)).length() > ARENA);
            if out { vec![] } else { vec![a, a + n, a + n + 1, a, a + n + 1, a + 1] }
        })
        .collect();
    land.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; pos.len()]);
    land.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    land.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    land.insert_indices(Indices::U32(idx));

    // le cose
    let mut things: Vec<(Piece, Transform)> = vec![];
    let mut set = |piece: Piece, p: Vec2, turn: f32, size: f32| {
        if p.length() < ARENA * 0.985 {
            things.push((piece, Transform::from_translation(on(p) - Vec3::Y * 0.008).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(S * BIG * size))));
        }
    };
    let mut trees: Vec<(Vec2, f32, Kind)> = vec![];
    let mut homes: Vec<Vec2> = vec![];
    for (k, i) in plan.items.iter().enumerate() {
        match i.kind {
            Kind::House(_) | Kind::Farm(_) | Kind::Barn(_) => {
                // ingrandite si toccherebbero: nel borgo ne resta una ogni tanto
                if homes.iter().all(|h| h.distance(i.at) > 25.0) {
                    homes.push(i.at);
                    let kind = match i.kind {
                        Kind::House(n) => Kind::House(n % 6),
                        Kind::Farm(n) => Kind::Farm(n % 2),
                        _ => Kind::Farm(1),
                    };
                    set(Piece::Home(kind), i.at, -i.turn, 0.80);
                }
            }
            Kind::Church(_) | Kind::Belfry(_) => set(Piece::Made("campanile", 1), i.at, -i.turn, 1.0),
            Kind::Cypress | Kind::Poplar | Kind::Oak | Kind::Olive | Kind::Fir | Kind::Beech | Kind::Rust | Kind::Elder if trees::has(i.kind) => trees.push((i.at, rnd(k, 1), i.kind)),
            _ => {}
        }
    }
    // gli alberi: sono migliaia, se ne tengono tanti quanti bastano a fare bosco
    let keep = (1500.0 / trees.len().max(1) as f32).min(1.0);
    for (k, (p, r, kind)) in trees.into_iter().enumerate().filter(|(_, t)| t.1 < keep) {
        let seed = (r / keep * 2.0) as u32 % 2;
        set(Piece::Tree(kind, seed), p, rnd(k, 2) * TAU, 0.85 + 0.45 * rnd(k, 3));
    }
    for (k, (at, turn, spot)) in z.yards.iter().enumerate() {
        if let Some((piece, size)) = place(z, *spot, k) {
            set(piece, *at, -*turn, size);
        }
    }

    // il disegno: quello della pianta, acceso, coi campi com'è il grano vero, le ombre dei monti e la carne che si allarga
    let mut px = chart::draw_at(z, FINE);
    let step = 2.0 * ARENA / FINE as f32;
    let nests: Vec<(Vec2, f32)> = z.nests.iter().map(|n| (n.at, n.kind.plan().reach())).collect();
    let sun = vec3(-0.55, 0.62, -0.56).normalize();
    let hands = 4;
    let rows = (FINE as usize).div_ceil(hands);
    std::thread::scope(|s| {
        for (part, out) in px.chunks_mut(rows * FINE as usize * 4).enumerate() {
            let (crop, high, nests) = (&crop, &high, &nests);
            s.spawn(move || {
                for (i, c) in out.chunks_mut(4).enumerate() {
                    let (x, y) = (i % FINE as usize, i / FINE as usize + part * rows);
                    let p = (vec2(x as f32, y as f32) + 0.5) * step - ARENA;
                    let mut v = vec3(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0;
                    let grey = v.element_sum() / 3.0;
                    v = (Vec3::splat(grey) + (v - grey) * 1.55) * 1.75;
                    let cell = ((p + HALF) / GRAIN).as_ivec2();
                    let k = cell.x as usize + cell.y as usize * PATCHES;
                    let gold = match crop.get(k).map(|c| Crop::of(*c)) {
                        Some(Crop::Wheat) => Some(vec3(0.93, 0.63, 0.16)),
                        Some(Crop::Sun) => Some(vec3(0.96, 0.52, 0.10)),
                        Some(Crop::Corn) => Some(vec3(0.42, 0.56, 0.16)),
                        _ => None,
                    };
                    if let Some(g) = gold {
                        v = g * (0.86 + 0.22 * hash3(IVec3::new(x as i32 / 2, y as i32 / 2, 2), 4));
                    }
                    // i monti fanno luce e ombra
                    let d = 5.0;
                    let n = vec3(level(high, p - Vec2::X * d) - level(high, p + Vec2::X * d), 2.0 * d * S, level(high, p - Vec2::Y * d) - level(high, p + Vec2::Y * d)).normalize();
                    let lit = n.dot(sun).max(0.0) / sun.y;
                    v *= 0.34 + 0.72 * lit.powf(1.5);
                    // attorno ai nidi la terra è malata: vene che si diramano, sempre più rade
                    for (at, r) in nests {
                        let q = p - *at;
                        let far = q.length() - r;
                        if far > 150.0 {
                            continue;
                        }
                        let bend = (crate::sim::soil::lump(p / 23.0, 91) - 0.5) * 2.6;
                        let a = q.to_angle() * 7.0 + bend + far * 0.02;
                        let vein = (a.sin().abs() * (q.length() * 0.11)).min(9.0);
                        let fade = (1.0 - far.max(0.0) / 150.0).powf(1.4);
                        v = v.lerp(vec3(0.20, 0.03, 0.035), 0.72 * fade);
                        if vein < 0.9 * fade && far > -4.0 {
                            v = vec3(1.25, 0.16, 0.05) * (0.4 + 0.6 * fade);
                        }
                    }
                    for (o, f) in c.iter_mut().zip(v.to_array()) {
                        *o = (f.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                }
            });
        }
    });
    let mut want: Vec<Piece> = vec![Piece::Ribs(0), Piece::Boils(0), Piece::Boils(1), Piece::Vines(0)];
    let mut had: std::collections::HashSet<Piece> = want.iter().copied().collect();
    want.extend(things.iter().map(|t| t.0).filter(|p| had.insert(*p)));
    // case e alberi sono a centinaia: hanno la forma semplice che si usa da lontano, o sarebbero milioni di triangoli
    let (many, few): (Vec<Piece>, Vec<Piece>) = want.into_iter().partition(|p| matches!(p, Piece::Home(_) | Piece::Tree(..)));
    let mut made: HashMap<Piece, Mesh> = realm::carve(few).into_iter().map(|(p, [_, small])| (p, small)).collect();
    for p in many {
        let m = match p {
            Piece::Home(k) => k.home().and_then(afar::cot),
            Piece::Tree(k, s) => {
                let m = trees::tree(k, s, 5);
                thin::coarse(&m, 1.15, true).map(mesh::pressed)
            }
            _ => None,
        };
        if let Some(m) = m {
            made.insert(p, m);
        }
    }
    Model { seed: z.seed, land, paint: px, high, things, made }
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    mut cmd: Commands,
    flow: Res<Flow>,
    mut relief: ResMut<Relief>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<Plain>>,
    mut beams: ResMut<Assets<Beam>>,
    mut images: ResMut<Assets<Image>>,
) {
    // fuori dalla cattedrale la scena si svuota da sé
    if !matches!(flow.stage, Stage::Depot | Stage::Drop) {
        if relief.root.is_some() {
            *relief = Relief::default();
        }
        return;
    }
    if relief.seed != Some(flow.zone.seed) && relief.job.is_none() && flow.stage == Stage::Depot && (flow.ready() || flow.scope) {
        if let Some(e) = relief.root.take() {
            cmd.entity(e).despawn();
        }
        relief.seed = Some(flow.zone.seed);
        let (tx, rx) = channel();
        let zone = flow.zone.clone();
        std::thread::spawn(move || _ = tx.send(sculpt(&zone)));
        relief.job = Some(Mutex::new(rx));
    }
    // nelle prove a immagini si aspetta
    let got = |j: &Mutex<Receiver<Model>>| { let j = j.lock().unwrap(); if flow.block { j.recv().ok() } else { j.try_recv().ok() } };
    let Some(m) = relief.job.as_ref().and_then(got) else { return };
    relief.job = None;
    if m.seed != flow.zone.seed {
        // nel frattempo si è scelta un'altra missione
        relief.seed = None;
        return;
    }
    let z = &flow.zone;
    relief.high = m.high;
    let root = cmd.spawn((Scene, Transform::from_translation(DOME.0.with_y(LOW)), Visibility::Hidden)).id();
    relief.root = Some(root);
    let map = plain.add(veil(StandardMaterial { unlit: true, base_color: Color::linear_rgb(1.25, 1.25, 1.25), base_color_texture: Some(images.add(ui::sheet(m.paint, FINE))), ..default() }));
    cmd.spawn((Mesh3d(meshes.add(m.land)), MeshMaterial3d(map), NotShadowCaster, Transform::default(), ChildOf(root)));
    let made: HashMap<Piece, Handle<Mesh>> = m.made.into_iter().map(|(p, m)| (p, meshes.add(m))).collect();
    let skin = MeshMaterial3d(mats.0.clone());
    for (p, t) in m.things {
        if let Some(h) = made.get(&p) {
            // le forme semplici hanno le facce doppie: vogliono la materia di chi sta lontano
            let skin = if matches!(p, Piece::Home(_)) { MeshMaterial3d(mats.5.clone()) } else { skin.clone() };
            cmd.spawn((Mesh3d(h.clone()), skin, style::Bare, NotShadowCaster, t, ChildOf(root)));
        }
    }
    let on = |p: Vec2| relief.on(p) - DOME.0.with_y(LOW);
    // i nidi: costole, pustole e viticci stanza per stanza
    for (k, n) in z.nests.iter().enumerate() {
        for (j, r) in n.kind.plan().turn(n.dir).rooms.iter().enumerate() {
            let piece = [Piece::Ribs(0), Piece::Boils(0), Piece::Vines(0), Piece::Boils(1)][if j == 0 { 0 } else { (j + k) % 4 }];
            let size = S * (r.r * 0.36).clamp(2.6, if j == 0 { 10.0 } else { 6.0 });
            let t = Transform::from_translation(on(n.at + r.at)).with_rotation(Quat::from_rotation_y(rnd(j, k as u32) * TAU)).with_scale(Vec3::splat(size));
            if let Some(h) = made.get(&piece) {
                cmd.spawn((Part::Flesh(t, rnd(j, 9)), Mesh3d(h.clone()), skin.clone(), style::Bare, NotShadowCaster, t, ChildOf(root)));
            }
        }
    }
    if !z.route.is_empty() {
        for j in 0..7 {
            let piece = if j % 2 == 0 { Piece::Ribs(0) } else { Piece::Boils(1) };
            if let Some(h) = made.get(&piece) {
                cmd.spawn((Part::Beast(j as f32 * 17.0, S * 5.6 * (1.0 - 0.08 * (j as f32 - 2.0).abs())), Mesh3d(h.clone()), skin.clone(), style::Bare, NotShadowCaster, Transform::default(), ChildOf(root)));
            }
        }
    }
    let (gold, blue, red) = (vec3(1.0, 0.66, 0.20), vec3(0.35, 0.62, 1.0), vec3(1.0, 0.10, 0.04));
    let aim = |n: &crate::sim::shift::Site| z.goal() == Goal::Purge && n.kind == Lair::Womb;
    let poles = z.nests.iter().map(|n| (n.at, n.kind.plan().reach() * S * 0.8, if aim(n) { gold } else { red }));
    let posts = z.stations().into_iter().map(|k| (z.yards[k].0, 0.20, gold));
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24).without_caps());
    for (p, r, c) in poles.chain(posts).chain([(z.lift, 0.16, blue)]).collect::<Vec<_>>() {
        let glow = beams.add(Beam { color: Vec4::ZERO });
        cmd.spawn((Part::Pole(p, if c == red { 2.0 } else { 4.2 }, r, c), Mesh3d(tube.clone()), MeshMaterial3d(glow), NotShadowCaster, Transform::default(), ChildOf(root)));
    }
    let mut rim = Smith::default();
    let w = launch::WIDE;
    let edge = [vec2(w - 0.06, -0.30), vec2(w - 0.06, 0.05), vec2(w, 0.10), vec2(w + 0.16, 0.10), vec2(w + 0.22, 0.04), vec2(w + 0.22, -0.30)];
    rim.turn(Vec3::ZERO, &edge, (0.0, TAU), 120, false, 0.0, mat::GILT);
    for k in 0..48 {
        let d = Quat::from_rotation_y(k as f32 / 48.0 * TAU) * Vec3::Z;
        let long = if k % 12 == 0 { 0.34 } else { 0.10 };
        rim.rod(d * (w + 0.08 - long * 0.5) + Vec3::Y * 0.11, d * (w + 0.08 + long * 0.5) + Vec3::Y * 0.11, if k % 12 == 0 { 0.035 } else { 0.016 }, 8, mat::VERDE);
    }
    cmd.spawn((Mesh3d(meshes.add(rim.done())), skin.clone(), style::Bare, NotShadowCaster, Transform::default(), ChildOf(root)));
    cmd.spawn((Part::Dove, Mesh3d(meshes.add(launch::bird())), skin, style::Bare, NotShadowCaster, Transform::from_scale(Vec3::ZERO), ChildOf(root)));
}

/// La miniatura sorge dal fondo della vasca, respira, e una Colombina piccola fa vedere di continuo dove si cadrà.
#[allow(clippy::type_complexity)]
pub fn run(
    time: Res<Time>,
    flow: Res<Flow>,
    view: Res<View>,
    look: Res<Look>,
    mut relief: ResMut<Relief>,
    mut cloud: ResMut<Cloud>,
    mut beams: ResMut<Assets<Beam>>,
    mut roots: Query<(&mut Transform, &mut Visibility), (Without<Part>, Without<Glass>)>,
    mut glass: Query<&mut Visibility, With<Glass>>,
    mut parts: Query<(&Part, &mut Transform, Option<&MeshMaterial3d<Beam>>)>,
) {
    let (dt, now) = (time.delta_secs().min(0.05), time.elapsed_secs());
    // chi parte se la vede sotto i piedi finché non esce dal tetto
    let on = flow.scope && flow.stage == Stage::Depot && relief.ready(&flow.zone) || relief.up > 0.0 && flow.leaving();
    relief.was = relief.up;
    relief.up = (relief.up + if on { dt / 1.15 } else { -dt / 0.30 }).clamp(0.0, 1.0);
    for mut v in &mut glass {
        v.set_if_neq(if relief.up > 0.3 { Visibility::Hidden } else { Visibility::Inherited });
    }
    let Some((mut root, mut seen)) = relief.root.and_then(|e| roots.get_mut(e).ok()) else { return };
    seen.set_if_neq(if relief.up > 0.0 { Visibility::Visible } else { Visibility::Hidden });
    if relief.up <= 0.0 {
        return;
    }
    // prima si allarga, poi i monti e le case schizzano su e si assestano
    let u = (relief.up - 0.25).max(0.0) / 0.75;
    let high = if on { 1.0 - (-6.5 * u).exp() * (u * 15.0).cos() } else { relief.up };
    root.scale = vec3(1.0, high.max(0.01), 1.0) * vec3(span(relief.up, 0.0, 0.35).max(0.01), 1.0, span(relief.up, 0.0, 0.35).max(0.01));
    if relief.was <= 0.0 && on {
        for k in 0..46 {
            let d = Vec2::from_angle(k as f32 * 2.4) * (k as f32 / 46.0).sqrt() * launch::WIDE * 0.95;
            let v = vec3(d.x, 0.0, d.y) * 0.25 + Vec3::Y * 0.3;
            cloud.smoke((DOME.0 + vec3(d.x, 0.0, d.y)).with_y(-0.55), v, 3.0, 1.1, vec4(0.92, 0.80, 0.56, 0.75));
        }
    }
    let base = DOME.0.with_y(LOW);
    let z = &flow.zone;
    for (part, mut at, glow) in &mut parts {
        match part {
            Part::Pole(p, tall, wide, hue) => {
                let beat = 0.5 + 0.5 * (now * 1.7 + p.x).sin();
                *at = Transform::from_translation(relief.on(*p) - base + Vec3::Y * tall * 0.5).with_scale(vec3(wide * (0.94 + 0.10 * beat), *tall, wide * (0.94 + 0.10 * beat)));
                if let Some(mut b) = glow.and_then(|g| beams.get_mut(&g.0)) {
                    b.color = (*hue * (0.75 + 0.45 * beat) * relief.up).extend(0.0);
                }
            }
            Part::Flesh(t, late) => {
                let k = 1.0 + 0.10 * (now * 2.3 + late * TAU).sin();
                at.scale = t.scale * vec3(2.0 - k, k, 2.0 - k);
            }
            Part::Beast(back, size) => {
                // un giro ogni due minuti: si vede che si muove, e da che parte
                let n = z.route.len() as f32;
                let long = TAU * crate::sim::shift::TRACK.0;
                let s = ((now * 12.0 - back).rem_euclid(long)) / long * n;
                let q = |s: f32| {
                    let s = s.rem_euclid(n);
                    z.route[s as usize % z.route.len()].lerp(z.route[(s as usize + 1) % z.route.len()], s.fract())
                };
                let (a, b) = (q(s), q(s + 0.05));
                let d = (b - a).normalize_or(Vec2::X);
                let hump = 0.05 * (now * 3.0 - back * 0.11).sin();
                *at = Transform::from_translation(relief.on(a) - base + Vec3::Y * hump).with_rotation(Quat::from_rotation_y((-d.x).atan2(-d.y))).with_scale(Vec3::splat(*size));
            }
            Part::Dove => {
                let here = launch::ashore(view.sim.players[0].pos);
                let to = relief.on(here);
                let yaw = Quat::from_rotation_y(look.yaw);
                let from = to.with_y(-0.16) + yaw * vec3(3.6, 0.0, 2.4);
                let way = |k: f32| from.lerp(to, k) + Vec3::Y * 0.9 * (k * (1.0 - k)) * (to.y - from.y).abs();
                let t = (now / 1.9).fract();
                let k = (t / 0.72).min(1.0).powf(1.5);
                let (p, d) = (way(k), (way(k + 0.02) - way(k)).normalize_or(Vec3::NEG_Y));
                let fly = t < 0.72 && relief.up >= 1.0;
                *at = Transform::from_translation(p - base).looking_to(d, Vec3::Y).with_scale(Vec3::splat(if fly { 0.30 } else { 0.0 }));
                if fly {
                    cloud.glow(p - d * 0.25, 0.10, 0.55, vec4(5.0, 2.8, 0.7, 1.0));
                } else if relief.up >= 1.0 && t - dt / 1.9 < 0.72 && t >= 0.72 {
                    cloud.ring(to + Vec3::Y * 0.04, Vec3::Y, 0.95, 0.45, vec4(4.0, 2.2, 0.6, 1.0));
                    cloud.sparks(to + Vec3::Y * 0.05, Vec3::Y, 16, 1.6, 1.2, vec4(6.0, 3.0, 0.8, 1.0));
                }
            }
        }
    }
    // i nidi fumano
    relief.puff += dt;
    if on && relief.up >= 1.0 && relief.puff > 0.16 && !z.nests.is_empty() {
        relief.puff = 0.0;
        let n = &z.nests[(cloud.r() * z.nests.len() as f32) as usize % z.nests.len()];
        let r = n.kind.plan().reach() * 0.5;
        let p = n.at + vec2(cloud.r() - 0.5, cloud.r() - 0.5) * 2.0 * r;
        cloud.smoke(relief.on(p) + Vec3::Y * 0.10, vec3(0.05, 0.16, 0.03), 0.42, 2.2, vec4(0.16, 0.05, 0.05, 0.55));
    }
}

/// Quanto ci mette e quanto pesa: `cargo test zona_in_miniatura -- --ignored --nocapture`.
#[test]
#[ignore]
fn zona_in_miniatura() {
    let t = std::time::Instant::now();
    let m = sculpt(&Zone::roll(5));
    let size: HashMap<Piece, usize> = m.made.iter().map(|(p, v)| (*p, v.indices().map_or(0, |i| i.len()) / 3)).collect();
    let all: usize = m.things.iter().filter_map(|t| size.get(&t.0)).sum();
    let mut by: HashMap<Piece, usize> = HashMap::default();
    m.things.iter().for_each(|t| *by.entry(t.0).or_default() += 1);
    let mut by: Vec<_> = by.into_iter().map(|(p, n)| (n * size.get(&p).unwrap_or(&0), n, p)).collect();
    by.sort_by_key(|b| std::cmp::Reverse(b.0));
    println!("{by:?}");
    println!("{:?}, {} cose di {} tipi, {all} triangoli", t.elapsed(), m.things.len(), m.made.len());
    let mut out = format!("P6 {FINE} {FINE} 255\n").into_bytes();
    out.extend(m.paint.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
    std::fs::write("/tmp/miniatura.ppm", out).unwrap();
}
