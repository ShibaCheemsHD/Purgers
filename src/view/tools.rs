//! Le armi in mano: forme precise, e la scia della lama.
use super::skin::{Plain, veil};
use super::{Look, View};
use crate::sim::Arm;
use crate::sim::arms::{CHARGE, LUNGE, SWING};
use crate::sim::model::{add, both, bx, cap, disc, groove, hoop, tube};
use crate::sim::voxel::{Grid, mat};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// A quale arma appartiene un modello: si vede solo quella in pugno. Nessuna è la Chiodatrice.
#[derive(Component, Clone, Copy)]
pub struct Held(pub Option<Arm>);

type Shape = (u8, f32);

/// Disco lungo z: raggio `r`, centro `c`, mezza lunghezza `h`.
fn drum(p: Vec3, c: Vec3, r: f32, h: f32) -> f32 {
    disc(p, c, Vec3::Z, r, h, (h * 0.4).min(0.006))
}
/// Teste di bullone in cerchio attorno all'asse z, a distanza `r`.
fn bolts(p: Vec3, c: Vec3, r: f32, n: f32, size: f32) -> f32 {
    let q = p - c;
    let a = q.y.atan2(q.x);
    let step = std::f32::consts::TAU / n;
    let a = a - (a / step).round() * step;
    let l = q.xy().length();
    vec3(l * a.cos() - r, l * a.sin(), q.z).length() - size
}
/// Molla: anelli fitti attorno all'asse z tra due punti.
fn coil(p: Vec3, c: Vec3, r: f32, h: f32, n: f32) -> f32 {
    let q = p - c;
    let pitch = h * 2.0 / n;
    let k = ((q.z / pitch).round()).clamp(-n * 0.5, n * 0.5);
    hoop(q, Vec3::Z * k * pitch, Vec3::Z, r, pitch * 0.30)
}
/// Impugnatura zigrinata con il fondello.
fn handle(o: Shape, p: Vec3, a: Vec3, b: Vec3, r: f32) -> Shape {
    let along = (b - a).normalize();
    let ribs = 0.0025 * ((p - a).dot(along) * 330.0).sin();
    let o = add(o, mat::LEATHER, cap(p, a, b, r, r * 1.08) - ribs);
    add(o, mat::STEEL, disc(p, b + along * r * 0.7, along, r * 1.12, 0.010, 0.004))
}
/// Grilletto e ponticello.
fn trigger(o: Shape, p: Vec3, c: Vec3) -> Shape {
    let o = add(o, mat::STEEL, both(hoop(p, c, Vec3::X, 0.036, 0.0075), p.y - c.y - 0.022));
    add(o, mat::STRIPE, cap(p, c + vec3(0.0, 0.028, 0.006), c + vec3(0.0, -0.014, -0.004), 0.008, 0.007))
}

/// Caldaia portatile: serbatoio panciuto cerchiato, canna corta che si apre, manometro acceso di lato.
fn boiler(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let r = p.xy().length();
    let mut o: Shape = (mat::AIR, 9.0);
    // serbatoio in lamiera, con le saldature
    let c = vec3(0.0, 0.03, 0.0);
    let tank = cap(p, c - Vec3::Z * 0.155, c + Vec3::Z * 0.165, 0.112, 0.112);
    o = add(o, mat::SUIT, tank + groove(q.x - 0.055, 0.005, 0.005).max(groove(p.z - 0.085, 0.005, 0.005)));
    for z in [-0.165, 0.0, 0.17] {
        o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.03, z), 0.128, 0.015));
        o = add(o, mat::STEEL, bolts(p, vec3(0.0, 0.03, z), 0.128, 10.0, 0.0105));
    }
    // livello dell'acqua: un vetro acceso in una cornice, uno per lato
    let glass = vec3(0.106, 0.045, -0.083);
    o = add(o, mat::STEEL, bx(q, glass, vec3(0.016, 0.026, 0.060), 0.008));
    o = add(o, mat::VISOR, bx(q, glass + vec3(0.009, 0.0, 0.0), vec3(0.012, 0.011, 0.044), 0.005));
    // canna dentro un paracalore forato
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, -0.40), 0.046, 0.24));
    let slot = ((p.y.atan2(p.x) * 3.0).cos().abs() - 0.45) * 0.03;
    let holes = both(slot, ((p.z + 0.385).abs() % 0.062 - 0.031).abs() - 0.021).max(0.0 - 0.02);
    o = add(o, mat::ARMOR, both(both((r - 0.069).abs() - 0.009, (p.z + 0.385).abs() - 0.150), -holes - 0.004));
    for z in [-0.235, -0.535] {
        o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, z), 0.083, 0.012));
    }
    o = add(o, mat::STEEL, bolts(p, vec3(0.0, 0.0, -0.545), 0.066, 6.0, 0.010));
    // bocca svasata, con l'orlo a contrasto
    let mouth = 0.054 + (-p.z - 0.56).clamp(0.0, 0.18).powf(1.25) * 0.62;
    let bore = r - mouth + 0.014;
    let bell = both(both(r - mouth, (p.z + 0.65).abs() - 0.09), -bore.max(p.z + 0.60));
    o = add(o, mat::ARMOR, bell);
    o = add(o, mat::STRIPE, hoop(p, vec3(0.0, 0.0, -0.738), Vec3::Z, 0.122, 0.012));
    o = add(o, mat::DARK, drum(p, vec3(0.0, 0.0, -0.615), 0.046, 0.014));
    // tubo che scavalca, dal serbatoio alla canna, coi raccordi
    let (a, m, b) = (vec3(0.0, 0.12, -0.06), vec3(0.0, 0.245, -0.20), vec3(0.0, 0.05, -0.37));
    o = add(o, mat::STEEL, tube(p, a, m, b, 0.0175, 0.0175).0);
    o = add(o, mat::STRIPE, disc(p, vec3(0.0, 0.142, -0.066), Vec3::Y, 0.030, 0.012, 0.004));
    o = add(o, mat::STRIPE, disc(p, vec3(0.0, 0.085, -0.355), vec3(0.0, 0.95, -0.31).normalize(), 0.028, 0.012, 0.004));
    // tubo di gomma sul fianco, dal fondo del serbatoio all'impugnatura
    let hose = tube(p, vec3(0.085, 0.0, 0.18), vec3(0.150, -0.10, 0.10), vec3(0.030, -0.085, -0.02), 0.013, 0.013).0;
    o = add(o, mat::DARK, hose - 0.002 * (p.z * 300.0).sin());
    // manometro, rivolto a chi la porta, e il volantino della valvola
    let g = vec3(0.0, 0.215, 0.115);
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.12, 0.10), g, 0.018, 0.018));
    o = add(o, mat::STEEL, drum(p, g, 0.050, 0.020));
    o = add(o, mat::VISOR, drum(p, g + Vec3::Z * 0.008, 0.037, 0.017));
    o = add(o, mat::DARK, cap(p, g + vec3(0.0, 0.0, 0.027), g + vec3(0.019, 0.017, 0.027), 0.006, 0.004));
    let v = vec3(-0.128, 0.075, 0.085);
    o = add(o, mat::STEEL, cap(p, vec3(-0.08, 0.05, 0.085), v, 0.012, 0.012));
    o = add(o, mat::STRIPE, hoop(p, v, vec3(-0.93, 0.37, 0.0), 0.034, 0.008));
    o = add(o, mat::STRIPE, cap(p, v - Vec3::Z * 0.034, v + Vec3::Z * 0.034, 0.006, 0.006));
    // castello, impugnature, grilletto, calcio
    let frame = bx(p, vec3(0.0, -0.082, -0.05), vec3(0.030, 0.026, 0.185), 0.008);
    o = add(o, mat::STEEL, frame + groove(p.y + 0.082, 0.006, 0.006));
    o = handle(o, p, vec3(0.0, -0.10, 0.085), vec3(0.0, -0.205, 0.125), 0.029);
    o = handle(o, p, vec3(0.0, -0.095, -0.215), vec3(0.0, -0.185, -0.215), 0.027);
    o = trigger(o, p, vec3(0.0, -0.130, 0.035));
    o = add(o, mat::STEEL, cap(q, vec3(0.045, 0.02, 0.22), vec3(0.018, -0.01, 0.34), 0.013, 0.013));
    let pad = bx(p, vec3(0.0, -0.015, 0.365), vec3(0.034, 0.080, 0.028), 0.016);
    add(o, mat::LEATHER, pad + groove((p.y % 0.026).abs() - 0.013, 0.005, 0.005))
}

/// Punzone: pistola tozza, un pistone squadrato con la punta che sporge.
fn punch(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o: Shape = (mat::AIR, 9.0);
    // castello, col carrello sopra zigrinato in fondo
    let frame = bx(p, vec3(0.0, 0.012, -0.17), vec3(0.040, 0.034, 0.19), 0.010);
    o = add(o, mat::STEEL, frame + groove(p.y - 0.006, 0.005, 0.006));
    let slide = bx(p, vec3(0.0, 0.070, -0.18), vec3(0.046, 0.030, 0.205), 0.012);
    let teeth = if p.z > -0.055 { groove((p.z.abs() % 0.018) - 0.009, 0.006, 0.007) } else { 0.0 };
    let port = bx(q, vec3(0.046, 0.075, -0.225), vec3(0.012, 0.013, 0.062), 0.004);
    o = add(o, mat::ARMOR, both(slide + teeth, -port));
    o = add(o, mat::VISOR, bx(q, vec3(0.034, 0.075, -0.225), vec3(0.006, 0.010, 0.056), 0.003));
    for z in [-0.34, -0.115] {
        o = add(o, mat::STEEL, q.distance(vec3(0.046, 0.070, z)) - 0.010);
    }
    // mirino e tacca
    o = add(o, mat::STRIPE, bx(p, vec3(0.0, 0.108, -0.355), vec3(0.006, 0.012, 0.014), 0.003));
    o = add(o, mat::DARK, bx(q, vec3(0.018, 0.106, 0.005), vec3(0.007, 0.012, 0.010), 0.003));
    // tamburo con le camere
    let c = vec3(0.0, 0.008, -0.055);
    let holes = bolts(p.with_z(0.0), Vec3::new(0.0, c.y, 0.0), 0.047, 6.0, 0.0145);
    let flute = 0.010 * ((p.y - c.y).atan2(p.x) * 6.0 + 3.14).cos().max(0.0).powi(2);
    o = add(o, mat::SUIT, both(drum(p, c, 0.077 - flute, 0.060), -holes.max(-(p.z - c.z).abs() + 0.050)));
    o = add(o, mat::STEEL, drum(p, c, 0.020, 0.068));
    // pistone: molla in vista, flangia, punta a facce
    let y = 0.045;
    o = add(o, mat::STEEL, drum(p, vec3(0.0, y, -0.42), 0.026, 0.055));
    o = add(o, mat::STEEL, coil(p, vec3(0.0, y, -0.418), 0.036, 0.034, 4.0));
    o = add(o, mat::STEEL, drum(p, vec3(0.0, y, -0.470), 0.050, 0.010));
    let e = vec2(q.x, (p.y - y).abs());
    let facet = e.x.max(e.y).max((e.x + e.y) * 0.74);
    o = add(o, mat::STRIPE, both((facet - (p.z + 0.60) * 0.30) * 0.9, (p.z + 0.532).abs() - 0.056));
    // cane, impugnatura, grilletto
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.055, 0.030), vec3(0.0, 0.095, 0.058), 0.013, 0.010));
    o = handle(o, p, vec3(0.0, -0.03, 0.030), vec3(0.0, -0.170, 0.088), 0.031);
    trigger(o, p, vec3(0.0, -0.062, -0.035))
}

/// Raschiatoio: manico lungo, collare, lama larga col filo consumato.
fn scraper(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o: Shape = (mat::AIR, 9.0);
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.0, 0.54), vec3(0.0, 0.0, -1.24), 0.022, 0.022));
    // fasciature: cuoio avvolto a spirale, chiuso da due fascette
    for (a, b) in [(0.44, -0.14), (-0.44, -0.72)] {
        let wrap = groove(((p.z * 26.0 + p.y.atan2(p.x) / 6.283).rem_euclid(1.0) - 0.5) / 26.0, 0.007, 0.006);
        let grip = cap(p, vec3(0.0, 0.0, a), vec3(0.0, 0.0, b), 0.033, 0.033);
        o = add(o, mat::LEATHER, grip + wrap);
        for z in [a, b] {
            o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, z), 0.039, 0.013));
        }
    }
    // pomolo con l'anello per appenderlo
    o = add(o, mat::STEEL, disc(p, vec3(0.0, 0.0, 0.555), Vec3::Z, 0.036, 0.022, 0.010));
    o = add(o, mat::STEEL, hoop(p, vec3(0.0, 0.0, 0.600), Vec3::Y, 0.030, 0.009));
    // collare imbullonato e nervature che reggono la lama
    o = add(o, mat::SUIT, disc(p, vec3(0.0, 0.0, -1.155), Vec3::Z, 0.048, 0.060, 0.012));
    o = add(o, mat::STEEL, hoop(p, vec3(0.0, 0.0, -1.10), Vec3::Z, 0.045, 0.011));
    o = add(o, mat::SUIT, bx(p, vec3(0.0, 0.0, -1.265), vec3(0.090, 0.042, 0.070), 0.018));
    o = add(o, mat::STEEL, bolts(vec3(p.x, p.z + 1.265, p.y.abs()), vec3(0.0, 0.0, 0.043), 0.052, 4.0, 0.013));
    for (a, b, w) in [
        (vec3(0.05, 0.0, -1.20), vec3(0.33, 0.0, -1.365), 0.021),
        (vec3(0.05, 0.0, -1.30), vec3(0.19, 0.0, -1.365), 0.016),
    ] {
        o = add(o, mat::STEEL, cap(q, a, b, w, w * 0.85));
    }
    // traversa a strisce, con le teste dei bulloni
    let bar = bx(p, vec3(0.0, 0.0, -1.385), vec3(0.43, 0.028, 0.036), 0.008);
    let stripe = ((p.x + p.z) * 9.0).rem_euclid(1.0) < 0.5;
    o = add(o, if stripe { mat::STRIPE } else { mat::DARK }, bar);
    let k = (q.x / 0.12).round().clamp(0.0, 3.0) * 0.12;
    o = add(o, mat::STEEL, vec3(q.x - k, p.y.abs() - 0.028, p.z + 1.385).length() - 0.014);
    // lama: si allarga verso il filo, si assottiglia in due scalini, ha tacche e un pezzo mancante
    let u = ((-p.z - 1.40) / 0.34).clamp(0.0, 1.0);
    let wide = 0.40 + 0.09 * u.powf(1.4);
    let thick = 0.020 * (1.0 - u) + 0.006 + if u < 0.62 { 0.004 } else { 0.0 };
    let nick = 0.012 * (p.x * 31.0).sin().max(0.4) + 0.02 * (p.x * 9.0 + 1.0).sin().max(0.7);
    let chip = 0.040 - vec2(p.x - 0.23, p.z + 1.755).length();
    let blade = both(both(q.x - wide, p.y.abs() - thick), (p.z + 1.55).abs() - 0.18 + nick);
    let blade = both(blade, chip) + groove(q.x - 0.30 + u * 0.05, 0.007, 0.004);
    o = add(o, if u > 0.78 { mat::ARMOR } else { mat::STEEL }, blade);
    o
}

/// Chiodatrice: castello squadrato, le quattro cartucce in fila sopra, il chiodo che sporge tra due guide.
fn nailer(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o: Shape = (mat::AIR, 9.0);
    // castello con le guance smussate e i pannelli avvitati
    let shell = bx(p, vec3(0.0, 0.015, -0.08), vec3(0.078, 0.074, 0.25), 0.024);
    o = add(o, mat::SUIT, shell + groove(p.z + 0.175, 0.006, 0.006).max(groove(p.y + 0.028, 0.006, 0.005)));
    o = add(o, mat::ARMOR, bx(q, vec3(0.076, 0.026, -0.045), vec3(0.012, 0.036, 0.105), 0.008));
    for z in [-0.135, 0.045] {
        o = add(o, mat::STEEL, q.distance(vec3(0.088, 0.026, z)) - 0.011);
    }
    // la fila delle cartucce: colletto, bossolo, testa accesa
    o = add(o, mat::STEEL, bx(p, vec3(0.0, 0.100, -0.08), vec3(0.056, 0.016, 0.255), 0.006));
    for k in 0..4 {
        let c = vec3(0.0, 0.0, -0.26 + 0.12 * k as f32);
        let at = |y: f32| c + Vec3::Y * y;
        o = add(o, mat::DARK, disc(p, at(0.118), Vec3::Y, 0.050, 0.010, 0.004));
        let shell = disc(p, at(0.165), Vec3::Y, 0.041, 0.045, 0.006);
        o = add(o, mat::STRIPE, shell + groove(p.y - 0.150, 0.005, 0.006));
        o = add(o, mat::STEEL, disc(p, at(0.212), Vec3::Y, 0.046, 0.009, 0.004));
        o = add(o, mat::VISOR, disc(p, at(0.220), Vec3::Y, 0.026, 0.012, 0.005));
    }
    // guide forate, molla di richiamo, il chiodo in mezzo
    let rail = bx(q, vec3(0.062, 0.02, -0.50), vec3(0.014, 0.044, 0.19), 0.006);
    let eye = vec2(p.y - 0.02, (p.z + 0.50).abs() % 0.10 - 0.05).length() - 0.020;
    o = add(o, mat::ARMOR, both(rail, -eye));
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.02, -0.67), 0.082, 0.018));
    o = add(o, mat::STEEL, bolts(p, vec3(0.0, 0.02, -0.69), 0.064, 6.0, 0.010));
    o = add(o, mat::IRON, drum(p, vec3(0.0, 0.02, -0.52), 0.026, 0.24));
    o = add(o, mat::STEEL, coil(p, vec3(0.0, 0.02, -0.41), 0.036, 0.070, 7.0));
    let e = vec2(q.x, (p.y - 0.02).abs());
    let tip = both((e.x.max(e.y).max((e.x + e.y) * 0.74) - (p.z + 0.93) * 0.22) * 0.9, (p.z + 0.835).abs() - 0.095);
    o = add(o, mat::IRON, tip);
    // tubo dell'aria e serbatoio in coda
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.03, 0.17), vec3(0.0, 0.03, 0.28), 0.058, 0.052));
    o = add(o, mat::STRIPE, drum(p, vec3(0.0, 0.03, 0.225), 0.063, 0.014));
    let hose = tube(p, vec3(0.0, 0.05, 0.32), vec3(-0.15, 0.10, 0.24), vec3(-0.075, 0.05, 0.05), 0.013, 0.013).0;
    o = add(o, mat::DARK, hose - 0.002 * (p.z * 300.0).sin());
    o = handle(o, p, vec3(0.0, -0.065, 0.055), vec3(0.0, -0.180, 0.095), 0.029);
    o = handle(o, p, vec3(0.0, -0.060, -0.215), vec3(0.0, -0.180, -0.215), 0.027);
    trigger(o, p, vec3(0.0, -0.090, 0.0))
}

pub fn model(arm: Option<Arm>) -> Grid {
    let Some(arm) = arm else {
        return Grid::sculpt(vec3(-0.18, -0.24, -0.96), vec3(0.14, 0.26, 0.37), 0.013, nailer);
    };
    match arm {
        Arm::Punch => Grid::sculpt(vec3(-0.12, -0.24, -0.62), vec3(0.12, 0.15, 0.16), 0.011, punch),
        Arm::Scraper => Grid::sculpt(vec3(-0.54, -0.08, -1.80), vec3(0.54, 0.08, 0.67), 0.016, scraper),
        _ => Grid::sculpt(vec3(-0.19, -0.27, -0.78), vec3(0.17, 0.30, 0.42), 0.013, boiler),
    }
}

/// Dove si impugna, mano destra e sinistra: centro della presa e verso della mano (`suit::hand`: l'impugnatura corre lungo z).
pub fn grips(arm: Option<Arm>) -> [Transform; 2] {
    let at = |p: Vec3, r: f32| Transform::from_translation(p).with_rotation(Quat::from_rotation_x(r));
    let up = std::f32::consts::FRAC_PI_2;
    match arm {
        Some(Arm::Scraper) => [at(vec3(0.0, 0.0, -0.05), 0.0), at(vec3(0.0, 0.0, 0.30), 0.0)],
        Some(Arm::Punch) => [at(vec3(0.0, -0.115, 0.066), up - 0.35), at(vec3(-0.022, -0.130, 0.050), up - 0.35)],
        Some(_) => [at(vec3(0.0, -0.150, 0.105), up - 0.30), at(vec3(0.0, -0.120, -0.215), up)],
        None => [at(vec3(0.0, -0.125, 0.078), up - 0.30), at(vec3(0.0, -0.120, -0.215), up)],
    }
}

/// Come sta il braccio destro col Raschiatoio: giro (positivo a sinistra), alzata, avanti e indietro, torsione del busto.
pub fn stance(k: &crate::sim::arms::Kit, pitch: f32) -> (f32, f32, f32, f32) {
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let rest = (-0.30, 1.02, 0.0, -0.10);
    let to = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), t: f32| {
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, a.3 + (b.3 - a.3) * t)
    };
    let flat = 1.32 + pitch;
    match &k.swing {
        Some(s) if s.heavy => {
            // affondo, poi strappo verso l'alto
            let back = (0.05, 1.62 + pitch, 0.34, -0.5);
            let hit = (0.10, 1.50 + pitch, -0.30, 0.35);
            let pull = if s.caught { (0.0, 2.25 + pitch * 0.5, 0.10, 0.0) } else { hit };
            let t = s.t;
            if t < 0.12 {
                to(back, hit, ease(t / 0.12))
            } else if t < 0.32 {
                to(hit, pull, ease((t - 0.12) / 0.20))
            } else {
                to(pull, rest, ease((t - 0.32) / (LUNGE - 0.32)))
            }
        }
        Some(s) => {
            let a = (-0.80 * s.side, flat, 0.0, -0.45 * s.side);
            let b = (0.80 * s.side, flat, -0.05, 0.45 * s.side);
            let t = s.t;
            if t < 0.10 {
                to(rest, a, ease(t / 0.10))
            } else if t < 0.27 {
                to(a, b, ((t - 0.10) / 0.17).clamp(0.0, 1.0))
            } else {
                to(b, rest, ease((t - 0.27) / (SWING - 0.27)))
            }
        }
        None if k.charge > 0.0 => {
            let c = ease(k.charge / CHARGE);
            to(rest, (0.05, 1.62 + pitch, 0.34, -0.5), c)
        }
        None => rest,
    }
}

/// La scia bianca dietro la lama.
#[derive(Component)]
pub struct Trail;

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut plain: ResMut<Assets<Plain>>) {
    // falce che si assottiglia: angolo da 0 a -1,3 rad dietro il filo
    let (mut pos, mut col, mut idx) = (vec![], vec![], vec![]);
    let n = 24u32;
    for i in 0..=n {
        let u = i as f32 / n as f32;
        let a = -1.25 * u;
        let d = vec3(-a.sin(), 0.0, -a.cos());
        for r in [2.75, 2.75 - 1.05 * (1.0 - u).powf(0.8)] {
            pos.push((d * r * 0.92).to_array());
            col.push([1.0, 1.0, 1.0, 0.75 * (1.0 - u).powf(1.3)]);
        }
        if i < n {
            let k = i * 2;
            idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; pos.len()];
    let uv = vec![[0.0, 0.0]; pos.len()];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    let look = veil(StandardMaterial {
        base_color: Color::linear_rgba(1.5, 1.35, 1.05, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    cmd.spawn((
        Trail,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(plain.add(look)),
        NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub fn trail(view: Res<View>, look: Res<Look>, t: Single<(&mut Transform, &mut Visibility), With<Trail>>) {
    let (mut t, mut v) = t.into_inner();
    let p = &view.sim.players[0];
    let live = p.kit.swing.as_ref().filter(|s| !s.heavy && (0.12..0.33).contains(&s.t));
    *v = if live.is_some() { Visibility::Visible } else { Visibility::Hidden };
    let Some(s) = live else { return };
    let u = ((s.t - 0.10) / 0.17).min(1.0);
    let a = s.side * 1.25 * (1.0 - 2.0 * u);
    let fade = 1.0 - ((s.t - 0.27) / 0.06).clamp(0.0, 1.0);
    t.translation = p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.05;
    // la scia sta sul piano in cui si guarda; dall'altro lato è la stessa, ribaltata
    t.rotation = Quat::from_rotation_y(look.yaw)
        * Quat::from_rotation_x((look.pitch - 0.05).max(-0.28))
        * Quat::from_rotation_y(-a);
    t.scale = vec3(s.side, 1.0, 1.0) * (0.9 + 0.1 * fade);
}

#[test]
fn i_modelli_sono_interi() {
    for arm in Arm::KIT.map(Some).into_iter().chain([None]) {
        let g = model(arm);
        let parts = g.components();
        assert!(parts[0].len() * 100 > g.count * 97, "{arm:?}: {} pezzi", parts.len());
    }
}
