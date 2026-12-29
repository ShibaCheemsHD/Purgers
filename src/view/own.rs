//! In prima persona: le braccia di chi gioca, l'arma che portano e i gesti con cui chiamano i miracoli. Qui ci sono solo conti,
//! come in `motion.rs`: esce dove sta ogni pezzo nello spazio di chi guarda (x a destra, y in alto, z negativa in avanti, metri).
//!
//! L'arma sta dove la porta il corpo, e le mani ci stanno sopra esatte. Chiamando un miracolo l'arma esce dal quadro e le mani
//! restano libere: ognuna segue una fila di pose (`gesture`), addolcita da una molla, così un gesto si tronca ovunque.
use super::motion::{Pose, Spring, blend, reach, span};
use super::suit::{ARM, PALM};
use super::tools;
use crate::sim::deck::Wonder;
use crate::sim::miracle::Leap;
use crate::sim::plow::{self, DONE, HIT};
use crate::sim::{Arm, Player, hand};
use bevy::math::{EulerRot, Mat3, Quat, Vec3, Vec3Swizzles, vec3};
use bevy::prelude::Transform;
use std::f32::consts::TAU;

/// Quanto dura avvolgersi una garza, e quante fasce restano sul braccio.
pub const MEND: f32 = 2.0;
pub const BANDS: usize = 7;
/// Quanti giri fa la mano attorno al pugno.
const TURNS: f32 = 4.0;

/// Che forma ha la mano.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Form {
    #[default]
    Fist,
    Flat,
    Point,
}
/// Una mano libera: centro del palmo, verso delle dita, verso in cui guarda il palmo. Scritta per la sinistra.
#[derive(Clone, Copy, Debug)]
struct Mit {
    at: Vec3,
    tips: Vec3,
    palm: Vec3,
    form: Form,
}
const fn mit(at: Vec3, tips: Vec3, palm: Vec3, form: Form) -> Mit {
    Mit { at, tips, palm, form }
}
impl Mit {
    fn mirror(self) -> Mit {
        let m = vec3(-1.0, 1.0, 1.0);
        Mit { at: self.at * m, tips: self.tips * m, palm: self.palm * m, ..self }
    }
    /// La posa del polso; `side` 1 = destra. Nella forma il palmo della sinistra guarda +x, quello della destra -x.
    fn wrist(self, side: f32) -> Transform {
        let y = -self.tips.normalize();
        let x = (self.palm - y * self.palm.dot(y)).normalize_or(Vec3::X) * -side;
        let q = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        Transform::from_translation(self.at - q * PALM).with_rotation(q)
    }
}

/// Un istante di un gesto: quando, la sinistra, la destra (`None` = fa lo specchio, o resta all'arma se il gesto è di una mano).
type Key = (f32, Mit);
/// Un gesto intero: le pose in fila, da quando si torna, se è a due mani, e quando si riprende l'arma.
struct Act {
    keys: Vec<Key>,
    end: f32,
    both: bool,
    /// Gli scatti che lo sguardo sente: quando, e quanto (su, di lato).
    jolt: (f32, f32, f32),
}

/// Fuori dal quadro, in basso.
const DOWN: Mit = mit(vec3(-0.42, -0.80, -0.35), vec3(0.2, 0.6, -0.8), vec3(0.6, -0.2, -0.6), Form::Flat);

/// Le mani pronte per questo miracolo: da come stanno si capisce già che cosa si sta per chiamare.
fn ready(w: Wonder) -> Mit {
    use Form::*;
    match w {
        Wonder::Ray | Wonder::Swap => mit(vec3(-0.27, -0.27, -0.52), vec3(0.12, 0.95, -0.25), vec3(0.15, -0.1, -1.0), Flat),
        Wonder::Hand | Wonder::Star | Wonder::Pillar | Wonder::Wire | Wonder::Chariot => {
            mit(vec3(-0.34, -0.10, -0.62), vec3(0.10, 1.0, -0.10), vec3(0.35, -0.1, -1.0), Flat)
        }
        Wonder::Rush | Wonder::Dive => mit(vec3(-0.33, -0.27, -0.66), vec3(0.25, 0.30, -1.0), vec3(0.4, -1.0, -0.2), Flat),
        Wonder::Rubble | Wonder::Wall | Wonder::Tares | Wonder::Lazarus => mit(vec3(-0.25, -0.31, -0.62), vec3(0.45, 0.10, -1.0), vec3(0.25, 1.0, 0.10), Flat),
        Wonder::Circle | Wonder::Shield | Wonder::Organ => mit(vec3(-0.13, -0.27, -0.56), vec3(0.75, 0.75, -0.15), vec3(0.15, -0.1, -1.0), Flat),
        Wonder::Spill | Wonder::Crows | Wonder::Locusts => mit(vec3(-0.30, -0.24, -0.60), vec3(0.35, 0.65, -0.70), vec3(0.2, -0.75, -0.6), Flat),
        Wonder::Blood | Wonder::Stigmata => mit(vec3(-0.24, -0.25, -0.55), vec3(0.18, 0.30, -1.0), vec3(1.0, -0.2, 0.0), Point),
    }
}

/// Come lo si chiama. Il miracolo parte subito, quindi si carica in meno di un decimo; ciò che ha un suo tempo (la Mano che
/// scende, il Muro che sale) lo comandano le mani, e finché dura restano legate a lui.
fn gesture(w: Wonder) -> Act {
    use Form::*;
    let first = (0.0, ready(w));
    match w {
        Wonder::Ray | Wonder::Swap => Act {
            keys: vec![
                first,
                (0.06, mit(vec3(-0.25, -0.24, -0.38), vec3(0.10, 0.9, 0.1), vec3(0.1, 0.0, -1.0), Flat)),
                (0.14, mit(vec3(-0.125, -0.10, -0.88), vec3(0.30, 0.95, 0.10), vec3(0.05, 0.05, -1.0), Flat)),
                (0.55, mit(vec3(-0.125, -0.09, -0.86), vec3(0.30, 0.95, 0.12), vec3(0.05, 0.05, -1.0), Flat)),
            ],
            end: 0.60,
            both: true,
            jolt: (0.12, 0.022, 0.0),
        },
        // il palmo resta alto finché la Mano si raccoglie in cielo, e la tira giù lui
        Wonder::Hand => Act {
            keys: vec![
                first,
                (0.20, mit(vec3(-0.24, 0.17, -0.60), vec3(0.25, 1.0, -0.30), vec3(0.15, -0.45, -1.0), Flat)),
                (hand::CALL - 0.12, mit(vec3(-0.25, 0.24, -0.56), vec3(0.25, 1.0, -0.15), vec3(0.15, -0.60, -1.0), Flat)),
                (hand::CALL + 0.12, mit(vec3(-0.10, -0.26, -0.80), vec3(0.18, 0.10, -1.0), vec3(0.05, -1.0, -0.1), Flat)),
                (hand::CALL + 0.70, mit(vec3(-0.10, -0.30, -0.80), vec3(0.18, 0.05, -1.0), vec3(0.05, -1.0, -0.1), Flat)),
            ],
            end: hand::CALL + 0.75,
            both: false,
            jolt: (hand::CALL + 0.10, -0.030, 0.0),
        },
        Wonder::Star | Wonder::Pillar | Wonder::Wire | Wonder::Chariot => Act {
            keys: vec![
                first,
                (0.13, mit(vec3(-0.23, 0.22, -0.60), vec3(0.20, 1.0, 0.0), vec3(0.3, 0.0, -1.0), Fist)),
                (0.20, mit(vec3(-0.23, 0.24, -0.58), vec3(0.20, 1.0, 0.1), vec3(0.3, 0.0, -1.0), Fist)),
                (0.31, mit(vec3(-0.12, -0.27, -0.74), vec3(0.15, -0.35, -1.0), vec3(0.3, -1.0, 0.3), Fist)),
                (0.62, mit(vec3(-0.12, -0.29, -0.72), vec3(0.15, -0.35, -1.0), vec3(0.3, -1.0, 0.3), Fist)),
            ],
            end: 0.68,
            both: true,
            jolt: (0.29, -0.028, 0.0),
        },
        Wonder::Rush | Wonder::Dive => Act {
            keys: vec![
                first,
                (0.07, mit(vec3(-0.17, -0.08, -0.86), vec3(0.15, 0.25, -1.0), vec3(-0.5, -0.8, 0.0), Flat)),
                (0.24, mit(vec3(-0.66, -0.34, -0.28), vec3(-0.7, -0.2, -0.6), vec3(-0.4, -0.2, 0.9), Flat)),
                (0.45, mit(vec3(-0.70, -0.50, -0.15), vec3(-0.7, -0.3, -0.4), vec3(-0.4, -0.2, 0.9), Flat)),
            ],
            end: 0.45,
            both: true,
            jolt: (0.10, 0.020, 0.0),
        },
        Wonder::Rubble | Wonder::Wall | Wonder::Tares | Wonder::Lazarus => Act {
            keys: vec![
                first,
                (0.08, mit(vec3(-0.25, -0.42, -0.66), vec3(0.45, -0.10, -1.0), vec3(0.25, 1.0, 0.1), Flat)),
                (0.48, mit(vec3(-0.27, -0.03, -0.70), vec3(0.40, 0.25, -1.0), vec3(0.30, 1.0, 0.25), Flat)),
                (0.85, mit(vec3(-0.29, 0.02, -0.68), vec3(0.40, 0.30, -1.0), vec3(0.30, 1.0, 0.30), Flat)),
            ],
            end: 0.90,
            both: true,
            jolt: (0.30, 0.018, 0.0),
        },
        Wonder::Circle | Wonder::Shield | Wonder::Organ => Act {
            keys: vec![
                first,
                (0.09, mit(vec3(0.06, -0.20, -0.48), vec3(0.75, 0.75, -0.1), vec3(0.1, 0.0, -1.0), Flat)),
                (0.26, mit(vec3(-0.50, -0.03, -0.66), vec3(-0.45, 0.9, -0.2), vec3(-0.2, 0.0, -1.0), Flat)),
                (0.66, mit(vec3(-0.53, -0.01, -0.64), vec3(-0.50, 0.9, -0.2), vec3(-0.2, 0.0, -1.0), Flat)),
            ],
            end: 0.70,
            both: true,
            jolt: (0.16, 0.016, 0.0),
        },
        Wonder::Spill | Wonder::Crows | Wonder::Locusts => Act {
            keys: vec![
                first,
                (0.09, mit(vec3(0.20, -0.12, -0.52), vec3(0.9, 0.45, -0.3), vec3(0.2, -0.6, -0.8), Flat)),
                (0.34, mit(vec3(-0.38, -0.08, -0.80), vec3(-0.45, 0.40, -0.8), vec3(-0.2, -0.8, -0.6), Flat)),
                (0.62, mit(vec3(-0.50, -0.12, -0.72), vec3(-0.65, 0.30, -0.7), vec3(-0.2, -0.9, -0.4), Flat)),
            ],
            end: 0.62,
            both: false,
            jolt: (0.18, 0.0, 0.022),
        },
        Wonder::Blood | Wonder::Stigmata => Act {
            keys: vec![
                first,
                (0.07, mit(vec3(-0.26, -0.20, -0.40), vec3(0.15, 0.45, -1.0), vec3(1.0, -0.2, 0.0), Point)),
                (0.15, mit(vec3(-0.115, -0.115, -0.88), vec3(0.09, 0.09, -1.0), vec3(1.0, -0.35, 0.0), Point)),
                (0.62, mit(vec3(-0.115, -0.110, -0.86), vec3(0.09, 0.09, -1.0), vec3(1.0, -0.35, 0.0), Point)),
            ],
            end: 0.66,
            both: false,
            jolt: (0.12, 0.012, 0.0),
        },
    }
}
/// Quanto ci mette a tornare all'arma dopo la fine del gesto.
const BACK: f32 = 0.30;

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// La posa di un gesto all'istante `t`.
fn along(keys: &[Key], t: f32) -> (Vec3, Quat, Form) {
    let q = |m: Mit| m.wrist(-1.0).rotation;
    let k = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0);
    let a = keys[k];
    let Some(b) = keys.get(k + 1) else { return (a.1.at, q(a.1), a.1.form) };
    let u = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    // i tratti brevi sono strappi: partono piano e arrivano forte
    let u = if b.0 - a.0 < 0.26 { u * u * (2.2 - 1.2 * u) } else { soft(u) };
    (a.1.at.lerp(b.1.at, u), q(a.1).slerp(q(b.1), u), if u > 0.45 { b.1.form } else { a.1.form })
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
    pub form: [Form; 2],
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
    form: [Form; 2],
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
        let cast = p.halo.last.filter(|_| !open).map(|(k, t)| (gesture(p.halo.at(k)), t)).filter(|(g, t)| *t < g.end + BACK);
        if open || cast.is_none() {
            self.cut = false;
        }
        // chi torna a usare l'arma ha fretta: il gesto finisce lì
        self.cut |= work && cast.as_ref().is_some_and(|(_, t)| *t > 0.12);
        let cast = cast.filter(|_| !self.cut);
        let mend = c.mend;
        // dove vuole andare ogni mano, se non sta sull'arma
        let mut want: [Option<(Vec3, Quat, Form)>; 2] = [None; 2];
        let mut jolt = Vec3::ZERO;
        let mut lit = [0.0f32; 2];
        let mirror = |o: (Vec3, Quat, Form)| (o.0 * vec3(-1.0, 1.0, 1.0), flip(o.1), o.2);
        let whole = |m: Mit| (m.at, m.wrist(-1.0).rotation, m.form);
        // respirano, ognuna per conto suo
        let hover = |n: f32| vec3((c.now * 1.9 + n).sin() * 0.006, (c.now * 2.6 + n * 1.7).sin() * 0.008, 0.0);
        if open {
            let o = whole(ready(p.halo.chosen()));
            want = [Some(mirror(o)), Some(o)];
            for (n, w) in want.iter_mut().flatten().enumerate() {
                w.0 += hover(n as f32 * 2.0);
            }
            let hot = if p.halo.ready(p.halo.pick) { 0.55 } else { 0.12 };
            lit = [hot, hot];
        } else if let Some((g, t)) = &cast {
            let mut o = along(&g.keys, *t);
            // chi tiene su qualcosa di enorme trema
            let strain = span(*t, 0.20, 0.45) * (1.0 - span(*t, g.end - 0.2, g.end));
            o.0 += vec3((c.now * 53.0).sin(), (c.now * 41.0).sin(), 0.0) * 0.0035 * strain;
            let on = *t < g.end;
            want[1] = on.then_some(o);
            want[0] = (on && g.both).then(|| mirror(o));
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
                let o = whole(mit(vec3(-0.46, -0.30, -0.62), vec3(-0.45, 0.10, -1.0), vec3(0.1, -1.0, -0.3), Form::Flat));
                want = [Some(mirror(o)), Some(o)];
                for (n, w) in want.iter_mut().flatten().enumerate() {
                    w.0 += hover(n as f32 * 2.0) * 2.5;
                }
                lit = [0.4; 2];
            }
            Some(Leap::Plunge { .. }) => {
                let o = whole(mit(vec3(-0.15, -0.20, -0.86), vec3(0.10, 0.10, -1.0), vec3(0.3, -1.0, 0.0), Form::Fist));
                want = [Some(mirror(o)), Some(o)];
                lit = [1.0; 2];
            }
            _ => {}
        }
        if let Some((fur, up)) = c.pet {
            let tips = vec3(0.12, -0.10, -1.0);
            let up = up.normalize_or(Vec3::Y);
            want[1] = Some(whole(mit(fur + up * 0.055, tips - up * tips.dot(up), -up, Form::Flat)));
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
            let arm = mit(vec3(0.05, -0.115, -0.60) + vec3(0.0, a.cos(), 0.6 * a.sin()) * 0.007 - vec3(0.03, 0.0, 0.0) * tug, vec3(1.0, 0.36, -0.22), vec3(0.0, -0.2, 1.0), Form::Fist);
            let w = arm.wrist(-1.0);
            // dal polso alle nocche
            let axis = (arm.at - w.translation).normalize();
            let mid = w.translation + axis * (0.13 * wind - 0.01);
            let x = axis.cross(Vec3::Z).normalize();
            let around = x * a.cos() + axis.cross(x) * a.sin();
            let at = mid + around * 0.195 + axis * 0.05 + vec3(0.17, 0.03, 0.05) * tug;
            // la mano del rotolo sta dalla parte delle nocche, e guarda sempre il pugno
            let m = vec3(-1.0, 1.0, 1.0);
            let hold = mit(at * m, vec3(0.95, 0.10, -0.40), -around * m, Form::Fist);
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
            // in ricarica sale verso il centro, così si vede che cosa fanno le mani
            g = blend(g, set(vec3(0.14, -0.27, -0.78), 0.18, 0.16, 0.0), moves.look * 0.75);
            g * moves.gun
        };
        let jerk = if blade { 0.0 } else { kick };
        gun.translation += bob + breath + vec3(0.0, float + heft.y * 0.9, heft.z * 0.5 + jerk * 0.085 * (1.0 - 0.4 * aim));
        gun.rotation = Quat::from_euler(EulerRot::YXZ, lag.x * 0.35 * much, jerk * 0.075 * (1.0 - 0.5 * aim) + heft.y * 0.7, lag.z * 0.5 + turn.sin() * (0.015 + 0.06 * run) * go) * gun.rotation;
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

        // ---- le mani libere, addolcite
        let mut bare = [false; 2];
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
            let (at, q, form) = want[n].unwrap_or_else(|| {
                let d = if side > 0.0 { mirror(whole(DOWN)) } else { whole(DOWN) };
                (if self.free[n] > 0.0 { self.at[n].x } else { d.0 }, self.turn[n].unwrap_or(d.1), self.form[n])
            });
            if fresh || self.free[n] == 0.0 {
                (self.at[n], self.turn[n], self.form[n]) = (Spring { x: self.was[n].transform_point(PALM), v: Vec3::ZERO }, Some(self.was[n].rotation), form);
            }
            // a prepararsi ci mette un attimo; chi chiama non aspetta
            let (stiff, brake) = if open || mend.is_some() { (650.0, 44.0) } else { (1500.0, 58.0) };
            self.at[n].to(at, stiff, brake, dt);
            let was = self.turn[n].unwrap_or(q);
            let now = was.slerp(q, ease(38.0));
            (self.turn[n], self.form[n]) = (Some(now), form);
            let walk = bob * 0.6 + breath + vec3(0.0, float + heft.y * 0.5, 0.0);
            let at = self.at[n].x + walk * if c.pet.is_some() { 0.0 } else { 1.0 };
            let mine = Transform::from_translation(at - now * PALM).with_rotation(now);
            hand[n] = blend(hand[n], mine, soft(self.free[n]));
            self.was[n] = hand[n];
            bare[n] = self.free[n] > 0.4;
            self.glow[n] += (lit[n] - self.glow[n]) * ease(if lit[n] > self.glow[n] { 20.0 } else { 6.0 });
        }
        let form = [0, 1].map(|n| if bare[n] { self.form[n] } else { Form::Fist });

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
            form,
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
