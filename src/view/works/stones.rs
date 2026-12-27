//! Il cerchio di pietre: massi veri, mangiati dalla pioggia, coi segni incisi. Stesse misure di `places.rs`.
use super::super::real::Work;
use super::super::smith::Smith;
use super::{both, boulder, skin, way};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Quanto la roccia rientra o sporge: masse larghe, spacchi netti, grana.
fn weather(p: Vec3, seed: u32) -> f32 {
    let l = |x: f32, y: f32, s: u32| lump(vec2(x, y), s) - 0.5;
    let wide = l((p.x + p.z) * 0.9, p.y * 0.9, 111 + seed);
    let mid = l((p.x - p.z) * 2.6, p.y * 2.6, 112) + l((p.x + p.z) * 2.2, p.y * 3.1, 118);
    let fine = l((p.x + p.z) * 9.0, p.y * 7.0, 119) + l((p.x - p.z) * 8.0, p.y * 11.0, 120);
    // spacchi: dove due masse si incontrano resta un taglio stretto
    let crack = l((p.x + p.z * 0.6) * 1.3, p.y * 0.7, 121 + seed).abs();
    -0.30 * wide - 0.08 * mid - 0.035 * fine - 0.07 * (1.0 - crack / 0.035).max(0.0)
}
/// Roccia, licheni sulle facce che prendono acqua, muschio a chiazze.
fn hide(p: Vec3, n: Vec3, seed: u32) -> ([u8; 3], [f32; 2]) {
    let a = lump(vec2(p.x + p.z, p.y) * 0.9, 114 + seed) * 0.6 + lump(vec2(p.x - p.z, p.y) * 3.4, 115) * 0.4;
    let wet = 0.24 * n.y.max(0.0) - 0.10 * (p.y / 4.0).clamp(0.0, 1.0) + 0.16 * (1.0 - p.y / 0.7).clamp(0.0, 1.0) + if seed == 3 { 0.08 } else { 0.0 };
    let moss = ((a - 0.62 + wet) * 4.0).clamp(0.0, 0.70);
    // il licheno, chiaro, sta dove non c'è muschio
    let dry = ((lump(vec2(p.x - p.z, p.y) * 2.3, 131 + seed) - 0.62) * 5.0).clamp(0.0, 0.5) * (1.0 - moss);
    ([mat::ROCK, mat::LEAF, mat::CONCRETE], [moss, dry])
}

pub fn trilith(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let step = 0.075;
    let mut post = |x: f32, tall: f32, lean: f32, sharp: bool| {
        let t = Transform::from_xyz(x + lean * tall * 0.5, tall * 0.5 - 0.4, 0.0).with_rotation(Quat::from_rotation_z(-lean.atan()));
        let h = vec3(0.78, tall * 0.5 + 0.4, 0.56);
        // si assottiglia salendo; quello spezzato ha la testa a sbieco
        let form = |p: Vec3| {
            let broken = if sharp { (0.35 * (p.x - x) + 0.25 * p.z - 0.10) * ((p.y - tall * 0.65) / (tall * 0.35)).clamp(0.0, 1.0) } else { 0.0 };
            weather(p, seed) - 0.10 * (p.y / 5.0).clamp(0.0, 1.0) + broken
        };
        boulder(&mut w, t, h, 0.20, step, form, |p, n| hide(p, n, seed));
        // segni incisi sulla faccia che guarda il centro, uno sopra l'altro
        for k in 0..((tall - 1.5) / 0.52) as i32 {
            let c = vec2(0.06 * (k as f32 * 2.1).sin(), 1.05 + 0.52 * k as f32 - t.translation.y);
            for line in rune((k * 7 + seed as i32 * 5 + (x > 0.0) as i32 * 2).rem_euclid(6)) {
                let on: Vec<Vec3> = line.windows(2).flat_map(|v| (0..4).map(|i| v[0].lerp(v[1], i as f32 / 4.0)).collect::<Vec<_>>()).chain(line.last().copied()).map(|p| skin(&t, h, 0.20, &form, (c + p).extend(h.z)) + Vec3::Z * -0.002).collect();
                s.wire(&on, 0.017, 5, mat::DARK);
            }
        }
    };
    match seed {
        1 => {
            post(-1.4, 4.9, 0.0, false);
            post(1.4, 2.0, 0.05, true);
        }
        2 => post(0.0, 5.8, 0.06, false),
        _ => {
            post(-1.4, 4.4, 0.02, false);
            post(1.4, 4.4, -0.02, false);
        }
    }
    let lay = |w: &mut Work, c: Vec3, h: Vec3, q: Quat| boulder(w, Transform::from_translation(c).with_rotation(q), h, 0.20, step, |p| 0.8 * weather(p, seed + 4), |p, n| hide(p, n, seed));
    match seed {
        1 => lay(&mut w, vec3(0.7, 0.35, 1.1), vec3(1.7, 0.42, 0.5), Quat::from_rotation_y(0.06) * Quat::from_rotation_z(0.03)),
        2 => {}
        // l'architrave poggia su due incastri, appena fuori squadra
        _ => lay(&mut w, vec3(0.0, 4.92, 0.0), vec3(2.4, 0.54, 0.66), Quat::from_rotation_y(0.02) * Quat::from_rotation_z(0.012)),
    }
    // schegge cadute ai piedi
    for k in 0..7 {
        let a = k as f32 * 2.4 + seed as f32;
        let r = 0.10 + 0.05 * (k % 3) as f32;
        let c = vec3(1.6 * a.cos(), 0.03, 0.9 * a.sin());
        boulder(&mut w, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(a * 3.0)), vec3(r * 1.3, r * 0.7, r), r * 0.4, 0.06, |p| 0.05 * (lump(p.xz() * 9.0, 6) - 0.5), |p, n| hide(p, n, seed));
    }
    both(w, s)
}
/// I tratti di un segno, dentro mezzo metro.
fn rune(k: i32) -> Vec<Vec<Vec2>> {
    let arc = |c: Vec2, r: f32, a: f32, b: f32| -> Vec<Vec2> { (0..=12).map(|i| c + Vec2::from_angle(a + (b - a) * i as f32 / 12.0) * r).collect() };
    let v = |p: &[(f32, f32)]| p.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    match k {
        0 => vec![arc(Vec2::ZERO, 0.17, 0.0, TAU), arc(Vec2::ZERO, 0.05, 0.0, TAU)],
        1 => vec![v(&[(-0.18, -0.16), (0.0, 0.17), (0.18, -0.16)]), v(&[(-0.10, -0.16), (0.10, -0.16)])],
        2 => vec![v(&[(0.0, -0.19), (0.0, 0.19)]), arc(vec2(0.0, 0.10), 0.13, PI, TAU)],
        3 => vec![arc(vec2(0.0, -0.06), 0.18, 0.0, PI), v(&[(-0.18, -0.06), (0.18, -0.06)]), v(&[(0.0, -0.06), (0.0, 0.05)])],
        4 => vec![v(&[(-0.18, 0.13), (0.18, 0.13)]), v(&[(-0.12, 0.0), (0.12, 0.0)]), v(&[(-0.05, -0.13), (0.05, -0.13)])],
        _ => vec![v(&[(-0.16, 0.15), (0.16, -0.15)]), v(&[(0.16, 0.15), (-0.16, -0.15)]), arc(vec2(0.0, 0.13), 0.04, 0.0, TAU)],
    }
}

/// La lastra al centro: un anello di segni ancora accesi.
pub fn altar(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    for (x, z) in [(-1.2f32, 0.3f32), (1.25, 0.35), (0.0, -0.8)] {
        boulder(&mut w, Transform::from_xyz(x, 0.25, z).with_rotation(Quat::from_rotation_y(x)), vec3(0.42, 0.75, 0.38), 0.16, 0.07, |p| 0.5 * weather(p, 9), |p, n| hide(p, n, 3));
    }
    // la mensa: un disco schiacciato, la faccia di sopra spianata, l'orlo mangiato
    let (n, m) = ([72, 72, 40, 24, 16, 12][less], [14, 14, 8, 6, 4, 3][less]);
    let edge = |a: f32| {
        // lo stesso orlo mangiato dei cubetti sotto
        let c = vec2(a.cos() * 2.3, a.sin() * 1.65);
        let u = c.normalize();
        c - u * (0.24 * (lump(vec2(c.x + c.y, 1.15) * 1.6, 116) - 0.5) + 0.10 * lump(u * 6.0 + 9.0, 117) + 0.05)
    };
    let high = |p: Vec2, t: f32| 1.40 - 0.05 * (lump(p * 1.6, 41) - 0.5) - 0.02 * (lump(p * 7.0, 42) - 0.5) - 0.07 * t.powi(9);
    // dal centro in fuori, giù per il bordo, e sotto fino al centro
    let shape = |a: f32, t: f32| {
        let e = edge(a);
        if t < 1.0 {
            let p = e * t;
            return vec3(p.x, high(p, t), p.y);
        }
        let u = (t - 1.0).min(1.0);
        let chip = 0.05 * (lump(vec2(a.cos() * 5.0 + 3.0 * u, a.sin() * 5.0), 43) - 0.5);
        let p = e * (1.0 + 0.045 * (u * PI).sin() - 0.10 * u * u + chip) * (1.0 - (t - 2.0).max(0.0));
        vec3(p.x, 1.33 - 0.44 * u - 0.02 * (t - 2.0).max(0.0), p.y)
    };
    let rows: Vec<f32> = (1..=m).map(|j| j as f32 / m as f32).map(|t| t * 0.999).chain((1..=6).map(|j| 1.0 + j as f32 / 6.0)).chain([2.5, 2.98]).collect();
    let first = w.b.pos.len() as u32;
    for t in &rows {
        for i in 0..=n {
            let a = i as f32 / n as f32 * TAU;
            let (e, f) = (TAU / n as f32 * 0.4, 0.06);
            let p = shape(a, *t);
            let nor = (shape(a + e, *t) - shape(a - e, *t)).cross(shape(a, t + f) - shape(a, (t - f).max(0.01))).normalize_or(Vec3::Y);
            let (mm, k) = hide(p, nor, 1);
            w.put(p, nor, mm, k, 0.48, 0.4);
        }
    }
    let ring = n as u32 + 1;
    for j in 0..rows.len() as u32 - 1 {
        for i in 0..n as u32 {
            let k = first + i + j * ring;
            w.b.idx.extend([k, k + 1, k + ring + 1, k, k + ring + 1, k + ring]);
        }
    }
    let hub = w.put(vec3(0.0, high(Vec2::ZERO, 0.0), 0.0), Vec3::Y, [mat::ROCK, mat::LEAF, mat::CONCRETE], [0.0; 2], 0.48, 0.4);
    (0..n as u32).for_each(|i| w.b.idx.extend([hub, first + i + 1, first + i]));
    // l'anello e i nove segni, a filo nella pietra
    let oval = |a: f32, r: f32| {
        let p = vec2(a.cos() * r, a.sin() * r / 1.35);
        vec3(p.x, high(p, r / 2.0) + 0.004, p.y)
    };
    for r in [1.20f32, 1.30] {
        s.wire(&(0..=60).map(|k| oval(k as f32 / 60.0 * TAU, r)).collect::<Vec<_>>(), 0.014, 5, mat::HALO);
    }
    for k in 0..9 {
        let a = (k as f32 + 0.5) * TAU / 9.0;
        s.wire(&[oval(a, 0.74), oval(a, 1.16)], 0.016, 5, mat::HALO);
        let c = oval(a, 0.95);
        match k % 3 {
            0 => s.wire(&(0..=12).map(|j| c + way(j as f32 / 12.0 * TAU) * 0.085 + Vec3::Y * 0.002).collect::<Vec<_>>(), 0.012, 5, mat::HALO),
            1 => s.wire(&[oval(a - 0.10, 0.88), oval(a + 0.10, 1.00)], 0.012, 5, mat::HALO),
            _ => s.wire(&[oval(a - 0.10, 1.05), oval(a, 0.90), oval(a + 0.10, 1.05)], 0.012, 5, mat::HALO),
        }
    }
    both(w, s)
}
