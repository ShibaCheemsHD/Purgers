//! In prima persona: le braccia di chi gioca, l'arma che portano e i gesti con cui chiamano i miracoli. Qui ci sono solo conti,
//! come in `motion.rs`: esce dove sta ogni pezzo nello spazio di chi guarda (x a destra, y in alto, z negativa in avanti, metri).
//!
//! L'arma sta dove la porta il corpo, e le mani ci stanno sopra esatte. Chiamando un miracolo l'arma esce dal quadro e le mani
//! restano libere: ognuna segue una fila di pose (`gesture`), addolcita da una molla, così un gesto si tronca ovunque.
use super::motion::{Pose, Spring, blend, reach, span};
use super::mitt::{self, BLESS, CLAW, CUP, FIST, FLAT, GRIP, Grasp, LOOSE, PINCH, POINT, WIDE};
use super::suit::{ARM, PALM};
use super::{brandish, tools};
use crate::sim::arms;
use crate::sim::deck::Wonder;
use crate::sim::miracle::Leap;
use crate::sim::plow::{self, DONE, HIT};
use crate::sim::{Arm, Player, hand};
use bevy::math::{EulerRot, Mat3, Quat, Vec3, Vec3Swizzles, vec3};
use bevy::prelude::Transform;
use std::f32::consts::TAU;

/// Quante fasce restano sul pugno.
pub const BANDS: usize = 7;
/// Quanti giri fa la mano attorno al pugno.
const TURNS: f32 = 4.0;

/// Una mano libera: centro del palmo, verso delle dita, verso in cui guarda il palmo. Scritta per la sinistra.
#[derive(Clone, Copy, Debug)]
struct Mit {
    at: Vec3,
    tips: Vec3,
    palm: Vec3,
    grasp: Grasp,
}
const fn mit(at: Vec3, tips: Vec3, palm: Vec3, grasp: Grasp) -> Mit {
    Mit { at, tips, palm, grasp }
}
impl Mit {
    /// La posa del polso; `side` 1 = destra. Nella forma il palmo della sinistra guarda +x, quello della destra -x.
    fn wrist(self, side: f32) -> Transform {
        let y = -self.tips.normalize();
        let x = (self.palm - y * self.palm.dot(y)).normalize_or(Vec3::X) * -side;
        let q = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        Transform::from_translation(self.at - q * PALM).with_rotation(q)
    }
}

/// Un istante di un gesto: quando, la sinistra, e la destra scritta come se fosse una sinistra (`None` = fa lo specchio).
#[derive(Clone, Copy)]
struct Key {
    t: f32,
    l: Mit,
    r: Option<Mit>,
    /// Qui si sbatte contro qualcosa: ci si arriva accelerando e ci si ferma di colpo.
    hit: bool,
}
const fn k1(t: f32, l: Mit) -> Key {
    Key { t, l, r: None, hit: false }
}
const fn k2(t: f32, l: Mit, r: Mit) -> Key {
    Key { t, l, r: Some(r), hit: false }
}
impl Key {
    const fn hit(self) -> Key {
        Key { hit: true, ..self }
    }
}
/// Un gesto intero in tre tempi. `call`: le mani salgono e fanno nascere ciò che tengono. Poi lo reggono sulla prima posa di
/// `keys`, vive (`live`), finché si mira: è quello il caricamento. `keys`: lo lasciano andare, fino a `end`.
struct Act {
    call: Vec<Key>,
    keys: Vec<Key>,
    end: f32,
    both: bool,
    /// I colpi che lo sguardo sente: quando, e quanto (su, di lato, inclinato).
    jolts: Vec<(f32, Vec3)>,
}

/// Fuori dal quadro, in basso.
const DOWN: Mit = mit(vec3(-0.42, -0.80, -0.35), vec3(0.2, 0.6, -0.8), vec3(0.6, -0.2, -0.6), LOOSE);

/// Come lo si chiama. Ogni miracolo ha qualcosa di suo fra le mani (`charm.rs`) e i gesti sono quelli di chi maneggia quella
/// cosa: si tira un filo, si strizza del sangue, si lancia un corvo dal polso. Restano sotto la metà alta del quadro, o le dita
/// ne uscirebbero proprio quando contano.
fn gesture(w: Wonder) -> Act {
    let v = vec3;
    let j = |t: f32, up: f32, side: f32, roll: f32| (t, vec3(up, side, roll));
    match w {
        // un burattinaio: cinque fili scendono dal cielo alle dita, le dita li tendono, e il pugno li tira giù tutti insieme
        Wonder::Hand => {
            let call = hand::CALL;
            Act {
                call: vec![
                    k1(0.0, mit(v(-0.36, -0.42, -0.50), v(0.30, 0.20, -1.0), v(0.3, 1.0, 0.0), LOOSE)),
                    k1(0.20, mit(v(-0.32, -0.16, -0.60), v(0.35, 0.45, -0.9), v(0.4, 0.9, 0.2), FLAT)),
                    k1(0.42, mit(v(-0.24, 0.02, -0.62), v(0.20, 0.80, -0.55), v(0.1, -0.55, -0.9), WIDE)),
                ],
                keys: vec![
                    k1(0.0, mit(v(-0.22, -0.02, -0.62), v(0.20, 0.75, -0.65), v(0.1, -0.65, -0.8), CLAW.play(0.9))),
                    k1(call * 0.45, mit(v(-0.24, 0.07, -0.58), v(0.15, 0.95, -0.35), v(0.1, -0.35, -0.95), WIDE.play(0.6))),
                    k1(call - 0.12, mit(v(-0.25, 0.10, -0.52), v(0.10, 1.0, 0.05), v(0.1, 0.05, -1.0), FIST)),
                    k1(call + 0.02, mit(v(-0.08, -0.27, -0.72), v(0.35, 0.05, -1.0), v(0.1, -1.0, -0.1), FIST)).hit(),
                    k1(call + 0.12, mit(v(-0.08, -0.22, -0.72), v(0.35, 0.15, -1.0), v(0.1, -1.0, -0.1), FIST)),
                    k1(call + 0.38, mit(v(-0.09, -0.27, -0.70), v(0.40, 0.00, -1.0), v(0.3, -0.9, -0.1), FIST)),
                    k1(call + 0.72, mit(v(-0.18, -0.24, -0.66), v(0.35, 0.10, -1.0), v(0.5, -0.8, 0.0), LOOSE.play(1.0))),
                ],
                end: call + 0.78,
                both: false,
                jolts: vec![j(call - 0.20, 0.012, 0.0, 0.0), j(call + 0.01, -0.050, 0.008, 0.012)],
            }
        }
        // un tizzone che galleggia sul palmo: lo si acchiappa, si carica il braccio e lo si scaglia
        Wonder::Star => Act {
            call: vec![
                k1(0.0, mit(v(-0.34, -0.40, -0.48), v(0.30, 0.30, -1.0), v(0.3, 1.0, 0.0), FIST)),
                k1(0.18, mit(v(-0.26, -0.20, -0.56), v(0.35, 0.30, -0.9), v(0.0, 1.0, 0.1), FIST)),
                k1(0.36, mit(v(-0.22, -0.22, -0.60), v(0.30, 0.25, -0.95), v(0.0, 1.0, 0.1), CLAW)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.21, -0.19, -0.60), v(0.30, 0.30, -0.92), v(0.0, 1.0, 0.15), CLAW.play(0.7))),
                k1(0.10, mit(v(-0.20, -0.10, -0.58), v(0.25, 0.45, -0.9), v(0.0, 1.0, 0.2), FIST)),
                k1(0.30, mit(v(-0.36, 0.09, -0.42), v(0.15, 1.0, 0.25), v(0.5, 0.2, -0.8), FIST)),
                k1(0.42, mit(v(-0.08, 0.08, -0.84), v(0.20, 0.85, -0.60), v(0.0, -0.5, -0.9), WIDE)).hit(),
                k1(0.54, mit(v(0.10, -0.18, -0.78), v(0.75, -0.10, -0.75), v(-0.1, -0.9, -0.4), LOOSE)),
                k1(0.92, mit(v(0.06, -0.33, -0.60), v(0.85, -0.05, -0.55), v(0.1, -1.0, 0.0), LOOSE.play(0.8))),
            ],
            end: 0.94,
            both: false,
            jolts: vec![j(0.26, 0.016, 0.022, 0.014), j(0.41, -0.034, -0.040, -0.026)],
        },
        // una fiammella fra i palmi: la si schiaccia, e aprendo le mani le si dà il cielo
        Wonder::Pillar => Act {
            call: vec![
                k1(0.0, mit(v(-0.26, -0.42, -0.50), v(0.20, 0.60, -0.8), v(1.0, 0.0, 0.1), LOOSE)),
                k1(0.18, mit(v(-0.075, -0.25, -0.56), v(0.10, 0.75, -0.7), v(1.0, 0.0, 0.1), FLAT)),
                k1(0.28, mit(v(-0.065, -0.23, -0.56), v(0.10, 0.80, -0.65), v(1.0, 0.0, 0.1), FLAT)),
                k1(0.48, mit(v(-0.15, -0.21, -0.59), v(0.10, 0.75, -0.7), v(1.0, 0.1, 0.1), CUP)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.145, -0.20, -0.60), v(0.10, 0.75, -0.7), v(1.0, 0.1, 0.1), CUP.play(0.8))),
                k1(0.14, mit(v(-0.085, -0.33, -0.60), v(0.20, 0.60, -0.8), v(1.0, 0.2, 0.0), CLAW)),
                k1(0.40, mit(v(-0.14, 0.00, -0.70), v(0.10, 0.90, -0.5), v(1.0, 0.1, 0.0), CLAW)),
                k1(0.56, mit(v(-0.30, 0.06, -0.72), v(-0.35, 0.95, -0.3), v(0.7, 0.3, -0.6), WIDE)),
                k1(0.96, mit(v(-0.38, 0.00, -0.68), v(-0.40, 0.90, -0.3), v(0.6, 0.4, -0.6), WIDE.play(0.8))),
            ],
            end: 0.98,
            both: true,
            jolts: vec![j(0.12, -0.018, 0.0, 0.0), j(0.36, 0.040, 0.0, 0.0)],
        },
        // una manciata d'acido che cola fra le dita: la si fa girare nel palmo e la si schizza via di traverso
        Wonder::Spill => Act {
            call: vec![
                k1(0.0, mit(v(-0.40, -0.36, -0.55), v(0.35, -0.30, -0.9), v(0.4, 0.9, 0.1), LOOSE)),
                k1(0.20, mit(v(-0.24, -0.33, -0.62), v(0.55, -0.15, -0.8), v(0.1, 1.0, 0.1), CUP)),
                k1(0.44, mit(v(-0.18, -0.19, -0.58), v(0.60, 0.15, -0.8), v(0.0, 1.0, 0.1), CUP)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.17, -0.18, -0.58), v(0.60, 0.15, -0.8), v(0.0, 1.0, 0.1), CUP)),
                k1(0.17, mit(v(0.12, -0.20, -0.48), v(0.95, 0.15, -0.1), v(0.0, 1.0, 0.3), CUP)),
                k1(0.36, mit(v(-0.16, -0.05, -0.82), v(0.10, 0.20, -1.0), v(0.7, 0.4, -0.6), FLAT)).hit(),
                k1(0.50, mit(v(-0.50, -0.02, -0.66), v(-0.75, 0.15, -0.6), v(-0.3, 0.2, -0.9), WIDE)),
                k1(0.66, mit(v(-0.46, -0.14, -0.62), v(-0.45, -0.50, -0.7), v(0.2, -0.8, -0.4), LOOSE)),
                k1(0.76, mit(v(-0.46, -0.09, -0.62), v(-0.45, -0.15, -0.9), v(0.2, -0.9, -0.2), WIDE)),
                k1(0.86, mit(v(-0.46, -0.16, -0.62), v(-0.40, -0.55, -0.7), v(0.2, -0.8, -0.4), LOOSE)),
                k1(1.02, mit(v(-0.42, -0.26, -0.58), v(-0.20, -0.30, -0.9), v(0.3, -0.9, 0.0), LOOSE.play(0.6))),
            ],
            end: 1.04,
            both: false,
            jolts: vec![j(0.12, 0.0, -0.016, -0.012), j(0.34, 0.006, 0.040, 0.030)],
        },
        // mani giunte, con la luce che scappa fra le dita; si scostano di un filo, tremano, e si aprono in avanti
        Wonder::Ray => Act {
            call: vec![
                k1(0.0, mit(v(-0.30, -0.36, -0.54), v(0.20, 0.70, -0.7), v(0.9, 0.0, -0.3), LOOSE)),
                k1(0.16, mit(v(-0.16, -0.17, -0.56), v(0.10, 0.95, -0.35), v(1.0, 0.0, 0.0), FLAT)),
                k1(0.24, mit(v(-0.048, -0.15, -0.55), v(0.17, 1.0, -0.25), v(1.0, 0.0, 0.0), FLAT)).hit(),
                k1(0.44, mit(v(-0.050, -0.16, -0.54), v(0.17, 1.0, -0.20), v(1.0, 0.0, 0.0), FLAT)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.054, -0.16, -0.54), v(0.17, 1.0, -0.20), v(1.0, 0.0, 0.0), FLAT)),
                k1(0.13, mit(v(-0.075, -0.22, -0.40), v(0.05, 1.0, 0.05), v(1.0, 0.0, -0.2), CUP)),
                k1(0.24, mit(v(-0.120, -0.09, -0.90), v(-0.45, 0.95, -0.10), v(0.10, 0.05, -1.0), WIDE)).hit(),
                k1(0.32, mit(v(-0.135, -0.11, -0.80), v(-0.45, 0.95, 0.05), v(0.10, 0.10, -1.0), WIDE)),
                k1(0.72, mit(v(-0.140, -0.10, -0.84), v(-0.50, 0.95, 0.00), v(0.10, 0.05, -1.0), WIDE)),
                k1(1.00, mit(v(-0.24, -0.22, -0.64), v(-0.25, 0.80, -0.50), v(0.40, 0.0, -0.9), LOOSE.play(0.8))),
            ],
            end: 1.02,
            both: true,
            jolts: vec![j(0.23, 0.044, 0.0, 0.0)],
        },
        // i sassi girano sopra le mani: si affondano le dita, si solleva il peso con le spalle, e lo si butta avanti
        Wonder::Rubble => Act {
            call: vec![
                k1(0.0, mit(v(-0.24, -0.36, -0.66), v(0.35, -0.60, -0.8), v(0.2, -0.8, 0.4), WIDE)),
                k1(0.16, mit(v(-0.22, -0.40, -0.68), v(0.45, -0.40, -0.9), v(0.4, 0.6, 0.0), CLAW)),
                k1(0.50, mit(v(-0.21, -0.23, -0.63), v(0.45, 0.10, -0.95), v(0.25, 1.0, 0.1), CLAW)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.21, -0.22, -0.63), v(0.45, 0.10, -0.95), v(0.25, 1.0, 0.1), CLAW.play(0.35))),
                k1(0.18, mit(v(-0.24, -0.38, -0.60), v(0.45, -0.10, -0.95), v(0.30, 1.0, 0.0), CLAW)),
                k1(0.52, mit(v(-0.24, -0.02, -0.58), v(0.45, 0.50, -0.75), v(0.35, 0.9, 0.3), CLAW)),
                k1(0.66, mit(v(-0.26, 0.05, -0.50), v(0.40, 0.90, -0.30), v(0.30, 0.5, -0.8), CLAW)),
                k1(0.80, mit(v(-0.17, -0.08, -0.90), v(0.10, 0.60, -0.80), v(0.10, -0.6, -0.9), WIDE)).hit(),
                k1(1.18, mit(v(-0.22, -0.26, -0.74), v(0.10, 0.15, -1.0), v(0.20, -1.0, -0.2), LOOSE.play(0.6))),
            ],
            end: 1.20,
            both: true,
            jolts: vec![j(0.16, -0.020, 0.0, 0.0), j(0.50, 0.026, 0.0, 0.0), j(0.79, -0.044, 0.0, 0.0)],
        },
        // un filo di fulmine teso fra le dita: le mani lo provano, lo tirano finché canta, e lo frustano via
        Wonder::Wire => Act {
            call: vec![
                k1(0.0, mit(v(-0.26, -0.34, -0.52), v(0.60, 0.60, -0.5), v(0.4, -0.7, -0.5), LOOSE)),
                k1(0.20, mit(v(-0.075, -0.13, -0.56), v(0.70, 0.65, -0.3), v(0.4, -0.75, -0.4), PINCH)),
                k1(0.30, mit(v(-0.068, -0.12, -0.55), v(0.72, 0.65, -0.3), v(0.4, -0.75, -0.4), PINCH)),
                k1(0.56, mit(v(-0.21, -0.11, -0.58), v(0.62, 0.72, -0.3), v(0.5, -0.65, -0.4), PINCH)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.21, -0.11, -0.58), v(0.62, 0.72, -0.3), v(0.5, -0.65, -0.4), PINCH)),
                k1(0.12, mit(v(-0.11, -0.16, -0.50), v(0.70, 0.60, -0.4), v(0.5, -0.65, -0.4), PINCH)),
                k1(0.28, mit(v(-0.44, -0.02, -0.62), v(0.55, 0.80, -0.1), v(0.6, -0.55, -0.4), PINCH)).hit(),
                k1(0.52, mit(v(-0.47, 0.00, -0.60), v(0.50, 0.85, -0.1), v(0.6, -0.55, -0.4), PINCH)),
                k1(0.68, mit(v(-0.30, -0.10, -0.90), v(0.20, 0.45, -1.0), v(0.3, -0.9, -0.4), WIDE)).hit(),
                k1(1.02, mit(v(-0.36, -0.24, -0.72), v(0.25, 0.10, -1.0), v(0.3, -1.0, 0.0), LOOSE.play(1.2))),
            ],
            end: 1.04,
            both: true,
            jolts: vec![j(0.27, 0.020, 0.0, 0.0), j(0.67, -0.030, 0.0, 0.0)],
        },
        // un corvo posato sulle nocche, da falconiere: il braccio cede sotto di lui e lo lancia
        Wonder::Crows => Act {
            call: vec![
                k1(0.0, mit(v(-0.40, -0.40, -0.52), v(0.75, 0.35, -0.6), v(0.1, -1.0, 0.2), FIST)),
                k1(0.22, mit(v(-0.18, -0.15, -0.66), v(0.85, 0.20, -0.5), v(0.1, -1.0, 0.1), FIST)),
                k1(0.34, mit(v(-0.17, -0.23, -0.66), v(0.85, 0.10, -0.5), v(0.1, -1.0, 0.1), FIST)),
                k1(0.50, mit(v(-0.17, -0.19, -0.66), v(0.85, 0.15, -0.5), v(0.1, -1.0, 0.1), FIST)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.17, -0.19, -0.66), v(0.85, 0.15, -0.5), v(0.1, -1.0, 0.1), FIST)),
                k1(0.17, mit(v(-0.22, -0.32, -0.52), v(0.80, 0.05, -0.6), v(0.1, -1.0, 0.1), FIST)),
                k1(0.38, mit(v(-0.11, 0.03, -0.90), v(0.55, 0.55, -0.7), v(0.2, -0.8, -0.5), FIST)).hit(),
                k1(0.50, mit(v(-0.15, 0.06, -0.86), v(0.35, 0.85, -0.5), v(0.2, -0.5, -0.8), WIDE)),
                k1(0.76, mit(v(-0.22, 0.04, -0.80), v(0.15, 0.95, -0.4), v(0.2, -0.2, -0.9), WIDE.play(1.0))),
                k1(1.06, mit(v(-0.32, -0.24, -0.62), v(0.30, 0.50, -0.8), v(0.3, -0.8, -0.3), LOOSE)),
            ],
            end: 1.08,
            both: false,
            jolts: vec![j(0.14, -0.016, 0.0, 0.0), j(0.37, 0.040, -0.012, -0.012)],
        },
        // il pugno si schiude e gli insetti camminano sulle dita; un soffio, un colpo di polso, e sciamano
        Wonder::Locusts => Act {
            call: vec![
                k1(0.0, mit(v(-0.34, -0.42, -0.46), v(0.40, 0.10, -0.9), v(0.0, 1.0, 0.1), FIST)),
                k1(0.20, mit(v(-0.17, -0.19, -0.56), v(0.50, 0.15, -0.85), v(0.0, 1.0, 0.1), FIST)),
                k1(0.30, mit(v(-0.17, -0.20, -0.56), v(0.50, 0.15, -0.85), v(0.0, 1.0, 0.1), FIST)),
                k1(0.52, mit(v(-0.16, -0.19, -0.58), v(0.45, 0.15, -0.90), v(0.0, 1.0, 0.1), FLAT)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.16, -0.18, -0.58), v(0.45, 0.15, -0.90), v(0.0, 1.0, 0.1), FLAT.play(0.7))),
                k1(0.18, mit(v(-0.08, -0.13, -0.42), v(0.40, 0.35, -0.90), v(0.0, 1.0, 0.4), CUP)),
                k1(0.40, mit(v(-0.17, -0.11, -0.78), v(0.30, 0.55, -0.9), v(0.0, 0.7, 0.6), FLAT)).hit(),
                k1(0.72, mit(v(-0.20, -0.08, -0.78), v(0.15, 0.65, -0.8), v(0.1, 0.7, 0.6), WIDE.play(1.6))),
                k1(1.04, mit(v(-0.28, -0.22, -0.66), v(-0.05, 0.20, -1.0), v(0.6, 0.7, 0.0), LOOSE.play(1.6))),
            ],
            end: 1.06,
            both: false,
            jolts: vec![j(0.38, 0.018, 0.0, 0.0)],
        },
        // i pugni si urtano e ne esce la pietra; gli avambracci si alzano come battenti, e la pietra cresce con loro
        Wonder::Wall => Act {
            call: vec![
                k1(0.0, mit(v(-0.32, -0.34, -0.52), v(0.70, 0.40, -0.6), v(0.1, -0.6, 0.7), FIST)),
                k1(0.16, mit(v(-0.24, -0.17, -0.58), v(0.95, 0.10, -0.3), v(0.1, -0.7, 0.6), FIST)),
                k1(0.26, mit(v(-0.108, -0.19, -0.58), v(1.0, 0.10, -0.2), v(0.1, -0.7, 0.6), FIST)).hit(),
                k1(0.44, mit(v(-0.120, -0.20, -0.58), v(0.98, 0.15, -0.2), v(0.1, -0.7, 0.6), FIST)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.120, -0.20, -0.58), v(0.98, 0.15, -0.2), v(0.1, -0.7, 0.6), FIST)),
                k1(0.11, mit(v(-0.108, -0.33, -0.60), v(0.98, -0.10, -0.2), v(0.1, -0.7, 0.6), FIST)).hit(),
                k1(0.42, mit(v(-0.125, -0.03, -0.66), v(0.25, 1.0, 0.0), v(0.1, 0.0, 1.0), FIST)),
                k1(0.54, mit(v(-0.130, 0.04, -0.68), v(0.05, 1.0, 0.0), v(0.0, 0.0, 1.0), FIST)).hit(),
                k1(0.94, mit(v(-0.135, 0.02, -0.67), v(0.02, 1.0, 0.0), v(0.0, 0.0, 1.0), FIST)),
            ],
            end: 0.96,
            both: true,
            jolts: vec![j(0.10, -0.022, 0.0, 0.0), j(0.53, 0.036, 0.0, 0.0)],
        },
        // l'indice intinto nella luce: prova un cerchietto a vuoto, poi disegna quello vero e lo sigilla col palmo
        Wonder::Circle => {
            let at = |a: f32| {
                let (s, c) = (a * TAU).sin_cos();
                mit(v(-0.13 - 0.17 * s, -0.09 + 0.125 * c, -0.72 + 0.03 * c), v(0.12 - 0.25 * s, 0.50 + 0.25 * c, -1.0), v(0.5, -1.0, -0.2), POINT)
            };
            let mut keys = vec![k1(0.0, mit(v(-0.20, -0.14, -0.62), v(0.15, 0.75, -0.85), v(0.6, -0.8, -0.3), POINT))];
            // parte piano, corre a metà, e rallenta per chiudere preciso
            keys.extend((0..=10).map(|n| n as f32 / 10.0).map(|x| k1(0.13 + 0.50 * (x + 0.10 * (x * TAU).sin()), at(x))));
            keys.push(k1(0.76, mit(v(-0.15, -0.12, -0.54), v(0.10, 1.0, -0.10), v(0.1, 0.0, -1.0), FLAT)));
            keys.push(k1(0.87, mit(v(-0.13, -0.08, -0.90), v(0.08, 0.95, -0.25), v(0.1, -0.1, -1.0), WIDE)).hit());
            keys.push(k1(1.18, mit(v(-0.14, -0.10, -0.84), v(0.08, 0.95, -0.25), v(0.1, -0.1, -1.0), WIDE)));
            Act {
                call: vec![
                    k1(0.0, mit(v(-0.36, -0.40, -0.48), v(0.25, 0.50, -0.8), v(0.6, -0.7, -0.3), FIST)),
                    k1(0.24, mit(v(-0.22, -0.09, -0.60), v(0.10, 0.95, -0.55), v(0.6, -0.7, -0.3), POINT)),
                    k1(0.40, mit(v(-0.20, -0.14, -0.62), v(0.15, 0.75, -0.85), v(0.6, -0.8, -0.3), POINT)),
                ],
                keys,
                end: 1.20,
                both: false,
                jolts: vec![j(0.86, 0.034, 0.0, 0.0)],
            }
        }
        // braccia in croce: ci si raccoglie dietro, si stringe, e le si spalanca di forza
        Wonder::Shield => Act {
            call: vec![
                k1(0.0, mit(v(-0.38, -0.36, -0.54), v(0.20, 0.80, -0.5), v(0.4, 0.0, 0.9), LOOSE)),
                k2(0.22, mit(v(0.06, -0.16, -0.56), v(0.62, 0.80, -0.1), v(0.2, 0.0, 1.0), FIST), mit(v(0.06, -0.15, -0.63), v(0.62, 0.80, -0.1), v(0.2, 0.0, 1.0), FIST)),
                k2(0.40, mit(v(0.09, -0.15, -0.54), v(0.64, 0.78, -0.1), v(0.2, 0.0, 1.0), FIST), mit(v(0.09, -0.14, -0.61), v(0.64, 0.78, -0.1), v(0.2, 0.0, 1.0), FIST)),
            ],
            keys: vec![
                k2(0.0, mit(v(0.09, -0.15, -0.54), v(0.64, 0.78, -0.1), v(0.2, 0.0, 1.0), FIST), mit(v(0.09, -0.14, -0.61), v(0.64, 0.78, -0.1), v(0.2, 0.0, 1.0), FIST)),
                k2(0.15, mit(v(0.14, -0.19, -0.44), v(0.72, 0.68, 0.0), v(0.2, 0.0, 1.0), FIST), mit(v(0.14, -0.18, -0.51), v(0.72, 0.68, 0.0), v(0.2, 0.0, 1.0), FIST)),
                k1(0.32, mit(v(-0.42, -0.04, -0.72), v(-0.40, 0.95, -0.2), v(-0.1, 0.0, -1.0), WIDE)).hit(),
                k1(0.44, mit(v(-0.38, -0.05, -0.70), v(-0.30, 0.95, -0.1), v(-0.1, 0.0, -1.0), WIDE)),
                k1(0.76, mit(v(-0.42, -0.04, -0.70), v(-0.35, 0.95, -0.1), v(-0.1, 0.0, -1.0), WIDE.play(0.5))),
                k1(1.04, mit(v(-0.44, -0.26, -0.58), v(-0.10, 0.60, -0.7), v(0.3, -0.5, -0.7), LOOSE)),
            ],
            end: 1.06,
            both: true,
            jolts: vec![j(0.13, -0.014, 0.0, 0.0), j(0.31, 0.034, 0.0, 0.0)],
        },
        // la mano tesa a chi è caduto: le dita dicono vieni, una dopo l'altra; poi stringono un polso che non c'è e tirano su
        Wonder::Lazarus => {
            let call = Grasp { base: [0.75, 0.80, 0.85, 0.90], curl: [0.45, 0.50, 0.50, 0.50], ..CUP };
            Act {
                call: vec![
                    k1(0.0, mit(v(-0.36, -0.40, -0.44), v(0.25, 0.10, -1.0), v(0.3, 0.8, 0.1), LOOSE)),
                    k1(0.36, mit(v(-0.15, -0.22, -0.74), v(0.15, 0.05, -1.0), v(0.1, 1.0, 0.1), FLAT)),
                ],
                keys: vec![
                    k1(0.0, mit(v(-0.15, -0.21, -0.74), v(0.15, 0.05, -1.0), v(0.10, 1.0, 0.10), FLAT.play(0.6))),
                    k1(0.18, mit(v(-0.15, -0.19, -0.70), v(0.15, 0.20, -1.0), v(0.10, 1.0, 0.20), call)),
                    k1(0.34, mit(v(-0.15, -0.23, -0.80), v(0.15, 0.00, -1.0), v(0.10, 1.0, 0.05), FLAT)),
                    k1(0.50, mit(v(-0.15, -0.24, -0.82), v(0.15, 0.00, -1.0), v(0.45, 0.9, 0.05), GRIP)).hit(),
                    k1(0.86, mit(v(-0.16, -0.04, -0.60), v(0.20, 0.70, -0.70), v(0.35, 0.6, 0.70), GRIP)),
                    k1(1.04, mit(v(-0.17, 0.00, -0.60), v(0.15, 0.90, -0.40), v(0.25, 0.3, 0.90), FIST)),
                    k1(1.30, mit(v(-0.18, 0.00, -0.62), v(0.15, 0.90, -0.40), v(0.15, 0.6, 0.80), WIDE)),
                ],
                end: 1.32,
                both: false,
                jolts: vec![j(0.49, -0.014, 0.0, 0.0), j(0.80, 0.030, 0.0, 0.0)],
            }
        }
        // una palla di sangue appesa alle dita: la si strizza, resiste, trema, e scoppia nel pugno
        Wonder::Blood => Act {
            call: vec![
                k1(0.0, mit(v(-0.34, -0.42, -0.50), v(0.30, 0.10, -1.0), v(0.4, 0.8, 0.2), FIST)),
                k1(0.20, mit(v(-0.20, -0.24, -0.60), v(0.35, 0.30, -0.9), v(0.2, 1.0, 0.2), WIDE)),
                k1(0.46, mit(v(-0.17, -0.18, -0.60), v(0.35, 0.40, -0.85), v(0.2, 0.9, 0.4), CLAW)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.17, -0.18, -0.60), v(0.35, 0.40, -0.85), v(0.2, 0.9, 0.4), CLAW.play(0.6))),
                k1(0.14, mit(v(-0.14, -0.12, -0.68), v(0.30, 0.55, -0.80), v(0.2, 0.8, 0.6), WIDE)),
                k1(0.30, mit(v(-0.11, -0.10, -0.64), v(0.30, 0.75, -0.60), v(0.2, 0.6, 0.8), CLAW)),
                k1(0.52, mit(v(-0.11, -0.11, -0.60), v(0.35, 0.85, -0.45), v(0.2, 0.5, 0.9), CLAW.to(FIST, 0.55))),
                k1(0.60, mit(v(-0.10, -0.12, -0.58), v(0.35, 0.90, -0.35), v(0.2, 0.4, 0.95), FIST)).hit(),
                k1(0.78, mit(v(-0.13, -0.20, -0.56), v(0.85, 0.50, -0.20), v(0.3, -0.5, 0.80), FIST)),
                k1(1.08, mit(v(-0.20, -0.28, -0.56), v(0.70, 0.10, -0.70), v(0.4, -0.9, 0.1), LOOSE.play(1.2))),
            ],
            end: 1.10,
            both: false,
            jolts: vec![j(0.59, -0.022, 0.012, 0.016), j(0.74, 0.0, -0.018, -0.020)],
        },
        // una tastiera d'aria: le dita provano le canne una a una, le mani si alzano, e giù l'accordo
        Wonder::Organ => Act {
            call: vec![
                k1(0.0, mit(v(-0.38, -0.42, -0.50), v(0.20, 0.00, -1.0), v(0.1, -1.0, 0.0), LOOSE)),
                k1(0.24, mit(v(-0.23, -0.15, -0.60), v(0.12, -0.15, -1.0), v(0.05, -1.0, 0.0), LOOSE)),
                k1(0.42, mit(v(-0.20, -0.23, -0.64), v(0.12, 0.05, -1.0), v(0.05, -1.0, -0.1), LOOSE)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.20, -0.22, -0.64), v(0.12, 0.05, -1.0), v(0.05, -1.0, -0.1), LOOSE.play(1.8))),
                k1(0.22, mit(v(-0.26, 0.02, -0.56), v(0.15, -0.45, -1.0), v(0.05, -1.0, 0.4), LOOSE)),
                k1(0.36, mit(v(-0.22, -0.24, -0.70), v(0.10, 0.15, -1.0), v(0.05, -1.0, -0.1), CLAW)).hit(),
                k1(0.60, mit(v(-0.27, -0.22, -0.70), v(0.08, 0.10, -1.0), v(0.05, -1.0, -0.1), CLAW.play(2.2))),
                k1(0.94, mit(v(-0.38, -0.20, -0.68), v(-0.05, 0.10, -1.0), v(0.05, -1.0, -0.1), CLAW.play(2.4))),
                k1(1.12, mit(v(-0.40, -0.10, -0.62), v(0.05, -0.35, -1.0), v(0.05, -1.0, 0.3), LOOSE)),
            ],
            end: 1.14,
            both: true,
            jolts: vec![j(0.35, -0.040, 0.0, 0.0)],
        },
        // le redini di fuoco: si avvolgono ai pugni, schioccano, e i cavalli strappano le braccia in avanti
        Wonder::Chariot => Act {
            call: vec![
                k1(0.0, mit(v(-0.30, -0.42, -0.46), v(0.10, 0.10, -1.0), v(0.9, 0.0, 0.0), LOOSE)),
                k1(0.18, mit(v(-0.19, -0.17, -0.70), v(0.10, 0.30, -1.0), v(1.0, -0.15, 0.0), CLAW)),
                k1(0.36, mit(v(-0.16, -0.21, -0.56), v(0.15, 0.40, -1.0), v(1.0, -0.15, 0.0), FIST)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.16, -0.21, -0.56), v(0.15, 0.40, -1.0), v(1.0, -0.15, 0.0), FIST)),
                k1(0.12, mit(v(-0.15, 0.00, -0.58), v(0.05, 0.95, -0.50), v(1.0, -0.10, 0.0), FIST)),
                k1(0.24, mit(v(-0.13, -0.27, -0.80), v(0.05, -0.40, -1.0), v(1.0, -0.10, 0.0), FIST)).hit(),
                k1(0.36, mit(v(-0.14, -0.16, -0.94), v(0.05, 0.00, -1.0), v(1.0, -0.10, 0.0), FIST)),
                k1(0.62, mit(v(-0.20, -0.19, -0.48), v(0.25, 0.55, -0.80), v(1.0, -0.15, 0.1), FIST)),
                k1(0.92, mit(v(-0.21, -0.20, -0.50), v(0.25, 0.50, -0.85), v(1.0, -0.15, 0.1), FIST)),
            ],
            end: 0.94,
            both: true,
            jolts: vec![j(0.22, -0.034, 0.0, 0.0), j(0.34, 0.020, 0.0, 0.0)],
        },
        // uno strappo d'aria per mano: si passano davanti l'uno all'altro e si scambiano
        Wonder::Swap => {
            let hold = |x: f32, y: f32, z: f32| mit(v(x, y, z), v(0.10, 0.95, -0.30), v(0.35, 0.1, -1.0), CLAW);
            Act {
                call: vec![
                    k1(0.0, mit(v(-0.34, -0.40, -0.50), v(0.20, 0.60, -0.8), v(0.6, 0.0, -0.8), LOOSE)),
                    k1(0.24, hold(-0.26, -0.10, -0.62)),
                    k1(0.42, hold(-0.27, -0.13, -0.60)),
                ],
                keys: vec![
                    k1(0.0, hold(-0.27, -0.13, -0.60)),
                    k1(0.14, mit(v(-0.38, -0.16, -0.54), v(-0.30, 0.90, -0.3), v(0.6, 0.2, -0.8), CLAW)),
                    k2(0.32, mit(v(0.02, -0.06, -0.74), v(0.45, 0.90, -0.2), v(0.8, 0.0, -0.7), WIDE), mit(v(0.02, -0.18, -0.54), v(0.55, 0.80, -0.3), v(0.8, 0.0, -0.7), WIDE)),
                    k2(0.44, mit(v(0.26, -0.08, -0.68), v(0.70, 0.75, -0.2), v(0.7, 0.0, -0.8), FIST), mit(v(0.26, -0.20, -0.56), v(0.75, 0.65, -0.3), v(0.7, 0.0, -0.8), FIST)).hit(),
                    k2(0.70, mit(v(0.24, -0.10, -0.66), v(0.65, 0.75, -0.2), v(0.7, 0.0, -0.8), FIST), mit(v(0.24, -0.21, -0.56), v(0.70, 0.65, -0.3), v(0.7, 0.0, -0.8), FIST)),
                    k1(1.00, mit(v(-0.30, -0.24, -0.62), v(0.10, 0.70, -0.7), v(0.5, -0.3, -0.8), LOOSE.play(1.0))),
                ],
                end: 1.02,
                both: true,
                jolts: vec![j(0.10, 0.0, 0.014, 0.010), j(0.43, 0.008, -0.036, -0.030)],
            }
        }
        // le mani a cuneo tagliano il vento: si infilano avanti, e lo buttano indietro oltre le spalle
        Wonder::Rush => Act {
            call: vec![
                k1(0.0, mit(v(-0.32, -0.38, -0.46), v(0.25, 0.10, -1.0), v(0.8, -0.4, 0.0), LOOSE)),
                k1(0.28, mit(v(-0.050, -0.17, -0.60), v(0.12, 0.35, -1.0), v(1.0, -0.2, 0.0), FLAT)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.050, -0.17, -0.60), v(0.12, 0.35, -1.0), v(1.0, -0.2, 0.0), FLAT)),
                k1(0.08, mit(v(-0.045, -0.21, -0.48), v(0.12, 0.40, -1.0), v(1.0, -0.2, 0.0), FLAT)),
                k1(0.20, mit(v(-0.045, -0.06, -0.98), v(0.08, 0.15, -1.0), v(1.0, -0.1, 0.0), FLAT)).hit(),
                k1(0.40, mit(v(-0.58, -0.10, -0.50), v(-0.65, 0.20, -0.7), v(-0.5, 0.0, 0.9), WIDE)),
                k1(0.60, mit(v(-0.72, -0.40, -0.18), v(-0.70, -0.30, -0.4), v(-0.4, -0.2, 0.9), LOOSE)),
            ],
            end: 0.60,
            both: true,
            jolts: vec![j(0.18, 0.026, 0.0, 0.0), j(0.32, -0.016, 0.0, 0.0)],
        },
        // ci si dà la spinta da terra coi palmi, poi le braccia vanno su a pugni
        Wonder::Dive => Act {
            call: vec![
                k1(0.0, mit(v(-0.38, -0.40, -0.46), v(0.30, 0.10, -1.0), v(0.1, -1.0, 0.0), LOOSE)),
                k1(0.22, mit(v(-0.32, -0.12, -0.60), v(0.35, 0.10, -1.0), v(0.1, -1.0, -0.1), WIDE)),
                k1(0.42, mit(v(-0.30, -0.21, -0.62), v(0.35, 0.15, -1.0), v(0.1, -1.0, -0.1), WIDE)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.30, -0.21, -0.62), v(0.35, 0.15, -1.0), v(0.1, -1.0, -0.1), WIDE.play(0.5))),
                k1(0.10, mit(v(-0.31, -0.40, -0.60), v(0.35, 0.35, -1.0), v(0.1, -1.0, -0.2), WIDE)).hit(),
                k1(0.32, mit(v(-0.22, 0.06, -0.66), v(0.15, 1.0, -0.20), v(0.6, 0.0, -0.8), FIST)),
                k1(0.50, mit(v(-0.22, 0.10, -0.62), v(0.15, 1.0, -0.10), v(0.6, 0.0, -0.8), FIST)),
            ],
            end: 0.52,
            both: true,
            jolts: vec![j(0.10, 0.040, 0.0, 0.0)],
        },
        // un seme nel pugno: le dita si schiudono una alla volta, e a ognuna cresce attorno un rovo
        Wonder::Tares => {
            let grow = |n: usize| {
                let mut g = Grasp { base: [0.55; 4], curl: [0.95; 4], splay: 0.7, thumb: 0.8, play: 0.0 };
                for k in 0..n {
                    let k = 3 - k;
                    (g.base[k], g.curl[k]) = (-0.10, 0.10);
                }
                if n > 3 { Grasp { thumb: -0.3, splay: 1.0, ..g } } else { g }
            };
            let p = |t: f32, up: f32, n: usize| k1(t, mit(v(-0.17 - 0.03 * up, -0.30 + 0.27 * up, -0.64), v(0.15, 0.95, -0.40), v(0.25 - 0.1 * up, 0.35, 0.90), grow(n)));
            Act {
                call: vec![
                    k1(0.0, mit(v(-0.34, -0.42, -0.50), v(0.30, 0.20, -1.0), v(0.2, 0.9, 0.1), LOOSE)),
                    k1(0.22, mit(v(-0.19, -0.23, -0.60), v(0.25, 0.60, -0.75), v(0.3, 0.6, 0.7), CUP)),
                    k1(0.40, mit(v(-0.18, -0.21, -0.60), v(0.20, 0.80, -0.60), v(0.35, 0.40, 0.85), FIST)),
                ],
                keys: vec![
                    k1(0.0, mit(v(-0.18, -0.21, -0.60), v(0.20, 0.80, -0.60), v(0.35, 0.40, 0.85), FIST)),
                    p(0.14, 0.0, 0),
                    p(0.28, 0.25, 1),
                    p(0.40, 0.50, 2),
                    p(0.52, 0.75, 3),
                    p(0.66, 1.0, 4),
                    k1(1.00, mit(v(-0.21, -0.04, -0.64), v(0.10, 1.0, -0.30), v(0.15, 0.20, 0.95), WIDE.play(1.2))),
                    k1(1.22, mit(v(-0.24, -0.20, -0.62), v(0.25, 0.70, -0.60), v(0.35, -0.2, 0.90), FIST)),
                ],
                end: 1.24,
                both: false,
                jolts: vec![j(0.12, -0.012, 0.0, 0.0), j(0.62, 0.020, 0.0, 0.0)],
            }
        }
        // due dita accese incidono la croce nell'aria: giù, di traverso, e poi la spinta che la manda
        Wonder::Stigmata => Act {
            call: vec![
                k1(0.0, mit(v(-0.36, -0.40, -0.48), v(0.30, 0.50, -0.8), v(0.4, -0.3, -0.9), LOOSE)),
                k1(0.26, mit(v(-0.16, -0.09, -0.58), v(0.15, 1.0, -0.20), v(0.4, 0.0, -1.0), BLESS)),
                k1(0.40, mit(v(-0.17, -0.12, -0.60), v(0.12, 0.95, -0.35), v(0.35, -0.1, -1.0), BLESS)),
            ],
            keys: vec![
                k1(0.0, mit(v(-0.17, -0.12, -0.60), v(0.12, 0.95, -0.35), v(0.35, -0.1, -1.0), BLESS)),
                k1(0.12, mit(v(-0.13, 0.06, -0.66), v(0.10, 0.90, -0.50), v(0.25, -0.2, -1.0), BLESS)),
                k1(0.28, mit(v(-0.13, -0.24, -0.74), v(0.10, 0.60, -0.85), v(0.25, -0.4, -0.9), BLESS)).hit(),
                k1(0.44, mit(v(-0.32, -0.08, -0.66), v(-0.10, 0.85, -0.60), v(0.25, -0.2, -1.0), BLESS)),
                k1(0.60, mit(v(0.08, -0.08, -0.70), v(0.35, 0.80, -0.60), v(0.20, -0.2, -1.0), BLESS)).hit(),
                k1(0.74, mit(v(-0.10, -0.12, -0.52), v(0.08, 1.0, -0.10), v(0.10, 0.0, -1.0), FLAT)),
                k1(0.85, mit(v(-0.12, -0.07, -0.90), v(0.08, 0.95, -0.25), v(0.10, -0.1, -1.0), WIDE)).hit(),
                k1(1.14, mit(v(-0.12, -0.10, -0.84), v(0.08, 0.95, -0.25), v(0.10, -0.1, -1.0), WIDE)),
            ],
            end: 1.16,
            both: false,
            jolts: vec![j(0.27, -0.014, 0.0, 0.0), j(0.59, 0.0, -0.016, -0.010), j(0.84, 0.032, 0.0, 0.0)],
        },
    }
}
/// Come respira una mano mentre regge ciò che ha chiamato: di quanto si sposta e gira, scritto per la sinistra. Ogni cosa ha il
/// suo peso: il corvo la fa cedere, il filo la fa vibrare, il liquido va tenuto in piano.
fn live(w: Wonder, now: f32, side: f32) -> (Vec3, Vec3) {
    let s = |f: f32, p: f32| (now * f + p + side).sin();
    let slow = vec3(0.007 * s(1.7, 0.0), 0.009 * s(2.3, 1.0), 0.006 * s(1.3, 2.0));
    let ease = vec3(0.05 * s(1.9, 0.5), 0.04 * s(1.4, 2.0), 0.05 * s(2.1, 1.0));
    match w {
        // le marionette: un dito e poi l'altro, il polso dondola
        Wonder::Hand => (slow + vec3(0.0, 0.014 * s(3.1, 0.0), 0.0), ease + vec3(0.0, 0.0, 0.16 * s(3.1, 1.2))),
        // il tizzone rimbalza sul palmo
        Wonder::Star => (slow + Vec3::Y * 0.016 * s(4.6, 0.0).abs(), ease),
        Wonder::Pillar => (slow + Vec3::X * 0.012 * s(3.0, 0.0), ease * 0.6),
        // si fa girare il liquido senza versarlo
        Wonder::Spill => (vec3(0.018 * s(3.4, 0.0), 0.006 * s(1.7, 0.0), 0.018 * (now * 3.4).cos()), vec3(0.12 * (now * 3.4).cos(), 0.0, 0.12 * s(3.4, 0.0))),
        // la luce spinge per uscire
        Wonder::Ray => (vec3(-0.010 * s(2.6, 0.0).max(0.0) - 0.0016 * (now * 57.0).sin(), 0.006 * (now * 1.8).sin(), 0.0), Vec3::ZERO),
        Wonder::Rubble => (vec3(0.0, 0.012 * s(1.5, 0.0) + 0.002 * (now * 39.0).sin(), 0.0), ease * 0.7),
        Wonder::Wire => (vec3(-0.026 * (now * 2.2).sin(), 0.008 * s(3.7, 0.0), 0.0) + Vec3::Y * 0.0018 * (now * 71.0).sin(), ease * 0.6),
        // il corvo pesa, e ogni tanto si aggiusta
        Wonder::Crows => {
            let hop = ((now * 1.1).sin() * 4.0 - 3.0).max(0.0);
            (slow - Vec3::Y * 0.022 * hop * (now * 13.0).sin().abs(), ease + vec3(0.10 * hop, 0.0, 0.0))
        }
        Wonder::Locusts => (slow, ease + vec3(0.0, 0.0, 0.10 * s(1.1, 0.0))),
        Wonder::Wall => (vec3(0.0018 * (now * 47.0).sin() * (now * 1.9).sin().max(0.0), 0.006 * (now * 1.6).sin(), 0.0), Vec3::ZERO),
        Wonder::Circle => (vec3(0.022 * (now * 5.2).sin(), 0.022 * (now * 5.2).cos(), 0.0), Vec3::ZERO),
        Wonder::Shield => (slow * 0.5 + vec3(0.0014 * (now * 53.0).sin(), 0.0, 0.0), Vec3::ZERO),
        Wonder::Blood => (slow + Vec3::splat(0.0015) * (now * 44.0).sin(), ease + vec3(0.0, 0.0, 0.12 * s(1.6, 0.0))),
        Wonder::Organ => (slow + vec3(0.020 * (now * 1.3).sin(), 0.0, 0.0), ease * 0.6),
        // i cavalli tirano, le mani tengono
        Wonder::Chariot => (vec3(0.0, 0.010 * s(7.0, side * 1.6), -0.026 * s(3.5, side * 1.6).max(0.0)), vec3(-0.10 * s(7.0, side * 1.6), 0.0, 0.0)),
        Wonder::Swap => (vec3(0.014 * (now * 2.4 + side * 1.6).cos(), 0.018 * (now * 2.4 + side * 1.6).sin(), 0.0), ease),
        Wonder::Rush => (vec3(0.0, 0.005 * (now * 23.0).sin(), 0.0), vec3(0.03 * (now * 19.0).sin(), 0.0, 0.0)),
        _ => (slow, ease),
    }
}
/// Quanto ci mette a tornare all'arma dopo la fine del gesto.
const BACK: f32 = 0.34;

/// Una mano in un istante: dov'è il palmo, com'è girato il polso, come stanno le dita. Scritta per la sinistra.
type Put = (Vec3, Quat, Grasp);
fn whole(m: Mit) -> Put {
    (m.at, m.wrist(-1.0).rotation, m.grasp)
}
/// Quanto corre la mano passando per la posa `k`: ci passa senza fermarsi se la strada continua, e ogni asse gira quando gli
/// tocca, così il palmo fa una curva e non uno spigolo.
fn pace(keys: &[Key], k: usize, of: &impl Fn(&Key) -> Vec3) -> Vec3 {
    if k == 0 || k + 1 >= keys.len() || keys[k].hit {
        return Vec3::ZERO;
    }
    let (a, b, c) = (&keys[k - 1], &keys[k], &keys[k + 1]);
    let (h, g) = (b.t - a.t, c.t - b.t);
    let (d, e) = ((of(b) - of(a)) / h, (of(c) - of(b)) / g);
    let mean = |d: f32, e: f32| if d * e <= 0.0 { 0.0 } else { 3.0 * (h + g) / ((2.0 * g + h) / d + (g + 2.0 * h) / e) };
    vec3(mean(d.x, e.x), mean(d.y, e.y), mean(d.z, e.z))
}
/// La posa di un gesto all'istante `t`: la sinistra, e la destra se fa altro.
fn along(keys: &[Key], t: f32) -> (Put, Put) {
    let k = keys.iter().rposition(|k| k.t <= t).unwrap_or(0);
    let a = &keys[k];
    let sides: [fn(&Key) -> Mit; 2] = [|k| k.l, |k| k.r.unwrap_or(k.l)];
    let [l, r] = sides.map(|side| {
        let Some(b) = keys.get(k + 1) else { return whole(side(a)) };
        let h = b.t - a.t;
        let u = ((t - a.t) / h).clamp(0.0, 1.0);
        let of = |k: &Key| side(k).at;
        let (p, q) = (of(a), of(b));
        let (m, n) = (pace(keys, k, &of) * h, if b.hit { (q - p) * 2.2 } else { pace(keys, k + 1, &of) * h });
        let (u2, u3) = (u * u, u * u * u);
        let at = p * (2.0 * u3 - 3.0 * u2 + 1.0) + m * (u3 - 2.0 * u2 + u) + q * (3.0 * u2 - 2.0 * u3) + n * (u3 - u2);
        let (a, c) = (whole(side(a)), whole(side(b)));
        let w = if b.hit { u.powf(1.6) } else { u * 0.45 + soft(u) * 0.55 };
        (at, a.1.slerp(c.1, w), a.2.to(c.2, w))
    });
    (l, r)
}
fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Lo specchio di un giro: la destra fa ciò che fa la sinistra.
fn flip(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// Ciò che serve sapere in un fotogramma.
pub struct Cue<'a> {
    pub dt: f32,
    pub now: f32,
    /// Si vede con questi occhi: se no le mani stanno giù, e al ritorno risalgono.
    pub on: bool,
    pub pitch: f32,
    pub yaw: f32,
    /// Quanto è in mira, 0..1.
    pub aim: f32,
    pub p: &'a Player,
    /// La posa del corpo intero: ne vengono l'arma in mano, i suoi pezzi, il passo, il peso.
    pub pose: &'a Pose,
    /// Il pelo da accarezzare, e da che parte è fuori, nello spazio di chi guarda.
    pub pet: Option<(Vec3, Vec3)>,
    /// A che punto è la garza, 0..1.
    pub mend: Option<f32>,
}
/// Quanti punti ricorda la scia di un dito.
pub const TRAIL: usize = 10;
/// Il miracolo fra le mani: quale, quanto è nato (0..1), da quanto è partito, e se c'è Grazia per lanciarlo.
#[derive(Clone)]
pub struct Charm {
    pub wonder: Wonder,
    pub grown: f32,
    pub gone: Option<f32>,
    pub hot: bool,
    pub now: f32,
    /// Dov'era la punta delle dita della sinistra nei fotogrammi passati, da adesso all'indietro.
    pub trail: [Option<Vec3>; TRAIL],
    /// Ciò che il dito ha disegnato da quando il gesto è partito: l'istante e il punto.
    pub ink: Vec<(f32, Vec3)>,
}
/// Un giro che insegue `goal` come una molla: passa oltre e torna.
fn swivel(q: &mut Quat, v: &mut Vec3, goal: Quat, stiff: f32, brake: f32, dt: f32) {
    let n = (dt / 0.008).ceil().max(1.0);
    let h = dt / n;
    for _ in 0..n as i32 {
        let off = goal * q.inverse();
        let off = if off.w < 0.0 { -off } else { off }.to_scaled_axis();
        *v += (off * stiff - *v * brake) * h;
        *q = (Quat::from_scaled_axis(*v * h) * *q).normalize();
    }
}
/// Dove sta tutto, nello spazio di chi guarda. 0 = destra, 1 = sinistra.
#[derive(Clone, Default)]
pub struct Sight {
    pub gun: Transform,
    pub upper: [Transform; 2],
    pub fore: [Transform; 2],
    pub hand: [Transform; 2],
    /// Ogni pezzo delle due mani, già al suo posto.
    pub bits: [[Transform; mitt::BITS]; 2],
    /// La punta di ogni dito, dall'indice al mignolo e poi il pollice.
    pub tips: [[Vec3; 5]; 2],
    /// Ciò che le mani tengono: vedi `charm.rs`.
    pub charm: Option<Charm>,
    /// Quanto le mani sono accese: il palmo di ognuna.
    pub glow: [f32; 2],
    /// Come si muove lo sguardo coi passi e coi colpi: giù, di lato; poi giro, alzata, inclinazione. Il raggio di mira non lo sa.
    pub sway: Vec3,
    pub tilt: Vec3,
    /// Le fasce già avvolte sul pugno sinistro, e se il rotolo è in mano.
    pub bands: f32,
    pub roll: bool,
    /// Il pezzo di garza teso fra il pugno e il rotolo.
    pub strip: Option<Transform>,
}

/// Il manico del Raschiatoio: il punto a metà fra le due mani, e verso dove punta.
#[derive(Clone, Copy, Default)]
struct Shaft {
    at: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
}
impl Shaft {
    fn to(self, b: Shaft, k: f32) -> Shaft {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Shaft { at: self.at.lerp(b.at, k), yaw: m(self.yaw, b.yaw), pitch: m(self.pitch, b.pitch), roll: m(self.roll, b.roll) }
    }
    /// Col filo della lama su `edge`.
    fn onto(at: Vec3, edge: Vec3, roll: f32) -> Shaft {
        let d = edge - at;
        Shaft { at, yaw: (-d.x).atan2(-d.z), pitch: d.y.atan2(d.xz().length()), roll }
    }
    fn gun(self) -> Transform {
        let q = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, self.roll);
        Transform::from_translation(self.at + q * vec3(0.0, 0.0, -MID)).with_rotation(q)
    }
}
/// A che punto del manico è la metà fra le due mani.
const MID: f32 = 0.09;


/// Ciò che ricorda da un fotogramma all'altro.
#[derive(Default)]
pub struct Own {
    up: f32,
    run: f32,
    /// Quanto l'arma è via dal quadro: torna su con uno slancio e si assesta.
    away: Spring<f32>,
    /// Il miracolo scelto e da quanto lo si regge.
    held: (Option<Wonder>, f32),
    /// Quanto gira ogni polso, in radianti al secondo.
    spin: [Vec3; 2],
    flap: [f32; 2],
    /// Quanti colpi dello sguardo di questo gesto sono già andati.
    jolts: usize,
    ink: Vec<(f32, Vec3)>,
    /// Dove sta l'arma, che arriva dopo la sua posa: e la fatica di una raffica lunga.
    carry: Option<(Spring<Vec3>, Quat, Vec3)>,
    strain: Spring<f32>,
    /// Sta spruzzando, e quanti colpi aveva già dato il Martello.
    spraying: bool,
    blows: u32,
    beat: usize,
    /// Da quanto non si fa niente, e a che punto era il gesto di chi aspetta.
    quiet: f32,
    was_bored: f32,
    was_stow: f32,
    /// Quanto ogni mano è staccata dall'arma, dove sta e com'è girata.
    free: [f32; 2],
    at: [Spring<Vec3>; 2],
    turn: [Option<Quat>; 2],
    grasp: [Grasp; 2],
    /// Dov'erano le mani un fotogramma fa.
    was: [Transform; 2],
    glow: [f32; 2],
    /// Il gesto in corso è stato interrotto da un'arma.
    cut: bool,
    /// Il Raschiatoio: cosa fa, da quanto, da dove è partito, dov'è.
    deed: tools::Deed,
    since: f32,
    from: Shaft,
    shaft: Option<Shaft>,
    nudge: Spring<Vec3>,
    lean: f32,
    band: f32,
    /// Il colpo dell'arma nelle mani: dove la spinge, come la gira (su, di lato, attorno alla canna).
    push: Spring<Vec3>,
    twist: Spring<Vec3>,
    fired: f32,
    count: u32,
    /// Il guanto sinistro di chi ne porta due: ha il suo peso.
    other: Option<(Spring<Vec3>, Quat, Vec3)>,
    /// Dov'era la sinistra nello spazio dell'arma, e quanto corre: chi si sposta apre le dita.
    slide: (Vec3, f32),
}

/// Quanto dura il gesto di chi aspetta.
const FIDGET: f32 = 4.2;
/// Le pose dell'arma mentre la si controlla, come in `tools::nurse`.
fn idle(arm: Arm, u: f32) -> Vec<([Vec3; 2], f32)> {
    let hill = |a: f32, b: f32, c: f32, d: f32| span(u, a, b) * (1.0 - span(u, c, d));
    if u <= 0.0 || u >= 1.0 {
        return vec![];
    }
    // la mano che tiene non sta mai ferma
    let slow = 0.10 * (u * 9.0).sin();
    match arm {
        Arm::Punch => vec![([vec3(0.14, -0.17, -0.58), vec3(0.95 + slow, 0.20, 0.30 + slow)], hill(0.0, 0.18, 0.40, 0.52)), ([vec3(0.20, -0.16, -0.60), vec3(-0.40 - slow, 0.42, -0.95 - slow)], hill(0.42, 0.58, 0.76, 0.90))],
        Arm::Boiler => vec![([vec3(0.24, -0.30, -0.92), vec3(0.34 + slow, 0.16, 0.16 + slow)], hill(0.0, 0.24, 0.70, 0.95))],
        _ => vec![],
    }
}

impl Own {
    /// Il Raschiatoio in prima persona. La lama deve passare davanti agli occhi nell'istante in cui taglia davvero.
    fn blade(&mut self, c: &Cue) -> Shaft {
        let k = &c.p.kit;
        let guard = Shaft { at: vec3(0.22, -0.375, -0.56), yaw: 0.24, pitch: 0.02, roll: -0.24 };
        let run = Shaft { at: vec3(0.22, -0.44, -0.46), yaw: 0.62, pitch: 0.62, roll: 0.35 };
        // dove tocca terra davanti ai piedi; guardando dritto sarebbe sotto il quadro, quindi non scende mai oltre `low`
        let floor = |ahead: f32, low: f32| {
            let g = Quat::from_rotation_x(-c.pitch) * vec3(0.0, -1.60, -ahead);
            let a = g.y.atan2(-g.z).clamp(-low, low);
            let far = ahead.max(1.6);
            vec3(0.0, a.sin(), -a.cos()) * far
        };
        let deed = tools::Deed::of(k);
        if deed != self.deed {
            (self.deed, self.since, self.from) = (deed, 0.0, self.shaft.unwrap_or(guard));
        }
        self.since += c.dt;
        let want = match (&k.slam, &k.swing, &k.push) {
            (Some(s), ..) => {
                // alzata di lato: il braccio non deve passare davanti al bersaglio
                let up = Shaft { at: vec3(0.44, -0.20, -0.56), yaw: -0.25, pitch: 1.10, roll: 0.0 };
                let down = Shaft::onto(vec3(0.05, -0.42, -0.50), floor(1.95, 0.30), 0.0);
                let fall = ((s.t - HIT + 0.13) / 0.13).clamp(0.0, 1.0).powi(2);
                let mut o = up.to(down, fall);
                // rimbalza sul terreno e ci resta piantata
                o.pitch += 0.09 * span(s.t, HIT, HIT + 0.06) * (1.0 - span(s.t, HIT + 0.06, HIT + 0.26));
                o.to(guard, span(s.t, DONE - 0.30, DONE))
            }
            (_, Some(s), _) => {
                let right = Shaft { at: vec3(0.30, -0.22, -0.48), yaw: -0.80, pitch: 0.13, roll: -0.55 };
                let left = Shaft { at: vec3(-0.12, -0.24, -0.52), yaw: 0.76, pitch: -0.02, roll: -0.30 };
                let back = Shaft { at: left.at, yaw: 0.76, pitch: -0.02, roll: 0.50 };
                let away = Shaft { at: right.at, yaw: -0.80, pitch: 0.08, roll: 0.55 };
                let (a, b) = if s.side > 0.0 { (right, left) } else { (back, away) };
                let cut = s.beat().edge;
                if s.t < cut.0 {
                    a
                } else {
                    let u = ((s.t - cut.0) / (cut.1 - cut.0)).clamp(0.0, 1.0);
                    let mut o = a.to(b, u);
                    // il manico passa vicino al corpo: a metà del giro le mani si stendono
                    o.at += vec3(0.0, -0.04, -0.16) * (u * std::f32::consts::PI).sin();
                    // il peso la porta oltre, poi rientra
                    let past = (s.t - cut.1).max(0.0);
                    let over = (1.0 - (-past / 0.045).exp()) * (1.0 - 0.7 * span(past, 0.06, 0.21));
                    o.yaw += (b.yaw - a.yaw) * 0.09 * over;
                    o.pitch -= 0.03 * over;
                    o
                }
            }
            (.., Some(p)) => {
                let burst = span(p.since, 0.0, 0.05) * (1.0 - span(p.since, 0.10, 0.34));
                let shiver = vec3((c.now * 61.0).sin(), (c.now * 47.0).sin(), 0.0) * 0.006;
                let at = vec3(0.04, -0.44 + 0.03 * burst, -0.46 - 0.12 * burst) + shiver;
                Shaft::onto(at, floor(plow::BLADE_AT + 0.45 + 0.15 * burst, 0.33) + shiver * 2.0, 0.0)
                    .to(guard, span(p.t, plow::LONG - 0.10, plow::LONG))
            }
            _ => {
                let mut o = guard.to(run, soft(self.run));
                // chi aspetta si porta il filo davanti agli occhi, lo guarda, e lo scrolla dallo sporco
                let u = self.was_bored;
                let look = Shaft { at: vec3(0.14, -0.40, -0.42), yaw: 0.10, pitch: 0.30, roll: 0.75 };
                o = o.to(look, span(u, 0.0, 0.25) * (1.0 - span(u, 0.62, 0.72)));
                let knock = span(u, 0.62, 0.72) * (1.0 - span(u, 0.78, 1.0));
                o = o.to(Shaft { at: vec3(0.20, -0.42, -0.52), yaw: 0.20, pitch: -0.10, roll: 0.0 }, knock);
                o.at.x += 0.012 * (c.now * 48.0).sin() * knock * (1.0 - span(u, 0.72, 0.84));
                o.pitch += c.pitch * 0.06;
                o
            }
        };
        let u = span(self.since, 0.0, deed.time());
        // in una raffica la lama è già dalla parte giusta: riparte da lì
        let o = self.from.to(want, u);
        self.shaft = Some(o);
        o
    }

    pub fn see(&mut self, c: &Cue) -> Sight {
        let (p, dt, k) = (c.p, c.dt.clamp(1e-4, 0.05), &c.p.kit);
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let toward = |x: &mut f32, on: bool, up: f32, down: f32| *x += (on as i32 as f32 - *x) * ease(if on { up } else { down });
        let shown = c.pose.shown;
        let blade = shown == Arm::Scraper;
        toward(&mut self.up, c.on, 9.0, 60.0);
        let work = p.since_shot < 0.30 || k.reload > 0.0 || k.swing.is_some() || k.push.is_some() || k.slam.is_some() || p.aim;
        let speed = p.vel.with_y(0.0).length();
        let sprint = speed > (crate::sim::WALK + crate::sim::RUN) * 0.5 && !work && p.grounded;
        toward(&mut self.run, sprint, 6.5, 9.0);
        let run = self.run;

        // ---- le mani libere
        let open = p.halo.open.is_some();
        let cast = p.halo.last.map(|(k, t)| (p.halo.at(k), t));
        // con l'aureola ancora aperta il gesto si vede solo per chi ci resta dentro apposta, come il Muro
        let cast = cast.filter(|(w, _)| !open || w.stays() && *w == p.halo.chosen()).map(|(w, t)| (gesture(w), t, w));
        let cast = cast.filter(|(g, t, _)| *t < g.end + if open { 0.0 } else { BACK });
        let ready = open && cast.is_none();
        if cast.is_none() {
            self.cut = false;
        }
        // chi torna a usare l'arma ha fretta: il gesto finisce lì
        self.cut |= work && cast.as_ref().is_some_and(|(_, t, _)| *t > 0.12);
        let cast = cast.filter(|_| !self.cut);
        let mend = c.mend;
        // dove vuole andare ogni mano, se non sta sull'arma
        let mut want: [Option<Put>; 2] = [None; 2];
        let mut jolt = Vec3::ZERO;
        let mut lit = [0.0f32; 2];
        let mirror = |o: Put| (o.0 * vec3(-1.0, 1.0, 1.0), flip(o.1), o.2);
        // respirano, ognuna per conto suo
        let hover = |n: f32| vec3((c.now * 1.9 + n).sin() * 0.006, (c.now * 2.6 + n * 1.7).sin() * 0.008, 0.0);
        let mut charm = None;
        if ready {
            let w = p.halo.chosen();
            if self.held.0 != Some(w) {
                self.held = (Some(w), 0.0);
            }
            self.held.1 += dt;
            let (g, t) = (gesture(w), self.held.1);
            let long = g.call.last().map_or(0.0, |k| k.t);
            // nascendo segue le pose di `call`; poi regge la prima di `keys`, e respira
            let (o, other) = if t < long { along(&g.call, t) } else { along(&g.keys, 0.0) };
            let much = 1.5 * span(t, long * 0.6, long + 0.25);
            want = [other, o].map(Some);
            for (n, o) in want.iter_mut().flatten().enumerate() {
                let (by, turn) = live(w, c.now, 1.0 - n as f32);
                o.0 += by * much;
                o.1 = Quat::from_scaled_axis(turn * much) * o.1;
            }
            want[0] = want[0].map(mirror);
            let hot = if p.halo.ready(p.halo.pick) { 0.55 } else { 0.12 };
            lit = [if g.both { hot } else { 0.0 }, hot].map(|h| h * span(t, 0.10, long));
            if !g.both {
                want[0] = None;
            }
            charm = Some(Charm { wonder: w, grown: (t / long).min(1.0), gone: None, hot: p.halo.ready(p.halo.pick), now: c.now, trail: [None; TRAIL], ink: vec![] });
        } else if let Some((g, t, w)) = &cast {
            // la destra arriva un battito dopo: due mani identiche sono una macchina. Ma dove si toccano devono toccarsi
            let (o, mut other) = along(&g.keys, *t);
            let late = 0.030 * ((other.0.x.abs() - 0.12) / 0.15).clamp(0.0, 1.0);
            if late > 0.0 {
                other = along(&g.keys, (*t - late).max(0.0)).1;
            }
            let on = *t < g.end;
            want[1] = on.then_some(o);
            want[0] = (on && g.both).then(|| mirror(other));
            let hot = 1.0 - span(*t, 0.10, g.end);
            lit = [if g.both { hot } else { 0.0 }, hot];
            while g.jolts.get(self.jolts).is_some_and(|j| *t >= j.0) {
                let b = g.jolts[self.jolts].1;
                jolt += vec3(b.y, b.x, b.z) * 22.0;
                self.jolts += 1;
            }
            let trail = std::array::from_fn(|k| {
                let was = *t - k as f32 * 0.016;
                (was > 0.0 && on).then(|| along(&g.keys, was).0)
            });
            charm = on.then(|| Charm { wonder: *w, grown: 1.0, gone: Some(*t), hot: true, now: c.now, trail: trail.map(|t| t.map(|t| t.0 + t.1 * (PALM + vec3(0.0, -0.165, 0.0)))), ink: std::mem::take(&mut self.ink) });
        }
        if charm.as_ref().is_none_or(|c| c.gone.is_none()) {
            self.ink.clear();
        }
        if !ready {
            self.held = (None, 0.0);
        }
        if cast.is_none() {
            self.jolts = 0;
        }
        match p.leap {
            // in cielo le braccia si aprono a reggersi sull'aria; giù, i pugni avanti
            Some(Leap::Perch { .. }) => {
                let o = whole(mit(vec3(-0.46, -0.30, -0.62), vec3(-0.45, 0.10, -1.0), vec3(0.1, -1.0, -0.3), WIDE.play(0.8)));
                want = [Some(mirror(o)), Some(o)];
                for (n, w) in want.iter_mut().flatten().enumerate() {
                    w.0 += hover(n as f32 * 2.0) * 2.5;
                }
                lit = [0.4; 2];
            }
            Some(Leap::Plunge { .. }) => {
                let o = whole(mit(vec3(-0.15, -0.20, -0.86), vec3(0.10, 0.10, -1.0), vec3(0.3, -1.0, 0.0), FIST));
                want = [Some(mirror(o)), Some(o)];
                lit = [1.0; 2];
            }
            _ => {}
        }
        if let Some((fur, up)) = c.pet {
            let tips = vec3(0.12, -0.10, -1.0);
            let up = up.normalize_or(Vec3::Y);
            want[1] = Some(whole(mit(fur + up * 0.055, tips - up * tips.dot(up), -up, LOOSE.play(0.9))));
        }
        // la garza: il braccio sinistro di traverso davanti, la destra gli gira attorno col rotolo
        toward(&mut self.band, mend.is_some(), 9.0, 7.0);
        let (mut bands, mut strip) = (0.0, None);
        if let Some(u) = mend {
            let wind = ((u - 0.12) / 0.70).clamp(0.0, 1.0);
            bands = wind * BANDS as f32;
            // alla fine tira forte il nodo
            let tug = span(u, 0.84, 0.89) * (1.0 - span(u, 0.93, 1.0));
            let a = wind * TURNS * TAU;
            // il pugno segue appena la mano che gli gira attorno
            let arm = mit(vec3(0.05, -0.115, -0.60) + vec3(0.0, a.cos(), 0.6 * a.sin()) * 0.007 - vec3(0.03, 0.0, 0.0) * tug, vec3(1.0, 0.36, -0.22), vec3(0.0, -0.2, 1.0), GRIP);
            let w = arm.wrist(-1.0);
            // dal polso alle nocche
            let axis = (arm.at - w.translation).normalize();
            let mid = w.translation + axis * (0.13 * wind - 0.01);
            let x = axis.cross(Vec3::Z).normalize();
            let around = x * a.cos() + axis.cross(x) * a.sin();
            let at = mid + around * 0.195 + axis * 0.05 + vec3(0.17, 0.03, 0.05) * tug;
            // la mano del rotolo sta dalla parte delle nocche, e guarda sempre il pugno
            let m = vec3(-1.0, 1.0, 1.0);
            let hold = mit(at * m, vec3(0.95, 0.10, -0.40), -around * m, GRIP);
            strip = (0.03..0.90).contains(&u).then(|| {
                let from = mid + around * 0.092;
                let y = (at - from).normalize_or(Vec3::Y);
                let z = around.cross(y).normalize_or(Vec3::X);
                Transform { translation: from, rotation: Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)), scale: vec3(1.0, at.distance(from), 1.0) }
            });
            want = [Some(mirror(whole(hold))), Some(whole(arm))];
            lit = [0.0, 0.35 * wind];
        }
        let busy = want[0].is_some();
        // mentre la sinistra chiama da sola, la destra regge l'arma un poco più in basso
        let aside = want[1].is_some() && !busy;
        let (goal, stiff, brake) = if busy { (1.0, 260.0, 30.0) } else if self.cut || work { (0.0, 620.0, 42.0) } else { (if aside { 0.14 } else { 0.0 }, 150.0, 15.0) };
        let away = self.away.to(goal, stiff, brake, dt);

        // ---- l'arma
        let calm = !work && !open && cast.is_none() && mend.is_none() && c.pet.is_none() && p.leap.is_none() && c.aim < 0.01 && p.vel.length() < 0.3 && c.pose.stow < 0.01;
        self.quiet = if calm { self.quiet + dt } else { 0.0 };
        // ogni tanto, da fermi
        let bored = ((self.quiet - 4.5).rem_euclid(11.0) / FIDGET).min(1.0) * (self.quiet > 4.5) as i32 as f32;
        if shown == Arm::Boiler {
            for t in [0.42, 0.54] {
                if self.was_bored < t && bored >= t {
                    self.twist.v += vec3(-1.1, 0.8, 1.2);
                }
            }
        } else if self.was_bored < 0.80 && bored >= 0.80 {
            self.twist.v += vec3(2.2, 0.0, 3.0);
        }
        self.was_bored = bored;
        let (heft, lag) = c.pose.heft;
        let (phase, go) = c.pose.walk;
        let turn = phase * TAU;
        let kick = c.pose.kick;
        let moves = &c.pose.moves;
        let aim = soft(c.aim);
        let much = 1.0 - 0.75 * aim;
        let stow = c.pose.stow.max(away.max(0.0)).max(1.0 - soft(self.up));
        // di corsa l'arma dondola con le spalle, camminando appena
        let bob = vec3(turn.sin() * (0.016 + 0.040 * run), -(turn * 2.0).cos() * (0.011 + 0.020 * run), 0.0) * go * much;
        let breath = vec3(0.0, (c.now * 1.35).sin() * 0.004, 0.0) * much;
        let float = if p.grounded { 0.0 } else { (p.vel.y * -0.012).clamp(-0.05, 0.07) };
        let set = |at: Vec3, yaw: f32, pitch: f32, roll: f32| Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll));
        let mut gun = if blade {
            self.blade(c).gun()
        } else {
            (self.shaft, self.deed) = (None, tools::Deed::Guard);
            let fists = (shown == Arm::Founder).then(|| brandish::fists(k, p.since_shot, c.now));
            let (hip, sight, low) = match shown {
                _ if shown.nth().is_some() => {
                    let [a, b, c] = brandish::poses(shown).unwrap().map(|p| set(p[0], p[1].x, p[1].y, p[1].z));
                    fists.map_or((a, b, c), |f| (f[0], f[0], c))
                }
                // il mirino sopra la canna arriva sul punto che si guarda
                Arm::Punch => (set(vec3(0.225, -0.225, -0.70), 0.060, 0.035, 0.09), set(vec3(0.0, -0.126, -0.70), 0.0, 0.0, 0.0), set(vec3(0.22, -0.36, -0.62), 0.50, 0.55, 0.20)),
                _ => (set(vec3(0.31, -0.355, -0.84), 0.085, 0.045, -0.06), set(vec3(0.21, -0.36, -0.86), 0.022, 0.015, 0.0), set(vec3(0.24, -0.48, -0.70), 0.75, -0.12, 0.22)),
            };
            let up = blend(hip, sight, aim * (1.0 - moves.look));
            let mut g = blend(up, low, soft(run));
            // ferma da un po', la si controlla: la Caldaia si gira col quadrante verso chi guarda, il Punzone da un lato e dall'altro
            for (pose, much) in idle(shown, bored) {
                g = blend(g, set(pose[0], pose[1].x, pose[1].y, pose[1].z), much);
            }
            // la ricarica si fa in faccia a chi guarda, e ogni suo tempo ha la sua posa
            let timed = if shown.nth().is_some() { brandish::nurse(shown, k, p.since_shot, c.now) } else { tools::nurse(shown, k) };
            for (pose, much) in timed {
                g = blend(g, set(pose[0], pose[1].x, pose[1].y, pose[1].z), much);
            }
            // ha una massa: ci arriva dopo, passa oltre di poco, e si assesta. In mira no, o non si colpirebbe niente
            let g = g * moves.gun;
            let (at, turn, spin) = self.carry.get_or_insert((Spring { x: g.translation, v: Vec3::ZERO }, g.rotation, Vec3::ZERO));
            let (w, z) = brandish::heft(shown).unwrap_or(if shown == Arm::Punch { (17.0, 0.62) } else { (14.0, 0.66) });
            let (w, z) = (w + 35.0 * aim, z + 0.3 * aim);
            at.to(g.translation, w * w, 2.0 * w * z, dt);
            swivel(turn, spin, g.rotation, w * w, 2.0 * w * z, dt);
            if let Some([_, l]) = fists {
                // di corsa i pugni pompano coi passi
                let l = blend(l, set(vec3(-0.30, -0.38, -0.42), -0.45, 0.50, 0.50), soft(run));
                let (at, turn, spin) = self.other.get_or_insert((Spring { x: l.translation, v: Vec3::ZERO }, l.rotation, Vec3::ZERO));
                at.to(l.translation, w * w, 2.0 * w * z, dt);
                swivel(turn, spin, l.rotation, w * w, 2.0 * w * z, dt);
            } else {
                self.other = None;
            }
            Transform::from_translation(at.x).with_rotation(*turn)
        };
        if blade {
            self.carry = None;
        }
        // i tempi della ricarica si sentono nelle mani: un colpo per ogni pezzo che batte
        let beats = tools::beats(shown, k);
        if self.beat < beats.len() && beats.len() > 0 {
            for (lift, back, jar) in &beats[self.beat..] {
                self.twist.v += vec3(*lift, 0.0, lift * 0.4);
                self.push.v += vec3(0.0, -0.3 * back.abs(), *back);
                jolt += vec3(*jar, 0.0, jar * 0.35) * 22.0;
            }
        }
        self.beat = beats.len();
        let jerk = if blade || matches!(shown, Arm::Jack | Arm::Founder) { 0.0 } else { kick };
        // ---- il rinculo: un calcio secco indietro e in alto, ogni volta un po' diverso, che le braccia riportano giù
        let struck = p.since_shot < self.fired;
        if struck && !blade {
            self.count = self.count.wrapping_add(1);
            let odd = ((self.count as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0;
            let calm = 1.0 - 0.45 * aim;
            let new = brandish::recoil(shown);
            self.strain.v += new.map_or(if shown == Arm::Punch { 0.9 } else { 9.0 * arms::cadence(k.press) }, |r| r.3);
            let (back, lift, roll) = new.map_or(if shown == Arm::Punch { (3.0, 8.6, 3.2) } else { (1.5, 1.7, 1.1) }, |r| (r.0, r.1, r.2));
            self.push.v += vec3(0.16 * odd, 0.10, 1.0) * back * calm;
            self.twist.v += vec3(lift, odd * lift * if shown == Arm::Punch { 0.18 } else { 0.40 }, (0.45 + 0.75 * odd) * roll) * calm;
        }
        self.fired = p.since_shot;
        let (firm, damp) = if shown == Arm::Punch { (120.0, 15.5) } else { (130.0, 17.0) };
        // sotto una raffica l'arma sale e viene addosso; quando si smette ricade col suo peso
        let strain = self.strain.to(0.0, 20.0, 6.5, dt).clamp(-0.25, 1.0) * (1.0 - 0.7 * aim);
        let push = self.push.to(Vec3::ZERO, firm * 1.3, damp * 1.2, dt).clamp(vec3(-0.05, -0.05, -0.05), vec3(0.05, 0.06, 0.20));
        let twist = self.twist.to(Vec3::ZERO, firm, damp, dt).clamp(Vec3::splat(-0.35), Vec3::splat(0.75));
        gun.translation += vec3(-0.012, 0.050, 0.055) * strain;
        // la Caldaia a raffica scappa: le braccia la inseguono, sempre un po' in ritardo
        let spool = c.pose.spool;
        // chi spruzza regge una lancia antincendio: parte con una spinta, tira di qua e di là, e quando chiude cade in avanti
        let hose: f32 = match shown { Arm::Seraph => 0.55, Arm::Mixer => 1.0, _ => 0.0 };
        if hose > 0.0 {
            if spool.run > 0.0 && !self.spraying {
                self.push.v += vec3(0.0, 0.35, 1.9) * hose.max(0.8);
                self.twist.v += vec3(3.4, -0.9, 2.2);
            } else if spool.run == 0.0 && self.spraying {
                self.push.v += vec3(0.0, -0.45, -1.0);
                self.twist.v += vec3(-2.6, 0.5, -1.4);
            }
        }
        self.spraying = spool.run > 0.0;
        // il Martello: ogni colpo rimbalza nelle braccia, un po' di qua e un po' di là
        if shown == Arm::Jack && k.rack.blows > self.blows {
            let odd = if k.rack.blows % 2 == 0 { 1.0 } else { -1.0 };
            self.push.v += vec3(0.10 * odd, 0.50, 0.75);
            self.twist.v += vec3(0.9, 0.35 * odd, 0.9 * odd);
        }
        // i pugni li tira tutto il corpo: lo sguardo ruota con la spalla che va
        if shown == Arm::Founder && struck {
            jolt += match k.rack.blows {
                2 => vec3(-0.05, -0.20, -0.30),
                4 => vec3(0.60, 0.08, 0.24),
                5 => vec3(-0.22, 0.0, 0.0),
                _ => vec3(-0.05, 0.20, 0.30),
            };
        }
        self.blows = k.rack.blows;
        let fight = if shown == Arm::Boiler { strain.max(0.0) } else { hose * spool.warm * (1.0 - 0.6 * aim) };
        let buzz = vec3((c.now * 91.0).sin(), (c.now * 103.0).cos(), (c.now * 77.0).sin()) * 0.0022 * hose * spool.warm;
        gun.translation += buzz + vec3(0.0, 0.012, 0.030) * hose * spool.warm;
        if shown == Arm::Mixer {
            // spruzzando la si abbassa contro il fianco: il tamburo copriva proprio il getto
            gun.translation += vec3(0.035, -0.085, 0.0) * spool.warm * (1.0 - aim);
        }
        let stray = vec3((c.now * 2.9).sin() + 0.5 * (c.now * 4.7).sin(), (c.now * 3.7).cos() + 0.4 * (c.now * 6.1).sin(), 0.0);
        gun.translation += stray * vec3(0.026, 0.018, 0.0) * fight;
        gun.rotation = Quat::from_euler(EulerRot::YXZ, stray.x * -0.050 * fight, stray.y * 0.030 * fight, stray.x * 0.060 * fight) * gun.rotation;
        gun.translation += bob + breath + vec3(0.0, float + heft.y * 0.9, heft.z * 0.5 + jerk * 0.045 * (1.0 - 0.4 * aim));
        gun.rotation = Quat::from_euler(EulerRot::YXZ, lag.x * 0.35 * much, jerk * 0.035 * (1.0 - 0.5 * aim) + heft.y * 0.7 + 0.055 * strain, lag.z * 0.5 + turn.sin() * (0.015 + 0.06 * run) * go) * gun.rotation;
        // gira attorno al calcio, non attorno alla sua metà: è la canna che si alza
        let palm = gun.transform_point(tools::grips(shown)[0].translation);
        let kicked = Quat::from_euler(EulerRot::YXZ, twist.y, twist.x, twist.z);
        gun = Transform::from_translation(palm + push).with_rotation(kicked) * Transform::from_translation(-palm) * gun;
        // chi la tira fuori la fa girare nel polso mentre sale
        gun.rotation *= Quat::from_rotation_z(-1.1 * soft(c.pose.stow) * (!blade) as i32 as f32);
        // arrivata in posa il suo peso la porta un poco oltre
        if self.was_stow > 0.12 && c.pose.stow <= 0.12 {
            self.push.v += vec3(0.0, 0.55, 0.10);
            self.twist.v += vec3(1.5, 0.0, 1.2);
        }
        self.was_stow = c.pose.stow;
        // via dal quadro: scende e si inclina
        // nel cambio scende quanto basta: di più, e il quadro resterebbe vuoto per metà del tempo
        let hidden = stow.max(1e-4);
        let deep = 0.75 - 0.33 * ((c.pose.stow / hidden).clamp(0.0, 1.0) * (c.pose.stow > 0.0) as i32 as f32);
        gun.translation += vec3(0.10, -deep, 0.10) * stow;
        gun.rotation = Quat::from_rotation_x(-0.9 * stow) * gun.rotation;

        // due colpetti d'unghia sul vetro del manometro
        if shown == Arm::Boiler && (0.16..0.68).contains(&bored) {
            let glass = gun.transform_point(tools::DIAL + vec3(-0.01, 0.0, 0.035));
            let tap = |t: f32| span(bored, t - 0.045, t) * (1.0 - span(bored, t, t + 0.06));
            let tips = vec3(0.90, 0.10, -0.42).normalize();
            let off = 0.055 * (1.0 - tap(0.42) - tap(0.54));
            want[1] = Some(whole(mit(glass - tips * (0.125 + off) + vec3(-0.01, 0.0, 0.0), tips, vec3(-0.15, 0.95, 0.10), POINT)));
        }

        // ---- le mani sull'arma
        let grip = tools::grips(shown);
        let play = tools::play(shown);
        let left = blend(grip[1], moves.left.0, moves.left.1);
        let hint = [vec3(0.46, -0.80, -0.12), vec3(-0.44, -0.80, -0.20)];
        let mut held = [gun * grip[0], gun * left];
        let belt = moves.belt * (1.0 - moves.left.1);
        held[1].translation = held[1].translation.lerp(vec3(-0.34, -0.78, -0.24), belt);
        if let Some((at, turn, _)) = &self.other {
            // va via dal quadro insieme all'altro
            let mut l = Transform::from_translation(at.x + bob * vec3(1.0, -0.6, 1.0) + breath).with_rotation(*turn);
            l.translation += vec3(-0.10, -deep, 0.10) * stow;
            held[1] = l * Transform::from_translation(vec3(0.42, 0.0, 0.0)) * grip[1];
        }
        let worn = brandish::worn(shown);
        let mut hand = [0, 1].map(|n| {
            // la mano gira sull'impugnatura finché il polso è dritto con l'avambraccio
            let d = held[n].rotation.inverse() * (hint[n] - held[n].translation);
            let a = (-d.x).atan2(d.y).clamp(-play[n], play[n]);
            let q = held[n].rotation * Quat::from_rotation_z(a);
            Transform::from_translation(held[n].translation - q * PALM).with_rotation(q)
        });

        // ---- le dita sull'arma: chi si sposta da una presa all'altra le apre, chi arriva le chiude; l'indice sta sul grilletto
        let there = gun.compute_affine().inverse().transform_point3(held[1].translation);
        let pace = (there.distance(self.slide.0) / dt).min(4.0);
        self.slide = (there, self.slide.1 + (pace - self.slide.1) * ease(26.0));
        let loose = ((self.slide.1 - 0.25) / 0.9).clamp(0.0, 1.0).max(belt);
        let mut hold = [GRIP, GRIP.to(CLAW, loose)];
        if moves.fed.is_some() {
            hold[1] = GRIP.to(PINCH, 0.45);
        }
        if shown == Arm::Jack || blade {
        } else {
            let pull = (1.0 - p.since_shot / 0.11).clamp(0.0, 1.0);
            // corre col dito fuori dal grilletto, come si deve
            let rest = Grasp { base: [0.36, 0.13, 0.13, 0.13], curl: [0.50, 1.0, 1.0, 1.0], ..GRIP };
            let safe = Grasp { base: [0.05, 0.13, 0.13, 0.13], curl: [0.06, 1.0, 1.0, 1.0], ..GRIP };
            hold[0] = rest.to(safe, soft(run).max(moves.look));
            hold[0].curl[0] += 0.34 * pull;
            // ferma da un po', la sinistra tamburella
            let bored = span(p.since_shot, 3.0, 4.0) * (1.0 - go) * (1.0 - aim) * ((c.now * 0.45).sin() * 6.0 - 4.6).clamp(0.0, 1.0);
            hold[1].play = 0.75 * bored;
        }

        // ---- le mani libere, addolcite
        for n in 0..2 {
            let side = 1.0 - 2.0 * n as f32;
            let on = want[n].is_some();
            let fresh = on && self.free[n] < 0.02;
            let was_free = self.free[n];
            let k = &mut self.free[n];
            // si stacca subito, ma parte da dove stringeva l'arma: è la molla a portarla via
            *k = if on { 1.0 } else { *k - *k * ease(if self.cut || work { 24.0 } else { 9.0 }) };
            if !on && *k < 0.01 {
                *k = 0.0;
            }
            // la mano che torna batte sull'arma, e l'arma lo sente
            if n == 1 && was_free > 0.12 && *k <= 0.12 && !blade {
                self.twist.v += vec3(-1.5, 0.5, 1.3);
                self.push.v += vec3(0.25, -0.45, -0.35);
            }
            let (at, q, grasp) = want[n].unwrap_or_else(|| {
                let d = if side > 0.0 { mirror(whole(DOWN)) } else { whole(DOWN) };
                (if self.free[n] > 0.0 { self.at[n].x } else { d.0 }, self.turn[n].unwrap_or(d.1), hold[n])
            });
            if fresh || self.free[n] == 0.0 {
                (self.at[n], self.turn[n]) = (Spring { x: self.was[n].transform_point(PALM), v: Vec3::ZERO }, Some(self.was[n].rotation));
            }
            // a prepararsi ci mette un attimo; chi chiama non aspetta
            let (stiff, brake) = if mend.is_some() { (650.0, 44.0) } else if ready { (520.0, 30.0) } else { (1300.0, 40.0) };
            self.at[n].to(at, stiff, brake, dt);
            // il polso si trascina dietro la mano: le punte restano indietro, e quando la mano si ferma ci arrivano di frusta
            let mut now = self.turn[n].unwrap_or(q);
            let haste = if mend.is_some() || c.pet.is_some() { Vec3::ZERO } else { self.at[n].v };
            let drag = ((q * Vec3::NEG_Y).cross(-haste) * 0.085).clamp_length_max(0.60);
            swivel(&mut now, &mut self.spin[n], Quat::from_scaled_axis(drag) * q, 1050.0, 36.0, dt);
            self.turn[n] = Some(now);
            // e le dita dietro al polso
            let face = now * vec3(-side, 0.0, 0.0);
            let flap = (haste.dot(face) * 0.10).clamp(-0.40, 0.40) * self.free[n];
            self.flap[n] = flap;
            // le dita arrivano dopo il polso, una alla volta
            self.grasp[n] = self.grasp[n].follow(grasp, if on && !ready { 30.0 } else { 20.0 }, dt);
            let walk = bob * 0.6 + breath + vec3(0.0, float + heft.y * 0.5, 0.0);
            let at = self.at[n].x + walk * if c.pet.is_some() { 0.0 } else { 1.0 };
            let mine = Transform::from_translation(at - now * PALM).with_rotation(now);
            hand[n] = blend(hand[n], mine, soft(self.free[n]));
            self.was[n] = hand[n];
            self.glow[n] += (lit[n] - self.glow[n]) * ease(if lit[n] > self.glow[n] { 20.0 } else { 6.0 });
        }
        let bits = [0, 1].map(|n| {
            let mut g = self.grasp[n].alive(c.now + n as f32 * 1.3);
            for f in 0..4 {
                let open = 1.0 - g.curl[f].min(1.0);
                g.base[f] -= self.flap[n] * open;
                g.curl[f] = (g.curl[f] - self.flap[n] * 0.35 * open).max(0.0);
            }
            let j = mitt::joints(&g, 1.0 - 2.0 * n as f32);
            j.map(|t| hand[n] * t)
        });

        let tips = [0, 1].map(|n| mitt::tips(&bits[n]));
        // dentro un guanto la mano nuda non si vede; la destra lo lascia quando fa un gesto
        let bits = [0, 1].map(|n| if worn[n] && (n == 1 || self.free[0] < 0.05) { bits[n].map(|t| t.with_scale(Vec3::ZERO)) } else { bits[n] });
        if let Some(c) = &mut charm
            && let Some(t) = c.gone
        {
            let tip = if c.wonder == Wonder::Stigmata { (tips[1][0] + tips[1][1]) * 0.5 } else { tips[1][0] };
            // appena oltre il dito, o ci entrerebbe dentro
            c.ink.push((t, tip * 1.03));
            self.ink.clone_from(&c.ink);
        }

        // ---- le braccia: la spalla sta fuori dal quadro, e si sporge quanto serve
        let mut bones = [(Transform::IDENTITY, Transform::IDENTITY); 2];
        for n in 0..2 {
            let side = 1.0 - 2.0 * n as f32;
            let wrist = hand[n].translation;
            let home = vec3(0.40 * side, -0.46, 0.16);
            let far = wrist - home;
            let from = wrist - far.normalize_or(Vec3::NEG_Z) * far.length().clamp(0.30, (ARM.0 + ARM.1) * 0.965);
            bones[n] = reach(from, wrist, vec3(0.55 * side, -1.0, 0.25), ARM, 1.0);
        }

        // ---- lo sguardo: pesa quanto il corpo
        let swing = k.swing.as_ref().map_or(0.0, |s| s.side * span(s.t, 0.05, 0.16) * (1.0 - span(s.t, 0.18, 0.34)));
        let fall = k.slam.as_ref().map_or(0.0, |s| 0.030 * span(s.t, 0.06, 0.34) * (1.0 - span(s.t, HIT - 0.08, HIT)) - 0.050 * span(s.t, HIT - 0.05, HIT + 0.02) * (1.0 - span(s.t, HIT + 0.06, HIT + 0.30)));
        self.nudge.v += jolt;
        let nudge = self.nudge.to(Vec3::ZERO, 260.0, 24.0, dt);
        let strafe = p.vel.dot(Quat::from_rotation_y(c.yaw) * Vec3::X) / crate::sim::RUN;
        self.lean += (-strafe.clamp(-1.0, 1.0) * 0.012 - self.lean) * ease(6.0);
        let step = vec3(turn.sin() * (0.008 + 0.014 * run), -(turn * 2.0).cos() * (0.010 + 0.022 * run), 0.0) * go * much;

        Sight {
            gun,
            upper: bones.map(|b| b.0),
            fore: bones.map(|b| b.1),
            tips,
            hand,
            bits,
            charm,
            glow: self.glow,
            sway: step,
            tilt: vec3(swing * 0.022, swing.abs() * -0.006 + fall, swing * 0.030 + self.lean + turn.sin() * 0.005 * run * go) + nudge * vec3(1.0, 1.0, 1.0),
            bands,
            roll: mend.is_some_and(|u| u < 0.90),
            strip,
        }
    }
}

/// Una fascia di garza attorno al pugno, nello spazio della mano, dal polso alle nocche: storta quanto basta.
pub fn band(k: usize) -> bevy::mesh::Mesh {
    use crate::sim::voxel::mat;
    use bevy::math::vec2;
    let mut s = super::smith::Smith::default();
    let (y, r) = [(0.014, 0.080), (-0.012, 0.092), (-0.036, 0.099), (-0.060, 0.102), (-0.084, 0.101), (-0.108, 0.098), (-0.130, 0.095)][k];
    let slant = [0.12, -0.10, 0.16, -0.06, 0.10, -0.14, 0.08][k];
    let t = Transform { translation: vec3(-0.010, y, -0.003), rotation: Quat::from_rotation_z(slant) * Quat::from_rotation_x(-slant * 0.8), scale: vec3(0.94, 1.0, 1.0) };
    let h = 0.0155;
    let shape = [vec2(r - 0.010, -h), vec2(r, -h * 0.9), vec2(r + 0.003, 0.0), vec2(r, h * 0.9), vec2(r - 0.010, h)];
    s.within(t, |s| s.turn(Vec3::ZERO, &shape, (0.0, TAU), 26, false, 0.0, mat::PLASTER_C));
    s.done()
}
/// Un metro di garza tesa.
pub fn strip() -> bevy::mesh::Mesh {
    let mut s = super::smith::Smith::default();
    s.bx(vec3(0.0, 0.5, 0.0), vec3(0.0012, 0.5, 0.016), 0.0, crate::sim::voxel::mat::PLASTER_C);
    s.done()
}
/// Il rotolo di garza stretto nel pugno.
pub fn roll() -> bevy::mesh::Mesh {
    use crate::sim::voxel::mat;
    let mut s = super::smith::Smith::default();
    let v = bevy::math::vec2;
    let shape = [v(0.0, -0.075), v(0.040, -0.075), v(0.046, -0.068), v(0.046, 0.068), v(0.040, 0.075), v(0.0, 0.075)];
    s.within(Transform::from_rotation(Quat::from_rotation_x(TAU * 0.25)), |s| s.turn(Vec3::ZERO, &shape, (0.0, TAU), 18, true, 0.0, mat::PLASTER_C));
    s.done()
}

#[cfg(test)]
mod tests {
    use super::super::motion::{self, Gait};
    use super::*;
    use crate::sim::deck::CARDS;
    use crate::sim::{DT, Input, World};
    use bevy::math::vec2;

    /// Fa giocare `frames` fotogrammi e passa a `see` ciò che si vede in ognuno.
    fn play(arm: Arm, w: Wonder, frames: usize, mend: impl Fn(usize) -> Option<f32>, act: impl Fn(usize, &mut Input), mut see: impl FnMut(usize, &Player, &Sight)) {
        let mut world = World::new(1);
        world.players[0].pos = Vec3::ZERO;
        world.players[0].halo.deck.put(0, w);
        let (mut gait, mut own) = (Gait::default(), Own::default());
        for n in 0..frames {
            let ray_o = world.players[0].pos + Vec3::Y * 1.62;
            let mut i = Input { arm, ray_o, ray_d: vec3(0.0, -0.12, -1.0).normalize(), ..Default::default() };
            act(n, &mut i);
            let aim = i.aim as i32 as f32;
            world.step(&[i]);
            let p = &world.players[0];
            let (soil, now) = (|_: Vec3| 0.0, n as f32 * DT);
            let pose = gait.pose(&motion::Cue { dt: DT, now, yaw: 0.0, pitch: 0.0, arm, p, alpha: 1.0, at: p.pos, soil: &soil, soar: Default::default(), pet: None });
            let o = own.see(&Cue { dt: DT, now, on: true, pitch: 0.0, yaw: 0.0, aim, p, pose: &pose, pet: None, mend: mend(n) });
            see(n, p, &o);
        }
    }
    fn seen(p: Vec3) -> bool {
        p.z < 0.0 && p.x.abs() < -p.z * 1.0 && p.y.abs() < -p.z * 0.5625
    }

    /// Ogni miracolo ha le mani nel quadro mentre parte, nessuna salta da un posto all'altro, e alla fine l'arma torna dov'era.
    #[test]
    fn i_gesti_dei_miracoli_si_vedono() {
        for c in &CARDS {
            // il Tuffo porta in cielo, il Muro aspetta un secondo clic: qui interessa solo che le mani non saltino
            let mut whole = !matches!(c.wonder, Wonder::Dive | Wonder::Wall | Wonder::Chariot);
            let (mut before, mut last, mut shown, mut worst, mut end) = (Vec3::ZERO, [Vec3::ZERO; 2], 0, (0.0f32, 0), Vec3::ZERO);
            play(Arm::Boiler, c.wonder, 330, |_| None, |n, i| (i.halo, i.fire) = (n == 40, n == 75), |n, p, o| {
                // Lazzaro senza caduti non parte: l'aureola resta aperta
                whole &= n < 300 || p.halo.open.is_none();
                let palms = o.hand.map(|h| h.transform_point(PALM));
                if n == 38 {
                    before = o.gun.translation;
                }
                if n > 5 {
                    let far = palms[0].distance(last[0]).max(palms[1].distance(last[1]));
                    if far > worst.0 {
                        worst = (far, n);
                    }
                }
                shown += ((76..110).contains(&n) && seen(palms[1])) as i32;
                (last, end) = (palms, o.gun.translation);
                assert!(o.upper.iter().chain(&o.fore).all(|t| t.is_finite()), "{:?} {n}", c.wonder);
            });
            println!("{:?}: {shown} fotogrammi nel quadro, passo più lungo {:.2} m al {}", c.wonder, worst.0, worst.1);
            assert!(worst.0 < 0.22, "{:?}: la mano salta di {:.2} m al fotogramma {}", c.wonder, worst.0, worst.1);
            if whole {
                assert!(shown > 5, "{:?}: le mani non si vedono", c.wonder);
                assert!(end.distance(before) < 0.05, "{:?}: l'arma non torna: {before} {end}", c.wonder);
            }
        }
    }

    /// La lama passa davanti agli occhi mentre taglia davvero, e fra un colpo e l'altro non esce mai del tutto.
    #[test]
    fn la_lama_taglia_dove_si_guarda() {
        let mut cuts = 0;
        play(Arm::Scraper, Wonder::Ray, 270, |_| None, |n, i| i.fire = n > 60, |n, p, o| {
            let blade = |x: f32| o.gun.transform_point(vec3(x, 0.0, -1.74));
            if n > 30 {
                assert!([-0.45, 0.0, 0.45].into_iter().any(|x| seen(blade(x))), "{n}: la lama è fuori dal quadro {}", blade(0.0));
            }
            if let Some(s) = &p.kit.swing {
                let (a, b) = s.beat().edge;
                if (s.t - (a + b) * 0.5).abs() < DT * 0.51 {
                    cuts += 1;
                    let c = blade(0.0);
                    assert!((c.x / -c.z).abs() < 0.35, "{n}: a metà taglio la lama è a {c}");
                }
            }
        });
        assert!(cuts > 4, "{cuts}");
    }

    /// La garza: alla fine le fasce ci sono tutte, e finita la cura non resta niente in mano.
    #[test]
    fn la_garza_si_avvolge() {
        let (mut most, mut after) = (0.0f32, None);
        play(Arm::Punch, Wonder::Ray, 260, |n| (60..180).contains(&n).then(|| (n - 60) as f32 / 120.0), |_, i| i.mv = vec2(0.0, 0.0), |n, _, o| {
            if n < 180 {
                most = most.max(o.bands);
                assert!(n < 80 || seen(o.hand[1].transform_point(PALM)), "{n}: il pugno da fasciare non si vede");
            }
            after = Some((o.bands, o.roll, o.strip));
        });
        assert!(most > BANDS as f32 - 0.05, "{most}");
        assert!(matches!(after, Some((b, false, None)) if b == 0.0), "{after:?}");
    }

    /// Vedi `banco.rs`. Scrive fotogrammi grezzi (rgb24) uno dopo l'altro in `DOVE`.
    #[test]
    #[ignore]
    fn banco_mani() {
        use super::super::{banco, suit};
        use std::io::Write;
        let var = |k: &str, d: usize| std::env::var(k).map_or(d, |v| v.parse().unwrap());
        let (from, to, each) = (var("DA", 30), var("A", 180), var("OGNI", 2));
        let clip = std::env::var("CLIP").unwrap_or("Hand".into());
        let arm = match clip.as_str() {
            "punz" | "punzr" | "punzi" => Arm::Punch,
            "lama" | "lamai" => Arm::Scraper,
            _ => Arm::Boiler,
        };
        let wonder = CARDS.iter().map(|c| c.wonder).find(|w| format!("{w:?}") == clip);
        let v = vec3;
        let (skin, coat, iron) = (v(0.62, 0.24, 0.12), v(0.80, 0.78, 0.70), v(0.55, 0.52, 0.48));
        let limb = |l| suit::made(l).map(|m| banco::form(&m, coat));
        use super::super::angel::Limb::*;
        let (upper, fore) = ([limb(ArmR), limb(ArmL)], [limb(ForeR), limb(ForeL)]);
        let hands = [1.0, -1.0].map(|s| (0..mitt::BITS).map(|k| mitt::made(k, s).map(|m| banco::form(&m, if k == 0 { skin * 0.9 } else { skin }))).collect::<Vec<_>>());
        let tint = [v(0.62, 0.16, 0.10), iron, v(0.85, 0.65, 0.15), v(0.2, 0.2, 0.2), v(0.75, 0.6, 0.3)];
        let guns: Vec<_> = (0..tools::PARTS).map(|k| tools::made(arm, k).map(|m| banco::form(&m, tint[k]))).collect();
        let bands: Vec<_> = (0..BANDS).map(|k| banco::form(&band(k), v(0.95, 0.93, 0.88))).collect();
        let mut out = std::io::BufWriter::new(std::fs::File::create(std::env::var("DOVE").unwrap_or("/tmp/banco.rgb".into())).unwrap());
        let (mut cloud, mut forms) = (super::super::burst::Cloud::default(), std::collections::HashMap::new());
        let mend = |n: usize| (clip == "garza" && (60..180).contains(&n)).then(|| (n - 60) as f32 / 120.0);
        play(arm, wonder.unwrap_or(Wonder::Ray), to, mend, |n, i| match clip.as_str() {
            "cald" | "punz" => i.fire = (50..64).contains(&n) || (100..190).contains(&n) && (arm == Arm::Boiler || n % 24 < 4),
            "caldr" | "punzr" => { i.fire = (40..46).contains(&n); i.reload = n == 70; }
            "caldi" | "punzi" | "lamai" => {}
            "lama" => { i.fire = (50..58).contains(&n) || (100..190).contains(&n); i.heavy = (230..240).contains(&n) || (330..420).contains(&n); }
            _ if wonder.is_some() => (i.halo, i.fire) = (n == 40, n == 110),
            _ => {}
        }, |n, p, o| {
            if n < from || (n - from) % each != 0 {
                return;
            }
            let mut s = banco::Sheet::new();
            let moves = tools::moves(arm, &p.kit, p.since_shot, n as f32 * DT, Default::default());
            let mut parts = moves.parts;
            if moves.fed.is_some() {
                let grip = o.gun.compute_affine().inverse() * o.hand[1].compute_affine();
                parts[4].translation = grip.transform_point3(PALM).lerp(parts[4].translation, moves.left.1);
            }
            for (k, g) in guns.iter().enumerate().filter_map(|(k, g)| Some((k, g.as_ref()?))) {
                s.draw(g, o.gun * parts[k]);
            }
            for h in 0..2 {
                upper[h].iter().for_each(|f| s.draw(f, o.upper[h]));
                fore[h].iter().for_each(|f| s.draw(f, o.fore[h]));
                hands[h].iter().zip(&o.bits[h]).for_each(|(f, t)| f.iter().for_each(|f| s.draw(f, *t)));
            }
            for (k, b) in bands.iter().enumerate().filter(|b| (b.0 as f32) < o.bands) {
                let _ = k;
                s.draw(b, o.hand[1]);
            }
            if let Some(d) = super::super::charm::Held::of(o, Transform::IDENTITY) {
                let mut near = vec![];
                super::super::charm::draw(&d, DT * each as f32, &mut cloud, &mut near);
                for (m, t) in near {
                    let f = forms.entry(m).or_insert_with(|| banco::form(&super::super::flock::shape(m), super::super::flock::tone(m)));
                    s.draw(f, t);
                }
                for c in cloud.cards.drain(..) {
                    s.glow(c.at, c.x, c.y, c.color);
                }
            }
            out.write_all(&s.bytes()).unwrap();
        });
    }
}
