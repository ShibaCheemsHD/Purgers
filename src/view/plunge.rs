//! La Caduta addosso all'angelo: si carica sulle gambe, si strappa da terra, sta appeso alle ali guardando la preda, si
//! raccoglie, viene giù di testa col pugno avanti, si gira all'ultimo e pianta il ginocchio. Solo pose: dove si trova e
//! quando si parte lo decide `sim/miracle.rs`.
use super::motion::{Spring, span};
use super::suit::{ANKLE, PALM};
use super::tools;
use super::tumble::Frame;
use crate::sim::miracle::{LOAD, Leap, PLUNGE, RISE, WIND};
use crate::sim::{Arm, DT, Player};
use bevy::math::{EulerRot, Mat3, Quat, Vec3, vec3};
use bevy::prelude::Transform;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Load,
    Rise,
    Hang,
    Wind,
    Dive,
    /// Di testa dal cielo.
    Haul,
    Land,
}
/// Quanto resta in ginocchio, e quando è di nuovo in piedi.
const KNEEL: f32 = 0.75;
const STAND: f32 = 1.60;
/// Un battito d'ali, stando fermo in cielo.
const BEAT: f32 = 1.05;

/// Cosa fanno le ali.
#[derive(Clone, Copy, Default)]
pub struct Wings {
    pub spread: f32,
    pub clap: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Plunge {
    pub step: Option<Step>,
    /// Secondi dall'inizio di questo momento.
    pub t: f32,
    /// La posa da cui si è partiti, e l'ultima mostrata.
    from: Option<Frame>,
    last: Option<Frame>,
    /// Di quanto il corpo si inclina e gira per puntare dove cade.
    aim: (f32, f32),
    grand: f32,
    sway: Spring<f32>,
    /// Batte le ali volando.
    beat: bool,
}

fn turn(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
}
fn at(p: Vec3, r: Quat) -> Transform {
    Transform::from_translation(p).with_rotation(r)
}
/// Una mano aperta o un pugno: dove sta il polso, dove puntano le dita, dove guarda il palmo.
fn hand(p: Vec3, tips: Vec3, palm: Vec3) -> Transform {
    let y = -tips.normalize();
    let x = (palm - y * palm.dot(y)).normalize();
    at(p, Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}

/// Il corpo intero girato attorno a un punto.
pub fn about(f: &Frame, q: Quat, c: Vec3) -> Frame {
    let go = |t: Transform| at(c + q * (t.translation - c), q * t.rotation);
    Frame {
        hips: go(f.hips),
        chest: q * f.chest,
        feet: f.feet.map(go),
        knees: f.knees.map(|v| q * v),
        toes: f.toes,
        hands: f.hands.map(go),
        elbows: f.elbows.map(|v| q * v),
        gun: go(f.gun),
    }
}
/// La destra non lascia mai l'arma.
fn grip(f: &mut Frame, arm: Arm) {
    let g = f.gun * tools::grips(arm)[0];
    f.hands[0] = at(g.translation - g.rotation * PALM, g.rotation);
}

/// Le pose, coi piedi a terra o come se: -z è avanti, la destra è a +x.
fn load() -> Frame {
    Frame {
        hips: at(vec3(0.0, 0.70, 0.12), turn(0.0, -0.30, 0.0)),
        chest: turn(0.10, -0.66, 0.0),
        feet: [at(vec3(0.27, ANKLE, 0.12), turn(-0.20, 0.0, 0.0)), at(vec3(-0.27, ANKLE, -0.10), turn(0.20, 0.0, 0.0))],
        knees: [vec3(0.35, 0.2, -1.0), vec3(-0.35, 0.2, -1.0)],
        toes: [0.0; 2],
        hands: [Transform::IDENTITY, hand(vec3(-0.74, 0.78, 0.16), vec3(-0.2, -0.7, 0.5), vec3(0.3, 0.0, 1.0))],
        elbows: [vec3(1.0, 0.3, 0.8), vec3(-0.6, 0.2, 1.0)],
        gun: at(vec3(0.84, 0.80, -0.16), turn(-0.25, -0.75, 0.0)),
    }
}
fn rise() -> Frame {
    Frame {
        hips: at(vec3(0.0, 1.00, 0.0), turn(0.0, 0.14, 0.0)),
        chest: turn(0.0, 0.26, 0.0),
        feet: [at(vec3(0.13, 0.15, 0.12), turn(0.0, -1.0, 0.0)), at(vec3(-0.14, 0.24, 0.24), turn(0.0, -1.1, 0.0))],
        knees: [vec3(0.1, 0.0, -1.0), vec3(-0.1, 0.0, -1.0)],
        toes: [0.3; 2],
        hands: [Transform::IDENTITY, hand(vec3(-0.74, 0.90, 0.20), vec3(-0.25, -1.0, 0.25), vec3(0.4, 0.0, 1.0))],
        elbows: [vec3(0.7, 0.0, 0.8), vec3(-0.7, 0.0, 0.8)],
        gun: at(vec3(0.70, 1.00, 0.06), turn(-0.20, -1.0, 0.0)),
    }
}
/// Appeso alle ali: un ginocchio su, l'altra gamba a piombo, la mano aperta sulla preda, l'arma larga di lato.
fn hang() -> Frame {
    Frame {
        hips: at(vec3(0.0, 1.02, 0.04), turn(0.10, -0.16, 0.0)),
        chest: turn(0.22, -0.36, 0.04),
        feet: [at(vec3(0.17, 0.20, 0.34), turn(-0.10, -1.0, 0.0)), at(vec3(-0.20, 0.56, 0.02), turn(0.12, -0.55, 0.0))],
        knees: [vec3(0.15, 0.1, -1.0), vec3(-0.25, 0.4, -1.0)],
        toes: [0.35, 0.2],
        hands: [Transform::IDENTITY, hand(vec3(-0.50, 1.14, -0.72), vec3(-0.12, 0.25, -1.0), vec3(0.0, -1.0, -0.35))],
        elbows: [vec3(0.8, -0.4, 0.8), vec3(-0.9, -0.6, 0.2)],
        gun: at(vec3(0.84, 1.16, -0.10), turn(-0.75, -0.55, 0.0)),
    }
}
/// Si raccoglie: ginocchia al petto, schiena inarcata, il pugno dietro la testa.
fn wind() -> Frame {
    Frame {
        hips: at(vec3(0.0, 1.10, 0.02), turn(-0.10, 0.18, 0.0)),
        chest: turn(-0.38, 0.30, 0.0),
        feet: [at(vec3(0.20, 0.66, 0.16), turn(0.0, -0.9, 0.0)), at(vec3(-0.20, 0.76, 0.02), turn(0.0, -0.8, 0.0))],
        knees: [vec3(0.25, 0.5, -1.0), vec3(-0.25, 0.6, -1.0)],
        toes: [0.3; 2],
        hands: [Transform::IDENTITY, hand(vec3(-0.66, 2.02, 0.16), vec3(0.1, 1.0, 0.25), vec3(0.5, 0.0, -1.0))],
        elbows: [vec3(0.9, 0.0, 0.7), vec3(-1.0, 0.2, 0.5)],
        gun: at(vec3(0.80, 1.38, 0.18), turn(-0.55, 0.45, 0.0)),
    }
}
/// Teso come un chiodo: scritto in piedi col pugno in alto, poi lo gira `about` finché il pugno punta a terra.
fn dive() -> Frame {
    Frame {
        hips: at(vec3(0.0, 1.00, 0.0), turn(0.0, 0.06, 0.0)),
        chest: turn(-0.30, 0.16, 0.0),
        feet: [at(vec3(0.11, 0.16, 0.08), turn(0.0, -1.15, 0.0)), at(vec3(-0.12, 0.26, 0.22), turn(0.0, -1.2, 0.0))],
        knees: [vec3(0.1, 0.0, -1.0), vec3(-0.1, 0.0, -1.0)],
        toes: [0.3; 2],
        hands: [Transform::IDENTITY, hand(vec3(-0.40, 2.30, -0.16), vec3(0.05, 1.0, -0.05), vec3(1.0, 0.0, -0.3))],
        elbows: [vec3(0.9, 0.0, 0.7), vec3(-1.0, 0.0, 0.3)],
        gun: at(vec3(0.72, 1.02, 0.04), turn(-0.15, -1.20, 0.0)),
    }
}
/// Un ginocchio e un pugno a terra, la testa bassa, l'arma aperta dietro.
fn land() -> Frame {
    Frame {
        hips: at(vec3(0.03, 0.47, 0.16), turn(0.12, -0.42, 0.0)),
        chest: turn(0.34, -0.98, 0.10),
        feet: [at(vec3(0.26, 0.17, 0.60), turn(-0.10, -1.15, 0.0)), at(vec3(-0.30, ANKLE, -0.26), turn(0.22, 0.0, 0.0))],
        knees: [vec3(0.25, -0.8, -0.8), vec3(-0.35, 0.8, -1.0)],
        toes: [1.0, 0.0],
        hands: [Transform::IDENTITY, hand(vec3(-0.34, 0.20, -0.74), vec3(0.05, -1.0, -0.10), vec3(0.6, 0.0, 1.0))],
        elbows: [vec3(0.7, 0.8, 0.5), vec3(-1.0, 0.3, 0.2)],
        gun: at(vec3(0.84, 0.82, -0.02), turn(-1.15, 0.10, 0.0)),
    }
}

impl Plunge {
    /// La posa di questo fotogramma, o niente se non sta cadendo. `stood` = quella di sempre, a cui tornare; `yaw` = dove
    /// guarda il corpo; `floor` = quanto è alto il terreno in un punto, nello spazio dell'angelo.
    pub fn run(&mut self, p: &Player, alpha: f32, dt: f32, yaw: f32, stood: &Frame, arm: Arm, floor: &dyn Fn(Vec3) -> f32) -> Option<Frame> {
        let late = (1.0 - alpha) * DT;
        let (step, t) = match p.leap {
            Some(Leap::Perch { t, .. }) => match (t - late).max(0.0) {
                t if t < LOAD => (Some(Step::Load), t),
                t if t < RISE => (Some(Step::Rise), t - LOAD),
                t => (Some(Step::Hang), t - RISE),
            },
            Some(Leap::Plunge { from, to, t }) => {
                let d = Quat::from_rotation_y(-yaw) * (to - from);
                let flat = d.with_y(0.0).length();
                // giù a piombo si tiene un filo di pendenza: a testa in giù del tutto non si capirebbe da che parte guarda
                let down = (-d.y).atan2(flat).min(1.25);
                self.aim = (-(FRAC_PI_2 + down), if flat > 0.8 { (-d.x).atan2(-d.z).clamp(-1.2, 1.2) } else { 0.0 });
                match (t - late).max(0.0) {
                    t if t < WIND => (Some(Step::Wind), t),
                    t => (Some(Step::Dive), t - WIND),
                }
            }
            // ad ali aperte sta appeso come quando sceglie dove cadere
            Some(Leap::Fall { open: Some((_, t)), .. }) => (Some(Step::Hang), t),
            Some(Leap::Fall { t, .. } | Leap::Soar { t, .. }) => {
                // tutto il corpo tirato lungo la corsa: in salita è dritto, in piano disteso, in picchiata a testa in giù
                let d = super::launch::course(p, alpha).map_or(Vec3::Y, |c| c.1);
                let d = Quat::from_rotation_y(-yaw) * d;
                let flat = d.with_y(0.0).length();
                self.aim = (-(FRAC_PI_2 + (-d.y).atan2(flat).min(1.35)), if flat > 0.15 { (-d.x).atan2(-d.z) } else { 0.0 });
                (Some(Step::Haul), t)
            }
            _ => match self.step {
                Some(Step::Wind | Step::Dive | Step::Haul | Step::Hang) if p.hp > 0.0 && p.limp.is_none() => (Some(Step::Land), 0.0),
                Some(Step::Land) if self.t < STAND && p.hp > 0.0 && p.limp.is_none() && p.fly.is_none() => {
                    // chi ha fretta si rialza prima: camminare, sparare o chiamare un altro miracolo non aspettano
                    let hurry = p.vel.with_y(0.0).length() > 0.6 || p.since_shot < 0.3 || p.kit.swing.is_some() || p.halo.open.is_some();
                    let fast = if hurry && self.t > 0.12 { 3.0 } else { 1.0 };
                    let skip = if hurry { self.t.max(if self.t > 0.12 { KNEEL } else { 0.0 }) } else { self.t };
                    (Some(Step::Land), skip + dt * fast)
                }
                _ => (None, 0.0),
            },
        };
        self.beat = matches!(p.leap, Some(Leap::Soar { beat: true, .. }));
        if step != self.step {
            self.from = self.last.or(Some(*stood)).filter(|_| step.is_some());
            if step == Some(Step::Rise) {
                self.sway.v += 0.5;
            }
        }
        (self.step, self.t) = (step, t);
        let Some(step) = step else {
            self.last = None;
            self.grand *= (-8.0 * dt).exp();
            return None;
        };
        let sway = self.sway.to(0.0, 30.0, 4.0, dt);
        let mut f = match step {
            Step::Load => load(),
            Step::Rise => rise(),
            Step::Hang => {
                // il colpo d'ala lo solleva, poi il ferro ricade: le gambe e l'arma arrivano dopo
                let wave = |late: f32| ((t - late) / BEAT * TAU).sin();
                let mut f = hang();
                let up = Vec3::Y * 0.10 * wave(0.10);
                f.hips.translation += up;
                f.chest = turn(0.0, 0.07 * wave(0.0), 0.03 * (t * 1.7).sin()) * f.chest;
                f.gun.translation += up * 0.8 + vec3(0.0, 0.03 * wave(0.30), 0.0);
                f.hands[1].translation += up * 0.8;
                for (n, foot) in f.feet.iter_mut().enumerate() {
                    foot.translation += up * 0.5 + vec3(0.0, 0.03 * wave(0.25 + 0.1 * n as f32), 0.06 * wave(0.35 + 0.15 * n as f32));
                }
                f
            }
            Step::Wind => wind(),
            Step::Dive => {
                // punta la preda, e in fondo si gira: il pugno resta avanti, le gambe lo scavalcano
                let u = t / (PLUNGE - WIND);
                let (tilt, side) = self.aim;
                let nose = span(u, 0.0, 0.32);
                let q = Quat::from_rotation_y(side) * Quat::from_rotation_x(tilt * nose) * Quat::from_rotation_y(0.5 * span(u, 0.1, 0.7));
                let k = span(u, 0.84, 1.05);
                let mut f = about(&dive(), q, vec3(0.0, 1.15, 0.0)).mix(&land(), k);
                // mentre si gira il petto scappa indietro: l'arma lo segue, se no il manico finisce fuori portata
                let shoulder = f.hips.translation + f.chest * vec3(0.45, 0.50, 0.0);
                f.gun.translation += (shoulder - f.gun.translation).normalize_or_zero() * 0.09 * (((u - 0.84) / 0.16).clamp(0.0, 1.0) * PI).sin();
                f
            }
            Step::Haul => {
                let (tilt, side) = self.aim;
                let mut f = dive();
                // le gambe sbandierano nel vento
                for (n, foot) in f.feet.iter_mut().enumerate() {
                    let w = (t * 11.0 + n as f32 * 2.2).sin();
                    foot.translation += vec3(0.03 * w, 0.03 * (t * 8.0 + n as f32).cos(), 0.07 * w);
                }
                about(&f, Quat::from_rotation_y(side) * Quat::from_rotation_x(tilt) * Quat::from_rotation_y(0.12 * (t * 2.3).sin()), vec3(0.0, 1.15, 0.0))
            }
            Step::Land => {
                let mut f = land();
                // l'urto lo schiaccia ancora un poco, poi il ferro rimbalza
                let press = (-t * 9.0).exp() * (t * 21.0).cos();
                f.hips.translation.y -= 0.045 * press;
                f.chest = turn(0.0, -0.10 * press, 0.0) * f.chest;
                let set = |t: &mut Transform| t.translation.y += floor(t.translation).clamp(-0.30, 0.30);
                f.feet.iter_mut().for_each(set);
                set(&mut f.hands[1]);
                // si rialza spingendo prima con le gambe: il petto e la testa arrivano per ultimi
                let k = span(t, KNEEL, STAND);
                let arc = (k * PI).sin();
                let mut up = f.mix(stood, k);
                up.chest = Quat::from_rotation_x(-0.26 * arc) * up.chest;
                up.feet[0].translation.y += 0.10 * (span(t, KNEEL + 0.25, STAND - 0.1) * PI).sin();
                up
            }
        };
        grip(&mut f, arm);
        let ease = match step {
            Step::Load => 0.12,
            Step::Rise => 0.10,
            Step::Hang => 0.38,
            Step::Wind => 0.15,
            Step::Haul => 0.22,
            Step::Dive | Step::Land => 0.05,
        };
        if let Some(from) = self.from {
            f = from.mix(&f, span(t, 0.0, ease));
        }
        f.hips.rotation = Quat::from_rotation_z(sway * 0.1) * f.hips.rotation;
        grip(&mut f, arm);
        self.last = Some(f);
        let big = match step {
            Step::Land => 1.0 - span(t, 0.60, 1.35),
            Step::Dive | Step::Haul => 0.6,
            _ => 1.0,
        };
        self.grand += (big - self.grand) * (1.0 - (-14.0 * dt).exp());
        Some(f)
    }

    /// Le ali in questo momento; `None` quando fanno quello che fanno sempre.
    pub fn wings(&self) -> Option<Wings> {
        let t = self.t;
        let (spread, clap) = match self.step? {
            Step::Load => (0.95, -0.85),
            // due colpi: uno enorme per staccarsi, uno per arrivare in cima
            Step::Rise => (1.0, -0.85 + 1.85 * span(t, 0.0, 0.11) - 1.55 * span(t, 0.18, 0.33) + 1.25 * span(t, 0.33, 0.45)),
            Step::Hang => {
                // giù di forza, su con calma
                let u = (t / BEAT).fract();
                (1.0, -0.42 + 1.02 * (span(u, 0.0, 0.34) - span(u, 0.40, 1.0)))
            }
            Step::Wind => (1.0, -1.0),
            Step::Dive => (0.12, 0.15),
            // ali raccolte che tremano nel vento
            Step::Haul if self.beat => {
                // colpi pieni: giù di schianto, su più piano, e la punta si richiude risalendo
                let u = (t / super::launch::BEAT + 0.15).fract();
                let down = span(u, 0.0, 0.38) - span(u, 0.42, 1.0);
                (1.0 - 0.22 * span(u, 0.45, 0.65) * (1.0 - span(u, 0.75, 1.0)), -0.90 + 1.75 * down)
            }
            Step::Haul => (0.30 + 0.05 * (t * 23.0).sin(), 0.10),
            // si spalancano per frenare, restano su, poi si richiudono una piega alla volta
            Step::Land => (1.05 - 0.85 * span(t, 0.60, 1.40), -0.95 * (1.0 - span(t, 0.45, 1.20))),
        };
        Some(Wings { spread, clap })
    }
    /// Quanto comanda lui e non la posa di sempre.
    pub fn hold(&self) -> f32 {
        match self.step {
            None => 0.0,
            Some(Step::Load) => span(self.t, 0.0, 0.12),
            Some(Step::Land) => 1.0 - span(self.t, KNEEL, STAND),
            _ => 1.0,
        }
    }
    /// In cielo la sinistra è aperta sulla preda; il resto del tempo è un pugno.
    pub fn palm(&self) -> bool {
        self.step == Some(Step::Hang)
    }
    pub fn grand(&self) -> f32 {
        self.grand
    }
    /// Appena toccato terra.
    pub fn hit(&self) -> bool {
        self.step == Some(Step::Land) && self.t == 0.0
    }
}
