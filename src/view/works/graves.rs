//! Il cimitero: lapidi, sepolcro, cancellata e ingresso. Stesse misure di `places.rs`.
use super::super::real::{Dice, FAR, Work, bent, reveals};
use super::super::smith::{Smith, cut};
use super::{both, boulder, way};
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const STONE: [u8; 3] = [mat::CONCRETE, mat::STONE_B, 0];
/// Lo stesso caso di `places::luck`.
fn luck(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 77, 4), s)
}

/// Sei fosse in fila, ognuna con la sua lapide.
pub fn graves(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    for k in 0..6 {
        let h = |i| luck(k, seed * 13 + i);
        let mut d = Dice(seed * 100 + k as u32, 0);
        let c = Vec3::X * (k as f32 - 2.5) * 1.8;
        // qualcuna è sprofondata o pende: la stessa inclinazione dei cubetti sotto
        let lean = 0.22 * (h(1) - 0.5) * (h(2) > 0.45) as i32 as f32;
        let back = 0.12 * (h(3) - 0.5);
        let t = Transform::from_translation(c).with_rotation(Quat::from_rotation_z(-lean.atan()) * Quat::from_rotation_x(back.atan()));
        let tall = 1.05 + 0.5 * h(4);
        let moss = [0.65 * d.f(), 0.0];
        let on = |x: f32, y: f32, z: f32| t * Transform::from_xyz(x, y, z);
        let old = d.1 as u32 + k as u32 * 31 + seed;
        match (h(5) * 4.0) as u32 {
            0 => {
                // croce su un basamento a due gradini
                w.block(on(0.0, -0.02, 0.0), vec3(0.44, 0.20, 0.27), STONE, moss, old);
                w.block(on(0.0, 0.25, 0.0), vec3(0.30, 0.09, 0.20), STONE, moss, old + 1);
                w.block(on(0.0, 0.34 + tall * 0.44, 0.0), vec3(0.105, tall * 0.44, 0.085), STONE, moss, old + 2);
                w.block(on(0.0, tall * 0.92, 0.0), vec3(0.40, 0.100, 0.080), STONE, moss, old + 3);
                for (x, y) in [(-0.40, tall * 0.92), (0.40, tall * 0.92), (0.0, 0.34 + tall * 0.88)] {
                    w.block(on(x, y, 0.0), vec3(0.10, 0.125, 0.098), STONE, moss, old + 4);
                }
                let ring: Vec<Vec3> = (0..=20).map(|a| on(0.0, tall * 0.92, 0.0) * (way(a as f32 / 20.0 * TAU).xzy() * 0.235)).collect();
                s.wire(&ring, 0.030, 8, mat::CONCRETE);
            }
            1 => {
                // stele con la testa tonda, la cornice, e la lastrina di ottone
                w.block(on(0.0, 0.02, 0.0), vec3(0.52, 0.16, 0.22), STONE, moss, old);
                let n = 12;
                let shape = |e: f32| -> Vec<Vec2> {
                    let r = 0.46 - e;
                    let y = tall - 0.46;
                    [vec2(r, 0.1 + e), vec2(r, y)].into_iter().chain((1..n).map(|i| vec2(0.0, y) + Vec2::from_angle(PI * i as f32 / n as f32) * r)).chain([vec2(-r, y), vec2(-r, 0.1 + e)]).collect()
                };
                s.within(t, |s| {
                    s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &shape(0.0), (-0.12, 0.085), Vec2::ZERO, mat::CONCRETE);
                    s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &shape(0.055), (0.08, 0.105), Vec2::ZERO, mat::STONE_B);
                    s.bx(vec3(0.0, tall * 0.50, 0.108), vec3(0.24, 0.13, 0.010), 0.004, mat::BRASS);
                    for y in [0.05, 0.0, -0.05] {
                        s.bx(vec3(0.0, tall * 0.50 + y, 0.119), vec3(0.18, 0.010, 0.003), 0.001, mat::DARK);
                    }
                    s.rod(vec3(0.0, tall - 0.30, 0.10), vec3(0.0, tall - 0.30, 0.122), 0.075, 18, mat::TAPE);
                });
            }
            2 => {
                // spezzata: metà è a terra
                w.block(on(0.0, 0.0, 0.0), vec3(0.50, 0.14, 0.21), STONE, moss, old);
                let stump = [vec2(-0.44, 0.1), vec2(0.44, 0.1), vec2(0.44, 0.84), vec2(0.22, 0.72), vec2(0.05, 0.52), vec2(-0.20, 0.44), vec2(-0.44, 0.24)];
                s.within(t, |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &stump, (-0.115, 0.100), Vec2::ZERO, mat::CONCRETE));
                let fell = Transform::from_translation(c + vec3(0.1, 0.17, 1.1)).with_rotation(Quat::from_rotation_y(0.35 * d.s()) * Quat::from_rotation_x(-PI * 0.5 + 0.10));
                let top = [vec2(-0.40, -0.34), vec2(-0.18, -0.20), vec2(0.06, -0.14), vec2(0.24, 0.04), vec2(0.40, 0.14), vec2(0.34, 0.34), vec2(0.16, 0.46), vec2(-0.10, 0.46), vec2(-0.32, 0.36), vec2(-0.40, 0.18)];
                s.within(fell, |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &top, (-0.10, 0.10), Vec2::ZERO, mat::CONCRETE));
                for j in 0..5 {
                    let r = 0.04 + 0.05 * d.f();
                    let at = Transform::from_translation(c + vec3(0.5 * d.s(), r * 0.6, 0.35 + 0.5 * d.f())).with_rotation(Quat::from_scaled_axis(d.way() * 2.0));
                    w.block(at, vec3(r, r * 0.7, r * 0.8), STONE, moss, old + j);
                }
            }
            _ => {
                // obelisco: base, dado, fusto rastremato, punta
                w.block(on(0.0, 0.0, 0.0), vec3(0.44, 0.20, 0.44), STONE, moss, old);
                w.block(on(0.0, 0.27, 0.0), vec3(0.36, 0.075, 0.36), STONE, moss, old + 1);
                let high = tall * 1.35;
                let half = |y: f32| 0.29 * (1.0 - (y / high).clamp(0.0, 1.0) * 0.45);
                let at = |x: f32, y: f32, z: f32| t * vec3(x, y, z);
                for a in 0..4 {
                    let q = Quat::from_rotation_y(a as f32 * PI * 0.5);
                    let p = |x: f32, y: f32, r: f32| {
                        let v = q * vec3(x * r, 0.0, r);
                        at(v.x, y, v.z)
                    };
                    let n = t.rotation * q * vec3(0.0, 0.12, 1.0).normalize();
                    let (lo, hi) = (half(0.34), half(high - 0.16));
                    w.quad([p(-1.0, 0.34, lo), p(1.0, 0.34, lo), p(1.0, high - 0.16, hi), p(-1.0, high - 0.16, hi)], n, STONE, moss, [0.44, 0.44, 0.5, 0.5], 0.3);
                    let n = t.rotation * q * vec3(0.0, 0.7, 0.7);
                    w.quad([p(-1.0, high - 0.16, hi), p(1.0, high - 0.16, hi), p(0.02, high + 0.06, 0.01), p(-0.02, high + 0.06, 0.01)], n, STONE, moss, [0.5; 4], 0.2);
                }
            }
        }
        // il bordo della fossa, quattro cordoli
        let edge = Transform::from_translation(c + Vec3::Z * 1.1);
        for (x, z, hx, hz) in [(-0.54f32, 0.0f32, 0.075f32, 0.90f32), (0.54, 0.0, 0.075, 0.90), (0.0, 0.84, 0.465, 0.075), (0.0, -0.84, 0.465, 0.075)] {
            w.block(edge * Transform::from_xyz(x + 0.01 * d.s(), -0.12 + 0.03 * d.s(), z).with_rotation(Quat::from_rotation_y(0.02 * d.s())), vec3(hx, 0.25, hz), STONE, [0.7 * d.f(), 0.0], old + 20);
        }
        if h(6) > 0.72 {
            // la lastra che la chiude, spinta di lato da sotto
            w.block(edge * Transform::from_xyz(0.05, 0.17, 0.03).with_rotation(Quat::from_rotation_y(0.07 * d.s()) * Quat::from_rotation_z(0.03)), vec3(0.58, 0.055, 0.86), STONE, moss, old + 30);
        } else {
            // terra smossa, un lume di ottone
            let mound = Transform::from_translation(c + vec3(0.0, -0.06, 1.1));
            boulder(&mut w, mound, vec3(0.44, 0.15, 0.74), 0.13, 0.09, |p| 0.07 * (lump(p.xz() * 5.0, 5) - 0.5), |_, _| ([mat::EARTH, mat::GRASS, 0], [0.0; 2]));
            if h(7) > 0.4 && less < 3 {
                let foot = c + vec3(0.26, 0.10, 0.42);
                s.turn(foot, &[vec2(0.0, 0.0), vec2(0.060, 0.0), vec2(0.060, 0.02), vec2(0.042, 0.035), vec2(0.042, 0.13), vec2(0.060, 0.145), vec2(0.020, 0.20), vec2(0.0, 0.20)], (0.0, TAU), 12, true, 0.0, mat::BRASS);
            }
        }
    }
    both(w, s)
}

/// La tomba di famiglia: tre gradini, quattro colonne scanalate, timpano, e una cella in cui si entra.
pub fn tomb(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(65, 0);
    let bed = |w: &mut Work, d: &mut Dice, c: Vec3, h: Vec3, along: usize, long: f32| {
        // una fila di blocchi lunga `h` lungo l'asse dato
        let n = (h[along] * 2.0 / long).round().max(1.0) as i32;
        for i in 0..n {
            let mut half = h;
            half[along] = h[along] / n as f32 - 0.004;
            let mut at = c;
            at[along] += h[along] * ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            w.block(Transform::from_translation(at), half, STONE, [0.6 * d.f(), 0.0], d.1 as u32);
        }
    };
    for k in 0..3 {
        let e = 0.42 * k as f32;
        let (hx, hz) = (3.3 - e * 0.4, 3.75 - e);
        let y = 0.12 + 0.24 * k as f32;
        let y0 = if k == 0 { -0.42 } else { y - 0.24 };
        let (c, h) = ((y + y0) * 0.5, (y - y0) * 0.5);
        for z in [-1.0f32, 1.0] {
            bed(&mut w, &mut d, vec3(0.0, c, 0.55 + z * (hz - 0.30)), vec3(hx, h, 0.30), 0, 1.1);
            bed(&mut w, &mut d, vec3(z * (hx - 0.25), c, 0.55), vec3(0.25, h, hz - 0.61), 2, 1.1);
        }
    }
    // il pavimento, a lastre
    for i in 0..8 {
        for j in 0..8 {
            let t = Transform::from_xyz((i as f32 - 3.5) * 0.66, 0.575 + 0.004 * d.s(), 0.55 + (j as f32 - 3.5) * 0.70);
            w.block(t, vec3(0.326, 0.04, 0.346), [if (i + j) % 2 == 0 { mat::CONCRETE } else { mat::STONE_B }, mat::STONE, 0], [0.3 * d.f(), 0.0], d.1 as u32);
        }
    }
    // la cella: intonaco consumato fuori e dentro
    let (hx, hz, mid) = (2.6, 2.0, -0.9);
    let door = Rect::new(-0.85, 0.30, 0.85, 3.15);
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI * 0.5);
        let (half, far) = if k % 2 == 0 { (hx, hz) } else { (hz, hx) };
        let holes: &[Rect] = if k == 0 { &[door] } else { &[] };
        let face = Transform::from_translation(Vec3::Z * mid + turn * Vec3::Z * far).with_rotation(turn);
        let on = |p: Vec3| (face * p, face.rotation);
        bent(&mut w, on, half, |_| 4.6, holes, (mat::PLASTER_C, mat::STONE_B), 65 + k);
        if k == 0 {
            reveals(&mut w, on, 0.55, holes, mat::CONCRETE);
        }
        if less < FAR {
            let face = Transform::from_translation(Vec3::Z * mid + turn * Vec3::Z * (far - 0.55)).with_rotation(turn * Quat::from_rotation_y(PI));
            bent(&mut w, |p| (face * p, face.rotation), half - 0.55, |_| 4.35, holes, (mat::PLASTER_C, mat::STONE_B), 75 + k);
        }
        // spigoli a conci
        let c = turn * vec3(half, 0.0, far) + Vec3::Z * mid;
        for j in 0..10 {
            let (a, b) = if (j + k) % 2 == 0 { (0.30, 0.18) } else { (0.18, 0.30) };
            let h = vec3(a, 0.196, b);
            let q = turn * vec3(half - a + 0.035, 0.0, far - b + 0.035) + Vec3::Z * mid;
            w.block(Transform::from_xyz(q.x, 0.80 + j as f32 * 0.40, q.z).with_rotation(turn), h, STONE, [0.5 * d.f(), 0.0], j * 3 + k);
        }
        let _ = c;
    }
    w.quad([vec3(-2.05, 4.35, -2.35), vec3(2.05, 4.35, -2.35), vec3(2.05, 4.35, 0.55), vec3(-2.05, 4.35, 0.55)], Vec3::NEG_Y, [mat::PLASTER_C, 0, 0], [0.0; 2], [0.6; 4], 0.2);
    // cornice della porta, e l'anta di bronzo forato che resta aperta
    for e in [-1.0f32, 1.0] {
        w.block(Transform::from_xyz(e * 0.97, 1.82, 1.14), vec3(0.12, 1.22, 0.10), STONE, [0.2, 0.0], 8);
        // l'anta sinistra è spalancata, la destra pende
        let hinge = Transform::from_xyz(e * 0.83, 0.62, 0.98).with_rotation(Quat::from_rotation_y(e * if e < 0.0 { 1.45 } else { 1.05 }) * Quat::from_rotation_z(if e < 0.0 { 0.0 } else { 0.05 }));
        s.within(hinge * Transform::from_xyz(-e * 0.42, 0.0, 0.0), |s| {
            for x in [-0.39, 0.39] {
                s.bx(vec3(x, 1.24, 0.0), vec3(0.025, 1.24, 0.022), 0.006, mat::BRASS);
            }
            for y in [0.03, 0.75, 1.65, 2.45] {
                s.bx(vec3(0.0, y, 0.0), vec3(0.37, 0.03, 0.020), 0.006, mat::BRASS);
            }
            for i in 0..5 {
                let x = (i as f32 - 2.0) * 0.13;
                s.rod(vec3(x, 0.05, 0.0), vec3(x, 2.43, 0.0), 0.012, 8, mat::BRASS);
            }
        });
    }
    w.block(Transform::from_xyz(0.0, 3.25, 1.15), vec3(1.16, 0.13, 0.13), STONE, [0.3, 0.0], 9);
    // colonne: base, fusto scanalato appena panciuto, capitello
    for x in [-2.25f32, -0.85, 0.85, 2.25] {
        let c = vec3(x, 0.60, 2.9);
        let lost = x > 2.0;
        s.bx(c + Vec3::Y * 0.05, vec3(0.40, 0.05, 0.40), 0.015, mat::CONCRETE);
        s.turn(c, &[vec2(0.0, 0.10), vec2(0.36, 0.10), vec2(0.38, 0.14), vec2(0.36, 0.19), vec2(0.31, 0.21), vec2(0.0, 0.21)], (0.0, TAU), 24, true, 0.0, mat::CONCRETE);
        // le scanalature sono vere: sezione a stella, tirata a tronchi
        let n = [40, 40, 24, 16, 10, 8][less];
        let drums = 5;
        for j in 0..drums {
            let (y0, y1) = (0.21 + 3.40 * j as f32 / drums as f32, 0.21 + 3.40 * (j + 1) as f32 / drums as f32 - 0.006);
            let r = |y: f32| 0.285 - 0.030 * (y / 3.6).powi(2);
            let slip = if lost && j > 1 { vec3(0.02, 0.0, 0.015) } else { Vec3::ZERO };
            for i in 0..n {
                let p = |i: i32, y: f32| {
                    let a = i as f32 * TAU / n as f32;
                    let dip = if n >= 24 && i % 2 != 0 { 0.022 } else { 0.0 };
                    c + slip + way(a) * (r(y) - dip) + Vec3::Y * y
                };
                let q = [p(i, y0), p(i + 1, y0), p(i + 1, y1), p(i, y1)];
                let nor = (q[3] - q[0]).cross(q[1] - q[0]).normalize();
                w.quad(q, nor, STONE, [0.35 * d.f() * (j == 0) as i32 as f32, 0.0], [0.47; 4], 0.3);
            }
        }
        s.turn(c, &[vec2(0.0, 3.60), vec2(0.26, 3.60), vec2(0.29, 3.64), vec2(0.27, 3.67), vec2(0.38, 3.80), vec2(0.0, 3.80)], (0.0, TAU), 24, true, 0.0, mat::CONCRETE);
        s.bx(c + Vec3::Y * 3.87, vec3(0.42, 0.075, 0.42), 0.012, mat::CONCRETE);
    }
    // trabeazione: tre fasce sovrapposte, e i dentelli
    for (y, h, over) in [(4.66f32, 0.13f32, 0.0f32), (4.92, 0.12, 0.05), (5.11, 0.07, 0.16)] {
        for z in [-1.0f32, 1.0] {
            bed(&mut w, &mut d, vec3(0.0, y, 0.3 + z * (2.95 + over)), vec3(2.80 + over, h, 0.26), 0, 1.4);
            bed(&mut w, &mut d, vec3(z * (2.54 + over), y, 0.3), vec3(0.26, h, 2.68 + over), 2, 1.4);
        }
    }
    if less < 3 {
        for k in 0..30 {
            let x = (k as f32 - 14.5) * 0.19;
            w.slab(Transform::from_xyz(x, 5.02, 3.57), vec3(0.055, 0.045, 0.05), [mat::CONCRETE, 0, 0], [0.0; 2]);
        }
    }
    // timpano: lastra di fondo, cornice, l'occhio di ottone; tetto di lastre
    let top = |x: f32| 6.7 - 0.52 * x.abs();
    let tri = [vec2(-2.85, 5.16), vec2(2.85, 5.16), vec2(0.0, 6.62)];
    s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &tri, (-2.75, 3.22), Vec2::ZERO, mat::PLASTER_C);
    for e in [-1.0f32, 1.0] {
        let q = Quat::from_rotation_z(-e * 0.52f32.atan());
        let n = 7;
        for i in 0..n {
            let x = (i as f32 + 0.5) / n as f32 * 3.05;
            for j in 0..6 {
                let z = -2.85 + (j as f32 + 0.5) * 1.07;
                let t = Transform::from_xyz(e * x, top(x) + 0.03 + 0.02 * (n - i) as f32 * 0.3, z).with_rotation(q * Quat::from_rotation_x(0.01 * d.s()));
                w.block(t, vec3(3.05 / n as f32 * 0.5 * 1.13 + 0.03, 0.045, 0.531), STONE, [0.8 * d.f(), 0.0], d.1 as u32);
            }
            let t = Transform::from_xyz(e * x, top(x) - 0.10, 3.36).with_rotation(q);
            w.block(t, vec3(3.05 / n as f32 * 0.5 * 1.127, 0.10, 0.17), STONE, [0.3 * d.f(), 0.0], d.1 as u32);
        }
    }
    s.within(Transform::from_xyz(0.0, 5.72, 3.24).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
        s.turn(Vec3::ZERO, &[vec2(0.25, -0.02), vec2(0.38, -0.02), vec2(0.38, 0.05), vec2(0.34, 0.08), vec2(0.29, 0.08), vec2(0.25, 0.05), vec2(0.25, -0.02)], (0.0, TAU), 28, true, 0.0, mat::BRASS);
        s.turn(Vec3::ZERO, &[vec2(0.0, -0.01), vec2(0.12, -0.01), vec2(0.10, 0.06), vec2(0.0, 0.09)], (0.0, TAU), 18, true, 0.0, mat::BRASS);
        for k in 0..12 {
            let u = way(k as f32 * TAU / 12.0);
            s.rod(u * 0.40, u * if k % 2 == 0 { 0.62 } else { 0.52 }, 0.016, 6, mat::BRASS);
        }
    });
    w.block(Transform::from_xyz(0.0, 6.76, 3.1), vec3(0.20, 0.12, 0.20), STONE, [0.3, 0.0], 77);
    s.bx(vec3(0.0, 7.25, 3.1), vec3(0.045, 0.45, 0.030), 0.010, mat::CAST);
    s.bx(vec3(0.0, 7.38, 3.1), vec3(0.24, 0.042, 0.028), 0.010, mat::CAST);
    // il sarcofago, col coperchio spostato
    let c = vec3(0.0, 0.85, -1.4);
    for (x, z, hx, hz) in [(0.0f32, 0.46f32, 1.18f32, 0.09f32), (0.0, -0.46, 1.18, 0.09), (1.09, 0.0, 0.09, 0.37), (-1.09, 0.0, 0.09, 0.37)] {
        w.block(Transform::from_translation(c + vec3(x, 0.02, z)), vec3(hx, 0.50, hz), STONE, [0.3 * d.f(), 0.0], d.1 as u32);
    }
    w.slab(Transform::from_translation(c - Vec3::Y * 0.32), vec3(1.05, 0.03, 0.40), [mat::DARK, 0, 0], [0.0; 2]);
    for k in 0..5 {
        s.bx(c + vec3((k as f32 - 2.0) * 0.44, 0.02, 0.56), vec3(0.16, 0.32, 0.015), 0.010, mat::CONCRETE);
    }
    let lid = Transform::from_xyz(0.35, 1.44, -1.2).with_rotation(Quat::from_rotation_y(0.245));
    w.block(lid, vec3(1.25, 0.075, 0.56), STONE, [0.3, 0.0], 90);
    w.block(lid * Transform::from_xyz(0.0, 0.11, 0.0), vec3(1.10, 0.040, 0.42), STONE, [0.2, 0.0], 91);
    both(w, s)
}

/// Una campata di cancellata; nella seconda le sbarre sono state piegate da qualcosa che usciva.
pub fn fence(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(67 + seed, 0);
    for k in 0..6 {
        let x = -2.95 + (k as f32 + 0.5) * 5.9 / 6.0;
        w.block(Transform::from_xyz(x, 0.05, 0.0), vec3(5.9 / 12.0 - 0.004, 0.44, 0.17), STONE, [0.8 * d.f(), 0.0], 10 + k);
        w.block(Transform::from_xyz(x, 0.515, 0.0), vec3(5.9 / 12.0 - 0.003, 0.035, 0.205), STONE, [0.4 * d.f(), 0.0], 20 + k);
    }
    for j in 0..5 {
        w.block(Transform::from_xyz(-2.72, -0.10 + 0.49 * j as f32, 0.0), vec3(0.235, 0.243, 0.255), STONE, [0.7 * d.f(), 0.0], 30 + j);
    }
    w.block(Transform::from_xyz(-2.72, 2.16, 0.0), vec3(0.30, 0.050, 0.32), STONE, [0.3, 0.0], 40);
    s.within(Transform::from_xyz(-2.72, 2.21, 0.0), |s| s.turn(Vec3::ZERO, &[vec2(0.0, 0.0), vec2(0.27, 0.0), vec2(0.05, 0.15), vec2(0.0, 0.16)], (PI * 0.25, PI * 2.25), 4, false, 0.0, mat::CONCRETE));
    let bend = |x: f32, y: f32| if seed == 1 { 0.75 * (-(x - 0.4).powi(2) * 0.9).exp() * (y - 0.4).max(0.0) / 1.6 } else { 0.0 };
    let on = |x: f32, y: f32| vec3(x, y, bend(x, y));
    let n = [12, 12, 8, 6, 4, 4][less];
    for i in -7..=8 {
        let x = i as f32 * 0.34;
        if x < -2.4 {
            continue;
        }
        let gone = seed == 1 && (x - 0.4).abs() < 0.4;
        let tall = if gone { 0.80 + 0.25 * d.f() } else { 2.02 };
        let path: Vec<Vec3> = (0..=6).map(|j| on(x, 0.5 + (tall - 0.5) * j as f32 / 6.0)).collect();
        s.wire(&path, 0.021, n.min(8), mat::CAST);
        if !gone {
            // punta di lancia e nodo
            let dir = (path[6] - path[5]).normalize();
            let t = Transform::from_translation(path[6]).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir));
            s.within(t, |s| {
                s.turn(Vec3::ZERO, &[vec2(0.0, -0.05), vec2(0.036, -0.03), vec2(0.036, 0.0), vec2(0.018, 0.02), vec2(0.046, 0.08), vec2(0.0, 0.24)], (0.0, TAU), n.min(8), false, 0.0, mat::CAST);
            });
        }
    }
    for y in [0.85f32, 1.7] {
        // il traverso alto è strappato dove è passato
        let parts: &[(f32, f32)] = if seed == 1 && y > 1.0 { &[(-2.6, -0.05), (0.85, 2.9)] } else { &[(-2.6, 2.9)] };
        for (a, b) in parts {
            for z in [-0.028, 0.028] {
                let path: Vec<Vec3> = (0..=14).map(|j| on(a + (b - a) * j as f32 / 14.0, y) + Vec3::Z * z).collect();
                s.wire(&path, 0.018, 6, mat::CAST);
            }
        }
    }
    both(w, s)
}

/// L'ingresso del cimitero: due pilastri e un arco di ferro battuto.
pub fn gate(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(69, 0);
    for e in [-1.0f32, 1.0] {
        let c = vec3(2.0 * e, 0.0, 0.0);
        for j in 0..9 {
            // corsi di due pezzi, a giunti sfalsati
            let y = -0.20 + 0.385 * j as f32;
            for q in [-1.0f32, 1.0] {
                let (o, h) = if j % 2 == 0 { (Vec3::X, vec3(0.208, 0.190, 0.42)) } else { (Vec3::Z, vec3(0.42, 0.190, 0.208)) };
                w.block(Transform::from_translation(c + Vec3::Y * y + o * 0.211 * q), h, STONE, [0.8 * d.f(), 0.0], d.1 as u32);
            }
        }
        w.block(Transform::from_translation(c + Vec3::Y * 0.02), vec3(0.50, 0.34, 0.50), STONE, [0.5, 0.0], 5);
        w.block(Transform::from_translation(c + Vec3::Y * 3.21), vec3(0.50, 0.055, 0.50), STONE, [0.3, 0.0], 6);
        w.block(Transform::from_translation(c + Vec3::Y * 3.32), vec3(0.57, 0.060, 0.57), STONE, [0.3, 0.0], 7);
        let ball: Vec<Vec2> = [vec2(0.0, 3.38), vec2(0.16, 3.38), vec2(0.10, 3.45)].into_iter().chain((1..12).map(|k| {
            let a = -PI * 0.5 + 0.35 + (PI - 0.35) * k as f32 / 12.0;
            vec2(a.cos() * 0.29, 3.70 + a.sin() * 0.29)
        })).chain([vec2(0.0, 3.99)]).collect();
        s.turn(c, &ball, (0.0, TAU), 20, true, 0.0, mat::CONCRETE);
        // cardini rimasti senza cancello
        for y in [0.75, 2.45] {
            s.rod(vec3(1.60 * e, y, 0.0), vec3(1.48 * e, y, 0.0), 0.030, 8, mat::CAST);
            s.rod(vec3(1.48 * e, y - 0.06, 0.0), vec3(1.48 * e, y + 0.08, 0.0), 0.024, 8, mat::CAST);
        }
    }
    let arc = |r: f32, z: f32| -> Vec<Vec3> { (0..=32).map(|k| Vec2::from_angle(PI * k as f32 / 32.0).extend(0.0) * r + vec3(0.0, 2.9, z)).collect() };
    for r in [2.05f32, 1.65] {
        for z in [-0.045, 0.045] {
            s.wire(&arc(r, z), 0.026, 8, mat::CAST);
        }
    }
    // riccioli tra i due archi, a coppie che si guardano
    for k in 0..12 {
        let a = PI * (k as f32 + 0.5) / 12.0;
        let c = Vec2::from_angle(a) * 1.85 + vec2(0.0, 2.9);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let curl: Vec<Vec3> = (0..=18).map(|j| {
            let t = j as f32 / 18.0;
            let r = 0.165 * (1.0 - 0.72 * t);
            (c + Vec2::from_angle(a + side * (t * 8.2 - 0.6)) * r).extend(0.0)
        }).collect();
        s.wire(&curl, 0.013, 6, mat::CAST);
        let u = Vec2::from_angle(PI * k as f32 / 12.0);
        if k > 0 {
            s.rod((u * 1.65 + vec2(0.0, 2.9)).extend(0.0), (u * 2.05 + vec2(0.0, 2.9)).extend(0.0), 0.016, 6, mat::CAST);
        }
    }
    s.bx(vec3(0.0, 5.26, 0.0), vec3(0.036, 0.32, 0.026), 0.008, mat::CAST);
    s.bx(vec3(0.0, 5.33, 0.0), vec3(0.18, 0.034, 0.024), 0.008, mat::CAST);
    both(w, s)
}
