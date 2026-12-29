//! Il volo visto da fuori: come si stende il corpo, dove va la telecamera, le scie d'aria sulle punte delle ali.
//! Quando si vola e che cosa si sfonda lo decide `sim/fly.rs`.
use super::angel::Limb;
use super::burst::{Card, Cloud, Kind};
use super::motion::{Spring, span};
use super::{Look, View};
use crate::sim::fly::TWIRL;
use crate::sim::voxel::{hash3, raycast_world};
use crate::sim::{Player, World, wrap};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Attorno a che altezza si stende il corpo, e di quanto: coi piedi appena sotto la testa si vede ancora la schiena.
const HUB: f32 = 1.05;
const PRONE: f32 = 1.12;
/// Battiti d'ala al secondo.
const FLAPS: f32 = 1.7;
/// A tutta velocità si plana, e ogni tanto si danno due battiti pieni: ogni quanti secondi.
const STROKE: f32 = 3.2;
/// Quanto si piega il corpo in curva.
const LEAN: f32 = 1.12;
/// L'avvitamento con cui si rompe l'aria, arrivati a tutta velocità.
const BREAK: f32 = 0.80;
/// Lo spazio tenuto libero attorno agli occhi, e il minimo tra loro e chi vola.
const GAP: f32 = 0.25;
const NEAR: f32 = 2.1;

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
    /// Prima di partire si raccoglie sulle gambe, le ali su.
    pub crouch: f32,
    /// Ali chiuse e spalla avanti: sta per sfondare qualcosa.
    pub ram: f32,
    /// Ali strette addosso, per una spallata, un avvitamento o una picchiata.
    pub tuck: f32,
    /// Appena passato di là: le ali si riaprono di scatto.
    pub burst: f32,
    /// Frena a terra: ali spalancate, corpo all'indietro.
    pub brake: f32,
    /// Quanto sta passando dalla telecamera a piedi a quella in volo.
    pub shift: f32,
    /// Le gambe arrivano dopo il resto del corpo: di lato e in alto.
    pub legs: Vec2,
    climb: f32,
    t: f32,
    /// Il corpo pesa: si piega, si alza e si avvita con un po' di ritardo, e un poco oltre.
    pitch: Spring<f32>,
    roll: Spring<f32>,
    tail: Spring<Vec2>,
    /// L'avvitamento in corso: da che parte e a che punto è, 0..1.
    twirl: (f32, f32),
    /// Quello con cui si rompe l'aria: da quanto dura, e se in questo volo c'è già stato.
    feat: Option<f32>,
    done: bool,
    stuck: bool,
    /// La spalla con cui sfonda: una volta l'una, una volta l'altra.
    side: f32,
    was: f32,
    /// Quanto sta indietro la telecamera, addolcito.
    room: f32,
    /// La velocità che la telecamera crede ancora di avere.
    pace: f32,
    /// Di quanto gira attorno a chi vola, e di quanto sta di lato e sopra.
    swing: f32,
    drift: Spring<Vec2>,
    tilt: Spring<f32>,
    punch: Spring<f32>,
    /// Da quanto si è smesso di volare, in secondi.
    since: f32,
}
fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Quanta strada libera c'è verso `d`, al massimo `far`. `leaves`: contano anche i cespugli. `loose`: anche i pezzi che cadono.
fn reach(sim: &World, from: Vec3, d: Vec3, far: f32, leaves: bool, loose: bool) -> f32 {
    let big = sim.chunks.iter().map(|c| &c.body).filter(|b| loose && b.grid.count > 400);
    let walls = sim.props.along(from, d, far + GAP).map(|w| w.1).filter(|w| leaves || !w.soft).map(|w| &w.body);
    walls.chain(big).filter_map(|w| raycast_world(&w.grid, &w.pose, from, d, far + GAP)).fold(far, |a, h| a.min((h.t - GAP).max(0.0)))
}
/// A metà strada tra due telecamere può esserci un muro: ci si ferma prima.
pub fn clear(sim: &World, eye: Vec3, at: Vec3) -> Vec3 {
    let long = eye.distance(at);
    if long < 0.05 { at } else { eye.lerp(at, reach(sim, eye, (at - eye) / long, long, false, false) / long) }
}
/// Sotto questa distanza le fronde non spingono più chi guarda.
const LEAFY: f32 = 2.6;

impl Soar {
    pub fn run(&mut self, sim: &World, p: &Player, yaw: f32, dt: f32) {
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let toward = |x: &mut f32, goal: f32, up: f32, down: f32| *x += (goal - *x) * ease(if goal > *x { up } else { down });
        let up = p.fly.is_some();
        let fresh = up && self.since > 0.0;
        if fresh {
            // si parte: chi guarda resta indietro di colpo
            (self.done, self.feat) = (false, None);
            self.side = if self.side > 0.0 { -1.0 } else { 1.0 };
            self.pace = 0.0;
            self.punch.v += 1.5;
        }
        // all'inizio non si è appena atterrati: se no per un secondo sparisce ciò che cade davanti
        self.since = if up { 0.0 } else if self.t == 0.0 { 9.0 } else { self.since + dt };
        self.k += (up as i32 as f32 - self.k) * ease(if up { 5.5 } else { 8.0 });
        // `slam` rimbalza indietro: quello non è frenare
        let ahead = p.vel.dot(vec3(-yaw.sin(), 0.0, -yaw.cos())) > 1.0;
        toward(&mut self.brake, (!up && self.since < 0.42 && self.t > 0.0 && ahead) as i32 as f32, 18.0, 7.0);
        // chi si è piantato contro un muro ha addosso il varco che ha fatto: per un momento si resta dietro di lui
        self.stuck = if up { false } else { self.stuck || self.since < 0.1 && !ahead };
        toward(&mut self.shift, (up || self.stuck && self.since < 0.8) as i32 as f32, 5.0, 3.2);
        if self.shift < 0.002 && !up {
            self.shift = 0.0;
        }
        toward(&mut self.crouch, p.gathering() as i32 as f32, 16.0, 12.0);

        let lean = -self.bank * 0.21 - self.twirl.0 * 0.10 * self.curl();
        self.tilt.to(if up { lean } else { 0.0 }, 38.0, 8.5, dt);
        self.punch.to(0.0, 60.0, 9.0, dt);
        let Some(f) = &p.fly else {
            self.pace = p.vel.with_y(0.0).length();
            for x in [&mut self.rush, &mut self.bank, &mut self.off, &mut self.climb, &mut self.ram, &mut self.tight] {
                *x *= 1.0 - ease(7.0);
            }
            self.burst *= 1.0 - ease(4.0);
            self.tuck *= 1.0 - ease(14.0);
            self.twirl = (0.0, 0.0);
            // chi frena si impenna, poi torna dritto con un colpo di reni
            self.pitch.to(0.42 * self.brake, 85.0, 12.5, dt);
            self.roll.to(0.0, 90.0, 14.0, dt);
            self.legs = self.tail.to(Vec2::ZERO, 90.0, 11.0, dt);
            self.t += dt;
            return;
        };
        self.t = f.t;
        // si abbassa prima di arrivarci: guarda avanti quanto si fa in un quarto di secondo
        let near = |d: f32, r: f32| {
            let at = p.pos + Vec3::Y * 1.05 + p.vel.normalize_or(f.dir()) * d;
            sim.props.touched(at, r).into_iter().any(|w| !sim.props[w].soft)
        };
        let wall = f.since < 0.35 || near(2.0 + 0.12 * f.speed, 1.6);
        toward(&mut self.tight, wall as i32 as f32, 16.0, 4.0);
        toward(&mut self.ram, (near(1.6 + 0.16 * f.speed, 0.9) || f.since < 0.05) as i32 as f32, 20.0, 6.5);
        if f.since < self.was {
            // di là: le ali si spalancano, chi guarda sente la botta
            if self.was > 0.5 {
                self.side = -self.side;
            }
            self.burst = 1.0;
            self.punch.v += 0.9;
        }
        self.was = f.since;
        self.burst *= 1.0 - ease(3.4);
        self.rush += (f.rush() - self.rush) * ease(4.0);
        self.bank += (f.bank - self.bank) * ease(9.0);
        self.off += (wrap(f.way - yaw) - self.off) * ease(16.0);
        self.climb += ((p.vel.y / f.speed.max(1.0)).atan() - self.climb) * ease(7.0);

        // ---- avvitamenti: quelli chiesti, e quello con cui si arriva a tutta velocità se la strada è libera
        if !self.done && self.rush > 0.80 {
            self.done = true;
            if self.ram < 0.2 && self.bank.abs() < 0.45 && f.twirl.1 > 0.9 {
                self.feat = Some(0.0);
                self.punch.v += 1.3;
            }
        } else {
            self.feat = self.feat.map(|t| t + dt).filter(|t| *t < BREAK);
        }
        self.twirl = match self.feat {
            _ if f.twirl.1 < TWIRL => (f.twirl.0, f.twirl.1 / TWIRL),
            Some(t) => (self.side, t / BREAK),
            None => (0.0, 0.0),
        };
        let curl = self.curl();
        let stoop = 0.55 * span(-self.climb, 0.06, 0.25);
        let tuck = self.ram.max(curl * 0.80).max(stoop) * (1.0 - self.burst * 0.8);
        toward(&mut self.tuck, tuck, 24.0, 16.0);

        // ---- il corpo. Prima si inarca all'indietro, poi si butta avanti
        let rear = 1.0 - span(f.t, 0.10, 0.26);
        let lie = -PRONE + self.climb * 0.95 + 0.26 * self.ram + 0.12 * self.burst;
        let was = (self.pitch.x, self.roll.x);
        self.pitch.to(lie * (1.0 - rear) + 0.30 * rear, 75.0, 11.5, dt);
        // in curva si piega; nella spallata gira una spalla avanti; planando dondola appena
        let sway = (self.t * 0.9).sin() * 0.07 * self.rush;
        self.roll.to(-self.bank * LEAN - self.side * 0.62 * self.ram * (1.0 - 0.7 * self.burst) + sway, 80.0, 11.0, dt);
        // le gambe restano dov'erano
        let turn = vec2(self.roll.x - was.1, self.pitch.x - was.0) / dt.max(1e-4);
        self.tail.v += vec2(-turn.x * 0.35, turn.y * 0.30).clamp_length_max(4.0) * dt * 9.0;
        self.legs = self.tail.to(vec2(0.0, -0.05 * self.clap()), 70.0, 7.5, dt).clamp_length_max(0.35);
    }
    /// Quanto è nel mezzo di un avvitamento.
    fn curl(&self) -> f32 {
        (self.twirl.1 * TAU * 0.5).sin().max(0.0)
    }
    /// Si sta avvitando da solo, arrivato a tutta velocità: qui si vede l'aria rompersi.
    fn breaking(&self) -> bool {
        self.feat == Some(0.0)
    }
    /// Appena ci si pianta contro qualcosa crolla tutto addosso: per un momento le macerie non devono coprire l'angelo.
    pub fn rubble(&self, flying: bool) -> bool {
        !flying && self.since < 1.2
    }
    /// Il corpo intero disteso e piegato in curva, nello spazio dell'angelo.
    pub fn lie(&self) -> Transform {
        if self.k < 0.002 && self.pitch.x.abs() < 0.004 && self.roll.x.abs() < 0.004 {
            return Transform::IDENTITY;
        }
        let q = Quat::from_rotation_z(self.roll.x) * Quat::from_rotation_x(self.pitch.x);
        // l'avvitamento è attorno alla schiena: da qualunque parte punti
        let q = Quat::from_rotation_z(-self.twirl.0 * TAU * soft(self.twirl.1)) * q;
        let hub = Vec3::Y * HUB;
        // ogni battito lo solleva, e girando su se stesso sta più alto: le ali non toccano terra
        let lift = 0.09 * self.clap() * self.k + 0.35 * self.curl();
        Transform::from_translation(hub + Vec3::Y * lift - q * hub).with_rotation(q)
    }
    /// Quanto sono forti i battiti adesso.
    fn beat(&self) -> f32 {
        let at = self.t.rem_euclid(STROKE) * FLAPS;
        let power = if self.t > STROKE && at < 2.0 { (at * 0.5 * TAU * 0.5).sin() * 0.75 } else { 0.0 };
        let much = (1.0 - 0.90 * self.rush).max(power).max(span(self.climb, 0.06, 0.30));
        much * (1.0 - self.tuck) * span(self.k, 0.1, 0.6)
    }
    /// Il battito: grande in partenza e in salita, planando le ali quasi non si muovono. Positivo quando spinge giù.
    pub fn clap(&self) -> f32 {
        // riaprendosi sbattono una volta, tutte e due insieme
        (self.t * FLAPS * TAU).sin() * 0.72 * self.beat() + 0.55 * self.burst * (1.0 - self.burst) * 4.0 - 0.55 * self.crouch - 0.45 * self.brake
    }
    /// Quale battito è, e quanto è forte: serve a chi lo deve far sentire.
    pub fn stroke(&self) -> (u32, f32) {
        ((self.t * FLAPS + 0.25) as u32, self.beat())
    }

    // ------------------------------------------------------------------ la telecamera

    /// Da dove si guarda chi vola. Non sta incollata: resta indietro quando accelera e gli finisce quasi addosso quando un
    /// muro lo rallenta; in curva gli gira attorno e se ne vede il fianco; se sale lo guarda da sotto, contro il cielo.
    pub fn chase(&mut self, sim: &World, p: &Player, eye: Vec3, yaw: f32, pitch: f32, dt: f32) -> Vec3 {
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let flying = p.fly.is_some();
        let rubble = self.rubble(flying);
        let speed = p.fly.as_ref().map_or(p.vel.with_y(0.0).length(), |f| f.speed);
        self.pace += (speed - self.pace) * ease(2.0);
        let late = ((speed - self.pace) * 0.22).clamp(-1.3, 3.2);
        let open = 1.0 - self.tight;
        self.swing += (self.off.clamp(-0.9, 0.9) * 0.55 * open - self.swing) * ease(4.5);
        // dritto per dritto scivola piano da una parte all'altra; in curva sta all'interno, e lascia vedere dove si va
        let wander = vec2((self.t * 0.55).sin() * 0.85, (self.t * 0.83).sin() * 0.16) * self.rush;
        let low = 1.0 - span(p.fly.as_ref().map_or(9.0, |f| f.t), 0.15, 0.95);
        let want = vec2(
            (wander.x + self.bank * 1.15) * open,
            // più giù di così chi vola esce dal quadro
            (0.80 + 0.25 * self.rush + wander.y - 1.75 * low * open - 2.6 * self.climb.clamp(-0.25, 0.55) * open - 0.95 * self.tight).max(-0.85),
        );
        let side = self.drift.to(want, 34.0, 9.5, dt);
        let rot = Quat::from_euler(EulerRot::YXZ, yaw + self.swing, pitch, 0.0);
        // con un muro accanto finirebbe dentro, e si vedrebbe nero
        let mut off = rot * side.extend(0.0);
        let reach = |from: Vec3, d: Vec3, far: f32, leaves: bool| reach(sim, from, d, far, leaves, !rubble);
        let long = off.length();
        if long > 0.01 {
            off *= reach(eye, off / long, long, false) / long;
        }
        let from = eye + off;
        let back = rot * Vec3::Z;
        let mut dist = 3.5 + 0.7 * self.rush + late - 1.9 * self.tight + 0.7 * self.curl();
        // non basta che passi un filo: una fronda di lato copre metà schermo
        for o in [Vec3::ZERO, rot * Vec3::X, rot * Vec3::NEG_X, rot * Vec3::Y, rot * Vec3::NEG_Y] {
            let from = from + o * 0.6;
            // un tronco di lato non è addosso: basta stringere un poco
            let least = if o == Vec3::ZERO { 0.2 } else { 2.2 };
            // le chiome fanno avvicinare, ma mai fino addosso: quelle che restano in mezzo non si disegnano
            dist = dist.min(reach(from, back, dist, true).max(LEAFY)).min(reach(from, back, dist, false).max(least));
        }
        if let Some(t) = sim.soil.raycast(from, back, dist + GAP) {
            dist = dist.min((t - GAP).max(0.2));
        }
        // passando in un varco a tutta velocità i bordi la farebbero sobbalzare: si avvicina subito, si allontana piano
        if self.room < 0.1 {
            self.room = dist;
        }
        self.room += (dist.max(if rubble { 0.9 } else { NEAR }) - self.room) * ease(if dist < self.room { 30.0 } else { 5.0 });
        from + back * self.room
    }
    /// Quanto si inclina l'orizzonte, e il tremito dell'aria. `much` è l'opzione degli scossoni.
    pub fn unrest(&self, much: f32) -> (f32, Quat) {
        let k = self.shift * much.min(1.0);
        let gust = k * (0.0022 * self.rush * self.rush + 0.0050 * self.crouch);
        let t = self.t * 11.0;
        let shiver = Quat::from_euler(EulerRot::YXZ, (t.sin() + (t * 1.83).sin()) * gust, ((t * 1.31).cos() + (t * 2.3).sin()) * gust, 0.0);
        (self.tilt.x * k, shiver)
    }
    /// Quanto si allarga lo sguardo: a tutta velocità molto, a ogni strappo un colpo in più, raccogliendosi si stringe.
    pub fn wide(&self) -> f32 {
        0.25 * self.rush * self.shift + self.punch.x - 0.07 * self.crouch
    }
}

/// Quanto resta in aria la scia di un'ala, in secondi: dritto, e tirando forte.
const TRAIL: (f32, f32) = (0.22, 0.55);
/// Un punto da cui è passata un'ala: la punta, il verso della piuma, quando, quanto forte.
type Past = (Vec3, Vec3, f32, f32);

/// Il nastro d'aria dietro una punta. I punti sono pochi, in mezzo si va di curva: a dritto si vedrebbero gli angoli.
fn ribbon(cloud: &mut Cloud, past: &[Past], now: f32, seed: f32) {
    const CUTS: usize = 3;
    let on = |k: usize, u: f32| {
        let q = |i: isize| &past[(k as isize + i).clamp(0, past.len() as isize - 1) as usize];
        let (a, b, c, d) = (q(-1), q(0), q(1), q(2));
        let at = CubicCardinalSpline::new_catmull_rom([a.0, b.0, c.0, d.0]).to_curve().map_or(b.0.lerp(c.0, u), |s| s.position(1.0 + u));
        let hard = b.3 + (c.3 - b.3) * u;
        let age = (now - (b.2 + (c.2 - b.2) * u)) / (TRAIL.0 + (TRAIL.1 - TRAIL.0) * hard);
        (at, b.1.lerp(c.1, u) * (0.22 + 0.50 * hard), age.clamp(0.0, 1.0), hard)
    };
    for k in 0..past.len().saturating_sub(1) {
        for c in 0..CUTS {
            let (p, q) = (on(k, (c + 1) as f32 / CUTS as f32), on(k, c as f32 / CUTS as f32));
            if p.2 >= 1.0 || q.2 >= 1.0 {
                continue;
            }
            let y = (p.1 + q.1) * 0.25;
            cloud.cards.push(Card {
                kind: Kind::Wake,
                at: (p.0 + q.0) * 0.5 - y,
                x: (q.0 - p.0) * 0.5,
                y,
                color: vec4(1.25, 1.22, 1.12, 0.45 + 0.45 * p.3),
                age: p.2,
                heat: q.2,
                seed,
            });
        }
    }
}

/// L'aria strappata: due nastri dalle punte delle ali, e strie che scorrono ai lati di chi guarda.
pub fn wake(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    wings: Query<(Entity, &Limb)>,
    real: TransformHelper,
    mut cloud: ResMut<Cloud>,
    mut past: Local<[Vec<Past>; 2]>,
    mut n: Local<u32>,
) {
    let p = &view.sim.players[0];
    let s = &look.soar;
    let now = time.elapsed_secs();
    let fly = p.fly.as_ref().filter(|_| p.limp.is_none());
    let k = s.rush * s.k;
    let mut tips = [Vec3::ZERO; 2];
    for (e, l) in &wings {
        let (i, side) = match l {
            Limb::TipR => (0, 1.0),
            Limb::TipL => (1, -1.0),
            _ => continue,
        };
        let Ok(t) = real.compute_global_transform(e) else { continue };
        tips[i] = t.transform_point(vec3(1.12 * side, 0.02, 0.0));
        let past = &mut past[i];
        past.retain(|q| now - q.2 < TRAIL.1);
        if past.last().is_some_and(|q| q.0.distance(tips[i]) > 6.0) {
            past.clear();
        }
        if fly.is_some() && k > 0.2 {
            // più forza fanno le ali più resta: in curva e avvitandosi disegnano la strada
            let hard = (s.bank.abs() * 0.8).max(s.curl()).min(1.0);
            past.push((tips[i], t.affine().transform_vector3(Vec3::X * side).normalize_or(Vec3::Y), now, hard));
        }
        ribbon(&mut cloud, past, now, 0.21 + 0.4 * i as f32);
    }
    let Some(f) = fly else { return };
    *n = n.wrapping_add(1);
    // piegato in curva a pelo d'erba, l'ala bassa gratta terra
    for q in tips {
        let ground = view.sim.soil.on(q);
        if k > 0.3 && q.y - ground.y < 0.30 && n.is_multiple_of(2) {
            cloud.smoke(ground + Vec3::Y * 0.1, Vec3::Y * 2.2 + f.dir() * 5.0, 0.45, 0.8, vec4(0.21, 0.175, 0.135, 0.55));
            cloud.sparks(ground + Vec3::Y * 0.05, (Vec3::Y * 0.7 - f.dir()).normalize(), 2, 6.0, 3.0, vec4(3.2, 1.7, 0.6, 1.0));
        }
    }
    // l'aria si rompe: anelli che restano indietro mentre lui ci passa in mezzo
    if s.breaking() {
        let at = p.pos + Vec3::Y * HUB + f.dir() * 1.6;
        cloud.ring(at, f.dir(), 2.6, 0.30, vec4(1.3, 1.25, 1.15, 0.45));
    }
    let r = |k: i32| hash3(IVec3::new(*n as i32, k, 3), 77);
    let (dir, eye) = (f.dir(), look.cam.translation);
    if k > 0.35 {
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
