//! I muri della cattedrale: marmi bianchi, verdi e rosa, archi a tutto sesto, volte e cupola a spicchi come nella Firenze
//! di Brunelleschi. Le misure stanno in `sim::depot`, che tiene chi cammina dentro; qui c'è solo ciò che si vede.
use super::smith::Smith;
use crate::sim::depot::{AISLE, ARCH, BASIN, BAYS, DAIS, DEEP, DOME, FONT, NAVE, GATE, PORTAL, STEPS, TRIUMPH, octagon, tread};
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Mezzo lato di un ottagono di apotema uno.
const SIDE: f32 = 0.414_213_57;
/// Dove comincia la cupola, e quanto è largo l'occhio in cima.
pub const SPRING: f32 = 22.0;
pub const EYE: f32 = 2.6;
/// Il battistero: dove finiscono i muri, e l'occhio da cui scende il raggio.
pub const FONT_WALL: f32 = 13.4;
pub const FONT_EYE: f32 = 1.3;
/// La navata: imposta degli archi delle cappelle, ballatoio, imposta della volta.
const CHAPEL: f32 = 5.4;
const WALKWAY: f32 = 10.2;
pub const VAULT: f32 = 17.6;
const TRIUMPH_UP: f32 = 9.4;
const PORTAL_UP: f32 = 4.2;
/// Quanto è fonda la vasca della mappa.
pub const DEPTH: f32 = 4.4;
/// Quanto è slanciata la cupola grande.
const QUINT: f32 = 1.6;

/// Un muro: si lavora con x lungo il muro, y in su, z verso la stanza. `n` guarda la stanza.
pub fn wall(c: Vec3, n: Vec3) -> Transform {
    Transform::from_translation(c).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(n), Vec3::Y, n)))
}
/// Il lato `k` di una sala ottagonale; lo zero guarda a sud, il quarto a nord.
pub fn side(room: (Vec3, f32), k: usize) -> Transform {
    let t = k as f32 * TAU / 8.0;
    let out = vec3(t.sin(), 0.0, t.cos());
    wall(room.0 + out * room.1, -out)
}
pub fn rect(s: &mut Smith, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, m: u8) {
    if x1 - x0 > 1e-3 && y1 - y0 > 1e-3 {
        s.flat(&[vec3(x0, y0, z), vec3(x1, y0, z), vec3(x1, y1, z), vec3(x0, y1, z)], Vec3::Z, m);
    }
}
/// Una scatola dai suoi confini, che sporge dal muro fino a `z`.
pub fn block(s: &mut Smith, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, e: f32, m: u8) {
    let back = -0.02;
    s.bx(vec3((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z + back) * 0.5), vec3((x1 - x0) * 0.5, (y1 - y0) * 0.5, (z - back) * 0.5), e, m);
}
/// Specchiatura: una cornice sottile incastonata nel marmo, e volendo un campo di un altro colore.
pub fn inlay(s: &mut Smith, x0: f32, x1: f32, y0: f32, y1: f32, w: f32, frame: u8, field: Option<u8>) {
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
pub fn voussoirs(s: &mut Smith, c: Vec2, r: (f32, f32), z: (f32, f32), n: usize, m: [u8; 2]) {
    for k in 0..n {
        let at = |k: f32, r: f32| c + Vec2::from_angle(k / n as f32 * PI) * r;
        let (a, b) = (k as f32, k as f32 + 1.0);
        let p = [at(a, r.0), at(a, r.1), at(b, r.1), at(b, r.0)];
        s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &p, z, Vec2::ZERO, m[k % 2]);
    }
}
/// Il muro attorno a un arco: dal piede a `high`, tra `-half` e `half`, con l'intradosso fondo `deep`.
pub fn arched(s: &mut Smith, half: f32, high: f32, r: f32, up: f32, deep: f32, m: u8) {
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
pub fn pilaster(s: &mut Smith, x: f32, half: f32, y0: f32, y1: f32, out: f32, m: u8) {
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
/// Il ballatoio: mensole, lastra e balaustra alta come un uomo, che dice quanto è grande tutto il resto.
fn gallery(s: &mut Smith, x0: f32, x1: f32, y: f32) {
    const OUT: f32 = 1.05;
    let fit = |step: f32| ((x1 - x0) / step).round().max(1.0) as i32;
    let spot = |j: i32, n: i32| x0 + (j as f32 + 0.5) * (x1 - x0) / n as f32;
    block(s, x0, x1, y - 0.95, y - 0.62, 0.16, 0.02, mat::MARBLE);
    block(s, x0, x1, y - 0.62, y - 0.50, 0.22, 0.01, mat::VERDE);
    let n = fit(0.66);
    for j in 0..n {
        let x = spot(j, n);
        let shape = [vec2(0.0, -0.62), vec2(0.12, -0.60), vec2(0.34, -0.40), vec2(0.78, -0.30), vec2(0.92, -0.16), vec2(0.92, 0.0), vec2(0.0, 0.0)];
        s.pull(vec3(x, y, 0.0), (Vec3::Z, Vec3::Y), &shape, (-0.13, 0.13), Vec2::ZERO, mat::MARBLE);
    }
    block(s, x0, x1, y, y + 0.16, OUT, 0.02, mat::MARBLE);
    block(s, x0, x1, y + 0.16, y + 0.22, OUT + 0.06, 0.01, mat::MARBLE);
    let n = fit(0.34);
    for j in 0..n {
        let c = vec3(spot(j, n), y, OUT - 0.14);
        s.bx(c + Vec3::Y * 0.42, vec3(0.045, 0.20, 0.045), 0.0, mat::MARBLE);
        s.bx(c + Vec3::Y * 0.74, vec3(0.070, 0.12, 0.070), 0.0, mat::MARBLE);
        s.bx(c + Vec3::Y * 0.98, vec3(0.045, 0.12, 0.045), 0.0, mat::MARBLE);
    }
    let n = fit(3.2);
    for j in 0..=n {
        let x = x0 + j as f32 * (x1 - x0) / n as f32;
        s.bx(vec3(x, y + 0.70, OUT - 0.14), vec3(0.16, 0.50, 0.12), 0.01, mat::MARBLE);
    }
    s.bx(vec3((x0 + x1) * 0.5, y + 1.16, OUT - 0.14), vec3((x1 - x0) * 0.5, 0.06, 0.14), 0.02, mat::MARBLE);
}
/// Uno stendardo di guerra appeso al ballatoio: liso in fondo, con la stella cucita.
fn banner(s: &mut Smith, x: f32, top: f32, wide: f32, long: f32, seed: i32) {
    const N: usize = 18;
    let z = |u: f32, y: f32| 0.55 + 0.10 * (u * 9.0 + seed as f32).sin() * (0.3 + 0.7 * y) + 0.05 * (u * 21.0 + y * 3.0).sin() * y;
    s.rod(vec3(x - wide * 0.5 - 0.2, top, 0.55), vec3(x + wide * 0.5 + 0.2, top, 0.55), 0.05, 10, mat::BRASS);
    for q in [-1.0f32, 1.0] {
        s.rod(vec3(x + q * wide * 0.42, top, 0.55), vec3(x + q * wide * 0.42, top + 0.3, 0.05), 0.03, 6, mat::BRASS);
    }
    for k in 0..N {
        let (a, b) = (k as f32 / N as f32, (k as f32 + 1.0) / N as f32);
        // ogni striscia finisce dove s'è strappata
        let end = long * (1.0 - 0.10 * (1.0 - (a * 2.0 - 1.0).abs()) * 0.0 - 0.16 * hash3(IVec3::new(k as i32 / 2, seed, 3), 77) * (k % 3) as f32 * 0.5);
        let rows = 7;
        for j in 0..rows {
            let (v, w) = (j as f32 / rows as f32, (j as f32 + 1.0) / rows as f32);
            let at = |u: f32, v: f32| vec3(x + (u - 0.5) * wide, top - v * end, z(u, v));
            let hem = k == 0 || k == N - 1;
            let p = [at(a, v), at(b, v), at(b, w), at(a, w)];
            let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Z);
            let n = if n.z < 0.0 { -n } else { n };
            let m = if hem || j == 0 && k % 2 == 0 { mat::GILT } else { mat::PLASTER_E };
            s.flat(&p, n, m);
            s.flat(&p.map(|q| q - Vec3::Z * 0.01), -n, mat::PLASTER_E);
        }
    }
    star(s, vec3(x, top - long * 0.36, 0.82), Vec3::Z, wide * 0.27, mat::GILT);
    star(s, vec3(x, top - long * 0.36, 0.84), Vec3::Z, wide * 0.15, mat::PLASTER_E);
}
/// Una colonna tonda: base, fusto appena gonfio, capitello a foglie.
fn column(s: &mut Smith, c: Vec3, r: f32, high: f32, m: u8) {
    let cap = r * 2.3;
    let base = [(0.0, 0.0), (r * 1.42, 0.0), (r * 1.42, r * 0.35), (r * 1.30, r * 0.42), (r * 1.36, r * 0.60), (r * 1.12, r * 0.78), (r * 1.18, r * 0.92), (r, r * 1.05)];
    s.turn(c, &base.map(Vec2::from), (0.0, TAU), 24, true, 0.0, mat::MARBLE);
    let top = high - cap;
    let shaft = [(r, r * 1.05), (r * 1.02, high * 0.35), (r * 0.86, top), (r * 0.98, top + 0.02), (r * 0.98, top + 0.09), (r * 0.84, top + 0.10)];
    s.turn(c, &shaft.map(Vec2::from), (0.0, TAU), 24, true, 0.0, m);
    let bell = [(r * 0.84, top + 0.09), (r * 0.92, top + cap * 0.5), (r * 1.28, high - 0.14), (0.0, high - 0.14)];
    s.turn(c, &bell.map(Vec2::from), (0.0, TAU), 20, true, 0.0, mat::MARBLE);
    for (row, n) in [(0.0, 8), (0.34, 8)] {
        for k in 0..n {
            let d = Quat::from_rotation_y((k as f32 + row * 1.5) / n as f32 * TAU) * Vec3::X;
            let y = top + 0.10 + cap * row;
            s.bx_from(c + d * r * 0.9 + Vec3::Y * y, c + d * r * 1.22 + Vec3::Y * (y + cap * 0.40), vec2(r * 0.26, 0.02), mat::GILT);
        }
    }
    s.bx(c + Vec3::Y * (high - 0.07), vec3(r * 1.35, 0.07, r * 1.35), 0.01, mat::MARBLE);
}
/// Stella dorata a otto punte, piatta: due quadrati.
pub fn star(s: &mut Smith, c: Vec3, n: Vec3, r: f32, m: u8) {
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
        s.within(side(FONT, k), |s| {
            if k == 4 {
                arched(s, half, 8.2, PORTAL, PORTAL_UP, 0.4, mat::MARBLE);
                voussoirs(s, vec2(0.0, PORTAL_UP), (PORTAL, PORTAL + 0.42), (-0.02, 0.14), 19, [mat::MARBLE, mat::VERDE]);
                for x in [-1.0f32, 1.0] {
                    let (p, q) = (x * PORTAL, x * (PORTAL + 0.42));
                    for j in 0..10 {
                        let y = j as f32 * PORTAL_UP / 10.0;
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, p.min(q), p.max(q), y, y + PORTAL_UP / 10.0, 0.14, 0.01, m);
                    }
                }
            } else {
                rect(s, -half, half, 0.0, 8.2, 0.0, mat::MARBLE);
                block(s, -half, half, 0.0, 0.5, 0.18, 0.03, mat::VERDE);
                for x in [-1.0f32, 0.0, 1.0] {
                    inlay(s, x * 2.15 - 0.85, x * 2.15 + 0.85, 0.9, 3.2, 0.09, mat::VERDE, (x == 0.0).then_some(mat::ROSA));
                    inlay(s, x * 2.15 - 0.85, x * 2.15 + 0.85, 3.6, 5.9, 0.09, mat::VERDE, None);
                }
                // due colonne di granito per lato reggono l'architrave, staccate dal muro
                for x in [-1.08f32, 1.08] {
                    column(s, vec3(x, 0.0, 0.62), 0.34, 6.6, mat::VERDE);
                }
                block(s, -1.7, 1.7, 6.6, 7.2, 1.0, 0.03, mat::MARBLE);
            }
            for x in [-1.0f32, 1.0] {
                pilaster(s, x * (half - 0.26), 0.25, 0.0, 7.2, 0.30, mat::MARBLE);
            }
            cornice(s, -half, half, 7.2, 2.0);
            // il matroneo: dietro gli archi è buio
            rect(s, -half, half, 8.2, FONT_WALL, 0.0, mat::MARBLE);
            gallery(s, -half + 0.45, half - 0.45, 8.6);
            if k % 2 == 0 {
                window(s, 0.0, 9.9, 11.4, 0.85);
                for x in [-1.0f32, 1.0] {
                    inlay(s, x * 2.4 - 0.7, x * 2.4 + 0.7, 9.9, 12.2, 0.09, mat::VERDE, None);
                }
            } else {
                for x in [-1.0f32, 0.0, 1.0] {
                    rect(s, x * 1.9 - 0.6, x * 1.9 + 0.6, 9.0, 11.2, 0.02, mat::DARK);
                    let c = vec3(x * 1.9, 11.2, 0.02);
                    let p: Vec<Vec3> = (0..=12).map(|k| c + (Vec2::from_angle(k as f32 / 12.0 * PI) * 0.6).extend(0.0)).collect();
                    s.flat(&p, Vec3::Z, mat::DARK);
                    voussoirs(s, vec2(x * 1.9, 11.2), (0.6, 0.84), (-0.02, 0.14), 11, [mat::MARBLE, mat::VERDE]);
                    for q in [-0.72, 0.72] {
                        column(s, vec3(x * 1.9 + q, 9.0, 0.18), 0.10, 2.2, mat::MARBLE);
                    }
                }
            }
            cornice(s, -half, half, FONT_WALL - 0.75, 1.5);
            // i mosaici: oro annerito, e una fascia per ogni ordine di angeli
            let bands = [mat::GILT, mat::GILT, mat::FRESCO, mat::GILT, mat::ROSA, mat::GILT, mat::FRESCO, mat::GILT];
            web(s, a, 1.25, FONT_EYE, FONT_WALL, &bands, 0.16, true);
            let last = closing(a, 1.25, FONT_EYE);
            for (row, n, m) in [(0.9, 7, mat::MARBLE), (2.5, 6, mat::GILT), (4.5, 4, mat::GILT), (6.5, 2, mat::GILT)] {
                let f = last * row / 8.0;
                let p = profile(a, 1.25, f);
                for j in 0..n {
                    let x = ((j as f32 + 0.5) / n as f32 * 2.0 - 1.0) * p.x * SIDE * 0.9;
                    let nrm = vec3(0.0, -f.sin(), f.cos());
                    star(s, vec3(x, FONT_WALL + p.y, a - p.x) + nrm * 0.06, nrm, 0.30 * (p.x / a).max(0.4), m);
                }
            }
        });
    }
    // l'occhio: da qui scende il raggio
    let top = FONT_WALL + profile(a, 1.25, closing(a, 1.25, FONT_EYE)).y;
    lantern(s, FONT.0 + Vec3::Y * top, FONT_EYE * 1.10, 2.2);
    // l'altare: sei gradini consumati, il disco coi raggi
    let h = DAIS / STEPS as f32;
    for k in 0..STEPS {
        let (r, y) = (tread(k), h * k as f32);
        let m = if k == 2 { mat::VERDE } else { mat::MARBLE };
        let e = 0.025;
        let shape = [vec2(r, y), vec2(r, y + h - e), vec2(r - e, y + h), vec2(0.0, y + h)];
        s.turn(FONT.0, &shape, (0.0, TAU), 64, true, 0.0, m);
    }
    let c = FONT.0 + Vec3::Y * (DAIS + 0.004);
    for (r0, r1, m) in [(1.44, 1.60, mat::GILT), (0.34, 0.40, mat::GILT)] {
        ring(s, c, r0, r1, 48, m);
    }
    for k in 0..16 {
        let q = Quat::from_rotation_y(k as f32 / 16.0 * TAU);
        let r = if k % 2 == 0 { 1.40 } else { 1.05 };
        s.flat(&[vec3(0.42, 0.0, -0.05), vec3(r, 0.0, 0.0), vec3(0.42, 0.0, 0.05)].map(|p| c + q * p), Vec3::Y, mat::GILT);
    }
    // quattro candelabri agli angoli, e sopra l'altare i due cerchi che reggono il raggio
    for k in 0..4 {
        let t = (k as f32 + 0.5) * FRAC_PI_2;
        candelabrum(s, FONT.0 + vec3(t.sin(), 0.0, t.cos()) * 5.4);
        votive(s, FONT.0 + vec3((t - 0.35).sin(), 0.0, (t - 0.35).cos()) * 7.1, k);
    }
    for (r, y, w) in [(2.6, 8.4, 0.11), (1.8, 9.9, 0.08)] {
        let b = w * 1.6;
        let shape = [vec2(r - w, y - b), vec2(r + w, y - b), vec2(r + w, y + b), vec2(r - w, y + b), vec2(r - w, y - b)];
        s.turn(FONT.0, &shape, (0.0, TAU), 48, true, 0.0, mat::GILT);
        for k in 0..8 {
            let d = Quat::from_rotation_y(k as f32 / 8.0 * TAU) * Vec3::X;
            let p = FONT.0 + d * r + Vec3::Y * (y + b);
            s.bx_from(p - Vec3::Y * b * 2.2, p + Vec3::Y * 0.02, vec2(0.03, 0.03), mat::BRASS);
            s.rod(p, FONT.0 + d * 1.35 + Vec3::Y * (top + 0.1), 0.02, 6, mat::DARK);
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

/// Un banco di candele votive: tre file, la cera colata.
fn votive(s: &mut Smith, c: Vec3, seed: i32) {
    for j in 0..3 {
        let y = 0.62 + 0.16 * j as f32;
        s.bx(c + vec3(0.0, y, -0.20 * j as f32), vec3(0.62, 0.02, 0.10), 0.01, mat::IRON);
        for k in 0..9 {
            let r = |n: i32| hash3(IVec3::new(k, j, seed * 7 + n), 51);
            let h = 0.04 + 0.16 * r(0);
            let at = c + vec3((k as f32 - 4.0) * 0.135 + 0.03 * (r(1) - 0.5), y + 0.02, -0.20 * j as f32 + 0.05 * (r(2) - 0.5));
            s.rod(at, at + Vec3::Y * h, 0.022, 8, mat::TAPE);
            s.rod(at, at + Vec3::Y * 0.012, 0.04, 7, mat::TAPE);
            if r(3) > 0.2 {
                s.blade(&[(at + Vec3::Y * h, 0.004), (at + Vec3::Y * (h + 0.025), 0.010), (at + Vec3::Y * (h + 0.07), 0.001)], Vec3::Z, 0.010, mat::HALO);
            }
        }
    }
    for x in [-0.58, 0.58] {
        s.rod(c + vec3(x, 0.0, 0.05), c + vec3(x, 0.62, 0.0), 0.022, 6, mat::IRON);
        s.rod(c + vec3(x, 0.0, -0.45), c + vec3(x, 0.94, -0.40), 0.022, 6, mat::IRON);
    }
}
/// Una lampada appesa alla volta: la catena lunga dice quanto è alta la sala.
fn pendant(s: &mut Smith, c: Vec3, top: f32, r: f32) {
    let b = r * 0.10;
    for (q, y) in [(1.0, 0.0), (0.55, r * 0.55)] {
        let (r, w) = (r * q, b * 0.6);
        let p = [vec2(r - w, y - b), vec2(r + w, y - b), vec2(r + w, y + b), vec2(r - w, y + b), vec2(r - w, y - b)];
        s.turn(c, &p, (0.0, TAU), 32, true, 0.0, mat::BRASS);
        let n = if q == 1.0 { 12 } else { 6 };
        for k in 0..n {
            let d = Quat::from_rotation_y(k as f32 / n as f32 * TAU) * Vec3::X;
            let at = c + d * r + Vec3::Y * (y + b);
            s.rod(at, at + Vec3::Y * 0.20, 0.032, 8, mat::TAPE);
            s.blade(&[(at + Vec3::Y * 0.20, 0.008), (at + Vec3::Y * 0.25, 0.022), (at + Vec3::Y * 0.36, 0.001)], Vec3::Z, 0.022, mat::HALO);
            if k % 3 == 0 {
                s.rod(at, c + Vec3::Y * r * 2.0, 0.014, 5, mat::IRON);
            }
        }
    }
    let n = ((top - c.y - r * 2.0) / 0.5) as i32;
    for k in 0..n {
        let y = c.y + r * 1.3 + k as f32 * 0.5;
        let turn = if k % 2 == 0 { vec3(0.05, 0.27, 0.016) } else { vec3(0.016, 0.27, 0.05) };
        s.bx(vec3(c.x, y + 0.25, c.z), turn, 0.0, mat::IRON);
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
                arched(s, half, WALKWAY, ARCH, CHAPEL, 0.6, mat::MARBLE);
                voussoirs(s, vec2(0.0, CHAPEL), (ARCH, ARCH + 0.50), (-0.02, 0.14), 23, [mat::MARBLE, mat::VERDE]);
                voussoirs(s, vec2(0.0, CHAPEL), (ARCH + 0.50, ARCH + 0.60), (-0.02, 0.19), 23, [mat::MARBLE, mat::MARBLE]);
                for q in [-1.0f32, 1.0] {
                    for j in 0..11 {
                        let y = j as f32 * CHAPEL / 11.0;
                        let (a, b) = (q * ARCH, q * (ARCH + 0.50));
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, a.min(b), a.max(b), y, y + CHAPEL / 11.0, 0.14, 0.008, m);
                    }
                    let c = vec3(q * (half - 1.25), 8.5, 0.015);
                    disc(s, c, 0.50, mat::VERDE);
                    disc(s, c + Vec3::Z * 0.01, 0.38, mat::ROSA);
                    star(s, c + Vec3::Z * 0.02, Vec3::Z, 0.28, mat::GILT);
                }
                // l'ordine di sopra: muro, occhio di vetro, specchiature
                gallery(s, -half + 0.62, half - 0.62, WALKWAY);
                rect(s, -half, half, WALKWAY, VAULT, 0.0, mat::MARBLE);
                let c = vec3(0.0, 14.2, 0.04);
                disc(s, c, 1.65, mat::PANE);
                rose(s, c, 1.65);
                for q in [-1.0f32, 1.0] {
                    let (a, b) = (q * 2.45, q * 3.85);
                    inlay(s, a.min(b), a.max(b), 11.9, 16.2, 0.10, mat::VERDE, None);
                }
                cornice(s, -half, half, VAULT - 0.95, 1.9);
            });
            chapel(s, x, z, bay);
        }
        // le lesene giganti tra una cappella e l'altra, e agli estremi
        for k in 0..4 {
            let z = BAYS[0] + pitch * (0.5 - k as f32);
            s.within(wall(vec3(x * AISLE, 0.0, z), Vec3::NEG_X * x), |s| {
                pilaster(s, 0.0, 0.58, 0.0, WALKWAY - 0.1, 0.42, mat::MARBLE);
                pilaster(s, 0.0, 0.50, WALKWAY, VAULT - 0.9, 0.34, mat::MARBLE);
                if k == 0 || k == 3 {
                    banner(s, 0.0, WALKWAY - 0.9, 1.5, 6.2, k as i32 * 3 + x as i32);
                }
            });
        }
        for z in [pitch * 0.5, -pitch * 0.5] {
            // i piedistalli delle statue
            let c = vec3(x * (AISLE - 1.55), 0.0, z);
            s.bx(c + Vec3::Y * 0.14, vec3(1.05, 0.14, 1.05), 0.03, mat::VERDE);
            s.bx(c + Vec3::Y * 0.90, vec3(0.86, 0.62, 0.86), 0.02, mat::MARBLE);
            s.bx(c + Vec3::Y * 1.58, vec3(1.02, 0.09, 1.02), 0.04, mat::MARBLE);
            s.within(wall(c - Vec3::X * x * 0.86, Vec3::NEG_X * x), |s| inlay(s, -0.62, 0.62, 0.45, 1.36, 0.06, mat::VERDE, Some(mat::ROSA)));
        }
        for z in [BAYS[0] - 3.3, BAYS[2] + 3.3] {
            votive(s, vec3(x * (AISLE - 0.75), 0.0, z), z as i32);
        }
    }
    for z in BAYS {
        pendant(s, vec3(0.0, 6.6, z), VAULT + AISLE, 1.35);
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
            voussoirs(s, vec2(0.0, VAULT), (AISLE - 0.42, AISLE + 0.05), (-0.5, 0.5), 31, [mat::MARBLE, mat::VERDE]);
        });
    }
    let rows = 9;
    for bay in BAYS {
        for i in 0..rows {
            let f = (i as f32 + 0.5) / rows as f32 * PI;
            let (d, t) = (Vec2::from_angle(f), Vec2::from_angle(f + FRAC_PI_2));
            let c = vec2(0.0, VAULT) + d * (AISLE - 0.10);
            let cols = 3;
            let step = (pitch - 1.0) / cols as f32;
            for j in 0..cols {
                let z = bay + (j as f32 - 1.0) * step;
                // il cassettone: x lungo la navata, y lungo la curva, z verso il basso
                let q = Quat::from_mat3(&Mat3::from_cols(t.extend(0.0).cross((-d).extend(0.0)), t.extend(0.0), (-d).extend(0.0)));
                s.within(Transform::from_translation(c.extend(z)).with_rotation(q), |s| {
                    let (w, h) = (step * 0.5, AISLE * PI / rows as f32 * 0.5);
                    for (x0, x1, y0, y1) in [(-w, w, -h, -h + 0.24), (-w, w, h - 0.24, h), (-w, -w + 0.24, -h, h), (w - 0.24, w, -h, h)] {
                        block(s, x0, x1, y0, y1, 0.24, 0.0, mat::MARBLE);
                    }
                    let (w, h) = (w - 0.36, h - 0.36);
                    for (x0, x1, y0, y1) in [(-w, w, -h, -h + 0.05), (-w, w, h - 0.05, h), (-w, -w + 0.05, -h, h), (w - 0.05, w, -h, h)] {
                        block(s, x0, x1, y0, y1, 0.0, 0.0, mat::GILT);
                    }
                    star(s, Vec3::ZERO, Vec3::Z, 0.52, mat::GILT);
                });
            }
        }
    }
    // i due capi: verso il battistero e verso la cupola
    for (z, n, r, up) in [(south, Vec3::NEG_Z, PORTAL, PORTAL_UP), (north, Vec3::Z, TRIUMPH, TRIUMPH_UP)] {
        s.within(wall(vec3(0.0, 0.0, z), n), |s| {
            arched(s, AISLE, VAULT + AISLE, r, up, 0.4, mat::MARBLE);
            voussoirs(s, vec2(0.0, up), (r, r + 0.6), (-0.02, 0.16), if r > 3.0 { 41 } else { 19 }, [mat::MARBLE, mat::VERDE]);
            voussoirs(s, vec2(0.0, up), (r + 0.6, r + 0.74), (-0.02, 0.22), 41, [mat::MARBLE, mat::MARBLE]);
            for q in [-1.0f32, 1.0] {
                for j in 0..16 {
                    let y = j as f32 * up / 16.0;
                    let (a, b) = (q * r, q * (r + 0.6));
                    let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                    block(s, a.min(b), a.max(b), y, y + up / 16.0, 0.16, 0.008, m);
                }
                if r < 3.0 {
                    let (a, b) = (q * 3.7, q * 6.6);
                    inlay(s, a.min(b), a.max(b), 0.7, 4.4, 0.12, mat::VERDE, Some(mat::ROSA));
                    inlay(s, a.min(b), a.max(b), 4.9, 8.6, 0.12, mat::VERDE, None);
                }
            }
            if r < 3.0 {
                gallery(s, -AISLE + 1.1, AISLE - 1.1, WALKWAY);
                // il rosone tondo di Firenze, senza trafori gotici
                let c = vec3(0.0, 17.0, 0.04);
                disc(s, c, 3.2, mat::PANE);
                rose(s, c, 3.2);
            } else {
                let c = vec3(0.0, 20.4, 0.04);
                disc(s, c, 2.2, mat::PANE);
                rose(s, c, 2.2);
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
        lay(s, x * 6.5, mid, 0.26, long, 0.004, mat::VERDE);
        lay(s, x * 7.0, mid, 0.08, long, 0.004, mat::ROSA);
        lay(s, x * 1.55, mid, 0.08, long, 0.004, mat::VERDE);
    }
    lay(s, 0.0, mid, 1.15, long, 0.004, mat::ROSA);
    for (j, z) in BAYS.into_iter().enumerate() {
        let c = vec3(0.0, 0.008, z);
        ring(s, c, 0.0, 4.20, 72, mat::MARBLE);
        let c = c + Vec3::Y * 0.004;
        ring(s, c, 3.80, 4.20, 72, mat::VERDE);
        ring(s, c, 2.75, 3.60, 72, mat::ROSA);
        ring(s, c, 2.50, 2.58, 64, mat::GILT);
        for k in 0..16 {
            // una stella per campata, girata ogni volta
            let q = Quat::from_rotation_y((k as f32 + j as f32 * 0.5) / 16.0 * TAU);
            let r = if k % 2 == 0 { 2.34 } else { 1.52 };
            let m = if k % 2 == 0 { mat::VERDE } else { mat::GILT };
            let y = Vec3::Y * if k % 2 == 0 { 0.004 } else { 0.0 };
            s.flat(&[vec3(0.0, 0.0, 0.0), vec3(r * 0.42, 0.0, -0.32), vec3(r, 0.0, 0.0), vec3(r * 0.42, 0.0, 0.32)].map(|p| c + y + q * p), Vec3::Y, m);
        }
        if j < 2 {
            lay(s, 0.0, z - pitch * 0.5, 6.2, 0.08, 0.016, mat::VERDE);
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
    const R: f32 = 3.7;
    let (near, far) = (AISLE + 0.6, DEEP);
    let deep = (far - near) * 0.5;
    s.within(wall(vec3(x * far, 0.0, z), Vec3::NEG_X * x), |s| {
        rect(s, -R, R, 0.0, CHAPEL, 0.0, mat::MARBLE);
        for k in 0..16 {
            let on = |k: usize| (vec2(0.0, CHAPEL) + Vec2::from_angle(k as f32 / 16.0 * PI) * R).extend(0.0);
            s.flat(&[vec3(0.0, CHAPEL, 0.0), on(k), on(k + 1)], Vec3::Z, mat::MARBLE);
        }
        disc(s, vec3(0.0, 7.0, 0.03), 1.05, mat::PANE);
        rose(s, vec3(0.0, 7.0, 0.03), 1.05);
        cornice(s, -R, R, CHAPEL - 0.45, 0.9);
        block(s, -R, R, 0.0, 0.24, 0.06, 0.01, mat::VERDE);
        for j in 0..3 {
            let u = (j as f32 - 1.0) * 2.4;
            inlay(s, u - 1.05, u + 1.05, 0.6, 4.6, 0.07, mat::VERDE, if j == 1 { Some(mat::ROSA) } else { None });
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
            inlay(s, -deep + 0.35, deep - 0.35, 0.6, 4.6, 0.07, mat::VERDE, None);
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
            if k == 0 {
                arched(s, half, SPRING, TRIUMPH, TRIUMPH_UP, 0.4, mat::MARBLE);
                voussoirs(s, vec2(0.0, TRIUMPH_UP), (TRIUMPH, TRIUMPH + 0.6), (-0.02, 0.18), 41, [mat::MARBLE, mat::VERDE]);
                for q in [-1.0f32, 1.0] {
                    for j in 0..16 {
                        let y = j as f32 * TRIUMPH_UP / 16.0;
                        let (a, b) = (q * TRIUMPH, q * (TRIUMPH + 0.6));
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, a.min(b), a.max(b), y, y + TRIUMPH_UP / 16.0, 0.18, 0.008, m);
                    }
                }
            } else {
                // le tribune: un arcone cieco, e dentro l'ordine piccolo
                let (r, up) = (5.0, 6.4);
                arched(s, half, SPRING, r, up, 1.1, mat::MARBLE);
                voussoirs(s, vec2(0.0, up), (r, r + 0.7), (-0.02, 0.20), 37, [mat::MARBLE, mat::VERDE]);
                for q in [-1.0f32, 1.0] {
                    for j in 0..12 {
                        let y = j as f32 * up / 12.0;
                        let (a, b) = (q * r, q * (r + 0.7));
                        let m = if j % 2 == 0 { mat::MARBLE } else { mat::VERDE };
                        block(s, a.min(b), a.max(b), y, y + up / 12.0, 0.20, 0.008, m);
                    }
                }
                s.within(Transform::from_xyz(0.0, 0.0, -1.1), |s| {
                    if k == 6 {
                        // la porta della sala da ballo, coi due angoli di colonne
                        arched(s, r, up + r, GATE, 2.6, 4.6, mat::MARBLE);
                        voussoirs(s, vec2(0.0, 2.6), (GATE, GATE + 0.42), (-0.02, 0.16), 19, [mat::MARBLE, mat::VERDE]);
                        for x in [-1.0f32, 1.0] {
                            column(s, vec3(x * 2.15, 0.0, 0.42), 0.24, 4.2, mat::VERDE);
                            column(s, vec3(x * 4.3, 0.0, 0.42), 0.24, 4.2, mat::VERDE);
                            let (a, b) = (x * 2.6, x * 3.9);
                            inlay(s, a.min(b), a.max(b), 0.7, 3.7, 0.10, mat::VERDE, Some(mat::ROSA));
                            block(s, (x * 1.85).min(x * r), (x * 1.85).max(x * r), 4.15, 4.35, 0.62, 0.02, mat::MARBLE);
                        }
                        disc(s, vec3(0.0, 8.7, 0.03), 1.1, mat::PANE);
                        rose(s, vec3(0.0, 8.7, 0.03), 1.1);
                        return;
                    }
                    rect(s, -r, r, 0.0, up + r, 0.0, mat::MARBLE);
                    block(s, -r, r, 0.0, 0.6, 0.2, 0.03, mat::VERDE);
                    if k == 4 {
                        doors(s);
                    } else {
                        for x in [-1.0f32, 1.0] {
                            window(s, x * 2.5, 2.6, 5.6, 0.95);
                            inlay(s, x * 2.5 - 1.3, x * 2.5 + 1.3, 0.85, 2.1, 0.10, mat::VERDE, Some(mat::ROSA));
                        }
                        column(s, vec3(0.0, 0.0, 0.5), 0.30, 7.0, mat::VERDE);
                        for x in [-1.0f32, 1.0] {
                            column(s, vec3(x * 4.5, 0.0, 0.5), 0.30, 7.0, mat::VERDE);
                        }
                        block(s, -r, r, 7.0, 7.5, 0.85, 0.03, mat::MARBLE);
                        disc(s, vec3(0.0, 9.1, 0.03), 1.0, mat::PANE);
                        rose(s, vec3(0.0, 9.1, 0.03), 1.0);
                    }
                });
            }
            for q in [-1.0f32, 1.0] {
                pilaster(s, q * (half - 0.66), 0.60, 0.0, 12.0, 0.50, mat::MARBLE);
                pilaster(s, q * (half - 0.60), 0.52, 13.6, SPRING - 0.9, 0.40, mat::MARBLE);
            }
            cornice(s, -half, half, 12.0, 2.2);
            gallery(s, -half + 0.5, half - 0.5, 14.0);
            // il tamburo, con gli occhi grandi
            for q in [-1.0f32, 1.0] {
                let (a, b) = (q * 2.9, q * (half - 1.3));
                inlay(s, a.min(b), a.max(b), 15.6, 20.2, 0.13, mat::VERDE, Some(mat::ROSA));
            }
            disc(s, vec3(0.0, 18.0, 0.04), 2.1, mat::PANE);
            rose(s, vec3(0.0, 18.0, 0.04), 2.1);
            cornice(s, -half, half, SPRING - 0.95, 1.9);
            if k % 2 == 1 {
                for q in [-1.0f32, 1.0] {
                    banner(s, q * (half - 0.66), 11.6, 1.7, 7.6, k as i32 * 5 + q as i32);
                }
            }
        });
    }
    floor(s);
}
/// Quanto è alta la cupola, dall'imposta all'occhio.
pub fn rise() -> f32 {
    profile(DOME.1, QUINT, closing(DOME.1, QUINT, EYE)).y
}
/// Uno spicchio della cupola grande: l'affresco (coordinate nel foglio `assets/affresco.png`), e il suo costolone. Si
/// aprono uno per uno, quindi sono superfici a sé.
pub fn petal(k: usize) -> [Mesh; 2] {
    let at = side(DOME, k);
    let (a, last) = (DOME.1, closing(DOME.1, QUINT, EYE));
    const N: usize = 28;
    let (mut pos, mut nor, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    for j in 0..=N {
        let v = j as f32 / N as f32;
        let f = last * v;
        let p = profile(a, QUINT, f);
        let n = at.rotation * vec3(0.0, -f.sin(), f.cos());
        for x in [-1.0f32, 1.0] {
            pos.push((at * vec3(x * p.x * SIDE, SPRING + p.y, a - p.x)).to_array());
            nor.push(n.to_array());
            uv.push([((k % 4) as f32 + 0.5 + 0.498 * x * p.x / a) / 4.0, ((k / 4) as f32 + 0.999 - 0.998 * v) / 2.0]);
        }
        if j < N {
            let b = j as u32 * 2;
            idx.extend([b, b + 1, b + 3, b, b + 3, b + 2]);
        }
    }
    let sheet = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx));
    let mut s = Smith::default();
    s.within(at, |s| {
        let put = |f: f32, x: f32| {
            let p = profile(a, QUINT, f);
            vec3(x * p.x * SIDE, SPRING + p.y, a - p.x)
        };
        for j in 0..N {
            let (f, g) = (last * j as f32 / N as f32, last * (j as f32 + 1.0) / N as f32);
            let w = 0.24 + 0.34 * profile(a, QUINT, f).x / a;
            s.bx_from(put(f, 1.0), put(g, 1.0), vec2(w, w), mat::MARBLE);
        }
    });
    [sheet, s.done()]
}
/// Quanto è larga la sala a quest'altezza, dall'asse ai lati: sopra l'imposta la volta si stringe.
#[cfg(test)]
pub fn room(y: f32) -> f32 {
    if y < SPRING { DOME.1 } else { profile(DOME.1, QUINT, ((y - SPRING) / (DOME.1 * QUINT)).min(1.0).asin()).x.max(EYE) }
}
/// Il portone di bronzo dorato, a dieci formelle come quello del Ghiberti.
fn doors(s: &mut Smith) {
    let k = 1.75;
    s.within(Transform::from_scale(Vec3::splat(k)), doors_small);
}
fn doors_small(s: &mut Smith) {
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
    let (hx, hz) = (BASIN.x / 26.0, BASIN.y / 16.0);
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
            let band = (left / 1.1).round() as i32;
            let m = match band {
                i32::MIN..=0 => mat::ROSA,
                1 => mat::MARBLE,
                _ if i.rem_euclid(4) == 0 && k.rem_euclid(4) == 0 => mat::MARBLE,
                _ if i.rem_euclid(4) == 2 && k.rem_euclid(4) == 2 => mat::ROSA,
                _ => mat::VERDE,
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
    let rings = [0.0, 3.65, 4.2, 5.0, 5.3, 6.6, 6.9, 7.8, FONT.1];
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
pub const PLINTHS: [Vec3; 3] = [Vec3::new(12.5, 0.0, BAYS[0]), Vec3::new(12.5, 0.0, BAYS[0] + 2.2), Vec3::new(12.5, 0.0, BAYS[0] - 2.2)];

/// Un angelo di marmo alto cinque metri, le mani sulla spada piantata: è l'armatura di chi gioca, scolpita in pietra.
fn figure(hands: [Vec3; 2]) -> Mesh {
    use super::angel::{LIMBS, Limb::*, seat};
    use super::suit;
    let arm = |x: f32, hand: Vec3| {
        // due ossa dalla spalla alle mani giunte sul pomo
        let root = (suit::SHOULDER + Vec3::Y * suit::WAIST) * vec3(x, 1.0, 1.0);
        let (a, b) = suit::ARM;
        let d = (hand - root).clamp_length_max(a + b - 0.01);
        let along = (d.length_squared() + a * a - b * b) / (2.0 * d.length());
        let out = (vec3(x * 0.8, -0.6, 0.35)).reject_from(d).normalize();
        let elbow = root + d.normalize() * along + out * (a * a - along * along).max(0.0).sqrt();
        let aim = |from: Vec3, to: Vec3| {
            let y = (from - to).normalize();
            let z = Vec3::Z.reject_from(y).normalize();
            Transform::from_translation(from).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
        };
        [aim(root, elbow), aim(elbow, root + d), Transform::from_translation(root + d).with_rotation(Quat::from_rotation_x(0.5))]
    };
    let arms = [arm(1.0, hands[0]), arm(-1.0, hands[1])];
    let body = Vec3::Y * suit::WAIST;
    let hips = Vec3::Y * (suit::WAIST - suit::PELVIS);
    let (leg, shin) = suit::LEG;
    let mut all: Option<Mesh> = None;
    let parts: Vec<Option<Mesh>> = std::thread::scope(|s| {
        let jobs: Vec<_> = LIMBS
            .iter()
            .map(|(l, _)| {
                let l = *l;
                let at = match l {
                    Body | Waist => Transform::from_translation(body),
                    Hips => Transform::from_translation(hips),
                    Head | Halo | Rim | PadL | PadR | CrestL | CrestR | HemL | HemR => Transform::from_translation(body + seat(l)),
                    Tail | TassetL | TassetR | ApronL | ApronR => Transform::from_translation(hips + seat(l)),
                    Train => Transform::from_translation(hips + seat(Tail) + seat(l)),
                    FlapL => Transform::from_translation(hips + seat(ApronL) + seat(l)),
                    FlapR => Transform::from_translation(hips + seat(ApronR) + seat(l)),
                    ArmR | ArmL => arms[(l as u8 == ArmL as u8) as usize][0],
                    ForeR | ForeL => arms[(l as u8 == ForeL as u8) as usize][1],
                    HandR | HandL => arms[(l as u8 == HandL as u8) as usize][2],
                    LegL | LegR => Transform::from_translation(seat(LegR) * vec3(if l as u8 == LegL as u8 { -1.0 } else { 1.0 }, 1.0, 1.0)),
                    ShinL | ShinR => Transform::from_translation(seat(LegR) * vec3(if l as u8 == ShinL as u8 { -1.0 } else { 1.0 }, 1.0, 1.0) - Vec3::Y * leg),
                    FootL | FootR => Transform::from_translation(seat(LegR) * vec3(if l as u8 == FootL as u8 { -1.0 } else { 1.0 }, 1.0, 1.0) - Vec3::Y * (leg + shin)),
                    _ => return None,
                };
                Some(s.spawn(move || suit::made(l).map(|m| m.transformed_by(at))))
            })
            .collect();
        jobs.into_iter().map(|j| j.and_then(|j| j.join().unwrap())).collect()
    });
    for m in parts.into_iter().flatten() {
        match &mut all {
            Some(a) => _ = a.merge(&m),
            None => all = Some(m),
        }
    }
    // la testa: un elmo liscio con la croce in rilievo, come nell'affresco
    let mut s = Smith::default();
    let c = vec3(0.0, 1.98, -0.05);
    let shape = [(0.0, -0.20), (0.07, -0.19), (0.125, -0.10), (0.150, 0.03), (0.140, 0.12), (0.095, 0.20), (0.0, 0.23)];
    s.turn(c, &shape.map(Vec2::from), (0.0, TAU), 28, false, 0.0, mat::MARBLE);
    s.bx(c + vec3(0.0, 0.035, -0.128), vec3(0.100, 0.020, 0.030), 0.006, mat::MARBLE);
    s.bx(c + vec3(0.0, -0.05, -0.128), vec3(0.020, 0.105, 0.032), 0.006, mat::MARBLE);
    s.rod(c - Vec3::Y * 0.34, c - Vec3::Y * 0.10, 0.085, 18, mat::MARBLE);
    let mut out = all.unwrap();
    _ = out.merge(&s.done());
    out
}
/// Tutta la forma di una materia sola, qualunque cosa fosse.
fn cast(mut out: Mesh, m: u8) -> Mesh {
    if let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) = out.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        let id = super::mesh::id(m);
        c.iter_mut().for_each(|c| *c = [id, 0.0, 0.0, c[3]]);
    }
    if let Some(bevy::mesh::VertexAttributeValues::Float32x2(w)) = out.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        w.iter_mut().for_each(|w| *w = [0.0; 2]);
    }
    out
}
/// Chi mette i dischi nella sala da ballo: un angelo d'oro, le mani sui due piatti, le ali larghe.
pub fn dj() -> Mesh {
    let mut all = cast(figure([vec3(0.52, 1.02, -0.52), vec3(-0.52, 1.02, -0.52)]), mat::GILT);
    let mut s = Smith::default();
    for x in [-1.0f32, 1.0] {
        for (row, n, long, w) in [(0, 9, 1.25, 0.10), (1, 7, 0.75, 0.095)] {
            for k in 0..n {
                let u = k as f32 / (n - 1) as f32;
                let root = vec3(x * (0.18 + 0.85 * u), 1.62 + 0.55 * u, 0.30 + 0.04 * row as f32);
                let d = Quat::from_rotation_z(-x * (1.25 * (1.0 - u) + 0.15)) * Vec3::Y * vec3(1.0, 1.0, 1.0);
                let d = vec3(d.x.abs() * x, d.y * (2.0 * u - 1.0).max(-0.7), 0.05).normalize();
                let tip = root + d * long * (0.7 + 0.4 * u);
                s.blade(&[(root, w * 0.5), (root.lerp(tip, 0.3), w), (root.lerp(tip, 0.8), w), (tip, 0.005)], Vec3::Z, 0.03, mat::MARBLE);
            }
        }
        // le cuffie
        s.rod(vec3(x * 0.145, 1.99, -0.05), vec3(x * 0.20, 1.99, -0.05), 0.075, 18, mat::DARK);
    }
    s.wire(&(0..=10).map(|k| vec3(0.0, 1.99, -0.05) + (Vec2::from_angle(k as f32 / 10.0 * PI) * vec2(0.175, 0.245)).extend(0.0)).collect::<Vec<_>>(), 0.018, 8, mat::DARK);
    _ = all.merge(&s.done());
    all
}
/// Le mani sulla spada piantata.
fn colossus() -> Mesh {
    let mut out = figure([vec3(0.07, 1.17, -0.47), vec3(-0.07, 1.17, -0.47)]);
    let mut s = Smith::default();
    // lo spadone piantato
    let m = mat::MARBLE;
    s.blade(&[(vec3(0.0, 0.0, -0.50), 0.01), (vec3(0.0, 0.14, -0.50), 0.055), (vec3(0.0, 0.98, -0.50), 0.075)], Vec3::Z, 0.05, m);
    s.bx(vec3(0.0, 1.00, -0.50), vec3(0.24, 0.030, 0.035), 0.01, m);
    s.rod(vec3(0.0, 1.0, -0.50), vec3(0.0, 1.26, -0.50), 0.028, 10, m);
    s.rod(vec3(0.0, 1.26, -0.50), vec3(0.0, 1.33, -0.50), 0.050, 10, m);
    // le ali chiuse a riposo: tre ordini di penne
    for x in [-1.0f32, 1.0] {
        for (row, n, long, w) in [(0, 8, 1.55, 0.105), (1, 7, 0.95, 0.10), (2, 6, 0.52, 0.09)] {
            for k in 0..n {
                let u = k as f32 / (n - 1) as f32;
                let root = vec3(x * (0.16 + 0.52 * u), 1.72 + 0.42 * (u * PI * 0.72).sin() - 0.05 * row as f32, 0.34 + 0.05 * row as f32);
                let tip = root + vec3(x * (0.02 + 0.30 * u), -1.0, 0.10).normalize() * long * (0.75 + 0.35 * (u * PI).sin());
                let p = |t: f32| root.lerp(tip, t) + Vec3::Z * 0.06 * (t * PI).sin();
                s.blade(&[(p(0.0), w * 0.5), (p(0.25), w), (p(0.75), w * 1.05), (p(0.94), w * 0.6), (p(1.0), 0.005)], vec3(x * 0.25, 0.1, 1.0), 0.05, m);
            }
        }
    }
    _ = out.merge(&s.done());
    cast(out, m)
}
/// Le statue già al loro posto: quattro in navata, e due più grandi che guardano la mappa.
pub fn statues() -> Mesh {
    let one = colossus();
    let pitch = BAYS[0] - BAYS[1];
    let mut spots = vec![];
    for x in [-1.0f32, 1.0] {
        for z in [pitch * 0.5, -pitch * 0.5] {
            // guardano verso il centro, appena girate verso chi arriva
            spots.push((vec3(x * (AISLE - 1.55), 1.67, z), x * FRAC_PI_2 - x * 0.35, 2.15));
        }
    }
    let put = |(at, yaw, k): (Vec3, f32, f32)| one.clone().transformed_by(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(k)));
    let mut all = put(spots[0]);
    for s in &spots[1..] {
        _ = all.merge(&put(*s));
    }
    all
}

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
