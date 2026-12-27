//! La segheria: tettoia, carrello, lama, cataste, assi e gru. Stesse misure di `places.rs`.
use super::super::real::{Dice, FAR, Work};
use super::super::smith::Smith;
use super::{both, clip, grid, plank, way};
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

fn luck(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 77, 4), s)
}
/// Una testa segata: cerchi di crescita, una fenditura dal cuore. `out` guarda in fuori.
fn rings(w: &mut Work, c: Vec3, out: Vec3, r: f32, seed: f32) {
    let u = out.any_orthonormal_vector();
    let v = out.cross(u);
    let (n, m) = ([20, 20, 14, 10, 8, 6][w.less], [9, 9, 5, 2, 1, 1][w.less]);
    let hub = w.put(c, out, [mat::HAY, mat::WOOD, 0], [0.7, 0.0], 0.48, r);
    let mut last: Vec<u32> = vec![];
    for j in 1..=m {
        let t = j as f32 / m as f32;
        let ring: Vec<u32> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * TAU;
                let wob = 1.0 + 0.05 * (a * 2.0 + seed).sin() * t;
                let split = if i == (seed * 7.0) as i32 % n { 0.9 } else { 0.0 };
                let dark = if j == m { 0.9 } else if j % 2 == 0 { 0.45 } else { 0.12 };
                w.put(c + (u * a.cos() + v * a.sin()) * r * t * wob, out, [mat::HAY, mat::WOOD, 0], [f32::max(dark, split), 0.0], 0.48, r)
            })
            .collect();
        for i in 0..n as usize {
            let k = (i + 1) % n as usize;
            if last.is_empty() {
                w.b.idx.extend([hub, ring[i], ring[k]]);
            } else {
                w.b.idx.extend([last[i], ring[i], ring[k], last[i], ring[k], last[k]]);
            }
        }
        last = ring;
    }
}
/// Un tronco abbattuto, coi nodi dei rami tagliati.
fn log(w: &mut Work, a: Vec3, b: Vec3, r: f32, seed: f32, ends: (bool, bool)) {
    let n = [7, 7, 5, 3, 2, 2][w.less];
    let u = (b - a).normalize();
    let side = u.any_orthonormal_vector();
    let path: Vec<(Vec3, f32)> = (0..n).map(|i| { let t = i as f32 / (n - 1) as f32; (a.lerp(b, t) + side * 0.03 * (t * 5.0 + seed).sin(), r * (1.02 - 0.06 * t)) }).collect();
    w.limb(&path, [18, 18, 12, 9, 7, 6][w.less], mat::WOOD, 0.13, 0.48);
    if ends.0 {
        rings(w, a, -u, r * 1.0, seed);
    }
    if ends.1 {
        rings(w, b, u, r * 0.95, seed + 2.0);
    }
    if w.less < 2 {
        for k in 0..3 {
            let a0 = seed * 3.0 + k as f32 * 2.2;
            let out = (side * a0.cos() + u.cross(side) * a0.sin() + u * 0.35).normalize();
            let c = a.lerp(b, 0.18 + 0.29 * k as f32) + out * r * 0.80;
            w.limb(&[(c, 0.10), (c + out * r * 0.40, 0.065)], 8, mat::WOOD, 0.1, 0.48);
            rings(w, c + out * r * 0.40, out, 0.065, a0);
        }
    }
}

pub fn sawmill(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(1401, 0);
    let near = less < FAR;
    let roof = |z: f32| (6.0 - 0.24 * (z + 3.8)).min(6.0 + 0.45 * (z + 3.8));
    let beam = |w: &mut Work, a: Vec3, b: Vec3, up: Vec3, h: f32| plank(w, a, b, up, h, h);
    for i in 0..4 {
        let x = -7.2 + 4.8 * i as f32;
        for z in [-3.7f32, 3.7] {
            let top = roof(z) - 0.42;
            beam(&mut w, vec3(x, -0.8, z), vec3(x + 0.03 * d.s(), top, z), Vec3::Z, 0.165);
            // plinto di pietra e staffa
            w.block(Transform::from_xyz(x, -0.18, z), vec3(0.30, 0.42, 0.30), [mat::CONCRETE, mat::STONE_B, 0], [0.4 * d.f(), 0.0], i as u32 * 7);
            w.slab(Transform::from_xyz(x, 0.40, z), vec3(0.172, 0.13, 0.172), [mat::CAST, 0, 0], [0.0; 2]);
            for e in [-1.0f32, 1.0] {
                if (x + 1.4 * e).abs() < 7.6 {
                    let foot = if z > 0.0 { 2.60 } else { 4.15 };
                    beam(&mut w, vec3(x + 0.10 * e, foot, z), vec3(x + 1.45 * e, foot + 1.42, z), Vec3::Z, 0.085);
                }
            }
let (foot, z1) = (if z > 0.0 { 2.9 } else { 4.4 }, z - z.signum() * 1.0);
            beam(&mut w, vec3(x, foot, z - 0.10 * z.signum()), vec3(x, roof(z1) - 0.40, z1), Vec3::X, 0.08);
        }
        // il puntone lungo la falda
        let y = |z: f32| roof(z) - 0.30;
        beam(&mut w, vec3(x, y(-3.8), -3.8), vec3(x, y(4.3), 4.3), Vec3::Y, 0.14);
        beam(&mut w, vec3(x, y(-4.4), -4.4), vec3(x, y(-3.8), -3.8), Vec3::Y, 0.12);
    }
    for z in [-3.7f32, 3.7] {
        beam(&mut w, vec3(-7.9, roof(z) - 0.27, z), vec3(0.1, roof(z) - 0.27, z), Vec3::Y, 0.145);
        beam(&mut w, vec3(-0.1, roof(z) - 0.28, z + 0.02), vec3(7.9, roof(z) - 0.26, z), Vec3::Y, 0.145);
    }
    if near {
        for z in [-2.2, -0.7, 0.8, 2.3] {
            beam(&mut w, vec3(-8.2, roof(z) - 0.11, z), vec3(8.2, roof(z) - 0.11, z), Vec3::Y, 0.05);
        }
    }
    // la copertura: un'asse larga per volta, col coprifilo; qualcuna manca, qualcuna è una lamiera arrugginita
    let k0 = (-8.4f32 / 0.62).floor() as i32;
    for k in k0..=(8.4 / 0.62) as i32 {
        let x = (k as f32 + 0.5) * 0.62;
        let (lift, wide) = (0.09 * luck(k, 92), 0.31);
        if x.abs() > 8.5 {
            continue;
        }
        let y = |z: f32| roof(z) + 0.02 + lift * 0.5;
        let from = if luck(k, 91) < 0.07 { -1.0 } else { 4.6 };
        if luck(k, 93) < 0.12 {
            let from = w.b.idx.len();
            for up in [true, false] {
                grid(&mut w, uvec2(if near { 24 } else { 6 }, 8), |q| {
                    let z = 4.6 - 8.4 * q.y;
                    vec3(x + (q.x * 2.0 - 1.0) * (wide + 0.05), y(z) + 0.05 + 0.022 * (q.x * TAU * 5.0).sin() + 0.05 * (lump(vec2(x, z) * 0.8, 8) - 0.5) - if up { 0.0 } else { 0.012 }, z)
                }, !up, 0.012, |p| ([mat::PAINT, mat::IRON, 0], [((lump(p.xz() * 2.0, 9) - 0.3) * 3.0).clamp(0.0, 1.0), 0.0]));
            }
            clip(&mut w, from, |p| 0.05 * (lump(vec2(p.x * 7.0, p.z), 7) - 0.5) + p.z - 4.55);
        } else {
            let over = 0.10 * d.s();
            let warp = 0.02 * d.s();
            plank(&mut w, vec3(x, y(-3.8) + warp, -3.8), vec3(x, y(from) - warp, from + over), Vec3::Y, wide - 0.012, 0.030);
            if near && from > 0.0 {
                plank(&mut w, vec3(x + wide, y(-3.8) + 0.055, -3.8), vec3(x + wide, y(4.5) + 0.055, 4.5 + 0.08 * d.s()), Vec3::Y, 0.055, 0.016);
            }
        }
        plank(&mut w, vec3(x, y(-4.6), -4.6 - 0.05 * d.f()), vec3(x, y(-3.75), -3.75), Vec3::Y, wide - 0.012, 0.030);
    }
    // il tavolato a terra
    for k in 0..28 {
        let x = -8.1 + 0.6 * k as f32;
        let gap = d.f() < 0.05;
        plank(&mut w, vec3(x, 0.025 + 0.008 * d.s(), -4.2 - 0.05 * d.f()), vec3(x, 0.025 + 0.008 * d.s(), if gap { 0.4 } else { 4.2 + 0.05 * d.f() }), Vec3::Y, 0.282, 0.035);
    }
    for z in [-4.0, -1.4, 1.4, 4.0] {
        beam(&mut w, vec3(-8.2, -0.16, z), vec3(8.2, -0.16, z), Vec3::Y, 0.13);
    }
    // mezza parete dietro, a doghe sovrapposte
    for j in 0..14 {
        let y = 0.14 + 0.235 * j as f32;
        if y > 2.75 + 0.6 * luck(j / 2, 94) {
            continue;
        }
        // ogni filare è di due assi, giuntate su un ritto; una ha perso un chiodo
        let joint = [-2.4, 0.1, -4.6][j as usize % 3];
        let droop = if j == 8 { -0.55 } else { 0.0 };
        let lean = vec3(0.0, 0.16, 1.0);
        let out = -3.90 + 0.012 * d.s();
        plank(&mut w, vec3(-7.35 + 0.25 * d.f(), y + 0.008 * d.s(), out), vec3(joint - 0.01, y, out), lean, 0.121, 0.016);
        if j != 11 {
            plank(&mut w, vec3(joint + 0.01, y, out + 0.008), vec3(2.5 - 0.7 * luck(j, 95), y + droop + 0.008 * d.s(), out + 0.008), lean, 0.121, 0.016);
        }
    }
    // binario, traverse, e il carrello col tronco
    for e in [-1.0f32, 1.0] {
        let z = 0.2 + 0.62 * e;
        s.bx(vec3(0.0, 0.555, z), vec3(8.4, 0.012, 0.065), 0.004, mat::CAST);
        s.bx(vec3(0.0, 0.62, z), vec3(8.4, 0.060, 0.012), 0.003, mat::CAST);
        s.bx(vec3(0.0, 0.695, z), vec3(8.4, 0.020, 0.034), 0.006, mat::STEEL);
    }
    for k in -5..=5 {
        let x = k as f32 * 1.6;
        beam(&mut w, vec3(x, 0.42, -0.62), vec3(x, 0.42, 1.02), Vec3::Y, 0.12);
        for z in [-0.42, 0.82] {
            beam(&mut w, vec3(x, 0.04, z), vec3(x, 0.32, z), Vec3::X, 0.10);
        }
    }
    let axis = |x: f32| vec3(x, 1.26, 0.2);
    // intero dopo la lama, in due mezze prima; dove è passata resta il legno chiaro
    let mut part = |keep: &dyn Fn(Vec3) -> f32| {
        let from = w.b.idx.len();
        log(&mut w, axis(-6.4), axis(0.35), 0.55, 1.3, (true, true));
        clip(&mut w, from, keep);
    };
    part(&|p| -1.6 - p.x);
    part(&|p| (p.x + 1.6).max(p.z - 0.16));
    part(&|p| (p.x + 1.6).max(0.24 - p.z));
    for e in [-1.0f32, 1.0] {
        let from = w.b.idx.len();
        grid(&mut w, uvec2(12, 6), |q| vec3(-6.4 + 4.8 * q.x, 0.70 + 1.12 * q.y, 0.2 + e * 0.04), e > 0.0, 0.3, |_| ([mat::HAY, 0, 0], [0.0; 2]));
        clip(&mut w, from, |p| vec2(p.y - 1.26, p.z - 0.2).length() - 0.54);
    }
    for x in [-5.6, -3.6, -1.7] {
        // le ganasce del carrello
        beam(&mut w, vec3(x, 0.74, -0.52), vec3(x, 0.74, 0.92), Vec3::Y, 0.06);
        for e in [-1.0f32, 1.0] {
            s.rod(vec3(x, 0.72, 0.2 + 0.66 * e), vec3(x, 1.15, 0.2 + 0.66 * e), 0.028, 8, mat::CAST);
            s.rod(vec3(x, 1.15, 0.2 + 0.66 * e), vec3(x, 1.27, 0.2 + 0.50 * e), 0.022, 8, mat::CAST);
            s.within(Transform::from_xyz(x + 0.25, 0.80, 0.2 + 0.62 * e).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| s.turn(Vec3::ZERO, &[vec2(0.0, -0.04), vec2(0.11, -0.04), vec2(0.09, 0.04), vec2(0.0, 0.04)], (0.0, TAU), 14, true, 0.0, mat::CAST));
        }
    }
    saw(&mut w, &mut s, less);
    // la segatura
    let heap = |x: f32, z: f32| 1.15 - 0.42 * vec2(x - 2.7, (z + 1.2) * 1.2).length().powf(1.15) + 0.15 * lump(vec2(x, z) * 2.0, 95) + 0.03 * (lump(vec2(x, z) * 8.0, 96) - 0.5);
    let from = w.b.idx.len();
    let n = [36, 36, 20, 12, 8, 6][less];
    grid(&mut w, uvec2(n, n), |q| {
        let (x, z) = (2.7 + 5.4 * (0.5 - q.x), -1.2 + 5.0 * (q.y - 0.5));
        vec3(x, heap(x, z), z)
    }, false, 0.3, |_| ([mat::HAY, mat::WOOD, 0], [0.25, 0.0]));
    clip(&mut w, from, |p| 0.03 - p.y);
    if less < 2 {
        for _ in 0..500 {
            let (x, z) = (2.7 + 2.6 * d.s(), -1.2 + 2.2 * d.s());
            // trucioli arricciati
            w.leaf(vec3(x, heap(x, z).max(0.06) + 0.005, z), (d.way() * vec3(1.0, 0.4, 1.0)).normalize_or(Vec3::X), d.way(), 0.04 + 0.08 * d.f(), 0.012, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.5);
        }
    }
    both(w, s)
}
/// La lama coi denti a uncino, l'albero, il motore e la cinghia.
fn saw(w: &mut Work, s: &mut Smith, less: usize) {
    let c = vec3(0.95, 1.15, 0.2);
    let teeth = [44, 44, 32, 24, 12, 8][less];
    for k in 0..teeth {
        let step = TAU / teeth as f32;
        let a = k as f32 * step;
        let on = |a: f32, r: f32| Vec2::from_angle(a) * r;
        // uno spicchio di disco con il suo dente
        s.pull(c, (Vec3::X, Vec3::Y), &[on(a, 0.20), on(a, 0.94), on(a + step * 0.15, 1.04), on(a + step, 0.95), on(a + step, 0.20)], (-0.012, 0.012), Vec2::ZERO, mat::STEEL);
    }
    s.rod(c - Vec3::Z * 0.10, c + Vec3::Z * 1.30, 0.055, 12, mat::STEEL);
    for z in [-0.045, 0.045] {
        s.rod(c + Vec3::Z * (z - 0.03), c + Vec3::Z * (z + 0.03), 0.21, 20, mat::CAST);
    }
    (0..6).for_each(|k| {
        let u = Vec2::from_angle(k as f32 * TAU / 6.0).extend(0.0) * 0.14;
        s.rod(c + u - Vec3::Z * 0.11, c + u - Vec3::Z * 0.07, 0.024, 6, mat::STEEL);
    });
    // il supporto dell'albero
    for z in [0.62, 1.12] {
        s.bx(vec3(0.95, 0.80, z), vec3(0.16, 0.42, 0.07), 0.02, mat::CAST);
        s.rod(vec3(0.95, 1.15, z - 0.09), vec3(0.95, 1.15, z + 0.09), 0.12, 16, mat::CAST);
    }
    // il motore: basamento, cassa a lame, volano, scarico
    s.bx(vec3(0.95, 0.18, 2.1), vec3(0.74, 0.14, 0.58), 0.02, mat::CAST);
    s.bx(vec3(0.95, 0.86, 2.14), vec3(0.62, 0.56, 0.48), 0.05, mat::PAINT);
    s.bx(vec3(0.95, 1.52, 2.14), vec3(0.42, 0.14, 0.36), 0.03, mat::CAST);
    if less < FAR {
        for k in 0..9 {
            s.bx(vec3(0.95, 0.48 + 0.09 * k as f32, 2.64), vec3(0.46, 0.012, 0.030), 0.004, mat::CAST);
            s.bx(vec3(0.95, 1.40 + 0.030 * k as f32, 2.14), vec3(0.47, 0.007, 0.41), 0.002, mat::CAST);
        }
    }
    s.wire(&[vec3(1.35, 1.40, 2.3), vec3(1.55, 1.42, 2.3), vec3(1.62, 1.52, 2.3), vec3(1.62, 1.68, 2.3)], 0.045, 10, mat::IRON);
    let fly = |s: &mut Smith, c: Vec3, r: f32| s.within(Transform::from_translation(c).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
        s.turn(Vec3::ZERO, &[vec2(r - 0.07, -0.07), vec2(r, -0.07), vec2(r + 0.01, 0.0), vec2(r, 0.07), vec2(r - 0.07, 0.07), vec2(r - 0.07, -0.07)], (0.0, TAU), if less < FAR { 32 } else { 14 }, true, 0.0, mat::CAST);
        (0..5).for_each(|k| s.rod(Vec3::ZERO, way(k as f32 * TAU / 5.0) * (r - 0.05), 0.032, 8, mat::CAST));
        s.rod(Vec3::Y * -0.10, Vec3::Y * 0.10, 0.10, 14, mat::CAST);
    });
    fly(s, vec3(0.95, 1.15, 1.42), 0.54);
    s.rod(vec3(0.95, 1.15, 1.3), vec3(0.95, 1.15, 1.7), 0.05, 10, mat::STEEL);
    // il piano di lavoro ai lati della lama
    for e in [-1.0f32, 1.0] {
        plank(w, vec3(0.0, 0.79, 0.2 + 0.22 * e), vec3(2.3, 0.79, 0.2 + 0.22 * e), Vec3::Y, 0.15, 0.03);
    }
}

pub fn logs(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let half = [3.1f32, 2.5][seed as usize % 2];
    for row in 0..4 {
        let n = 4 - row;
        for k in 0..n {
            let z = (k as f32 - (n - 1) as f32 * 0.5) * 0.92;
            let i = row * 7 + k + seed as i32 * 40;
            let r = 0.45 + 0.04 * luck(i, 96);
            let y = 0.34 + 0.74 * row as f32;
            log(&mut w, vec3(-half + 0.35 * luck(i, 98), y, z), vec3(half - 0.5 * luck(i, 97), y, z), r, i as f32 * 0.7, (true, true));
        }
    }
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            let at = |y: f32| vec3(x * (half - 0.9), y, z * (1.88 + 0.02 * y));
            w.limb(&[(at(-0.12), 0.12), (at(0.9), 0.11), (at(1.9), 0.10)], 9, mat::WOOD, 0.10, 0.48);
            rings(&mut w, at(1.9), Vec3::Y, 0.10, x + z * 0.4 + 2.0);
        }
    }
    w.done()
}

pub fn planks(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut d = Dice(1501, 0);
    for k in 0..5 {
        let y = 0.4 * k as f32;
        let slide = 0.18 * (luck(k, 101) - 0.5);
        for x in [-1.6, 0.0, 1.6] {
            plank(&mut w, vec3(x, y + 0.09, -0.94), vec3(x, y + 0.09, 0.94), Vec3::Y, 0.075, 0.085);
        }
        // due assi per strato, una sull'altra
        for (j, z) in [-0.72f32, -0.36, 0.0, 0.36, 0.72].into_iter().enumerate() {
            for h in [0.235, 0.340] {
                if k == 4 && (h > 0.3 && j % 2 == 1) {
                    continue;
                }
                let (a, b) = (slide - 2.05 + 0.10 * d.f(), slide + 2.05 - 0.10 * d.f());
                let bow = 0.012 * d.s();
                let c = vec3((a + b) * 0.5, y + h + bow, z);
                let turn = Quat::from_euler(EulerRot::XYZ, 0.015 * d.s(), 0.012 * d.s(), 0.004 * d.s());
                w.slab(Transform::from_translation(c).with_rotation(turn), vec3((b - a) * 0.5, 0.046, 0.165), [mat::WOOD_X, mat::TAPE, 0], [0.30 + 0.25 * d.f(), 0.0]);
            }
        }
    }
    w.done()
}

pub fn crane(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let beam = |w: &mut Work, a: Vec3, b: Vec3, up: Vec3, h: f32| plank(w, a, b, up, h, h);
    beam(&mut w, vec3(0.0, -0.8, 0.0), vec3(0.0, 8.0, 0.0), Vec3::Z, 0.23);
    for k in 0..4 {
        let u = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z][k];
        beam(&mut w, u * 1.35 - Vec3::Y * 0.1, u * 0.15 + Vec3::Y * 1.9, Vec3::Y.cross(u), 0.12);
        beam(&mut w, u * 0.1 + Vec3::Y * 0.05, u * 1.55 + Vec3::Y * 0.05, Vec3::Y, 0.14);
    }
    // il braccio di due travi affiancate, la saetta, il contrappeso
    for z in [-0.17, 0.17] {
        plank(&mut w, vec3(-0.15, 4.10, z), vec3(5.75, 8.30, z), Vec3::Z, 0.17, 0.06);
        plank(&mut w, vec3(0.25, 7.55, z), vec3(-2.75, 7.20, z), Vec3::Z, 0.13, 0.055);
        plank(&mut w, vec3(0.0, 7.4, z * 0.9), vec3(3.0, 6.36, z * 0.9), Vec3::Z, 0.10, 0.05);
    }
    for y in [1.9, 4.2, 7.45] {
        s.bx(vec3(0.0, y, 0.0), vec3(0.25, 0.06, 0.25), 0.01, mat::CAST);
    }
    for (x, y) in [(0.0, 4.2), (2.9, 6.36), (0.0, 7.45)] {
        for z in [-0.26, 0.24] {
            s.rod(vec3(x, y, z), vec3(x, y, z + 0.03), 0.045, 6, mat::STEEL);
        }
    }
    // la cassa di pietre che fa da contrappeso
    let mut d = Dice(1601, 0);
    let c = vec3(-2.7, 6.9, 0.0);
    for e in [-1.0f32, 1.0] {
        for j in 0..4 {
            let y = -0.42 + 0.25 * j as f32;
            plank(&mut w, c + vec3(-0.52, y, 0.47 * e), c + vec3(0.52, y, 0.47 * e), Vec3::Z, 0.115, 0.022);
            plank(&mut w, c + vec3(0.47 * e, y, -0.48), c + vec3(0.47 * e, y, 0.48), Vec3::X, 0.115, 0.022);
        }
        for z in [-0.3, 0.3] {
            s.bx(c + vec3(0.505 * e, 0.0, z), vec3(0.008, 0.56, 0.03), 0.003, mat::CAST);
        }
    }
    w.slab(Transform::from_translation(c - Vec3::Y * 0.52), vec3(0.50, 0.025, 0.50), [mat::WOOD_X, 0, 0], [0.0; 2]);
    for i in 0..9 {
        let p = c + vec3((i % 3) as f32 * 0.30 - 0.30, 0.40 + 0.10 * d.f(), (i / 3) as f32 * 0.30 - 0.30);
        w.block(Transform::from_translation(p).with_rotation(Quat::from_scaled_axis(d.way())), vec3(0.17, 0.13, 0.15), [mat::STONE_B, mat::ROCK, 0], [0.6 * d.f(), 0.0], i as u32);
    }
    // funi, carrucola, tenaglia da tronchi
    s.rod(vec3(0.0, 7.95, 0.0), vec3(5.5, 8.42, 0.0), 0.022, 8, mat::CAST);
    s.rod(vec3(0.0, 7.95, 0.0), vec3(-2.6, 7.42, 0.0), 0.022, 8, mat::CAST);
    s.within(Transform::from_xyz(5.6, 8.1, 0.0).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
        s.turn(Vec3::ZERO, &[vec2(0.0, -0.06), vec2(0.36, -0.06), vec2(0.30, 0.0), vec2(0.36, 0.06), vec2(0.0, 0.06)], (0.0, TAU), 22, true, 0.0, mat::CAST);
        s.rod(Vec3::Y * -0.26, Vec3::Y * 0.26, 0.05, 10, mat::STEEL);
    });
    s.rod(vec3(5.93, 8.05, 0.0), vec3(5.62, 4.45, 0.0), 0.020, 8, mat::LEATHER);
    s.rod(vec3(5.30, 8.05, 0.0), vec3(5.58, 4.45, 0.0), 0.020, 8, mat::LEATHER);
    s.bx(vec3(5.6, 4.36, 0.0), vec3(0.10, 0.14, 0.05), 0.02, mat::CAST);
    for e in [-1.0f32, 1.0] {
        let claw: Vec<Vec3> = (0..=12).map(|i| { let t = i as f32 / 12.0; let a = 1.45 - 2.7 * t; vec3(5.6 + e * (0.06 + 0.32 * a.cos()), 3.92 + 0.33 * a.sin(), 0.02 * e) }).collect();
        s.wire(&claw, 0.032, 8, mat::CAST);
    }
    both(w, s)
}
