//! Ciò che si ottiene nei luoghi: la riserva del mercato, la conca di linfa, la porta e l'aureola della cappella. Stesse
//! misure di `sim/boon.rs`.
use super::super::real::{Dice, FAR, OLD, Work};
use super::super::smith::Smith;
use super::{both, grid, plank, way};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Un giro di punti, chiuso.
pub(super) fn hoop(c: Vec3, u: Vec3, v: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..=n).map(|i| i % n).map(|i| Vec2::from_angle(i as f32 * TAU / n as f32) * r).map(|q| c + u * q.x + v * q.y).collect()
}

/// Un serbatoio in piedi, alto 75 centimetri: piede, pancia, spalla tonda, due cerchi. Vuoto gli manca la valvola.
pub(super) fn tank(s: &mut Smith, body: u8, less: usize, spent: bool) {
    let n = [20, 20, 14, 10, 8, 6][less];
    let shape = [vec2(0.0, 0.0), vec2(0.13, 0.0), vec2(0.13, 0.04), vec2(0.165, 0.07), vec2(0.17, 0.10), vec2(0.17, 0.60), vec2(0.155, 0.67), vec2(0.12, 0.72), vec2(0.06, 0.745), vec2(0.0, 0.75)];
    s.turn(Vec3::ZERO, &shape, (0.0, TAU), n, true, 0.0, body);
    for y in [0.17, 0.52] {
        s.turn(Vec3::Y * y, &[vec2(0.168, -0.022), vec2(0.180, -0.016), vec2(0.180, 0.016), vec2(0.168, 0.022)], (0.0, TAU), n, true, 0.0, mat::STEEL);
    }
    if spent {
        return s.rod(Vec3::Y * 0.73, Vec3::Y * 0.775, 0.030, 10, mat::CAST);
    }
    s.rod(Vec3::Y * 0.73, Vec3::Y * 0.80, 0.034, 10, mat::BRASS);
    if less < FAR {
        s.wire(&hoop(Vec3::Y * 0.805, Vec3::X, Vec3::Z, 0.055, 12), 0.011, 6, mat::BRASS);
        s.rod(Vec3::Y * 0.77, vec3(0.0, 0.77, 0.075), 0.014, 8, mat::BRASS);
    }
}

pub fn hoard(open: bool, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(2101, 0);
    // il bancale: tre travetti e le assi di traverso
    for z in [-0.60f32, 0.0, 0.60] {
        plank(&mut w, vec3(-1.20, 0.07, z), vec3(1.20, 0.07, z), Vec3::Y, 0.075, 0.07);
    }
    for k in 0..11 {
        let x = -1.09 + 0.218 * k as f32;
        plank(&mut w, vec3(x, 0.170 + 0.004 * d.s(), -0.70 - 0.02 * d.f()), vec3(x, 0.170, 0.70 + 0.02 * d.f()), Vec3::Y, 0.098, 0.028);
    }
    // la gabbia: angolari imbullonati, ripiano di lamiera, corrimano a strisce
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            s.bx(vec3(x * 1.175, 1.07, z * 0.64), vec3(0.012, 0.88, 0.055), 0.004, mat::STEEL);
            s.bx(vec3(x * 1.13, 1.07, z * 0.683), vec3(0.055, 0.88, 0.012), 0.004, mat::STEEL);
            if less < FAR {
                for y in [0.28, 1.05, 1.92] {
                    s.rod(vec3(x * 1.13, y, z * 0.68), vec3(x * 1.13, y, z * 0.712), 0.018, 6, mat::CAST);
                }
            }
        }
    }
    s.bx(vec3(0.0, 1.05, 0.0), vec3(1.15, 0.014, 0.65), 0.004, mat::IRON);
    for y in [1.05f32, 1.92] {
        for (a, b) in [(vec3(-1.16, y, 0.665), vec3(1.16, y, 0.665)), (vec3(-1.16, y, -0.665), vec3(1.16, y, -0.665)), (vec3(1.155, y, -0.66), vec3(1.155, y, 0.66)), (vec3(-1.155, y, -0.66), vec3(-1.155, y, 0.66))] {
            let n = (a.distance(b) / 0.232).round() as usize;
            for k in 0..n {
                let at = |t: usize| a.lerp(b, t as f32 / n as f32);
                s.rod(at(k), at(k + 1), 0.040, 10, if k % 2 == 0 { mat::STRIPE } else { mat::CAST });
            }
        }
    }
    let n = [20, 20, 14, 10, 8, 6][less];
    for i in 0..5 {
        for j in 0..2 {
            if open && (i * 2 + j) % 4 != 1 {
                continue;
            }
            let c = vec3(-0.86 + 0.43 * i as f32, 0.20, -0.3 + 0.6 * j as f32);
            let body = if open { mat::SUIT } else { mat::ARMOR };
            s.within(Transform::from_translation(c), |s| tank(s, body, less, open));
            if open {
                continue;
            }
            // il tamburo dei colpi sul ripiano: coste tutt'attorno e il vetro in cima
            let c = c.with_y(1.066);
            s.turn(c, &[vec2(0.0, 0.0), vec2(0.150, 0.0), vec2(0.165, 0.02), vec2(0.165, 0.38), vec2(0.150, 0.41), vec2(0.105, 0.41), vec2(0.105, 0.43), vec2(0.0, 0.43)], (0.0, TAU), n, true, 0.0, mat::STEEL);
            s.turn(c + Vec3::Y * 0.43, &[vec2(0.098, -0.01), vec2(0.098, 0.02), vec2(0.06, 0.042), vec2(0.0, 0.05)], (0.0, TAU), n, true, 0.0, mat::VISOR);
            if less < FAR {
                for k in 0..10 {
                    let u = way(k as f32 * TAU / 10.0) * 0.166;
                    s.rod(c + u + Vec3::Y * 0.06, c + u + Vec3::Y * 0.35, 0.013, 6, mat::CAST);
                }
            }
        }
    }
    both(w, s)
}

pub fn sap(dry: bool, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let ridge = |a: f32, y: f32| {
        let u = vec2(a.cos(), a.sin());
        let bend = 1.6 * (lump(u * 2.0 + vec2(y * 0.5, 3.0), 207) - 0.5);
        0.07 * (a * 8.0 + bend).sin().abs().powf(0.55) + 0.05 * (lump(u * 4.0 + vec2(y * 2.0, 0.0), 208) - 0.5)
    };
    // il ceppo con la conca, un foglio solo: fianco, orlo tondo, dentro
    let n = [uvec2(96, 40), uvec2(96, 40), uvec2(48, 22), uvec2(28, 12), uvec2(14, 8), uvec2(9, 6)][less];
    let side = |y: f32| 0.40 + 0.34 * (y / 0.95).clamp(0.0, 1.0).powi(2) + 0.20 * (1.0 - y / 0.3).max(0.0);
    grid(&mut w, n, |q| {
        let (a, t) = (-q.x * TAU, q.y);
        let rag = 0.05 * (lump(vec2(a.cos(), a.sin()) * 3.0, 209) - 0.5);
        let (r, y) = if t < 0.62 {
            let y = -0.1 + 1.02 * t / 0.62;
            (side(y) + ridge(a, y), y)
        } else if t < 0.74 {
            // l'orlo gira da fuori a dentro
            let b = (t - 0.62) / 0.12 * PI;
            let wide = side(0.92) + ridge(a, 0.92);
            let mid = (wide + 0.53) * 0.5;
            (mid + (wide - mid) * b.cos(), 0.92 + 0.07 * b.sin())
        } else {
            let b = (t - 0.74) / 0.26;
            (0.53 * (1.0 - b * b), 0.92 - 0.20 * (b * PI * 0.5).sin())
        };
        way(a) * r + Vec3::Y * (y + rag * (y / 0.9).clamp(0.0, 1.0))
    }, false, 0.25, |p| {
        let far = vec2(p.x, p.z).length();
        let moss = ((lump(vec2(p.x + p.z, p.y) * 3.0, 210) - 0.60) * 2.4).clamp(0.0, 0.45);
        ([mat::WOOD, mat::LEAF, OLD], [if far < 0.5 { 0.0 } else { moss }, 0.0])
    });
    // la radice che sale lungo il muro: una grossa e tre più sottili che le girano attorno
    let round = [18, 18, 12, 8, 6, 5][less];
    let root = |t: f32| vec3(0.95, 0.0, 0.0).lerp(vec3(0.98, 2.4, 0.1), t) + vec3(0.04 * (t * 7.0).sin(), 0.0, 0.05 * (t * 5.0).cos());
    let steps = [16, 16, 10, 7, 5, 4][less];
    let path: Vec<(Vec3, f32)> = (0..=steps).map(|i| i as f32 / steps as f32).map(|t| (root(t), 0.25 - 0.09 * t + 0.10 * (1.0 - t * 4.0).max(0.0))).collect();
    w.limb(&path, round, mat::WOOD, 0.10, 0.48);
    for k in 0..if less < FAR { 3 } else { 0 } {
        let a = k as f32 * TAU / 3.0 + 0.6;
        let path: Vec<(Vec3, f32)> = (0..=steps).map(|i| i as f32 / steps as f32).map(|t| {
            let b = a + 2.4 * t;
            (root(t) + way(b) * (0.24 - 0.08 * t), 0.075 - 0.04 * t)
        }).collect();
        w.limb(&path, 9, mat::WOOD, 0.08, 0.48);
    }
    if dry {
        // resta la crosta sul fondo
        grid(&mut w, uvec2(24, 3), |q| way(-q.x * TAU) * 0.34 * (1.0 - q.y) + Vec3::Y * (0.765 + 0.01 * (q.x * 60.0).sin() * (1.0 - q.y)), false, 0.02, |_| ([mat::CRUST, mat::GLUE, 0], [0.30, 0.0]));
        return w.done();
    }
    // la linfa: lo specchio, coi cerchi dove cade, e i fili che colano dalla radice
    let n = [uvec2(40, 12), uvec2(40, 12), uvec2(24, 6), uvec2(12, 2), uvec2(8, 1), uvec2(6, 1)][less];
    grid(&mut w, n, |q| {
        let p = way(-q.x * TAU) * 0.535 * (1.0 - q.y);
        let far = p.distance(vec3(0.42, 0.0, 0.0));
        p + Vec3::Y * (0.885 + 0.012 * (far * 34.0).cos() * (-far * 4.0).exp())
    }, false, 0.1, |_| ([mat::HALO, 0, 0], [0.0; 2]));
    for k in 0..[4, 4, 3, 1, 1, 1][less] {
        let e = [0.0f32, 0.075, -0.07, 0.03][k];
        let r = [0.055f32, 0.028, 0.022, 0.018][k];
        let path: Vec<(Vec3, f32)> = (0..=10).map(|i| i as f32 / 10.0).map(|t| {
            let p = vec3(0.79 - 0.03 * k as f32, 2.02 - 0.10 * k as f32, 0.05 + e).lerp(vec3(0.52 - 0.05 * k as f32, 0.88, e * 1.4), t);
            // segue la radice, poi si stacca e cade nella conca
            (p + Vec3::X * 0.06 * (t * PI).sin(), r * (1.35 - 0.8 * (t * PI).sin()))
        }).collect();
        w.limb(&path, [10, 10, 8, 5, 4, 4][less], mat::HALO, 0.0, 0.48);
    }
    // la ferita da cui esce: il labbro di corteccia attorno alla goccia
    let mut s = Smith::default();
    s.within(Transform::from_xyz(0.80, 1.98, 0.05).with_rotation(Quat::from_rotation_z(PI * 0.5 + 0.1)).with_scale(vec3(1.0, 1.0, 0.75)), |s| {
        s.turn(Vec3::ZERO, &[vec2(0.13, -0.02), vec2(0.17, 0.02), vec2(0.16, 0.07), vec2(0.12, 0.08), vec2(0.10, 0.04)], (0.0, TAU), 16, true, 0.0, mat::WOOD);
        s.turn(Vec3::ZERO, &[vec2(0.115, 0.03), vec2(0.09, 0.08), vec2(0.05, 0.11), vec2(0.0, 0.12)], (0.0, TAU), 16, true, 0.0, mat::HALO);
    });
    both(w, s)
}

pub fn door(less: usize) -> Mesh {
    let mut s = Smith::default();
    let near = less < FAR;
    for e in [-1.0f32, 1.0] {
        // l'anta: lastra, cornice riportata, due specchi rientrati per faccia
        s.bx(vec3(e * 0.423, 1.38, 0.0), vec3(0.412, 1.375, 0.075), 0.008, mat::IRON);
        for z in [-1.0f32, 1.0] {
            let z = z * 0.095;
            for x in [0.075, 0.770] {
                s.bx(vec3(e * x, 1.38, z), vec3(0.060, 1.370, 0.028), 0.008, mat::IRON);
            }
            for y in [0.075, 1.38, 2.685] {
                s.bx(vec3(e * 0.423, y, z), vec3(0.29, 0.070, 0.027), 0.008, mat::IRON);
            }
            if !near {
                continue;
            }
            // chiodi a testa tonda, uno ogni venti centimetri
            for k in 0..13 {
                let y = 0.16 + 0.204 * k as f32;
                let out = Vec3::Z * z.signum();
                let c = vec3(e * 0.770, y, z + out.z * 0.026);
                s.rod(c, c + out * 0.014, 0.019, 8, mat::STEEL);
            }
        }
        // bandelle fucinate: finiscono a giglio, coi loro bulloni
        for y in [0.35f32, 2.42] {
            let at = |x: f32, r: f32| (vec3(e * x, y, 0.135), r);
            s.blade(&[at(0.83, 0.060), at(0.60, 0.052), at(0.36, 0.040), at(0.28, 0.030), at(0.23, 0.075), at(0.15, 0.052), at(0.09, 0.004)], Vec3::Z, 0.034, mat::STEEL);
            s.rod(vec3(e * 0.835, y - 0.10, 0.10), vec3(e * 0.835, y + 0.10, 0.10), 0.042, 12, mat::CAST);
            if near {
                for x in [0.74, 0.52, 0.33] {
                    s.rod(vec3(e * x, y, 0.14), vec3(e * x, y, 0.166), 0.020, 6, mat::CAST);
                }
            }
        }
    }
    s.bx(vec3(0.0, 1.38, 0.135), vec3(0.82, 0.050, 0.018), 0.006, mat::STEEL);
    // il sigillo d'ottone a cavallo delle ante: anello con dodici tacche, raggi, e la luce dietro
    s.within(Transform::from_xyz(0.0, 1.38, 0.15).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
        let n = [40, 40, 28, 16, 10, 8][less];
        s.turn(Vec3::ZERO, &[vec2(0.205, 0.0), vec2(0.340, 0.0), vec2(0.340, 0.040), vec2(0.318, 0.062), vec2(0.290, 0.050), vec2(0.250, 0.050), vec2(0.228, 0.070), vec2(0.205, 0.055), vec2(0.205, 0.0)], (0.0, TAU), n, true, 0.0, mat::BRASS);
        s.turn(Vec3::ZERO, &[vec2(0.205, 0.0), vec2(0.205, 0.022), vec2(0.10, 0.034), vec2(0.0, 0.038)], (0.0, TAU), n, true, 0.0, mat::HALO);
        if near {
            for k in 0..12 {
                let u = way(k as f32 * TAU / 12.0);
                let long = if k % 3 == 0 { 0.075 } else { 0.028 };
                s.bx_from(u * 0.300 + Vec3::Y * 0.058, u * (0.312 + long) + Vec3::Y * 0.050, vec2(0.014, 0.012), mat::BRASS);
            }
            for k in 0..4 {
                let u = way(k as f32 * TAU / 4.0 + PI / 4.0);
                s.bx_from(u * 0.05 + Vec3::Y * 0.050, u * 0.21 + Vec3::Y * 0.050, vec2(0.013, 0.010), mat::BRASS);
            }
            s.turn(Vec3::Y * 0.035, &[vec2(0.062, 0.0), vec2(0.062, 0.022), vec2(0.040, 0.036), vec2(0.0, 0.040)], (0.0, TAU), 16, true, 0.0, mat::BRASS);
        }
    });
    s.done()
}

pub fn relic(less: usize) -> Mesh {
    let mut s = Smith::default();
    let n = [28, 28, 20, 12, 8, 6][less];
    let foot = [vec2(0.0, 0.0), vec2(0.135, 0.0), vec2(0.140, 0.018), vec2(0.115, 0.036), vec2(0.070, 0.055), vec2(0.036, 0.100), vec2(0.030, 0.135), vec2(0.052, 0.150), vec2(0.052, 0.168), vec2(0.030, 0.185), vec2(0.0, 0.19)];
    s.turn(Vec3::ZERO, &foot, (0.0, TAU), n, true, 0.0, mat::BRASS);
    let c = Vec3::Y * 0.60;
    // l'aureola: due cerchi d'oro acceso legati da una treccia
    let round = [48, 48, 32, 20, 12, 10][less];
    s.wire(&hoop(c, Vec3::X, Vec3::Y, 0.385, round), 0.024, 8, mat::HALO);
    s.wire(&hoop(c, Vec3::X, Vec3::Y, 0.325, round), 0.017, 8, mat::HALO);
    if less < FAR {
        let twist: Vec<Vec3> = (0..=120).map(|i| i % 120).map(|i| i as f32 / 120.0 * TAU).map(|a| c + vec3(a.cos(), a.sin(), 0.0) * (0.355 + 0.026 * (a * 20.0).cos()) + Vec3::Z * 0.026 * (a * 20.0).sin()).collect();
        s.wire(&twist, 0.009, 5, mat::BRASS);
    }
    for k in 0..16 {
        let u = Vec2::from_angle((k as f32 + 0.5) * TAU / 16.0).extend(0.0);
        let long = if k % 2 == 0 { 0.095 } else { 0.050 };
        s.blade(&[(c + u * 0.395, 0.020), (c + u * (0.405 + long * 0.4), 0.014), (c + u * (0.405 + long), 0.002)], Vec3::Z, 0.022, mat::HALO);
    }
    // la brace, tagliata a gemma, e le quattro grinfie che la tengono
    let gem = [vec2(0.0, -0.165), vec2(0.085, -0.095), vec2(0.128, -0.010), vec2(0.105, 0.065), vec2(0.045, 0.120), vec2(0.0, 0.135)];
    s.turn(c, &gem, (0.0, TAU), 7, false, 0.0, mat::FIRE);
    for k in 0..if less < FAR { 4 } else { 0 } {
        let u = way(k as f32 * TAU / 4.0 + 0.5);
        let claw = [(0.02, 0.18), (0.06, 0.29), (0.115, 0.42), (0.143, 0.55), (0.130, 0.64), (0.095, 0.69)];
        s.wire(&claw.map(|(r, y)| u * r + Vec3::Y * y), 0.010, 6, mat::BRASS);
    }
    s.done()
}
