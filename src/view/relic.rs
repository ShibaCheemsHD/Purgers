//! Le cose dei miracoli nel grado 2: la Mano, il Carro, l'Organo, la Stella (il golem di Lazzaro sta in `golem.rs`). Stessi pezzi, stesse
//! giunture e stessi ingombri dei modelli in `sim/`, che restano ciò che urta e pesa: qui c'è solo ciò che si vede.
//! Non si rompono mai, quindi la superficie si fa una volta sola, quando si carica la partita.
use super::harness::peep;
use super::mesh::{forged, pressed};
use super::smith::{Smith, cut as eight};
use super::suit::eye;
use super::thin::{Less, thin};
use crate::sim::model::{add, blend, bx, cap, ell, groove, hoop};
use crate::sim::skinned::{Shape, rough};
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
    Case(usize),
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
    let rest = [(star::grid(), Relic::Star), (&organ::racks()[0], Relic::Case(0)), (&organ::racks()[1], Relic::Case(1)), (organ::rocket(), Relic::Rocket), (car, Relic::Car), (wheel, Relic::Wheel)];
    hands.chain(bones).chain(rest).collect()
}
/// La superficie pronta da disegnare e le sue versioni ridotte, per una griglia con cubetti di `size`. Si fa una volta sola.
pub fn ready(r: Relic, size: f32) -> &'static (Option<Mesh>, Less) {
    const ONE: OnceLock<(Option<Mesh>, Less)> = OnceLock::new();
    static ALL: [OnceLock<(Option<Mesh>, Less)>; 29] = [ONE; 29];
    let k = place(r);
    ALL[k].get_or_init(|| {
        // già fatte, nell'eseguibile; scolpirle qui è solo un rimedio
        let m = super::relic_bank::read(k).or_else(|| made(r));
        let less = m.as_ref().map_or(default(), |m| thin(m, size));
        (m.map(pressed), less.map(|m| m.map(pressed)))
    })
}
/// Il numero del pezzo; le due gambe del golem sono lo stesso.
fn place(r: Relic) -> usize {
    match r {
        Relic::Hand(k) => k,
        Relic::Soldier(k @ (1 | 3)) => 11 + k,
        Relic::Soldier(k) => 12 + k,
        Relic::Star => 23,
        Relic::Case(k) => 24 + k,
        Relic::Rocket => 26,
        Relic::Car => 27,
        Relic::Wheel => 28,
    }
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
        Relic::Soldier(k) => super::golem::made(k),
        Relic::Star => meteor(),
        Relic::Case(k) => Some(rack(k)),
        Relic::Rocket => Some(candle()),
        Relic::Car => car(),
        Relic::Wheel => Some(wheel()),
    }
}

// ---------------------------------------------------------------------- arnesi

pub(super) const NONE: Shape = (0, 9.0);

/// Scolpisce `f`, disegnata in unità grandi `k` metri: spigoli vivi, e solo i triangoli che servono.
pub(super) fn bake(k: f32, (lo, hi, v): (Vec3, Vec3, f32), slack: f32, f: &(impl Fn(Vec3) -> Shape + Sync)) -> Option<Mesh> {
    let real = |p: Vec3| {
        let (m, d) = f(p / k);
        (m, d * k)
    };
    let g = Grid::sculpt(lo * k, hi * k, v * k, real);
    Some(super::lighten::lighten(forged(&g, &|p| real(p).1)?, slack * k))
}
pub(super) fn joined(mut m: Mesh, s: Smith) -> Option<Mesh> {
    m.merge(&s.done()).ok()?;
    Some(m)
}
/// Taglio netto, con lo smusso largo `c`.
pub(super) fn cut(a: f32, b: f32, c: f32) -> f32 {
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
pub(super) fn along(c: Vec3, d: Vec3) -> Transform {
    Transform::from_translation(c).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize()))
}
pub(super) fn lathe(s: &mut Smith, t: Transform, p: &[(f32, f32)], n: usize, m: u8) {
    let p: Vec<Vec2> = p.iter().map(|(r, y)| vec2(*r, *y)).collect();
    s.within(t, |s| s.turn(Vec3::ZERO, &p, (0.0, TAU), n, n > 6, 0.0, m));
}
/// Fascia smussata: raggio dentro e fuori, da `a` a `b` lungo l'asse.
pub(super) fn ring(s: &mut Smith, t: Transform, (r, q): (f32, f32), (a, b): (f32, f32), n: usize, m: u8) {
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
pub(super) fn land(f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3, reach: f32) -> Option<(Vec3, Vec3)> {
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
/// I due cuscini in fondo al palmo: sotto il pollice e sotto il mignolo. Centro e mezze misure.
const MOUNDS: [(Vec2, Vec2); 2] = [(vec2(1.62, 1.42), vec2(0.86, 1.02)), (vec2(-1.50, 1.46), vec2(0.86, 0.98))];
/// Fin dove arrivano gli otto conci attorno all'occhiello.
const STAR: f32 = 1.62;
fn cushion(k: usize) -> (Vec2, Vec2) {
    let f = hand::FINGERS[k].0;
    (vec2(f.x * 0.98, f.z + 0.66), vec2(0.56, 0.47))
}
/// Il palmo è una suola: è con quello che schiaccia. Otto conci d'acciaio attorno all'occhiello con la luce che filtra in
/// mezzo, un cuscino chiodato sotto ogni dito, e due toppe cucite in fondo, consumate.
fn sole(mut o: Shape, p: Vec3) -> Shape {
    let t = glove(p);
    if t > 0.40 {
        return o;
    }
    let at = vec2(p.x, p.z);
    let l = at.length();
    let wear = rough(p * vec3(2.2, 2.2, 5.0), 61);
    let a = at.y.atan2(at.x) / TAU * 8.0;
    let side = ((a + 0.5).rem_euclid(1.0) - 0.5) * TAU / 8.0 * l;
    let n = (a + 0.5).floor().rem_euclid(8.0);
    let half = TAU / 16.0 * l - 0.060;
    if l < STAR + 0.2 {
        // otto conci d'acciaio imbullonati ad anello: lo stampo che resta nel terreno. Uno sì e uno no è più largo
        let far = STAR - 0.16 * (n as i32 % 2) as f32;
        o = add(o, mat::FIRE, cut(shell(t, -0.05, 0.030), cut(half - side.abs() + 0.015, cut(l - far + 0.05, 0.98 - l, 0.01), 0.01), 0.01));
        let edge = cut(side.abs() - half, cut(l - far, 0.98 - l, 0.04), 0.05);
        // il bordo di fuori è rialzato e il piano in mezzo è scavato
        let sunk = 0.055 * ease(((-edge - 0.075) / 0.03).clamp(0.0, 1.0));
        let dent = 0.05 * (rough(p * 1.7, 62) - 0.10).max(0.0) + 0.010 * rough(p * vec3(9.0, 3.0, 3.0), 63);
        o = add(o, mat::STEEL, cut(shell(t, -0.04, 0.19 - sunk) + dent, edge, 0.03));
        let bolt = vec2(side, l - 0.5 * (far + 0.98)).length();
        if bolt < 0.3 {
            o = add(o, mat::BRASS, cut(shell(t, -0.04, 0.215 - 0.9 * bolt * bolt), bolt - 0.125, 0.02));
        }
    }
    for k in 0..4 {
        let (c, r) = cushion(k);
        let e = (at - c) / r;
        let edge = ((e.x.powi(4) + e.y.powi(4)).powf(0.25) - 1.0) * r.y;
        if edge > 0.3 {
            continue;
        }
        let puff = 0.13 + 0.05 * (1.0 - e.length_squared()).max(0.0) + 0.018 * wear;
        o = add(o, mat::LEATHER, cut(shell(t, -0.05, puff) + groove(edge + 0.075, 0.030, 0.035), edge, 0.05));
    }
    for (c, r) in MOUNDS {
        let e = (at - c) / r;
        let edge = cut((e.length() - 1.0) * r.x, STAR + 0.10 - l, 0.04);
        if edge > 0.3 {
            continue;
        }
        // pieghe di chi stringe da sempre lo stesso manico
        let fold = groove((at.y * 4.2 + 1.1 * (at.x * 1.7).sin() + 1.2 * wear).sin(), 0.34, 0.085);
        // sul colmo la tinta è andata via a forza di colpi
        let skin = if edge < -0.17 && wear + 0.35 * fold.min(0.05) > 0.02 && fold < 0.02 { mat::HIDE } else { mat::LEATHER };
        o = add(o, skin, cut(shell(t, -0.05, 0.085 + 0.030 * wear) + fold + groove(edge + 0.10, 0.030, 0.030), edge, 0.035));
    }
    o
}
/// Un punto di filo grosso sulla superficie, lungo `run`.
fn stitch(s: &mut Smith, f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3, run: Vec3, (long, r): (f32, f32)) {
    if let Some((p, n)) = land(f, from, way, 2.0) {
        let z = run.reject_from(n).normalize_or(Vec3::X);
        let t = Transform::from_translation(p).with_rotation(Quat::from_mat3(&Mat3::from_cols(n.cross(z), n, z)));
        s.within(t, |s| s.wire(&[vec3(0.0, -r, -long), vec3(0.0, r * 0.7, -long * 0.6), vec3(0.0, r * 0.7, long * 0.6), vec3(0.0, -r, long)], r, 5, mat::TAPE));
    }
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
        return sole(o, p);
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
    // sotto, due cuscinetti di cuoio spesso: è lì che fa presa
    if p.y < -r * 0.2 {
        for (from, to) in [(0.16f32, 0.50f32), (0.57, if last { 0.86 } else { 0.92 })] {
            let (c, h) = (-long * (from + to) * 0.5, long * (to - from) * 0.5);
            let e = vec2(p.x / (r * 0.62), (p.z - c) / h);
            let edge = ((e.x.powi(4) + e.y.powi(4)).powf(0.25) - 1.0) * h.min(r * 0.62);
            let grip = groove((p.z * 14.0).sin(), 0.35, 0.025) * (edge < -0.10) as i32 as f32;
            o = add(o, mat::LEATHER, cut(shell(core, -0.05, 0.085 + 0.02 * rough(p * 5.0, 23)) + grip + groove(edge + 0.06, 0.025, 0.025), edge, 0.035));
        }
    }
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
        // le bullette dei cuscini, le cuciture delle toppe, i ribattini delle lame
        let low = |v: Vec2| vec3(v.x, -2.0, v.y);
        for k in 0..4 {
            let (c, r) = cushion(k);
            for (x, z) in [(0.0, 0.0), (-0.52, -0.46), (0.52, -0.46), (-0.52, 0.46), (0.52, 0.46), (0.0, -0.62), (0.0, 0.62)] {
                stud(&mut s, &f, low(c + r * vec2(x, z)), Vec3::Y, 2.0, 0.085, mat::STEEL);
            }
            for j in 0..18 {
                let v = Vec2::from_angle(j as f32 / 18.0 * TAU);
                let e = v / (v.x.powi(4) + v.y.powi(4)).powf(0.25);
                stitch(&mut s, &f, low(c + r * e * 0.87), Vec3::Y, vec3(-v.y, 0.0, v.x), (0.055, 0.016));
            }
        }
        for (c, r) in MOUNDS {
            for j in 0..30 {
                let v = Vec2::from_angle(j as f32 / 30.0 * TAU);
                let at = c + r * v * 0.90;
                if at.length() > STAR + 0.22 {
                    stitch(&mut s, &f, low(at), Vec3::Y, vec3(-v.y * r.x, 0.0, v.x * r.y), (0.070, 0.018));
                }
            }
        }
        for k in 0..8 {
            let v = Vec2::from_angle(k as f32 / 8.0 * TAU);
            for (l, x) in [(1.22f32, 0.24f32), (1.22, -0.24)] {
                stud(&mut s, &f, low(v * l + v.perp() * x), Vec3::Y, 2.0, 0.060, mat::BRASS);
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
        for j in 0..14 {
            let u = 0.12 + 0.78 * j as f32 / 13.0;
            stitch(&mut s, &g, vec3(x * r * 0.80, -r * 2.2, -long * u), Vec3::Y, Vec3::Z, (0.050, 0.014));
        }
        for u in [0.35f32, 0.60, 0.85] {
            stud(&mut s, &g, vec3(x * r * 2.2, r * 0.30, -long * u), Vec3::NEG_X * x, 2.0, 0.055, mat::STEEL);
        }
    }
    joined(m, s)
}

// ---------------------------------------------------------------------- la Stella

/// Un pezzo di cielo che brucia, il muso verso -y: roccia spaccata e scavata dal calore, fusa davanti, con le colate che
/// corrono indietro e le schegge che le vengono dietro.
fn meteor() -> Option<Mesh> {
    let ball = |k: usize, n: usize| {
        let y = 1.0 - (k as f32 + 0.5) / n as f32 * 2.0;
        let a = k as f32 * 2.399 + 0.4;
        vec3(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt())
    };
    let long = vec3(1.40, 1.85, 1.30);
    // tagli netti, dove si è spezzata; e le ditate che lascia l'aria rovente
    let faces: Vec<(Vec3, f32)> = (0..11).map(|k| (ball(k * 7 % 11, 11), k)).map(|(d, k)| (d, (d * long).length() * (0.84 + 0.05 * (k as f32 * 1.7).sin()))).collect();
    let dents: Vec<(Vec3, f32)> = (0..46).map(|k| (ball(k, 46), 0.30 + 0.20 * ((k * 37 % 17) as f32 / 17.0))).map(|(d, r)| (d * long * (0.96 + r * 0.52), r)).collect();
    let rock = move |p: Vec3| {
        let q = p + 0.22 * vec3(rough(p * 0.9, 31), rough(p * 0.9, 32), rough(p * 0.9, 33));
        let mut d = ell(q, Vec3::ZERO, long) + 0.34 * rough(p * 0.95, 34);
        if d > 0.7 {
            return d - 0.25;
        }
        d = faces.iter().fold(d, |d, (n, h)| -blend(-d, h - q.dot(*n), 0.06));
        d = dents.iter().fold(d, |d, (c, r)| -blend(-d, p.distance(*c) - r, 0.05));
        d + 0.07 * rough(p * 3.4, 35) + 0.035 * rough(p * 8.0, 36)
    };
    let shard = |p: Vec3| {
        (0..9).fold(9.0f32, |d, k| {
            let a = k as f32 * 2.4;
            let r = 0.17 + 0.17 * ((k * 5 % 9) as f32 / 9.0);
            let c = vec3(a.cos() * (0.95 - 0.05 * k as f32), 1.75 + 0.20 * k as f32, a.sin() * (0.90 - 0.05 * k as f32));
            let q = p - c;
            if q.length() > r * 2.6 {
                return d.min(q.length() - r * 1.6);
            }
            let u = vec3((a * 3.0).sin(), (a * 5.0).cos(), (a * 7.0).sin()).normalize_or(Vec3::X);
            let slab = ell(q, Vec3::ZERO, vec3(r, r * 1.5, r)).max(q.dot(u).abs() - r * 0.55).max(q.dot(u.any_orthonormal_vector()) - r * 0.62);
            d.min(slab + 0.10 * r * rough(p * 6.0, 37))
        })
    };
    let shape = move |p: Vec3| {
        let flake = shard(p);
        let mut o = add(NONE, if rough(p * 5.0, 38) > 0.20 { mat::FIRE } else { mat::SCORCH }, flake);
        let d = rock(p);
        if d > 0.30 {
            return add(o, mat::SCORCH, d);
        }
        // tre spaccature che la attraversano, e le crepe piccole, più fitte verso il muso
        let bent = p + 0.55 * vec3(rough(p * 1.2, 41), rough(p * 1.2, 42), rough(p * 1.2, 43));
        let front = ((0.5 - p.y) / 2.0).clamp(0.0, 1.0);
        let deep = [(vec3(0.82, 0.30, 0.48), 0.20), (vec3(-0.35, 0.25, 0.90), -0.34), (vec3(0.25, 0.93, -0.28), 0.30)];
        let split = deep.iter().map(|(n, h)| (bent.dot(n.normalize()) - h).abs() - 0.055 - 0.05 * front).fold(9.0, f32::min);
        let web = (rough(p * 1.9, 44).abs().min(rough(p * 1.9 + 9.0, 45).abs()) - 0.012 - 0.030 * front) * 0.5;
        // il muso è fuso: la roccia si scioglie in colate che l'aria spinge all'indietro
        let a = p.z.atan2(p.x);
        let run = rough(vec3(a.cos() * 3.4, p.y * 0.55, a.sin() * 3.4), 46) + 0.35 * rough(vec3(a.cos() * 9.0, p.y * 0.9, a.sin() * 9.0), 47);
        let melt = p.y + 0.95 - 1.9 * run;
        o = add(o, mat::FIRE, d + 0.10);
        let crust = cut(cut(d, -split, 0.03), -web, 0.015);
        o = add(o, mat::SCORCH, cut(crust, -melt, 0.04));
        // la colata sta sopra la crosta, tonda ai bordi
        let glow = d + 0.020 - 0.045 * (-melt / 0.18).clamp(0.0, 1.0).sqrt();
        add(o, mat::FIRE, glow.max(melt))
    };
    bake(1.0, (vec3(-2.1, -2.4, -2.1), vec3(2.1, 3.9, 2.1), 0.056), 0.009, &shape)
}

// ---------------------------------------------------------------------- l'Organo

/// Una canna vera: il piede a cono, la bocca col labbro verso `face`, il giunto saldato e il bordo svasato.
fn pipe(s: &mut Smith, h: f32, m: u8, face: f32) {
    let up = Transform::default();
    let r = 0.070;
    ring(s, up, (0.0, 0.066), (0.08, 0.120), 14, mat::CAST);
    lathe(s, up, &[(0.030, 0.11), (0.036, 0.13), (r, 0.215), (r, 0.235)], 18, m);
    // dentro è nera, e davanti ha la bocca
    lathe(s, up, &[(r - 0.008, 0.215), (r - 0.008, 0.340)], 14, mat::DARK);
    let mid = FRAC_PI_2 * face;
    let wall = [vec2(r - 0.007, 0.23), vec2(r, 0.23), vec2(r, 0.32), vec2(r - 0.007, 0.32), vec2(r - 0.007, 0.23)];
    s.turn(Vec3::ZERO, &wall, (mid + 0.62, TAU + mid - 0.62), 14, true, 0.0, m);
    for (y, tilt) in [(0.215f32, -0.20f32), (0.340, 0.24)] {
        let t = Transform::from_xyz(0.0, y, r * 0.93 * face).with_rotation(Quat::from_rotation_x(tilt * face));
        s.within(t, |s| s.bx(Vec3::ZERO, vec3(0.040, 0.022, 0.005), 0.003, m));
    }
    for x in [-1.0f32, 1.0] {
        s.bx(vec3(x * 0.045, 0.277, r * 0.92 * face), vec3(0.005, 0.052, 0.014), 0.003, m);
    }
    lathe(s, up, &[(r, 0.315), (r, h - 0.075), (r + 0.006, h - 0.07), (r + 0.006, h - 0.05), (r, h - 0.045), (r + 0.003, h - 0.02), (r + 0.016, h + 0.010)], 18, m);
    lathe(s, up, &[(r + 0.010, h + 0.012), (r - 0.006, h - 0.02), (r - 0.008, h - 0.26)], 18, mat::DARK);
    let lip: Vec<Vec3> = (0..=18).map(|k| Vec2::from_angle((k % 18) as f32 / 18.0 * TAU) * (r + 0.013)).map(|v| vec3(v.x, h + 0.012, v.y)).collect();
    s.wire(&lip, 0.0085, 6, mat::BRASS);
}
/// Il mantice di una spalla: la cassa col soffietto di cuoio sotto, le canne in due file che salgono verso la testa, la
/// giostra che lo fa ruotare e il tubo dell'aria che arriva dalla schiena. `side` 0 è il destro.
fn rack(side: usize) -> Mesh {
    let mut s = Smith::on(Transform::from_scale(Vec3::splat(organ::SCALE)));
    let out = if side == 0 { 1.0 } else { -1.0 };
    // il somiere: ghisa, cantonali d'acciaio, coperchio d'ottone
    s.bx(vec3(0.0, -0.06, 0.0), vec3(0.370, 0.110, 0.185), 0.02, mat::CAST);
    s.bx(vec3(0.0, 0.062, 0.0), vec3(0.400, 0.018, 0.212), 0.010, mat::STEEL);
    s.bx(vec3(0.0, 0.086, 0.0), vec3(0.384, 0.010, 0.198), 0.006, mat::BRASS);
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            s.pull(vec3(x * 0.358, -0.06, z * 0.174), (Vec3::Z, Vec3::X), &eight(Vec2::splat(0.024), 0.007), (-0.116, 0.116), Vec2::ZERO, mat::STEEL);
            for y in [-0.14, 0.02] {
                nut(&mut s, vec3(x * 0.358, y, z * 0.197), Vec3::Z * z, 0.013, 0.008, mat::STEEL);
            }
        }
    }
    // verso chi guarda da dietro: una targa smaltata, e i pomelli dei registri
    s.bx(vec3(0.0, -0.06, 0.190), vec3(0.310, 0.074, 0.008), 0.004, mat::PAINT);
    s.bx(vec3(0.0, -0.06, 0.197), vec3(0.290, 0.056, 0.005), 0.003, mat::CAST);
    for k in 0..5 {
        let c = vec3((k as f32 - 2.0) * 0.112, -0.06, 0.198);
        s.within(along(c, Vec3::Z), |s| {
            lathe(s, default(), &[(0.030, 0.0), (0.030, 0.008), (0.012, 0.012), (0.012, 0.030), (0.026, 0.036), (0.028, 0.052), (0.020, 0.062), (0.0, 0.064)], 12, if k % 2 == 0 { mat::ARMOR } else { mat::BRASS });
        });
    }
    // il soffietto: pieghe di cuoio tra due tavole
    for k in 0..5 {
        let y = -0.200 - 0.034 * k as f32;
        s.bx(vec3(0.0, y, 0.0), vec3(0.330 - 0.012 * k as f32, 0.0155, 0.165 - 0.008 * k as f32), 0.012, mat::HIDE);
        s.bx(vec3(0.0, y - 0.017, 0.0), vec3(0.296 - 0.012 * k as f32, 0.010, 0.135 - 0.008 * k as f32), 0.004, mat::DARK);
    }
    s.bx(vec3(0.0, -0.376, 0.0), vec3(0.285, 0.016, 0.140), 0.006, mat::STEEL);
    // la giostra: un perno grosso verso la schiena, col braccio che lo porta
    let hub = vec3(-out * 0.30, -0.42, 0.02);
    lathe(&mut s, Transform::from_translation(hub), &[(0.0, -0.09), (0.080, -0.09), (0.092, -0.07), (0.092, -0.01), (0.070, 0.0), (0.070, 0.045)], 18, mat::STEEL);
    ring(&mut s, Transform::from_translation(hub), (0.088, 0.106), (-0.058, -0.022), 18, mat::BRASS);
    s.wire(&bend(hub + vec3(0.0, -0.04, 0.0), hub + vec3(-out * 0.02, -0.30, 0.04), hub + vec3(-out * 0.26, -0.40, 0.10), 6), 0.048, 10, mat::CAST);
    // l'aria: un tubo d'ottone che gira di fuori ed entra nella cassa
    let path = bend(vec3(out * 0.10, -0.30, 0.16), vec3(out * 0.52, -0.36, 0.24), vec3(out * 0.50, -0.06, 0.04), 9);
    s.wire(&path, 0.034, 10, mat::BRASS);
    s.wire(&[vec3(out * 0.50, -0.06, 0.04), vec3(out * 0.36, -0.06, 0.04)], 0.034, 10, mat::BRASS);
    ring(&mut s, along(vec3(out * 0.395, -0.06, 0.04), Vec3::X), (0.030, 0.054), (-0.018, 0.018), 12, mat::STEEL);
    for (k, (at, high)) in organ::pipes(side).enumerate() {
        let m = if k % 2 == 1 { mat::STEEL } else { mat::BRASS };
        s.within(Transform::from_translation(at), |s| pipe(s, high, m, if k < 4 { -1.0 } else { 1.0 }));
    }
    // due fasce che stringono le canne, in salita verso la testa
    for (z, y0, y1) in [(-0.172f32, 0.62f32, 0.42f32), (0.172, 0.50, 0.34)] {
        let (a, b) = (vec3(-out * 0.37, y0, z), vec3(out * 0.37, y1, z));
        let d = (b - a).normalize();
        s.pull(a, (Vec3::Z, d.cross(Vec3::Z)), &eight(vec2(0.009, 0.030), 0.004), (0.0, a.distance(b)), Vec2::ZERO, mat::BRASS);
        for k in 0..4 {
            let p = a.lerp(b, 0.12 + 0.76 * k as f32 / 3.0) + Vec3::Z * z.signum() * 0.009;
            nut(&mut s, p, Vec3::Z * z.signum(), 0.014, 0.010, mat::STEEL);
        }
        for (p, x) in [(a, -out), (b, out)] {
            s.rod(p, vec3(x * 0.37, p.y, 0.0), 0.012, 6, mat::STEEL);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Scolpisce tutto e lo salva: da lanciare quando cambia una forma.
    #[test]
    #[ignore]
    fn reliquie_da_salvare() {
        let mut all: Vec<Relic> = list().into_iter().map(|(_, r)| r).collect();
        all.sort_by_key(|r| place(*r));
        all.dedup_by_key(|r| place(*r));
        // SOLO=0,23 rifà quei pezzi e lascia gli altri com'erano
        let only: Option<Vec<usize>> = std::env::var("SOLO").ok().map(|s| s.split(',').map(|k| k.parse().unwrap()).collect());
        let (all, kept): (Vec<Relic>, Vec<Relic>) = all.into_iter().partition(|r| only.as_ref().is_none_or(|o| o.contains(&place(*r))));
        // tre alla volta: ognuna usa già tutti i processori, e tutte insieme riempiono la memoria
        let mut made: Vec<(usize, Mesh)> =
            kept.iter().map(|r| (place(*r), super::super::relic_bank::read(place(*r)).unwrap())).collect();
        for two in all.chunks(3) {
            made.extend(std::thread::scope(|s| {
                let jobs: Vec<_> = two.iter().map(|r| s.spawn(move || (place(*r), super::made(*r).unwrap_or_else(|| panic!("{r:?} vuoto"))))).collect();
                jobs.into_iter().map(|j| j.join().unwrap()).collect::<Vec<_>>()
            }));
        }
        super::super::relic_bank::tests::save(&made);
    }
    /// Quelle salvate sono le ultime, sono intere, e non pesano troppo per ciò che sono.
    #[test]
    fn reliquie_intere_e_leggere() {
        assert!(
            super::super::relic_bank::tests::fresh(),
            "una forma è cambiata: `cargo test --release reliquie_da_salvare -- --ignored`, poi ricompilare"
        );
        let mut sums = vec![];
        for (g, r) in list() {
            assert!(of(g).is_some());
            let m = super::super::relic_bank::read(place(r)).unwrap_or_else(|| panic!("{r:?} manca"));
            let bevy::mesh::VertexAttributeValues::Float32x3(p) = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() else { panic!() };
            assert!(p.iter().all(|p| Vec3::from(*p).is_finite()), "{r:?}: punti non validi");
            println!("{r:?}: {} triangoli", super::super::real::weight(&m));
            sums.push((r, super::super::real::weight(&m)));
        }
        for (name, most, pick) in [
            ("Mano", 460_000, (|r| matches!(r, Relic::Hand(_))) as fn(Relic) -> bool),
            ("golem", 450_000, |r| matches!(r, Relic::Soldier(_))),
            ("Carro", 260_000, |r| matches!(r, Relic::Car | Relic::Wheel)),
            ("Organo", 90_000, |r| matches!(r, Relic::Case(_) | Relic::Rocket)),
            ("Stella", 120_000, |r| r == Relic::Star),
        ] {
            let n: usize = sums.iter().filter(|(r, _)| pick(*r)).map(|(_, n)| n).sum();
            println!("{name}: {n} triangoli");
            assert!(n < most, "{name}: {n} triangoli");
        }
    }
}
