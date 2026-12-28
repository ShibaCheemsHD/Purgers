//! Le tracce di chi c'era (`sim/traces.rs`) fatte pezzo per pezzo: carri, barricate, tende, tombe, roba lasciata indietro.
use super::super::real::{Dice, Work};
use super::super::mesh::id;
use super::super::smith::Smith;
use super::{both, plank, way};
use crate::sim::soil::lump;
use crate::sim::traces;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Tela e iuta sono chiare ma unte: un terzo di cuoio.
fn greasy(mut w: Work) -> Work {
    for (c, u) in w.b.col.iter_mut().zip(&mut w.b.uv).filter(|(c, _)| c[0] == id(mat::PLASTER_C)) {
        (c[1], u[0]) = (id(mat::HIDE), 0.36);
    }
    w
}
/// Un sacco: cuscino gonfio, stretto alla bocca, con le pieghe.
fn sack(w: &mut Work, at: Vec3, e: Vec3, yaw: f32, m: u8, seed: u32) {
    let n = [14, 10, 7, 5, 4, 3][w.less];
    let q = Quat::from_rotation_y(yaw);
    let on = |i: u32, j: u32| {
        let (a, b) = (i as f32 / n as f32 * TAU, (j as f32 / n as f32 - 0.5) * PI);
        // una scatola tonda: più piatta sotto
        let s = |v: f32| v.signum() * v.abs().powf(0.62);
        let p = vec3(s(a.cos()) * b.cos().max(0.0).powf(0.6), s(b.sin()), s(a.sin()) * b.cos().max(0.0).powf(0.6));
        let fold = 1.0 + 0.09 * (lump(vec2(a * 2.2 + p.y, p.y * 2.5 + a), seed) - 0.5) + 0.03 * (a * 9.0 + p.y * 3.0).sin() * p.y.abs();
        let sag = if p.y < 0.0 { 1.05 } else { 1.0 };
        (at + q * (p * e * fold * vec3(sag, 1.0, sag)), q * (p / e).normalize_or(Vec3::Y))
    };
    let from = w.b.pos.len() as u32;
    for j in 0..=n {
        for i in 0..=n {
            let (p, d) = on(i, j);
            w.put(p, d, [m, 0, 0], [0.0; 2], 0.46 - 0.10 * (0.5 - j as f32 / n as f32).max(0.0), 0.2);
        }
    }
    for j in 0..n {
        for i in 0..n {
            let k = from + i + j * (n + 1);
            w.b.idx.extend([k, k + n + 1, k + 1, k + 1, k + n + 1, k + n + 2]);
        }
    }
}
/// Una cassa di assi con le reggette.
fn chest(w: &mut Work, s: &mut Smith, at: Vec3, e: Vec3, yaw: f32) {
    let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
    w.slab(t, e * 0.95, [mat::WOOD, 0, 0], [0.0; 2]);
    if w.less > 2 {
        return;
    }
    let side = t.rotation * Vec3::Z;
    for f in [-1.0f32, 1.0] {
        for k in 0..3 {
            let y = (k as f32 - 1.0) * e.y * 0.66;
            plank(w, t * vec3(-e.x, y, f * e.z), t * vec3(e.x, y, f * e.z), side, e.y * 0.31, 0.012);
            plank(w, t * vec3(f * e.x, y, -e.z), t * vec3(f * e.x, y, e.z), t.rotation * Vec3::X, e.y * 0.31, 0.012);
            plank(w, t * vec3(-e.x, e.y, y / e.y * e.z), t * vec3(e.x, e.y, y / e.y * e.z), Vec3::Y, e.z * 0.31, 0.012);
        }
    }
    s.within(t, |s| [-0.6f32, 0.6].iter().for_each(|x| s.bx(vec3(x * e.x, 0.0, 0.0), vec3(0.02, e.y + 0.018, e.z + 0.018), 0.004, mat::IRON)));
}

pub fn cart(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(91 + seed, 0);
    let (q, off) = traces::lean(seed);
    let t = Transform::from_translation(off).with_rotation(q);
    let dir = |v: Vec3| q * v;
    let mut bar = |w: &mut Work, a: Vec3, b: Vec3, up: Vec3, wide: f32, thick: f32| plank(w, t * a, t * b, q * up, wide, thick);
    for k in 0..7 {
        // un'asse del pianale è saltata
        if k == 2 && less < 3 {
            bar(&mut w, vec3(-0.27, 0.95, -1.5), vec3(-0.29, 0.93, -0.3), Vec3::Y, 0.125, 0.022);
            continue;
        }
        let x = (k as f32 - 3.0) * 0.27;
        bar(&mut w, vec3(x, 0.95, -1.5), vec3(x, 0.95, 1.5 - 0.06 * d.f()), Vec3::Y, 0.130, 0.022);
    }
    for z in [-1.2, -0.1, 1.1] {
        bar(&mut w, vec3(-0.95, 0.88, z), vec3(0.95, 0.88, z), Vec3::Y, 0.05, 0.045);
    }
    for e in [-1.0f32, 1.0] {
        for (j, y) in [1.08f32, 1.31, 1.54].into_iter().enumerate() {
            let short = if e < 0.0 && j == 2 { 1.6 } else { 0.05 * d.f() };
            bar(&mut w, vec3(e * 0.93, y, -1.5), vec3(e * 0.93, y - 0.12 * short, 1.5 - short), Vec3::X, 0.10, 0.018);
        }
        for z in [-1.35, -0.45, 0.45, 1.35] {
            bar(&mut w, vec3(e * 0.965, 0.85, z), vec3(e * 0.965, 1.69, z), Vec3::X, 0.035, 0.025);
        }
        bar(&mut w, vec3(e * 0.62, 0.86, -1.3), vec3(e * 0.62, 0.86, 1.0), Vec3::Y, 0.045, 0.055);
        bar(&mut w, vec3(e * 0.62, 0.86, 1.0), vec3(e * 0.60, 0.80, 3.3), Vec3::Y, 0.045, 0.055);
        bar(&mut w, vec3(e * 0.70, 0.76, -0.1), vec3(e * 0.70, 0.90, -0.1), Vec3::Z, 0.10, 0.12);
        if seed == 0 && e < 0.0 {
            continue;
        }
        let hub = vec3(e * 1.16, 0.78, -0.1);
        let axis = t * Transform::from_translation(hub).with_rotation(Quat::from_rotation_z(-e * PI * 0.5));
        s.within(axis, |s| {
            s.turn(Vec3::ZERO, &[vec2(0.0, -0.15), vec2(0.075, -0.15), vec2(0.115, -0.06), vec2(0.115, 0.06), vec2(0.075, 0.15), vec2(0.0, 0.17)], (0.0, TAU), 14, true, 0.0, mat::WOOD);
            s.turn(Vec3::ZERO, &[vec2(0.625, -0.045), vec2(0.70, -0.045), vec2(0.70, 0.045), vec2(0.625, 0.045), vec2(0.625, -0.045)], (0.0, TAU), [36, 36, 24, 16, 12, 8][less], true, 0.0, mat::WOOD);
            s.turn(Vec3::ZERO, &[vec2(0.70, -0.05), vec2(0.718, -0.05), vec2(0.718, 0.05), vec2(0.70, 0.05), vec2(0.70, -0.05)], (0.0, TAU), [36, 36, 24, 16, 12, 8][less], true, 0.0, mat::CAST);
        });
        for k in 0..if less < 4 { 10 } else { 0 } {
            // qualche raggio manca
            if seed == 1 && e > 0.0 && (k == 3 || k == 4) {
                continue;
            }
            let u = axis.rotation * way(k as f32 * TAU / 10.0 + 0.2);
            plank(&mut w, t * hub + u * 0.09, t * hub + u * 0.64, axis.rotation * Vec3::Y, 0.030, 0.022);
        }
    }
    for y in [1.08, 1.31, 1.50] {
        bar(&mut w, vec3(-0.92, y, -1.47), vec3(0.92, y, -1.47), Vec3::Z, 0.10, 0.018);
    }
    s.rod(t * vec3(-1.30, 0.78, -0.1), t * vec3(1.30, 0.78, -0.1), 0.040, 10, mat::CAST);
    // una fune ancora legata alla sponda, che striscia a terra
    if less < 3 {
        let a = t * vec3(0.95, 1.5, 0.9);
        let path: Vec<Vec3> = (0..9).map(|k| {
            let u = k as f32 / 8.0;
            let p = a + dir(Vec3::X) * 0.05 + vec3(0.9 * u, 0.0, 0.7 * (u * 4.0).sin());
            vec3(p.x, (a.y * (1.0 - u * 2.4)).max(0.03), p.z)
        }).collect();
        s.wire(&path, 0.018, 6, mat::HAY);
    }
    for (k, (c, e, a, bag)) in traces::spill(seed).into_iter().enumerate() {
        if bag {
            sack(&mut w, c, e, a, mat::PLASTER_C, k as u32 + 70);
        } else {
            chest(&mut w, &mut s, c, e, a);
        }
    }
    // grano sparso da un sacco rotto
    for _ in 0..[160, 110, 50, 0, 0, 0][less] {
        let c = traces::spill(seed)[0].0;
        let p = c + vec3(d.s(), 0.0, d.s()) * 0.9 * d.f();
        w.leaf(p.with_y(0.02), (d.way() + Vec3::Y * 0.3).normalize(), d.way(), 0.10 + 0.08 * d.f(), 0.008, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.5);
    }
    both(greasy(w), s)
}

pub fn barricade(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(17 + seed, 0);
    for (a, b, r, pole) in traces::planks(seed) {
        if pole {
            // tronchetti scortecciati, con la punta fatta a colpi d'accetta
            let dir = (b - a).normalize();
            let j = d.way() * 0.03;
            w.limb(&[(a, r), (a.lerp(b, 0.5) + j, r * 0.95), (b - dir * 0.28, r * 0.86), (b, 0.012)], [9, 8, 7, 6, 5, 4][less], mat::WOOD, 0.35, 0.46);
        } else {
            let up = (b - a).cross(Vec3::X.lerp(Vec3::Z, 0.5)).normalize_or(Vec3::Y);
            let face = if a.y < 0.2 && b.y < 0.2 { Vec3::Y } else { up.cross(b - a).normalize_or(Vec3::Z) };
            plank(&mut w, a, b, face, r, 0.022);
            // i chiodi, e le schegge dove si è spezzata
            if less < 2 {
                for t in [0.12, 0.5, 0.88] {
                    s.rod(a.lerp(b, t) + face * 0.02, a.lerp(b, t) + face * 0.034, 0.016, 6, mat::CAST);
                }
            }
            if seed == 1 && less < 4 {
                for end in [a, b].into_iter().filter(|p| p.x.abs() < 2.6) {
                    let out = (end - (a + b) * 0.5).normalize();
                    for _ in 0..5 {
                        let q = end + (b - a).cross(face).normalize_or(Vec3::Y) * r * 0.8 * d.s();
                        plank(&mut w, q - out * 0.10, q + out * (0.08 + 0.22 * d.f()) + face * 0.05 * d.s(), face, 0.018, 0.010);
                    }
                }
            }
        }
    }
    for (k, (c, a)) in traces::sacks(seed).into_iter().enumerate() {
        sack(&mut w, c, vec3(0.37, 0.15, 0.21), a, mat::PLASTER_C, k as u32 + 5);
    }
    // filo spinato tra le punte
    if less < 3 && seed == 0 {
        let path: Vec<Vec3> = (0..60).map(|k| {
            let u = k as f32 / 59.0;
            vec3(-3.1 + 6.2 * u, 1.35 + 0.13 * (u * 95.0).sin(), -0.62 + 0.13 * (u * 95.0).cos())
        }).collect();
        s.wire(&path, 0.010, 5, mat::CAST);
    }
    both(greasy(w), s)
}

pub fn tent(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let n = [44, 30, 16, 8, 6, 4][less];
    let at = |i: f32, j: f32| {
        let (x, z) = ((i * 2.0 - 1.0) * 1.47, (j * 2.0 - 1.0) * 1.68);
        vec3(x, crate::sim::traces::canvas(x, z, seed), z)
    };
    let torn = |i: f32, j: f32| {
        let e = lump(vec2(i * 7.0, j * 7.0), 33 + seed);
        let hole = (vec2(i, j) - vec2(0.72, 0.66)).length() < 0.13 + 0.10 * e;
        let hem = i.min(1.0 - i).min(j).min(1.0 - j) < 0.05 * e;
        !(hole || hem && e > 0.55)
    };
    super::cloth(&mut w, uvec2(n, n), mat::PLASTER_C, |p| at(p.x, p.y), |p| torn(p.x, p.y));
    for z in [-1.62f32, 1.62] {
        if seed == 0 || z < 0.0 {
            w.limb(&[(vec3(0.0, 0.0, z), 0.05), (vec3(0.02, 1.0, z), 0.046), (vec3(0.0, 1.95, z), 0.036)], 8, mat::WOOD, 0.3, 0.46);
        }
    }
    if seed == 1 {
        w.limb(&[(vec3(0.2, 0.08, 1.0), 0.05), (vec3(1.2, 0.08, 1.95), 0.04)], 8, mat::WOOD, 0.3, 0.46);
    }
    // tiranti e picchetti
    if less < 4 {
        for (z, out) in [(-1.62f32, -2.05f32), (1.62, 2.05)] {
            for x in [-1.0f32, 1.0] {
                let peg = vec3(x * 1.0, 0.05, out);
                if seed == 0 || z < 0.0 {
                    s.rod(vec3(0.0, 1.85, z), peg, 0.010, 5, mat::HAY);
                }
                s.rod(peg - vec3(0.0, 0.05, 0.0), peg + vec3(x * 0.05, 0.14, 0.04 * z.signum()), 0.016, 6, mat::WOOD);
            }
        }
    }
    // il giaciglio
    for k in 0..[90, 60, 24, 0, 0, 0][less] {
        let mut d = Dice(400 + k, 0);
        let p = vec3(-0.4 + 0.35 * d.s(), 0.03 + 0.07 * d.f(), 0.8 * d.s());
        w.leaf(p, (d.way() + Vec3::Z).with_y(0.05).normalize(), Vec3::Y, 0.20, 0.010, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.42);
    }
    both(greasy(w), s)
}

pub fn fire(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(5, 0);
    for k in 0..9 {
        let c = way(k as f32 * TAU / 9.0) * 0.62;
        let c = vec3(c.x, 0.09, c.z);
        sack(&mut w, c, vec3(0.17, 0.13, 0.15) * (0.9 + 0.25 * d.f()), d.f() * PI, mat::ROCK, k + 30);
    }
    for k in 0..7 {
        let u = way(k as f32 * 2.4 + 0.3);
        let (a, b) = (u * 0.42 + Vec3::Y * 0.05, u * -0.22 + Vec3::Y * (0.10 + 0.05 * d.f()));
        w.limb(&[(a, 0.05), (b, 0.035)], 6, mat::COAL, 0.5, 0.40);
    }
    for i in 0..3 {
        let u = Vec2::from_angle(i as f32 * TAU / 3.0 + 0.4);
        w.limb(&[(vec3(u.x, 0.0, u.y), 0.035), (vec3(-u.x * 0.06, 1.55, -u.y * 0.06), 0.026)], 7, mat::WOOD, 0.3, 0.46);
    }
    s.rod(vec3(0.0, 1.48, 0.0), vec3(0.0, 0.78, 0.0), 0.010, 6, mat::CAST);
    let pot = [vec2(0.0, 0.36), vec2(0.14, 0.38), vec2(0.21, 0.47), vec2(0.22, 0.60), vec2(0.19, 0.70), vec2(0.22, 0.73), vec2(0.20, 0.74), vec2(0.17, 0.70), vec2(0.17, 0.50), vec2(0.0, 0.42)];
    s.turn(Vec3::ZERO, &pot, (0.0, TAU), [24, 18, 14, 10, 8, 6][less], true, 0.0, mat::CAST);
    both(greasy(w), s)
}

pub fn crosses(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    for (k, (x, z, tilt)) in traces::mounds().enumerate() {
        let c = vec3(x, 0.0, z + 0.25);
        if k < 4 {
            // il tumulo: terra smossa, zolle
            let n = [18, 14, 10, 7, 5, 4][less];
            let from = w.b.pos.len() as u32;
            for j in 0..=n {
                for i in 0..=n {
                    let (a, r) = (i as f32 / n as f32 * TAU, j as f32 / n as f32);
                    let u = way(a) * r;
                    let y = 0.27 * (1.0 - r * r).max(0.0).sqrt() + 0.07 * (lump(vec2(u.x, u.z) * 5.0 + k as f32 * 3.0, 77) - 0.5) * (1.0 - r) - 0.02 * r;
                    let nn = vec3(u.x * 0.9, 1.0 - 0.6 * r, u.z * 0.5) + vec3(lump(vec2(u.x, u.z) * 9.0, 4) - 0.5, 0.0, lump(vec2(u.z, u.x) * 9.0, 9) - 0.5) * 0.7;
                    w.put(c + vec3(u.x * 0.48, y, u.z * 0.98), nn.normalize(), [mat::TRACK, 0, 0], [0.0; 2], 0.46, 0.2);
                }
            }
            for j in 0..n {
                for i in 0..n {
                    let k = from + i + j * (n + 1);
                    w.b.idx.extend([k, k + 1, k + n + 1, k + 1, k + n + 2, k + n + 1]);
                }
            }
        }
        let q = Quat::from_rotation_z(tilt);
        let foot = vec3(x, 0.0, z - 0.85);
        let on = |p: Vec3| foot + q * p;
        plank(&mut w, on(vec3(0.0, -0.05, 0.0)), on(vec3(0.0, 1.28, 0.0)), q * Vec3::Z, 0.052, 0.024);
        plank(&mut w, on(vec3(-0.32, 0.92 + 0.03 * tilt, 0.045)), on(vec3(0.32, 0.92, 0.045)), q * Vec3::Z, 0.050, 0.020);
        // la corda che le tiene, e un elmo o un cappello su qualcuna
        s.rod(on(vec3(-0.05, 0.86, 0.02)), on(vec3(0.05, 0.98, 0.02)), 0.045, 6, mat::HAY);
        if k % 2 == 1 {
            let t = Transform::from_translation(on(vec3(0.0, 1.22, 0.0))).with_rotation(q * Quat::from_rotation_x(0.2));
            s.within(t, |s| s.turn(Vec3::ZERO, &[vec2(0.19, -0.02), vec2(0.15, 0.0), vec2(0.125, 0.09), vec2(0.07, 0.15), vec2(0.0, 0.165)], (0.0, TAU), 14, true, 0.0, mat::CAST));
        }
    }
    // la pala lasciata piantata accanto alla fossa aperta
    w.limb(&[(vec3(3.45, 0.1, 0.2), 0.022), (vec3(3.52, 1.25, 0.1), 0.020)], 7, mat::WOOD, 0.0, 0.46);
    s.bx(vec3(3.44, 0.10, 0.2), vec3(0.12, 0.15, 0.012), 0.005, mat::IRON);
    both(greasy(w), s)
}

pub fn pyre(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(3, 0);
    for (a, b, r) in traces::beams() {
        let j = d.way() * 0.05;
        w.limb(&[(a, r), (a.lerp(b, 0.35) + j, r * 1.02), (a.lerp(b, 0.7) - j, r * 0.86), (b, r * 0.45)], [10, 8, 7, 6, 5, 4][less], mat::COAL, 0.6, 0.42);
    }
    for k in 0..[70, 44, 20, 8, 0, 0][less] {
        let u = way(k as f32 * 2.4) * 1.45 * d.f().sqrt();
        let t = Transform::from_translation(u + Vec3::Y * (0.10 + 0.32 * (1.0 - u.length() / 1.6))).with_rotation(Quat::from_axis_angle(d.way(), d.f() * PI));
        let hot = d.f() < 0.3;
        w.block(t, vec3(0.08, 0.05, 0.11) * (0.6 + 0.9 * d.f()), [if hot { mat::EMBER } else { mat::COAL }, 0, 0], [0.0; 2], k as u32);
    }
    // un cerchione che spunta: era un carro
    let t = Transform::from_xyz(0.7, 0.55, 0.6).with_rotation(Quat::from_rotation_z(0.9) * Quat::from_rotation_x(0.4));
    s.within(t, |s| s.turn(Vec3::ZERO, &[vec2(0.68, -0.05), vec2(0.71, -0.05), vec2(0.71, 0.05), vec2(0.68, 0.05), vec2(0.68, -0.05)], (0.0, TAU), 30, true, 0.0, mat::CAST));
    both(greasy(w), s)
}

pub fn bundles(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    // un baule di cuoio con le cinghie
    let t = Transform::from_rotation(Quat::from_rotation_y(-0.4)) * Transform::from_xyz(-0.35, 0.22, 0.0);
    s.within(t, |s| {
        s.bx(Vec3::ZERO, vec3(0.41, 0.21, 0.24), 0.03, mat::LEATHER);
        s.bx(Vec3::Y * 0.09, vec3(0.42, 0.008, 0.25), 0.003, mat::IRON);
        for x in [-0.24, 0.24] {
            s.bx(vec3(x, 0.0, 0.0), vec3(0.025, 0.218, 0.248), 0.004, mat::HIDE);
            s.bx(vec3(x, 0.05, -0.25), vec3(0.035, 0.03, 0.008), 0.003, mat::BRASS);
        }
    });
    sack(&mut w, vec3(0.45, 0.20, 0.35), vec3(0.30, 0.21, 0.26), 0.3, mat::PLASTER_C, 3);
    s.rod(vec3(0.45, 0.38, 0.35), vec3(0.48, 0.48, 0.33), 0.035, 6, mat::PLASTER_C);
    if seed == 0 {
        sack(&mut w, vec3(0.55, 0.17, -0.45), vec3(0.26, 0.17, 0.24), 1.1, mat::PLASTER_C, 9);
    } else {
        for (x, z) in [(0.38, -0.65), (0.76, -0.65), (0.38, -0.27), (0.76, -0.27)] {
            plank(&mut w, vec3(x, 0.0, z), vec3(x, if z < -0.5 { 0.95 } else { 0.45 }, z), Vec3::Z, 0.022, 0.022);
        }
        for k in 0..4 {
            let z = -0.64 + 0.12 * k as f32;
            plank(&mut w, vec3(0.34, 0.46, z), vec3(0.80, 0.46, z), Vec3::Y, 0.052, 0.012);
        }
        for y in [0.72, 0.88] {
            plank(&mut w, vec3(0.38, y, -0.65), vec3(0.76, y, -0.65), Vec3::Z, 0.045, 0.012);
        }
    }
    both(greasy(w), s)
}
