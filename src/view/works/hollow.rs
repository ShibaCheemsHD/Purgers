//! L'albero cavo: un tronco di mille anni, morto in piedi, con dentro una stanza. Stesse misure di `places::hollow`.
use super::super::real::{BARK, Dice, LEAFY, Work};
use super::super::smith::Smith;
use super::{both, clip, way};
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::TAU;

fn luck(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 77, 4), s)
}
fn lobe(a: f32, y: f32) -> f32 {
    0.32 * (a * 5.0 + 0.10 * y).sin() + 0.20 * (a * 9.0 - 0.16 * y + 1.0).sin()
}
fn wide(y: f32) -> f32 {
    3.75 + 1.7 * (-y.max(-0.5) / 1.3).exp() - 0.045 * y
}
fn outer(a: f32, y: f32) -> f32 {
    wide(y) + lobe(a, y) * (1.0 + 0.5 * (-y / 2.0).exp())
}
fn inner(a: f32, y: f32) -> f32 {
    wide(y).min(4.2) - 1.05 + 0.4 * lobe(a, y)
}
/// La cima è una corona di schegge.
fn crown(a: f32) -> f32 {
    let a = a.rem_euclid(TAU);
    let turn = |s: f32| lump(vec2(a.cos(), a.sin()) * s, 121) - 0.5;
    14.0 + 2.4 * turn(1.6) + 1.5 * turn(6.0) + 1.3 * (a * 13.0).sin().abs() + 0.5 * (a * 29.0).sin()
}
/// Positivo dentro i due spacchi da cui si entra.
fn split(p: Vec3) -> f32 {
    let mut open = f32::MIN;
    for (z, w, high) in [(1.0f32, 1.7f32, 4.4f32), (-1.0, 1.25, 3.2)] {
        if p.z * z < 0.8 || p.y > high {
            continue;
        }
        let u = p.x - 0.35 * (p.y * 0.7).sin();
        let rag = 0.10 * (p.y * 5.0).sin() * (p.y * 2.3).cos();
        open = open.max(w * (1.0 - (p.y / high).clamp(0.0, 1.0).powi(2)).max(0.0).sqrt() + rag - u.abs());
    }
    open.max(-1.0)
}

pub fn hollow(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(121, 0);
    // la corteccia: creste profonde che si aprono e si chiudono salendo
    let ridge = |a: f32, y: f32| {
        let u = vec2(a.cos(), a.sin());
        let bend = 2.2 * (lump(u * 2.0 + vec2(y * 0.16, 3.0), 7) - 0.5) + 0.9 * (lump(u * 5.0 + vec2(0.0, y * 0.5), 9) - 0.5);
        // creste che si biforcano: due passi diversi, uno sfuma nell'altro
        let furrow = |n: f32, k: f32| ((a * n + bend * k).sin().abs()).powf(0.55);
        let mix = lump(u * 3.0 + vec2(y * 0.35, y * 0.2), 10);
        let break_ = (lump(u * 9.0 + vec2(y * 1.7, 0.0), 8) - 0.5) * 0.10;
        0.27 * (furrow(17.0, 3.0) * (1.0 - mix) + furrow(26.0, 4.0) * mix) - 0.14 + break_
    };
    let n = [330, 330, 170, 90, 44, 24][less];
    let rows = [84, 84, 44, 26, 14, 8][less];
    for side in [1.0f32, -1.0] {
        if side < 0.0 && less > 3 {
            continue;
        }
        let shape = |a: f32, t: f32| {
            let y = -0.8 + (crown(a) + 0.8) * t;
            let r = if side > 0.0 { outer(a, y) + ridge(a, y) } else { inner(a, y) - 0.4 * ridge(a * 0.6, y) };
            // in cima il muro si assottiglia in scheggia
            let thin = ((t - 0.86) / 0.14).clamp(0.0, 1.0);
            let mid = (outer(a, y) + inner(a, y)) * 0.5;
            way(a) * (r + (mid - r) * thin * 0.92) + Vec3::Y * y
        };
        let from = w.b.idx.len();
        let first = w.b.pos.len() as u32;
        for j in 0..=rows {
            for i in 0..=n {
                let (a, t) = (i as f32 / n as f32 * TAU, j as f32 / rows as f32);
                let (e, f) = (0.35 * TAU / n as f32, 0.35 / rows as f32);
                let p = shape(a, t);
                let nor = (shape(a, (t + f).min(1.0)) - shape(a, (t - f).max(0.0))).cross(shape(a + e, t) - shape(a - e, t)).normalize_or(way(a)) * side;
                let u = way(a);
                let damp = 0.6 * lump(vec2(u.x, u.z) * 4.0 + p.y * 0.3, 12) + 0.4 * lump(vec2(u.x + p.y * 0.3, u.z) * 9.0, 13);
                // il muschio sale dal basso, dal lato in ombra
                let moss = ((damp - 0.62 + 0.30 * (1.0 - p.y / 4.5).max(-0.4) - 0.10 * u.z) * 4.0).clamp(0.0, 0.66);
                let deep = 0.50 - 1.5 * ridge(a, p.y);
                let m = if side > 0.0 { [mat::WOOD, mat::LEAF, BARK] } else { [mat::WOOD, mat::COAL, 0] };
                // dentro è annerito in basso: qualcuno ci ha fatto fuoco
                let soot = if side > 0.0 { moss } else { (0.55 - p.y / 6.0).clamp(0.0, 0.6) };
                w.put(p, nor, m, [soot, 0.0], if side > 0.0 { deep.clamp(0.36, 0.80) } else { 0.52 }, 0.8);
            }
        }
        for j in 0..rows as u32 {
            for i in 0..n as u32 {
                let k = first + i + j * (n as u32 + 1);
                let [a, b, c, e] = [k, k + 1, k + n as u32 + 2, k + n as u32 + 1];
                w.b.idx.extend(if side > 0.0 { [a, c, b, a, e, c] } else { [a, b, c, a, c, e] });
            }
        }
        let rim = clip(&mut w, from, split);
        if side > 0.0 {
            // il labbro dello spacco: legno vivo, dalla corteccia fino alla stanza
            for (p, q) in rim {
                // dritto verso il centro, come passa lo spacco
                let back = |p: Vec3| {
                    let mut z = p.z;
                    for _ in 0..4 {
                        let a = z.atan2(p.x);
                        let r = inner(a, p.y) - 0.4 * ridge(a * 0.6, p.y) - 0.03;
                        z = (r * r - p.x * p.x).max(0.0).sqrt() * p.z.signum();
                    }
                    p.with_z(z)
                };
                let v = [p, q, back(q), back(p)];
                let nor = (v[1] - v[0]).cross(v[3] - v[0]).normalize_or(Vec3::X);
                let c = (v[0] + v[2]) * 0.5;
                let nor = if split(c + nor * 0.1) < split(c - nor * 0.1) { -nor } else { nor };
                w.quad(v, nor, [mat::WOOD, 0, 0], [0.0; 2], [0.42, 0.42, 0.55, 0.55], 0.6);
            }
        }
    }
    // radici che escono dal colletto, si piegano e tornano sotto
    let round = [14, 14, 10, 7, 5, 4][less];
    for k in 0..8 {
        let b = k as f32 * TAU / 8.0 + 0.39 + 0.14 * (luck(k, 122) - 0.5);
        let (u, v) = (way(b), way(b + TAU * 0.25));
        let long = 6.0 + 1.5 * luck(k, 123);
        let wave = |t: f32| v * (0.35 * (t * 5.0 + k as f32).sin() * t);
        let (a, m, c) = (u * 3.7 + Vec3::Y * 2.0, u * 4.9 + Vec3::Y * 0.15, u * long - Vec3::Y * 0.6);
        let path: Vec<(Vec3, f32)> = (0..=10).map(|i| {
            let t = i as f32 / 10.0;
            (a.lerp(m, t).lerp(m.lerp(c, t), t) + wave(t), (0.74 - 0.48 * t) * (0.25 + 0.75 * (t / 0.3).min(1.0).powf(0.6)))
        }).collect();
        w.limb(&path, round, mat::WOOD, 0.55, 0.46);
        // una radice sottile che si stacca
        let (p, _) = path[5];
        let way2 = (u + v * if k % 2 == 0 { 0.9 } else { -0.9 }).normalize();
        let side: Vec<(Vec3, f32)> = (0..=6).map(|i| {
            let t = i as f32 / 6.0;
            (p + way2 * 1.7 * t - Vec3::Y * (0.75 * t * t + 0.05), 0.26 - 0.17 * t)
        }).collect();
        w.limb(&side, round / 2 + 2, mat::WOOD, 0.5, 0.46);
    }
    // rami rimasti: contorti, spezzati, e un po' di verde in cima ad alcuni
    for k in 0..5 {
        let b = k as f32 * 2.4 + 0.5;
        let u = way(b);
        let y = 8.0 + 1.2 * k as f32;
        let tip = u * (6.2 - 0.3 * k as f32) + Vec3::Y * (y + 2.0);
        let (p0, p1) = (u * 3.0 + Vec3::Y * y, u * 4.6 + Vec3::Y * (y + 0.2));
        let path: Vec<(Vec3, f32)> = (0..=9).map(|i| {
            let t = i as f32 / 9.0;
            let twist = way(b + 1.57) * 0.16 * (t * 7.0 + k as f32).sin() + Vec3::Y * 0.10 * (t * 9.0).cos();
            (p0.lerp(p1, t).lerp(p1.lerp(tip, t), t) + twist * t, 0.62 * (1.0 - t).powf(0.7) + 0.05)
        }).collect();
        w.limb(&path, round, mat::WOOD, 0.5, 0.46);
        for j in 0..7 {
            let (p, r) = path[4 + j % 5];
            // con le foglie i rametti vanno verso la chioma, senza finiscono in punta
            let green = k % 2 == 0;
            let c = tip - u * 0.7 - Vec3::Y * 0.2;
            let to = if green { c + d.way() * vec3(1.25, 0.70, 1.25) } else { p + (d.way() + u * 0.6 + Vec3::Y * 0.7).normalize() * (0.6 + 0.6 * d.f()) };
            let twig = [(p, r * 0.45), (p.lerp(to, 0.5) + d.way() * 0.10, r * 0.28 + 0.012), (to, 0.012)];
            w.limb(&twig, 5, mat::WOOD, 0.3, 0.46);
        }
        if k % 2 == 0 {
            let c = tip - u * 0.7 - Vec3::Y * 0.2;
            let many = [1500, 1100, 450, 170, 65, 32][less];
            let big = [1.0, 1.15, 1.8, 2.9, 4.6, 6.5][less];
            for _ in 0..many {
                let o = d.way() * d.f().powf(0.4);
                let at = c + o * vec3(1.75, 1.05, 1.75);
                let dir = (o + d.way() * 0.8 - Vec3::Y * 0.25).normalize();
                let dry = d.f() < 0.10;
                w.leaf(at, dir, d.way(), 0.22 * big, 0.065 * big, (o + Vec3::Y * 0.4).normalize_or(Vec3::Y), [mat::LEAF_B, mat::LEAF_C, LEAFY], if dry { 0.8 } else { 0.3 * d.f() }, 0.42 - 0.12 * o.y);
            }
        }
    }
    // funghi a mensola: dentro accesi, fuori secchi; ognuno ha due o tre cappelli
    for k in 0..16 {
        let b = k as f32 * 2.4 + 0.2;
        let y = 0.9 + 0.42 * k as f32;
        let inside = k % 2 == 0;
        for j in 0..3 {
            let a = b + 0.13 * (j as f32 - 1.0) * (1.0 + 0.4 * d.s());
            let h = y + 0.26 * (j as f32 - 1.0) + 0.08 * d.s();
            let u = way(a);
            let at = if inside { inner(a, h) - 0.02 } else { outer(a, h) + 0.05 };
            if split(u * at + Vec3::Y * h) > -0.2 {
                continue;
            }
            let r = 0.44 - 0.12 * (j as f32 - 1.0).abs() + 0.06 * d.s();
            let cap = [vec2(0.0, -0.04), vec2(0.45, -0.05), vec2(0.88, -0.03), vec2(1.0, 0.03), vec2(0.90, 0.13), vec2(0.55, 0.24), vec2(0.0, 0.30)].map(|p| p * r);
            let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + u * if inside { -0.12 } else { 0.12 }).normalize());
            s.within(Transform::from_translation(u * at + Vec3::Y * h).with_rotation(lean), |s| {
                // il ventre a lamelle fa luce, il cappello è scuro
                s.turn(Vec3::ZERO, &cap[2..], (0.0, TAU), 18, true, 0.0, if inside { mat::BRASS } else { mat::HAY });
                s.turn(Vec3::ZERO, &cap[..3], (0.0, TAU), 18, true, 0.0, if inside { mat::HALO } else { mat::PLASTER });
            });
        }
    }
    both(w, s)
}
