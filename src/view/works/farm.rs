//! La fattoria: silos di lamiera ondulata, elevatore a traliccio e mietitrebbia. Stesse misure di `places.rs`.
use super::super::real::{Dice, FAR, Work};
use super::super::smith::Smith;
use super::{both, clip, grid, way};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Quanto manca allo squarcio del silo scoppiato: sopra zero la lamiera non c'è più.
fn burst(p: Vec3) -> f32 {
    let e = (p - vec3(0.2, 2.0, 2.5)) / vec3(1.5, 2.6, 1.6);
    let rag = 0.7 * (lump(vec2(p.x, p.y) * 1.8, 41) - 0.5) + 0.35 * (lump(vec2(p.x, p.y) * 6.0, 42) - 0.5);
    -((e.length() - 1.0) * 1.5 + rag)
}

pub fn silo(seed: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let open = seed == 1;
    let r = 2.45;
    // sei anelli di lamiera ondulata, ognuno infilato sotto quello di sopra
    let (n, per) = ([64, 64, 40, 24, 16, 12][less], [28, 28, 14, 7, 2, 1][less]);
    let from = w.b.idx.len();
    for k in 0..6 {
        let y0 = 0.2 + k as f32 * 9.8 / 6.0;
        let wall = |inner: bool| {
            move |q: Vec2| {
                let y = y0 + q.y * (9.8 / 6.0 + 0.03);
                let a = q.x * TAU;
                let wave = if less < 4 { 0.022 * (q.y * TAU * 7.0).cos() } else { 0.0 };
                let dent = 0.05 * (lump(vec2(a * 2.0, y * 0.8), 61 + seed) - 0.5) + 0.010 * (1.0 - q.y);
                let mut p = way(a) * (r + wave + dent - if inner { 0.02 } else { 0.0 }) + Vec3::Y * y;
                if open {
                    // il grano ha spinto in fuori gli orli dello strappo
                    let near = (1.0 + burst(p) / 0.75).clamp(0.0, 1.0);
                    p += (way(a) + Vec3::Z * 0.3) * 0.34 * near * near;
                }
                p
            }
        };
        let skin = |p: Vec3| {
            let paint = if (6.6..7.7).contains(&p.y) { 1.0 } else { 0.0 };
            let chip = ((lump(vec2(p.x + p.z, p.y) * 1.6, 43 + seed) - 0.30) * 5.0).clamp(0.0, 1.0);
            ([mat::IRON, mat::PAINT, 0], [paint * chip, 0.0])
        };
        grid(&mut w, uvec2(n, per), wall(false), true, 0.02, skin);
        if open && less < FAR {
            grid(&mut w, uvec2(n, per), wall(true), false, 0.02, |_| ([mat::IRON, mat::PAINT, 0], [0.0; 2]));
        }
        // la cucitura fra un anello e l'altro
        if k > 0 && less < FAR {
            for j in 0..48 {
                let a = (j as f32 + 0.5) * TAU / 48.0;
                let c = way(a) * (r + 0.03) + Vec3::Y * (y0 + 0.015);
                if !open || burst(c) < -0.3 {
                    s.rod(c, c + way(a) * 0.022, 0.018, 6, mat::CAST);
                }
            }
        }
    }
    if open {
        clip(&mut w, from, burst);
    }
    // ritti a omega, coi bulloni a coppie
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        if open && a.sin() > 0.6 {
            continue;
        }
        s.within(Transform::from_translation(way(a) * (r + 0.05)).with_rotation(Quat::from_rotation_y(PI * 0.5 - a)), |s| {
            s.bx(vec3(0.0, 5.12, 0.03), vec3(0.055, 4.95, 0.045), 0.010, mat::IRON);
            for e in [-0.095, 0.095] {
                s.bx(vec3(e, 5.12, 0.0), vec3(0.045, 4.95, 0.012), 0.004, mat::IRON);
                if less < 2 {
                    (0..20).for_each(|j| s.rod(vec3(e, 0.4 + 0.49 * j as f32, 0.01), vec3(e, 0.4 + 0.49 * j as f32, 0.034), 0.017, 6, mat::CAST));
                }
            }
        });
    }
    // zoccolo di cemento e tirafondi
    let foot = [vec2(0.0, -0.4), vec2(2.75, -0.4), vec2(2.75, 0.44), vec2(2.69, 0.50), vec2(0.0, 0.50)];
    s.turn(Vec3::ZERO, &foot, (0.0, TAU), [40, 40, 28, 20, 14, 10][less], true, 0.0, mat::CONCRETE);
    // il tetto a spicchi, con le nervature e la gronda
    let sides = [32, 32, 32, 16, 16, 8][less];
    let hat = [vec2(2.72, 9.84), vec2(2.72, 9.92), vec2(0.42, 11.42), vec2(0.42, 11.38), vec2(2.60, 9.86), vec2(2.72, 9.84)];
    s.turn(Vec3::ZERO, &hat, (0.0, TAU), sides, false, 0.0, mat::IRON);
    if less < 4 {
        for k in 0..16 {
            let u = way(k as f32 * TAU / 16.0);
            s.rod(u * 2.70 + Vec3::Y * 9.95, u * 0.42 + Vec3::Y * 11.44, 0.028, 6, mat::IRON);
        }
    }
    // il boccaporto col suo volantino
    s.turn(Vec3::Y * 11.3, &[vec2(0.44, 0.0), vec2(0.44, 0.24), vec2(0.52, 0.24), vec2(0.52, 0.31), vec2(0.20, 0.38), vec2(0.0, 0.38)], (0.0, TAU), 20, true, 0.0, mat::IRON);
    // la scaletta: due correnti, pioli, zanche nel muro
    for x in [-0.28, 0.28] {
        s.bx(vec3(x, 5.1, -2.74), vec3(0.012, 4.9, 0.035), 0.004, mat::CAST);
        (0..5).for_each(|k| s.rod(vec3(x, 1.0 + 2.0 * k as f32, -2.74), vec3(x, 1.0 + 2.0 * k as f32, -2.40), 0.016, 6, mat::CAST));
    }
    if less < 4 {
        (0..29).for_each(|k| s.rod(vec3(-0.28, 0.55 + 0.33 * k as f32, -2.74), vec3(0.28, 0.55 + 0.33 * k as f32, -2.74), 0.015, 6, mat::CAST));
    }
    // il portello di scarico, dalla parte della scaletta
    s.within(Transform::from_translation(way(-0.9) * (r + 0.02) + Vec3::Y * 1.25).with_rotation(Quat::from_rotation_y(PI * 0.5 + 0.9)), |s| {
        s.bx(Vec3::ZERO, vec3(0.36, 0.46, 0.06), 0.012, mat::CAST);
        s.bx(Vec3::Z * 0.05, vec3(0.29, 0.39, 0.035), 0.02, mat::PAINT);
        for y in [-0.24, 0.24] {
            s.rod(vec3(-0.33, y - 0.07, 0.08), vec3(-0.33, y + 0.07, 0.08), 0.022, 8, mat::CAST);
            s.bx(vec3(-0.12, y, 0.09), vec3(0.22, 0.03, 0.008), 0.003, mat::CAST);
        }
        s.rod(vec3(0.22, 0.0, 0.08), vec3(0.22, 0.0, 0.13), 0.02, 8, mat::CAST);
        s.rod(vec3(0.22, -0.13, 0.13), vec3(0.22, 0.04, 0.13), 0.014, 8, mat::CAST);
    });
    if open {
        spill(&mut w);
    }
    both(w, s)
}
/// Il grano uscito dal silo: un cono che scivola fuori dallo squarcio.
fn spill(w: &mut Work) {
    let high = |x: f32, z: f32| {
        let h = 4.6 - 1.05 * (z + 1.6).max(0.0).powf(0.92) + 0.25 * (lump(vec2(x, z) * 1.4, 45) - 0.5);
        // colate: il mucchio cala verso i lati e fa rughe in discesa
        let side = if z < 2.0 { 0.0 } else { (x.abs() - 0.7 - 0.36 * (z - 2.0)).max(0.0) };
        h - 0.8 * side + 0.05 * (lump(vec2(x * 4.0, z * 1.2), 46) - 0.5) + 0.02 * (lump(vec2(x, z) * 11.0, 47) - 0.5)
    };
    let from = w.b.idx.len();
    let n = [64, 64, 36, 20, 12, 8][w.less];
    grid(w, uvec2(n, n * 3 / 2), |q| {
        let (x, z) = (3.0 - 6.0 * q.x, -2.3 + 7.8 * q.y);
        vec3(x, high(x, z), z)
    }, false, 0.3, |_| ([mat::HAY, 0, 0], [0.0; 2]));
    clip(w, from, |p| (if p.z < 2.0 { vec2(p.x, p.z).length() - 2.36 } else { p.x.abs() - 1.55 - 0.42 * (p.z - 2.0) }).max(-0.15 - p.y));
    let mut d = Dice(77, 0);
    for _ in 0..[900, 500, 160, 0, 0, 0][w.less] {
        let z = 1.6 + 3.7 * d.f();
        let x = d.s() * (1.4 + 0.4 * (z - 2.0));
        let dir = (d.way() + Vec3::Y * 0.3).normalize();
        w.leaf(vec3(x, high(x, z).max(-0.05), z), dir, d.way(), 0.05 + 0.13 * d.f(), 0.008, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.5);
    }
}

pub fn elevator(less: usize) -> Mesh {
    let mut s = Smith::default();
    // quattro angolari, fasce e croci di piatto, piastre agli incroci
    for k in 0..4 {
        let turn = Transform::from_rotation(Quat::from_rotation_y(k as f32 * PI * 0.5));
        s.within(turn, |s| {
            s.bx(vec3(0.95, 7.0, 1.09), vec3(0.14, 7.2, 0.012), 0.004, mat::PAINT);
            s.bx(vec3(1.09, 7.0, 0.95), vec3(0.012, 7.2, 0.14), 0.004, mat::PAINT);
            s.bx(vec3(0.95, 0.23, 0.95), vec3(0.24, 0.02, 0.24), 0.006, mat::CAST);
            for j in 0..7 {
                let y = j as f32 * 2.0;
                if j > 0 {
                    s.bx(vec3(0.0, y, 1.07), vec3(0.95, 0.055, 0.010), 0.004, mat::PAINT);
                    s.bx(vec3(0.0, y + 0.05, 1.03), vec3(0.95, 0.010, 0.045), 0.004, mat::PAINT);
                }
                for e in [-1.0f32, 1.0] {
                    let (a, b) = (vec3(-0.93 * e, y + 0.1, 0.0), vec3(0.93 * e, y + 1.9, 0.0));
                    let long = a.distance(b) * 0.5;
                    let lean = Transform::from_translation((a + b) * 0.5 + Vec3::Z * (1.055 + 0.012 * e)).with_rotation(Quat::from_rotation_z(-e * (1.86f32 / 1.8).atan()));
                    if e < 0.0 || less < 4 {
                        s.within(lean, |s| s.bx(Vec3::ZERO, vec3(0.045, long, 0.006), 0.003, mat::PAINT));
                    }
                    if less < FAR {
                        s.bx(vec3(0.84 * e, y, 1.082), vec3(0.14, 0.13, 0.007), 0.003, mat::PAINT);
                        for (x, v) in [(0.74, -0.06), (0.74, 0.06), (0.92, -0.06), (0.92, 0.06)] {
                            s.rod(vec3(x * e, y + v, 1.085), vec3(x * e, y + v, 1.108), 0.020, 6, mat::CAST);
                        }
                    }
                }
                if less < 2 && k == 1 {
                    // si sale di qua
                    (0..5).for_each(|i| s.rod(vec3(-0.55, y + 0.4 * i as f32 + 0.2, 1.10), vec3(-0.15, y + 0.4 * i as f32 + 0.2, 1.10), 0.013, 6, mat::CAST));
                }
            }
        });
    }
    // le due canne in cui salgono e scendono le tazze, a tronconi flangiati
    for x in [-0.21, 0.21] {
        s.bx(vec3(x, 6.9, 0.0), vec3(0.17, 7.1, 0.34), 0.012, mat::IRON);
        for j in 0..7 {
            s.bx(vec3(x, 1.0 + 2.0 * j as f32, 0.0), vec3(0.205, 0.035, 0.375), 0.006, mat::CAST);
        }
    }
    // il piede e la testa: cassa di lamiera col tetto tondo, puleggia e motore
    s.bx(vec3(0.0, 0.62, 0.0), vec3(0.62, 0.42, 0.46), 0.03, mat::PAINT);
    s.bx(vec3(0.0, 13.95, 0.0), vec3(1.12, 0.22, 1.12), 0.02, mat::CAST);
    let dome: Vec<Vec2> = [vec2(1.10, 14.1)].into_iter().chain((0..=10).map(|i| { let a = PI * i as f32 / 10.0; vec2(a.cos() * 1.10, 14.55 + a.sin() * 0.58) })).chain([vec2(-1.10, 14.1)]).collect();
    s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &dome, (-0.72, 0.72), Vec2::ZERO, mat::PAINT);
    for z in [-0.735, 0.735] {
        let axis = Quat::from_rotation_x(PI * 0.5 * f32::signum(z));
        s.within(Transform::from_xyz(0.0, 14.5, z).with_rotation(axis), |s| s.turn(Vec3::ZERO, &[vec2(0.0, 0.0), vec2(0.34, 0.0), vec2(0.34, 0.05), vec2(0.14, 0.08), vec2(0.12, 0.20), vec2(0.0, 0.20)], (0.0, TAU), 18, true, 0.0, mat::CAST));
    }
    s.within(Transform::from_xyz(-0.60, 14.22, 1.0).with_rotation(Quat::from_rotation_z(-PI * 0.5)), |s| {
        s.turn(Vec3::ZERO, &[vec2(0.0, 0.0), vec2(0.16, 0.0), vec2(0.19, 0.04), vec2(0.19, 0.50), vec2(0.15, 0.56), vec2(0.0, 0.56)], (0.0, TAU), 16, true, 0.0, mat::CAST);
    });
    // i tubi di scarico: tronconi con le flange, fascette, e un gomito sopra il boccaporto
    for x in [-5.4f32, 0.0, 5.4] {
        let (a, b) = (vec3(x * 0.12, 13.9, 0.8), vec3(x, 11.9, 5.0));
        s.rod(a, b, 0.20, 16, mat::PAINT);
        let u = (b - a).normalize();
        let n = 4;
        for k in 0..=n {
            let c = a.lerp(b, k as f32 / n as f32);
            s.rod(c - u * 0.035, c + u * 0.035, 0.255, 16, mat::CAST);
        }
        s.rod(b + Vec3::Y * 0.10, vec3(x, 11.60, 5.0), 0.225, 16, mat::PAINT);
        s.rod(vec3(x, 11.66, 5.0), vec3(x, 11.60, 5.0), 0.29, 16, mat::CAST);
        if x != 0.0 && less < 4 {
            // tiranti: senza, cadrebbero
            s.rod(vec3(x * 0.14, 14.9, 0.6), a.lerp(b, 0.62) + Vec3::Y * 0.22, 0.012, 6, mat::CAST);
        }
    }
    s.bx(vec3(0.0, -0.1, 0.0), vec3(1.3, 0.3, 1.3), 0.04, mat::CONCRETE);
    s.done()
}

// ---------------------------------------------------------------- mietitrebbia

pub fn harvester(less: usize) -> Mesh {
    let mut w = Work::at(less);
    let mut s = Smith::default();
    let near = less < FAR;
    let top = |z: f32| 3.40 + 0.35 * (z + 1.6).min(0.0);
    let rip = |p: Vec3| {
        let e = (p - vec3(1.5, 2.5, -1.6)) / vec3(0.9, 0.75, 1.25);
        -((e.length() - 1.0) * 0.8 + 0.35 * (lump(vec2(p.z, p.y) * 2.2, 51) - 0.5) + 0.16 * (lump(vec2(p.z, p.y) * 7.0, 52) - 0.5))
    };
    // i fianchi: quattro pannelli stampati per parte, con le nervature; a destra uno strappo con gli orli in fuori
    let bays = 4;
    let n = [[22, 20], [22, 20], [12, 10], [6, 5], [3, 2], [2, 1]][less];
    for e in [-1.0f32, 1.0] {
        let from = w.b.idx.len();
        for k in 0..bays {
            let (z0, z1) = (-3.88 + 1.445 * k as f32, -3.88 + 1.445 * (k + 1) as f32 - 0.02);
            for inner in [false, true] {
                if inner && !near {
                    continue;
                }
                let at = |q: Vec2| {
                    let z = z0 + (z1 - z0) * q.x;
                    let y = 1.32 + (top(z) - 1.36) * q.y;
                    let edge = q.x.min(1.0 - q.x).min(q.y.min(1.0 - q.y) * 1.4);
                    let lip = 0.035 * (1.0 - edge / 0.03).clamp(0.0, 1.0);
                    let rib = 0.022 * (1.0 - ((q.y * 4.0 - 0.5).rem_euclid(1.0) - 0.5).abs() / 0.13).clamp(0.0, 1.0) * ((edge - 0.10) * 20.0).clamp(0.0, 1.0);
                    let dent = 0.05 * (lump(vec2(z, y) * 1.4 + e, 57) - 0.6).max(0.0) * 2.0;
                    let mut p = vec3(e * (1.45 - lip + rib - dent - if inner { 0.015 } else { 0.0 }), y, z);
                    if e > 0.0 {
                        let near = (1.0 + rip(p) / 0.5).clamp(0.0, 1.0);
                        p.x += 0.24 * near * near;
                    }
                    p
                };
                grid(&mut w, uvec2(n[0], n[1]), at, (e > 0.0) != inner, 0.015, |_| (if inner { [mat::IRON, 0, 0] } else { [mat::PAINT, 0, 0] }, [0.0; 2]));
            }
        }
        if e > 0.0 {
            clip(&mut w, from, rip);
        }
    }
    // tetto, dorso e fondo della cassa
    let side: Vec<Vec2> = vec![vec2(-3.90, top(-3.9)), vec2(-1.6, 3.40), vec2(1.90, 3.40)];
    for v in side.windows(2) {
        let (c, d) = ((v[0] + v[1]) * 0.5, v[1] - v[0]);
        let t = Transform::from_xyz(0.0, c.y, c.x).with_rotation(Quat::from_rotation_x(-(d.y / d.x).atan()));
        s.within(t, |s| {
            s.bx(Vec3::ZERO, vec3(1.47, 0.02, d.length() * 0.5), 0.008, mat::PAINT);
            let m = (d.length() / 0.72) as i32;
            (0..m).for_each(|k| s.bx(vec3(0.0, 0.025, ((k as f32 + 0.5) / m as f32 - 0.5) * d.length()), vec3(1.42, 0.022, 0.035), 0.008, mat::PAINT));
        });
    }
    s.bx(vec3(0.0, 2.36, 1.88), vec3(1.44, 1.03, 0.02), 0.01, mat::PAINT);
    // il cofano dietro è aperto in basso: paglia che esce
    s.bx(vec3(0.0, 2.28, -3.90), vec3(1.45, 0.34, 0.025), 0.01, mat::PAINT);
    for x in [-1.0, 0.0, 1.0] {
        s.bx(vec3(x, 1.62, -3.88), vec3(0.03, 0.34, 0.03), 0.005, mat::CAST);
    }
    if near {
        let mut d = Dice(59, 0);
        for _ in 0..[500, 300, 120, 0, 0, 0][less] {
            let p = vec3(d.s() * 1.3, 1.30 + 0.55 * d.f() * d.f(), -3.75 - 0.22 * d.f());
            w.leaf(p, (vec3(d.s() * 0.6, -0.9, -0.6 * d.f()) + d.way() * 0.3).normalize(), d.way(), 0.20 + 0.30 * d.f(), 0.008, Vec3::Y, [mat::HAY, 0, 0], 0.0, 0.5);
        }
    }
    // il telaio: due longheroni e le traverse
    for e in [-1.0f32, 1.0] {
        s.bx(vec3(e * 0.9, 1.32, -1.0), vec3(0.06, 0.13, 2.85), 0.012, mat::CAST);
        for y in [-0.125, 0.125] {
            s.bx(vec3(e * 0.9, 1.32 + y, -1.0), vec3(0.12, 0.014, 2.85), 0.004, mat::CAST);
        }
    }
    for z in [-3.6, -2.2, -0.6, 0.4, 1.6] {
        s.bx(vec3(0.0, 1.30, z), vec3(1.40, 0.07, 0.05), 0.01, mat::CAST);
    }
    if near {
        // dallo squarcio si vede il battitore: tamburo, dischi e spranghe rigate
        s.rod(vec3(-1.35, 2.3, -1.5), vec3(1.35, 2.3, -1.5), 0.07, 12, mat::STEEL);
        s.rod(vec3(-1.15, 2.3, -1.5), vec3(1.15, 2.3, -1.5), 0.40, 20, mat::CAST);
        for x in [-1.1, -0.55, 0.0, 0.55, 1.1] {
            s.rod(vec3(x - 0.02, 2.3, -1.5), vec3(x + 0.02, 2.3, -1.5), 0.56, 24, mat::CAST);
        }
        for k in 0..8 {
            let t = Transform::from_xyz(0.0, 2.3, -1.5) * Transform::from_rotation(Quat::from_rotation_x(k as f32 * TAU / 8.0));
            s.within(t, |s| {
                s.bx(Vec3::Y * 0.59, vec3(1.15, 0.035, 0.05), 0.010, mat::STEEL);
                (0..18).for_each(|j| s.bx(vec3(-1.1 + 0.129 * j as f32, 0.625, 0.0), vec3(0.022, 0.018, 0.05), 0.005, mat::STEEL));
            });
        }
        for (y, z) in [(1.75, -2.6), (2.75, -2.5), (1.8, -0.4)] {
            s.rod(vec3(-1.38, y, z), vec3(1.38, y, z), 0.11, 12, mat::CAST);
        }
    }
    belts(&mut s, near);
    cabin(&mut w, &mut s, less);
    for e in [-1.0f32, 1.0] {
        wheel(&mut s, vec3(e * 1.78, 1.05, 1.0), 1.05, 0.40, e, less);
        wheel(&mut s, vec3(e * 1.78, 0.62, -3.0), 0.62, 0.24, e, less);
        s.rod(vec3(e * 0.6, 1.05, 1.0), vec3(e * 1.6, 1.05, 1.0), 0.13, 12, mat::CAST);
        s.rod(vec3(e * 0.6, 0.62, -3.0), vec3(e * 1.7, 0.62, -3.0), 0.09, 12, mat::CAST);
        s.bx(vec3(e * 0.7, 1.05, -3.0), vec3(0.07, 0.42, 0.10), 0.02, mat::CAST);
        s.bx(vec3(e * 0.8, 1.16, 1.0), vec3(0.16, 0.24, 0.24), 0.04, mat::CAST);
    }
    // scarico del motore e tubo del grano, girato in fuori
    s.rod(vec3(0.9, 3.38, -0.6), vec3(0.9, 4.05, -0.6), 0.10, 14, mat::CAST);
    s.rod(vec3(0.9, 4.0, -0.6), vec3(0.9, 4.52, -0.64), 0.060, 12, mat::IRON);
    let pipe = [vec3(-1.0, 3.2, -1.6), vec3(-1.0, 3.9, -1.64), vec3(-1.12, 4.26, -1.72), vec3(-1.45, 4.42, -1.92), vec3(-3.3, 4.5, -3.2)];
    s.wire(&pipe, 0.19, if near { 16 } else { 8 }, mat::PAINT);
    for (c, u) in [(pipe[1], Vec3::Y), (vec3(-2.0, 4.44, -2.30), (pipe[4] - pipe[3]).normalize()), (pipe[4], (pipe[4] - pipe[3]).normalize())] {
        s.rod(c - u * 0.03, c + u * 0.03, 0.235, 16, mat::CAST);
    }
    header(&mut s, less);
    both(w, s)
}
/// Pulegge e cinghie sul fianco sinistro, con una cinghia saltata.
fn belts(s: &mut Smith, near: bool) {
    let x = -1.53;
    let list = [(vec2(2.30, -1.5), 0.42f32), (vec2(1.75, -2.6), 0.20), (vec2(2.75, -2.5), 0.28), (vec2(1.80, -0.4), 0.24), (vec2(2.80, 0.1), 0.16)];
    for (c, r) in list {
        s.within(Transform::from_xyz(x + 0.07, c.x, c.y).with_rotation(Quat::from_rotation_z(PI * 0.5)), |s| {
            let n = if near { 26 } else { 12 };
            s.turn(Vec3::ZERO, &[vec2(0.0, 0.0), vec2(r, 0.0), vec2(r, 0.02), vec2(r - 0.03, 0.05), vec2(r, 0.08), vec2(r, 0.10), vec2(r - 0.035, 0.10), vec2(r - 0.05, 0.06), vec2(0.07, 0.06), vec2(0.06, 0.13), vec2(0.0, 0.13)], (0.0, TAU), n, true, 0.0, mat::CAST);
        });
    }
    if !near {
        return;
    }
    // la cinghia gira attorno a due pulegge
    for (a, b, off) in [(0usize, 1usize, 0.0f32), (0, 3, 0.03)] {
        let ((ca, ra), (cb, rb)) = (list[a], list[b]);
        let u = (cb - ca).normalize();
        let turn = u.to_angle();
        let lean = ((ra - rb) / ca.distance(cb)).acos();
        let mut path = vec![];
        for i in 0..=14 {
            let t = turn + lean + (TAU - 2.0 * lean) * i as f32 / 14.0;
            let p = ca + Vec2::from_angle(t) * ra;
            path.push(vec3(x - off, p.x, p.y));
        }
        for i in 0..=10 {
            let t = turn - lean + 2.0 * lean * i as f32 / 10.0;
            let p = cb + Vec2::from_angle(t) * rb;
            path.push(vec3(x - off, p.x, p.y));
        }
        path.push(path[0]);
        s.wire(&path, 0.018, 6, mat::LEATHER);
    }
    // questa pende
    let hang: Vec<Vec3> = (0..=16).map(|i| { let t = i as f32 / 16.0; vec3(x - 0.02 - 0.05 * (t * PI).sin(), 3.02 - 1.35 * (t * PI).sin() + 0.02 * t, -2.70 + 0.42 * t) }).collect();
    s.wire(&hang, 0.018, 6, mat::LEATHER);
}
fn cabin(w: &mut Work, s: &mut Smith, less: usize) {
    let c = vec3(0.0, 4.05, 1.15);
    for (e, f) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        s.bx(c + vec3(e * 0.90, 0.02, f * 0.75), vec3(0.05, 0.74, 0.05), 0.014, mat::PAINT);
    }
    for y in [-0.42, 0.66] {
        for e in [-1.0f32, 1.0] {
            s.bx(c + vec3(e * 0.90, y, 0.0), vec3(0.045, 0.045, 0.76), 0.012, mat::PAINT);
            s.bx(c + vec3(0.0, y, e * 0.75), vec3(0.90, 0.045, 0.045), 0.012, mat::PAINT);
        }
    }
    for e in [-1.0f32, 1.0] {
        s.bx(c + vec3(e * 0.90, -0.56, 0.0), vec3(0.03, 0.13, 0.74), 0.01, mat::PAINT);
        s.bx(c + vec3(0.0, -0.56, e * 0.75), vec3(0.88, 0.13, 0.03), 0.01, mat::PAINT);
    }
    s.bx(c + vec3(0.0, 0.79, 0.05), vec3(1.07, 0.075, 0.96), 0.05, mat::PAINT);
    s.bx(c + vec3(0.0, 0.88, 0.0), vec3(0.70, 0.04, 0.62), 0.03, mat::PAINT);
    s.bx(c + vec3(0.0, -0.68, 0.0), vec3(0.95, 0.05, 0.80), 0.02, mat::CAST);
    // i fari sotto la visiera
    for x in [-0.78, -0.52, 0.52, 0.78] {
        s.rod(c + vec3(x, 0.76, 0.98), c + vec3(x, 0.76, 1.03), 0.075, 14, mat::CAST);
        s.rod(c + vec3(x, 0.76, 1.03), c + vec3(x, 0.76, 1.036), 0.060, 14, mat::GLASS);
    }
    if less < FAR {
        s.bx(c + vec3(0.0, -0.30, -0.22), vec3(0.27, 0.07, 0.27), 0.04, mat::LEATHER);
        s.bx(c + vec3(0.0, 0.05, -0.48), vec3(0.26, 0.34, 0.06), 0.04, mat::LEATHER);
        s.rod(c + vec3(0.0, -0.66, -0.22), c + vec3(0.0, -0.36, -0.22), 0.05, 10, mat::CAST);
        // piantone e volante
        let hub = c + vec3(0.0, 0.02, 0.36);
        s.rod(c + vec3(0.0, -0.64, 0.60), hub, 0.028, 10, mat::CAST);
        let t = Transform::from_translation(hub).with_rotation(Quat::from_rotation_x(0.35));
        s.within(t, |s| {
            s.wire(&(0..=24).map(|i| way(i as f32 / 24.0 * TAU) * 0.20).collect::<Vec<_>>(), 0.014, 8, mat::DARK);
            (0..3).for_each(|i| s.rod(Vec3::ZERO, way(i as f32 * TAU / 3.0 + 0.5) * 0.20, 0.010, 6, mat::STEEL));
        });
        // la scaletta per salire, sul fianco sinistro
        for z in [0.62, 1.04] {
            s.rod(vec3(-1.62, 2.55, z), vec3(-1.18, 3.42, z), 0.018, 8, mat::CAST);
        }
        for k in 0..3 {
            let t = (k as f32 + 0.5) / 3.0;
            s.bx(vec3(-1.62 + 0.44 * t, 2.55 + 0.87 * t, 0.83), vec3(0.07, 0.012, 0.21), 0.004, mat::CAST);
        }
        // tergicristallo e specchio
        s.rod(c + vec3(0.1, -0.40, 0.80), c + vec3(-0.35, 0.22, 0.80), 0.010, 6, mat::DARK);
        s.rod(c + vec3(-0.94, 0.5, 0.74), c + vec3(-1.16, 0.45, 0.86), 0.012, 6, mat::CAST);
        s.bx(c + vec3(-1.17, 0.28, 0.87), vec3(0.085, 0.16, 0.018), 0.012, mat::CAST);
    }
    // i vetri: davanti ne resta una corona di schegge
    for (k, turn) in [0.0f32, 0.5, 1.0, 1.5].into_iter().enumerate() {
        let q = Quat::from_rotation_y(turn * PI);
        let (half, far) = if k % 2 == 0 { (0.85, 0.75) } else { (0.70, 0.90) };
        let from = w.b.idx.len();
        for side in [true, false] {
            grid(w, uvec2(14, 10), |p| c + q * vec3((p.x * 2.0 - 1.0) * half, -0.38 + p.y, far + if side { 0.004 } else { -0.004 }), !side, 0.01, |_| ([mat::GLASS, 0, 0], [0.0; 2]));
        }
        if k == 0 {
            let hit = vec2(0.28, 0.12);
            clip(w, from, |p| {
                let v = vec2(p.x - c.x, p.y - c.y) - hit;
                // punte: il raggio salta da una scheggia all'altra
                let a = (v.to_angle() / TAU + 0.5) * 11.0;
                let tooth = ((a.fract() - 0.5).abs() * 2.0) * (0.10 + 0.20 * lump(vec2(a.floor(), 2.0) * 1.7, 5));
                0.34 + tooth - v.length()
            });
        }
    }
}
/// Una ruota da campo: spalla tonda, tasselli a spina, cerchio coi dadi.
fn wheel(s: &mut Smith, c: Vec3, r: f32, half: f32, e: f32, less: usize) {
    let n = [48, 48, 32, 20, 14, 10][less];
    let turn = Transform::from_translation(c).with_rotation(Quat::from_rotation_z(-e * PI * 0.5));
    let (rim, tread) = (r * 0.55, r - 0.055);
    s.within(turn, |s| {
        let tire = [vec2(rim, -half * 0.80), vec2(rim + (tread - rim) * 0.35, -half), vec2(rim + (tread - rim) * 0.75, -half * 0.98), vec2(tread, -half * 0.80), vec2(tread + 0.015, 0.0), vec2(tread, half * 0.80), vec2(rim + (tread - rim) * 0.75, half * 0.98), vec2(rim + (tread - rim) * 0.35, half), vec2(rim, half * 0.80)];
        s.turn(Vec3::ZERO, &tire, (0.0, TAU), n, true, 0.0, mat::DARK);
        let disc = [vec2(rim, -half * 0.8), vec2(rim + 0.03, half * 0.80), vec2(rim + 0.03, half * 0.86), vec2(rim - 0.02, half * 0.86), vec2(rim - 0.05, half * 0.45), vec2(rim * 0.62, half * 0.28), vec2(rim * 0.42, half * 0.40), vec2(rim * 0.36, half * 0.40), vec2(rim * 0.34, half * 0.72), vec2(rim * 0.26, half * 0.80), vec2(0.0, half * 0.80)];
        s.turn(Vec3::ZERO, &disc, (0.0, TAU), n.min(32), true, 0.0, mat::PAINT);
        if less > 3 {
            return;
        }
        let lugs = if r > 0.8 { 20 } else { 14 };
        for k in 0..lugs * 2 {
            // tasselli obliqui, sfalsati tra le due metà
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let q = Quat::from_rotation_y(k as f32 * TAU / (lugs * 2) as f32);
            let t = Transform::from_rotation(q) * Transform::from_xyz(tread + 0.018, side * half * 0.46, 0.0).with_rotation(Quat::from_rotation_x(side * 0.72));
            s.within(t, |s| s.bx(Vec3::ZERO, vec3(0.040, half * 0.58, 0.040), 0.014, mat::DARK));
        }
        if less < 2 {
            for k in 0..8 {
                let u = way(k as f32 * TAU / 8.0) * rim * 0.50;
                s.rod(u + Vec3::Y * half * 0.30, u + Vec3::Y * (half * 0.40 + 0.03), 0.026, 6, mat::STEEL);
            }
        }
    });
}
/// Canale, testata, coclea, barra falciante e aspo.
fn header(s: &mut Smith, less: usize) {
    let near = less < FAR;
    // il canale che porta il grano alla macchina
    let lean = Transform::from_xyz(0.0, 1.26, 2.30).with_rotation(Quat::from_rotation_x(0.40));
    s.within(lean, |s| {
        s.bx(Vec3::ZERO, vec3(0.60, 0.34, 1.08), 0.03, mat::PAINT);
        for z in [-0.7, 0.0, 0.7] {
            s.bx(vec3(0.0, 0.0, z), vec3(0.63, 0.37, 0.035), 0.01, mat::PAINT);
        }
        for e in [-1.0, 1.0] {
            s.rod(vec3(e * 0.70, -0.30, -0.9), vec3(e * 0.70, -0.30, 0.1), 0.055, 12, mat::CAST);
            s.rod(vec3(e * 0.70, -0.30, 0.1), vec3(e * 0.70, -0.30, 0.95), 0.030, 10, mat::STEEL);
        }
    });
    // la conca: schiena dritta e fondo curvo, in un profilo solo
    let tray = [vec2(3.00, 0.22), vec2(3.05, 1.50), vec2(2.99, 1.56), vec2(2.93, 1.50), vec2(2.93, 0.10), vec2(3.05, 0.03), vec2(4.42, 0.06), vec2(4.42, 0.10), vec2(3.40, 0.12), vec2(3.16, 0.20)];
    // profilo cavo: si tira a pezzi convessi
    for (a, b, c, d) in [(0usize, 1usize, 3usize, 4usize), (0, 4, 5, 9), (9, 5, 6, 8), (8, 6, 6, 7), (1, 2, 2, 3)] {
        let mut v = vec![tray[a], tray[b], tray[c], tray[d]];
        v.dedup();
        let area: f32 = (0..v.len()).map(|i| v[i].perp_dot(v[(i + 1) % v.len()])).sum();
        if area < 0.0 {
            v.reverse();
        }
        s.pull(Vec3::ZERO, (Vec3::NEG_Z, Vec3::Y), &v.iter().map(|p| vec2(-p.x, p.y)).rev().collect::<Vec<_>>(), (-3.2, 3.2), Vec2::ZERO, mat::PAINT);
    }
    s.bx(vec3(0.0, 1.38, 2.90), vec3(3.2, 0.07, 0.06), 0.015, mat::PAINT);
    // i divisori alle estremità, a prua di barca
    for e in [-1.0f32, 1.0] {
        let shape = [vec2(-2.90, 0.04), vec2(-4.10, 0.04), vec2(-4.98, 0.10), vec2(-4.98, 0.16), vec2(-4.0, 0.98), vec2(-2.90, 1.52)];
        let shape: Vec<Vec2> = shape.iter().rev().copied().collect();
        s.pull(vec3(e * 3.22, 0.0, 0.0), (Vec3::NEG_Z, Vec3::Y), &shape, (-0.05, 0.05), Vec2::ZERO, mat::PAINT);
        s.rod(vec3(e * 3.29, 0.75, 3.4), vec3(e * 3.33, 0.75, 3.4), 0.26, 18, mat::CAST);
    }
    // la coclea: due spirali che portano al centro, e le dita nel mezzo
    let hub = vec3(0.0, 0.52, 3.42);
    s.rod(hub - Vec3::X * 3.12, hub + Vec3::X * 3.12, 0.155, if near { 16 } else { 8 }, mat::CAST);
    if near {
        for e in [-1.0f32, 1.0] {
            let n = 70;
            let at = |i: i32, r: f32| {
                let t = i as f32 / n as f32;
                let a = t * TAU * 4.5 * e;
                hub + vec3(e * (0.65 + 2.45 * t), a.sin() * r, a.cos() * r)
            };
            for i in 0..n {
                let p = [at(i, 0.15), at(i + 1, 0.15), at(i + 1, 0.30), at(i, 0.30)];
                let n = (p[1] - p[0]).cross(p[3] - p[0]);
                s.flat(&p, n, mat::STEEL);
                s.flat(&[p[3], p[2], p[1], p[0]], -n, mat::STEEL);
            }
        }
        for k in 0..10 {
            let a = k as f32 * 2.4;
            let c = hub + Vec3::X * (-0.54 + 0.12 * k as f32);
            s.rod(c, c + vec3(0.0, a.sin(), a.cos()) * 0.30, 0.012, 6, mat::STEEL);
        }
    }
    // la barra: denti a punta, uno storto e due mancanti
    s.bx(vec3(0.0, 0.10, 4.44), vec3(3.16, 0.03, 0.06), 0.008, mat::CAST);
    let teeth = [82, 82, 41, 20, 0, 0][less];
    for k in 0..teeth {
        if matches!(k, 17 | 18 | 55) {
            continue;
        }
        let x = ((k as f32 + 0.5) / teeth as f32 * 2.0 - 1.0) * 3.12;
        let bend = if k == 30 { 0.5 } else { 0.0 };
        s.within(Transform::from_xyz(x, 0.12, 4.46).with_rotation(Quat::from_rotation_y(bend)), |s| {
            s.pull(Vec3::ZERO, (Vec3::X, Vec3::Z), &[vec2(-0.028, 0.0), vec2(-0.006, 0.34), vec2(0.006, 0.34), vec2(0.028, 0.0)], (-0.014, 0.014), Vec2::ZERO, mat::STEEL);
        });
    }
    // l'aspo: albero, raggere, sei spranghe coi rebbi
    let c = vec3(0.0, 1.35, 4.0);
    s.rod(c - Vec3::X * 3.2, c + Vec3::X * 3.2, 0.055, 12, mat::CAST);
    for k in 0..6 {
        let a = k as f32 * TAU / 6.0;
        let u = vec3(0.0, a.sin(), a.cos());
        // una spranga ha ceduto da una parte
        let drop = if k == 1 { -0.22 } else { 0.0 };
        s.rod(c + u * 0.85 - Vec3::X * 3.0, c + u * 0.85 + vec3(3.0, drop, 0.0), 0.035, 8, mat::PAINT);
        for x in [-2.95, -1.45, 0.05, 1.45, 2.95] {
            s.bx_from(c + u * 0.05 + Vec3::X * x, c + u * 0.86 + Vec3::X * x, vec2(0.012, 0.030), mat::PAINT);
            if near {
                let v = vec3(0.0, (a + TAU / 6.0).sin(), (a + TAU / 6.0).cos());
                s.rod(c + u * 0.60 + Vec3::X * x, c + v * 0.60 + Vec3::X * x, 0.012, 6, mat::PAINT);
            }
        }
        if less < 2 {
            for j in 0..30 {
                let x = -2.9 + 0.2 * j as f32;
                let p = c + u * 0.85 + vec3(x, drop * (x + 3.0) / 6.0, 0.0);
                s.rod(p, p + vec3(0.0, -0.17, -0.05), 0.007, 5, mat::STEEL);
            }
        }
    }
    for e in [-1.0f32, 1.0] {
        // i bracci che lo tengono
        s.bx_from(vec3(e * 3.12, 1.46, 2.94), c + Vec3::X * e * 3.12, vec2(0.035, 0.05), mat::PAINT);
    }
}
