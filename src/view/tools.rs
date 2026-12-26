//! Le armi in mano: forme precise, e la scia della lama.
use super::burst::{Card, Cloud, Kind};
use super::motion::{blend, span};
use super::{Look, View};
use crate::sim::Arm;
use crate::sim::arms::{ARC, BITE, CHARGE, DRUM, Kit, LUNGE, REFILL, RELOAD, Swing};
use crate::sim::model::{add, both, bx, cap, disc, groove, hoop, tube};
use crate::sim::voxel::{Grid, mat};
use bevy::prelude::*;

/// A quale arma appartiene un modello: si vede solo quella in pugno.
#[derive(Component, Clone, Copy)]
pub struct Held(pub Arm);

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

/// I pezzi della Caldaia che si muovono da soli: volantino, lancetta.
const VALVE: Vec3 = vec3(-0.128, 0.075, 0.085);
const SPOKE: Vec3 = vec3(-0.93, 0.37, 0.0);
const DIAL: Vec3 = vec3(0.0, 0.215, 0.115);
/// Quelli del Punzone: tamburo e il cardine su cui si apre.
pub const DRUMS: Vec3 = vec3(0.0, 0.008, -0.055);
const HINGE: Vec3 = vec3(-0.046, -0.044, -0.055);
/// Di quanto gira il tamburo tra un colpo e l'altro.
const NOTCH: f32 = std::f32::consts::TAU / DRUM as f32;

/// Quanti pezzi al massimo ha un'arma.
pub const PARTS: usize = 5;
/// Un pezzo di un'arma che si muove da solo; il pezzo 0 è il corpo.
#[derive(Component, Clone, Copy)]
pub struct Part(pub Arm, pub usize);

/// Caldaia portatile: serbatoio panciuto cerchiato, canna corta che si apre, manometro acceso di lato.
fn boiler(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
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
    // il manicotto fisso in cui la canna rincula
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, -0.205), 0.090, 0.030));
    // tubo che scavalca, dal serbatoio al manicotto, coi raccordi
    let (a, m, b) = (vec3(0.0, 0.12, -0.02), vec3(0.0, 0.235, -0.12), vec3(0.0, 0.07, -0.215));
    o = add(o, mat::STEEL, tube(p, a, m, b, 0.0175, 0.0175).0);
    o = add(o, mat::STRIPE, disc(p, vec3(0.0, 0.142, -0.030), Vec3::Y, 0.030, 0.012, 0.004));
    o = add(o, mat::STRIPE, disc(p, vec3(0.0, 0.100, -0.205), vec3(0.0, 0.95, -0.31).normalize(), 0.028, 0.012, 0.004));
    // tubo di gomma sul fianco, dal fondo del serbatoio all'impugnatura
    let hose = tube(p, vec3(0.085, 0.0, 0.18), vec3(0.150, -0.10, 0.10), vec3(0.030, -0.085, -0.02), 0.013, 0.013).0;
    o = add(o, mat::DARK, hose - 0.002 * (p.z * 300.0).sin());
    // manometro, rivolto a chi la porta, e il perno della valvola
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.12, 0.10), DIAL, 0.018, 0.018));
    o = add(o, mat::STEEL, drum(p, DIAL, 0.050, 0.020));
    o = add(o, mat::VISOR, drum(p, DIAL + Vec3::Z * 0.008, 0.037, 0.017));
    o = add(o, mat::STEEL, cap(p, vec3(-0.08, 0.05, 0.085), VALVE, 0.012, 0.012));
    // castello, impugnatura, grilletto
    let frame = bx(p, vec3(0.0, -0.082, -0.05), vec3(0.030, 0.026, 0.185), 0.008);
    o = add(o, mat::STEEL, frame + groove(p.y + 0.082, 0.006, 0.006));
    o = handle(o, p, vec3(0.0, -0.10, 0.085), vec3(0.0, -0.205, 0.125), 0.029);
    o = trigger(o, p, vec3(0.0, -0.130, 0.035));
    // niente calcio: si porta al fianco, e dietro c'è solo un cuscino di cuoio
    let pad = disc(p, vec3(0.0, 0.03, 0.262), Vec3::Z, 0.080, 0.022, 0.014);
    o = add(o, mat::LEATHER, pad + groove((p.y % 0.026).abs() - 0.013, 0.005, 0.005));
    // la rotaia su cui scorre la maniglia
    o = add(o, mat::STEEL, bx(p, vec3(-0.132, 0.0, -0.150), vec3(0.012, 0.014, 0.115), 0.005));
    add(o, mat::STEEL, cap(p, vec3(-0.09, 0.0, -0.150), vec3(-0.132, 0.0, -0.150), 0.016, 0.016))
}
/// La canna, che rincula nel manicotto.
fn barrel(p: Vec3) -> Shape {
    let r = p.xy().length();
    let mut o: Shape = (mat::AIR, 9.0);
    // canna dentro un paracalore forato
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, -0.40), 0.046, 0.24));
    let slot = ((p.y.atan2(p.x) * 3.0).cos().abs() - 0.45) * 0.03;
    let holes = both(slot, ((p.z + 0.385).abs() % 0.062 - 0.031).abs() - 0.021).max(0.0 - 0.02);
    o = add(o, mat::ARMOR, both(both((r - 0.069).abs() - 0.009, (p.z + 0.385).abs() - 0.150), -holes - 0.004));
    for z in [-0.250, -0.535] {
        o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, z), 0.083, 0.012));
    }
    o = add(o, mat::STEEL, bolts(p, vec3(0.0, 0.0, -0.545), 0.066, 6.0, 0.010));
    // bocca svasata, con l'orlo a contrasto
    let mouth = 0.054 + (-p.z - 0.56).clamp(0.0, 0.18).powf(1.25) * 0.62;
    let bore = r - mouth + 0.014;
    let bell = both(both(r - mouth, (p.z + 0.65).abs() - 0.09), -bore.max(p.z + 0.60));
    o = add(o, mat::ARMOR, bell);
    o = add(o, mat::STRIPE, hoop(p, vec3(0.0, 0.0, -0.738), Vec3::Z, 0.122, 0.012));
    add(o, mat::DARK, drum(p, vec3(0.0, 0.0, -0.615), 0.046, 0.014))
}
/// Il volantino della valvola: tre razze e un pomello, così si vede girare.
fn wheel(p: Vec3) -> Shape {
    let o = add((mat::AIR, 9.0), mat::STRIPE, hoop(p, VALVE, SPOKE, 0.040, 0.009));
    let o = add(o, mat::STRIPE, cap(p, VALVE - Vec3::Z * 0.040, VALVE + Vec3::Z * 0.040, 0.007, 0.007));
    let across = SPOKE.cross(Vec3::Z) * 0.040;
    let o = add(o, mat::STRIPE, cap(p, VALVE - across, VALVE + across, 0.007, 0.007));
    add(o, mat::STEEL, cap(p, VALVE + Vec3::Z * 0.040, VALVE + Vec3::Z * 0.040 + SPOKE * 0.026, 0.011, 0.013))
}
fn needle(p: Vec3) -> Shape {
    let o =
        add((mat::AIR, 9.0), mat::DARK, cap(p, DIAL + Vec3::Z * 0.027, DIAL + vec3(0.0, 0.029, 0.027), 0.006, 0.004));
    add(o, mat::STEEL, p.distance(DIAL + Vec3::Z * 0.029) - 0.009)
}
/// La maniglia di fianco, che scorre sulla rotaia: ci si porta il peso, e fa da pompa.
const LEVER: Vec3 = vec3(-0.215, 0.0, -0.185);
fn pump(p: Vec3) -> Shape {
    let o = add((mat::AIR, 9.0), mat::STEEL, bx(p, vec3(-0.140, 0.0, LEVER.z), vec3(0.024, 0.026, 0.034), 0.008));
    let mut o = o;
    for y in [-0.078, 0.078] {
        let elbow = vec3(-0.180, y * 0.95, LEVER.z);
        o = add(o, mat::STEEL, cap(p, vec3(-0.145, y * 0.2, LEVER.z), elbow, 0.013, 0.013));
        o = add(o, mat::STEEL, cap(p, elbow, LEVER + Vec3::Y * y, 0.013, 0.013));
    }
    handle(o, p, LEVER + Vec3::Y * 0.072, LEVER - Vec3::Y * 0.066, 0.025)
}

/// Punzone: pistola tozza, un pistone squadrato con la punta che sporge.
fn punch(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o: Shape = (mat::AIR, 9.0);
    // castello, con la finestra in cui sta il tamburo
    let frame = bx(p, vec3(0.0, 0.012, -0.17), vec3(0.040, 0.034, 0.19), 0.010);
    let window = bx(p, DRUMS - Vec3::Y * 0.022, vec3(0.060, 0.050, 0.066), 0.006);
    o = add(o, mat::STEEL, both(frame + groove(p.y - 0.006, 0.005, 0.006), -window));
    // il braccio che regge il tamburo quando si apre
    o = add(o, mat::STEEL, cap(p, HINGE - Vec3::Z * 0.075, HINGE - Vec3::Z * 0.066, 0.012, 0.012));
    o = add(o, mat::STEEL, cap(p, HINGE - Vec3::Z * 0.075, vec3(-0.02, 0.0, HINGE.z - 0.075), 0.010, 0.010));
    // il fondello dietro il tamburo e la canna del pistone
    o = add(o, mat::STEEL, bx(p, vec3(0.0, 0.012, 0.022), vec3(0.040, 0.050, 0.012), 0.008));
    // cane, impugnatura, grilletto
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.030, 0.026), vec3(0.0, 0.095, 0.058), 0.013, 0.010));
    o = handle(o, p, vec3(0.0, -0.03, 0.030), vec3(0.0, -0.170, 0.088), 0.031);
    o = add(o, mat::STEEL, cap(p, vec3(0.0, -0.020, -0.125), vec3(0.0, -0.034, 0.02), 0.011, 0.011));
    let _ = q;
    trigger(o, p, vec3(0.0, -0.075, -0.030))
}
/// Il carrello sopra, zigrinato in fondo, col mirino.
fn slide(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o: Shape = (mat::AIR, 9.0);
    let body = bx(p, vec3(0.0, 0.070, -0.18), vec3(0.046, 0.030, 0.205), 0.012);
    let teeth = if p.z > -0.055 { groove((p.z.abs() % 0.018) - 0.009, 0.006, 0.007) } else { 0.0 };
    let port = bx(q, vec3(0.046, 0.075, -0.225), vec3(0.012, 0.013, 0.062), 0.004);
    o = add(o, mat::ARMOR, both(body + teeth, -port));
    o = add(o, mat::VISOR, bx(q, vec3(0.034, 0.075, -0.225), vec3(0.006, 0.010, 0.056), 0.003));
    for z in [-0.34, -0.115] {
        o = add(o, mat::STEEL, q.distance(vec3(0.046, 0.070, z)) - 0.010);
    }
    o = add(o, mat::STRIPE, bx(p, vec3(0.0, 0.108, -0.355), vec3(0.006, 0.012, 0.014), 0.003));
    add(o, mat::DARK, bx(q, vec3(0.018, 0.106, 0.005), vec3(0.007, 0.012, 0.010), 0.003))
}
/// Il tamburo con una camera per colpo.
fn chambers(p: Vec3) -> Shape {
    let c = DRUMS;
    let n = DRUM as f32;
    let holes = bolts(p.with_z(0.0), Vec3::new(0.0, c.y, 0.0), 0.050, n, 0.0125);
    let flute = 0.010 * ((p.y - c.y).atan2(p.x) * n + 3.14).cos().max(0.0).powi(2);
    let o =
        add((mat::AIR, 9.0), mat::SUIT, both(drum(p, c, 0.077 - flute, 0.060), -holes.max(-(p.z - c.z).abs() + 0.046)));
    // una tacca chiara: senza, da fermo non si capisce che ha girato
    let o = add(o, mat::STRIPE, p.distance(c + vec3(0.0, 0.070, 0.030)) - 0.011);
    add(o, mat::STEEL, drum(p, c, 0.020, 0.066))
}
/// Pistone: molla in vista, flangia, punta a facce.
fn piston(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let y = 0.045;
    let mut o: Shape = (mat::AIR, 9.0);
    o = add(o, mat::STEEL, drum(p, vec3(0.0, y, -0.40), 0.026, 0.080));
    o = add(o, mat::STEEL, coil(p, vec3(0.0, y, -0.418), 0.036, 0.034, 4.0));
    o = add(o, mat::STEEL, drum(p, vec3(0.0, y, -0.470), 0.050, 0.010));
    let e = vec2(q.x, (p.y - y).abs());
    let facet = e.x.max(e.y).max((e.x + e.y) * 0.74);
    add(o, mat::STRIPE, both((facet - (p.z + 0.60) * 0.30) * 0.9, (p.z + 0.532).abs() - 0.056))
}
/// Il caricatore rapido: otto colpi in un disco, col fondello da premere. Origine dove lo tiene la mano.
fn loader(p: Vec3) -> Shape {
    let o = add((mat::AIR, 9.0), mat::STRIPE, drum(p, vec3(0.0, 0.0, 0.0), 0.022, 0.024));
    let o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, -0.030), 0.064, 0.009));
    let shells = bolts(p.with_z(0.0), Vec3::ZERO, 0.050, DRUM as f32, 0.0115);
    add(o, mat::VISOR, both(shells, (p.z + 0.065).abs() - 0.032))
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

/// Un pezzo dell'arma, `None` se non ne ha tanti.
pub fn piece(arm: Arm, part: usize) -> Option<Grid> {
    let cut = |lo: Vec3, hi: Vec3, size: f32, f: fn(Vec3) -> Shape| Some(Grid::sculpt(lo, hi, size, f));
    match (arm, part) {
        (Arm::Scraper, 0) => cut(vec3(-0.54, -0.08, -1.80), vec3(0.54, 0.08, 0.67), 0.016, scraper),
        (Arm::Scraper, _) => None,
        (Arm::Punch, 0) => cut(vec3(-0.08, -0.24, -0.40), vec3(0.08, 0.13, 0.16), 0.011, punch),
        (Arm::Punch, 1) => cut(vec3(-0.08, 0.02, -0.41), vec3(0.08, 0.14, 0.05), 0.011, slide),
        (Arm::Punch, 2) => cut(vec3(-0.10, -0.09, -0.14), vec3(0.10, 0.11, 0.03), 0.010, chambers),
        (Arm::Punch, 3) => cut(vec3(-0.08, -0.03, -0.61), vec3(0.08, 0.12, -0.30), 0.010, piston),
        (Arm::Punch, 4) => cut(vec3(-0.09, -0.09, -0.12), vec3(0.09, 0.09, 0.05), 0.010, loader),
        (_, 0) => cut(vec3(-0.17, -0.27, -0.28), vec3(0.17, 0.30, 0.31), 0.013, boiler),
        (_, 1) => cut(vec3(-0.16, -0.16, -0.78), vec3(0.16, 0.16, -0.12), 0.013, barrel),
        (_, 2) => cut(vec3(-0.21, 0.01, 0.02), vec3(-0.07, 0.15, 0.16), 0.009, wheel),
        (_, 3) => cut(vec3(-0.03, 0.18, 0.12), vec3(0.03, 0.27, 0.17), 0.007, needle),
        (_, 4) => cut(vec3(-0.27, -0.13, -0.24), vec3(-0.10, 0.13, -0.13), 0.011, pump),
        _ => None,
    }
}

/// L'arma appoggiata: tutti i pezzi al loro posto, senza il caricatore rapido.
pub fn model(arm: Arm) -> impl Iterator<Item = Grid> {
    (0..PARTS).filter(move |k| arm != Arm::Punch || *k < 4).filter_map(move |k| piece(arm, k))
}

/// Dove si impugna, mano destra e sinistra: centro della presa e verso della mano (`suit::hand`: l'impugnatura corre lungo z).
pub fn grips(arm: Arm) -> [Transform; 2] {
    let at = |p: Vec3, r: f32| Transform::from_translation(p).with_rotation(Quat::from_rotation_x(r));
    let up = std::f32::consts::FRAC_PI_2;
    match arm {
        Arm::Scraper => [at(vec3(0.0, 0.0, 0.30), 0.0), at(vec3(0.0, 0.0, -0.05), 0.0)],
        // il Punzone si tiene con una mano sola: la seconda presa è dov'è comoda per ricaricare
        Arm::Punch => [at(vec3(0.0, -0.115, 0.066), up - 0.35), at(vec3(-0.040, -0.135, 0.040), up - 0.35)],
        _ => [at(vec3(0.0, -0.150, 0.105), up - 0.30), at(LEVER, up)],
    }
}
/// Il volume dell'arma, a palle: ciò che non deve entrare nel busto di chi la porta.
pub fn bulk(arm: Arm) -> &'static [(Vec3, f32)] {
    const PUNCH: &[(Vec3, f32)] =
        &[(vec3(0.0, 0.03, -0.05), 0.08), (vec3(0.0, 0.05, -0.32), 0.05), (vec3(0.0, 0.05, -0.55), 0.04)];
    const SCRAPER: &[(Vec3, f32)] =
        &[(vec3(0.0, 0.0, 0.60), 0.05), (vec3(0.0, 0.0, 0.10), 0.04), (vec3(0.0, 0.0, -0.55), 0.04)];
    const BOILER: &[(Vec3, f32)] = &[
        (vec3(0.0, 0.03, -0.16), 0.13),
        (vec3(0.0, 0.03, 0.03), 0.13),
        (vec3(0.0, 0.03, 0.17), 0.12),
        (vec3(0.0, -0.18, 0.12), 0.04),
        (vec3(0.0, 0.0, -0.40), 0.08),
        (vec3(0.0, 0.0, -0.70), 0.12),
    ];
    match arm {
        Arm::Punch => PUNCH,
        Arm::Scraper => SCRAPER,
        _ => BOILER,
    }
}
/// La bocca, da cui partono scie e vampe.
pub fn tip(arm: Arm) -> Vec3 {
    if arm == Arm::Punch { vec3(0.0, 0.045, -0.60) } else { vec3(0.0, 0.0, -0.76) }
}

/// Ciò che l'arma fa da sola: come si inclina, dove va la mano sinistra, come stanno i suoi pezzi.
#[derive(Clone, Copy)]
pub struct Moves {
    /// Da aggiungere alla posa dell'arma, nel suo spazio.
    pub gun: Transform,
    /// Presa della sinistra al posto di quella solita, e quanto conta.
    pub left: (Transform, f32),
    /// Quanto la sinistra è scesa alla cintura.
    pub belt: f32,
    /// Quanto ci mette del suo il busto: chinato in avanti, girato a sinistra, piegato a sinistra.
    pub heave: Vec3,
    /// Il caricatore rapido è in mano, e lo segue.
    pub fed: bool,
    /// Quanto chi la porta guarda ciò che fa.
    pub look: f32,
    pub parts: [Transform; PARTS],
    /// 0..1 nella ricarica del Punzone: quando supera `SPILL` cadono i bossoli.
    pub load: f32,
}
/// Quando il tamburo aperto si svuota.
pub const SPILL: f32 = 0.20;

/// Un giro attorno a un punto.
fn about(c: Vec3, q: Quat) -> Transform {
    Transform::from_translation(c - q * c).with_rotation(q)
}
/// Su e poi giù: sale da `a` a `b`, scende da `c` a `d`.
fn hill(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    span(x, a, b) * (1.0 - span(x, c, d))
}

pub fn moves(arm: Arm, k: &Kit, since: f32, now: f32) -> Moves {
    let mut parts = [Transform::IDENTITY; PARTS];
    let grip = grips(arm)[1];
    let still =
        Moves { gun: Transform::IDENTITY, left: (grip, 0.0), belt: 0.0, heave: Vec3::ZERO, fed: false, look: 0.0, parts, load: 0.0 };
    match arm {
        Arm::Scraper => still,
        Arm::Punch => {
            let u = if k.reload > 0.0 { 1.0 - (k.reload / RELOAD).clamp(0.0, 1.0) } else { 0.0 };
            // il pistone batte in avanti e rientra piano, il carrello scatta indietro
            let out = 0.075 * (since / 0.02).clamp(0.0, 1.0) * (1.0 - span(since, 0.05, 0.26));
            let back = 0.060 * (since / 0.03).clamp(0.0, 1.0) * (1.0 - span(since, 0.06, 0.20));
            parts[3].translation.z = -out;
            parts[1].translation.z = back.max(0.050 * hill(u, 0.02, 0.07, 0.84, 0.88));
            // il tamburo avanza di una camera per colpo; aperto, la mano lo fa girare
            let shut = hill(u, 0.08, 0.17, 0.80, 0.85);
            let used = if u > 0.0 { DRUM as f32 } else { (DRUM - k.drum) as f32 - 1.0 + span(since, 0.04, 0.15) };
            let whirl = 1.0 - (1.0 - ((u - 0.62) / 0.24).clamp(0.0, 1.0)).powi(2);
            let turn =
                about(DRUMS, Quat::from_rotation_z(-used.max(0.0) * NOTCH - whirl * std::f32::consts::TAU * 2.0));
            parts[2] = about(HINGE, Quat::from_rotation_z(shut * 1.95)) * turn;
            // la canna si alza e i bossoli cadono; poi giù, la mano porta il caricatore dalla cintura
            let up = hill(u, 0.03, 0.17, 0.30, 0.42);
            let flat = hill(u, 0.30, 0.44, 0.74, 0.88);
            let flick = hill(u, 0.76, 0.81, 0.84, 0.92);
            let belt = hill(u, 0.12, 0.27, 0.33, 0.44);
            let feed = hill(u, 0.33, 0.44, 0.74, 0.92);
            let push = span(u, 0.47, 0.55) * (1.0 - span(u, 0.60, 0.66));
            // il fondello del tamburo aperto, dove si preme
            let seat = parts[2].transform_point(DRUMS + Vec3::Z * 0.085);
            let y = vec3(-0.55, -0.50, 0.67).normalize();
            let x = y.cross(Vec3::Z).normalize();
            let hand = Transform::from_translation(
                seat + vec3(0.0, 0.0, 0.095 * (1.0 - push)) + vec3(-0.03, -0.02, 0.0) * span(u, 0.60, 0.66),
            )
            .with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))));
            let shown = u > 0.24 && u < 0.60;
            parts[4] = Transform::from_translation(seat + Vec3::Z * 0.095 * (1.0 - push)).with_scale(if shown {
                Vec3::ONE
            } else {
                Vec3::ZERO
            });
            Moves {
                gun: Transform::from_translation(vec3(
                    -0.10 * flat - 0.05 * up,
                    0.02 * up - 0.02 * flick,
                    0.10 * up + 0.12 * flat,
                ))
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    -0.30 * up - 0.42 * flat,
                    0.95 * up + 0.22 * flat,
                    0.25 * up - 0.12 * flat - 0.75 * flick,
                )),
                left: (hand, feed),
                belt,
                // si alza con la canna, ci si butta sopra per premere il caricatore, e con un colpo di reni chiude il tamburo
                heave: vec3(0.17 * push - 0.10 * up + 0.10 * flick, 0.20 * flat - 0.42 * flick, 0.10 * flick - 0.08 * up),
                fed: shown && feed < 0.9,
                look: hill(u, 0.02, 0.14, 0.72, 0.88),
                parts,
                load: u,
                ..still
            }
        }
        _ => {
            let u = if k.reload > 0.0 { 1.0 - (k.reload / REFILL).clamp(0.0, 1.0) } else { 0.0 };
            // la canna rincula a ogni colpo e torna su una molla
            let back = 0.034 * (1.0 + 0.5 * k.press) * (1.0 - since / 0.085).clamp(0.0, 1.0);
            parts[1].translation.z = back;
            // la mano lascia la pompa, afferra il volantino, lo apre a strappi, torna e pompa due volte
            let hold = hill(u, 0.06, 0.20, 0.54, 0.64);
            let yank = |a: f32| span(u, a, a + 0.09);
            let open = yank(0.22) + yank(0.33) + yank(0.44);
            // tra uno strappo e l'altro la mano torna indietro
            let wrist = open - span(u, 0.29, 0.33) - span(u, 0.40, 0.44);
            parts[2] = about(VALVE, Quat::from_axis_angle(SPOKE, open * 1.9));
            let side = Mat3::from_cols(SPOKE.cross(Vec3::Z), SPOKE, Vec3::Z);
            let hand = Transform::from_translation(VALVE)
                .with_rotation(Quat::from_axis_angle(SPOKE, -0.7 + wrist * 1.4) * Quat::from_mat3(&side));
            // l'ago sale con la pressione, in rosso trema, e cade quando la valvola si apre
            let press = k.press * (1.0 - span(u, 0.22, 0.42));
            let shiver = (press - 0.7).max(0.0) * (now * 61.0).sin() * 0.5 + back * 4.0 * (now * 90.0).sin();
            parts[3] = about(DIAL, Quat::from_rotation_z(2.2 - 4.4 * press.min(1.0) + shiver));
            let stroke = hill(u, 0.66, 0.72, 0.74, 0.80) + hill(u, 0.80, 0.86, 0.88, 0.95);
            parts[4].translation.z = stroke * 0.075;
            let pumped =
                Transform::from_translation(grip.translation + parts[4].translation).with_rotation(grip.rotation);
            let steam = open.min(1.0) * hold * (now * 47.0).sin() * 0.008;
            Moves {
                gun: Transform::from_translation(vec3(0.02 * hold, 0.02 * hold + steam - 0.035 * wrist * hold, 0.03 * hold + stroke * 0.022))
                    .with_rotation(Quat::from_euler(
                        EulerRot::YXZ,
                        -0.34 * hold,
                        0.20 * hold - 0.07 * stroke,
                        -0.42 * hold + (wrist - 0.5) * 0.24 * hold,
                    )),
                left: (blend(pumped, hand, hold), 1.0),
                // il volantino è duro: ogni strappo lo dà la schiena, non il polso; poi pompa col peso addosso
                heave: vec3(0.06 * hold + 0.13 * stroke, (0.62 - wrist) * 0.46 * hold, (wrist - 0.4) * 0.14 * hold),
                look: hill(u, 0.0, 0.14, 0.58, 0.80),
                parts,
                ..still
            }
        }
    }
}

/// Come sta il corpo col Raschiatoio in mano.
#[derive(Clone, Copy, Default)]
pub struct Stance {
    /// Braccio: giro (positivo a sinistra), alzata, indietro e avanti.
    pub turn: f32,
    pub lift: f32,
    pub back: f32,
    /// Busto: torsione, quanto si abbassa, quanto si piega in avanti.
    pub twist: f32,
    pub dip: f32,
    pub bow: f32,
    /// Affondo: positivo col piede sinistro avanti.
    pub lunge: f32,
    /// 1 = anche la sinistra sul manico, con le mani davanti al petto; `high` quanto sono alzate, in metri.
    pub both: f32,
    pub high: f32,
}
impl Stance {
    fn to(self, b: Stance, k: f32) -> Stance {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Stance {
            turn: m(self.turn, b.turn),
            lift: m(self.lift, b.lift),
            back: m(self.back, b.back),
            twist: m(self.twist, b.twist),
            dip: m(self.dip, b.dip),
            bow: m(self.bow, b.bow),
            lunge: m(self.lunge, b.lunge),
            both: m(self.both, b.both),
            high: m(self.high, b.high),
        }
    }
}

/// La posa del Raschiatoio: si carica col corpo, colpisce con le gambe, e il peso della lama lo porta oltre prima di tornare.
/// `early` guarda avanti di qualche centesimo: il bacino parte prima del busto, e il busto prima della lama.
pub fn stance(k: &Kit, pitch: f32, early: f32) -> Stance {
    let rest = Stance { turn: 0.10, lift: 1.02, twist: -0.12, ..default() };
    let flat = 1.32 + pitch;
    let cocked = Stance {
        turn: 0.55,
        lift: 1.62 + pitch,
        back: 0.30,
        twist: -0.62,
        dip: 0.10,
        bow: 0.02,
        lunge: -0.5,
        ..default()
    };
    match &k.swing {
        Some(s) if s.heavy => {
            // affondo, la lama morde, poi strappo verso l'alto
            let hit = Stance {
                turn: -0.25,
                lift: 1.50 + pitch,
                back: -0.34,
                twist: 0.35,
                dip: 0.13,
                bow: 0.22,
                lunge: 1.0,
                ..default()
            };
            let pull = if s.caught {
                Stance {
                    lift: 2.25 + pitch * 0.5,
                    back: 0.10,
                    twist: -0.05,
                    dip: 0.02,
                    bow: -0.16,
                    lunge: 0.7,
                    ..default()
                }
            } else {
                // a vuoto il peso lo trascina avanti
                Stance { lift: 1.30 + pitch, back: -0.40, twist: 0.55, dip: 0.17, bow: 0.34, ..hit }
            };
            let t = s.t + early;
            if t < BITE {
                // un ultimo richiamo, poi tutto in avanti
                let more = Stance { back: 0.40, twist: -0.70, dip: 0.13, ..cocked };
                cocked.to(more, span(t, 0.0, BITE * 0.35)).to(hit, span(t, BITE * 0.35, BITE).powf(1.4))
            } else if t < BITE + 0.22 {
                // la lama incastrata resiste un attimo prima di cedere
                hit.to(pull, span(t, BITE + 0.05, BITE + 0.22))
            } else {
                pull.to(rest, span(t, BITE + 0.26, LUNGE))
            }
        }
        Some(s) => {
            let (cut, beat) = (s.beat().edge, s.beat());
            let base = Stance { both: 1.0, ..default() };
            // caricata, fine del taglio, dove lo porta il peso: la falciata scende da destra, il rovescio risale da
            // sinistra, la calata viene giù da sopra la testa
            let (from, a, b, over) = match s.step {
                0 => {
                    let b =
                        Stance { turn: 0.45, twist: 0.80, lift: flat - 0.12, dip: 0.13, bow: 0.15, lunge: 0.6, ..base };
                    let a = Stance {
                        turn: -0.30,
                        twist: -0.95,
                        lift: flat + 0.24,
                        dip: 0.07,
                        bow: -0.02,
                        lunge: -0.45,
                        ..base
                    };
                    (rest, a, b, Stance { twist: 0.92, lift: flat - 0.22, dip: 0.15, ..b })
                }
                1 => {
                    let a = Stance {
                        turn: 0.45,
                        twist: 0.80,
                        lift: flat - 0.20,
                        dip: 0.15,
                        bow: 0.14,
                        lunge: 0.45,
                        ..base
                    };
                    let b = Stance {
                        turn: -0.30,
                        twist: -0.95,
                        lift: flat + 0.22,
                        dip: 0.06,
                        bow: 0.03,
                        lunge: -0.6,
                        ..base
                    };
                    (
                        Stance { twist: 0.6, lift: flat - 0.2, ..a },
                        a,
                        b,
                        Stance { twist: -1.02, lift: flat + 0.32, ..b },
                    )
                }
                _ => {
                    let a = Stance { lift: 3.05, high: 0.42, twist: -0.12, dip: 0.0, bow: -0.20, lunge: -0.5, ..base };
                    let b = Stance { lift: 0.98, high: -0.06, twist: 0.10, dip: 0.20, bow: 0.42, lunge: 1.0, ..base };
                    (Stance { twist: -0.7, lift: flat + 0.2, ..base }, a, b, Stance { dip: 0.23, bow: 0.46, ..b })
                }
            };
            let t = s.t + early;
            let through = ((t - cut.0) / (cut.1 - cut.0)).clamp(0.0, 1.0);
            if t < cut.0 {
                from.to(a, span(t, 0.0, cut.0 * 0.85))
            } else if t < cut.1 {
                // il taglio va a velocità costante: la lama disegnata è dove la simulazione colpisce. La calata accelera
                a.to(b, if s.step == 2 { through * through } else { through })
            } else if t < cut.1 + 0.08 {
                let u = (t - cut.1) / 0.08;
                b.to(over, 1.0 - (1.0 - u) * (1.0 - u))
            } else {
                over.to(rest, span(t, cut.1 + if s.step == 2 { 0.22 } else { 0.10 }, beat.long))
            }
        }
        None if k.push.is_some() => {
            // tutto il peso sul manico, la lama che trema sul pavimento; il rotolo pieno lo piega di più
            let p = k.push.as_ref().unwrap();
            let low = Stance {
                lift: 0.98,
                high: -0.05,
                dip: 0.14 + 0.05 * p.load,
                bow: 0.26 + 0.14 * p.load,
                lunge: 0.4,
                both: 1.0,
                ..default()
            };
            let mut c = rest.to(low, span(p.t, 0.0, 0.14));
            c.lift += (p.t * 61.0).sin() * 0.008;
            c.twist += (p.t * 47.0).sin() * 0.006;
            c
        }
        None if k.charge > 0.0 => {
            let mut c = rest.to(cocked, span(k.charge, 0.0, CHARGE));
            // carico: le braccia tremano sotto il peso
            c.lift += (k.charge * 70.0).sin() * 0.012 * span(k.charge, CHARGE * 0.8, CHARGE);
            c
        }
        None => rest,
    }
}

/// La scia dietro la lama: un ventaglio di foglietti, acceso sul filo e consumato verso la coda.
pub fn trail(view: Res<View>, look: Res<Look>, mut cloud: ResMut<Cloud>) {
    let p = &view.sim.players[0];
    let fade = |s: &Swing| 1.0 - (s.t - s.beat().edge.1) / 0.09;
    let live = |s: &&Swing| !s.heavy && s.cut() > 0.06 && fade(s) > 0.0;
    let Some(s) = p.kit.swing.as_ref().filter(live) else { return };
    let (u, left) = (s.cut(), fade(s).min(1.0));
    let turn = Quat::from_rotation_y(look.yaw);
    let mut t = Transform::from_translation(p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.05);
    if s.step == 2 {
        // sta in piedi: la testa scende con la lama, la coda resta in alto
        t.translation.y += 0.30;
        t.rotation =
            turn * Quat::from_rotation_x(1.5 - 2.15 * u * u) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::splat(0.86);
    } else {
        // sta sul piano in cui si guarda, inclinata come il colpo; dall'altro lato è la stessa, ribaltata
        t.rotation = turn
            * Quat::from_rotation_x((look.pitch - 0.05).max(-0.28))
            * Quat::from_rotation_z(-0.14)
            * Quat::from_rotation_y(-s.side * ARC * (1.0 - 2.0 * u));
        t.scale.x = s.side;
    }
    const N: usize = 16;
    // quanto è lunga la coda, e un punto lungo il giro
    let long = 1.65 * (u * 1.6).min(1.0);
    let on = |k: f32, r: f32| t.transform_point(vec3((long * k).sin(), 0.0, -(long * k).cos()) * r);
    // la calata è più calda e più larga: è il colpo che chiude la catena
    let big = s.step == 2;
    let color = if big { vec4(3.6, 2.3, 1.0, left) } else { vec4(2.6, 2.2, 1.6, left) };
    for k in 0..N {
        let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
        let (inner, outer) = (if big { 1.05 } else { 1.35 }, 2.58);
        let (p, q) = ((on(a, outer) + on(b, outer)) * 0.5, (on(a, inner) + on(b, inner)) * 0.5);
        cloud.cards.push(Card {
            kind: Kind::Slash,
            at: (p + q) * 0.5,
            // larga quanto l'arco esterno: verso il centro i foglietti si sovrappongono dove sono già spenti
            x: (on(b, outer) - on(a, outer)) * 0.5,
            y: (p - q) * 0.5,
            color,
            age: a,
            heat: b,
            seed: 0.25 + 0.2 * s.step as f32,
        });
    }
}

#[test]
fn i_modelli_sono_interi() {
    for arm in Arm::KIT {
        for k in 0..PARTS {
            let Some(g) = piece(arm, k) else { continue };
            // il caricatore è un disco con otto colpi staccati, e lo scudo forato della canna può perdere schegge
            let parts = g.components();
            assert!(parts[0].len() * 100 > g.count * 90, "{arm:?} {k}: {} pezzi", parts.len());
        }
    }
}
