//! Come si muove il corpo del Mantice. Le zampe posano nel mondo e lì restano finché non fanno un passo; il tronco sta su
//! molle, si sposta sulle zampe che lo reggono e prende la botta di ogni piede che cade; collo, petto e gerle non hanno un
//! moto loro: li strattona il tronco, e arrivano dopo.
use super::*;
use crate::sim::soil::Soil;
use crate::sim::mantice::{Paw, firm};

#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    /// Una botta ancora da sentire.
    push: f32,
}
impl Spring {
    /// `hz` = quante volte al secondo oscilla, `z` = 1 non oscilla.
    fn go(&mut self, to: f32, hz: f32, z: f32) {
        let w = TAU * hz;
        self.v += (w * w * (to - self.x) - 2.0 * z * w * self.v) * DT;
        // una massa così non cambia velocità in un istante: la botta entra in un decimo di secondo
        self.v += self.push * 0.20;
        self.push *= 0.80;
        self.x += self.v * DT;
    }
    fn hit(&mut self, by: f32) {
        self.push += by;
    }
}
/// Un passo in corso.
#[derive(Clone, Copy)]
struct Step {
    from: Vec3,
    to: Vec3,
    yaw: f32,
    t: f32,
    dur: f32,
    high: f32,
    /// Quanto più avanti del solito posa.
    far: f32,
    hard: f32,
}
#[derive(Clone, Copy, Default)]
struct Foot {
    /// Dove posa, a terra.
    at: Vec3,
    yaw: f32,
    step: Option<Step>,
    /// Quanto è alzato e quanto punta in giù, senza salti fra un appoggio e il passo.
    lift: f32,
    tilt: f32,
}
#[derive(Clone, Copy, Default)]
pub struct Sway {
    pub bob: Spring,
    pub pitch: Spring,
    pub roll: Spring,
    pub yaw: Spring,
    kick: Spring,
    pub nod: Spring,
    pub look: Spring,
    shift: [Spring; 3],
    pub doors: [Spring; 2],
    cages: [Spring; 2],
    /// Quanto è floscio ogni polmone, e da quanto perde.
    flat: [f32; 2],
    leak: [f32; 2],
    feet: [[Foot; 2]; 2],
    aim: Aim,
    was: [f32; 5],
    /// Morendo, quanto lo tiene su la terra che ha toccato col petto e con la pancia.
    rest: f32,
    shut: [bool; 2],
    set: bool,
}

const SIDES: [(usize, f32); 2] = [(0, 1.0), (1, -1.0)];
/// Quanto alza un piede camminando.
const LIFT: [f32; 2] = [1.05, 0.75];

/// Sale da 0 a 1 fra `a` e `b`.
fn ramp(t: f32, a: f32, b: f32) -> f32 {
    smooth((t - a) / (b - a))
}
/// 0 fuori da `a`..`b`, 1 in mezzo.
fn bump(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0).mul_add(PI, 0.0).sin()
}

/// Dove il corpo vuole stare in questo istante.
#[derive(Clone, Copy, Default)]
struct Aim {
    plant: f32,
    gape: [f32; 2],
    full: f32,
    down: f32,
    pitch: f32,
    roll: f32,
    yaw: f32,
    kick: f32,
    nod: f32,
    look: f32,
    cage: f32,
    /// Quanto è rigido: hertz del tronco.
    stiff: f32,
}
impl Aim {
    fn toward(&self, to: &Aim, k: f32) -> Aim {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Aim {
            plant: mix(self.plant, to.plant),
            gape: std::array::from_fn(|i| mix(self.gape[i], to.gape[i])),
            full: mix(self.full, to.full),
            down: mix(self.down, to.down),
            pitch: mix(self.pitch, to.pitch),
            roll: mix(self.roll, to.roll),
            yaw: mix(self.yaw, to.yaw),
            kick: mix(self.kick, to.kick),
            nod: mix(self.nod, to.nod),
            look: mix(self.look, to.look),
            cage: mix(self.cage, to.cage),
            stiff: mix(self.stiff, to.stiff),
        }
    }
}

impl Bellows {
    /// Una botta che il corpo sente: `dir` è il verso, `by` da 0 a 1.
    pub(super) fn flinch(&mut self, dir: Vec3, by: f32) {
        let side = dir.dot(self.ahead().cross(Vec3::Y));
        let long = dir.dot(self.ahead());
        let s = &mut self.sway;
        s.roll.hit(-(0.5 * side * by));
        s.pitch.hit(-(0.35 * long * by));
        s.look.hit(-(1.3 * side * by));
        s.nod.hit(0.9 * by);
    }
    /// Un polmone bucato: si affloscia sbattendo, e il corpo scarta dall'altra parte.
    pub(super) fn wince(&mut self, side: usize) {
        let k = [1.0, -1.0][side];
        let s = &mut self.sway;
        s.leak[side] = 1.4;
        s.roll.hit(1.1 * k);
        s.yaw.hit(0.7 * k);
        // la testa si gira di scatto a guardare dove fa male
        s.look.hit(-(3.2 * k));
        s.nod.hit(1.6);
        s.cages[side].hit(-(2.5));
    }
    /// Cede una zampa: il corpo ci cade sopra.
    pub(super) fn buckle(&mut self, side: usize, leg: usize) {
        let k = [1.0, -1.0][side];
        let s = &mut self.sway;
        s.bob.hit(-(3.4));
        s.roll.hit(-(1.3 * k));
        s.pitch.hit([-0.8, 0.6][leg]);
        s.nod.hit(-(2.0));
        s.look.hit(-(1.5 * k));
    }
    /// Qualcosa gli va giù per la gola.
    pub(super) fn gulp(&mut self, big: f32) {
        let s = &mut self.sway;
        s.nod.hit(-(1.1 * big));
        s.bob.hit(-(0.35 * big));
        s.cages.iter_mut().for_each(|c| c.hit(1.3 * big));
        s.doors.iter_mut().for_each(|c| c.hit(-(0.5 * big)));
    }

    fn aim(&self, off: f32) -> Aim {
        let (t, age, breath) = (self.t, self.age, self.breath());
        let spent = breath <= 0.0;
        let ajar: f32 = if spent { 0.55 } else { 0.0 };
        // respira anche camminando: le gerle si aprono, il petto cede appena, il corpo sale
        let air = 0.5 - 0.5 * (age * 2.1).cos();
        let rest = if spent { 0.0 } else { 0.42 * air };
        let noise = |k: f32| (age * 37.0 + k).sin() * 0.6 + (age * 53.0 + 2.0 * k).sin() * 0.4;
        let turn = Aim { yaw: (off * 0.22).clamp(-0.11, 0.11), look: (off * 0.7).clamp(-0.26, 0.26), stiff: 1.3, ..Default::default() };
        match self.act {
            Act::Stalk => Aim {
                gape: [ajar + 0.025 * air; 2],
                full: rest,
                down: -0.06 * air,
                nod: 0.05 * (age * 1.05).sin() - 0.04,
                look: turn.look + 0.10 * (age * 0.63).sin(),
                cage: 0.10 * air,
                ..turn
            },
            Act::Slam => {
                // si raccoglie, si impenna, resta un attimo lassù, e cala tutto
                let (dip, up, fall) = (bump(t, 0.0, 0.34), ramp(t, 0.20, 0.72), ramp(t, SLAM.0 - 0.37, SLAM.0 - 0.05));
                let back = 1.0 - ramp(t, SLAM.0 + 0.30, SLAM.1);
                let high = up * (1.0 - fall);
                Aim {
                    gape: [ajar + 0.10 * high; 2],
                    full: rest,
                    down: 0.40 * dip - 0.55 * high + 0.95 * fall * back,
                    pitch: -0.10 * dip + 0.66 * high - 0.15 * fall * back,
                    kick: -0.25 * dip - 0.45 * high + 0.95 * fall * back,
                    nod: 0.05 * high - 0.30 * fall * back,
                    cage: 0.20 * high,
                    stiff: if t > SLAM.0 - 0.32 { 3.0 } else { 2.6 },
                    ..turn
                }
            }
            Act::Plant => {
                // si china a prendere posto, poi si tira su e le due metà si sganciano una dopo l'altra
                let up = ramp(t, 0.95, 1.6);
                Aim {
                    plant: ramp(t, 0.1, 1.2),
                    gape: [ajar.max(ramp(t, 0.95, 1.5)), ajar.max(ramp(t, 1.12, 1.68))],
                    full: rest * (1.0 - ramp(t, 0.0, 0.8)),
                    down: 0.40 * bump(t, 0.0, 1.2) + 0.10 * up,
                    pitch: -0.10 * bump(t, 0.0, 1.15) + 0.05 * up,
                    kick: -0.45 * bump(t, 0.1, 1.5),
                    nod: -0.28 * bump(t, 0.0, 1.05) + 0.10 * up,
                    cage: -0.18 * ramp(t, 0.2, 0.9),
                    stiff: 1.5,
                    ..turn
                }
            }
            Act::Suck => {
                // a boccate, sempre più forti; tutto il corpo tira verso ciò che inghiotte, e il petto sbatte nel vento
                let more = ramp(t, 0.0, SUCK);
                let beat = (t * TAU * 1.15).sin();
                let late = (t * TAU * 1.15 - 0.9).sin();
                Aim {
                    plant: 1.0,
                    gape: [0.0, 9.0].map(|k| 1.0 + (0.010 + 0.022 * more) * noise(k) + 0.03 * late),
                    // una boccata dopo l'altra, fino all'ultimo: ognuna spinge e cede appena, e non c'è un momento in cui è già pieno
                    full: ((t / SUCK).min(1.0) * 0.97 - 0.022 * (t * TAU * 1.15).sin() * (t / 0.4).min(1.0)).max(0.0),
                    down: 0.10 + 0.07 * beat,
                    pitch: 0.05 + 0.035 * beat,
                    roll: 0.035 * (t * 2.3).sin(),
                    kick: 0.30 + (0.10 + 0.16 * more) * beat,
                    nod: 0.10 - 0.09 * late,
                    look: turn.look + 0.05 * noise(4.0) * more,
                    cage: 0.07 * late + 0.10 * more,
                    yaw: turn.yaw * 1.6,
                    stiff: 1.8,
                }
            }
            Act::Hold => {
                // gonfio fino a tremare: si chiude su se stesso e si carica all'indietro
                let k = ramp(t, 0.0, HOLD * 0.85);
                let shake = k * noise(1.0);
                Aim {
                    plant: 1.0,
                    gape: [2.0, 11.0].map(|n| 1.0 - 0.52 * ramp(t, 0.0, 0.5) + 0.02 * k * noise(n)),
                    full: 1.0,
                    down: 0.42 * k,
                    pitch: 0.12 * k,
                    roll: 0.012 * shake,
                    kick: -0.70 * k,
                    nod: -0.30 * k + 0.015 * shake,
                    cage: 0.30 * k,
                    stiff: 2.2,
                    ..Default::default()
                }
            }
            Act::Blast => {
                // si butta avanti con tutto il peso, poi il rinculo lo rimanda indietro
                let hit = 1.0 - ramp(t, 0.16, 0.42);
                let back = bump(t, 0.30, 0.95);
                Aim {
                    plant: 1.0,
                    gape: [1.06; 2],
                    full: 1.0 - ramp(t, 0.0, 0.42),
                    down: 0.30 * hit - 0.10 * back,
                    pitch: -0.10 * hit + 0.07 * back,
                    kick: 0.95 * hit - 0.18 * back,
                    nod: 0.34 * hit + 0.10 * back,
                    cage: -0.24 * ramp(t, 0.05, 0.4),
                    stiff: if t < 0.3 { 2.7 } else { 1.4 },
                    ..Default::default()
                }
            }
            Act::Shut => {
                // si scrolla come un cane, dalla testa in giù, e si richiude: prima una metà, poi l'altra
                let env = bump(t, 0.05, 1.15);
                let wag = |late: f32| ((t - late) * TAU * 1.9).sin() * env;
                let close = |a: f32| 1.0 + (ajar - 1.0) * ramp(t, a, a + 0.62);
                Aim {
                    plant: 1.0 - ramp(t, 0.5, 1.4),
                    gape: [close(0.55), close(0.78)],
                    full: rest * ramp(t, 0.4, 1.4),
                    down: 0.12 * env,
                    roll: 0.075 * wag(0.10),
                    yaw: 0.05 * wag(0.05),
                    nod: -0.12 * env,
                    look: 0.24 * wag(0.0),
                    cage: -0.12 * env,
                    stiff: 2.4,
                    ..Default::default()
                }
            }
            Act::Gasp => {
                // boccheggia: la testa penzola, i fianchi pompano a vuoto, ogni tanto un colpo di tosse
                let pant = (age * 5.6).sin();
                let late = (age * 5.6 - 0.8).sin();
                let cough = (self.t % 1.45 < 0.16) as u32 as f32;
                Aim {
                    plant: 0.45,
                    gape: [0.86 + 0.07 * late + 0.10 * cough, 0.80 + 0.09 * late + 0.10 * cough],
                    full: 0.22 * (1.0 + pant),
                    down: 0.42 - 0.07 * pant,
                    pitch: -0.10 + 0.035 * pant - 0.12 * cough,
                    roll: 0.05 * (age * 1.3).sin(),
                    kick: 0.25 + 0.5 * cough,
                    nod: -0.34 + 0.07 * late + 0.55 * cough,
                    look: 0.18 * (age * 1.3 + 0.7).sin(),
                    cage: 0.17 * pant,
                    stiff: 1.6,
                    ..Default::default()
                }
            }
            Act::Dying => {
                // un sussulto; cede un ginocchio; prova a tenersi; poi viene giù tutto, e la testa per ultima
                let first = if self.knee[1][0] <= 0.0 { -1.0 } else { 1.0 };
                let (jolt, knee, hold, fall) = (bump(t, 0.0, 0.6), ramp(t, 0.42, 0.80), bump(t, 0.85, 1.45), ramp(t, 1.30, 2.15));
                Aim {
                    plant: 0.6,
                    gape: [1.0 + 0.10 * jolt - 0.04 * fall, 1.0 + 0.10 * jolt + 0.10 * fall],
                    full: 0.35 * (1.0 - ramp(t, 0.2, 1.2)),
                    down: -0.25 * jolt + 0.80 * knee * (1.0 - 0.35 * hold) + 2.60 * fall,
                    pitch: 0.18 * jolt - 0.10 * knee + 0.09 * hold - 0.25 * fall,
                    roll: -first * (0.15 * knee - 0.09 * hold + 0.09 * fall),
                    yaw: first * 0.08 * knee,
                    kick: -0.5 * jolt + 0.45 * knee,
                    nod: 0.40 * jolt - 0.15 * knee + 0.30 * hold - 0.85 * ramp(t, 1.75, 2.65),
                    look: first * 0.20 * hold,
                    cage: -0.20 * fall,
                    stiff: 2.0,
                }
            }
        }
    }

    /// Un istante del corpo: `vel` è quanto si sposta, `spin` quanto gira.
    pub(super) fn sway(&mut self, soil: &Soil, vel: Vec3, spin: f32, off: f32, out: &mut Out) {
        let want = self.aim(off);
        let turn = Quat::from_rotation_y(self.way);
        let mut s = std::mem::take(&mut self.sway);
        // l'intenzione cambia in fretta ma mai di colpo: fra un atto e l'altro il corpo ci mette un attimo a girarsi
        let to = if s.set { s.aim.toward(&want, 0.22) } else { want };
        s.aim = to;
        self.tread_feet(&mut s, soil, vel, spin, out);

        // --- il tronco: sta sopra le zampe che reggono, segue la pendenza
        let (mut all, mut held, mut n) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        let mut high = [0.0f32; 4];
        for (i, _) in SIDES {
            for l in 0..2 {
                let f = &s.feet[i][l];
                high[i * 2 + l] = soil.on(f.at).y;
                all += 0.25 * f.at;
                if f.step.is_none() && self.knee[i][l] > 0.0 {
                    (held, n) = (held + f.at, n + 1.0);
                }
            }
        }
        let lean = if n > 0.0 && n < 4.0 { (turn.inverse() * flat(held / n - all) * 0.34).clamp_length_max(0.40) } else { Vec3::ZERO };
        s.shift[0].go(lean.x, 1.0, 0.75);
        s.shift[2].go(lean.z, 1.0, 0.75);
        let mid = high.iter().sum::<f32>() * 0.25 - soil.on(self.pos).y;
        if !s.set {
            s.shift[1].x = mid;
        }
        s.shift[1].go(mid.clamp(-0.8, 0.8), 1.2, 0.9);
        let steep = 0.7 * ((high[0] + high[2] - high[1] - high[3]) * 0.5 / 5.0).atan().clamp(-0.3, 0.3);
        let slope = 0.7 * ((high[0] + high[1] - high[2] - high[3]) * 0.5 / 5.7).atan().clamp(-0.3, 0.3);
        // dove manca una zampa il corpo pende, e a ogni passo ci ricade sopra
        let lost = |i: usize, l: usize| (self.knee[i][l] <= 0.0) as u32 as f32;
        let hop = |i: usize, l: usize| {
            let t = (self.how.walk + 0.25 * l as f32 + 0.5 * i as f32).rem_euclid(1.0);
            lost(i, l) * (self.speed * 1.4).min(1.0) * bump(t, 0.0, REST)
        };
        let hops = hop(0, 0) + hop(0, 1) - hop(1, 0) - hop(1, 1);
        let roll = 0.10 * (lost(1, 0) + lost(1, 1) - lost(0, 0) - lost(0, 1)) - 0.09 * hops;
        let down = 0.35 * (lost(0, 0) + lost(0, 1) + lost(1, 0) + lost(1, 1)) + 0.30 * hops.abs();
        let nose = 0.05 * (lost(0, 1) + lost(1, 1) - lost(0, 0) - lost(1, 0));

        if self.act == Act::Dying {
            // la pancia arriva a terra e ci si appoggia; le coste del petto, quelle, ci si piantano
            let need = -1.6 - self.lowest(soil);
            // le zampe gli scappano in fuori sotto il peso
            let wide = 1.5 * (ramp(self.t, 1.35, 2.2) - ramp(self.t - DT, 1.35, 2.2));
            for (i, k) in SIDES {
                (0..2).for_each(|l| s.feet[i][l].at += turn * vec3(k, 0.0, [-0.5, 0.5][l]) * wide);
            }
            if need > 0.0 && s.rest == 0.0 {
                let at = soil.on(self.gola());
                out.ev.push(Ev::Thud(at, 2.5));
                out.ev.push(Ev::Dust(at, 2.6));
                out.ev.push(Ev::Sound(Snd::Thud, at, 1.6));
            }
            s.rest = (s.rest + need.clamp(-0.01, 0.25)).max(0.0);
        }
        s.bob.go(-to.down - down, to.stiff, 0.42);
        s.pitch.go(to.pitch + steep + nose, to.stiff, 0.40);
        s.roll.go(to.roll + slope + roll - 0.14 * s.shift[0].x, to.stiff, 0.38);
        s.yaw.go(to.yaw, to.stiff, 0.6);
        s.kick.go(to.kick, to.stiff, 0.62);
        // --- ciò che gli è attaccato resta indietro: lo tira la frenata del tronco, non un comando
        let now = [s.bob.v, s.pitch.v, s.roll.v, s.yaw.v, s.kick.v];
        let [bob, pitch, roll, yaw, kick] = std::array::from_fn(|i| if s.set { now[i] - s.was[i] } else { 0.0 });
        s.was = now;
        s.nod.v -= 0.75 * pitch + 0.22 * bob + 0.16 * kick;
        s.look.v -= 0.8 * yaw + 0.5 * roll;
        s.nod.go(to.nod, 1.7, 0.30);
        // il collo arriva a fine corsa
        let (low, top) = (if self.act == Act::Dying { -1.05 } else { -0.55 }, 0.62 - 0.42 * self.how.gape);
        if s.nod.x < low || s.nod.x > top {
            (s.nod.x, s.nod.v) = (s.nod.x.clamp(low, top), -0.2 * s.nod.v);
        }
        s.look.go(to.look, 1.5, 0.34);
        for (i, k) in SIDES {
            s.doors[i].v += 0.10 * bob - 0.10 * kick + 0.35 * k * roll;
            // la metà del petto è pesante: arriva in ritardo, passa oltre e torna
            s.doors[i].go(to.gape[i], if self.act == Act::Blast { 4.2 } else { 2.6 }, 0.42);
            if s.doors[i].x < 0.0 {
                // osso contro osso
                let v = s.doors[i].v;
                (s.doors[i].x, s.doors[i].v) = (0.0, -0.30 * v);
                if !s.shut[i] && v < -0.25 {
                    s.shut[i] = true;
                    let at = self.gola();
                    out.ev.push(Ev::Sound(Snd::Crack, at, 1.1));
                    s.nod.hit(0.7);
                    s.roll.hit(0.18 * k);
                }
            } else if s.doors[i].x > 0.4 {
                s.shut[i] = false;
            }
            s.doors[i].x = s.doors[i].x.min(1.14);
            s.cages[i].v += 0.45 * k * roll - 0.16 * bob;
            s.cages[i].go(to.cage, 2.2, 0.28);
            // piene tengono: più si è gonfiato, meno possono stringersi, o schiaccerebbero il polmone
            s.cages[i].x = s.cages[i].x.clamp(-0.30 * (1.0 - self.how.full).max(0.0), 0.45);
            // un polmone bucato si svuota a scatti, e resta floscio
            let left = self.boil[i].iter().filter(|b| **b > 0.0).count() as f32 / 2.0;
            s.leak[i] = (s.leak[i] - DT).max(0.0);
            let flap = 0.30 * (s.leak[i] / 1.4) * (self.age * 21.0).sin();
            s.flat[i] += ((1.0 - left) * 0.85 - s.flat[i]) * damp(2.2, DT);
            self.how.flat[i] = (s.flat[i] + flap).clamp(0.0, 1.0);
        }
        s.set = true;

        let mut paws = self.paws(&s, soil);
        for (i, _) in SIDES {
            for l in 0..2 {
                let (f, p) = (&mut s.feet[i][l], &mut paws[i][l]);
                let ground = soil.on(f.at).y;
                // a scendere non resta indietro: il colpo a terra deve arrivare quando si sente
                let quick = if p.at.y - ground < f.lift { 0.6 } else { 0.25 };
                f.lift += (p.at.y - ground - f.lift) * quick;
                f.tilt += (p.pitch - f.tilt) * 0.22;
                (p.at.y, p.pitch) = (ground + f.lift, f.tilt);
            }
        }
        let quick = damp(if self.act == Act::Blast { 18.0 } else { 9.0 }, DT);
        let h = &mut self.how;
        h.plant += (to.plant - h.plant) * quick;
        h.full += (to.full - h.full) * quick;
        // le boccate corrono lungo i polmoni; trattenendo tremano, soffiando sbattono
        let (pace, gust) = match self.act {
            Act::Suck => (1.15, 0.45 + 0.55 * ramp(self.t, 0.0, SUCK * 0.6)),
            Act::Hold => (7.0, 0.30),
            Act::Blast => (5.0, 0.80 * (1.0 - ramp(self.t, 0.3, 1.0))),
            Act::Gasp => (1.9, 0.5),
            Act::Dying => (0.8, 0.3 * (1.0 - ramp(self.t, 0.2, 1.2))),
            _ => (0.34, 0.18),
        };
        h.gust += (gust - h.gust) * damp(3.0, DT);
        h.beat += pace * DT;
        h.gape = 0.5 * (s.doors[0].x + s.doors[1].x);
        h.doors = s.doors.map(|d| d.x - h.gape);
        h.cages = s.cages.map(|c| c.x);
        (h.down, h.pitch, h.roll, h.yaw, h.kick) = (-s.bob.x - s.rest, s.pitch.x, s.roll.x, s.yaw.x, s.kick.x);
        (h.nod, h.look) = (s.nod.x, s.look.x);
        h.shift = turn * vec3(s.shift[0].x, 0.0, s.shift[2].x) + Vec3::Y * s.shift[1].x;
        h.paws = Some(paws);
        self.sway = s;
    }

    /// Quanto sta sopra la terra il punto più basso del tronco.
    fn lowest(&self, soil: &Soil) -> f32 {
        self.parts[0].iter().flat_map(|b| b.grid.solid().step_by(37).map(|i| b.pose.transform_point(b.grid.center(b.grid.cell_of(i)))))
            .map(|p| p.y - soil.on(p).y)
            .fold(f32::MAX, f32::min)
    }
    /// Dove starebbe un piede a riposo, col corpo in `pos` girato di `way`.
    fn home(&self, pos: Vec3, way: f32, i: usize, l: usize, wide: f32) -> Vec3 {
        let s = [1.0, -1.0][i];
        let rest = LEGS[l].1 * vec3(s, 1.0, 1.0) + firm(s, l) * wide;
        flat(pos + Quat::from_rotation_y(way) * rest)
    }
    fn tread_feet(&mut self, s: &mut Sway, soil: &Soil, vel: Vec3, spin: f32, out: &mut Out) {
        // da fermo si gira a passi anche lui: conta quanto corre il piede più lontano
        let drive = vel.length().max(spin.abs() * 3.3);
        let rate = drive * REST / STRIDE;
        self.how.walk += rate * DT;
        let walks = drive > 0.25 && matches!(self.act, Act::Stalk);
        let wide = matches!(self.act, Act::Plant | Act::Suck | Act::Hold | Act::Blast) as u32 as f32;
        let slack = match self.act {
            Act::Suck | Act::Hold => 1.1,
            Act::Plant | Act::Slam | Act::Dying => 9.0,
            _ => 0.30,
        };
        if !s.set {
            for (i, _) in SIDES {
                for l in 0..2 {
                    s.feet[i][l] = Foot { at: soil.on(self.home(self.pos, self.way, i, l, wide)), yaw: self.way, ..Default::default() };
                }
            }
        }
        let mut busy = s.feet.iter().flatten().filter(|f| f.step.is_some()).count();
        // da fermo parte chi è più fuori posto
        let off = |s: &Sway, i: usize, l: usize| flat(s.feet[i][l].at).distance(self.home(self.pos, self.way, i, l, wide));
        let worst = [(0, 0), (1, 1), (1, 0), (0, 1)].into_iter().max_by(|a, b| off(s, a.0, a.1).total_cmp(&off(s, b.0, b.1))).unwrap();
        for (i, k) in SIDES {
            for l in 0..2 {
                let err = off(s, i, l);
                let phase = (self.how.walk + 0.25 * l as f32 + 0.5 * i as f32).rem_euclid(1.0);
                let foot = s.feet[i][l];
                if foot.step.is_none() {
                    let new = |dur: f32, high: f32, hard: f32| Step { from: foot.at, to: Vec3::NAN, yaw: foot.yaw, t: 0.0, dur, high, far: 0.0, hard };
                    let step = match self.act {
                        // punta le zampe una per volta, di peso
                        Act::Plant => {
                            let at = 0.10 + 0.27 * [[0.0, 3.0], [1.0, 2.0]][i][l];
                            (self.t >= at && self.t - DT < at).then(|| new(0.36, 0.85, 1.5))
                        }
                        // le due davanti lasciano terra insieme, e ricadono avanti
                        Act::Slam if l == 0 => {
                            let at = 0.26 + 0.05 * i as f32;
                            (self.t >= at && self.t - DT < at).then(|| Step { far: 0.95, ..new(SLAM.0 - at, 3.3, 2.2) })
                        }
                        // il rinculo gli sposta una zampa
                        Act::Blast if (i, l) == (0, 1) => (self.t >= 0.34 && self.t - DT < 0.34).then(|| new(0.34, 0.45, 1.0)),
                        // cerca di riprendersi
                        Act::Dying if (i, l) == (1, 0) => (self.t >= 0.85 && self.t - DT < 0.85).then(|| new(0.36, 0.5, 1.4)),
                        _ if walks && (REST..REST + 0.12).contains(&phase) => Some(new(((1.0 - REST) / rate).clamp(0.30, 0.95), LIFT[l], 1.0)),
                        _ if !walks && busy == 0 && (i, l) == worst && err > slack => Some(new(0.60, 0.50, 0.7)),
                        _ if err > 2.6 && busy < 2 && self.act != Act::Dying => Some(new(0.55, 0.8, 1.0)),
                        _ => None,
                    };
                    busy += step.is_some() as usize;
                    s.feet[i][l].step = step;
                }
                let Some(mut st) = s.feet[i][l].step else { continue };
                st.t += DT / st.dur;
                // posa dove il corpo sarà quando il piede sarà a metà dell'appoggio
                let ahead = (1.0 - st.t).max(0.0) * st.dur + if walks { (REST / rate * 0.5).min(1.2) } else { 0.0 };
                let way = self.way + spin * ahead;
                let to = self.home(self.pos + vel * ahead, way, i, l, wide) + Quat::from_rotation_y(way) * Vec3::NEG_Z * st.far;
                // la meta si corregge a mezz'aria, non di colpo
                st.to = if st.to.is_nan() { to } else { st.to.lerp(to, 0.05) };
                let to = st.to;
                let u = smooth(st.t / 0.90);
                let f = &mut s.feet[i][l];
                f.at = soil.on(flat(st.from).lerp(flat(to), u));
                f.yaw = st.yaw + wrap(way - st.yaw) * u;
                f.step = Some(st);
                if st.t < 1.0 {
                    continue;
                }
                f.step = None;
                if self.knee[i][l] <= 0.0 {
                    continue;
                }
                // il piede cade di peso: la botta sale nel corpo, da quel lato
                let hard = st.hard * [1.0, 0.8][l];
                let at = f.at;
                s.bob.hit(-0.62 * hard);
                s.roll.hit(-0.11 * k * hard);
                s.pitch.hit(-[0.10, -0.07][l] * hard);
                out.ev.push(Ev::Thud(at, 0.7 * hard));
                out.ev.push(Ev::Dust(at, hard));
                out.ev.push(Ev::Sound(Snd::Thud, at, 0.8 + 0.3 * hard));
            }
        }
    }
    /// I piedi posati a terra, nell'ordine di `parts`: per le prove.
    #[cfg(test)]
    pub fn planted(&self) -> Vec<(usize, Vec3)> {
        let on = |i: usize, l: usize| self.sway.feet[i][l].step.is_none() && self.knee[i][l] > 0.0;
        let all = [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().filter(|(i, l)| on(*i, *l));
        all.filter_map(|(i, l)| Some((i * 2 + l, self.parts[slot(i, 5 + 3 * l)].as_ref()?.pose.translation))).collect()
    }
    /// I piedi come li vede la posa: quanto sono alzati e come puntano.
    fn paws(&self, s: &Sway, soil: &Soil) -> [[Paw; 2]; 2] {
        let walks = self.speed > 0.25 && self.act == Act::Stalk;
        std::array::from_fn(|i| {
            std::array::from_fn(|l| {
                let f = &s.feet[i][l];
                let ground = soil.on(f.at);
                let (lift, pitch) = if let Some(st) = f.step {
                    // sale in fretta, resta su, e cade: arriva a terra veloce
                    let u = st.t.min(1.0);
                    let drop = ((u - 0.62) / 0.38).max(0.0);
                    let lift = st.high * ramp(u, 0.0, 0.46) * (1.0 - drop * drop);
                    (lift, -0.60 * bump(u, -0.03, 0.62) + 0.26 * bump(u, 0.55, 1.05))
                } else if walks {
                    // prima di staccarsi si alza sulle punte
                    let phase = (self.how.walk + 0.25 * l as f32 + 0.5 * i as f32).rem_euclid(1.0);
                    let u = if phase < REST { ramp(phase, REST - 0.16, REST) } else { 0.0 };
                    (0.10 * u, -0.30 * u)
                } else {
                    (0.0, 0.0)
                };
                // il moncone non cerca più terra: penzola
                let gone = if self.knee[i][l] <= 0.0 { 1.3 } else { 0.0 };
                Paw { at: ground + Vec3::Y * (lift + gone), yaw: f.yaw, pitch }
            })
        })
    }
}
