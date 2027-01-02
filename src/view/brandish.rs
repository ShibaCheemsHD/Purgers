//! Come si tengono e come si muovono le armi nuove: prese, pose in prima persona, tempi della ricarica, pezzi che girano.
//! Sono solo numeri nello spazio dell'arma o di chi guarda: le molle che danno il peso stanno in `own.rs` e `motion.rs`.
use super::arsenal::{Made, rest};
use super::motion::{blend, span};
use super::tools::{Moves, PARTS};
use crate::sim::Arm;
use crate::sim::arms::Kit;
use bevy::math::{EulerRot, Mat3, Quat, Vec3, vec3};
use bevy::prelude::Transform;
use std::f32::consts::{PI, TAU};

/// Un'arma che spruzza non si accende e si spegne: prende giri e li perde.
#[derive(Clone, Copy, Default)]
pub struct Spool {
    /// 0 ferma, 1 a pieno regime.
    pub warm: f32,
    /// Quanto ha girato finora, in radianti.
    pub turned: f32,
    /// Da quanto spruzza senza smettere, e da quanto ha smesso.
    pub run: f32,
    pub idle: f32,
}
impl Spool {
    pub fn step(&mut self, arm: Arm, since: f32, dt: f32) {
        if matches!(arm, Arm::Seraph | Arm::Mixer) && since < 0.10 {
            (self.run, self.idle) = (self.run + dt, 0.0);
            self.warm += (1.0 - self.warm) * (1.0 - (-dt * 5.0).exp());
        } else {
            (self.run, self.idle) = (0.0, self.idle + dt);
            self.warm *= (-dt * 2.4).exp();
        }
        self.turned = (self.turned + dt * (0.5 + 12.0 * self.warm)) % (TAU * 60.0);
    }
}
/// I punti dell'arma da cui esce qualcosa oltre alla bocca: scarichi, isolatori, la fiammella, le nocche.
pub fn spots(arm: Arm) -> &'static [Vec3] {
    match arm {
        Arm::Seraph => const { &[super::arsenal::PILOT] },
        Arm::Storm => const { &[vec3(0.0, 0.05, 0.02), vec3(0.0, 0.05, -0.20), vec3(0.0, 0.05, -0.34), vec3(0.0, 0.05, -0.46), vec3(0.0, 0.05, -0.56)] },
        Arm::Jack => const { &[vec3(0.125, 0.145, 0.03), vec3(-0.125, 0.145, 0.03)] },
        Arm::Founder => const { &[vec3(0.0, 0.006, -0.24), vec3(0.0, 0.12, 0.058)] },
        _ => &[],
    }
}

/// Il modello di un'arma nuova.
pub fn made(arm: Arm) -> Option<Made> {
    arm.nth().map(|k| Made::ALL[k])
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
    [arm == Arm::Founder; 2]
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
        Arm::Mixer => [at(vec3(0.0, -0.140, 0.079), up - 0.23), at(vec3(0.0, -0.175, -0.337), up)],
        Arm::Seraph => [at(vec3(0.0, -0.080, 0.043), up - 0.21), at(vec3(-0.040, -0.100, 0.020), up - 0.21)],
        Arm::Storm => [at(vec3(0.0, -0.082, 0.043), up - 0.21), at(vec3(-0.040, -0.102, 0.020), up - 0.21)],
        Arm::Eclipse => [at(vec3(0.0, -0.060, 0.053), up - 0.21), at(vec3(-0.040, -0.080, 0.030), up - 0.21)],
        Arm::Jack => [lay(vec3(0.19, 0.0, 0.194), Vec3::NEG_Y, Vec3::NEG_Z, 1.0), lay(vec3(-0.19, 0.0, 0.194), Vec3::NEG_Y, Vec3::NEG_Z, -1.0)],
        _ => [wear(1.0), Transform::from_translation(vec3(-0.42, 0.0, 0.0)) * wear(-1.0)],
    }
}
pub fn play(arm: Arm) -> [f32; 2] {
    match arm {
        Arm::Mixer => [0.45, 1.4],
        Arm::Founder => [0.0, 0.0],
        Arm::Jack => [1.0, 1.0],
        _ => [0.35, 1.0],
    }
}
pub fn bulk(arm: Arm) -> &'static [(Vec3, f32)] {
    match arm {
        Arm::Mixer => const { &[(vec3(0.0, 0.08, 0.06), 0.13), (vec3(0.0, 0.08, -0.37), 0.20)] },
        Arm::Jack => const { &[(vec3(0.0, 0.0, 0.10), 0.08), (vec3(0.0, 0.0, -0.12), 0.09), (vec3(0.0, 0.0, -0.40), 0.14)] },
        Arm::Founder => const { &[(vec3(0.0, 0.0, 0.10), 0.09)] },
        _ => const { &[(vec3(0.0, 0.05, -0.02), 0.08), (vec3(0.0, 0.04, -0.28), 0.07)] },
    }
}
pub fn tip(arm: Arm) -> Vec3 {
    match arm {
        Arm::Mixer => vec3(0.0, 0.14, -0.74),
        Arm::Seraph => vec3(0.0, 0.030, -0.35),
        Arm::Storm => vec3(0.0, 0.050, -0.66),
        Arm::Eclipse => vec3(0.0, 0.050, -0.30),
        Arm::Jack => vec3(0.0, 0.0, -0.90),
        _ => vec3(0.0, 0.0, -0.24),
    }
}

/// Prima persona, nello spazio di chi guarda: al fianco, in mira, di corsa. Dove sta l'arma; giro, alzata, inclinazione.
pub fn poses(arm: Arm) -> Option<[[Vec3; 2]; 3]> {
    Some(match arm {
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
            [vec3(0.27, -0.27, -0.64), vec3(0.060, 0.040, 0.04)],
            [vec3(0.14, -0.25, -0.62), vec3(0.020, 0.020, 0.0)],
            [vec3(0.23, -0.37, -0.56), vec3(0.50, 0.50, 0.20)],
        ],
        Arm::Eclipse => [
            [vec3(0.24, -0.24, -0.66), vec3(0.090, 0.040, 0.06)],
            [vec3(0.10, -0.25, -0.64), vec3(0.025, 0.020, 0.0)],
            [vec3(0.24, -0.38, -0.58), vec3(0.50, 0.45, 0.20)],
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
        Arm::Mixer => (12.0, 0.66),
        Arm::Seraph | Arm::Storm | Arm::Eclipse => (17.0, 0.62),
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
        Arm::Jack | Arm::Founder => (0.0, 0.0, 0.0, 0.0),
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
    if k.rack.hold.is_none() && blow > 0 {
        // all'arrivo il ferro trema, poi il peso se lo riporta indietro oltre la guardia prima di fermarsi
        let n = since - if big { 0.085 } else { 0.055 };
        let ring = if n > 0.0 { (-n * 26.0).exp() * if big { 0.030 } else { 0.018 } } else { 0.0 };
        let heavy = vec3(0.0, -0.045, 0.085) * hill(since, 0.15, 0.26, 0.29, 0.55) * if big { 1.5 } else { 1.0 };
        let shudder = vec3((n * 190.0).sin(), (n * 230.0).cos(), 0.0) * ring;
        // attraversa il bersaglio: il diretto finisce dall'altra parte, non torna per la stessa strada
        let across = hill(since, 0.055, 0.11, 0.12, 0.30);
        if blow != 2 {
            r.translation += shudder + heavy + if matches!(blow, 1 | 3) { vec3(-0.11, -0.05, 0.05) * across } else { Vec3::ZERO };
            r.rotation = Quat::from_rotation_z(0.45 * across) * r.rotation;
        }
        if matches!(blow, 2 | 5) {
            l.translation += shudder + heavy + if blow == 2 { vec3(0.11, -0.05, 0.05) * across } else { Vec3::ZERO };
            l.rotation = Quat::from_rotation_z(-0.45 * across) * l.rotation;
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

/// Le pose che prende davanti agli occhi, e quanto conta ognuna adesso: ricariche, e ciò che si fa tenendo premuto.
pub fn nurse(arm: Arm, k: &Kit, since: f32, now: f32) -> Vec<([Vec3; 2], f32)> {
    let u = done(arm, k);
    match arm {
        // la si tiene sul ginocchio e si pompa: una canna a ogni colpo di mantice
        Arm::Mixer if u > 0.0 => vec![
            // la tramoggia verso chi guarda
            ([vec3(0.20, -0.35, -0.62), vec3(0.45, 0.28, 0.20)], hill(u, 0.0, 0.16, 0.56, 0.74)),
            ([vec3(0.20, -0.42, -0.60), vec3(0.45, 0.20, 0.24)], hill(u, 0.42, 0.50, 0.53, 0.64)),
            // il tamburo che impasta tira da una parte
            ([vec3(0.28, -0.36, -0.62), vec3(0.20, 0.16, -0.22)], hill(u, 0.60, 0.74, 0.84, 1.0)),
        ],
        Arm::Seraph if u > 0.0 => vec![
            ([vec3(0.15, -0.32, -0.76), vec3(0.50, 0.26, 0.30)], hill(u, 0.0, 0.18, 0.66, 0.86)),
            ([vec3(0.15, -0.38, -0.76), vec3(0.50, 0.18, 0.34)], hill(u, 0.44, 0.52, 0.55, 0.66)),
        ],
        Arm::Storm if u > 0.0 => vec![([vec3(0.14, -0.17, -0.52), vec3(0.34, 0.22, 0.10)], hill(u, 0.0, 0.16, 0.80, 0.98))],
        Arm::Eclipse if u > 0.0 => vec![
            ([vec3(0.14, -0.19, -0.58), vec3(0.42, 0.24, 0.16)], hill(u, 0.0, 0.16, 0.72, 0.92)),
            // il buio, appena dentro, pesa
            ([vec3(0.15, -0.27, -0.60), vec3(0.36, -0.16, 0.10)], hill(u, 0.60, 0.68, 0.74, 0.90)),
        ],
        Arm::Jack if k.rack.drill > 0.0 => {
            let on = span(k.rack.drill, 0.0, 0.20);
            let buzz = vec3((now * 83.0).sin(), (now * 97.0).cos(), (now * 89.0).sin()) * 0.0045 * span(k.rack.drill, 0.18, 0.26);
            // piantata a terra: la punta scende, i manici restano davanti al petto
            let down = (k.rack.lean / 0.9).clamp(0.0, 1.0);
            let at = vec3(0.05, -0.27, -0.66).lerp(vec3(0.03, -0.25, -0.80), down);
            vec![([at + buzz, vec3(0.045, 0.030 - 0.95 * k.rack.lean, 0.0) + buzz * 1.5], on)]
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

pub fn moves(arm: Arm, k: &Kit, since: f32, now: f32, spool: Spool) -> Moves {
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
        Arm::Mixer => {
            parts[1].rotation *= Quat::from_rotation_y(spool.turned + TAU * 3.0 * span(u, 0.50, 0.98));
            // il blocco di calce, calcato a fondo nella tramoggia
            let push = span(u, 0.42, 0.50);
            let mouth = vec3(0.0, 0.255 - 0.075 * push, 0.100);
            let (o, shown) = fetch(lay(mouth + vec3(0.0, 0.045, 0.0), vec3(0.0, -1.0, 0.1), vec3(0.75, 0.0, -0.65), -1.0), 2, vec3(0.0, 0.045, 0.0), 0.54);
            parts[2] = Transform::from_translation(mouth);
            if !shown {
                parts[2] = gone(parts[2]);
            }
            let heave = vec3(0.16 * hill(u, 0.42, 0.50, 0.53, 0.64) + 0.03 * spool.warm, 0.16 * o.left.1, 0.0);
            Moves { heave, look: hill(u, 0.02, 0.16, 0.55, 0.75), parts, ..o }
        }
        Arm::Seraph => {
            // sputando fuoco le sei ali si spalancano e fremono
            let fire = 1.0 - span(since, 0.06, 0.45);
            // all'accensione scattano oltre e tornano; spegnendosi si richiudono a colpetti
            let snap = if spool.run > 0.0 { 0.55 * (-spool.run * 8.0).exp() * (spool.run * 30.0).cos() } else { 0.16 * (-spool.idle * 5.0).exp() * (spool.idle * 24.0).sin() };
            // avvitata l'ampolla, le prova
            let test = hill(u, 0.76, 0.81, 0.86, 0.96);
            let open = 0.66 + 0.66 * fire.max(test) + snap + spool.warm * 0.06 * (now * 71.0).sin() + 0.03 * (now * 1.9).sin();
            let c = vec3(0.0, 0.030, -0.262);
            let s = vec3(open, open, 1.0 - 0.12 * fire);
            // e prendono a girare attorno alla bocca come una turbina
            let wheel = Quat::from_rotation_z(spool.turned + 2.0 * test);
            parts[1] = Transform { translation: c - wheel * (c * s), rotation: wheel, scale: s };
            // la fiammella trema, e si sdraia in avanti quando il getto se la tira dietro
            let lick = 1.0 + 0.16 * (now * 17.0).sin() + 0.12 * (now * 29.0).sin();
            parts[3].scale = vec3(1.0 - 0.3 * (lick - 1.0), 1.0 - 0.3 * (lick - 1.0), lick * (1.25 + 0.9 * spool.warm));
            parts[3].rotation = Quat::from_euler(EulerRot::XYZ, 0.35 * (1.0 - spool.warm) + 0.12 * (now * 11.0).sin(), 0.16 * (now * 13.0).sin(), 0.0);
            // l'olio cala, sciaborda, e con l'ampolla nuova risale
            let full = arm.feed().map_or(1.0, |f| mag as f32 / f.size as f32);
            let level = if u > 0.0 { full + (1.0 - full) * span(u, 0.54, 0.76) } else { full };
            let slosh = Quat::from_euler(EulerRot::XYZ, 0.05 * (now * 3.3).sin() + 0.05 * spool.warm * (now * 23.0).sin(), 0.0, 0.05 * (now * 2.7).cos());
            parts[4].rotation *= slosh;
            parts[4].scale = vec3(0.55 + 0.45 * level.sqrt(), level.max(0.02), 0.55 + 0.45 * level.sqrt());
            // un'ampolla nuova, avvitata sopra
            let push = span(u, 0.44, 0.52);
            let top = vec3(0.0, 0.300 - 0.060 * push, 0.055);
            let turn = Quat::from_rotation_y(-0.9 * span(u, 0.52, 0.64));
            // presa di fianco, dal basso: di sopra il dorso della mano copriva mezzo schermo e l'ampolla con lui
            let hand = lay(top + turn * vec3(-0.055, 0.02, 0.0), turn * vec3(1.0, -0.1, 0.0), vec3(0.1, 0.75, -0.65), -1.0);
            let (o, shown) = fetch(hand, 2, vec3(0.0, 0.03, 0.0), 0.66);
            parts[2] = Transform::from_translation(top);
            if !shown {
                parts[2] = gone(parts[2]);
            }
            Moves { heave: vec3(0.10 * hill(u, 0.44, 0.52, 0.55, 0.66) + 0.07 * spool.warm, 0.18 * o.left.1, 0.0), look: hill(u, 0.02, 0.16, 0.66, 0.86), parts, ..o }
        }
        Arm::Storm => {
            // tre spinte di palmo alla banderuola: ognuna la fa girare più forte
            let strokes: f32 = [0.20, 0.38, 0.56].iter().map(|a| span(u, *a, a + 0.11)).sum();
            let again: f32 = [0.31, 0.49].iter().map(|a| span(u, *a, a + 0.07)).sum();
            // a riposo dondola al vento, di tre quarti verso chi guarda; a ogni scarica gira impazzita
            let sway = 0.62 + 0.16 * (now * 1.3).sin() + 0.07 * (now * 3.1).sin();
            let spin = sway + whirl(3.0, 3.2) + strokes * strokes * TAU / 3.0 * 2.0;
            parts[1].rotation = Quat::from_rotation_y(spin);
            let x = strokes - again;
            let hand = lay(vec3(-0.13 + 0.12 * x, 0.160, -0.120 + 0.05 * (x * PI).sin()), vec3(0.35, 0.0, -1.0), vec3(1.0, 0.25, 0.1), -1.0);
            let on = hill(u, 0.06, 0.20, 0.68, 0.84);
            Moves { left: (hand, on), heave: vec3(0.04, 0.10 * on, 0.0), look: on, parts, ..still }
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
            // girata: la raggiera fa mezzo giro su se stessa, e in mezzo c'è la luce di ciò che ha mangiato
            let over = span(k.rack.flip, 0.0, 0.32);
            let pale = if k.rack.pale { over } else { 1.0 - over };
            parts[1].rotation = Quat::from_rotation_y(PI * pale) * parts[1].rotation;
            let full = if k.rack.belly.is_empty() { 0.0 } else { 0.35 + 0.65 * (k.rack.belly.len() as f32 / 16.0).min(1.0) };
            // ogni colpo la raggiera si stringe sul buio e scoppia in fuori; girandola si raccoglie a metà strada
            let burst = if mag > 0 || k.rack.pale || since < 1.0 { 0.62 * hill(since, 0.02, 0.09, 0.10, 0.75) - 0.30 * hill(since, 0.0, 0.01, 0.015, 0.05) } else { 0.0 };
            let fold = 0.34 * hill(k.rack.flip, 0.0, 0.12, 0.16, 0.42);
            let wide = 1.0 + burst - fold + 0.16 * hill(u, 0.56, 0.62, 0.64, 0.80);
            parts[1].scale = vec3(wide, wide, 1.0);
            // il nero si tira dietro l'arma, il bianco la respinge addosso
            let tug = hill(since, 0.0, 0.05, 0.08, 0.55) * if k.rack.pale { 0.085 } else { -0.095 };
            let gun = Transform::from_xyz(0.0, 0.0, tug).with_rotation(Quat::from_rotation_z(0.75 * hill(k.rack.flip, 0.0, 0.14, 0.18, 0.46)));
            parts[2].scale = Vec3::splat(big * (1.0 - pale));
            parts[3].scale = Vec3::splat(full * pale * (1.0 + 0.07 * (now * 11.0).sin()));
            Moves { gun, heave: vec3(0.05, 0.20 * o.left.1, 0.0), look: hill(u, 0.02, 0.16, 0.66, 0.90), parts, ..o }
        }
        Arm::Jack => {
            let run = span(k.rack.drill, 0.14, 0.22);
            // la punta schizza fuori a ogni colpo e rientra più piano: non un'onda, una martellata
            let beat = ((k.rack.drill - 0.22) / 0.11).max(0.0).fract();
            parts[1].translation.z = -(0.090 * (-beat * 3.2).exp() + 0.01) * run;
            Moves { heave: vec3(0.20 * run, 0.0, 0.0), parts, ..still }
        }
        _ => {
            let out = jab(since, k.rack.blows == 4);
            Moves { heave: vec3(0.10 * out, if k.rack.blows == 2 { -0.30 } else { 0.30 } * out, 0.0), parts, ..still }
        }
    }
}
