//! Le tracce di chi c'era: carri lasciati per strada, barricate sfondate, campi di sfollati, tombe scavate in fretta.
//! Stanno lungo le strade, dove qualcuno è passato davvero, e raccontano tutte la stessa fuga: via dai nidi.
use super::flora::Kind;
use super::model::{add, both, bx, cap, hoop};
use super::outpost::shelf;
use super::scape::{Item, Plan, Road, along};
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Pezzi posati per terra, ognuno per conto suo.
fn carve(lo: Vec3, hi: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    super::lair::scattered(super::outpost::carve(lo, hi, size, f))
}
/// Quello che si trova per terra: nome, varianti, metà ingombro.
pub const TRACES: [(&str, u32, f32); 7] = [("carro", 2, 2.6), ("barricata", 2, 3.4), ("tenda", 2, 2.2), ("bivacco", 1, 1.4), ("croci", 1, 3.6), ("rogo", 1, 2.0), ("fagotti", 2, 1.1)];

pub fn sample(name: &str, seed: u32) -> Option<Grid> {
    Some(match name {
        "carro" => cart(seed),
        "barricata" => barricade(seed),
        "tenda" => tent(seed),
        "bivacco" => fire(),
        "croci" => crosses(),
        "rogo" => pyre(),
        "fagotti" => bundles(seed),
        _ => return None,
    })
}

/// Come sta il carro: 0 storto su una ruota sola, 1 rovesciato sul fianco. Dal carro dritto al mondo.
pub fn lean(seed: u32) -> (Quat, Vec3) {
    if seed == 0 { (Quat::from_rotation_z(0.30), vec3(0.0, -0.32, 0.0)) } else { (Quat::from_rotation_z(1.62), vec3(0.75, 1.22, 0.0)) }
}
/// Sacchi, casse e botti cadute dal carro: dove, mezze misure, giro, e se è un sacco.
pub fn spill(seed: u32) -> Vec<(Vec3, Vec3, f32, bool)> {
    let h = |k: i32, n: i32| hash3(IVec3::new(k, n, 21), seed + 40);
    let side = if seed == 0 { 1.9 } else { -1.6 };
    (0..7)
        .map(|k| {
            let sack = k % 2 == 0;
            let e = if sack { vec3(0.24, 0.17, 0.36) } else { Vec3::splat(0.22 + 0.08 * h(k, 1)) };
            (vec3(side + 0.8 * (h(k, 2) - 0.5) * 2.0, e.y, (h(k, 3) - 0.5) * 3.4), e, h(k, 4) * PI, sack)
        })
        .collect()
}
fn cart(seed: u32) -> Grid {
    shelf("carro", seed, || {
        let (q, off) = lean(seed);
        let back = q.inverse();
        let bags = spill(seed);
        carve(vec3(-2.9, 0.0, -2.3), vec3(2.9, 2.7, 3.6), 0.10, |w| {
            let p = back * (w - off);
            let x = p.x.abs();
            let m = |a: u8, b: u8| if seed == 0 { a } else { b };
            let mut o = (mat::WOOD_Z, bx(p, vec3(0.0, 0.95, 0.0), vec3(0.95, 0.09, 1.5), 0.01));
            o = add(o, mat::WOOD_Z, bx(vec3(x, p.y, p.z), vec3(0.93, 1.30, 0.0), vec3(0.07, 0.36, 1.5), 0.01));
            o = add(o, m(mat::WOOD_X, mat::WOOD), bx(p, vec3(0.0, 1.25, -1.45), vec3(0.95, 0.30, 0.07), 0.01));
            o = add(o, mat::WOOD_Z, cap(vec3(x, p.y, p.z), vec3(0.62, 0.86, 1.0), vec3(0.62, 0.80, 3.3), 0.09, 0.07));
            // manca una ruota: è quella su cui è caduto
            if !(seed == 0 && p.x < 0.0) {
                let c = vec3(x - 1.16, p.y - 0.78, p.z + 0.1);
                let far = vec2(c.y, c.z).length();
                let ray = (c.y.atan2(c.z) * 8.0 / TAU).rem_euclid(1.0) - 0.5;
                let spokes = both(ray.abs() * TAU / 8.0 * far - 0.08, far - 0.72);
                o = add(o, m(mat::WOOD, mat::WOOD_X), both(spokes.min(far - 0.18), c.x.abs() - 0.07));
                o = add(o, mat::IRON, hoop(vec3(x, p.y, p.z), vec3(1.16, 0.78, -0.1), Vec3::X, 0.70, 0.10));
            }
            o = add(o, mat::IRON, cap(p, vec3(-1.2, 0.78, -0.1), vec3(1.2, 0.78, -0.1), 0.13, 0.13));
            o = add(o, mat::WOOD, bx(vec3(x, p.y, p.z), vec3(0.7, 0.84, -0.1), vec3(0.12, 0.16, 0.2), 0.0));
            for (c, e, a, sack) in &bags {
                let l = Quat::from_rotation_y(-a) * (w - *c);
                o = if *sack { add(o, mat::HIDE, bx(l, Vec3::ZERO, *e, 0.12)) } else { add(o, mat::WOOD, bx(l, Vec3::ZERO, *e, 0.0)) };
            }
            o
        })
    })
}

/// Le assi e i pali di una barricata: da dove a dove, mezza larghezza. Sfondata, metà sono a terra dalla parte di chi
/// scappava (+z). `f` = 0 è l'asse, 1 il palo.
pub fn planks(seed: u32) -> Vec<(Vec3, Vec3, f32, bool)> {
    let h = |k: i32, n: i32| hash3(IVec3::new(k, n, 33), seed + 4);
    let gap = |x: f32| seed == 1 && (x - 0.3).abs() < 1.35;
    let mut out = vec![];
    // cavalletti: pali incrociati puntati verso il nido (-z)
    for k in 0..7 {
        let x = -3.0 + k as f32;
        let (s, j) = (if k % 2 == 0 { 1.0 } else { -1.0 }, 0.25 * (h(k, 1) - 0.5));
        if gap(x) {
            out.push((vec3(x, 0.10, 0.6 + 0.4 * h(k, 2)), vec3(x + 1.2 * (h(k, 3) - 0.5), 0.12, 2.5 + 0.8 * h(k, 4)), 0.09, true));
            continue;
        }
        out.push((vec3(x + j, 0.0, 0.75), vec3(x - j, 1.75 + 0.3 * h(k, 2), -0.95), 0.09, true));
        // il puntello sta davanti, sotto il peso delle assi: dietro non lo reggeva, e al primo colpo veniva giù tutto
        out.push((vec3(x + 0.3 * s, 0.0, -1.20), vec3(x - j * 0.8, 1.85, -0.92), 0.08, true));
    }
    // assi inchiodate di traverso
    for k in 0..5 {
        let y = 0.30 + 0.30 * k as f32;
        let z = 0.40 - 0.75 * y;
        let (a, b) = (-3.3 + 0.3 * h(k, 5), 3.2 - 0.3 * h(k, 6));
        if seed == 0 {
            out.push((vec3(a, y, z), vec3(b, y + 0.14 * (h(k, 7) - 0.5), z), 0.13, false));
        } else {
            out.push((vec3(a, y, z), vec3(-1.05 - 0.5 * h(k, 8), y - 0.05, z + 0.1), 0.13, false));
            out.push((vec3(1.65 + 0.5 * h(k, 9), y, z + 0.1), vec3(b, y, z), 0.13, false));
            let c = vec3(0.2 + 1.6 * (h(k, 10) - 0.5), 0.07 + 0.03 * k as f32, 1.4 + 1.3 * h(k, 11));
            let d = Quat::from_rotation_y(h(k, 12) * PI) * Vec3::X * (0.6 + 0.4 * h(k, 13));
            out.push((c - d, c + d, 0.13, false));
        }
    }
    out
}
/// I sacchi di terra al piede: dove, e quanto girati.
pub fn sacks(seed: u32) -> Vec<(Vec3, f32)> {
    let h = |k: i32, n: i32| hash3(IVec3::new(k, n, 35), seed + 4);
    (0..16)
        .map(|k| {
            let row = k / 9;
            let x = -3.0 + 0.72 * (k % 9) as f32 + 0.36 * row as f32;
            let kicked = seed == 1 && (x - 0.3).abs() < 1.3;
            let z = if kicked { 1.2 + 2.0 * h(k, 1) } else { 0.62 };
            (vec3(x, if kicked { 0.13 } else { 0.14 + 0.25 * row as f32 }, z), if kicked { h(k, 2) * PI } else { 0.25 * (h(k, 2) - 0.5) })
        })
        .collect()
}
fn barricade(seed: u32) -> Grid {
    shelf("barricata", seed, || {
        let (list, bags) = (planks(seed), sacks(seed));
        carve(vec3(-3.7, 0.0, -1.4), vec3(3.7, 2.2, 3.8), 0.10, |p| {
            let mut o = (mat::WOOD, f32::MAX);
            for (a, b, r, pole) in &list {
                let d = (*b - *a).abs();
                let m = if d.y > d.x.max(d.z) { mat::WOOD } else if d.x > d.z { mat::WOOD_X } else { mat::WOOD_Z };
                // un palo più sottile di mezza casella in diagonale si perderebbe a tratti, e sopra non reggerebbe niente
                o = add(o, m, if *pole { cap(p, *a, *b, *r, *r * 0.92) } else { cap(p, *a, *b, *r * 0.75, *r * 0.72) });
            }
            for (c, a) in &bags {
                o = add(o, mat::HIDE, bx(Quat::from_rotation_y(-a) * (p - *c), Vec3::ZERO, vec3(0.36, 0.14, 0.20), 0.11));
            }
            o
        })
    })
}

/// Il telo di una tenda a due falde: la quota a `x` dal colmo e `z` lungo. In piedi, o afflosciata da un lato.
pub fn canvas(x: f32, z: f32, seed: u32) -> f32 {
    let t = (z + 1.7) / 3.4;
    let ridge = if seed == 0 { 1.75 - 0.10 * (t * PI).sin() } else { 1.65 * (1.0 - t).powf(1.3) + 0.30 };
    let k = (x.abs() / 1.45).min(1.0);
    let sag = if seed == 0 { 0.10 } else { 0.22 } * (k * PI).sin();
    (ridge * (1.0 - k) - sag + 0.05 + 0.10 * (lump(vec2(x * 2.0, z * 1.6), 61 + seed) - 0.5)).max(0.05)
}
fn tent(seed: u32) -> Grid {
    shelf("tenda", seed, || {
        carve(vec3(-1.7, 0.0, -2.1), vec3(1.7, 2.1, 2.1), 0.10, |p| {
            let roof = canvas(p.x, p.z, seed);
            let sheet = both(both((p.y - roof).abs() * 0.75 - 0.10, p.z.abs() - 1.7), p.x.abs() - 1.5);
            let mut o = (mat::HIDE, sheet);
            for z in [-1.62f32, 1.62] {
                if seed == 0 || z < 0.0 {
                    o = add(o, mat::WOOD, cap(p, vec3(0.0, 0.0, z), vec3(0.0, 1.95, z), 0.07, 0.06));
                    // i tiranti
                    o = add(o, mat::WOOD, cap(vec3(p.x.abs(), p.y, p.z), vec3(0.0, 1.85, z), vec3(1.0, 0.0, z + 0.43 * z.signum()), 0.05, 0.05));
                }
            }
            if seed == 1 {
                o = add(o, mat::WOOD_Z, cap(p, vec3(0.2, 0.08, 1.0), vec3(1.2, 0.08, 1.95), 0.07, 0.06));
            }
            o
        })
    })
}
/// Un fuoco spento: pietre in cerchio, tizzoni, il treppiede col paiolo.
fn fire() -> Grid {
    shelf("bivacco", 0, || {
        carve(vec3(-1.5, 0.0, -1.5), vec3(1.5, 1.7, 1.5), 0.08, |p| {
            let a = p.z.atan2(p.x);
            let k = (a * 9.0 / TAU).round();
            let c = Vec2::from_angle(k * TAU / 9.0) * 0.62;
            let mut o = (mat::ROCK, bx(p, vec3(c.x, 0.09, c.y), vec3(0.17, 0.13, 0.15), 0.08));
            o = add(o, mat::COAL, bx(p, vec3(0.0, 0.03, 0.0), vec3(0.45, 0.06, 0.45), 0.05));
            for i in 0..3 {
                let u = Vec2::from_angle(i as f32 * TAU / 3.0 + 0.4);
                o = add(o, mat::WOOD, cap(p, vec3(u.x, 0.0, u.y), vec3(-u.x * 0.06, 1.55, -u.y * 0.06), 0.085, 0.08));
            }
            o = add(o, mat::IRON, cap(p, vec3(0.0, 1.5, 0.0), vec3(0.0, 0.6, 0.0), 0.07, 0.07));
            add(o, mat::IRON, cap(p, vec3(0.0, 0.50, 0.0), vec3(0.0, 0.62, 0.0), 0.20, 0.22))
        })
    })
}
/// Cinque tumuli in fila, ognuno con la sua croce: l'ultimo è rimasto aperto, e la croce senza terra attorno pende meno.
pub fn mounds() -> impl Iterator<Item = (f32, f32, f32)> {
    (0..5).map(|k| (-2.8 + 1.4 * k as f32, 0.25 * (hash3(IVec3::new(k, 2, 2), 8) - 0.5), if k < 4 { 0.35 } else { 0.18 } * (hash3(IVec3::new(k, 3, 2), 8) - 0.5)))
}
fn crosses() -> Grid {
    shelf("croci", 0, || {
        carve(vec3(-3.7, 0.0, -1.5), vec3(3.7, 1.6, 1.4), 0.08, |p| {
            let mut o = (mat::EARTH, f32::MAX);
            for (k, (x, z, tilt)) in mounds().enumerate() {
                let r = vec3((p.x - x) / 0.46, p.y / 0.26, (p.z - z - 0.25) / 0.95);
                if k < 4 {
                    o = add(o, mat::STONE_B, (r.length() - 1.0) * 0.26);
                }
                let c = Quat::from_rotation_z(-tilt) * (p - vec3(x, 0.0, z - 0.85));
                o = add(o, mat::WOOD, bx(c, vec3(0.0, 0.62, 0.0), vec3(0.075, 0.66, 0.06), 0.0));
                o = add(o, mat::WOOD_X, bx(c, vec3(0.0, 0.92, 0.05), vec3(0.32, 0.055, 0.045), 0.0));
            }
            o
        })
    })
}
/// Una catasta che brucia: travi annerite appoggiate l'una all'altra.
pub fn beams() -> impl Iterator<Item = (Vec3, Vec3, f32)> {
    (0..9).map(|k| {
        let h = |n: i32| hash3(IVec3::new(k, n, 51), 3);
        let u = Vec2::from_angle(k as f32 * 2.4 + 0.5 * h(1));
        let top = 1.2 + 0.9 * h(2);
        (vec3(u.x * 1.55, 0.0, u.y * 1.55), vec3(-u.x * 0.25, top, -u.y * 0.25), 0.10 + 0.04 * h(3))
    })
}
fn pyre() -> Grid {
    shelf("rogo", 0, || {
        carve(vec3(-2.0, 0.0, -2.0), vec3(2.0, 2.4, 2.0), 0.10, |p| {
            let far = vec2(p.x, p.z).length();
            let heap = p.y - 0.42 * (1.0 - far / 1.7) - 0.10 * lump(vec2(p.x, p.z) * 3.0, 5);
            let mut o = (mat::COAL, both(heap * 0.8, far - 1.6));
            for (a, b, r) in beams() {
                o = add(o, mat::BEAM, cap(p, a, b, r + 0.03, r));
            }
            o
        })
    })
}
/// Roba lasciata indietro: un baule, due fagotti, una sedia.
fn bundles(seed: u32) -> Grid {
    shelf("fagotti", seed, || {
        carve(vec3(-1.2, 0.0, -1.0), vec3(1.2, 1.1, 1.0), 0.08, |p| {
            let mut o = (mat::LEATHER, bx(Quat::from_rotation_y(0.4) * p, vec3(-0.35, 0.22, 0.0), vec3(0.42, 0.22, 0.25), 0.02));
            o = add(o, mat::HIDE, bx(p, vec3(0.45, 0.20, 0.35), vec3(0.30, 0.21, 0.26), 0.17));
            if seed == 0 {
                o = add(o, mat::HIDE, bx(p, vec3(0.55, 0.17, -0.45), vec3(0.26, 0.17, 0.24), 0.14));
            } else {
                for (x, z) in [(0.38, -0.65), (0.76, -0.65), (0.38, -0.27), (0.76, -0.27)] {
                    let high = if z < -0.5 { 0.95 } else { 0.45 };
                    o = add(o, mat::WOOD, bx(p, vec3(x, high * 0.5, z), vec3(0.05, high * 0.5, 0.05), 0.0));
                }
                o = add(o, mat::WOOD_X, bx(p, vec3(0.57, 0.45, -0.46), vec3(0.25, 0.05, 0.25), 0.0));
                o = add(o, mat::WOOD_X, bx(p, vec3(0.57, 0.86, -0.65), vec3(0.25, 0.09, 0.05), 0.0));
            }
            o
        })
    })
}

/// Terra calpestata attorno a `at`: niente grano né filari in mezzo alle tende.
pub fn trodden(plan: &mut Plan, at: Vec2, r: f32) {
    plan.roads.push(Road { line: vec![at - Vec2::X * 0.1, at + Vec2::X * 0.1], wide: 2.0 * r, skin: mat::TRACK });
}
/// Mette le tracce sulla pianta. `free` dice quanti metri liberi ha un punto, `nests` da chi si scappava, `doors` i posti
/// a cui una strada può arrivare: dove una strada finisce nel niente si trova chi non ce l'ha fatta.
pub fn lay(plan: &mut Plan, seed: u32, nests: &[Vec2], doors: &[(Vec2, f32)], free: impl Fn(Vec2) -> f32) {
    let h = |k: usize, n: i32| hash3(IVec3::new(k as i32, n, 61), seed % 9000 + 3);
    let mut held: Vec<(Vec2, f32)> = vec![];
    // le forme vanno scolpite prima che la zona le chieda
    for (name, many, _) in TRACES {
        (0..many).for_each(|s| _ = sample(name, s));
    }
    let ways: Vec<(Vec<Vec2>, f32)> = plan.roads.iter().filter(|w| (2.0..9.0).contains(&w.wide) && w.line.len() > 1).map(|w| (w.line.clone(), w.wide)).collect();
    let from = |p: Vec2| (p - nests.iter().copied().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or_default()).normalize_or(Vec2::X);
    let face = |d: Vec2| d.x.atan2(d.y);
    let solid: Vec<(Vec2, f32)> = plan.items.iter().filter(|i| i.kind.solid()).map(|i| (i.at, i.kind.plot().0.max(i.kind.plot().1) * 0.5)).collect();
    let mut put = |plan: &mut Plan, at: Vec2, turn: f32, name: &'static str, s: u32| -> bool {
        let r = TRACES.iter().find(|t| t.0 == name).unwrap().2;
        let ok = free(at) > r && super::gloom::depth(at) < -14.0 && held.iter().all(|o| o.0.distance(at) > (o.1 + r) * 0.8) && solid.iter().all(|o| o.0.distance(at) > o.1 + r * 0.8);
        if ok {
            held.push((at, r));
            plan.items.retain(|i| i.kind.solid() || matches!(i.kind, Kind::Named(_) | Kind::Trace(..)) || i.at.distance(at) > r + 0.8);
            plan.items.push(Item { at, turn, kind: Kind::Trace(name, s as u8) });
        }
        ok
    };
    // tende, un fuoco e roba sparsa, un po' fuori dalla strada; e la scia di chi è stato trascinato via verso il nido
    let camp = |plan: &mut Plan, c: Vec2, k: usize, put: &mut dyn FnMut(&mut Plan, Vec2, f32, &'static str, u32) -> bool| -> bool {
        if !put(plan, c, 0.0, "bivacco", 0) {
            return false;
        }
        for i in 0..4 {
            let u = Vec2::from_angle(i as f32 * TAU / 5.0 + h(k, 30) * TAU);
            put(plan, c + u * 5.2, face(u) + 0.3 * (h(k, 31 + i) - 0.5), "tenda", (h(k, 41 + i) < 0.55) as u32);
            put(plan, c + Vec2::from_angle(u.to_angle() + 0.6) * 3.2, h(k, 51 + i) * TAU, "fagotti", i as u32 % 2);
        }
        trodden(plan, c, 7.4);
        let d = -from(c);
        let line: Vec<Vec2> = (0..12).map(|i| c + d * (2.0 + 3.2 * i as f32) + d.perp() * 1.1 * (i as f32 * 0.9 + h(k, 60) * 6.0).sin()).take_while(|p| free(*p) > 1.0).collect();
        if line.len() > 3 {
            plan.roads.push(Road { line, wide: 1.1, skin: mat::PLOW });
        }
        true
    };
    // 1. le strade che finiscono nel niente
    let mut k = 0;
    let mut camps = 0;
    for (i, (line, wide)) in ways.iter().enumerate() {
        for (end, prev) in [(line[0], line[1]), (line[line.len() - 1], line[line.len() - 2])] {
            let met = doors.iter().any(|(d, r)| d.distance(end) < r + 26.0)
                || solid.iter().any(|s| s.0.distance(end) < s.1 + 20.0)
                || ways.iter().enumerate().any(|(j, w)| j != i && w.0.windows(2).any(|s| near(s[0], s[1], end) < w.1 * 0.5 + 6.0));
            if met || super::gloom::depth(end) > -18.0 {
                continue;
            }
            k += 1;
            let d = (end - prev).normalize_or(Vec2::X);
            match k % 3 {
                1 if camps < 4 && camp(plan, end + d * 7.0, k, &mut put) => camps += 1,
                2 => {
                    if put(plan, end + d * 3.6, face(-d), "croci", 0) {
                        trodden(plan, end + d * 3.6, 4.6);
                    }
                }
                _ => _ = put(plan, end - d * 1.0 + d.perp() * wide * 0.2, face(d) + 0.5, "carro", k as u32 / 3 % 2),
            }
        }
    }
    // 2. barricate dove una strada entra in un posto abitato: la parte sfondata è quella verso il nido
    let mut walls = 0;
    for (n, (at, r)) in doors.iter().enumerate() {
        if walls == 9 || h(n, 1) > 0.55 {
            continue;
        }
        let spot = ways.iter().flat_map(|w| along(&w.0, 4.0).into_iter().map(|q| (q, w.1))).find(|((p, _), _)| (r + 15.0..r + 30.0).contains(&p.distance(*at)) && from(*p).dot(*p - *at) < 0.0);
        if let Some(((p, d), _)) = spot {
            // di traverso alla strada, con le punte verso chi arrivava
            let d = if d.dot(from(p)) < 0.0 { -d } else { d };
            if put(plan, p, face(d), "barricata", (h(n, 2) < 0.75) as u32) {
                walls += 1;
                put(plan, p + d * 6.5 + d.perp() * 1.6, face(d) + 0.7 * (h(n, 3) - 0.5), "carro", 1);
                put(plan, p + d * 4.6 - d.perp() * 2.2, h(n, 4) * TAU, "fagotti", 0);
            }
        }
    }
    // 3. carri e roba lungo le strade, girati nel verso della fuga
    let mut carts = 0;
    for (i, (line, wide)) in ways.iter().enumerate() {
        for (j, (p, d)) in along(line, 62.0).into_iter().enumerate().skip(1) {
            let key = i * 97 + j;
            if carts == 26 || h(key, 5) > 0.5 {
                continue;
            }
            let d = if d.dot(from(p)) < 0.0 { -d } else { d };
            let side = if h(key, 6) < 0.5 { 1.0 } else { -1.0 };
            let q = p + d.perp() * side * wide * 0.36;
            if put(plan, q, face(d) + 0.9 * (h(key, 7) - 0.5), "carro", (h(key, 8) < 0.45) as u32) {
                carts += 1;
                put(plan, p + d * 4.4 - d.perp() * side * wide * 0.4, h(key, 9) * TAU, "fagotti", (h(key, 10) < 0.5) as u32);
            }
        }
    }
    // 4. almeno due campi per zona, a lato di una strada
    for (i, (line, wide)) in ways.iter().enumerate() {
        if camps >= 3 {
            break;
        }
        for (j, (p, d)) in along(line, 45.0).into_iter().enumerate() {
            if h(i * 31 + j, 11) < 0.12 && camps < 3 && camp(plan, p + d.perp() * (wide * 0.5 + 8.5), 500 + i * 31 + j, &mut put) {
                camps += 1;
            }
        }
    }
}
pub(super) fn near(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let d = b - a;
    p.distance(a + d * ((p - a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0))
}
