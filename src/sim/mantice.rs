//! Il Mantice: un polmone grande come una casa, piantato a terra coi bronchi come radici. Le coste sono i cerchi di una
//! capote: tutte incernierate sui due fianchi, si aprono a ventaglio quando inspira e si richiudono di schianto quando
//! soffia, e la pelle fra l'una e l'altra si gonfia o si piega. Davanti il diaframma, che è il muscolo che tira, e la
//! trachea, che punta dove vuole come un cannone. Per ora è solo la forma, ferma (`--prova campione --mantice`).
use super::carnal::veins;
use super::flayed::strands;
use super::model::{add, both, ell, horn};
use super::skinned::{Shape, h, rough, worn};
use super::voxel::{Grid, mat};
use super::{Body, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

/// Cerchi della capote, mezza larghezza ai cardini, e quanto è lungo un cerchio dal cardine alla cima.
const HOOPS: usize = 8;
const HALF: f32 = 3.3;
const REACH: f32 = 6.6;
/// Quanto spicchio copre la pelle di ogni cerchio: poco più dell'apertura piena, così non restano fessure.
const SLICE: f32 = 0.24;
/// Dove stanno i cardini, sopra il piede.
const HINGE: Vec3 = Vec3::new(0.0, 1.45, 0.4);

/// Un cerchio e la pelle che lo lega a quello dietro. L'origine è sul cardine, il cerchio sta nel piano `xy`, la pelle
/// gira verso `+z`. L'ultimo, davanti, è chiuso dal diaframma.
fn hoop(p: Vec3, front: bool, s: i32) -> Shape {
    let r = vec2(p.y, p.z).length();
    let phi = p.z.atan2(p.y);
    let oval = |a: f32, b: f32, r: f32| {
        let e = vec2(p.x / a, r / b).length().max(0.05);
        (e - 1.0) * e / vec2(p.x / (a * a), r / (b * b)).length().max(0.05)
    };
    // la pelle: gonfia in mezzo, pizzicata ai cerchi, con pieghe che corrono verso i cardini
    let t = (phi / SLICE).clamp(0.0, 1.0);
    let puff = (t * PI).sin().max(0.0).sqrt();
    let sag = 0.55 * puff + 0.05 * rough(vec3(p.x * 0.8, phi * 4.0, s as f32), 31) - 0.10 * (1.0 - (t - 0.5).abs() / 0.10).max(0.0);
    let vein = veins(p * 0.42 + Vec3::X * s as f32 * 5.0);
    let skin = oval(HALF + 0.40 * sag, REACH + sag, r) - 0.05 * vein;
    let skin = both(skin.abs() - 0.10, r * (-phi).max(phi - SLICE));
    let skin = both(skin, -0.1 - p.y);
    let mut o = (if skin < 0.0 { if vein > 0.80 { mat::MUSCLE } else { mat::SAIL } } else { mat::AIR }, skin);
    // il cerchio: una costa intera, da un cardine all'altro, più grossa in basso
    let along = (p.x / HALF).abs().min(1.0);
    let thick = 0.20 + 0.12 * along * along;
    let knot = 0.03 * rough(p * 1.3, 33 + s as u32);
    let bone = vec2(oval(HALF, REACH, p.y.max(0.0)) * 0.85, p.z).length() - thick + knot + worn(p) * 2.5;
    let bone = both(bone, -0.25 - p.y);
    o = add(o, mat::BONE, bone);
    // punte sul dorso del cerchio, dove si attaccavano le altre coste
    for k in 0..7 {
        let a = PI * (k as f32 + 1.0 + 0.25 * h(k + s * 9, 35)) / 8.0;
        let c = vec3(HALF * a.cos(), REACH * a.sin(), 0.0);
        let way = vec3(a.cos() / HALF, a.sin() / REACH, 0.0).normalize();
        let l = 0.75 + 0.35 * h(k + s * 9, 37);
        o = add(o, mat::BONE, horn(p, c, c + way * l * 0.6 + Vec3::Z * 0.10, c + way * l + Vec3::Z * 0.45, 0.19) + worn(p) * 2.0);
    }
    // i muscoli che lo tirano salgono dai cardini, e finiscono in tendine
    for side in [-1.0, 1.0] {
        let rise = (p.y / (REACH * 0.72)).clamp(0.0, 1.0);
        let c = vec3(side * (HALF * (1.0 - (rise * 0.72).powi(2)).sqrt() - 0.16), 0.0, 0.10);
        let q = vec2(p.x - c.x, p.z - c.z);
        let fat = 0.08 + 0.42 * (PI * (rise * 0.85 + 0.12)).sin().max(0.0);
        let d = both(q.length() - fat, (p.y - REACH * 0.72).max(-0.2 - p.y)) * 0.85;
        if d < 0.3 {
            let d = d - 0.035 * strands(q.y.atan2(q.x), p.y * 0.5, 8.0);
            o = add(o, if rise > 0.86 { mat::SINEW } else { mat::MUSCLE }, d);
        }
    }
    if front {
        // il diaframma: fibre a raggiera attorno a un centro di tendine
        let e = vec2(p.x / HALF, p.y / REACH).length();
        let q = vec2(p.x, p.y - 2.7);
        let dish = -0.75 * (1.0 - e * e).max(0.0).sqrt();
        let core = ((q / vec2(1.0, 1.5)).length() - 0.75 - 0.10 * (q.y.atan2(q.x) * 5.0).sin()).max(-1.0);
        let wave = strands(q.y.atan2(q.x), q.length() * 0.25, 34.0) * (core * 3.0).clamp(0.15, 1.0);
        let d = both((p.z - dish).abs() * 0.75 - 0.14 - 0.050 * wave, both((e - 1.0) * HALF, -0.2 - p.y));
        o = add(o, if core < 0.0 { mat::SINEW } else { mat::MUSCLE }, d);
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Il piede: la radice del polmone, coi due cardini, e i bronchi che si diramano e affondano nella terra.
fn foot(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let a = p.z.atan2(p.x);
    let r = vec2(p.x, p.z).length();
    let mound = ell(p, vec3(0.0, 0.35, 0.0), vec3(3.3, 1.55, 3.0)) - 0.07 * strands(a, r * 0.3, 40.0) - 0.05 * rough(p * 1.2, 41);
    let mut o = (if mound < 0.0 { mat::MUSCLE } else { mat::AIR }, mound);
    // le radici: anelli di cartilagine sulla carne, via via più sottili, e a metà si dividono in due
    for k in 0..10 {
        let b = TAU * (k as f32 + 0.35 * h(k, 43)) / 10.0;
        let way = vec3(b.cos(), 0.0, b.sin());
        if way.dot(vec3(p.x, 0.0, p.z)) < 0.5 {
            continue;
        }
        let long = 7.4 + 1.6 * h(k, 45);
        let side = vec3(-way.z, 0.0, way.x);
        for (turn, from, fat) in [(0.55, 0.0, 0.60), (-1.15, 0.45, 0.42)] {
            let turn = turn * if k % 2 == 0 { 1.0 } else { -1.0 };
            let start = way * (2.0 + 1.3 * from) + Vec3::Y * (0.95 - 0.1 * from);
            let mid = way * (long * 0.66) + side * turn * 0.2 + Vec3::Y * (0.95 - 0.45 * from);
            let end = way * long + side * turn * 2.0 - Vec3::Y * 0.60;
            let d = horn(p, start, mid, end, fat);
            let along = p.distance(start);
            let ring = 0.050 * (along * 8.5 + k as f32).sin() + 0.02 * rough(p * 2.0, 49);
            o = add(o, if ring > 0.042 { mat::BONE } else { mat::MUSCLE }, d - ring);
        }
    }
    // i cardini: due teste d'osso con le loro coppe
    o = add(o, mat::MUSCLE, ell(q, vec3(HALF - 0.45, 0.85, HINGE.z), vec3(0.95, 1.0, 1.25)) - 0.05 * strands(p.y, p.z, 9.0));
    o = add(o, mat::BONE, ell(q, HINGE + Vec3::X * HALF, vec3(0.52, 0.62, 0.62)) + 0.06 * rough(p * 1.6, 47) + worn(p) * 2.5);
    o = add(o, mat::BONE, horn(q, vec3(HALF - 0.6, 0.2, HINGE.z + 0.9), vec3(HALF + 0.5, 0.6, HINGE.z + 0.9), HINGE + vec3(HALF + 0.2, 0.0, 0.3), 0.30) + worn(p) * 2.5);
    o = add(o, mat::BONE, horn(q, vec3(HALF - 0.6, 0.2, HINGE.z - 0.9), vec3(HALF + 0.5, 0.6, HINGE.z - 0.9), HINGE + vec3(HALF + 0.2, 0.0, -0.3), 0.30) + worn(p) * 2.5);
    // l'innesto della trachea, davanti
    o = add(o, mat::MUSCLE, ell(p, vec3(0.0, 1.1, -2.15), vec3(1.50, 1.25, 1.25)) - 0.06 * strands(p.x, p.y, 12.0));
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Un tratto di trachea lungo `z`: un ferro di cavallo di cartilagine, aperto sotto, e corde di muscolo fra l'uno e l'altro.
fn pipe(p: Vec3, wide: f32) -> Shape {
    let r = vec2(p.x, p.y).length();
    let a = p.x.atan2(p.y);
    let meat = r - wide * (0.86 - 0.05 * (p.z * 2.6).cos()) - 0.05 * strands(a, p.z * 0.4, 16.0);
    let meat = both(meat, p.z.abs() - 0.95);
    let o = (if meat < 0.0 { mat::MUSCLE_Z } else { mat::AIR }, meat);
    let ring = vec2((r - wide * 0.90) * 0.8, p.z * 0.75 + 0.05 * (a * 3.0).sin()).length() - 0.20 - 0.03 * rough(p * 1.7, 51);
    let ring = both(ring, (a.abs() - 2.35) * r);
    add_bone(o, ring + worn(p) * 2.5)
}
fn add_bone(o: Shape, d: f32) -> Shape {
    let o = add(o, mat::BONE, d);
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// La bocca: una campana di carne a lembi. Dentro è cava, e in fondo c'è la gola dove si lancia il miracolo.
fn mouth(p: Vec3) -> Shape {
    let r = vec2(p.x, p.y).length();
    let a = p.x.atan2(p.y);
    // `t` va da 0, dove si attacca alla trachea, a 1, sull'orlo
    let t = ((0.9 - p.z) / 3.3).clamp(0.0, 1.1);
    let lobe = (a * 3.5).cos().abs();
    let wide = 0.72 + 0.25 * t + 1.25 * t.powi(3) + 0.16 * t * t * lobe;
    let thick = 0.24 - 0.09 * t;
    let lean = 1.0 / (1.0f32 + (0.08 + 1.1 * t * t).powi(2)).sqrt();
    let wall = ((r - wide).abs() * lean - thick) - 0.040 * strands(a, t, 22.0);
    let lip = -2.40 - 0.45 * lobe.powf(0.6) - p.z;
    let d = both(wall, both(lip, p.z - 0.9));
    let mut o = (if d < 0.0 { if r < wide { mat::MAW } else { mat::MUSCLE_Z } } else { mat::AIR }, d);
    // il fondo
    let plug = both(r - wide, (p.z - 0.35).abs() - 0.35);
    o = add(o, mat::MAW, plug);
    // coste di cartilagine lungo ogni lembo, che finiscono in un uncino
    for k in 0..7 {
        let b = TAU * k as f32 / 7.0;
        let at = |r: f32, z: f32| vec3(b.sin() * r, b.cos() * r, z);
        let rib = horn(p, at(2.42, -2.75), at(1.02, -1.05), at(0.86, 0.80), 0.20);
        o = add(o, mat::BONE, rib + worn(p) * 2.0);
        o = add(o, mat::BONE, horn(p, at(2.30, -2.60), at(2.75, -3.10), at(2.05, -3.55), 0.21) + worn(p) * 2.0);
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Tre cerchi diversi, quello davanti, il piede, tre tratti di trachea sempre più stretti, e la bocca.
const KINDS: usize = 9;
fn shapes() -> &'static [Grid; KINDS] {
    static MODEL: OnceLock<[Grid; KINDS]> = OnceLock::new();
    MODEL.get_or_init(|| {
        const SIZE: f32 = 0.16;
        let carve = |lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3) -> Shape + Sync)| {
            let mut g = Grid::sculpt_fine(lo, hi, SIZE, 4, f);
            g.tidy();
            g
        };
        std::array::from_fn(|i| match i {
            0..4 => carve(vec3(-4.6, -0.4, -1.3), vec3(4.6, 8.0, 3.0), &move |p| hoop(p, i == 3, i as i32)),
            4 => carve(vec3(-9.6, -0.9, -9.6), vec3(9.6, 2.9, 9.6), &foot),
            5..8 => carve(vec3(-1.6, -1.6, -1.2), vec3(1.6, 1.6, 1.2), &move |p| pipe(p, 1.22 - 0.13 * (i - 5) as f32)),
            _ => carve(vec3(-3.2, -3.2, -3.9), vec3(3.2, 3.2, 1.1), &mouth),
        })
    })
}

pub struct Mantice {
    pub parts: Vec<Body>,
}
impl World {
    /// Fermo, per guardarlo. `full`: 0 vuoto e piegato, 1 gonfio.
    pub fn show_mantice(&mut self, at: Vec3, yaw: f32, full: f32) {
        let turn = Quat::from_rotation_y(yaw);
        let base = self.soil.on(at);
        let mut all: Vec<(usize, Vec3, Quat)> = vec![(4, Vec3::ZERO, Quat::IDENTITY)];
        for k in 0..HOOPS {
            // dal cerchio più indietro, quasi coricato, a quello davanti
            let a = 0.22 + k as f32 * (0.085 + 0.140 * full);
            let kind = if k == HOOPS - 1 { 3 } else { k % 3 };
            all.push((kind, HINGE, Quat::from_rotation_x(FRAC_PI_2 - a)));
        }
        // la trachea: gonfio, si alza e punta in alto; vuoto, si allunga in avanti e sputa
        let (a, d) = (vec3(0.0, 1.5, -2.3), vec3(0.0, 5.4 + 2.1 * full, -6.8 + 0.6 * full));
        let (b, c) = (vec3(0.0, 4.2 + 1.6 * full, -3.4), vec3(0.0, 5.8 + 2.9 * full, -4.2));
        let on = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t).lerp(b.lerp(c, t).lerp(c.lerp(d, t), t), t);
        const PIPES: usize = 6;
        for k in 0..=PIPES {
            let t = k as f32 / PIPES as f32;
            let way = (on((t + 0.03).min(1.0)) - on((t - 0.03).max(0.0))).normalize();
            let rot = Quat::from_rotation_x(way.y.atan2(-way.z));
            let kind = if k == PIPES { 8 } else { 5 + k / 2 };
            all.push((kind, on(t), rot));
        }
        let parts = all.into_iter().map(|(kind, pos, rot)| {
            self.ids += 1;
            Body::new(self.ids, shapes()[kind].clone(), Pose::from_parts(base + turn * pos, turn * rot))
        });
        let parts = parts.collect();
        self.mantici.push(Mantice { parts });
    }
}
