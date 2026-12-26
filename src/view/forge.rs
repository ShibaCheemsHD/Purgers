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
    /// La stola che pende, con l'orlo in fondo.
    Stole,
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
    /// La Mano, grande: un guanto di smalto con le giunture d'ottone.
    Hand,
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
        Iron::Stole => {
            let flare = 1.0 + 0.07 * (0.5 - l.y / s.y);
            let x = l.x / flare;
            let low = -h.y + 0.05 + 0.020 * (l.x * 9.0 + 1.0).sin();
            let e = (x.abs() - h.x * 0.93).max(low - l.y).max(l.y - h.y);
            let u = 0.5 - l.y / s.y;
            let fold = (0.012 + 0.040 * u) * (x * 9.0 + 0.7 * (l.y * 1.3).sin()).sin();
            let d = both(e, (p.z - 0.05 - fold).abs() - 0.045);
            let v = l.y - low;
            let hem = (0.10..0.24).contains(&v) || (0.30..0.345).contains(&v);
            let trim = (x.abs() - h.x * 0.80).abs() < 0.024;
            add(NONE, if hem || trim { mat::TAPE } else { mat::SUIT }, d)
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
        // scende dall'alto: le dita in giù
        Iron::Hand => hand(p * vec3(-1.0, -1.0, 1.0) / (s.y / 7.0), s.y / 7.0),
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

/// La Mano aperta, palmo verso chi guarda: circa 5 di larghezza e 7 di altezza.
fn hand(p: Vec3, k: f32) -> Shape {
    let mut o = NONE;
    let palm = ell(p, vec3(0.10, -1.30, 0.0), vec3(1.42, 1.55, 0.62));
    o = add(o, mat::VISOR, palm + 0.05);
    // il palmo: tre piastre che si accavallano, con la brace nelle fessure
    for (n, y) in [(0, -2.20), (1, -1.32), (2, -0.42)] {
        let tilt = (p.y - y) + 0.16 * (p.x - 0.1) * if n == 1 { -1.0 } else { 1.0 };
        o = add(o, mat::ARMOR, both(palm - 0.05 * n as f32, tilt.abs() - 0.40) + 0.004 * (p.x * 9.0).sin());
    }
    let heel = ell(p, vec3(-0.72, -1.65, 0.34), vec3(0.55, 0.92, 0.34));
    o = add(o, mat::ARMOR, heel);
    let fingers = [
        ([vec2(-0.98, -0.20), vec2(-1.22, 0.95), vec2(-1.32, 1.75), vec2(-1.36, 2.35)], 0.45),
        ([vec2(-0.28, 0.05), vec2(-0.34, 1.45), vec2(-0.34, 2.40), vec2(-0.32, 2.95)], 0.47),
        ([vec2(0.46, 0.0), vec2(0.60, 1.30), vec2(0.68, 2.20), vec2(0.74, 2.70)], 0.46),
        ([vec2(1.14, -0.35), vec2(1.46, 0.65), vec2(1.66, 1.36), vec2(1.80, 1.90)], 0.40),
        ([vec2(-1.00, -1.85), vec2(-1.75, -1.05), vec2(-2.22, -0.38), vec2(-2.45, 0.05)], 0.50),
    ];
    for (at, r) in fingers {
        for j in 0..3 {
            let (a, b) = (at[j], at[j + 1]);
            // le dita si piegano verso chi guarda
            let z = |t: f32| 0.12 + 0.035 * t * t;
            let (a, b) = (a.extend(z(j as f32)), b.extend(z(j as f32 + 1.0)));
            let u = (b - a).normalize();
            let w = r * (1.0 - 0.07 * j as f32);
            if j < 2 {
                o = add(o, mat::BRASS, p.distance(b) - w * 0.86);
            }
            let plate = cap(p, a + u * w * 0.55, b - u * w * if j == 2 { 0.0 } else { 0.62 }, w, w * 0.92);
            o = add(o, mat::ARMOR, plate);
        }
        o = add(o, mat::CAST, p.distance(at[0].extend(0.1)) - r * 0.95);
    }
    // il polsino: ottone, ghisa e la stola arancio che svolazza
    let l = p.xz() / vec2(1.0, 0.62);
    let cuff = (l.length() - 1.22 - 0.10 * (-2.75 - p.y)) * 0.62;
    o = add(o, mat::CAST, both(cuff, (p.y + 3.05).abs() - 0.36));
    for y in [-2.72, -3.38] {
        o = add(o, mat::BRASS, both(cuff - 0.09, (p.y - y).abs() - 0.09));
    }
    (o.0, o.1 * k)
}

pub fn sculpt(kind: Iron, s: Vec2) -> Grid {
    let deep = if matches!(kind, Iron::Hand) { 1.3 } else { 0.36 };
    let lo = (-s * 0.5 - EDGE * 0.5).extend(if deep > 1.0 { -0.9 } else { -0.16 });
    let hi = (s * 0.5 + EDGE * 0.5).extend(deep);
    let size = if s.x * s.y > 12.0 { 0.026 } else if s.max_element() > 1.6 { 0.015 } else { 0.010 };
    Grid::sculpt(lo, hi, size, |p| shape(kind, p, s))
}

/// Tutto ciò che si cuoce: nome del file, pezzo, misura.
pub const LIST: [(&str, Iron, Vec2); 29] = [
    ("sportello", Iron::Door, vec2(1.5, 2.1)),
    ("sede", Iron::Socket, vec2(1.0, 1.0)),
    ("canna", Iron::Pipe, vec2(0.30, 1.15)),
    ("targa-arma", Iron::Tag, vec2(2.5, 0.92)),
    ("tasto", Iron::Tag, vec2(0.42, 0.42)),
    ("tasto-largo", Iron::Tag, vec2(0.86, 0.42)),
    ("cartellino", Iron::Tag, vec2(0.54, 0.46)),
    ("cartellino-largo", Iron::Tag, vec2(1.5, 0.46)),
    ("fascia-mandato", Iron::Sash, vec2(4.3, 0.62)),
    ("fascia-voce", Iron::Sash, vec2(4.4, 0.74)),
    ("fascia-titolo", Iron::Sash, vec2(5.6, 1.10)),
    ("fascia-corta", Iron::Sash, vec2(2.4, 0.52)),
    ("rotaia", Iron::Rail, vec2(6.4, 0.42)),
    ("stecca", Iron::Rod, vec2(4.9, 0.30)),
    ("stecca-larga", Iron::Rod, vec2(15.0, 0.34)),
    ("grembiule", Iron::Apron, vec2(4.6, 5.9)),
    ("grembiule-largo", Iron::Apron, vec2(7.6, 7.4)),
    ("stola", Iron::Stole, vec2(1.1, 5.2)),
    ("targa-voce", Iron::Plate, vec2(4.0, 0.62)),
    ("targa-scheda", Iron::Plate, vec2(3.2, 2.7)),
    ("targa-numero", Iron::Plate, vec2(2.1, 1.35)),
    ("targa-avviso", Iron::Plate, vec2(4.6, 0.78)),
    ("mano", Iron::Hand, vec2(6.0, 7.0)),
    ("stola-larga", Iron::Stole, vec2(1.7, 4.0)),
    ("segno-0", Iron::Tag, vec2(1.37, 1.60)),
    ("segno-1", Iron::Tag, vec2(1.38, 1.60)),
    ("segno-2", Iron::Tag, vec2(1.39, 1.60)),
    ("segno-3", Iron::Tag, vec2(1.40, 1.60)),
    ("segno-4", Iron::Tag, vec2(1.41, 1.60)),
];

/// Una unità del disegno in metri del mondo: così le trame hanno la grana che hanno sull'angelo.
pub const METRE: f32 = 0.24;
/// Dove si appendono i pezzi, lontano da tutto.
pub fn hook(k: usize) -> Vec3 {
    vec3(k as f32 * 12.0, 60.0, 0.0)
}
/// Le armi di profilo: misura del riquadro, centro e lunghezza in metri del modello.
pub const GUNS: [(crate::sim::Arm, Vec2, (Vec3, f32)); 3] = [
    (crate::sim::Arm::Boiler, vec2(4.6, 2.6), (vec3(0.0, 0.0, -0.23), 1.15)),
    (crate::sim::Arm::Punch, vec2(3.4, 2.0), (vec3(0.0, -0.04, -0.20), 0.92)),
    (crate::sim::Arm::Scraper, vec2(4.8, 1.8), (vec3(0.0, 0.0, -0.56), 2.6)),
];
