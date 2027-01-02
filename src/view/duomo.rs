//! I muri della cattedrale: marmi bianchi, verdi e rosa, archi a tutto sesto, volte e cupola a spicchi come nella Firenze
//! di Brunelleschi. Le misure stanno in `sim::depot`, che tiene chi cammina dentro; qui c'è solo ciò che si vede.
use super::smith::Smith;
use crate::sim::depot::{AISLE, ARCH, BASIN, BAYS, DAIS, DEEP, DOME, FONT, NAVE, PORTAL, TRIUMPH, octagon};
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Mezzo lato di un ottagono di apotema uno.
const SIDE: f32 = 0.414_213_57;
/// Dove comincia la cupola, e quanto è largo l'occhio in cima.
pub const SPRING: f32 = 10.6;
pub const EYE: f32 = 1.9;
/// Il battistero: dove finiscono i muri, e l'occhio da cui scende il raggio.
pub const FONT_WALL: f32 = 6.6;
pub const FONT_EYE: f32 = 0.9;
/// La navata: imposta degli archi delle cappelle e della volta.
const CHAPEL: f32 = 3.2;
pub const VAULT: f32 = 7.0;
const TRIUMPH_UP: f32 = 5.0;
const PORTAL_UP: f32 = 2.9;
/// Quanto è fonda la vasca della mappa.
pub const DEPTH: f32 = 3.2;

/// Un muro: si lavora con x lungo il muro, y in su, z verso la stanza. `n` guarda la stanza.
fn wall(c: Vec3, n: Vec3) -> Transform {
    Transform::from_translation(c).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(n), Vec3::Y, n)))
}
/// Il lato `k` di una sala ottagonale; lo zero guarda a sud, il quarto a nord.
fn side(room: (Vec3, f32), k: usize) -> Transform {
    let t = k as f32 * TAU / 8.0;
    let out = vec3(t.sin(), 0.0, t.cos());
    wall(room.0 + out * room.1, -out)
}
fn rect(s: &mut Smith, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, m: u8) {
    if x1 - x0 > 1e-3 && y1 - y0 > 1e-3 {
        s.flat(&[vec3(x0, y0, z), vec3(x1, y0, z), vec3(x1, y1, z), vec3(x0, y1, z)], Vec3::Z, m);
    }
}
/// Una scatola dai suoi confini, che sporge dal muro fino a `z`.
fn block(s: &mut Smith, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, e: f32, m: u8) {
    let back = -0.02;
    s.bx(vec3((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z + back) * 0.5), vec3((x1 - x0) * 0.5, (y1 - y0) * 0.5, (z - back) * 0.5), e, m);
}
/// Specchiatura: una cornice sottile incastonata nel marmo, e volendo un campo di un altro colore.
fn inlay(s: &mut Smith, x0: f32, x1: f32, y0: f32, y1: f32, w: f32, frame: u8, field: Option<u8>) {
    let z = 0.012;
    block(s, x0, x1, y0, y0 + w, z, 0.0, frame);
    block(s, x0, x1, y1 - w, y1, z, 0.0, frame);
    block(s, x0, x0 + w, y0 + w, y1 - w, z, 0.0, frame);
    block(s, x1 - w, x1, y0 + w, y1 - w, z, 0.0, frame);
    if let Some(m) = field {
        let g = w * 2.0;
        block(s, x0 + g, x1 - g, y0 + g, y1 - g, 0.008, 0.0, m);
    }
}
/// Archivolto: conci alternati tra due raggi, sporgenti fino a `z`.
fn voussoirs(s: &mut Smith, c: Vec2, r: (f32, f32), z: (f32, f32), n: usize, m: [u8; 2]) {
    for k in 0..n {
        let at = |k: f32, r: f32| c + Vec2::from_angle(k / n as f32 * PI) * r;
        let (a, b) = (k as f32, k as f32 + 1.0);
        let p = [at(a, r.0), at(a, r.1), at(b, r.1), at(b, r.0)];
        s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &p, z, Vec2::ZERO, m[k % 2]);
    }
}
/// Il muro attorno a un arco: dal piede a `high`, tra `-half` e `half`, con l'intradosso fondo `deep`.
fn arched(s: &mut Smith, half: f32, high: f32, r: f32, up: f32, deep: f32, m: u8) {
    const N: usize = 20;
    for x in [-1.0f32, 1.0] {
        let (a, b) = if x < 0.0 { (-half, -r) } else { (r, half) };
        rect(s, a, b, 0.0, high, 0.0, m);
        let p = [vec3(x * r, 0.0, 0.0), vec3(x * r, up, 0.0), vec3(x * r, up, -deep), vec3(x * r, 0.0, -deep)];
        s.flat(&p, Vec3::NEG_X * x, m);
    }
    let on = |k: usize| vec2(0.0, up) + Vec2::from_angle(k as f32 / N as f32 * PI) * r;
    for k in 0..N {
        let (a, b) = (on(k), on(k + 1));
        s.flat(&[a.extend(0.0), vec3(a.x, high, 0.0), vec3(b.x, high, 0.0), b.extend(0.0)], Vec3::Z, m);
        let n = vec2(0.0, up) - (a + b) * 0.5;
        s.flat(&[a.extend(0.0), b.extend(0.0), b.extend(-deep), a.extend(-deep)], n.extend(0.0), m);
    }
}
/// Una finestra d'alabastro ad arco, nella sua cornice: centro in x, piede, imposta, mezza luce.
fn window(s: &mut Smith, x: f32, foot: f32, up: f32, r: f32) {
    let z = 0.03;
    rect(s, x - r, x + r, foot, up, z, mat::PANE);
    let on = |k: usize| (vec2(x, up) + Vec2::from_angle(k as f32 / 16.0 * PI) * r).extend(z);
    for k in 0..16 {
        s.flat(&[vec3(x, up, z), on(k), on(k + 1)], Vec3::Z, mat::PANE);
    }
    // la grata di piombo
    let bar = 0.022;
    for k in 1..4 {
        let u = x - r + r * 0.5 * k as f32;
        let top = up + (r * r - (u - x) * (u - x)).sqrt();
        block(s, u - bar, u + bar, foot, top, 0.07, 0.0, mat::DARK);
    }
    let n = ((up - foot) / 0.62).round().max(1.0);
    for k in 1..=n as usize {
        let y = foot + (up - foot) * k as f32 / n;
        block(s, x - r, x + r, y - bar, y + bar, 0.07, 0.0, mat::DARK);
    }
    for (d, m) in [(0.0, mat::MARBLE), (0.20, mat::VERDE)] {
        let w = if d > 0.0 { 0.07 } else { 0.20 };
        let out = if d > 0.0 { 0.05 } else { 0.15 };
        for q in [-1.0f32, 1.0] {
            let (a, b) = (x + q * (r + d), x + q * (r + d + w));
            block(s, a.min(b), a.max(b), foot, up, out, 0.01, m);
        }
        voussoirs(s, vec2(x, up), (r + d, r + d + w), (-0.02, out), 15, [m, if d > 0.0 { m } else { mat::ROSA }]);
    }
    block(s, x - r - 0.38, x + r + 0.38, foot - 0.16, foot, 0.26, 0.02, mat::MARBLE);
}
/// Lesena scanalata col suo capitello dorato.
fn pilaster(s: &mut Smith, x: f32, half: f32, y0: f32, y1: f32, out: f32, m: u8) {
    block(s, x - half - 0.07, x + half + 0.07, y0, y0 + 0.16, out + 0.08, 0.02, mat::MARBLE);
    block(s, x - half - 0.04, x + half + 0.04, y0 + 0.16, y0 + 0.26, out + 0.05, 0.03, mat::MARBLE);
    let cap = half * 1.9;
    block(s, x - half, x + half, y0 + 0.26, y1 - cap, out, 0.02, m);
    // costole tra una scanalatura e l'altra
    let n = (half / 0.085).round().max(2.0) as i32;
    for k in 0..n {
        let u = x + ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * (half - 0.03);
        block(s, u - 0.016, u + 0.016, y0 + 0.45, y1 - cap - 0.16, out + 0.022, 0.0, mat::MARBLE);
    }
    // foglie, volute, abaco
    let c = y1 - cap;
    block(s, x - half - 0.02, x + half + 0.02, c, c + 0.05, out + 0.03, 0.01, mat::GILT);
    for (row, n) in [(0.0, 4), (0.42, 3)] {
        for k in 0..n {
            let u = x + ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * half;
            let y = c + 0.05 + cap * row * 0.8;
            let w = half / n as f32 * 0.85;
            let (foot, tip) = (vec3(u, y, out - 0.01), vec3(u, y + cap * 0.42, out + 0.05 + 0.05 * row));
            s.bx_from(foot, tip, vec2(w, 0.02), mat::GILT);
        }
    }
    for q in [-1.0f32, 1.0] {
        let v = vec3(x + q * half, y1 - 0.14, out + 0.05);
        s.rod(v, v + Vec3::Z * 0.07, 0.075, 10, mat::GILT);
    }
    block(s, x - half - 0.10, x + half + 0.10, y1 - 0.07, y1, out + 0.12, 0.015, mat::MARBLE);
}
/// Cornicione a dentelli, alto circa mezzo metro da `y`.
fn cornice(s: &mut Smith, x0: f32, x1: f32, y: f32, k: f32) {
    block(s, x0, x1, y, y + 0.10 * k, 0.07 * k, 0.01, mat::MARBLE);
    block(s, x0, x1, y + 0.10 * k, y + 0.26 * k, 0.035 * k, 0.0, mat::VERDE);
    let n = ((x1 - x0) / (0.20 * k)).round() as i32;
    for j in 0..n {
        let x = x0 + (j as f32 + 0.5) * (x1 - x0) / n as f32;
        block(s, x - 0.055 * k, x + 0.055 * k, y + 0.27 * k, y + 0.37 * k, 0.16 * k, 0.0, mat::MARBLE);
    }
    block(s, x0, x1, y + 0.37 * k, y + 0.45 * k, 0.24 * k, 0.01, mat::MARBLE);
    block(s, x0, x1, y + 0.45 * k, y + 0.50 * k, 0.29 * k, 0.01, mat::GILT);
}
/// Stella dorata a otto punte, piatta: due quadrati.
fn star(s: &mut Smith, c: Vec3, n: Vec3, r: f32, m: u8) {
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    for (k, r, z) in [(0.0, r, 0.0), (0.125, r * 0.72, 0.004)] {
        let p: [Vec3; 4] = std::array::from_fn(|j| {
            let a = (j as f32 * 0.25 + k) * TAU;
            c + n * z + (u * a.cos() + v * a.sin()) * r
        });
        s.flat(&p, n, m);
    }
}

/// Sezione di una cupola a spicchi: apotema e quota sopra l'imposta all'angolo `f`. `q` uno è un cerchio, più su è a
/// sesto acuto: Brunelleschi tracciò la sua col «quinto acuto».
fn profile(a: f32, q: f32, f: f32) -> Vec2 {
    vec2(a * (1.0 - q) + a * q * f.cos(), a * q * f.sin())
}
fn closing(a: f32, q: f32, eye: f32) -> f32 {
    ((eye - a * (1.0 - q)) / (a * q)).acos()
}
/// Uno spicchio di cupola: fasce di colore da sotto a sopra, filetti d'oro, costolone bianco sullo spigolo.
fn web(s: &mut Smith, a: f32, q: f32, eye: f32, y: f32, bands: &[u8], rib: f32, ribs: bool) {
    let last = closing(a, q, eye);
    let n = bands.len();
    let at = |k: f32| profile(a, q, last * k / n as f32);
    let put = |p: Vec2, x: f32| vec3(x * p.x * SIDE, y + p.y, a - p.x);
    for (k, m) in bands.iter().enumerate() {
        for j in 0..2 {
            let (p, r) = (at(k as f32 + j as f32 * 0.5), at(k as f32 + j as f32 * 0.5 + 0.5));
            let face = [put(p, -1.0), put(p, 1.0), put(r, 1.0), put(r, -1.0)];
            let n = (face[1] - face[0]).cross(face[2] - face[0]);
            s.flat(&face, if n.y > 0.0 { -n } else { n }, *m);
        }
        let p = at(k as f32);
        if k > 0 {
            s.bx(put(p, 0.0), vec3(p.x * SIDE, rib * 0.18, rib * 0.30), 0.0, mat::GILT);
        }
    }
    if !ribs {
        return;
    }
    for k in 0..n * 2 {
        let (p, r) = (at(k as f32 * 0.5), at(k as f32 * 0.5 + 0.5));
        s.bx_from(put(p, 1.0), put(r, 1.0), vec2(rib, rib) * (0.55 + 0.45 * p.x / a), mat::MARBLE);
    }
}

fn baptistery(s: &mut Smith) {
    let a = FONT.1;
    let half = a * SIDE;
    for k in 0..8 {
        let door = k == 4;
        s.within(side(FONT, k), |s| {
            if door {
                arched(s, half, FONT_WALL, PORTAL, PORTAL_UP, 0.4, mat::MARBLE);
                voussoirs(s, vec2(0.0, PORTAL_UP), (PORTAL, PORTAL + 0.34), (-0.02, 0.10), 17, [mat::MARBLE, mat::VERDE]);
                for x in [-1.0f32, 1.0] {
                    let (p, q) = (x * PORTAL, x * (PORTAL + 0.34));
                    for j in 0..8 {
                        let y = j as f32 * PORTAL_UP / 8.0;
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, p.min(q), p.max(q), y, y + PORTAL_UP / 8.0, 0.10, 0.008, m);
                    }
                }
            } else {
                rect(s, -half, half, 0.0, FONT_WALL, 0.0, mat::MARBLE);
                let w = half - 0.42;
                block(s, -half, half, 0.0, 0.30, 0.10, 0.02, mat::VERDE);
                // sotto le specchiature, sopra una finestra cieca o accesa
                for j in 0..3 {
                    let x0 = -w + j as f32 * 2.0 * w / 3.0 + 0.05;
                    let x1 = x0 + 2.0 * w / 3.0 - 0.10;
                    inlay(s, x0, x1, 0.45, 1.75, 0.06, mat::VERDE, Some(if j == 1 { mat::ROSA } else { mat::MARBLE }));
                }
                block(s, -half, half, 1.95, 2.05, 0.06, 0.01, mat::VERDE);
                if k % 2 == 1 || k == 0 {
                    window(s, 0.0, 2.75, 4.35, 0.62);
                    for x in [-1.0f32, 1.0] {
                        let (p, q) = (x * 1.12, x * (half - 0.45));
                        inlay(s, p.min(q), p.max(q), 2.3, 5.1, 0.06, mat::VERDE, None);
                    }
                } else {
                    for j in 0..3 {
                        let x = (j as f32 - 1.0) * 1.25;
                        for q in [-0.42, 0.42] {
                            block(s, x + q - 0.07, x + q + 0.07, 2.2, 4.1, 0.09, 0.01, mat::VERDE);
                        }
                        voussoirs(s, vec2(x, 4.1), (0.35, 0.50), (-0.02, 0.09), 9, [mat::VERDE, mat::MARBLE]);
                        inlay(s, x - 0.28, x + 0.28, 2.3, 4.0, 0.05, mat::ROSA, None);
                        star(s, vec3(x, 4.12, 0.02), Vec3::Z, 0.2, mat::GILT);
                    }
                }
            }
            for x in [-1.0f32, 1.0] {
                pilaster(s, x * (half - 0.16), 0.15, 0.0, 5.75, 0.16, mat::VERDE);
            }
            cornice(s, -half, half, 5.75, 1.1);
            // i mosaici: oro, e una fascia per ogni ordine di angeli
            let bands = [mat::GILT, mat::GILT, mat::FRESCO, mat::GILT, mat::ROSA, mat::GILT, mat::FRESCO, mat::GILT];
            web(s, a, 1.25, FONT_EYE, FONT_WALL, &bands, 0.10, true);
            let last = closing(a, 1.25, FONT_EYE);
            for (row, n, m) in [(0.9, 5, mat::MARBLE), (2.5, 4, mat::GILT), (4.5, 3, mat::GILT), (6.5, 2, mat::GILT)] {
                let p = profile(a, 1.25, last * row / 8.0);
                let f = last * row / 8.0;
                for j in 0..n {
                    let x = ((j as f32 + 0.5) / n as f32 * 2.0 - 1.0) * p.x * SIDE * 0.9;
                    let nrm = vec3(0.0, -f.sin(), f.cos());
                    star(s, vec3(x, FONT_WALL + p.y, a - p.x) + nrm * 0.05, nrm, 0.24 * (p.x / a).max(0.4), m);
                }
            }
        });
    }
    // l'occhio: da qui scende il raggio
    let top = FONT_WALL + profile(a, 1.25, closing(a, 1.25, FONT_EYE)).y;
    lantern(s, FONT.0 + Vec3::Y * top, FONT_EYE * 1.10, 1.6);
    // l'altare: tre gradini, il disco coi raggi, l'orlo d'oro
    for k in 0..3 {
        let (r, y) = (2.0 - 0.32 * k as f32, DAIS / 3.0 * k as f32);
        let m = if k == 1 { mat::VERDE } else { mat::MARBLE };
        let e = 0.02;
        let shape = [vec2(r, y), vec2(r, y + DAIS / 3.0 - e), vec2(r - e, y + DAIS / 3.0), vec2(0.0, y + DAIS / 3.0)];
        s.turn(FONT.0, &shape, (0.0, TAU), 48, true, 0.0, m);
    }
    let c = FONT.0 + Vec3::Y * (DAIS + 0.004);
    for (r0, r1, m) in [(1.12, 1.24, mat::GILT), (0.34, 0.40, mat::GILT)] {
        ring(s, c, r0, r1, 48, m);
    }
    for k in 0..16 {
        let q = Quat::from_rotation_y(k as f32 / 16.0 * TAU);
        let r = if k % 2 == 0 { 1.10 } else { 0.86 };
        s.flat(&[vec3(0.42, 0.0, -0.05), vec3(r, 0.0, 0.0), vec3(0.42, 0.0, 0.05)].map(|p| c + q * p), Vec3::Y, mat::GILT);
    }
    // quattro candelabri agli angoli, e sopra l'altare i due cerchi che reggono il raggio
    for k in 0..4 {
        let t = (k as f32 + 0.5) * FRAC_PI_2;
        candelabrum(s, FONT.0 + vec3(t.sin(), 0.0, t.cos()) * 3.7);
    }
    for (r, y, w) in [(1.45, 5.6, 0.07), (1.0, 6.3, 0.05)] {
        let b = w * 1.6;
        let shape = [vec2(r - w, y - b), vec2(r + w, y - b), vec2(r + w, y + b), vec2(r - w, y + b), vec2(r - w, y - b)];
        s.turn(FONT.0, &shape, (0.0, TAU), 48, true, 0.0, mat::GILT);
        for k in 0..8 {
            let d = Quat::from_rotation_y(k as f32 / 8.0 * TAU) * Vec3::X;
            let p = FONT.0 + d * r + Vec3::Y * (y + b);
            s.bx_from(p - Vec3::Y * b * 2.2, p + Vec3::Y * 0.02, vec2(0.03, 0.03), mat::BRASS);
            s.rod(p, FONT.0 + d * 0.95 + Vec3::Y * (top + 0.1), 0.012, 6, mat::DARK);
        }
    }
}
fn ring(s: &mut Smith, c: Vec3, r0: f32, r1: f32, n: usize, m: u8) {
    for k in 0..n {
        let d = |k: usize| Quat::from_rotation_y(k as f32 / n as f32 * TAU) * Vec3::X;
        s.flat(&[c + d(k) * r0, c + d(k) * r1, c + d(k + 1) * r1, c + d(k + 1) * r0], Vec3::Y, m);
    }
}
/// La lanterna in cima a una cupola: un cerchio d'oro, e sopra il giorno.
fn lantern(s: &mut Smith, c: Vec3, r: f32, high: f32) {
    let w = r * 0.16;
    let lip = [vec2(r - w, -w), vec2(r + w, -w), vec2(r + w, w), vec2(r - w, w), vec2(r - w, -w)];
    s.turn(c, &lip, (0.0, TAU), 32, true, 0.0, mat::GILT);
    for k in 0..16 {
        let d = |k: usize| Quat::from_rotation_y(k as f32 / 16.0 * TAU) * Vec3::X * r;
        let (a, b) = (c + d(k), c + d(k + 1));
        let m = if k % 2 == 0 { mat::PANE } else { mat::MARBLE };
        s.flat(&[a, b, b + Vec3::Y * high, a + Vec3::Y * high], c - (a + b) * 0.5, m);
        s.flat(&[c + Vec3::Y * high, a + Vec3::Y * high, b + Vec3::Y * high], Vec3::NEG_Y, mat::PANE);
    }
}
fn candelabrum(s: &mut Smith, c: Vec3) {
    let p = [(0.0, 0.0), (0.26, 0.0), (0.26, 0.06), (0.14, 0.12), (0.06, 0.26), (0.09, 0.40), (0.05, 0.55), (0.035, 1.0), (0.06, 1.1), (0.035, 1.2), (0.04, 1.60), (0.17, 1.72), (0.17, 1.76), (0.0, 1.76)];
    s.turn(c, &p.map(Vec2::from), (0.0, TAU), 16, true, 0.0, mat::GILT);
    for (k, d) in [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].into_iter().enumerate() {
        let (at, h) = (c + d * 0.12 + Vec3::Y * 1.76, if k == 0 { 0.34 } else { 0.20 + 0.04 * k as f32 });
        s.rod(at, at + Vec3::Y * h, 0.026, 8, mat::TAPE);
        s.blade(&[(at + Vec3::Y * h, 0.006), (at + Vec3::Y * (h + 0.03), 0.014), (at + Vec3::Y * (h + 0.10), 0.001)], Vec3::Z, 0.014, mat::HALO);
    }
}

fn nave(s: &mut Smith) {
    let (north, south) = NAVE;
    let long = (south - north) * 0.5;
    let pitch = BAYS[0] - BAYS[1];
    for x in [-1.0f32, 1.0] {
        for (bay, z) in BAYS.into_iter().enumerate() {
            s.within(wall(vec3(x * AISLE, 0.0, z), Vec3::NEG_X * x), |s| {
                let half = pitch * 0.5;
                arched(s, half, VAULT, ARCH, CHAPEL, 0.6, mat::MARBLE);
                voussoirs(s, vec2(0.0, CHAPEL), (ARCH, ARCH + 0.36), (-0.02, 0.09), 21, [mat::MARBLE, mat::VERDE]);
                voussoirs(s, vec2(0.0, CHAPEL), (ARCH + 0.36, ARCH + 0.44), (-0.02, 0.12), 21, [mat::GILT, mat::GILT]);
                for q in [-1.0f32, 1.0] {
                    // piedritto a fasce, e tondo nel pennacchio
                    for j in 0..9 {
                        let y = j as f32 * CHAPEL / 9.0;
                        let (a, b) = (q * ARCH, q * (ARCH + 0.36));
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, a.min(b), a.max(b), y, y + CHAPEL / 9.0, 0.09, 0.006, m);
                    }
                    let c = vec3(q * (half - 0.78), 5.45, 0.012);
                    disc(s, c, 0.34, mat::VERDE);
                    disc(s, c + Vec3::Z * 0.008, 0.25, mat::ROSA);
                    star(s, c + Vec3::Z * 0.016, Vec3::Z, 0.19, mat::GILT);
                }
                cornice(s, -half, half, 6.38, 1.2);
            });
            chapel(s, x, z, bay);
        }
        // le lesene tra una cappella e l'altra, e agli estremi
        for k in 0..4 {
            let z = BAYS[0] + pitch * (0.5 - k as f32);
            s.within(wall(vec3(x * AISLE, 0.0, z), Vec3::NEG_X * x), |s| pilaster(s, 0.0, 0.34, 0.0, 6.38, 0.24, mat::MARBLE));
        }
    }
    // la volta a botte coi cassettoni
    let mid = (north + south) * 0.5;
    const N: usize = 20;
    let on = |k: f32, r: f32| vec2(0.0, VAULT) + Vec2::from_angle(k / N as f32 * PI) * r;
    for k in 0..N {
        let (a, b) = (on(k as f32, AISLE), on(k as f32 + 1.0, AISLE));
        let n = vec2(0.0, VAULT) - (a + b) * 0.5;
        let z = |p: Vec2, z: f32| vec3(p.x, p.y, z);
        s.flat(&[z(a, north), z(b, north), z(b, south), z(a, south)], n.extend(0.0), mat::FRESCO);
    }
    for k in 0..4 {
        let z = BAYS[0] + pitch * (0.5 - k as f32);
        s.within(Transform::from_xyz(0.0, 0.0, z), |s| {
            voussoirs(s, vec2(0.0, VAULT), (AISLE - 0.26, AISLE + 0.05), (-0.34, 0.34), 27, [mat::MARBLE, mat::VERDE]);
        });
    }
    let rows = 9;
    for bay in BAYS {
        for i in 0..rows {
            let f = (i as f32 + 0.5) / rows as f32 * PI;
            let (d, t) = (Vec2::from_angle(f), Vec2::from_angle(f + FRAC_PI_2));
            let c = vec2(0.0, VAULT) + d * (AISLE - 0.06);
            let cols = 3;
            let step = (pitch - 0.72) / cols as f32;
            for j in 0..cols {
                let z = bay + (j as f32 - 1.0) * step;
                // il cassettone: x lungo la navata, y lungo la curva, z verso il basso
                let q = Quat::from_mat3(&Mat3::from_cols(t.extend(0.0).cross((-d).extend(0.0)), t.extend(0.0), (-d).extend(0.0)));
                s.within(Transform::from_translation(c.extend(z)).with_rotation(q), |s| {
                    let (w, h) = (step * 0.5, AISLE * PI / rows as f32 * 0.5);
                    for (x0, x1, y0, y1) in [(-w, w, -h, -h + 0.14), (-w, w, h - 0.14, h), (-w, -w + 0.14, -h, h), (w - 0.14, w, -h, h)] {
                        block(s, x0, x1, y0, y1, 0.10, 0.0, mat::MARBLE);
                    }
                    let (w, h) = (w - 0.20, h - 0.20);
                    for (x0, x1, y0, y1) in [(-w, w, -h, -h + 0.05), (-w, w, h - 0.05, h), (-w, -w + 0.05, -h, h), (w - 0.05, w, -h, h)] {
                        block(s, x0, x1, y0, y1, 0.0, 0.0, mat::GILT);
                    }
                    star(s, vec3(0.0, 0.0, -0.0), Vec3::Z, 0.30, mat::GILT);
                });
            }
        }
    }
    // i due capi: verso il battistero e verso la cupola
    for (z, n, r, up) in [(south, Vec3::NEG_Z, PORTAL, PORTAL_UP), (north, Vec3::Z, TRIUMPH, TRIUMPH_UP)] {
        s.within(wall(vec3(0.0, 0.0, z), n), |s| {
            arched(s, AISLE, VAULT + AISLE, r, up, 0.4, mat::MARBLE);
            voussoirs(s, vec2(0.0, up), (r, r + 0.5), (-0.02, 0.12), if r > 3.0 { 31 } else { 17 }, [mat::MARBLE, mat::VERDE]);
            voussoirs(s, vec2(0.0, up), (r + 0.5, r + 0.6), (-0.02, 0.16), 31, [mat::GILT, mat::GILT]);
            for q in [-1.0f32, 1.0] {
                for j in 0..12 {
                    let y = j as f32 * up / 12.0;
                    let (a, b) = (q * r, q * (r + 0.5));
                    let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                    block(s, a.min(b), a.max(b), y, y + up / 12.0, 0.12, 0.006, m);
                }
                if r < 3.0 {
                    let (a, b) = (q * 2.6, q * 4.2);
                    inlay(s, a.min(b), a.max(b), 0.5, 3.0, 0.07, mat::VERDE, Some(mat::ROSA));
                    inlay(s, a.min(b), a.max(b), 3.3, 5.8, 0.07, mat::VERDE, None);
                }
            }
            if r < 3.0 {
                // il rosone tondo di Firenze, senza trafori gotici
                let c = vec3(0.0, 8.6, 0.03);
                disc(s, c, 1.5, mat::PANE);
                rose(s, c, 1.5);
            }
        });
    }
    // il pavimento: marmo bianco, un tondo di rosa e verde per campata, filetti lungo i lati
    for i in 0..8 {
        for k in 0..15 {
            let (w, d) = (AISLE / 4.0, long / 15.0);
            tile(s, (i as f32 - 3.5) * w, north + (k as f32 * 2.0 + 1.0) * d, w * 0.5, d, mat::MARBLE);
        }
    }
    let lay = |s: &mut Smith, x: f32, z: f32, hx: f32, hz: f32, y: f32, m: u8| {
        s.within(Transform::from_xyz(0.0, y, 0.0), |s| tile(s, x, z, hx, hz, m));
    };
    for x in [-1.0f32, 1.0] {
        lay(s, x * 4.15, mid, 0.16, long, 0.004, mat::VERDE);
        lay(s, x * 4.47, mid, 0.05, long, 0.004, mat::ROSA);
        lay(s, x * 0.95, mid, 0.05, long, 0.004, mat::VERDE);
    }
    lay(s, 0.0, mid, 0.72, long, 0.004, mat::ROSA);
    for (j, z) in BAYS.into_iter().enumerate() {
        let c = vec3(0.0, 0.008, z);
        ring(s, c, 0.0, 2.62, 64, mat::MARBLE);
        let c = c + Vec3::Y * 0.004;
        ring(s, c, 2.38, 2.62, 64, mat::VERDE);
        ring(s, c, 1.72, 2.26, 64, mat::ROSA);
        ring(s, c, 1.56, 1.62, 48, mat::GILT);
        for k in 0..16 {
            // una stella per campata, girata ogni volta
            let q = Quat::from_rotation_y((k as f32 + j as f32 * 0.5) / 16.0 * TAU);
            let r = if k % 2 == 0 { 1.46 } else { 0.95 };
            let m = if k % 2 == 0 { mat::VERDE } else { mat::GILT };
            let y = Vec3::Y * if k % 2 == 0 { 0.004 } else { 0.0 };
            s.flat(&[vec3(0.0, 0.0, 0.0), vec3(r * 0.42, 0.0, -0.20), vec3(r, 0.0, 0.0), vec3(r * 0.42, 0.0, 0.20)].map(|p| c + y + q * p), Vec3::Y, m);
        }
        if j < 2 {
            lay(s, 0.0, z - pitch * 0.5, 4.0, 0.05, 0.016, mat::VERDE);
        }
    }
    // le soglie
    tile(s, 0.0, south + 0.2, PORTAL, 0.2, mat::VERDE);
    tile(s, 0.0, north - 0.2, TRIUMPH, 0.2, mat::VERDE);
}
fn tile(s: &mut Smith, x: f32, z: f32, hx: f32, hz: f32, m: u8) {
    s.flat(&[vec3(x - hx, 0.0, z - hz), vec3(x + hx, 0.0, z - hz), vec3(x + hx, 0.0, z + hz), vec3(x - hx, 0.0, z + hz)], Vec3::Y, m);
}
fn disc(s: &mut Smith, c: Vec3, r: f32, m: u8) {
    let p: Vec<Vec3> = (0..28).map(|k| c + (Vec2::from_angle(k as f32 / 28.0 * TAU) * r).extend(0.0)).collect();
    s.flat(&p, Vec3::Z, m);
}
/// La cornice di una finestra tonda, coi suoi raggi.
fn rose(s: &mut Smith, c: Vec3, r: f32) {
    let lathe = Transform::from_translation(c).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    s.within(lathe, |s| {
        for (a, b, h, m) in [(r, r * 1.13, 0.16, mat::MARBLE), (r * 1.13, r * 1.20, 0.10, mat::VERDE), (r * 0.30, r * 0.36, 0.08, mat::GILT)] {
            let p = [vec2(a, -0.06), vec2(b, -0.06), vec2(b, h), vec2(a, h), vec2(a, -0.06)];
            s.turn(Vec3::ZERO, &p, (0.0, TAU), 40, true, 0.0, m);
        }
    });
    for k in 0..12 {
        let d = Vec2::from_angle(k as f32 / 12.0 * TAU).extend(0.0);
        s.rod(c + d * r * 0.34 + Vec3::Z * 0.03, c + d * r * 1.02 + Vec3::Z * 0.03, 0.026, 6, mat::DARK);
    }
}

/// Una cappella laterale: volta a botte, parete di fondo con l'oculo, targa col colore di ciò che ospita.
fn chapel(s: &mut Smith, x: f32, z: f32, bay: usize) {
    const R: f32 = 2.6;
    let (near, far) = (AISLE + 0.6, DEEP);
    let deep = (far - near) * 0.5;
    s.within(wall(vec3(x * far, 0.0, z), Vec3::NEG_X * x), |s| {
        rect(s, -R, R, 0.0, CHAPEL, 0.0, mat::MARBLE);
        for k in 0..16 {
            let on = |k: usize| (vec2(0.0, CHAPEL) + Vec2::from_angle(k as f32 / 16.0 * PI) * R).extend(0.0);
            s.flat(&[vec3(0.0, CHAPEL, 0.0), on(k), on(k + 1)], Vec3::Z, mat::MARBLE);
        }
        disc(s, vec3(0.0, 4.25, 0.03), 0.78, mat::PANE);
        rose(s, vec3(0.0, 4.25, 0.03), 0.78);
        cornice(s, -R, R, CHAPEL - 0.30, 0.6);
        block(s, -R, R, 0.0, 0.24, 0.06, 0.01, mat::VERDE);
        for j in 0..3 {
            let u = (j as f32 - 1.0) * 1.72;
            inlay(s, u - 0.76, u + 0.76, 0.42, 2.66, 0.07, mat::VERDE, if j == 1 { Some(mat::ROSA) } else { None });
        }
        // la volta
        let len = 2.0 * deep;
        for k in 0..16 {
            let on = |k: f32, r: f32| vec2(0.0, CHAPEL) + Vec2::from_angle(k / 16.0 * PI) * r;
            let (a, b) = (on(k as f32, R), on(k as f32 + 1.0, R));
            let n = vec2(0.0, CHAPEL) - (a + b) * 0.5;
            s.flat(&[a.extend(0.0), b.extend(0.0), b.extend(len), a.extend(len)], n.extend(0.0), mat::FRESCO);
            if k % 2 == 0 {
                let c = on(k as f32 + 1.0, R - 0.02);
                for j in 0..4 {
                    star(s, c.extend((j as f32 + 0.5) * len * 0.25), (vec2(0.0, CHAPEL) - c).normalize().extend(0.0), 0.11, mat::GILT);
                }
            }
        }
    });
    // fianchi, e il rovescio del muro della navata
    for q in [-1.0f32, 1.0] {
        s.within(wall(vec3(x * (near + deep), 0.0, z + q * R), Vec3::NEG_Z * q), |s| {
            rect(s, -deep, deep, 0.0, CHAPEL, 0.0, mat::MARBLE);
            inlay(s, -deep + 0.25, deep - 0.25, 0.42, 2.66, 0.07, mat::VERDE, None);
            block(s, -deep, deep, 0.0, 0.24, 0.06, 0.01, mat::VERDE);
        });
    }
    s.within(wall(vec3(x * near, 0.0, z), Vec3::X * x), |s| {
        for q in [-1.0f32, 1.0] {
            let (a, b) = (q * ARCH, q * R);
            rect(s, a.min(b), a.max(b), 0.0, CHAPEL, 0.0, mat::MARBLE);
        }
        for k in 0..16 {
            let on = |k: usize, r: f32| (vec2(0.0, CHAPEL) + Vec2::from_angle(k as f32 / 16.0 * PI) * r).extend(0.0);
            s.flat(&[on(k, ARCH), on(k, R), on(k + 1, R), on(k + 1, ARCH)], Vec3::Z, mat::MARBLE);
        }
    });
    // pavimento: un tappeto di marmo del colore della cappella
    let w = (far - AISLE) * 0.5;
    let c = x * (AISLE + w);
    tile(s, c, z, w, R, mat::MARBLE);
    let m = [mat::ROSA, mat::VERDE, mat::ROSA][bay];
    let at = vec3(c, 0.004, z);
    for (hx, hz, y, m) in [(w - 0.25, R - 0.6, 0.0, m), (w - 0.40, R - 0.75, 0.004, mat::MARBLE), (w - 0.5, R - 0.85, 0.008, m)] {
        let p = at + Vec3::Y * y;
        s.flat(&[p + vec3(-hx, 0.0, -hz), p + vec3(hx, 0.0, -hz), p + vec3(hx, 0.0, hz), p + vec3(-hx, 0.0, hz)], Vec3::Y, m);
    }
}

fn crossing(s: &mut Smith) {
    let a = DOME.1;
    let half = a * SIDE;
    for k in 0..8 {
        s.within(side(DOME, k), |s| {
            let wall_up = SPRING;
            if k == 0 {
                arched(s, half, wall_up, TRIUMPH, TRIUMPH_UP, 0.4, mat::MARBLE);
                voussoirs(s, vec2(0.0, TRIUMPH_UP), (TRIUMPH, TRIUMPH + 0.5), (-0.02, 0.14), 31, [mat::MARBLE, mat::VERDE]);
                for q in [-1.0f32, 1.0] {
                    for j in 0..12 {
                        let y = j as f32 * TRIUMPH_UP / 12.0;
                        let (a, b) = (q * TRIUMPH, q * (TRIUMPH + 0.5));
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, a.min(b), a.max(b), y, y + TRIUMPH_UP / 12.0, 0.14, 0.006, m);
                    }
                }
            } else {
                rect(s, -half, half, 0.0, wall_up, 0.0, mat::MARBLE);
                block(s, -half, half, 0.0, 0.45, 0.16, 0.03, mat::VERDE);
                let arch = (3.1, 4.3);
                voussoirs(s, vec2(0.0, arch.1), (arch.0, arch.0 + 0.45), (-0.02, 0.14), 27, [mat::MARBLE, mat::VERDE]);
                for q in [-1.0f32, 1.0] {
                    let (a, b) = (q * arch.0, q * (arch.0 + 0.45));
                    for j in 0..10 {
                        let y = 0.45 + j as f32 * (arch.1 - 0.45) / 10.0;
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, a.min(b), a.max(b), y, y + (arch.1 - 0.45) / 10.0, 0.14, 0.006, m);
                    }
                }
                if k == 4 {
                    doors(s);
                } else {
                    window(s, 0.0, 2.2, 4.3, 1.25);
                    for q in [-1.0f32, 1.0] {
                        let (a, b) = (q * 1.75, q * 2.95);
                        inlay(s, a.min(b), a.max(b), 0.70, 1.85, 0.08, mat::VERDE, Some(mat::ROSA));
                        inlay(s, a.min(b), a.max(b), 2.1, 4.3, 0.08, mat::VERDE, None);
                    }
                    inlay(s, -1.55, 1.55, 0.70, 1.85, 0.08, mat::VERDE, Some(mat::ROSA));
                }
            }
            for q in [-1.0f32, 1.0] {
                pilaster(s, q * (half - 0.42), 0.38, 0.0, 7.0, 0.34, mat::MARBLE);
                let (a, b) = (q * 3.75, q * (half - 0.95));
                inlay(s, a.min(b), a.max(b), 0.7, 3.4, 0.08, mat::VERDE, None);
                inlay(s, a.min(b), a.max(b), 3.7, 6.7, 0.08, mat::VERDE, None);
            }
            cornice(s, -half, half, 7.3, 1.5);
            // il tamburo, con gli occhi
            for q in [-1.0f32, 1.0] {
                let (a, b) = (q * 1.7, q * (half - 0.5));
                inlay(s, a.min(b), a.max(b), 8.25, 9.75, 0.09, mat::VERDE, Some(mat::ROSA));
            }
            disc(s, vec3(0.0, 9.0, 0.03), 0.92, mat::PANE);
            rose(s, vec3(0.0, 9.0, 0.03), 0.92);
            cornice(s, -half, half, SPRING - 0.55, 1.2);
            let bands = [mat::ROSA, mat::FRESCO, mat::FRESCO, mat::PLASTER_C, mat::FRESCO, mat::FRESCO, mat::FRESCO, mat::ROSA];
            web(s, a, 1.6, EYE, SPRING, &bands, 0.34, true);
            // le stelle: più fitte verso l'occhio
            let last = closing(a, 1.6, EYE);
            for (row, n, r) in [(0.5, 7, 0.34), (1.33, 8, 0.24), (1.66, 7, 0.18), (2.33, 7, 0.24), (2.66, 6, 0.18), (3.5, 5, 0.40), (4.4, 5, 0.24), (4.8, 4, 0.18), (5.4, 4, 0.24), (6.4, 3, 0.24), (7.5, 2, 0.22)] {
                let f = last * row / 8.0;
                let p = profile(a, 1.6, f);
                let nrm = vec3(0.0, -f.sin(), f.cos());
                for j in 0..n {
                    let x = ((j as f32 + 0.5) / n as f32 * 2.0 - 1.0) * p.x * SIDE * 0.9;
                    star(s, vec3(x, SPRING + p.y, a - p.x) + nrm * 0.10, nrm, r, mat::GILT);
                }
            }
        });
    }
    let top = SPRING + profile(a, 1.6, closing(a, 1.6, EYE)).y;
    lantern(s, DOME.0 + Vec3::Y * top, EYE * 1.10, 3.0);
    floor(s);
}
/// Il portone di bronzo dorato, a dieci formelle come quello del Ghiberti.
fn doors(s: &mut Smith) {
    let (w, up) = (2.5, 4.3);
    rect(s, -w, w, 0.0, up, 0.02, mat::DARK);
    block(s, -w, w, up, up + 0.28, 0.24, 0.02, mat::MARBLE);
    for q in [-1.0f32, 1.0] {
        let (a, b) = (q * w, q * (w + 0.3));
        block(s, a.min(b), a.max(b), 0.0, up + 0.28, 0.22, 0.02, mat::VERDE);
        let (a, b) = (q * 0.03, q * (w - 0.03));
        block(s, a.min(b), a.max(b), 0.05, up - 0.04, 0.10, 0.01, mat::BRASS);
        for k in 0..5 {
            let y = 0.18 + k as f32 * 0.82;
            let (a, b) = (q * 0.34, q * (w - 0.34));
            let (x0, x1) = (a.min(b), a.max(b));
            block(s, x0, x1, y, y + 0.70, 0.13, 0.01, mat::GILT);
            for (x0, x1, y0, y1) in [(x0, x1, y, y + 0.05), (x0, x1, y + 0.65, y + 0.70), (x0, x0 + 0.05, y, y + 0.70), (x1 - 0.05, x1, y, y + 0.70)] {
                block(s, x0, x1, y0, y1, 0.18, 0.005, mat::GILT);
            }
            // il rilievo: ali, raggi e colline, appena accennati
            let mid = vec3((x0 + x1) * 0.5, y + 0.28, 0.13);
            for j in 0..7 {
                let t = PI * (j as f32 + 0.5) / 7.0;
                let d = vec3(t.cos() * 0.75, t.sin() * 0.34, 0.0);
                let r = 0.6 + 0.4 * hash3(IVec3::new(j, k as i32, q as i32), 91);
                s.bx_from(mid + d * 0.35, mid + d * r, vec2(0.03, 0.025), mat::GILT);
            }
            s.rod(mid - Vec3::Z * 0.02, mid + Vec3::Z * 0.06, 0.09, 12, mat::GILT);
            for e in [0.16, w - 0.16] {
                s.rod(vec3(q * e, y + 0.35, 0.08), vec3(q * e, y + 0.35, 0.17), 0.06, 10, mat::GILT);
            }
        }
        let c = vec3(q * 0.20, 2.0, 0.20);
        let loop_: Vec<Vec3> = (0..=16).map(|k| c + (Vec2::from_angle(k as f32 / 16.0 * TAU) * 0.13).extend(0.0)).collect();
        s.wire(&loop_, 0.018, 8, mat::BRASS);
    }
    block(s, -w, w, 0.0, 0.05, 0.3, 0.0, mat::MARBLE);
    // nella lunetta, i raggi
    for k in 0..15 {
        let t = PI * (k as f32 + 0.5) / 15.0;
        let d = vec3(t.cos(), t.sin(), 0.0);
        let c = vec3(0.0, up + 0.30, 0.04);
        s.bx_from(c + d * 0.7, c + d * if k % 2 == 0 { 2.6 } else { 2.0 }, vec2(0.05, 0.03), mat::GILT);
    }
    s.rod(vec3(0.0, up + 0.30, 0.0), vec3(0.0, up + 0.30, 0.14), 0.5, 28, mat::GILT);
}
/// Il pavimento della sala: marmi in cerchi ottagonali attorno alla vasca, e la vasca.
fn floor(s: &mut Smith) {
    let c = DOME.0;
    let (hx, hz) = (0.375, BASIN.y / 18.0);
    for i in -20..20i32 {
        for k in -20..20i32 {
            let (x, z) = ((i as f32 + 0.5) * hx * 2.0, (k as f32 + 0.5) * hz * 2.0);
            if x.abs() < BASIN.x && z.abs() < BASIN.y {
                continue;
            }
            let left = octagon(vec2(x, z), DOME.1);
            if left < -0.7 || z > DOME.1 {
                continue;
            }
            let band = (left / 0.75).round() as i32;
            let m = match band {
                i32::MIN..=0 => mat::VERDE,
                1 => mat::ROSA,
                _ if i.rem_euclid(4) == 0 && k.rem_euclid(4) == 0 => mat::VERDE,
                _ if i.rem_euclid(4) == 2 && k.rem_euclid(4) == 2 => mat::ROSA,
                _ => mat::MARBLE,
            };
            tile(s, c.x + x, c.z + z, hx, hz, m);
        }
    }
    // la sponda d'oro e le pareti della vasca
    for (at, n, half) in [
        (vec3(0.0, 0.0, BASIN.y), Vec3::NEG_Z, BASIN.x),
        (vec3(0.0, 0.0, -BASIN.y), Vec3::Z, BASIN.x),
        (vec3(BASIN.x, 0.0, 0.0), Vec3::NEG_X, BASIN.y),
        (vec3(-BASIN.x, 0.0, 0.0), Vec3::X, BASIN.y),
    ] {
        s.within(wall(c + at, n), |s| {
            rect(s, -half, half, -DEPTH, 0.0, 0.0, mat::VERDE);
            s.bx(vec3(0.0, 0.0, -0.09), vec3(half + 0.20, 0.022, 0.11), 0.008, mat::GILT);
            s.bx(vec3(0.0, 0.0, -0.34), vec3(half + 0.42, 0.010, 0.05), 0.0, mat::GILT);
        });
    }
}
/// Il pavimento del battistero: otto spicchi in cerchi di marmo.
fn rosette(s: &mut Smith) {
    let rings = [0.0, 2.05, 2.5, 3.1, 3.3, 4.3, 4.5, 5.2, FONT.1];
    for k in 0..8 {
        let t = (k as f32 + 0.5) * TAU / 8.0;
        let n = 6;
        for (j, r) in rings.windows(2).enumerate() {
            for i in 0..n {
                let m = match j {
                    1 | 3 | 5 => mat::VERDE,
                    4 if (i + k) % 2 == 0 => mat::ROSA,
                    7 if (i + k) % 2 == 0 => mat::VERDE,
                    _ => mat::MARBLE,
                };
                // sul lato dell'ottagono, tra un angolo e l'altro
                let edge = |i: usize, r: f32| {
                    let c = |t: f32| vec3(t.sin(), 0.0, t.cos()) * r * (1.0 + SIDE * SIDE).sqrt();
                    FONT.0 + c(t).lerp(c(t + TAU / 8.0), i as f32 / n as f32)
                };
                s.flat(&[edge(i, r[0]), edge(i, r[1]), edge(i + 1, r[1]), edge(i + 1, r[0])], Vec3::Y, m);
            }
        }
    }
}

/// Un piedistallo per le armature.
pub fn plinth(s: &mut Smith, at: Vec3) {
    s.within(Transform::from_translation(at), |s| {
        s.bx(Vec3::Y * 0.06, vec3(0.46, 0.06, 0.46), 0.02, mat::VERDE);
        s.bx(Vec3::Y * 0.42, vec3(0.36, 0.30, 0.36), 0.02, mat::MARBLE);
        for k in 0..4 {
            let q = Quat::from_rotation_y(k as f32 * FRAC_PI_2);
            s.within(Transform::from_rotation(q) * Transform::from_xyz(0.0, 0.0, 0.36), |s| inlay(s, -0.28, 0.28, 0.2, 0.64, 0.04, mat::VERDE, Some(mat::ROSA)));
        }
        s.bx(Vec3::Y * 0.75, vec3(0.42, 0.035, 0.42), 0.015, mat::GILT);
    });
}
/// Dove stanno: il primo porta l'armatura di adesso, gli altri aspettano.
pub const PLINTHS: [Vec3; 3] = [Vec3::new(7.7, 0.0, BAYS[0]), Vec3::new(7.7, 0.0, BAYS[0] + 1.6), Vec3::new(7.7, 0.0, BAYS[0] - 1.6)];

/// Tutta la cattedrale, in due pezzi: la sala della guerra, e battistero e navata.
pub fn all() -> [Mesh; 2] {
    let mut a = Smith::default();
    crossing(&mut a);
    let mut b = Smith::default();
    baptistery(&mut b);
    rosette(&mut b);
    nave(&mut b);
    for p in PLINTHS {
        plinth(&mut b, p);
    }
    [a.done(), b.done()]
}
