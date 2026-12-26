//! L'angelo che cade e si rialza. Finché è a terra comanda la fisica (`sim/limp.rs`): qui le sue ossa diventano la posa
//! della corazza. Poi si rialza per tappe, come fa chi porta cento chili addosso: si puntella, porta un ginocchio a
//! terra, ci mette sopra la mano, spinge.
use super::angel::{Limb, seat};
use super::motion::{blend, reach, span};
use super::suit::{ANKLE, ARM, LEG, PALM, PELVIS};
use super::tools;
use crate::sim::Arm;
use crate::sim::limp::{self, Limp, RISE};
use bevy::math::{EulerRot, Quat, Vec3, vec3};
use bevy::prelude::Transform;
use std::f32::consts::PI;

/// Tutto ciò che decide una posa, nello spazio dell'angelo. Il resto (cosce, tibie, braccia) si ricava.
#[derive(Clone, Copy)]
pub struct Frame {
    pub hips: Transform,
    pub chest: Quat,
    /// Destra e sinistra: caviglia e piede, e da che parte guarda il ginocchio.
    pub feet: [Transform; 2],
    pub knees: [Vec3; 2],
    pub toes: [f32; 2],
    /// Destra e sinistra: polso e mano, e da che parte guarda il gomito.
    pub hands: [Transform; 2],
    pub elbows: [Vec3; 2],
    pub gun: Transform,
}

/// Le ossa ricavate da una posa: bacino, vita, petto, gambe, braccia (queste nello spazio del petto).
pub struct Bones {
    pub hips: Transform,
    pub waist: Transform,
    pub chest: Transform,
    pub legs: [(Transform, Transform, Transform); 2],
    pub arms: [(Transform, Transform, Transform); 2],
}

/// Da che parte sporge una giuntura rispetto alla retta tra i due capi.
fn bulge(from: Vec3, mid: Vec3, to: Vec3, or: Vec3) -> Vec3 {
    let d = (to - from).normalize_or(Vec3::NEG_Y);
    let o = mid - from;
    let o = o - d * o.dot(d);
    if o.length() > 0.02 { o.normalize() } else { or }
}

fn chest_of(hips: &Transform, chest: Quat) -> (Transform, Transform) {
    let mid = hips.rotation.slerp(chest, 0.5);
    let joint = hips.translation + hips.rotation * Vec3::Y * (PELVIS - 0.075);
    let at = joint + mid * Vec3::Y * 0.075;
    (Transform::from_translation(at).with_rotation(mid), Transform::from_translation(at).with_rotation(chest))
}

impl Frame {
    pub fn solve(&self) -> Bones {
        let (waist, chest) = chest_of(&self.hips, self.chest);
        let legs = [0, 1].map(|n| {
            let hip = self.hips * (seat([Limb::LegR, Limb::LegL][n]) - seat(Limb::Hips));
            let (thigh, shin) = reach(hip, self.feet[n].translation, self.knees[n], LEG, -1.0);
            let ankle = shin.transform_point(Vec3::NEG_Y * LEG.1);
            (thigh, shin, Transform::from_translation(ankle).with_rotation(self.feet[n].rotation))
        });
        let inv = chest.rotation.inverse();
        let arms = [0, 1].map(|n| {
            let wrist = inv * (self.hands[n].translation - chest.translation);
            let (upper, fore) = reach(seat([Limb::ArmR, Limb::ArmL][n]), wrist, inv * self.elbows[n], ARM, 1.0);
            let end = fore.transform_point(Vec3::NEG_Y * ARM.1);
            (upper, fore, Transform::from_translation(end).with_rotation(inv * self.hands[n].rotation))
        });
        Bones { hips: self.hips, waist, chest, legs, arms }
    }

    /// Il contrario: da ossa già in posa.
    pub fn of(b: &Bones, toes: [f32; 2], gun: Transform) -> Frame {
        Frame {
            hips: b.hips,
            chest: b.chest.rotation,
            feet: b.legs.map(|l| l.2),
            knees: b.legs.map(|l| bulge(l.0.translation, l.1.translation, l.2.translation, l.0.rotation * Vec3::NEG_Z)),
            toes,
            hands: b.arms.map(|a| b.chest * a.2),
            elbows: b.arms.map(|a| {
                let q = b.chest.rotation;
                q * bulge(a.0.translation, a.1.translation, a.2.translation, a.0.rotation * Vec3::Z)
            }),
            gun,
        }
    }

    pub fn mix(&self, b: &Frame, k: f32) -> Frame {
        let toward = |a: [Vec3; 2], b: [Vec3; 2]| [0, 1].map(|n| a[n].lerp(b[n], k).normalize_or(b[n]));
        Frame {
            hips: blend(self.hips, b.hips, k),
            chest: self.chest.slerp(b.chest, k),
            feet: [0, 1].map(|n| blend(self.feet[n], b.feet[n], k)),
            knees: toward(self.knees, b.knees),
            toes: [0, 1].map(|n| self.toes[n] + (b.toes[n] - self.toes[n]) * k),
            hands: [0, 1].map(|n| blend(self.hands[n], b.hands[n], k)),
            elbows: toward(self.elbows, b.elbows),
            gun: blend(self.gun, b.gun, k),
        }
    }

    /// La destra non lascia mai l'arma: dove va lei va la mano.
    fn grasp(&mut self, arm: Arm) {
        let g = self.gun * tools::grips(arm)[0];
        self.hands[0] = Transform::from_translation(g.translation - g.rotation * PALM).with_rotation(g.rotation);
    }
}

/// Le ossa della fisica, un pezzo tra il passo prima e quello dopo, viste dall'angelo in `root`.
fn lying(l: &Limp, alpha: f32, root: Transform, arm: Arm, soil: &dyn Fn(Vec3) -> f32) -> Frame {
    let inv = root.rotation.inverse();
    let bone = |k: usize| {
        let (a, b) = (l.prev[k], l.now[k]);
        let at = a.translation.lerp(b.translation, alpha);
        Transform::from_translation(inv * (at - root.translation)).with_rotation(inv * a.rotation.slerp(b.rotation, alpha))
    };
    let pair = |k: usize| [bone(k), bone(k + 1)];
    let (thigh, shin, upper, fore) = (pair(limp::THIGH), pair(limp::SHIN), pair(limp::ARM), pair(limp::FORE));
    let feet = shin.map(|s| Transform::from_translation(s.transform_point(Vec3::NEG_Y * LEG.1)).with_rotation(s.rotation));
    let hands = fore.map(|f| Transform::from_translation(f.transform_point(Vec3::NEG_Y * ARM.1)).with_rotation(f.rotation));
    let grip = tools::grips(arm)[0];
    let inv_grip = Transform::from_matrix(grip.to_matrix().inverse());
    let palm = Transform::from_translation(hands[0].transform_point(PALM)).with_rotation(hands[0].rotation);
    let mut gun = palm * inv_grip;
    // l'arma non entra nel terreno: se la canna ci finirebbe, gira attorno alla mano
    let world = root * gun;
    for tip in [tools::tip(arm), vec3(0.0, 0.0, 0.20)] {
        let end = world.transform_point(tip);
        let low = soil(end) + 0.09 - end.y;
        if low > 0.0 {
            let arm = end - (root * palm).translation;
            let up = (arm + Vec3::Y * low).normalize_or(Vec3::Y);
            let q = inv * Quat::from_rotation_arc(arm.normalize_or(Vec3::Y), up) * root.rotation;
            let from = palm.translation;
            gun = Transform::from_translation(from + q * (gun.translation - from)).with_rotation(q * gun.rotation);
            break;
        }
    }
    let mut f = Frame {
        hips: bone(limp::HIPS),
        chest: bone(limp::CHEST).rotation,
        knees: [0, 1].map(|n| {
            bulge(thigh[n].translation, shin[n].translation, feet[n].translation, thigh[n].rotation * Vec3::NEG_Z)
        }),
        elbows: [0, 1].map(|n| bulge(upper[n].translation, fore[n].translation, hands[n].translation, upper[n].rotation * Vec3::Z)),
        feet,
        toes: [0.0; 2],
        hands,
        gun,
    };
    f.grasp(arm);
    f
}

/// Le tappe per rialzarsi. `face_up` = era sulla schiena. Scritte guardando verso -z, coi piedi all'altezza zero.
fn stages(face_up: bool, arm: Arm) -> [Frame; 2] {
    let q = |x: f32| Quat::from_rotation_x(x);
    let at = |x: f32, y: f32, z: f32, r: Quat| Transform::from_xyz(x, y, z).with_rotation(r);
    let turn = |y: f32, x: f32, z: f32| Quat::from_euler(EulerRot::YXZ, y, x, z);
    let first = if face_up {
        // seduto, le mani dietro che spingono
        Frame {
            hips: at(0.0, 0.25, 0.10, q(0.30)),
            chest: q(0.12),
            feet: [at(0.22, ANKLE, -0.42, turn(-0.15, 0.0, 0.0)), at(-0.25, ANKLE, -0.52, turn(0.15, 0.0, 0.0))],
            knees: [vec3(0.25, 1.0, 0.1), vec3(-0.25, 1.0, 0.1)],
            toes: [0.0; 2],
            hands: [at(0.60, 0.20, 0.30, Quat::IDENTITY), at(-0.66, 0.20, 0.38, turn(0.6, 1.2, 0.0))],
            elbows: [vec3(0.6, 0.0, 0.8), vec3(-0.6, 0.0, 0.8)],
            gun: at(0.66, 0.24, 0.22, turn(-0.5, 0.05, 0.0)),
        }
    } else {
        // carponi, le braccia tese sotto il petto
        Frame {
            hips: at(0.0, 0.53, 0.12, q(-0.95)),
            chest: q(-0.72),
            feet: [at(0.20, 0.17, 0.42, q(-1.1)), at(-0.22, 0.17, 0.36, q(-1.1))],
            knees: [vec3(0.1, -0.6, -1.0), vec3(-0.1, -0.6, -1.0)],
            toes: [0.9; 2],
            hands: [at(0.48, 0.18, -0.52, Quat::IDENTITY), at(-0.46, 0.17, -0.56, turn(0.2, 1.35, 0.0))],
            elbows: [vec3(0.8, 0.0, 0.6), vec3(-0.8, 0.0, 0.6)],
            gun: at(0.50, 0.26, -0.58, turn(0.25, 0.0, 0.0)),
        }
    };
    // un ginocchio a terra, la mano sull'altro, la testa bassa: qui prende fiato
    let second = Frame {
        hips: at(0.0, 0.57, 0.08, q(-0.16)),
        chest: turn(0.10, -0.52, 0.03),
        feet: [at(0.21, 0.17, 0.50, q(-1.15)), at(-0.24, ANKLE, -0.34, turn(0.12, 0.0, 0.0))],
        knees: [vec3(0.1, -0.8, -0.8), vec3(-0.12, 0.6, -1.0)],
        toes: [1.0, 0.0],
        hands: [at(0.5, 0.4, -0.5, Quat::IDENTITY), at(-0.27, 0.66, -0.44, turn(-0.3, 0.75, 0.15))],
        elbows: [vec3(1.0, 0.0, 0.6), vec3(-1.0, 0.3, 0.3)],
        gun: at(0.50, 0.40, -0.44, turn(0.10, -0.22, 0.0)),
    };
    [first, second].map(|mut f| {
        f.grasp(arm);
        f
    })
}

/// La posa di chi è a terra o si rialza. `up` = quella in piedi, a cui deve arrivare.
pub fn pose(l: &Limp, alpha: f32, last: Option<Frame>, up: Frame, root: Transform, arm: Arm, soil: &dyn Fn(Vec3) -> f32) -> Frame {
    let down = lying(l, alpha, root, arm, soil);
    let Some(t) = l.rise else {
        // dalla posa che aveva a quella della fisica, in un attimo
        return match last {
            Some(f) if l.t < 0.18 => {
                let mut m = f.mix(&down, span(l.t, 0.0, 0.18));
                m.grasp(arm);
                m
            }
            _ => down,
        };
    };
    let u = ((t + alpha * crate::sim::DT) / RISE).min(1.0);
    // si rialza nel verso in cui è caduto, poi si gira verso dove guarda chi gioca
    let spine = down.chest * Vec3::Y;
    let face_up = (down.chest * Vec3::NEG_Z).y > 0.15;
    let ahead = if face_up { -spine } else { spine };
    let turn = Quat::from_rotation_y((-ahead.x).atan2(-ahead.z));
    let middle = down.hips.translation.with_y(0.0);
    let base = Transform::from_translation(middle).with_rotation(turn);
    let floor = |at: Vec3| {
        let w = root * at;
        (soil(w) - root.translation.y).clamp(-0.3, 0.3)
    };
    let [first, second] = stages(face_up, arm).map(|f| {
        let place = |t: Transform| {
            let t = base * t;
            t.with_translation(t.translation + Vec3::Y * floor(t.translation))
        };
        Frame {
            hips: place(f.hips),
            chest: turn * f.chest,
            feet: f.feet.map(place),
            knees: f.knees.map(|v| turn * v),
            hands: f.hands.map(place),
            elbows: f.elbows.map(|v| turn * v),
            gun: place(f.gun),
            ..f
        }
    });
    let (a, b, c) = (span(u, 0.0, 0.38), span(u, 0.35, 0.66), span(u, 0.68, 1.04) / span(1.0, 0.68, 1.04));
    let mut f = down.mix(&first, a).mix(&second, b).mix(&up, c);
    // i piedi che cambiano posto si alzano da terra, uno dopo l'altro
    let arc = |k: f32| (k * PI).sin();
    f.feet[1].translation.y += 0.10 * arc(span(u, 0.36, 0.58));
    f.feet[0].translation.y += 0.09 * arc(span(u, 0.72, 0.95));
    // spinge prima con la schiena, poi con le gambe: il petto resta giù mentre il bacino sale
    f.chest = Quat::from_axis_angle(turn * Vec3::X, -0.22 * arc(c)) * f.chest;
    f.grasp(arm);
    f
}
