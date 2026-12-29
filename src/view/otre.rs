//! La luce degli otri: sgonfi hanno appena un lume dentro, gonfi sono un razzo di segnalazione che si vede da tutta la zona.
use super::View;
use super::skin::Beam;
use crate::sim::otre::{Act, Otre};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// Più di così non sono mai accesi insieme: due attivi, e i più vicini che galleggiano.
const LAMPS: usize = 4;
const FAR: f32 = 60.0;

#[derive(Component)]
pub struct Lamp(usize);
/// Le luci che la foschia non nasconde.
#[derive(Component)]
pub struct Glow {
    of: usize,
    what: Part,
}
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// L'alone attorno.
    Halo,
    /// La brace dentro la vescica: contro il cielo nero è lei che si vede.
    Core,
    /// La scia di chi vola via o cade.
    Tail,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut beams: ResMut<Assets<Beam>>) {
    let ball = meshes.add(Sphere::new(1.0).mesh().uv(32, 20));
    let tail = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(28).without_caps());
    for of in 0..LAMPS {
        cmd.spawn((Lamp(of), PointLight { intensity: 0.0, range: 1.0, ..default() }, Transform::default()));
        for (mesh, what) in [(&ball, Part::Halo), (&ball, Part::Core), (&tail, Part::Tail)] {
            cmd.spawn((
                Glow { of, what },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(beams.add(Beam { color: Vec4::ZERO })),
                NotShadowCaster,
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
}

pub fn update(
    view: Res<View>,
    fixed: Res<Time<Fixed>>,
    mut beams: ResMut<Assets<Beam>>,
    eye: Query<&GlobalTransform, With<Camera3d>>,
    mut lamps: Query<(&Lamp, &mut Transform, &mut PointLight)>,
    mut glows: Query<(&Glow, &mut Transform, &mut Visibility, &MeshMaterial3d<Beam>), Without<Lamp>>,
) {
    let sim = &view.sim;
    let me = sim.players[0].pos;
    let eye = eye.iter().next().map_or(me, |t| t.translation());
    // prima chi è acceso, poi i più vicini
    let rank = |o: &Otre| o.pos.distance(me) - if o.awake() { 1000.0 } else { 0.0 };
    let mut all: Vec<&Otre> = sim.otri.iter().filter(|o| o.awake() || o.pos.distance(me) < FAR).collect();
    all.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
    // la simulazione va a passi fissi: la luce segue il corpo disegnato a metà fra due
    let lag = (fixed.overstep_fraction() - 1.0) * crate::sim::DT;
    let at = |o: &Otre| o.center() + o.vel * lag;
    // quanto splende: un lume da sgonfio, che batte sempre più in fretta mentre si gonfia
    let power = |o: &Otre| {
        let beat = 0.5 + 0.5 * (sim.time * (3.0 + 22.0 * o.full) + crate::sim::own(o.id)).sin();
        // in cerchio è alto e contro il buio: deve leggersi già lì, non solo quando si gonfia
        let up = if o.awake() { (0.50 + 0.20 * beat) * (1.0 - o.full) } else { 0.0 };
        0.10 + o.full * (0.75 + 0.25 * beat) + up
    };
    let hue = |o: &Otre| if o.live { vec3(1.0, 0.16, 0.08) } else { vec3(1.0, 0.36, 0.12) };
    for (lamp, mut t, mut l) in &mut lamps {
        let Some(o) = all.get(lamp.0) else {
            l.intensity = 0.0;
            continue;
        };
        let (k, c) = (power(o), hue(o));
        // da bomba la luce sta a terra, dove cadrà: chi gioca non guarda il cielo
        t.translation = match o.act {
            Act::Dive(to) => to + Vec3::Y * 1.2,
            Act::Swell if o.live => me + Vec3::Y * 1.9,
            _ => at(o) - Vec3::Y * 1.3,
        };
        (l.color, l.intensity, l.range) = (Color::srgb(c.x, c.y + 0.12, c.z), 900_000.0 * k, 9.0 + 26.0 * o.full);
    }
    for (g, mut t, mut v, m) in &mut glows {
        let Some(o) = all.get(g.of) else {
            *v = Visibility::Hidden;
            continue;
        };
        let fast = matches!(o.act, Act::Flee(_) | Act::Dive(_));
        let off = match g.what {
            Part::Halo => false,
            Part::Core => !o.awake(),
            Part::Tail => !fast,
        };
        *v = if off { Visibility::Hidden } else { Visibility::Inherited };
        let k = power(o);
        // da lontano l'alone cresce, se no diventa un puntino
        let far = 1.0 + (o.pos.distance(me) / 40.0).min(3.0) * if o.awake() { o.full.max(0.4) } else { 0.0 };
        if g.what == Part::Tail {
            let back = (-o.vel).normalize_or(Vec3::Y);
            let long = 0.36 * o.vel.length() * far.sqrt();
            *t = Transform::from_translation(at(o) + back * long * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, back))
                .with_scale(vec3(0.30 * far, long, 0.30 * far));
        } else {
            let wide = if g.what == Part::Core { o.girth() * (1.5 + 0.5 * k) } else { 1.3 + 2.4 * o.full };
            // la luce sta dietro di lui, non davanti: se no lo sbiadisce, e giallo com'è si perde nel cielo giallo
            let back = (at(o) - eye).normalize_or(Vec3::Y) * (o.girth() + wide * far * 0.9);
            *t = Transform::from_translation(at(o) + back).with_scale(Vec3::splat(wide * far));
        }
        if let Some(mut b) = beams.get_mut(&m.0) {
            b.color = match g.what {
                Part::Tail => (hue(o) * k * 1.3).extend(0.0),
                Part::Halo => (hue(o) * k * 0.5).extend(4.0),
                Part::Core => (hue(o) * (0.4 + 1.3 * k)).extend(2.0),
            };
        }
    }
}
