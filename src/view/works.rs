//! Le strutture dei luoghi (`sim/places.rs`) fatte pezzo per pezzo, come le case di `real.rs`: stesse misure, assi, pietre
//! e lamiere vere. Sono la veste di `dress.rs`: a rompersi sono i cubetti sotto.
mod aqueduct;
mod camp;
mod church;
mod farm;
mod gifts;
mod graves;
mod hollow;
mod market;
mod stones;
mod timber;
mod traces;
mod village;
mod yard;

use super::real::{Dice, FAR, Work, bent, reveals, window};
use super::smith::Smith;
use crate::sim::flora::Kind;
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Il nome di ciò che si veste qui, tra i luoghi e le cose dei borghi.
pub fn name(k: Kind) -> Option<&'static str> {
    Some(match k {
        Kind::Named(n) if has(n) => n,
        Kind::Church(_) => "chiesa",
        Kind::Belfry(_) => "campanile",
        Kind::Barn(_) => "fienile",
        Kind::Fountain => "fontana",
        Kind::Well => "pozzo",
        Kind::Stall => "bancarella",
        Kind::Bale => "balla",
        Kind::Snag => "albero",
        Kind::Drywall => "secco",
        _ => return None,
    })
}
fn has(name: &str) -> bool {
    matches!(name, "mulino" | "mercato" | "tombe" | "sepolcro" | "cancellata" | "ingresso" | "trilite" | "ara" | "cavo" | "carretto" | "silo" | "elevatore" | "mietitrebbia" | "arcate" | "concio" | "segheria" | "catasta" | "assi" | "gru" | "riserva" | "linfa" | "porta" | "aureola" | "cisterna" | "capsula" | "sacello" | "condotta" | "torre" | "albero" | "tettoia" | "portale" | "serra" | "cassone" | "serbatoio" | "cassa" | "muro" | "carro" | "barricata" | "tenda" | "bivacco" | "croci" | "rogo" | "fagotti")
}
/// `less` = quanto è semplificata per la distanza, da 0 a 5.
pub fn make(name: &str, seed: u32, less: usize) -> Mesh {
    match name {
        "mulino" => mill(less),
        "mercato" => market::market(less),
        "carretto" => market::cart(less),
        "tombe" => graves::graves(seed, less),
        "sepolcro" => graves::tomb(less),
        "cancellata" => graves::fence(seed, less),
        "ingresso" => graves::gate(less),
        "trilite" => stones::trilith(seed, less),
        "ara" => stones::altar(less),
        "cavo" => hollow::hollow(less),
        "silo" => farm::silo(seed, less),
        "elevatore" => farm::elevator(less),
        "mietitrebbia" => farm::harvester(less),
        "arcate" => aqueduct::arches(seed, less),
        "concio" => aqueduct::block(seed, less),
        "segheria" => timber::sawmill(less),
        "catasta" => timber::logs(seed, less),
        "assi" => timber::planks(less),
        "gru" => timber::crane(less),
        "riserva" => gifts::hoard(seed == 1, less),
        "linfa" => gifts::sap(seed == 1, less),
        "porta" => gifts::door(less),
        "aureola" => gifts::relic(less),
        "cisterna" => camp::cistern(less),
        "capsula" => camp::pod(less),
        "sacello" => camp::shrine(less),
        "condotta" => camp::culvert(seed, less),
        "torre" => camp::mast(less),
        "albero" => camp::snag(seed, less),
        "tettoia" => yard::shed(less),
        "portale" => yard::portal(less),
        "serra" => yard::greenhouse(less),
        "cassone" => yard::sandbox(less),
        "serbatoio" => yard::tower(less),
        "cassa" => yard::container(less),
        "muro" => yard::wall(&crate::sim::prop::wall(seed), less),
        "carro" => traces::cart(seed, less),
        "barricata" => traces::barricade(seed, less),
        "tenda" => traces::tent(seed, less),
        "bivacco" => traces::fire(less),
        "croci" => traces::crosses(less),
        "rogo" => traces::pyre(less),
        "fagotti" => traces::bundles(seed, less),
        "chiesa" => church::church(seed, less),
        "campanile" => church::belfry(seed, less),
        "fienile" => church::barn(seed, less),
        "fontana" => village::fountain(less),
        "pozzo" => village::well(less),
        "bancarella" => village::stall(seed, less),
        "balla" => village::bale(less),
        "secco" => village::drywall(seed, less),
        _ => unreachable!("{name}"),
    }
}

/// Un'asse o una trave da `a` a `b`: `up` è il verso della faccia larga, `wide` e `thick` le mezze misure.
fn plank(w: &mut Work, a: Vec3, b: Vec3, up: Vec3, wide: f32, thick: f32) {
    let y = (b - a).normalize_or(Vec3::Y);
    let z = (up - y * up.dot(y)).normalize_or(y.any_orthonormal_vector());
    let t = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)));
    let e = y.abs();
    let m = if e.y >= e.x.max(e.z) { mat::WOOD } else if e.x > e.z { mat::WOOD_X } else { mat::WOOD_Z };
    w.slab(t, vec3(wide, a.distance(b) * 0.5, thick), [m, 0, 0], [0.0; 2]);
}
/// Tela strappata: `at` dà il punto della vela, `keep` se lì c'è ancora. Si vede dalle due parti.
fn cloth(w: &mut Work, n: UVec2, m: u8, at: impl Fn(Vec2) -> Vec3, keep: impl Fn(Vec2) -> bool) {
    let step = 1.0 / n.as_vec2();
    for i in 0..n.x {
        for j in 0..n.y {
            let c = vec2(i as f32, j as f32) * step;
            if !keep(c + step * 0.5) {
                continue;
            }
            let p = [c, c + step.with_y(0.0), c + step, c + step.with_x(0.0)].map(&at);
            let flat = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Z);
            for s in [-1.0, 1.0] {
                w.quad(p.map(|p| p + flat * 0.006 * s), flat * s, [m, 0, 0], [0.0; 2], [0.47; 4], 0.012);
            }
        }
    }
}
/// Unisce le due officine: `Work` per ciò che è di legno e pietra, `Smith` per ciò che è esatto.
fn both(w: Work, s: Smith) -> Mesh {
    match (w.b.mesh(), s.mesh()) {
        (Some(mut m), Some(o)) => {
            m.merge(&o).unwrap();
            m
        }
        (m, o) => m.or(o).unwrap(),
    }
}
/// Toglie dai triangoli messi da `from` in poi ciò che sta dove `f` è positiva, tagliando sul filo. Gli orli del taglio, in
/// coppie, per chi deve chiuderli.
pub(super) fn clip(w: &mut Work, from: usize, f: impl Fn(Vec3) -> f32) -> Vec<(Vec3, Vec3)> {
    let b = &mut w.b;
    let old = b.idx.split_off(from);
    let mut rim = vec![];
    for t in old.as_chunks::<3>().0 {
        let g = t.map(|i| f(Vec3::from(b.pos[i as usize])));
        if g.iter().all(|g| *g <= 0.0) {
            b.idx.extend(t);
            continue;
        }
        let mut ring: Vec<u32> = vec![];
        let mut edge = vec![];
        for k in 0..3 {
            let j = (k + 1) % 3;
            if g[k] <= 0.0 {
                ring.push(t[k]);
            }
            if (g[k] <= 0.0) != (g[j] <= 0.0) {
                let (p, q, x) = (t[k] as usize, t[j] as usize, g[k] / (g[k] - g[j]));
                let pos = Vec3::from(b.pos[p]).lerp(Vec3::from(b.pos[q]), x);
                let nor = Vec3::from(b.nor[p]).lerp(Vec3::from(b.nor[q]), x).normalize_or(Vec3::Y);
                let mut col = b.col[p];
                col[3] += (b.col[q][3] - col[3]) * x;
                let uv = [0, 1].map(|i| b.uv[p][i] + (b.uv[q][i] - b.uv[p][i]) * x);
                ring.push(b.raw(pos, nor, col, uv, b.torn[p]));
                edge.push(pos);
            }
        }
        if let [p, q] = edge[..] {
            rim.push((p, q));
        }
        (2..ring.len()).for_each(|k| b.idx.extend([ring[0], ring[k - 1], ring[k]]));
    }
    rim
}
/// Da lontano le caselle dei muri sono grandi quanto un portone, e `clip` porterebbe via mezza facciata: qui i triangoli
/// vicini all'orlo di `f` si dimezzano finché bastano. `f` = metri dentro il buco.
pub(super) fn finer(w: &mut Work, from: usize, f: impl Fn(Vec3) -> f32) {
    let Some(most) = [None, None, None, Some(0.35f32), Some(0.5), Some(0.8)][w.less] else { return };
    let b = &mut w.b;
    let old = b.idx.split_off(from);
    let mut todo: Vec<[u32; 3]> = old.as_chunks::<3>().0.to_vec();
    while let Some(t) = todo.pop() {
        let p = t.map(|i| Vec3::from(b.pos[i as usize]));
        let k = (0..3).max_by(|a, b| p[*a].distance(p[(*a + 1) % 3]).total_cmp(&p[*b].distance(p[(*b + 1) % 3]))).unwrap();
        let (i, j, far) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let long = p[k].distance(p[(k + 1) % 3]);
        if long < most || f((p[0] + p[1] + p[2]) / 3.0).abs() > long {
            b.idx.extend(t);
            continue;
        }
        let (a, c) = (i as usize, j as usize);
        let nor = (Vec3::from(b.nor[a]) + Vec3::from(b.nor[c])).normalize_or(Vec3::Y);
        let mut col = b.col[a];
        col[3] = (col[3] + b.col[c][3]) * 0.5;
        let uv = [0, 1].map(|k| (b.uv[a][k] + b.uv[c][k]) * 0.5);
        let mid = (p[k] + p[(k + 1) % 3]) * 0.5;
        let m = b.raw(mid, nor, col, uv, b.torn[a]);
        todo.extend([[i, m, far], [m, j, far]]);
    }
}
/// Foglio liscio di `n` caselle: `at` dà il punto da due coordinate tra 0 e 1. La faccia guarda u × v, o al contrario se `flip`.
fn grid(w: &mut Work, n: UVec2, at: impl Fn(Vec2) -> Vec3, flip: bool, thick: f32, m: impl Fn(Vec3) -> ([u8; 3], [f32; 2])) {
    let first = w.b.pos.len() as u32;
    let (step, s) = (1.0 / n.as_vec2(), if flip { -1.0 } else { 1.0 });
    for j in 0..=n.y {
        for i in 0..=n.x {
            let q = vec2(i as f32, j as f32) * step;
            let (a, b) = (step.with_y(0.0) * 0.4, step.with_x(0.0) * 0.4);
            let p = at(q);
            let nor = ((at(q + a) - at(q - a)).cross(at(q + b) - at(q - b)) * s).normalize_or(Vec3::Y);
            let (m, k) = m(p);
            w.put(p, nor, m, k, 0.48, thick);
        }
    }
    for j in 0..n.y {
        for i in 0..n.x {
            let a = first + i + j * (n.x + 1);
            let [b, c, d] = [a + 1, a + n.x + 2, a + n.x + 1];
            w.b.idx.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
        }
    }
}
/// La pelle di `boulder` sopra `q`, un punto della sua scatola.
fn skin(t: &Transform, h: Vec3, round: f32, cut: &impl Fn(Vec3) -> f32, q: Vec3) -> Vec3 {
    let core = (h - round).max(Vec3::ZERO);
    let c = q.clamp(-core, core);
    let n = (q - c).normalize_or(q.normalize_or(Vec3::Y));
    let p = c + n * (h - core).min_element();
    *t * (p + n * cut(*t * p))
}
/// Pietra grezza: una scatola tonda `round`, scavata dal tempo. `cut` = quanto entra o esce in un punto, `m` = la materia.
fn boulder(w: &mut Work, t: Transform, h: Vec3, round: f32, step: f32, cut: impl Fn(Vec3) -> f32, m: impl Fn(Vec3, Vec3) -> ([u8; 3], [f32; 2])) {
    let step = step * [1.0, 1.0, 1.6, 2.6, 4.0, 6.0][w.less];
    for a in 0..3 {
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        let (nu, nv) = (((h[u] * 2.0 / step).ceil() as i32).max(1), ((h[v] * 2.0 / step).ceil() as i32).max(1));
        for s in [-1.0f32, 1.0] {
            let at = |i: f32, j: f32| {
                let mut q = Vec3::ZERO;
                (q[a], q[u], q[v]) = (s * h[a], h[u] * (i / nu as f32 * 2.0 - 1.0), h[v] * (j / nv as f32 * 2.0 - 1.0));
                skin(&t, h, round, &cut, q)
            };
            let first = w.b.pos.len() as u32;
            for j in 0..=nv {
                for i in 0..=nu {
                    let (x, y) = (i as f32, j as f32);
                    let (p, e) = (at(x, y), 0.35);
                    let n = ((at(x + e, y) - at(x - e, y)).cross(at(x, y + e) - at(x, y - e)) * s).normalize_or(Vec3::Y);
                    let (m, k) = m(p, n);
                    w.put(p, n, m, k, 0.48, h.min_element());
                }
            }
            for j in 0..nv as u32 {
                for i in 0..nu as u32 {
                    let k = first + i + j * (nu as u32 + 1);
                    let [a, b, c, d] = [k, k + 1, k + nu as u32 + 2, k + nu as u32 + 1];
                    w.b.idx.extend(if s > 0.0 { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] });
                }
            }
        }
    }
}
/// Verso orizzontale all'angolo `a`.
fn way(a: f32) -> Vec3 {
    vec3(a.cos(), 0.0, a.sin())
}

// ---------------------------------------------------------------------- mulino

/// Stesse misure di `places::mill`.
fn mill(less: usize) -> Mesh {
    const DOOR: f32 = -PI * 0.5;
    const TURN: f32 = 5.2;
    const LOFT: f32 = 6.6;
    const R: f32 = 4.3;
    const THICK: f32 = 0.62;
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(811, 0);
    let near = less < FAR;
    let radius = |y: f32| R - 0.115 * y.max(0.0);
    // il muro srotolato: x è la strada lungo la base, il giro si chiude dietro la cuffia
    let on = |inner: bool| {
        move |p: Vec3| {
            let side = if inner { -1.0 } else { 1.0 };
            let a = -p.x / R * side;
            let r = radius(p.y) - if inner { THICK } else { 0.0 } + p.z * side;
            let out = (way(a) + Vec3::Y * 0.115).normalize() * side;
            let along = Vec3::Y.cross(way(a) * side);
            (way(a) * r + Vec3::Y * p.y, Quat::from_mat3(&Mat3::from_cols(along, out.cross(along), out)))
        }
    };
    let gaps = [(DOOR, 1.10, 0.85, 1.30), (DOOR, LOFT + 1.10, 0.85, 1.30), (0.3, 2.4, 0.45, 0.65), (2.7, 3.6, 0.45, 0.65), (0.0, 8.6, 0.45, 0.65), (PI, 8.6, 0.45, 0.65), (1.57, 5.2, 0.45, 0.65)];
    let hole = |(a, y, half, high): (f32, f32, f32, f32), side: f32, r: f32| {
        let a = if a > PI * 0.99 { a - 0.001 } else { a };
        let (c, half) = (-a * R * side, half * R / r);
        Rect::new(c - half, y - high, c + half, y + high)
    };
    let outer: Vec<Rect> = gaps.iter().map(|g| hole(*g, 1.0, radius(g.1))).collect();
    // la finestra a mezzogiorno sta a cavallo della giunta: lì il muro comincia mezzo giro più in là
    let shift = |f: bool| {
        let go = on(f);
        move |p: Vec3| go(p + Vec3::X * 1.4)
    };
    let slide = |r: &Rect| {
        let c = (r.center().x - 1.4 + PI * R).rem_euclid(TAU * R) - PI * R;
        Rect::from_center_size(vec2(c, r.center().y), r.size())
    };
    let outer: Vec<Rect> = outer.iter().map(slide).collect();
    bent(&mut w, shift(false), PI * R, |_| 11.3, &outer, (mat::PLASTER_C, mat::STONE_B), 31);
    reveals(&mut w, shift(false), THICK, &outer, mat::STONE_B);
    if near {
        let inner: Vec<Rect> = gaps.iter().map(|g| slide(&hole(*g, -1.0, radius(g.1) - THICK))).collect();
        bent(&mut w, shift(true), PI * R, |_| 11.3, &inner, (mat::PLASTER_C, mat::STONE_B), 47);
    }
    let stone = [mat::CONCRETE, mat::STONE_B, 0];
    for (k, (a, y, half, high)) in gaps.iter().enumerate() {
        // un piano appoggiato al muro nel mezzo del buco
        let r = radius(*y) * (half / radius(*y)).asin().cos();
        let face = Transform::from_translation(way(*a) * (r + 0.02) + Vec3::Y * *y).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(way(*a)), Vec3::Y, way(*a))));
        if k > 1 {
            window(&mut w, face, Rect::from_center_half_size(Vec2::ZERO, vec2(*half, *high)), k % 2 == 0, &mut d);
            continue;
        }
        let at = |x: f32, y: f32, z: f32| face * Transform::from_xyz(x, y, z);
        for e in [-1.0f32, 1.0] {
            for j in 0..7 {
                let wide = if j % 2 == 0 { 0.19 } else { 0.12 };
                w.block(at(e * (half + wide - 0.01), -high + 0.19 + j as f32 * 0.375, -0.02), vec3(wide, 0.183, 0.09), stone, [0.5 * d.f(), 0.0], 60 + j);
            }
        }
        for j in 0..5 {
            let x = (j as f32 - 2.0) / 2.5 * (half + 0.22);
            w.block(at(x, high + 0.17 + 0.03 * (2.0 - (j as f32 - 2.0).abs()), 0.0), vec3((half + 0.22) / 5.0 - 0.006, 0.19, 0.10), stone, [0.4 * d.f(), 0.0], 80 + j);
        }
        if near {
            // il battente di sotto pende dal cardine, quello di sopra è chiuso a metà
            let hinge = at(-half + 0.03, 0.0, -0.10) * Transform::from_rotation(Quat::from_rotation_y([1.25, 2.1][k]) * Quat::from_rotation_z([0.05, 0.0][k]));
            for j in 0..6 {
                let long = high - 0.04 - 0.10 * d.f();
                w.slab(hinge * Transform::from_xyz(0.13 + 0.262 * j as f32, high - long - 0.02, 0.004 * d.s()), vec3(0.127, long, 0.024), [mat::WOOD, 0, 0], [0.0; 2]);
            }
            for y in [-0.85, 0.0, 0.85] {
                w.slab(hinge * Transform::from_xyz(0.79, y, 0.036), vec3(0.76, 0.06, 0.014), [mat::WOOD_X, 0, 0], [0.0; 2]);
                w.slab(hinge * Transform::from_xyz(0.45, y + 0.12, 0.030), vec3(0.42, 0.022, 0.007), [mat::CAST, 0, 0], [0.0; 2]);
            }
        }
    }
    // zoccolo e cornice sotto la cuffia: conci veri, uno per uno
    for (y, high, deep, n, seed) in [(-0.10f32, 0.34f32, 0.13, 34, 100), (11.1, 0.21, 0.17, 30, 300)] {
        let r = radius(y);
        for k in 0..n {
            let a = (k as f32 + 0.5) * TAU / n as f32;
            if y < 1.0 && (a - 1.5 * PI).abs() < 0.30 {
                continue;
            }
            let t = Transform::from_translation(way(a) * (r + deep * 0.3) + Vec3::Y * (y + 0.02 * d.s())).with_rotation(Quat::from_rotation_y(PI * 0.5 - a));
            w.block(t, vec3(r * PI / n as f32 - 0.004, high, deep), stone, [0.6 * d.f(), 0.0], seed + k);
        }
    }

    // dentro: la scala gira lungo il muro, un gradino alla volta
    let stair = |t: f32| DOOR + (TAU - TURN) * 0.5 + t;
    let turn_of = |a: f32| (a - DOOR - (TAU - TURN) * 0.5).rem_euclid(TAU);
    if near {
        let n = 33;
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32 * TURN;
            let y = LOFT * (k + 1) as f32 / n as f32;
            let (a, r) = (stair(t), radius(y) - THICK + 0.02);
            let up = Vec3::Y + vec3(d.s(), 0.0, d.s()) * 0.012;
            plank(&mut w, way(a) * (r - 1.24) + Vec3::Y * (y - 0.03), way(a) * r + Vec3::Y * (y - 0.03), up, 0.225, 0.028);
            // la trave che li porta, dalla parte del vuoto, e quella murata
            let b = stair(t - TURN / n as f32);
            for off in [1.16, 0.10] {
                let q = |a: f32, y: f32| way(a) * (r - off) + Vec3::Y * (y - 0.20);
                plank(&mut w, q(b, y - LOFT / n as f32), q(a, y), Vec3::Y, 0.045, 0.13);
            }
        }
        // il palco delle macine: assi dritte su un tondo, più lo spicchio dove la scala non passa
        let full = radius(LOFT) - 0.5;
        let core = full - 1.15;
        let mut x = -full + 0.10;
        while x < full {
            // ogni asse si interrompe dove comincia il pozzo della scala
            let mut from: Option<f32> = None;
            let steps = 60;
            for i in 0..=steps {
                let z = (i as f32 / steps as f32 * 2.0 - 1.0) * full;
                let far = vec2(x, z).length();
                let free = far < core || far < full && turn_of(z.atan2(x)) >= TURN;
                match (free && i < steps, from) {
                    (true, None) => from = Some(z),
                    (false, Some(z0)) => {
                        let y = LOFT - 0.035 + 0.004 * d.s();
                        plank(&mut w, vec3(x, y, z0), vec3(x, y, z), Vec3::Y, 0.122, 0.030);
                        from = None;
                    }
                    _ => {}
                }
            }
            x += 0.25;
        }
        for k in 0..3 {
            let a = DOOR + k as f32 * TAU / 3.0;
            let y = LOFT - 0.20;
            plank(&mut w, way(a) * 0.30 + Vec3::Y * y, way(a) * core + Vec3::Y * y, Vec3::Y, 0.09, 0.13);
            plank(&mut w, way(a) * 0.30 + Vec3::Y * (y - 1.0), way(a) * (core - 0.6) + Vec3::Y * (y - 0.10), Vec3::Y, 0.07, 0.09);
        }
        // il palo maestro, otto facce, cerchiato di ferro
        s.rod(vec3(0.0, -1.0, 0.0), vec3(0.0, 13.6, 0.0), 0.32, 8, mat::WOOD);
        for y in [1.6, 4.4, 8.6, 10.4] {
            s.rod(vec3(0.0, y, 0.0), vec3(0.0, y + 0.12, 0.0), 0.345, 16, mat::CAST);
        }
        // le macine: la ferma, quella che gira, e una terza a terra per tavolo; col solco e il cerchione
        for (y, r) in [(LOFT, 1.15f32), (LOFT + 0.50, 1.05), (0.04, 1.30)] {
            let shape = [vec2(0.33, 0.0), vec2(r - 0.03, 0.0), vec2(r, 0.03), vec2(r, 0.41), vec2(r - 0.05, 0.46), vec2(0.42, 0.48), vec2(0.33, 0.44), vec2(0.33, 0.0)];
            s.turn(Vec3::Y * y, &shape, (0.0, TAU), 40, true, 0.0, mat::CONCRETE);
            let band = [vec2(r, 0.15), vec2(r + 0.014, 0.16), vec2(r + 0.014, 0.23), vec2(r, 0.24)];
            s.turn(Vec3::Y * y, &band, (0.0, TAU), 40, true, 0.0, mat::CAST);
        }
        // la tramoggia sopra le macine
        for k in 0..4 {
            let a = k as f32 * PI * 0.5 + 0.4;
            let (p, q) = (way(a), way(a + PI * 0.5));
            let (lo, hi) = (LOFT + 1.15, LOFT + 1.95);
            let side = (p + q).normalize();
            let v = [p * 0.45 + Vec3::Y * lo, q * 0.45 + Vec3::Y * lo, q * 1.05 + Vec3::Y * hi, p * 1.05 + Vec3::Y * hi];
            w.quad(v, (side - Vec3::Y * 0.5).normalize(), [mat::WOOD, 0, 0], [0.0; 2], [0.47; 4], 0.04);
            w.quad(v.map(|v| v - side * 0.03), (Vec3::Y * 0.5 - side).normalize(), [mat::WOOD, 0, 0], [0.0; 2], [0.47; 4], 0.04);
            plank(&mut w, p * 0.95 + Vec3::Y * (LOFT + 0.95), p * 1.02 + Vec3::Y * (hi - 0.05), side, 0.045, 0.045);
        }
    }

    // il ballatoio, dietro e ai lati
    let r = radius(LOFT);
    let lane = |a: f32, far: f32| far * a.sin() < 1.4;
    let boards = [84, 84, 84, 42, 28, 28][less];
    for k in 0..boards {
        let a = (k as f32 + 0.5) * TAU / boards as f32;
        if !lane(a, r + 0.7) || d.f() < 0.02 {
            continue;
        }
        let (y, over) = (LOFT - 0.035 + 0.006 * d.s(), 0.05 * d.s());
        plank(&mut w, way(a) * (r - 0.10) + Vec3::Y * y, way(a) * (r + 1.36 + over) + Vec3::Y * y, Vec3::Y, (r + 0.7) * PI / boards as f32 - 0.008, 0.030);
    }
    for k in 0..14 {
        let (a, b) = (k as f32 * TAU / 14.0, (k + 1) as f32 * TAU / 14.0);
        if !lane(a, r + 1.2) {
            continue;
        }
        let out = way(a);
        let at = |r: f32, y: f32| out * r + Vec3::Y * (LOFT + y);
        plank(&mut w, at(r - 0.2, -0.16), at(r + 1.38, -0.16), Vec3::Y, 0.075, 0.095);
        plank(&mut w, at(radius(LOFT - 1.6) - 0.05, -1.60), at(r + 1.08, -0.24), Vec3::Y, 0.065, 0.075);
        w.block(Transform::from_translation(at(radius(LOFT - 1.6) + 0.03, -1.68)).with_rotation(Quat::from_rotation_y(PI * 0.5 - a)), vec3(0.15, 0.13, 0.14), stone, [0.4, 0.0], 500 + k);
        plank(&mut w, at(r + 1.22, -0.30), at(r + 1.22, 1.14), out, 0.050, 0.050);
        if lane(b, r + 1.2) {
            let to = |r: f32, y: f32| way(b) * r + Vec3::Y * (LOFT + y);
            plank(&mut w, at(r + 1.22, 1.16), to(r + 1.22, 1.16), Vec3::Y, 0.070, 0.026);
            // un traverso su quattro si è staccato e pende
            let drop = if k % 4 == 2 { 0.42 } else { 0.0 };
            plank(&mut w, at(r + 1.24, 0.60), to(r + 1.24, 0.60 - drop), out, 0.050, 0.018);
        }
        plank(&mut w, at(r + 1.30, -0.16), way(b) * (r + 1.30) + Vec3::Y * (LOFT - 0.16), out, 0.08, 0.025);
    }

    // la cuffia: scandole a corsi, ognuna storta a modo suo
    let (base, tip) = (11.2, 3.9);
    let cone = |y: f32| 3.75 * (1.0 - y / tip);
    let lean = vec2(3.75, tip).normalize();
    let gap = [0.27, 0.27, 0.36, 0.55, 0.9, 1.8][less];
    let rows = (vec2(3.75, tip).length() / gap) as i32;
    for j in 0..rows {
        let y = j as f32 / rows as f32 * tip;
        let r = cone(y) + 0.05;
        let n = ((r * TAU) / (gap * 0.85)).ceil().max(6.0) as i32;
        for k in 0..n {
            if less < 2 && d.f() < 0.012 {
                continue;
            }
            let a = (k as f32 + 0.5 * (j % 2) as f32 + 0.12 * d.s()) * TAU / n as f32;
            let up = (Vec3::Y * lean.y - way(a) * lean.x).normalize();
            let out = (way(a) * lean.y + Vec3::Y * lean.x).normalize();
            let foot = way(a) * r + Vec3::Y * (base + y) - up * (0.05 + 0.03 * d.s());
            let long = (gap * 1.75).min((tip - y) * 1.25 + 0.10);
            let moss = lump(vec2(a * 3.0, y * 1.3), 71) > 0.62;
            let t = Transform::from_translation(foot + up * long * 0.5 + out * 0.035)
                .with_rotation(Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out)) * Quat::from_rotation_x(0.055) * Quat::from_rotation_z(0.05 * d.s()));
            let m = if moss { [mat::WOOD, mat::STONE_B, 0] } else { [mat::WOOD, 0, 0] };
            w.slab(t, vec3((r * PI / n as f32).max(0.03) - 0.004, long * 0.5, 0.013), m, [if moss { 0.55 } else { 0.0 }, 0.0]);
        }
    }
    // il tavolato di sotto, e la punta di ghisa
    for k in 0..24 {
        let (a, b) = (k as f32 * TAU / 24.0, (k + 1) as f32 * TAU / 24.0);
        let p = |a: f32, y: f32| way(a) * (cone(y) - 0.02).max(0.0) + Vec3::Y * (base + y);
        let n = -(way((a + b) * 0.5) * lean.y + Vec3::Y * lean.x);
        w.quad([p(a, 0.0), p(b, 0.0), p(b, tip - 0.1), p(a, tip - 0.1)], n, [mat::WOOD, 0, 0], [0.0; 2], [0.40; 4], 0.05);
    }
    s.turn(Vec3::Y * (base + tip - 0.35), &[vec2(0.0, 0.0), vec2(0.36, 0.0), vec2(0.10, 0.38), vec2(0.05, 0.75), vec2(0.0, 0.80)], (0.0, TAU), 14, true, 0.0, mat::CAST);

    // l'albero, il mozzo coi bulloni e le quattro pale; una si è spezzata
    let hub = vec3(0.0, 12.2, 5.1);
    s.rod(vec3(0.0, 12.2, -0.4), hub, 0.27, 12, mat::WOOD_Z);
    for z in [3.2, 4.2] {
        s.rod(vec3(0.0, 12.2, z), vec3(0.0, 12.2, z + 0.10), 0.295, 16, mat::CAST);
    }
    let boss = [vec2(0.0, -0.36), vec2(0.50, -0.36), vec2(0.60, -0.26), vec2(0.60, 0.16), vec2(0.46, 0.30), vec2(0.20, 0.42), vec2(0.0, 0.44)];
    s.within(Transform::from_translation(hub).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
        s.turn(Vec3::ZERO, &boss, (0.0, TAU), 24, true, 0.0, mat::CAST);
        for k in 0..8 {
            let c = way((k as f32 + 0.5) * TAU / 8.0) * 0.50;
            s.rod(c + Vec3::Y * 0.10, c + Vec3::Y * 0.33, 0.055, 6, mat::STEEL);
        }
    });
    for k in 0..4 {
        let a = 0.38 + k as f32 * PI * 0.5;
        let (u, v) = (vec3(a.cos(), a.sin(), 0.0), vec3(-a.sin(), a.cos(), 0.0));
        let at = |x: f32, y: f32, z: f32| hub + u * x + v * y + Vec3::Z * z;
        let broken = k == 1;
        let tip = if broken { 3.4 } else { 6.5 };
        plank(&mut w, at(0.3, 0.0, 0.0), at(tip, 0.0, 0.0), Vec3::Z, 0.105, 0.085);
        if broken {
            // schegge lunghe dove si è rotta
            for (y, z, l) in [(-0.07, 0.03, 0.55), (0.02, -0.04, 0.80), (0.07, 0.04, 0.35)] {
                plank(&mut w, at(tip - 0.1, y, z), at(tip + l, y * 1.3, z * 1.5), Vec3::Z, 0.030, 0.022);
            }
        }
        let bars = ((tip - 1.5) / 0.49) as i32;
        for i in 0..=bars {
            let x = 1.5 + 0.49 * i as f32;
            if d.f() < 0.10 {
                continue;
            }
            let cut = if broken && d.f() < 0.5 { 0.5 + 0.6 * d.f() } else { 1.72 };
            let sag = 0.05 * d.s();
            plank(&mut w, at(x, -0.16, 0.10), at(x + sag, cut, 0.10), Vec3::Z, 0.032, 0.018);
        }
        for y in [0.85, 1.62] {
            plank(&mut w, at(1.45, y, 0.13), at(tip - if broken { 0.7 * y } else { 0.06 }, y, 0.13), Vec3::Z, 0.034, 0.018);
        }
        if !broken {
            // la tela: gonfia tra un listello e l'altro, a brandelli
            let n = if near { uvec2(34, 12) } else { uvec2(10, 4) };
            let span = |p: Vec2| vec2(1.5 + p.x * (tip - 1.6), 0.12 + p.y * 1.50);
            let bow = |p: Vec2| 0.17 + 0.09 * (p.y * PI).sin() + 0.03 * (p.x * 62.0).sin();
            cloth(&mut w, n, mat::TAPE, |p| at(span(p).x, span(p).y, bow(p)), |p| {
                let q = span(p);
                lump(vec2(q.x * 0.9 + k as f32 * 7.0, q.y * 1.3), 33) + 0.10 * lump(q * 5.0, 34) < 0.64
            });
        }
    }
    both(w, s)
}
