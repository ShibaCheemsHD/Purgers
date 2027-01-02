//! I miracoli a schermo: l'aureola attorno al mirino con l'anteprima di ciò che si sta per lanciare, le forme di attacchi,
//! difese e movimenti, i segni delle Piaghe.
//!
//! Ogni fotogramma si elenca da capo ciò che c'è da mostrare, leggendo la simulazione; le entità si riusano.
use super::angel::Limb;
use super::burst::{Card, Cloud, Kind};
use super::flock::Flock;
use super::fx::{flash, tone};
use super::skin::{Plain, veil};
use super::suit::RIM;
use super::{Look, View};
use crate::sim::deck::{Make, Print, SEATS, Wonder};
use crate::sim::miracle::{Act, Cast, DROP, Element, Form, Halo, LOAD, Leap, Line, Mark, Piece, Plague, SNAP, Sign, Ward};
use crate::sim::soil::Soil;
use crate::sim::voxel::hash3;
use crate::sim::{DT, Ev, Player, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

mod wonder;
use wonder::{Lamp, Since};

/// L'aureola davanti alla telecamera: a che distanza, e quanto è larga attorno al mirino.
const FAR: f32 = 0.5;
const SHUT: f32 = 0.040;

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
    /// Sasso spaccato, raggio circa 1.
    Rock,
    Torus,
    Cube,
}
const SHAPES: [Shape; 9] =
    [Shape::Ball, Shape::Rod, Shape::Hoop, Shape::Disc, Shape::Cone, Shape::Gem, Shape::Rock, Shape::Torus, Shape::Cube];
/// Una palla tagliata da piani a caso: facce larghe e spigoli vivi, come pietra rotta.
fn boulder() -> Mesh {
    let mut m = Sphere::new(1.0).mesh().ico(3).expect("poche facce");
    let cut: Vec<(Vec3, f32)> = (0..13)
        .map(|n| {
            let (y, a) = (1.0 - 2.0 * (n as f32 + 0.5) / 13.0, n as f32 * 2.4 + h(n, 230));
            (vec3((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin()), 0.56 + 0.30 * h(n, 231))
        })
        .collect();
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in at {
            let mut v = Vec3::from(*p);
            for (n, far) in &cut {
                v *= (far / v.dot(*n).max(*far)).min(1.0);
            }
            *p = v.into();
        }
    }
    m.duplicate_vertices();
    m.compute_flat_normals();
    m
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hue {
    El(u8),
    Sore(u8),
    Lamp,
    /// L'oro chiaro dell'aureola.
    Gold,
    Grey,
    /// Bianco caldo: l'anteprima si deve leggere sull'erba, sul grano e sulla terra.
    Pale,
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
    /// Come `Solid`, ma ciò che gli sta poco davanti non lo copre: grano, cespugli, muretti.
    Sight(Hue),
    /// Alone che si somma a ciò che ha dietro.
    Glow(Hue),
    /// Velo trasparente: si legge anche sul pavimento chiaro.
    Ghost(Hue),
    /// La sagoma del Varco: un ritaglio chiaro che cancella i colori di ciò che copia.
    Shade,
    Steel,
    /// Ferro battuto, scuro.
    Iron,
    Stone,
    Bone,
    Hide,
    Dark,
    /// Il bordo nero, come sul resto: la stessa forma un po' più grande, vista da dentro.
    Ink,
}

#[derive(Resource)]
pub struct Kit {
    shapes: HashMap<Shape, Handle<Mesh>>,
    pub paints: HashMap<Paint, Handle<Plain>>,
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
            Shape::Rock => boulder(),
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
        (Hue::Pale, Color::srgb(1.0, 0.98, 0.90)),
    ]);
    let bare = StandardMaterial { unlit: true, double_sided: true, cull_mode: None, ..default() };
    for (h, c) in hues {
        let l = c.to_linear();
        let rgb = vec3(l.red, l.green, l.blue);
        let of = |v: Vec3, a: f32| Color::linear_rgba(v.x, v.y, v.z, a);
        let mut add = |p, m| _ = paints.insert(p, plain.add(veil(m)));
        add(Paint::Solid(h), StandardMaterial { base_color: of(rgb * 1.5, 1.0), ..bare.clone() });
        // la profondità raddoppia: conta come se fosse a metà strada, e il corpo di chi gioca resta davanti
        let near = (1 << 23) as f32;
        add(Paint::Sight(h), StandardMaterial { base_color: of(rgb * 1.5, 1.0), depth_bias: near, ..bare.clone() });
        let glow = StandardMaterial { base_color: of(rgb * 1.1, 0.55), alpha_mode: AlphaMode::Add, ..bare.clone() };
        add(Paint::Glow(h), glow);
        // più scuro e saturo dell'originale: i colori chiari sparirebbero sul cemento
        let deep = rgb * rgb / rgb.max_element().max(0.05);
        let ghost = StandardMaterial { base_color: of(deep, 0.50), alpha_mode: AlphaMode::Blend, ..bare.clone() };
        add(Paint::Ghost(h), ghost);
    }
    // la luce propria non si moltiplica per i colori scritti nei modelli: resta solo la forma
    let shade = StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(0.92, 0.90, 0.78),
        emissive_exposure_weight: 0.0,
        reflectance: 0.0,
        perceptual_roughness: 1.0,
        depth_bias: (1 << 23) as f32,
        ..default()
    };
    paints.insert(Paint::Shade, plain.add(veil(shade)));
    let lit = |c: u32, rough: f32, metal: f32| StandardMaterial {
        base_color: hex(c),
        perceptual_roughness: rough,
        metallic: metal,
        ..default()
    };
    paints.insert(Paint::Steel, plain.add(veil(lit(0x8d9296, 0.35, 0.6))));
    paints.insert(Paint::Iron, plain.add(veil(lit(0x3a3634, 0.45, 0.55))));
    paints.insert(Paint::Stone, plain.add(veil(lit(0x5a5147, 1.0, 0.0))));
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

/// Ciò che si vede in questo fotogramma: i corpi solidi in `list`, luce, fuoco e acqua in `cards`.
struct Canvas<'a> {
    list: Vec<(Shape, Paint, Transform)>,
    cloud: &'a mut Cloud,
    /// Corvi e Locuste di questo fotogramma.
    flock: &'a mut Flock,
    lamps: Vec<Lamp>,
    /// Gli scossoni: dove e quanto forti.
    jolts: Vec<(Vec3, f32)>,
    now: f32,
    /// Secondi dal fotogramma prima, col gioco fermo zero.
    dt: f32,
    /// Da dove si guarda: i foglietti lunghi si girano verso di lì.
    eye: Vec3,
    soil: &'a Soil,
}
/// La luce di un colore, per i foglietti.
fn shine(p: Hue) -> Vec4 {
    let of = |c: Color, k: f32| {
        let c = c.to_linear();
        vec4(c.red * k, c.green * k, c.blue * k, 1.0)
    };
    match p {
        Hue::El(k) => tone(Element::ALL[k as usize]),
        Hue::Sore(k) => of(sore(Plague::ALL[k as usize]), 2.0),
        Hue::Lamp => vec4(3.4, 1.9, 0.6, 1.0),
        Hue::Gold => vec4(3.0, 2.3, 1.1, 1.0),
        Hue::Grey => vec4(0.3, 0.3, 0.32, 1.0),
        Hue::Pale => vec4(2.6, 2.5, 2.2, 1.0),
    }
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
impl Canvas<'_> {
    /// Un foglietto lungo da `a` a `b`, largo `r` per parte.
    #[allow(clippy::too_many_arguments)]
    fn strip(&mut self, kind: Kind, a: Vec3, b: Vec3, r: f32, color: Vec4, age: f32, seed: f32) {
        let (d, at) = (b - a, (a + b) * 0.5);
        if d.length() < 0.02 || r < 0.002 || !d.is_finite() {
            return;
        }
        let side = d.cross(at - self.eye).normalize_or(d.any_orthonormal_vector());
        let heat = d.length() / r;
        self.cloud.cards.push(Card { kind, at, x: d * 0.5, y: side * r, color, age, heat, seed: seed.fract().abs() });
    }
    /// Un foglietto steso a terra.
    fn flat(&mut self, kind: Kind, at: Vec3, r: f32, color: Vec4, age: f32, seed: f32) {
        let n = self.soil.normal(at);
        let x = n.any_orthonormal_vector();
        let (x, y) = (x * r, n.cross(x) * r);
        self.cloud.cards.push(Card { kind, at: at + n * 0.10, x, y, color, age, heat: 0.0, seed: seed.fract().abs() });
    }
    /// Una fiamma in piedi.
    fn blaze(&mut self, at: Vec3, tall: f32, r: f32, e: Element, age: f32, seed: f32) {
        self.strip(Kind::Blaze, at - Vec3::Y * 0.1, at + Vec3::Y * tall, r, tone(e), age, seed);
    }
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
    /// Una forma col suo bordo nero.
    fn inked(&mut self, s: Shape, p: Paint, at: Vec3, turn: Quat, scale: Vec3, line: f32) {
        self.put(s, p, at, turn, scale);
        let up = if matches!(s, Shape::Rod | Shape::Cone) { turn * Vec3::Y * line } else { Vec3::ZERO };
        let more = if up == Vec3::ZERO { Vec3::splat(line) } else { vec3(line, 2.0 * line, line) };
        self.put(s, Paint::Ink, at - up, turn, scale + more);
    }
    /// Una scarica tra due punti; `r` dice quanto è forte.
    fn arc(&mut self, p: Hue, a: Vec3, b: Vec3, r: f32, seed: i32) {
        let wide = (a.distance(b) * 0.11).clamp(0.16, 1.5);
        let color = shine(p).truncate().extend((r / 0.05).clamp(0.25, 1.6));
        self.strip(Kind::Bolt, a, b, wide, color, 0.0, h(seed, 6));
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
    /// L'aureola lascia la testa e si ferma attorno al mirino: finché sta lì si è nel lancio. Accesa se il miracolo
    /// scelto può partire, spenta se no.
    fn halo(&mut self, h: &Halo, t: f32, cam: &Transform, head: Vec3) {
        let (x, y) = (*cam.right(), *cam.up());
        let mid = cam.translation + *cam.forward() * FAR;
        let fly = ease(t / 0.16);
        let gold = Paint::Solid(if h.ready(h.pick) { Hue::Gold } else { Hue::Grey });
        let thick = 0.026 + (0.0022 - 0.026) * fly;
        self.ring(gold, head.lerp(mid, fly), x, y, RIM + (SHUT - RIM) * fly, thick, 0.0012);
        self.ring(gold, mid, x, y, 0.0016, 0.0009, 0.0006);
    }
    /// Il lampo del lancio: l'aureola si apre e sparisce.
    fn snap(&mut self, t: f32, cam: &Transform) {
        let (x, y) = (*cam.right(), *cam.up());
        let mid = cam.translation + *cam.forward() * FAR;
        let u = t / 0.30;
        if u < 1.0 {
            self.ring(Paint::Solid(Hue::Lamp), mid, x, y, SHUT * (1.0 + 2.6 * u.sqrt()), 0.0030 * (1.0 - u), 0.0);
        }
    }

    // ------------------------------------------------------------------ l'anteprima

    /// Una riga che segue il terreno.
    fn trace(&mut self, p: Paint, all: &[Vec3], thick: f32) {
        for w in all.windows(2) {
            let more = (w[1] - w[0]) * 0.1;
            self.rod(p, w[0] - more, w[1] + more, thick);
        }
    }
    fn on(&self, p: Vec3) -> Vec3 {
        // sopra l'erba bassa, o non si vedrebbe
        self.soil.on(p) + Vec3::Y * 0.35
    }
    /// Un cerchio a terra che segue le pendenze.
    fn circle(&mut self, p: Paint, at: Vec3, r: f32, thick: f32) {
        let n = (r * 5.0).clamp(20.0, 72.0) as usize;
        let all: Vec<Vec3> = (0..=n).map(|k| self.on(at + dir(k as f32 / n as f32 * TAU) * r)).collect();
        self.trace(p, &all, thick);
    }
    /// Una corsia larga `r` per parte, da `a` a `b`, chiusa in fondo.
    fn lane(&mut self, p: Paint, a: Vec3, b: Vec3, r: f32) {
        let d = (b - a).with_y(0.0);
        let side = d.normalize_or(Vec3::X).cross(Vec3::Y) * r;
        let n = (d.length() / 1.2).ceil().max(1.0) as usize;
        let run = |s: &Self, off: Vec3| (0..=n).map(|k| s.on(a + d * (k as f32 / n as f32) + off)).collect::<Vec<_>>();
        let (mut left, mut right) = (run(self, side), run(self, -side));
        right.reverse();
        left.append(&mut right);
        self.trace(p, &left, 0.035);
    }
    /// Dove cadrà il miracolo che si sta per lanciare. Poche righe di un colore solo: gli effetti vengono dopo.
    fn aim(&mut self, w: Wonder, acts: &[Act], me: Vec3, at: Vec3, ready: bool) {
        let hue = if ready { Hue::Pale } else { Hue::Grey };
        let (p, veil) = (Paint::Sight(hue), Paint::Ghost(hue));
        let beat = 1.0 + 0.04 * (self.now * 5.0).sin();
        for a in acts {
            match &a.form {
                Form::Pillar { at, r } | Form::Curse { at, r } => self.target(p, *at, r * beat),
                Form::Rubble { at, r, .. } if at.len() == 1 => self.target(p, at[0], r * beat),
                Form::Rubble { mid, .. } => self.target(p, *mid, 2.9 * beat),
                Form::Ray { from, to, r } | Form::Rush { from, to, r, .. } => self.lane(p, *from, *to, *r),
                Form::Wire { a, b } => {
                    for q in [a, b] {
                        self.rod(p, *q, *q + Vec3::Y * 1.6, 0.05);
                    }
                    for y in [0.45, 0.95, 1.45] {
                        self.rod(veil, *a + Vec3::Y * y, *b + Vec3::Y * y, 0.03);
                    }
                }
                Form::Spill { path, .. } => {
                    let all: Vec<Vec3> = path.iter().map(|q| self.on(*q)).collect();
                    self.trace(p, &all, 0.05);
                    self.circle(p, path[0], 0.6, 0.035);
                    self.circle(p, path[path.len() - 1], 1.25, 0.035);
                }
                Form::Wall { slabs } => {
                    // le rocce in trasparenza le disegna `omen.rs`: qui solo la riga dove si aprirà la terra
                    let ends = [slabs.first(), slabs.last()].map(|e| e.map(|(q, a)| (*q, dir(*a).cross(Vec3::Y) * 0.95)));
                    if let [Some((l, side)), Some((r, _))] = ends {
                        let all: Vec<Vec3> = (0..=10).map(|k| self.soil.on((l - side).lerp(r + side, k as f32 / 10.0)) + Vec3::Y * 0.06).collect();
                        self.trace(p, &all, 0.035);
                    }
                }
                Form::Circle { at, r } => self.circle(p, *at, *r, 0.05),
                Form::Shield => {
                    self.circle(p, me, 1.05, 0.04);
                    self.ring(p, me + Vec3::Y * 1.0, Vec3::X, Vec3::Z, 1.05, 0.02, 0.0);
                }
                Form::Swap { to, .. } => {
                    // chi è lontano nel grano si trova dal cerchio
                    for r in [0.9, 0.9 + (self.now * 0.9).fract() * 0.7] {
                        self.ring(p, *to + Vec3::Y * 0.12, Vec3::X, Vec3::Z, r, 0.03, 0.0);
                    }
                }
                Form::Dive { .. } => {}
            }
        }
        match (w.card().make, w.card().print) {
            (Make::Cast(..) | Make::Curse(_) | Make::Lazarus, _) => {}
            // su, e da lì si sceglie
            (Make::Dive, _) => {
                self.circle(p, me, 0.9, 0.04);
                for k in 0..3 {
                    let up = 1.5 + 2.6 * (k as f32 + (self.now * 0.8).fract());
                    self.ring(p, me + Vec3::Y * up, Vec3::X, Vec3::Z, 0.9 - 0.2 * (up / 8.0), 0.03, 0.0);
                }
            }
            (_, Print::Crater(r) | Print::Rain(r)) => self.target(p, at, r * beat),
            (_, Print::Groove(l, w)) => {
                let d = (at - me).with_y(0.0);
                let long = d.length().clamp(crate::sim::chariot::LONG.0, l);
                self.lane(p, me, me + d.normalize_or(Vec3::NEG_Z) * long, w * 0.5);
            }
            (_, Print::Wall(..)) => {}
            _ => self.target(p, at, 1.0),
        }
    }
    /// Dove si alzerà il soldato, e quanto alto: un cerchio ai piedi e l'aureola sopra la testa.
    fn stature(&mut self, at: Vec3, tall: f32, ready: bool) {
        let p = Paint::Sight(if ready { Hue::Pale } else { Hue::Grey });
        self.circle(p, at, 0.26 * tall, 0.04);
        self.ring(p, at + Vec3::Y * tall, Vec3::X, Vec3::Z, 0.13 * tall, 0.035, 0.0);
        self.rod(p, at + Vec3::Y * 0.3, at + Vec3::Y * (tall - 0.2), 0.02);
    }
    /// Il bersaglio a terra: il bordo di ciò che verrà colpito, e il centro.
    fn target(&mut self, p: Paint, at: Vec3, r: f32) {
        self.circle(p, at, r, 0.03 + 0.008 * r);
        self.circle(p, at, 0.22, 0.03);
    }

    // ------------------------------------------------------------------ gli attacchi

    fn cast(&mut self, c: &Cast, t: f32, from: Vec3) {
        if t < 0.0 {
            // dall'aureola al bersaglio
            let u = 1.0 + t / SNAP;
            let to = c.nail + Vec3::Y * 0.8;
            let tip = from.lerp(to, u);
            let tail = from.lerp(to, (u - 0.6).max(0.0));
            let tone = match (c.make, c.el()) {
                (Make::Curse(p), _) => shine(pl(p)),
                (_, e) => tone(e.unwrap_or(Element::Light)),
            };
            self.strip(Kind::Beam, tail, tip, 0.10, tone, 0.0, 0.3);
            return;
        }
        let Some(e) = c.el() else { return self.curse(c, t, from) };
        for (n, a) in c.acts.iter().enumerate() {
            if let Some((lit, span)) = c.burning() {
                let u = t - a.t - a.hit;
                match &a.form {
                    // trasformata è un tornado: arriva come sempre, poi comincia a girare
                    Form::Pillar { at, r } if u >= 0.10 => {
                        self.twister(*at, *r, lit, 1.0 - ease((u - 0.24) / 0.75));
                        continue;
                    }
                    Form::Ray { from, to, .. } if lit > 0.0 => {
                        self.wave(*from, *to, lit, span, u);
                        continue;
                    }
                    _ => {}
                }
            }
            self.act(a, e, t - a.t - a.hit, t - a.t, n as i32, from);
        }
    }
    /// Una Piaga che scende su chi c'è; poi resta solo ciò che hanno addosso.
    fn curse(&mut self, c: &Cast, t: f32, from: Vec3) {
        let Make::Curse(what) = c.make else { return };
        for a in &c.acts {
            if let Form::Curse { at, r } = &a.form {
                self.descend(what, *at, *r, t - a.hit, a.hit, from);
            }
        }
    }
    /// `u` secondi dal colpo, negativi prima; `s` secondi da quando l'attacco è cominciato.
    fn act(&mut self, a: &Act, e: Element, u: f32, s: f32, seed: i32, from: Vec3) {
        if s < 0.0 {
            return;
        }
        // i miracoli che ci sono oggi hanno ognuno il suo aspetto; il resto serve se tornano gli elementi
        match (&a.form, e) {
            (Form::Pillar { at, r }, Element::Fire) => return self.pyre(*at, *r, u, a.hit),
            (Form::Spill { path, r, .. }, Element::Acid) => return self.surge(path, *r, u),
            (Form::Ray { from, to, r }, Element::Light) => return self.lance(*from, *to, *r, u, a.hit),
            (Form::Rubble { mid, at, .. }, Element::Rock) => return self.quarry(*mid, at, u, s, a.hit),
            (Form::Wire { a: p, b: q }, Element::Bolt) => return self.strike(*p, *q, u, a.hit),
            (Form::Swap { from, to, .. }, Element::Bolt) => return self.rift(*from, *to, u, a.hit),
            (Form::Rush { from, to, dur, .. }, Element::Wind) => return self.charge(*from, *to, *dur, s),
            (Form::Dive { to, r, .. }, _) => return self.meteor(from - Vec3::Y * 0.9, *to, *r, u, a.hit),
            (Form::Wall { slabs }, _) => return self.upheave(slabs, u, a.hit),
            (Form::Circle { .. }, _) => return,
            _ => {}
        }
        let p = el(e);
        // il cerchio che si stringe dice dove e quando
        let close = |r: f32| r * (1.0 + 1.3 * (-u / a.hit.max(0.05)).clamp(0.0, 1.0));
        match &a.form {
            Form::Pillar { at, r } => {
                if u < 0.0 {
                    self.hoop(Paint::Solid(p), *at, close(*r), 0.10);
                    self.flat(Kind::Glow, *at, r * 1.5, tone(e) * 0.7, 0.0, 0.0);
                }
                self.pillar(e, *at, *r, u, seed);
            }
            Form::Ray { from, to, r } => {
                if u < 0.0 {
                    self.strip(Kind::Beam, *from, *to, 0.09, tone(e) * 0.5, 0.35, 0.1);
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
                        let (n, fade) = (h(seed * 50 + k as i32, 4), 1.0 - ease(age / 1.9));
                        match e {
                            Element::Fire => {
                                self.blaze(*q, (1.0 + 1.5 * n) * big, big * 0.7, e, 1.0 - fade.sqrt(), n);
                            }
                            Element::Bolt => {
                                let far = dir((n + (self.now * 9.0).floor() * 0.37) * TAU) * 1.4;
                                if age < 0.9 {
                                    self.arc(p, *q + Vec3::Y * 0.2, *q + far + Vec3::Y * 0.6, 0.03 * fade, k as i32);
                                }
                            }
                            Element::Water | Element::Acid if age < 0.45 => {
                                // la cresta che si alza e ricade
                                let up = Vec3::Y * (0.4 + 1.5 * (age / 0.45 * PI).sin()) * r;
                                let push = match path.get(k + 1) {
                                    Some(b) => (*b - *q).normalize_or(Vec3::X),
                                    None => Vec3::X,
                                };
                                let age = age / 0.45 * 0.8;
                                self.strip(
                                    Kind::Flood,
                                    *q - push * 0.3,
                                    *q + push * 0.5 + up,
                                    big * 0.8,
                                    tone(e),
                                    age,
                                    n,
                                );
                            }
                            Element::Wind if age < 0.7 => {
                                let a = n * TAU + self.now * 9.0;
                                let (a, b) = (dir(a) * big, dir(a + 1.8) * big + Vec3::Y * 0.9);
                                self.strip(Kind::Gust, *q + a, *q + b, 0.35, tone(e), age / 0.7, n);
                            }
                            _ => {}
                        }
                        self.flat(Kind::Glow, *q, big * 1.6, tone(e) * 0.55 * fade, 0.0, n);
                    }
                }
            }
            Form::Shield | Form::Curse { .. } | Form::Wall { .. } | Form::Circle { .. } | Form::Dive { .. } => {}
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
                        self.strip(Kind::Beam, q, q + Vec3::Y * 7.0, 1.1, tone(e), k, 0.2);
                    }
                    self.strip(Kind::Beam, *from + up, *to + up, 0.45, tone(e), k, 0.6);
                }
            }
        }
    }
    /// Un'onda che corre via raso terra; `k` da 0 a 1.
    fn shock(&mut self, p: Hue, at: Vec3, r: f32, k: f32) {
        self.flat(Kind::Ring, at, r * (0.15 + 0.95 * k.sqrt()), shine(p), k, 0.37);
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
                self.strip(Kind::Beam, q, q + Vec3::Y * 11.0, 0.6 * big * r, tone(e) * 0.6, 0.25, 0.1);
            }
        }
        if !(0.0..0.55).contains(&u) {
            return;
        }
        let k = u / 0.55;
        self.shock(p, at, r * 1.9, k);
        match e {
            Element::Bolt => {
                let loud = tone(e).truncate().extend(1.7);
                for n in 0..3 {
                    // tre scariche dalla stessa nuvola: la prima dritta, le altre di traverso
                    let top = at + sky * 0.7 + dir(n as f32 * 2.0 + seed as f32) * 3.0 * n as f32;
                    self.strip(Kind::Bolt, top, at, 2.6 - 0.6 * n as f32, loud, k, h(seed * 3 + n, 8));
                }
                self.strip(Kind::Beam, at, at + sky, 1.3 * r, tone(e), 0.2 + 0.8 * k, 0.5);
                for n in 0..5 {
                    let to = at + dir(n as f32 * 1.26 + (self.now * 9.0).floor()) * r * 1.3 + Vec3::Y * 0.15;
                    self.arc(p, at + Vec3::Y * 0.8, to, 0.06 * (1.0 - k), seed * 7 + n);
                }
            }
            Element::Wind => {
                let low = Vec3::Y * 0.1;
                self.strip(Kind::Twist, at - low, at + Vec3::Y * 10.0, r * 2.0, tone(e) * 0.7, k, 0.1);
                self.strip(Kind::Twist, at - low, at + Vec3::Y * 7.0, r * 1.1, tone(e), k, 0.3);
            }
            Element::Water | Element::Acid => {
                self.strip(Kind::Flood, at + sky * 0.5, at, r * 1.15, tone(e), k, 0.2);
                for n in 0..9 {
                    // dove tocca si apre a corona
                    let out = dir(n as f32 * 0.70 + seed as f32) * r;
                    let high = Vec3::Y * (1.2 + 1.6 * h(n, 9)) * (k * PI).sin().max(0.1);
                    let (a, b) = (at + out * 0.3, at + out * (0.8 + 1.1 * k) + high);
                    self.strip(Kind::Flood, a, b, 0.45 * r, tone(e), 0.15 + 0.85 * k, h(n, 10));
                }
            }
            Element::Rock | Element::Salt => {}
            Element::Fire => {
                self.strip(Kind::Beam, at, at + sky, r * 1.5, tone(e), k, 0.3);
                for n in 0..5 {
                    let off = dir(n as f32 * 1.257 + seed as f32) * r * if n == 0 { 0.0 } else { 0.55 };
                    let tall = if n == 0 { 9.0 } else { 3.0 + 3.0 * h(n, 12) };
                    let wide = r * if n == 0 { 1.25 } else { 0.7 };
                    self.blaze(at + off, tall * (0.45 + 0.55 * (k * 5.0).min(1.0)), wide, e, k, h(n + seed, 13));
                }
            }
            Element::Light => {
                self.strip(Kind::Beam, at, at + sky, r * 2.2, tone(e), k, 0.3);
                self.strip(Kind::Beam, at, at + sky, r * 0.9, tone(e), k * k, 0.7);
                self.flat(Kind::Glow, at, r * 3.2, tone(e), k, 0.0);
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
                self.strip(Kind::Twist, a, to, r * 1.3, tone(e), k, 0.9);
                self.strip(Kind::Beam, a, to, r * 0.5, tone(e) * 0.5, k, 0.2);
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
                self.strip(Kind::Beam, a, to, r * 0.8, tone(e) * 0.6, k, 0.2);
            }
            Element::Water | Element::Acid => {
                self.strip(Kind::Flood, a, to, r * 0.95, tone(e), k, 0.4);
                self.strip(Kind::Flood, a, to, r * 0.55, tone(e) * 1.6, k, 0.8);
            }
            Element::Fire | Element::Light => {
                self.strip(Kind::Beam, a, to, r * 1.7, tone(e), k, 0.4);
                self.strip(Kind::Beam, a, to, r * 0.7, tone(e), k * k, 0.8);
                let n = if e == Element::Fire { (a.distance(to) / 1.4) as i32 } else { 0 };
                for i in 0..n {
                    // la linea resta in fiamme per un istante
                    let q = a + d * (i as f32 + h(i, 16)) * 1.4 - Vec3::Y * r * 0.4;
                    self.blaze(q, (0.9 + 1.2 * h(i, 17)) * r * 1.4, r * 0.55, e, k, h(i, 18));
                }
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
            Line::Wake if e == Element::Wind => return self.draught(a, b, left),
            Line::Wake => return self.wake(a, b, e, left, seed),
            Line::Wall(_) if e == Element::Rock => return self.cooling(a, b, crate::sim::miracle::STAND * 1.6 - left),
            Line::Wall(_) => return self.rampart(a, b, e, seed),
        }
        if e == Element::Bolt {
            return self.fence(a, b, seed);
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
                self.strip(
                    Kind::Beam,
                    a,
                    b,
                    0.11 + 0.02 * (self.now * 34.0 + k as f32 * 2.0).sin(),
                    tone(e),
                    0.15,
                    0.3,
                );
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
            self.flat(Kind::Glow, q, 1.1 * low, tone(e) * 0.5, 0.0, 0.0);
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
                    let tall = (0.9 + 0.5 * h(k, 19)) * low;
                    self.blaze(q + off, tall, 0.38 * low, e, 0.25, h(k + seed, 20));
                }
                Element::Rock | Element::Salt => {
                    let turn = Quat::from_rotation_y(k as f32) * Quat::from_rotation_z(0.3);
                    let paint = if e == Element::Salt { Paint::Bone } else { Paint::Solid(p) };
                    self.inked(Shape::Gem, paint, q + off, turn, vec3(0.14, 0.34 * low, 0.14), 0.02);
                }
                Element::Wind => {
                    let up = (self.now * 1.3 + k as f32 * 0.31).fract();
                    let (size, a) = (0.25 + 0.45 * up, self.now * 8.0 + k as f32);
                    let (a, b) = (dir(a) * size, dir(a + 1.7) * size + Vec3::Y * 0.3);
                    self.strip(
                        Kind::Gust,
                        q + a + Vec3::Y * up,
                        q + b + Vec3::Y * up,
                        0.22,
                        tone(e),
                        up * 0.8,
                        h(k, 22),
                    );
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
            self.strip(Kind::Beam, a + off, b + off, 0.20 + 0.06 * pulse, tone(e) * 0.6, 0.3, 0.3);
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
    /// Cerchio e Scudo. `near` è quanto si guarda in prima persona: lo Scudo lì non deve coprire la vista. `hurt` è
    /// quanto lo Scudo ha appena parato.
    fn ward(&mut self, w: &Ward, at: Vec3, near: f32, hurt: f32) {
        if w.left < 1.2 && (w.left * 12.0).fract() < 0.4 {
            return;
        }
        // due Scudi insieme durano più di uno: è già tutto aperto
        let on = if w.left > w.span() { 9.0 } else { w.span() - w.left };
        match w.what {
            Piece::Circle => self.haven(at, w.r, on, w.left),
            _ => self.storm(at, on, w.left, near, hurt),
        }
    }
    /// Cosa ha addosso un nemico.
    fn mark(&mut self, m: &Mark, at: Vec3, foot: Vec3, r: f32, id: u32) {
        let now = self.now + crate::sim::own(id) * 0.37;
        let r = r.max(0.35);
        if m.acid > 0.0 {
            for k in 0..5 {
                let fall = (now * 0.9 + k as f32 * 0.2).fract();
                let q = at + dir(k as f32 * 1.26) * r * 0.8 - Vec3::Y * (fall - 0.3) * r * 1.4;
                self.ball(Paint::Ghost(el(Element::Acid)), q, 0.10 * (1.2 - fall));
            }
        }
    }
}

/// Le quattro tacche sull'aureola in testa: accese quando il miracolo è pronto.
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
    let paint = |k: usize| kit.paints[&Paint::Solid(if h.ready(k) { Hue::Lamp } else { Hue::Grey })].clone();
    if all.is_empty() {
        let Some((e, _)) = limbs.iter().find(|l| *l.1 == Limb::Halo) else { return };
        for k in 0..SEATS {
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

/// La sagoma di chi gioca nel punto dove lo porterebbe il Varco.
#[derive(Component)]
pub struct Shade;
#[allow(clippy::type_complexity)]
pub fn shade(
    mut cmd: Commands,
    view: Res<View>,
    look: Res<Look>,
    kit: Res<Kit>,
    root: Query<Entity, With<super::angel::Angel>>,
    kids: Query<&Children>,
    parts: Query<(&Mesh3d, &GlobalTransform, &InheritedVisibility), Without<Shade>>,
    mut all: Query<(&mut Mesh3d, &mut Transform, &mut Visibility), With<Shade>>,
) {
    let p = &view.sim.players[0];
    let h = &p.halo;
    let on = h.open.is_some() && h.chosen() == Wonder::Swap && h.ready(h.pick) && p.hp > 0.0;
    let to = on.then(|| view.sim.mark(0, Wonder::Swap, look.cam.translation, *look.cam.forward())).flatten();
    let acts = to.map(|(at, _)| view.sim.preview(Wonder::Swap.card().make, false, p.pos, at)).unwrap_or_default();
    let mut left = all.iter_mut();
    if let (Some(Act { form: Form::Swap { to, .. }, .. }), Some(root)) = (acts.first(), root.iter().next()) {
        // gli stessi pezzi, nella stessa posa, spostati lì
        let off = *to - p.prev.lerp(p.pos, view.alpha);
        for (m, t, _) in kids.iter_descendants(root).filter_map(|e| parts.get(e).ok()).filter(|q| q.2.get()) {
            let mut at = t.compute_transform();
            at.translation += off;
            match left.next() {
                Some((mut mesh, mut q, mut v)) => {
                    mesh.set_if_neq(m.clone());
                    *q = at;
                    v.set_if_neq(Visibility::Inherited);
                }
                None => {
                    let skin = MeshMaterial3d(kit.paints[&Paint::Shade].clone());
                    cmd.spawn((Shade, m.clone(), skin, NotShadowCaster, at, Visibility::Inherited));
                }
            }
        }
    }
    left.for_each(|(_, _, mut v)| _ = v.set_if_neq(Visibility::Hidden));
}

/// Secondi che restano a una Piaga.
fn left(m: &Mark, p: Plague) -> f32 {
    match p {
        Plague::Locusts => m.locusts,
        Plague::Tares => m.tares,
        Plague::Stigmata => m.stigmata,
        Plague::Crows => m.crows,
        Plague::Blood => m.blood,
    }
}
/// Segni che durano un attimo.
pub enum Trace {
    Link(Vec3, Vec3, Hue),
    /// Una Piaga che passa di mano.
    Leap(Vec3, Vec3, Plague),
}
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut cmd: Commands,
    view: Res<View>,
    mut look: ResMut<Look>,
    kit: Res<Kit>,
    mut cloud: ResMut<Cloud>,
    mut flock: ResMut<Flock>,
    mut pool: Local<HashMap<(Shape, Paint), Vec<Entity>>>,
    mut used: Local<Vec<Entity>>,
    mut strokes: Query<(&mut Transform, &mut Visibility), With<Stroke>>,
    mut brief: Local<Vec<(f32, Trace)>>,
    mut born: Local<HashMap<(u32, usize), f32>>,
    mut epoch: Local<(u32, f32)>,
) {
    let clock = std::time::Instant::now();
    let sim: &Sim = &view.sim;
    let now = sim.time + view.alpha * DT;
    if epoch.0 != view.epoch {
        brief.clear();
        born.clear();
        *epoch = (view.epoch, now);
    }
    let dt = (now - std::mem::replace(&mut epoch.1, now)).clamp(0.0, 0.1);
    for e in &view.pending {
        let Ev::Miracle(s) = e else { continue };
        let t = match *s {
            Sign::Plague { a, b, what } if a.distance(b) > 0.3 => Trace::Leap(a, b, what),
            Sign::Parry { a, b, el: e } => Trace::Link(a, b, el(e)),
            _ => continue,
        };
        // da una folla intera passa molto sangue insieme: ne bastano pochi fili, o non si vede più niente
        let same = |b: &&(f32, Trace)| std::mem::discriminant(&b.1) == std::mem::discriminant(&t);
        if brief.iter().filter(same).count() < 12 {
            brief.push((now, t));
        }
    }
    brief.retain(|b| now - b.0 < 0.45);
    let (cloud, flock) = (&mut *cloud, &mut *flock);
    let mut c = Canvas { list: vec![], cloud, flock, lamps: vec![], jolts: vec![], now, dt, eye: look.eye(), soil: &sim.soil };

    // dove cadrà la Stella: uccide anche chi l'ha chiamata, quindi il cerchio si vede sopra il grano
    for s in sim.stars.iter().filter(|s| s.dread() > 0.0) {
        use crate::sim::star::R;
        let warn = Paint::Sight(el(Element::Fire));
        c.circle(warn, s.at, R, 0.10);
        c.circle(warn, s.at, R * s.dread().max(0.05), 0.06);
    }
    let p = &sim.players[0];
    let h = &p.halo;
    let ago = view.alpha * DT;
    let head = |p: &Player| p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.88;
    if let Some(t) = h.open.filter(|_| p.hp > 0.0) {
        c.halo(h, t + ago, &look.cam, head(p));
        let (w, ray) = (h.chosen(), (look.cam.translation, *look.cam.forward()));
        let me = p.prev.lerp(p.pos, view.alpha);
        if let Some((at, prey)) = sim.mark(0, w, ray.0, ray.1).filter(|_| !super::omen::rising(h)) {
            c.aim(w, &sim.preview(w.card().make, h.blest(w), me, at), me, at, h.ready(h.pick));
            if w == Wonder::Lazarus
                && let Some((at, tall)) = sim.muster(0)
            {
                c.stature(at, tall, h.ready(h.pick));
            }
            if let Some(f) = prey.and_then(|id| sim.foes().into_iter().find(|f| f.id == id)) {
                // chi è nel mirino: il miracolo gli andrà dietro
                let turn = Quat::from_rotation_x(0.5) * Quat::from_rotation_y(now * 2.0);
                c.put(Shape::Torus, Paint::Solid(Hue::Gold), f.at, turn, Vec3::splat(f.r * 1.35 + 0.15).with_y(0.35));
            }
        }
    } else if let Some((_, t)) = h.last {
        c.snap(t + ago, &look.cam);
    }
    if let Some(Leap::Perch { from, t }) = p.leap {
        c.aloft(from, p.prev.lerp(p.pos, view.alpha), t + ago - LOAD);
        // dal cielo: fin dove si può cadere, e dove si cadrebbe adesso
        let at = sim.landing(0, look.cam.translation, *look.cam.forward());
        c.circle(Paint::Sight(Hue::Pale), from, DROP, 0.07);
        c.target(Paint::Sight(Hue::Pale), at, 2.4 * (1.0 + 0.04 * (now * 5.0).sin()));
    }
    for k in &sim.miracles.casts {
        c.cast(k, k.t + ago, head(&sim.players[k.who]));
    }
    for b in &sim.belts {
        let p = &sim.players[b.who];
        c.belt(b, p.prev.lerp(p.pos, view.alpha), view.alpha);
    }
    for s in &sim.pelted {
        c.flung(s, view.alpha);
    }
    let hurt = brief.iter().filter(|b| matches!(b.1, Trace::Link(..))).fold(0.0f32, |k, b| k.max(1.0 - (now - b.0) / 0.30));
    for w in &sim.miracles.wards {
        let shield = w.what == Piece::Shield;
        let q = &sim.players[w.who];
        let at = if shield || w.plus { q.prev.lerp(q.pos, view.alpha) } else { w.at };
        c.ward(w, at, if shield { look.near() } else { 0.0 }, hurt);
    }
    for (k, w) in sim.miracles.wires.iter().enumerate() {
        c.wire(w.what, w.a, w.b, w.el, w.left, k as i32);
    }
    if !sim.miracles.marks.is_empty() {
        let foes = sim.foes();
        let mut tied: Vec<Vec3> = vec![];
        let sick = |k: Plague| foes.iter().filter(|f| sim.miracles.marks.get(&f.id).is_some_and(|m| left(m, k) > 0.0)).count();
        // tanti malati, meno roba per uno: in tutto ciò che si vede resta quello
        let thin = Plague::ALL.map(|p| (8.0 / sick(p).max(1) as f32).min(1.0));
        born.retain(|k, _| sim.miracles.marks.contains_key(&k.0));
        for f in &foes {
            let Some(m) = sim.miracles.marks.get(&f.id) else { continue };
            let mut on: Since = [-1.0; 5];
            for (k, p) in Plague::ALL.into_iter().enumerate() {
                if left(m, p) > 0.0 {
                    on[k] = now - *born.entry((f.id, k)).or_insert(now);
                } else {
                    born.remove(&(f.id, k));
                }
            }
            let foot = sim.soil.on(f.at);
            c.mark(m, f.at, foot, f.r, f.id);
            c.sores(&on, f.at, foot, f.r.max(0.35), f.id, &thin);
            if m.stigmata > 0.0 {
                tied.push(f.at + Vec3::Y * f.r * 0.6);
            }
        }
        // le Stigmate legano in catena chi divide le ferite
        for (k, w) in tied.windows(2).take(26).enumerate() {
            c.thread(w[0], w[1], k as i32);
        }
    }
    c.ravens(&sim.miracles.crows, view.alpha);
    c.feast(sim, view.alpha);
    for (n, (born, t)) in brief.iter().enumerate() {
        let k = ((now - born) / 0.45).clamp(0.0, 1.0);
        match t {
            Trace::Link(a, b, h) if *h == el(Element::Bolt) => c.riposte(*a, *b, k, n as i32),
            Trace::Link(a, b, h) => {
                let (a, b) = (a.lerp(*b, (k * 1.6 - 0.6).max(0.0)), a.lerp(*b, (k * 1.6).min(1.0)));
                c.strip(Kind::Beam, a, b, 0.22, shine(*h), 0.0, 0.2);
            }
            Trace::Leap(a, b, what) => c.leaps(*what, *a, *b, k, (born * 60.0) as i32),
        }
    }
    let Canvas { list, lamps, jolts, .. } = c;
    jolts.into_iter().for_each(|(at, power)| look.shake_at(at, power));
    lamps.into_iter().for_each(|(at, color, power, max)| flash(&mut cmd, at, color, power, max));

    used.iter().for_each(|e| {
        if let Ok((_, mut v)) = strokes.get_mut(*e) {
            v.set_if_neq(Visibility::Hidden);
        }
    });
    used.clear();
    let mut count: HashMap<(Shape, Paint), usize> = HashMap::new();
    for (s, p, t) in list {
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
    if super::prova::tally() {
        eprintln!("miracoli: {} pezzi in {:.2} ms", used.len(), clock.elapsed().as_secs_f32() * 1e3);
    }
}
