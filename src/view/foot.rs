//! Il piede di ciò che sta in piedi: dove un muro o un tronco entra nel terreno la terra si rialza, si raccolgono pietre
//! cadute, calcinacci e cocci, e dagli alberi escono radici che seguono il pendio vero. Solo da guardare, niente urti.
use super::mesh::Buf;
use super::real::{BARK, Dice, Work};
use super::skin::{GROUND, Skin};
use super::{Look, Mats, View, dress, style};
use crate::sim::World as Sim;
use crate::sim::prop::Prop;
use crate::sim::soil::{Soil, lump};
use crate::sim::voxel::mat;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::platform::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Metri dal bordo della struttura entro cui il piede si vede, e quanto più in là si toglie.
const NEAR: f32 = 38.0;
const SLACK: f32 = 6.0;
/// Passo del rialzo di terra, e fin dove arriva.
const STEP: f32 = 0.16;
const BANK: f32 = 0.62;

#[derive(Component)]
pub struct Foot;

#[derive(Default)]
pub struct Feet {
    epoch: Option<u32>,
    /// Per ogni struttura: ingombro in pianta e i suoi pezzi in scena.
    done: HashMap<u32, (Vec2, Vec2, Vec<Entity>)>,
    read: usize,
    /// Da dove, quando e su quale elenco si è guardato l'ultima volta cosa manca: niente = c'è ancora da fare.
    seen: Option<(Vec2, f32, u32)>,
}

pub fn update(
    mut cmd: Commands,
    mut view: ResMut<View>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut feet: Local<Feet>,
    old: Query<Entity, With<Foot>>,
) {
    if feet.epoch != Some(view.epoch) {
        *feet = Feet { epoch: Some(view.epoch), read: view.sim.soil.cuts.len(), ..default() };
        old.iter().for_each(|e| cmd.entity(e).despawn());
        for (id, lo, hi, m) in std::mem::take(&mut view.first.feet) {
            let all = m.into_iter().flatten().map(|m| cmd.spawn(shoe(&mats, m)).id()).collect();
            feet.done.insert(id, (lo, hi, all));
        }
    }
    let sim = &view.sim;
    if sim.soil.flat() {
        return;
    }
    let eye = look.eye().xz();
    let feet = &mut *feet;
    // dove si è scavato il piede si rifà sul terreno di adesso
    let cuts = &sim.soil.cuts;
    let new = &cuts[feet.read.min(cuts.len())..];
    feet.read = cuts.len();
    feet.done.retain(|_, (lo, hi, all)| {
        let keep = off(eye, *lo, *hi) < NEAR + SLACK && !new.iter().any(|(a, b)| a.cmplt(*hi).all() && b.cmpgt(*lo).all());
        if !keep {
            all.iter().for_each(|e| cmd.entity(*e).despawn());
        }
        keep
    });
    // passare tutte le strutture della mappa a ogni fotogramma costa: chi corre non consuma prima il margine
    let (now, age) = (sim.time, sim.props.age);
    if let Some((p, t, a)) = feet.seen
        && new.is_empty()
        && a == age
        && p.distance_squared(eye) < 4.0
        && (0.0..0.25).contains(&(now - t))
    {
        return;
    }
    let todo = around(sim, eye, |id| feet.done.contains_key(&id));
    let made = super::load::spell("piedi", &todo, 2.0, |t| make(t.1, &sim.soil));
    feet.seen = (made.len() == todo.len()).then_some((eye, now, age));
    for ((_, p, lo, hi), m) in todo.into_iter().zip(made) {
        let all = m.into_iter().flatten().map(|m| cmd.spawn(shoe(&mats, meshes.add(m))).id()).collect();
        feet.done.insert(p.body.id, (lo, hi, all));
    }
}

fn shoe(mats: &Mats, m: Handle<Mesh>) -> impl Bundle {
    (Foot, Mesh3d(m), MeshMaterial3d::<Skin>(mats.0.clone()), style::Bare, NotShadowCaster, Transform::default())
}
/// Le strutture vicine a cui manca il piede, dalla più vicina: distanza, chi è, ingombro.
pub fn around<'a>(sim: &'a Sim, eye: Vec2, has: impl Fn(u32) -> bool) -> Vec<(f32, &'a Prop, Vec2, Vec2)> {
    if sim.soil.flat() {
        return vec![];
    }
    let near = sim.props.iter().filter(|p| !has(p.body.id)).filter_map(|p| {
        let (lo, hi) = plan(p);
        let d = off(eye, lo, hi);
        (d < NEAR && dress::suited(&p.body.grid).is_some()).then_some((d, p, lo, hi))
    });
    let mut all: Vec<_> = near.collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}
/// Distanza in pianta da un rettangolo.
fn off(p: Vec2, lo: Vec2, hi: Vec2) -> f32 {
    p.distance(p.clamp(lo, hi))
}
/// L'ingombro in pianta, nel mondo, col posto per il piede.
fn plan(p: &Prop) -> (Vec2, Vec2) {
    let g = &p.body.grid;
    let span = g.dims.as_vec3() * g.size;
    let c = (0..4).map(|k| p.body.pose.transform_point(g.origin + span * vec3((k & 1) as f32, 0.0, (k >> 1) as f32)).xz());
    let (lo, hi) = c.fold((Vec2::MAX, Vec2::MIN), |(a, b), c| (a.min(c), b.max(c)));
    (lo - 0.8, hi + 0.8)
}

/// Un punto del contorno: dove la materia esce dal suolo.
struct Edge {
    at: Vec2,
    out: Vec2,
    m: u8,
}

/// La pianta della struttura al livello del suolo: le colonne piene, e il loro contorno.
fn trace(p: &Prop, soil: &Soil) -> (Vec<Vec2>, Vec<Edge>) {
    let g = &p.body.grid;
    let pose = p.body.pose;
    // la prima materia di ogni colonna fra terra e due spanne sopra
    let at = |x: i32, z: i32| -> u8 {
        if x < 0 || z < 0 || x >= g.dims.x || z >= g.dims.z {
            return 0;
        }
        let q = pose.transform_point(g.center(IVec3::new(x, 0, z)));
        let low = ((soil.at(q) + 0.05 - q.y) / g.size).floor() as i32;
        (low.max(0)..(low + 1 + (0.30 / g.size) as i32).min(g.dims.y))
            .map(|y| g.get(IVec3::new(x, y, z)))
            .find(|m| *m != 0 && !(53..=55).contains(m))
            .unwrap_or(0)
    };
    let n = (g.dims.x * g.dims.z) as usize;
    let map: Vec<u8> = (0..n as i32).map(|k| at(k % g.dims.x, k / g.dims.x)).collect();
    let got = |x: i32, z: i32| if x < 0 || z < 0 || x >= g.dims.x || z >= g.dims.z { 0 } else { map[(x + z * g.dims.x) as usize] };
    let (mut full, mut edge) = (vec![], vec![]);
    for z in 0..g.dims.z {
        for x in 0..g.dims.x {
            let m = got(x, z);
            if m == 0 {
                continue;
            }
            let c = g.center(IVec3::new(x, 0, z));
            let q = pose.transform_point(c).xz();
            // verso il vuoto, guardando un po' attorno: così gli angoli guardano in diagonale
            let mut out = Vec2::ZERO;
            for (i, k) in (-2..=2).flat_map(|i| (-2..=2).map(move |k| (i, k))) {
                if got(x + i, z + k) == 0 {
                    out += vec2(i as f32, k as f32);
                }
            }
            let bare = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(i, k)| got(x + i, z + k) == 0);
            if bare {
                full.push(q);
                if out.length() > 0.5 {
                    edge.push(Edge { at: q, out: (pose.rotation * vec3(out.x, 0.0, out.y)).xz().normalize_or(Vec2::X), m });
                }
            }
        }
    }
    (full, edge)
}

/// Il rialzo di terra e ciò che ci sta sopra.
pub fn make(p: &Prop, soil: &Soil) -> [Option<Mesh>; 2] {
    let (full, edge) = trace(p, soil);
    if edge.is_empty() {
        return [None, None];
    }
    let (kind, _) = dress::suited(&p.body.grid).unwrap();
    let tree = super::trees::has(kind);
    let mut w = Work::at(0);
    let mut d = Dice(p.body.id.wrapping_mul(97) + 11, 0);
    if tree {
        roots(&mut w, soil, &full, &mut d);
    }
    scatter(&mut w, soil, &edge, p.body.grid.size, tree, &mut d);
    let things = (!w.b.idx.is_empty()).then(|| w.done());
    [bank(soil, &full, if tree { 0.7 } else { 1.0 }), things]
}

/// La terra che si ammucchia contro i muri: la stessa del suolo, che sale di qualche dito e finisce sfumando.
fn bank(soil: &Soil, full: &[Vec2], much: f32) -> Option<Mesh> {
    // quanto è lontano il muro da ogni nodo di una griglia ferma nel mondo
    let cell = |p: Vec2| (p / STEP).round().as_ivec2();
    let r = (BANK / STEP).ceil() as i32 + 1;
    let mut far: HashMap<IVec2, f32> = HashMap::default();
    for q in full {
        let c = cell(*q);
        for (i, k) in (-r..=r).flat_map(|i| (-r..=r).map(move |k| (i, k))) {
            let n = c + IVec2::new(i, k);
            let e = (n.as_vec2() * STEP).distance(*q);
            let f = far.entry(n).or_insert(9.0);
            *f = f.min(e);
        }
    }
    // alta e bassa a tratti; dove è bassa il muro esce quasi netto, come succede davvero
    let high = |p: Vec2, e: f32| {
        let some = lump(p * 0.9, 71) * 0.7 + lump(p * 2.7, 72) * 0.3;
        let wide = BANK * (0.45 + 0.75 * lump(p * 1.3, 73)).min(1.0);
        let t = (1.0 - e / wide).clamp(0.0, 1.0);
        much * (0.02 + 0.20 * some * some) * t * t * (3.0 - 2.0 * t) + 0.012 * (lump(p * 6.0, 74) - 0.5) * t - 0.025 * (1.0 - t).powi(6)
    };
    let look = |n: IVec2| far.get(&n).copied().unwrap_or(9.0);
    let place = |n: IVec2| {
        let p = n.as_vec2() * STEP;
        soil.on(vec3(p.x, 0.0, p.y)) + Vec3::Y * high(p, look(n))
    };
    let mut b = Buf::default();
    let mut ids: HashMap<IVec2, u32> = HashMap::default();
    let mut put = |b: &mut Buf, n: IVec2| {
        *ids.entry(n).or_insert_with(|| {
            let u = place(n + IVec2::X) - place(n - IVec2::X);
            let v = place(n + IVec2::Y) - place(n - IVec2::Y);
            // contro il muro l'aria è chiusa
            let shut = 0.12 * (1.0 - look(n) / 0.35).clamp(0.0, 1.0);
            b.vertex(place(n), v.cross(u).normalize_or(Vec3::Y), [GROUND, 0, 0], [0.0; 2], 0.5 + shut, 0.0);
            b.pos.len() as u32 - 1
        })
    };
    let mut nodes: Vec<IVec2> = far.keys().copied().collect();
    nodes.sort_by_key(|n| (n.x, n.y));
    for n in nodes {
        let c = [n, n + IVec2::Y, n + IVec2::ONE, n + IVec2::X];
        if c.iter().any(|c| look(*c) > BANK) {
            continue;
        }
        let at = c.map(|c| put(&mut b, c));
        b.idx.extend([0, 1, 2, 0, 2, 3].map(|k| at[k]));
    }
    b.mesh()
}

/// Un sasso spaccato: una palla tagliata da piani, mezza sotto terra.
fn rock(w: &mut Work, t: Transform, r: Vec3, m: [u8; 3], k: [f32; 2], d: &mut Dice) {
    const N: usize = 7;
    const M: usize = 4;
    let cuts: [(Vec3, f32); 7] = std::array::from_fn(|_| (d.way(), 0.62 + 0.30 * d.f()));
    let at = |i: usize, j: usize| {
        let (a, e) = (i as f32 / N as f32 * TAU, (j as f32 / M as f32 - 0.25) / 0.75 * PI * 0.5);
        let q = vec3(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
        let l = cuts.iter().map(|(n, c)| c / q.dot(*n).max(1e-3)).fold(1.0, f32::min);
        t * (q * l * r)
    };
    let mid = t.translation;
    for j in 0..M {
        for i in 0..N {
            let p = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Y);
            let n = if n.dot(p[0] + p[2] - mid * 2.0) < 0.0 { -n } else { n };
            let o = |j: usize| 0.62 - 0.14 * (j as f32 / 2.0).min(1.0);
            w.quad(p, n, m, k, [o(j), o(j), o(j + 1), o(j + 1)], r.min_element());
        }
    }
}

/// Una scaglia piatta coi lati storti: intonaco, coccio, scheggia.
fn chip(w: &mut Work, t: Transform, r: f32, thick: f32, m: u8, d: &mut Dice) {
    let n = 5;
    let p: Vec<Vec2> = (0..n).map(|k| Vec2::from_angle((k as f32 + 0.5 * d.f()) / n as f32 * TAU) * r * (0.55 + 0.45 * d.f())).collect();
    let at = |q: Vec2, y: f32| t * vec3(q.x, y, q.y);
    let up = t.rotation * Vec3::Y;
    let mid = w.put(at(Vec2::ZERO, thick * 1.05), up, [m, 0, 0], [0.0; 2], 0.52, thick);
    for k in 0..n {
        let (a, b) = (p[k], p[(k + 1) % n]);
        let top = [a, b].map(|q| w.put(at(q, thick), up, [m, 0, 0], [0.0; 2], 0.50, thick));
        w.b.idx.extend([mid, top[1], top[0]]);
        let side = t.rotation * vec3(a.x + b.x, 0.0, a.y + b.y).normalize_or(Vec3::X);
        w.quad([at(a, 0.0), at(b, 0.0), at(b, thick), at(a, thick)], side, [m, 0, 0], [0.0; 2], [0.40, 0.40, 0.48, 0.48], thick);
    }
}

/// Appoggiato a terra, girato a caso, un po' affondato.
fn lie(soil: &Soil, p: Vec2, deep: f32, tilt: f32, d: &mut Dice) -> Transform {
    let q = soil.on(vec3(p.x, 0.0, p.y));
    let turn = Quat::from_rotation_arc(Vec3::Y, soil.normal(q)) * Quat::from_rotation_y(d.f() * TAU);
    Transform::from_translation(q - Vec3::Y * deep).with_rotation(turn * Quat::from_rotation_x(tilt * d.s()) * Quat::from_rotation_z(tilt * d.s()))
}

/// Ciò che si raccoglie contro il piede, a mucchietti: pietre del muro stesso, scaglie d'intonaco, cocci.
fn scatter(w: &mut Work, soil: &Soil, edge: &[Edge], size: f32, tree: bool, d: &mut Dice) {
    for e in edge {
        // a mucchi: la stessa macchia vale per chi sta vicino
        let heap = ((lump(e.at * 0.55, 81) - 0.40) * 3.2).clamp(0.0, 1.0);
        let many = size * if tree { 0.9 } else { 0.8 + 9.0 * heap * heap };
        if d.f() > many {
            continue;
        }
        let along = e.out.perp() * d.s() * 0.25;
        let far = 0.06 + 0.55 * d.f() * d.f();
        let at = e.at + e.out * far + along;
        let plaster = crate::sim::voxel::is_plaster(e.m);
        let luck = d.f();
        if plaster && luck < 0.48 {
            for _ in 0..2 + (d.f() * 4.0) as i32 {
                let r = 0.05 + 0.11 * d.f() * d.f();
                let t = lie(soil, at + vec2(d.s(), d.s()) * 0.16, 0.004, 0.25, d);
                chip(w, t, r, 0.014, e.m, d);
            }
        } else if plaster && luck < 0.55 {
            let t = lie(soil, at + e.out * 0.35, 0.006, 0.3, d);
            chip(w, t, 0.05 + 0.05 * d.f(), 0.018, mat::TILE, d);
        } else if !tree && luck < 0.72 && !matches!(e.m, mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM) {
            // una pietra squadrata venuta giù dal muro
            let h = vec3(0.09 + 0.08 * d.f(), 0.05 + 0.04 * d.f(), 0.07 + 0.04 * d.f());
            let t = lie(soil, at + e.out * 0.08, -h.y * (0.7 * d.f() - 0.2), 0.35, d);
            w.block(t, h, [mat::STONE_B, mat::CONCRETE, 0], [0.6 * d.f(), 0.0], d.1 as u32);
        } else {
            let big = 0.035 + 0.13 * d.f().powi(3);
            for k in 0..1 + (d.f() * 3.0) as i32 {
                let r = big * if k == 0 { 1.0 } else { 0.35 + 0.3 * d.f() };
                let t = lie(soil, at + vec2(d.s(), d.s()) * 0.14 * k as f32, r * 0.25, 0.4, d);
                rock(w, t, vec3(1.0 + 0.3 * d.f(), 0.55 + 0.25 * d.f(), 0.9) * r, [mat::ROCK, mat::STONE_B, 0], [0.7 * d.f(), 0.0], d);
            }
        }
    }
}

/// Radici che partono dal tronco, corrono a fior di terra seguendo il pendio, si biforcano e si infilano sotto.
fn roots(w: &mut Work, soil: &Soil, full: &[Vec2], d: &mut Dice) {
    let mid = full.iter().sum::<Vec2>() / full.len() as f32;
    let r = full.iter().map(|q| q.distance(mid)).sum::<f32>() / full.len() as f32;
    // di un tronco vero, non di un cespuglio
    if !(0.12..1.6).contains(&r) {
        return;
    }
    let n = 5 + (d.f() * 3.0) as usize + (r * 2.0) as usize;
    let first = d.f() * TAU;
    for k in 0..n {
        let a = first + (k as f32 + 0.35 * d.s()) / n as f32 * TAU;
        let long = (0.7 + 1.5 * d.f()) * (0.5 + 1.6 * r).min(2.2);
        let thick = r * (0.24 + 0.16 * d.f());
        run(w, soil, mid + Vec2::from_angle(a) * r * 0.55, a, long, thick, true, d);
    }
}
fn run(w: &mut Work, soil: &Soil, from: Vec2, a: f32, long: f32, thick: f32, first: bool, d: &mut Dice) {
    let n = 9;
    let (sway, turn) = (d.f() * TAU, 0.5 * d.s());
    let mut p = from;
    let mut dir = a;
    let mut path = vec![];
    let mut fork = None;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        // al tronco sale, poi affiora a gobbe, e in fondo è sotto
        let r = thick * (1.0 - 0.80 * t).max(0.12);
        let climb = if first { thick * 2.2 * (1.0 - t * 3.2).max(0.0).powi(2) } else { 0.0 };
        let hump = r * (0.05 + 0.40 * (t * 9.0 + sway).sin());
        let y = climb + hump - (1.6 * r + 0.14) * ((t - 0.55) / 0.45).clamp(0.0, 1.0) - if first { 0.0 } else { r * 0.3 };
        path.push((soil.on(vec3(p.x, 0.0, p.y)) + Vec3::Y * y, r));
        if first && i == 4 {
            fork = Some((p, dir));
        }
        dir += (turn + 0.9 * (t * 6.0 + sway).sin()) / n as f32;
        p += Vec2::from_angle(dir) * long / n as f32;
    }
    w.limb(&path, 7, mat::WOOD, 0.22, 0.46);
    if let Some((p, dir)) = fork.filter(|_| d.f() < 0.7) {
        let side = if d.f() < 0.5 { 0.7 } else { -0.7 };
        run(w, soil, p, dir + side, long * 0.5, thick * 0.55, false, d);
    }
}
