//! Il Muro prima che ci sia: le stesse rocce che usciranno, in trasparenza, dove usciranno. Quella che non ha posto si
//! vede rossa e bassa: lì non nascerà niente.
use super::motion::{Spring, span};
use super::skin::keep_distance;
use super::{Look, View, mesh};
use crate::sim::deck::Wonder;
use crate::sim::miracle::{Form, Halo, slab};
use crate::sim::voxel::mat;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ColorWrites, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Glass {
    glow: Vec4,
    deep: Vec4,
    foot: Vec4,
}
/// Ogni roccia si disegna due volte: prima solo la distanza, senza colore, poi il vetro. Così di un groviglio di punte si
/// vede una pelle sola, non tutte quelle che ci stanno dietro.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
#[bind_group_data(Shell)]
pub struct Phantom {
    #[uniform(0)]
    glass: Glass,
    shell: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shell(bool);
impl From<&Phantom> for Shell {
    fn from(p: &Phantom) -> Self {
        Shell(p.shell)
    }
}
impl Material for Phantom {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/phantom.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    // erba e cespugli davanti non la coprono, chi gioca sì
    fn depth_bias(&self) -> f32 {
        (1 << 22) as f32 - if self.shell { 4096.0 } else { 0.0 }
    }
    fn specialize(
        _: &MaterialPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        keep_distance(desc);
        desc.primitive.cull_mode = Some(Face::Back);
        if key.bind_group_data.0 {
            for t in desc.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
                t.write_mask = ColorWrites::empty();
            }
            if let Some(d) = &mut desc.depth_stencil {
                d.depth_write_enabled = Some(true);
            }
        }
        Ok(())
    }
}

/// Luce e fondo di ogni stato: pronto, scarico, senza posto.
const READY: [Vec3; 2] = [vec3(1.90, 0.98, 0.20), vec3(0.17, 0.062, 0.010)];
const SPENT: [Vec3; 2] = [vec3(0.62, 0.64, 0.70), vec3(0.07, 0.075, 0.09)];
const BLOCKED: [Vec3; 2] = [vec3(2.40, 0.22, 0.10), vec3(0.26, 0.012, 0.008)];
/// Ogni quanto l'onda di luce risale le rocce, e quanto ci mette una roccia a spuntare.
const TIDE: f32 = 1.5;
const GROW: f32 = 0.24;
/// La più alta delle tre.
const TALL: f32 = 2.9;

#[derive(Component)]
pub struct Omen(usize, bool);

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut glass: ResMut<Assets<Phantom>>) {
    for k in 0..3 {
        let Some(m) = mesh::build(&slab(mat::CONCRETE, true, k), false) else { continue };
        let m = meshes.add(m);
        for shell in [true, false] {
            let look = MeshMaterial3d(glass.add(Phantom { shell, ..default() }));
            cmd.spawn((Omen(k, shell), Mesh3d(m.clone()), look, NotShadowCaster, Visibility::Hidden));
        }
    }
}

/// Come si muove la sagoma da un fotogramma all'altro.
#[derive(Default)]
pub struct Drift {
    /// Da quanto si vede, e le rocce che inseguono il mirino.
    since: f32,
    at: [Spring<Vec3>; 3],
    /// Quanto ognuna è fuori da terra, e quanto manca il posto.
    up: [Spring<f32>; 3],
    shut: [f32; 3],
    lit: f32,
}

/// Appena lanciato, la sagoma lascia la scena alle rocce vere: se no ricompare rossa in mezzo a loro.
pub fn rising(h: &Halo) -> bool {
    h.chosen() == Wonder::Wall && h.last.is_some_and(|(k, t)| k == h.pick && t < 1.2)
}

pub fn show(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    mut glass: ResMut<Assets<Phantom>>,
    mut all: Query<(&Omen, &mut Transform, &mut Visibility, &MeshMaterial3d<Phantom>)>,
    mut d: Local<Drift>,
) {
    let sim = &view.sim;
    let p = &sim.players[0];
    let h = &p.halo;
    let plan = h.open.filter(|_| p.hp > 0.0 && !rising(h) && h.chosen() == Wonder::Wall).and_then(|_| {
        let me = p.prev.lerp(p.pos, view.alpha);
        let (at, _) = sim.mark(0, Wonder::Wall, look.cam.translation, *look.cam.forward())?;
        sim.preview(Wonder::Wall.card().make, false, me, at).into_iter().find_map(|a| match a.form {
            Form::Wall { slabs } => Some(slabs),
            _ => None,
        })
    });
    let Some(slabs) = plan else {
        d.since = 0.0;
        for (_, _, mut v, _) in &mut all {
            v.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let dt = time.delta_secs().clamp(1e-4, 0.05);
    let ease = |k: f32| 1.0 - (-k * dt).exp();
    let fresh = d.since == 0.0;
    d.since += dt;
    let ready = h.ready(h.pick);
    d.lit = if fresh { ready as i32 as f32 } else { d.lit + (ready as i32 as f32 - d.lit) * ease(10.0) };
    let mut made = [(Transform::IDENTITY, Glass::default()); 3];
    for (k, (spot, a)) in slabs.iter().enumerate().take(3) {
        let on = sim.footing(p.pos, *spot);
        let goal = sim.soil.on(*spot);
        if fresh || d.at[k].x.distance(goal) > 9.0 {
            // appena chiamata spunta da terra; quella in mezzo per prima
            (d.at[k], d.up[k]) = (Spring { x: goal, v: Vec3::ZERO }, default());
            d.shut[k] = on.is_none() as i32 as f32;
        }
        // le rocce inseguono il mirino con un filo di peso, senza oscillare
        let at = d.at[k].to(goal, 900.0, 58.0, dt);
        d.shut[k] += (on.is_none() as i32 as f32 - d.shut[k]) * ease(14.0);
        let shut = d.shut[k];
        let late = if k == 1 { 0.0 } else { 0.07 };
        let want = if d.since < late { 0.0 } else { 1.0 - 0.72 * shut };
        let up = d.up[k].to(want, (2.4 / GROW).powi(2) * 4.0, 22.0, dt).max(0.02);
        let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(TAU * 0.25 - a)).with_scale(vec3(1.0, up, 1.0));
        let live = [0, 1].map(|n| SPENT[n].lerp(READY[n], d.lit).lerp(BLOCKED[n], shut));
        // l'onda sale solo se si può lanciare
        let tide = if ready && shut < 0.5 { ((d.since - late) / TIDE).fract() * 1.3 } else { -1.0 };
        let g = Glass { glow: live[0].extend(1.0), deep: live[1].extend(tide), foot: vec4(at.y, TALL * up, span(d.since - late, 0.0, 0.08), 0.0) };
        made[k] = (t, g);
    }
    for (o, mut t, mut v, m) in &mut all {
        *t = made[o.0].0;
        v.set_if_neq(Visibility::Inherited);
        if let Some(mut g) = glass.get_mut(&m.0).filter(|_| !o.1) {
            g.glass = made[o.0].1;
        }
    }
}
