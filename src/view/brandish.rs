//! Come si tengono e come si muovono le nove armi nuove: prese, pose in prima persona, tempi della ricarica, pezzi che girano.
//! Sono solo numeri nello spazio dell'arma o di chi guarda: le molle che danno il peso stanno in `own.rs` e `motion.rs`.
use super::arsenal::{Made, rest};
use super::motion::{blend, span};
use super::tools::{Moves, PARTS};
use crate::sim::Arm;
use crate::sim::arms::Kit;
use crate::sim::aureole::{LOAD, RAISE, WHIP};
use super::arsenal::HOOP;
use bevy::math::{EulerRot, Mat3, Quat, Vec3, vec3};
use bevy::prelude::Transform;
use std::f32::consts::{PI, TAU};

/// Il modello di un'arma nuova.
pub fn made(arm: Arm) -> Option<Made> {
    match arm {
        Arm::Surge => Some(Made::Halo),
        Arm::Snare => Some(Made::Lasso),
        _ => arm.nth().map(|k| Made::ALL[k]),
    }
}
/// Una presa: dove sta il palmo, verso dove guarda, verso dove vanno le dita. `side` 1 = destra.
fn lay(at: Vec3, palm: Vec3, tips: Vec3, side: f32) -> Transform {
    let y = -tips.normalize();
    let x = (palm - y * palm.dot(y)).normalize() * -side;
    Transform::from_translation(at).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}
fn set(p: [Vec3; 2]) -> Transform {
    Transform::from_translation(p[0]).with_rotation(Quat::from_euler(EulerRot::YXZ, p[1].x, p[1].y, p[1].z))
}
/// Su e poi giù: sale da `a` a `b`, scende da `c` a `d`.
fn hill(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    span(x, a, b) * (1.0 - span(x, c, d))
}
/// I guanti si indossano: la mano nuda sotto non si vede, e il polso sta nell'origine del modello.
pub fn worn(arm: Arm) -> [bool; 2] {
    [matches!(arm, Arm::Grasp | Arm::Founder), arm == Arm::Founder]
}
/// Dal polso della mano (`mitt`) al guanto che la copre.
pub fn glove(side: f32) -> Transform {
    Transform::from_rotation(lay(Vec3::ZERO, Vec3::NEG_Y, Vec3::NEG_Z, side).rotation.inverse())
}

pub fn grips(arm: Arm) -> [Transform; 2] {
    let at = |p: Vec3, r: f32| Transform::from_translation(p).with_rotation(Quat::from_rotation_x(r));
    let up = std::f32::consts::FRAC_PI_2;
    // un guanto: il palmo dove lo mette il polso nell'origine
    let wear = |side: f32| {
        let q = lay(Vec3::ZERO, Vec3::NEG_Y, Vec3::NEG_Z, side);
        q.with_translation(q.rotation * super::suit::PALM)
    };
    match arm {
        // come un volante: una mano per parte, il pollice sopra
        Arm::Snare => [lay(Vec3::ZERO, vec3(-0.80, 0.0, -0.60), vec3(-0.06, 1.0, -0.14), 1.0), lay(vec3(-0.45, -0.60, 0.20), Vec3::X, Vec3::NEG_Z, -1.0)],
        Arm::Surge => [lay(Vec3::ZERO, vec3(-1.0, 0.25, 0.0), vec3(-0.15, -0.55, -0.85), 1.0), lay(vec3(-2.0 * HOOP, 0.0, 0.0), vec3(1.0, 0.25, 0.0), vec3(0.15, -0.55, -0.85), -1.0)],
        Arm::Mixer => [at(vec3(0.0, -0.140, 0.079), up - 0.23), at(vec3(0.0, -0.175, -0.337), up)],
        Arm::Seraph => [at(vec3(0.0, -0.080, 0.043), up - 0.21), at(vec3(-0.040, -0.100, 0.020), up - 0.21)],
        Arm::Storm => [at(vec3(0.0, -0.082, 0.043), up - 0.21), at(vec3(-0.040, -0.102, 0.020), up - 0.21)],
        Arm::Eclipse => [at(vec3(0.0, -0.060, 0.053), up - 0.21), at(vec3(-0.040, -0.080, 0.030), up - 0.21)],
        // la sinistra regge l'avambraccio da sotto, quando serve
        Arm::Grasp => [wear(1.0), lay(vec3(-0.01, -0.085, 0.150), Vec3::Y, Vec3::X, -1.0)],
        Arm::Jack => [lay(vec3(0.19, 0.0, 0.194), Vec3::NEG_Y, Vec3::NEG_Z, 1.0), lay(vec3(-0.19, 0.0, 0.194), Vec3::NEG_Y, Vec3::NEG_Z, -1.0)],
        _ => [wear(1.0), Transform::from_translation(vec3(-0.42, 0.0, 0.0)) * wear(-1.0)],
    }
}
pub fn play(arm: Arm) -> [f32; 2] {
    match arm {
        Arm::Surge | Arm::Snare => [0.3, 0.3],
        Arm::Mixer => [0.45, 1.4],
        Arm::Grasp => [0.0, 0.6],
        Arm::Founder => [0.0, 0.0],
        Arm::Jack => [1.0, 1.0],
        _ => [0.35, 1.0],
    }
}
pub fn bulk(arm: Arm) -> &'static [(Vec3, f32)] {
    match arm {
        Arm::Surge | Arm::Snare => const { &[(vec3(-HOOP, 0.0, -HOOP), 0.05), (vec3(-HOOP, 0.0, HOOP), 0.05)] },
        Arm::Mixer => const { &[(vec3(0.0, 0.08, 0.06), 0.13), (vec3(0.0, 0.08, -0.37), 0.20)] },
        Arm::Jack => const { &[(vec3(0.0, 0.0, 0.10), 0.08), (vec3(0.0, 0.0, -0.12), 0.09), (vec3(0.0, 0.0, -0.40), 0.14)] },
        Arm::Grasp | Arm::Founder => const { &[(vec3(0.0, 0.0, 0.10), 0.09)] },
        _ => const { &[(vec3(0.0, 0.05, -0.02), 0.08), (vec3(0.0, 0.04, -0.28), 0.07)] },
    }
}
pub fn tip(arm: Arm) -> Vec3 {
    match arm {
        Arm::Surge | Arm::Snare => vec3(-HOOP, 0.0, -HOOP),
        Arm::Mixer => vec3(0.0, 0.14, -0.74),
        Arm::Seraph => vec3(0.0, 0.030, -0.35),
        Arm::Storm => vec3(0.0, 0.030, -0.50),
        Arm::Grasp => vec3(0.0, 0.0, -0.30),
        Arm::Eclipse => vec3(0.0, 0.050, -0.30),
        Arm::Jack => vec3(0.0, 0.0, -0.90),
        _ => vec3(0.0, 0.0, -0.24),
    }
}

/// Prima persona, nello spazio di chi guarda: al fianco, in mira, di corsa. Dove sta l'arma; giro, alzata, inclinazione.
pub fn poses(arm: Arm) -> Option<[[Vec3; 2]; 3]> {
    Some(match arm {
        // l'indice alzato, e l'aureola che ci gira attorno
        Arm::Snare => [
            [vec3(0.27, -0.25, -0.66), vec3(0.0, 0.34, -0.06)],
            [vec3(0.25, -0.22, -0.66), vec3(0.0, 0.30, -0.06)],
            [vec3(0.30, -0.33, -0.60), vec3(0.10, 0.20, -0.16)],
        ],
        // davanti al petto, inclinata: si vede tutto l'anello
        Arm::Surge => [
            [vec3(HOOP, -0.30, -0.66), vec3(0.0, 0.42, 0.0)],
            [vec3(HOOP, -0.28, -0.66), vec3(0.0, 0.36, 0.0)],
            [vec3(HOOP, -0.42, -0.58), vec3(0.10, 0.20, 0.0)],
        ],
        Arm::Mixer => [
            [vec3(0.36, -0.37, -0.74), vec3(0.200, 0.030, -0.10)],
            [vec3(0.27, -0.39, -0.74), vec3(0.070, 0.035, -0.04)],
            [vec3(0.26, -0.52, -0.52), vec3(0.72, -0.10, 0.22)],
        ],
        Arm::Seraph => [
            [vec3(0.23, -0.24, -0.66), vec3(0.070, 0.040, 0.06)],
            [vec3(0.10, -0.24, -0.66), vec3(0.020, 0.020, 0.0)],
            [vec3(0.23, -0.37, -0.58), vec3(0.50, 0.50, 0.20)],
        ],
        Arm::Storm => [
            [vec3(0.23, -0.23, -0.64), vec3(0.070, 0.040, 0.06)],
            [vec3(0.0, -0.190, -0.62), vec3(0.0, 0.0, 0.0)],
            [vec3(0.23, -0.37, -0.56), vec3(0.50, 0.50, 0.20)],
        ],
        Arm::Eclipse => [
            [vec3(0.24, -0.24, -0.66), vec3(0.090, 0.040, 0.06)],
            [vec3(0.10, -0.25, -0.64), vec3(0.025, 0.020, 0.0)],
            [vec3(0.24, -0.38, -0.58), vec3(0.50, 0.45, 0.20)],
        ],
        // la mano del guanto sta alta, le dita già aperte verso ciò che si guarda
        Arm::Grasp => [
            [vec3(0.27, -0.25, -0.50), vec3(0.20, 0.42, 0.25)],
            [vec3(0.24, -0.22, -0.54), vec3(0.15, 0.50, 0.20)],
            [vec3(0.30, -0.38, -0.42), vec3(0.35, 0.10, 0.30)],
        ],
        Arm::Jack => [
            [vec3(0.12, -0.34, -0.58), vec3(0.26, -0.10, -0.12)],
            [vec3(0.12, -0.34, -0.58), vec3(0.26, -0.10, -0.12)],
            [vec3(0.06, -0.44, -0.50), vec3(0.95, 0.35, 0.10)],
        ],
        Arm::Founder => [GUARD, GUARD, [vec3(0.30, -0.36, -0.42), vec3(0.45, 0.50, -0.50)]],
        _ => return None,
    })
}
/// Quanto pesa: svelta ad arrivare in posa, e quanto passa oltre.
pub fn heft(arm: Arm) -> Option<(f32, f32)> {
    Some(match arm {
        Arm::Surge | Arm::Snare => (15.0, 0.62),
        Arm::Mixer => (12.0, 0.66),
        Arm::Seraph | Arm::Storm | Arm::Eclipse => (17.0, 0.62),
        Arm::Grasp => (19.0, 0.60),
        Arm::Jack => (16.0, 0.70),
        Arm::Founder => (48.0, 0.85),
        _ => return None,
    })
}
/// Il calcio nelle mani: indietro, su, attorno alla canna; e quanto si accumula in una raffica.
pub fn recoil(arm: Arm) -> Option<(f32, f32, f32, f32)> {
    Some(match arm {
        Arm::Mixer => (0.30, 0.22, 0.35, 0.12),
        Arm::Seraph => (0.18, 0.10, 0.20, 0.10),
        Arm::Storm => (1.6, 4.2, 2.6, 0.5),
        Arm::Eclipse => (4.0, 8.0, 3.0, 1.0),
        // questi il colpo lo danno col corpo, non lo prendono
        Arm::Grasp | Arm::Jack | Arm::Founder | Arm::Surge | Arm::Snare => (0.0, 0.0, 0.0, 0.0),
        _ => return None,
    })
}

const GUARD: [Vec3; 2] = [vec3(0.235, -0.27, -0.47), vec3(0.22, 0.42, -0.55)];
/// Il pugno che parte: quanto è steso, `since` secondi dopo.
fn jab(since: f32, big: bool) -> f32 {
    let (a, b, c) = if big { (0.075, 0.13, 0.36) } else { (0.050, 0.075, 0.22) };
    let out = (since / a).clamp(0.0, 1.0);
    out * out * (1.0 - span(since, b, c))
}
/// I due guanti da fonditore nello spazio di chi guarda, destro e sinistro.
pub fn fists(k: &Kit, since: f32, now: f32) -> [Transform; 2] {
    let m = |p: [Vec3; 2]| [p[0] * vec3(-1.0, 1.0, 1.0), p[1] * vec3(-1.0, 1.0, -1.0)];
    // il peso va da un piede all'altro: i pugni non stanno mai fermi
    let sway = |n: f32| vec3((now * 3.1 + n).sin() * 0.006, (now * 4.3 + n * 1.9).sin() * 0.009, 0.0);
    let mut r = set(GUARD);
    let mut l = set(m(GUARD));
    l.translation += vec3(0.02, -0.02, -0.07);
    let hit = [vec3(0.045, -0.115, -0.88), vec3(0.16, 0.06, 0.10)];
    let (blow, big) = (k.rack.blows, k.rack.blows == 4);
    let out = jab(since, big);
    if let Some(h) = &k.rack.hold {
        // la sinistra tiene per il collo, la destra si carica
        let grab = span(h.t, 0.0, 0.10);
        let shake = vec3((now * 31.0).sin(), (now * 37.0).sin(), 0.0) * 0.005;
        l = blend(l, set([vec3(-0.10, -0.15, -0.80) + shake, vec3(-0.10, 0.35, 0.35)]), grab);
        r = blend(r, set([vec3(0.34, -0.17, -0.30), vec3(0.30, 0.25, -0.75)]), grab);
    } else {
        match blow {
            2 => {
                l = blend(l, set(m(hit)), out);
                r.translation += vec3(0.03, 0.0, 0.07) * out;
            }
            // dal basso in alto
            4 => {
                let low = [vec3(0.20, -0.46, -0.50), vec3(0.10, 0.30, -0.9)];
                let high = [vec3(0.03, 0.02, -0.70), vec3(0.05, 1.05, -0.9)];
                let lift = (since / 0.10).clamp(0.0, 1.0);
                r = blend(r, blend(set(low), set(high), lift * lift), 1.0 - span(since, 0.16, 0.42));
                l.translation += vec3(-0.03, -0.03, 0.06) * out;
            }
            // le due mani che si chiudono
            5 => {
                let k = 1.0 - span(since, 0.12, 0.36);
                let shut = (since / 0.07).clamp(0.0, 1.0);
                r = blend(r, set([vec3(0.20 - 0.10 * shut, -0.13, -0.78), vec3(1.15, 0.10, -0.3)]), k);
                l = blend(l, set([vec3(-0.20 + 0.10 * shut, -0.13, -0.78), vec3(-1.15, 0.10, 0.3)]), k);
            }
            _ => {
                r = blend(r, set(hit), out);
                l.translation += vec3(-0.03, 0.0, 0.07) * out;
            }
        }
    }
    r.translation += sway(0.0);
    l.translation += sway(1.7);
    [r, l]
}

/// Quanto è avanti la ricarica, zero se non ricarica.
fn done(arm: Arm, k: &Kit) -> f32 {
    let all = arm.feed().map_or(0.0, |f| f.reload);
    if k.reload > 0.0 && all > 0.0 { 1.0 - (k.reload / all).clamp(0.0, 1.0) } else { 0.0 }
}

/// Il lancio del Cappio: quanto il braccio è alzato a farla girare, quanto è tirato indietro, quanto è arrivato avanti.
fn toss(k: &Kit) -> [f32; 3] {
    let r = &k.ring;
    if let Some(t) = r.load {
        let w = r.whip.unwrap_or(0.0) / WHIP;
        return [span(t, 0.0, RAISE), span(w, 0.0, 0.45) * (1.0 - span(w, 0.45, 1.0)), span(w, 0.40, 1.0)];
    }
    [0.0, 0.0, if r.away { 1.0 } else { 0.0 }]
}

/// Le pose che prende davanti agli occhi, e quanto conta ognuna adesso: ricariche, e ciò che si fa tenendo premuto.
pub fn nurse(arm: Arm, k: &Kit, since: f32, now: f32) -> Vec<([Vec3; 2], f32)> {
    let u = done(arm, k);
    match arm {
        // giunte al petto mentre l'aureola si accende, che tremano; allo scoppio si spalancano
        Arm::Surge => {
            let Some(t) = k.ring.load else {
                let on = span(k.ring.since, 0.0, 0.08) * (1.0 - span(k.ring.since, 0.55, 1.0));
                return vec![([vec3(0.71, -0.22, -0.30), vec3(0.0, 0.35, 0.0)], on)];
            };
            let buzz = vec3((now * 79.0).sin(), (now * 93.0).cos(), (now * 87.0).sin()) * 0.006 * span(t, LOAD * 0.3, LOAD);
            vec![([vec3(0.06, -0.26, -0.42) + buzz, vec3(0.0, 0.90, 0.0)], span(t, 0.0, 0.22))]
        }
        // su, a farla girare, poi la frustata in avanti
        Arm::Snare => {
            let [up, back, fore] = toss(k);
            vec![
                ([vec3(0.30, 0.10, -0.60), vec3(0.0, 0.10, 0.0)], up),
                ([vec3(0.42, 0.10, -0.40), vec3(-0.20, 0.50, 0.0)], back),
                ([vec3(0.06, -0.16, -0.92), vec3(0.20, -0.70, 0.10)], fore * (1.0 - span(k.ring.since, 0.30, 0.70))),
            ]
        }
        // la si tiene sul ginocchio e si pompa: una canna a ogni colpo di mantice
        Arm::Mixer if u > 0.0 => vec![
            // la tramoggia verso chi guarda
            ([vec3(0.20, -0.35, -0.62), vec3(0.45, 0.28, 0.20)], hill(u, 0.0, 0.16, 0.56, 0.74)),
            ([vec3(0.20, -0.42, -0.60), vec3(0.45, 0.20, 0.24)], hill(u, 0.42, 0.50, 0.53, 0.64)),
            // il tamburo che impasta tira da una parte
            ([vec3(0.28, -0.36, -0.62), vec3(0.20, 0.16, -0.22)], hill(u, 0.60, 0.74, 0.84, 1.0)),
        ],
        Arm::Seraph if u > 0.0 => vec![
            ([vec3(0.13, -0.20, -0.58), vec3(0.50, 0.32, 0.30)], hill(u, 0.0, 0.18, 0.66, 0.86)),
            ([vec3(0.13, -0.25, -0.58), vec3(0.50, 0.24, 0.34)], hill(u, 0.44, 0.52, 0.55, 0.66)),
        ],
        Arm::Storm if u > 0.0 => vec![([vec3(0.14, -0.17, -0.52), vec3(0.34, 0.22, 0.10)], hill(u, 0.0, 0.16, 0.80, 0.98))],
        Arm::Eclipse if u > 0.0 => vec![
            ([vec3(0.14, -0.19, -0.58), vec3(0.42, 0.24, 0.16)], hill(u, 0.0, 0.16, 0.72, 0.92)),
            // il buio, appena dentro, pesa
            ([vec3(0.15, -0.27, -0.60), vec3(0.36, -0.16, 0.10)], hill(u, 0.60, 0.68, 0.74, 0.90)),
        ],
        Arm::Grasp => {
            let Some(h) = &k.rack.hold else {
                // lanciato: il braccio si stende
                return vec![([vec3(0.16, -0.14, -0.74), vec3(0.05, 1.00, 0.05)], hill(since, 0.0, 0.04, 0.10, 0.34))];
            };
            // il palmo verso chi è preso, e il braccio va dove va lui
            let whip = h.v * 0.0035;
            let hot = k.rack.heat.powi(2) * 0.010;
            let shake = vec3((now * 53.0).sin(), (now * 61.0).cos(), 0.0) * hot;
            let at = vec3(0.15, -0.20, -0.66) + (shake + vec3(0.0, whip.y, 0.0)).clamp_length_max(0.06);
            vec![([at, vec3(0.06, 0.92 + whip.y * 2.0, 0.12)], span(h.t, 0.0, 0.10))]
        }
        Arm::Jack if k.rack.drill > 0.0 => {
            let on = span(k.rack.drill, 0.0, 0.20);
            let buzz = vec3((now * 83.0).sin(), (now * 97.0).cos(), (now * 89.0).sin()) * 0.0045 * span(k.rack.drill, 0.18, 0.26);
            vec![([vec3(0.05, -0.27, -0.66) + buzz, vec3(0.045, 0.030, 0.0) + buzz * 1.5], on)]
        }
        _ => vec![],
    }
}
/// I colpi secchi già avvenuti nella ricarica, come `tools::beats`.
pub fn beats(arm: Arm, k: &Kit) -> Vec<(f32, f32, f32)> {
    let all: &[(f32, (f32, f32, f32))] = match arm {
        Arm::Mixer => &[(0.16, (0.8, 0.2, 0.002)), (0.50, (-3.0, 0.8, -0.011)), (0.68, (1.6, 0.4, 0.005))],
        Arm::Seraph => &[(0.14, (1.0, 0.2, 0.002)), (0.52, (-2.4, 0.5, -0.007)), (0.74, (1.8, 0.4, 0.005))],
        Arm::Storm => &[(0.28, (-1.2, 0.2, -0.003)), (0.46, (-1.4, 0.3, -0.004)), (0.64, (-1.6, 0.3, -0.005)), (0.84, (2.2, 0.6, 0.008))],
        Arm::Eclipse => &[(0.14, (0.8, 0.2, 0.002)), (0.60, (-3.4, 0.4, -0.012)), (0.82, (1.8, 0.4, 0.006))],
        _ => return vec![],
    };
    let u = done(arm, k);
    if u <= 0.0 { vec![] } else { all.iter().filter(|b| u >= b.0).map(|b| b.1).collect() }
}

pub fn moves(arm: Arm, k: &Kit, since: f32, now: f32) -> Moves {
    let model = made(arm).unwrap();
    let grip = grips(arm)[1];
    let u = done(arm, k);
    let mag = arm.nth().map_or(0, |n| k.rack.mag[n]);
    let home: [Transform; PARTS] = std::array::from_fn(|n| rest(model, n));
    let mut parts = home;
    let gone = |t: Transform| t.with_scale(Vec3::ZERO);
    // un giro intero che parte in fretta e si spegne: quando finisce è di nuovo al suo posto, e non salta
    let whirl = |turns: f32, fast: f32| TAU * turns * (1.0 - (-since * fast).exp());
    let still = Moves {
        gun: Transform::IDENTITY,
        rest: (Transform::IDENTITY, 0.0),
        left: (grip, 0.0),
        belt: 0.0,
        heave: Vec3::ZERO,
        fed: None,
        look: 0.0,
        parts,
        load: 0.0,
    };
    // la sinistra va alla cintura, prende qualcosa e lo porta qui
    let fetch = |at: Transform, item: usize, point: Vec3, drop: f32| {
        let belt = hill(u, 0.06, 0.20, 0.24, 0.36);
        let feed = hill(u, 0.24, 0.38, drop + 0.06, drop + 0.20);
        (Moves { left: (at, feed), belt, fed: (u > 0.18 && u < drop).then_some((item, point)), ..still }, u > 0.18 && u < drop)
    };
    match arm {
        Arm::Surge | Arm::Snare => {
            // l'Onda la fa l'aureola che si ha in testa: le mani restano vuote. Quella del Cappio gira attorno all'indice alzato
            let (charge, turn) = (k.ring.whirl().unwrap_or(0.0), k.ring.turn * TAU);
            let up = span(k.ring.load.unwrap_or(0.0), 0.0, RAISE);
            let big = 1.0 + up * (1.3 + 1.0 * charge);
            // non gira in piano: più va piano più ciondola. Presa velocità si stacca dal dito e ci gira sopra, inclinata verso chi guarda
            let flip = k.ring.whip.unwrap_or(0.0) / WHIP;
            let sag = Quat::from_rotation_x(0.50 * up * (1.0 - flip)) * Quat::from_rotation_y(turn) * Quat::from_rotation_z(0.30 - 0.22 * up);
            let c = vec3(0.0, 0.115 + 0.34 * up, -0.015) + sag * vec3(-HOOP * big * (0.88 - 0.68 * up), 0.0, 0.0);
            parts[1] = Transform::from_translation(c).with_rotation(sag * Quat::from_rotation_y(turn * 0.7)).with_scale(Vec3::splat(big));
            if arm == Arm::Surge || k.ring.away || k.ring.wait > 0.0 {
                parts[1] = gone(parts[1]);
            }
            if arm == Arm::Surge {
                // le mani si muovono ognuna per conto suo: giunte mentre l'aureola si accende, spalancate allo scoppio
                let wide = match k.ring.load {
                    Some(t) => 0.46 - 0.34 * span(t, 0.0, 0.25),
                    None => 0.12 + 1.30 * span(k.ring.since, 0.0, 0.09) - 0.96 * span(k.ring.since, 0.55, 1.0),
                };
                let mut grip = grip;
                grip.translation.x = -wide;
                return Moves { left: (grip, 1.0), parts, ..still };
            }
            let [up, back, fore] = toss(k);
            let rest = 1.0 - span(k.ring.since, 0.30, 0.75) * k.ring.away as i32 as f32;
            let pose = |p: Vec3, yaw: f32, lift: f32, roll: f32| Transform::from_translation(p).with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, lift, roll));
            // il braccio in alto fa piccoli cerchi col disco; poi dietro la spalla, poi tutto avanti, e la mano prosegue oltre
            let high = pose(vec3(0.36 + 0.05 * turn.cos(), 1.16, -0.12 + 0.05 * turn.sin()), 0.0, 0.0, 0.0);
            let behind = pose(vec3(0.60, 0.86, 0.16), -0.25, 0.45, 0.0);
            let after = span(k.ring.since, 0.0, 0.22) * k.ring.away as i32 as f32;
            let front = blend(pose(vec3(0.16, 0.56, -0.95), 0.10, -0.75, 0.0), pose(vec3(-0.22, 0.10, -0.78), 0.50, -1.15, 0.20), after);
            let at = blend(blend(high, behind, back), front, fore);
            // tutto il corpo: si arcua, poi ci va dietro
            let heave = vec3(-0.10 * up - 0.16 * back + 0.40 * fore, -0.30 * back + 0.45 * fore, -0.10 * up + 0.10 * fore) * rest;
            Moves { rest: (at, up.max(fore) * rest), heave, parts, ..still }
        }
        Arm::Mixer => {
            parts[1].rotation *= Quat::from_rotation_y(now * 1.3 + 7.0 * since.min(0.1) + TAU * 3.0 * span(u, 0.50, 0.98));
            // il blocco di calce, calcato a fondo nella tramoggia
            let push = span(u, 0.42, 0.50);
            let mouth = vec3(0.0, 0.255 - 0.075 * push, 0.100);
            let (o, shown) = fetch(lay(mouth + vec3(0.0, 0.045, 0.0), vec3(0.0, -1.0, 0.1), vec3(0.75, 0.0, -0.65), -1.0), 2, vec3(0.0, 0.045, 0.0), 0.54);
            parts[2] = Transform::from_translation(mouth);
            if !shown {
                parts[2] = gone(parts[2]);
            }
            let heave = vec3(0.16 * hill(u, 0.42, 0.50, 0.53, 0.64), 0.16 * o.left.1, 0.0);
            Moves { heave, look: hill(u, 0.02, 0.16, 0.55, 0.75), parts, ..o }
        }
        Arm::Seraph => {
            // sputando fuoco le sei ali si spalancano e fremono
            let fire = 1.0 - span(since, 0.06, 0.45);
            let open = 0.72 + 0.62 * fire + fire * 0.05 * (now * 71.0).sin() + 0.03 * (now * 1.9).sin();
            let c = vec3(0.0, 0.030, -0.262);
            let s = vec3(open, open, 1.0);
            parts[1] = Transform::from_translation(c - c * s).with_scale(s);
            // un'ampolla nuova, avvitata sopra
            let push = span(u, 0.44, 0.52);
            let top = vec3(0.0, 0.300 - 0.060 * push, 0.055);
            let turn = Quat::from_rotation_y(1.2 * span(u, 0.52, 0.64));
            let hand = lay(top + Vec3::Y * 0.03, Vec3::NEG_Y, turn * vec3(0.9, 0.0, -0.45), -1.0);
            let (o, shown) = fetch(hand, 2, vec3(0.0, 0.03, 0.0), 0.66);
            parts[2] = Transform::from_translation(top);
            if !shown {
                parts[2] = gone(parts[2]);
            }
            Moves { heave: vec3(0.10 * hill(u, 0.44, 0.52, 0.55, 0.66), 0.18 * o.left.1, 0.0), look: hill(u, 0.02, 0.16, 0.66, 0.86), parts, ..o }
        }
        Arm::Storm => {
            // tre spinte di palmo all'aureola: ognuna la fa girare più forte
            let strokes: f32 = [0.20, 0.38, 0.56].iter().map(|a| span(u, *a, a + 0.11)).sum();
            let again: f32 = [0.31, 0.49].iter().map(|a| span(u, *a, a + 0.07)).sum();
            let spin = now * 0.8 + whirl(2.0, 3.5) + strokes * strokes * TAU / 3.0 * 2.0;
            let axis = vec3(0.0, 0.030, 0.0);
            parts[1] = Transform::from_translation(axis) * Transform::from_rotation(Quat::from_rotation_z(-spin)) * Transform::from_translation(-axis);
            let x = strokes - again;
            let hand = lay(vec3(-0.10 + 0.17 * x, 0.120 + 0.03 * (x * PI).sin(), -0.300), vec3(0.15, -1.0, 0.0), vec3(0.35, 0.0, -1.0), -1.0);
            let on = hill(u, 0.06, 0.20, 0.68, 0.84);
            Moves { left: (hand, on), heave: vec3(0.04, 0.18 * on, 0.0), look: on, parts, ..still }
        }
        Arm::Eclipse => {
            parts[1].rotation = Quat::from_rotation_z(now * 0.35 + whirl(1.0, 1.6) + TAU * span(u, 0.55, 1.0));
            // il buio nuovo arriva dal palmo, e l'anello se lo prende
            let suck = span(u, 0.46, 0.60);
            let c = home[2].translation;
            let from = c + vec3(-0.03, 0.06, -0.16) * (1.0 - suck);
            let hand = lay(c + vec3(-0.05, 0.09, -0.20) - vec3(0.06, 0.0, 0.0) * span(u, 0.56, 0.66), vec3(0.25, -0.35, 1.0), vec3(0.8, 0.6, 0.0), -1.0);
            let (o, _) = fetch(hand, 2, vec3(0.03, 0.02, -0.02), 0.46);
            let beat = 1.0 + 0.05 * (now * 3.0).sin();
            let big = if u > 0.0 { 0.45 * span(u, 0.18, 0.24) + 0.55 * suck } else if mag > 0 { beat } else { 0.0 };
            parts[2].translation = if u > 0.0 { from } else { c };
            parts[2].scale = Vec3::splat(big);
            Moves { heave: vec3(0.05, 0.20 * o.left.1, 0.0), look: hill(u, 0.02, 0.16, 0.66, 0.90), parts, ..o }
        }
        Arm::Grasp => {
            let (on, heat) = (k.rack.hold.as_ref().map_or(0.0, |h| span(h.t, 0.0, 0.25)), k.rack.heat);
            parts[1].rotation = Quat::from_rotation_z(now * 0.9 + k.rack.hold.as_ref().map_or(0.0, |h| h.t * 5.0));
            parts[1].scale = vec3(1.0, 1.0, 1.0 + 1.6 * on);
            // quando scotta o tira forte ci vuole anche l'altra mano
            Moves { left: (grip, 1.0), belt: 0.0, heave: vec3(0.06 * on, 0.0, 0.0), look: 0.15 * heat, parts, ..still }
        }
        Arm::Jack => {
            let run = span(k.rack.drill, 0.14, 0.22);
            parts[1].translation.z = -0.060 * run * (0.5 + 0.5 * (now * TAU / 0.11).sin()) - 0.02 * run;
            Moves { heave: vec3(0.20 * run, 0.0, 0.0), parts, ..still }
        }
        _ => {
            let out = jab(since, k.rack.blows == 4);
            Moves { heave: vec3(0.10 * out, if k.rack.blows == 2 { -0.30 } else { 0.30 } * out, 0.0), parts, ..still }
        }
    }
}
/// Quanto la sinistra sta sull'arma: la Presa la vuole solo mentre tiene qualcuno.
pub fn helped(arm: Arm, k: &Kit) -> f32 {
    match arm {
        Arm::Grasp => k.rack.hold.as_ref().map_or(0.0, |h| span(h.t, 0.10, 0.45)),
        Arm::Snare => 0.0,
        _ => 1.0,
    }
}
