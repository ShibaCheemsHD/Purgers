//! Il volo visto da fuori: come si stende il corpo, dove va la telecamera, le scie d'aria sulle punte delle ali.
//! Quando si vola e che cosa si sfonda lo decide `sim/fly.rs`.
use super::angel::Limb;
use super::burst::{Cloud, Kind};
use super::motion::span;
use super::{Look, View};
use crate::sim::voxel::hash3;
use crate::sim::{Player, World, wrap};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Attorno a che altezza si stende il corpo, e di quanto: coi piedi appena sotto la testa si vede ancora la schiena.
const HUB: f32 = 1.05;
const PRONE: f32 = 1.12;
/// Battiti d'ala al secondo.
const FLAPS: f32 = 1.7;

/// Il volo addolcito tra un fotogramma e l'altro.
#[derive(Clone, Copy, Default)]
pub struct Soar {
    /// 0 a piedi, 1 disteso in volo.
    pub k: f32,
    /// 0 appena partito, 1 a tutta velocità.
    pub rush: f32,
    pub bank: f32,
    /// Di quanto il corpo punta altrove rispetto allo sguardo.
    pub off: f32,
    /// 1 quando si passa in un varco: la telecamera ci si deve infilare dietro.
    pub tight: f32,
    /// Quanto sta indietro la telecamera, addolcito.
    pub room: f32,
    /// Da quanto si è smesso di volare, in secondi.
    since: f32,
    climb: f32,
    t: f32,
}
impl Soar {
    pub fn run(&mut self, sim: &World, p: &Player, yaw: f32, dt: f32) {
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let up = p.fly.is_some();
        self.since = if up { 0.0 } else { self.since + dt };
        self.k += (up as i32 as f32 - self.k) * ease(if up { 5.5 } else { 8.0 });
        let (rush, bank, off, climb) = p.fly.as_ref().map_or((0.0, 0.0, 0.0, 0.0), |f| {
            (f.rush(), f.bank, wrap(f.way - yaw), (p.vel.y / f.speed.max(1.0)).atan())
        });
        // si abbassa prima di arrivarci: guarda avanti quanto si fa in un quarto di secondo
        let wall = p.fly.as_ref().is_some_and(|f| {
            let ahead = p.pos + Vec3::Y * 1.05 + f.dir() * (2.0 + 0.12 * f.speed);
            f.since < 0.35 || !sim.props.touched(ahead, 1.6).is_empty()
        });
        self.tight += (wall as i32 as f32 - self.tight) * ease(if wall { 16.0 } else { 4.0 });
        self.rush += (rush - self.rush) * ease(4.0);
        self.bank += (bank - self.bank) * ease(9.0);
        self.off += (off - self.off) * ease(if up { 16.0 } else { 10.0 });
        self.climb += (climb - self.climb) * ease(7.0);
        self.t = p.fly.as_ref().map_or(self.t + dt, |f| f.t);
    }
    /// Appena ci si pianta contro qualcosa crolla tutto addosso: per un momento le macerie non devono coprire l'angelo.
    pub fn rubble(&self, flying: bool) -> bool {
        !flying && self.since < 1.2
    }
    /// Il corpo intero disteso e piegato in curva, nello spazio dell'angelo.
    pub fn lie(&self) -> Transform {
        if self.k < 0.002 {
            return Transform::IDENTITY;
        }
        let pitch = -PRONE * self.k + self.climb * 0.8 * self.k;
        let q = Quat::from_rotation_z(-self.bank * 0.75 * self.k) * Quat::from_rotation_x(pitch);
        let hub = Vec3::Y * HUB;
        Transform::from_translation(hub - q * hub).with_rotation(q)
    }
    /// Il battito: grande in partenza, a tutta velocità le ali quasi non si muovono. Positivo quando spinge giù.
    pub fn clap(&self) -> f32 {
        let much = (1.0 - 0.86 * self.rush) * span(self.k, 0.1, 0.6);
        (self.t * FLAPS * TAU).sin() * 0.62 * much
    }
    /// Quale battito è, e quanto è forte: serve a chi lo deve far sentire.
    pub fn stroke(&self) -> (u32, f32) {
        ((self.t * FLAPS + 0.25) as u32, (1.0 - self.rush) * self.k)
    }
}

/// L'aria strappata: due nastri dalle punte delle ali, e strie che scorrono ai lati di chi guarda.
pub fn wake(
    view: Res<View>,
    look: Res<Look>,
    wings: Query<(&Limb, &GlobalTransform)>,
    mut cloud: ResMut<Cloud>,
    mut last: Local<Option<[Vec3; 2]>>,
    mut n: Local<u32>,
) {
    let p = &view.sim.players[0];
    let Some(f) = p.fly.as_ref().filter(|_| p.limp.is_none()) else {
        *last = None;
        return;
    };
    *n = n.wrapping_add(1);
    let s = &look.soar;
    // la punta vera, dov'era un fotogramma fa: a un trentesimo di secondo non si vede
    let mut tips = [Vec3::ZERO; 2];
    for (l, t) in &wings {
        match l {
            Limb::TipL => tips[1] = t.transform_point(vec3(-1.12, 0.02, 0.0)),
            Limb::TipR => tips[0] = t.transform_point(vec3(1.12, 0.02, 0.0)),
            _ => {}
        }
    }
    let k = s.rush * s.k;
    if let Some(was) = *last {
        for (a, b) in was.into_iter().zip(tips) {
            // da un fotogramma all'altro si salda col pezzo prima
            if k > 0.25 && a.distance(b) < 3.0 {
                cloud.trace(Kind::Beam, a, b, 0.040, 0.20, vec4(1.0, 0.98, 0.90, 0.60) * k);
            }
        }
    }
    *last = Some(tips);
    let r = |k: i32| hash3(IVec3::new(*n as i32, k, 3), 77);
    let (dir, eye) = (f.dir(), look.cam.translation);
    if k > 0.35 && n.is_multiple_of(2) {
        // lontane dal centro dello schermo: danno la velocità senza coprire la strada
        let a = r(1) * TAU;
        let side = dir.cross(Vec3::Y) * a.cos() * (2.6 + 2.0 * r(2)) + Vec3::Y * (a.sin().abs() * 2.4 + 0.1);
        let from = eye + dir * (7.0 + 9.0 * r(3)) + side;
        cloud.trace(Kind::Beam, from, from - dir * (1.6 + 2.0 * k), 0.010, 0.16, vec4(0.9, 0.9, 0.85, 0.40) * k);
    }
    // raso terra alza polvere
    let foot = view.sim.soil.on(p.pos);
    if p.pos.y - foot.y < 1.3 && n.is_multiple_of(4) {
        let out = dir.cross(Vec3::Y) * if n.is_multiple_of(8) { 1.0 } else { -1.0 };
        cloud.smoke(foot + out * 0.6 + Vec3::Y * 0.15, out * 3.0 + Vec3::Y * 0.9 + dir * 4.0, 0.75, 0.7, vec4(0.21, 0.175, 0.135, 0.45) * (0.4 + 0.6 * k));
    }
}
