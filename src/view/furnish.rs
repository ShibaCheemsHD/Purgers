//! Arredi del deposito com'è bene vederli: stesse misure dei cubetti di `sim::depot`, che restano solo per gli
//! urti, ma con lamiere, cardini e bulloni esatti.
use super::smith::{Press, Smith, cut};
use crate::sim::depot::{CURB, HATCH, HATCH_R, Stop, TABLE, crates, stop};
use crate::sim::model;
use crate::sim::voxel::{Grid, hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn put(at: Vec3, yaw: f32) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw))
}
/// Un rettangolo da angolo ad angolo.
fn area(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::new(x0, y0, x1, y1)
}

/// Tutto in una superficie sola, già al suo posto.
pub fn all() -> Mesh {
    let mut s = Smith::default();
    s.within(put(HATCH, 0.0), curb);
    s.within(put(stop(Stop::Map), 0.0), table);
    s.within(put(stop(Stop::Rack), FRAC_PI_2), rack);
    s.within(put(stop(Stop::Altar), 0.0), altar);
    s.within(put(stop(Stop::Range), 0.0), gate);
    s.within(put(LEFT, 0.0), |s| lockers(s, 6, 1));
    s.within(put(RIGHT, 0.0), |s| lockers(s, 4, 7));
    for (at, yaw, size) in crates() {
        s.within(put(at, yaw), |s| crate_(s, size));
    }
    s.within(put(vec3(-9.7, 0.0, 2.6), FRAC_PI_2 + 0.1), container);
    s.done()
}
const LEFT: Vec3 = Vec3::new(-8.6, 0.0, -7.7);
const RIGHT: Vec3 = Vec3::new(4.4, 0.0, -7.7);

// ---------------------------------------------------------------- armadietti

/// Larghezza di un armadietto; quello col numero `BARE` ha perso l'anta, `AJAR` è rimasto socchiuso.
const BAY: f32 = 0.62;
const BARE: usize = 4;
const AJAR: usize = 9;

/// Dove sta appesa la tuta nell'armadietto senza anta.
pub fn hanger() -> Transform {
    Transform::from_translation(LEFT + vec3((BARE as f32 - 0.5) * BAY, 1.60, 0.30))
}
/// Le lampade sopra le due file.
pub fn bulkheads() -> [Vec3; 2] {
    [LEFT + vec3(BAY * 3.0, 2.52, 0.34), RIGHT + vec3(BAY * 2.0, 2.52, 0.34)]
}

fn lockers(s: &mut Smith, n: usize, first: usize) {
    let long = BAY * n as f32;
    // zoccolo rientrato: la fila poggia su un'ombra
    s.bx(vec3(long * 0.5, 0.05, 0.27), vec3(long * 0.5 - 0.03, 0.05, 0.20), 0.0, mat::DARK);
    for k in 0..n {
        s.within(put(Vec3::X * (k as f32 + 0.5) * BAY, 0.0), |s| locker(s, first + k));
    }
    // fianchi con la loro stampata
    for (x, turn) in [(0.001, -FRAC_PI_2), (long - 0.001, FRAC_PI_2)] {
        s.within(put(vec3(x, 0.0, 0.29), turn), |s| {
            let side = area(-0.234, 0.102, 0.234, 2.048);
            let press = [Press(side, 0.011, 0.004), Press(area(-0.17, 0.25, 0.17, 1.93), -0.009, 0.013)];
            s.sheet(side, 0.0, &press, mat::IRON);
        });
    }
    // lampada stagna sopra la fila, sul suo braccio
    let c = vec3(long * 0.5, 2.52, 0.0);
    s.bx(c - Vec3::Z * 0.22, vec3(0.10, 0.13, 0.015), 0.005, mat::DARK);
    s.wire(&[c - Vec3::Z * 0.22, c + vec3(0.0, 0.07, 0.02), c + vec3(0.0, 0.07, 0.26)], 0.018, 8, mat::STEEL);
    s.bx(c + vec3(0.0, 0.045, 0.28), vec3(0.42, 0.022, 0.075), 0.008, mat::DARK);
    s.bx(c + vec3(0.0, 0.005, 0.28), vec3(0.38, 0.020, 0.042), 0.008, mat::HALO);
    for k in 0..5 {
        let x = (k as f32 - 2.0) * 0.16;
        let hoop = [(0.055, 0.025), (0.058, -0.022), (0.040, -0.030), (-0.040, -0.030), (-0.058, -0.022), (-0.055, 0.025)];
        let path = hoop.map(|(z, y)| c + vec3(x, y, 0.28 + z));
        s.wire(&path, 0.005, 6, mat::STEEL);
    }
}

fn locker(s: &mut Smith, id: usize) {
    let paint = if id % 3 == 2 { mat::PAINT } else { mat::IRON };
    let (half, low, high) = (BAY * 0.5 - 0.002, 0.10, 2.05);
    let mid = (low + high) * 0.5;
    let open = id == BARE || id == AJAR;
    if open {
        // scatola di lamiera vuota, con il ripiano e l'asta
        s.bx(vec3(0.0, mid, 0.062), vec3(half, mid - low, 0.008), 0.0, mat::CAST);
        for x in [-1.0, 1.0] {
            s.bx(vec3(x * (half - 0.008), mid, 0.295), vec3(0.008, mid - low, 0.24), 0.0, mat::CAST);
        }
        for y in [low + 0.008, high - 0.008] {
            s.bx(vec3(0.0, y, 0.295), vec3(half - 0.016, 0.008, 0.24), 0.0, mat::CAST);
        }
        s.bx(vec3(0.0, 1.72, 0.285), vec3(half - 0.016, 0.009, 0.215), 0.003, mat::IRON);
        s.rod(vec3(-half + 0.016, 1.64, 0.30), vec3(half - 0.016, 1.64, 0.30), 0.012, 10, mat::STEEL);
        if id == BARE {
            // la gruccia della tuta
            let hook = [(0.0, 1.560), (0.0, 1.625), (-0.018, 1.640), (-0.012, 1.660), (0.006, 1.660)];
            s.wire(&hook.map(|(x, y)| vec3(x, y, 0.30)), 0.004, 6, mat::STEEL);
        }
        // sul ripiano una scatola e un barattolo
        s.within(put(vec3(-0.12, 1.729, 0.30), 0.25), |s| {
            s.bx(vec3(0.0, 0.065, 0.0), vec3(0.10, 0.065, 0.075), 0.004, mat::LEATHER);
            s.bx(vec3(0.0, 0.118, 0.0), vec3(0.104, 0.018, 0.079), 0.004, mat::PLATE);
        });
        s.rod(vec3(0.13, 1.729, 0.33), vec3(0.13, 1.88, 0.33), 0.052, 16, mat::STEEL);
        s.rod(vec3(0.13, 1.76, 0.33), vec3(0.13, 1.85, 0.33), 0.054, 16, mat::STRIPE);
        // gli scarponi buttati dentro: uno in piedi di tre quarti, l'altro coricato
        s.within(put(vec3(-0.16, low + 0.016, 0.30), 1.15), boot);
        let down = Quat::from_rotation_y(-0.5) * Quat::from_rotation_z(FRAC_PI_2);
        let t = Transform::from_translation(vec3(0.20, low + 0.070, 0.33)).with_rotation(down);
        s.within(t, boot);
    } else {
        s.bx(vec3(0.0, mid, 0.29), vec3(half, mid - low, 0.236), 0.004, mat::DARK);
    }
    // cornice: due montanti e due traverse, e dentro il vano dell'anta
    let front = vec3(0.0, 0.0, 0.541);
    for x in [-1.0, 1.0] {
        s.bx(front + vec3(x * (half - 0.021), mid, 0.0), vec3(0.021, mid - low, 0.017), 0.004, paint);
    }
    for (y, h) in [(low + 0.030, 0.030), (high - 0.022, 0.022)] {
        s.bx(front + Vec3::Y * y, vec3(half - 0.042, h, 0.0165), 0.004, paint);
    }
    // tetto a spiovente, un pezzo per armadietto
    let roof = [vec2(0.040, 0.0), vec2(0.590, 0.0), vec2(0.596, 0.006), vec2(0.596, 0.030), vec2(0.590, 0.036), vec2(0.040, 0.130)];
    s.pull(vec3(0.0, high, 0.0), (Vec3::Z, Vec3::Y), &roof, (-half, half), Vec2::ZERO, mat::IRON);
    let (wide, tall) = ((half - 0.042) * 2.0 - 0.012, high - low - 0.104 - 0.012);
    let hinge = vec3(-wide * 0.5, low + 0.066, 0.560);
    if id != BARE {
        let swing = if id == AJAR { -0.50 } else { 0.0 };
        s.within(put(hinge, swing), |s| door(s, id, wide, tall, paint));
    }
    // cardini: tre nocche ciascuno, metà sull'anta e metà sul montante
    for y in [0.22, tall * 0.5, tall - 0.22] {
        let c = hinge + vec3(-0.008, y, 0.004);
        s.bx(c + vec3(-0.018, 0.0, -0.003), vec3(0.015, 0.042, 0.003), 0.0015, mat::STEEL);
        let knots: &[f32] = if id == BARE { &[-1.0, 1.0] } else { &[-1.0, 0.0, 1.0] };
        for k in knots {
            let q = c + Vec3::Y * (k * 0.030);
            s.rod(q - Vec3::Y * 0.0135, q + Vec3::Y * 0.0135, 0.0105, 10, mat::STEEL);
        }
    }
}

/// L'anta, dall'angolo in basso dalla parte dei cardini; la faccia è a z = 0.
fn door(s: &mut Smith, id: usize, wide: f32, tall: f32, paint: u8) {
    let mid = wide * 0.5;
    s.bx(vec3(mid, tall * 0.5, -0.0125), vec3(mid, tall * 0.5, 0.0075), 0.001, paint);
    // bordo ripiegato, specchio stampato al centro
    let (p0, p1) = (0.52, 1.18);
    let mut press = vec![
        Press(area(0.0, 0.0, wide, tall), 0.006, 0.006),
        Press(area(0.075, p0, wide - 0.105, p1), -0.009, 0.013),
    ];
    // qualcuno le ha prese a calci
    if id % 4 == 2 {
        press.push(Press(area(0.12, 0.60, 0.36, 0.86), -0.012, 0.10));
    }
    s.sheet(area(0.0, 0.0, wide, tall), -0.006, &press, paint);
    // feritoie: una falda che sporge e sotto il taglio nero
    let vent = |s: &mut Smith, y: f32| {
        let (a, b, z) = (mid - 0.155, mid + 0.155, 0.015);
        let (top, lip, low) = (y + 0.021, y - 0.012, y - 0.027);
        s.flat(&[vec3(a, top, 0.0), vec3(b, top, 0.0), vec3(b - 0.008, lip, z), vec3(a + 0.008, lip, z)], vec3(0.0, 0.4, 1.0), paint);
        for (x, i) in [(a, 1.0), (b, -1.0)] {
            let p = [vec3(x, top, 0.0), vec3(x + 0.008 * i, lip, z), vec3(x, lip, 0.0)];
            s.flat(&p, vec3(-i, 0.0, 0.4), paint);
        }
        s.flat(&[vec3(a, lip, 0.0), vec3(b, lip, 0.0), vec3(b - 0.008, lip, z), vec3(a + 0.008, lip, z)], Vec3::NEG_Y, mat::DARK);
        s.flat(&[vec3(a, lip, 0.0015), vec3(b, lip, 0.0015), vec3(b, low, 0.0015), vec3(a, low, 0.0015)], Vec3::Z, mat::DARK);
    };
    for k in 0..5 {
        vent(s, tall - 0.12 - 0.058 * k as f32);
    }
    for k in 0..3 {
        vent(s, 0.32 - 0.058 * k as f32);
    }
    // targhetta avvitata col numero
    let c = vec3(mid, 1.315, 0.0);
    s.bx(c, vec3(0.085, 0.040, 0.004), 0.0015, mat::ARMOR);
    s.digits(c + Vec3::Z * 0.0055, 0.052, &format!("{id:02}"), mat::DARK);
    for x in [-1.0, 1.0] {
        s.rod(c + Vec3::X * 0.071 * x, c + vec3(0.071 * x, 0.0, 0.0065), 0.0055, 8, mat::STEEL);
    }
    // maniglia: piastra, incavo, leva
    let c = vec3(wide - 0.052, 0.98, 0.0);
    s.bx(c, vec3(0.030, 0.105, 0.004), 0.002, mat::STEEL);
    s.bx(c + Vec3::Y * 0.012, vec3(0.018, 0.066, 0.0055), 0.001, mat::DARK);
    s.bx(c + vec3(0.0, 0.012, 0.022), vec3(0.0095, 0.056, 0.006), 0.003, mat::STEEL);
    s.bx(c + vec3(0.0, 0.055, 0.010), vec3(0.0095, 0.010, 0.010), 0.002, mat::STEEL);
    for y in [-0.090, 0.090] {
        s.rod(c + Vec3::Y * y, c + vec3(0.0, y, 0.007), 0.007, 6, mat::DARK);
    }
    // occhiello, e quasi sempre il lucchetto
    let c = vec3(wide - 0.052, 0.815, 0.0);
    s.bx(c, vec3(0.024, 0.026, 0.0035), 0.0015, mat::STEEL);
    s.bx(c + Vec3::Z * 0.014, vec3(0.004, 0.016, 0.012), 0.002, mat::STEEL);
    if id != AJAR && id % 5 != 1 {
        let arch: Vec<Vec3> = (0..=8)
            .map(|k| Vec2::from_angle(k as f32 / 8.0 * PI) * 0.0165)
            .map(|p| c + vec3(p.x, -0.012 + p.y, 0.017))
            .collect();
        let ends = [arch[0] - Vec3::Y * 0.032, arch[8] - Vec3::Y * 0.032];
        let path: Vec<Vec3> = [ends[0]].into_iter().chain(arch).chain([ends[1]]).collect();
        s.wire(&path, 0.0045, 8, mat::STEEL);
        let body = c + vec3(0.0, -0.062, 0.017);
        s.bx(body, vec3(0.028, 0.024, 0.011), 0.004, mat::BRASS);
        s.bx(body - Vec3::Y * 0.006, vec3(0.003, 0.008, 0.0117), 0.0, mat::DARK);
    }
    // ricordi di chi l'ha usato
    if id % 4 == 3 {
        for (at, turn) in [(vec2(0.0, 0.0), 0.75), (vec2(0.006, -0.004), -0.70)] {
            let t = Transform::from_translation((vec2(mid - 0.02, 0.87) + at).extend(-0.0075))
                .with_rotation(Quat::from_rotation_z(turn));
            s.within(t, |s| s.bx(Vec3::Z * (0.001 + turn * 0.0006), vec3(0.13, 0.019, 0.0008), 0.0, mat::TAPE));
        }
    }
}

/// Scarpone: suola, tomaia, gambale.
fn boot(s: &mut Smith) {
    s.bx(vec3(0.0, 0.014, 0.0), vec3(0.052, 0.014, 0.135), 0.004, mat::DARK);
    s.bx(vec3(0.0, 0.014, -0.10), vec3(0.054, 0.020, 0.036), 0.004, mat::DARK);
    s.bx(vec3(0.0, 0.066, 0.045), vec3(0.046, 0.040, 0.082), 0.024, mat::LEATHER);
    s.bx(vec3(0.0, 0.060, 0.098), vec3(0.048, 0.034, 0.036), 0.018, mat::STEEL);
    s.bx(vec3(0.0, 0.145, -0.070), vec3(0.046, 0.125, 0.058), 0.022, mat::LEATHER);
    for y in [0.13, 0.19, 0.25] {
        s.bx(vec3(0.0, y, -0.068), vec3(0.049, 0.011, 0.061), 0.004, mat::DARK);
        s.bx(vec3(0.022, y, -0.006), vec3(0.013, 0.014, 0.004), 0.002, mat::STEEL);
    }
}

/// La tuta da lavoro sulla gruccia: stoffa, quindi scolpita. L'origine è la gruccia.
pub fn overall() -> Grid {
    Grid::sculpt(vec3(-0.27, -1.30, -0.14), vec3(0.27, 0.06, 0.16), 0.014, |p| {
        let q = vec3(p.x.abs(), p.y, p.z);
        let sway = 0.012 * (p.y * 7.0).sin();
        let r = vec3(p.x - sway, p.y, p.z);
        let rq = vec3(r.x.abs(), r.y, r.z);
        // pieghe che scendono dalle spalle e si allargano in basso
        let fold = 0.010 * (r.x * 62.0 + 1.6 * (r.y * 5.0).sin()).sin() * (0.35 - r.y * 0.6).clamp(0.2, 1.0);
        let chest = model::bx(r, vec3(0.0, -0.30, 0.0), vec3(0.150, 0.26, 0.058), 0.05);
        let yoke = model::cap(q, vec3(0.03, -0.035, 0.0), vec3(0.165, -0.085, 0.0), 0.040, 0.044);
        let arm = model::cap(q, vec3(0.180, -0.10, 0.0), vec3(0.205, -0.36, 0.02), 0.046, 0.042)
            .min(model::cap(q, vec3(0.205, -0.36, 0.02), vec3(0.200, -0.70, 0.030), 0.042, 0.050));
        let leg = model::cap(rq, vec3(0.070, -0.56, 0.0), vec3(0.076, -1.16, 0.005), 0.066, 0.074);
        // maniche e gambe vuote: tagliate di netto, e schiacciate davanti e dietro
        let arm = model::both(arm, -0.64 - r.y);
        let leg = model::both(leg, -1.12 - r.y);
        let cloth = model::blend(model::blend(chest, yoke, 0.03), leg, 0.03).min(arm) + fold;
        let hollow = model::cap(q, vec3(0.200, -0.80, 0.030), vec3(0.200, -0.60, 0.030), 0.034, 0.034)
            .min(model::cap(rq, vec3(0.076, -1.30, 0.005), vec3(0.076, -1.08, 0.005), 0.054, 0.054));
        let cloth = model::both(cloth, -hollow);
        let belt = model::bx(r, vec3(0.0, -0.545, 0.0), vec3(0.152, 0.017, 0.068), 0.012);
        let zip = model::bx(r, vec3(0.0, -0.29, 0.062), vec3(0.008, 0.24, 0.010), 0.003);
        let band = (r.y + 0.97).abs() < 0.026 || (r.y + 0.40).abs() < 0.024;
        let collar = model::hoop(p, vec3(0.0, -0.022, 0.004), Vec3::Y, 0.045, 0.018);
        let patch = model::bx(r, vec3(0.080, -0.24, 0.060), vec3(0.036, 0.026, 0.010), 0.004);
        let out = model::add((0, 9.0), if band { mat::TAPE } else { mat::SUIT }, cloth);
        let out = model::add(out, mat::DARK, belt.min(collar));
        let out = model::add(out, mat::STEEL, zip.max(r.y + 0.06));
        model::add(out, mat::PLATE, patch)
    })
}

// ---------------------------------------------------------------- rastrelliera

fn rack(s: &mut Smith) {
    // pannello forato davvero, con dietro il buio e una cornice
    s.holed(vec3(0.0, 1.46, -0.215), IVec2::new(18, 10), 0.2, 0.021, 0.03, mat::IRON);
    s.bx(vec3(0.0, 1.46, -0.275), vec3(1.84, 1.06, 0.012), 0.0, mat::DARK);
    for y in [0.485, 2.475] {
        s.bx(vec3(0.0, y, -0.22), vec3(1.84, 0.025, 0.03), 0.004, mat::STEEL);
    }
    for x in [-1.0, 1.0] {
        s.within(put(Vec3::X * 1.92 * x, 0.0), |s| {
            // montante a C, piede, fazzoletto
            s.bx(vec3(0.0, 1.25, -0.27), vec3(0.075, 1.25, 0.014), 0.004, mat::STRIPE);
            for z in [-0.284, -0.044] {
                s.bx(vec3(x * 0.061, 1.25, (z - 0.164) * 0.5), vec3(0.014, 1.25, 0.120), 0.004, mat::STRIPE);
            }
            s.bx(vec3(0.0, 1.25, -0.044), vec3(0.075, 1.25, 0.014), 0.004, mat::STRIPE);
            s.bx(vec3(0.0, 0.014, 0.0), vec3(0.12, 0.014, 0.36), 0.005, mat::DARK);
            for z in [-0.30, 0.30] {
                s.rod(vec3(0.0, 0.026, z), vec3(0.0, 0.050, z), 0.026, 6, mat::STEEL);
            }
            let side = [vec2(-0.03, 0.028), vec2(0.27, 0.028), vec2(0.27, 0.05), vec2(-0.03, 0.62)];
            s.pull(Vec3::ZERO, (Vec3::Z, Vec3::Y), &side, (-0.010, 0.010), Vec2::ZERO, mat::DARK);
            for y in [0.62, 1.45, 2.28] {
                s.rod(vec3(0.0, y, -0.032), vec3(0.0, y, -0.016), 0.022, 6, mat::STEEL);
            }
        });
    }
    // cassettiera
    s.bx(vec3(0.0, 0.235, 0.005), vec3(1.80, 0.175, 0.270), 0.006, mat::DARK);
    for k in 0..4 {
        let c = vec3((k as f32 - 1.5) * 0.89, 0.235, 0.285);
        s.bx(c, vec3(0.432, 0.158, 0.012), 0.005, mat::PAINT);
        let w = area(c.x - 0.385, c.y - 0.115, c.x + 0.385, c.y + 0.115);
        s.sheet(w, c.z + 0.0125, &[Press(w, 0.007, 0.009)], mat::PAINT);
        let z = c.z + 0.019;
        let pull = [(-0.11, 0.0), (-0.11, 0.030), (-0.098, 0.040), (0.098, 0.040), (0.11, 0.030), (0.11, 0.0)];
        s.wire(&pull.map(|(x, d)| vec3(c.x + x, c.y + 0.015, z + d)), 0.0085, 8, mat::STEEL);
        for x in [-0.11, 0.11] {
            s.bx(vec3(c.x + x, c.y + 0.015, z), vec3(0.018, 0.022, 0.003), 0.001, mat::STEEL);
        }
        s.bx(vec3(c.x, c.y + 0.078, z), vec3(0.062, 0.022, 0.003), 0.001, mat::ARMOR);
        s.digits(vec3(c.x, c.y + 0.078, z + 0.004), 0.028, &format!("{}", k + 1), mat::DARK);
    }
    // piano: tre assi, con la testa ferrata
    for k in 0..3 {
        s.bx(vec3(0.0, 0.445, -0.145 + 0.212 * k as f32), vec3(1.812, 0.032, 0.103), 0.007, mat::WOOD_X);
    }
    for x in [-1.72, 0.0, 1.72] {
        s.bx(vec3(x, 0.4785, 0.067), vec3(0.030, 0.003, 0.315), 0.001, mat::STEEL);
        for z in [-0.18, 0.05, 0.30] {
            s.rod(vec3(x, 0.48, z), vec3(x, 0.489, z), 0.012, 8, mat::DARK);
        }
    }
    // tettuccio con il tubo di luce
    let hood = [vec2(-0.31, 0.0), vec2(0.13, 0.0), vec2(0.13, 0.055), vec2(-0.31, 0.125)];
    s.pull(vec3(0.0, 2.50, 0.0), (Vec3::Z, Vec3::Y), &hood, (-2.00, 2.00), Vec2::ZERO, mat::DARK);
    s.bx(vec3(0.0, 2.488, 0.02), vec3(1.72, 0.012, 0.06), 0.003, mat::STEEL);
    s.rod(vec3(-1.66, 2.462, 0.02), vec3(1.66, 2.462, 0.02), 0.020, 12, mat::HALO);
    for x in [-1.67, 1.67] {
        s.bx(vec3(x, 2.462, 0.02), vec3(0.025, 0.026, 0.028), 0.005, mat::DARK);
    }
    // ganci: spina nel foro, braccio, punta all'insù
    for (x, y) in HOOKS {
        let o = vec3(x, y, -0.215);
        s.bx(o + Vec3::Z * 0.004, vec3(0.020, 0.036, 0.004), 0.002, mat::STEEL);
        let path = [(0.0, 0.0), (0.0, 0.185), (0.010, 0.200), (0.045, 0.205)];
        s.wire(&path.map(|(y, z)| o + vec3(0.0, y, z)), 0.0095, 8, mat::STEEL);
        s.rod(o + vec3(0.0, 0.040, 0.205), o + vec3(0.0, 0.052, 0.205), 0.013, 8, mat::STRIPE);
    }
}
const HOOKS: [(f32, f32); 6] = [(-0.05, 2.02), (0.30, 2.02), (-0.03, 1.51), (0.12, 1.51), (-0.7, 0.96), (0.5, 0.96)];

// ---------------------------------------------------------------- tavolo

/// Anello a sezione rettangolare smussata tra due raggi e due quote.
fn hoop(r0: f32, r1: f32, y0: f32, y1: f32, e: f32) -> [Vec2; 9] {
    let p = [(r0 + e, y0), (r1 - e, y0), (r1, y0 + e), (r1, y1 - e), (r1 - e, y1), (r0 + e, y1), (r0, y1 - e), (r0, y0 + e)];
    let p = p.map(Vec2::from);
    std::array::from_fn(|k| p[k % 8])
}

fn table(s: &mut Smith) {
    let (high, r) = TABLE;
    let full = (0.0, TAU);
    let top = [vec2(0.0, high - 0.055), vec2(r - 0.03, high - 0.055), vec2(r - 0.03, high), vec2(0.0, high)];
    s.turn(Vec3::ZERO, &top, full, 64, true, 0.0, mat::IRON);
    // orlo in otto settori, ognuno con le sue viti, e un filo d'acciaio sopra
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let gap = 0.006;
        let arc = (a + gap, a + TAU / 8.0 - gap);
        s.turn(Vec3::ZERO, &hoop(r - 0.030, r + 0.030, high - 0.085, high + 0.075, 0.006), arc, 10, true, 0.0, mat::STRIPE);
        for d in [0.07, TAU / 8.0 - 0.07] {
            let dir = vec3((a + d).cos(), 0.0, (a + d).sin());
            let at = dir * (r + 0.028) + Vec3::Y * (high - 0.005);
            s.rod(at, at + dir * 0.012, 0.014, 6, mat::DARK);
        }
    }
    s.turn(Vec3::ZERO, &hoop(r - 0.038, r + 0.038, high + 0.075, high + 0.095, 0.005), full, 72, true, 0.0, mat::STEEL);
    // colonna: fusto svasato, collari imbullonati, sei mensole, dodici coste
    let stem = [vec2(0.52, 0.09), vec2(0.40, 0.20), vec2(0.34, 0.34), vec2(0.34, high - 0.20)];
    s.turn(Vec3::ZERO, &stem, full, 40, true, 0.0, mat::STEEL);
    s.turn(Vec3::ZERO, &hoop(0.10, 0.75, 0.0, 0.045, 0.010), full, 48, true, 0.0, mat::IRON);
    s.turn(Vec3::ZERO, &hoop(0.10, 0.54, 0.045, 0.095, 0.010), full, 48, true, 0.0, mat::DARK);
    s.turn(Vec3::ZERO, &hoop(0.10, 0.42, high - 0.21, high - 0.12, 0.010), full, 40, true, 0.0, mat::DARK);
    for k in 0..12 {
        s.within(put(Vec3::ZERO, k as f32 / 12.0 * TAU), |s| {
            if k % 2 == 0 {
                let arm = [vec2(0.33, high - 0.36), vec2(0.40, high - 0.36), vec2(r - 0.10, high - 0.11), vec2(r - 0.10, high - 0.055), vec2(0.33, high - 0.055)];
                s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &arm, (-0.014, 0.014), Vec2::ZERO, mat::STEEL);
            } else {
                s.bx(vec3(0.345, 0.50, 0.0), vec3(0.014, 0.17, 0.016), 0.005, mat::DARK);
            }
            s.rod(vec3(0.655, 0.043, 0.0), vec3(0.655, 0.070, 0.0), 0.026, 6, mat::DARK);
        });
    }
    // pulsantiera inclinata verso chi arriva
    let desk = Transform::from_xyz(0.0, high - 0.005, r + 0.095).with_rotation(Quat::from_rotation_x(0.45));
    s.bx(vec3(0.0, high - 0.09, r + 0.06), vec3(0.20, 0.035, 0.05), 0.006, mat::STEEL);
    s.within(desk, |s| {
        s.bx(Vec3::ZERO, vec3(0.36, 0.045, 0.085), 0.010, mat::DARK);
        s.bx(Vec3::Y * 0.044, vec3(0.335, 0.004, 0.066), 0.002, mat::STEEL);
        for (k, m) in [mat::VISOR, mat::VISOR, mat::STRIPE, mat::STRIPE].into_iter().enumerate() {
            let c = vec3((k as f32 - 1.5) * 0.115, 0.046, 0.012);
            s.rod(c, c + Vec3::Y * 0.010, 0.032, 20, mat::DARK);
            s.rod(c + Vec3::Y * 0.008, c + Vec3::Y * 0.024, 0.023, 20, m);
            s.bx(c + vec3(0.0, 0.002, -0.046), vec3(0.030, 0.002, 0.007), 0.0, mat::ARMOR);
        }
        // la leva
        s.rod(vec3(0.275, 0.046, 0.0), vec3(0.275, 0.058, 0.0), 0.034, 16, mat::DARK);
        s.rod(vec3(0.275, 0.05, 0.0), vec3(0.290, 0.150, -0.02), 0.009, 10, mat::STEEL);
        s.rod(vec3(0.287, 0.135, -0.017), vec3(0.293, 0.172, -0.024), 0.019, 14, mat::PAINT);
    });
}

// ---------------------------------------------------------------- banco dei miracoli

fn altar(s: &mut Smith) {
    let stone = mat::CONCRETE;
    s.bx(vec3(0.0, 0.08, 0.0), vec3(0.78, 0.08, 1.38), 0.014, stone);
    s.bx(vec3(0.0, 0.215, 0.0), vec3(0.68, 0.055, 1.26), 0.022, stone);
    s.bx(vec3(0.0, 0.285, 0.0), vec3(0.60, 0.018, 1.18), 0.006, stone);
    // il nucleo sta indietro: le nicchie sono vuote davvero
    s.bx(vec3(0.0, 0.58, 0.0), vec3(0.37, 0.30, 1.00), 0.0, stone);
    let (y0, y1, spring, r) = (0.30, 0.86, 0.60, 0.205);
    for face in [-1.0, 1.0] {
        let turn = if face > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        s.within(put(vec3(face * 0.37, 0.0, 0.0), turn), |s| {
            let deep = 0.09;
            // lesene tra una nicchia e l'altra
            for (x, h) in [(-0.93, 0.105), (-0.31, 0.105), (0.31, 0.105), (0.93, 0.105)] {
                s.bx(vec3(x, (y0 + y1) * 0.5, deep * 0.5), vec3(h, (y1 - y0) * 0.5, deep * 0.5), 0.006, stone);
            }
            for u in [-0.62, 0.0, 0.62] {
                // l'arco: spicchi tra la curva e la mensa
                let n = 14;
                for k in 0..n {
                    let at = |k: i32| {
                        let a = k as f32 / n as f32 * PI;
                        vec2(u - r * a.cos(), spring + (r * a.sin()) * 0.98)
                    };
                    let (a, b) = (at(k), at(k + 1));
                    let up = |p: Vec2, z: f32| p.extend(z);
                    s.flat(&[up(a, deep), up(b, deep), vec3(b.x, y1, deep), vec3(a.x, y1, deep)], Vec3::Z, stone);
                    let mid = vec2(u, spring) - (a + b) * 0.5;
                    s.flat(&[up(a, deep), up(b, deep), up(b, 0.0), up(a, 0.0)], mid.extend(0.0), stone);
                    // ghiera in rilievo
                    let (c, d) = (vec2(u, spring) + (a - vec2(u, spring)) * 1.14, vec2(u, spring) + (b - vec2(u, spring)) * 1.14);
                    let z = deep + 0.012;
                    s.flat(&[up(a, z), up(b, z), up(d, z), up(c, z)], Vec3::Z, stone);
                    s.flat(&[up(c, z), up(d, z), up(d, deep), up(c, deep)], -mid.extend(0.0), stone);
                }
                s.bx(vec3(u, 0.325, 0.05), vec3(0.205, 0.025, 0.045), 0.005, stone);
                // aureola appesa nella nicchia: due cerchi tenuti da tre perni
                let c = vec3(u, 0.585, 0.045);
                for (r, w) in [(0.112, 0.014), (0.080, 0.006)] {
                    let ring: Vec<Vec3> =
                        (0..=36).map(|k| c + (Vec2::from_angle(k as f32 / 36.0 * TAU) * r).extend(0.0)).collect();
                    s.wire(&ring, w, 10, mat::BRASS);
                }
                for k in 0..3 {
                    let d = Vec2::from_angle((k as f32 / 3.0 + 0.25) * TAU).extend(0.0);
                    s.rod(c + d * 0.078, c + d * 0.112, 0.006, 6, mat::BRASS);
                }
            }
        });
    }
    // testate con uno specchio
    for face in [-1.0, 1.0] {
        let turn = if face > 0.0 { 0.0 } else { PI };
        s.within(put(vec3(0.0, 0.0, face * 1.00), turn), |s| {
            s.bx(vec3(0.0, 0.58, 0.02), vec3(0.455, 0.28, 0.02), 0.004, stone);
            let w = area(-0.40, 0.34, 0.40, 0.82);
            s.sheet(w, 0.0405, &[Press(area(-0.34, 0.39, 0.34, 0.77), -0.018, 0.022)], stone);
        });
    }
    // colonnine tornite agli angoli
    let shaft = [
        (0.0, 0.303), (0.100, 0.303), (0.100, 0.345), (0.088, 0.352), (0.092, 0.366), (0.088, 0.380), (0.066, 0.392),
        (0.074, 0.560), (0.062, 0.752), (0.076, 0.762), (0.076, 0.776), (0.066, 0.784), (0.098, 0.824), (0.098, 0.860), (0.0, 0.860),
    ]
    .map(Vec2::from);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        s.turn(vec3(x * 0.50, 0.0, z * 1.07), &shaft, (0.0, TAU), 24, true, 0.0, stone);
    }
    s.bx(vec3(0.0, 0.882, 0.0), vec3(0.585, 0.022, 1.155), 0.012, stone);
    s.bx(vec3(0.0, 0.952, 0.0), vec3(0.64, 0.048, 1.22), 0.012, stone);
    // tre lastre di ferro avvitate, e sopra l'incastro per i pezzi
    for k in 0..3 {
        let z = (k as f32 - 1.0) * 0.635;
        s.bx(vec3(-0.20, 1.008, z), vec3(0.32, 0.009, 0.312), 0.004, mat::IRON);
        for (x, d) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = vec3(-0.20 + x * 0.285, 1.016, z + d * 0.277);
            s.rod(c, c + Vec3::Y * 0.008, 0.014, 6, mat::DARK);
        }
    }
    // culla: base, due guance, tre correnti
    s.bx(vec3(0.33, 1.045, 0.0), vec3(0.155, 0.045, 1.00), 0.008, mat::STEEL);
    for z in [-1.0, 1.0] {
        let cheek = [vec2(-0.155, 0.0), vec2(0.155, 0.0), vec2(0.155, 0.34), vec2(0.06, 0.34), vec2(-0.155, 0.16)];
        s.pull(vec3(0.33, 1.0, z), (Vec3::X, Vec3::Y), &cheek, (-0.016, 0.016), Vec2::ZERO, mat::STEEL);
    }
    for (x, y) in [(0.455, 1.30), (0.455, 1.18), (0.20, 1.12)] {
        s.rod(vec3(x, y, -1.0), vec3(x, y, 1.0), 0.013, 10, mat::DARK);
    }
    for k in 0..4 {
        s.within(put(vec3(0.33, 1.09, -0.72 + 0.48 * k as f32), 0.0), cartridge);
    }
}
/// Una cartuccia in piedi nella sua sede: fondello, bossolo rigato, finestra accesa, colletto, chiodo.
fn cartridge(s: &mut Smith) {
    let full = (0.0, TAU);
    let mut turn = |p: &[(f32, f32)], m: u8| {
        let p: Vec<Vec2> = p.iter().map(|p| Vec2::from(*p)).collect();
        s.turn(Vec3::ZERO, &p, full, 28, true, 0.0, m);
    };
    turn(&[(0.0, 0.0), (0.125, 0.0), (0.125, 0.030), (0.118, 0.037), (0.0, 0.037)], mat::DARK);
    turn(&[(0.0, 0.037), (0.098, 0.037), (0.098, 0.052), (0.080, 0.060), (0.080, 0.070)], mat::STEEL);
    let mut body = vec![(0.080, 0.070), (0.088, 0.076)];
    for y in [0.110, 0.142, 0.330, 0.362] {
        body.extend([(0.088, y - 0.009), (0.081, y - 0.005), (0.081, y + 0.005), (0.088, y + 0.009)]);
    }
    body.extend([(0.088, 0.392), (0.080, 0.400)]);
    turn(&body, mat::STRIPE);
    turn(&[(0.0, 0.222), (0.0905, 0.222), (0.0905, 0.258), (0.0, 0.258)], mat::VISOR);
    turn(&[(0.080, 0.400), (0.100, 0.404), (0.100, 0.430), (0.092, 0.438), (0.060, 0.442)], mat::STEEL);
    turn(&[(0.060, 0.442), (0.046, 0.462), (0.040, 0.520), (0.0, 0.680)], mat::STEEL);
    for k in 0..4 {
        s.within(put(Vec3::ZERO, (k as f32 + 0.5) * FRAC_PI_2), |s| {
            s.bx(vec3(0.089, 0.240, 0.0), vec3(0.006, 0.058, 0.010), 0.002, mat::STEEL);
        });
    }
}

// ---------------------------------------------------------------- porta del campo prova

fn gate(s: &mut Smith) {
    for side in [-1.0, 1.0] {
        s.within(put(vec3(0.0, 0.0, 1.02 * side), 0.0), |s| {
            // trave ad H verniciata a fasce oblique
            let parts = [
                (vec2(0.0, 0.0), vec2(0.011, 0.132)),
                (vec2(0.0, -0.145), vec2(0.172, 0.013)),
                (vec2(0.0, 0.145), vec2(0.172, 0.013)),
            ];
            let (pitch, foot, top) = (0.24_f32, 0.028_f32, 2.53_f32);
            for (c, h) in parts {
                let shape = cut(h, 0.0035).map(|p| p + c);
                let mut y = foot;
                let mut k = 0;
                while y < top {
                    let to = (y + pitch).min(top);
                    let m = if k % 2 == 0 { mat::DARK } else { mat::STRIPE };
                    s.pull(Vec3::ZERO, (Vec3::Z, Vec3::X), &shape.map(|p| p.yx()), (y, to), vec2(0.0, -0.6), m);
                    (y, k) = (to, k + 1);
                }
            }
            s.bx(vec3(0.0, 0.014, 0.0), vec3(0.30, 0.014, 0.30), 0.005, mat::STEEL);
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let c = vec3(x * 0.24, 0.026, z * 0.24);
                s.rod(c, c + Vec3::Y * 0.006, 0.042, 16, mat::STEEL);
                s.rod(c, c + Vec3::Y * 0.030, 0.030, 6, mat::DARK);
                s.rod(c, c + Vec3::Y * 0.050, 0.014, 10, mat::STEEL);
            }
            // fazzoletti al piede e irrigidimenti nell'anima
            for x in [-1.0, 1.0] {
                let fin = [vec2(0.011, 0.028), vec2(0.285, 0.028), vec2(0.285, 0.05), vec2(0.09, 0.30), vec2(0.011, 0.30)].map(|p| vec2(p.x * x, p.y));
                s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &fin, (-0.010, 0.010), Vec2::ZERO, mat::STEEL);
                for y in [0.85, 1.65] {
                    s.bx(vec3(x * 0.085, y, 0.0), vec3(0.080, 0.008, 0.131), 0.003, mat::STEEL);
                }
            }
            s.bx(vec3(0.0, 2.52, 0.0), vec3(0.21, 0.012, 0.19), 0.004, mat::STEEL);
            // squadra sotto la trave
            let brace = [vec2(0.158, 2.10), vec2(0.158, 2.508), vec2(0.52, 2.508), vec2(0.50, 2.48)].map(|p| vec2(-side * p.x, p.y));
            s.pull(Vec3::ZERO, (Vec3::Z, Vec3::Y), &brace, (-0.012, 0.012), Vec2::ZERO, mat::STEEL);
        });
    }
    // trave a cassone: due ali e l'anima arretrata, con le costole
    s.bx(vec3(0.0, 2.67, 0.0), vec3(0.155, 0.12, 1.28), 0.0, mat::IRON);
    for y in [2.546, 2.796] {
        s.bx(vec3(0.0, y, 0.0), vec3(0.20, 0.014, 1.30), 0.004, mat::STEEL);
    }
    for k in 0..5 {
        let z = (k as f32 - 2.0) * 0.62;
        for x in [-1.0, 1.0] {
            s.bx(vec3(x * 0.172, 2.671, z), vec3(0.018, 0.111, 0.012), 0.003, mat::STEEL);
            for d in [-0.07, 0.07] {
                if (z + d).abs() < 1.27 {
                    let c = vec3(x * 0.155, 2.67, z + d);
                    s.rod(c, c + Vec3::X * x * 0.016, 0.020, 6, mat::DARK);
                }
            }
        }
    }
    // plafoniera
    let shade = [vec2(-0.06, 0.0), vec2(0.06, 0.0), vec2(0.10, -0.075), vec2(-0.10, -0.075)];
    s.pull(vec3(0.0, 2.53, 0.0), (Vec3::Y, Vec3::X), &shade.map(|p| p.yx()), (-0.52, 0.52), Vec2::ZERO, mat::DARK);
    s.bx(vec3(0.0, 2.452, 0.0), vec3(0.072, 0.010, 0.48), 0.003, mat::HALO);
}
// ---------------------------------------------------------------- botola

fn curb(s: &mut Smith) {
    let (r0, r1) = (HATCH_R + 0.05, HATCH_R + 0.31);
    let n = 36;
    let lean = 0.55;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let m = if k % 2 == 0 { mat::STRIPE } else { mat::DARK };
        let wall = [vec2(r1, 0.05), vec2(r1, CURB - 0.085), vec2(r0, CURB - 0.085), vec2(r0, 0.05), vec2(r1, 0.05)];
        s.turn(Vec3::ZERO, &wall, (a, a + TAU / n as f32), 3, true, lean, m);
    }
    // un colletto sotto il piano nasconde il taglio delle lastre
    s.turn(Vec3::ZERO, &hoop(r0 + 0.01, r1, -0.16, 0.0, 0.002), (0.0, TAU), 108, true, 0.0, mat::DARK);
    s.turn(Vec3::ZERO, &hoop(r0, r1 + 0.04, 0.0, 0.055, 0.008), (0.0, TAU), 108, true, 0.0, mat::STEEL);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let arc = (a + 0.004, a + TAU / 12.0 - 0.004);
        s.turn(Vec3::ZERO, &hoop(r0 - 0.02, r1 + 0.02, CURB - 0.085, CURB, 0.010), arc, 9, true, 0.0, mat::STEEL);
        s.within(put(Vec3::ZERO, a), |s| {
            s.bx(vec3(r1 + 0.012, 0.29, 0.0), vec3(0.018, 0.240, 0.030), 0.005, mat::STEEL);
            for y in [0.12, 0.29, 0.46] {
                s.rod(vec3(r1 + 0.028, y, 0.0), vec3(r1 + 0.042, y, 0.0), 0.016, 6, mat::DARK);
            }
        });
        for d in [0.06, TAU / 12.0 - 0.06] {
            let c = vec3((a + d).cos(), 0.0, (a + d).sin()) * (HATCH_R + 0.18) + Vec3::Y * (CURB - 0.002);
            s.rod(c, c + Vec3::Y * 0.014, 0.024, 6, mat::DARK);
        }
    }
}

// ---------------------------------------------------------------- casse

fn crate_(s: &mut Smith, size: f32) {
    let h = size * 0.5;
    let seed = (size * 100.0) as i32;
    s.bx(vec3(0.0, h, 0.0), Vec3::splat(h - 0.075), 0.0, mat::DARK);
    let n = (size / 0.19).round() as i32;
    let plank = size / n as f32;
    let (w, t) = (0.052, 0.015);
    // sei facce uguali, ognuna girata al suo posto
    let sides = [
        Quat::IDENTITY,
        Quat::from_rotation_y(FRAC_PI_2),
        Quat::from_rotation_y(PI),
        Quat::from_rotation_y(-FRAC_PI_2),
        Quat::from_rotation_x(-FRAC_PI_2),
        Quat::from_rotation_x(FRAC_PI_2),
    ];
    for (f, q) in sides.into_iter().enumerate() {
        s.within(Transform::from_translation(Vec3::Y * h).with_rotation(q), |s| {
            let wood = if f % 2 == 0 || f == 5 { mat::WOOD_X } else { mat::WOOD_Z };
            for k in 0..n {
                let j = |i: u32| hash3(IVec3::new(k, f as i32, seed), i) - 0.5;
                let c = vec3(0.0, (k as f32 + 0.5) * plank - h, h - 0.062 + 0.010 * j(1));
                let t = Transform::from_translation(c).with_rotation(Quat::from_rotation_z(0.012 * j(2)));
                s.within(t, |s| {
                    s.bx(Vec3::ZERO, vec3(h - 0.05, plank * 0.5 - 0.008, 0.012), 0.004, wood);
                    for x in [-1.0, 1.0] {
                        let c = vec3(x * (h - 0.135), 0.0, 0.011);
                        s.rod(c, c + Vec3::Z * 0.004, 0.007, 6, mat::DARK);
                    }
                });
            }
            // telaio: montanti interi, traversi in mezzo
            let z = h - 0.004 - t;
            let up = if f >= 4 { mat::WOOD_Z } else { mat::WOOD };
            for x in [-1.0, 1.0] {
                s.bx(vec3(x * (h - w - 0.004), 0.0, z), vec3(w, h - 0.004, t), 0.005, up);
                s.bx(vec3(0.0, x * (h - w - 0.004), z), vec3(h - 2.0 * w - 0.008, w, t), 0.005, wood);
            }
            if f < 4 {
                let long = (h - 2.0 * w) * std::f32::consts::SQRT_2 - w * 0.98;
                let t2 = Transform::from_translation(Vec3::Z * (z - 0.004)).with_rotation(Quat::from_rotation_z(PI * 0.25));
                s.within(t2, |s| s.bx(Vec3::ZERO, vec3(long, w * 0.92, t), 0.005, mat::WOOD));
            }
            // squadre di lamiera negli angoli: un triangolo per faccia
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let l = 0.19;
                let p = [vec2(0.0, 0.0), vec2(l, 0.0), vec2(l, 0.022), vec2(0.022, l), vec2(0.0, l)];
                let p = p.map(|p| vec2(x * (h + 0.003 - p.x), y * (h + 0.003 - p.y)));
                s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &p, (h - 0.006, h + 0.003), Vec2::ZERO, mat::STEEL);
                for b in [vec2(0.125, 0.036), vec2(0.036, 0.125)] {
                    let c = vec3(x * (h - b.x), y * (h - b.y), h + 0.002);
                    s.rod(c, c + Vec3::Z * 0.008, 0.013, 6, mat::DARK);
                }
            }
        });
    }
}

// ---------------------------------------------------------------- container

fn container(s: &mut Smith) {
    let d = vec3(2.08, 1.52, 1.28);
    let paint = mat::IRON;
    // telaio e blocchi d'angolo
    let e = 0.045;
    for (y, z) in [(e, e), (d.y - e, e), (e, d.z - e), (d.y - e, d.z - e)] {
        s.bx(vec3(d.x * 0.5, y, z), vec3(d.x * 0.5 - 0.02, e - 0.004, e - 0.004), 0.006, paint);
    }
    for x in [e, d.x - e] {
        for z in [e, d.z - e] {
            s.bx(vec3(x, d.y * 0.5, z), vec3(e - 0.004, d.y * 0.5 - 0.02, e - 0.004), 0.006, paint);
            for y in [0.055, d.y - 0.055] {
                let c = vec3(x + (d.x * 0.5 - x).signum() * 0.030, y, z + (d.z * 0.5 - z).signum() * 0.02);
                s.bx(c, vec3(0.078, 0.057, 0.068), 0.008, mat::DARK);
            }
        }
        for y in [e, d.y - e] {
            s.bx(vec3(x, y, d.z * 0.5), vec3(e - 0.004, e - 0.004, d.z * 0.5 - 0.02), 0.006, paint);
        }
    }
    // lamiera grecata: tratti piani e pieghe oblique
    let wave = |s: &mut Smith, o: Vec3, u: Vec3, v: Vec3, long: f32, tall: f32| {
        let n = u.cross(v);
        let pitch = long / (long / 0.24).round();
        let turns = (long / pitch).round() as i32;
        for k in 0..turns {
            let x = k as f32 * pitch;
            let bend = [(0.0, 0.0), (0.34, 0.0), (0.50, -0.034), (0.84, -0.034), (1.0, 0.0)];
            for w in bend.windows(2) {
                let at = |q: (f32, f32), y: f32| o + u * (x + q.0 * pitch) + v * y + n * q.1;
                let slope = vec2(w[1].0 - w[0].0, (w[1].1 - w[0].1) / pitch);
                let nor = n * slope.x - u * slope.y;
                s.flat(&[at(w[0], 0.0), at(w[1], 0.0), at(w[1], tall), at(w[0], tall)], nor, paint);
            }
        }
    };
    let (l, t, b) = (d.x - 4.0 * e, d.y - 4.0 * e, 2.0 * e);
    wave(s, vec3(b, b, d.z - 0.016), Vec3::X, Vec3::Y, l, t);
    wave(s, vec3(d.x - b, b, 0.016), Vec3::NEG_X, Vec3::Y, l, t);
    wave(s, vec3(b, d.y - 0.012, d.z - b), Vec3::X, Vec3::NEG_Z, l, d.z - 2.0 * b);
    wave(s, vec3(0.016, b, b), Vec3::Z, Vec3::Y, d.z - 2.0 * b, t);
    // le due ante, con le aste, le camme e le maniglie
    let half = (d.z - 2.0 * b) * 0.5;
    s.bx(vec3(d.x - 0.07, d.y * 0.5, d.z * 0.5), vec3(0.01, t * 0.5, half), 0.0, mat::DARK);
    for k in [-1.0, 1.0] {
        s.within(put(vec3(d.x - 0.040, 0.0, d.z * 0.5 + k * half * 0.5), FRAC_PI_2), |s| {
            let (w, y0, y1) = (half * 0.5 - 0.005, b + 0.006, d.y - b - 0.006);
            s.bx(vec3(0.0, (y0 + y1) * 0.5, -0.008), vec3(w, (y1 - y0) * 0.5, 0.007), 0.001, paint);
            let whole = area(-w, y0, w, y1);
            let mut press = vec![Press(whole, 0.008, 0.008)];
            for j in 0..3 {
                let y = y0 + 0.06 + 0.42 * j as f32;
                press.push(Press(area(-w + 0.05, y, w - 0.05, y + 0.36), -0.012, 0.016));
            }
            s.sheet(whole, 0.0, &press, paint);
            for x in [-0.11, 0.11] {
                s.rod(vec3(x, y0 - 0.03, 0.030), vec3(x, y1 + 0.03, 0.030), 0.013, 10, mat::STEEL);
                for y in [y0 + 0.03, 0.5, 1.0, y1 - 0.03] {
                    s.bx(vec3(x, y, 0.020), vec3(0.030, 0.020, 0.018), 0.004, mat::DARK);
                }
                let y = 0.72 + 0.05 * x.signum();
                s.bx(vec3(x + 0.06 * x.signum() * -1.0, y, 0.048), vec3(0.085, 0.013, 0.006), 0.003, mat::STEEL);
            }
        });
    }
}
