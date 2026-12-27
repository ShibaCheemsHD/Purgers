//! Le cose dei miracoli nel grado 2: la Mano, il Carro, l'Organo, la Stella e il soldato di Lazzaro. Stessi pezzi, stesse
//! giunture e stessi ingombri dei modelli in `sim/`, che restano ciò che urta e pesa: qui c'è solo ciò che si vede.
//! Non si rompono mai, quindi la superficie si fa una volta sola, quando si carica la partita.
use super::harness::peep;
use super::mesh::{forged, pressed};
use super::smith::{Smith, cut as eight};
use super::suit::eye;
use super::thin::{Less, thin};
use crate::sim::model::{add, blend, bx, cap, ell, groove, hoop, horn};
use crate::sim::skinned::{Muscle, Shape, bundle, muscle, rough, worn};
use crate::sim::voxel::{Grid, mat};
use crate::sim::{chariot, hand, lazarus, organ, star};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

/// Che pezzo è. I numeri sono i posti in `grids()`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Relic {
    Hand(usize),
    Soldier(usize),
    Star,
    Case,
    Rocket,
    Car,
    Wheel,
}

/// Il pezzo da cui è stata stampata questa griglia, se è uno di questi e nessuno l'ha toccata.
pub fn of(g: &Grid) -> Option<Relic> {
    static ALL: OnceLock<HashMap<usize, Relic>> = OnceLock::new();
    let twin = g.twin()?;
    if crate::sim::model::real() == 0 {
        return None;
    }
    let all = ALL.get_or_init(|| list().into_iter().filter_map(|(g, r)| Some((g.twin()?, r))).collect());
    all.get(&twin).copied()
}
/// Tutti i pezzi con la loro griglia.
fn list() -> Vec<(&'static Grid, Relic)> {
    let hands = hand::grids().iter().enumerate().map(|(k, g)| (g, Relic::Hand(k)));
    let bones = lazarus::grids().iter().enumerate().map(|(k, g)| (g, Relic::Soldier(k)));
    let [car, wheel] = chariot::grids();
    let rest = [(star::grid(), Relic::Star), (organ::case(), Relic::Case), (organ::rocket(), Relic::Rocket), (car, Relic::Car), (wheel, Relic::Wheel)];
    hands.chain(bones).chain(rest).collect()
}
/// La superficie pronta da disegnare e le sue versioni ridotte, per una griglia con cubetti di `size`. Si fa una volta sola.
pub fn ready(r: Relic, size: f32) -> &'static (Option<Mesh>, Less) {
    const ONE: OnceLock<(Option<Mesh>, Less)> = OnceLock::new();
    static ALL: [OnceLock<(Option<Mesh>, Less)>; 28] = [ONE; 28];
    let k = match r {
        Relic::Hand(k) => k,
        // destro e sinistro sono lo stesso pezzo
        Relic::Soldier(k @ (1 | 3 | 6 | 8)) => 11 + k,
        Relic::Soldier(k) => 12 + k,
        Relic::Star => 23,
        Relic::Case => 24,
        Relic::Rocket => 25,
        Relic::Car => 26,
        Relic::Wheel => 27,
    };
    ALL[k].get_or_init(|| {
        let m = made(r);
        let less = m.as_ref().map_or(default(), |m| thin(m, size));
        (m.map(pressed), less.map(|m| m.map(pressed)))
    })
}
/// Comincia a prepararle tutte in sottofondo, un processore solo: mentre si sta nel menu non se ne accorge nessuno, e il
/// caricamento della partita le trova fatte.
pub fn ahead() {
    if crate::sim::model::real() > 0 {
        std::thread::spawn(|| list().into_iter().for_each(|(g, r)| _ = ready(r, g.size)));
    }
}
/// La superficie, piena.
pub fn made(r: Relic) -> Option<Mesh> {
    match r {
        Relic::Hand(k) => palm_or_finger(k),
        Relic::Soldier(k) => bone(k),
        Relic::Star => meteor(),
        Relic::Case => Some(pipes()),
        Relic::Rocket => Some(candle()),
        Relic::Car => car(),
        Relic::Wheel => Some(wheel()),
    }
}

// ---------------------------------------------------------------------- arnesi

const NONE: Shape = (0, 9.0);

/// Scolpisce `f`, disegnata in unità grandi `k` metri: spigoli vivi, e solo i triangoli che servono.
fn bake(k: f32, (lo, hi, v): (Vec3, Vec3, f32), slack: f32, f: &(impl Fn(Vec3) -> Shape + Sync)) -> Option<Mesh> {
    let real = |p: Vec3| {
        let (m, d) = f(p / k);
        (m, d * k)
    };
    let g = Grid::sculpt(lo * k, hi * k, v * k, real);
    Some(super::lighten::lighten(forged(&g, &|p| real(p).1)?, slack * k))
}
fn joined(mut m: Mesh, s: Smith) -> Option<Mesh> {
    m.merge(&s.done()).ok()?;
    Some(m)
}
/// Taglio netto, con lo smusso largo `c`.
fn cut(a: f32, b: f32, c: f32) -> f32 {
    a.max(b).max((a + b) * std::f32::consts::FRAC_1_SQRT_2 + c)
}
fn shell(d: f32, a: f32, b: f32) -> f32 {
    (d - b).max(a - d)
}
/// Orlo arrotolato di una piastra che sta a `lift` dalla forma `t`, dentro il contorno `edge`.
fn roll(o: Shape, m: u8, t: f32, lift: f32, edge: f32, r: f32) -> Shape {
    add(o, m, vec2(t - lift + r * 0.35, edge + r * 0.6).length() - r)
}
fn keel(x: f32, w: f32) -> f32 {
    let u = (1.0 - x.abs() / w).max(0.0);
    u * u
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Spostato in `c`, con l'asse y lungo `d`.
fn along(c: Vec3, d: Vec3) -> Transform {
    Transform::from_translation(c).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize()))
}
fn lathe(s: &mut Smith, t: Transform, p: &[(f32, f32)], n: usize, m: u8) {
    let p: Vec<Vec2> = p.iter().map(|(r, y)| vec2(*r, *y)).collect();
    s.within(t, |s| s.turn(Vec3::ZERO, &p, (0.0, TAU), n, n > 6, 0.0, m));
}
/// Fascia smussata: raggio dentro e fuori, da `a` a `b` lungo l'asse.
fn ring(s: &mut Smith, t: Transform, (r, q): (f32, f32), (a, b): (f32, f32), n: usize, m: u8) {
    let e = ((q - r) * 0.35).min((b - a) * 0.3);
    lathe(s, t, &[(r, a), (q - e, a), (q, a + e), (q, b - e), (q - e, b), (r, b), (r, a)], n, m);
}
fn dome(s: &mut Smith, r: f32, m: u8) {
    let p = [vec2(r, 0.0), vec2(r * 0.86, r * 0.42), vec2(r * 0.45, r * 0.68), vec2(0.0, r * 0.74)];
    s.turn(Vec3::ZERO, &p, (0.0, TAU), 9, true, 0.0, m);
}
fn nut(s: &mut Smith, c: Vec3, d: Vec3, r: f32, h: f32, m: u8) {
    let d = d.normalize();
    s.rod(c, c + d * h, r, 6, m);
    s.rod(c, c + d * h * 1.5, r * 0.5, 8, m);
}
fn bend(a: Vec3, b: Vec3, c: Vec3, n: usize) -> Vec<Vec3> {
    (0..=n).map(|k| k as f32 / n as f32).map(|t| a.lerp(b, t).lerp(b.lerp(c, t), t)).collect()
}
/// Il punto della superficie che si incontra partendo da `from` verso `way`, e dove guarda.
fn land(f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3, reach: f32) -> Option<(Vec3, Vec3)> {
    let (way, mut p, near) = (way.normalize(), from, reach * 0.001);
    for _ in 0..160 {
        let d = f(p);
        if d < near {
            let e = reach * 0.006;
            let g = |a: Vec3| f(p + a * e) - f(p - a * e);
            return Some((p, vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(-way)));
        }
        p += way * (d * 0.8).clamp(near, reach * 0.1);
        if p.distance(from) > reach {
            break;
        }
    }
    None
}
/// Un ribattino posato sulla superficie.
fn stud(s: &mut Smith, f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3, reach: f32, r: f32, m: u8) {
    if let Some((p, n)) = land(f, from, way, reach) {
        s.within(along(p - n * r * 0.1, n), |s| dome(s, r, m));
    }
}
/// Fibbia: telaio di filo e ardiglione, con la cinghia che corre lungo `run`.
fn buckle(s: &mut Smith, f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3, run: Vec3, reach: f32, w: f32) {
    let Some((p, n)) = land(f, from, way, reach) else { return };
    let x = run.reject_from(n).normalize_or(Vec3::X);
    let t = Transform::from_translation(p + n * w * 0.12).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, n, x.cross(n))));
    s.within(t, |s| {
        let c = |a: f32, b: f32| vec3(a * w * 0.62, 0.0, b * w);
        s.wire(&[c(-1.0, -0.8), c(-0.8, -1.0), c(0.8, -1.0), c(1.0, -0.8), c(1.0, 0.8), c(0.8, 1.0), c(-0.8, 1.0), c(-1.0, 0.8), c(-1.0, -0.8)], w * 0.15, 6, mat::BRASS);
        s.wire(&[c(-1.0, 0.0), c(0.0, 0.0) + Vec3::Y * w * 0.2, c(1.15, 0.0)], w * 0.10, 5, mat::STEEL);
    });
}
/// Imbottitura trapunta: losanghe morbide, `u` e `v` in passi.
fn quilt(u: f32, v: f32, deep: f32) -> f32 {
    deep * (((u + v) * PI).sin().abs() * ((u - v) * PI).sin().abs()).sqrt()
}

// ---------------------------------------------------------------------- la Mano

/// Il guantone di cuoio: palmo, cuscinetti, e le pieghe di chi stringe.
fn glove(p: Vec3) -> f32 {
    let taper = 1.0 - 0.10 * ((p.z + 0.5) / 2.6).clamp(-1.0, 1.0);
    let core = bx(vec3(p.x / taper, p.y, p.z), vec3(0.0, 0.0, 0.05), vec3(2.60, 0.84, 2.55), 0.66);
    let pads = hand::FINGERS.iter().map(|f| ell(p, f.0 + vec3(0.0, -0.60, 0.55), vec3(0.68, 0.44, 0.74))).fold(9.0, f32::min);
    let thumb = ell(p, vec3(1.62, -0.58, 1.05), vec3(1.12, 0.66, 1.60));
    let heel = ell(p, vec3(-1.45, -0.60, 1.15), vec3(0.98, 0.54, 1.50));
    let mut d = blend(blend(core, pads, 0.22), blend(thumb, heel, 0.12), 0.26);
    if d.abs() > 0.35 {
        return d;
    }
    if p.y < -0.2 {
        // le tre pieghe grandi, e tante piccole attorno
        let on = ((-p.y - 0.2) * 2.0).min(1.0);
        let a = p.z + 1.25 - 0.20 * (p.x * 0.9).sin();
        let b = p.z + 0.35 - 0.11 * (p.x + 2.4).max(0.0).powi(2) * 0.6;
        let c = (vec2(p.x - 2.9, p.z - 1.3).length() - 2.35) * 0.9;
        d += on * (groove(a, 0.10, 0.10) + groove(b, 0.09, 0.09) + groove(c, 0.12, 0.13));
        d += on * 0.035 * (rough(p * vec3(1.6, 1.0, 4.6), 11) * 2.0).abs();
    }
    d + 0.02 * rough(p * 3.1, 12)
}
/// Il dorso sotto le piastre, un po' bombato.
fn back(p: Vec3) -> f32 {
    let taper = 1.0 - 0.10 * ((p.z + 0.5) / 2.6).clamp(-1.0, 1.0);
    let x = p.x / taper;
    let crown = 0.24 * (1.0 - (x / 2.7).powi(2)).max(0.0) * ((p.y + 0.1) / 0.8).clamp(0.0, 1.0);
    bx(vec3(x, p.y, p.z), vec3(0.0, 0.0, 0.05), vec3(2.64, 0.90, 2.62), 0.72) - crown
}
fn palm(p: Vec3) -> Shape {
    let mut o = add(NONE, mat::HIDE, glove(p));
    // il chiodo è passato da qui: un occhiello d'ottone ribattuto, dentro la luce
    let l = vec2(p.x, p.z).length();
    let lip = hoop(p, vec3(0.0, -0.86, 0.0), Vec3::Y, 0.80, 0.12).min(shell(l, 0.80, 1.04).max((p.y + 0.86).abs() - 0.075));
    o = add(o, mat::BRASS, lip);
    if l < 0.72 && p.y < -0.40 {
        o = (if p.y > -0.60 { mat::FIRE } else { mat::AIR }, (-0.60 - p.y).max(l - 0.72).max(-0.1));
    }
    if p.y < -0.25 {
        return o;
    }
    // il dorso: sotto, una lama d'acciaio che fa da fondo
    let t = back(p);
    let side = (p.x.abs() - 2.50).max(-0.02 - p.y);
    o = add(o, mat::STEEL, cut(shell(t, -0.06, 0.05), cut(side, (p.z - 0.08).abs() - 2.42, 0.03), 0.02));
    // tre lame sul polso: ognuna scivola sotto quella davanti
    for k in 0..3 {
        let from = 0.55 + 0.56 * k as f32 - 0.10 * keel(p.x, 2.6);
        let lift = 0.215 - 0.05 * k as f32 + 0.05 * (p.z - from) * -1.0;
        let edge = cut(side + 0.03 * k as f32, (p.z - from - 0.42).abs() - 0.42, 0.03);
        let m = if k == 1 { mat::PAINT } else { mat::ARMOR };
        o = add(o, m, cut(shell(t, lift - 0.09, lift), edge, 0.02));
        o = roll(o, mat::STEEL, t, lift, (edge).max(-(p.z - from - 0.60)), 0.058);
    }
    // la piastra grande, con quattro nervature che vanno a prendere le nocche
    let ribs = hand::FINGERS.iter().fold(0.0f32, |d, f| {
        let far = ((0.9 - p.z) / 3.2).clamp(0.0, 1.0);
        d.max(0.27 * keel(p.x - f.0.x * (0.72 + 0.28 * far), 0.50) * ease(far * 1.5))
    });
    // l'orlo davanti segue le quattro nocche
    let wave = hand::FINGERS.iter().fold(0.0f32, |d, f| d.max(0.34 * (1.0 - ((p.x - f.0.x) / 0.62).powi(2)).max(0.0)));
    let edge = cut(cut(side - 0.03, -2.16 + wave - p.z - 0.16 * keel(p.x, 2.6), 0.05), p.z - 0.72 + 0.10 * keel(p.x, 2.6), 0.05);
    let lift = 0.30;
    o = add(o, mat::ARMOR, cut(shell(t - ribs, lift - 0.14, lift), edge, 0.025));
    o = roll(o, mat::STEEL, t - ribs, lift + 0.01, edge, 0.085);
    // l'occhio del dorso, nella sua cornice
    let at = vec3(0.0, 1.34, -0.45);
    let e = vec2((p.x - at.x) / 1.40, (p.z - at.z) / 1.02);
    o = add(o, mat::BRASS, vec2((e.length() - 1.0) * 1.02, t - lift - 0.02).length() - 0.095);
    if p.y > 0.6 {
        o = eye(o, p, at, Vec3::Y, 0.86);
    }
    o
}
/// Una falange, dall'articolazione in poi lungo -z: cuoio sotto, sul dorso lamine che si accavallano.
fn phalanx(p: Vec3, long: f32, r: f32, last: bool) -> Shape {
    let end = vec3(0.0, if last { -0.10 } else { 0.0 }, -long);
    let tip = if last { r * 0.74 } else { r * 0.90 };
    let core = cap(p, Vec3::ZERO, end, r, tip);
    let under = (-p.y / r).clamp(0.0, 1.0);
    let folds = 0.05 * ((p.z * 6.3 + 0.8 * p.x).sin().max(0.0)).powi(3) * under;
    if core > 0.45 {
        return (mat::AIR, core - 0.40);
    }
    let mut o = add(NONE, mat::HIDE, core + folds + 0.02 * rough(p * 4.0, 22));
    // cucitura lungo il fianco
    o.1 += groove(p.y + r * 0.10, 0.045, 0.035) * (core.abs() < 0.2) as i32 as f32;
    // le lamine: sempre più strette verso la punta, ognuna col suo orlo
    let t = core - 0.09 * keel(p.x, r * 0.55) * (p.y > 0.0) as i32 as f32;
    let n = if last { 3 } else { 4 };
    let (a, b) = (-r * 0.30, -long * if last { 0.96 } else { 0.94 });
    let step = (b - a) / n as f32;
    for k in (0..n).rev() {
        let from = a + step * k as f32;
        let u = (from - p.z) / -step;
        let lift = 0.115 - 0.075 * u.clamp(-0.4, 1.3) + 0.03;
        let low = r * (0.02 + 0.10 * (u - 0.5).abs()) - p.y;
        let edge = cut(low, (p.z - from - step * 0.55).abs() + step * 0.62, 0.03);
        let m = if k == 0 && !last { mat::STEEL } else { mat::ARMOR };
        o = add(o, m, cut(shell(t, lift - 0.10, lift), edge, 0.02));
        o = roll(o, mat::STEEL, t, lift, edge.max(p.z - from + step * -0.35), 0.045);
    }
    // la nocca: una coppa bombata con lo spigolo
    let cup = ell(p, vec3(0.0, r * 0.22, 0.0), vec3(r * 1.10, r * 1.04, r * 0.96)) - 0.10 * keel(p.x, r * 0.5);
    let edge = -p.y - r * 0.12 + 0.35 * (p.z / r).abs().powi(2) * r * 0.4;
    o = add(o, mat::STEEL, cut(shell(cup, -0.14, 0.02), edge, 0.03));
    o = roll(o, mat::STEEL, cup, 0.03, edge, 0.05);
    if last {
        // il ditale, e l'unghia di ferro battuto
        let thimble = cut(shell(core, -0.10, 0.07), p.z + long - r * 0.05, 0.02);
        o = add(o, mat::STEEL, thimble);
        let u = ((-long - r * 0.15 - p.z) / (r * 0.95)).clamp(0.0, 1.0);
        let claw = bx(p, vec3(0.0, r * (0.34 - 0.20 * u), -long - r * 0.55), vec3(r * (0.56 - 0.26 * u), 0.13 - 0.09 * u, r * 0.52), 0.04);
        o = add(o, mat::STEEL, claw - 0.03 * keel(p.x, r * 0.4) * (1.0 - u));
    }
    o
}
fn sleeve(p: Vec3) -> (f32, f32, f32) {
    let wide = 1.30 + 0.62 * ((p.z - 0.8) / 6.0).clamp(0.0, 1.0).powf(1.2);
    ((vec2(p.x, p.y * 1.10).length() - wide) * 0.9, (p.y * 1.10).atan2(p.x), wide)
}
/// L'avambraccio: il guanto, il manichino svasato, e quattro lunghe piastre che finiscono a punta. Oltre c'è solo luce.
fn arm(p: Vec3) -> Shape {
    let (core, a, wide) = sleeve(p);
    let mut o = add(NONE, mat::HIDE, (core + 0.05 * (p.z * 5.0 + (a * 2.0).sin()).sin()).max((p.z - 0.4).abs() - 1.2));
    o = add(o, mat::DARK, (core - 0.02 - quilt(a / TAU * 16.0, p.z * 1.7, 0.09)).max((p.z - 3.7).abs() - 2.6));
    let part = (a / FRAC_PI_2 + 0.5).rem_euclid(1.0) - 0.5;
    // le piastre lunghe, con la chiglia, sempre più staccate dal braccio
    let half = 0.44 * (1.0 - ((p.z - 4.2) / 4.6).max(0.0).powf(1.6));
    let flare = 0.30 * ((p.z - 3.0) / 5.0).clamp(0.0, 1.0).powi(2);
    let t = core - flare - 0.10 * keel(part, 0.16);
    let edge = cut((part.abs() - half) * wide * 1.4, 1.95 - p.z, 0.04);
    let slot = groove((part.abs() - 0.24 * (half / 0.44)) * wide * 1.5, 0.06, 0.05) * ((p.z - 2.6) * 3.0).clamp(0.0, 1.0);
    // ferro nudo col filo d'ottone: smaltate di bianco, in pieno sole parevano gesso
    let red = part.abs() < 0.10 * (half / 0.44) && p.z > 2.8;
    o = add(o, if red { mat::SUIT } else { mat::STEEL }, cut(shell(t, 0.02, 0.20) + slot, edge, 0.03));
    o = roll(o, mat::BRASS, t, 0.20, edge, 0.085);
    // due cinghie di cuoio che le tengono
    for z in [3.75f32, 5.05] {
        o = add(o, mat::LEATHER, cut(shell(core, 0.0, 0.14), (p.z - z).abs() - 0.17, 0.02));
    }
    // il manichino, a campana verso il gomito, scanalato
    let bell = core - 0.16 - 0.42 * ((p.z - 1.0) / 1.7).clamp(0.0, 1.0).powf(1.5);
    let teeth = 0.06 * (1.0 - (((a / TAU * 20.0).fract() + 1.0).fract() * 2.0 - 1.0).abs() * 2.4).max(0.0).powi(2) * ((p.z - 1.3) * 2.0).clamp(0.0, 1.0);
    let long = cut(1.02 - p.z, p.z - 2.62 - 0.10 * (a * 4.0).cos(), 0.03);
    o = add(o, mat::ARMOR, cut(shell(bell + teeth, -0.10, 0.03), long, 0.02));
    o = roll(o, mat::STEEL, bell, 0.05, long, 0.095);
    o = add(o, mat::BRASS, cut(shell(core, 0.0, 0.30), (p.z - 1.10).abs() - 0.13, 0.04));
    // in fondo il braccio è vuoto: dentro è luce
    if p.z > 5.9 && core < -0.10 {
        o = (if p.z < 6.15 { mat::FIRE } else { mat::AIR }, (p.z - 6.15).max(core + 0.10).max(-0.1));
    }
    o
}
fn palm_or_finger(k: usize) -> Option<Mesh> {
    let mut s = Smith::on(Transform::from_scale(Vec3::splat(hand::S)));
    if k == 0 {
        let m = bake(hand::S, (vec3(-3.0, -1.5, -3.2), vec3(3.2, 2.2, 3.0), 0.074), 0.012, &palm)?;
        let f = |p: Vec3| palm(p).1;
        for x in [-1.0f32, 1.0] {
            for z in [-1.7f32, -1.0, -0.3, 0.4] {
                stud(&mut s, &f, vec3(x * 2.16, 2.4, z), Vec3::NEG_Y, 3.0, 0.10, mat::BRASS);
            }
            for z in [1.05f32, 1.62, 2.15] {
                for y in [0.12f32, 0.62] {
                    stud(&mut s, &f, vec3(x * 3.4, y, z), Vec3::NEG_X * x, 3.0, 0.085, mat::STEEL);
                }
            }
            // il cuoio è cucito a mano sotto le piastre
            for k in 0..20 {
                let from = vec3(x * 3.4, -0.30, -2.3 + 0.24 * k as f32);
                if let Some((p, n)) = land(&f, from, Vec3::NEG_X * x, 2.0) {
                    s.within(along(p, n), |s| s.bx(Vec3::ZERO, vec3(0.022, 0.022, 0.075), 0.015, mat::TAPE));
                }
            }
        }
        for k in 0..12 {
            let d = Vec2::from_angle((k as f32 + 0.5) / 12.0 * TAU);
            s.within(along(vec3(d.x * 0.95, -0.93, d.y * 0.95), Vec3::NEG_Y), |s| dome(s, 0.055, mat::BRASS));
            let e = d * vec2(1.62, 1.22);
            if (2..10).contains(&(k % 12)) || k % 3 == 0 {
                stud(&mut s, &f, vec3(e.x, 2.4, -0.45 + e.y), Vec3::NEG_Y, 3.0, 0.065, mat::STEEL);
            }
        }
        return joined(m, s);
    }
    if k == 11 {
        let m = bake(hand::S, (vec3(-2.8, -2.6, -1.0), vec3(2.8, 2.6, 9.0), 0.092), 0.014, &arm)?;
        let f = |p: Vec3| arm(p).1;
        for q in 0..4 {
            let mid = q as f32 * FRAC_PI_2;
            for z in [3.15f32, 4.4, 5.6] {
                for off in [-0.52f32, 0.52] {
                    let d = vec3((mid + off).cos(), (mid + off).sin(), 0.0);
                    stud(&mut s, &f, d * 3.4 + Vec3::Z * z, -d, 3.0, 0.085, mat::BRASS);
                }
            }
            let d = vec3((mid + FRAC_PI_2 * 0.5).cos(), (mid + FRAC_PI_2 * 0.5).sin(), 0.0);
            for z in [3.75f32, 5.05] {
                buckle(&mut s, &f, d * 3.4 + Vec3::Z * z, -d, Vec3::Z.cross(d), 3.0, 0.20);
            }
            for off in [-0.4f32, 0.0, 0.4] {
                let d = vec3((mid + off).cos(), (mid + off).sin(), 0.0);
                stud(&mut s, &f, d * 3.4 + Vec3::Z * 1.42, -d, 3.0, 0.075, mat::STEEL);
            }
        }
        return joined(m, s);
    }
    let last = matches!(k, 5..=8 | 10);
    let d = match k {
        1..=4 => hand::FINGERS[k - 1],
        5..=8 => hand::FINGERS[k - 5],
        _ => hand::THUMB,
    };
    let (long, r) = (d.1 * if last { 1.0 - hand::KNUCKLE } else { hand::KNUCKLE }, d.2 * if last { 0.92 } else { 1.0 });
    let f = |p: Vec3| phalanx(p, long, r, last);
    let w = r + 0.35;
    let m = bake(hand::S, (vec3(-w, -w, -long - r - 0.45), vec3(w, w, w), 0.060), 0.010, &f)?;
    let g = |p: Vec3| f(p).1;
    for x in [-1.0f32, 1.0] {
        stud(&mut s, &g, vec3(x * r * 2.2, r * 0.16, 0.0), Vec3::NEG_X * x, 2.0, 0.13, mat::BRASS);
        for u in [0.35f32, 0.60, 0.85] {
            stud(&mut s, &g, vec3(x * r * 2.2, r * 0.30, -long * u), Vec3::NEG_X * x, 2.0, 0.055, mat::STEEL);
        }
    }
    joined(m, s)
}

// ---------------------------------------------------------------------- la Stella

/// Le punte: prima le sei lunghe, poi le otto corte.
fn rays() -> Vec<(Vec3, f32)> {
    let long = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|v| [(v, 2.6), (-v, 2.6)]);
    let short = (0..8).map(|k| {
        let s = |b: i32| if k & b == 0 { 1.0 } else { -1.0 };
        (vec3(s(1), s(2), s(4)).normalize(), 1.95)
    });
    long.chain(short).collect()
}
/// Una palla di ghisa andata in pezzi e rimasta insieme: zolle a facce piane, e in mezzo il fuoco.
fn meteor() -> Option<Mesh> {
    let mut seeds: Vec<(Vec3, f32)> = rays().iter().map(|(d, l)| (*d, if *l > 2.0 { 1.42 } else { 1.38 })).collect();
    for k in 0..26 {
        let y = 1.0 - (k as f32 + 0.5) / 13.0;
        let a = k as f32 * 2.399 + 0.4;
        let r = (1.0 - y * y).sqrt();
        let d = (vec3(a.cos() * r, y, a.sin() * r) + 0.16 * vec3((a * 3.0).sin(), (a * 5.0).cos(), (a * 7.0).sin())).normalize();
        if seeds.iter().all(|s| s.0.distance(d) > 0.40) {
            seeds.push((d, 1.34 + 0.12 * (a * 11.0).sin()));
        }
    }
    let shape = move |p: Vec3| {
        let l = p.length();
        if l > 1.9 || l < 0.6 {
            return (if l < 1.0 { mat::SCORCH } else { mat::AIR }, l - 1.5);
        }
        let d = p / l + 0.10 * vec3(rough(p * 2.2, 31), rough(p * 2.2, 32), rough(p * 2.2, 33));
        let (mut a, mut b) = ((9.0f32, 0), 9.0f32);
        for (k, s) in seeds.iter().enumerate() {
            let e = s.0.distance(d);
            if e < a.0 {
                b = a.0;
                a = (e, k);
            } else {
                b = b.min(e);
            }
        }
        let gap = b - a.0;
        let (n, high) = seeds[a.1];
        // la faccia è quasi piana, con l'orlo smangiato
        let face = p.dot(n) * 0.72 + l * 0.28 - high + 0.05 * rough(p * 3.6, 34) + 0.03 * rough(p * 9.0, 35);
        let clod = cut(face, (0.075 - gap) * 0.9, 0.035);
        add(add(NONE, mat::FIRE, l - 1.20 - 0.05 * rough(p * 4.0, 36)), mat::SCORCH, clod)
    };
    let m = bake(1.0, (Vec3::splat(-1.7), Vec3::splat(1.7), 0.060), 0.008, &shape)?;
    let mut s = Smith::default();
    for (k, (d, long)) in rays().into_iter().enumerate() {
        let big = if long > 2.0 { 1.0 } else { 0.82 };
        s.within(along(d * 1.22, d) * Transform::from_rotation(Quat::from_rotation_y(k as f32 * 0.7)), |s| {
            let y = long - 1.22;
            // chiodo da fabbro: base quadra, collo, e la punta a quattro facce
            let p = [(0.36, 0.02), (0.36, 0.20), (0.27, 0.27), (0.22, 0.34), (0.27, 0.42), (0.20, y * 0.62), (0.075, y * 0.94), (0.0, y)];
            lathe(s, default(), &p.map(|(r, h)| (r * big, h)), 4, mat::STEEL);
            ring(s, default(), (0.24 * big, 0.47 * big), (0.06, 0.17), 16, mat::BRASS);
            for j in 0..4 {
                let a = Vec2::from_angle((j as f32 + 0.5) * FRAC_PI_2) * 0.40 * big;
                s.within(Transform::from_xyz(a.x, 0.165, a.y), |s| dome(s, 0.060 * big, mat::STEEL));
            }
        });
    }
    joined(m, s)
}

// ---------------------------------------------------------------------- l'Organo

/// La cassa con le sette canne: canne vere, col piede a cono, la bocca col labbro e il bordo arrotolato.
fn pipes() -> Mesh {
    let mut s = Smith::on(Transform::from_scale(Vec3::splat(organ::SCALE)));
    let up = Transform::default();
    // il somiere: ghisa, cantonali d'acciaio, una targa di smalto rosso
    s.bx(vec3(0.0, -0.08, 0.0), vec3(0.655, 0.150, 0.160), 0.02, mat::CAST);
    s.bx(vec3(0.0, 0.085, 0.0), vec3(0.690, 0.020, 0.190), 0.010, mat::STEEL);
    s.bx(vec3(0.0, 0.112, 0.0), vec3(0.670, 0.010, 0.172), 0.006, mat::BRASS);
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            s.pull(vec3(x * 0.640, -0.08, z * 0.147), (Vec3::Z, Vec3::X), &eight(Vec2::splat(0.026), 0.007), (-0.158, 0.158), Vec2::ZERO, mat::STEEL);
            for y in [-0.19, -0.08, 0.03] {
                nut(&mut s, vec3(x * 0.640, y, z * 0.172), Vec3::Z * z, 0.013, 0.008, mat::STEEL);
            }
        }
        // il tubo dell'aria che entra di fianco, con la ghiera
        let path = bend(vec3(x * 0.655, -0.06, 0.03), vec3(x * 0.80, -0.06, 0.03), vec3(x * 0.78, 0.13, 0.05), 6);
        s.wire(&path, 0.030, 10, mat::BRASS);
        s.wire(&bend(vec3(x * 0.78, 0.13, 0.05), vec3(x * 0.77, 0.32, 0.03), vec3(x * 0.55, 0.32, 0.0), 7), 0.030, 10, mat::BRASS);
        ring(&mut s, along(vec3(x * 0.575, 0.32, 0.0), Vec3::X), (0.028, 0.044), (-0.014, 0.014), 12, mat::STEEL);
        nut(&mut s, vec3(x * 0.655, -0.06, 0.03), Vec3::X * x, 0.052, 0.030, mat::STEEL);
        ring(&mut s, along(vec3(x * 0.78, 0.13, 0.05), Vec3::Y), (0.028, 0.044), (-0.018, 0.018), 12, mat::STEEL);
    }
    s.bx(vec3(0.0, -0.08, -0.163), vec3(0.500, 0.098, 0.010), 0.005, mat::PAINT);
    s.bx(vec3(0.0, -0.08, -0.170), vec3(0.150, 0.066, 0.008), 0.004, mat::BRASS);
    s.bx(vec3(0.0, -0.08, -0.176), vec3(0.136, 0.053, 0.006), 0.003, mat::ARMOR);
    for x in [-0.460f32, -0.200, 0.200, 0.460] {
        for y in [-0.155, -0.005] {
            s.within(along(vec3(x, y, -0.172), Vec3::NEG_Z), |s| dome(s, 0.012, mat::BRASS));
        }
    }
    // la tastiera, dalla parte di chi lo porta
    s.bx(vec3(0.0, -0.055, 0.190), vec3(0.440, 0.020, 0.050), 0.006, mat::STEEL);
    for k in 0..21 {
        let x = (k as f32 - 10.0) * 0.040;
        s.bx(vec3(x, -0.028, 0.196), vec3(0.018, 0.010, 0.044), 0.004, mat::TAPE);
        if ![2, 6, 9, 13, 16, 20].contains(&k) {
            s.bx(vec3(x + 0.020, -0.012, 0.180), vec3(0.010, 0.010, 0.026), 0.004, mat::DARK);
        }
    }
    for (k, high) in organ::HIGH.iter().enumerate() {
        let r = 0.070;
        let m = if k % 2 == 1 { mat::STEEL } else { mat::BRASS };
        s.within(Transform::from_translation(organ::pipe(k)), |s| {
            ring(s, up, (0.0, 0.066), (0.10, 0.140), 16, mat::CAST);
            // il piede, a cono
            lathe(s, up, &[(0.030, 0.13), (0.036, 0.15), (r, 0.255), (r, 0.275)], 20, m);
            // dentro è nera, e davanti ha la bocca
            lathe(s, up, &[(r - 0.008, 0.255), (r - 0.008, 0.400)], 16, mat::DARK);
            let wall = [vec2(r - 0.007, 0.27), vec2(r, 0.27), vec2(r, 0.37), vec2(r - 0.007, 0.37), vec2(r - 0.007, 0.27)];
            s.turn(Vec3::ZERO, &wall, (-FRAC_PI_2 + 0.62, TAU - FRAC_PI_2 - 0.62), 16, true, 0.0, m);
            // i due labbri, piatti e battuti
            for (y, tilt) in [(0.255f32, 0.20f32), (0.395, -0.24)] {
                let t = Transform::from_xyz(0.0, y, -r * 0.93).with_rotation(Quat::from_rotation_x(tilt));
                s.within(t, |s| s.bx(Vec3::ZERO, vec3(0.040, 0.026, 0.005), 0.003, m));
            }
            for x in [-1.0f32, 1.0] {
                s.bx(vec3(x * 0.045, 0.325, -r * 0.92), vec3(0.005, 0.060, 0.014), 0.003, m);
            }
            // la canna, col giunto saldato e la bocca svasata
            let h = *high;
            lathe(s, up, &[(r, 0.365), (r, h - 0.075), (r + 0.006, h - 0.07), (r + 0.006, h - 0.05), (r, h - 0.045), (r + 0.003, h - 0.02), (r + 0.016, h + 0.010)], 20, m);
            lathe(s, up, &[(r + 0.010, h + 0.012), (r - 0.006, h - 0.02), (r - 0.008, h - 0.30)], 20, mat::DARK);
            let lip: Vec<Vec3> = (0..=20).map(|k| Vec2::from_angle((k % 20) as f32 / 20.0 * TAU) * (r + 0.013)).map(|v| vec3(v.x, h + 0.012, v.y)).collect();
            s.wire(&lip, 0.0085, 6, mat::BRASS);
            // chi lo porta la vede da sotto: uno sfiato per canna, acceso dentro
            let low = Transform::from_xyz(0.0, -0.225, 0.0).with_rotation(Quat::from_rotation_x(PI));
            lathe(s, low, &[(0.070, 0.0), (0.070, 0.018), (0.046, 0.026), (0.044, 0.050), (0.062, 0.100), (0.056, 0.100), (0.036, 0.055)], 16, mat::BRASS);
            lathe(s, low, &[(0.044, 0.060), (0.0, 0.062)], 12, mat::FIRE);
        });
    }
    // il frontone: due bracci a sbalzo davanti e dietro, imbullonati
    for z in [-0.098f32, 0.098] {
        for x in [-1.0f32, 1.0] {
            let (a, b) = (vec3(0.0, 0.640, z), vec3(x * 0.600, 0.430, z));
            let d = (b - a).normalize();
            s.pull(a, (Vec3::Z, d.cross(Vec3::Z)), &eight(vec2(0.010, 0.034), 0.004), (0.0, a.distance(b)), Vec2::ZERO, mat::BRASS);
            s.pull(a, (Vec3::Z, d.cross(Vec3::Z)), &eight(vec2(0.014, 0.012), 0.004), (0.0, a.distance(b)), Vec2::ZERO, mat::STEEL);
            for k in 0..4 {
                let p = a.lerp(b, (k as f32 * organ::STEP) / 0.600) + Vec3::Z * z.signum() * 0.012;
                nut(&mut s, p, Vec3::Z * z.signum(), 0.016, 0.010, mat::STEEL);
            }
        }
        s.within(along(vec3(0.0, 0.655, z), Vec3::Z * z.signum()), |s| {
            lathe(s, up, &[(0.050, 0.0), (0.050, 0.016), (0.040, 0.024), (0.0, 0.026)], 16, mat::BRASS);
        });
    }
    // il cuscino e le cinghie
    s.rod(vec3(-0.42, -0.185, 0.17), vec3(0.42, -0.185, 0.17), 0.058, 14, mat::HIDE);
    for x in [-0.30f32, 0.0, 0.30] {
        ring(&mut s, along(vec3(x, -0.185, 0.17), Vec3::X), (0.050, 0.064), (-0.024, 0.024), 14, mat::LEATHER);
    }
    for x in [-0.44f32, 0.44] {
        ring(&mut s, along(vec3(x, -0.185, 0.17), Vec3::X), (0.0, 0.050), (-0.018, 0.018), 14, mat::STEEL);
    }
    s.done()
}
/// Un razzo, la punta verso +y: un cero colato, con l'ogiva d'ottone e le alette rivettate.
fn candle() -> Mesh {
    let mut s = Smith::on(Transform::from_scale(Vec3::splat(organ::SCALE)));
    let up = Transform::default();
    lathe(&mut s, up, &[(0.0, -0.200), (0.050, -0.200), (0.074, -0.180), (0.074, 0.130)], 18, mat::ARMOR);
    lathe(&mut s, up, &[(0.078, 0.120), (0.080, 0.150), (0.072, 0.200), (0.052, 0.250), (0.026, 0.290), (0.012, 0.305), (0.012, 0.330), (0.0, 0.334)], 18, mat::BRASS);
    ring(&mut s, up, (0.066, 0.084), (0.108, 0.130), 18, mat::STEEL);
    ring(&mut s, up, (0.066, 0.082), (-0.010, 0.010), 18, mat::PAINT);
    ring(&mut s, up, (0.066, 0.084), (-0.182, -0.158), 18, mat::STEEL);
    for k in 0..4 {
        let t = Transform::from_rotation(Quat::from_rotation_y(k as f32 * FRAC_PI_2 + 0.4));
        s.within(t, |s| {
            let fin = [vec2(0.070, -0.110), vec2(0.070, -0.250), vec2(0.165, -0.290), vec2(0.165, -0.215)];
            s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &fin, (-0.006, 0.006), Vec2::ZERO, mat::STEEL);
            for y in [-0.140, -0.200] {
                s.rod(vec3(0.082, y, -0.012), vec3(0.082, y, 0.012), 0.008, 6, mat::BRASS);
            }
        });
    }
    let low = Transform::from_xyz(0.0, -0.195, 0.0).with_rotation(Quat::from_rotation_x(PI));
    lathe(&mut s, low, &[(0.036, 0.0), (0.040, 0.020), (0.062, 0.075), (0.054, 0.075), (0.034, 0.030)], 14, mat::CAST);
    lathe(&mut s, low, &[(0.050, 0.060), (0.0, 0.066)], 12, mat::FIRE);
    s.done()
}

// ---------------------------------------------------------------------- il Carro

/// La cassa: uno scudo curvo di lamiera smaltata, orlato d'acciaio, con un occhio davanti.
fn body(p: Vec3) -> Shape {
    let l = vec2(p.x * 0.95, (p.z - 0.30).min(0.0) * 0.92).length();
    let a = p.x.atan2(0.3 - p.z.min(0.29));
    let top = 1.95 - 0.95 * ((p.z + 0.75) / 1.6).clamp(0.0, 1.0).powf(0.8) + 0.10 * keel(p.x, 0.45);
    let front = (p.z < 0.1) as i32 as f32;
    // pancia, chiglia in mezzo, e nervature che si aprono dal basso
    let belly = 0.07 * (((p.y - 0.75) / 1.1).clamp(0.0, 1.0) * PI).sin();
    let ribs = 0.045 * (1.0 - (((a * 3.2 + 0.5).rem_euclid(1.0)) * 2.0 - 1.0).abs() * 3.0).max(0.0).powi(2) * ((p.y - 0.95) * 4.0).clamp(0.0, 1.0);
    let t = l - 0.98 - belly - (0.05 * keel(p.x, 0.20) + ribs) * front;
    let edge = cut(cut(p.y - top, 0.72 - p.y, 0.01), p.z - 0.95, 0.02);
    let red = a.abs() < 0.30 || a.abs() > 1.22 && p.z > -0.2 && p.y < top - 0.30;
    let mut o = add(NONE, mat::LEATHER, (shell(t, -0.085, -0.03) - quilt(a * 5.0, p.y * 6.0, 0.012)).max(edge + 0.02));
    o = add(o, if red { mat::PAINT } else { mat::ARMOR }, cut(shell(t, -0.035, 0.030), edge, 0.008));
    // il listello che divide lo smalto rosso dall'avorio, e l'orlo
    let line = (a.abs() - 0.30).abs() * 1.0;
    o = add(o, mat::BRASS, cut(shell(t, -0.02, 0.045), line - 0.022, 0.006).max(edge));
    o = roll(o, mat::STEEL, t, 0.018, edge, 0.048);
    o = add(o, mat::STEEL, cut(shell(t, -0.05, 0.062), (p.y - 0.82).abs() - 0.075, 0.012).max(p.z - 0.95));
    let at = vec3(0.0, 1.46, -0.86);
    if p.z < -0.5 {
        o = add(o, mat::BRASS, (vec2(((p.x / 0.40).hypot((p.y - at.y) / 0.29) - 1.0) * 0.29, p.z - at.z - 0.03).length() - 0.030).max(p.z + 0.5));
        o = eye(o, p, at, Vec3::NEG_Z, 0.245);
    }
    o
}
fn car() -> Option<Mesh> {
    let m = bake(1.0, (vec3(-1.20, 0.62, -1.20), vec3(1.20, 2.20, 1.20), 0.030), 0.0035, &body)?;
    let mut s = Smith::default();
    let f = |p: Vec3| body(p).1;
    for k in 0..15 {
        let a = (k as f32 - 7.0) * 0.21;
        let d = vec3(a.sin(), 0.0, -a.cos());
        stud(&mut s, &f, vec3(0.0, 0.82, 0.30) + d * 2.0, -d, 1.8, 0.030, mat::BRASS);
        if a.abs() > 0.5 && a.abs() < 1.3 {
            stud(&mut s, &f, vec3(0.0, 1.66 - 0.22 * (a.abs() - 0.5), 0.30) + d * 2.0, -d, 1.8, 0.024, mat::STEEL);
        }
    }
    // il pavimento: assi di quercia su un telaio di ghisa
    for k in 0..9 {
        let x = (k as f32 - 4.0) * 0.196;
        let long = 0.80 - 0.26 * (x.abs() / 0.8).powi(3);
        s.bx(vec3(x, 0.835, 0.92 - long), vec3(0.092, 0.022, long), 0.008, mat::WOOD_Z);
        for z in [0.80f32, 0.92 - long * 1.55] {
            s.within(Transform::from_xyz(x, 0.856, z), |s| dome(s, 0.017, mat::STEEL));
        }
    }
    for z in [-0.36f32, 0.25, 0.86] {
        s.bx(vec3(0.0, 0.765, z), vec3(0.90, 0.045, 0.055), 0.012, mat::CAST);
    }
    s.bx(vec3(0.0, 0.820, 0.955), vec3(0.93, 0.060, 0.022), 0.010, mat::STEEL);
    for k in 0..8 {
        nut(&mut s, vec3((k as f32 - 3.5) * 0.245, 0.820, 0.977), Vec3::Z, 0.024, 0.014, mat::BRASS);
    }
    // l'asse sulle balestre
    s.rod(vec3(-1.45, 1.15, 0.25), vec3(1.45, 1.15, 0.25), 0.062, 14, mat::STEEL);
    for x in [-1.0f32, 1.0] {
        let c = vec3(x * 1.06, 1.15, 0.25);
        ring(&mut s, along(c, Vec3::X * x), (0.055, 0.115), (-0.060, 0.060), 18, mat::BRASS);
        for k in 0..4 {
            let long = 0.62 - 0.13 * k as f32;
            let y = 0.92 + 0.030 * k as f32;
            let path = bend(vec3(c.x, y + 0.15 * (long / 0.62).powi(2), 0.25 - long), vec3(c.x, y - 0.15 * (long / 0.62).powi(2), 0.25), vec3(c.x, y + 0.15 * (long / 0.62).powi(2), 0.25 + long), 8);
            for w in path.windows(2) {
                let (mid, d) = ((w[0] + w[1]) * 0.5, w[1] - w[0]);
                let t = Transform::from_translation(mid).with_rotation(Quat::from_rotation_arc(Vec3::Z, d.normalize()));
                s.within(t, |s| s.bx(Vec3::ZERO, vec3(0.042, 0.011, d.length() * 0.52), 0.003, mat::STEEL));
            }
        }
        for z in [-0.05f32, 0.05] {
            s.wire(&[c + vec3(-0.055, -0.27, z), c + vec3(-0.055, 0.02, z), c + vec3(0.0, 0.085, z), c + vec3(0.055, 0.02, z), c + vec3(0.055, -0.27, z)], 0.014, 6, mat::CAST);
        }
        for z in [-0.36f32, 0.86] {
            s.rod(vec3(x * 0.88, 0.80, z), vec3(x * 1.06, 1.05, z), 0.026, 8, mat::CAST);
        }
        // l'ala: penne di lamiera a ventaglio su una cerniera d'ottone, le corte sopra le lunghe
        let root = vec3(x * 0.90, 1.70, -0.40);
        for (row, n, long, wide, m) in [(0, 7, 1.42f32, 0.112f32, mat::STEEL), (1, 6, 0.80, 0.098, mat::ARMOR)] {
            for k in 0..n {
                let u = k as f32 / (n - 1) as f32;
                let a = 0.42 + 0.95 * u;
                let d = vec3(x * 0.42, a.sin(), a.cos()).normalize();
                let up = vec3(0.0, a.cos(), -a.sin());
                let flat = vec3(x, -0.30, -0.25).normalize();
                let l = long * (0.80 + 0.20 * (u * PI).sin() + 0.10 * u);
                let off = flat * (0.030 * row as f32 + 0.012 * k as f32);
                let path: Vec<(Vec3, f32)> = [0.0f32, 0.14, 0.34, 0.56, 0.76, 0.90, 1.0]
                    .iter()
                    .map(|t| (root + off + d * l * *t + up * 0.16 * l * t * t, wide * [0.35, 0.72, 0.95, 1.0, 0.84, 0.50, 0.0][(t * 6.0 + 0.5) as usize]))
                    .collect();
                s.blade(&path, flat, 0.030, m);
                // il calamo
                let quill: Vec<Vec3> = path[..6].iter().map(|p| p.0 + flat * 0.016).collect();
                s.wire(&quill, 0.0085, 5, mat::BRASS);
            }
        }
        let hinge = along(root - Vec3::X * x * 0.06, Vec3::X * x);
        lathe(&mut s, hinge, &[(0.0, -0.02), (0.125, -0.02), (0.135, 0.02), (0.120, 0.10), (0.085, 0.145), (0.045, 0.165), (0.0, 0.170)], 20, mat::BRASS);
        for k in 0..6 {
            let v = Vec2::from_angle(k as f32 / 6.0 * TAU) * 0.100;
            s.within(hinge * Transform::from_xyz(v.x, 0.125, v.y), |s| dome(s, 0.017, mat::STEEL));
        }
        // il corrimano, fasciato di cuoio dove si stringe
        let (a, b, c) = (vec3(x * 0.40, 1.98, -0.52), vec3(x * 0.92, 1.92, -0.45), vec3(x * 0.90, 1.52, 0.20));
        let path = bend(a, b, c, 12);
        s.wire(&path, 0.026, 8, mat::STEEL);
        s.wire(&path[2..8], 0.036, 8, mat::LEATHER);
        s.rod(a, a + vec3(0.0, -0.16, -0.10), 0.022, 8, mat::STEEL);
        s.rod(c, c + vec3(x * 0.03, -0.18, 0.0), 0.022, 8, mat::STEEL);
        // catene dal timone alla cassa: anelli veri, uno di piatto e uno di taglio
        let path = bend(vec3(x * 0.10, 0.94, -1.90), vec3(x * 0.40, 0.70, -1.30), vec3(x * 0.72, 0.82, -0.50), 13);
        for (k, w) in path.windows(2).enumerate() {
            let t = Transform::from_translation((w[0] + w[1]) * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Z, (w[1] - w[0]).normalize()) * Quat::from_rotation_z((k % 2) as f32 * FRAC_PI_2));
            s.within(t, |s| {
                let l = w[0].distance(w[1]) * 0.66;
                let p: Vec<Vec3> = (0..=10).map(|k| Vec2::from_angle((k % 10) as f32 / 10.0 * TAU)).map(|v| vec3(v.x * 0.036, 0.0, v.y * l)).collect();
                s.wire(&p, 0.012, 5, mat::STEEL);
            });
        }
    }
    // il timone: legno a otto facce, fasciato di ferro, e in punta il rostro
    let (a, b) = (vec3(0.0, 0.76, 0.30), vec3(0.0, 0.95, -2.25));
    let d = (b - a).normalize();
    s.pull(a, (Vec3::X, d.cross(Vec3::X)), &eight(Vec2::splat(0.085), 0.035), (0.0, a.distance(b)), Vec2::ZERO, mat::WOOD_Z);
    let on = along(a, d);
    for y in [0.62f32, 1.12, 1.30, 1.80, 2.10] {
        ring(&mut s, on, (0.070, 0.112), (y - 0.040, y + 0.040), 16, mat::STEEL);
        for k in 0..4 {
            let v = Vec2::from_angle((k as f32 + 0.5) * FRAC_PI_2);
            let v = on.rotation * vec3(v.x, 0.0, v.y);
            nut(&mut s, a + d * y + v * 0.108, v, 0.020, 0.014, mat::BRASS);
        }
    }
    let tip = along(vec3(0.0, 0.95, -2.20), vec3(0.0, 0.10, -0.95));
    lathe(&mut s, tip, &[(0.10, -0.10), (0.20, -0.08), (0.235, -0.02), (0.235, 0.05), (0.19, 0.08), (0.17, 0.12), (0.19, 0.16), (0.20, 0.24), (0.15, 0.34), (0.11, 0.42)], 24, mat::BRASS);
    lathe(&mut s, tip, &[(0.13, 0.30), (0.135, 0.42), (0.105, 0.52), (0.055, 0.76), (0.0, 0.92)], 4, mat::STEEL);
    for k in 0..8 {
        let v = Vec2::from_angle(k as f32 / 8.0 * TAU);
        s.within(tip * along(vec3(v.x, 0.0, v.y) * 0.232 + Vec3::Y * 0.015, vec3(v.x, 0.0, v.y)), |s| dome(s, 0.026, mat::STEEL));
    }
    joined(m, s)
}
/// Una ruota dentro l'altra: cerchione ferrato, razze tornite, occhi veri tutt'attorno. L'asse è x.
fn wheel() -> Mesh {
    let mut s = Smith::on(Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
    let up = Transform::default();
    let hoops = |s: &mut Smith, r: (f32, f32), y: (f32, f32), n: usize, m: u8| ring(s, up, r, y, n, m);
    // il cerchio di ferro, il legno dentro, e due guance
    hoops(&mut s, (1.085, 1.155), (-0.125, 0.125), 56, mat::STEEL);
    hoops(&mut s, (0.930, 1.090), (-0.075, 0.075), 48, mat::PAINT);
    for y in [-0.088f32, 0.088] {
        hoops(&mut s, (0.900, 0.945), (y - 0.020, y + 0.020), 48, mat::STEEL);
        hoops(&mut s, (1.062, 1.100), (y - 0.022, y + 0.022), 48, mat::STEEL);
    }
    for k in 0..28 {
        // i ferri che mordono la terra
        let t = Transform::from_rotation(Quat::from_rotation_y(k as f32 / 28.0 * TAU)) * Transform::from_xyz(1.165, 0.0, 0.0);
        s.within(t, |s| s.bx(Vec3::ZERO, vec3(0.022, 0.110, 0.030), 0.008, mat::CAST));
    }
    for k in 0..8 {
        let a = Quat::from_rotation_y((k as f32 + 0.5) / 8.0 * TAU);
        for y in [-1.0f32, 1.0] {
            let t = Transform::from_rotation(a) * Transform::from_xyz(1.003, y * 0.080, 0.0);
            let out = Transform::from_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::Y * y, Vec3::Z.cross(Vec3::Y * y))));
            s.within(t * out, |s| peep(s, 0.074));
        }
        // la razza, tornita come una colonna
        let t = Transform::from_rotation(Quat::from_rotation_y(k as f32 / 8.0 * TAU)) * Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2));
        lathe(&mut s, t, &[(0.056, 0.14), (0.056, 0.26), (0.040, 0.29), (0.050, 0.32), (0.034, 0.36), (0.050, 0.56), (0.034, 0.77), (0.048, 0.80), (0.040, 0.83), (0.060, 0.87), (0.060, 0.935)], 10, mat::STEEL);
        ring(&mut s, t, (0.03, 0.060), (0.535, 0.585), 12, mat::BRASS);
        for y in [-0.050f32, 0.050] {
            let b = Transform::from_rotation(Quat::from_rotation_y(k as f32 / 8.0 * TAU));
            s.within(b, |s| nut(s, vec3(1.003, y * 1.6, 0.0), Vec3::Y * y, 0.024, 0.016, mat::BRASS));
        }
    }
    // la ruota di traverso
    let across = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
    ring(&mut s, across, (0.600, 0.640), (-0.055, 0.055), 40, mat::BRASS);
    for y in [-0.055f32, 0.055] {
        ring(&mut s, across, (0.592, 0.652), (y - 0.012, y + 0.012), 40, mat::STEEL);
    }
    for k in 0..12 {
        let v = Vec2::from_angle((k as f32 + 0.5) / 12.0 * TAU);
        s.within(across * along(vec3(v.x, 0.0, v.y) * 0.636, vec3(v.x, 0.0, v.y)), |s| dome(s, 0.024, mat::STEEL));
    }
    // il mozzo, col fuoco che si vede dalle feritoie
    lathe(&mut s, up, &[(0.105, -0.240), (0.150, -0.215), (0.165, -0.120), (0.215, -0.095), (0.215, 0.095), (0.165, 0.120), (0.150, 0.170)], 24, mat::BRASS);
    lathe(&mut s, up, &[(0.138, 0.165), (0.138, 0.205)], 20, mat::FIRE);
    lathe(&mut s, up, &[(0.152, 0.200), (0.155, 0.225), (0.120, 0.255), (0.070, 0.275), (0.050, 0.330), (0.0, 0.350)], 20, mat::STEEL);
    for k in 0..8 {
        let v = Vec2::from_angle((k as f32 + 0.5) / 8.0 * TAU) * 0.190;
        for y in [-1.0f32, 1.0] {
            nut(&mut s, vec3(v.x, y * 0.095, v.y), Vec3::Y * y, 0.018, 0.012, mat::STEEL);
        }
        let w = Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.146;
        s.rod(vec3(w.x, 0.155, w.y), vec3(w.x, 0.215, w.y), 0.016, 6, mat::STEEL);
    }
    s.done()
}

// ---------------------------------------------------------------------- il soldato di Lazzaro

/// Le misure qui sotto sono per un soldato alto 1; carne e graffi sono grandi come quelli dei nemici da cui viene.
const Q: f32 = lazarus::MODEL;
const fn mu(a: Vec3, b: Vec3, n: Vec3, r: f32, flat: f32, many: f32) -> Muscle {
    muscle(vec3(a.x * Q, a.y * Q, a.z * Q), vec3(b.x * Q, b.y * Q, b.z * Q), n, r * Q, flat, many)
}
fn flesh(o: Shape, p: Vec3, list: &[Muscle]) -> Shape {
    // lontano da tutti basta la distanza dalla scatola che li contiene
    let (lo, hi) = list.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), m| {
        let r = Vec3::splat(m.r * 1.4);
        (lo.min(m.a.min(m.b) - r), hi.max(m.a.max(m.b) + r))
    });
    let far = (p * Q - (p * Q).clamp(lo, hi)).length() / Q;
    if far > 0.015 {
        return add(o, mat::MUSCLE, far);
    }
    let (m, d) = bundle(p * Q, list);
    // carne già bruciata, e nei solchi la luce che la tiene insieme: dai nemici da cui viene si distingue subito
    let m = match m {
        mat::FLESH => mat::FIRE,
        mat::MUSCLE | mat::MUSCLE_Z => mat::SCORCH,
        m => m,
    };
    let d = d / Q;
    if d < o.1 { (if d < 0.0 { m } else { o.0 }, d) } else { o }
}
fn scar(p: Vec3) -> f32 {
    worn(p * Q) / Q
}
/// Una piastra d'osso cresciuta sopra la carne: spessa, scheggiata sull'orlo, con le crepe.
fn slab(o: Shape, p: Vec3, t: f32, lift: f32, thick: f32, edge: f32) -> Shape {
    let d = shell(t, lift - thick, lift).max(edge - 0.012);
    if d > 0.020 {
        return add(o, mat::PLATE, d);
    }
    // cresce a strati, come un guscio, e l'orlo si scheggia
    let chip = 0.013 * rough(p * Q * 7.0, 81) + 0.014 * (rough(p * Q * 15.0, 82) - 0.12).max(0.0);
    let crack = groove(rough(p * Q * vec3(4.0, 2.2, 4.0), 83), 0.022, 0.005);
    let rings = 0.0050 * (rough(p * Q * vec3(1.6, 13.0, 1.6), 85) * 2.0).abs();
    let d = shell(t, lift - thick, lift) + scar(p) + crack + rings - 0.0015;
    // dove esce dalla carne resta macchiata
    let m = if edge > -0.009 + 0.016 * rough(p * Q * 5.0, 86) { mat::SINEW } else { mat::PLATE };
    add(o, m, cut(d, edge + chip, 0.0025))
}
fn thorn(o: Shape, p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32) -> Shape {
    let far = cap(p, a, c, r + 0.004, r) - b.distance((a + c) * 0.5);
    if far > 0.012 {
        return add(o, mat::BONE, far);
    }
    add(o, mat::BONE, horn(p * Q, a * Q, b * Q, c * Q, r * Q) / Q + 0.002 + scar(p))
}

const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;
/// Lo stinco: tibia, polpaccio, uno schinchiere in due lame con la cresta, e il piede ad artiglio.
fn shin(p: Vec3) -> Shape {
    const FLESH: [Muscle; 5] = [
        mu(vec3(0.020, 0.010, 0.020), vec3(0.006, -0.185, 0.016), Z, 0.030, 1.15, 5.0),
        mu(vec3(-0.020, 0.010, 0.020), vec3(-0.006, -0.180, 0.016), Z, 0.029, 1.15, 5.0),
        mu(vec3(0.028, 0.000, -0.006), vec3(0.014, -0.195, -0.004), X, 0.022, 1.2, 4.0),
        mu(vec3(-0.028, 0.000, -0.006), vec3(-0.014, -0.195, -0.004), X, 0.022, 1.2, 4.0),
        mu(vec3(0.000, 0.020, 0.030), vec3(0.000, -0.215, 0.030), Z, 0.018, 1.3, 3.0),
    ];
    let mut o = add(NONE, mat::BONE, cap(p, vec3(0.0, 0.015, -0.006), vec3(0.0, -0.205, -0.004), 0.022, 0.018) + scar(p));
    o = flesh(o, p, &FLESH);
    let t = cap(p, vec3(0.0, 0.0, -0.004), vec3(0.0, -0.190, -0.004), 0.044, 0.030) - 0.010 * keel(p.x, 0.022);
    let face = p.z + 0.006 + 0.25 * p.x.abs();
    o = slab(o, p, t, 0.004, 0.010, cut(face, (p.y + 0.150).abs() - 0.056, 0.004));
    o = slab(o, p, t, 0.011, 0.011, cut(face, (p.y + 0.052).abs() - 0.066 + 0.5 * p.x.abs(), 0.004));
    // il ginocchio: rotula e uno sperone
    let cop = ell(p, vec3(0.0, 0.012, -0.040), vec3(0.036, 0.034, 0.022));
    o = add(o, mat::PLATE, cop + scar(p));
    o = thorn(o, p, vec3(0.0, 0.014, -0.045), vec3(0.0, 0.034, -0.066), vec3(0.0, 0.074, -0.066), 0.017);
    // tallone e tre artigli, con le nocche
    o = add(o, mat::BONE, blend(cap(p, vec3(0.0, -0.200, 0.0), vec3(0.0, -0.222, 0.044), 0.024, 0.017), ell(p, vec3(0.0, -0.212, -0.018), vec3(0.034, 0.022, 0.036)), 0.02) + scar(p));
    for x in [-1.0f32, 0.0, 1.0] {
        let (a, b, c) = (vec3(x * 0.020, -0.212, -0.034), vec3(x * 0.034, -0.206, -0.072), vec3(x * 0.044, -0.238, -0.126));
        o = add(o, mat::BONE, cap(p, a, b, 0.014, 0.013) + scar(p));
        o = add(o, mat::BONE, ell(p, b, vec3(0.017, 0.016, 0.017)) + scar(p));
        o = thorn(o, p, b, b.lerp(c, 0.5) + Vec3::Y * 0.012, c, 0.0135);
    }
    o = thorn(o, p, vec3(0.0, -0.222, 0.040), vec3(0.0, -0.222, 0.062), vec3(0.0, -0.238, 0.078), 0.012);
    o
}
fn thigh(p: Vec3) -> Shape {
    const FLESH: [Muscle; 7] = [
        mu(vec3(0.004, 0.030, -0.030), vec3(0.002, -0.215, -0.024), Vec3::NEG_Z, 0.036, 1.1, 6.0),
        mu(vec3(0.044, 0.015, -0.010), vec3(0.020, -0.205, -0.018), X, 0.036, 1.1, 6.0),
        mu(vec3(-0.040, 0.005, -0.012), vec3(-0.018, -0.210, -0.020), X, 0.034, 1.1, 6.0),
        mu(vec3(0.026, 0.020, 0.030), vec3(0.018, -0.215, 0.022), Z, 0.034, 1.1, 5.0),
        mu(vec3(-0.026, 0.020, 0.030), vec3(-0.018, -0.215, 0.022), Z, 0.034, 1.1, 5.0),
        mu(vec3(0.060, 0.030, 0.012), vec3(0.036, -0.170, 0.006), X, 0.020, 1.4, 3.0),
        mu(vec3(-0.036, 0.030, 0.010), vec3(-0.030, -0.130, 0.004), X, 0.032, 1.2, 4.0),
    ];
    let mut o = add(NONE, mat::BONE, cap(p, Vec3::ZERO, vec3(0.0, -0.225, 0.0), 0.024, 0.026) + scar(p));
    o = flesh(o, p, &FLESH);
    // tre lame d'osso sul davanti, ognuna sopra quella sotto
    let t = cap(p, vec3(0.0, 0.0, -0.004), vec3(0.0, -0.205, -0.008), 0.062, 0.043) - 0.008 * keel(p.x, 0.03);
    let face = p.z + 0.012 + 0.22 * p.x.abs();
    for k in 0..3 {
        let y = -0.150 + 0.052 * k as f32;
        o = slab(o, p, t, 0.004 + 0.006 * k as f32 + 0.05 * (y - p.y), 0.010, cut(face + 0.004 * k as f32, (p.y - y).abs() - 0.034 + 0.35 * p.x.abs(), 0.004));
    }
    o
}
/// Il busto: la carne che si vede, la cassa di costole cresciuta fuori a fare da corazza, e la luce in mezzo.
fn trunk(p: Vec3) -> Shape {
    const FLESH: [Muscle; 15] = [
        // pettorali, a due fasci
        mu(vec3(0.012, 0.225, -0.075), vec3(0.150, 0.300, -0.030), Vec3::NEG_Z, 0.050, 1.4, 7.0),
        mu(vec3(0.012, 0.180, -0.075), vec3(0.150, 0.275, -0.040), Vec3::NEG_Z, 0.044, 1.4, 6.0),
        // addome a quadri
        mu(vec3(0.026, 0.150, -0.070), vec3(0.024, 0.095, -0.068), Vec3::NEG_Z, 0.036, 1.3, 3.0),
        mu(vec3(0.024, 0.100, -0.066), vec3(0.022, 0.045, -0.064), Vec3::NEG_Z, 0.034, 1.3, 3.0),
        mu(vec3(0.022, 0.050, -0.062), vec3(0.018, -0.020, -0.056), Vec3::NEG_Z, 0.034, 1.3, 3.0),
        // obliqui e dentati
        mu(vec3(0.112, 0.160, -0.030), vec3(0.050, 0.010, -0.045), X, 0.038, 1.3, 6.0),
        mu(vec3(0.105, 0.150, 0.020), vec3(0.085, 0.000, 0.010), X, 0.040, 1.3, 6.0),
        mu(vec3(0.130, 0.215, -0.020), vec3(0.095, 0.120, -0.050), X, 0.028, 1.4, 4.0),
        // gran dorsale, trapezio, lombari
        mu(vec3(0.150, 0.285, 0.025), vec3(0.030, 0.050, 0.060), Z, 0.056, 1.6, 7.0),
        mu(vec3(0.020, 0.345, 0.015), vec3(0.155, 0.305, 0.010), Vec3::Y, 0.040, 1.3, 5.0),
        mu(vec3(0.012, 0.300, 0.070), vec3(0.120, 0.285, 0.050), Z, 0.044, 1.6, 6.0),
        mu(vec3(0.026, 0.230, 0.066), vec3(0.028, -0.010, 0.052), Z, 0.032, 1.3, 4.0),
        // anche
        mu(vec3(0.030, 0.035, 0.045), vec3(0.105, -0.045, 0.018), Z, 0.046, 1.2, 6.0),
        mu(vec3(0.095, 0.045, -0.010), vec3(0.090, -0.050, -0.012), X, 0.040, 1.2, 5.0),
        mu(vec3(0.020, -0.010, -0.040), vec3(0.090, -0.045, -0.020), Vec3::NEG_Z, 0.036, 1.3, 4.0),
    ];
    let q = vec3(p.x.abs(), p.y, p.z);
    let old = scar(p);
    let mut o = add(NONE, mat::MAW, ell(p, vec3(0.0, 0.205, 0.0), vec3(0.128, 0.135, 0.072)));
    o = add(o, mat::MAW, cap(p, vec3(0.0, -0.01, 0.0), vec3(0.0, 0.14, 0.0), 0.070, 0.060));
    o = flesh(o, q, &FLESH);
    // il collo
    o = add(o, mat::SINEW, cap(q, vec3(0.020, 0.290, 0.004), vec3(0.012, 0.365, -0.010), 0.024, 0.020));
    // la luce dietro lo sterno: si vede tra le costole
    let heart = ell(p, vec3(0.0, 0.212, -0.086), vec3(0.046, 0.080, 0.040));
    o = add(o, mat::FIRE, if heart.abs() < 0.02 { heart + 0.004 * rough(p * Q * 9.0, 84) } else { heart });
    // costole vere: girano attorno, scendono sul davanti e si allargano verso lo sterno
    let e = vec2(p.x / 0.178, p.z / 0.122);
    let round = (e.length() - 1.0) * 0.122;
    for k in 0..6 {
        let y0 = 0.108 + 0.037 * k as f32;
        let front = (-p.z / 0.12).clamp(-1.0, 1.0);
        let y = p.y - y0 + 0.042 * front - 0.014 * (p.x.abs() / 0.17) - 0.006 * (k as f32 * 2.7).sin();
        let egg = 0.022 * ((p.y - 0.20) / 0.10).powi(2);
        let w = 0.0088 + 0.0050 * front.max(0.0) * (q.x / 0.12).min(1.0);
        let d = vec2((round + egg) * 1.35, y).length() - w;
        // davanti si fermano prima dello sterno: lì passa la luce
        let open = if p.z < 0.0 { 0.034 - q.x } else { -1.0 };
        o = add(o, mat::BONE, cut(d, open, 0.004) + old);
    }
    // la croce d'ottone, sopra lo sterno
    let bar = bx(p, vec3(0.0, 0.210, -0.132), vec3(0.0105, 0.108, 0.009), 0.003).min(bx(p, vec3(0.0, 0.252, -0.132), vec3(0.058, 0.0105, 0.009), 0.003));
    let bead = [vec3(0.0, 0.318, -0.132), vec3(0.0, 0.102, -0.132), vec3(0.058, 0.252, -0.132)].iter().map(|c| ell(q, *c, Vec3::splat(0.0165))).fold(9.0, f32::min);
    o = add(o, mat::BRASS, bar.min(bead));
    // clavicole, e due lame d'osso a coprire i pettorali alti
    o = add(o, mat::BONE, cap(q, vec3(0.016, 0.322, -0.070), vec3(0.155, 0.328, -0.020), 0.013, 0.015) + old);
    // la spina, una vertebra dopo l'altra
    for k in 0..8 {
        let y = 0.005 + 0.043 * k as f32;
        let z = 0.066 + 0.034 * (k as f32 / 7.0 * PI).sin();
        let c = vec3(0.0, y, z);
        if p.distance(c) > 0.12 {
            continue;
        }
        let bead = blend(ell(p, c, vec3(0.017, 0.017, 0.016)), cap(q, c, c + vec3(0.034, -0.004, 0.004), 0.008, 0.005), 0.008);
        o = add(o, mat::BONE, bead + old);
        let l = if k % 2 == 1 { 0.066 } else { 0.036 };
        o = thorn(o, p, c, c + vec3(0.0, 0.006, l * 0.6), c + vec3(0.0, -0.014, l), 0.0125);
    }
    // il cinturone: cuoio, fibbia, e le falde d'osso appese
    let belt = (vec2(p.x / 0.118, p.z / 0.088).length() - 1.0) * 0.088;
    o = add(o, mat::LEATHER, cut(shell(belt, -0.02, 0.006), (p.y - 0.040).abs() - 0.021, 0.003));
    o = add(o, mat::BRASS, cut(shell(belt, 0.0, 0.011), ((q.x.max((p.y - 0.040).abs() * 1.05)) - 0.024).abs() - 0.006, 0.002).max(p.z));
    if p.y > 0.055 {
        return o;
    }
    for (a, long, w) in [(0.0f32, 0.165f32, 0.036f32), (0.62, 0.130, 0.034), (1.25, 0.110, 0.034), (1.85, 0.115, 0.034), (2.5, 0.135, 0.034), (PI, 0.150, 0.036)] {
        for s in [-1.0f32, 1.0] {
            let turn = Quat::from_rotation_y(a * s);
            let out = vec3(-(a * s).sin() * 0.120, 0.020, -(a * s).cos() * 0.090);
            let e = turn.inverse() * (p - out);
            // un po' aperta in fuori, e concava
            let z = e.z - 0.16 * e.y - 1.6 * e.x * e.x + 0.004;
            let wide = w * ((1.0 + e.y / long).max(0.0) * 1.7).min(1.0).powf(0.8);
            let edge = cut((e.x.abs() - wide) * 0.8, (e.y + long * 0.5).abs() - long * 0.5, 0.003);
            o = slab(o, p, z.abs() - 0.0085 + 0.004 * keel(e.x, 0.012) * -1.0, 0.0, 0.05, edge);
        }
    }
    o
}
/// Il braccio sotto lo spallaccio: tre lame d'osso che scendono, orlate di schegge, e due corna.
fn upper(p: Vec3) -> Shape {
    const FLESH: [Muscle; 6] = [
        mu(vec3(0.030, 0.030, 0.0), vec3(0.010, -0.075, 0.0), X, 0.040, 1.1, 6.0),
        mu(vec3(0.004, 0.030, -0.030), vec3(0.006, -0.075, -0.012), Vec3::NEG_Z, 0.036, 1.1, 5.0),
        mu(vec3(0.004, 0.030, 0.030), vec3(0.006, -0.075, 0.012), Z, 0.036, 1.1, 5.0),
        mu(vec3(0.0, 0.005, -0.020), vec3(0.0, -0.160, -0.014), Vec3::NEG_Z, 0.031, 1.05, 5.0),
        mu(vec3(0.012, 0.005, 0.022), vec3(0.002, -0.155, 0.014), Z, 0.029, 1.05, 5.0),
        mu(vec3(-0.012, 0.005, 0.020), vec3(-0.002, -0.155, 0.014), Z, 0.029, 1.05, 5.0),
    ];
    let mut o = add(NONE, mat::BONE, cap(p, Vec3::ZERO, vec3(0.0, -0.155, 0.0), 0.018, 0.022) + scar(p));
    o = flesh(o, p, &FLESH);
    let egg = |g: f32| ell(p, vec3(0.0, -0.006, 0.0), vec3(0.076 + g, 0.084 + g * 0.6, 0.082 + g)) - 0.008 * keel(p.z, 0.030);
    for k in 0..3 {
        let y = -0.044 + 0.034 * k as f32;
        let t = egg(0.012 - 0.006 * k as f32);
        let high = if k == 2 { -9.0 } else { p.y - y - 0.044 };
        o = slab(o, p, t, 0.0, 0.010, cut(y - 0.030 * keel(p.z, 0.05) - p.y, high, 0.003));
    }
    for z in [-1.0f32, 1.0] {
        o = thorn(o, p, vec3(0.004, 0.056, z * 0.036), vec3(0.004, 0.092, z * 0.050), vec3(-0.002, 0.120, z * 0.092), 0.019);
    }
    o = thorn(o, p, vec3(0.010, 0.066, 0.0), vec3(0.014, 0.092, 0.0), vec3(0.012, 0.122, 0.006), 0.017);
    o
}
fn fist(p: Vec3) -> Shape {
    const FLESH: [Muscle; 5] = [
        mu(vec3(0.022, 0.006, 0.0), vec3(0.008, -0.140, 0.0), X, 0.024, 1.1, 4.0),
        mu(vec3(-0.020, 0.006, 0.004), vec3(-0.008, -0.140, 0.0), X, 0.024, 1.1, 4.0),
        mu(vec3(0.004, 0.006, -0.022), vec3(0.002, -0.140, -0.010), Vec3::NEG_Z, 0.023, 1.1, 4.0),
        mu(vec3(0.004, 0.006, 0.022), vec3(0.002, -0.140, 0.010), Z, 0.023, 1.1, 4.0),
        mu(vec3(0.014, 0.000, 0.016), vec3(0.006, -0.130, 0.008), Z, 0.019, 1.2, 3.0),
    ];
    let mut o = flesh(NONE, p, &FLESH);
    let t = cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, -0.130, 0.0), 0.042, 0.031) - 0.006 * keel(p.z, 0.02) * (p.x > 0.0) as i32 as f32;
    let face = p.z - 0.010;
    o = slab(o, p, t, 0.004, 0.010, cut(face, (p.y + 0.102).abs() - 0.030, 0.003));
    o = slab(o, p, t, 0.011, 0.010, cut(face, (p.y + 0.040).abs() - 0.046, 0.003));
    o = thorn(o, p, vec3(0.0, 0.002, 0.024), vec3(0.0, 0.020, 0.046), vec3(0.0, 0.052, 0.060), 0.014);
    // il pugno: dita d'osso chiuse sull'impugnatura, una falange dopo l'altra
    let y = -lazarus::ARM;
    o = add(o, mat::SINEW, bx(p, vec3(0.004, y - 0.004, 0.0), vec3(0.026, 0.026, 0.034), 0.014));
    for k in 0..4 {
        let z = -0.027 + 0.018 * k as f32;
        let path = [vec3(0.026, y + 0.004, z), vec3(0.030, y - 0.028, z), vec3(0.004, y - 0.046, z), vec3(-0.022, y - 0.036, z), vec3(-0.018, y - 0.014, z)];
        for w in path.windows(2) {
            o = add(o, mat::BONE, cap(p, w[0], w[1], 0.0088, 0.0074) + scar(p) * 0.6);
        }
        for c in &path[..4] {
            o = add(o, mat::BONE, ell(p, *c, Vec3::splat(0.0108)) + scar(p) * 0.6);
        }
    }
    o = add(o, mat::BONE, cap(p, vec3(-0.004, y + 0.010, -0.030), vec3(-0.026, y - 0.020, -0.034), 0.0105, 0.0085).min(cap(p, vec3(-0.026, y - 0.020, -0.034), vec3(-0.030, y - 0.034, -0.012), 0.0088, 0.0070)));
    o
}
/// L'elmo: un teschio diventato celata, con la feritoia a croce accesa. L'aureola è tornita a parte.
fn helm(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o = add(NONE, mat::SINEW, cap(p, vec3(0.0, -0.01, 0.0), vec3(0.0, 0.05, 0.0), 0.034, 0.038));
    let c = q - vec3(0.0, 0.085, -0.008);
    let egg = blend(ell(c, vec3(0.0, 0.012, 0.010), vec3(0.066, 0.078, 0.076)), ell(c, vec3(0.0, -0.030, -0.020), vec3(0.050, 0.056, 0.056)), 0.02);
    let crest = 0.012 * keel(c.x, 0.016) * ((c.y + 0.02) / 0.05).clamp(0.0, 1.0);
    // la fronte sporge sopra gli occhi, le guance sono scavate
    let brow = 0.010 * (1.0 - ((c.y - 0.026) / 0.016).powi(2)).max(0.0) * (-c.z / 0.06).clamp(0.0, 1.0);
    let cheek = 0.010 * (1.0 - vec2((c.y + 0.040) / 0.030, (c.z + 0.030) / 0.030).length()).max(0.0) * (c.x / 0.04).clamp(0.0, 1.0);
    let bone = egg - crest - brow + cheek;
    let slit = (c.x - 0.050).max((c.y - 0.006 + 0.10 * c.x).abs() - 0.0085).min((c.x - 0.0065).max((c.y + 0.024).abs() - 0.050)).max(c.z + 0.03);
    o = add(o, mat::FIRE, egg + 0.012);
    // calotta e visiera sono due pezzi, col giunto
    let joint = groove(c.y - 0.044 - 0.25 * (c.z + 0.05), 0.005, 0.006);
    o = add(o, mat::PLATE, cut(shell(bone, -0.011, 0.0), -slit, 0.002) + scar(p) + joint);
    // il mento a becco, con le fessure per respirare
    let jaw = cap(c, vec3(0.0, -0.034, -0.040), vec3(0.0, -0.090, -0.064), 0.040, 0.012);
    let gill = groove((c.y * 80.0 + c.x * 30.0).rem_euclid(1.0) - 0.5, 0.22, 0.005) * (c.x > 0.014) as i32 as f32 * (c.y < -0.030) as i32 as f32;
    o = add(o, mat::PLATE, cut(jaw.max(c.y + 0.020) + gill, -slit, 0.002) + scar(p));
    // corna corte che girano indietro
    thorn(o, q, vec3(0.056, 0.120, -0.010), vec3(0.092, 0.146, 0.004), vec3(0.094, 0.186, 0.040), 0.014)
}
/// Lo spadone: una lama d'osso cresciuta storta e affilata, con un filo di luce dentro e i denti rimasti nel dorso.
fn sword(p: Vec3) -> Shape {
    let y = p.y - 0.07;
    let t = (y / 0.72).clamp(0.0, 1.0);
    let tip = ((0.72 - y) / 0.17).clamp(0.0, 1.0).sqrt();
    let nick = 0.010 * (rough(vec3(p.y * Q * 9.0, 2.0, p.x.signum()), 91) - 0.10).max(0.0) * 2.0;
    let wide = ((0.050 - 0.010 * (t * PI).sin()) * tip - nick).max(0.001);
    let u = (p.x.abs() / wide).min(1.0);
    // mezzeria spessa, due sgusci, filo sottile
    let thick = 0.019 * (1.0 - u.powf(1.4) * 0.90) - 0.006 * (1.0 - ((u - 0.42) / 0.20).powi(2)).max(0.0) * (1.0 - t);
    let blade = ((p.x.abs() - wide) * 0.8).max((p.z.abs() - thick) * 0.9).max((y - 0.36).abs() - 0.36);
    let mut o = add(NONE, mat::PLATE, blade + scar(p) * 0.8);
    let glow = (p.x.abs() - 0.0060 * (1.0 - t * 0.5)).max(p.z.abs() - 0.0215).max((y - 0.29).abs() - 0.25);
    o = add(o, mat::FIRE, glow.max(rough(vec3(p.y * Q * 5.0, 7.0, 1.0), 92) * 0.02 - 0.004));
    for k in 0..7 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let y = 0.120 + 0.078 * k as f32;
        let x = s * 0.040;
        o = thorn(o, p, vec3(x, y, 0.0), vec3(x + s * 0.016, y + 0.004, 0.0), vec3(x + s * 0.026, y + 0.026, 0.0), 0.0095);
    }
    o
}
fn bone(k: usize) -> Option<Mesh> {
    let mut s = Smith::on(Transform::from_scale(Vec3::splat(Q)));
    let slack = 0.0011;
    match k {
        0 | 1 => bake(Q, (vec3(-0.09, -0.26, -0.15), vec3(0.09, 0.09, 0.09), 0.0072), slack, &shin),
        2 | 3 => bake(Q, (vec3(-0.10, -0.27, -0.11), vec3(0.10, 0.08, 0.09), 0.0078), slack, &thigh),
        4 => {
            let m = bake(Q, (vec3(-0.23, -0.19, -0.18), vec3(0.23, 0.40, 0.19), 0.0088), slack, &trunk)?;
            let f = |p: Vec3| trunk(p).1;
            for k in 0..14 {
                let a = (k as f32 + 0.5) / 14.0 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                stud(&mut s, &f, d * 0.24 + Vec3::Y * 0.040, -d, 0.2, 0.0062, mat::BRASS);
            }
            joined(m, s)
        }
        5 | 6 => bake(Q, (vec3(-0.13, -0.19, -0.13), vec3(0.13, 0.14, 0.13), 0.0072), slack, &upper),
        7 | 8 => bake(Q, (vec3(-0.07, -0.22, -0.08), vec3(0.07, 0.07, 0.08), 0.0062), slack, &fist),
        9 => {
            let m = bake(Q, (vec3(-0.13, -0.05, -0.12), vec3(0.13, 0.21, 0.10), 0.0062), slack, &helm)?;
            // l'aureola: un tondino acceso dentro una gola d'ottone, coi raggi martellati
            let t = Transform::from_xyz(0.0, 0.135, 0.075).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
            let hoop: Vec<Vec3> = (0..=40).map(|k| Vec2::from_angle((k % 40) as f32 / 40.0 * TAU) * 0.108).map(|v| t * vec3(v.x, 0.0, v.y)).collect();
            s.wire(&hoop, 0.0072, 8, mat::HALO);
            ring(&mut s, t, (0.114, 0.124), (-0.009, 0.009), 40, mat::BRASS);
            ring(&mut s, t, (0.093, 0.101), (-0.008, 0.008), 40, mat::BRASS);
            for k in 0..12 {
                let a = Quat::from_rotation_y(k as f32 / 12.0 * TAU);
                let l = if k % 3 == 0 { 0.062 } else { 0.040 };
                s.within(t * Transform::from_rotation(a) * Transform::from_xyz(0.120, 0.0, 0.0).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)), |s| {
                    lathe(s, default(), &[(0.0085, 0.0), (0.0105, l * 0.30), (0.0, l)], 4, mat::BRASS);
                });
            }
            for x in [-1.0f32, 1.0] {
                s.rod(vec3(x * 0.030, 0.10, 0.050), vec3(x * 0.066, 0.135 - 0.066, 0.075), 0.0050, 6, mat::BRASS);
            }
            joined(m, s)
        }
        _ => {
            let m = bake(Q, (vec3(-0.09, 0.05, -0.04), vec3(0.09, 0.82, 0.04), 0.0066), slack, &sword)?;
            // elsa e pomo d'ottone, impugnatura di cuoio fasciata
            let up = Transform::default();
            lathe(&mut s, up, &[(0.0115, -0.080), (0.0115, 0.058)], 10, mat::HIDE);
            let wrap: Vec<Vec3> = (0..=72).map(|k| k as f32 / 72.0).map(|u| (Vec2::from_angle(u * TAU * 8.0) * 0.0118).extend(u)).map(|v| vec3(v.x, -0.076 + 0.130 * v.z, v.y)).collect();
            s.wire(&wrap, 0.0028, 4, mat::LEATHER);
            lathe(&mut s, up, &[(0.0, -0.112), (0.012, -0.109), (0.021, -0.098), (0.021, -0.088), (0.013, -0.078)], 12, mat::BRASS);
            lathe(&mut s, up, &[(0.012, 0.046), (0.022, 0.052), (0.026, 0.064), (0.022, 0.078), (0.012, 0.084)], 12, mat::BRASS);
            for x in [-1.0f32, 1.0] {
                let path = bend(vec3(0.0, 0.062, 0.0), vec3(x * 0.060, 0.056, 0.0), vec3(x * 0.100, 0.088, 0.0), 6);
                s.wire(&path, 0.0098, 8, mat::BRASS);
                s.within(Transform::from_translation(path[6]), |s| {
                    s.turn(Vec3::ZERO, &[vec2(0.0, -0.015), vec2(0.011, -0.010), vec2(0.015, 0.0), vec2(0.011, 0.010), vec2(0.0, 0.015)], (0.0, TAU), 10, true, 0.0, mat::BRASS);
                });
            }
            joined(m, s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ogni pezzo si disegna, sta nel suo ingombro e non pesa troppo per ciò che è.
    #[test]
    fn reliquie_intere_e_leggere() {
        let all = list();
        let mut seen = vec![];
        let sums: Vec<(Relic, usize)> = std::thread::scope(|s| {
            let jobs: Vec<_> = all
                .into_iter()
                .map(|(g, r)| {
                    s.spawn(move || {
                        let from = std::time::Instant::now();
                        // destro e sinistro escono dallo stesso stampo
                        assert!(of(g).is_some());
                        let m = made(r).unwrap_or_else(|| panic!("{r:?} vuoto"));
                        let bevy::mesh::VertexAttributeValues::Float32x3(p) = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() else { panic!() };
                        let (lo, hi) = p.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))));
                        assert!(p.iter().all(|p| Vec3::from(*p).is_finite()), "{r:?}: punti non validi");
                        println!("{r:?}: {} triangoli, da {lo:.2} a {hi:.2}, {:.1} s", super::super::real::weight(&m), from.elapsed().as_secs_f32());
                        (r, super::super::real::weight(&m))
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (name, most, pick) in [
            ("Mano", 420_000, (|r| matches!(r, Relic::Hand(_))) as fn(Relic) -> bool),
            ("soldato", 420_000, |r| matches!(r, Relic::Soldier(_))),
            ("Carro", 260_000, |r| matches!(r, Relic::Car | Relic::Wheel)),
            ("Organo", 60_000, |r| matches!(r, Relic::Case | Relic::Rocket)),
            ("Stella", 120_000, |r| r == Relic::Star),
        ] {
            let n: usize = sums.iter().filter(|(r, _)| pick(*r)).map(|(_, n)| n).sum();
            println!("{name}: {n} triangoli");
            seen.push(n);
            assert!(n < most, "{name}: {n} triangoli");
        }
    }
}
