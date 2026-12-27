//! Quando una botta è troppo forte l'angelo perde i piedi: per un po' non lo comanda nessuno, cade come cade una corazza
//! vera, pezzo per pezzo, poi si rialza. Da morto resta dov'è finito.
//!
//! Dieci corpi di `rapier` legati ai giunti. Ogni corpo ha l'origine nel suo giunto alto, come i pezzi disegnati da
//! `angel.rs`: chi guarda copia le posizioni e basta. Le giunture sono frenate: è ferro, non uno straccio.
use super::{Ev, G_DEBRIS, G_LIMP, G_STATIC, Out, Player, Pose, RigidBodyBuilder, RigidBodyHandle, Snd, World, groups};
use super::{ColliderBuilder, DT, ImpulseJointHandle, SharedShape};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::{CoefficientCombineRule, GenericJoint, GenericJointBuilder, JointAxesMask, JointAxis, RevoluteJointBuilder};

pub const HIPS: usize = 0;
pub const CHEST: usize = 1;
/// Da qui in poi a coppie, prima la destra.
pub const THIGH: usize = 2;
pub const SHIN: usize = 4;
pub const ARM: usize = 6;
pub const FORE: usize = 8;
const N: usize = 10;

/// Le misure dello scheletro: un test in `motion.rs` controlla che siano quelle della corazza disegnata.
pub const BONES: Bones = Bones {
    hips: 0.985,
    hip: 0.185,
    waist: 0.160,
    shoulder: vec3(0.500, 0.430, 0.0),
    leg: (0.450, 0.425),
    arm: (0.370, 0.340),
};
pub struct Bones {
    /// Altezza del bacino da terra, in piedi.
    pub hips: f32,
    /// Quanto un'anca sta di lato, e quanto la vita sta sopra il bacino.
    pub hip: f32,
    pub waist: f32,
    /// La spalla, nello spazio del petto.
    pub shoulder: Vec3,
    pub leg: (f32, f32),
    pub arm: (f32, f32),
}

/// Oltre questa spinta, in m/s, i piedi non tengono più.
pub const TOPPLE: f32 = 6.2;
/// Quanto dura il rialzarsi, e per quanto dopo un'altra botta non lo butta giù di nuovo.
pub const RISE: f32 = 1.35;
const GRACE: f32 = 1.6;
/// A terra ci resta almeno questo; oltre `LONG` si rialza anche se sta ancora rotolando.
const SHORT: f32 = 0.80;
const LONG: f32 = 1.5;

pub struct Limp {
    parts: Vec<(RigidBodyHandle, ImpulseJointHandle)>,
    /// Dove sta ogni pezzo adesso e un passo fa. Mentre si rialza, dov'era quando ha cominciato.
    pub now: [Pose; N],
    pub prev: [Pose; N],
    /// Secondi da quando è caduto.
    pub t: f32,
    /// Secondi da quando ha cominciato a rialzarsi.
    pub rise: Option<f32>,
    still: f32,
    /// Ha già battuto a terra.
    slammed: bool,
}

/// In piedi, le ginocchia appena piegate, le braccia davanti.
fn stance(p: &Player) -> [Pose; N] {
    let root = Pose::from_parts(p.pos, Quat::from_rotation_y(p.yaw));
    let bend = |x: f32| Quat::from_rotation_x(x);
    let mut out = [root; N];
    let at = |v: Vec3, q: Quat| root * Pose::from_parts(v, q);
    out[HIPS] = at(Vec3::Y * (BONES.hips - 0.03), Quat::IDENTITY);
    out[CHEST] = at(Vec3::Y * (BONES.hips - 0.03 + BONES.waist), bend(-0.08));
    for n in 0..2 {
        let side = 1.0 - 2.0 * n as f32;
        let hip = out[HIPS] * vec3(BONES.hip * side, 0.0, 0.0);
        let q = root.rotation * bend(0.30);
        out[THIGH + n] = Pose::from_parts(hip, q);
        out[SHIN + n] = Pose::from_parts(hip + q * Vec3::NEG_Y * BONES.leg.0, root.rotation * bend(-0.28));
        let arm = out[CHEST] * (BONES.shoulder * vec3(side, 1.0, 1.0));
        let q = root.rotation * Quat::from_rotation_z(0.42 * side) * bend(0.25);
        out[ARM + n] = Pose::from_parts(arm, q);
        out[FORE + n] =
            Pose::from_parts(arm + q * Vec3::NEG_Y * BONES.arm.0, root.rotation * Quat::from_rotation_z(0.15 * side) * bend(1.35));
    }
    out
}

/// La sagoma di un pezzo, e quanto pesa.
fn shape(k: usize) -> (ColliderBuilder, f32) {
    let rod = |a: f32, b: f32, r: f32| SharedShape::capsule(Vec3::Y * a, Vec3::Y * b, r);
    let block = |x: f32, y: f32, z: f32| SharedShape::round_cuboid(x - 0.05, y - 0.05, z - 0.05, 0.05);
    let at = |x: f32, y: f32, z: f32| Pose::from_translation(vec3(x, y, z));
    match k {
        HIPS => (ColliderBuilder::compound(vec![(at(0.0, 0.04, 0.0), block(0.25, 0.13, 0.19))]), 46.0),
        // il petto, e dietro le canne e le ali chiuse
        CHEST => {
            let parts = vec![(at(0.0, 0.36, 0.0), block(0.40, 0.33, 0.30)), (at(0.0, 0.36, 0.30), block(0.24, 0.24, 0.12))];
            (ColliderBuilder::compound(parts), 92.0)
        }
        THIGH | 3 => (ColliderBuilder::new(rod(-0.10, -BONES.leg.0 + 0.04, 0.125)), 24.0),
        SHIN | 5 => {
            let foot = at(0.0, -BONES.leg.1 - 0.045, -0.055);
            (ColliderBuilder::compound(vec![(at(0.0, 0.0, 0.0), rod(-0.04, -BONES.leg.1 + 0.05, 0.105)), (foot, block(0.095, 0.065, 0.17))]), 24.0)
        }
        ARM | 7 => (ColliderBuilder::new(rod(0.06, -BONES.arm.0 + 0.03, 0.15)), 14.0),
        _ => (ColliderBuilder::new(rod(-0.02, -BONES.arm.1 - 0.06, 0.105)), 16.0),
    }
}

/// I giunti: chi regge, dove, e fin dove piega attorno a ogni asse. x positivo porta in avanti un pezzo che pende.
fn joint(k: usize) -> (usize, GenericJoint) {
    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
    let hinge = |root: usize, at: Vec3, limits: [f32; 2], brake: f32| {
        let j = RevoluteJointBuilder::new(Vec3::X).local_anchor1(at).local_anchor2(Vec3::ZERO).limits(limits);
        (root, j.motor_velocity(0.0, brake).contacts_enabled(false).build().data)
    };
    let ball = |root: usize, at: Vec3, x: [f32; 2], y: f32, z: [f32; 2], brake: f32| {
        // z è scritto per la destra: a sinistra si specchia
        let z = if side > 0.0 { z } else { [-z[1], -z[0]] };
        let mut j = GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES)
            .local_anchor1(at)
            .local_anchor2(Vec3::ZERO)
            .contacts_enabled(false);
        for (a, l) in [(JointAxis::AngX, x), (JointAxis::AngY, [-y, y]), (JointAxis::AngZ, z)] {
            j = j.limits(a, l).motor_velocity(a, 0.0, brake);
        }
        (root, j.build())
    };
    match k {
        CHEST => ball(HIPS, Vec3::Y * BONES.waist, [-0.65, 0.30], 0.45, [-0.30, 0.30], 14.0),
        THIGH | 3 => ball(HIPS, vec3(BONES.hip * side, 0.0, 0.0), [-0.45, 1.75], 0.45, [-0.08, 0.60], 7.0),
        SHIN | 5 => hinge(k - 2, Vec3::NEG_Y * BONES.leg.0, [-2.1, -0.04], 6.0),
        ARM | 7 => ball(CHEST, BONES.shoulder * vec3(side, 1.0, 1.0), [-0.9, 1.25], 0.5, [0.12, 1.25], 11.0),
        _ => hinge(k - 2, Vec3::NEG_Y * BONES.arm.0, [0.12, 1.9], 9.0),
    }
}

impl World {
    /// Butta giù chi gioca. `push` = la spinta che l'ha fatto cadere: la sua velocità la contiene già.
    pub fn floor_him(&mut self, who: usize, push: Vec3) {
        let p = &mut self.players[who];
        if p.limp.is_some() || p.drop || p.leap.is_some() {
            return;
        }
        p.fly = None;
        let bones = stance(p);
        let lead = push.clamp_length_max(9.0);
        let vel = p.vel.clamp_length_max(13.0);
        let mut parts: Vec<(RigidBodyHandle, ImpulseJointHandle)> = vec![];
        for (k, pose) in bones.iter().enumerate() {
            // la botta prende il petto: le gambe restano indietro, ed è così che si rovescia
            let share = match k {
                CHEST | 6.. => 0.22,
                HIPS => 0.0,
                2 | 3 => -0.14,
                _ => -0.34,
            };
            let rb = RigidBodyBuilder::dynamic()
                .pose(*pose)
                .linvel(vel + lead.with_y(0.0) * share)
                .linear_damping(0.05)
                .angular_damping(2.4)
                .ccd_enabled(true);
            let (c, mass) = shape(k);
            // il ferro striscia: con più attrito le spalle si impuntano e fa la capriola
            let c = c.mass(mass).friction(0.46).friction_combine_rule(CoefficientCombineRule::Min).restitution(0.04).collision_groups(groups(G_LIMP, G_STATIC | G_DEBRIS | G_LIMP));
            let (rb, _) = self.phys.insert(rb, c);
            let tie = match k {
                0 => ImpulseJointHandle::invalid(),
                _ => {
                    let (root, j) = joint(k);
                    self.phys.insert_impulse_joint(parts[root].0, rb, j)
                }
            };
            parts.push((rb, tie));
        }
        let p = &mut self.players[who];
        p.halo.open = None;
        p.grounded = false;
        p.limp = Some(Limp { parts, now: bones, prev: bones, t: 0.0, rise: None, still: 0.0, slammed: false });
    }

    /// Toglie i corpi dalla fisica: si rialza, o arriva il ricambio.
    pub(super) fn unlimb(&mut self, who: usize) {
        if let Some(l) = &mut self.players[who].limp {
            for (rb, _) in l.parts.drain(..) {
                self.phys.remove_body(rb);
            }
        }
    }

    /// Un passo di chi è a terra. Restituisce falso se in piedi, e comanda chi gioca.
    pub(super) fn sprawl(&mut self, who: usize, yaw: f32, pitch: f32, out: &mut Out) -> bool {
        let dead = self.players[who].hp <= 0.0;
        if self.players[who].limp.is_none() {
            return false;
        }
        let (soil, phys) = (&self.soil, &mut self.phys);
        let p = &mut self.players[who];
        let l = p.limp.as_mut().unwrap();
        p.prev = p.pos;
        (p.yaw, p.pitch, p.aim) = (yaw, pitch, false);
        p.since_hurt += DT;
        p.since_shot += DT;
        l.t += DT;
        if let Some(t) = &mut l.rise {
            *t += DT;
            l.prev = l.now;
            p.vel = Vec3::ZERO;
            if *t >= RISE {
                p.limp = None;
                p.steady = GRACE;
                p.air = 0.0;
            }
            return true;
        }
        let mut low = f32::MAX;
        for (k, (rb, _)) in l.parts.iter().enumerate() {
            let b = &mut phys.bodies[*rb];
            // uno scoppio può cacciarlo sotto il terreno: lo riporto su
            let c = b.center_of_mass();
            let y = soil.at(c);
            if c.y < y - 0.05 {
                let at = b.translation() + Vec3::Y * (y + 0.08 - c.y);
                b.set_translation(at, true);
                b.set_linvel(b.linvel() * vec3(0.5, 0.0, 0.5), true);
            }
            (l.prev[k], l.now[k]) = (l.now[k], *b.position());
            let r = if k == CHEST { 0.28 } else { 0.12 };
            low = low.min(b.center_of_mass().y - r);
            if (SHIN..ARM).contains(&k) {
                low = low.min((l.now[k] * (Vec3::NEG_Y * (BONES.leg.1 + 0.11))).y);
            }
        }
        let (hips, chest) = (&phys.bodies[l.parts[HIPS].0], &phys.bodies[l.parts[CHEST].0]);
        let c = chest.center_of_mass();
        let deep = c.y - low.max(soil.at(c));
        if !l.slammed && deep < 0.42 {
            // tutto quel ferro arriva a terra
            l.slammed = true;
            let hard = (0.5 + l.t.min(1.0) * 0.6).min(1.0);
            let at = c.with_y(low.max(soil.at(c)));
            out.ev.extend([Ev::Thud(at, 9.0 * hard), Ev::Dust(at, 7.0 * hard), Ev::Sound(Snd::Boom, at, 0.55 * hard)]);
        }
        let at = l.now[HIPS].translation;
        p.vel = hips.linvel();
        let y = low.max(soil.at(at));
        p.pos = vec3(at.x, p.pos.y + (y - p.pos.y) * if y > p.pos.y { 1.0 } else { 0.35 }, at.z);
        p.grounded = l.slammed && p.vel.length() < 1.5;
        p.air = 0.0;
        let calm = hips.linvel().length() < 0.9 && chest.linvel().length() < 1.0;
        l.still = if calm { l.still + DT } else { 0.0 };
        if !dead && l.t > SHORT && (l.still > 0.12 || l.t > LONG) {
            l.rise = Some(0.0);
            l.prev = l.now;
            self.unlimb(who);
            let y = self.soil.at(at);
            let p = &mut self.players[who];
            p.pos.y = if p.pos.y - y < 0.25 { y } else { p.pos.y };
            p.vel = Vec3::ZERO;
            p.grounded = true;
        }
        true
    }
}
