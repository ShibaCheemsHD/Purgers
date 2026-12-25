//! Effetti sull'immagine: pixel, retino, scie. Il combattimento li scuote, la passata finale (finish.wesl) li disegna.
use super::style::Finish;
use super::{Cam, Look, View};
use crate::sim::Ev;
use bevy::prelude::*;

pub const NAMES: [&str; 6] = ["NESSUNO", "PIXEL FISSI", "PIXEL A SCOPPIO", "PIXEL IN LONTANANZA", "RETINO", "SCIE"];

/// Scossone: parte da un punto del mondo, si allarga e si spegne.
struct Wave {
    at: Vec3,
    reach: f32,
    power: f32,
    age: f32,
    life: f32,
}
#[derive(Resource)]
pub struct Effect {
    pub kind: usize,
    waves: Vec<Wave>,
    hurt: f32,
}
impl Effect {
    pub fn new(kind: usize) -> Effect {
        Effect { kind: kind.min(NAMES.len() - 1), waves: vec![], hurt: 0.0 }
    }
}

pub fn update(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    look: Res<Look>,
    view: Res<View>,
    mut fx: ResMut<Effect>,
    cam: Single<(&Camera, &Transform, &Projection, &mut Finish), With<Cam>>,
) {
    if look.grabbed && keys.just_pressed(KeyCode::KeyB) {
        fx.kind = (fx.kind + 1) % NAMES.len();
    }
    let dt = time.delta_secs();
    for w in &mut fx.waves {
        w.age += dt;
    }
    fx.waves.retain(|w| w.age < w.life);
    fx.hurt = (fx.hurt - dt * 1.6).max(0.0);
    for e in &view.pending {
        // punto, raggio in metri, forza, durata
        let (at, reach, power, life) = match e {
            Ev::Tracer { to, hit: true, heavy, .. } if *heavy => (*to, 1.0, 1.0, 0.30),
            Ev::Tracer { to, hit: true, .. } => (*to, 0.55, 0.75, 0.20),
            Ev::Severed(p) => (*p, 1.1, 0.9, 0.38),
            Ev::Died(p, _) => (*p + Vec3::Y * 0.5, 2.0, 1.1, 0.60),
            Ev::Blast(p) => (*p, 3.4, 1.35, 0.70),
            Ev::Hurt => {
                fx.hurt = 1.0;
                continue;
            }
            _ => continue,
        };
        fx.waves.push(Wave { at, reach, power, age: 0.0, life });
    }
    // se sono troppi restano i più forti
    fx.waves.sort_by(|a, b| b.power.total_cmp(&a.power));
    fx.waves.truncate(12);

    let (camera, place, lens, mut fin) = cam.into_inner();
    let fov = if let Projection::Perspective(p) = lens { p.fov } else { 1.0 };
    let weak = 1.0 - (view.sim.players[0].hp / 45.0).clamp(0.0, 1.0);
    fin.fx = vec4(fx.kind as f32, time.elapsed_secs() % 600.0, fx.hurt.max(weak * 0.7), fov);
    let global = GlobalTransform::from(*place);
    fin.waves = [Vec4::ZERO; 12];
    for (slot, w) in fin.waves.iter_mut().zip(&fx.waves) {
        let away = w.at - place.translation;
        let depth = away.dot(*place.forward());
        let Some(ndc) = camera.world_to_ndc(&global, w.at).filter(|_| depth > 0.2) else { continue };
        let t = w.age / w.life;
        let open = 1.0 - (1.0 - t).powi(3);
        let reach = w.reach * (0.35 + 0.65 * open) / (2.0 * depth.max(1.2) * (fov * 0.5).tan());
        *slot = vec4(
            ndc.x * 0.5 + 0.5,
            0.5 - ndc.y * 0.5,
            reach,
            (t * 64.0).floor() + (w.power * (1.0 - t * t) * 0.5).clamp(0.001, 0.98),
        );
    }
}
