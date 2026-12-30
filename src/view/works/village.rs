//! La piazza e l'aia: fontana, pozzo, bancarelle, balle di fieno. Stesse misure di `flora.rs`.
use super::super::real::{Dice, FAR, Work, tile};
use super::super::smith::Smith;
use super::{both, boulder, clip, grid, plank, way};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const STONE: [u8; 3] = [mat::CONCRETE, mat::STONE_B, mat::LEAF];

pub fn fountain(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(1701, 0);
    // la vasca a otto lati: gradino, specchio di pietra, bordo tondo
    let wide = 1.0 / (PI / 8.0).cos();
    let eight = Transform::from_rotation(Quat::from_rotation_y(PI / 8.0));
    s.within(eight, |s| {
        let rim: Vec<Vec2> = [(2.66, -0.3), (2.66, 0.0), (2.58, 0.04), (2.58, 0.56), (2.70, 0.62), (2.76, 0.70), (2.76, 0.78), (2.70, 0.84), (2.36, 0.84), (2.32, 0.78), (2.36, 0.68), (2.38, 0.10), (0.0, 0.10)].iter().map(|(r, y)| vec2(r * wide, *y)).collect();
        s.turn(Vec3::ZERO, &rim, (0.0, TAU), 8, false, 0.0, mat::CONCRETE);
    });
    // i pannelli incassati e i pilastrini d'angolo
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        let face = Transform::from_translation(way(a) * 2.585).with_rotation(Quat::from_rotation_y(PI * 0.5 - a));
        w.block(face * Transform::from_xyz(0.0, 0.30, 0.0), vec3(0.78, 0.17, 0.035), STONE, [0.5 * d.f(), 0.35 * d.f()], k as u32);
        let c = way(a + PI / 8.0) * 2.585 * wide;
        w.block(Transform::from_translation(c + Vec3::Y * 0.29).with_rotation(Quat::from_rotation_y(PI * 0.5 - a - PI / 8.0)), vec3(0.14, 0.29, 0.08), STONE, [0.4 * d.f(), 0.3], 20 + k as u32);
        if k % 2 == 0 && less < FAR {
            // mascherone: una bocca di bronzo che non butta più
            s.within(face * Transform::from_xyz(0.0, 0.32, 0.03).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
                s.turn(Vec3::ZERO, &[vec2(0.05, 0.0), vec2(0.13, 0.0), vec2(0.13, 0.02), vec2(0.09, 0.05), vec2(0.05, 0.03), vec2(0.05, 0.0)], (0.0, TAU), 18, true, 0.0, mat::BRASS);
            });
        }
    }
    // l'acqua ferma, coi cerchi e le foglie
    let n = [40, 40, 20, 12, 8, 6][less];
    let from = w.b.idx.len();
    grid(&mut w, uvec2(n, n), |q| {
        let p = (q - 0.5) * 5.0;
        vec3(-p.x, 0.52 + 0.006 * (p.length() * 14.0).sin() + 0.008 * (lump(p * 3.0, 3) - 0.5), p.y)
    }, false, 0.3, |_| ([mat::WATER, 0, 0], [0.0; 2]));
    clip(&mut w, from, |p| (0..8).map(|k| p.dot(way(k as f32 * TAU / 8.0))).fold(0.0, f32::max) - 2.38);
    for _ in 0..[46, 46, 12, 0, 0, 0][less] {
        let p = way(d.f() * TAU) * (0.6 + 1.6 * d.f().sqrt()) + Vec3::Y * 0.535;
        w.leaf(p, way(d.f() * TAU), Vec3::Y, 0.13, 0.045, Vec3::Y, [mat::LEAF_C, 0, 0], 0.0, 0.5);
    }
    // il fusto a balaustro e la tazza baccellata
    let n = [32, 32, 24, 16, 10, 8][less];
    let stem = [vec2(0.62, 0.10), vec2(0.62, 0.62), vec2(0.54, 0.70), vec2(0.40, 0.78), vec2(0.34, 0.92), vec2(0.44, 1.12), vec2(0.50, 1.32), vec2(0.42, 1.54), vec2(0.30, 1.70), vec2(0.28, 1.78), vec2(0.38, 1.84), vec2(0.38, 1.90), vec2(0.30, 1.94)];
    s.turn(Vec3::ZERO, &stem, (0.0, TAU), n, true, 0.0, mat::CONCRETE);
    let cup = [vec2(0.30, 1.90), vec2(0.70, 1.98), vec2(1.10, 2.16), vec2(1.36, 2.42), vec2(1.46, 2.46), vec2(1.46, 2.54), vec2(1.38, 2.56), vec2(1.24, 2.46), vec2(0.90, 2.26), vec2(0.40, 2.18), vec2(0.0, 2.18)];
    s.turn(Vec3::ZERO, &cup, (0.0, TAU), n, true, 0.0, mat::CONCRETE);
    if less < FAR {
        for k in 0..20 {
            let u = way(k as f32 * TAU / 20.0);
            let rib: Vec<Vec3> = [(0.42, 1.94), (0.72, 1.985), (1.10, 2.16), (1.34, 2.38)].iter().map(|(r, y)| u * *r + Vec3::Y * *y).collect();
            s.wire(&rib, 0.045, 6, mat::CONCRETE);
        }
    }
    angel(&mut w, &mut s, less);
    both(w, s)
}
/// Quel che resta dell'angelo della fontana: la veste fino al petto, un'ala e mezza.
fn angel(w: &mut Work, s: &mut Smith, less: usize) {
    let top = |x: f32, z: f32| 3.50 + 0.30 * x + 0.12 * (lump(vec2(x, z) * 7.0, 91) - 0.5);
    let n = [uvec2(72, 26), uvec2(72, 26), uvec2(36, 14), uvec2(16, 7), uvec2(10, 4), uvec2(8, 3)][less];
    let skin = |p: Vec3| {
        let moss = ((lump(vec2(p.x + p.z, p.y) * 2.2, 92) - 0.55) * 1.6).clamp(0.0, 0.20);
        (STONE, [0.25 * lump(vec2(p.x - p.z, p.y) * 5.0, 93), moss])
    };
    let from = w.b.idx.len();
    // pieghe che scendono dalla vita e si aprono sull'orlo
    grid(w, n, |q| {
        let (a, y) = (q.x * TAU, 2.16 + 1.62 * q.y);
        let t = (y - 2.2) / 1.4;
        let body = 0.40 - 0.16 * (t * 2.0).min(1.0) + 0.13 * ((t - 0.55) * 2.6).clamp(0.0, 1.0);
        let wrap = a * 7.0 + 1.4 * (a * 2.0).sin() + 2.6 * t;
        let fold = 0.070 * wrap.sin() * (1.15 - t).clamp(0.15, 1.0) + 0.014 * (wrap * 2.3).sin();
        let belt = if (0.42..0.50).contains(&t) { -0.035 } else { 0.0 };
        let c = vec3(0.07 * t, 0.0, 0.03 * (t * 3.0).sin());
        c + vec3(a.cos() * (body + fold + belt) * 1.08, y, a.sin() * (body + fold + belt) * 0.86)
    }, true, 0.3, skin);
    clip(w, from, |p| p.y - top(p.x, p.z));
    // la faccia della rottura
    let from = w.b.idx.len();
    grid(w, uvec2(10, 10), |q| {
        let p = (q - 0.5) * 0.86;
        vec3(0.07 - p.x, top(0.07 - p.x, p.y) - 0.004, p.y)
    }, false, 0.3, |_| (STONE, [0.0; 2]));
    clip(w, from, |p| vec2((p.x - 0.07) / 0.40, p.z / 0.32).length() * 0.36 - 0.345);
    // le ali: tre ordini di penne scolpite; a destra manca la punta
    for e in [-1.0f32, 1.0] {
        for (row, (count, long, half)) in [(9, 0.62f32, 0.062f32), (8, 0.42, 0.058), (7, 0.26, 0.052)].into_iter().enumerate() {
            for k in 0..count {
                let t = k as f32 / (count - 1) as f32;
                // l'osso dell'ala sale e gira in fuori
                let arm = vec3(e * (0.20 + 0.72 * t), 3.28 + 0.62 * (t * PI * 0.55).sin() - 0.05 * row as f32, -0.24 - 0.06 * t + 0.035 * row as f32);
                if e > 0.0 && arm.y > 3.62 {
                    continue;
                }
                let lean = e * (0.10 + 0.55 * t);
                let long = long * (0.75 + 0.55 * (t * PI).sin());
                let t = Transform::from_translation(arm).with_rotation(Quat::from_rotation_z(lean) * Quat::from_rotation_x(0.12));
                let shape = [vec2(-half * 0.6, 0.0), vec2(-half, -long * 0.35), vec2(-half * 0.9, -long * 0.80), vec2(0.0, -long), vec2(half * 0.9, -long * 0.80), vec2(half, -long * 0.35), vec2(half * 0.6, 0.0)];
                s.within(t, |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &shape, (-0.020, 0.020), Vec2::ZERO, mat::CONCRETE));
            }
        }
        let tip = if e > 0.0 { 5 } else { 10 };
        let arm: Vec<(Vec3, f32)> = (0..=tip).map(|i| { let t = i as f32 / 10.0; (vec3(e * (0.10 + 0.84 * t), 3.28 + 0.64 * (t * PI * 0.55).sin(), -0.24 - 0.05 * t), if i == tip { 0.004 } else { 0.085 - 0.035 * t }) }).collect();
        w.limb(&arm, 8, mat::CONCRETE, 0.0, 0.48);
    }
}

pub fn well(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(1801, 0);
    // la vera: quattro corsi di pietre a cuneo e la corona
    for j in 0..4 {
        for k in 0..13 {
            let a = (k as f32 + 0.5 * (j % 2) as f32) * TAU / 13.0;
            let y = -0.22 + 0.262 * j as f32;
            let r = 1.0 + 0.012 * d.s();
            let t = Transform::from_translation(way(a) * r + Vec3::Y * y).with_rotation(Quat::from_rotation_y(PI * 0.5 - a) * Quat::from_rotation_z(0.03 * d.s()));
            let moss = ((lump(vec2(a * 2.0, y * 2.0), 94) - 0.5) * 1.6 + 0.10 * (0.4 - y)).clamp(0.0, 0.24);
            w.block(t, vec3(0.262 + 0.01 * d.s(), 0.127, 0.17), [mat::ROCK, mat::STONE_B, mat::LEAF], [0.5 * d.f(), moss], (j * 13 + k) as u32);
        }
    }
    for k in 0..9 {
        let a = k as f32 * TAU / 9.0 + 0.2;
        let t = Transform::from_translation(way(a) * 1.0 + Vec3::Y * 0.87).with_rotation(Quat::from_rotation_y(PI * 0.5 - a));
        w.block(t, vec3(0.37, 0.055, 0.20), [mat::CONCRETE, mat::STONE_B, mat::LEAF], [0.4 * d.f(), 0.1], 90 + k as u32);
    }
    // ritti, saette e rullo con la fune
    for e in [-1.0f32, 1.0] {
        plank(&mut w, vec3(e * 0.98, 0.30, 0.0), vec3(e * 0.98, 2.86, 0.0), Vec3::Z, 0.075, 0.075);
        for z in [-1.0f32, 1.0] {
            plank(&mut w, vec3(e * 0.98, 1.95, 0.04 * z), vec3(e * 0.98, 2.42, 0.62 * z), Vec3::X, 0.035, 0.03);
            // il puntone della tettoia
            plank(&mut w, vec3(e * 0.98, 2.84, 0.0), vec3(e * 0.98, 2.84 - 0.62 * 1.08, 1.08 * z), Vec3::X, 0.04, 0.045);
        }
    }
    plank(&mut w, vec3(-1.18, 2.80, 0.0), vec3(1.18, 2.80, 0.0), Vec3::Y, 0.045, 0.05);
    s.rod(vec3(-0.84, 1.75, 0.0), vec3(0.84, 1.75, 0.0), 0.095, 14, mat::WOOD_X);
    s.rod(vec3(-1.12, 1.75, 0.0), vec3(1.16, 1.75, 0.0), 0.024, 8, mat::CAST);
    s.wire(&[vec3(1.14, 1.75, 0.0), vec3(1.17, 1.75, 0.0), vec3(1.18, 1.52, 0.10), vec3(1.20, 1.50, 0.11), vec3(1.40, 1.50, 0.11)], 0.018, 8, mat::CAST);
    if less < FAR {
        let coil: Vec<Vec3> = (0..=9 * 12).map(|i| { let a = i as f32 * TAU / 12.0; vec3(-0.20 + 0.045 * a / TAU, 1.75 + a.sin() * 0.112, a.cos() * 0.112) }).collect();
        s.wire(&coil, 0.019, 6, mat::HAY);
        s.rod(vec3(0.21, 1.75, 0.112), vec3(0.21, 1.20, 0.10), 0.017, 6, mat::HAY);
    } else {
        s.rod(vec3(-0.20, 1.75, 0.0), vec3(0.20, 1.75, 0.0), 0.12, 8, mat::HAY);
    }
    // il secchio di doghe
    s.within(Transform::from_xyz(0.21, 0.86, 0.10).with_rotation(Quat::from_rotation_z(0.10)), |s| {
        s.turn(Vec3::ZERO, &[vec2(0.0, 0.0), vec2(0.115, 0.0), vec2(0.145, 0.26), vec2(0.128, 0.26), vec2(0.105, 0.03), vec2(0.0, 0.03)], (0.0, TAU), 14, false, 0.0, mat::WOOD);
        for (y, r) in [(0.05, 0.122), (0.19, 0.139)] {
            s.rod(Vec3::Y * y, Vec3::Y * (y + 0.022), r + 0.004, 14, mat::CAST);
        }
        s.wire(&(0..=10).map(|i| { let a = PI * i as f32 / 10.0; vec3(a.cos() * 0.14, 0.25 + a.sin() * 0.12, 0.0) }).collect::<Vec<_>>(), 0.007, 6, mat::CAST);
    });
    // la tettoia di coppi
    let pitch = 0.62f32;
    let long = 1.12 * (1.0 + pitch * pitch).sqrt();
    for e in [-1.0f32, 1.0] {
        let up = vec3(0.0, pitch, -e).normalize();
        let out = vec3(0.0, 1.0, pitch * e).normalize();
        let q = Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out));
        let foot = vec3(0.0, 2.88 - pitch * 1.12, 1.12 * e);
        w.slab(Transform::from_translation(foot + up * long * 0.5).with_rotation(q), vec3(1.20, long * 0.5, 0.014), [mat::WOOD_X, 0, 0], [0.0; 2]);
        let (cols, rows) = if less < 4 { (12, 4) } else { (5, 2) };
        for i in 0..cols {
            let x = ((i as f32 + 0.5) / cols as f32 * 2.0 - 1.0) * 1.20;
            for j in 0..rows {
                if d.f() < 0.03 {
                    continue;
                }
                let gap = long / rows as f32;
                let y = (j as f32 + 0.5) * gap;
                let r = 1.20 / cols as f32 * 0.98;
                let at = |x: f32, z: f32| Transform::from_translation(foot + up * y + out * z + Vec3::X * x).with_rotation(q * Quat::from_rotation_x(0.05));
                let k = [(lump(vec2(x, y) * 1.7 + e, 95) - 0.45).max(0.0) * 1.4, 0.0];
                tile(&mut w, at(x + 1.20 / cols as f32, 0.055), gap + 0.07, r, [mat::TILE, mat::STONE_B, 0], k, true);
                tile(&mut w, at(x + 0.008 * d.s(), 0.035), gap + 0.07, r, [mat::TILE, mat::STONE_B, 0], k, false);
            }
        }
    }
    for k in 0..7 {
        let q = Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y));
        tile(&mut w, Transform::from_xyz(-1.03 + 0.343 * k as f32, 2.90, 0.0).with_rotation(q), 0.40, 0.12, [mat::TILE, mat::STONE_B, 0], [0.3 * d.f(), 0.0], false);
    }
    both(w, s)
}

pub fn stall(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(1901 + seed, 0);
    for (x, z, h) in [(-1.45, -0.9, 2.45), (1.45, -0.9, 2.45), (-1.45, 0.9, 2.05), (1.45, 0.9, 2.05)] {
        plank(&mut w, vec3(x, 0.0, z), vec3(x + 0.015 * d.s(), h, z), Vec3::Z, 0.045, 0.045);
    }
    // il banco: assi, grembiule, cavalletti e traverse
    for k in 0..6 {
        let z = -0.36 + 0.243 * k as f32;
        plank(&mut w, vec3(-1.5 - 0.03 * d.f(), 0.95 + 0.004 * d.s(), z), vec3(1.5 + 0.03 * d.f(), 0.95 + 0.004 * d.s(), z), Vec3::Y, 0.118, 0.022);
    }
    for (z, y) in [(0.90, 0.85), (-0.38, 0.86)] {
        plank(&mut w, vec3(-1.46, y, z), vec3(1.46, y, z), Vec3::Z, 0.07, 0.018);
    }
    for x in [-1.3f32, 1.3] {
        for e in [-1.0f32, 1.0] {
            plank(&mut w, vec3(x, 0.0, 0.25 + 0.46 * e), vec3(x, 0.92, 0.25 + 0.36 * e), Vec3::X, 0.045, 0.03);
        }
        plank(&mut w, vec3(x, 0.32, -0.16), vec3(x, 0.32, 0.66), Vec3::Y, 0.04, 0.02);
    }
    // telaio e telo a strisce: fa la pancia tra una stecca e l'altra, e davanti finisce a smerli
    let high = |x: f32, z: f32| 2.28 - 0.22 * z - 0.10 * (x * 2.1).cos().abs();
    for z in [-0.9f32, 0.0, 0.9] {
        for k in 0..6 {
            let (a, b) = (-1.5 + 0.5 * k as f32, -1.0 + 0.5 * k as f32);
            plank(&mut w, vec3(a, high(a, z) - 0.07, z), vec3(b, high(b, z) - 0.07, z), Vec3::Y, 0.028, 0.028);
        }
    }
    for x in [-1.45, 1.45] {
        plank(&mut w, vec3(x, high(x, -0.95) - 0.07, -0.95), vec3(x, high(x, 0.95) - 0.07, 0.95), Vec3::Y, 0.028, 0.028);
    }
    let dye = if seed == 0 { mat::SUIT } else { mat::STRIPE };
    let n = [uvec2(48, 16), uvec2(48, 16), uvec2(24, 8), uvec2(16, 4), uvec2(8, 2), uvec2(8, 1)][less];
    let torn = |p: Vec3| lump(vec2(p.x * 1.4 + seed as f32 * 5.0, p.z * 1.4), 96) + 0.08 * lump(vec2(p.x, p.z) * 9.0, 97) - 0.74;
    // una striscia alla volta: il colore cambia di netto
    for k in -4i32..4 {
        let (lo, hi) = (((k as f32 - 0.5) / 2.4).max(-1.6), ((k as f32 + 0.5) / 2.4).min(1.6));
        let m = if (k).rem_euclid(2) == 0 { mat::TAPE } else { dye };
        for up in [true, false] {
            let from = w.b.idx.len();
            grid(&mut w, uvec2((n.x / 8).max(1), n.y), |q| {
                let (x, z) = (lo + (hi - lo) * q.x, 1.05 - 2.1 * q.y);
                let sag = 0.05 * (z * PI / 0.9).sin().powi(2) + 0.015 * (x * 17.0 + z * 5.0).sin();
                vec3(x, high(x, z) - sag - if up { 0.0 } else { 0.008 }, z)
            }, !up, 0.012, |_| ([m, mat::GRIME, 0], [0.0; 2]));
            if less < 4 {
                clip(&mut w, from, torn);
            }
            // il volante davanti, con lo smerlo tondo
            let from = w.b.idx.len();
            grid(&mut w, uvec2(8, 3), |q| {
                let x = lo + (hi - lo) * q.x;
                let drop = 0.10 + 0.13 * (q.x * PI).sin().max(0.0).sqrt();
                vec3(x, high(x, 1.05) - 0.01 - drop * (1.0 - q.y), 1.055 + 0.02 * (x * 11.0).sin() * (1.0 - q.y) + if up { 0.0 } else { -0.006 })
            }, !up, 0.012, |_| ([m, mat::GRIME, 0], [0.12, 0.0]));
            let _ = from;
        }
    }
    // tre cassette di stecche, piene
    for k in 0..3 {
        let c = vec3(k as f32 - 1.0 + 0.03 * d.s(), 0.975, 0.25 + 0.04 * d.s());
        let q = Quat::from_rotation_y(0.10 * d.s());
        let at = |v: Vec3| c + q * v;
        for e in [-1.0f32, 1.0] {
            for y in [0.05, 0.16, 0.27] {
                plank(&mut w, at(vec3(-0.34, y, 0.35 * e)), at(vec3(0.34, y, 0.35 * e)), q * Vec3::Z, 0.045, 0.009);
                plank(&mut w, at(vec3(0.33 * e, y, -0.34)), at(vec3(0.33 * e, y, 0.34)), q * Vec3::X, 0.045, 0.009);
            }
            for x in [-1.0f32, 1.0] {
                plank(&mut w, at(vec3(0.31 * x, 0.0, 0.32 * e)), at(vec3(0.31 * x, 0.32, 0.32 * e)), q * Vec3::Z, 0.022, 0.022);
            }
        }
        plank(&mut w, at(vec3(-0.33, 0.015, 0.0)), at(vec3(0.33, 0.015, 0.0)), Vec3::Y, 0.33, 0.010);
        let kind = (k + seed as usize) % 3;
        let m = [mat::HAY, mat::TILE, mat::LEAF][kind];
        let r = [0.085f32, 0.062, 0.115][kind];
        let step = r * 1.75;
        let side = (0.62 / step) as i32;
        for layer in 0..2 {
            for i in 0..side {
                for j in 0..side {
                    let off = |i: i32| (i as f32 - (side - 1) as f32 * 0.5) * step;
                    let v = vec3(off(i) + 0.4 * layer as f32 * r, 0.16 + layer as f32 * r * 1.2, off(j) + 0.3 * layer as f32 * r);
                    if v.x.abs().max(v.z.abs()) > 0.33 - r || layer == 1 && d.f() < 0.35 || less > 3 && (i + j) % 2 == 0 {
                        continue;
                    }
                    let r = r * (0.90 + 0.18 * d.f());
                    let t = Transform::from_translation(at(v)).with_rotation(Quat::from_scaled_axis(d.way() * 3.0));
                    let bump = [0.10, 0.03, 0.22][kind] * r;
                    boulder(&mut w, t, Vec3::splat(r), r, r * 0.75, |p| bump * (lump(vec2(p.x + p.z, p.y) * 0.9 / r, 98) - 0.5), |_, _| ([m, mat::LEAF_C, 0], [0.25 * lump(v.xz() * 9.0, 99), 0.0]));
                }
            }
        }
    }
    // una stadera appesa al traverso
    if less < FAR {
        let c = vec3(0.92, high(0.92, 0.9) - 0.09, 0.9);
        s.rod(c, c - Vec3::Y * 0.26, 0.006, 6, mat::CAST);
        s.rod(c + vec3(-0.07, -0.28, 0.0), c + vec3(0.30, -0.245, 0.0), 0.009, 6, mat::BRASS);
        s.rod(c + vec3(0.17, -0.26, 0.0), c + vec3(0.17, -0.36, 0.0), 0.024, 10, mat::CAST);
        let pan = c + vec3(-0.07, -0.56, 0.0);
        for a in 0..3 {
            s.rod(c + vec3(-0.07, -0.28, 0.0), pan + way(a as f32 * TAU / 3.0) * 0.115 + Vec3::Y * 0.02, 0.003, 5, mat::CAST);
        }
        s.turn(pan, &[vec2(0.0, 0.0), vec2(0.08, 0.004), vec2(0.12, 0.028), vec2(0.115, 0.034), vec2(0.075, 0.012), vec2(0.0, 0.008)], (0.0, TAU), 18, true, 0.0, mat::BRASS);
    }
    both(w, s)
}

/// Una balla rotonda: strati avvolti, spago, e paglia che scappa.
pub fn bale(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(2001, 0);
    let c = Vec3::Y * 0.76;
    let (r, half) = (0.75f32, 0.66f32);
    // appena schiacciata dove tocca terra
    let round = |a: f32, z: f32| {
        let r = r + 0.030 * (lump(vec2(a * 5.0, z * 2.4), 11) - 0.5) + 0.016 * (lump(vec2(a * 2.0, z * 16.0), 12) - 0.5);
        c + vec3(a.cos() * r, (a.sin() * r).max(-0.74), z)
    };
    let n = [64, 64, 36, 20, 12, 8][less];
    let m = |p: Vec3| ([mat::HAY, mat::LEAF_C, 0], [0.35 * lump(vec2(p.x + p.y, p.z) * 3.0, 13), 0.0]);
    grid(&mut w, uvec2(n, n / 3), |q| round(q.x * TAU, (q.y * 2.0 - 1.0) * half), false, 0.4, m);
    for e in [-1.0f32, 1.0] {
        // la spirale sulla testa: ogni giro sporge un dito più di quello accanto
        grid(&mut w, uvec2(n, n / 3), |q| {
            let (a, t) = (q.x * TAU, q.y);
            let turn = (t * 7.0 + a / TAU).fract();
            let p = round(a, half) - c;
            let lip = if less < 4 { 0.030 * (turn * PI).sin() } else { 0.0 };
            c + vec3(p.x * t, p.y * t, e * (half + lip * (1.0 - t.powi(12)) - 0.02 + 0.02 * (lump(vec2(a.cos(), a.sin()) * t * 4.0, 14) - 0.5)))
        }, e > 0.0, 0.4, m);
    }
    for z in [-0.42f32, -0.14, 0.15, 0.44] {
        let ring: Vec<Vec3> = (0..=32).map(|i| { let a = i as f32 / 32.0 * TAU; c + (round(a, z) - c) * vec3(1.008, 1.008, 1.0) }).collect();
        s.wire(&ring, 0.007, 5, mat::TAPE);
    }
    for _ in 0..[700, 420, 140, 0, 0, 0][less] {
        let face = d.f() < 0.35;
        let a = d.f() * TAU;
        let (p, out) = if face {
            let e = if d.f() < 0.5 { -1.0 } else { 1.0 };
            let t = d.f().sqrt() * 0.95;
            (c + (round(a, 0.0) - c) * t + Vec3::Z * e * half, Vec3::Z * e)
        } else {
            (round(a, d.s() * half), vec3(a.cos(), a.sin(), 0.0))
        };
        let along = out.cross(if face { vec3(a.cos(), a.sin(), 0.0) } else { Vec3::Z });
        w.leaf(p - out * 0.01, (along + out * 0.45 * d.f() + d.way() * 0.35).normalize(), out, 0.10 + 0.14 * d.f(), 0.006, out, [mat::HAY, 0, 0], 0.0, 0.5);
    }
    both(w, s)
}

/// Un tratto di muretto a secco: corsi di pietre spaccate, piatte e spigolose, che combaciano quasi, più grosse in basso; fughe
/// buie; in cima lastre larghe posate di piatto. Agli estremi l'altezza è sempre la stessa, così i tratti si continuano.
pub fn drywall(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    // Le pietre sono le stesse a ogni distanza: da lontano ognuna ha solo meno facce. Prima si facevano più grosse, e a ogni
    // cambio di versione il tratto si rifaceva con altre pietre: camminando nei campi i muretti sembravano traballare.
    // Quindi qui dentro i sorteggi non dipendono mai da `less`
    let mut d = Dice(7300 + seed, 0);
    // un tratto su tre ha ceduto
    let slump = if seed % 3 == 2 { 0.34 } else { 0.0 };
    let gap = 0.45 * d.s();
    let top = |x: f32| {
        let mid = 1.0 - (x / 1.5).powi(4).min(1.0);
        0.66 + mid * (0.10 * (lump(vec2(x * 1.3, seed as f32 * 7.0), 91) - 0.5) - slump * (-((x - gap) / 0.42).powi(2)).exp())
    };
    let half = |y: f32| 0.315 - 0.085 * y;
    // i letti fra un corso e l'altro: ondeggiano, e chi sta sopra poggia su chi sta sotto
    let mut beds = vec![-0.55f32];
    while *beds.last().unwrap() < 0.80 {
        let y = *beds.last().unwrap();
        beds.push(y + (0.175 - 0.075 * ((y + 0.2) / 0.9).clamp(0.0, 1.0)) * (0.80 + 0.45 * d.f()));
    }
    // il cuore del muro: nelle fughe si vede solo buio
    for k in 0..8 {
        let (a, b) = (-1.5 + 0.375 * k as f32, -1.5 + 0.375 * (k + 1) as f32);
        for s in [-1.0f32, 1.0] {
            let at = |x: f32, y: f32| vec3(x, y, s * (half(y) - 0.075));
            let (ta, tb) = (top(a) - 0.05, top(b) - 0.05);
            w.quad([at(a, -0.5), at(b, -0.5), at(b, tb), at(a, ta)], Vec3::Z * s, [mat::ROCK, mat::STONE_B, 0], [0.0; 2], [0.95; 4], 0.3);
        }
        let (ta, tb) = (top(a) - 0.05, top(b) - 0.05);
        w.quad([vec3(a, ta, 0.24), vec3(b, tb, 0.24), vec3(b, tb, -0.24), vec3(a, ta, -0.24)], Vec3::Y, [mat::ROCK, mat::STONE_B, 0], [0.4, 0.0], [0.70; 4], 0.3);
    }
    for side in [-1.0f32, 1.0] {
        for j in 0..beds.len() - 1 {
            let bed = |x: f32, j: usize| beds[j] + 0.045 * (lump(vec2(x * 1.7 + j as f32 * 3.1, side * 2.0 + seed as f32), 93) - 0.5) + 0.020 * (x * 5.0 + j as f32 * 2.0).sin();
            let mut x = -1.52 - 0.12 * d.f();
            let mut lean = 0.02 * d.s();
            while x < 1.46 {
                let tall = beds[j + 1] - beds[j];
                let long = tall * (1.1 + 2.3 * d.f() * d.f().sqrt());
                let mut end = x + long;
                if end > 1.40 {
                    end = 1.53;
                }
                let next = 0.028 * d.s();
                let (a, b, la, lb) = (x, end, lean, next);
                (x, lean) = (end, next);
                let c = (a + b) * 0.5;
                if bed(c, j) + tall * 0.55 > top(c) {
                    continue;
                }
                // ogni tanto al posto di una pietra ce ne sono due sottili, una sull'altra
                let split = tall > 0.10 && d.f() < 0.16;
                let cuts: &[(f32, f32)] = if split { &[(0.0, 0.46), (0.46, 1.0)] } else { &[(0.0, 1.0)] };
                for (lo, hi) in cuts {
                    let joint = 0.006 + 0.006 * d.f();
                    let at = |x: f32, v: f32| vec2(x + if x < c { la } else { lb } * (v - 0.5), bed(x, j).lerp(bed(x, j + 1), v));
                    // gli angoli sono scheggiati, ognuno per conto suo
                    let nick: [f32; 4] = std::array::from_fn(|_| if d.f() < 0.55 { 0.10 + 0.24 * d.f() } else { 0.03 });
                    let (l, h) = (b - a, hi - lo);
                    let n = |k: usize| (nick[k] * tall / l).min(0.4);
                    let ring = [
                        at(a + l * n(0), *lo),
                        at(b - l * n(1), *lo),
                        at(b, lo + h * nick[1]),
                        at(b, hi - h * nick[2]),
                        at(b - l * n(2), *hi),
                        at(a + l * n(3), *hi),
                        at(a, hi - h * nick[3]),
                        at(a, lo + h * nick[0]),
                    ];
                    let mid = ring.iter().sum::<Vec2>() / 8.0;
                    let ring = ring.map(|q| q - (q - mid).normalize_or_zero() * joint);
                    let out = half(mid.y) + 0.030 * d.s();
                    let tilt = vec2(0.10 * d.s(), 0.14 * d.s());
                    let to = |q: Vec2, z: f32| vec3(q.x, q.y, side * (out + z + tilt.dot(q - mid)));
                    split_stone(&mut w, &to, Vec3::Z * side, &ring, mid, (0.10, 0.95), &mut d);
                    // chi sporge sopra il cuore si vede anche da dietro
                    if ring.iter().any(|q| q.y > top(q.x) - 0.07) {
                        for i in 1..7 {
                            let p = [0, i, i + 1].map(|k| to(ring[k], -0.10));
                            let at = p.map(|p| w.put(p, Vec3::Z * -side, [mat::ROCK, mat::STONE_B, 0], [0.3, 0.0], 0.62, 0.1));
                            w.b.idx.extend(if side > 0.0 { [at[0], at[2], at[1]] } else { at });
                        }
                    }
                }
            }
        }
    }
    // le teste del tratto: una pietra per corso, larga quanto il muro. Si vedono ai varchi e dove il vicino è crollato
    for side in [-1.0f32, 1.0] {
        for j in 0..beds.len() - 1 {
            let (lo, hi) = (beds[j] + 0.008, beds[j + 1] - 0.008);
            if (lo + hi) * 0.5 > top(1.5 * side) - 0.02 {
                break;
            }
            let (a, b) = (half(lo) - 0.03, half(hi) - 0.03);
            let cut = 0.35 * d.s();
            // a corsi alterni una pietra sola o due
            let parts: &[(f32, f32)] = if j % 2 == 0 { &[(-1.0, 1.0)] } else { &[(-1.0, cut), (cut, 1.0)] };
            for (l, r) in parts {
                let nick = 0.02 + 0.03 * d.f();
                let ring = [vec2(l * a + nick, lo), vec2(r * a - nick, lo), vec2(r * a - 0.006, lo + nick), vec2(r * b - 0.006, hi - nick), vec2(r * b - nick, hi), vec2(l * b + nick, hi), vec2(l * b + 0.006, hi - nick), vec2(l * a + 0.006, lo + nick)];
                let mid = ring.iter().sum::<Vec2>() / 8.0;
                let out = 1.49 + 0.02 * d.f();
                let to = |q: Vec2, z: f32| vec3(side * (out + z), q.y, q.x);
                split_stone(&mut w, &to, Vec3::X * side, &ring, mid, (0.10, 0.95), &mut d);
            }
        }
    }
    // le lastre di copertura: larghe quanto il muro, posate di piatto, qualcuna manca o è scivolata
    let mut x = -1.50;
    while x < 1.42 {
        let long = (0.20 + 0.34 * d.f() * d.f().sqrt());
        let c = x + long * 0.5;
        x += long + 0.012;
        let fell = d.f() < 0.10 || slump > 0.0 && (c - gap).abs() < 0.40;
        if fell {
            continue;
        }
        let thick = 0.036 + 0.040 * d.f();
        let rise = (top(c + 0.1) - top(c - 0.1)) / 0.2;
        let t = Transform::from_xyz(c, top(c) + 0.005, 0.020 * d.s())
            .with_rotation(Quat::from_rotation_z(rise.atan() + 0.08 * d.s()) * Quat::from_rotation_x(0.07 * d.s()) * Quat::from_rotation_y(0.16 * d.s()));
        slab(&mut w, t, vec2(long * 0.5, 0.25 + 0.060 * d.f()), thick, &mut d);
        // ogni tanto un sasso sopra, a tenerla
        if d.f() < 0.22 {
            let t = t * Transform::from_xyz(0.06 * d.s(), thick * 2.0 + 0.012, 0.12 * d.s()).with_rotation(Quat::from_rotation_y(d.f() * TAU));
            slab(&mut w, t, vec2(0.085, 0.065) * (0.8 + 0.5 * d.f()), 0.030, &mut d);
        }
    }
    w.done()
}
/// Una pietra spaccata vista di faccia: `ring` è il contorno, `to` porta (punto, sporgenza) sul muro, `n` guarda in fuori.
/// `(deep, dark)` = quanto è profonda, e quanto è buio là in fondo.
fn split_stone(w: &mut Work, to: &dyn Fn(Vec2, f32) -> Vec3, n: Vec3, ring: &[Vec2], mid: Vec2, (deep, dark): (f32, f32), d: &mut Dice) {
    let m = [mat::ROCK, mat::STONE_B, 0];
    let k = [0.85 * d.f(), 0.0];
    // una più chiara, una più scura
    let tone = 0.45 + 0.13 * d.f();
    let len = ring.len();
    let size = ring.iter().map(|q| q.distance(mid)).sum::<f32>() / len as f32;
    let bevel = (size * 0.16).min(0.016);
    let inner: Vec<Vec2> = ring.iter().map(|q| *q - (*q - mid).normalize_or_zero() * bevel).collect();
    // la faccia è rotta in due o tre piani attorno a un punto che non è mai il centro
    let peak = mid + vec2(d.s(), d.s()) * size * 0.35;
    let high = size * (0.03 + 0.13 * d.f());
    let level: Vec<f32> = (0..len).map(|_| -0.05 * size * d.f()).collect();
    if w.less > 3 {
        // lontano: una faccia sola coi quattro angoli
        let p: [Vec3; 4] = std::array::from_fn(|i| to((ring[(2 * i + len - 1) % len] + ring[2 * i]) * 0.5, 0.0));
        let back = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
        let at = p.map(|p| w.put(p, n, m, k, tone, size));
        w.b.idx.extend(if back { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] }.map(|i: usize| at[i]));
        return;
    }
    // senza lo smusso la faccia arriva fino alla fuga, o da lontano il muro sarebbe più buio
    let inner = if w.less > 2 { ring.to_vec() } else { inner };
    let flip = |p: [Vec3; 3]| {
        let q = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(n);
        if q.dot(n) < 0.0 { (-q, true) } else { (q, false) }
    };
    for i in 0..len {
        let j = (i + 1) % len;
        let p = [to(peak, high), to(inner[i], level[i]), to(inner[j], level[j])];
        let (q, back) = flip(p);
        let at = p.map(|p| w.put(p, (q + n * 0.25).normalize(), m, k, tone, size));
        w.b.idx.extend(if back { [at[0], at[2], at[1]] } else { at });
        if w.less > 2 {
            continue;
        }
        let e = to((ring[i] + ring[j]) * 0.5, 0.0) - to(mid, 0.0);
        let out = (e - n * e.dot(n)).normalize_or(n);
        w.quad([to(inner[i], level[i]), to(inner[j], level[j]), to(ring[j], -bevel * 1.1), to(ring[i], -bevel * 1.1)], (out + n).normalize(), m, k, [tone - 0.06, tone - 0.06, 0.60, 0.60], size);
        if w.less < 2 {
            w.quad([to(ring[i], -bevel * 1.1), to(ring[j], -bevel * 1.1), to(ring[j], -deep), to(ring[i], -deep)], out, m, k, [0.55, 0.55, dark, dark], size);
        }
    }
}
/// Una lastra posata di piatto, col contorno spezzato: `half` = mezze misure in pianta, `t` ne tiene la faccia di sotto.
fn slab(w: &mut Work, t: Transform, half: Vec2, thick: f32, d: &mut Dice) {
    let n = 9;
    let ring: Vec<Vec2> = (0..n)
        .map(|i| {
            let q = Vec2::from_angle((i as f32 + 0.5 + 0.35 * d.s()) / n as f32 * TAU);
            q / (q.x.abs().powi(6) + q.y.abs().powi(6)).powf(1.0 / 6.0) * (0.90 + 0.10 * d.f()) * half
        })
        .collect();
    let high = thick * 2.0;
    let to = |q: Vec2, z: f32| t * vec3(q.x, high + z * 0.5, q.y);
    split_stone(w, &to, t.rotation * Vec3::Y, &ring, Vec2::ZERO, (high * 2.0, 0.62), d);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Da lontano un muretto ha meno facce, ma le stesse pietre negli stessi posti: se cambiano, camminando sembra tremare.
    #[test]
    fn i_muretti_hanno_le_stesse_pietre_a_ogni_distanza() {
        for seed in 0..4 {
            let all: Vec<Vec<Vec3>> = (0..6)
                .map(|less| {
                    let m = drywall(seed, less);
                    m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect()
                })
                .collect();
            println!("MURETTO {seed}: vertici {:?}", all.iter().map(Vec::len).collect::<Vec<_>>());
            for less in 1..6 {
                let off = all[less].iter().filter(|p| !all[0].iter().any(|q| q.distance(**p) < 0.045)).count();
                assert!(off * 50 < all[less].len(), "{seed}, versione {less}: {off} punti su {} fuori posto", all[less].len());
            }
        }
    }
}
