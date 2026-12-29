//! Le strutture dei demoni: ne cresce una dove attaccano da un po', e finché sta in piedi pesa su tutte le missioni. La
//! forma è una sola: in partita diventa cubetti da far saltare, sul tavolo di guerra una miniatura (`view/realm.rs`).
use super::model::{add, blend, boil, cap, ell, fester, horn, tube};
use super::voxel::{Grid, hash3, mat};
use super::war::Work;
use bevy::math::{IVec3, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Mutex, OnceLock};

const NONE: (u8, f32) = (mat::AIR, 9.0);
fn rnd(k: u32, s: u32) -> f32 {
    hash3(IVec3::new(k as i32, 5, 1), s)
}
/// Lo spazio che occupa, coi piedi nell'origine.
pub fn room(w: Work) -> (Vec3, Vec3) {
    match w {
        Work::Broodpit => (vec3(-7.6, -0.9, -7.6), vec3(7.6, 7.2, 7.6)),
        Work::Furnace => (vec3(-6.6, -0.9, -6.4), vec3(6.6, 11.6, 6.6)),
        Work::Gullet => (vec3(-6.6, -0.9, -6.6), vec3(6.6, 11.4, 8.2)),
        Work::Taproot => (vec3(-7.0, -0.9, -7.0), vec3(7.0, 11.2, 7.0)),
        Work::Thorns => (vec3(-7.4, -0.9, -7.4), vec3(7.4, 10.4, 7.4)),
        Work::Aviary => (vec3(-6.4, -0.9, -6.4), vec3(6.4, 11.6, 6.4)),
    }
}
/// Materia e distanza in un punto, in metri.
pub fn shape(w: Work, p: Vec3) -> (u8, f32) {
    use mat::*;
    let round = |k: u32, n: u32, off: f32| {
        let a = k as f32 / n as f32 * TAU + off;
        vec3(a.cos(), 0.0, a.sin())
    };
    let base = |p: Vec3, r: f32| {
        let mut o = add(NONE, MUSCLE, ell(p, vec3(0.0, -0.8, 0.0), vec3(r, 1.9, r)));
        // radici che si aggrappano alla tessera
        for k in 0..7 {
            let d = round(k, 7, 0.4);
            let (t, _) = tube(p, d * r * 0.6 + Vec3::Y * 0.8, d * r * 1.15 + Vec3::Y * 0.8, d * r * 1.55 - Vec3::Y * 0.6, 0.65, 0.2);
            o = (if t < 0.0 { SINEW } else { o.0 }, blend(o.1, t, 0.5));
        }
        o
    };
    match w {
        // un cratere di uova che pulsano, con i denti attorno
        Work::Broodpit => {
            let o = base(p, 4.8);
            let wall = vec2((p.xz().length() - 3.7).abs() - 0.35, (p.y - 1.5).abs() - 1.5).max(Vec2::ZERO).length() - 0.75;
            let mut o = (if wall < 0.0 { if (p.y * 1.4 + p.x.sin()).sin() > 0.5 { SINEW } else { MUSCLE } } else { o.0 }, blend(o.1, wall, 0.8));
            for k in 0..9 {
                let d = round(k, 9, 0.0);
                o = add(o, BONE, horn(p, d * 3.9 + Vec3::Y * 2.6, d * 5.4 + Vec3::Y * 4.6, d * 3.5 + Vec3::Y * (6.2 + 0.7 * rnd(k, 2)), 0.45));
            }
            for k in 0..7 {
                let c = if k == 0 { Vec3::Y * 3.3 } else { round(k, 6, 0.2) * 1.9 + Vec3::Y * 2.5 };
                let egg = ell(p, c, vec3(1.0, 1.35, 1.0) * if k == 0 { 1.25 } else { 1.0 });
                o = add(o, BLISTER, egg);
            }
            o
        }
        // un ventre d'osso che brucia, con tre camini
        Work::Furnace => {
            let o = base(p, 4.2);
            let hull = ell(p, vec3(0.0, 3.1, 0.0), vec3(3.9, 3.7, 3.6));
            let hollow = ell(p, vec3(0.0, 2.7, 2.8), vec3(1.9, 1.7, 2.2));
            // piastre d'osso a fasce
            let seam = ((p.y * 1.15).fract() - 0.5).abs() * 2.0;
            let hull = hull + 0.18 * (1.0 - (seam * 6.0).min(1.0));
            let body = hull.max(-hollow);
            let m = if hollow < 0.25 { EMBER } else { PLATE };
            let mut o = (if body < 0.0 { m } else { o.0 }, blend(o.1, body, 0.5));
            for k in 0..3 {
                let a = vec3([-1.9, 0.2, 2.0][k], 5.3, [-0.6, -1.4, -0.4][k]);
                let top = a + vec3([-0.9, 0.0, 0.9][k], [4.1, 5.6, 3.5][k], -0.4);
                let pipe = cap(p, a, top, 0.95, 0.72);
                let bore = cap(p, a.lerp(top, 0.5), top + Vec3::Y, 0.45, 0.48);
                let rib = 0.10 * ((p.y * 5.0).sin()).max(0.0);
                let t = (pipe - rib).max(-bore);
                o = (if t < 0.0 { if bore < 0.12 { EMBER } else { BONE } } else { o.0 }, blend(o.1, t, 0.25));
            }
            for x in [-1.0, 1.0] {
                for k in 0..3 {
                    let f = vec3(x * (0.6 + 0.5 * k as f32), 4.4 - 0.35 * k as f32, 3.0 - 0.15 * k as f32);
                    o = add(o, BONE, horn(p, f, f + vec3(0.0, -0.3, 0.7), f + vec3(0.0, -1.3, 0.55), 0.26));
                }
            }
            o
        }
        // una gola che esce da terra, si piega e apre la bocca
        Work::Gullet => {
            let o = base(p, 4.2);
            let (a, b, c) = (vec3(0.0, 0.0, -0.8), vec3(0.0, 11.0, -3.2), vec3(0.0, 8.6, 3.6));
            let (t, u) = tube(p, a, b, c, 2.7, 1.55);
            let ring = 0.16 * (u * 62.0).sin();
            let swell = 0.9 * (-((u - 0.45) * 7.0).powi(2)).exp();
            let neck = t + ring - swell;
            let mut o = (if neck < 0.0 { if (u * 9.9).fract() < 0.35 { SINEW } else { MUSCLE } } else { o.0 }, blend(o.1, neck, 0.7));
            let way = vec3(0.0, -0.45, 1.0).normalize();
            let lip = c + way * 0.4;
            let q = p - lip;
            let l = q.dot(way);
            let r = (q - way * l).length();
            let flare = vec2(r - 2.1, l).length() - 0.62;
            o = (if flare < 0.0 { FLESH } else { o.0 }, blend(o.1, flare, 0.4));
            let bore = cap(p, lip - way * 2.4, lip + way * 3.0, 1.2, 1.9);
            if -bore > o.1 {
                o = (MAW, -bore);
            }
            for k in 0..9 {
                let e = k as f32 / 9.0 * TAU;
                let side = way.cross(Vec3::X).normalize();
                let d = Vec3::X * e.cos() + side * e.sin();
                let f = lip + d * 2.05 + way * 0.35;
                o = add(o, BONE, horn(p, f, f + way * 0.9 + d * 0.25, f + way * 1.7 - d * 0.75, 0.30));
            }
            o = add(o, BILE, ell(p, lip + way * 0.1 - Vec3::Y * 0.9, vec3(1.2, 0.5, 0.9)));
            o
        }
        // il fittone: una radice enorme, avvitata, con le vene gonfie
        Work::Taproot => {
            let o = base(p, 4.6);
            let turn = Quat::from_rotation_y(p.y * 0.42);
            let q = turn * p;
            let mut d = 9.0f32;
            for k in 0..3 {
                let c = round(k, 3, 0.0) * (1.55 - 0.10 * p.y).max(0.25);
                d = blend(d, (q.xz() - c.xz()).length() - (1.35 - 0.095 * p.y), 0.35);
            }
            d = d.max(p.y - 9.6);
            let vein = ((q.x * 2.0).sin() * (p.y * 0.9).cos()).abs();
            let mut o = (if d < 0.0 { if vein < 0.12 { VEIN } else { SINEW } } else { o.0 }, blend(o.1, d, 0.9));
            for k in 0..5 {
                let e = round(k, 5, 0.9);
                let y = 2.2 + 1.35 * k as f32;
                let (t, _) = tube(p, e * 0.8 + Vec3::Y * y, e * 4.2 + Vec3::Y * (y + 1.9), e * 4.9 + Vec3::Y * (y - 0.6), 0.55, 0.16);
                o = (if t < 0.0 { MUSCLE } else { o.0 }, blend(o.1, t, 0.4));
                o = fester(o, BLISTER, boil(p, e * (1.5 - 0.06 * y) + Vec3::Y * (y - 0.6), 0.75, 60 + k));
            }
            o = add(o, EMBER, ell(p, Vec3::Y * 9.7, vec3(0.75, 1.1, 0.75)));
            o
        }
        // spine d'osso che sbarrano la strada
        Work::Thorns => {
            let mut o = base(p, 4.4);
            for k in 0..11 {
                let e = round(k, 11, 0.0);
                let long = 0.75 + 0.5 * rnd(k, 9);
                let from = e * if k % 2 == 0 { 2.2 } else { 1.0 };
                let mid = e * 3.2 * long + Vec3::Y * 5.0 * long;
                let tip = e * (if k % 2 == 0 { 6.6 } else { 2.8 }) + Vec3::Y * (if k % 2 == 0 { 6.6 } else { 9.6 }) * long;
                o = add(o, BONE, horn(p, from, mid, tip.min(Vec3::splat(7.2).with_y(10.0)), 0.85));
                let root = p.distance(from + Vec3::Y * 0.7) - 1.15;
                o = (if root < 0.0 { SINEW } else { o.0 }, blend(o.1, root, 0.5));
            }
            o
        }
        // una gabbia di costole col suo nido appeso
        Work::Aviary => {
            let mut o = base(p, 4.2);
            for k in 0..8 {
                let e = round(k, 8, 0.0);
                o = add(o, BONE, horn(p, e * 3.6, e * 6.2 + Vec3::Y * 7.0, Vec3::Y * 11.0 + e * 0.3, 0.55));
            }
            o = add(o, BLISTER, ell(p, Vec3::Y * 6.2, vec3(1.7, 2.3, 1.7)));
            add(o, SINEW, cap(p, Vec3::Y * 8.0, Vec3::Y * 11.0, 0.3, 0.2))
        }
    }
}
/// La struttura intera, a cubetti. La prima volta costa: si scalda mentre si costruisce la zona.
pub fn grid(w: Work) -> &'static Grid {
    static KEPT: OnceLock<Mutex<HashMap<Work, &'static Grid>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some(g) = kept.lock().unwrap().get(&w) {
        return g;
    }
    let (lo, hi) = room(w);
    let made: &'static Grid = Box::leak(Box::new(Grid::sculpt(lo, hi, 0.22, |p| {
        let (m, d) = shape(w, p);
        (if d < 0.0 { m } else { mat::AIR }, d)
    })));
    kept.lock().unwrap().entry(w).or_insert(made)
}
/// Uno sbarramento di spine d'osso, largo quanto una strada.
pub fn briar() -> &'static Grid {
    static KEPT: OnceLock<Grid> = OnceLock::new();
    KEPT.get_or_init(|| {
        Grid::sculpt(vec3(-3.2, -0.3, -1.4), vec3(3.2, 2.9, 1.4), 0.08, |p| {
            let mut o = add(NONE, mat::SINEW, ell(p, vec3(0.0, -0.1, 0.0), vec3(3.0, 0.45, 0.8)));
            for k in 0..9 {
                let x = (k as f32 - 4.0) * 0.68;
                let lean = if k % 2 == 0 { 1.0 } else { -1.0 };
                let tall = 1.5 + 1.1 * rnd(k, 8);
                o = add(o, mat::BONE, horn(p, vec3(x, 0.0, 0.1 * lean), vec3(x + 0.25 * lean, tall * 0.6, 0.55 * lean), vec3(x - 0.2, tall, 1.15 * lean), 0.24));
            }
            (if o.1 < 0.0 { o.0 } else { mat::AIR }, o.1)
        })
    })
}
