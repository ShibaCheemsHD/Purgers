//! Le armi in mano: forme precise, e la scia della lama.
use super::burst::{Card, Cloud, Kind};
use super::brandish;
use super::motion::{blend, span};
use super::{Look, View};
use crate::sim::Arm;
use crate::sim::arms::{ARC, BLOW, DRUM, Kit, REFILL, RELOAD, Swing};
use crate::sim::plow::{self, DONE, HIT};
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
pub(super) const VALVE: Vec3 = vec3(-0.128, 0.075, 0.085);
pub(super) const SPOKE: Vec3 = vec3(-0.93, 0.37, 0.0);
pub(super) const DIAL: Vec3 = vec3(0.0, 0.215, 0.115);
/// Quelli del Punzone: tamburo e il cardine su cui si apre.
pub const DRUMS: Vec3 = vec3(0.0, 0.008, -0.055);
pub(super) const HINGE: Vec3 = vec3(-0.046, -0.044, -0.055);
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
    o = handle(o, p, vec3(0.0, -0.10, 0.096), vec3(0.0, -0.208, 0.115), 0.029);
    o = trigger(o, p, vec3(0.0, -0.130, 0.035));
    // niente calcio: si porta al fianco, e dietro c'è solo un cuscino di cuoio
    let pad = disc(p, vec3(0.0, 0.03, 0.262), Vec3::Z, 0.080, 0.022, 0.014);
    o = add(o, mat::LEATHER, pad + groove((p.y % 0.026).abs() - 0.013, 0.005, 0.005));
    // la rotaia su cui scorre la maniglia
    o = add(o, mat::STEEL, bx(p, vec3(-0.118, 0.020, -0.320), vec3(0.011, 0.014, 0.160), 0.005));
    for z in [-0.205, -0.170] {
        o = add(o, mat::STEEL, cap(p, vec3(-0.07, 0.010, z), vec3(-0.118, 0.020, z), 0.015, 0.015));
    }
    o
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
pub(super) const LEVER: Vec3 = vec3(-0.200, 0.03, -0.420);
fn pump(p: Vec3) -> Shape {
    let o = add((mat::AIR, 9.0), mat::STEEL, bx(p, vec3(-0.126, 0.020, LEVER.z), vec3(0.022, 0.026, 0.034), 0.008));
    let mut o = o;
    for y in [-0.078, 0.078] {
        let elbow = vec3(-0.165, LEVER.y + y * 0.95, LEVER.z);
        o = add(o, mat::STEEL, cap(p, vec3(-0.132, LEVER.y + y * 0.2, LEVER.z), elbow, 0.013, 0.013));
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
    o = handle(o, p, vec3(0.0, -0.03, 0.050), vec3(0.0, -0.174, 0.072), 0.031);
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
    for (a, b) in [(0.44, -0.24), (-0.50, -0.74)] {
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
    form(arm, part).map(|(lo, hi, size, f)| Grid::sculpt(lo, hi, size, f))
}
/// La superficie di un pezzo, pronta da disegnare.
pub fn made(arm: Arm, part: usize) -> Option<Mesh> {
    // le nuove hanno un modello solo, in ogni grado di dettaglio
    if let Some(m) = brandish::made(arm) {
        return super::arsenal::made(m, part);
    }
    if crate::sim::model::real() > 0 {
        return super::gunsmith::made(arm, part);
    }
    piece(arm, part).and_then(|g| super::mesh::build(&g, false)).map(|m| super::lighten::lighten(m, super::suit::SLACK))
}
/// Scatola, lato del cubetto e forma di un pezzo.
pub fn form(arm: Arm, part: usize) -> Option<(Vec3, Vec3, f32, fn(Vec3) -> Shape)> {
    let cut = |lo: Vec3, hi: Vec3, size: f32, f: fn(Vec3) -> Shape| Some((lo, hi, size, f));
    match (arm, part) {
        _ if brandish::made(arm).is_some() => None,
        (Arm::Scraper, 0) => cut(vec3(-0.54, -0.08, -1.80), vec3(0.54, 0.08, 0.67), 0.016, scraper),
        (Arm::Scraper, _) => None,
        (Arm::Punch, 0) => cut(vec3(-0.08, -0.24, -0.40), vec3(0.08, 0.13, 0.16), 0.011, punch),
        (Arm::Punch, 1) => cut(vec3(-0.08, 0.02, -0.41), vec3(0.08, 0.14, 0.05), 0.011, slide),
        (Arm::Punch, 2) => cut(vec3(-0.10, -0.09, -0.14), vec3(0.10, 0.11, 0.03), 0.010, chambers),
        (Arm::Punch, 3) => cut(vec3(-0.08, -0.03, -0.61), vec3(0.08, 0.12, -0.30), 0.010, piston),
        (Arm::Punch, 4) => cut(vec3(-0.09, -0.09, -0.12), vec3(0.09, 0.09, 0.05), 0.010, loader),
        (_, 0) => cut(vec3(-0.17, -0.27, -0.50), vec3(0.17, 0.30, 0.31), 0.013, boiler),
        (_, 1) => cut(vec3(-0.16, -0.16, -0.78), vec3(0.16, 0.16, -0.12), 0.013, barrel),
        (_, 2) => cut(vec3(-0.21, 0.01, 0.02), vec3(-0.07, 0.15, 0.16), 0.009, wheel),
        (_, 3) => cut(vec3(-0.03, 0.18, 0.12), vec3(0.03, 0.27, 0.17), 0.007, needle),
        (_, 4) => cut(vec3(-0.26, -0.10, -0.47), vec3(-0.08, 0.16, -0.30), 0.011, pump),
        _ => None,
    }
}


/// Dove si impugna, mano destra e sinistra: centro della presa e verso della mano (`suit::hand`: l'impugnatura corre lungo z).
pub fn grips(arm: Arm) -> [Transform; 2] {
    let at = |p: Vec3, r: f32| Transform::from_translation(p).with_rotation(Quat::from_rotation_x(r));
    let up = std::f32::consts::FRAC_PI_2;
    match arm {
        _ if brandish::made(arm).is_some() => brandish::grips(arm),
        Arm::Scraper => [at(vec3(0.0, 0.0, 0.30), 0.0), at(vec3(0.0, 0.0, -0.12), 0.0)],
        // il Punzone si tiene con una mano sola: la seconda presa è dov'è comoda per ricaricare
        Arm::Punch => [at(vec3(0.0, -0.115, 0.066), up - 0.15), at(vec3(-0.040, -0.135, 0.040), up - 0.15)],
        _ => [at(vec3(0.0, -0.150, 0.105), up - 0.18), at(LEVER, up)],
    }
}
/// Quanto ogni mano può girare attorno alla sua impugnatura: poco su un calcio, quanto vuole su un manico tondo.
pub fn play(arm: Arm) -> [f32; 2] {
    match arm {
        _ if brandish::made(arm).is_some() => brandish::play(arm),
        Arm::Scraper => [std::f32::consts::PI; 2],
        Arm::Punch => [0.35, 1.0],
        _ => [0.50, 1.40],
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
        _ if brandish::made(arm).is_some() => brandish::bulk(arm),
        Arm::Punch => PUNCH,
        Arm::Scraper => SCRAPER,
        _ => BOILER,
    }
}
/// La bocca, da cui partono scie e vampe.
pub fn tip(arm: Arm) -> Vec3 {
    if brandish::made(arm).is_some() {
        return brandish::tip(arm);
    }
    if arm == Arm::Punch { vec3(0.0, 0.045, -0.60) } else { vec3(0.0, 0.0, -0.76) }
}

/// Ciò che l'arma fa da sola: come si inclina, dove va la mano sinistra, come stanno i suoi pezzi.
#[derive(Clone, Copy)]
pub struct Moves {
    /// Da aggiungere alla posa dell'arma, nel suo spazio.
    pub gun: Transform,
    /// Dove la portano le braccia nello spazio del busto, e quanto conta: chi ricarica se la mette davanti alla pancia.
    pub rest: (Transform, f32),
    /// Presa della sinistra al posto di quella solita, e quanto conta.
    pub left: (Transform, f32),
    /// Quanto la sinistra è scesa alla cintura.
    pub belt: f32,
    /// Quanto ci mette del suo il busto: chinato in avanti, girato a sinistra, piegato a sinistra.
    pub heave: Vec3,
    /// Ciò che la sinistra tiene in mano: quale pezzo, e dove lo stringe, e il pezzo la segue.
    pub fed: Option<(usize, Vec3)>,
    /// Quanto chi la porta guarda ciò che fa.
    pub look: f32,
    pub parts: [Transform; PARTS],
    /// 0..1 nella ricarica del Punzone: quando supera `SPILL` cadono i bossoli.
    pub load: f32,
}
/// Quando il tamburo aperto si svuota.
pub const SPILL: f32 = 0.22;

/// Un giro attorno a un punto.
fn about(c: Vec3, q: Quat) -> Transform {
    Transform::from_translation(c - q * c).with_rotation(q)
}
/// Su e poi giù: sale da `a` a `b`, scende da `c` a `d`.
fn hill(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    span(x, a, b) * (1.0 - span(x, c, d))
}

/// In prima persona chi ricarica gira l'arma davanti agli occhi: le pose dei suoi tempi (dove; giro, alzata, inclinazione) e
/// quanto conta ognuna adesso. Gli istanti sono quelli di `moves`.
pub fn nurse(arm: Arm, k: &Kit) -> Vec<([Vec3; 2], f32)> {
    if k.reload <= 0.0 {
        return vec![];
    }
    match arm {
        Arm::Punch => {
            let u = 1.0 - (k.reload / RELOAD).clamp(0.0, 1.0);
            vec![
                // canna al cielo, tamburo fuori: i bossoli cadono davanti
                ([vec3(0.12, -0.15, -0.58), vec3(0.42, 0.95, 0.42)], hill(u, 0.00, 0.17, 0.27, 0.44)),
                // di piatto, col tamburo verso chi guarda
                ([vec3(0.12, -0.115, -0.60), vec3(0.62, 0.10, 0.34)], hill(u, 0.27, 0.45, 0.74, 0.86)),
                // la spinta del caricatore la abbassa
                ([vec3(0.11, -0.165, -0.64), vec3(0.62, -0.06, 0.40)], hill(u, 0.48, 0.58, 0.62, 0.74)),
                // il colpo di polso che lo chiude
                ([vec3(0.19, -0.11, -0.60), vec3(0.15, 0.30, -0.50)], hill(u, 0.74, 0.84, 0.87, 1.0)),
            ]
        }
        Arm::Boiler => {
            let u = 1.0 - (k.reload / REFILL).clamp(0.0, 1.0);
            let yank = |a: f32| hill(u, a, a + 0.10, a + 0.12, a + 0.19);
            let pump = hill(u, 0.70, 0.81, 0.84, 0.95);
            vec![
                ([vec3(0.12, -0.20, -0.70), vec3(0.42, 0.14, -0.10)], hill(u, 0.00, 0.17, 0.54, 0.70)),
                // due strappi al volantino: ognuno la torce e la tira giù
                ([vec3(0.08, -0.28, -0.62), vec3(0.50, 0.02, 0.34)], 0.75 * (yank(0.20) + yank(0.38))),
                // una pompata sola, lunga, col peso addosso
                ([vec3(0.22, -0.26, -0.74), vec3(0.16, 0.34, 0.12)], hill(u, 0.57, 0.70, 0.88, 1.0)),
                ([vec3(0.24, -0.38, -0.64), vec3(0.12, -0.05, 0.05)], 0.90 * pump),
            ]
        }
        _ => vec![],
    }
}

/// I colpi secchi della ricarica già avvenuti: quanto alzano la canna, quanto la spingono indietro, quanto li sente lo sguardo.
pub fn beats(arm: Arm, k: &Kit) -> Vec<(f32, f32, f32)> {
    if brandish::made(arm).is_some() {
        return brandish::beats(arm, k);
    }
    let (u, all): (f32, &[(f32, (f32, f32, f32))]) = match arm {
        _ if k.reload <= 0.0 => return vec![],
        // il tamburo che si apre, i bossoli fuori, il caricatore a fondo, il giro di dita, il tamburo che batte chiuso
        Arm::Punch => (
            1.0 - k.reload / RELOAD,
            &[(0.10, (1.6, 0.3, 0.003)), (SPILL, (1.6, -0.4, 0.005)), (0.58, (-2.2, 0.7, -0.009)), (0.87, (2.4, 0.9, 0.013))],
        ),
        // la mano sul volantino, due strappi, una pompata fino in fondo
        Arm::Boiler => (
            1.0 - k.reload / REFILL,
            &[(0.18, (-0.6, 0.2, -0.002)), (0.31, (-1.5, 0.5, -0.007)), (0.49, (-1.8, 0.6, -0.009)), (0.81, (-1.9, 1.3, -0.014))],
        ),
        _ => return vec![],
    };
    all.iter().filter(|b| u >= b.0).map(|b| b.1).collect()
}

pub fn moves(arm: Arm, k: &Kit, since: f32, now: f32) -> Moves {
    if brandish::made(arm).is_some() {
        return brandish::moves(arm, k, since, now);
    }
    let mut parts = [Transform::IDENTITY; PARTS];
    let grip = grips(arm)[1];
    let hold = |at: Vec3, yaw: f32, pitch: f32, roll: f32| {
        Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll))
    };
    let still =
        Moves { gun: Transform::IDENTITY, rest: (Transform::IDENTITY, 0.0), left: (grip, 0.0), belt: 0.0, heave: Vec3::ZERO, fed: None, look: 0.0, parts, load: 0.0 };
    match arm {
        Arm::Scraper => {
            // cresce dal filo, che resta dov'è: di lato diventa larga quanto pulisce davvero
            let (wide, big) = match (&k.push, &k.slam) {
                (Some(p), _) => (p.half() / 0.49, 1.0 + 0.9 * p.grown()),
                (_, Some(s)) => {
                    let g = 1.0 + 1.2 * hill(s.t, 0.10, 0.28, DONE - 0.18, DONE);
                    (g, g)
                }
                _ => (1.0, 1.0),
            };
            const EDGE: Vec3 = vec3(0.0, 0.0, -1.73);
            let size = vec3(wide.max(1.0), big, big);
            let size = size * vec3(1.0, 1.0 + 1.4 * (big - 1.0), 1.0);
            parts[1] = Transform::from_translation(EDGE - EDGE * size).with_scale(size);
            Moves { parts, ..still }
        }
        Arm::Punch => {
            let u = if k.reload > 0.0 { 1.0 - (k.reload / RELOAD).clamp(0.0, 1.0) } else { 0.0 };
            // il pistone batte in avanti e rientra piano, il carrello scatta indietro
            let out = 0.075 * (since / 0.02).clamp(0.0, 1.0) * (1.0 - span(since, 0.05, 0.26));
            let back = 0.060 * (since / 0.03).clamp(0.0, 1.0) * (1.0 - span(since, 0.06, 0.20));
            parts[3].translation.z = -out;
            parts[1].translation.z = back.max(0.050 * hill(u, 0.02, 0.07, 0.84, 0.88));
            // il tamburo avanza di una camera per colpo; aperto, la mano lo fa girare
            let shut = hill(u, 0.06, 0.18, 0.80, 0.87);
            let used = if u > 0.0 { DRUM as f32 } else { (DRUM - k.drum) as f32 - 1.0 + span(since, 0.04, 0.15) };
            let whirl = 1.0 - (1.0 - ((u - 0.70) / 0.26).clamp(0.0, 1.0)).powi(2);
            let turn =
                about(DRUMS, Quat::from_rotation_z(-used.max(0.0) * NOTCH - whirl * std::f32::consts::TAU * 0.5));
            parts[2] = about(HINGE, Quat::from_rotation_z(shut * 1.95)) * turn;
            // la canna si alza e i bossoli cadono; poi giù, la mano porta il caricatore dalla cintura
            let up = hill(u, 0.03, 0.17, 0.30, 0.42);
            let flat = hill(u, 0.30, 0.44, 0.74, 0.88);
            let flick = hill(u, 0.75, 0.85, 0.87, 0.98);
            let belt = hill(u, 0.12, 0.27, 0.33, 0.44);
            let feed = hill(u, 0.33, 0.44, 0.74, 0.92);
            let push = span(u, 0.47, 0.58) * (1.0 - span(u, 0.64, 0.73));
            // il fondello del tamburo aperto, dove si preme
            let seat = parts[2].transform_point(DRUMS + Vec3::Z * 0.085);
            let y = vec3(-0.55, -0.50, 0.67).normalize();
            let x = y.cross(Vec3::Z).normalize();
            let hand = Transform::from_translation(
                seat + vec3(0.0, 0.0, 0.095 * (1.0 - push)) + vec3(-0.03, -0.02, 0.0) * span(u, 0.64, 0.73),
            )
            .with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))));
            let shown = u > 0.24 && u < 0.64;
            parts[4] = Transform::from_translation(seat + Vec3::Z * 0.095 * (1.0 - push)).with_scale(if shown {
                Vec3::ONE
            } else {
                Vec3::ZERO
            });
            Moves {
                gun: Transform::from_translation(Vec3::NEG_Y * 0.02 * flick).with_rotation(Quat::from_rotation_z(-0.45 * flick)),
                rest: (
                    blend(
                        hold(vec3(0.36, 0.26, -0.62), 0.25, 0.89, 0.65),
                        hold(vec3(0.03, 0.15, -0.66), 0.52, 0.06, 0.24),
                        flat / (up + flat).max(1e-3),
                    ),
                    (up + flat).min(1.0),
                ),
                left: (hand, feed),
                belt,
                // si alza con la canna, ci si butta sopra per premere il caricatore, e con un colpo di reni chiude il tamburo
                heave: vec3(0.17 * push - 0.10 * up + 0.10 * flick, 0.20 * flat - 0.42 * flick, 0.10 * flick - 0.08 * up),
                fed: (shown && feed < 0.9).then_some((4, Vec3::ZERO)),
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
            let grab = hill(u, 0.06, 0.20, 0.54, 0.64);
            let yank = |a: f32| span(u, a, a + 0.12);
            let open = yank(0.20) + yank(0.38);
            // tra uno strappo e l'altro la mano torna indietro
            let wrist = open - span(u, 0.32, 0.38);
            parts[2] = about(VALVE, Quat::from_axis_angle(SPOKE, open * 2.6));
            let side = Mat3::from_cols(SPOKE.cross(Vec3::Z), SPOKE, Vec3::Z);
            let hand = Transform::from_translation(VALVE)
                .with_rotation(Quat::from_axis_angle(SPOKE, -0.7 + wrist * 1.4) * Quat::from_mat3(&side));
            // l'ago sale con la pressione, in rosso trema, e cade quando la valvola si apre
            let press = k.press * (1.0 - span(u, 0.22, 0.50));
            let shiver = (press - 0.7).max(0.0) * (now * 61.0).sin() * 0.5 + back * 4.0 * (now * 90.0).sin();
            parts[3] = about(DIAL, Quat::from_rotation_z(2.2 - 4.4 * press.min(1.0) + shiver));
            let stroke = hill(u, 0.70, 0.81, 0.84, 0.95);
            // e a ogni colpo la botta spinge indietro anche la maniglia, con la mano che la tiene
            parts[4].translation.z = stroke * 0.075 + back * 0.9;
            let pumped =
                Transform::from_translation(grip.translation + parts[4].translation).with_rotation(grip.rotation);
            let steam = open.min(1.0) * grab * (now * 47.0).sin() * 0.008;
            Moves {
                gun: Transform::from_translation(vec3(0.0, steam - 0.035 * wrist * grab, stroke * 0.022))
                    .with_rotation(Quat::from_rotation_x(-0.07 * stroke) * Quat::from_rotation_z((wrist - 0.5) * 0.24 * grab)),
                rest: (hold(vec3(0.03, 0.10, -0.64), 0.36, 0.12, 0.30), grab),
                left: (blend(pumped, hand, grab), 1.0),
                // il volantino è duro: ogni strappo lo dà la schiena, non il polso; poi pompa col peso addosso
                heave: vec3(0.06 * grab + 0.13 * stroke, (0.62 - wrist) * 0.46 * grab, (wrist - 0.4) * 0.14 * grab),
                look: hill(u, 0.0, 0.14, 0.58, 0.80),
                parts,
                ..still
            }
        }
    }
}

/// Come sta il corpo col Raschiatoio in mano, sempre a due mani.
#[derive(Clone, Copy, Default)]
pub struct Stance {
    /// Dove sta il manico nello spazio del busto, e verso dove punta: giro (positivo a sinistra), alzata, inclinazione.
    /// Con spalle così larghe le due mani ci arrivano comode solo se punta un poco a sinistra: il resto lo gira il busto.
    pub at: Vec3,
    pub yaw: f32,
    pub lift: f32,
    pub roll: f32,
    /// Busto: torsione, quanto si abbassa, quanto si piega in avanti.
    pub twist: f32,
    pub dip: f32,
    pub bow: f32,
    /// Affondo: positivo col piede sinistro avanti.
    pub lunge: f32,
    /// 1 = il filo della lama sta a terra, dovunque sia il corpo.
    pub floor: f32,
}
impl Stance {
    pub fn to(self, b: Stance, k: f32) -> Stance {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Stance {
            at: self.at.lerp(b.at, k),
            yaw: m(self.yaw, b.yaw),
            lift: m(self.lift, b.lift),
            roll: m(self.roll, b.roll),
            twist: m(self.twist, b.twist),
            dip: m(self.dip, b.dip),
            bow: m(self.bow, b.bow),
            lunge: m(self.lunge, b.lunge),
            floor: m(self.floor, b.floor),
        }
    }
}
/// In che momento è chi tiene il Raschiatoio. Quando cambia, il corpo ci va da dov'è, in `0` secondi: così ogni colpo si può
/// troncare in qualunque punto e nessuna posa salta.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Deed {
    #[default]
    Guard,
    /// Lato del colpo: vero se la lama va da destra a sinistra.
    Blow(bool),
    Push,
    Slam,
}
impl Deed {
    pub fn of(k: &Kit) -> Deed {
        if k.slam.is_some() {
            return Deed::Slam;
        }
        match (&k.swing, &k.push) {
            (Some(s), _) => Deed::Blow(s.side > 0.0),
            (_, Some(_)) => Deed::Push,
            _ => Deed::Guard,
        }
    }
    /// Quanto ci mette il corpo ad arrivarci.
    pub fn time(self) -> f32 {
        match self {
            Deed::Guard => 0.34,
            Deed::Blow(_) => BLOW.edge.0,
            Deed::Push => 0.13,
            Deed::Slam => 0.24,
        }
    }
}

/// La posa del Raschiatoio in questo istante, senza contare da dove viene. Le mani stanno quasi ferme davanti alla pancia:
/// la lama la portano il busto e le gambe. `early` guarda avanti di qualche centesimo: il bacino parte prima del busto.
pub fn stance(k: &Kit, pitch: f32, early: f32) -> Stance {
    // in guardia: la lama bassa davanti, il fianco sinistro avanti
    let guard = Stance {
        at: vec3(-0.02, 0.20, -0.585),
        yaw: 0.85,
        lift: -0.50 + pitch * 0.5,
        twist: -0.70,
        dip: 0.03,
        bow: 0.03,
        ..default()
    };
    if let Some(s) = &k.slam {
        // tutta sopra la testa, coi reni indietro; poi giù con tutto il corpo, e ci resta piantata
        let up = Stance {
            at: vec3(0.02, 0.62, -0.38),
            yaw: 0.45,
            lift: 1.30,
            roll: 0.0,
            twist: -0.45,
            dip: -0.02,
            bow: -0.20,
            lunge: -0.35,
            floor: 0.0,
        };
        let down = Stance {
            at: vec3(0.02, 0.10, -0.66),
            yaw: 0.78,
            lift: -0.42,
            roll: 0.0,
            twist: -0.50,
            dip: 0.20,
            bow: 0.42,
            lunge: 0.95,
            floor: 1.0,
        };
        let t = s.t + early;
        // l'ultimo tratto cade sempre più in fretta
        let fall = ((t - HIT + 0.09) / 0.09).clamp(0.0, 1.0).powi(2);
        let mut c = up.to(down, fall);
        let back = span(t, HIT, HIT + 0.05) * (1.0 - span(t, HIT + 0.05, HIT + 0.20));
        c.lift += 0.07 * back;
        return c;
    }
    match (&k.swing, &k.push) {
        (Some(s), _) => {
            // caricata a destra, la lama alta dietro la spalla; finita a sinistra, bassa, col peso sul piede davanti
            let right = Stance {
                at: vec3(0.0, 0.17, -0.63),
                yaw: 0.52,
                lift: 0.12 + pitch,
                roll: -0.16,
                twist: -1.48,
                dip: 0.05,
                bow: -0.03,
                lunge: -0.35,
                floor: 0.0,
            };
            let left = Stance {
                at: vec3(-0.01, 0.08, -0.55),
                yaw: 1.02,
                lift: -0.12 + pitch,
                roll: -0.10,
                twist: 0.20,
                dip: 0.13,
                bow: 0.14,
                lunge: 0.75,
                floor: 0.0,
            };
            // il colpo di ritorno risale: parte più basso e finisce aperto a destra
            let (a, b) = if s.side > 0.0 {
                (right, left)
            } else {
                (Stance { lift: left.lift - 0.06, roll: 0.14, ..left }, Stance { lift: right.lift + 0.10, roll: 0.18, dip: 0.07, lunge: -0.7, ..right })
            };
            let t = s.t + early;
            let cut = s.beat().edge;
            let more = b.twist - a.twist;
            if t < cut.0 {
                // l'ultimo richiamo prima di partire
                Stance { twist: a.twist - more * 0.05 * span(t, 0.0, cut.0), ..a }
            } else {
                // il taglio va a velocità costante: la lama disegnata è dove la simulazione colpisce. Poi il peso la porta oltre
                let through = ((t - cut.0) / (cut.1 - cut.0)).clamp(0.0, 1.0);
                let over = 1.0 - (1.0 - ((t - cut.1) / 0.10).clamp(0.0, 1.0)).powi(2);
                let mut c = a.to(b, through);
                c.twist += more * (0.10 * over - 0.05 * (1.0 - through));
                c.dip += 0.02 * over;
                c
            }
        }
        (_, Some(p)) => {
            // tutto il peso sul manico, la lama che trema sul pavimento; il rotolo pieno lo piega di più. A ogni corpo che
            // prende, le braccia si stendono di colpo e il busto ci va dietro, poi rientra sul manico
            let t = p.since + early;
            let burst = span(t, 0.0, 0.05) * (1.0 - span(t, 0.10, 0.34));
            Stance {
                at: vec3(0.02, 0.19 + 0.05 * burst, -0.64 - 0.12 * burst),
                yaw: 0.80 - 0.10 * burst + (p.t * 47.0).sin() * 0.006,
                lift: -0.30 + (p.t * 61.0).sin() * 0.008,
                roll: 0.0,
                twist: -0.80 + 0.24 * burst,
                dip: 0.14 + 0.05 * p.load + 0.04 * burst + 0.07 * p.grown(),
                bow: 0.22 + 0.13 * p.load + 0.16 * burst,
                lunge: 0.45 + 0.55 * burst,
                floor: 1.0 - 0.6 * burst,
            }
        }
        _ => guard,
    }
}

/// La scia dietro la lama: un ventaglio di foglietti, acceso sul filo e consumato verso la coda.
pub fn trail(view: Res<View>, look: Res<Look>, mut cloud: ResMut<Cloud>) {
    let p = &view.sim.players[0];
    let fade = |s: &Swing| 1.0 - (s.t - s.beat().edge.1) / 0.09;
    let live = |s: &&Swing| s.cut() > 0.06 && fade(s) > 0.0;
    let Some(s) = p.kit.swing.as_ref().filter(live) else { return };
    let (u, left) = (s.cut(), fade(s).min(1.0));
    let turn = Quat::from_rotation_y(look.yaw);
    let mut t = Transform::from_translation(p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.05);
    // sta sul piano in cui si guarda, inclinata come il colpo; dall'altro lato è la stessa, ribaltata
    t.rotation = turn
        * Quat::from_rotation_x((look.pitch - 0.05).max(-0.28))
        * Quat::from_rotation_z(0.17)
        * Quat::from_rotation_y(-s.side * ARC * (1.0 - 2.0 * u));
    // in prima persona segue la lama che si vede: parte dalle mani e resta dentro il quadro
    let mine = look.edge.is_some();
    if mine {
        t.translation = look.cam.transform_point(vec3(0.0, -0.36, 0.0));
        t.rotation = look.cam.rotation * Quat::from_rotation_z(0.10 * s.side) * Quat::from_rotation_y(-s.side * 0.86 * (1.0 - 2.0 * u));
    }
    t.scale.x = s.side;
    const N: usize = 16;
    // quanto è lunga la coda, e un punto lungo il giro
    let long = 1.65 * (u * 1.6).min(1.0);
    let on = |k: f32, r: f32| t.transform_point(vec3((long * k).sin(), 0.0, -(long * k).cos()) * r);
    let color = vec4(2.6, 2.2, 1.6, left);
    for k in 0..N {
        let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
        let (inner, outer) = if mine { (0.95, 1.95) } else { (1.35, 2.58) };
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
            seed: 0.35 + 0.1 * s.side,
        });
    }
}

/// La lama che brilla mentre cresce, e la scia di quella che cade dall'alto.
pub fn shine(view: Res<View>, look: Res<Look>, time: Res<Time>, mut cloud: ResMut<Cloud>) {
    let sim = &view.sim;
    let p = &sim.players[0];
    let turn = Quat::from_rotation_y(look.yaw);
    let me = p.prev.lerp(p.pos, view.alpha);
    let life = time.delta_secs().clamp(0.008, 0.05) * 1.3;
    // le mani accese di chi chiama un miracolo: un alone dietro le dita, e qualche brace che se ne va
    for (at, k) in look.palms {
        if k > 0.04 {
            let gold = vec4(3.2, 2.0, 0.7, 1.0) * k;
            cloud.glow(at, 0.20 + 0.12 * k, life, gold);
            if cloud.r() < k * 0.55 {
                cloud.motes(at, gold * 1.6);
            }
        }
    }
    if let Some(k) = &p.kit.push {
        let g = k.grown();
        let fade = 1.0 - span(k.t, plow::LONG - 0.10, plow::LONG);
        let c = sim.soil.on(me + turn * Vec3::NEG_Z * (plow::BLADE_AT + 0.05));
        let x = turn * Vec3::X * k.half();
        // il lampo della crescita, poi il filo d'oro a terra e un velo che si alza dalla lama
        let hot = 1.0 + 2.2 * (1.0 - span(k.t, plow::GROW, plow::GROW + 0.22)) * g;
        let gold = vec4(3.4, 2.4, 0.9, 1.0) * (hot * fade);
        for (y, r, dim) in [(0.10, 0.26, 1.4), (0.50, 0.34, 0.5)] {
            cloud.trace(Kind::Beam, c + Vec3::Y * y - x, c + Vec3::Y * y + x, r, life, gold * dim);
        }
        // la parete di luce: aloni che si sovrappongono, più bassi e forti vicino a terra
        const N: i32 = 8;
        for k in -N..=N {
            let at = c + x * (k as f32 / N as f32);
            cloud.glow(at + Vec3::Y * 0.30, 1.0 * g, life, gold * 1.0);
            cloud.glow(at + Vec3::Y * 0.95, 1.3 * g, life, gold * 0.42);
        }
        let n = (g * 3.0) as usize;
        for _ in 0..n {
            let at = c + x * (cloud.r() * 2.0 - 1.0) + Vec3::Y * 0.2;
            cloud.embers(at, 0.2, 1, 3.0, gold);
        }
    }
    if let Some(s) = p.kit.slam.as_ref().filter(|s| s.t > 0.12 && s.t < plow::HIT + 0.10) {
        // un arco nel piano di chi guarda: da sopra la testa a terra davanti
        let u = ((s.t - plow::HIT + 0.09) / 0.09).clamp(0.0, 1.0).powi(2);
        let left = 1.0 - span(s.t, plow::HIT, plow::HIT + 0.10);
        let at = |a: f32| me + Vec3::Y * 1.25 + turn * vec3(0.0, a.sin(), -a.cos()) * 2.35;
        let (from, to) = (1.75, 1.75 - 2.25 * u);
        const N: usize = 12;
        if let Some([a, b]) = look.edge {
            // da questi occhi l'arco si vedrebbe di taglio: brilla il filo
            let hot = span(s.t, 0.12, 0.30) * left;
            cloud.trace(Kind::Beam, a, b, 0.10 + 0.14 * u, life, vec4(3.0, 2.2, 0.9, 1.0) * hot);
            return;
        }
        for k in 0..N {
            let (a, b) = (from + (to - from) * k as f32 / N as f32, from + (to - from) * (k + 1) as f32 / N as f32);
            let much = (k + 1) as f32 / N as f32;
            if u > 0.02 {
                cloud.trace(Kind::Beam, at(a), at(b), 0.30 * much, life, vec4(3.0, 2.4, 1.2, 1.0) * (left * much));
            }
        }
        if u < 0.5 {
            cloud.glow(at(from), 0.6, life, vec4(2.6, 2.0, 0.9, 1.0) * span(s.t, 0.12, 0.26));
        }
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
