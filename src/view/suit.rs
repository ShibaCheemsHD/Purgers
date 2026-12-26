//! L'angelo della compagnia di pulizie: tuta da lavoro, corazza, bombole, elmo a croce, ali d'acciaio.
use super::angel::Limb;
use crate::sim::model::{add, band, blend, both, bx, cap, disc, ell, folds, groove, hoop, tube};
use crate::sim::voxel::{Grid, mat};
use bevy::prelude::*;

type Shape = (u8, f32);
const NONE: Shape = (mat::AIR, 9.0);

/// Bombola verticale con fondo tondo, cerchi, valvola e tubo.
fn tank(o: Shape, p: Vec3, x: f32) -> Shape {
    let body = cap(p, vec3(x, 0.17, 0.225), vec3(x, 0.40, 0.225), 0.074, 0.074);
    let mut o = add(o, mat::STRIPE, body);
    for y in [0.16, 0.285, 0.41] {
        o = add(o, mat::STEEL, band(body, p.y - y, 0.011, 0.009));
    }
    o = add(o, mat::STEEL, disc(p, vec3(x, 0.487, 0.225), Vec3::Y, 0.034, 0.022, 0.006));
    o = add(o, mat::LEATHER, disc(p, vec3(x, 0.523, 0.225), Vec3::Y, 0.044, 0.010, 0.005));
    // targhetta
    add(o, mat::ARMOR, both(body - 0.005, bx(p, vec3(x, 0.345, 0.32), vec3(0.030, 0.030, 0.06), 0.008)))
}

fn body(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let a = p.z.atan2(p.x);
    let chest = bx(p, vec3(0.0, 0.32, 0.0), vec3(0.205, 0.185, 0.122), 0.095);
    let waist = bx(p, vec3(0.0, 0.08, 0.005), vec3(0.150, 0.16, 0.100), 0.085);
    let hip = bx(p, vec3(0.0, -0.065, 0.005), vec3(0.168, 0.085, 0.112), 0.075);
    let torso = blend(blend(chest, waist, 0.07), hip, 0.05) - folds(p.y, 0.10, 0.10, 55.0, a, 0.010);
    let mut o = add(NONE, mat::SUIT, torso - groove(p.x, 0.008, -0.006));
    // corazza davanti: due piastre che si incontrano a metà, coi bordi in rilievo
    let plate = bx(q, vec3(0.086, 0.335, -0.075), vec3(0.092, 0.135, 0.080), 0.045);
    let neck = vec2(p.x, p.y - 0.545).length() - 0.115;
    let plate = both(plate, -neck) + groove(p.y - 0.275 - q.x * 0.35, 0.007, 0.008);
    o = add(o, mat::ARMOR, plate);
    // placche dell'addome, a scalare
    for (y, w) in [(0.165, 0.112), (0.105, 0.100), (0.045, 0.090)] {
        o = add(o, mat::ARMOR, bx(p, vec3(0.0, y, -0.098), vec3(w, 0.025, 0.030), 0.014));
    }
    // lampada sul petto e stemma della compagnia: un'aureola
    let lamp = vec3(-0.095, 0.375, -0.158);
    o = add(o, mat::STEEL, disc(p, lamp, Vec3::Z, 0.037, 0.016, 0.005));
    o = add(o, mat::VISOR, disc(p, lamp, Vec3::Z, 0.024, 0.021, 0.006));
    o = add(o, mat::STRIPE, hoop(p, vec3(0.095, 0.375, -0.156), Vec3::Z, 0.027, 0.009));
    // spallacci e cinghia sul petto
    let over = o.1;
    let strap = band(over, q.x - 0.150, 0.019, 0.011).max(0.20 - p.y);
    o = add(o, mat::LEATHER, strap);
    o = add(o, mat::STEEL, bx(q, vec3(0.150, 0.262, -0.160), vec3(0.025, 0.017, 0.012), 0.005));
    // collare
    o = add(o, mat::DARK, cap(p, vec3(0.0, 0.46, 0.0), vec3(0.0, 0.56, 0.0), 0.092, 0.084));
    o = add(o, mat::STEEL, hoop(p, vec3(0.0, 0.508, 0.0), Vec3::Y, 0.108, 0.021));
    // cintura, fibbia, tasche
    let hips = hip.min(waist);
    o = add(o, mat::LEATHER, band(hips, p.y + 0.035, 0.026, 0.017));
    o = add(o, mat::STEEL, bx(p, vec3(0.0, -0.035, -0.128), vec3(0.040, 0.031, 0.013), 0.007));
    o = add(o, mat::STRIPE, hoop(p, vec3(0.0, -0.035, -0.142), Vec3::Z, 0.016, 0.006));
    for (x, z, s) in [(0.112, -0.122, 1.0), (0.085, 0.128, 1.15)] {
        let c = vec3(x, -0.062, z);
        o = add(o, mat::LEATHER, bx(q, c, vec3(0.038 * s, 0.046, 0.030), 0.012));
        o = add(o, mat::LEATHER, bx(q, c + Vec3::Y * 0.028, vec3(0.043 * s, 0.022, 0.036), 0.010));
        o = add(o, mat::STEEL, q.distance(c + vec3(0.0, 0.016, z.signum() * 0.036)) - 0.010);
    }
    // spruzzino al fianco destro e straccio al sinistro: sempre una ditta di pulizie è
    let s = vec3(0.196, -0.095, 0.02);
    o = add(o, mat::STEEL, cap(p, s - Vec3::Y * 0.045, s + Vec3::Y * 0.035, 0.034, 0.030));
    o = add(o, mat::STRIPE, band(p.xz().distance(s.xz()) - 0.034, p.y - s.y + 0.012, 0.018, 0.004));
    o = add(o, mat::DARK, cap(p, s + Vec3::Y * 0.06, s + vec3(0.0, 0.092, 0.0), 0.014, 0.014));
    o = add(o, mat::DARK, bx(p, s + vec3(0.0, 0.100, -0.018), vec3(0.013, 0.012, 0.036), 0.005));
    let sway = 0.012 * (p.z * 70.0 + p.y * 9.0).sin();
    o = add(o, mat::ARMOR, bx(p, vec3(-0.196 + sway, -0.135, 0.03), vec3(0.011, 0.105, 0.060), 0.008));
    // telaio dello zaino, bombole, colonna di tubi in mezzo
    o = add(o, mat::DARK, bx(p, vec3(0.0, 0.29, 0.135), vec3(0.135, 0.195, 0.030), 0.018));
    for y in [0.13, 0.45] {
        o = add(o, mat::STEEL, bx(p, vec3(0.0, y, 0.165), vec3(0.150, 0.014, 0.022), 0.006));
    }
    o = tank(o, p, 0.083);
    o = tank(o, p, -0.083);
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.12, 0.275), vec3(0.0, 0.44, 0.275), 0.013, 0.013));
    o = add(o, mat::STEEL, disc(p, vec3(0.0, 0.40, 0.300), Vec3::Z, 0.039, 0.014, 0.005));
    o = add(o, mat::VISOR, disc(p, vec3(0.0, 0.40, 0.304), Vec3::Z, 0.026, 0.016, 0.004));
    // tubi dalle valvole alle spalle
    let hose = tube(q, vec3(0.083, 0.525, 0.225), vec3(0.150, 0.62, 0.13), vec3(0.168, 0.44, 0.02), 0.014, 0.014).0;
    o = add(o, mat::DARK, hose - 0.002 * (p.y * 300.0).sin());
    // perni delle ali
    let hub = vec3(0.19, 0.42, 0.33);
    o = add(o, mat::STEEL, cap(q, vec3(0.110, 0.45, 0.165), hub, 0.026, 0.024));
    o = add(o, mat::STEEL, cap(q, vec3(0.110, 0.16, 0.165), hub, 0.013, 0.013));
    o = add(o, mat::DARK, q.distance(hub) - 0.042);
    o
}

fn head(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o = add(
        NONE,
        mat::DARK,
        cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, 0.08, 0.005), 0.080, 0.095) - 0.004 * (p.y * 210.0).sin(),
    );
    let face = blend(
        ell(p, vec3(0.0, 0.150, 0.0), vec3(0.126, 0.125, 0.142)),
        bx(p, vec3(0.0, 0.075, -0.065), vec3(0.070, 0.045, 0.078), 0.032),
        0.04,
    );
    o = add(o, mat::ARMOR, face + groove(q.x - 0.088 + (p.y - 0.10) * 0.4, 0.006, 0.006));
    // calotta da cantiere: falda, nervatura al centro, due ai lati
    let dome = ell(p, vec3(0.0, 0.185, 0.008), vec3(0.143, 0.150, 0.163));
    let low = 0.186 + (p.z + 0.05).max(0.0) * -0.42;
    o = add(o, mat::SUIT, both(dome, low - p.y));
    o = add(o, mat::SUIT, both(dome - 0.012, (p.y - low - 0.004).abs() - 0.010));
    let peak = both(ell(p, vec3(0.0, 0.200, -0.045), vec3(0.128, 0.10, 0.175)), (p.y - 0.200).abs() - 0.009);
    o = add(o, mat::SUIT, peak);
    o = add(o, mat::ARMOR, both(both(dome - 0.017, p.x.abs() - 0.021), low + 0.022 - p.y));
    o = add(o, mat::STRIPE, both(both(dome - 0.008, (q.x - 0.072).abs() - 0.008), low + 0.030 - p.y));
    // visiera a croce, incassata in una cornice scura
    let slot = bx(p, vec3(0.0, 0.158, -0.14), vec3(0.094, 0.021, 0.07), 0.008).min(bx(
        p,
        vec3(0.0, 0.122, -0.14),
        vec3(0.017, 0.062, 0.07),
        0.006,
    ));
    o = add(o, mat::DARK, both(face - 0.011, slot - 0.012));
    if slot < 0.0 {
        let glass = face - 0.003;
        o = (if glass < 0.0 { mat::VISOR } else { mat::AIR }, glass.max(slot));
    }
    // filtri ai lati della bocca
    for (m, r, t) in [(mat::STEEL, 0.036, 0.0), (mat::STRIPE, 0.039, 0.016), (mat::DARK, 0.026, 0.038)] {
        let dir = vec3(0.62, -0.22, -0.75).normalize();
        o = add(o, m, disc(q, vec3(0.074, 0.074, -0.118) + dir * t, dir, r, 0.016, 0.005));
    }
    // cuffie, e la lampada da casco
    o = add(o, mat::STEEL, disc(q, vec3(0.134, 0.150, 0.022), Vec3::X, 0.047, 0.020, 0.007));
    o = add(o, mat::STRIPE, disc(q, vec3(0.146, 0.150, 0.022), Vec3::X, 0.029, 0.019, 0.006));
    // paranuca e tubo che scende allo zaino
    o = add(
        o,
        mat::LEATHER,
        both(both(ell(p, vec3(0.0, 0.10, 0.012), vec3(0.137, 0.13, 0.152)), 0.055 - p.z), (p.y - 0.085).abs() - 0.055),
    );
    let hose = tube(p, vec3(0.0, 0.10, 0.145), vec3(0.0, 0.06, 0.215), vec3(0.0, -0.03, 0.185), 0.017, 0.017).0;
    add(o, mat::DARK, hose - 0.003 * (p.y * 260.0).sin())
}

fn halo(p: Vec3) -> Shape {
    let o = add(NONE, mat::HALO, hoop(p, Vec3::ZERO, Vec3::Y, 0.208, 0.018));
    // quattro attacchi d'acciaio: è una lampada da lavoro
    let a = p.x.abs().min(p.z.abs());
    add(o, mat::STEEL, both(hoop(p, Vec3::ZERO, Vec3::Y, 0.208, 0.027), a - 0.026))
}

fn upper(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let sleeve = cap(p, Vec3::ZERO, vec3(0.0, -0.27, 0.0), 0.070, 0.056);
    let sleeve = sleeve - folds(p.y, -0.21, 0.09, 75.0, a, 0.008) - folds(p.y, -0.09, 0.05, 80.0, a, 0.005);
    let mut o = add(NONE, mat::SUIT, sleeve);
    o = add(o, mat::STRIPE, band(sleeve, p.y + 0.150, 0.017, 0.005));
    o = add(o, mat::LEATHER, band(sleeve, p.y + 0.182, 0.009, 0.009));
    // spallaccio a tre lame sovrapposte, bordate, che seguono la spalla
    let shell = |c: Vec3, h: Vec3| {
        let d = bx(q, c, h, 0.052);
        both(d, -(d + 0.020))
    };
    let tilt = (q.x - 0.02) * 0.45;
    for (k, (grow, low)) in [(0.0, -0.108), (0.007, -0.062), (0.014, -0.014)].into_iter().enumerate() {
        let c = vec3(0.016, -0.014, 0.0);
        let h = vec3(0.078, 0.092, 0.084) + grow;
        let lame = both(shell(c, h), low - p.y + tilt);
        let lame = both(lame, -0.045 - q.x);
        o = add(o, mat::ARMOR, lame);
        let rim = both(both(bx(q, c, h, 0.052) - 0.004, (p.y - low - tilt - 0.007).abs() - 0.007), -0.045 - q.x);
        o = add(o, if k == 2 { mat::STRIPE } else { mat::STEEL }, rim);
    }
    for z in [-0.060, 0.060] {
        o = add(o, mat::STEEL, q.distance(vec3(0.100, 0.052, z)) - 0.014);
    }
    o
}

fn fore(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let sleeve = cap(p, Vec3::ZERO, vec3(0.0, -0.12, 0.0), 0.059, 0.056) - folds(p.y, -0.03, 0.06, 85.0, a, 0.007);
    let mut o = add(NONE, mat::SUIT, sleeve);
    // gomitiera
    o = add(o, mat::ARMOR, bx(p, vec3(0.0, -0.004, 0.050), vec3(0.040, 0.050, 0.024), 0.020));
    o = add(o, mat::LEATHER, band(sleeve, p.y + 0.012, 0.010, 0.006));
    // guanto lungo svasato, stretto da due cinghie
    let cuff = cap(p, vec3(0.0, -0.085, 0.0), vec3(0.0, -0.25, 0.0), 0.070, 0.044);
    let cuff = both(cuff, p.y + 0.075);
    o = add(o, mat::LEATHER, cuff);
    o = add(o, mat::LEATHER, hoop(p, vec3(0.0, -0.080, 0.0), Vec3::Y, 0.067, 0.010));
    for y in [-0.130, -0.205] {
        o = add(o, mat::DARK, band(cuff, p.y - y, 0.009, 0.006));
        o = add(o, mat::STEEL, bx(q, vec3(0.030, y, -0.058 - y * 0.08 - 0.020), vec3(0.013, 0.013, 0.008), 0.003));
    }
    // piastra sul dorso dell'avambraccio
    let plate = bx(q, vec3(0.050, -0.160, 0.0), vec3(0.020, 0.066, 0.036), 0.012);
    o = add(o, mat::ARMOR, plate + groove(p.y + 0.160, 0.006, 0.006));
    o
}

/// Mano chiusa attorno a un'impugnatura che le corre dentro lungo z, a y = -0,075. `s` = da che parte sta il palmo.
fn hand(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let palm = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.014, -0.030, 0.0), 0.040, 0.036),
        bx(q, vec3(0.034, -0.062, 0.004), vec3(0.018, 0.040, 0.046), 0.016),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, palm);
    for k in 0..4 {
        let z = -0.036 + 0.026 * k as f32;
        let long = [0.0, 0.004, 0.003, -0.004][k];
        let a = tube(
            q,
            vec3(0.036, -0.088, z),
            vec3(0.034, -0.134 - long, z),
            vec3(-0.012, -0.120 - long, z),
            0.0145,
            0.0135,
        )
        .0;
        let b = cap(q, vec3(-0.012, -0.120 - long, z), vec3(-0.036, -0.082, z), 0.0135, 0.0125);
        o = add(o, mat::LEATHER, a.min(b));
        // nocche rinforzate
        o = add(o, mat::ARMOR, bx(q, vec3(0.047, -0.098, z), vec3(0.008, 0.013, 0.0095), 0.004));
    }
    let thumb = cap(q, vec3(0.010, -0.030, -0.036), vec3(-0.034, -0.058, -0.046), 0.017, 0.0145);
    let thumb = thumb.min(cap(q, vec3(-0.034, -0.058, -0.046), vec3(-0.036, -0.098, -0.044), 0.0145, 0.0125));
    o = add(o, mat::LEATHER, thumb);
    add(o, mat::STRIPE, band(palm, p.y - 0.004, 0.008, 0.004))
}

fn thigh(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let leg = cap(p, vec3(0.0, -0.01, 0.0), vec3(0.0, -0.43, 0.0), 0.104, 0.074);
    let leg = leg - folds(p.y, -0.36, 0.09, 60.0, a, 0.010) - folds(p.y, -0.05, 0.08, 55.0, a, 0.008);
    let mut o = add(NONE, mat::SUIT, leg);
    // fascia riflettente
    o = add(o, mat::ARMOR, band(leg, p.y + 0.292, 0.021, 0.003));
    o = add(o, mat::STRIPE, band(leg, p.y + 0.292, 0.012, 0.006));
    // tascone con la patta, e la cinghia che lo tiene
    o = add(o, mat::LEATHER, band(leg, p.y + 0.110, 0.012, 0.007));
    let c = vec3(0.094, -0.180, 0.0);
    o = add(o, mat::SUIT, bx(q, c, vec3(0.024, 0.066, 0.056), 0.014));
    o = add(o, mat::LEATHER, bx(q, c + vec3(0.004, 0.046, 0.0), vec3(0.027, 0.024, 0.061), 0.010));
    add(o, mat::STEEL, q.distance(c + vec3(0.032, 0.032, 0.0)) - 0.011)
}

fn shin(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let leg = cap(p, Vec3::ZERO, vec3(0.0, -0.24, 0.0), 0.076, 0.068) - folds(p.y, -0.10, 0.11, 60.0, a, 0.008);
    let mut o = add(NONE, mat::SUIT, leg);
    // ginocchiera a tre scaglie
    for (y, w, z) in [(0.040, 0.044, -0.060), (-0.002, 0.056, -0.072), (-0.046, 0.046, -0.066)] {
        o = add(o, mat::ARMOR, bx(p, vec3(0.0, y, z), vec3(w, 0.027, 0.026), 0.016));
    }
    o = add(o, mat::LEATHER, band(leg, p.y + 0.002, 0.012, 0.007));
    // stivale
    let shaft = cap(p, vec3(0.0, -0.215, 0.004), vec3(0.0, -0.38, 0.008), 0.080, 0.064);
    let foot = bx(p, vec3(0.0, -0.405, -0.048), vec3(0.058, 0.048, 0.128), 0.042);
    let boot = both(blend(shaft, foot, 0.05), p.y + 0.200);
    o = add(o, mat::LEATHER, boot);
    o = add(o, mat::LEATHER, hoop(p, vec3(0.0, -0.205, 0.004), Vec3::Y, 0.076, 0.014));
    for y in [-0.265, -0.335] {
        o = add(o, mat::DARK, band(shaft, p.y - y, 0.011, 0.007));
        o = add(o, mat::STEEL, bx(q, vec3(0.074, y, -0.010), vec3(0.010, 0.016, 0.017), 0.004));
    }
    // parastinco con la nervatura al centro
    let greave = bx(p, vec3(0.0, -0.175, -0.062), vec3(0.050, 0.092, 0.030), 0.024);
    o = add(o, mat::ARMOR, greave - 0.010 * (1.0 - (p.x.abs() / 0.018).min(1.0)));
    // puntale d'acciaio e suola a carrarmato
    o = add(o, mat::STEEL, both(foot - 0.007, p.z + 0.112));
    let tread = 0.008 * ((p.z * 105.0).sin() > 0.2) as i32 as f32;
    let sole = bx(p, vec3(0.0, -0.450, -0.048), vec3(0.067, 0.020, 0.140), 0.010);
    add(o, mat::DARK, both(sole, -(p.y + 0.470 - tread)))
}

/// Una penna: rachide in mezzo, barbe oblique, più spessa da un lato così ogni penna fa gradino sulla vicina.
fn feather(p: Vec3, at: Vec2, dir: Vec2, len: f32, w: f32, thick: f32) -> f32 {
    let e = p.xy() - at;
    let (u, v) = (e.dot(dir), e.dot(vec2(-dir.y, dir.x)));
    if u < -0.10 || u > len + 0.10 || v.abs() > w + 0.10 {
        return (u - len).max(-u).max(v.abs() - w).max(0.03);
    }
    let t = (u / len).clamp(0.0, 1.0);
    let half = w * (0.55 + 0.45 * (t * 4.0).min(1.0)) * (1.0 - t.powi(5)).sqrt();
    let quill = 0.006 * (1.0 - v.abs() / 0.011).max(0.0);
    let th = thick * (1.0 - 0.45 * t) + v * 0.16 + quill;
    ((v.abs() - half) * 0.9).max(-u).max(u - len).max(p.z.abs() - th.max(0.004))
}

fn wing(p: Vec3, s: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z);
    let mut o = NONE;
    // il braccio meccanico dell'ala: spalla, gomito, polso, punta
    let bone = [vec2(0.0, 0.0), vec2(0.30, 0.215), vec2(0.62, 0.250), vec2(0.86, 0.095)];
    let along = |t: f32| {
        let k = (t * 3.0).floor().clamp(0.0, 2.0);
        bone[k as usize].lerp(bone[k as usize + 1], t * 3.0 - k)
    };
    // il ventaglio si apre andando verso la punta
    let fan = |t: f32| Vec2::from_angle(-1.60 + 0.62 * t.powf(1.6));
    const N: usize = 11;
    for k in 0..N {
        let t = (k as f32 + 0.6) / N as f32;
        let len = 0.50 + 0.52 * (t * 2.3).sin().max(0.0).powf(1.3) - 0.10 * t;
        let d = feather(p, along(t), fan(t), len, 0.054, 0.015);
        let u = (p.xy() - along(t)).dot(fan(t));
        o = add(o, if u > len - 0.10 { mat::ARMOR } else { mat::STEEL }, d);
    }
    for k in 0..13 {
        let t = (k as f32 + 0.4) / 13.0;
        o = add(o, mat::ARMOR, feather(p, along(t), fan(t * 0.92), 0.27 + 0.05 * (t * PI2).sin(), 0.045, 0.027));
    }
    for k in 0..15 {
        let t = (k as f32 + 0.5) / 15.0;
        o = add(o, mat::ARMOR, feather(p, along(t), fan(t * 0.85), 0.135, 0.037, 0.037));
    }
    let at = |k: usize| bone[k].extend(0.0);
    for k in 0..3 {
        o = add(o, mat::STEEL, cap(p, at(k), at(k + 1), 0.034 - 0.005 * k as f32, 0.029 - 0.006 * k as f32));
    }
    o = add(o, mat::DARK, cap(p, vec3(0.05, 0.075, 0.0), vec3(0.27, 0.235, 0.0), 0.012, 0.012));
    for k in 1..3 {
        o = add(o, mat::STRIPE, disc(p, at(k), Vec3::Z, 0.046, 0.044, 0.008));
        o = add(o, mat::STEEL, disc(p, at(k), Vec3::Z, 0.022, 0.052, 0.006));
    }
    o = add(o, mat::STEEL, p.length() - 0.052);
    o
}
const PI2: f32 = std::f32::consts::PI;

/// Modello di un pezzo, con l'origine nella giuntura.
pub fn limb(l: Limb) -> Grid {
    let g = |a: Vec3, b: Vec3, v: f32, f: &(dyn Fn(Vec3) -> Shape + Sync)| Grid::sculpt(a, b, v, f);
    match l {
        Limb::Body => g(vec3(-0.27, -0.27, -0.21), vec3(0.27, 0.62, 0.40), 0.014, &body),
        Limb::Head => g(vec3(-0.19, -0.09, -0.24), vec3(0.19, 0.37, 0.25), 0.012, &head),
        Limb::Halo => g(vec3(-0.26, -0.04, -0.26), vec3(0.26, 0.04, 0.26), 0.012, &halo),
        Limb::ArmL => g(vec3(-0.15, -0.36, -0.14), vec3(0.12, 0.14, 0.14), 0.013, &|p| upper(p, -1.0)),
        Limb::ArmR => g(vec3(-0.12, -0.36, -0.14), vec3(0.15, 0.14, 0.14), 0.013, &|p| upper(p, 1.0)),
        Limb::ForeL => g(vec3(-0.11, -0.31, -0.10), vec3(0.11, 0.09, 0.10), 0.012, &|p| fore(p, -1.0)),
        Limb::ForeR => g(vec3(-0.11, -0.31, -0.10), vec3(0.11, 0.09, 0.10), 0.012, &|p| fore(p, 1.0)),
        Limb::HandL => g(vec3(-0.08, -0.17, -0.09), vec3(0.08, 0.07, 0.08), 0.009, &|p| hand(p, -1.0)),
        Limb::HandR => g(vec3(-0.08, -0.17, -0.09), vec3(0.08, 0.07, 0.08), 0.009, &|p| hand(p, 1.0)),
        Limb::LegL => g(vec3(-0.16, -0.54, -0.14), vec3(0.14, 0.12, 0.14), 0.014, &|p| thigh(p, -1.0)),
        Limb::LegR => g(vec3(-0.14, -0.54, -0.14), vec3(0.16, 0.12, 0.14), 0.014, &|p| thigh(p, 1.0)),
        Limb::ShinL => g(vec3(-0.12, -0.49, -0.22), vec3(0.12, 0.10, 0.13), 0.013, &|p| shin(p, -1.0)),
        Limb::ShinR => g(vec3(-0.12, -0.49, -0.22), vec3(0.12, 0.10, 0.13), 0.013, &|p| shin(p, 1.0)),
        Limb::WingL => g(vec3(-1.45, -1.0, -0.07), vec3(0.09, 0.36, 0.07), 0.016, &|p| wing(p, -1.0)),
        Limb::WingR => g(vec3(-0.09, -1.0, -0.07), vec3(1.45, 0.36, 0.07), 0.016, &|p| wing(p, 1.0)),
    }
}
