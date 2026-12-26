//! I miracoli a schermo: l'aureola che si stringe sul mirino, le forme di attacchi, difese e movimenti, i segni
//! delle Piaghe, i pezzi da trovare.
//!
//! Ogni fotogramma si elenca da capo ciò che c'è da mostrare, leggendo la simulazione; le entità si riusano.
use super::angel::Limb;
use super::skin::{Plain, veil};
use super::suit::RIM;
use super::{Look, View};
use crate::sim::miracle::{
    Act, BEAT, CLOSE, Cast, Element, Form, Gift, Halo, LINGER, Line, Mark, Mouth, Piece, Plague, ROUNDS, SNAP, Sign,
    Ward,
};
use crate::sim::voxel::hash3;
use crate::sim::{DT, Ev, Input, Player, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// L'aureola davanti alla telecamera: a che distanza, quanto è larga all'inizio e quando si chiude.
const FAR: f32 = 0.5;
const WIDE: f32 = 0.21;
const SHUT: f32 = 0.026;

/// Colore di ogni elemento, uguale a terra, in aria e nelle scritte.
pub fn hue(el: Element) -> Color {
    hex(match el {
        Element::Bolt => 0x8fd0ff,
        Element::Salt => 0xf7f3ea,
        Element::Fire => 0xff5130,
        Element::Water => 0x35b3a8,
        Element::Wind => 0xbfe0a0,
        Element::Rock => 0xb59a7a,
        Element::Acid => 0xb6d63a,
        Element::Light => 0xffe9a8,
    })
}
pub fn sore(p: Plague) -> Color {
    hex(match p {
        Plague::Locusts => 0x93a832,
        Plague::Tares => 0xc07be8,
        Plague::Stigmata => 0xff3d4f,
        Plague::Crows => 0x2b2f3d,
        Plague::Blood => 0xc4152c,
        Plague::Goliath => 0xff9a3d,
        Plague::Whale => 0x3f8fc4,
    })
}
fn hex(v: u32) -> Color {
    Color::srgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Ball,
    /// Cilindro alto 1 e largo 2, in piedi sull'origine.
    Rod,
    /// Lo stesso senza coperchi: di lato si vede come un recinto basso.
    Hoop,
    Disc,
    /// Punta alta 1 sull'origine.
    Cone,
    /// Cristallo a otto facce, raggio 1.
    Gem,
    Torus,
    Cube,
}
const SHAPES: [Shape; 8] =
    [Shape::Ball, Shape::Rod, Shape::Hoop, Shape::Disc, Shape::Cone, Shape::Gem, Shape::Torus, Shape::Cube];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hue {
    El(u8),
    Sore(u8),
    Lamp,
    /// L'oro chiaro dell'aureola.
    Gold,
    Grey,
}
fn el(e: Element) -> Hue {
    Hue::El(e as u8)
}
fn pl(p: Plague) -> Hue {
    Hue::Sore(p as u8)
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Paint {
    /// Colore pieno che fa luce.
    Solid(Hue),
    /// Alone che si somma a ciò che ha dietro.
    Glow(Hue),
    /// Velo trasparente: si legge anche sul pavimento chiaro.
    Ghost(Hue),
    Steel,
    Bone,
    Hide,
    Dark,
    /// Il bordo nero, come sul resto: la stessa forma un po' più grande, vista da dentro.
    Ink,
}

#[derive(Resource)]
pub struct Kit {
    shapes: HashMap<Shape, Handle<Mesh>>,
    paints: HashMap<Paint, Handle<Plain>>,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut plain: ResMut<Assets<Plain>>) {
    let up = |m: Mesh| m.translated_by(Vec3::Y * 0.5);
    let mut mesh = |s: Shape| {
        meshes.add(match s {
            Shape::Ball => Sphere::new(1.0).mesh().uv(20, 12),
            Shape::Rod => up(Cylinder::new(1.0, 1.0).mesh().resolution(20).build()),
            Shape::Hoop => up(Cylinder::new(1.0, 1.0).mesh().resolution(40).without_caps().build()),
            Shape::Disc => Circle::new(1.0).mesh().resolution(40).build().rotated_by(Quat::from_rotation_x(-PI / 2.0)),
            Shape::Cone => up(Cone { radius: 1.0, height: 1.0 }.mesh().resolution(7).build()),
            Shape::Gem => Sphere::new(1.0).mesh().uv(4, 2),
            Shape::Torus => Torus { minor_radius: 0.16, major_radius: 1.0 }.mesh().minor_resolution(10).build(),
            Shape::Cube => Cuboid::from_length(1.0).into(),
        })
    };
    let shapes = SHAPES.map(|s| (s, mesh(s))).into_iter().collect();
    let mut paints = HashMap::new();
    let mut hues: Vec<(Hue, Color)> = Element::ALL.map(|e| (el(e), hue(e))).to_vec();
    hues.extend(Plague::ALL.map(|p| (pl(p), sore(p))));
    hues.extend([
        (Hue::Lamp, Color::srgb(1.0, 0.62, 0.2)),
        (Hue::Gold, Color::srgb(1.0, 0.86, 0.50)),
        (Hue::Grey, Color::srgb(0.30, 0.30, 0.32)),
    ]);
    let bare = StandardMaterial { unlit: true, double_sided: true, cull_mode: None, ..default() };
    for (h, c) in hues {
        let l = c.to_linear();
        let rgb = vec3(l.red, l.green, l.blue);
        let of = |v: Vec3, a: f32| Color::linear_rgba(v.x, v.y, v.z, a);
        let mut add = |p, m| _ = paints.insert(p, plain.add(veil(m)));
        add(Paint::Solid(h), StandardMaterial { base_color: of(rgb * 1.5, 1.0), ..bare.clone() });
        let glow = StandardMaterial { base_color: of(rgb * 1.1, 0.55), alpha_mode: AlphaMode::Add, ..bare.clone() };
        add(Paint::Glow(h), glow);
        // più scuro e saturo dell'originale: i colori chiari sparirebbero sul cemento
        let deep = rgb * rgb / rgb.max_element().max(0.05);
        let ghost = StandardMaterial { base_color: of(deep, 0.50), alpha_mode: AlphaMode::Blend, ..bare.clone() };
        add(Paint::Ghost(h), ghost);
    }
    let lit = |c: u32, rough: f32, metal: f32| StandardMaterial {
        base_color: hex(c),
        perceptual_roughness: rough,
        metallic: metal,
        ..default()
    };
    paints.insert(Paint::Steel, plain.add(veil(lit(0x8d9296, 0.35, 0.6))));
    paints.insert(Paint::Bone, plain.add(veil(lit(0xe6dcbc, 0.5, 0.0))));
    paints.insert(Paint::Hide, plain.add(veil(lit(0x35506a, 0.35, 0.0))));
    paints.insert(Paint::Dark, plain.add(veil(StandardMaterial { base_color: Color::srgb(0.03, 0.01, 0.02), ..bare })));
    let ink = StandardMaterial {
        base_color: Color::srgb(0.015, 0.012, 0.018),
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    };
    paints.insert(Paint::Ink, plain.add(veil(ink)));
    cmd.insert_resource(Kit { shapes, paints });
}

#[derive(Component)]
pub struct Stroke;

/// Ciò che si vede in questo fotogramma.
struct Canvas {
    list: Vec<(Shape, Paint, Transform)>,
    now: f32,
}
/// Un numero a caso, sempre lo stesso per gli stessi `k` e `s`.
fn h(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, s as i32 * 7, 3), s)
}
fn dir(a: f32) -> Vec3 {
    vec3(a.cos(), 0.0, a.sin())
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
impl Canvas {
    fn put(&mut self, s: Shape, p: Paint, at: Vec3, turn: Quat, scale: Vec3) {
        if scale.min_element() > 0.001 && at.is_finite() {
            self.list.push((s, p, Transform { translation: at, rotation: turn, scale }));
        }
    }
    /// Una sbarra tra due punti.
    fn rod(&mut self, p: Paint, a: Vec3, b: Vec3, r: f32) {
        let d = b - a;
        let turn = Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y));
        self.put(Shape::Rod, p, a, turn, vec3(r, d.length(), r));
    }
    fn ball(&mut self, p: Paint, at: Vec3, r: f32) {
        self.put(Shape::Ball, p, at, Quat::IDENTITY, Vec3::splat(r));
    }
    /// Un recinto basso: segue anche il terreno in pendenza, dove un disco sparirebbe sotto.
    fn hoop(&mut self, p: Paint, at: Vec3, r: f32, high: f32) {
        self.put(Shape::Hoop, p, at - Vec3::Y * 0.3, Quat::IDENTITY, vec3(r, high + 0.3, r));
    }
    fn disc(&mut self, p: Paint, at: Vec3, r: f32) {
        self.put(Shape::Disc, p, at + Vec3::Y * 0.06, Quat::IDENTITY, Vec3::splat(r));
    }
    /// Una forma col suo bordo nero.
    fn inked(&mut self, s: Shape, p: Paint, at: Vec3, turn: Quat, scale: Vec3, line: f32) {
        self.put(s, p, at, turn, scale);
        let up = if matches!(s, Shape::Rod | Shape::Cone) { turn * Vec3::Y * line } else { Vec3::ZERO };
        let more = if up == Vec3::ZERO { Vec3::splat(line) } else { vec3(line, 2.0 * line, line) };
        self.put(s, Paint::Ink, at - up, turn, scale + more);
    }
    /// Una scarica: linea spezzata che cambia forma venti volte al secondo.
    fn arc(&mut self, p: Hue, a: Vec3, b: Vec3, r: f32, seed: i32) {
        let long = a.distance(b);
        let n = (long / 1.3).clamp(3.0, 18.0) as i32;
        let beat = (self.now * 20.0) as i32 * 31 + seed * 101;
        let wild = (long * 0.10).clamp(0.12, 0.8);
        let mut last = a;
        for k in 1..=n {
            let off = vec3(h(beat + k, 1), h(beat + k, 2), h(beat + k, 3)) * 2.0 - 1.0;
            let to = a.lerp(b, k as f32 / n as f32) + if k < n { off * wild } else { Vec3::ZERO };
            self.rod(Paint::Solid(p), last, to, r);
            self.rod(Paint::Glow(p), last, to, r * 3.5);
            last = to;
        }
    }
    /// Un picchetto, con la punta in `tip`.
    fn peg(&mut self, tip: Vec3, d: Vec3) {
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, d);
        let up = turn * Vec3::Y;
        self.inked(
            Shape::Cone,
            Paint::Steel,
            tip + up * 0.24,
            turn * Quat::from_rotation_x(PI),
            vec3(0.05, 0.24, 0.05),
            0.012,
        );
        self.inked(Shape::Rod, Paint::Steel, tip + up * 0.24, turn, vec3(0.05, 0.42, 0.05), 0.012);
        self.inked(Shape::Rod, Paint::Steel, tip + up * 0.66, turn, vec3(0.13, 0.07, 0.13), 0.012);
    }

    // ------------------------------------------------------------------ l'aureola

    /// Un cerchio di bacchette, col bordo nero: `x` e `y` sono i suoi assi.
    fn ring(&mut self, p: Paint, at: Vec3, x: Vec3, y: Vec3, r: f32, thick: f32, ink: f32) {
        const N: usize = 40;
        let on = |k: usize| {
            let (s, c) = (k as f32 / N as f32 * TAU).sin_cos();
            at + (x * c + y * s) * r
        };
        for k in 0..N {
            let (a, b) = (on(k), on(k + 1));
            // appena più lunghe del dovuto, o tra una e l'altra si vedrebbe attraverso
            let more = (b - a) * 0.12;
            self.rod(p, a - more, b + more, thick);
            if ink > 0.0 {
                self.rod(Paint::Ink, a, b, thick + ink);
            }
        }
    }
    /// L'aureola che lascia la testa e si stringe sul mirino, `t` secondi dopo Q. Ha le quattro tacche dove stanno i
    /// tasti: a sinistra e a destra i due clic, in alto Spazio, in basso Ctrl.
    fn halo(&mut self, h: &Halo, t: f32, cam: &Transform, head: Vec3) {
        let (x, y) = (*cam.right(), *cam.up());
        let mid = cam.translation + *cam.forward() * FAR;
        let on = Halo::on_time(t);
        let late = ((t - CLOSE - BEAT) / LINGER).clamp(0.0, 1.0);
        // prima raggiunge il mirino, larga, poi si stringe sempre alla stessa velocità: così il momento si prevede
        let fly = ease(t / 0.16);
        let r = SHUT + (WIDE - SHUT) * (1.0 - t / CLOSE).max(0.0) - SHUT * 0.25 * late;
        let at = head.lerp(mid, fly);
        let r = RIM + (r - RIM) * fly;
        let thick = 0.026 + (0.0042 - 0.026) * fly;
        let gold = match () {
            _ if on => Paint::Solid(Hue::Lamp),
            _ if late > 0.0 => Paint::Solid(Hue::Grey),
            _ => Paint::Solid(Hue::Gold),
        };
        // il segno fermo su cui deve arrivare
        self.ring(Paint::Solid(Hue::Gold), mid, x, y, SHUT, 0.0011, 0.0);
        if on {
            self.ring(Paint::Solid(Hue::Lamp), at, x, y, r * 1.45, 0.0014, 0.0);
        }
        self.ring(gold, at, x, y, r, thick, 0.0016);
        let face = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        for (k, d) in [-x, x, y, -y].into_iter().enumerate() {
            let ready = h.ready(k);
            let p = if ready { Paint::Solid(el(h.set.element(k))) } else { Paint::Solid(Hue::Grey) };
            let long = if ready { 0.021 } else { 0.013 };
            let turn = face * Quat::from_rotation_z(if k < 2 { PI / 2.0 } else { 0.0 });
            let size = vec3(0.011, long, 0.008) * (0.45 + 0.55 * (r / WIDE).min(1.0)) * (thick / 0.0042).min(2.5);
            self.inked(Shape::Cube, p, at + d * (r + long * 0.2), turn, size, 0.0022);
        }
    }
    /// Il lampo del lancio: a tempo scoppia d'oro, fuori tempo si spegne.
    fn snap(&mut self, h: &Halo, k: usize, full: bool, t: f32, cam: &Transform) {
        let (x, y) = (*cam.right(), *cam.up());
        let mid = cam.translation + *cam.forward() * FAR;
        let u = t / 0.30;
        if u >= 1.0 {
            return;
        }
        let e = Paint::Solid(el(h.set.element(k)));
        if full {
            self.ring(e, mid, x, y, SHUT * (1.0 + 2.6 * u.sqrt()), 0.0036 * (1.0 - u), 0.0);
            self.ring(Paint::Solid(Hue::Lamp), mid, x, y, SHUT * (1.0 + 5.0 * u.sqrt()), 0.0026 * (1.0 - u), 0.0);
        } else {
            self.ring(e, mid, x, y, SHUT * (1.0 - 0.6 * u), 0.0015 * (1.0 - u), 0.0);
        }
    }

    // ------------------------------------------------------------------ gli attacchi

    fn cast(&mut self, c: &Cast, t: f32, from: Vec3) {
        if t < 0.0 {
            // dall'aureola al bersaglio
            let u = 1.0 + t / SNAP;
            let to = c.nail + Vec3::Y * 0.8;
            let tip = from.lerp(to, u);
            self.rod(Paint::Solid(el(c.el)), from.lerp(to, (u - 0.5).max(0.0)), tip, 0.03 * c.power);
            self.rod(Paint::Glow(el(c.el)), from.lerp(to, (u - 0.6).max(0.0)), tip, 0.08 * c.power);
            return;
        }
        for (n, a) in c.acts.iter().enumerate() {
            self.act(a, c.el, t - a.t - a.hit, t - a.t, n as i32);
        }
    }
    /// `u` secondi dal colpo, negativi prima; `s` secondi da quando l'attacco è cominciato.
    fn act(&mut self, a: &Act, e: Element, u: f32, s: f32, seed: i32) {
        if s < 0.0 {
            return;
        }
        let p = el(e);
        // il cerchio che si stringe dice dove e quando
        let close = |r: f32| r * (1.0 + 1.3 * (-u / a.hit.max(0.05)).clamp(0.0, 1.0));
        match &a.form {
            Form::Pillar { at, r } => {
                if u < 0.0 {
                    self.hoop(Paint::Solid(p), *at, close(*r), 0.10);
                    self.disc(Paint::Ghost(p), *at, *r);
                }
                self.pillar(e, *at, *r, u, seed);
            }
            Form::Ray { from, to, r } => {
                if u < 0.0 {
                    self.rod(Paint::Ghost(p), *from, *to, 0.05);
                } else if u < 0.38 {
                    self.beam(e, *from, *to, *r, u, seed);
                }
            }
            Form::Rubble { at, .. } => {
                if u < 0.45 {
                    at.iter().for_each(|q| self.hoop(Paint::Ghost(p), *q, 0.6, 0.12));
                }
            }
            // i fili tesi li mostra il mondo
            Form::Wire { .. } => {}
            Form::Spill { path, r, .. } => {
                let front = u / 0.05;
                for (k, q) in path.iter().enumerate() {
                    let age = (front - k as f32) * 0.05;
                    if (0.0..1.9).contains(&age) {
                        let big = r * ease(age / 0.12) * (1.0 - ease((age - 1.2) / 0.7));
                        self.disc(Paint::Ghost(p), *q, big);
                        self.disc(Paint::Glow(p), *q + Vec3::Y * 0.02, big * 0.7);
                        if age < 0.30 {
                            // la cresta che corre
                            let crest = (1.0 - age / 0.30) * 0.75;
                            self.put(Shape::Ball, Paint::Solid(p), *q, Quat::IDENTITY, vec3(0.8, crest, 0.8) * *r);
                            if e == Element::Bolt {
                                let far = dir(h(seed * 50 + k as i32, 5) * TAU) * 1.4;
                                self.arc(p, *q + Vec3::Y * 0.2, *q + far + Vec3::Y * 0.9, 0.03, k as i32);
                            }
                        }
                    }
                }
            }
            Form::Wall { slabs } => {
                for (q, _) in slabs.iter().filter(|_| (0.0..0.4).contains(&u)) {
                    self.shock(p, *q, 1.5, u / 0.4);
                }
            }
            Form::Circle { at, r } => {
                if (0.0..0.5).contains(&u) {
                    self.shock(p, *at, r * 1.4, u / 0.5);
                }
            }
            Form::Shield => {}
            Form::Rush { from, to, dur, r } => {
                let up = Vec3::Y * 0.9;
                if s < dur + 0.3 {
                    self.beam(e, *from + up, *to + up, *r, s * 0.38 / (dur + 0.3), seed);
                }
                if (0.0..0.4).contains(&(s - dur)) {
                    self.shock(p, *to, r * 1.8, (s - dur) / 0.4);
                }
            }
            Form::Swap { from, to, r, .. } => {
                if u < 0.0 {
                    self.hoop(Paint::Solid(p), *to, close(*r), 0.10);
                } else if u < 0.5 {
                    let k = u / 0.5;
                    let up = Vec3::Y * 1.0;
                    for q in [*from, *to] {
                        self.shock(p, q, r * 1.5, k);
                        self.rod(Paint::Glow(p), q, q + Vec3::Y * 5.0, 0.6 * (1.0 - k));
                    }
                    self.rod(Paint::Solid(p), *from + up, *to + up, 0.06 * (1.0 - k));
                    self.rod(Paint::Ghost(p), *from + up, *to + up, 0.30 * (1.0 - k));
                }
            }
            Form::Dive { to, r, .. } => {
                if u < 0.0 {
                    self.hoop(Paint::Solid(p), *to, close(*r), 0.10);
                    self.disc(Paint::Ghost(p), *to, r * 0.92);
                } else if u < 0.55 {
                    self.shock(p, *to, 4.6, u / 0.55);
                    self.rod(Paint::Glow(p), *to, *to + Vec3::Y * 9.0, 0.7 * (1.0 - u / 0.55));
                }
            }
        }
    }
    /// Un'onda che corre via raso terra; `k` da 0 a 1.
    fn shock(&mut self, p: Hue, at: Vec3, r: f32, k: f32) {
        let big = r * k.sqrt();
        self.hoop(Paint::Solid(p), at, big, 0.30 * (1.0 - k));
        self.hoop(Paint::Glow(p), at, big * 0.93, 1.1 * (1.0 - k));
    }
    fn pillar(&mut self, e: Element, at: Vec3, r: f32, u: f32, seed: i32) {
        let p = el(e);
        let sky = Vec3::Y * 38.0;
        // ciò che ha un peso si vede arrivare
        if matches!(e, Element::Rock | Element::Salt) && (-0.28..0.0).contains(&u) {
            let y = -u * 90.0;
            let (n, big) = if e == Element::Rock { (1, 1.0) } else { (4, 0.42) };
            for k in 0..n {
                let off = if n > 1 { dir(k as f32 * 1.57 + seed as f32) * r * 0.55 } else { Vec3::ZERO };
                let q = at + off + Vec3::Y * (y + 1.2 + k as f32);
                let turn = Quat::from_rotation_y(k as f32 + 2.0 * u);
                let size = vec3(0.8, 1.7, 0.8) * big * r;
                self.inked(Shape::Gem, if n > 1 { Paint::Bone } else { Paint::Solid(p) }, q, turn, size, 0.05);
                self.rod(Paint::Glow(p), q, q + Vec3::Y * 9.0, 0.35 * big * r);
            }
        }
        if !(0.0..0.55).contains(&u) {
            return;
        }
        let k = u / 0.55;
        let thin = (1.0 - k).powi(2);
        self.shock(p, at, r * 1.9, k);
        match e {
            Element::Bolt => {
                for n in 0..2 {
                    self.arc(p, at + sky * 0.6 + dir(n as f32 * 2.0) * 3.0, at, 0.11 * (1.0 - k) + 0.02, seed * 3 + n);
                }
                for n in 0..4 {
                    let to = at + dir(n as f32 * 1.57 + (self.now * 9.0).floor()) * r + Vec3::Y * 0.15;
                    self.arc(p, at + Vec3::Y * 0.8, to, 0.035 * (1.0 - k) + 0.01, seed * 7 + n);
                }
            }
            Element::Wind => {
                for n in 0..8 {
                    let up = (n as f32 / 8.0 + self.now * 1.6).fract();
                    let off = dir(self.now * 14.0 + n as f32) * 0.25;
                    let size = r * (0.35 + 0.75 * up) * (0.4 + 0.6 * (1.0 - k));
                    let q = at + off + Vec3::Y * up * 9.0;
                    self.put(Shape::Torus, Paint::Ghost(p), q, Quat::from_rotation_x(0.12), vec3(size, 1.4, size));
                }
                self.rod(Paint::Glow(p), at, at + Vec3::Y * 9.0, r * 0.5 * thin);
            }
            Element::Water | Element::Acid => {
                self.rod(Paint::Ghost(p), at, at + sky, r * 0.85 * (1.0 - k * k));
                self.rod(Paint::Solid(p), at, at + sky, r * 0.35 * thin);
                for n in 0..10 {
                    let a = n as f32 * 0.628 + seed as f32;
                    let q = at + dir(a) * r * (0.6 + 1.5 * k) + Vec3::Y * (4.5 * k * (1.0 - k) * (1.0 + h(n, 9)));
                    self.ball(Paint::Ghost(p), q + Vec3::Y * 0.1, 0.20 * (1.0 - k) + 0.04);
                }
            }
            Element::Rock | Element::Salt => {}
            Element::Fire | Element::Light => {
                let wide = if e == Element::Light { 0.95 } else { 0.8 };
                self.rod(Paint::Glow(p), at, at + sky, r * wide * (1.0 - k));
                self.rod(Paint::Solid(p), at, at + sky, r * 0.45 * thin);
            }
        }
    }
    fn beam(&mut self, e: Element, a: Vec3, b: Vec3, r: f32, u: f32, seed: i32) {
        let p = el(e);
        let k = u / 0.38;
        // corre in avanti in un istante, poi si assottiglia
        let to = a.lerp(b, (u / 0.10).min(1.0));
        let d = (b - a).normalize_or(Vec3::X);
        match e {
            Element::Bolt => {
                (0..3).for_each(|n| self.arc(p, a, to, 0.07 * (1.0 - k) + 0.015, seed * 5 + n));
            }
            Element::Wind => {
                let n = (a.distance(to) / 1.1) as i32;
                for i in 0..n {
                    let s = (i as f32 + (self.now * 12.0).fract()) * 1.1;
                    let turn = Quat::from_rotation_arc(Vec3::Y, d);
                    let size = r * (0.55 + 0.3 * (i as f32 * 0.9 + self.now * 20.0).sin()) * (1.0 - 0.6 * k);
                    self.put(Shape::Torus, Paint::Ghost(p), a + d * s, turn, vec3(size, 1.2, size));
                }
            }
            Element::Rock | Element::Salt => {
                let n = (a.distance(to) / 1.0) as i32;
                for i in 0..n {
                    let off = vec3(h(i, 11), h(i, 12), h(i, 13)) - 0.5;
                    let q = a + d * (i as f32 + 0.5) + off * r * 1.1;
                    let turn = Quat::from_rotation_arc(Vec3::Y, d) * Quat::from_rotation_y(i as f32);
                    let size = vec3(0.30, 0.75, 0.30) * r * (1.0 - k) * (0.6 + 0.8 * h(i, 14));
                    let paint = if e == Element::Salt { Paint::Bone } else { Paint::Solid(p) };
                    self.inked(Shape::Gem, paint, q, turn, size, 0.03);
                }
                self.rod(Paint::Glow(p), a, to, r * 0.4 * (1.0 - k));
            }
            _ => {
                self.rod(Paint::Ghost(p), a, to, r * 0.62 * (1.0 - k));
                self.rod(Paint::Solid(p), a, to, r * 0.34 * (1.0 - k));
                self.rod(Paint::Glow(Hue::Lamp), a, to, r * 0.16 * (1.0 - k));
            }
        }
    }

    // ------------------------------------------------------------------ ciò che resta nel mondo

    fn wire(&mut self, what: Line, a: Vec3, b: Vec3, e: Element, left: f32, seed: i32) {
        let p = el(e);
        // sta per cedere: lampeggia
        if left < 1.2 && (left * 12.0).fract() < 0.4 {
            return;
        }
        match what {
            Line::Wire => {}
            Line::Wake => return self.wake(a, b, e, left, seed),
            Line::Wall(_) => return self.rampart(a, b, e, seed),
        }
        for q in [a, b] {
            self.peg(q - Vec3::Y * 0.1, Vec3::NEG_Y);
            self.rod(Paint::Solid(p), q, q + Vec3::Y * 1.6, 0.035);
        }
        for (k, y) in [0.45, 0.95, 1.45].into_iter().enumerate() {
            let (a, b) = (a + Vec3::Y * y, b + Vec3::Y * y);
            if e == Element::Bolt {
                self.arc(p, a, b, 0.018, seed * 3 + k as i32);
            } else {
                let hum = 0.008 * (self.now * 34.0 + k as f32 * 2.0).sin();
                self.rod(Paint::Solid(p), a, b, 0.026 + hum);
                self.rod(Paint::Ghost(p), a, b, 0.085 + hum);
            }
        }
    }
    /// La scia di uno Slancio: una striscia bassa che continua ad agitarsi.
    fn wake(&mut self, a: Vec3, b: Vec3, e: Element, left: f32, seed: i32) {
        let p = el(e);
        let n = (a.distance(b) / 0.8).ceil() as i32;
        let low = ease(left / 1.5);
        for k in 0..=n {
            let q = a.lerp(b, k as f32 / n.max(1) as f32);
            self.disc(Paint::Ghost(p), q, 0.72 * low);
            let beat = 0.5 + 0.5 * (self.now * 9.0 + k as f32 * 1.7).sin();
            let off = dir(k as f32 * 2.4) * 0.35;
            match e {
                Element::Bolt if k < n && (k + (self.now * 9.0) as i32) % 3 == 0 => {
                    self.arc(
                        p,
                        q + Vec3::Y * 0.15,
                        a.lerp(b, (k + 1) as f32 / n as f32) + Vec3::Y * 0.5,
                        0.02,
                        seed + k,
                    );
                }
                Element::Bolt => {}
                Element::Fire | Element::Light => {
                    let tall = (0.35 + 0.55 * beat) * low;
                    self.put(Shape::Cone, Paint::Solid(p), q + off, Quat::IDENTITY, vec3(0.16, tall, 0.16));
                    self.put(Shape::Cone, Paint::Glow(p), q - off, Quat::IDENTITY, vec3(0.26, tall * 1.3, 0.26));
                }
                Element::Rock | Element::Salt => {
                    let turn = Quat::from_rotation_y(k as f32) * Quat::from_rotation_z(0.3);
                    let paint = if e == Element::Salt { Paint::Bone } else { Paint::Solid(p) };
                    self.inked(Shape::Gem, paint, q + off, turn, vec3(0.14, 0.34 * low, 0.14), 0.02);
                }
                Element::Wind => {
                    let up = (self.now * 1.3 + k as f32 * 0.31).fract();
                    let size = 0.25 + 0.45 * up;
                    self.put(Shape::Torus, Paint::Ghost(p), q + Vec3::Y * up, Quat::IDENTITY, vec3(size, 0.8, size));
                }
                Element::Water | Element::Acid => {
                    self.ball(Paint::Ghost(p), q + off + Vec3::Y * 0.4 * beat, 0.13 * low);
                }
            }
        }
    }
    /// Una lastra di Muro: l'elemento le corre ai piedi e nelle fessure.
    fn rampart(&mut self, a: Vec3, b: Vec3, e: Element, seed: i32) {
        let p = el(e);
        let out = (b - a).cross(Vec3::Y).normalize_or(Vec3::X);
        let pulse = 0.5 + 0.5 * (self.now * 4.0 + seed as f32).sin();
        for s in [-1.0, 1.0] {
            let off = out * s * 0.36 + Vec3::Y * 0.07;
            self.rod(Paint::Solid(p), a + off, b + off, 0.022 + 0.014 * pulse);
            self.rod(Paint::Glow(p), a + off, b + off, 0.13 + 0.05 * pulse);
            for u in [0.32, 0.68] {
                let q = a.lerp(b, u) + out * s * 0.24;
                self.rod(Paint::Solid(p), q, q + Vec3::Y * (0.75 + 0.35 * pulse), 0.018);
            }
        }
        if e == Element::Bolt {
            let q = |s: f32| a.lerp(b, h((self.now * 11.0) as i32 + seed, 31)) + out * s * 0.4;
            self.arc(p, q(1.0) + Vec3::Y * 0.1, q(1.0) + Vec3::Y * 1.3, 0.018, seed);
        }
    }
    /// Cerchio e Scudo. `near` è quanto si guarda in prima persona: lo Scudo lì non deve coprire la vista.
    fn ward(&mut self, w: &Ward, at: Vec3, near: f32) {
        let p = el(w.el);
        if w.left < 1.2 && (w.left * 12.0).fract() < 0.4 {
            return;
        }
        if w.what == Piece::Circle {
            self.hoop(Paint::Solid(p), at, w.r, 0.12);
            self.hoop(Paint::Glow(p), at, w.r * 0.98, 0.7 + 0.2 * (self.now * 3.0).sin());
            self.disc(Paint::Ghost(p), at, w.r * 0.97);
            // le croci che salgono dicono che qui si guarisce
            for k in 0..9 {
                let up = (self.now * 0.55 + h(k, 41)).fract();
                let q = at + dir(k as f32 * 2.4) * w.r * (0.25 + 0.65 * h(k, 42)) + Vec3::Y * (0.2 + 1.9 * up);
                let s = 0.13 * (1.0 - up * up);
                let turn = Quat::from_rotation_y(self.now + k as f32);
                for size in [vec3(s, 0.32 * s, 0.32 * s), vec3(0.32 * s, s, 0.32 * s)] {
                    self.put(Shape::Cube, Paint::Solid(Hue::Gold), q, turn, size * 1.6);
                }
            }
            return;
        }
        // sei lastre che girano attorno: chi colpisce prende la sua botta indietro
        let high = if near > 0.4 { 0.45 } else { 1.0 };
        let mid = at + Vec3::Y * high;
        self.ring(Paint::Solid(p), mid, Vec3::X, Vec3::Z, 1.05, 0.016, 0.0);
        self.hoop(Paint::Ghost(p), at + Vec3::Y * (high - 0.1), 1.05, 0.2);
        for k in 0..6 {
            let a = self.now * 2.6 + k as f32 * TAU / 6.0;
            let turn = Quat::from_rotation_y(-a + PI / 2.0);
            let size = vec3(0.42, if near > 0.4 { 0.30 } else { 0.62 }, 0.05);
            self.inked(Shape::Cube, Paint::Solid(p), mid + dir(a) * 1.05, turn, size, 0.03);
        }
    }
    /// La bocca: un anello di denti che sale da sotto, si chiude e torna giù.
    fn mouth(&mut self, at: Vec3, t: f32) {
        let rise = ease(t / 0.7);
        let shut = ease((t - Mouth::SHUT + 0.45) / 0.45);
        let sink = ease((t - Mouth::SHUT - 0.35) / (Mouth::GONE - Mouth::SHUT - 0.35));
        let r = Mouth::WIDE * (1.0 - 0.72 * shut);
        let lip = at + Vec3::Y * (-1.3 + 1.45 * rise + 1.5 * shut - 4.2 * sink);
        if shut < 0.9 {
            self.put(Shape::Disc, Paint::Dark, lip - Vec3::Y * 0.05, Quat::IDENTITY, Vec3::splat(r));
        }
        // il muso: una gobba che aperta resta sotto l'orlo, chiusa lo spinge su
        let snout = lip - Vec3::Y * (1.75 - 0.35 * shut);
        self.inked(Shape::Ball, Paint::Hide, snout, Quat::IDENTITY, vec3(r + 0.75, 1.62, r + 0.75), 0.05);
        let below = lip - Vec3::Y * 2.6;
        let wide = r + 1.0 + 0.9 * shut;
        self.inked(Shape::Ball, Paint::Hide, below, Quat::IDENTITY, vec3(wide, 1.9, wide), 0.05);
        self.inked(Shape::Torus, Paint::Hide, lip, Quat::IDENTITY, vec3(r + 0.14, 1.8, r + 0.14), 0.05);
        let n = 15;
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU;
            let tall = 1.25 + 0.45 * h(k, 21);
            // aperta i denti pendono in fuori, chiusa si incrociano
            let lean = -0.30 + 1.25 * shut;
            let turn = Quat::from_axis_angle(dir(a).cross(Vec3::NEG_Y), -lean);
            self.inked(Shape::Cone, Paint::Bone, lip + dir(a) * r, turn, vec3(0.24, tall * rise, 0.24), 0.035);
        }
        if t < Mouth::SHUT {
            // l'orlo che gira dice dove non stare
            self.hoop(Paint::Ghost(pl(Plague::Whale)), at, Mouth::WIDE + 0.75, 0.25 + 0.2 * (t * 9.0).sin().abs());
        }
    }
    fn find(&mut self, at: Vec3, g: Gift) {
        let bob = Vec3::Y * (1.05 + 0.10 * (self.now * 2.0 + at.x).sin());
        let c = at + bob;
        let spin = Quat::from_rotation_y(self.now * 1.1);
        let gold = Paint::Solid(Hue::Lamp);
        self.hoop(Paint::Ghost(Hue::Lamp), at, 0.75, 0.16);
        self.rod(Paint::Glow(Hue::Lamp), at, at + Vec3::Y * 7.0, 0.05);
        let tilt = spin * Quat::from_rotation_x(PI / 2.0);
        let mut bit =
            |s: Shape, off: Vec3, turn: Quat, size: Vec3| self.inked(s, gold, c + spin * off, spin * turn, size, 0.022);
        let flat = Quat::from_rotation_z(-PI / 2.0);
        let i = Quat::IDENTITY;
        match g {
            Gift::Ring => bit(Shape::Torus, Vec3::ZERO, Quat::from_rotation_x(PI / 2.0), vec3(0.34, 0.45, 0.34)),
            Gift::Plague(p) => {
                // una boccia del suo colore, con le spine
                let ink = Paint::Solid(pl(p));
                self.inked(Shape::Ball, ink, c, spin, Vec3::splat(0.22), 0.03);
                for k in 0..7 {
                    let d = (dir(k as f32 * 2.4) + Vec3::Y * (k as f32 / 3.0 - 1.0)).normalize();
                    let turn = Quat::from_rotation_arc(Vec3::Y, spin * d);
                    self.inked(Shape::Cone, Paint::Bone, c + spin * d * 0.19, turn, vec3(0.05, 0.17, 0.05), 0.012);
                }
            }
            Gift::Piece(p) => {
                match p {
                    Piece::Wall => {
                        for (x, y) in [(-0.24, 0.42), (0.0, 0.54), (0.24, 0.46)] {
                            bit(Shape::Cube, vec3(x, y * 0.5 - 0.28, 0.0), i, vec3(0.21, y, 0.12));
                        }
                    }
                    Piece::Circle => {
                        bit(Shape::Cube, Vec3::ZERO, i, vec3(0.42, 0.13, 0.13));
                        bit(Shape::Cube, Vec3::ZERO, i, vec3(0.13, 0.42, 0.13));
                    }
                    Piece::Shield => {
                        bit(Shape::Cube, Vec3::Y * 0.08, i, vec3(0.44, 0.32, 0.08));
                        bit(Shape::Cone, Vec3::Y * -0.08, Quat::from_rotation_x(PI), vec3(0.22, 0.26, 0.06));
                    }
                    Piece::Rush => {
                        for x in [-0.26, 0.0] {
                            bit(Shape::Cone, vec3(x, 0.0, 0.0), flat, vec3(0.20, 0.28, 0.08));
                        }
                    }
                    Piece::Swap => {
                        bit(Shape::Cone, vec3(-0.15, -0.20, 0.0), i, vec3(0.12, 0.44, 0.12));
                        bit(Shape::Cone, vec3(0.15, 0.20, 0.0), Quat::from_rotation_x(PI), vec3(0.12, 0.44, 0.12));
                    }
                    Piece::Pillar => {
                        bit(Shape::Rod, Vec3::Y * -0.30, i, vec3(0.09, 0.62, 0.09));
                        bit(Shape::Rod, Vec3::Y * -0.34, i, vec3(0.24, 0.06, 0.24));
                    }
                    Piece::Ray => {
                        bit(Shape::Rod, Vec3::X * -0.34, flat, vec3(0.05, 0.46, 0.05));
                        bit(Shape::Cone, Vec3::X * 0.10, flat, vec3(0.15, 0.26, 0.15));
                    }
                    Piece::Rubble => {
                        for (x, y, s) in [(-0.16, -0.14, 0.24), (0.17, -0.10, 0.19), (0.0, 0.16, 0.21)] {
                            bit(
                                Shape::Cube,
                                vec3(x, y, 0.0),
                                Quat::from_euler(EulerRot::XYZ, x * 3.0, y * 4.0, 0.4),
                                Vec3::splat(s),
                            );
                        }
                    }
                    Piece::Wire => {
                        bit(Shape::Rod, Vec3::X * -0.28, flat, vec3(0.025, 0.56, 0.025));
                        for s in [-1.0, 1.0] {
                            bit(Shape::Rod, vec3(s * 0.28, -0.24, 0.0), i, vec3(0.05, 0.48, 0.05));
                        }
                    }
                    Piece::Spill => {
                        for k in 0..3 {
                            let s = k as f32;
                            let off = vec3(-0.22 + 0.20 * s, 0.16 - 0.17 * s, 0.0);
                            bit(Shape::Ball, off, i, vec3(0.13 + 0.05 * s, 0.07, 0.13 + 0.05 * s));
                        }
                    }
                    Piece::Dive => {
                        bit(Shape::Cone, Vec3::Y * 0.10, Quat::from_rotation_x(PI), vec3(0.20, 0.40, 0.20));
                        bit(Shape::Rod, Vec3::Y * 0.10, i, vec3(0.06, 0.26, 0.06));
                    }
                }
                let ring = Vec3::splat(0.50).with_y(0.14);
                self.inked(Shape::Torus, Paint::Steel, c, tilt, ring, 0.02);
            }
        }
    }
    /// Cosa ha addosso un nemico.
    fn mark(&mut self, m: &Mark, at: Vec3, foot: Vec3, r: f32, id: u32) {
        let now = self.now + id as f32 * 0.37;
        let r = r.max(0.35);
        if let Some((e, left)) = m.state
            && e != Element::Salt
        {
            let fade = left.min(0.5) * 2.0;
            self.hoop(Paint::Ghost(el(e)), foot, r * 1.35 * fade, 0.12);
        }
        if m.acid > 0.0 {
            for k in 0..5 {
                let fall = (now * 0.9 + k as f32 * 0.2).fract();
                let q = at + dir(k as f32 * 1.26) * r * 0.8 - Vec3::Y * (fall - 0.3) * r * 1.4;
                self.ball(Paint::Ghost(el(Element::Acid)), q, 0.10 * (1.2 - fall));
            }
        }
        if m.locusts > 0.0 {
            for k in 0..16 {
                let s = k as f32;
                let a = now * (5.0 + (s * 1.7).sin()) + s * 0.9;
                let q =
                    at + dir(a) * r * (0.9 + 0.4 * (now * 3.0 + s).sin()) + Vec3::Y * r * (now * 4.0 + s * 2.1).sin();
                let turn = Quat::from_rotation_y(-a) * Quat::from_rotation_x(PI / 2.0);
                self.put(Shape::Gem, Paint::Solid(pl(Plague::Locusts)), q, turn, vec3(0.035, 0.10, 0.05));
            }
        }
        if m.tares > 0.0 {
            // un tralcio che gli gira attorno, con le spine
            let mut last = at - Vec3::Y * r;
            for k in 1..=14 {
                let u = k as f32 / 14.0;
                let q = at + dir(u * 11.0 + now * 1.5) * r * 1.05 + Vec3::Y * r * (u * 2.2 - 1.0);
                self.rod(Paint::Solid(pl(Plague::Tares)), last, q, 0.030);
                if k % 3 == 0 {
                    let out = (q - at).with_y(0.0).normalize_or(Vec3::X);
                    let turn = Quat::from_rotation_arc(Vec3::Y, out);
                    self.put(Shape::Cone, Paint::Solid(pl(Plague::Tares)), q, turn, vec3(0.04, 0.17, 0.04));
                }
                last = q;
            }
        }
        if m.stigmata > 0.0 {
            let q = at + Vec3::Y * (r + 0.55);
            let pulse = 1.0 + 0.2 * (now * 7.0).sin();
            self.rod(Paint::Solid(pl(Plague::Stigmata)), q - Vec3::Y * 0.22 * pulse, q + Vec3::Y * 0.16 * pulse, 0.035);
            let side = dir(now * 1.3) * 0.14 * pulse;
            self.rod(Paint::Solid(pl(Plague::Stigmata)), q - side + Vec3::Y * 0.05, q + side + Vec3::Y * 0.05, 0.035);
        }
        if m.crows > 0.0 {
            for k in 0..4 {
                let a = now * 2.6 + k as f32 * TAU / 4.0;
                let dive = (now * 1.7 + k as f32 * 0.9).sin();
                let q = at + dir(a) * r * (1.5 + 0.6 * dive) + Vec3::Y * (r + 0.55 + 0.6 * dive);
                let go = Quat::from_rotation_y(-a - PI / 2.0 + PI);
                let flap = 0.7 * (now * 16.0 + k as f32).sin();
                self.put(Shape::Gem, Paint::Dark, q, go, vec3(0.07, 0.07, 0.24));
                for s in [-1.0, 1.0] {
                    let wing = go * Quat::from_rotation_z(s * flap);
                    self.put(
                        Shape::Gem,
                        Paint::Dark,
                        q + wing * vec3(s * 0.20, 0.0, 0.0),
                        wing,
                        vec3(0.24, 0.02, 0.10),
                    );
                }
            }
        }
        if m.blood > 0.0 {
            for k in 0..3 {
                let a = now * 2.0 + k as f32 * TAU / 3.0;
                let q = at + dir(a) * r * 1.2 + Vec3::Y * r * 0.8 * (now * 1.7 + k as f32 * 2.0).sin();
                self.ball(Paint::Solid(pl(Plague::Blood)), q, 0.075);
            }
        }
    }
}

/// Le quattro tacche sull'aureola in testa: accese quando la cartuccia è pronta.
#[derive(Component)]
pub struct Notch(usize);
pub fn notches(
    mut cmd: Commands,
    view: Res<View>,
    kit: Res<Kit>,
    limbs: Query<(Entity, &Limb)>,
    mut all: Query<(&Notch, &mut MeshMaterial3d<Plain>)>,
) {
    let h = &view.sim.players[0].halo;
    let paint = |k: usize| kit.paints[&Paint::Solid(if h.ready(k) { el(h.set.element(k)) } else { Hue::Grey })].clone();
    if all.is_empty() {
        let Some((e, _)) = limbs.iter().find(|l| *l.1 == Limb::Halo) else { return };
        for k in 0..ROUNDS {
            // i bossoli stanno in diagonale sull'anello, appena in fuori (`suit::halo`)
            let turn = Quat::from_rotation_y(-(k as f32 + 0.5) * PI / 2.0);
            let at = Transform::from_translation(turn * Vec3::X * (RIM + 0.018)).with_rotation(turn);
            let at = at.with_scale(vec3(0.031, 0.031, 0.055));
            let look = (Mesh3d(kit.shapes[&Shape::Cube].clone()), MeshMaterial3d(paint(k)));
            cmd.spawn((Notch(k), look, NotShadowCaster, at, ChildOf(e)));
        }
    }
    for (n, mut m) in &mut all {
        m.set_if_neq(MeshMaterial3d(paint(n.0)));
    }
}

/// Segni che durano un attimo.
pub enum Trace {
    Link(Vec3, Vec3, Hue),
    Wave(Vec3, f32, Hue),
}
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut cmd: Commands,
    view: Res<View>,
    look: Res<Look>,
    kit: Res<Kit>,
    mut pool: Local<HashMap<(Shape, Paint), Vec<Entity>>>,
    mut used: Local<Vec<Entity>>,
    mut strokes: Query<(&mut Transform, &mut Visibility), With<Stroke>>,
    mut brief: Local<Vec<(f32, Trace)>>,
    mut epoch: Local<u32>,
) {
    let sim: &Sim = &view.sim;
    let now = sim.time + view.alpha * DT;
    if std::mem::replace(&mut *epoch, view.epoch) != view.epoch {
        brief.clear();
    }
    for e in &view.pending {
        let Ev::Miracle(s) = e else { continue };
        let t = match *s {
            Sign::Link { a, b, el: e } => Trace::Link(a, b, el(e)),
            Sign::Plague { a, b, what } if a.distance(b) > 0.3 => Trace::Link(a, b, pl(what)),
            Sign::Plague { a, what, .. } => Trace::Wave(sim.soil.on(a), 1.3, pl(what)),
            Sign::React { at, .. } => Trace::Wave(sim.soil.on(at), 4.0, Hue::Lamp),
            Sign::Crush(at) => Trace::Wave(at, 8.0, pl(Plague::Goliath)),
            Sign::Parry { a, b, el: e } => Trace::Link(a, b, el(e)),
            Sign::Gulp(at) => Trace::Wave(at, 6.0, pl(Plague::Whale)),
            Sign::Found { at } => Trace::Wave(at, 1.8, Hue::Lamp),
            _ => continue,
        };
        brief.push((now, t));
    }
    brief.retain(|b| now - b.0 < 0.45);
    let mut c = Canvas { list: vec![], now };

    let p = &sim.players[0];
    let h = &p.halo;
    let ago = view.alpha * DT;
    let head = |p: &Player| p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.88;
    if let Some(t) = h.open.filter(|_| p.hp > 0.0) {
        c.halo(h, t + ago, &look.cam, head(p));
        let inp = Input { ray_o: look.cam.translation, ray_d: *look.cam.forward(), ..default() };
        let prey = sim.sight(0, &inp).and_then(|s| s.1);
        if let Some(f) = prey.and_then(|id| sim.foes().into_iter().find(|f| f.id == id)) {
            // chi è nel mirino: il miracolo gli andrà dietro
            let turn = Quat::from_rotation_x(0.5) * Quat::from_rotation_y(now * 2.0);
            c.put(Shape::Torus, Paint::Solid(Hue::Gold), f.at, turn, Vec3::splat(f.r * 1.35 + 0.15).with_y(0.35));
        }
    } else if let Some((k, full, t)) = h.last {
        c.snap(h, k, full, t + ago, &look.cam);
    }
    for k in &sim.miracles.casts {
        c.cast(k, k.t + ago, head(&sim.players[k.who]));
    }
    for w in &sim.miracles.wards {
        let shield = w.what == Piece::Shield;
        let q = &sim.players[w.who];
        let at = if shield { q.prev.lerp(q.pos, view.alpha) } else { w.at };
        c.ward(w, at, if shield { look.aim_t } else { 0.0 });
    }
    for (k, w) in sim.miracles.wires.iter().enumerate() {
        c.wire(w.what, w.a, w.b, w.el, w.left, k as i32);
    }
    for m in &sim.miracles.mouths {
        c.mouth(m.at, m.t + view.alpha * DT);
    }
    for f in sim.miracles.finds.iter().filter(|f| f.at.distance(p.pos) < 60.0) {
        c.find(f.at, f.gift);
    }
    if !sim.miracles.marks.is_empty() {
        let foes = sim.foes();
        let mut tied: Vec<Vec3> = vec![];
        for f in &foes {
            let Some(m) = sim.miracles.marks.get(&f.id) else { continue };
            c.mark(m, f.at, sim.soil.on(f.at), f.r, f.id);
            if m.stigmata > 0.0 {
                tied.push(f.at);
            }
        }
        // le Stigmate legano in catena chi divide le ferite
        for w in tied.windows(2) {
            c.rod(Paint::Ghost(pl(Plague::Stigmata)), w[0], w[1], 0.035);
        }
    }
    for (born, t) in brief.iter() {
        let k = ((now - born) / 0.45).clamp(0.0, 1.0);
        match t {
            Trace::Link(a, b, h) if *h == el(Element::Bolt) => c.arc(*h, *a, *b, 0.05 * (1.0 - k), 3),
            Trace::Link(a, b, h) => {
                c.rod(Paint::Solid(*h), a.lerp(*b, (k * 1.6 - 0.6).max(0.0)), a.lerp(*b, (k * 1.6).min(1.0)), 0.05);
            }
            Trace::Wave(at, r, h) => c.shock(*h, *at, *r, k),
        }
    }

    used.iter().for_each(|e| {
        if let Ok((_, mut v)) = strokes.get_mut(*e) {
            v.set_if_neq(Visibility::Hidden);
        }
    });
    used.clear();
    let mut count: HashMap<(Shape, Paint), usize> = HashMap::new();
    for (s, p, t) in c.list {
        let key = (s, p);
        let k = count.entry(key).or_default();
        let list = pool.entry(key).or_default();
        if let Some(e) = list.get(*k) {
            if let Ok((mut q, mut v)) = strokes.get_mut(*e) {
                *q = t;
                *v = Visibility::Inherited;
            }
        } else {
            let look = (Mesh3d(kit.shapes[&s].clone()), MeshMaterial3d(kit.paints[&p].clone()));
            list.push(cmd.spawn((Stroke, look, NotShadowCaster, t, Visibility::Inherited)).id());
        }
        used.push(list[*k]);
        *k += 1;
    }
}
