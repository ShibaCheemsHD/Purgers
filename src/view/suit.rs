//! Il Paramento: un colosso in armatura con la pianeta da prete tagliata come un gilet da cantiere, sei ali di lame
//! e, dove ci sarebbe la testa, un occhio in mezzo alle ruote. Dentro la corazza non c'è un corpo: c'è luce. Ogni pezzo ha l'origine nella sua giuntura; le pose sono in `angel.rs`.
use super::angel::Limb::{self, *};
use crate::sim::model::{add, band, blend, both, bx, cap, disc, ell, folds, groove, hoop, tube};
use crate::sim::voxel::{Grid, mat};
use bevy::prelude::*;

type Shape = (u8, f32);
const NONE: Shape = (mat::AIR, 9.0);

fn mir(p: Vec3) -> Vec3 {
    vec3(p.x.abs(), p.y, p.z)
}
/// Lastra che segue una forma: va da `a` a `b` fuori dalla superficie.
fn shell(d: f32, a: f32, b: f32) -> f32 {
    both(d - b, a - d)
}
/// Fila di rivetti su una superficie `d`: lungo la linea dove `s` vale zero, uno ogni `gap` di `along`.
fn rivets(d: f32, s: f32, along: f32, gap: f32, r: f32) -> f32 {
    let u = along - (along / gap).round() * gap;
    vec3(d, s, u).length() - r
}
/// Occhio incassato in una palpebra di metallo, centro `c`, rivolto verso `n`, mezza larghezza `r`.
fn eye(mut o: Shape, p: Vec3, c: Vec3, n: Vec3, r: f32) -> Shape {
    let q = p - c;
    if q.length() > r * 2.6 {
        return o;
    }
    let side = Vec3::Y.cross(n).normalize_or(Vec3::X);
    let e = vec3(q.dot(side), q.dot(n.cross(side)), q.dot(n));
    // mandorla: due archi che si toccano agli angoli
    let slit = e.y.abs() - r * 0.62 * (1.0 - (e.x / (r * 1.12)).powi(2)).max(-0.5);
    let lid = both(ell(e, Vec3::ZERO, vec3(r * 1.42, r * 1.05, r * 0.72)), -e.z - r * 0.5);
    o = add(o, mat::STEEL, lid.max(-slit * 0.8));
    if slit < 0.0 && lid < 0.02 {
        let ball = e.length() - r * 0.60;
        let l = e.xy().length();
        let m = if l < r * 0.17 {
            mat::DARK
        } else if l < r * 0.40 {
            mat::VISOR
        } else {
            mat::TAPE
        };
        o = (if ball < 0.0 { m } else { mat::AIR }, ball.max(slit * 0.8).max(-0.02));
    }
    o
}

/// Il corpo sotto la corazza: petto enorme, vita stretta.
fn trunk(p: Vec3) -> f32 {
    let chest = ell(p, vec3(0.0, 0.31, 0.0), vec3(0.330, 0.265, 0.235));
    let yoke = cap(p, vec3(-0.25, 0.43, 0.01), vec3(0.25, 0.43, 0.01), 0.140, 0.140);
    let belly = ell(p, vec3(0.0, 0.05, -0.005), vec3(0.225, 0.20, 0.185));
    let hip = ell(p, vec3(0.0, -0.11, 0.0), vec3(0.255, 0.135, 0.190));
    blend(blend(blend(chest, yoke, 0.09), belly, 0.09), hip, 0.06)
}

fn body(p: Vec3) -> Shape {
    let q = mir(p);
    let a = p.z.atan2(p.x);
    let t = trunk(p);
    let front = p.z < 0.0;
    // sottotuta a soffietto
    let mut o = add(NONE, mat::FIRE, t - folds(p.y, 0.04, 0.13, 62.0, 0.0, 0.012));
    // corazza del petto: due piastroni, orlo in rilievo, rivetti
    let low = p.y - 0.135 - 0.10 * (q.x / 0.30).powi(2);
    let hole = vec2(q.x - 0.415, p.y - 0.43).length() - 0.125;
    let plate = both(both(shell(t, -0.01, 0.034), -low), -hole);
    o = add(o, mat::ARMOR, plate + groove(q.x - 0.235, 0.007, 0.008).max(groove(p.y - 0.285, 0.006, 0.006)));
    o = add(o, mat::STEEL, both(both(shell(t, 0.0, 0.046), low.abs() - 0.016), -hole));
    o = add(o, mat::STEEL, both(shell(t, 0.0, 0.044), hole.abs() - 0.013));
    o = add(o, mat::STEEL, rivets(t - 0.046, low, a, 0.24, 0.0125).max(0.17 - q.x));
    // costole sul fianco, e i cavi che le tengono
    for k in 0..3 {
        let y = 0.085 - 0.062 * k as f32;
        let rib = both(both(shell(t, 0.0, 0.026), (p.y - y - 0.03 * (q.x / 0.2)).abs() - 0.021), 0.115 - q.x);
        o = add(o, mat::ARMOR, rib);
    }
    let cable = tube(q, vec3(0.150, 0.18, -0.19), vec3(0.285, 0.06, -0.20), vec3(0.195, -0.06, -0.15), 0.015, 0.015).0;
    o = add(o, mat::DARK, cable - 0.003 * (p.y * 330.0).sin());
    // gorgiera: un colletto di ferro alto dietro, da cui esce la fiamma
    let r = vec2(p.x, (p.z + 0.02) * 0.98).length();
    let top = 0.585 + 0.30 * (p.z + 0.02);
    let wall = (r - 0.192 - 0.35 * (p.y - 0.47)) * 0.94;
    let ring = both(both(wall.abs() - 0.017, p.y - top), 0.40 - p.y);
    o = add(o, mat::ARMOR, ring + groove(p.y - top + 0.055, 0.006, 0.007));
    o = add(o, mat::STEEL, both(wall.abs() - 0.024, (p.y - top).abs() - 0.012));
    o = add(o, mat::STEEL, rivets(wall - 0.018, p.y - top + 0.032, a, 0.31, 0.011));
    // pianeta: due teli rigidi, davanti e dietro, larghi sulle spalle e stretti in vita
    let wide =
        0.150 + 0.085 * ((p.y - 0.20) / 0.25).clamp(0.0, 1.0).powi(2) + 0.02 * ((0.10 - p.y) / 0.2).clamp(0.0, 1.0);
    let frame = both(both(q.x - wide, -0.035 - p.y), p.y - 0.60);
    let cloth = both(shell(t, 0.020, 0.056), frame)
        + 0.004 * (p.y * 31.0 + p.x * 9.0).sin() * ((0.14 - p.y) / 0.1).clamp(0.0, 1.0);
    o = add(o, mat::SUIT, cloth);
    let hem = both(shell(t, 0.010, 0.064), both((q.x - wide + 0.004).abs() - 0.013, both(-0.035 - p.y, p.y - 0.60)));
    o = add(o, mat::LEATHER, hem);
    // impuntura accanto al bordo
    o = add(o, mat::LEATHER, rivets(t - 0.056, q.x - wide + 0.034, p.y, 0.026, 0.0065).max(-0.02 - p.y));
    // croce forcata riflettente: un palo e due bracci che salgono alle spalle
    let at = if front { 0.235 } else { 0.300 };
    let fork = both((q.x * 0.80 - (p.y - at) * 0.60).abs() - 0.022, at - p.y);
    let sign = fork.min(both(q.x - 0.025, p.y - at - 0.02));
    let sign = both(sign, both(q.x - wide + 0.022, both(-0.03 - p.y, p.y - 0.60)));
    o = add(o, mat::TAPE, both(shell(t, 0.03, 0.062), sign));
    // davanti un occhio fisso; dietro, all'incrocio della croce, la palpebra dell'occhio che si muove (`Eye`)
    o = add(o, mat::STEEL, disc(p, vec3(0.0, 0.235, -0.285), Vec3::Z, 0.088, 0.020, 0.008));
    o = eye(o, p, vec3(0.0, 0.235, -0.303), Vec3::NEG_Z, 0.062);
    let e = p - SOCKET;
    let slit = e.y.abs() - 0.056 * (1.0 - (e.x / 0.098).powi(2)).max(-0.5);
    let lid = ell(e, vec3(0.0, 0.0, -0.004), vec3(0.122, 0.090, 0.050));
    o = add(o, mat::STEEL, lid.max(-slit * 0.8));
    o = add(o, mat::STEEL, both(hoop(e, Vec3::ZERO, Vec3::Z, 0.100, 0.016), -e.z - 0.03));
    if slit < 0.0 && lid < 0.0 {
        o = (mat::DARK, (e.z + 0.030).max(slit * 0.8));
        if o.1 >= 0.0 {
            o.0 = mat::AIR;
        }
    }
    // rotaie sulla schiena: ognuna porta i cardini di tre ali
    let rail = bx(q, vec3(0.205, 0.265, 0.235), vec3(0.034, 0.255, 0.050), 0.014);
    o = add(o, mat::STEEL, rail + groove(q.x - 0.205, 0.008, 0.008));
    for y in [0.10, 0.20, 0.32] {
        o = add(o, mat::STEEL, vec3(q.x - 0.205, p.y - y, p.z - 0.285).length() - 0.013);
    }
    for (hub, w) in [(CREST, 0.030), (WING, 0.038), (HEM, 0.030)] {
        let root = vec3(0.205, hub.y.clamp(0.03, 0.50), 0.235);
        o = add(o, mat::DARK, cap(q, root, hub, w + 0.004, w));
        o = add(o, mat::STEEL, disc(q, hub, Vec3::Z, w + 0.014, 0.020, 0.006));
    }
    // cinturone, fibbia con la croce, tasche, moschettone con le chiavi
    let belt = band(t, p.y + 0.075, 0.040, 0.030);
    o = add(o, mat::LEATHER, belt + groove(p.y + 0.075, 0.006, 0.007));
    o = add(o, mat::STEEL, rivets(t - 0.030, (p.y + 0.075).abs() - 0.024, a, 0.20, 0.009));
    let b = vec3(0.0, -0.075, -0.222);
    o = add(o, mat::STEEL, bx(p, b, vec3(0.070, 0.055, 0.024), 0.012));
    o = add(o, mat::DARK, bx(p, b - Vec3::Z * 0.016, vec3(0.056, 0.041, 0.012), 0.006));
    let cross =
        bx(p, b, vec3(0.011, 0.034, 0.034), 0.004).min(bx(p, b + Vec3::Y * 0.008, vec3(0.030, 0.010, 0.034), 0.004));
    o = add(o, mat::TAPE, cross);
    for (x, z, w, turn) in [(0.150, -0.185, 0.044, 0.45), (0.262, -0.055, 0.042, 1.25)] {
        let e = Quat::from_rotation_y(turn) * (q - vec3(x, -0.105, z));
        o = add(o, mat::LEATHER, bx(e, Vec3::ZERO, vec3(w, 0.058, 0.036), 0.013));
        o = add(o, mat::LEATHER, bx(e, vec3(0.0, 0.034, -0.004), vec3(w + 0.006, 0.026, 0.040), 0.011));
        o = add(o, mat::STEEL, e.distance(vec3(0.0, 0.020, -0.043)) - 0.012);
    }
    // piastre sui fianchi, a scalare
    for (k, y) in [-0.120, -0.185].into_iter().enumerate() {
        let k = k as f32;
        let e = Quat::from_rotation_z(-0.20 - 0.06 * k) * (q - vec3(0.268 + 0.012 * k, y, 0.045));
        let d = bx(e, Vec3::ZERO, vec3(0.018, 0.052, 0.098 - 0.012 * k), 0.012);
        o = add(o, mat::ARMOR, d + groove(e.y + 0.034, 0.005, 0.006));
        o = add(o, mat::STEEL, vec3(e.x - 0.018, e.y - 0.022, e.z.abs() - 0.066).length() - 0.011);
    }
    o
}
/// Centro dell'occhio sulla schiena.
pub const SOCKET: Vec3 = vec3(0.0, 0.300, 0.292);
/// Cardini delle tre ali di destra, sul busto.
pub const CREST: Vec3 = vec3(0.250, 0.525, 0.300);
pub const WING: Vec3 = vec3(0.235, 0.400, 0.330);
pub const HEM: Vec3 = vec3(0.215, 0.040, 0.300);

/// Il globo dell'occhio dietro: guarda +z.
fn ball(p: Vec3) -> Shape {
    let d = p.length() - 0.060;
    let l = p.xy().length();
    // iride a raggi, pupilla verticale
    let ray = 0.003 * (p.y.atan2(p.x) * 9.0).sin();
    let pupil = (p.xy() / vec2(0.55, 1.35)).length();
    let m = if p.z < 0.0 || l > 0.040 + ray {
        mat::TAPE
    } else if pupil < 0.0155 || l > 0.035 + ray {
        mat::DARK
    } else {
        mat::VISOR
    };
    add(NONE, m, d)
}

/// Al posto della testa: un globo corazzato "pieno d'occhi davanti e dietro". L'occhio grande guarda -z, la pupilla è una croce.
fn head(p: Vec3) -> Shape {
    const R: f32 = 0.172;
    let d = p.length() - R;
    // spicchi di corazza, separati da fessure da cui esce la luce
    let a = p.x.atan2(p.y);
    let l = p.xy().length();
    let sector = (a * 4.0 / std::f32::consts::PI).rem_euclid(1.0) - 0.5;
    let seam = (0.5 - sector.abs()) * l * std::f32::consts::PI / 4.0;
    let belt = (p.z - 0.030).abs();
    let mut o = add(NONE, mat::FIRE, d + 0.020);
    o = add(o, mat::ARMOR, both(shell(d, -0.03, 0.0), (0.010 - seam).max(0.012 - belt)));
    o = add(o, mat::STEEL, both(shell(d, -0.03, 0.008), ((p.z - 0.030).abs() - 0.024).max(0.012 - belt)));
    // l'occhio grande: palpebre spesse, sclera, iride a raggi
    let slit = p.y.abs() - 0.098 * (1.0 - (p.x / 0.142).powi(2)).max(-0.4);
    let front = p.z < 0.0;
    if front {
        o = add(o, mat::STEEL, both(shell(d, -0.03, 0.022), (slit - 0.012).abs() - 0.016));
        if slit < 0.0 {
            let turn = p.y.atan2(p.x);
            let ray = 0.005 * (turn * 11.0).sin();
            let cross = (p.x.abs() - 0.011).max(p.y.abs() - 0.056).min((p.y.abs() - 0.010).max(p.x.abs() - 0.036));
            let m = if cross < 0.0 {
                mat::DARK
            } else if l < 0.068 + ray {
                mat::VISOR
            } else if l < 0.076 + ray {
                mat::DARK
            } else {
                mat::TAPE
            };
            // l'iride sporge un poco, come una lente
            let bulge = 0.010 * (1.0 - (l / 0.080).powi(2)).max(0.0);
            let ball = d + 0.012 - bulge;
            o = (if ball < 0.0 { m } else { mat::AIR }, ball.max(slit * 0.8).max(-0.02));
        }
    }
    // gli altri occhi: uno grande dietro, che chi gioca vede sempre, e una corona attorno
    o = eye(o, p, Vec3::Z * (R - 0.004), Vec3::Z, 0.074);
    for k in 0..8 {
        let b = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
        let n = vec3(b.sin() * 0.86, b.cos() * 0.86, 0.51).normalize();
        o = eye(o, p, n * (R - 0.002), n, 0.036);
    }
    o
}
/// Il fuoco che esce dal collo vuoto. Si allunga verso l'alto; in `angel.rs` tremola.
fn flame(p: Vec3) -> Shape {
    let u = (p.y / 0.32).clamp(0.0, 1.0);
    let twist = Vec2::from_angle(u * 2.4).rotate(p.xz());
    let r = twist.length();
    let tongue = 1.0 + 0.24 * (twist.y.atan2(twist.x) * 5.0).sin() * u.sqrt();
    let wide = 0.150 * (1.0 - u).powf(0.55) * tongue;
    let d = ((r - wide) * 0.6).max(-0.05 - p.y).max(p.y - 0.32);
    add(NONE, mat::FIRE, d)
}

/// Occhio, aureola e ruote sono disegnati grandi e rimpiccioliti tutti insieme di questo fattore.
const CROWN: f32 = 0.66;
const HOOP: f32 = 0.255;
/// Raggio dell'aureola in testa.
pub const RIM: f32 = HOOP * CROWN;
fn halo(p: Vec3) -> Shape {
    // aureola-caricatore: quattro cartucce montate sull'anello
    let mut o = add(NONE, mat::HALO, hoop(p, Vec3::ZERO, Vec3::Y, HOOP, 0.017));
    let a = p.z.atan2(p.x);
    let st = std::f32::consts::FRAC_PI_2;
    let b = a - ((a / st - 0.5).round() + 0.5) * st;
    let l = p.xz().length();
    let e = vec3(l * b.cos() - HOOP, p.y, l * b.sin());
    o = add(o, mat::STEEL, bx(e, Vec3::ZERO, vec3(0.030, 0.030, 0.050), 0.009));
    o = add(o, mat::STEEL, bx(e, vec3(0.0, 0.0, 0.0), vec3(0.035, 0.035, 0.014), 0.008));
    add(o, mat::DARK, cap(e, vec3(0.026, 0.0, -0.032), vec3(0.026, 0.0, 0.032), 0.020, 0.020))
}
/// Le ruote attorno all'aureola: "una ruota in mezzo a un'altra ruota", coi cerchioni pieni d'occhi. `r` raggio, `n` occhi.
fn wheel(p: Vec3, r: f32, n: f32, size: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let l = p.xz().length();
    let rim = both((l - r).abs() - 0.014, p.y.abs() - 0.047);
    let mut o = add(NONE, mat::STEEL, rim + groove(p.y.abs() - 0.034, 0.005, 0.006));
    let st = std::f32::consts::TAU / n;
    let k = (a / st).round() * st;
    let out = vec3(k.cos(), 0.0, k.sin());
    // un occhio fuori e uno dentro, schiena contro schiena
    o = eye(o, p, out * (r + 0.006), out, size);
    o = eye(o, p, out * (r - 0.006), -out, size * 0.8);
    let b = a - ((a / st - 0.5).round() + 0.5) * st;
    add(o, mat::ARMOR, bx(vec3(l * b.cos() - r, p.y, l * b.sin()), Vec3::ZERO, vec3(0.021, 0.054, 0.012), 0.005))
}

/// Coda del telo, appesa sotto il cinturone, con la croce e una riga di scrittura sull'orlo.
fn tail(p: Vec3) -> Shape {
    let q = mir(p);
    let u = (-p.y / 0.52).clamp(0.0, 1.0);
    let w = 0.150 + 0.050 * u;
    let wave = 0.012 * (p.x * 24.0).sin() * u;
    let z = p.z - 0.03 * u * u + 0.32 * p.x * p.x - wave;
    let hem = 0.040 * (q.x / w - 0.5).abs() + 0.006 * (p.x * 60.0).sin();
    let sheet = bx(vec3(p.x, p.y, z), vec3(0.0, -0.265, 0.0), vec3(w, 0.265, 0.013), 0.008);
    let d = both(sheet, -(p.y + 0.520 - hem));
    let mut o = add(NONE, mat::SUIT, d);
    o = add(o, mat::LEATHER, both(d - 0.007, (q.x - w).abs() - 0.014));
    o = add(o, mat::LEATHER, rivets(z.abs() - 0.013, q.x - w + 0.030, p.y, 0.026, 0.0065).max(d - 0.008));
    o = add(o, mat::TAPE, both(d - 0.006, both(q.x - 0.025, p.y + 0.02)));
    let bar = both(d - 0.006, both((p.y + 0.405).abs() - 0.036, q.x - w + 0.018));
    // due righe di caratteri: aste, pance, spazi
    let ink = |y: f32, seed: f32| {
        let c = p.x * 62.0 + seed;
        let f = c.rem_euclid(1.0) - 0.5;
        let g = ((c.floor() * 12.99 + seed).sin() * 437.6).rem_euclid(1.0);
        let v = (p.y - y) / 0.011;
        g > 0.16 && v.abs() < 1.0 && (f.abs() - 0.10 < 0.0 || ((v - (g - 0.5) * 1.6).abs() < 0.34 && f.abs() < 0.40))
    };
    let word = ink(-0.391, 3.0) || ink(-0.420, 8.0);
    o = add(o, if word && q.x < w - 0.030 { mat::DARK } else { mat::TAPE }, bar);
    // gancio in alto e pesi di piombo in basso
    o = add(o, mat::STEEL, bx(p, vec3(0.0, -0.004, 0.0), vec3(0.120, 0.016, 0.022), 0.008));
    let c = vec3((p.x / 0.09).round().clamp(-2.0, 2.0) * 0.09, -0.515 + hem, 0.03 - 0.32 * p.x * p.x + wave);
    add(o, mat::STEEL, cap(p, c + Vec3::Y * 0.010, c - Vec3::Y * 0.018, 0.013, 0.016))
}

fn upper(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let sl = blend(p.length() - 0.108, cap(p, Vec3::ZERO, vec3(0.0, -0.29, 0.0), 0.092, 0.076), 0.03);
    let mut o = add(NONE, mat::FIRE, sl - folds(p.y, -0.235, 0.09, 78.0, 0.0, 0.010));
    // manicotto corazzato sotto lo spallaccio
    let cuff = both(shell(sl, 0.0, 0.022), (p.y + 0.165).abs() - 0.048);
    o = add(o, mat::ARMOR, cuff);
    o = add(o, mat::STEEL, both(shell(sl, 0.0, 0.029), (p.y + 0.210).abs() - 0.010));
    // spallaccio: una cupola enorme, due lame sotto, orlo spesso imbullonato
    let c = vec3(0.045, -0.015, 0.0);
    for (g, low) in [(-0.026, -0.205), (-0.013, -0.150)] {
        let d = ell(q, c, vec3(0.185, 0.215, 0.205) + g);
        let cut = low - p.y + q.x * 0.25;
        o = add(o, mat::ARMOR, both(both(shell(d, -0.020, 0.0), cut), -0.075 - q.x));
        o = add(o, mat::STEEL, both(both(shell(d, -0.018, 0.006), cut.abs() - 0.007), -0.075 - q.x));
    }
    let d = ell(q, c, vec3(0.185, 0.215, 0.205));
    let cut = -0.085 - p.y + q.x * 0.25;
    let inner = -0.090 - q.x;
    let dome = both(both(shell(d, -0.030, 0.0), cut), inner);
    let n = (q - c).normalize_or(Vec3::Y);
    let gaze = vec3(0.80, 0.10, 0.60).normalize();
    let around = n.dot(gaze).clamp(-1.0, 1.0).acos();
    if s > 0.0 {
        // spalla destra, quella che chi gioca ha sempre davanti: un occhio coi raggi incisi
        let up = gaze.cross(Vec3::Y).normalize();
        let turn = n.dot(up).atan2(n.dot(up.cross(gaze)));
        let ray = (turn * 6.0).sin().abs() * around * 0.10;
        let cutin = if (0.74..1.05).contains(&around) { groove(ray, 0.008, 0.007) } else { 0.0 };
        o = add(o, mat::ARMOR, dome + cutin);
        o = eye(o, q, c + gaze * 0.184, gaze, 0.098);
    } else {
        // sinistra: arancio come il telo, con la croce della compagnia
        o = add(o, mat::SUIT, dome);
        let e = Quat::from_rotation_arc(vec3(0.86, 0.36, 0.36).normalize(), Vec3::Z) * (q - c);
        let sign = both(e.x.abs() - 0.021, e.y.abs() - 0.105).min(both((e.y - 0.030).abs() - 0.021, e.x.abs() - 0.070));
        o = add(o, mat::TAPE, both(both(shell(d, -0.01, 0.008), sign), -e.z));
    }
    let edge = both(both(shell(d, -0.028, 0.013), (cut + 0.018).abs() - 0.020), inner);
    o = add(o, mat::STEEL, edge);
    o = add(o, mat::STEEL, both(both(shell(d, -0.028, 0.013), (inner + 0.012).abs() - 0.014), cut));
    let turn = p.z.atan2(q.x);
    add(o, mat::STEEL, rivets(d - 0.013, cut + 0.018, turn, 0.30, 0.0125).max(-0.05 - q.x))
}

fn fore(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let sl = cap(p, Vec3::ZERO, vec3(0.0, -0.12, 0.0), 0.080, 0.080);
    let mut o = add(NONE, mat::FIRE, sl - folds(p.y, 0.0, 0.07, 80.0, 0.0, 0.009));
    // gomito: una coppa con lo sperone
    let cop = ell(p, vec3(0.0, 0.0, 0.040), vec3(0.074, 0.078, 0.070));
    o = add(o, mat::ARMOR, both(shell(cop, -0.03, 0.0), 0.030 - p.z));
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.0, 0.10), vec3(0.0, 0.022, 0.150), 0.022, 0.006));
    // bracciale: corazza tutta attorno, svasata al gomito, a due gusci stretti da fibbie
    let arm = cap(p, vec3(0.0, -0.070, 0.0), vec3(0.0, -0.265, 0.0), 0.108, 0.072);
    let arm = both(both(arm, p.y + 0.068), -0.262 - p.y);
    o = add(o, mat::ARMOR, arm + groove(q.z, 0.006, 0.007));
    o = add(o, mat::STEEL, both(shell(arm, -0.02, 0.008), (p.y + 0.080).abs() - 0.012));
    o = add(o, mat::STEEL, both(shell(arm, -0.02, 0.009), (p.y + 0.250).abs() - 0.013));
    o = add(o, mat::STEEL, rivets(arm - 0.004, p.y + 0.104, a, 0.523, 0.011));
    o = add(o, mat::LEATHER, band(arm, p.y + 0.175, 0.013, 0.008));
    o = add(o, mat::STEEL, bx(p, vec3(0.0, -0.175, -0.096), vec3(0.020, 0.019, 0.012), 0.005));
    // piastra in rilievo sul dorso, con le alette di sfogo
    let pl = both(shell(arm, 0.0, 0.022), both((p.y + 0.160).abs() - 0.066, q.z.abs() - 0.040).max(0.02 - q.x));
    let vent = if (p.y + 0.160).abs() < 0.044 { groove((p.y.abs() % 0.022) - 0.011, 0.006, 0.010) } else { 0.0 };
    add(o, mat::SUIT, pl + vent)
}

/// Mano chiusa attorno a un'impugnatura che le corre dentro lungo z, a y = -0,090. `s` = da che parte sta il palmo.
fn hand(p: Vec3, s: f32) -> Shape {
    const BIG: f32 = 1.20;
    let q = vec3(p.x * s, p.y, p.z) / BIG;
    let palm = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.014, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.036, -0.062, 0.004), vec3(0.021, 0.042, 0.050), 0.018),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, palm);
    for k in 0..4 {
        let z = -0.039 + 0.028 * k as f32;
        let long = [0.0, 0.004, 0.003, -0.004][k];
        let (a, b) = (vec3(0.038, -0.088, z), vec3(0.036, -0.136 - long, z));
        let c = vec3(-0.012, -0.122 - long, z);
        o = add(o, mat::LEATHER, tube(q, a, b, c, 0.0165, 0.0155).0);
        o = add(o, mat::LEATHER, cap(q, c, vec3(-0.038, -0.082, z), 0.0155, 0.0140));
        // dita corazzate, falange per falange
        o = add(o, mat::STEEL, bx(q, vec3(0.048, -0.106, z), vec3(0.010, 0.013, 0.0115), 0.004));
        o = add(o, mat::STEEL, bx(q, vec3(0.022, -0.146 - long, z), vec3(0.015, 0.008, 0.0115), 0.004));
    }
    // dorso: una piastra con le nocche
    o = add(
        o,
        mat::ARMOR,
        bx(q, vec3(0.054, -0.055, 0.003), vec3(0.011, 0.034, 0.050), 0.008) + groove(q.y + 0.040, 0.004, 0.005),
    );
    for k in 0..4 {
        o = add(o, mat::STEEL, q.distance(vec3(0.060, -0.088, -0.039 + 0.028 * k as f32)) - 0.0115);
    }
    let joint = vec3(-0.036, -0.058, -0.050);
    let thumb = cap(q, vec3(0.010, -0.030, -0.040), joint, 0.019, 0.0165);
    let o = add(o, mat::LEATHER, thumb.min(cap(q, joint, vec3(-0.038, -0.098, -0.046), 0.0165, 0.0145)));
    (o.0, o.1 * BIG)
}

fn thigh(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let leg = blend(
        cap(p, Vec3::ZERO, vec3(0.0, -0.39, 0.0), 0.132, 0.094),
        ell(p, vec3(0.0, -0.17, 0.010), vec3(0.138, 0.21, 0.145)),
        0.03,
    );
    let mut o = add(NONE, mat::FIRE, leg - folds(p.y, -0.36, 0.07, 80.0, 0.0, 0.010));
    // cosciale: avvolge fuori e davanti, lascia scoperto il cavallo
    let gap = -0.060 - q.x.max(p.z.abs() * 0.95 - 0.115);
    let high = p.y + 0.050 - 0.35 * q.x;
    let low = -0.300 - p.y - 0.30 * p.z.max(-0.1);
    let edge = high.max(low).max(gap);
    let plate = both(shell(leg, -0.005, 0.028), edge);
    o = add(o, mat::ARMOR, plate + groove(p.y + 0.215 - 0.2 * p.z, 0.006, 0.008));
    o = add(o, mat::STEEL, both(shell(leg, 0.0, 0.036), (edge + 0.010).abs() - 0.011));
    o = add(o, mat::STEEL, rivets(leg - 0.030, p.y + 0.245 - 0.2 * p.z, a, 0.28, 0.011).max(edge + 0.02));
    // cinghia col borsello, solo a destra; a sinistra una placca col nastro
    if s > 0.0 {
        o = add(o, mat::LEATHER, both(band(leg, p.y + 0.120, 0.015, 0.037), edge - 0.05));
        let c = vec3(0.172, -0.165, 0.010);
        o = add(o, mat::LEATHER, bx(q, c, vec3(0.026, 0.066, 0.056), 0.014));
        o = add(o, mat::LEATHER, bx(q, c + vec3(0.005, 0.040, 0.0), vec3(0.029, 0.028, 0.062), 0.010));
        o = add(o, mat::STEEL, q.distance(c + vec3(0.034, 0.024, 0.0)) - 0.012);
    } else {
        for y in [-0.118, -0.158] {
            o = add(o, mat::TAPE, both(both(shell(leg, 0.0, 0.034), (p.y - y).abs() - 0.012), edge + 0.028));
        }
    }
    o
}

fn shin(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let leg = cap(p, Vec3::ZERO, vec3(0.0, -0.20, 0.0), 0.094, 0.090);
    let mut o = add(NONE, mat::FIRE, leg - folds(p.y, 0.0, 0.10, 78.0, 0.0, 0.009));
    // schiniere: un tronco di corazza che si allarga verso il piede, col polpaccio pieno
    let calf = ell(p, vec3(0.0, -0.165, 0.028), vec3(0.128, 0.150, 0.125));
    let flare = cap(p, vec3(0.0, -0.10, 0.0), vec3(0.0, -0.36, 0.0), 0.104, 0.128);
    let g = blend(calf, flare, 0.04);
    let top = p.y + 0.072 - 0.30 * (-p.z).max(0.0);
    let bottom = -0.345 - p.y - 0.25 * p.z.min(0.0);
    let g = both(both(g, top), bottom);
    // spigolo davanti, giuntura di lato
    let keel = 0.014 * (1.0 - (p.x.abs() / 0.030).min(1.0)) * (p.z < 0.0) as i32 as f32;
    o = add(o, mat::ARMOR, g - keel + groove(p.z - 0.010, 0.006, 0.008));
    o = add(o, mat::STEEL, both(shell(g, -0.02, 0.010), (top + 0.010).abs() - 0.012));
    o = add(o, mat::STEEL, both(shell(g, -0.02, 0.011), (bottom + 0.012).abs() - 0.014));
    o = add(o, mat::STEEL, rivets(g - 0.004, bottom + 0.045, a, 0.449, 0.012));
    // polpaccio: sfiati, che da dietro si vedono sempre
    for y in [-0.140, -0.175, -0.210] {
        let c = vec3(0.0, y, 0.140);
        o = add(o, mat::STEEL, bx(p, c, vec3(0.050, 0.013, 0.026), 0.005));
        o = add(o, mat::DARK, bx(p, c + Vec3::Z * 0.016, vec3(0.040, 0.006, 0.014), 0.002));
    }
    // cinghie con le fibbie sul lato esterno
    o = add(o, mat::LEATHER, band(g, p.y + 0.265, 0.013, 0.008));
    o = add(o, mat::STEEL, bx(q, vec3(0.126, -0.265, 0.0), vec3(0.014, 0.020, 0.022), 0.005));
    // ginocchio: coppa, cornice e una croce in rilievo
    let knee = ell(p, vec3(0.0, 0.008, -0.052), vec3(0.096, 0.100, 0.084));
    let cup = both(shell(knee, -0.04, 0.0), p.z + 0.040);
    o = add(o, mat::ARMOR, cup);
    let k = vec2(p.x, p.y - 0.008);
    o = add(o, mat::STEEL, both(both(shell(knee, -0.03, 0.009), (k.length() - 0.076).abs() - 0.010), p.z + 0.040));
    let sign = both(k.x.abs() - 0.011, k.y.abs() - 0.045).min(both((k.y - 0.012).abs() - 0.011, k.x.abs() - 0.030));
    add(o, mat::STEEL, both(both(shell(knee, -0.01, 0.008), sign), p.z + 0.06))
}

/// Il piede, con l'origine nella caviglia: scarpa a lamelle, puntale, suola a carrarmato.
fn foot(p: Vec3) -> Shape {
    let last = bx(p, vec3(0.0, -0.045, -0.050), vec3(0.102, 0.058, 0.168), 0.050);
    let toe = ell(p, vec3(0.0, -0.030, -0.105), vec3(0.108, 0.080, 0.128));
    let upper = both(blend(last, toe, 0.03), -0.105 - p.y);
    let mut o = add(NONE, mat::LEATHER, both(blend(p.length() - 0.088, upper, 0.05), -0.105 - p.y));
    // lamelle: ognuna copre un po' la successiva
    for k in 0..4 {
        let z = -0.035 - 0.048 * k as f32 - 0.10 * (p.y + 0.02);
        let lame = both(shell(upper, -0.015, 0.018 - 0.003 * k as f32), (p.z - z).abs() - 0.027);
        o = add(o, mat::ARMOR, both(lame, -0.080 - p.y) + groove(p.z - z + 0.022, 0.006, 0.008));
    }
    o = add(o, mat::STEEL, both(both(shell(upper, -0.015, 0.012), p.z + 0.178), -0.100 - p.y));
    o = add(o, mat::STEEL, both(both(shell(upper, -0.015, 0.016), 0.055 - p.z), (p.y + 0.055).abs() - 0.034));
    let tread = 0.011 * ((p.z * 80.0).sin() > 0.1) as i32 as f32;
    let sole = bx(p, vec3(0.0, -0.103, -0.050), vec3(0.114, 0.026, 0.186), 0.012);
    add(o, mat::DARK, both(sole, -(p.y + 0.125 - tread)))
}

/// Una lama dell'ala: rachide in mezzo, filo dritto, punta tagliata in diagonale, più spessa da un lato così ognuna fa
/// gradino sulla vicina.
fn feather(p: Vec3, at: Vec2, dir: Vec2, len: f32, w: f32, thick: f32) -> f32 {
    let e = p.xy() - at;
    let (u, v) = (e.dot(dir), e.dot(vec2(-dir.y, dir.x)));
    if u < -0.10 || u > len + 0.10 || v.abs() > w + 0.10 {
        return (u - len).max(-u).max(v.abs() - w).max(0.03);
    }
    let t = (u / len).clamp(0.0, 1.0);
    let half = w * (0.60 + 0.40 * (t * 4.0).min(1.0)) * (1.0 - t.powi(6)).sqrt();
    let quill = 0.007 * (1.0 - v.abs() / 0.012).max(0.0);
    // tacche sul filo: lame usate
    let nick = 0.007 * ((u * 41.0 + at.x * 90.0).sin() - 0.86).max(0.0) * 7.0;
    let th = thick * (1.0 - 0.45 * t) + v * 0.16 + quill;
    ((v.abs() - half + nick) * 0.9).max(-u).max(u - len + (v + w) * 0.7).max(p.z.abs() - th.max(0.005))
}
/// Lama con la punta chiara e un rivetto alla radice.
fn blade(o: Shape, p: Vec3, at: Vec2, dir: Vec2, len: f32, w: f32) -> Shape {
    let u = (p.xy() - at).dot(dir);
    let m = if u > len - 0.20 * len.min(0.6) { mat::ARMOR } else { mat::STEEL };
    add(o, m, feather(p, at, dir, len, w, 0.013))
}

/// Dal cardine al polso dell'ala grande, dove si piega.
pub const WRIST: Vec2 = vec2(0.28, 0.13);
fn wing(p: Vec3, s: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z);
    let mut o = NONE;
    for k in 0..5 {
        let t = (k as f32 + 0.6) / 5.0;
        o = blade(o, p, WRIST * t, Vec2::from_angle(-1.68 + 0.16 * t), 0.36 + 0.16 * t, 0.052);
    }
    for k in 0..6 {
        let t = (k as f32 + 0.3) / 6.0;
        o = add(o, mat::ARMOR, feather(p, WRIST * t, Vec2::from_angle(-1.66 + 0.14 * t), 0.21, 0.044, 0.024));
    }
    // braccio: trave, pistone, piastra
    let end = WRIST.extend(0.0);
    o = add(o, mat::STEEL, cap(p, Vec3::ZERO, end, 0.038, 0.032));
    let n = vec3(-0.42, 0.907, 0.0);
    o = add(o, mat::DARK, cap(p, n * 0.052, end * 0.6 + n * 0.050, 0.019, 0.019));
    o = add(o, mat::STEEL, cap(p, end * 0.5 + n * 0.050, end * 0.94 + n * 0.046, 0.010, 0.010));
    let l = p.dot(vec3(0.907, 0.42, 0.0));
    let plate = bx(vec3(l, p.dot(n), p.z), vec3(0.150, -0.006, 0.0), vec3(0.085, 0.030, 0.046), 0.010);
    o = add(o, mat::ARMOR, plate + groove(l - 0.150, 0.005, 0.006));
    // il polso è un occhio
    o = add(o, mat::STEEL, disc(p, end, Vec3::Z, 0.078, 0.040, 0.010));
    o = eye(o, p, end + Vec3::Z * 0.042, Vec3::Z, 0.058);
    add(o, mat::STEEL, disc(p, Vec3::ZERO, Vec3::Z, 0.056, 0.042, 0.010))
}
/// La mano dell'ala: lame lunghe a ventaglio, dal polso in fuori.
fn tip(p: Vec3, s: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z + 0.054);
    let bone = vec2(0.34, -0.02);
    let mut o = NONE;
    for k in 0..9 {
        let t = (k as f32 + 0.2) / 9.0;
        o = blade(o, p, bone * t, Vec2::from_angle(-0.92 + 0.80 * t), 0.50 + 0.30 * t, 0.050);
    }
    for k in 0..9 {
        let t = (k as f32 + 0.1) / 9.0;
        o = add(o, mat::ARMOR, feather(p, bone * t, Vec2::from_angle(-0.98 + 0.72 * t), 0.23, 0.042, 0.026));
    }
    o = add(o, mat::STEEL, cap(p, Vec3::ZERO, bone.extend(0.0), 0.030, 0.022));
    // tre occhi in fila sulla radice delle lame, da tutti e due i lati
    for (x, y, r) in [(0.085, -0.085, 0.040), (0.195, -0.090, 0.036), (0.295, -0.085, 0.030)] {
        o = eye(o, p, vec3(x, y, 0.018), Vec3::Z, r);
        o = eye(o, p, vec3(x, y, -0.024), Vec3::NEG_Z, r);
    }
    o
}
/// Ala piccola in un pezzo solo: `n` lame a ventaglio, la più lunga `len`, che nascono da un mozzo. Punta in alto.
fn fan(p: Vec3, s: f32, n: usize, len: f32, spread: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z);
    let mut o = NONE;
    let dir = |t: f32| Vec2::from_angle(std::f32::consts::FRAC_PI_2 - spread * (t - 0.12));
    for k in 0..n {
        let t = (k as f32 + 0.5) / n as f32;
        o = blade(o, p, dir(t) * 0.03, dir(t), len * (1.0 - 0.45 * t * t), 0.040);
    }
    for k in 0..n {
        let t = (k as f32 + 0.3) / n as f32;
        o = add(o, mat::ARMOR, feather(p, dir(t) * 0.02, dir(t), len * 0.42 * (1.0 - 0.3 * t), 0.036, 0.024));
    }
    o = add(o, mat::STEEL, disc(p, Vec3::ZERO, Vec3::Z, 0.060, 0.034, 0.010));
    eye(o, p, Vec3::Z * 0.034, Vec3::Z, 0.042)
}

fn shape(l: Limb, p: Vec3) -> Shape {
    match l {
        Body => body(p),
        Head | Halo | Wheel | Rim => {
            let q = p / CROWN;
            let o = match l {
                Head => head(q),
                Halo => halo(q),
                Wheel => wheel(q, 0.335, 8.0, 0.045),
                _ => wheel(q, 0.420, 10.0, 0.047),
            };
            (o.0, o.1 * CROWN)
        }
        Eye => ball(p),
        Flame => flame(p),
        Tail => tail(p),
        ArmL => upper(p, -1.0),
        ArmR => upper(p, 1.0),
        ForeL => fore(p, -1.0),
        ForeR => fore(p, 1.0),
        HandL => hand(p, -1.0),
        HandR => hand(p, 1.0),
        LegL => thigh(p, -1.0),
        LegR => thigh(p, 1.0),
        ShinL => shin(p, -1.0),
        ShinR => shin(p, 1.0),
        FootL | FootR => foot(p),
        WingL => wing(p, -1.0),
        WingR => wing(p, 1.0),
        TipL => tip(p, -1.0),
        TipR => tip(p, 1.0),
        CrestL => fan(p, -1.0, 6, 0.44, 0.95),
        CrestR => fan(p, 1.0, 6, 0.44, 0.95),
        HemL => fan(p, -1.0, 6, 0.66, 0.70),
        HemR => fan(p, 1.0, 6, 0.66, 0.70),
    }
}
/// Scatola che contiene il pezzo e lato del cubetto.
fn bounds(l: Limb) -> (Vec3, Vec3, f32) {
    // i pezzi di sinistra sono lo specchio di quelli di destra
    let side = |lo: Vec3, hi: Vec3, v: f32, left: bool| {
        if left { (vec3(-hi.x, lo.y, lo.z), vec3(-lo.x, hi.y, hi.z), v) } else { (lo, hi, v) }
    };
    match l {
        Body => (vec3(-0.42, -0.30, -0.36), vec3(0.42, 0.68, 0.40), 0.0155),
        Head => (vec3(-0.145, -0.145, -0.145), vec3(0.145, 0.145, 0.158), 0.0085),
        Eye => (vec3(-0.08, -0.08, -0.08), vec3(0.08, 0.08, 0.08), 0.008),
        Halo => (vec3(-0.218, -0.033, -0.218), vec3(0.218, 0.033, 0.218), 0.0080),
        Wheel => (vec3(-0.264, -0.046, -0.264), vec3(0.264, 0.046, 0.264), 0.0115),
        Rim => (vec3(-0.323, -0.053, -0.323), vec3(0.323, 0.053, 0.323), 0.0118),
        Flame => (vec3(-0.23, -0.08, -0.23), vec3(0.23, 0.41, 0.23), 0.018),
        Tail => (vec3(-0.24, -0.58, -0.10), vec3(0.24, 0.04, 0.10), 0.012),
        ArmL | ArmR => side(vec3(-0.15, -0.40, -0.24), vec3(0.29, 0.23, 0.25), 0.013, l == ArmL),
        ForeL | ForeR => (vec3(-0.15, -0.29, -0.15), vec3(0.15, 0.11, 0.18), 0.011),
        HandL | HandR => (vec3(-0.10, -0.21, -0.11), vec3(0.10, 0.09, 0.10), 0.009),
        LegL | LegR => side(vec3(-0.18, -0.51, -0.20), vec3(0.23, 0.16, 0.19), 0.0135, l == LegL),
        ShinL | ShinR => (vec3(-0.17, -0.45, -0.18), vec3(0.17, 0.13, 0.19), 0.0125),
        FootL | FootR => (vec3(-0.14, -0.15, -0.27), vec3(0.14, 0.11, 0.16), 0.012),
        WingL | WingR => side(vec3(-0.12, -0.54, -0.07), vec3(0.42, 0.24, 0.11), 0.013, l == WingL),
        TipL | TipR => side(vec3(-0.08, -0.72, -0.12), vec3(1.18, 0.11, 0.03), 0.0155, l == TipL),
        CrestL | CrestR => side(vec3(-0.14, -0.10, -0.06), vec3(0.42, 0.58, 0.06), 0.012, l == CrestL),
        HemL | HemR => side(vec3(-0.14, -0.10, -0.06), vec3(0.42, 0.74, 0.06), 0.013, l == HemL),
    }
}
/// Di quanto si può spostare la superficie alleggerendola, in metri.
pub const SLACK: f32 = 0.0016;
/// Modello di un pezzo.
pub fn limb(l: Limb) -> Grid {
    let (lo, hi, v) = bounds(l);
    Grid::sculpt(lo, hi, v, |p| shape(l, p))
}

#[test]
fn ogni_pezzo_e_intero_e_ci_sta() {
    for (l, _) in super::angel::LIMBS {
        let g = limb(l);
        let parts = g.components();
        assert!(parts[0].len() * 100 > g.count * 97, "{l:?}: {} pezzi", parts.len());
        // niente tagliato dal bordo della scatola
        let (lo, hi, v) = bounds(l);
        for k in 0..60 {
            for j in 0..60 {
                let t = vec3(k as f32, j as f32, 0.0) / 59.0;
                for a in 0..3 {
                    let w = [t, t.zxy(), t.yzx()][a];
                    for side in [Vec3::ZERO, Vec3::AXES[(a + 2) % 3]] {
                        let p = lo + (hi - lo) * (w + side);
                        assert!(shape(l, p).1 > -v * 0.5, "{l:?} esce dalla scatola in {p}");
                    }
                }
            }
        }
    }
}

#[test]
fn peso_del_modello() {
    let t = std::time::Instant::now();
    let (mut before, mut sum, mut verts) = (0, 0, 0);
    for (l, _) in super::angel::LIMBS {
        let m = super::mesh::build(&limb(l), false).unwrap();
        let a = m.indices().unwrap().len() / 3;
        let m = super::lighten::lighten(m, SLACK);
        let b = m.indices().unwrap().len() / 3;
        println!("{l:?} {a} -> {b}");
        before += a;
        sum += b;
        verts += m.count_vertices();
    }
    println!("in tutto {before} -> {sum} triangoli, {verts} vertici, {:?}", t.elapsed());
    assert!(sum < 500_000, "{sum} triangoli");
}
