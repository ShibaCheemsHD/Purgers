//! I cantieri: tettoia, portale di cemento, serra, cassone, serbatoio sulle gambe, cassa di lamiera, muro. Stesse misure di
//! `sim/prop.rs`, coi conti dall'angolo e non dal centro.
use super::super::real::{Dice, FAR, Work};
use super::super::smith::{Smith, cut};
use super::gifts::hoop;
use super::{both, clip, grid, plank};
use crate::sim::prop::Wall;
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const STONE: [u8; 3] = [mat::CONCRETE, mat::STONE_B, mat::LEAF];

/// Fascetta di ferro attorno a un palo quadrato di mezza misura `h`, coi bulloni.
fn strap(s: &mut Smith, c: Vec3, h: f32, less: usize) {
    for k in 0..4 {
        s.within(Transform::from_translation(c).with_rotation(Quat::from_rotation_y(k as f32 * PI * 0.5)), |s| {
            s.bx(Vec3::Z * (h + 0.006), vec3(h + 0.012, 0.045, 0.006), 0.003, mat::STEEL);
            if less < FAR {
                for x in [-0.5f32, 0.5] {
                    s.rod(vec3(x * h, 0.0, h + 0.010), vec3(x * h, 0.0, h + 0.030), 0.016, 6, mat::CAST);
                }
            }
        });
    }
}
/// Lamiera grecata da `o` lungo `u`, alta `v`: la greca ha passo `step` e rientra di `deep` dalla parte opposta di `n`.
fn ribbed(w: &mut Work, o: Vec3, u: Vec3, v: Vec3, n: Vec3, step: f32, deep: f32, m: u8) {
    let long = u.length();
    let count = (long / step).round().max(1.0) as i32;
    if w.less >= FAR {
        w.quad([o, o + u, o + u + v, o + v], n, [m, 0, 0], [0.0; 2], [0.47; 4], 0.04);
        return;
    }
    let at = |x: f32, d: f32| o + u * (x / long).clamp(0.0, 1.0) - n * d;
    for k in 0..count {
        let x = k as f32 * step;
        let turn = [(0.0, 0.0), (0.38, 0.0), (0.50, deep), (0.88, deep), (1.0, 0.0)].map(|(t, d)| (x + t * step, d));
        for i in 0..4 {
            let (a, b) = (at(turn[i].0, turn[i].1), at(turn[i + 1].0, turn[i + 1].1));
            let mut side = (b - a).cross(v).normalize();
            if side.dot(n) < 0.0 {
                side = -side;
            }
            let dark = if i == 2 { 0.40 } else { 0.50 };
            w.quad([a, b, b + v, a + v], side, [m, 0, 0], [0.0; 2], [dark; 4], 0.04);
            w.quad([a - n * 0.012, b - n * 0.012, b + v - n * 0.012, a + v - n * 0.012], -side, [mat::IRON, 0, 0], [0.0; 2], [0.44; 4], 0.04);
        }
    }
}

pub fn shed(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(4001, 0);
    let (wide, deep) = (3.2f32, 2.4f32);
    for x in [0.08, wide - 0.08] {
        for z in [0.08, deep - 0.08] {
            w.block(Transform::from_xyz(x, 0.03, z), vec3(0.15, 0.07, 0.15), STONE, [0.4, 0.1], (x * 10.0 + z) as u32);
            plank(&mut w, vec3(x + 0.01 * d.s(), 0.08, z), vec3(x, 2.33, z), Vec3::Z, 0.076, 0.076);
            strap(&mut s, vec3(x, 0.22, z), 0.078, less);
            strap(&mut s, vec3(x, 2.12, z), 0.078, less);
            if less < FAR {
                // saette corte, incastrate tra palo e trave
                let (e, f) = ((wide * 0.5 - x).signum(), (deep * 0.5 - z).signum());
                plank(&mut w, vec3(x + e * 0.05, 2.02, z), vec3(x + e * 0.33, 2.33, z), Vec3::Z, 0.035, 0.05);
                plank(&mut w, vec3(x, 2.02, z + f * 0.05), vec3(x, 2.33, z + f * 0.33), Vec3::X, 0.035, 0.05);
            }
        }
    }
    for z in [0.08, deep - 0.08] {
        plank(&mut w, vec3(-0.14, 2.40, z), vec3(wide + 0.14, 2.40, z), Vec3::Y, 0.070, 0.078);
    }
    for x in [0.08, wide * 0.5, wide - 0.08] {
        plank(&mut w, vec3(x, 2.41, -0.12), vec3(x, 2.41, deep + 0.12), Vec3::Y, 0.060, 0.066);
    }
    // il tetto: due corsi per ogni tavola dei cubetti, con quelle che mancano al loro posto
    for k in 0..15 {
        let z = 0.08 + 0.16 * k as f32;
        let gap = (z / 0.08) as i32 % 4 == 3;
        let mut from = -0.10 - 0.06 * d.f();
        let y = 2.492 + 0.006 * d.s() + if k % 2 == 1 { 0.018 } else { 0.0 };
        for c in 0..8 {
            let gone = gap && hash3(IVec3::new(c, 0, (z / 0.08) as i32 / 4), 2) < 0.6;
            let x = 0.4 * c as f32;
            if gone {
                if x - from > 0.2 {
                    plank(&mut w, vec3(from, y, z), vec3(x + 0.06 * d.f(), y, z), Vec3::Y, 0.076, 0.012);
                }
                from = x + 0.4 - 0.06 * d.f();
            }
        }
        if wide - from > 0.2 {
            plank(&mut w, vec3(from, y, z), vec3(wide + 0.10 + 0.06 * d.f(), y + 0.01 * d.s(), z), Vec3::Y, 0.076, 0.012);
        }
        if less < 2 {
            for x in [0.08, wide * 0.5, wide - 0.08] {
                s.rod(vec3(x + 0.02 * d.s(), y + 0.010, z), vec3(x + 0.02 * d.s(), y + 0.017, z), 0.008, 6, mat::CAST);
            }
        }
    }
    // la toppa di lamiera, tenuta da due sassi
    ribbed(&mut w, vec3(0.30, 2.55, 0.35), Vec3::X * 1.44, Vec3::Z * 1.25, Vec3::Y, 0.12, 0.022, mat::IRON);
    for (k, p) in [vec3(0.55, 2.59, 0.70), vec3(1.45, 2.59, 1.25)].into_iter().enumerate() {
        w.block(Transform::from_translation(p).with_rotation(Quat::from_rotation_y(0.7 + k as f32)), vec3(0.11, 0.055, 0.08), STONE, [0.6, 0.1], 77 + k as u32);
    }
    // il fondo: assi verticali rotte ognuna a modo suo, su un corrente
    for k in 0..13 {
        let high = 2.3 * (0.35 + hash3(IVec3::new(k, 0, 0), 6)).min(1.0);
        let x = 0.24 * k as f32 + 0.085;
        if !(0.12..wide - 0.12).contains(&x) {
            continue;
        }
        let lean = 0.012 * d.s();
        plank(&mut w, vec3(x, 0.0, 0.030), vec3(x + lean, high - 0.10, 0.030), Vec3::Z, 0.082, 0.013);
        if high < 2.25 && less < FAR {
            for j in 0..3 {
                let q = vec3(x + lean - 0.055 + 0.055 * j as f32, high - 0.14, 0.030);
                plank(&mut w, q, q + vec3(0.012 * d.s(), 0.06 + 0.16 * d.f(), 0.01 * d.s()), Vec3::Z, 0.024, 0.010);
            }
        }
    }
    plank(&mut w, vec3(0.10, 0.55, 0.062), vec3(wide - 0.10, 0.55, 0.062), Vec3::Z, 0.05, 0.018);
    both(w, s)
}

pub fn portal(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let up = Transform::from_rotation(Quat::from_rotation_x(-PI * 0.5));
    for x in [0.40f32, 3.60] {
        for z in [0.40f32, 1.52] {
            // pilastro smussato: tre getti, e il segno tra uno e l'altro
            s.within(Transform::from_xyz(x, 0.0, z) * up, |s| {
                for (a, b, h) in [(-0.10f32, 0.24f32, 0.200f32), (0.245, 0.86, 0.160), (0.868, 1.52, 0.158), (1.528, 2.20, 0.160), (2.20, 2.40, 0.200)] {
                    s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &cut(Vec2::splat(h), 0.030), (a, b), Vec2::ZERO, mat::CONCRETE);
                }
            });
            if less < FAR {
                // i fori dei tiranti del cassero, e una fascia di pericolo avvitata
                for k in 0..4 {
                    s.within(Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(k as f32 * PI * 0.5)), |s| {
                        for y in [0.55, 1.20, 1.85] {
                            s.rod(vec3(0.0, y, 0.150), vec3(0.0, y, 0.162), 0.022, 10, mat::CAST);
                        }
                        for j in 0..4 {
                            s.bx(vec3(0.0, 0.335 + 0.09 * j as f32, 0.162), vec3(0.128, 0.045, 0.003), 0.001, if j % 2 == 0 { mat::STRIPE } else { mat::CAST });
                        }
                    });
                }
            }
        }
    }
    // la soletta: gocciolatoio, corso di getto, e in cima il massetto screpolato
    s.bx(vec3(2.0, 2.455, 0.96), vec3(1.99, 0.055, 0.95), 0.012, mat::CONCRETE);
    s.bx(vec3(2.0, 2.52, 0.96), vec3(1.965, 0.020, 0.925), 0.004, mat::CONCRETE);
    s.bx(vec3(2.0, 2.625, 0.96), vec3(2.0, 0.093, 0.96), 0.018, mat::CONCRETE);
    for (k, x) in [0.50f32, 1.50, 2.50, 3.50].into_iter().enumerate() {
        for (j, z) in [0.48f32, 1.44].into_iter().enumerate() {
            let sink = 0.004 * (k ^ j) as f32;
            w.block(Transform::from_xyz(x, 2.718 - sink, z), vec3(0.485, 0.020, 0.465), STONE, [0.5 * lump(vec2(x, z) * 3.0, 401), 0.18 * lump(vec2(z, x) * 2.0, 402)], 410 + (k * 2 + j) as u32);
        }
    }
    if less < FAR {
        // i ferri d'attesa in testa, piegati
        for (k, (x, z)) in [(0.30f32, 0.30f32), (0.50, 0.50), (3.50, 0.30), (3.70, 1.62), (0.30, 1.62), (3.50, 1.42)].into_iter().enumerate() {
            let e = if k % 2 == 0 { 1.0 } else { -1.0 };
            s.wire(&[vec3(x, 2.60, z), vec3(x, 2.80, z), vec3(x + 0.04 * e, 2.88, z), vec3(x + 0.13 * e, 2.90, z + 0.02)], 0.014, 7, mat::IRON);
        }
    }
    both(w, s)
}

pub fn greenhouse(less: usize) -> Mesh {
    let mut s = Smith::default();
    let (wide, high, deep) = (2.64f32, 2.24f32, 1.6f32);
    let e = 0.040;
    // montanti e correnti: profilati, con l'aletta che ferma il vetro
    let bar = |s: &mut Smith, a: Vec3, b: Vec3| s.bx_from(a, b, vec2(0.030, 0.030), mat::IRON);
    for x in [e, 1.32, wide - e] {
        for z in [e, deep - e] {
            bar(&mut s, vec3(x, 0.0, z), vec3(x, high - 0.02, z));
        }
        bar(&mut s, vec3(x, high - e, e), vec3(x, high - e, deep - e));
    }
    for z in [e, 0.80, deep - e] {
        for x in [e, wide - e] {
            bar(&mut s, vec3(x, 0.0, z), vec3(x, high - 0.02, z));
        }
        bar(&mut s, vec3(e, high - e, z), vec3(wide - e, high - e, z));
    }
    for y in [e, 1.12] {
        for z in [e, deep - e] {
            // davanti a destra, in basso, c'è la porta
            let far = if z > 1.0 && y < 1.0 { 1.32 } else { wide - e };
            bar(&mut s, vec3(e, y, z), vec3(far, y, z));
        }
        for x in [e, wide - e] {
            bar(&mut s, vec3(x, y, e), vec3(x, y, deep - e));
        }
    }
    let pane = |s: &mut Smith, o: Vec3, u: Vec3, v: Vec3, cols: usize, rows: usize| {
        let n = u.cross(v).normalize();
        let (cols, rows) = if less < FAR { (cols, rows) } else { (1, 1) };
        for i in 0..cols {
            for j in 0..rows {
                let (du, dv) = (u / cols as f32, v / rows as f32);
                let p = o + du * i as f32 + dv * j as f32;
                let q = [p, p + du, p + du + dv, p + dv];
                s.flat(&q, n, mat::GLASS);
                s.flat(&[q[3], q[2], q[1], q[0]], -n, mat::GLASS);
            }
        }
        // i regoletti sottili tra una lastra e l'altra
        for i in 1..cols {
            let a = o + u * i as f32 / cols as f32;
            s.bx_from(a, a + v, Vec2::splat(0.010), mat::IRON);
        }
        for j in 1..rows {
            let a = o + v * j as f32 / rows as f32;
            s.bx_from(a, a + u, Vec2::splat(0.010), mat::IRON);
        }
    };
    let half = 1.28;
    for (y, tall) in [(e, 1.08), (1.12, high - e - 1.12)] {
        for x in [e, 1.32] {
            pane(&mut s, vec3(x + half, y, 0.055), -Vec3::X * half, Vec3::Y * tall, 3, 2);
            if !(x > 1.0 && y < 1.0) {
                pane(&mut s, vec3(x, y, deep - 0.055), Vec3::X * half, Vec3::Y * tall, 3, 2);
            }
        }
        for z in [e, 0.80] {
            pane(&mut s, vec3(0.055, y, z), Vec3::Z * 0.76, Vec3::Y * tall, 2, 2);
            pane(&mut s, vec3(wide - 0.055, y, z + 0.76), -Vec3::Z * 0.76, Vec3::Y * tall, 2, 2);
        }
    }
    for x in [e, 1.32] {
        for z in [e, 0.80] {
            pane(&mut s, vec3(x, high - 0.045, z + 0.76), Vec3::X * half, -Vec3::Z * 0.76, 3, 1);
        }
    }
    if less < FAR {
        // piastre d'angolo coi bulloni, e i cardini della porta che non c'è più
        for x in [e, 1.32, wide - e] {
            for (z, out) in [(e, -1.0f32), (deep - e, 1.0)] {
                for y in [1.12, high - e] {
                    s.bx(vec3(x, y, z + 0.033 * out), vec3(0.055, 0.055, 0.004), 0.002, mat::STEEL);
                    for (i, j) in [(-1.0f32, -1.0f32), (1.0, 1.0)] {
                        let c = vec3(x + 0.032 * i, y + 0.032 * j, z + 0.036 * out);
                        s.rod(c, c + Vec3::Z * 0.012 * out, 0.010, 6, mat::CAST);
                    }
                }
            }
        }
        for y in [0.30, 0.85] {
            s.rod(vec3(1.365, y - 0.05, deep - 0.02), vec3(1.365, y + 0.05, deep - 0.02), 0.016, 8, mat::CAST);
        }
    }
    s.done()
}

pub fn sandbox(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(4201, 0);
    let (a, b) = (vec3(1.28, 0.0, 1.28), vec3(3.36, 1.28, 2.72));
    for x in [a.x + 0.08, b.x - 0.08] {
        for z in [a.z + 0.08, b.z - 0.08] {
            plank(&mut w, vec3(x, -0.05, z), vec3(x, 1.30 + 0.03 * d.f(), z), Vec3::Z, 0.080, 0.080);
            strap(&mut s, vec3(x, 0.20, z), 0.082, less);
            strap(&mut s, vec3(x, 1.06, z), 0.082, less);
        }
    }
    for k in 0..8 {
        let y = 0.08 + 0.16 * k as f32;
        let tilt = || 0.0;
        for (z, out) in [(a.z + 0.028, -1.0f32), (b.z - 0.028, 1.0)] {
            let off = 0.006 * d.f() * out;
            plank(&mut w, vec3(a.x + 0.13, y + 0.005 * d.s(), z + off), vec3(b.x - 0.13, y + 0.005 * d.s() + tilt(), z + off), Vec3::Z, 0.075, 0.016);
            if less < 2 {
                for x in [a.x + 0.20, b.x - 0.20] {
                    s.rod(vec3(x, y, z + 0.014 * out + off), vec3(x, y, z + 0.024 * out + off), 0.009, 6, mat::CAST);
                }
            }
        }
        for (x, out) in [(a.x + 0.028, -1.0f32), (b.x - 0.028, 1.0)] {
            let off = 0.006 * d.f() * out;
            plank(&mut w, vec3(x + off, y + 0.005 * d.s(), a.z + 0.13), vec3(x + off, y + 0.005 * d.s(), b.z - 0.13), Vec3::X, 0.075, 0.016);
        }
    }
    let n = [uvec2(26, 18), uvec2(26, 18), uvec2(14, 10), uvec2(6, 4), uvec2(3, 2), uvec2(2, 1)][less];
    grid(&mut w, n, |q| {
        let p = vec2(a.x + 0.05 + (b.x - a.x - 0.10) * q.x, a.z + 0.05 + (b.z - a.z - 0.10) * q.y);
        vec3(p.x, 1.10 + 0.07 * lump(p * 2.6, 403) + 0.02 * lump(p * 9.0, 404), p.y)
    }, true, 0.3, |_| ([mat::EARTH, 0, 0], [0.0; 2]));
    both(w, s)
}

pub fn tower(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let o = vec3(1.28, 0.0, 1.28);
    let c = o + vec3(0.72, 0.0, 0.72);
    let mut d = Dice(4301, 0);
    for x in [0.12f32, 1.32] {
        for z in [0.12f32, 1.32] {
            let p = o + vec3(x, 0.0, z);
            w.block(Transform::from_translation(p + Vec3::Y * 0.03), vec3(0.18, 0.08, 0.18), STONE, [0.4, 0.1], (x * 7.0 + z) as u32);
            plank(&mut w, p + Vec3::Y * 0.10, p + Vec3::Y * 2.40, Vec3::Z, 0.115, 0.115);
            strap(&mut s, p + Vec3::Y * 0.24, 0.117, less);
            strap(&mut s, p + Vec3::Y * 1.40, 0.117, less);
        }
    }
    for y in [1.20f32, 2.31] {
        for k in 0..4 {
            let q = Quat::from_rotation_y(k as f32 * PI * 0.5);
            let y = y + if k % 2 == 0 { 0.015 } else { -0.015 };
            plank(&mut w, c + q * vec3(-0.66, y, 0.675), c + q * vec3(0.66, y, 0.675), q * Vec3::Z, 0.075, 0.036);
            if less < FAR {
                // le saette, dal palo alla traversa
                for e in [-1.0f32, 1.0] {
                    plank(&mut w, c + q * vec3(e * 0.52, y - 0.34, 0.675), c + q * vec3(e * 0.22, y - 0.03, 0.675), q * Vec3::Z, 0.040, 0.028);
                }
            }
        }
    }
    // il serbatoio: lamiera piegata con gli angoli tondi, fondo e coperchio
    let round = [10, 10, 6, 3, 2, 1][less];
    let ring = |r: f32| -> Vec<Vec2> {
        let (h, e) = (0.72 + r, 0.20);
        (0..4).flat_map(|k| (0..=round).map(move |i| {
            let a = (k as f32 + i as f32 / round as f32) * PI * 0.5;
            let mid = Vec2::from_angle((k as f32 + 0.5) * PI * 0.5) * (h - e) * std::f32::consts::SQRT_2;
            mid + Vec2::from_angle(a) * e
        })).collect()
    };
    let band = |w: &mut Work, lo: f32, hi: f32, r: f32, m: u8| {
        let p = ring(r);
        for k in 0..p.len() {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            let n = (a + b - (a + b).clamp(Vec2::splat(-1.04), Vec2::splat(1.04))).normalize_or((b - a).perp() * -1.0).normalize_or(Vec2::X);
            let v = |q: Vec2, y: f32| c + vec3(q.x, y, q.y);
            w.quad([v(a, lo), v(b, lo), v(b, hi), v(a, hi)], vec3(n.x, 0.0, n.y), [m, 0, 0], [0.0; 2], [0.47; 4], 0.08);
        }
    };
    band(&mut w, 2.40, 3.30, 0.0, mat::IRON);
    band(&mut w, 3.30, 3.52, 0.004, mat::STRIPE);
    band(&mut w, 3.52, 3.82, 0.0, mat::IRON);
    for y in [2.50f32, 3.10, 3.74] {
        band(&mut w, y - 0.050, y + 0.050, 0.020, mat::STEEL);
        let (p, q) = (ring(0.020), ring(0.0));
        for (y, n) in [(y - 0.050, -Vec3::Y), (y + 0.050, Vec3::Y)] {
            for k in 0..p.len() {
                let j = (k + 1) % p.len();
                let v = |q: Vec2| c + vec3(q.x, y, q.y);
                w.quad([v(p[k]), v(p[j]), v(q[j]), v(q[k])], n, [mat::STEEL, 0, 0], [0.0; 2], [0.5; 4], 0.02);
            }
        }
        if less < 2 {
            for k in 0..4 {
                let q = Quat::from_rotation_y(k as f32 * PI * 0.5);
                for i in 0..7 {
                    let b = c + q * vec3(-0.48 + 0.16 * i as f32, y, 0.735);
                    s.rod(b, b + q * Vec3::Z * 0.020, 0.018, 6, mat::CAST);
                }
            }
        }
    }
    let lid = |s: &mut Smith, y: f32, thick: f32, m: u8| {
        s.within(Transform::from_translation(c + Vec3::Y * y) * Transform::from_rotation(Quat::from_rotation_x(-PI * 0.5)), |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &cut(Vec2::splat(0.735), 0.11), (0.0, thick), Vec2::ZERO, m));
    };
    lid(&mut s, 2.385, 0.035, mat::STEEL);
    lid(&mut s, 3.80, 0.045, mat::IRON);
    if less < FAR {
        // in cima il boccaporto con la maniglia, di lato lo scivolo della sabbia
        s.turn(c + vec3(0.18, 3.845, -0.12), &[vec2(0.0, 0.0), vec2(0.27, 0.0), vec2(0.27, 0.05), vec2(0.24, 0.07), vec2(0.0, 0.09)], (0.0, TAU), 24, true, 0.0, mat::STEEL);
        s.wire(&[vec3(0.08, 3.92, -0.12), vec3(0.08, 3.99, -0.12), vec3(0.28, 3.99, -0.12), vec3(0.28, 3.92, -0.12)].map(|p| p + c), 0.013, 6, mat::CAST);
        s.bx(c + vec3(0.0, 2.78, 0.745), vec3(0.17, 0.13, 0.030), 0.008, mat::STEEL);
        s.bx(c + vec3(0.0, 2.78, 0.785), vec3(0.12, 0.085, 0.012), 0.004, mat::PAINT);
        s.wire(&hoop(c + vec3(0.0, 2.80, 0.815), Vec3::X, Vec3::Y, 0.055, 14), 0.010, 6, mat::CAST);
        s.digits(c + vec3(-0.36 + 0.01 * d.f(), 2.92, 0.729), 0.20, "7", mat::ARMOR);
    }
    both(w, s)
}

pub fn container(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let (wide, high, deep) = (2.08f32, 1.52f32, 1.28f32);
    // il telaio: longheroni, traverse, montanti, blocchi d'angolo con l'asola
    for y in [0.035, high - 0.035] {
        for z in [0.035, deep - 0.035] {
            s.bx(vec3(wide * 0.5, y, z), vec3(wide * 0.5 - 0.02, 0.032, 0.032), 0.006, mat::PAINT);
        }
        for x in [0.035, wide - 0.035] {
            s.bx(vec3(x, y, deep * 0.5), vec3(0.032, 0.032, deep * 0.5 - 0.02), 0.006, mat::PAINT);
        }
    }
    for x in [0.035, wide - 0.035] {
        for z in [0.035, deep - 0.035] {
            s.bx(vec3(x, high * 0.5, z), vec3(0.032, high * 0.5 - 0.05, 0.032), 0.006, mat::PAINT);
            for y in [0.055, high - 0.055] {
                let (ex, ez) = ((x - wide * 0.5).signum(), (z - deep * 0.5).signum());
                let c = vec3(x - ex * 0.035, y, z - ez * 0.035);
                s.bx(c, vec3(0.076, 0.058, 0.076), 0.010, mat::CAST);
                if less < FAR {
                    s.rod(c + Vec3::Z * ez * 0.070, c + Vec3::Z * ez * 0.079, 0.028, 10, mat::DARK);
                    s.rod(c + Vec3::X * ex * 0.070, c + Vec3::X * ex * 0.079, 0.028, 10, mat::DARK);
                }
            }
        }
    }
    let tall = Vec3::Y * (high - 0.12);
    ribbed(&mut w, vec3(0.06, 0.06, deep - 0.012), Vec3::X * 1.96, tall, Vec3::Z, 0.163, 0.034, mat::PAINT);
    ribbed(&mut w, vec3(0.06, 0.06, 0.012), Vec3::X * 1.96, tall, -Vec3::Z, 0.163, 0.034, mat::PAINT);
    ribbed(&mut w, vec3(0.012, 0.06, 0.06), Vec3::Z * 1.16, tall, -Vec3::X, 0.166, 0.030, mat::PAINT);
    ribbed(&mut w, vec3(0.06, high - 0.012, 0.06), Vec3::X * 1.96, Vec3::Z * 1.16, Vec3::Y, 0.163, 0.026, mat::PAINT);
    w.quad([vec3(0.05, 0.030, 0.05), vec3(wide - 0.05, 0.030, 0.05), vec3(wide - 0.05, 0.030, deep - 0.05), vec3(0.05, 0.030, deep - 0.05)], Vec3::Y, [mat::WOOD_X, 0, 0], [0.0; 2], [0.44; 4], 0.04);
    // le ante: pannelli stampati, guarnizione, quattro aste coi ganci e le leve
    let face = wide - 0.055;
    for e in [-1.0f32, 1.0] {
        let mid = deep * 0.5 + e * 0.288;
        s.bx(vec3(face, high * 0.5, mid), vec3(0.014, high * 0.5 - 0.07, 0.276), 0.004, mat::PAINT);
        for k in 0..3 {
            s.bx(vec3(face + 0.016, 0.34 + 0.42 * k as f32, mid), vec3(0.008, 0.16, 0.215), 0.006, mat::PAINT);
        }
        for z in [0.14f32, 0.42] {
            let z = deep * 0.5 + e * z;
            s.rod(vec3(face + 0.045, 0.06, z), vec3(face + 0.045, high - 0.06, z), 0.016, [10, 10, 8, 5, 4, 4][less], mat::STEEL);
            if less < FAR {
                for y in [0.10, 0.52, 1.02, high - 0.10] {
                    s.bx(vec3(face + 0.040, y, z), vec3(0.022, 0.022, 0.034), 0.004, mat::CAST);
                }
            }
        }
        if less < FAR {
            // la leva, chiusa col lucchetto
            let z = deep * 0.5 + e * 0.14;
            s.bx(vec3(face + 0.066, 0.70, z + e * 0.09), vec3(0.007, 0.017, 0.105), 0.004, mat::STEEL);
            s.bx(vec3(face + 0.070, 0.655, z + e * 0.17), vec3(0.012, 0.028, 0.022), 0.005, mat::BRASS);
            for y in [0.22, 0.76, 1.30] {
                s.rod(vec3(face + 0.030, y - 0.045, deep * 0.5 + e * 0.575), vec3(face + 0.030, y + 0.045, deep * 0.5 + e * 0.575), 0.020, 8, mat::CAST);
            }
        }
    }
    if less < FAR {
        s.within(Transform::from_xyz(face + 0.0255, 1.18, deep * 0.5 - 0.288).with_rotation(Quat::from_rotation_y(PI * 0.5)), |s| s.digits(Vec3::ZERO, 0.13, "407", mat::ARMOR));
    }
    both(w, s)
}

/// Muro di conci a corsi, rotto in cima; porte e finestre hanno il loro architrave.
pub fn wall(it: &Wall, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut d = Dice(4501 + it.seed, 0);
    let (high, long) = ([0.20f32, 0.20, 0.20, 0.40, 0.80, 1.60][less], [0.42f32, 0.42, 0.42, 0.80, 1.60, 3.0][less]);
    let rows = (it.height / high).ceil() as i32;
    let z = 0.20;
    for j in 0..rows {
        let y = (j as f32 + 0.5) * high;
        // i tratti pieni di questo corso
        let mut runs: Vec<(f32, f32)> = vec![];
        let step = 0.02;
        for i in 0..(it.long / step) as i32 {
            let x = (i as f32 + 0.5) * step;
            if it.gone(vec2(x, y)) {
                continue;
            }
            match runs.last_mut() {
                Some(r) if (r.1 - (x - step * 0.5)).abs() < 1e-3 => r.1 = x + step * 0.5,
                _ => runs.push((x - step * 0.5, x + step * 0.5)),
            }
        }
        for (a, b) in runs {
            if b - a > 0.10 && less < FAR {
                // la malta, più indietro delle pietre
                w.slab(Transform::from_xyz((a + b) * 0.5, y, z), vec3((b - a) * 0.5 - 0.02, high * 0.5 + 0.002, 0.172), [mat::MORTAR, 0, 0], [0.0; 2]);
            }
            let mut x = a;
            let mut wide = long * if j % 2 == 0 { 1.0 } else { 0.5 };
            while x < b - 0.02 {
                let mut end = x + wide * (0.82 + 0.36 * d.f());
                if b - end < 0.14 {
                    end = b;
                }
                // in cima qualche concio è ruotato e sporge dal filo
                let loose = it.gone(vec2((x + end) * 0.5, y + high)) && y > it.height * 0.4;
                let (turn, off) = if loose { (0.07 * d.s(), 0.018 * d.s()) } else { (0.004 * d.s(), 0.006 * d.s()) };
                let t = Transform::from_xyz((x + end) * 0.5, y, z + off).with_rotation(Quat::from_rotation_y(turn));
                let damp = (0.5 - y * 0.35).max(0.0);
                let moss = (0.42 * (lump(vec2(x, y) * 1.7, 405 + it.seed) - 0.45 + damp * 0.5)).clamp(0.0, 0.19);
                w.block(t, vec3((end - x) * 0.5 - 0.006, high * 0.5 - 0.006, 0.196 - 0.012 * d.f()), STONE, [0.62 * d.f() * d.f(), moss], 5000 + (j * 97) as u32 + (x * 50.0) as u32);
                x = end;
                wide = long;
            }
        }
    }
    // architravi e davanzali, un pezzo solo
    for (k, (x0, x1, y0, y1)) in it.holes.iter().enumerate() {
        let c = (x0 + x1) * 0.5;
        if !it.gone(vec2(c, y1 + 0.12)) {
            w.block(Transform::from_xyz(c, (y1 / 0.2 + 0.01).floor() * 0.2 + 0.112, z), vec3((x1 - x0) * 0.5 + 0.20, 0.112, 0.225), STONE, [0.15, 0.05], 900 + k as u32);
        }
        if *y0 > 0.1 {
            w.block(Transform::from_xyz(c, y0 - 0.05, z), vec3((x1 - x0) * 0.5 + 0.12, 0.055, 0.265), STONE, [0.35, 0.12], 920 + k as u32);
        }
    }
    // l'intonaco che resiste in basso, a chiazze, dalle due parti
    if less < FAR {
        for side in [-1.0f32, 1.0] {
            let from = w.b.idx.len();
            grid(&mut w, uvec2((it.long * 7.0) as u32, 14), |q| vec3(it.long * q.x, 2.0 * q.y, z + side * (0.208 + 0.006 * lump(vec2(q.x * it.long, q.y * 2.0) * 3.0, 406))), side < 0.0, 0.02, |_| ([mat::PLASTER_C, mat::GRIME, 0], [0.12, 0.0]));
            clip(&mut w, from, |p| {
                let q = vec2(p.x + side * 31.0, p.y);
                let near: f32 = if it.gone(vec2(p.x, p.y)) || it.gone(vec2(p.x, p.y + 0.15)) { 1.0 } else { -1.0 };
                near.max(0.60 + 0.08 * p.y - lump(q * 0.9, 407 + it.seed) - 0.25 * (lump(q * 5.0, 408) - 0.5))
            });
        }
    }
    w.done()
}
