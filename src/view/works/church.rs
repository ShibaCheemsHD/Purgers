//! La chiesa, il campanile e il fienile. Misure e scelte vengono da `sim/parish.rs`: qui si dà solo l'aspetto.
use super::super::mesh::pack;
use super::super::real::{Dice, FAR, RUBBLE, Work, bent, roof, tile};
use super::super::smith::Smith;
use super::{both, clip, finer, plank, way};
use crate::sim::parish::{Back, Barn, Belfry, Church, DIAL, HUNG, merlon, over};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const STONE: [u8; 3] = [mat::CONCRETE, mat::STONE_B, 0];

/// Il materiale della pelle: la pietra viva qui ha un altro nome.
fn skin(paint: u8) -> u8 {
    if paint == mat::STONE { mat::STONE_B } else { paint }
}
/// Gira e sposta ciò che è stato messo dal vertice `from` in poi.
fn turned(w: &mut Work, from: usize, t: Transform) {
    for i in from..w.b.pos.len() {
        let n = t.rotation * Vec3::from(w.b.nor[i]);
        w.b.pos[i] = (t * Vec3::from(w.b.pos[i])).into();
        w.b.nor[i] = n.into();
        // lo spessore sta nei bit alti (`mesh::pack`)
        let thick = (w.b.torn[i][1] / 262144.0).floor() * 262144.0;
        w.b.torn[i][1] = pack(n, 0.0) + thick;
    }
}
/// Il contorno di una porta o finestra con la testa tonda, dal piede destro al sinistro.
fn arch(c: Vec2, half: f32, low: f32, n: usize) -> Vec<Vec2> {
    [vec2(c.x + half, low)].into_iter().chain((0..=n).map(|i| c + Vec2::from_angle(PI * i as f32 / n as f32) * half)).chain([vec2(c.x - half, low)]).collect()
}
/// Quanto `p` sta dentro quel contorno.
fn within(p: Vec2, c: Vec2, half: f32, low: f32) -> f32 {
    let body = (half - (p.x - c.x).abs()).min(p.y - low).min(c.y - p.y);
    let head = half - (p - c).length();
    body.max(if p.y >= c.y { head } else { -9.0 })
}
/// Lo spessore del muro dentro un buco, da fuori verso dentro.
fn tunnel(w: &mut Work, face: Transform, path: &[Vec2], (from, to): (f32, f32), m: [u8; 3]) {
    let mid = path.iter().sum::<Vec2>() / path.len() as f32;
    for v in path.windows(2) {
        let side = (v[1] - v[0]).perp();
        let n = side * (mid - v[0]).dot(side).signum();
        let at = |p: Vec2, z: f32| face * p.extend(z);
        w.quad([at(v[0], from), at(v[1], from), at(v[1], to), at(v[0], to)], face.rotation * n.normalize().extend(0.0), m, [0.4, 0.0], [0.46, 0.46, 0.60, 0.60], 0.4);
    }
}
/// Da lontano l'interno non si disegna: quattro pareti scure, se no da un buco si vedrebbe il prato dall'altra parte.
fn gloom(w: &mut Work, half: Vec2, top: f32) {
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI * 0.5);
        let (x, z) = if k % 2 == 0 { (half.x, half.y) } else { (half.y, half.x) };
        let v = [vec2(-x, -0.5), vec2(x, -0.5), vec2(x, top), vec2(-x, top)].map(|p| turn * p.extend(-z));
        w.quad(v, turn * Vec3::Z, [mat::DARK, 0, 0], [0.0; 2], [0.5; 4], 0.0);
    }
}
/// Conci a cuneo attorno a un arco, da `r` a `r + deep`, sporgenti `z` dal muro.
fn ring(s: &mut Smith, face: Transform, c: Vec2, (r, deep): (f32, f32), (from, to): (f32, f32), n: usize, arc: f32, m: u8) {
    s.within(face, |s| {
        for j in 0..n {
            let (a, b) = (arc * j as f32 / n as f32 + 0.004 / r, arc * (j + 1) as f32 / n as f32 - 0.004 / r);
            let on = |a: f32, r: f32| c + Vec2::from_angle(a) * r;
            let key = arc < 4.0 && j == n / 2;
            let deep = deep + if key { 0.10 } else { 0.0 };
            s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &[on(a, r), on(b, r), on(b, r + deep), on(a, r + deep)], (from, to + if key { 0.04 } else { 0.0 }), Vec2::ZERO, m);
        }
    });
}
/// Cantonali: pietre lunghe e corte alternate su uno spigolo. `q` porta x e z sulle due facce.
fn quoins(w: &mut Work, d: &mut Dice, at: impl Fn(f32) -> Vec3, (low, top): (f32, f32), out: Vec2) {
    let mut y = low;
    let mut j = 0;
    let big = [1.0, 1.0, 1.0, 1.6, 3.0, 5.0][w.less];
    while y < top - 0.05 {
        let high = ((0.36 + 0.08 * d.f()) * big).min(top - y);
        let (a, b) = if j % 2 == 0 { (0.38, 0.23) } else { (0.23, 0.38) };
        let c = at(y + high * 0.5);
        let t = Transform::from_translation(c - vec3(out.x * (a - 0.045), 0.0, out.y * (b - 0.045)));
        w.block(t, vec3(a, high * 0.5 - 0.004, b), STONE, [0.6 * d.f(), 0.0], d.1 as u32);
        (y, j) = (y + high, j + 1);
    }
}

// ---------------------------------------------------------------------- chiesa

pub fn church(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(2101 + seed, 0);
    let near = less < FAR;
    let it = Church::of(seed);
    let (hx, hz, eave) = (it.hx, it.hz(), it.eave);
    let slope = |x: f32| it.slope(x);
    let paint = skin(it.paint);
    let own = seed % 9973 * 17;
    let arcs = [16, 16, 12, 8, 6, 4][less];
    let place = |p: Vec3, a: f32| Transform::from_translation(p).with_rotation(Quat::from_rotation_y(a));

    // facciata e muro di fondo
    let front = place(Vec3::Z * hz, 0.0);
    let door = |p: Vec2| within(p, vec2(0.0, 3.0), 1.35, -1.1);
    let (wide, rose) = (it.rose.0, vec2(0.0, it.rose.1));
    let sail = |p: Vec2| it.sail().map_or(-9.0, |(y, half, low)| within(p, vec2(0.0, y), half, low));
    let peak = it.crest(0.0);
    for (face, back, open) in [(front, false, true), (place(Vec3::Z * (hz - 0.65), PI), true, true), (place(-Vec3::Z * hz, PI), false, false), (place(-Vec3::Z * (hz - 0.65), 0.0), true, false)] {
        if back && !near {
            continue;
        }
        let from = w.b.idx.len();
        let half = if back { hx - 0.65 } else { hx };
        let crown = open && !back;
        bent(&mut w, |p| (face * p, face.rotation), half, |x| if crown { peak } else { slope(x) }, &[], (paint, mat::STONE_B), own + 201 + back as u32 * 7 + open as u32);
        if open {
            let home = face.compute_affine().inverse();
            let hole = |p: Vec3| {
                let q = home.transform_point3(p).truncate();
                let cut = door(q).max(wide - (q - rose).length());
                if crown { cut.max(sail(q)).max(over(&it, q)) } else { cut }
            };
            finer(&mut w, from, hole);
            clip(&mut w, from, hole);
        }
    }
    if !near {
        gloom(&mut w, vec2(hx - 0.65, hz - 0.65), it.eave);
    }
    // dietro la facciata più alta del tetto
    for e in [-1.0f32, 1.0] {
        for (i, step) in it.steps().into_iter().enumerate() {
            let ((a, b), (ya, yb)) = (step.x, step.y);
            let at = |x: f32, y: f32| vec3(e * x, y, hz - 0.72);
            let cut = |x: f32, y: f32| vec2(x, y);
            let from = w.b.idx.len();
            let back = [mat::STONE_B, paint, RUBBLE];
            // a strisce, così si può bucare dove passa la vela
            for k in 0..6 {
                let (p, q) = (a + (b - a) * k as f32 / 6.0, a + (b - a) * (k + 1) as f32 / 6.0);
                let (yp, yq) = (ya + (yb - ya) * k as f32 / 6.0, ya + (yb - ya) * (k + 1) as f32 / 6.0);
                w.quad([at(p, slope(p) - 0.3), at(q, slope(q) - 0.3), at(q, yq), at(p, yp)], Vec3::NEG_Z, back, [0.0; 2], [0.5; 4], 0.4);
            }
            clip(&mut w, from, |p| sail(cut(p.x, p.y)));
            // dove il profilo fa un salto si vede il fianco del pezzo più alto
            let next = it.steps().get(i + 1).map(|n| n.y.0);
            if let Some(low) = next {
                w.quad([vec3(e * b, low - 0.1, hz), vec3(e * b, low - 0.1, hz - 0.72), vec3(e * b, yb, hz - 0.72), vec3(e * b, yb, hz)], Vec3::X * e, back, [0.0; 2], [0.5; 4], 0.4);
            }
            // i copertini della facciata, a gradoni di pietra
            let end = if next.is_none() { b + 0.12 } else { b + 0.06 };
            let n = ((end - a) / 0.635).round().max(2.0) as i32;
            let lean = (ya - yb) / (b - a);
            let long = (end - a) / n as f32 * 0.5 * (1.0 + lean * lean).sqrt() - 0.005;
            for k in 0..n {
                let x = a + (k as f32 + 0.5) / n as f32 * (end - a);
                let t = Transform::from_xyz(e * x, ya - lean * (x - a) + 0.08, hz - 0.33).with_rotation(Quat::from_rotation_z(-e * lean.atan()));
                w.block(t, vec3(long, 0.085, 0.48), STONE, [0.5 * d.f(), 0.0], 10 + k as u32);
                w.block(t * Transform::from_xyz(0.0, -0.14, 0.36), vec3(long, 0.055, 0.06), STONE, [0.5 * d.f(), 0.0], 30 + k as u32);
            }
        }
        // il gocciolatoio in fondo alla falda
        w.block(Transform::from_xyz(e * (hx + 0.06), it.crest(hx) - 0.16, hz - 0.33), vec3(0.24, 0.20, 0.48), STONE, [0.4, 0.0], 51);
    }
    tunnel(&mut w, front, &arch(vec2(0.0, 3.0), 1.35, -0.3, arcs), (0.0, -0.65), [mat::STONE_B, 0, 0]);
    // il portale: due archi rientranti su colonnine, capitelli, zoccolo
    ring(&mut s, front, vec2(0.0, 3.0), (1.36, 0.20), (-0.18, 0.06), 15, PI, mat::ASHLAR);
    ring(&mut s, front, vec2(0.0, 3.0), (1.57, 0.27), (-0.05, 0.16), 17, PI, mat::CONCRETE);
    ring(&mut s, front, vec2(0.0, 3.0), (1.85, 0.09), (0.0, 0.23), 19, PI, mat::ASHLAR);
    for e in [-1.0f32, 1.0] {
        for (x, z, r) in [(1.45, hz - 0.02, 0.095), (1.71, hz + 0.09, 0.115)] {
            let c = vec3(e * x, -0.2, z);
            let col = [vec2(0.0, 0.0), vec2(r + 0.07, 0.0), vec2(r + 0.07, 0.24), vec2(r + 0.045, 0.30), vec2(r, 0.36), vec2(r * 0.94, 2.72), vec2(r + 0.02, 2.75), vec2(r + 0.02, 2.79), vec2(r, 2.81), vec2(r + 0.03, 2.90), vec2(r + 0.09, 3.06), vec2(r + 0.09, 3.14), vec2(0.0, 3.14)];
            s.turn(c, &col, (0.0, TAU), if near { 16 } else { 8 }, true, 0.0, mat::CONCRETE);
        }
        w.block(front * Transform::from_xyz(e * 1.64, 2.99, 0.06), vec3(0.32, 0.045, 0.17), STONE, [0.3, 0.0], 60);
        // stipite a conci dietro le colonne
        for j in 0..8 {
            w.block(front * Transform::from_xyz(e * 1.60, -0.05 + 0.385 * j as f32, -0.02), vec3(if j % 2 == 0 { 0.34 } else { 0.27 }, 0.188, 0.07), STONE, [0.6 * d.f(), 0.0], 62 + j);
        }
    }
    if near {
        // un battente aperto contro il muro, l'altro scardinato
        for e in [-1.0f32, 1.0] {
            let turn = if e < 0.0 { Quat::from_rotation_y(1.35) } else { Quat::from_rotation_y(-0.95) * Quat::from_rotation_z(0.05) };
            let hinge = Transform::from_xyz(e * 1.30, if e < 0.0 { 0.0 } else { -0.05 }, hz - 0.58).with_rotation(turn);
            for k in 0..6 {
                let x = 0.11 + 0.212 * k as f32;
                let high = 3.0 + (1.33f32.powi(2) - (1.30 - x).powi(2)).max(0.0).sqrt();
                w.slab(hinge * Transform::from_xyz(-e * x, high * 0.5, 0.004 * d.s()), vec3(0.103, high * 0.5 - 0.02, 0.030), [mat::WOOD, 0, 0], [0.0; 2]);
            }
            for y in [0.45, 1.65, 2.85] {
                w.slab(hinge * Transform::from_xyz(-e * 0.62, y, 0.045), vec3(0.58, 0.075, 0.016), [mat::WOOD_X, 0, 0], [0.0; 2]);
                w.slab(hinge * Transform::from_xyz(-e * 0.46, y, -0.036), vec3(0.46, 0.035, 0.008), [mat::CAST, 0, 0], [0.0; 2]);
                for j in 0..5 {
                    let c = hinge * vec3(-e * (0.10 + 0.18 * j as f32), y, -0.040);
                    s.rod(c, c - hinge.rotation * Vec3::Z * 0.022, 0.018, 6, mat::CAST);
                }
            }
        }
    }
    window(&mut w, &mut s, front, rose, wide / 1.35, near, arcs);
    if let Some((y, half, low)) = it.sail() {
        // la vela, con la campanella appesa nel fornice
        tunnel(&mut w, front, &arch(vec2(0.0, y), half, low, arcs / 2), (0.0, -0.72), [mat::STONE_B, 0, 0]);
        ring(&mut s, front, vec2(0.0, y), (half + 0.01, 0.20), (-0.12, 0.06), 9, PI, mat::ASHLAR);
        w.block(front * Transform::from_xyz(0.0, low - 0.07, -0.30), vec3(half + 0.20, 0.07, 0.46), STONE, [0.3, 0.0], 240);
        let c = vec3(0.0, y - 0.52, hz - 0.36);
        let bell = [(0.0, 0.50), (0.10, 0.48), (0.19, 0.36), (0.25, 0.10), (0.31, 0.02), (0.33, 0.0), (0.33, 0.05), (0.28, 0.14), (0.22, 0.38), (0.13, 0.53), (0.0, 0.56)].map(|(r, y)| vec2(r, y));
        s.turn(c, &bell, (0.0, TAU), if near { 24 } else { 8 }, true, 0.0, mat::BRASS);
        s.rod(c + vec3(-half, 0.62, 0.0), c + vec3(half, 0.62, 0.0), 0.045, 8, mat::CAST);
        s.rod(c + Vec3::Y * 0.4, c - Vec3::Y * 0.06, 0.03, 6, mat::CAST);
    }

    // fianchi: finestre alte, una porta, lesene
    let tall = it.lights();
    let (low, spring) = it.tall();
    let light = it.light;
    let ribs: Vec<f32> = tall.windows(2).map(|w| (w[0] + w[1]) * 0.5).collect();
    for e in [-1.0f32, 1.0] {
        let at = |deep: f32, back: bool| place(Vec3::X * e * (hx - deep), if back { -e } else { e } * PI * 0.5);
        let holes = |p: Vec3| {
            let q = vec2(p.z, p.y);
            let side = (0.9 - (p.z - it.side()).abs()).min(2.5 - p.y);
            tall.iter().map(|z| within(q, vec2(*z, spring), light, low)).fold(side, f32::max)
        };
        for back in [false, true] {
            if back && !near {
                continue;
            }
            let face = at(if back { 0.65 } else { 0.0 }, back);
            let from = w.b.idx.len();
            let half = if back { hz - 0.65 } else { hz };
            bent(&mut w, |p| (face * p, face.rotation), half, |_| slope(hx) + 0.05, &[], (paint, mat::STONE_B), own + 231 + back as u32 * 5 + (e > 0.0) as u32);
            finer(&mut w, from, holes);
            clip(&mut w, from, holes);
        }
        let face = at(0.0, false);
        // sul fianco la x del muro corre al contrario di z
        let along = |z: f32| -e * z;
        for z in &tall {
            let c = vec2(along(*z), spring);
            tunnel(&mut w, face, &arch(c, light, low, arcs / 2), (0.0, -0.65), [paint, 0, 0]);
            ring(&mut s, face, c, (light + 0.01, 0.20), (-0.10, 0.05), 9, PI, mat::CONCRETE);
            for f in [-1.0f32, 1.0] {
                for j in 0..8 {
                    let wide = if j % 2 == 0 { 0.13 } else { 0.09 };
                    w.block(face * Transform::from_xyz(c.x + f * (light + wide), low + 0.20 + 0.40 * j as f32, -0.03), vec3(wide, 0.196, 0.07), STONE, [0.5 * d.f(), 0.0], 80 + j);
                }
            }
            w.block(face * Transform::from_xyz(c.x, low - 0.08, 0.02), vec3(light + 0.22, 0.085, 0.16), STONE, [0.3, 0.0], 88);
            if near {
                // inferriata, e qualche losanga di vetro rimasta nel piombo
                for x in [-light * 0.5, 0.0, light * 0.5] {
                    let a = face * vec3(c.x + x, low, -0.30);
                    let b = face * vec3(c.x + x, spring + (light * light - x * x).sqrt(), -0.30);
                    s.rod(a, b, 0.012, 6, mat::CAST);
                }
                for y in [0.6, 1.2, 1.8, 2.4, 3.0].map(|y| low + y) {
                    s.rod(face * vec3(c.x - light, y, -0.30), face * vec3(c.x + light, y, -0.30), 0.012, 6, mat::CAST);
                }
                for i in 0..4 {
                    for j in 0..5 {
                        if d.f() < 0.55 {
                            continue;
                        }
                        let o = vec2(c.x + light * (0.5 * i as f32 - 0.75), low + 0.30 + 0.60 * j as f32);
                        let (cut, g) = (d.f() * 0.5, light * 0.24);
                        let v = [vec2(-g, -0.29), vec2(g, -0.29), vec2(g, 0.29 - cut), vec2(-g, 0.29 - cut * 0.3)].map(|v| face * (o + v).extend(-0.30));
                        let n = face.rotation * Vec3::Z;
                        s.flat(&v, n, mat::GLASS);
                        s.flat(&[v[3], v[2], v[1], v[0]], -n, mat::GLASS);
                    }
                }
            }
        }
        // la porta laterale
        let c = along(it.side());
        tunnel(&mut w, face, &[vec2(c + 0.9, -0.3), vec2(c + 0.9, 2.5), vec2(c - 0.9, 2.5), vec2(c - 0.9, -0.3)], (0.0, -0.65), [mat::STONE_B, 0, 0]);
        w.block(face * Transform::from_xyz(c, 2.66, 0.0), vec3(1.22, 0.17, 0.10), STONE, [0.3, 0.0], 90);
        for f in [-1.0f32, 1.0] {
            for j in 0..7 {
                let wide = if j % 2 == 0 { 0.18 } else { 0.12 };
                w.block(face * Transform::from_xyz(c + f * (0.9 + wide), -0.05 + 0.375 * j as f32, -0.02), vec3(wide, 0.183, 0.08), STONE, [0.5 * d.f(), 0.0], 91 + j);
            }
        }
        // contrafforti a due riseghe; quello sopra la porta parte da una mensola
        for z in ribs.iter().copied() {
            let mut y = if z == it.side() { 3.05 } else { -0.4 };
            let mut j = 0;
            while y < eave - 0.77 {
                let high = (0.42 + 0.08 * d.f()).min(eave - 0.67 - y);
                let deep = if y < 1.2 { 0.25 } else if y < 4.6 { 0.19 } else { 0.14 };
                w.block(face * Transform::from_xyz(along(z), y + high * 0.5, deep), vec3(0.35 + 0.012 * d.s(), high * 0.5 - 0.004, deep + 0.02), STONE, [0.6 * d.f(), 0.0], 100 + j);
                (y, j) = (y + high, j + 1);
            }
            w.block(face * Transform::from_xyz(along(z), eave - 0.61, 0.15) * Transform::from_rotation(Quat::from_rotation_x(0.55)), vec3(0.40, 0.05, 0.22), STONE, [0.3, 0.0], 130);
        }
        // zoccolo e cornice a dentelli
        let n = (hz * 1.73).round() as i32;
        for k in 0..n {
            let z = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * hz;
            if (z - it.side()).abs() > 1.4 {
                w.block(face * Transform::from_xyz(along(z), 0.05, 0.03), vec3(hz / n as f32 - 0.005, 0.40, 0.075), STONE, [0.7 * d.f(), 0.0], 140 + k as u32);
            }
            w.block(face * Transform::from_xyz(along(z), eave - 0.23, 0.06), vec3(hz / n as f32 - 0.005, 0.075, 0.14), STONE, [0.4 * d.f(), 0.0], 160 + k as u32);
            for i in 0..3 {
                if less < 3 {
                    w.block(face * Transform::from_xyz(along(z) + (i as f32 - 1.0) * 0.385, eave - 0.38, 0.05), vec3(0.085, 0.075, 0.08), STONE, [0.3, 0.0], 180);
                }
            }
        }
        for z in [-1.0f32, 1.0] {
            quoins(&mut w, &mut d, |y| vec3(e * (hx + 0.0), y, z * hz), (-0.4, slope(hx) + 0.1), vec2(e, z));
        }
    }

    // l'abside: muro tondo, archetti sotto la gronda, mezzo cono di coppi
    if let Some((r, high)) = it.apse {
        let round = |p: Vec3| {
            let a = -PI * 0.5 - p.x / r;
            (vec3(0.0, p.y, -hz) + way(a) * (r + p.z), Quat::from_rotation_y(PI * 0.5 - a))
        };
        bent(&mut w, round, PI * 0.5 * r, |_| high, &[], (paint, mat::STONE_B), own + 241);
        for k in 0..11 {
            let a = PI + (k as f32 + 0.5) * PI / 11.0;
            let t = Transform::from_translation(vec3(0.0, 0.0, -hz) + way(a) * (r + 0.05)).with_rotation(Quat::from_rotation_y(PI * 0.5 - a));
            w.block(t * Transform::from_xyz(0.0, high - 0.08, 0.0), vec3(0.285, 0.10, 0.17), STONE, [0.4 * d.f(), 0.0], 200 + k);
            w.block(t * Transform::from_xyz(0.0, 0.05, 0.0), vec3(0.285, 0.40, 0.11), STONE, [0.6 * d.f(), 0.0], 220 + k);
        }
        let (rows, up) = ([4, 4, 4, 2, 2, 1][less], 1.15f32);
        let lean = vec2(r + 0.35, up).normalize();
        for j in 0..rows {
            let t = j as f32 / rows as f32;
            let ring = (r + 0.35) * (1.0 - t);
            let n = ((ring * PI / 0.24) as i32).max(2);
            for k in 0..n {
                let a = PI + (k as f32 + 0.5) * PI / n as f32;
                let u = (Vec3::Y * lean.y - way(a) * lean.x).normalize();
                let out = (way(a) * lean.y + Vec3::Y * lean.x).normalize();
                let long = vec2(r + 0.35, up).length() / rows as f32;
                let c = vec3(0.0, high + 0.05 + up * t, -hz) + way(a) * ring + u * long * 0.5;
                let q = Quat::from_mat3(&Mat3::from_cols(u.cross(out), u, out)) * Quat::from_rotation_x(0.06);
                tile(&mut w, Transform::from_translation(c).with_rotation(q), long + 0.08, ring * PI / n as f32 * 0.5, [mat::TILE, mat::STONE_B, 0], [0.5 * d.f() * d.f(), 0.0], false);
            }
        }
    }

    // capriate, una per finestra
    let beam = eave - 0.068;
    if less < 5 {
        for z in &tall {
            let z = *z;
            plank(&mut w, vec3(-hx + 0.1, beam, z), vec3(hx - 0.1, beam, z), Vec3::Y, 0.13, 0.17);
            plank(&mut w, vec3(0.0, beam - 0.1, z), vec3(0.0, slope(0.0) - 0.15, z), Vec3::Z, 0.12, 0.12);
            for e in [-1.0f32, 1.0] {
                plank(&mut w, vec3(e * (hx - 0.3), slope(hx - 0.3) - 0.22, z), vec3(0.0, slope(0.0) - 0.28, z), Vec3::Y, 0.12, 0.13);
                plank(&mut w, vec3(e * 0.10, beam + 0.4, z), vec3(e * 1.7, slope(1.7) - 0.38, z), Vec3::Z, 0.08, 0.08);
                w.slab(Transform::from_xyz(e * 0.0, beam, z + e * 0.14), vec3(0.03, 0.34, 0.008), [mat::CAST, 0, 0], [0.0; 2]);
            }
        }
    }
    let from = w.b.pos.len();
    let mid = -0.55;
    let torn = if seed == 0 { vec2(3.6, 2.4) } else { vec2(d.s() * (hz - 2.5), d.s() * hx * 0.7) };
    let hole = |p: Vec2| (p - torn).length() - 1.5 + 1.1 * (lump(p * 1.2, 74) - 0.5) > 0.0;
    roof(&mut w, (hz - 0.45, hx), (slope(hx) + 0.02, it.ridge(), it.pitch), &mut d, hole);
    turned(&mut w, from, Transform::from_xyz(0.0, 0.0, mid).with_rotation(Quat::from_rotation_y(PI * 0.5)));

    // la croce di ferro: due braccia, riccioli agli angoli
    let c = vec3(0.0, peak + 0.72, hz - 0.35);
    w.block(Transform::from_xyz(0.0, peak + 0.05, hz - 0.35), vec3(0.24, 0.16, 0.24), STONE, [0.3, 0.0], 230);
    s.bx(vec3(0.0, peak + 0.77, hz - 0.35), vec3(0.055, 0.70, 0.055), 0.012, mat::CAST);
    s.bx(c, vec3(0.45, 0.055, 0.055), 0.012, mat::CAST);
    for (x, y) in [(-0.47, 0.0), (0.47, 0.0), (0.0, 0.77)] {
        s.rod(c + vec3(x, y, -0.05), c + vec3(x, y, 0.05), 0.095, 12, mat::CAST);
    }
    s.wire(&(0..=24).map(|i| c + Vec2::from_angle(i as f32 * TAU / 24.0).extend(0.0) * 0.23).collect::<Vec<_>>(), 0.018, 6, mat::CAST);

    // i banchi: seduta, schienale, inginocchiatoio, fianchi sagomati
    if less < 4 {
        for n in 0..48 {
            let z = n as f32 * 1.7 - 40.0 + 0.85;
            if !(6.2 - hz..hz - 4.2).contains(&z) {
                continue;
            }
            for e in [-1.0f32, 1.0] {
                let (a, b) = (e * 1.12, e * (hx - 1.52));
                plank(&mut w, vec3(a, 0.52, z), vec3(b, 0.52, z), Vec3::Y, 0.24, 0.028);
                plank(&mut w, vec3(a, 0.92, z - 0.29), vec3(b, 0.92, z - 0.29), vec3(0.0, 0.12, 1.0), 0.20, 0.020);
                plank(&mut w, vec3(a, 1.13, z - 0.30), vec3(b, 1.13, z - 0.30), Vec3::Y, 0.055, 0.022);
                for x in [e * 1.20, e * (hx - 1.60)] {
                    let shape = [vec2(-0.33, -0.25), vec2(0.27, -0.25), vec2(0.27, 0.42), vec2(0.20, 0.58), vec2(-0.18, 0.66), vec2(-0.24, 1.14), vec2(-0.36, 1.18)];
                    // concavo: seduta e schienale separati
                    let low = [shape[0], shape[1], shape[2], shape[3], shape[4]];
                    let high = [vec2(-0.36, 0.55), vec2(-0.16, 0.55), shape[5], shape[6]];
                    for v in [&low[..], &high[..]] {
                        s.pull(vec3(x, 0.0, z), (Vec3::NEG_Z, Vec3::Y), &v.iter().rev().map(|p| vec2(-p.x, p.y)).collect::<Vec<_>>(), (-0.035, 0.035), Vec2::ZERO, mat::WOOD);
                    }
                }
            }
        }
    }
    both(w, s)
}
/// Il rosone: cornice a gola, otto colonnine, archetti e un occhio in mezzo.
fn window(w: &mut Work, s: &mut Smith, front: Transform, c: Vec2, big: f32, near: bool, n: usize) {
    let circle = |r: f32, n: usize| (0..=n).map(|i| c + Vec2::from_angle(i as f32 * TAU / n as f32) * r * big).collect::<Vec<_>>();
    tunnel(w, front, &circle(1.35, n * 2), (0.0, -0.65), [mat::CONCRETE, mat::STONE_B, 0]);
    ring(s, front, c, (1.35 * big + 0.01, 0.17), (-0.12, 0.05), 24, TAU, mat::ASHLAR);
    ring(s, front, c, (1.35 * big + 0.18, 0.11), (-0.04, 0.12), 28, TAU, mat::CONCRETE);
    let at = |p: Vec2| front * (c + p * big).extend(-0.22);
    let k = if near { 8 } else { 5 };
    let loop_of = |r: f32, o: Vec2| (0..=28).map(|i| at(o + Vec2::from_angle(i as f32 * TAU / 28.0) * r)).collect::<Vec<_>>();
    s.wire(&loop_of(1.30, Vec2::ZERO), 0.075, k, mat::CONCRETE);
    s.wire(&loop_of(0.30, Vec2::ZERO), 0.065, k, mat::CONCRETE);
    for i in 0..8 {
        let a = (i as f32 + 0.5) * TAU / 8.0;
        let u = Vec2::from_angle(a);
        s.rod(at(u * 0.32), at(u * 0.92), 0.042, k, mat::CONCRETE);
        for r in [0.38, 0.86] {
            s.rod(at(u * (r - 0.025)), at(u * (r + 0.025)), 0.065, k, mat::CONCRETE);
        }
        // un archetto fra una colonnina e l'altra
        let b = i as f32 * TAU / 8.0;
        let v = Vec2::from_angle(b);
        let half = 0.92 * (PI / 8.0).sin();
        let o = v * 0.92 * (PI / 8.0).cos();
        s.wire(&(0..=10).map(|j| at(o + Vec2::from_angle(b - PI * 0.5 + PI * j as f32 / 10.0) * half)).collect::<Vec<_>>(), 0.042, k, mat::CONCRETE);
        if near && i % 3 != 1 {
            // i vetri rimasti
            let p = [v * 0.36, v.rotate(Vec2::from_angle(0.30)) * 0.80, v * 1.10, v.rotate(Vec2::from_angle(-0.30)) * 0.80].map(at);
            s.flat(&p, front.rotation * Vec3::Z, mat::GLASS);
            s.flat(&[p[3], p[2], p[1], p[0]], front.rotation * Vec3::NEG_Z, mat::GLASS);
        }
    }
}

// ------------------------------------------------------------------- campanile

pub fn belfry(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(2201 + seed, 0);
    let near = less < FAR;
    let it = Belfry::of(seed);
    let half = |y: f32| it.half(y);
    // la cella e tutto ciò che sta sopra salgono coi marcapiani
    let (lift, eave, foot) = (it.lift(), 21.6 + it.lift(), it.foot);
    let paint = if it.stone { mat::STONE_B } else { skin(it.paint) };
    let own = seed % 9973 * 17;
    if !near {
        // solo sotto la cella: lì deve passare il cielo
        gloom(&mut w, Vec2::splat(half(16.5 + lift) - 0.7), 16.5 + lift);
    }
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI * 0.5);
        let on = |inner: bool| {
            move |p: Vec3| {
                let r = half(p.y) - if inner { 0.7 } else { 0.0 };
                let (q, z) = if inner { (turn * Quat::from_rotation_y(PI), -r) } else { (turn, r) };
                // `inner` guarda verso il centro: stesso muro, faccia opposta
                let full = foot - if inner { 0.7 } else { 0.0 };
                (q * vec3(p.x * r / full, p.y, z + p.z), q)
            }
        };
        let front = k == 0;
        let open = |x: f32, y: f32| {
            let bell = within(vec2(x, y), vec2(0.0, 19.7 + lift), 1.05, 16.7 + lift);
            let slit = if y > 3.5 { it.slits().iter().map(|c| (0.22 - x.abs()).min(0.7 - (y - c).abs())).fold(-9.0, f32::max) } else { -9.0 };
            let door = if front { (0.75 - x.abs()).min(2.4 - y) } else { -9.0 };
            bell.max(slit).max(door)
        };
        for inner in [false, true] {
            if inner && !near {
                continue;
            }
            let from = w.b.idx.len();
            let wide = if inner { foot - 0.7 } else { foot };
            // sotto è pietra viva, sopra intonaco a chiazze
            for (lo, hi) in [(-1.0f32, 5.4f32), (5.4, eave)] {
                let at = on(inner);
                let paint = if lo < 0.0 { mat::STONE_B } else { paint };
                bent(&mut w, |p| at(p + Vec3::Y * (lo + 1.0)), wide, |_| hi - lo - 1.0, &[], (paint, mat::STONE_B), own + 251 + k * 3 + inner as u32 + (lo > 0.0) as u32 * 20);
            }
            let back = turn.inverse();
            let hole = |p: Vec3| {
                let q = back * p;
                open(q.x, q.y)
            };
            finer(&mut w, from, hole);
            clip(&mut w, from, hole);
        }
        let face = |y: f32| Transform::from_rotation(turn) * Transform::from_xyz(0.0, 0.0, half(y));
        let arcs = [14, 14, 10, 8, 6, 4][less];
        // la bifora delle campane: arco a conci, davanzale, stipiti
        let f = face(18.5 + lift);
        tunnel(&mut w, f, &arch(vec2(0.0, 19.7 + lift), 1.05, 16.7 + lift, arcs), (0.02, -0.68), [mat::STONE_B, 0, 0]);
        ring(&mut s, f, vec2(0.0, 19.7 + lift), (1.06, 0.30), (-0.12, 0.07), 13, PI, mat::ASHLAR);
        w.block(f * Transform::from_xyz(0.0, 16.62 + lift, 0.02), vec3(1.42, 0.10, 0.20), STONE, [0.3, 0.0], 3);
        for e in [-1.0f32, 1.0] {
            for j in 0..7 {
                let wide = if j % 2 == 0 { 0.20 } else { 0.14 };
                w.block(f * Transform::from_xyz(e * (1.05 + wide), 16.94 + lift + 0.41 * j as f32, -0.02), vec3(wide, 0.20, 0.085), STONE, [0.5 * d.f(), 0.0], 5 + j);
            }
            w.block(f * Transform::from_xyz(e * 1.25, 19.68 + lift, 0.02), vec3(0.24, 0.065, 0.13), STONE, [0.3, 0.0], 15);
        }
        if near {
            // ringhiera bassa di ferro
            for y in [16.95 + lift, 17.45 + lift] {
                s.rod(f * vec3(-1.05, y, -0.30), f * vec3(1.05, y, -0.30), 0.018, 6, mat::CAST);
            }
            (0..7).for_each(|i| s.rod(f * vec3(-0.9 + 0.3 * i as f32, 16.7 + lift, -0.30), f * vec3(-0.9 + 0.3 * i as f32, 17.45 + lift, -0.30), 0.012, 6, mat::CAST));
        }
        // feritoie
        for y in it.slits() {
            let f = face(y);
            let (lo, hi) = ((y - 0.7).max(3.5), y + 0.7);
            tunnel(&mut w, f, &[vec2(0.22, lo), vec2(0.22, hi), vec2(-0.22, hi), vec2(-0.22, lo), vec2(0.22, lo)], (0.02, -0.68), [mat::STONE_B, 0, 0]);
            w.block(f * Transform::from_xyz(0.0, hi + 0.12, 0.0), vec3(0.42, 0.12, 0.07), STONE, [0.3, 0.0], 20);
            w.block(f * Transform::from_xyz(0.0, lo - 0.07, 0.03), vec3(0.36, 0.07, 0.10), STONE, [0.3, 0.0], 21);
        }
        if front {
            let f = face(1.2);
            tunnel(&mut w, f, &[vec2(0.75, -0.3), vec2(0.75, 2.4), vec2(-0.75, 2.4), vec2(-0.75, -0.3)], (0.02, -0.68), [mat::STONE_B, 0, 0]);
            w.block(f * Transform::from_xyz(0.0, 2.58, 0.0), vec3(1.10, 0.18, 0.12), STONE, [0.3, 0.0], 30);
            for e in [-1.0f32, 1.0] {
                for j in 0..7 {
                    let wide = if j % 2 == 0 { 0.20 } else { 0.13 };
                    w.block(f * Transform::from_xyz(e * (0.75 + wide), -0.05 + 0.375 * j as f32, 0.0), vec3(wide, 0.183, 0.09), STONE, [0.5 * d.f(), 0.0], 31 + j);
                }
            }
            if near {
                let hinge = f * Transform::from_xyz(-0.72, 0.0, -0.60).with_rotation(Quat::from_rotation_y(1.30));
                for i in 0..6 {
                    w.slab(hinge * Transform::from_xyz(0.12 + 0.232 * i as f32, 1.17, 0.004 * d.s()), vec3(0.112, 1.16, 0.026), [mat::WOOD, 0, 0], [0.0; 2]);
                }
                for y in [0.4, 1.9] {
                    w.slab(hinge * Transform::from_xyz(0.68, y, 0.04), vec3(0.64, 0.07, 0.015), [mat::WOOD_X, 0, 0], [0.0; 2]);
                    w.slab(hinge * Transform::from_xyz(0.45, y, -0.032), vec3(0.44, 0.030, 0.007), [mat::CAST, 0, 0], [0.0; 2]);
                }
            }
        }
        // marcapiani, e il cornicione con le mensole
        for y in it.rims() {
            let n = if y > eave - 1.0 { 6 } else { 5 };
            let r = half(y) + 0.20;
            for i in 0..n {
                let x = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * r;
                let t = Transform::from_rotation(turn) * Transform::from_xyz(x, y, half(y) - 0.02);
                w.block(t * Transform::from_xyz(0.0, 0.10, 0.02), vec3(r / n as f32 - 0.004, 0.10, 0.22), STONE, [0.5 * d.f(), 0.0], 60 + i);
                w.block(t * Transform::from_xyz(0.0, -0.08, -0.03), vec3(r / n as f32 - 0.004, 0.085, 0.16), STONE, [0.5 * d.f(), 0.0], 70 + i);
            }
            if y > eave - 1.0 && less < 4 {
                for i in 0..9 {
                    let t = Transform::from_rotation(turn) * Transform::from_xyz((i as f32 - 4.0) * half(y) * 0.2415, y - 0.27, half(y) + 0.06);
                    w.block(t, vec3(0.095, 0.10, 0.11), STONE, [0.3, 0.0], 80);
                }
            }
        }
        let corner = turn * vec3(1.0, 0.0, 1.0);
        quoins(&mut w, &mut d, |y| (corner * half(y)).with_y(y), (-0.6, eave - 0.2), vec2(corner.x.signum(), corner.z.signum()));

        if front && let Some(y) = it.dial() {
            // l'orologio: quadrante di calce, cornice di conci, lancette ferme
            let f = face(y);
            let disc: Vec<Vec2> = (0..28).map(|i| vec2(0.0, y) + Vec2::from_angle(i as f32 * TAU / 28.0) * (DIAL - 0.10)).collect();
            s.within(f, |s| s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &disc, (-0.10, 0.07), Vec2::ZERO, mat::PLASTER_C));
            ring(&mut s, f, vec2(0.0, y), (DIAL - 0.10, 0.17), (-0.10, 0.13), 24, TAU, mat::ASHLAR);
            if less < 4 {
                for i in 0..12 {
                    let u = Vec2::from_angle(i as f32 * TAU / 12.0);
                    let long = if i % 3 == 0 { 0.17 } else { 0.10 };
                    s.rod(f * (vec2(0.0, y) + u * 0.74).extend(0.075), f * (vec2(0.0, y) + u * (0.74 - long)).extend(0.075), 0.022, 5, mat::CAST);
                }
                for (a, long, r) in [(d.f() * TAU, 0.40, 0.034), (d.f() * TAU, 0.62, 0.022)] {
                    s.rod(f * (vec2(0.0, y) - Vec2::from_angle(a) * 0.12).extend(0.10), f * (vec2(0.0, y) + Vec2::from_angle(a) * long).extend(0.10), r, 5, mat::CAST);
                }
            }
        }
        if it.spire == 0.0 {
            // la terrazza: parapetto intonacato, copertini, merli
            let h = half(eave);
            let kind = [paint, mat::STONE_B, RUBBLE];
            for (z, n) in [(h + 0.10, Vec3::Z), (h - 0.35, Vec3::NEG_Z)] {
                let at = |x: f32, y: f32| turn * vec3(x * z, eave + y, z);
                w.quad([at(-1.0, 0.15), at(1.0, 0.15), at(1.0, 0.66), at(-1.0, 0.66)], turn * n, kind, [0.0; 2], [0.5; 4], 0.4);
            }
            if front {
                let deck = |x: f32, z: f32| vec3(x * (h - 0.30), eave + 0.23, z * (h - 0.30));
                w.quad([deck(-1.0, 1.0), deck(1.0, 1.0), deck(1.0, -1.0), deck(-1.0, -1.0)], Vec3::Y, [mat::STONE_B, 0, 0], [0.0; 2], [0.6; 4], 0.4);
            }
            let gap = h * 0.5;
            for i in 0..4 {
                // ognuno copre il suo tratto, fino al merlo dopo: gli spigoli non si pestano
                let x = (i as f32 - 2.0) * gap;
                let mid = vec3(x, 0.0, h - 0.125);
                let on = |p: Vec3| Transform::from_rotation(turn) * Transform::from_translation(mid + p);
                debug_assert!(merlon(x, h) < 0.0);
                let wide = if i == 0 { vec3(0.235, 0.36, 0.235) } else { vec3(0.30, 0.36, 0.225) };
                let c = if i == 0 { vec3(0.125, 0.0, 0.0) } else { Vec3::ZERO };
                w.block(on(c + Vec3::Y * (eave + 0.98)), wide, kind, [0.3 * d.f(), 0.0], 300 + i);
                w.block(on(c + Vec3::Y * (eave + 1.38)), vec3(wide.x + 0.05, 0.05, wide.z + 0.05), STONE, [0.4 * d.f(), 0.0], 310 + i);
                w.block(on(vec3(gap * 0.5, eave + 0.69, 0.0)), vec3(gap * 0.5 - 0.30, 0.045, 0.27), STONE, [0.4 * d.f(), 0.0], 320 + i);
            }
            continue;
        }
        // la cuspide: coppi a file sulle quattro falde
        let (base, tip) = (eave + 0.2, it.spire);
        let r0 = foot + 0.28;
        let lean = vec2(r0, tip).normalize();
        let up = vec3(0.0, lean.y, -lean.x);
        let out = vec3(0.0, lean.x, lean.y);
        let q = turn * Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out));
        let long = vec2(r0, tip).length();
        let v = [vec3(-r0, base, r0), vec3(r0, base, r0), vec3(0.03, base + tip, 0.03), vec3(-0.03, base + tip, 0.03)].map(|p| turn * p);
        w.quad(v, turn * out, [mat::TILE, 0, 0], [0.0; 2], [0.6; 4], 0.3);
        w.quad(v.map(|p| p - turn * out * 0.10), -(turn * out), [mat::WOOD, 0, 0], [0.0; 2], [0.6; 4], 0.3);
        let gap = [0.36, 0.36, 0.60, 1.0, 1.7, 2.6][less];
        let rows = (long / gap) as i32;
        for j in 0..rows {
            let y = (j as f32 + 0.5) / rows as f32 * long;
            let wide = r0 * (1.0 - y / long);
            let step = 0.225 * gap / 0.36;
            let n = (wide * 2.0 / step).round().max(1.0) as i32;
            for i in 0..n {
                if d.f() < 0.012 {
                    continue;
                }
                let x = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * wide;
                let c = turn * (vec3(x, base, r0) + up * y + out * 0.035);
                let moss = (lump(vec2(x + k as f32 * 9.0, y) * 0.8, 75) - 0.48).max(0.0) * 1.8 + 0.2 * d.f();
                let t = Transform::from_translation(c).with_rotation(q * Quat::from_rotation_x(0.05 + 0.01 * d.s()) * Quat::from_rotation_z(0.03 * d.s()));
                tile(&mut w, t, long / rows as f32 + 0.09, wide / n as f32 * 1.02, [mat::TILE, mat::STONE_B, 0], [moss.min(0.7), 0.0], false);
            }
        }
        // lo spigolo, coi coppi a cavallo
        let ridge = turn * vec3(r0, 0.0, r0) + Vec3::Y * base;
        let end = Vec3::Y * (base + tip);
        let u = (end - ridge).normalize();
        let o = (turn * vec3(1.0, 0.0, 1.0)).normalize();
        let o = (o - u * o.dot(u)).normalize();
        let n = if less < 4 { 14 } else { 5 };
        for i in 0..n {
            let c = ridge.lerp(end, (i as f32 + 0.5) / n as f32) + o * 0.03;
            let t = Transform::from_translation(c).with_rotation(Quat::from_mat3(&Mat3::from_cols(u.cross(o), u, o)) * Quat::from_rotation_x(0.05));
            tile(&mut w, t, ridge.distance(end) / n as f32 + 0.08, 0.14, [mat::TILE, mat::STONE_B, 0], [0.4 * d.f(), 0.0], false);
        }
    }
    if near {
        // i solai, con la botola della scala
        for (k, y) in it.rims().into_iter().take(it.belts as usize).enumerate() {
            let r = half(y) - 0.68;
            let n = 14;
            for i in 0..n {
                let z = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * r;
                let wide = r / n as f32 - 0.004;
                let y = y + 0.05 + 0.006 * d.s();
                if (z - 1.0).abs() < 0.6 {
                    plank(&mut w, vec3(-r, y, z), vec3(0.4, y, z), Vec3::Y, wide, 0.03);
                } else {
                    plank(&mut w, vec3(-r, y, z), vec3(r, y, z), Vec3::Y, wide, 0.03);
                }
            }
            for x in [-1.2, -0.1, 0.45] {
                plank(&mut w, vec3(x, y - 0.06, -r), vec3(x, y - 0.06, r), Vec3::Y, 0.07, 0.08);
            }
            let _ = k;
        }
    }
    let lift = lift + HUNG;
    // il castello: trave, ceppo, ruota, e la campana
    let r = half(20.3 + lift) - 0.45;
    for z in [-1.3f32, 1.3] {
        plank(&mut w, vec3(-r, 20.34 + lift, z), vec3(r, 20.34 + lift, z), Vec3::Y, 0.13, 0.15);
    }
    plank(&mut w, vec3(0.0, 20.34 + lift, -1.3), vec3(0.0, 20.34 + lift, 1.3), Vec3::Y, 0.15, 0.15);
    for x in [-0.30, 0.30] {
        s.bx(vec3(x * 0.6, 20.26 + lift, 0.0), vec3(0.030, 0.26, 0.17), 0.006, mat::CAST);
    }
    let n = [40, 40, 28, 18, 12, 8][less];
    let shape = [(0.02, 0.0), (0.80, 0.0), (0.86, -0.04), (0.88, 0.02), (0.80, 0.16), (0.70, 0.34), (0.585, 0.66), (0.52, 1.04), (0.49, 1.36), (0.44, 1.56), (0.32, 1.69), (0.14, 1.74), (0.0, 1.75)];
    let bell: Vec<Vec2> = [vec2(0.0, 1.55), vec2(0.36, 1.48), vec2(0.44, 1.0), vec2(0.60, 0.40), vec2(0.78, -0.02)].into_iter().chain(shape.iter().skip(2).map(|(r, y)| vec2(*r, *y))).collect();
    s.turn(Vec3::Y * (18.32 + lift), &bell, (0.0, TAU), n, true, 0.0, mat::BRASS);
    for (y, r) in [(18.66, 0.700), (18.72, 0.676), (19.50, 0.522), (19.74, 0.482)] {
        let y = y + lift;
        s.rod(Vec3::Y * y, Vec3::Y * (y + 0.028), r + 0.012, n, mat::BRASS);
    }
    s.wire(&(0..=12).map(|i| { let a = PI * i as f32 / 12.0; vec3(a.cos() * 0.16, 20.05 + lift + a.sin() * 0.13, 0.0) }).collect::<Vec<_>>(), 0.045, 8, mat::BRASS);
    s.rod(vec3(0.0, 19.8 + lift, 0.0), vec3(0.05, 18.42 + lift, 0.03), 0.030, 8, mat::CAST);
    s.rod(vec3(0.05, 18.46 + lift, 0.03), vec3(0.054, 18.26 + lift, 0.034), 0.085, 12, mat::CAST);
    if it.spire > 0.0 {
        let top = eave + it.spire;
        // in cima: palla di rame, croce e galletto
        s.turn(Vec3::Y * top, &[vec2(0.0, 0.0), vec2(0.16, 0.0), vec2(0.10, 0.10), vec2(0.07, 0.16), vec2(0.15, 0.22), vec2(0.19, 0.32), vec2(0.15, 0.42), vec2(0.05, 0.48), vec2(0.0, 0.48)], (0.0, TAU), 18, true, 0.0, mat::BRASS);
        s.rod(vec3(0.0, top + 0.35, 0.0), vec3(0.0, top + 1.25, 0.0), 0.026, 8, mat::CAST);
        s.bx(vec3(0.0, top + 0.87, 0.0), vec3(0.24, 0.024, 0.024), 0.006, mat::CAST);
    }
    both(w, s)
}

// -------------------------------------------------------------------- fienile

pub fn barn(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let mut d = Dice(2301 + seed, 0);
    let it = Barn::of(seed);
    let (hx, hz, eave) = (it.hx(), it.hz, it.eave);
    let slope = |z: f32| it.slope(z);
    let (paint, own) = (skin(it.paint), seed % 9973 * 17);
    let (low, high) = it.lattice();
    // cotti diversi, e ogni tanto uno coperto di calce
    let brick = |d: &mut Dice| ([mat::PLASTER_B, mat::TILE, mat::STONE_B], if d.f() < 0.09 { [0.0, 0.60] } else { [0.75 * d.f(), 0.0] });
    // i pilastri di mattoni, a corsi incrociati, su un dado di pietra
    let big = [1.0f32, 1.0, 1.0, 2.0, 3.0, 6.0][less];
    for x in it.posts() {
        for e in [-1.0f32, 1.0] {
            let c = vec3(x, 0.0, e * hz);
            w.block(Transform::from_translation(c - Vec3::Y * 0.28), vec3(0.53, 0.62, 0.53), STONE, [0.5 * d.f(), 0.0], 3);
            let mut y = 0.34;
            let mut j = 0;
            while y < slope(hz) - 0.50 {
                let high = (0.165 * big).min(slope(hz) - 0.48 - y);
                for i in 0..3 {
                    for side in [-1.0f32, 1.0] {
                        let a = (i as f32 - 1.0) * 0.305;
                        let b = side * 0.23;
                        let v = if j % 2 == 0 { vec3(a, 0.0, b) } else { vec3(b, 0.0, a) };
                        let h = if j % 2 == 0 { vec3(0.148, high * 0.5 - 0.007, 0.224) } else { vec3(0.224, high * 0.5 - 0.007, 0.148) };
                        let (m, k) = brick(&mut d);
                        w.block(Transform::from_translation(c + v + vec3(0.004 * d.s(), y + high * 0.5, 0.004 * d.s())), h, m, k, d.1 as u32);
                    }
                }
                (y, j) = (y + high, j + 1);
            }
            w.block(Transform::from_translation(c + Vec3::Y * (slope(hz) - 0.42)), vec3(0.53, 0.07, 0.53), STONE, [0.4, 0.0], 9);
        }
    }
    // il muro dietro: intonacato sotto e sopra, in mezzo la gelosia
    let wall: &[bool] = if it.back == Back::Open { &[] } else { &[false, true] };
    let gap = Rect::new(-hx, low, hx, high);
    let gap = if it.back == Back::Lattice { &[gap][..] } else { &[] };
    for back in wall.iter().copied() {
        let face = Transform::from_xyz(0.0, 0.0, -hz + if back { -0.20 } else { 0.20 }).with_rotation(Quat::from_rotation_y(if back { PI } else { 0.0 }));
        if !back && less >= FAR {
            continue;
        }
        bent(&mut w, |p| (face * p, face.rotation), hx, |_| slope(hz) - 0.1, gap, (paint, mat::STONE_B), own + 271 + back as u32);
    }
    // i fianchi chiusi, fin sotto il tetto
    for (k, e) in [-1.0f32, 1.0].into_iter().enumerate().filter(|(k, _)| it.shut[*k]) {
        for out in [true, false] {
            if !out && less >= FAR {
                continue;
            }
            let turn = if out { e } else { -e } * PI * 0.5;
            let face = Transform::from_xyz(e * (hx + if out { 0.20 } else { -0.20 }), 0.0, 0.0).with_rotation(Quat::from_rotation_y(turn));
            bent(&mut w, |p| (face * p, face.rotation), hz, |x| slope(x) - 0.06, &[], (paint, mat::STONE_B), own + 281 + k as u32 * 2 + out as u32);
        }
    }
    if it.back == Back::Lattice {
        for y in [low, high] {
            let n = (hx * 2.67).round() as i32;
            for k in 0..n {
                let x = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * hx;
                w.block(Transform::from_xyz(x, y, -hz), vec3(hx / n as f32 - 0.004, 0.045, 0.235), STONE, [0.5 * d.f(), 0.0], 20 + k as u32);
            }
        }
        if less < 4 {
            for j in 0..((high - low) / 0.4).round() as i32 {
                let y = low + 0.4 * j as f32;
                for k in 0..(hx * 5.0).round() as i32 {
                    let x = -hx + 0.4 * (k as f32 + 0.5);
                    // un filare pieno, poi mattoni di testa uno sì e uno no
                    let (m, i) = brick(&mut d);
                    if j > 0 {
                        w.block(Transform::from_xyz(x + 0.2 * (j % 2) as f32, y, -hz), vec3(0.195, 0.085, 0.19), m, i, d.1 as u32);
                    }
                    if d.f() > 0.03 {
                        w.block(Transform::from_xyz(x + 0.2, y + 0.2, -hz), vec3(0.092, 0.110, 0.185), m, i, d.1 as u32);
                    }
                }
            }
        } else {
            w.slab(Transform::from_xyz(0.0, (low + high) * 0.5, -hz), vec3(hx, (high - low) * 0.5, 0.18), [mat::PLASTER_B, mat::DARK, 0], [0.4, 0.0]);
        }
    }
    // l'ossatura: ritti in mezzo, catene, banchine, puntoni e saette
    for x in it.posts() {
        plank(&mut w, vec3(x, -0.9, 0.0), vec3(x, slope(0.0) - 0.15, 0.0), Vec3::Z, 0.14, 0.14);
        plank(&mut w, vec3(x, eave - 0.312, -hz - 0.1), vec3(x, eave - 0.312, hz + 0.1), Vec3::Y, 0.12, 0.16);
        for e in [-1.0f32, 1.0] {
            plank(&mut w, vec3(x, slope(hz) - 0.18, e * hz), vec3(x, slope(0.0) - 0.20, 0.0), Vec3::Y, 0.10, 0.12);
            plank(&mut w, vec3(x, eave - 1.112, e * 0.12), vec3(x, eave - 0.392, e * 0.85), Vec3::X, 0.07, 0.07);
            for f in [-1.0f32, 1.0] {
                if (x + f).abs() < hx {
                    plank(&mut w, vec3(x + 0.12 * f, it.ridge() - 1.2, 0.0), vec3(x + 0.85 * f, slope(0.0) - 0.28, 0.0), Vec3::Z, 0.06, 0.06);
                }
            }
            s.bx(vec3(x, eave - 0.312, e * hz), vec3(0.135, 0.175, 0.05), 0.008, mat::CAST);
        }
    }
    for e in [-1.0f32, 1.0] {
        plank(&mut w, vec3(-hx - 0.3, eave - 0.362, e * hz), vec3(0.1, eave - 0.362, e * hz), Vec3::Y, 0.14, 0.14);
        plank(&mut w, vec3(-0.1, eave - 0.372, e * hz), vec3(hx + 0.3, eave - 0.362, e * hz), Vec3::Y, 0.14, 0.14);
    }
    let torn = if seed == 0 { vec2(-3.4, 2.2) } else { vec2(d.s() * (hx - 1.0), d.s() * hz * 0.7) };
    let hole = |p: Vec2| (p - torn).length() - 1.3 + 1.0 * (lump(p * 1.3, 76) - 0.5) > 0.0;
    roof(&mut w, (hx + 0.2, hz + 0.05), (slope(hz) + 0.02, it.ridge(), it.pitch), &mut d, hole);

    // il mucchio di fieno, con la forca piantata
    let (mid, half) = it.hay;
    let heap = |x: f32, z: f32| {
        let h = it.heap(x, z);
        // il bordo frana invece di finire a coltello
        let edge = (half - (x - mid).abs()).min(0.3 - z).max(0.0);
        h * (1.0 - (-edge * 3.2).exp()) + 0.10 * (lump(vec2(x, z) * 3.4, 8) - 0.5) + 0.05 * (lump(vec2(x, z) * 11.0, 9) - 0.5)
    };
    let n = [56, 56, 30, 16, 10, 6][less];
    super::grid(&mut w, uvec2(n, n * 2 / 3), |q| {
        let (x, z) = (mid + half - 2.0 * half * q.x, 0.22 - hz + (hz + 0.08) * q.y);
        vec3(x, heap(x, z), z)
    }, false, 0.4, |p| ([mat::HAY, mat::LEAF_C, 0], [0.4 * lump(p.xz() * 2.0, 10), 0.0]));
    for _ in 0..[1500, 900, 260, 0, 0, 0][less] {
        let (x, z) = (mid + half * d.s(), 0.25 - hz * 0.5 + (hz * 0.5 + 0.05) * d.s());
        let dir = (d.way() + vec3(0.0, 0.35, 0.3)).normalize();
        w.leaf(vec3(x, heap(x, z) - 0.02, z), dir, d.way(), 0.14 + 0.24 * d.f(), 0.007, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.5);
    }
    let foot = vec3(mid + half * 0.36, heap(mid + half * 0.36, -0.7) - 0.15, -0.7);
    let top = foot + vec3(0.42, 1.55, 0.30);
    s.rod(foot + (top - foot) * 0.22, top, 0.020, 8, mat::WOOD);
    for x in [-0.09f32, 0.0, 0.09] {
        s.wire(&[foot + (top - foot) * 0.22, foot + vec3(x + 0.05, 0.22, 0.02), foot + vec3(x, 0.0, 0.0)], 0.008, 6, mat::CAST);
    }
    both(w, s)
}
