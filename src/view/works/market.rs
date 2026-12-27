//! Il mercato coperto e il carretto. Stesse misure di `places::market` e `places::cart`.
use super::super::real::{Dice, FAR, Work, bent, roof};
use super::super::smith::Smith;
use super::{both, clip, plank, way};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const HX: f32 = 8.2;
const HZ: f32 = 4.9;
const PITCH: f32 = 0.62;
const RIDGE: f32 = 9.0;
/// Dove nascono gli archi, e quanto salgono.
const SPRING: f32 = 2.6;
const RISE: f32 = 1.7;

pub fn market(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(931, 0);
    let slope = |z: f32| RIDGE - PITCH * z.abs();
    let stone = [mat::ASHLAR, mat::CONCRETE, 0];
    // per ogni lato: dove sta, quanto è lungo, quante luci
    for (k, (half, far, n)) in [(HX, HZ, 3), (HZ, HX, 2), (HX, HZ, 3), (HZ, HX, 2)].into_iter().enumerate() {
        let turn = Quat::from_rotation_y(k as f32 * PI * 0.5);
        let bay = 2.0 * half / n as f32;
        let r = bay * 0.5 - 0.48;
        let mid = |i: i32| (i as f32 + 0.5) * bay - half;
        let arch = |x: f32| {
            let i = (((x + half) / bay - 0.5).round() as i32).clamp(0, n - 1);
            let c = ((x - mid(i)) / r).abs();
            if c < 1.0 { SPRING + RISE * (1.0 - c * c).sqrt() } else { SPRING }
        };
        let long = k % 2 == 0;
        for (z, back) in [(far + 0.4, false), (far - 0.4, true)] {
            if back && less >= FAR {
                continue;
            }
            let face = Transform::from_translation(turn * Vec3::Z * z).with_rotation(if back { turn * Quat::from_rotation_y(PI) } else { turn });
            let wide = half + if back { -0.4 } else { 0.4 };
            let top = |x: f32| if long { slope(z) + 0.05 } else { slope(x) + 0.05 };
            let from = w.b.idx.len();
            bent(&mut w, |p| (face * p, face.rotation), wide, top, &[], (mat::PLASTER, mat::STONE_B), 71 + k as u32 * 3 + back as u32);
            let home = face.compute_affine().inverse();
            clip(&mut w, from, |p| {
                let q = home.transform_point3(p);
                arch(q.x) - q.y
            });
        }
        let at = |x: f32, y: f32, z: f32| Transform::from_translation(turn * vec3(x, y, far + z)).with_rotation(turn);
        for i in 0..n {
            // l'arco: conci a cuneo che passano tutto il muro; quello in chiave sporge
            let m = [15, 15, 11, 9, 7, 7][less];
            for j in 0..m {
                let (a, b) = (PI * j as f32 / m as f32, PI * (j + 1) as f32 / m as f32);
                let on = |a: f32, deep: f32| vec2(a.cos() * (r + deep), SPRING + a.sin() * (RISE + deep));
                let key = if j == m / 2 { 0.08 } else { 0.0 };
                let deep = 0.40 + if j % 2 == 0 { 0.05 } else { 0.0 } + key;
                let gap = 0.0035;
                let shape = [on(a + gap, 0.0), on(b - gap, 0.0), on(b - gap, deep), on(a + gap, deep)];
                let z = 0.43 + key * 0.5 + 0.012 * d.f();
                s.within(at(mid(i), 0.0, 0.0), |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &shape, (-z, z), Vec2::ZERO, mat::ASHLAR));
            }
        }
        // i pilastri tra una luce e l'altra: massi squadrati, uno sull'altro; quelli d'angolo li fanno i lati lunghi
        let ends = if long { 0..=n } else { 1..=n - 1 };
        for i in ends {
            let x = i as f32 * bay - half;
            let corner = i == 0 || i == n;
            let x = if corner { x - 0.0 } else { x };
            let mut y = -1.0;
            let mut j = 0;
            while y < SPRING - 0.16 {
                let high = (0.40 + 0.10 * d.f()).min(SPRING - 0.14 - y);
                let half = vec3(0.485 + 0.010 * d.s(), high * 0.5 - 0.004, if corner { 0.485 } else { 0.41 } + 0.010 * d.s());
                w.block(at(x, y + high * 0.5, 0.0), half, stone, [0.7 * d.f(), 0.0], 900 + j + i as u32 * 17 + k as u32 * 97);
                (y, j) = (y + high, j + 1);
            }
            // zoccolo e imposta
            w.block(at(x, -0.32, 0.0), vec3(0.58, 0.46, 0.56), [mat::CONCRETE, mat::STONE_B, 0], [0.5 * d.f(), 0.0], 33 + i as u32);
            w.block(at(x, SPRING - 0.06, 0.0), vec3(0.60, 0.085, 0.58), [mat::CONCRETE, mat::STONE_B, 0], [0.3, 0.0], 35 + i as u32);
            w.block(at(x, SPRING - 0.18, 0.0), vec3(0.545, 0.045, 0.53), [mat::CONCRETE, mat::STONE_B, 0], [0.3, 0.0], 36 + i as u32);
            // un anello di ferro, per legarci le bestie
            if less < 2 && i % 2 == 1 {
                let c = turn * vec3(x, 1.25, far + 0.44);
                let ring: Vec<Vec3> = (0..=14).map(|a| c + turn * vec3((a as f32 / 14.0 * TAU).sin() * 0.075, (a as f32 / 14.0 * TAU).cos() * 0.075 - 0.075, 0.02)).collect();
                s.wire(&ring, 0.010, 6, mat::CAST);
                s.rod(c - turn * Vec3::Z * 0.05, c + turn * Vec3::Z * 0.045, 0.016, 8, mat::CAST);
            }
        }
        // la cornice di gronda, a pezzi lunghi; sui timpani è un marcapiano
        let count = (half * 2.0 / 1.05) as i32;
        for i in 0..count {
            let x = ((i as f32 + 0.5) / count as f32 * 2.0 - 1.0) * (half + 0.40);
            let long = (half + 0.40) / count as f32 - 0.004;
            w.block(at(x, 5.20, 0.42), vec3(long, 0.10, 0.17), [mat::CONCRETE, mat::STONE_B, 0], [0.4 * d.f(), 0.0], 400 + i as u32);
            w.block(at(x, 5.05, 0.38), vec3(long, 0.055, 0.12), [mat::CONCRETE, mat::STONE_B, 0], [0.4 * d.f(), 0.0], 440 + i as u32);
        }
        if !long {
            // un occhio tondo in ogni timpano, con la cornice
            for j in 0..12 {
                let a = (j as f32 + 0.5) * TAU / 12.0;
                let t = at(a.cos() * 0.50, 7.05 + a.sin() * 0.50, 0.42) * Transform::from_rotation(Quat::from_rotation_z(a - PI * 0.5));
                w.block(t, vec3(0.128, 0.10, 0.07), [mat::CONCRETE, mat::STONE_B, 0], [0.3 * d.f(), 0.0], 700 + j);
            }
            s.within(at(0.0, 7.05, 0.41), |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &std::array::from_fn::<_, 16, _>(|i| Vec2::from_angle(i as f32 * TAU / 16.0) * 0.44), (0.0, 0.012), Vec2::ZERO, mat::DARK));
        }
    }

    // capriate: catena, monaco, saette, puntoni, staffe di ferro
    if less < 4 {
        for k in -2..=2 {
            let x = k as f32 * 2.73;
            let sag = 0.03 * d.f();
            let y = 5.72;
            plank(&mut w, vec3(x, y, -HZ - 0.1), vec3(x, y - sag, 0.0), Vec3::Y, 0.115, 0.14);
            plank(&mut w, vec3(x, y - sag, 0.0), vec3(x, y, HZ + 0.1), Vec3::Y, 0.115, 0.14);
            plank(&mut w, vec3(x, y - 0.02, 0.0), vec3(x, RIDGE - 0.12, 0.0), Vec3::X, 0.13, 0.11);
            for e in [-1.0f32, 1.0] {
                let foot = vec3(x, slope(HZ) + 0.02, e * HZ);
                plank(&mut w, foot, vec3(x, RIDGE - 0.24, 0.0), Vec3::Y, 0.105, 0.12);
                plank(&mut w, vec3(x, 6.0, e * 0.10), vec3(x, slope(2.3) - 0.26, e * 2.3), Vec3::Y, 0.080, 0.080);
                for z in [0.0, 4.2] {
                    w.slab(Transform::from_xyz(x, y, e * z), vec3(0.125, 0.155, 0.045), [mat::CAST, 0, 0], [0.0; 2]);
                }
            }
        }
        // arcarecci
        for z in [1.25f32, 2.5, 3.75] {
            for e in [-1.0, 1.0] {
                let y = slope(z) - 0.06;
                plank(&mut w, vec3(-HX, y, z * e), vec3(HX, y, z * e), vec3(0.0, 1.0, PITCH * e), 0.075, 0.085);
            }
        }
        plank(&mut w, vec3(-HX - 0.5, RIDGE - 0.08, 0.0), vec3(HX + 0.5, RIDGE - 0.08, 0.0), Vec3::Y, 0.09, 0.12);
        // lampade spente appese alle catene
        for (x, z) in [(-2.73f32, 1.5f32), (0.0, -1.4), (2.73, 1.2)] {
            let top = vec3(x, 5.56, z);
            s.rod(top - Vec3::Y * 0.85, top, 0.008, 6, mat::CAST);
            let bell = [vec2(0.0, 0.10), vec2(0.05, 0.10), vec2(0.21, -0.02), vec2(0.22, -0.05), vec2(0.20, -0.05), vec2(0.04, 0.07), vec2(0.0, 0.07)];
            let bell: Vec<Vec2> = bell.iter().rev().copied().collect();
            s.turn(top - Vec3::Y * 0.92, &bell, (0.0, TAU), 18, true, 0.0, mat::CAST);
        }
    }
    let hole = |p: Vec2| (p - vec2(5.0, 2.6)).length() - 1.7 + 1.2 * (lump(p * 1.3, 73) - 0.5) > 0.0;
    roof(&mut w, (HX + 0.52, HZ + 0.45), (slope(HZ) + 0.02, RIDGE, PITCH), &mut d, hole);
    both(w, s)
}

/// Un carretto abbandonato, col carico di fieno.
pub fn cart(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(77, 0);
    // il pianale pende in avanti: le stanghe toccano terra
    let bed = Transform::from_xyz(0.0, 0.95, 0.0).with_rotation(Quat::from_rotation_x(0.207));
    let on = |x: f32, y: f32, z: f32| bed * vec3(x, y, z);
    let up = bed.rotation * Vec3::Y;
    for k in 0..7 {
        let x = (k as f32 - 3.0) * 0.27;
        plank(&mut w, on(x, 0.0, -1.5), on(x, 0.0, 1.5 - 0.05 * d.f()), up, 0.130, 0.022);
    }
    for z in [-1.2, -0.1, 1.1] {
        plank(&mut w, on(-0.95, -0.07, z), on(0.95, -0.07, z), up, 0.05, 0.045);
    }
    for e in [-1.0f32, 1.0] {
        let side = bed.rotation * Vec3::X;
        for (j, y) in [0.13f32, 0.36, 0.59].into_iter().enumerate() {
            let short = if e > 0.0 && j == 2 { 0.9 } else { 0.0 };
            plank(&mut w, on(e * 0.93, y, -1.5), on(e * 0.93, y, 1.5 - short), side, 0.10, 0.018);
        }
        for z in [-1.35, -0.45, 0.45, 1.35] {
            plank(&mut w, on(e * 0.965, -0.10, z), on(e * 0.965, 0.74, z), side, 0.035, 0.025);
        }
        plank(&mut w, vec3(e * 0.62, 0.76, 0.9), vec3(e * 0.60, 0.08, 3.4), Vec3::Y, 0.045, 0.055);
        plank(&mut w, vec3(e * 0.62, 1.12, -1.3), vec3(e * 0.62, 0.76, 0.95), Vec3::Y, 0.045, 0.055);
        plank(&mut w, vec3(e * 0.70, 0.76, -0.1), vec3(e * 0.70, 1.0, -0.1), Vec3::Z, 0.10, 0.12);
        // la ruota: mozzo tornito, dieci raggi, quarti di legno e cerchione di ferro
        let hub = vec3(e * 1.16, 0.78, -0.1);
        let axis = Transform::from_translation(hub).with_rotation(Quat::from_rotation_z(-e * PI * 0.5 + e * 0.05));
        s.within(axis, |s| {
            s.turn(Vec3::ZERO, &[vec2(0.0, -0.15), vec2(0.075, -0.15), vec2(0.115, -0.06), vec2(0.115, 0.06), vec2(0.075, 0.15), vec2(0.045, 0.17), vec2(0.0, 0.17)], (0.0, TAU), 16, true, 0.0, mat::WOOD);
            for y in [-0.09, 0.07] {
                s.rod(Vec3::Y * y, Vec3::Y * (y + 0.025), 0.112, 16, mat::CAST);
            }
            let (a, b) = (0.625, 0.700);
            s.turn(Vec3::ZERO, &[vec2(a, -0.045), vec2(b, -0.045), vec2(b, 0.045), vec2(a, 0.045), vec2(a, -0.045)], (0.0, TAU), 36, true, 0.0, mat::WOOD);
            s.turn(Vec3::ZERO, &[vec2(b, -0.050), vec2(b + 0.018, -0.050), vec2(b + 0.018, 0.050), vec2(b, 0.050), vec2(b, -0.050)], (0.0, TAU), 36, true, 0.0, mat::CAST);
        });
        for k in 0..10 {
            if e > 0.0 && k == 3 {
                continue;
            }
            let u = axis.rotation * way(k as f32 * TAU / 10.0 + 0.2);
            plank(&mut w, hub + u * 0.09, hub + u * 0.64, axis.rotation * Vec3::Y, 0.030, 0.022);
        }
    }
    s.rod(vec3(-1.30, 0.78, -0.1), vec3(1.30, 0.78, -0.1), 0.040, 10, mat::CAST);
    let nose = bed.rotation * Vec3::Z;
    for y in [0.13, 0.36, 0.55] {
        plank(&mut w, on(-0.92, y, -1.47), on(0.92, y, -1.47), nose, 0.10, 0.018);
    }
    // il fieno: un mucchio, e fili che escono
    let heap = |x: f32, z: f32| 0.55 * lump(vec2(x, z) * 1.8, 47) + 0.35 - 0.3 * x * x - 0.25 * (z + 0.2).abs().powi(4) * 0.3;
    let n = [16, 12, 8, 6, 4, 3][less];
    let at = |i: i32, j: i32| {
        let (x, z) = ((i as f32 / n as f32 * 2.0 - 1.0) * 0.89, -1.42 + 2.6 * j as f32 / n as f32);
        on(x, heap(x, z).max(0.03) + 0.05 * (lump(vec2(x, z) * 9.0, 3) - 0.5), z)
    };
    for i in 0..n {
        for j in 0..n {
            let p = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let n = (p[3] - p[0]).cross(p[1] - p[0]).normalize_or(Vec3::Y);
            w.quad(p, n, [mat::HAY, 0, 0], [0.0; 2], [0.5; 4], 0.1);
        }
    }
    for _ in 0..[420, 300, 120, 0, 0, 0][less] {
        let (x, z) = (d.s() * 0.88, -0.12 + d.s() * 1.28);
        let dir = (d.way() + Vec3::Y * 0.6).normalize();
        w.leaf(on(x, heap(x, z).max(0.03) - 0.02, z), dir, d.way(), 0.16 + 0.16 * d.f(), 0.007, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.5);
    }
    both(w, s)
}
