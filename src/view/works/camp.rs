//! Le strutture sparse nella zona: cisterna, capsula, sacello, condotta, torre faro, albero secco. Stesse misure di
//! `sim/outpost.rs`.
use super::super::real::{Dice, FAR, Work};
use super::super::smith::Smith;
use super::gifts::{hoop, tank};
use super::{both, clip, grid, way};
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const STONE: [u8; 3] = [mat::CONCRETE, mat::STONE_B, mat::LEAF];

/// Chiude il taglio di un guscio: dal bordo di fuori a quello di dentro, che `inside` trova da un punto di fuori.
fn lip(w: &mut Work, rim: &[(Vec3, Vec3)], inside: impl Fn(Vec3) -> Vec3, away: impl Fn(Vec3) -> Vec3, m: [u8; 3], k: [f32; 2]) {
    for (p, q) in rim {
        let (a, b) = (inside(*p), inside(*q));
        let n = (*q - *p).cross(a - *p).normalize_or(Vec3::Y);
        let n = if n.dot(away((*p + *q) * 0.5)) < 0.0 { -n } else { n };
        w.quad([*p, *q, b, a], n, m, k, [0.52; 4], 0.10);
    }
}
/// La pendenza di `f` in `p`.
fn slope(f: impl Fn(Vec3) -> f32, p: Vec3) -> Vec3 {
    let e = 0.03;
    Vec3::from_array([Vec3::X, Vec3::Y, Vec3::Z].map(|a| f(p + a * e) - f(p - a * e))).normalize_or(Vec3::Y)
}

// -------------------------------------------------------------------- cisterna

pub fn cistern(less: usize) -> Mesh {
    const R: f32 = 1.55;
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mid = Vec3::Y * 2.15;
    let rip = |p: Vec3| {
        let c = p - mid - vec3(1.4, 0.5, 1.55);
        // come l'ellisse di `outpost::cistern`
        let (k, k2) = ((c / vec3(0.95, 0.62, 0.8)).length(), (c / vec3(0.90, 0.38, 0.64)).length());
        k * (k - 1.0) / k2.max(1e-3) + 0.16 * (lump(vec2(p.x, p.y) * 2.6, 3) - 0.5)
    };
    // quanto è largo il serbatoio in `x`: dritto nel mezzo, bombato ai capi
    let wide = |x: f32, r: f32| (r * r - ((x.abs() - 3.1).max(0.0) * 1.9).powi(2)).max(0.0).sqrt();
    let skin = |x: f32, a: f32, r: f32| {
        let p = mid + vec3(x, a.sin() * wide(x, r), a.cos() * wide(x, r));
        // attorno allo squarcio la lamiera si è aperta in fuori
        let curl = (1.0 - (rip(p) / 0.28).max(0.0)).max(0.0);
        p + vec3(0.0, a.sin(), a.cos()) * 0.13 * curl * curl
    };
    let around = [96, 96, 56, 32, 18, 10][less];
    let reach = |r: f32| 3.1 + r / 1.9 - 0.002;
    // quattro virole saldate, una dentro l'altra, e i due fondi
    let cuts = [-1.0f32, -0.7917, -0.40, 0.0, 0.40, 0.7917, 1.0];
    for k in 0..6 {
        let (from, to) = (cuts[k] * reach(R), cuts[k + 1] * reach(R));
        let end = k == 0 || k == 5;
        let r = R - if k % 2 == 0 { 0.0 } else { 0.012 };
        let n = [if end { 14 } else { 26 }, if end { 14 } else { 26 }, 12, 6, 3, 2][less];
        let at = w.b.idx.len();
        grid(&mut w, uvec2(n, around), |q| {
            // sui fondi i passi si stringono verso il polo
            let t = if k == 0 { 1.0 - (1.0 - q.x * q.x).max(0.0).sqrt() } else if k == 5 { (1.0 - (1.0 - q.x).powi(2)).max(0.0).sqrt() } else { q.x };
            skin(from + (to - from) * t, q.y * TAU, r)
        }, false, 0.16, |_| ([mat::IRON, 0, 0], [0.0; 2]));
        let rim = clip(&mut w, at, |p| -rip(p));
        lip(&mut w, &rim, |p| p - vec3(0.0, p.y - mid.y, p.z).normalize_or(Vec3::Z) * 0.05, |p| -slope(rip, p), [mat::STEEL, 0, 0], [0.0; 2]);
    }
    // dentro: la stessa lamiera vista da sotto, nera di fondo
    let at = w.b.idx.len();
    grid(&mut w, uvec2([48, 48, 24, 12, 6, 4][less], around), |q| skin((q.x * 2.0 - 1.0) * reach(R - 0.12), q.y * TAU, R - 0.05), true, 0.16, |p| ([mat::IRON, mat::GRIME, 0], [(0.9 - (p.y - 0.8) * 0.9).clamp(0.10, 0.66), 0.0]));
    clip(&mut w, at, |p| -rip(p));
    // la melma rimasta sul fondo
    grid(&mut w, uvec2(24, 6), |q| {
        let x = (q.x * 2.0 - 1.0) * 3.2;
        vec3(x, 0.93 + 0.015 * (x * 5.0).sin(), (q.y * 2.0 - 1.0) * 0.90)
    }, true, 0.05, |_| ([mat::GRIME, 0, 0], [0.0; 2]));
    // la fascia gialla, i cerchi
    let at = w.b.idx.len();
    grid(&mut w, uvec2([80, 80, 40, 20, 10, 6][less], 2), |q| skin((q.x * 2.0 - 1.0) * 2.9, 0.12 + 0.17 * q.y, R + 0.006), false, 0.16, |_| ([mat::STRIPE, 0, 0], [0.0; 2]));
    clip(&mut w, at, |p| -rip(p));
    for x in [-2.6f32, 0.0, 2.6] {
        let shape = [(-0.09f32, 0.0f32), (-0.09, 0.045), (-0.075, 0.06), (0.075, 0.06), (0.09, 0.045), (0.09, 0.0)];
        for k in 0..5 {
            let at = w.b.idx.len();
            grid(&mut w, uvec2(1, around), |q| {
                let (a, b) = (shape[k], shape[k + 1]);
                skin(x + a.0 + (b.0 - a.0) * q.x, q.y * TAU, R + a.1 + (b.1 - a.1) * q.x)
            }, false, 0.06, |_| ([mat::STEEL, 0, 0], [0.0; 2]));
            clip(&mut w, at, |p| -rip(p));
        }
        // il tenditore del cerchio, dietro, e i ribattini
        if less < FAR {
            s.bx(mid + vec3(x, 0.10, -R - 0.10), vec3(0.07, 0.03, 0.06), 0.006, mat::CAST);
            s.bx(mid + vec3(x, -0.10, -R - 0.10), vec3(0.07, 0.03, 0.06), 0.006, mat::CAST);
            s.rod(mid + vec3(x, -0.20, -R - 0.11), mid + vec3(x, 0.20, -R - 0.11), 0.022, 8, mat::STEEL);
        }
        // la sella: cemento gettato a misura della pancia
        let seat = |z: f32| (2.15 - (1.575f32.powi(2) - z * z).max(0.0).sqrt()).min(1.28);
        for k in 0..10 {
            let (a, b) = (-1.36 + 0.272 * k as f32, -1.36 + 0.272 * (k + 1) as f32);
            let foot = |z: f32| if k == 0 || k == 9 { if z.abs() > 1.3 { z * 0.93 } else { z } } else { z };
            s.pull(Vec3::X * x, (Vec3::Z, Vec3::Y), &[vec2(a, -0.06), vec2(b, -0.06), vec2(foot(b), seat(b)), vec2(foot(a), seat(a))], (-0.24, 0.24), Vec2::ZERO, mat::CONCRETE);
        }
        w.block(Transform::from_xyz(x, 0.03, 0.0), vec3(0.34, 0.09, 1.46), STONE, [0.5, 0.0], 40 + x as u32);
    }
    if less < 2 {
        for x in [-0.40f32, 0.0, 0.40].map(|k| k * reach(R)).into_iter().flat_map(|x| [x - 0.05, x + 0.05]) {
            for k in 0..44 {
                let a = k as f32 * TAU / 44.0;
                let p = skin(x, a, R);
                if rip(p) > 0.10 && x.abs() > 0.2 {
                    let n = vec3(0.0, a.sin(), a.cos());
                    s.rod(p - n * 0.004, p + n * 0.012, 0.016, 6, mat::STEEL);
                }
            }
        }
    }
    // il passo d'uomo col suo volantino
    let c = vec3(-1.3, 3.62, 0.0);
    s.turn(c, &[vec2(0.36, 0.0), vec2(0.36, 0.16), vec2(0.44, 0.17), vec2(0.44, 0.22), vec2(0.45, 0.235), vec2(0.45, 0.28), vec2(0.40, 0.30), vec2(0.20, 0.34), vec2(0.0, 0.35)], (0.0, TAU), [32, 32, 20, 12, 8, 6][less], true, 0.0, mat::STEEL);
    if less < FAR {
        for k in 0..10 {
            let u = way(k as f32 * TAU / 10.0) * 0.405;
            s.rod(c + u + Vec3::Y * 0.14, c + u + Vec3::Y * 0.325, 0.022, 6, mat::CAST);
        }
        s.rod(c + Vec3::Y * 0.33, c + Vec3::Y * 0.45, 0.026, 10, mat::CAST);
        s.wire(&hoop(c + Vec3::Y * 0.45, Vec3::X, Vec3::Z, 0.17, 20), 0.016, 8, mat::PAINT);
        for k in 0..3 {
            let u = way(k as f32 * TAU / 3.0) * 0.165;
            s.rod(c + Vec3::Y * 0.45, c + u + Vec3::Y * 0.45, 0.012, 6, mat::PAINT);
        }
    }
    // lo scarico: curva, flange, saracinesca
    let bend = |t: f32| vec3(-3.4, 1.1, 0.0).lerp(vec3(-4.0, 0.9, 0.0), t).lerp(vec3(-4.0, 0.9, 0.0).lerp(vec3(-3.9, -0.1, 0.0), t), t);
    let path: Vec<Vec3> = (0..=12).map(|i| bend(i as f32 / 12.0)).collect();
    s.wire(&path, 0.150, [18, 18, 12, 8, 6, 5][less], mat::STEEL);
    for t in [0.42f32, 0.50, 0.80] {
        let u = (bend(t + 0.02) - bend(t - 0.02)).normalize();
        s.rod(bend(t) - u * 0.022, bend(t) + u * 0.022, 0.215, 18, mat::CAST);
    }
    // la scaletta, con gli staffoni
    let up = |y: f32, z: f32| vec3(-2.0 + z, y, -1.75 + 0.5 * y / 3.2);
    for z in [-0.22f32, 0.22] {
        s.bx_from(up(0.0, z), up(3.25, z), vec2(0.014, 0.034), mat::STEEL);
    }
    for k in 1..=8 {
        s.rod(up(0.4 * k as f32, -0.22), up(0.4 * k as f32, 0.22), 0.018, 8, mat::STEEL);
    }
    both(w, s)
}

// --------------------------------------------------------------------- capsula

pub fn pod(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let turn = Transform::from_xyz(0.0, 0.2, 0.0).with_rotation(Quat::from_rotation_z(0.26) * Quat::from_rotation_x(-0.12));
    let back = turn.compute_affine().inverse();
    let mut s = Smith::default();
    let wide = |y: f32| 1.42 - 0.62 * ((y - 2.2) / 1.9).clamp(0.0, 1.0).powi(2);
    // positivo dove sta il portello, con gli angoli tondi
    let hole = |p: Vec3| {
        let q = back.transform_point3(p);
        let e = (vec2(q.x.abs(), (q.y - 1.55).abs()) - vec2(0.46, 0.79)).max(Vec2::ZERO).length() - 0.16;
        if q.z > 0.0 { -e } else { -1.0 }
    };
    let n = [72, 72, 40, 24, 14, 8][less];
    // le fasce del guscio, ognuna con la sua vernice; tra l'una e l'altra il giunto
    for (lo, hi, m, over) in [(-0.55f32, 0.53f32, mat::ARMOR, 0.0f32), (0.55, 0.93, mat::STRIPE, 0.0), (0.95, 2.53, mat::ARMOR, 0.0), (2.55, 2.72, mat::STEEL, 0.030), (2.74, 3.43, mat::ARMOR, 0.0), (3.45, 3.95, mat::STRIPE, 0.0)] {
        let rows = (((hi - lo) / [0.12, 0.12, 0.2, 0.4, 0.8, 2.0][less]).ceil() as u32).max(1);
        let at = w.b.idx.len();
        grid(&mut w, uvec2(n, rows), |q| {
            let y = lo + (hi - lo) * q.y;
            turn * (way(-q.x * TAU) * (wide(y) + over) + Vec3::Y * y)
        }, false, 0.17, |_| ([m, 0, 0], [0.0; 2]));
        let rim = clip(&mut w, at, hole);
        lip(&mut w, &rim, |p| {
            let q = back.transform_point3(p);
            turn * (q - q.with_y(0.0).normalize_or(Vec3::Z) * 0.17)
        }, |p| slope(hole, p), [mat::STEEL, 0, 0], [0.0; 2]);
        for y in [lo, hi] {
            let ring = |r: f32| hoop(Vec3::Y * y, Vec3::X, Vec3::Z, wide(y) + r, n as usize);
            let (a, b) = (ring(over), ring(-0.03));
            for k in 0..n as usize {
                let v = [a[k], a[k + 1], b[k + 1], b[k]].map(|v| turn * v);
                if hole(v[0]) < 0.0 && hole(v[1]) < 0.0 {
                    w.quad(v, turn.rotation * if y == lo { -Vec3::Y } else { Vec3::Y }, [mat::CAST, 0, 0], [0.0; 2], [0.6; 4], 0.03);
                }
            }
        }
    }
    let at = w.b.idx.len();
    grid(&mut w, uvec2(n, 8), |q| {
        let y = 0.50 + 3.42 * q.y;
        turn * (way(-q.x * TAU) * (wide(y) - 0.16) + Vec3::Y * y)
    }, true, 0.17, |_| ([mat::IRON, 0, 0], [0.0; 2]));
    clip(&mut w, at, hole);
    s.within(turn, |s| {
        // le nervature lungo i giunti verticali
        for k in 0..8 {
            let u = way((k as f32 + 0.5) * PI / 4.0);
            for j in 0..6 {
                let (a, b) = (-0.5 + 0.73 * j as f32, -0.5 + 0.73 * (j + 1) as f32);
                let p = |y: f32| u * (wide(y) + 0.008) + Vec3::Y * y;
                if u.z > 0.85 && b > 0.5 && a < 2.6 {
                    continue;
                }
                s.bx_from(p(a), p(b), vec2(0.030, 0.022), mat::CAST);
            }
        }
        // la punta: calotta d'acciaio, golfare, antenna piegata
        s.turn(Vec3::Y * 3.95, &[vec2(wide(3.95), -0.02), vec2(wide(3.95) + 0.02, 0.0), vec2(wide(3.95) - 0.02, 0.05), vec2(0.55, 0.16), vec2(0.30, 0.22), vec2(0.0, 0.24)], (0.0, TAU), [36, 36, 24, 14, 8, 6][less], true, 0.0, mat::STEEL);
        if less < FAR {
            s.wire(&hoop(Vec3::Y * 4.25, Vec3::X, Vec3::Y, 0.09, 14), 0.024, 8, mat::CAST);
            for k in 0..12 {
                let u = way(k as f32 * TAU / 12.0) * 0.68;
                s.rod(u + Vec3::Y * 4.04, u + Vec3::Y * 4.10, 0.030, 6, mat::CAST);
            }
        }
        // la cornice del portello e i cardini divelti
        let (hx, hy, c) = (0.67f32, 1.00f32, vec3(0.0, 1.55, 1.27));
        for e in [-1.0f32, 1.0] {
            s.bx(c + vec3(e * hx, 0.0, 0.0), vec3(0.055, hy + 0.05, 0.11), 0.012, mat::STEEL);
            s.bx(c + vec3(0.0, e * hy, 0.10), vec3(hx + 0.05, 0.055, 0.09), 0.012, mat::STEEL);
        }
        for y in [-0.6f32, 0.6] {
            s.rod(c + vec3(-hx - 0.06, y - 0.12, 0.10), c + vec3(-hx - 0.06, y + 0.12, 0.10), 0.040, 10, mat::CAST);
        }
        // il ripiano forato, le bombole con le cinghie
        s.turn(Vec3::Y * 0.50, &[vec2(0.0, 0.0), vec2(1.24, 0.0), vec2(1.24, 0.08), vec2(0.0, 0.08)], (0.0, TAU), 32, true, 0.0, mat::STEEL);
        for x in [-0.55f32, 0.0, 0.55] {
            s.within(Transform::from_xyz(x, 0.585, -0.65).with_scale(vec3(1.24, 1.72, 1.24)), |s| tank(s, mat::SUIT, less, true));
            for y in [0.95, 1.50] {
                s.wire(&hoop(vec3(x, y, -0.65), Vec3::X, Vec3::Z, 0.222, 16), 0.016, 6, mat::CAST);
            }
        }
        // le tre alette: lamiera spessa, bordo d'attacco d'acciaio, bulloni al piede
        for k in 0..3 {
            let b = k as f32 * TAU / 3.0 + 0.5;
            let q = Quat::from_rotation_y(-b);
            s.within(Transform::from_rotation(q), |s| {
                s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &[vec2(1.30, -0.28), vec2(2.20, -0.28), vec2(1.44, 2.20), vec2(1.30, 2.26)], (-0.045, 0.045), Vec2::ZERO, mat::IRON);
                s.bx_from(vec3(2.22, -0.32, 0.0), vec3(1.42, 2.28, 0.0), vec2(0.035, 0.065), mat::STEEL);
                for e in [-1.0f32, 1.0] {
                    s.bx(vec3(1.50, 0.85, 0.055 * e), vec3(0.09, 0.95, 0.012), 0.004, mat::STEEL);
                    if less < FAR {
                        for j in 0..5 {
                            let c = vec3(1.51, 0.05 + 0.4 * j as f32, 0.065 * e);
                            s.rod(c, c + Vec3::Z * 0.022 * e, 0.024, 6, mat::CAST);
                        }
                    }
                }
            });
        }
    });
    // la terra che ha sollevato, a zolle
    let high = |p: Vec2| {
        let g = p.length();
        let b = p.y.atan2(p.x);
        0.85 * (-((g - 1.95) / if g > 1.95 { 0.36 } else { 0.42 }).powi(2)).exp() * (0.6 + 0.5 * lump(vec2(b * 1.6, 2.0), 6)) + 0.10 * (lump(p * 5.0, 301) - 0.5)
    };
    let n = [uvec2(120, 14), uvec2(120, 14), uvec2(60, 8), uvec2(30, 5), uvec2(16, 3), uvec2(10, 3)][less];
    grid(&mut w, n, |q| {
        let p = way(-q.x * TAU) * (1.35 + 1.25 * q.y);
        // la giunta del giro
        let flat = vec2(p.x, p.z);
        p + Vec3::Y * (high(flat) - 0.12 * ((q.y - 0.75) * 4.0).max(0.0))
    }, true, 0.4, |p| ([mat::ROCK, mat::LITTER, 0], [0.62 * lump(vec2(p.x, p.z) * 3.0, 302), 0.0]));
    let mut d = Dice(3001, 0);
    for k in 0..[34, 34, 16, 0, 0, 0][less] {
        let p = way(d.f() * TAU) * (1.65 + 0.75 * d.f());
        let h = 0.05 + 0.09 * d.f() * d.f();
        let t = Transform::from_translation(p + Vec3::Y * high(vec2(p.x, p.z))).with_rotation(Quat::from_euler(EulerRot::XYZ, d.f() * TAU, d.f() * TAU, 0.0));
        super::boulder(&mut w, t, vec3(h, h * 0.7, h * 0.85), h * 0.4, h, |p| 0.15 * h * (lump(vec2(p.x + p.y, p.z) * 9.0, 303 + k) - 0.5), |_, _| ([mat::ROCK, mat::LITTER, 0], [if k % 3 == 0 { 0.8 } else { 0.0 }, 0.0]));
    }
    both(w, s)
}

// --------------------------------------------------------------------- sacello

pub fn shrine(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(3101, 0);
    let wide = 1.0 / (PI / 8.0).cos();
    let eight = Transform::from_rotation(Quat::from_rotation_y(PI / 8.0));
    // i tre gradini: un nucleo e il giro di lastre consumate
    for (j, (r, lo, hi)) in [(2.7f32, -0.12f32, 0.18f32), (2.2, 0.10, 0.38), (1.7, 0.30, 0.58)].into_iter().enumerate() {
        s.within(eight, |s| s.turn(Vec3::ZERO, &[vec2(0.0, lo), vec2((r - 0.06) * wide, lo), vec2((r - 0.06) * wide, hi - 0.02), vec2(0.0, hi - 0.02)], (0.0, TAU), 8, false, 0.0, mat::CONCRETE));
        for k in 0..8 {
            let a = k as f32 * TAU / 8.0;
            let long = r * (PI / 8.0).tan();
            let n = if less > 3 { 1 } else { 3 - j / 2 };
            for i in 0..n {
                let half = long / n as f32;
                let along = -long + half * (2 * i + 1) as f32;
                let sink = 0.02 * d.f() * d.f();
                let t = Transform::from_translation(way(a) * (r - 0.19 - 0.5 * sink) + way(a + PI * 0.5) * along + Vec3::Y * ((lo + hi) * 0.5 - sink)).with_rotation(Quat::from_rotation_y(PI * 0.5 - a) * Quat::from_rotation_z(0.012 * d.s()));
                let moss = (lump(vec2(a * 2.0, j as f32 * 3.0 + i as f32), 311) - 0.5).clamp(0.0, 0.18);
                w.block(t, vec3(half - 0.007, (hi - lo) * 0.5, 0.19), STONE, [0.55 * d.f(), moss], 700 + (j * 64 + k * 4 + i) as u32);
            }
        }
    }
    // la vasca a otto lati, la fascia d'ottone, la luce che ci sta dentro
    s.within(eight, |s| {
        let shape: Vec<Vec2> = [(0.97, 0.56), (0.97, 0.70), (0.91, 0.76), (0.78, 0.80), (0.76, 0.86), (0.82, 1.00), (0.94, 1.12), (0.96, 1.26), (0.93, 1.30), (0.76, 1.30), (0.70, 1.24), (0.62, 1.08), (0.40, 0.98), (0.0, 0.96)].iter().map(|(r, y)| vec2(r * wide, *y)).collect();
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), 8, false, 0.0, mat::CONCRETE);
        let band: Vec<Vec2> = [(0.94, 1.13), (0.985, 1.14), (0.985, 1.17), (0.972, 1.18), (0.972, 1.22), (0.985, 1.23), (0.985, 1.26), (0.94, 1.27)].iter().map(|(r, y)| vec2(r * wide, *y)).collect();
        s.turn(Vec3::ZERO, &band, (0.0, TAU), 8, false, 0.0, mat::BRASS);
        s.turn(Vec3::ZERO, &[vec2(0.66, 1.07), vec2(0.40, 1.085), vec2(0.0, 1.09)], (0.0, TAU), 8, true, 0.0, mat::HALO);
    });
    if less < FAR {
        // un raggio d'ottone su ogni faccia della vasca
        for k in 0..8 {
            let u = way(k as f32 * TAU / 8.0);
            let v = way(k as f32 * TAU / 8.0 + PI * 0.5);
            let c = u * 0.845 + Vec3::Y * 0.98;
            let up = vec3(u.x * 0.55, 0.83, u.z * 0.55).normalize();
            for (r, l) in [(0.0f32, 0.12f32), (0.7, 0.09), (-0.7, 0.09)] {
                let dir = up * r.cos() + v * r.sin();
                s.blade(&[(c - up * 0.06, 0.006), (c - up * 0.06 + dir * l * 0.6, 0.014), (c - up * 0.06 + dir * l * 1.5, 0.002)], v.cross(up) * v.cross(up).dot(u).signum(), 0.030, mat::BRASS);
            }
        }
    }
    // due colonne scanalate, una spezzata a metà
    let n = [80, 80, 48, 16, 10, 6][less];
    for (x, high) in [(-1.35f32, 3.0f32), (1.35, 1.9)] {
        let c = vec3(x, 0.0, -1.55);
        let plinth = [vec2(0.0, 0.56), vec2(0.53, 0.56), vec2(0.55, 0.60), vec2(0.55, 0.68), vec2(0.51, 0.72), vec2(0.49, 0.76), vec2(0.51, 0.80), vec2(0.50, 0.86), vec2(0.44, 0.90)];
        s.turn(c, &plinth, (0.0, TAU), [32, 32, 20, 12, 8, 6][less], true, 0.0, mat::CONCRETE);
        let top = |p: Vec3| high + 0.3 * lump(vec2(p.x - x, p.z + 1.55) * 4.0, 8) + 0.05 * (lump(vec2(p.x, p.z) * 14.0, 312) - 0.5);
        let from = w.b.idx.len();
        let m = |p: Vec3| (STONE, [0.45 * lump(vec2(p.x + p.z, p.y) * 2.5, 313), (0.34 * (lump(vec2(p.x - p.z, p.y) * 1.8, 314) - 0.45)).clamp(0.0, 0.18)]);
        grid(&mut w, uvec2(n, 14), |q| {
            let (a, y) = (-q.x * TAU, 0.86 + (high - 0.46) * q.y);
            let flute = if less < FAR { 0.030 * (a * 10.0).cos().abs().powf(0.6) } else { 0.02 };
            // i rocchi: ogni ottanta centimetri un giunto
            let joint = 0.012 * (1.0 - (((y - 0.86) / 0.8).fract() - 0.5).abs() * 2.0).powi(14);
            c + way(a) * (0.445 - 0.03 + flute - joint - 0.012 * (y - 0.86)) + Vec3::Y * y
        }, false, 0.6, m);
        clip(&mut w, from, |p| p.y - top(p));
        grid(&mut w, uvec2(24, 6), |q| {
            let p = c + way(-q.x * TAU) * 0.435 * (1.0 - q.y);
            p.with_y(top(p) - 0.01)
        }, false, 0.4, |_| ([mat::CONCRETE, mat::STONE_B, mat::LEAF], [0.35, 0.0]));
    }
    // il capitello di quella intera e l'arco a conci, che parte e non arriva
    w.block(Transform::from_xyz(-1.35, 2.98, -1.55), vec3(0.50, 0.07, 0.50), STONE, [0.3, 0.0], 901);
    w.block(Transform::from_xyz(-1.35, 2.86, -1.55), vec3(0.45, 0.06, 0.45), STONE, [0.1, 0.0], 902);
    let count = 6;
    for k in 0..count {
        let a = PI - 0.16 - (k as f32 + 0.5) * 1.36 / count as f32;
        let u = vec3(a.cos(), a.sin(), 0.0);
        let last = k + 1 == count;
        let t = Transform::from_translation(vec3(0.0, 2.75, -1.55) + u * (1.35 - 0.02 * last as i32 as f32)).with_rotation(Quat::from_rotation_z(a - PI * 0.5 + if last { 0.06 } else { 0.0 }));
        w.block(t, vec3(1.35 * 1.36 / count as f32 * 0.5 - 0.004, 0.27, 0.29 - 0.01 * (k % 2) as f32), STONE, [0.5 * d.f(), 0.10 * d.f()], 910 + k as u32);
    }
    // l'aureola d'ottone appesa: due cerchi, una treccia, i raggi; la catena sale all'arco
    let c = vec3(-0.85, 3.05, -1.42);
    let round = [44, 44, 30, 18, 12, 8][less];
    s.wire(&hoop(c, Vec3::X, Vec3::Y, 0.57, round), 0.034, 10, mat::BRASS);
    s.wire(&hoop(c, Vec3::X, Vec3::Y, 0.47, round), 0.024, 8, mat::BRASS);
    for k in 0..24 {
        let u = Vec2::from_angle(k as f32 * TAU / 24.0).extend(0.0);
        let long = if k % 2 == 0 { 0.13 } else { 0.07 };
        s.blade(&[(c + u * 0.46, 0.008), (c + u * 0.57, 0.022), (c + u * (0.60 + long), 0.002)], Vec3::Z, 0.026, mat::BRASS);
    }
    both(w, s)
}

// -------------------------------------------------------------------- condotta

pub fn culvert(seed: u32, less: usize) -> Mesh {
    let half = [3.2f32, 2.4, 1.5][seed as usize % 3];
    let mut w = Work::at(less);
    let mut s = Smith::default();
    // l'angolo parte dall'alto, come in `outpost::culvert`
    let on = |x: f32, a: f32, r: f32| vec3(x, 1.38 + a.cos() * r, a.sin() * r);
    let angle = |p: Vec3| p.z.atan2(p.y - 1.38);
    let torn = |p: Vec3| {
        let a = angle(p);
        half - 0.55 + 0.75 * lump(vec2(a * 1.6, seed as f32), 9) - 0.18 * (a * 3.0).sin() + 0.09 * (lump(vec2(a * 7.0, p.x * 3.0 + seed as f32), 321) - 0.5)
    };
    let past = |p: Vec3| p.x - torn(p);
    let around = [88, 88, 48, 28, 16, 10][less];
    let along = ([half * 9.0, half * 9.0, half * 5.0, half * 2.5, half, 2.0][less] as u32).max(2);
    let m = |p: Vec3| {
        let a = angle(p);
        // colature dalla cima, muschio in basso
        let damp = lump(vec2(p.x * 2.6, a * 0.9), 322);
        (STONE, [(damp * 0.9 - 0.2).clamp(0.0, 0.6), ((lump(vec2(p.x, p.z) * 1.7 + p.y, 323) - 0.35) * 0.8 - 0.12 * p.y).clamp(0.0, 0.19)])
    };
    // il segno delle casseforme, e i fori dei distanziali
    let form = |x: f32, a: f32| {
        let ring = 0.010 * (1.0 - ((x / 0.62).rem_euclid(1.0) - 0.5).abs() * 2.0).powi(20);
        ring - 0.008 * (lump(vec2(x * 3.0, a * 5.0), 324) - 0.5)
    };
    let from = w.b.idx.len();
    grid(&mut w, uvec2(along, around), |q| {
        let (x, a) = (-half + 0.45 + (half * 2.0 - 0.25) * q.x, -PI + q.y * TAU);
        on(x, a, 1.72 - form(x, a))
    }, true, 0.27, m);
    let rim = clip(&mut w, from, past);
    // la frattura: ghiaia nella pasta, non cemento liscio
    lip(&mut w, &rim, |p| { let a = angle(p); on(p.x - 0.05 * lump(vec2(a * 9.0, 4.0), 325), a, 1.45) }, |p| slope(past, p), [mat::STONE_B, mat::CONCRETE, 0], [0.45, 0.0]);
    let from = w.b.idx.len();
    grid(&mut w, uvec2(along, around), |q| {
        let (x, a) = (-half + (half * 2.0 + 0.2) * q.x, -PI + q.y * TAU);
        on(x, a, 1.45 + form(x, a))
    }, false, 0.27, |p| (STONE, [(0.62 - 0.45 * p.y + 0.4 * (lump(vec2(p.x * 2.0, p.y * 3.0), 326) - 0.5)).clamp(0.0, 0.6), 0.0]));
    clip(&mut w, from, |p| past(p) + 0.05 * lump(vec2(angle(p) * 9.0, 4.0), 325));
    // il bicchiere: il collo largo dove entra il tubo dopo
    let round = [48, 48, 32, 20, 12, 8][less];
    s.within(Transform::from_xyz(0.0, 1.38, 0.0).with_rotation(Quat::from_rotation_z(-PI * 0.5)), |s| {
        let shape = [vec2(1.45, -half), vec2(1.82, -half), vec2(1.84, -half + 0.02), vec2(1.84, -half + 0.40), vec2(1.80, -half + 0.45), vec2(1.70, -half + 0.52)];
        // `turn` vuole il vuoto a destra: qui il profilo sale lungo l'asse
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), round, true, 0.0, mat::CONCRETE);
    });
    // i ferri che spuntano, ognuno piegato a modo suo, e le staffe
    for k in -7i32..=7 {
        let luck = |s: i32| hash3(IVec3::new(k, s, seed as i32), 3);
        if luck(5) >= 0.7 || k == -7 {
            continue;
        }
        let a = k as f32 / 14.0 * TAU;
        let start = torn(on(half, a, 1.585));
        let tip = (start + 0.25 + 0.35 * luck(6)).min(half + 0.2);
        let sag = 0.10 * (luck(7) - 0.5);
        s.wire(&[on(start - 0.25, a, 1.585), on(start, a, 1.585), on(start.lerp(tip, 0.6), a + sag * 0.4, 1.585 + sag * 0.5), on(tip, a + sag, 1.585 + sag)], 0.020, 7, mat::IRON);
    }
    // fango e foglie sul fondo
    let deep = |p: Vec2| 0.14 + 0.10 * lump(p * 1.5, 11) + 0.02 * lump(p * 7.0, 327);
    let from = w.b.idx.len();
    grid(&mut w, uvec2(along, [16, 16, 8, 4, 2, 2][less]), |q| {
        let p = vec2(-half + 0.02 + 2.0 * half * q.x, (q.y * 2.0 - 1.0) * 0.72);
        vec3(p.x, deep(p), p.y)
    }, true, 0.1, |p| ([mat::ROCK, mat::GRIME, 0], [0.62 * lump(vec2(p.x, p.z) * 2.2, 328), 0.0]));
    clip(&mut w, from, |p| past(p) + 0.12);
    let mut d = Dice(3301 + seed, 0);
    for _ in 0..[60, 60, 20, 0, 0, 0][less] {
        let p = vec2((d.s()) * (half - 0.8), d.s() * 0.6);
        w.leaf(vec3(p.x, deep(p) + 0.015, p.y), way(d.f() * TAU), Vec3::Y, 0.11, 0.04, Vec3::Y, [mat::LEAF_C, 0, 0], 0.0, 0.5);
    }
    both(w, s)
}

// ----------------------------------------------------------------- torre faro

pub fn mast(less: usize) -> Mesh {
    const F: f32 = 1.64;
    let mut s = Smith::default();
    let half = |y: f32| 1.25 - 0.085 * y;
    let near = less < FAR;
    let at = |x: f32, z: f32, y: f32| vec3(x * half(y), y, z * half(y));
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            // gamba ad angolare, piastra coi tirafondi, plinto
            for (off, h) in [(vec3(0.0, 0.0, -z * 0.045), vec2(0.010, 0.055)), (vec3(-x * 0.045, 0.0, 0.0), vec2(0.055, 0.010))] {
                s.bx_from(at(x, z, 0.24) + off, at(x, z, 8.2) + off, h, mat::IRON);
            }
            let c = vec3(x * 1.25, 0.12, z * 1.25);
            s.bx(c, vec3(0.32, 0.22, 0.32), 0.03, mat::CONCRETE);
            s.bx(c + Vec3::Y * 0.235, vec3(0.17, 0.015, 0.17), 0.004, mat::STEEL);
            if near {
                for (i, j) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let b = c + vec3(i * 0.13, 0.24, j * 0.13);
                    s.rod(b, b + Vec3::Y * 0.05, 0.020, 6, mat::CAST);
                }
            }
        }
    }
    // su ogni faccia: correnti, la croce di tiranti col suo piattino, i fazzoletti
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * PI * 0.5);
        let on = |u: f32, y: f32| q * vec3(u * half(y), y, half(y));
        for n in 0..5 {
            let (lo, hi) = (n as f32 * F, (n + 1) as f32 * F);
            // `outpost::mast` disegna due facce allo specchio
            let e = if (n % 2 == 0) == (k == 0 || k == 3) { 1.0 } else { -1.0 };
            s.bx_from(on(-1.0, hi), on(1.0, hi), vec2(0.035, 0.012), mat::IRON);
            s.rod(on(-e, lo + 0.06), on(e, hi - 0.06), 0.026, [8, 8, 6, 4, 4, 4][less], mat::STEEL);
            if near {
                for u in [-0.93f32, 0.93] {
                    let c = on(u, hi - 0.02);
                    s.within(Transform::from_translation(c).with_rotation(q), |s| s.bx(Vec3::Z * 0.012, vec3(0.10, 0.10, 0.007), 0.003, mat::STEEL));
                    let out = q * Vec3::Z;
                    for v in [-0.05f32, 0.05] {
                        let b = c + Vec3::Y * v + out * 0.018;
                        s.rod(b, b + out * 0.018, 0.016, 6, mat::CAST);
                    }
                }
            }
        }
        // il parapetto del terrazzino, a segmenti gialli e neri
        let rail = |u: f32, y: f32| q * vec3(u, y, 1.08);
        for j in 0..9 {
            let (a, b) = (-1.08 + 0.24 * j as f32, -1.08 + 0.24 * (j + 1) as f32);
            s.rod(rail(a, 8.86), rail(b, 8.86), 0.034, [10, 10, 8, 6, 4, 4][less], if j % 2 == 0 { mat::STRIPE } else { mat::CAST });
        }
        s.rod(rail(-1.08, 8.56), rail(1.08, 8.56), 0.016, 6, mat::IRON);
        s.bx_from(rail(-1.10, 8.32), rail(1.10, 8.32), vec2(0.008, 0.055), mat::STRIPE);
        s.rod(rail(1.08, 8.22), rail(1.08, 8.88), 0.030, 8, mat::IRON);
        s.bx_from(q * vec3(-1.14, 8.2, 1.12), q * vec3(1.14, 8.2, 1.12), vec2(0.020, 0.070), mat::STEEL);
    }
    // il piano a grigliato
    let bars = [23, 23, 15, 0, 0, 0][less];
    for k in 0..bars {
        let x = (k as f32 / (bars - 1) as f32 * 2.0 - 1.0) * 1.08;
        s.bx(vec3(x, 8.235, 0.0), vec3(0.007, 0.030, 1.10), 0.002, mat::STEEL);
    }
    for k in 0..if bars > 0 { 7 } else { 0 } {
        s.bx(vec3(0.0, 8.225, -1.0 + k as f32 / 3.0), vec3(1.10, 0.018, 0.012), 0.002, mat::STEEL);
    }
    if bars == 0 {
        s.bx(vec3(0.0, 8.2, 0.0), vec3(1.12, 0.05, 1.12), 0.01, mat::STEEL);
    }
    // il fanale: basamento, lente a coste, gabbia, cappello col bordo
    let n = [32, 32, 22, 14, 8, 6][less];
    s.turn(Vec3::ZERO, &[vec2(0.0, 8.22), vec2(0.36, 8.22), vec2(0.36, 8.27), vec2(0.28, 8.31), vec2(0.28, 8.46), vec2(0.37, 8.52), vec2(0.40, 8.56), vec2(0.38, 8.60), vec2(0.0, 8.60)], (0.0, TAU), n, true, 0.0, mat::IRON);
    let mut lens = vec![vec2(0.30, 8.60)];
    for k in 0..9 {
        let t = (k as f32 + 0.5) / 9.0;
        let r = 0.29 + 0.09 * (t * PI).sin();
        lens.extend([vec2(r, 8.60 + 0.70 * (t - 0.05)), vec2(r + 0.018, 8.60 + 0.70 * t), vec2(r, 8.60 + 0.70 * (t + 0.05))]);
    }
    lens.push(vec2(0.28, 9.30));
    s.turn(Vec3::ZERO, &lens, (0.0, TAU), n, true, 0.0, mat::VISOR);
    s.turn(Vec3::ZERO, &[vec2(0.30, 9.30), vec2(0.50, 9.32), vec2(0.54, 9.36), vec2(0.54, 9.39), vec2(0.44, 9.44), vec2(0.20, 9.53), vec2(0.10, 9.56), vec2(0.08, 9.62), vec2(0.0, 9.65)], (0.0, TAU), n, true, 0.0, mat::IRON);
    if near {
        for k in 0..8 {
            let u = way((k as f32 + 0.5) * TAU / 8.0);
            s.wire(&[(0.38, 8.57), (0.43, 8.75), (0.445, 8.95), (0.43, 9.15), (0.42, 9.33)].map(|(r, y)| u * r + Vec3::Y * y), 0.013, 6, mat::CAST);
        }
        for y in [8.75, 9.15] {
            s.wire(&hoop(Vec3::Y * y, Vec3::X, Vec3::Z, 0.43, 32), 0.011, 6, mat::CAST);
        }
        // il cavo che scende lungo una gamba
        let cable: Vec<Vec3> = (0..=16).map(|i| i as f32 / 16.0).map(|t| at(0.93, 0.93, 0.3 + 7.8 * t) + vec3(0.02 * (t * 40.0).sin(), 0.0, 0.0)).collect();
        s.wire(&cable, 0.020, 6, mat::CAST);
    }
    s.done()
}

// ----------------------------------------------------------------- albero secco

pub fn snag(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    // le stesse sorti di `outpost::snag`
    let h = |k: i32, s: u32| hash3(IVec3::new(k, 51, 2), seed * 9 + s);
    let tall = 3.6 + 1.3 * h(0, 1);
    let top = vec3(0.7 * (h(0, 2) - 0.5), tall, 0.7 * (h(0, 3) - 0.5));
    let mid = vec3(0.9 * (h(0, 4) - 0.5), tall * 0.5, 0.9 * (h(0, 5) - 0.5));
    let on = |t: f32| (-Vec3::Y * 0.1 * (1.0 - t)).lerp(mid, t).lerp(mid.lerp(top, t), t);
    let round = [30, 30, 18, 10, 7, 5][less];
    let steps = [22, 22, 14, 8, 5, 4][less];
    let curve = |a: Vec3, b: Vec3, c: Vec3, r0: f32, r1: f32, n: usize| -> Vec<(Vec3, f32)> {
        (0..=n).map(|i| i as f32 / n as f32).map(|t| (a.lerp(b, t).lerp(b.lerp(c, t), t), r0 + (r1 - r0) * t)).collect()
    };
    let trunk: Vec<(Vec3, f32)> = (0..=steps).map(|i| i as f32 / steps as f32 * 0.93).map(|t| (on(t), 0.45 - 0.29 * t + 0.16 * (1.0 - t * 7.0).max(0.0).powi(2))).collect();
    w.limb(&trunk, round, mat::WOOD, 0.42, 0.48);
    // la cima è schiantata: un ciuffo di schegge
    let (tip, r) = *trunk.last().unwrap();
    let up = (on(0.93) - on(0.88)).normalize();
    for k in 0..[11, 11, 6, 3, 2, 1][less] {
        let u = way(k as f32 * 2.4 + seed as f32);
        let long = 0.16 + 0.42 * h(k as i32, 21);
        w.limb(&[(tip + u * r * 0.62 - up * 0.12, 0.052), (tip + u * r * 0.70 + up * long * 0.5, 0.036), (tip + u * r * 0.80 + up * long, 0.004)], 5, mat::WOOD, 0.0, 0.5);
    }
    for k in 0..6 {
        let b = k as f32 * TAU / 6.0 + h(k, 6);
        let u = way(b);
        let twist = way(b + 0.9) * 0.10;
        w.limb(&curve(u * 0.14 + Vec3::Y * 0.62, u * 0.58 + Vec3::Y * 0.22 + twist, u * 1.10 - Vec3::Y * 0.10, 0.19, 0.05, 7), [12, 12, 8, 6, 4, 4][less], mat::WOOD, 0.35, 0.48);
    }
    for k in 0..5 {
        let o = on(0.42 + 0.12 * k as f32);
        let u = way(k as f32 * 2.4 + h(k, 7));
        let long = 1.5 - 0.18 * k as f32;
        let end = o + u * long + Vec3::Y * (0.5 + 0.7 * h(k, 8));
        let knee = o + u * long * 0.55 + Vec3::Y * 0.12;
        let n = [10, 10, 8, 5, 4, 3][less];
        w.limb(&curve(o, knee, end, 0.155, 0.022, n), n, mat::WOOD, 0.30, 0.48);
        // il nodo da cui parte
        w.limb(&[(o + u * 0.02, 0.24), (o + u * 0.20 + Vec3::Y * 0.02, 0.185), (o + u * 0.34 + Vec3::Y * 0.03, 0.125)], n, mat::WOOD, 0.35, 0.46);
        let knee = o.lerp(knee, 0.5).lerp(knee.lerp(end, 0.5), 0.5);
        let twig = knee + (u.cross(Vec3::Y) * 0.6 + Vec3::Y * 0.7) * 0.8;
        w.limb(&curve(knee, knee.lerp(twig, 0.5) + u * 0.1, twig, 0.070, 0.010, 6), n.min(8), mat::WOOD, 0.20, 0.48);
        if less < 2 {
            // rametti secchi, tutti dalla stessa parte del vento
            for j in 0..4 {
                let t = 0.35 + 0.17 * j as f32;
                let p = knee.lerp(end, t) - Vec3::Y * 0.02;
                let v = (u.cross(Vec3::Y) * if j % 2 == 0 { -1.0 } else { 1.0 } + u * 0.7 + Vec3::Y * (0.2 + 0.5 * h(k * 5 + j, 22))).normalize();
                let l = 0.24 * (1.1 - t);
                w.limb(&[(p, 0.020), (p + v * l * 0.5, 0.013), (p + v * l + Vec3::Y * 0.04, 0.003)], 5, mat::WOOD, 0.0, 0.5);
            }
        }
    }
    // la cavità a metà: un labbro di corteccia attorno al buio
    if less < FAR {
        let c = on(0.33);
        let out = vec3(0.32, 0.0, 0.1).normalize();
        let side = Vec3::Y.cross(out);
        let wide = 0.45 - 0.29 * 0.33;
        let ring: Vec<(Vec3, f32)> = hoop(c + out * (wide + 0.005), side * 0.13, Vec3::Y * 0.27, 1.0, 18).into_iter().map(|p| (p - out * 0.55 * (p - c).dot(side).powi(2) / wide, 0.045)).collect();
        w.limb(&ring, 8, mat::WOOD, 0.25, 0.46);
        let from = ring.iter().map(|p| p.0).collect::<Vec<_>>();
        let heart = c + out * (wide + 0.022);
        for k in 0..18 {
            w.quad([heart, from[k], from[k + 1], heart], out, [mat::COAL, 0, 0], [0.0; 2], [0.2; 4], 0.1);
        }
    }
    w.done()
}
