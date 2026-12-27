//! L'acquedotto, pietra per pietra: pilastri, cunei degli archi, spalletta del canale. Stesse misure di `places::arches`.
use super::super::real::{Dice, Work};
use super::super::smith::Smith;
use super::{both, boulder};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::PI;

/// Luce dell'arco, dove nasce, e l'anello di cunei.
const R: f32 = 2.05;
const SPRING: f32 = 8.0;
const RING: f32 = 0.46;
const STONE: [u8; 3] = [mat::ASHLAR, mat::STONE_B, mat::LEAF];

/// Muschio dove cola il canale e ai piedi, pietre più scure a caso.
fn age(d: &mut Dice, p: Vec3) -> [f32; 2] {
    let drip = ((p.y - 9.5) / 3.0).clamp(0.0, 1.0) * lump(vec2(p.x * 0.8, p.z), 63);
    let foot = (1.0 - p.y / 1.4).clamp(0.0, 1.0);
    [0.7 * d.f(), ((lump(p.xy() * 0.7, 64) - 0.62 + 0.10 * foot + 0.20 * drip) * 2.5).clamp(0.0, 0.40)]
}

pub fn arches(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(1201 + seed, 0);
    let taper = |y: f32| 1.35 - 0.03 * y;
    // oltre la rottura, sopra zero; e quanto manca in cima
    let past = |x: f32, y: f32| {
        let rag = 1.4 * (lump(vec2(x, y) * 0.9, 77) - 0.5) + 0.5 * (lump(vec2(x, y) * 2.4, 78) - 0.5);
        let cut = if seed == 2 { (x - 1.2 - 0.32 * (9.0 - y)) * 0.9 + rag } else { -9.0 };
        let crest = if seed > 0 { y - 12.6 + 2.2 * (lump(vec2(x * 0.45, 3.0), 75 + seed) - 0.35).max(0.0) } else { -9.0 };
        cut.max(crest)
    };
    let lay = |w: &mut Work, d: &mut Dice, c: Vec3, h: Vec3| {
        let near = past(c.x, c.y);
        if near > 0.0 {
            return;
        }
        // vicino alla rottura le pietre si sono mosse
        let loose = (1.0 + near / 0.7).clamp(0.0, 1.0);
        let t = Transform::from_translation(c + vec3(d.s(), d.s() * 0.4, d.s()) * 0.05 * loose)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, d.s() * 0.06 * loose, d.s() * 0.10 * loose, d.s() * 0.06 * loose));
        let k = age(d, c);
        let seed = d.1 as u32;
        // qualcuna è mangiata più delle altre
        let h = h - vec3(0.004, 0.004, 0.030 * d.f() * d.f());
        w.block(t, h, STONE, k, seed);
    };
    let big: f32 = [1.0, 1.0, 1.0, 2.0, 2.0, 4.0][less];
    let course = 0.50 * big;
    // i pilastri: due pietre di fronte e tre di fianco, sfalsate a ogni corso
    for k in 0..4 {
        let c = -9.0 + 6.0 * k as f32;
        let (x0, x1) = ((c - 0.95).max(-9.0), (c + 0.95).min(9.0));
        let mut y = -1.0;
        let mut j = 0;
        while y < SPRING - 0.55 {
            let high = course.min(SPRING - 0.54 - y);
            let mid = y + high * 0.5;
            let odd = j % 2 == 0;
            let xs = if x1 - x0 < 1.0 { vec![x0, x1] } else { vec![x0, c + if odd { 0.26 } else { -0.26 }, x1] };
            let z = taper(mid);
            let zs = if odd { [-z, -z * 0.36, z * 0.30, z] } else { [-z, -z * 0.52, z * 0.42, z] };
            for v in xs.windows(2) {
                for u in zs.windows(2) {
                    let c = vec3((v[0] + v[1]) * 0.5, mid, (u[0] + u[1]) * 0.5);
                    lay(&mut w, &mut d, c, vec3((v[1] - v[0]) * 0.5, high * 0.5, (u[1] - u[0]) * 0.5));
                }
            }
            (y, j) = (y + high, j + 1);
        }
        // l'imposta, su due filari
        for (y, high, over) in [(7.56, 0.10, 0.09f32), (7.77, 0.11, 0.18)] {
            for e in [-1.0f32, 0.0, 1.0] {
                let z = taper(y) + over;
                let (a, b) = ((x0 - if k > 0 { over } else { 0.0 }), (x1 + if k < 3 { over } else { 0.0 }));
                if past((a + b) * 0.5, y) < 0.0 {
                    let g = age(&mut d, vec3(a, y, e));
                    w.block(Transform::from_xyz((a + b) * 0.5, y, e * z * 2.0 / 3.0), vec3((b - a) * 0.5, high, z / 3.0 - 0.004), [mat::CONCRETE, mat::STONE_B, mat::LEAF], g, 70 + k as u32 * 9);
                }
            }
        }
    }
    // gli archi: cunei veri, tre in profondità
    let m = [19, 19, 15, 11, 9, 7][less];
    for k in 0..3 {
        let c = -6.0 + 6.0 * k as f32;
        for j in 0..m {
            let (a, b) = (PI * j as f32 / m as f32 + 0.002, PI * (j + 1) as f32 / m as f32 - 0.002);
            let mid = vec2(c, SPRING) + Vec2::from_angle((a + b) * 0.5) * (R + 0.2);
            if past(mid.x, mid.y) > 0.0 {
                continue;
            }
            let key = j == m / 2;
            let deep = RING + if key { 0.12 } else if j % 2 == 0 { 0.04 } else { 0.0 };
            let on = |a: f32, r: f32| vec2(c, SPRING - 0.1) + Vec2::from_angle(a) * vec2(r, r + 0.1 * a.sin());
            let shape = [on(a, R), on(b, R), on(b, R + deep), on(a, R + deep)];
            let z = taper(mid.y) + 0.035 + if key { 0.05 } else { 0.0 };
            for e in [-1.0f32, 0.0, 1.0] {
                let slip = 0.012 * d.s();
                s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &shape, (e * z * 2.0 / 3.0 - z / 3.0 + 0.003 + slip, e * z * 2.0 / 3.0 + z / 3.0 - 0.003 + slip), Vec2::ZERO, mat::ASHLAR);
            }
        }
    }
    // i timpani e la spalletta: due pareti di conci, col canale in mezzo
    let mut y = SPRING - 0.1;
    let mut j = 0;
    while y < 12.2 {
        let high = (0.44 * big).min(12.24 - y);
        let mid = y + high * 0.5;
        // su questo corso l'arco prende da `c - bite` a `c + bite`
        let up = mid - SPRING + 0.1;
        let ring = R + 0.14;
        let bite = if up < ring { (ring * ring - up * up).max(0.0).sqrt() } else { 0.0 };
        let mut x = -9.0;
        while x < 8.99 {
            let wide = (0.62 + 0.46 * d.f()) * big.min(2.0);
            let mut to = (x + wide).min(9.0);
            let c = ((x / 6.0).round() * 6.0).clamp(-6.0, 6.0);
            if bite > 0.0 {
                if x > c - bite - 0.02 && x < c + bite {
                    x = c + bite;
                    continue;
                }
                let next = if x < c { c } else { c + 6.0 };
                if next < 7.0 && to > next - bite - 0.25 {
                    to = next - bite;
                }
            }
            if 9.0 - to < 0.25 {
                to = 9.0;
            }
            for e in [-1.0f32, 1.0] {
                let deep = if mid > 11.5 { (taper(mid) - 0.62) * 0.5 } else { 0.21 };
                lay(&mut w, &mut d, vec3((x + to) * 0.5, mid, e * (taper(mid) - deep)), vec3((to - x) * 0.5, high * 0.5, deep));
            }
            x = to;
        }
        (y, j) = (y + high, j + 1);
    }
    let _ = j;
    // il cordolo sotto il canale e i copertini in cima
    for (y, high, out, m) in [(11.42, 0.09, 0.10, mat::CONCRETE), (12.33, 0.085, 0.07, mat::CONCRETE)] {
        let n = (18.0 / (1.15 * big.min(2.0))) as i32;
        for k in 0..n {
            let x = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * 9.0;
            for e in [-1.0f32, 1.0] {
                let c = vec3(x, y, e * (taper(y) + out - 0.26));
                if past(x, y) < -0.05 && d.f() > 0.05 {
                    let t = Transform::from_translation(c).with_rotation(Quat::from_rotation_y(0.02 * d.s()));
                    let g = age(&mut d, c);
                    w.block(t, vec3(9.0 / n as f32 - 0.005, high, 0.26), [m, mat::STONE_B, mat::LEAF], g, 500 + k as u32);
                }
            }
        }
    }
    // il fondo del canale: malta liscia, e un filo di muschio
    let n = 24;
    for k in 0..n {
        let x = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * 9.0;
        if past(x, 11.6) < 0.0 {
            w.slab(Transform::from_xyz(x, 11.52, 0.0), vec3(9.0 / n as f32, 0.09, 0.66), [mat::CONCRETE, mat::LEAF, 0], [0.45 * lump(vec2(x, 1.0), 65), 0.0]);
        }
    }
    // la rottura: il nucleo di sassi e malta che riempiva il muro
    if seed == 2 && less < 5 {
        for _ in 0..[420, 420, 240, 110, 50, 0][less] {
            let y = 12.2 * d.f().sqrt();
            // il filo della rottura a questa altezza
            let mut x = -9.0;
            while past(x, y) < -0.12 && x < 9.0 {
                x += 0.08;
            }
            let c = x - ((x / 6.0).round().clamp(-1.0, 1.0)) * 6.0;
            if y < SPRING && c.abs() < R || vec2(c, y - SPRING).length() < R + 0.25 && y > SPRING || x > 8.9 {
                continue;
            }
            let r = 0.12 + 0.17 * d.f();
            let c = vec3(x - 0.10 - 0.25 * d.f(), y, d.s() * (taper(y) - 0.32));
            let t = Transform::from_translation(c).with_rotation(Quat::from_scaled_axis(d.way() * 3.0));
            w.block(t, vec3(r * 1.2, r * 0.75, r), [mat::STONE_B, mat::ASHLAR, 0], [0.6 * d.f(), 0.0], d.1 as u32);
        }
    }
    both(w, s)
}

/// Un pezzo di arcata caduto: conci ancora legati, gli altri sparsi attorno.
pub fn block(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut d = Dice(1301 + seed, 0);
    let tilt = [0.22f32, -0.3][seed as usize % 2];
    let home = Transform::from_rotation(Quat::from_rotation_z(tilt));
    let mut y = -0.70;
    let mut j = 0;
    while y < 1.6 {
        let high = 0.40 + 0.10 * d.f();
        let mut x = -1.9 + if j % 2 == 0 { 0.0 } else { 0.35 };
        while x < 1.75 {
            let wide = (0.55 + 0.40 * d.f()).min(1.9 - x);
            for z in [-0.80f32, 0.0, 0.80] {
                let c = vec3(x + wide * 0.5, y + high * 0.5, z);
                let rag = 0.9 * (lump(vec2(c.x + z, c.y) * 1.3, 81 + seed) - 0.35).max(0.0) + 0.4 * (lump(vec2(c.x - z, c.y) * 3.0, 82) - 0.3).max(0.0);
                let edge = (c.x.abs() - 1.55).max((c.y - 0.5).abs() - 0.85).max(z.abs() - 0.9);
                if edge + rag > 0.42 {
                    continue;
                }
                let t = home * Transform::from_translation(c + d.way() * 0.02).with_rotation(Quat::from_scaled_axis(d.way() * 0.04));
                let k = age(&mut d, t.translation);
                w.block(t, vec3(wide * 0.5 - 0.005, high * 0.5 - 0.005, 0.395), STONE, k, d.1 as u32);
            }
            x += wide;
        }
        (y, j) = (y + high, j + 1);
    }
    for k in 0..6 {
        let a = k as f32 * 1.9 + seed as f32;
        let r = 0.10 + 0.07 * d.f();
        let t = Transform::from_xyz(1.9 * a.cos(), 0.03, 1.2 * a.sin()).with_rotation(Quat::from_scaled_axis(d.way()));
        boulder(&mut w, t, vec3(r * 1.3, r * 0.8, r), r * 0.35, 0.07, |p| 0.05 * (lump(p.xz() * 9.0, 6) - 0.5), |_, _| (STONE, [0.6, 0.0]));
    }
    w.done()
}
