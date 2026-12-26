//! Il deposito: la stanza da cui si parte. Qui non si spara e non c'è nessun nemico.
use super::voxel::{Grid, mat};
use super::{World, model, prop};
use bevy::math::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Metà misura della piattaforma.
pub const HALF: Vec3 = Vec3::new(11.0, 0.0, 8.0);
/// La botola: ci si butta dentro, e il turno comincia. Il bordo è abbastanza alto da doverlo saltare.
pub const HATCH: Vec3 = Vec3::new(0.0, 0.0, -3.4);
pub const HATCH_R: f32 = 1.75;
const CURB: f32 = 0.62;

/// Ciò che si può usare o guardare da vicino.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// Il tavolo con la zona in miniatura.
    Map,
    /// Le armi.
    Rack,
    /// Il banco dei miracoli.
    Altar,
    /// La porta del campo prova.
    Range,
}
pub const STOPS: [(Stop, Vec3); 4] = [
    (Stop::Map, Vec3::new(-4.6, 0.0, 1.6)),
    (Stop::Rack, Vec3::new(-10.0, 0.0, -2.6)),
    (Stop::Altar, Vec3::new(9.4, 0.0, -2.8)),
    (Stop::Range, Vec3::new(9.8, 0.0, 3.8)),
];
/// Altezza e raggio del piano del tavolo.
pub const TABLE: (f32, f32) = (0.92, 1.25);
/// Dove si compare.
pub const START: Vec3 = Vec3::new(0.6, 0.0, 5.0);

pub fn stop(k: Stop) -> Vec3 {
    STOPS.iter().find(|s| s.0 == k).unwrap().1
}

/// Bordo della botola: anello d'acciaio a strisce, coi bulloni.
fn curb() -> Grid {
    let r = HATCH_R + 0.45;
    Grid::sculpt(vec3(-r, 0.0, -r), vec3(r, CURB + 0.05, r), 0.08, |p| {
        let l = vec2(p.x, p.z).length();
        let a = p.z.atan2(p.x);
        let ring =
            model::bx(vec3(l, p.y, 0.0), vec3(HATCH_R + 0.18, CURB * 0.5, 0.0), vec3(0.15, CURB * 0.5, 1.0), 0.03);
        // strisce di pericolo inclinate
        let band = ((a / TAU * 36.0 + p.y * 1.4).rem_euclid(2.0)) < 1.0;
        let m = if p.y > CURB - 0.1 {
            mat::STEEL
        } else if band {
            mat::STRIPE
        } else {
            mat::DARK
        };
        (if ring < 0.0 { m } else { 0 }, ring)
    })
}
/// Tavolo rotondo su un basamento di lamiera, con un orlo che tiene la miniatura.
fn table() -> Grid {
    let (high, r) = TABLE;
    Grid::sculpt(vec3(-r - 0.1, 0.0, -r - 0.1), vec3(r + 0.1, high + 0.12, r + 0.1), 0.05, |p| {
        let l = vec2(p.x, p.z).length();
        let flat = vec3(l, p.y, 0.0);
        let top = model::bx(flat, vec3(0.0, high - 0.05, 0.0), vec3(r, 0.05, 1.0), 0.01);
        let rim = model::bx(flat, vec3(r, high, 0.0), vec3(0.06, 0.10, 1.0), 0.02);
        let leg = model::bx(
            flat,
            vec3(0.0, high * 0.5, 0.0),
            vec3(0.36 + 0.22 * (0.4 - p.y).max(0.0), high * 0.5, 1.0),
            0.02,
        );
        let foot = model::bx(flat, vec3(0.0, 0.05, 0.0), vec3(0.75, 0.05, 1.0), 0.02);
        let out = model::add((0, 9.0), mat::IRON, top);
        let out = model::add(out, mat::STEEL, leg.min(foot));
        model::add(out, mat::STRIPE, rim)
    })
}
/// Rastrelliera: pannello forato e tre mensole. Le armi ce le mette la grafica.
fn rack() -> Grid {
    Grid::sculpt(vec3(-2.1, 0.0, -0.4), vec3(2.1, 2.6, 0.4), 0.05, |p| {
        let back = model::bx(p, vec3(0.0, 1.45, -0.26), vec3(1.9, 1.05, 0.05), 0.02);
        let holes = vec2((p.x / 0.2).fract().abs() - 0.5, (p.y / 0.2).fract() - 0.5).length() * 0.2 - 0.03;
        let back = back.max(-holes);
        let post = model::bx(vec3(p.x.abs(), p.y, p.z), vec3(1.92, 1.25, -0.10), vec3(0.09, 1.25, 0.20), 0.02);
        let foot = model::bx(vec3(p.x.abs(), p.y, p.z), vec3(1.92, 0.06, 0.0), vec3(0.11, 0.06, 0.36), 0.02);
        let bench = model::bx(p, vec3(0.0, 0.40, 0.0), vec3(1.86, 0.05, 0.32), 0.02);
        let out = model::add((0, 9.0), mat::IRON, back);
        let out = model::add(out, mat::WOOD_X, bench);
        model::add(out, mat::STRIPE, post.min(foot))
    })
}
/// Il banco dei miracoli: un altare di pietra con sopra una culla di ferro, e le quattro cartucce in piedi.
fn altar() -> Grid {
    Grid::sculpt(vec3(-0.9, 0.0, -1.5), vec3(0.9, 1.75, 1.5), 0.05, |p| {
        let base = model::bx(p, vec3(0.0, 0.16, 0.0), vec3(0.70, 0.16, 1.30), 0.03);
        let block = model::bx(p, vec3(0.0, 0.5, 0.0), vec3(0.48, 0.42, 1.04), 0.04);
        let top = model::bx(p, vec3(0.0, 0.93, 0.0), vec3(0.62, 0.07, 1.20), 0.02);
        let rack = model::bx(p, vec3(0.30, 1.12, 0.0), vec3(0.12, 0.13, 1.00), 0.02);
        let plate = model::bx(p, vec3(-0.18, 1.02, 0.0), vec3(0.32, 0.025, 0.95), 0.01);
        let out = model::add((0, 9.0), mat::CONCRETE, base.min(block).min(top));
        let out = model::add(out, mat::IRON, plate);
        let mut out = model::add(out, mat::STEEL, rack);
        for k in 0..4 {
            let z = -0.72 + 0.48 * k as f32;
            let q = vec3(vec2(p.x - 0.30, p.z - z).length(), p.y, 0.0);
            // bossolo, colletto, e la punta del chiodo che ne esce
            let shell = model::bx(q, vec3(0.0, 1.36, 0.0), vec3(0.085, 0.13, 1.0), 0.01);
            let neck = model::bx(q, vec3(0.0, 1.50, 0.0), vec3(0.10, 0.025, 1.0), 0.01);
            let tip = model::both(q.x - (1.70 - p.y) * 0.28, 1.50 - p.y);
            out = model::add(out, mat::STRIPE, shell);
            out = model::add(out, mat::STEEL, neck.min(tip));
        }
        out
    })
}
/// Porta del campo prova: un telaio di ferro pesante attorno al vuoto.
fn gate() -> Grid {
    Grid::sculpt(vec3(-0.35, 0.0, -1.3), vec3(0.35, 2.9, 1.3), 0.06, |p| {
        let q = vec3(p.x, p.y, p.z.abs());
        let post = model::bx(q, vec3(0.0, 1.3, 1.02), vec3(0.17, 1.3, 0.17), 0.03);
        let beam = model::bx(p, vec3(0.0, 2.62, 0.0), vec3(0.20, 0.17, 1.24), 0.03);
        let band = (p.y * 2.2 + p.z * 1.5).rem_euclid(1.0) < 0.5;
        let out = model::add((0, 9.0), if band { mat::STRIPE } else { mat::DARK }, post);
        model::add(out, mat::STEEL, beam)
    })
}
/// Armadietti in fila, uno socchiuso e ammaccato.
fn lockers(n: usize) -> Grid {
    let wide = 0.62;
    let long = wide * n as f32;
    Grid::sculpt(vec3(0.0, 0.0, 0.0), vec3(long, 2.1, 0.66), 0.05, |p| {
        let k = (p.x / wide).floor();
        let q = vec3(p.x - (k + 0.5) * wide, p.y, p.z);
        let body = model::bx(q, vec3(0.0, 1.0, 0.30), vec3(0.29, 1.0, 0.24), 0.02);
        let door = model::bx(q, vec3(0.0, 1.02, 0.56), vec3(0.255, 0.92, 0.025), 0.01);
        let slot = model::bx(q, vec3(0.0, 1.0, 0.6), vec3(0.14, 9.0, 0.05), 0.0)
            .max(((p.y - 1.62).abs() - 0.12).max((p.y * 25.0).sin() * 0.02));
        let grip = model::bx(q, vec3(0.17, 1.05, 0.61), vec3(0.02, 0.10, 0.03), 0.01);
        let paint = if (k as usize) % 3 == 1 { mat::SUIT } else { mat::IRON };
        let out = model::add((0, 9.0), mat::IRON, body);
        let out = model::add(out, paint, door.max(-slot));
        model::add(out, mat::STEEL, grip)
    })
}
/// Cassa di assi coi rinforzi d'angolo.
fn crate_(s: f32) -> Grid {
    Grid::sculpt(Vec3::splat(-s * 0.5).with_y(0.0), vec3(s * 0.5, s, s * 0.5), 0.05, |p| {
        let q = p - Vec3::Y * s * 0.5;
        let h = s * 0.5;
        let edge = q.abs();
        let near = [edge.x, edge.y, edge.z].iter().filter(|v| **v > h - 0.10).count();
        let gap = ((p.y / 0.2).fract() - 0.5).abs() > 0.44;
        let inset = if near >= 2 {
            0.0
        } else if gap {
            0.06
        } else {
            0.035
        };
        let d = model::bx(q, Vec3::ZERO, Vec3::splat(h - inset), 0.01);
        (if d < 0.0 { if near >= 2 { mat::STEEL } else { mat::WOOD_X } } else { 0 }, d)
    })
}

impl World {
    pub fn depot(players: usize) -> World {
        let mut w = World::new(players);
        w.clear();
        w.fence = Some(HALF - vec3(0.5, 0.0, 0.5));
        w.add(HATCH, 0.0, curb());
        w.add(stop(Stop::Map), 0.0, table());
        w.add(stop(Stop::Rack), FRAC_PI_2, rack());
        w.add(stop(Stop::Altar), 0.0, altar());
        w.add(stop(Stop::Range), 0.0, gate());
        w.add(vec3(-8.6, 0.0, -7.7), 0.0, lockers(6));
        w.add(vec3(4.4, 0.0, -7.7), 0.0, lockers(4));
        for (at, yaw, s) in [
            (vec2(-9.6, 4.9), 0.2, 1.1),
            (vec2(-9.5, 6.3), -0.1, 0.9),
            (vec2(-8.3, 6.4), 0.5, 0.7),
            (vec2(9.4, -6.6), 0.3, 1.1),
            (vec2(8.0, -6.9), -0.2, 0.75),
            (vec2(9.6, 6.7), 0.1, 0.9),
        ] {
            w.add(vec3(at.x, 0.0, at.y), yaw, crate_(s));
        }
        w.add(vec3(-9.7, 0.0, 2.6), FRAC_PI_2 + 0.1, prop::container());
        for (i, p) in w.players.iter_mut().enumerate() {
            p.pos = START + Vec3::X * 1.4 * i as f32;
            p.prev = p.pos;
        }
        w
    }
    /// Ciò che chi gioca ha davanti nel deposito.
    pub fn stop(&self) -> Option<Stop> {
        self.fence?;
        let p = self.players[0].pos;
        let far = |s: &(Stop, Vec3)| vec2(s.1.x - p.x, s.1.z - p.z).length();
        STOPS.iter().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|s| far(s) < 2.9).map(|s| s.0)
    }
    /// Si è buttato nella botola?
    pub fn leapt(&self) -> bool {
        let p = self.players[0].pos;
        self.fence.is_some() && Vec2::new(p.x - HATCH.x, p.z - HATCH.z).length() < HATCH_R - 0.35
    }
}
