//! Il bordo della zona: oltre una linea storta comincia il buio. Le ombre rallentano chi ci entra, lo consumano, e in
//! pochi secondi lo tirano sotto. I nemici non ci mettono piede.
//!
//! Il buio lo disegnano `gloom.wesl` e `skin.wesl` con la stessa formula di `depth`: se cambia qui, cambia anche là.
use super::soil::HALF;
use super::{DT, Ev, Out, Snd, World};
use bevy::math::{Vec2, Vec3, vec2, vec3};

/// Dove passa in media la linea, in metri dal centro.
pub const LINE: f32 = HALF - 70.0;
/// Quanto si scende camminando fin dove il buio è pieno.
pub const FALL: f32 = 9.0;

/// Secondi che ci mettono a tirare sotto chi è preso.
const SINK: f32 = 1.5;

/// Metri oltre la linea; negativi, quanti ne mancano.
pub fn depth(p: Vec2) -> f32 {
    let a = p.abs() / HALF;
    let far = a.max_element();
    if far * HALF < LINE * 0.85 {
        return far * HALF - LINE;
    }
    // un quadrato dagli angoli tondi
    let four = |v: f32| (v * v) * (v * v);
    let r = (four(a.x) * four(a.x) + four(a.y) * four(a.y)).sqrt().sqrt().sqrt() * HALF;
    r - LINE + 5.0 * (p.x * 0.031 + 1.0).sin() + 5.0 * (p.y * 0.027 + 2.0).sin() + 3.0 * ((p.x - p.y) * 0.06).sin()
}
/// Lo stesso punto, riportato almeno `back` metri prima della linea.
pub fn hold(p: Vec3, back: f32) -> Vec3 {
    let mut q = vec2(p.x, p.z);
    for _ in 0..4 {
        let d = depth(q) + back;
        if d <= 0.0 {
            break;
        }
        q -= q.normalize_or(Vec2::X) * (d + 0.01);
    }
    vec3(q.x, p.y, q.y)
}

impl World {
    pub(super) fn run_gloom(&mut self, out: &mut Out) {
        if self.shift.is_none() {
            return;
        }
        for p in &mut self.players {
            if p.hp <= 0.0 {
                continue;
            }
            if p.gloom >= 1.0 {
                // preso: non comanda più, e le braccia lo tirano sotto
                (p.prev, p.vel, p.since_hurt) = (p.pos, Vec3::ZERO, 0.0);
                p.pos.y -= (0.5 + 2.6 * (p.gloom - 1.0)) * DT;
                p.gloom += DT / SINK;
                if p.gloom >= 2.0 {
                    p.hp = 0.0;
                }
                continue;
            }
            let d = depth(vec2(p.pos.x, p.pos.z));
            if d <= 0.0 || p.drop || p.leap.is_some() {
                p.gloom = (p.gloom - 0.6 * DT).max(0.0);
                continue;
            }
            let was = p.gloom;
            p.gloom += DT * (0.10 + 0.012 * d);
            let past = |v: f32| was < v && p.gloom >= v;
            if past(0.02) {
                out.ev.push(Ev::Label("Turn back: the shadows will take you here".into()));
                out.ev.push(Ev::Sound(Snd::Groan, p.pos, 0.7));
            }
            for (k, v) in [0.25, 0.45, 0.62, 0.78, 0.9].into_iter().enumerate() {
                if past(v) {
                    out.ev.push(Ev::Sound(if k % 2 == 0 { Snd::Whoosh } else { Snd::Groan }, p.pos, 0.8 + 0.2 * v));
                    out.ev.push(Ev::Hurt);
                }
            }
            if p.gloom > 0.25 {
                p.hp = (p.hp - 34.0 * p.gloom * DT).max(1.0);
                p.since_hurt = p.since_hurt.min(0.6);
            }
            if p.gloom >= 1.0 {
                (p.gloom, p.vel) = (1.0, Vec3::ZERO);
                p.halo.open = None;
                out.ev.push(Ev::Sound(Snd::Roar, p.pos, 0.8));
            }
        }
    }
}
