//! In prima persona: le braccia di chi gioca, l'arma che portano e i gesti con cui chiamano i miracoli. Qui ci sono solo conti,
//! come in `motion.rs`: esce dove sta ogni pezzo nello spazio di chi guarda (x a destra, y in alto, z negativa in avanti, metri).
//!
//! L'arma sta dove la porta il corpo, e le mani ci stanno sopra esatte. Chiamando un miracolo l'arma esce dal quadro e le mani
//! restano libere: ognuna segue una fila di pose (`gesture`), addolcita da una molla, così un gesto si tronca ovunque.
use super::motion::{Pose, Spring, blend, reach, span};
use super::mitt::{self, BLESS, CLAW, CUP, FIST, FLAT, GRIP, Grasp, LOOSE, PINCH, POINT, WIDE};
use super::suit::{ARM, PALM};
use super::tools;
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
}
const fn k1(t: f32, l: Mit) -> Key {
    Key { t, l, r: None }
}
const fn k2(t: f32, l: Mit, r: Mit) -> Key {
    Key { t, l, r: Some(r) }
}
/// Un gesto intero: le pose in fila, da quando si torna, se è a due mani, e quando si riprende l'arma.
struct Act {
    keys: Vec<Key>,
    end: f32,
    both: bool,
    /// Gli scatti che lo sguardo sente: quando, e quanto (su, di lato).
    jolt: (f32, f32, f32),
}

/// Fuori dal quadro, in basso.
const DOWN: Mit = mit(vec3(-0.42, -0.80, -0.35), vec3(0.2, 0.6, -0.8), vec3(0.6, -0.2, -0.6), LOOSE);

/// Come lo si chiama: ogni miracolo ha il suo gesto, e la prima posa, quella che si tiene mentre si mira, è già diversa da
/// tutte le altre. Il miracolo parte subito, quindi si carica in meno di un decimo; ciò che ha un suo tempo (la Mano che
/// scende, il Muro che sale) lo comandano le mani, e finché dura restano legate a lui.
fn gesture(w: Wonder) -> Act {
    let v = vec3;
    match w {
        // il palmo resta alto finché la Mano si raccoglie in cielo, e la tira giù lui
        Wonder::Hand => Act {
            keys: vec![
                k1(0.0, mit(v(-0.34, -0.08, -0.62), v(0.10, 1.0, -0.10), v(0.35, -0.1, -1.0), LOOSE.play(0.5))),
                k1(0.20, mit(v(-0.24, 0.17, -0.60), v(0.25, 1.0, -0.30), v(0.15, -0.45, -1.0), WIDE)),
                k1(hand::CALL - 0.16, mit(v(-0.25, 0.23, -0.56), v(0.25, 1.0, -0.15), v(0.15, -0.60, -1.0), WIDE.play(0.35))),
                k1(hand::CALL - 0.05, mit(v(-0.25, 0.27, -0.50), v(0.25, 1.0, 0.15), v(0.15, -0.60, -1.0), CLAW)),
                k1(hand::CALL + 0.12, mit(v(-0.10, -0.24, -0.80), v(0.18, 0.10, -1.0), v(0.05, -1.0, -0.1), WIDE)),
                k1(hand::CALL + 0.34, mit(v(-0.10, -0.30, -0.78), v(0.18, 0.02, -1.0), v(0.05, -1.0, -0.1), CLAW)),
                k1(hand::CALL + 0.75, mit(v(-0.11, -0.31, -0.74), v(0.18, 0.02, -1.0), v(0.05, -1.0, -0.1), FIST)),
            ],
            end: hand::CALL + 0.80,
            both: false,
            jolt: (hand::CALL + 0.10, -0.034, 0.0),
        },
        // la si afferra in cielo a dita aperte, si chiude il pugno e la si strappa giù di traverso
        Wonder::Star => Act {
            keys: vec![
                k1(0.0, mit(v(-0.27, 0.04, -0.62), v(0.25, 1.0, -0.35), v(0.2, -0.3, -1.0), CLAW.play(0.6))),
                k1(0.10, mit(v(-0.16, 0.27, -0.68), v(0.15, 1.0, -0.45), v(0.1, -0.4, -1.0), WIDE)),
                k1(0.17, mit(v(-0.15, 0.27, -0.66), v(0.15, 1.0, -0.30), v(0.1, -0.4, -1.0), FIST)),
                k1(0.36, mit(v(0.02, -0.25, -0.64), v(0.75, 0.20, -0.75), v(-0.1, -0.8, -0.6), FIST)),
                k1(0.72, mit(v(0.03, -0.28, -0.62), v(0.80, 0.15, -0.70), v(-0.1, -0.8, -0.6), FIST)),
            ],
            end: 0.76,
            both: false,
            jolt: (0.30, -0.030, 0.012),
        },
        // i palmi uno di fronte all'altro attorno a una colonna che non c'è: salgono insieme a lei
        Wonder::Pillar => Act {
            keys: vec![
                k1(0.0, mit(v(-0.19, -0.29, -0.60), v(0.05, 0.55, -1.0), v(1.0, 0.0, 0.1), CUP.play(0.5))),
                k1(0.08, mit(v(-0.13, -0.33, -0.64), v(0.05, 0.75, -0.8), v(1.0, 0.0, 0.1), CLAW)),
                k1(0.32, mit(v(-0.17, 0.10, -0.68), v(0.02, 1.0, -0.25), v(1.0, 0.1, 0.0), CLAW.play(1.0))),
                k1(0.72, mit(v(-0.24, 0.20, -0.66), v(-0.10, 1.0, -0.10), v(1.0, 0.2, 0.0), WIDE)),
            ],
            end: 0.76,
            both: true,
            jolt: (0.16, 0.026, 0.0),
        },
        // si versa da un palmo cavo, girando il polso
        Wonder::Spill => Act {
            keys: vec![
                k1(0.0, mit(v(-0.20, -0.17, -0.58), v(0.65, 0.12, -0.75), v(-0.1, 1.0, 0.1), CUP)),
                k1(0.09, mit(v(-0.02, -0.10, -0.56), v(0.85, 0.20, -0.55), v(-0.1, 1.0, 0.25), CUP)),
                k1(0.30, mit(v(-0.24, -0.02, -0.80), v(0.05, 0.05, -1.0), v(0.9, -0.55, 0.0), LOOSE)),
                k1(0.50, mit(v(-0.42, -0.07, -0.78), v(-0.40, -0.25, -0.9), v(0.4, -1.0, 0.1), FLAT.play(0.8))),
                k1(0.78, mit(v(-0.46, -0.12, -0.72), v(-0.45, -0.45, -0.8), v(0.4, -1.0, 0.2), LOOSE.play(1.0))),
            ],
            end: 0.80,
            both: false,
            jolt: (0.20, 0.0, 0.022),
        },
        // le mani raccolte al petto, poi i due palmi uno accanto all'altro sparano in avanti
        Wonder::Ray => Act {
            keys: vec![
                k1(0.0, mit(v(-0.13, -0.24, -0.50), v(0.35, 0.95, -0.25), v(0.75, -0.1, -0.7), CUP.play(0.7))),
                k1(0.06, mit(v(-0.11, -0.26, -0.38), v(0.30, 0.95, 0.10), v(0.6, 0.0, -0.8), CLAW)),
                k1(0.14, mit(v(-0.125, -0.10, -0.88), v(0.22, 0.98, 0.10), v(0.05, 0.05, -1.0), WIDE)),
                k1(0.56, mit(v(-0.130, -0.09, -0.85), v(0.24, 0.97, 0.14), v(0.05, 0.05, -1.0), WIDE)),
            ],
            end: 0.60,
            both: true,
            jolt: (0.12, 0.028, 0.0),
        },
        // le dita ad artiglio sotto la terra, e la si solleva di peso
        Wonder::Rubble => Act {
            keys: vec![
                k1(0.0, mit(v(-0.24, -0.28, -0.62), v(0.45, 0.05, -1.0), v(0.25, 1.0, 0.10), CLAW.play(0.4))),
                k1(0.09, mit(v(-0.23, -0.40, -0.68), v(0.45, -0.30, -1.0), v(0.25, 1.0, -0.2), CLAW)),
                k1(0.46, mit(v(-0.26, -0.02, -0.68), v(0.45, 0.35, -0.9), v(0.35, 1.0, 0.30), CLAW)),
                k1(0.62, mit(v(-0.28, 0.06, -0.62), v(0.45, 0.60, -0.7), v(0.35, 0.8, 0.50), CLAW)),
                k1(0.76, mit(v(-0.20, -0.10, -0.86), v(0.15, 0.55, -0.9), v(0.10, -0.4, -1.0), WIDE)),
                k1(0.98, mit(v(-0.20, -0.13, -0.84), v(0.15, 0.50, -0.9), v(0.10, -0.4, -1.0), WIDE)),
            ],
            end: 1.00,
            both: true,
            jolt: (0.66, -0.024, 0.0),
        },
        // le dita si toccano, e tirando via le mani resta teso un filo
        Wonder::Wire => Act {
            keys: vec![
                k1(0.0, mit(v(-0.085, -0.15, -0.56), v(0.70, 0.62, -0.30), v(0.45, -0.75, -0.40), PINCH)),
                k1(0.07, mit(v(-0.075, -0.09, -0.54), v(0.75, 0.62, -0.20), v(0.45, -0.75, -0.30), PINCH)),
                k1(0.24, mit(v(-0.46, -0.03, -0.66), v(0.55, 0.80, -0.20), v(0.55, -0.60, -0.40), PINCH)),
                k1(0.58, mit(v(-0.49, -0.01, -0.64), v(0.50, 0.85, -0.20), v(0.55, -0.60, -0.40), PINCH.play(0.3))),
                k1(0.70, mit(v(-0.50, -0.02, -0.66), v(0.20, 1.0, -0.30), v(0.35, -0.10, -1.0), WIDE)),
            ],
            end: 0.74,
            both: true,
            jolt: (0.12, 0.014, 0.0),
        },
        // le mani incrociate per i pollici sono un uccello: sbatte le ali due volte e si lancia
        Wonder::Crows => Act {
            keys: vec![
                k2(0.0, mit(v(0.095, -0.13, -0.56), v(0.85, 0.50, -0.15), v(0.1, -0.1, 1.0), FLAT.play(1.2)), mit(v(0.095, -0.12, -0.61), v(0.85, 0.50, -0.15), v(0.1, -0.1, 1.0), FLAT.play(1.2))),
                k2(0.09, mit(v(0.105, -0.12, -0.56), v(0.95, -0.10, -0.25), v(0.1, -0.2, 1.0), FLAT), mit(v(0.105, -0.11, -0.61), v(0.95, -0.10, -0.25), v(0.1, -0.2, 1.0), FLAT)),
                k2(0.20, mit(v(0.080, -0.04, -0.60), v(0.60, 0.85, -0.05), v(0.2, 0.0, 1.0), FLAT), mit(v(0.080, -0.03, -0.65), v(0.60, 0.85, -0.05), v(0.2, 0.0, 1.0), FLAT)),
                k2(0.31, mit(v(0.105, 0.00, -0.64), v(0.95, -0.10, -0.25), v(0.1, -0.2, 1.0), FLAT), mit(v(0.105, 0.01, -0.69), v(0.95, -0.10, -0.25), v(0.1, -0.2, 1.0), FLAT)),
                k1(0.50, mit(v(-0.42, 0.20, -0.72), v(-0.45, 0.95, -0.40), v(0.0, -0.3, -1.0), WIDE.play(1.0))),
                k1(0.80, mit(v(-0.50, 0.24, -0.70), v(-0.55, 0.90, -0.40), v(0.0, -0.3, -1.0), WIDE.play(1.4))),
            ],
            end: 0.82,
            both: true,
            jolt: (0.42, 0.022, 0.0),
        },
        // si soffia via dal palmo: le dita si aprono una dopo l'altra
        Wonder::Locusts => Act {
            keys: vec![
                k1(0.0, mit(v(-0.10, -0.23, -0.46), v(0.55, 0.05, -0.85), v(0.0, 1.0, 0.15), FIST)),
                k1(0.08, mit(v(-0.06, -0.20, -0.42), v(0.45, 0.10, -0.90), v(0.0, 1.0, 0.25), FIST)),
                k1(0.26, mit(v(-0.09, -0.15, -0.62), v(0.12, 0.10, -1.0), v(0.0, 1.0, 0.05), CUP.play(1.0))),
                k1(0.48, mit(v(-0.14, -0.10, -0.80), v(0.05, -0.10, -1.0), v(0.0, 1.0, -0.10), WIDE.play(2.0))),
                k1(0.90, mit(v(-0.20, -0.08, -0.82), v(-0.10, -0.15, -1.0), v(0.0, 1.0, -0.15), WIDE.play(2.0))),
            ],
            end: 0.92,
            both: false,
            jolt: (0.22, 0.010, 0.0),
        },
        // i due pugni si toccano di nocche, e gli avambracci si alzano come i battenti di una porta
        Wonder::Wall => Act {
            keys: vec![
                k1(0.0, mit(v(-0.125, -0.24, -0.58), v(0.95, 0.20, -0.25), v(0.1, -0.75, 0.6), FIST)),
                k1(0.08, mit(v(-0.105, -0.29, -0.60), v(0.98, 0.05, -0.20), v(0.1, -0.75, 0.6), FIST)),
                k1(0.44, mit(v(-0.100, 0.02, -0.64), v(0.10, 1.0, 0.05), v(0.1, 0.0, 1.0), FIST)),
                k1(0.60, mit(v(-0.105, 0.10, -0.66), v(0.02, 1.0, 0.05), v(0.0, 0.0, 1.0), FLAT)),
                k1(0.94, mit(v(-0.110, 0.11, -0.66), v(0.00, 1.0, 0.05), v(0.0, 0.0, 1.0), FLAT)),
            ],
            end: 0.96,
            both: true,
            jolt: (0.36, 0.024, 0.0),
        },
        // l'indice lo disegna davvero, tutto intorno
        Wonder::Circle => {
            let at = |a: f32| {
                let (s, c) = (a * TAU).sin_cos();
                mit(v(-0.16 - 0.17 * s, -0.02 + 0.15 * c, -0.72 + 0.03 * c), v(0.10 - 0.25 * s, 0.45 + 0.20 * c, -1.0), v(0.5, -1.0, -0.2), POINT)
            };
            let mut keys = vec![k1(0.0, mit(v(-0.24, -0.16, -0.62), v(0.12, 0.75, -0.85), v(0.6, -0.8, -0.3), POINT))];
            keys.extend((0..=8).map(|n| k1(0.10 + 0.055 * n as f32, at(n as f32 / 8.0))));
            keys.push(k1(0.70, mit(v(-0.18, 0.00, -0.86), v(0.10, 0.90, -0.40), v(0.1, -0.1, -1.0), WIDE)));
            keys.push(k1(0.92, mit(v(-0.18, 0.00, -0.84), v(0.10, 0.92, -0.35), v(0.1, -0.1, -1.0), WIDE)));
            Act { keys, end: 0.94, both: false, jolt: (0.66, 0.018, 0.0) }
        }
        // le braccia in croce davanti al petto, poi si spalancano
        Wonder::Shield => Act {
            keys: vec![
                k2(0.0, mit(v(0.12, -0.14, -0.50), v(0.62, 0.80, -0.10), v(0.2, 0.0, 1.0), FIST), mit(v(0.12, -0.13, -0.56), v(0.62, 0.80, -0.10), v(0.2, 0.0, 1.0), FIST)),
                k2(0.08, mit(v(0.15, -0.10, -0.44), v(0.66, 0.76, 0.0), v(0.2, 0.0, 1.0), FIST), mit(v(0.15, -0.09, -0.50), v(0.66, 0.76, 0.0), v(0.2, 0.0, 1.0), FIST)),
                k1(0.26, mit(v(-0.40, 0.00, -0.74), v(-0.25, 1.0, -0.15), v(-0.1, 0.0, -1.0), WIDE)),
                k1(0.72, mit(v(-0.46, 0.01, -0.70), v(-0.30, 1.0, -0.15), v(-0.1, 0.0, -1.0), WIDE)),
            ],
            end: 0.74,
            both: true,
            jolt: (0.16, 0.018, 0.0),
        },
        // la mano tesa a chi è caduto: due volte le dita dicono vieni, poi si alza
        Wonder::Lazarus => {
            let call = Grasp { base: [0.75, 0.80, 0.85, 0.90], curl: [0.45, 0.50, 0.50, 0.50], ..CUP };
            let p = |t: f32, g: Grasp| k1(t, mit(v(-0.15, -0.20, -0.76), v(0.15, 0.05, -1.0), v(0.10, 1.0, 0.10), g));
            Act {
                keys: vec![
                    k1(0.0, mit(v(-0.21, -0.26, -0.64), v(0.25, 0.05, -1.0), v(0.10, 1.0, 0.10), LOOSE)),
                    p(0.12, FLAT),
                    p(0.28, call),
                    p(0.42, FLAT),
                    p(0.58, call),
                    k1(0.86, mit(v(-0.18, 0.05, -0.68), v(0.15, 0.65, -0.75), v(0.10, 0.75, 0.65), FLAT)),
                    k1(1.14, mit(v(-0.18, 0.10, -0.66), v(0.15, 0.85, -0.50), v(0.10, 0.50, 0.85), WIDE)),
                ],
                end: 1.16,
                both: false,
                jolt: (0.66, 0.016, 0.0),
            }
        }
        // si stringe forte qualcosa che resiste, finché il sangue obbedisce
        Wonder::Blood => Act {
            keys: vec![
                k1(0.0, mit(v(-0.24, -0.16, -0.58), v(0.20, 0.55, -0.90), v(0.45, 0.75, 0.40), CLAW.play(0.8))),
                k1(0.08, mit(v(-0.19, -0.10, -0.52), v(0.20, 0.70, -0.75), v(0.35, 0.80, 0.50), WIDE)),
                k1(0.20, mit(v(-0.12, -0.05, -0.76), v(0.15, 0.75, -0.70), v(0.25, 0.70, 0.70), CLAW)),
                k1(0.52, mit(v(-0.12, -0.06, -0.70), v(0.15, 0.90, -0.45), v(0.25, 0.45, 0.90), FIST)),
                k1(0.92, mit(v(-0.13, -0.10, -0.60), v(0.30, 0.95, -0.25), v(0.35, 0.30, 0.95), FIST)),
            ],
            end: 0.94,
            both: false,
            jolt: (0.46, 0.0, -0.020),
        },
        // un accordo d'organo: le mani alzate, le dita già sui tasti, poi giù tutte insieme
        Wonder::Organ => Act {
            keys: vec![
                k1(0.0, mit(v(-0.24, -0.20, -0.60), v(0.18, 0.05, -1.0), v(0.05, -1.0, -0.15), LOOSE.play(1.6))),
                k1(0.12, mit(v(-0.27, 0.06, -0.62), v(0.15, -0.35, -1.0), v(0.05, -1.0, 0.25), LOOSE)),
                k1(0.24, mit(v(-0.24, -0.20, -0.72), v(0.12, 0.10, -1.0), v(0.05, -1.0, -0.1), CLAW)),
                k1(0.44, mit(v(-0.33, -0.18, -0.72), v(0.05, 0.10, -1.0), v(0.05, -1.0, -0.1), CLAW.play(2.2))),
                k1(0.86, mit(v(-0.42, -0.17, -0.70), v(-0.05, 0.10, -1.0), v(0.05, -1.0, -0.1), CLAW.play(2.6))),
            ],
            end: 0.88,
            both: true,
            jolt: (0.22, -0.026, 0.0),
        },
        // le redini: uno schiocco avanti e una tirata forte
        Wonder::Chariot => Act {
            keys: vec![
                k1(0.0, mit(v(-0.15, -0.24, -0.58), v(0.10, 0.25, -1.0), v(1.0, -0.15, 0.0), FIST)),
                k1(0.09, mit(v(-0.13, -0.05, -0.78), v(0.05, 0.65, -0.85), v(1.0, -0.10, 0.0), FIST)),
                k1(0.18, mit(v(-0.13, -0.25, -0.80), v(0.05, -0.35, -1.0), v(1.0, -0.10, 0.0), FIST)),
                k1(0.42, mit(v(-0.22, -0.20, -0.44), v(0.25, 0.55, -0.80), v(1.0, -0.15, 0.15), FIST)),
                k1(0.70, mit(v(-0.23, -0.21, -0.42), v(0.25, 0.60, -0.80), v(1.0, -0.15, 0.15), FIST)),
            ],
            end: 0.72,
            both: true,
            jolt: (0.16, -0.026, 0.0),
        },
        // le mani si scambiano di posto passando una davanti all'altra
        Wonder::Swap => Act {
            keys: vec![
                k2(0.0, mit(v(-0.24, -0.10, -0.62), v(0.0, 1.0, -0.25), v(1.0, 0.0, -0.1), BLESS), mit(v(-0.24, -0.20, -0.52), v(0.30, 0.55, -0.85), v(0.1, 1.0, 0.2), CUP)),
                k2(0.07, mit(v(-0.32, -0.08, -0.62), v(-0.15, 1.0, -0.25), v(1.0, 0.0, -0.1), BLESS), mit(v(-0.32, -0.20, -0.52), v(0.20, 0.55, -0.85), v(0.1, 1.0, 0.2), CUP)),
                k2(0.27, mit(v(0.20, -0.06, -0.72), v(0.55, 0.85, -0.25), v(0.6, 0.0, -0.8), WIDE), mit(v(0.20, -0.16, -0.54), v(0.75, 0.55, -0.45), v(0.1, 0.8, 0.6), FIST)),
                k2(0.62, mit(v(0.23, -0.06, -0.72), v(0.60, 0.80, -0.25), v(0.6, 0.0, -0.8), WIDE), mit(v(0.23, -0.17, -0.54), v(0.80, 0.50, -0.45), v(0.1, 0.8, 0.6), FIST)),
            ],
            end: 0.64,
            both: true,
            jolt: (0.16, 0.0, 0.026),
        },
        // si apre l'aria con le mani e la si butta indietro
        Wonder::Rush => Act {
            keys: vec![
                k1(0.0, mit(v(-0.12, -0.24, -0.62), v(0.20, 0.25, -1.0), v(0.95, -0.30, 0.0), FLAT)),
                k1(0.07, mit(v(-0.055, -0.06, -0.90), v(0.08, 0.20, -1.0), v(1.0, -0.10, 0.0), FLAT)),
                k1(0.25, mit(v(-0.66, -0.34, -0.28), v(-0.70, -0.20, -0.6), v(-0.4, -0.2, 0.9), WIDE)),
                k1(0.45, mit(v(-0.70, -0.50, -0.15), v(-0.70, -0.30, -0.4), v(-0.4, -0.2, 0.9), LOOSE)),
            ],
            end: 0.45,
            both: true,
            jolt: (0.10, 0.024, 0.0),
        },
        // ci si dà la spinta da terra coi palmi, poi le braccia vanno su a pugni
        Wonder::Dive => Act {
            keys: vec![
                k1(0.0, mit(v(-0.33, -0.25, -0.60), v(0.35, 0.05, -1.0), v(0.1, -1.0, -0.1), CLAW)),
                k1(0.10, mit(v(-0.31, -0.38, -0.60), v(0.35, 0.15, -1.0), v(0.1, -1.0, -0.1), WIDE)),
                k1(0.34, mit(v(-0.25, 0.20, -0.62), v(0.15, 1.0, -0.20), v(0.6, 0.0, -0.8), FIST)),
                k1(0.50, mit(v(-0.24, 0.26, -0.60), v(0.15, 1.0, -0.10), v(0.6, 0.0, -0.8), FIST)),
            ],
            end: 0.52,
            both: true,
            jolt: (0.12, 0.030, 0.0),
        },
        // le dita spuntano dal pugno una alla volta e si allungano, come steli
        Wonder::Tares => {
            let grow = |n: usize| {
                let mut g = Grasp { base: [0.55; 4], curl: [0.95; 4], splay: 0.7, thumb: 0.8, play: 0.0 };
                for k in 0..n {
                    let k = 3 - k;
                    (g.base[k], g.curl[k]) = (-0.10, 0.10);
                }
                if n > 3 { Grasp { thumb: -0.3, splay: 1.0, ..g } } else { g }
            };
            let p = |t: f32, up: f32, n: usize| k1(t, mit(v(-0.20 - 0.05 * up, -0.28 + 0.34 * up, -0.66), v(0.15, 0.95, -0.40), v(0.25, 0.35, 0.90), grow(n)));
            Act {
                keys: vec![
                    k1(0.0, mit(v(-0.20, -0.26, -0.60), v(0.20, 0.80, -0.60), v(0.35, 0.40, 0.85), FIST)),
                    p(0.10, 0.0, 0),
                    p(0.22, 0.25, 1),
                    p(0.34, 0.50, 2),
                    p(0.46, 0.75, 3),
                    p(0.58, 1.0, 4),
                    k1(1.00, mit(v(-0.26, 0.08, -0.64), v(0.10, 1.0, -0.25), v(0.25, 0.20, 0.95), WIDE.play(1.0))),
                ],
                end: 1.02,
                both: false,
                jolt: (0.30, 0.014, 0.0),
            }
        }
        // due dita tese segnano la croce: giù, poi di traverso
        Wonder::Stigmata => Act {
            keys: vec![
                k1(0.0, mit(v(-0.20, -0.12, -0.58), v(0.12, 0.95, -0.35), v(0.35, -0.1, -1.0), BLESS)),
                k1(0.08, mit(v(-0.13, 0.17, -0.70), v(0.10, 0.90, -0.50), v(0.25, -0.2, -1.0), BLESS)),
                k1(0.24, mit(v(-0.13, -0.18, -0.74), v(0.10, 0.60, -0.85), v(0.25, -0.4, -0.9), BLESS)),
                k1(0.36, mit(v(-0.36, 0.02, -0.70), v(-0.10, 0.85, -0.60), v(0.25, -0.2, -1.0), BLESS)),
                k1(0.54, mit(v(0.14, 0.03, -0.70), v(0.35, 0.80, -0.60), v(0.20, -0.2, -1.0), BLESS)),
                k1(0.70, mit(v(-0.12, 0.00, -0.84), v(0.08, 0.95, -0.35), v(0.10, -0.1, -1.0), WIDE)),
                k1(0.94, mit(v(-0.12, 0.00, -0.82), v(0.08, 0.95, -0.35), v(0.10, -0.1, -1.0), WIDE)),
            ],
            end: 0.96,
            both: false,
            jolt: (0.66, 0.018, 0.0),
        },
    }
}
/// Quanto ci mette a tornare all'arma dopo la fine del gesto.
const BACK: f32 = 0.30;

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Una mano in un istante: dov'è il palmo, com'è girato il polso, come stanno le dita. Scritta per la sinistra.
type Put = (Vec3, Quat, Grasp);
fn whole(m: Mit) -> Put {
    (m.at, m.wrist(-1.0).rotation, m.grasp)
}
/// La posa di un gesto all'istante `t`: la sinistra, e la destra se fa altro.
fn along(keys: &[Key], t: f32) -> (Put, Put) {
    let k = keys.iter().rposition(|k| k.t <= t).unwrap_or(0);
    let a = keys[k];
    let both = |k: Key| (whole(k.l), whole(k.r.unwrap_or(k.l)));
    let Some(&b) = keys.get(k + 1) else { return both(a) };
    let u = ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
    // i tratti brevi sono strappi: partono piano e arrivano forte
    let u = if b.t - a.t < 0.26 { u * u * (2.2 - 1.2 * u) } else { soft(u) };
    let mix = |a: Put, b: Put| (a.0.lerp(b.0, u), a.1.slerp(b.1, u), a.2.to(b.2, u));
    let (a, b) = (both(a), both(b));
    (mix(a.0, b.0), mix(a.1, b.1))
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
/// Dove sta tutto, nello spazio di chi guarda. 0 = destra, 1 = sinistra.
#[derive(Clone, Copy, Default)]
pub struct Sight {
    pub gun: Transform,
    pub upper: [Transform; 2],
    pub fore: [Transform; 2],
    pub hand: [Transform; 2],
    /// Ogni pezzo delle due mani, già al suo posto.
    pub bits: [[Transform; mitt::BITS]; 2],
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
    away: f32,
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
    jolted: bool,
    lean: f32,
    band: f32,
    /// Il colpo dell'arma nelle mani: dove la spinge, come la gira (su, di lato, attorno alla canna).
    push: Spring<Vec3>,
    twist: Spring<Vec3>,
    fired: f32,
    count: u32,
    /// Dov'era la sinistra nello spazio dell'arma, e quanto corre: chi si sposta apre le dita.
    slide: (Vec3, f32),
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
                let up = Shaft { at: vec3(0.10, 0.23, -0.46), yaw: 0.10, pitch: 1.42, roll: 0.0 };
                let down = Shaft::onto(vec3(0.05, -0.42, -0.50), floor(1.95, 0.30), 0.0);
                let fall = ((s.t - HIT + 0.09) / 0.09).clamp(0.0, 1.0).powi(2);
                let mut o = up.to(down, fall);
                // rimbalza sul terreno e ci resta piantata
                o.pitch += 0.09 * span(s.t, HIT, HIT + 0.05) * (1.0 - span(s.t, HIT + 0.05, HIT + 0.18));
                o.to(guard, span(s.t, DONE - 0.20, DONE))
            }
            (_, Some(s), _) => {
                let right = Shaft { at: vec3(0.30, -0.22, -0.48), yaw: -0.80, pitch: 0.13, roll: -0.55 };
                let left = Shaft { at: vec3(-0.17, -0.30, -0.50), yaw: 0.82, pitch: -0.08, roll: -0.30 };
                let back = Shaft { at: left.at, yaw: 0.82, pitch: -0.10, roll: 0.50 };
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
                    let over = 1.0 - (1.0 - ((s.t - cut.1) / 0.10).clamp(0.0, 1.0)).powi(2);
                    o.yaw += (b.yaw - a.yaw) * 0.05 * over;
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
        let cast = cast.filter(|(w, _)| !open || w.stays() && *w == p.halo.chosen()).map(|(w, t)| (gesture(w), t));
        let cast = cast.filter(|(g, t)| *t < g.end + if open { 0.0 } else { BACK });
        let ready = open && cast.is_none();
        if cast.is_none() {
            self.cut = false;
        }
        // chi torna a usare l'arma ha fretta: il gesto finisce lì
        self.cut |= work && cast.as_ref().is_some_and(|(_, t)| *t > 0.12);
        let cast = cast.filter(|_| !self.cut);
        let mend = c.mend;
        // dove vuole andare ogni mano, se non sta sull'arma
        let mut want: [Option<Put>; 2] = [None; 2];
        let mut jolt = Vec3::ZERO;
        let mut lit = [0.0f32; 2];
        let mirror = |o: Put| (o.0 * vec3(-1.0, 1.0, 1.0), flip(o.1), o.2);
        // respirano, ognuna per conto suo
        let hover = |n: f32| vec3((c.now * 1.9 + n).sin() * 0.006, (c.now * 2.6 + n * 1.7).sin() * 0.008, 0.0);
        if ready {
            let (o, other) = along(&gesture(p.halo.chosen()).keys, 0.0);
            want = [Some(mirror(other)), Some(o)];
            for (n, w) in want.iter_mut().flatten().enumerate() {
                w.0 += hover(n as f32 * 2.0);
            }
            let hot = if p.halo.ready(p.halo.pick) { 0.55 } else { 0.12 };
            lit = [hot, hot];
        } else if let Some((g, t)) = &cast {
            let (mut o, mut other) = along(&g.keys, *t);
            // chi tiene su qualcosa di enorme trema
            let strain = span(*t, 0.20, 0.45) * (1.0 - span(*t, g.end - 0.2, g.end));
            let shake = vec3((c.now * 53.0).sin(), (c.now * 41.0).sin(), 0.0) * 0.0035 * strain;
            o.0 += shake;
            other.0 += shake;
            let on = *t < g.end;
            want[1] = on.then_some(o);
            want[0] = (on && g.both).then(|| mirror(other));
            // un gesto di una mano: la destra resta giù solo un attimo, poi riprende l'arma
            let hot = 1.0 - span(*t, 0.10, g.end);
            lit = [if g.both { hot } else { 0.0 }, hot];
            if *t >= g.jolt.0 && !self.jolted {
                self.jolted = true;
                jolt = vec3(g.jolt.2, g.jolt.1, -0.6 * g.jolt.2) * 22.0;
            }
        }
        if cast.is_none() {
            self.jolted = false;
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
        self.away += ((if busy { 1.0 } else if aside { 0.16 } else { 0.0 }) - self.away) * ease(if busy { 17.0 } else if self.cut || work { 22.0 } else { 9.0 });

        // ---- l'arma
        let (heft, lag) = c.pose.heft;
        let (phase, go) = c.pose.walk;
        let turn = phase * TAU;
        let kick = c.pose.kick;
        let moves = &c.pose.moves;
        let aim = soft(c.aim);
        let much = 1.0 - 0.75 * aim;
        let stow = c.pose.stow.max(self.away).max(1.0 - soft(self.up));
        // di corsa l'arma dondola con le spalle, camminando appena
        let bob = vec3(turn.sin() * (0.016 + 0.040 * run), -(turn * 2.0).cos() * (0.011 + 0.020 * run), 0.0) * go * much;
        let breath = vec3(0.0, (c.now * 1.35).sin() * 0.004, 0.0) * much;
        let float = if p.grounded { 0.0 } else { (p.vel.y * -0.012).clamp(-0.05, 0.07) };
        let set = |at: Vec3, yaw: f32, pitch: f32, roll: f32| Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll));
        let mut gun = if blade {
            self.blade(c).gun()
        } else {
            (self.shaft, self.deed) = (None, tools::Deed::Guard);
            let (hip, sight, low) = match shown {
                // il mirino sopra la canna arriva sul punto che si guarda
                Arm::Punch => (set(vec3(0.25, -0.29, -0.74), 0.045, 0.02, 0.0), set(vec3(0.0, -0.126, -0.70), 0.0, 0.0, 0.0), set(vec3(0.22, -0.36, -0.62), 0.50, 0.55, 0.20)),
                _ => (set(vec3(0.34, -0.42, -0.86), 0.050, 0.03, 0.0), set(vec3(0.21, -0.36, -0.86), 0.022, 0.015, 0.0), set(vec3(0.24, -0.48, -0.70), 0.75, -0.12, 0.22)),
            };
            let up = blend(hip, sight, aim * (1.0 - moves.look));
            let mut g = blend(up, low, soft(run));
            // la ricarica si fa in faccia a chi guarda, e ogni suo tempo ha la sua posa
            for (pose, much) in tools::nurse(shown, k) {
                g = blend(g, set(pose[0], pose[1].x, pose[1].y, pose[1].z), much);
            }
            g * moves.gun
        };
        let jerk = if blade { 0.0 } else { kick };
        // ---- il rinculo: un calcio secco indietro e in alto, ogni volta un po' diverso, che le braccia riportano giù
        if p.since_shot < self.fired && !blade {
            self.count = self.count.wrapping_add(1);
            let odd = ((self.count as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0;
            let calm = 1.0 - 0.45 * aim;
            let (back, lift, roll) = if shown == Arm::Punch { (4.2, 11.5, 5.0) } else { (3.5 + 1.3 * k.press, 4.6 + 2.2 * k.press, 2.8 + 1.8 * k.press) };
            self.push.v += vec3(0.16 * odd, 0.10, 1.0) * back * calm;
            self.twist.v += vec3(lift, odd * lift * 0.30, (0.45 + 0.75 * odd) * roll) * calm;
        }
        self.fired = p.since_shot;
        let (firm, damp) = if shown == Arm::Punch { (210.0, 17.0) } else { (430.0, 27.0) };
        let push = self.push.to(Vec3::ZERO, firm * 1.3, damp * 1.2, dt).clamp(vec3(-0.05, -0.05, -0.05), vec3(0.05, 0.06, 0.20));
        let twist = self.twist.to(Vec3::ZERO, firm, damp, dt).clamp(Vec3::splat(-0.35), Vec3::splat(0.75));
        gun.translation += bob + breath + vec3(0.0, float + heft.y * 0.9, heft.z * 0.5 + jerk * 0.085 * (1.0 - 0.4 * aim));
        gun.rotation = Quat::from_euler(EulerRot::YXZ, lag.x * 0.35 * much, jerk * 0.075 * (1.0 - 0.5 * aim) + heft.y * 0.7, lag.z * 0.5 + turn.sin() * (0.015 + 0.06 * run) * go) * gun.rotation;
        // gira attorno al calcio, non attorno alla sua metà: è la canna che si alza
        let palm = gun.transform_point(tools::grips(shown)[0].translation);
        let kicked = Quat::from_euler(EulerRot::YXZ, twist.y, twist.x, twist.z);
        gun = Transform::from_translation(palm + push).with_rotation(kicked) * Transform::from_translation(-palm) * gun;
        // chi la tira fuori la fa girare nel polso mentre sale
        gun.rotation *= Quat::from_rotation_z(-1.1 * soft(c.pose.stow) * (!blade) as i32 as f32);
        // via dal quadro: scende e si inclina
        gun.translation += vec3(0.10, -0.75, 0.10) * stow;
        gun.rotation = Quat::from_rotation_x(-0.9 * stow) * gun.rotation;

        // ---- le mani sull'arma
        let grip = tools::grips(shown);
        let play = tools::play(shown);
        let left = blend(grip[1], moves.left.0, moves.left.1);
        let hint = [vec3(0.46, -0.80, -0.12), vec3(-0.44, -0.80, -0.20)];
        let mut held = [gun * grip[0], gun * left];
        let belt = moves.belt * (1.0 - moves.left.1);
        held[1].translation = held[1].translation.lerp(vec3(-0.34, -0.78, -0.24), belt);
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
        if moves.fed {
            hold[1] = GRIP.to(PINCH, 0.45);
        }
        if !blade {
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
            let k = &mut self.free[n];
            // si stacca subito, ma parte da dove stringeva l'arma: è la molla a portarla via
            *k = if on { 1.0 } else { *k - *k * ease(if self.cut || work { 24.0 } else { 9.0 }) };
            if !on && *k < 0.01 {
                *k = 0.0;
            }
            let (at, q, grasp) = want[n].unwrap_or_else(|| {
                let d = if side > 0.0 { mirror(whole(DOWN)) } else { whole(DOWN) };
                (if self.free[n] > 0.0 { self.at[n].x } else { d.0 }, self.turn[n].unwrap_or(d.1), hold[n])
            });
            if fresh || self.free[n] == 0.0 {
                (self.at[n], self.turn[n]) = (Spring { x: self.was[n].transform_point(PALM), v: Vec3::ZERO }, Some(self.was[n].rotation));
            }
            // a prepararsi ci mette un attimo; chi chiama non aspetta
            let (stiff, brake) = if ready || mend.is_some() { (650.0, 44.0) } else { (1500.0, 58.0) };
            self.at[n].to(at, stiff, brake, dt);
            let was = self.turn[n].unwrap_or(q);
            let now = was.slerp(q, ease(38.0));
            self.turn[n] = Some(now);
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
            let j = mitt::joints(&self.grasp[n].alive(c.now + n as f32 * 1.3), 1.0 - 2.0 * n as f32);
            j.map(|t| hand[n] * t)
        });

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
        let fall = k.slam.as_ref().map_or(0.0, |s| 0.030 * span(s.t, 0.06, 0.24) * (1.0 - span(s.t, HIT - 0.08, HIT)) - 0.050 * span(s.t, HIT - 0.05, HIT + 0.02) * (1.0 - span(s.t, HIT + 0.06, HIT + 0.30)));
        self.nudge.v += jolt;
        let nudge = self.nudge.to(Vec3::ZERO, 260.0, 24.0, dt);
        let strafe = p.vel.dot(Quat::from_rotation_y(c.yaw) * Vec3::X) / crate::sim::RUN;
        self.lean += (-strafe.clamp(-1.0, 1.0) * 0.012 - self.lean) * ease(6.0);
        let step = vec3(turn.sin() * (0.008 + 0.014 * run), -(turn * 2.0).cos() * (0.010 + 0.022 * run), 0.0) * go * much;

        Sight {
            gun,
            upper: bones.map(|b| b.0),
            fore: bones.map(|b| b.1),
            hand,
            bits,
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
        play(Arm::Scraper, Wonder::Ray, 200, |_| None, |n, i| i.fire = n > 60, |n, p, o| {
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
}
