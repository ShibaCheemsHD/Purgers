//! I segni dell'interfaccia, disegnati dal codice: elementi, pezzi dei miracoli, Piaghe, armi, luoghi.
//!
//! Ogni segno è una distanza dal bordo in un quadrato da -1 a 1, y in alto. Il contorno nero ha la stessa regola dei
//! modelli: più grosso in basso a destra. Il pieno è bianco, così a schermo prende il colore che serve.
use bevy::math::{Vec2, vec2};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Icon {
    // elementi
    Bolt,
    Salt,
    Fire,
    Water,
    Wind,
    Rock,
    Acid,
    Light,
    // pezzi
    Pillar,
    Ray,
    Rubble,
    Wire,
    Spill,
    Wall,
    Circle,
    Shield,
    Dive,
    Rush,
    Swap,
    // Piaghe
    Locusts,
    Tares,
    Stigmata,
    Crows,
    Blood,
    Goliath,
    Whale,
    // cose che si trovano
    Ring,
    Crate,
    Drop,
    // armi
    Boiler,
    Punch,
    Scraper,
    // luoghi
    Beast,
    Womb,
    Ossuary,
    Crypt,
    Lift,
    Site,
    Me,
    // nemici
    Flayed,
    Flea,
    Hoarder,
    Portal,
    // chi gioca
    Spare,
    Wing,
    // segni
    Check,
    Empty,
    MouseLeft,
    MouseRight,
    Clock,
}
impl Icon {
    pub const COUNT: usize = Icon::Clock as usize + 1;
}

fn disc(p: Vec2, c: Vec2, r: f32) -> f32 {
    p.distance(c) - r
}
fn hoop(p: Vec2, c: Vec2, r: f32, w: f32) -> f32 {
    (p.distance(c) - r).abs() - w
}
fn slab(p: Vec2, c: Vec2, h: Vec2) -> f32 {
    let q = (p - c).abs() - h;
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
}
/// Asta che si assottiglia da `ra` a `rb`.
fn rod(p: Vec2, a: Vec2, b: Vec2, ra: f32, rb: f32) -> f32 {
    let (q, d) = (p - a, b - a);
    let t = (q.dot(d) / d.length_squared()).clamp(0.0, 1.0);
    (q - d * t).length() - (ra + (rb - ra) * t)
}
fn poly(p: Vec2, v: &[(f32, f32)]) -> f32 {
    let at = |k: usize| vec2(v[k % v.len()].0, v[k % v.len()].1);
    let (mut d, mut s) = (f32::MAX, 1.0);
    for i in 0..v.len() {
        let (a, b) = (at(i + 1), at(i));
        let (e, w) = (b - a, p - a);
        d = d.min((w - e * (w.dot(e) / e.length_squared()).clamp(0.0, 1.0)).length());
        let c = [p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x];
        if c.iter().all(|x| *x) || c.iter().all(|x| !x) {
            s = -s;
        }
    }
    s * d
}
fn turn(p: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(-a).rotate(p)
}
/// Lo stesso segno ripetuto `n` volte in cerchio.
fn spin(p: Vec2, n: f32) -> Vec2 {
    let step = TAU / n;
    let a = p.y.atan2(p.x);
    turn(p, (a / step).round() * step)
}
fn all(d: &[f32]) -> f32 {
    d.iter().copied().fold(f32::MAX, f32::min)
}
fn cut(a: f32, b: f32) -> f32 {
    a.max(-b)
}
/// Una goccia: tonda sotto, a punta sopra.
fn tear(p: Vec2, c: Vec2, r: f32, high: f32) -> f32 {
    let q = p - c;
    if q.y <= 0.0 {
        return q.length() - r;
    }
    let t = (q.y / high).min(1.0);
    let wide = r * (1.0 - t).powf(0.72) * (1.0 + 0.35 * t);
    (q.x.abs() - wide) * 0.75 + (q.y - high).max(0.0)
}

/// Quanto dista il bordo, negativo dentro.
fn shape(i: Icon, p: Vec2) -> f32 {
    // disegnato un po' troppo largo per il suo quadrato
    let k = if i == Icon::Spill { 0.87 } else { 1.0 };
    k * outline(i, p / k)
}
fn outline(i: Icon, p: Vec2) -> f32 {
    let m = vec2(p.x.abs(), p.y);
    match i {
        Icon::Bolt => poly(
            p,
            &[(0.18, 0.88), (-0.50, -0.08), (-0.08, -0.08), (-0.26, -0.88), (0.52, 0.20), (0.08, 0.20), (0.46, 0.88)],
        ),
        Icon::Salt => {
            let hex = poly(p, &[(0.0, 0.82), (-0.70, 0.42), (-0.70, -0.42), (0.0, -0.82), (0.70, -0.42), (0.70, 0.42)]);
            let o = Vec2::ZERO;
            let ribs = all(&[
                rod(p, o, vec2(0.0, -0.9), 0.055, 0.055),
                rod(p, o, vec2(0.74, 0.44), 0.055, 0.055),
                rod(p, o, vec2(-0.74, 0.44), 0.055, 0.055),
            ]);
            cut(hex, ribs)
        }
        Icon::Fire => {
            let body = tear(p, vec2(0.0, -0.28), 0.56, 1.12);
            let side = tear(turn(p, 0.35), vec2(0.40, -0.10), 0.26, 0.70);
            cut(body.min(side), tear(p, vec2(0.05, -0.50), 0.22, 0.58))
        }
        Icon::Water => {
            let d = tear(p, vec2(0.0, -0.22), 0.58, 1.05);
            let shine = hoop(p, vec2(0.0, -0.22), 0.34, 0.05).max(p.x + 0.08).max(p.y + 0.14);
            cut(d, shine)
        }
        Icon::Wind => {
            let curl = |p: Vec2, y: f32, x: f32, r: f32, up: f32| {
                let c = vec2(x, y + r * up);
                let line = rod(p, vec2(-0.82, y), vec2(x, y), 0.05, 0.10);
                let q = p - c;
                let arc = hoop(p, c, r, 0.10).max(-(q.x + 0.5 * r * (1.0 - (q.y * up / r).max(0.0))) - r * 0.3);
                line.min(arc)
            };
            all(&[
                curl(p, 0.16, 0.22, 0.30, 1.0),
                curl(p, -0.16, 0.50, 0.24, -1.0),
                rod(p, vec2(-0.6, -0.48), vec2(-0.02, -0.48), 0.05, 0.09),
            ])
        }
        Icon::Rock => {
            let d =
                poly(p, &[(-0.30, 0.66), (-0.82, 0.02), (-0.62, -0.62), (0.40, -0.70), (0.84, -0.18), (0.46, 0.52)]);
            let cracks = all(&[
                rod(p, vec2(-0.30, 0.70), vec2(-0.06, 0.02), 0.05, 0.04),
                rod(p, vec2(-0.06, 0.02), vec2(-0.66, -0.12), 0.04, 0.05),
                rod(p, vec2(-0.06, 0.02), vec2(0.40, -0.74), 0.04, 0.05),
            ]);
            cut(d, cracks)
        }
        Icon::Acid => {
            let pool = slab(p, vec2(0.0, 0.52), vec2(0.78, 0.16)) - 0.06;
            let run = |x: f32, y: f32, r: f32| rod(p, vec2(x, 0.5), vec2(x, y), r * 0.72, r);
            all(&[
                pool,
                run(-0.52, -0.10, 0.17),
                run(0.02, -0.46, 0.21),
                run(0.54, 0.06, 0.16),
                disc(p, vec2(0.52, -0.52), 0.15),
            ])
        }
        Icon::Light => {
            let q = spin(p, 8.0);
            let long = if ((p.y.atan2(p.x) / (TAU / 8.0)).round() as i32) % 2 == 0 { 0.88 } else { 0.70 };
            all(&[disc(p, Vec2::ZERO, 0.32), rod(q, vec2(0.48, 0.0), vec2(long, 0.0), 0.085, 0.035)])
        }
        Icon::Pillar => {
            let beam = poly(p, &[(-0.20, 0.95), (-0.34, -0.42), (0.34, -0.42), (0.20, 0.95)]);
            let ring = hoop(vec2(p.x, (p.y + 0.50) * 2.4), Vec2::ZERO, 0.70, 0.13) * 0.55;
            beam.min(ring)
        }
        Icon::Ray => {
            let q = turn(p, 0.62);
            let beam = poly(q, &[(-0.98, 0.07), (0.95, 0.27), (0.95, -0.27), (-0.98, -0.07)]);
            let bars = all(&[
                rod(q, vec2(0.05, 0.45), vec2(0.60, 0.52), 0.05, 0.05),
                rod(q, vec2(0.05, -0.45), vec2(0.60, -0.52), 0.05, 0.05),
            ]);
            beam.min(bars)
        }
        Icon::Rubble => {
            let rock = |c: Vec2, s: f32, a: f32| {
                poly(turn(p - c, a) / s, &[(-0.5, 0.75), (-0.9, -0.2), (-0.1, -0.85), (0.85, -0.4), (0.6, 0.6)]) * s
            };
            all(&[
                rock(vec2(-0.38, 0.40), 0.42, 0.3),
                rock(vec2(0.46, 0.18), 0.34, 1.4),
                rock(vec2(0.0, -0.45), 0.44, 2.6),
            ])
        }
        Icon::Wire => {
            let peg = rod(m, vec2(0.72, 0.70), vec2(0.62, -0.80), 0.13, 0.05);
            let sag = |y: f32| {
                let t = (p.x / 0.68).clamp(-1.0, 1.0);
                vec2(p.x - t * 0.68, p.y - y + 0.13 * (1.0 - t * t)).length() - 0.055
            };
            all(&[peg, sag(0.42), sag(0.04)])
        }
        Icon::Spill => {
            let t = ((p.x + 0.85) / 1.7).clamp(0.0, 1.0);
            let mid = 0.38 * (t * 5.2).sin() * (1.0 - 0.3 * t);
            let run = (vec2(p.x - (t * 1.7 - 0.85), p.y - mid).length() - (0.10 + 0.20 * t)) * 0.72;
            run.min(disc(p, vec2(-0.30, -0.42), 0.11))
        }
        Icon::Wall => {
            let row = |y: f32, a: &[(f32, f32)]| {
                a.iter().map(|(x, w)| slab(p, vec2(*x, y), vec2(*w, 0.175))).fold(f32::MAX, f32::min)
            };
            all(&[
                row(0.48, &[(-0.42, 0.36), (0.42, 0.36)]),
                row(0.0, &[(-0.62, 0.16), (0.0, 0.36), (0.62, 0.16)]),
                row(-0.48, &[(-0.42, 0.36), (0.42, 0.36)]),
            ])
        }
        Icon::Circle => all(&[
            hoop(p, Vec2::ZERO, 0.74, 0.10),
            slab(p, Vec2::ZERO, vec2(0.13, 0.40)),
            slab(p, Vec2::ZERO, vec2(0.40, 0.13)),
        ]),
        Icon::Shield => {
            let side = disc(m, vec2(-0.42, 0.10), 1.10).max(p.y - 0.62).max(m.x - 0.66);
            let low = side.max(m.x * 0.85 - p.y - 0.95 + 0.12);
            cut(low, all(&[slab(p, vec2(0.0, 0.02), vec2(0.07, 0.42)), slab(p, vec2(0.0, 0.14), vec2(0.34, 0.07))]))
        }
        Icon::Dive => all(&[
            slab(p, vec2(0.0, 0.52), vec2(0.15, 0.40)),
            poly(p, &[(-0.46, 0.18), (0.0, -0.40), (0.46, 0.18)]),
            rod(m, vec2(0.36, -0.62), vec2(0.86, -0.42), 0.10, 0.05),
            rod(m, vec2(0.0, -0.76), vec2(0.30, -0.76), 0.08, 0.08),
        ]),
        Icon::Rush => {
            let v = |x: f32| rod(vec2(p.x - x, p.y.abs()), vec2(0.34, 0.0), vec2(-0.12, 0.56), 0.13, 0.10);
            all(&[v(0.44), v(-0.02), v(-0.48).max(-(p.x + 0.9))])
        }
        Icon::Swap => {
            let arrow = |p: Vec2| {
                let shaft = slab(p, vec2(-0.20, 0.34), vec2(0.52, 0.11));
                shaft.min(poly(p, &[(0.22, 0.72), (0.86, 0.34), (0.22, -0.04)]))
            };
            arrow(p).min(arrow(-p))
        }
        Icon::Locusts => {
            let body = rod(p, vec2(-0.55, -0.22), vec2(0.52, 0.20), 0.10, 0.20);
            let head = disc(p, vec2(0.66, 0.26), 0.20);
            let wing = rod(p, vec2(0.30, 0.34), vec2(-0.72, 0.42), 0.13, 0.04);
            let leg = all(&[
                rod(p, vec2(0.05, 0.0), vec2(-0.34, 0.12), 0.07, 0.07),
                rod(p, vec2(-0.10, -0.05), vec2(-0.30, -0.70), 0.08, 0.05),
                rod(p, vec2(0.34, 0.05), vec2(0.42, -0.55), 0.06, 0.04),
                rod(p, vec2(0.72, 0.42), vec2(0.90, 0.80), 0.05, 0.03),
            ]);
            all(&[body, head, wing, leg])
        }
        Icon::Tares => {
            let stem = rod(p, vec2(0.05, -0.85), vec2(-0.02, 0.60), 0.08, 0.05);
            let leaf = |a: Vec2, d: f32, s: f32| {
                let q = turn(p - a, d);
                (vec2(q.x - s, q.y.abs() + s * 0.62).length() - s * 1.18).max(-q.x)
            };
            all(&[
                stem,
                leaf(vec2(0.02, -0.38), 0.60, 0.36),
                leaf(vec2(0.0, -0.05), 2.55, 0.36),
                leaf(vec2(0.0, 0.30), 0.95, 0.30),
                leaf(vec2(-0.02, 0.45), 1.9, 0.26),
            ])
        }
        Icon::Stigmata => {
            let palm = slab(p, vec2(0.0, -0.32), vec2(0.36, 0.34)) - 0.10;
            let finger = |x: f32, y: f32| rod(p, vec2(x, -0.1), vec2(x * 1.12, y), 0.105, 0.095);
            let hand = all(&[
                palm,
                finger(-0.34, 0.52),
                finger(-0.11, 0.74),
                finger(0.12, 0.70),
                finger(0.35, 0.46),
                rod(p, vec2(-0.36, -0.42), vec2(-0.78, 0.02), 0.13, 0.09),
            ]);
            cut(hand, disc(p, vec2(0.0, -0.28), 0.17))
        }
        Icon::Crows => {
            let bird = |c: Vec2, s: f32| {
                let q = (p - c) / s;
                let n = vec2(q.x.abs(), q.y);
                let wing = poly(
                    n,
                    &[
                        (0.0, -0.18),
                        (0.55, 0.44),
                        (1.02, 0.18),
                        (0.70, 0.12),
                        (0.62, -0.12),
                        (0.34, -0.10),
                        (0.0, -0.52),
                    ],
                );
                wing.min(rod(q, vec2(0.0, 0.05), vec2(0.0, -0.42), 0.16, 0.07)) * s
            };
            all(&[bird(vec2(-0.18, 0.22), 0.76), bird(vec2(0.52, -0.52), 0.40)])
        }
        Icon::Blood => {
            let d = tear(p, vec2(0.0, -0.22), 0.58, 1.05);
            let beat = all(&[
                rod(p, vec2(-0.8, -0.24), vec2(-0.20, -0.24), 0.05, 0.05),
                rod(p, vec2(-0.20, -0.24), vec2(-0.05, 0.10), 0.05, 0.05),
                rod(p, vec2(-0.05, 0.10), vec2(0.12, -0.52), 0.05, 0.05),
                rod(p, vec2(0.12, -0.52), vec2(0.24, -0.24), 0.05, 0.05),
                rod(p, vec2(0.24, -0.24), vec2(0.8, -0.24), 0.05, 0.05),
            ]);
            cut(d, beat)
        }
        Icon::Goliath => {
            let man = |c: Vec2, s: f32| {
                let q = (p - c) / s;
                let n = vec2(q.x.abs(), q.y);
                all(&[
                    disc(q, vec2(0.0, 0.74), 0.20),
                    poly(
                        n,
                        &[
                            (-0.1, 0.48),
                            (0.48, 0.44),
                            (0.56, -0.12),
                            (0.38, -0.12),
                            (0.32, 0.12),
                            (0.28, -0.90),
                            (0.06, -0.90),
                            (0.04, -0.30),
                            (-0.1, -0.30),
                        ],
                    ),
                ]) * s
            };
            man(vec2(0.18, 0.0), 0.95).min(man(vec2(-0.68, -0.58), 0.34))
        }
        Icon::Beast => {
            // di profilo: il dorso con gli spuntoni, il muso basso, tre zampe a colonna
            let back = disc((p - vec2(0.12, 0.16)) / vec2(1.45, 1.0), Vec2::ZERO, 0.42);
            let leg = |x: f32| rod(p, vec2(x, 0.1), vec2(x - 0.05, -0.68), 0.15, 0.12);
            let spike = |x: f32, y: f32| rod(p, vec2(x, y), vec2(x + 0.10, y + 0.34), 0.10, 0.015);
            all(&[
                back,
                rod(p, vec2(-0.35, 0.12), vec2(-0.86, -0.22), 0.26, 0.13),
                rod(p, vec2(0.55, 0.05), vec2(0.96, -0.40), 0.20, 0.03),
                leg(-0.28),
                leg(0.14),
                leg(0.52),
                spike(-0.24, 0.46),
                spike(0.06, 0.54),
                spike(0.36, 0.48),
            ])
        }
        Icon::Whale => {
            // due file di denti che si chiudono
            let jaw = |p: Vec2| {
                let arc = hoop(p, vec2(0.0, 0.0), 0.72, 0.15).max(0.06 - p.y);
                let tooth = |a: f32| {
                    let q = turn(p, a);
                    poly(q, &[(0.62, 0.15), (0.34, 0.0), (0.62, -0.15)])
                };
                all(&[arc, tooth(0.42), tooth(1.0), tooth(PI * 0.5), tooth(PI - 1.0), tooth(PI - 0.42)])
            };
            jaw(p).min(jaw(-p))
        }
        Icon::Empty => {
            let q = spin(p, 10.0);
            hoop(p, Vec2::ZERO, 0.62, 0.07).max(q.y.abs() - 0.12)
        }
        // gli altri sono intagliati: vedi `CARVED`
        _ => f32::MAX,
    }
}

/// Il segno in pixel RGBA, `n` per lato: bianco pieno, contorno nero spostato in basso a destra.
pub fn raster(i: Icon, n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n * n * 4);
    // un po' di margine per il contorno
    let px = 2.0 * 1.13 / n as f32;
    for y in 0..n {
        for x in 0..n {
            let p = vec2(x as f32 + 0.5, n as f32 - y as f32 - 0.5) * px - 1.13;
            // la mano non è un compasso
            let p = p + 0.022 * vec2((p.y * 7.0 + p.x * 3.0).sin(), (p.x * 8.0 - p.y * 4.0 + 1.0).sin());
            let on = |d: f32| (0.5 - d / px).clamp(0.0, 1.0);
            let d = shape(i, p);
            let fill = on(d);
            let ink = on(d.min(shape(i, p - vec2(0.045, -0.055))) - 0.075);
            let a = fill.max(ink);
            let v = if a > 0.0 { fill / a } else { 0.0 };
            out.extend([(v * 255.0) as u8, (v * 255.0) as u8, (v * 255.0) as u8, (a * 255.0) as u8]);
        }
    }
    out
}

/// Tutti i segni, nell'ordine in cui stanno nell'immagine.
pub const WOOD: &[u8] = include_bytes!("../../assets/icone.png");
pub fn every() -> impl Iterator<Item = Icon> {
    TABLE.into_iter()
}
const TABLE: [Icon; Icon::COUNT] = {
    use Icon::*;
    [
        Bolt, Salt, Fire, Water, Wind, Rock, Acid, Light, Pillar, Ray, Rubble, Wire, Spill, Wall, Circle, Shield, Dive,
        Rush, Swap, Locusts, Tares, Stigmata, Crows, Blood, Goliath, Whale, Ring, Crate, Drop, Boiler, Punch, Scraper,
        Beast, Womb, Ossuary, Crypt, Lift, Site, Me, Flayed, Flea, Hoarder, Portal, Spare, Wing, Check, Empty, MouseLeft,
        MouseRight, Clock,
    ]
};
/// Quelli intagliati a mano in `tools/icone.py`, nell'ordine in cui stanno in `assets/icone.png`.
const CARVED: [Icon; 22] = {
    use Icon::*;
    [
        Ring, Crate, Drop, Boiler, Punch, Scraper, Womb, Ossuary, Crypt, Lift, Site, Me, Flayed, Flea, Hoarder, Portal,
        Spare, Wing, Check, MouseLeft, MouseRight, Clock,
    ]
};
/// I tre modi di stampare un segno.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// Chiaro, col contorno nero: sta su qualunque fondo.
    Rimmed,
    /// Scuro sullo smalto: solo inchiostro, i tagli lasciano vedere sotto.
    Bare,
    /// Come `Bare`, con le ombre a tratti: da grande.
    Shaded,
}
/// Un segno pronto: RGBA, e il lato in punti. `wood` è `assets/icone.png` aperta, coi suoi punti RGBA e la larghezza.
pub fn printed(i: Icon, how: Ink, (wood, wide): (&[u8], u32)) -> (Vec<u8>, u32) {
    let Some(k) = CARVED.iter().position(|c| *c == i) else {
        let mut v = raster(i, 96);
        if how != Ink::Rimmed {
            for c in v.chunks_mut(4) {
                c[3] = (c[0] as u32 * c[3] as u32 / 255) as u8;
                (c[0], c[1], c[2]) = (255, 255, 255);
            }
        }
        return (v, 96);
    };
    let n = wide / CARVED.len() as u32;
    let row = if how == Ink::Shaded { 0 } else { n };
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let at = (((row + y) * wide + k as u32 * n + x) * 4) as usize;
            let (fill, rim) = (wood[at], wood[at + 1]);
            let a = if how == Ink::Rimmed { rim.max(fill) } else { fill };
            let v = if how != Ink::Rimmed { 255 } else { (fill as u32 * 255 / a.max(1) as u32) as u8 };
            out.extend([v, v, v, a]);
        }
    }
    (out, n)
}

#[test]
fn ogni_segno_si_vede_e_sta_nel_suo_quadrato() {
    let (wood, wide) = super::ui::open(WOOD);
    for (k, i) in every().enumerate() {
        assert_eq!(k, i as usize, "{i:?} fuori posto nella tabella");
        let (v, n) = printed(i, Ink::Rimmed, (&wood, wide));
        let n = n as usize;
        let a = |x: usize, y: usize| v[(y * n + x) * 4 + 3];
        let full = v.chunks(4).filter(|c| c[0] > 128 && c[3] > 128).count();
        assert!(full > n * n / 20, "{i:?} quasi vuoto: {full}");
        assert!((0..n).all(|k| a(k, 0) < 200 && a(0, k) < 200), "{i:?} tocca il bordo");
    }
}
