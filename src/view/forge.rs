//! La ferramenta dell'interfaccia: targhe, stola, grembiule e sportello scolpiti come i pezzi dell'angelo, con le stesse
//! materie, la stessa luce e lo stesso tratto. Si cuociono una volta in immagini con `--prova ferri`.
//! Una unità vale cento pixel a 900 righe; ogni pezzo guarda +z ed è centrato nell'origine.
use crate::sim::model::*;
use crate::sim::voxel::{Grid, mat};
use bevy::math::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::{PI, TAU};

type Shape = (u8, f32);
const NONE: Shape = (mat::AIR, 9.0);

/// Quanto spazio resta attorno al pezzo per il tratto nero.
pub const EDGE: f32 = 0.16;

#[derive(Clone, Copy, Debug)]
pub enum Iron {
    /// Smalto color osso con la ghisa che spunta dove è scheggiato.
    Plate,
    /// Lo stesso, piccolo e senza viti: tasti e cartellini.
    Tag,
    /// La stola arancio in orizzontale: ciò che conta adesso.
    Sash,
    /// Una cinghia di cuoio scuro: il fondo di ciò che si legge in partita.
    Strap,
    /// Il grembiule di cuoio: il fondo dei fogli.
    Apron,
    /// Lo sportello della fornace: la vita.
    Door,
    /// La sede di una cartuccia nell'aureola.
    Socket,
    /// Una canna d'organo: un caricatore.
    Pipe,
    /// La stecca d'ottone che regge i teli.
    Rod,
    /// La rotaia della bussola.
    Rail,
}

/// Rumore morbido, circa da -1 a 1.
fn wave(p: Vec2, k: f32) -> f32 {
    let a = (p.x * 5.1 + k).sin() + (p.y * 6.3 + p.x * 2.2 + k * 1.7).sin();
    let b = (p.x * 13.7 - p.y * 9.1 + k * 2.3).sin() + (p.y * 17.9 + p.x * 4.0).sin();
    (a + 0.6 * b) / 3.2
}
/// Rettangolo con gli angoli tagliati di `c`, distanza sul piano.
fn oct(p: Vec2, h: Vec2, c: f32) -> f32 {
    let q = p.abs() - h;
    q.max_element().max((q.x + q.y + c) * std::f32::consts::FRAC_1_SQRT_2)
}
fn arch(x: f32, v: f32, low: f32, y: f32, w: f32) -> f32 {
    let side = if v > y { vec2(x.abs() + w * 0.6, v - y).length() - w * 1.6 } else { x.abs() - w };
    side.max(low - v)
}
fn screw(o: Shape, p: Vec3, c: Vec2, z: f32, r: f32) -> Shape {
    let q = p - c.extend(z);
    let turn = Vec2::from_angle(c.x * 7.0 + c.y * 3.0).rotate(q.xy());
    let head = disc(q, Vec3::ZERO, Vec3::Z, r, 0.05, 0.02);
    add(o, mat::BRASS, head.max(-((turn.x.abs() - r * 0.16).max(0.02 - q.z))))
}

/// Dove lo smalto è saltato via: scaglie rade, quasi tutte sul bordo.
fn chip(p: Vec2, edge: f32, seed: f32) -> bool {
    let n = wave(p * 1.7, seed) + 0.45 * wave(p * 5.0, seed + 4.0);
    n > 0.62 + (-edge - 0.05).max(0.0) * 4.2
}

pub fn shape(kind: Iron, p: Vec3, s: Vec2) -> Shape {
    let h = s * 0.5;
    let l = p.xy();
    match kind {
        Iron::Plate | Iron::Tag => {
            let big = matches!(kind, Iron::Plate);
            let cut = if big { 0.16 } else { 0.07 };
            let e = oct(l, h, cut) + 0.012 * wave(l * 1.3, 1.0);
            // un labbro spesso tutto attorno, come gli spallacci
            let dome = 0.03;
            let lip = if big { 0.075 } else { 0.04 };
            let base = both(e + 0.012, p.z.abs() - 0.10);
            let mut o = add(NONE, mat::CAST, base);
            // sui cartellini lo smalto salta solo sull'orlo: in mezzo c'è scritto qualcosa
            let m = if chip(l, if big { e } else { e * 3.0 }, s.x * 3.1 + s.y) { mat::CAST } else { mat::ARMOR };
            let face = both(e + lip, p.z - 0.13 - dome);
            o = add(o, m, both(face, 0.0 - p.z) + if m == mat::CAST { 0.022 } else { 0.0 });
            let rim = both((e + lip * 0.5).abs() - lip * 0.5, (p.z - 0.10).abs() - 0.16);
            o = add(o, m, rim + if m == mat::CAST { 0.016 } else { 0.0 });
            if big && h.y > 0.3 {
                for x in [-1.0, 1.0] {
                    o = screw(o, p, vec2(x * (h.x - 0.21), h.y - 0.21), 0.20, 0.062);
                }
            }
            o
        }
        Iron::Sash => {
            // la coda a destra è tagliata in diagonale e finisce con l'orlo chiaro
            let end = h.x - 0.10 + l.y * 0.32 + 0.012 * (l.y * 21.0).sin();
            let sag = 0.020 * (l.x * 2.3 + 0.4).sin() + 0.010 * (l.x * 5.9).sin();
            let y = l.y - sag;
            let e = (y.abs() - h.y).max(l.x - end).max(-h.x - l.x);
            let fold = 0.030 * (l.x * 7.0 + y * 3.4 + 0.9 * (l.x * 2.1).sin()).sin()
                + 0.016 * (l.x * 15.0 - y * 5.0).sin();
            let d = both(e, (p.z - 0.06 - fold).abs() - 0.045);
            let hem = l.x > end - 0.20 && l.x < end - 0.06;
            let trim = (y.abs() - (h.y - 0.075)).abs() < 0.022;
            add(NONE, if hem || trim { mat::TAPE } else { mat::SUIT }, d)
        }
        Iron::Strap => {
            let e = oct(l, h, 0.05) + 0.014 * wave(l * 1.1, 5.0);
            let z = p.z - 0.012 * (l.x * 3.1).sin();
            let o = add(NONE, mat::GRIME, both(e, z.abs() - 0.05));
            add(o, mat::LEATHER, both((e + 0.045).abs() - 0.045, z.abs() - 0.085))
        }
        Iron::Apron => {
            let low = -h.y + 0.10 + 0.05 * (l.x * 2.1).sin() + 0.025 * (l.x * 5.7).sin();
            let bow = 0.030 * (l.y * 1.7).sin() + 0.012 * (l.y * 4.9 + 1.0).sin();
            let x = l.x.abs() - h.x + 0.06 + bow;
            let e = x.max(low - l.y).max(l.y - h.y);
            let u = 0.5 - l.y / s.y;
            let fold = (0.020 + 0.030 * u) * (l.x * 3.1 + 0.6 * (l.y * 1.1).sin()).sin();
            let z = p.z - fold;
            let grime = l.y < -h.y + 0.45 + 0.16 * wave(l * 0.9, 2.0);
            let mut o = add(NONE, if grime { mat::GRIME } else { mat::HIDE }, both(e, z.abs() - 0.05));
            let turn = both((e + 0.09).abs() - 0.09, z.abs() - 0.085);
            o = add(o, mat::LEATHER, turn);
            // punti di filo grosso lungo il bordo ripiegato
            let run = if x > low - l.y { l.y } else { l.x };
            if ((e + 0.215).abs() < 0.016) && (run * 5.0).rem_euclid(1.0) < 0.58 {
                o = add(o, mat::BONE, z.abs() - 0.070);
            }
            o
        }
        Iron::Door => {
            // larga 1,5 e alta 2,1: la cornice, la grata a croce, i cardini
            let k = 1.0;
            let a = |g: f32| arch(l.x, l.y, -h.y + 0.08 - g, -h.y + 0.95, 0.50 * k + g);
            let e = a(0.0);
            let mut o = add(NONE, mat::CAST, both(both(e - 0.20, -(e - 0.02)), p.z.abs() - 0.12));
            o = add(o, mat::BRASS, both((e - 0.055).abs() - 0.050, (p.z - 0.06).abs() - 0.17));
            o = add(o, mat::STEEL, both((e - 0.185).abs() - 0.028, (p.z - 0.04).abs() - 0.13));
            let mid = -h.y + 1.02;
            let bars = (l.x.abs() - 0.045).min((l.y - mid).abs() - 0.045).max(e - 0.03);
            o = add(o, mat::CAST, both(bars, (p.z - 0.05).abs() - 0.09));
            for y in [-0.62, 0.02] {
                o = add(o, mat::STEEL, bx(p, vec3(-0.70, y, 0.05), vec3(0.075, 0.13, 0.16), 0.04));
            }
            o = add(o, mat::BRASS, cap(p, vec3(0.60, -0.42, 0.16), vec3(0.70, -0.14, 0.18), 0.050, 0.035));
            for n in 0..7 {
                let t = PI * (0.16 + 0.68 * n as f32 / 6.0);
                let dir = vec2(t.cos(), t.sin());
                // la vite sta sulla fascia di ghisa: si cerca lungo il raggio
                let mut r = 0.3;
                while r < 1.6 && a(0.0).is_finite() {
                    let q = vec2(0.0, -h.y + 0.85) + dir * r;
                    if arch(q.x, q.y, -h.y + 0.08, -h.y + 0.95, 0.50) > 0.125 {
                        break;
                    }
                    r += 0.01;
                }
                let c = vec2(0.0, -h.y + 0.85) + dir * r;
                o = add(o, mat::STEEL, ell(p, c.extend(0.13), Vec3::splat(0.032)));
            }
            o
        }
        Iron::Socket => {
            let r = l.length();
            let big = h.x - 0.06;
            let a = l.y.atan2(l.x);
            let mut o = add(NONE, mat::CAST, both(r - big, p.z.abs() - 0.09));
            // dentellatura larga: è un pezzo che si avvita
            let six = TAU / 4.0;
            let b = a - ((a - six * 0.5) / six).round() * six - six * 0.5;
            o = add(o, mat::CAST, both((r - big - 0.035).max((b * big).abs() - 0.085), p.z.abs() - 0.10));
            o = add(o, mat::BRASS, hoop(p, Vec3::Z * 0.08, Vec3::Z, big - 0.055, 0.060));
            let well = r - (big - 0.10);
            if well < 0.0 {
                o = (mat::CAST, both(well - 0.02, p.z + 0.02));
            }
            o
        }
        Iron::Pipe => {
            let y = l.y + h.y - 0.05;
            let foot = 0.42 + 0.58 * (y / 0.26).clamp(0.0, 1.0);
            let r = 0.115;
            let top = s.y - 0.12 + l.x * 0.35;
            let tube = (l.x.hypot(p.z) - r * foot) * 0.8;
            let mut o = add(NONE, mat::BRASS, both(tube, (-y).max(y - top)));
            o = add(o, mat::BRASS, both(l.x.hypot(p.z) - r - 0.022, (y - top + 0.05).abs() - 0.028));
            // la bocca
            let lip = arch(l.x, y, 0.31, 0.36, 0.062);
            if lip < 0.0 && p.z > 0.0 {
                o = (if tube + 0.05 < 0.0 { mat::DARK } else { mat::AIR }, (tube + 0.05).max(-0.02));
            }
            o
        }
        Iron::Rod => {
            let r = l.y.hypot(p.z);
            let mut o = add(NONE, mat::BRASS, both(r - 0.075, l.x.abs() - h.x + 0.16));
            for x in [-1.0, 1.0] {
                let c = vec3(x * (h.x - 0.13), 0.0, 0.0);
                o = add(o, mat::BRASS, ell(p, c, vec3(0.13, 0.125, 0.125)));
                o = add(o, mat::CAST, disc(p, c - Vec3::X * x * 0.13, Vec3::X, 0.115, 0.03, 0.012));
            }
            o
        }
        Iron::Rail => {
            let mut o = add(NONE, mat::CAST, both(oct(l, h - 0.02, 0.10), p.z.abs() - 0.09));
            let lip = both((oct(l, h - 0.02, 0.10) + 0.03).abs() - 0.03, (p.z - 0.05).abs() - 0.10);
            o = add(o, mat::CAST, lip);
            for x in [-1.0, 1.0] {
                o = add(o, mat::BRASS, bx(p, vec3(x * (h.x - 0.05), 0.0, 0.06), vec3(0.055, h.y, 0.14), 0.03));
            }
            o
        }
    }
}

pub fn sculpt(kind: Iron, s: Vec2) -> Grid {
    let lo = (-s * 0.5 - EDGE * 0.5).extend(-0.16);
    let hi = (s * 0.5 + EDGE * 0.5).extend(0.36);
    let size = if s.x * s.y > 12.0 { 0.026 } else if s.max_element() > 1.6 { 0.015 } else { 0.010 };
    Grid::sculpt(lo, hi, size, |p| shape(kind, p, s))
}

/// Tutto ciò che si cuoce: nome del file, pezzo, misura. `tools/ferri.py` li mette in `assets/ferri.png`.
pub const LIST: [(&str, Iron, Vec2); 10] = [
    ("cuoio", Iron::Apron, vec2(4.0, 3.6)),
    ("cinghia", Iron::Strap, vec2(3.2, 0.8)),
    ("targa", Iron::Plate, vec2(3.2, 2.2)),
    ("cartellino", Iron::Tag, vec2(1.39, 1.60)),
    ("fascia", Iron::Sash, vec2(4.4, 0.74)),
    ("sportello", Iron::Door, vec2(1.5, 2.1)),
    ("sede", Iron::Socket, vec2(1.0, 1.0)),
    ("canna", Iron::Pipe, vec2(0.30, 1.15)),
    ("stecca", Iron::Rod, vec2(4.9, 0.30)),
    ("rotaia", Iron::Rail, vec2(6.0, 0.42)),
];

/// Una unità del disegno in metri del mondo: così le trame hanno la grana che hanno sull'angelo.
pub const METRE: f32 = 0.24;
/// Dove si appendono i pezzi, lontano da tutto.
pub fn hook(k: usize) -> Vec3 {
    vec3(k as f32 * 12.0, 60.0, 0.0)
}
