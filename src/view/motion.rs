//! Come si muove l'angelo: una corazza pesante che cammina. Qui ci sono solo conti, niente Bevy: da ciò che dice la
//! simulazione esce la posa di ogni pezzo, così i test possono guardarla senza aprire una finestra.
//!
//! Tre regole. Il peso: tutto parte e si ferma in ritardo, su molle. I piedi: a terra restano dove hanno appoggiato.
//! Le braccia: prima si spinge fuori dal busto ciò che le mani tengono, poi il gomito gira finché sta fuori anche lui.
use super::angel::{Limb, seat};
use super::suit::{self, ANKLE, ARM, LEG, PALM, THICK};
use super::tools::{self, Moves};
use crate::sim::arms::{self, SWAP};
use crate::sim::miracle::{ROLES, Role};
use crate::sim::{Arm, Player, RUN, WALK, wrap};
use bevy::math::{EulerRot, Mat3, Quat, Vec2, Vec3, vec2, vec3};
use bevy::prelude::Transform;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Ciò che serve sapere in un fotogramma.
pub struct Cue<'a> {
    pub dt: f32,
    pub now: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub arm: Arm,
    pub p: &'a Player,
    /// Dove si vede chi gioca, tra un passo e l'altro.
    pub at: Vec3,
    /// Altezza del terreno in un punto.
    pub soil: &'a dyn Fn(Vec3) -> f32,
}

/// La posa di un fotogramma, nello spazio dell'angelo (piedi nell'origine, sguardo verso -z).
pub struct Pose {
    pub chest: Transform,
    /// Quanto il busto è girato rispetto allo sguardo.
    pub face: f32,
    /// Destra e sinistra: coscia, tibia, piede.
    pub legs: [(Transform, Transform, Transform); 2],
    /// Destra e sinistra: braccio, avambraccio, mano; nello spazio del busto.
    pub arms: [(Transform, Transform, Transform); 2],
    pub gun: Transform,
    /// L'arma che si vede in mano: mentre la si cambia è ancora quella di prima.
    pub shown: Arm,
    pub moves: Moves,
    pub gaze: Vec2,
    pub kick: f32,
    /// Ali: apertura, battito, e la punta che arriva dopo.
    pub spread: f32,
    pub clap: f32,
    pub tip: f32,
    pub beat: f32,
    pub sway: f32,
    pub cloth: Vec2,
    pub apron: [[f32; 2]; 2],
    pub censer: Vec2,
    /// Ritardo dell'arma, anche in prima persona: spostamento e giro.
    pub heft: (Vec3, Vec3),
    pub walk: (f32, f32),
    /// Quanto le gambe stanno incassando, in metri, e quanto l'arma è abbassata per cambiarla.
    pub sink: f32,
    pub stow: f32,
    /// Piedi che hanno toccato terra in questo fotogramma, nel mondo, con che forza.
    pub steps: Vec<(Vec3, f32)>,
}

/// Una molla smorzata.
#[derive(Clone, Copy, Default)]
struct Spring<T> {
    x: T,
    v: T,
}
impl<T> Spring<T>
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f32, Output = T>,
{
    fn to(&mut self, goal: T, stiff: f32, brake: f32, dt: f32) -> T {
        // a passi corti: con un fotogramma lungo una molla dura scapperebbe
        let n = (dt / 0.008).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as i32 {
            self.v = self.v + ((goal - self.x) * stiff - self.v * brake) * h;
            self.x = self.x + self.v * h;
        }
        self.x
    }
}

/// Quanta parte dello sguardo in alto o in basso la fa il busto.
const NOD: f32 = 0.32;

/// Un piede fermo: dove appoggia nel mondo, e il passetto con cui si sposta.
#[derive(Clone, Copy)]
struct Plant {
    at: Vec3,
    yaw: f32,
    from: (Vec3, f32),
    /// 1 = appoggiato.
    t: f32,
}
impl Default for Plant {
    fn default() -> Plant {
        Plant { at: Vec3::ZERO, yaw: 0.0, from: (Vec3::ZERO, 0.0), t: 1.0 }
    }
}

/// Ciò che il corpo si ricorda da un fotogramma all'altro.
#[derive(Default)]
pub struct Gait {
    on: bool,
    phase: f32,
    go: f32,
    air: f32,
    fall: f32,
    /// Velocità addolcita, nello spazio dell'angelo, e quella vera del fotogramma prima.
    vel: Vec3,
    was: Vec3,
    yaw: f32,
    /// Di quanto il busto è rimasto indietro girandosi.
    trail: f32,
    hips: f32,
    lean: Spring<Vec2>,
    squash: Spring<f32>,
    flinch: Spring<Vec2>,
    heft: Spring<Vec3>,
    lag: Spring<Vec3>,
    kick: Spring<f32>,
    /// Il battito di ogni colpo: secco e breve, si legge anche quando la Caldaia spara fitta.
    knock: Spring<f32>,
    /// 1 = arma puntata, 0 = portata.
    ready: f32,
    run: f32,
    held: Arm,
    old: Arm,
    swap: f32,
    plant: [Plant; 2],
    down: [bool; 2],
    /// Mano sinistra libera dall'arma.
    loose: f32,
    raised: f32,
    elbow: [Option<f32>; 2],
    idle: f32,
    hurt: f32,
    shot: f32,
    wing: Spring<f32>,
    tip: Spring<f32>,
    cloth: Spring<Vec2>,
    /// Per ogni gamba la falda di sopra e quella di sotto: angolo e velocità.
    apron: [[Vec2; 2]; 2],
    censer: Spring<Vec2>,
}

/// Da 0 a 1 mentre `x` passa da `a` a `b`, senza spigoli.
pub fn span(x: f32, a: f32, b: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn turn(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
}
pub fn blend(a: Transform, b: Transform, k: f32) -> Transform {
    Transform::from_translation(a.translation.lerp(b.translation, k)).with_rotation(a.rotation.slerp(b.rotation, k))
}

/// Due ossa lunghe `len` che vanno da `from` a `to`, piegate verso `out`. `back` = da che parte guarda la piega: 1 il
/// gomito (z in avanti nel modello), -1 il ginocchio.
pub fn reach(from: Vec3, to: Vec3, out: Vec3, len: (f32, f32), back: f32) -> (Transform, Transform) {
    let (a, b) = len;
    let far = to - from;
    let l = far.length().clamp((a - b).abs() + 0.06, a + b - 0.004);
    let dir = far.normalize_or(Vec3::NEG_Y);
    let side = (out - dir * out.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    let x = (a * a - b * b + l * l) / (2.0 * l);
    let mid = from + dir * x + side * (a * a - x * x).max(0.0).sqrt();
    let bone = |p: Vec3, q: Vec3| {
        let y = (p - q).normalize_or(Vec3::Y);
        let z = (side - y * side.dot(y)).normalize_or(Vec3::Z) * back;
        Transform::from_translation(p).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
    };
    (bone(from, mid), bone(mid, from + dir * l))
}

// ------------------------------------------------------------------ fuori dal busto

/// Distanza dal busto. La sagoma di `suit.rs` è abbondante (da 4 a 9 cm attorno alla corazza vera): qui se ne toglie un poco,
/// se no due mani non arriverebbero mai alla stessa arma.
fn clear(p: Vec3) -> f32 {
    suit::clear(p) + 0.03
}
/// Raggi che devono restare fuori: gomito, avambraccio, mano.
const GIRTH: (f32, f32, f32) = (THICK.0 * 0.9, THICK.1 * 0.85, 0.095);
/// Fin dove arriva un polso: le due ossa, più quanto la spalla si sporge.
const SPAN: f32 = ARM.0 + ARM.1 + 0.075;
/// Verso cui si esce dal busto più in fretta, senza andare in su o in giù più del necessario.
fn away(p: Vec3) -> Vec3 {
    let e = 0.01;
    let d = |v: Vec3| clear(p + v * e) - clear(p - v * e);
    vec3(d(Vec3::X), d(Vec3::Y) * 0.4, d(Vec3::Z)).normalize_or(Vec3::NEG_Z)
}
/// Quanto una mano deve ancora venire avanti: per passare dall'altra parte del busto gira davanti, mai attraverso.
/// `side` 1 = destra.
fn around(p: Vec3, side: f32) -> f32 {
    let inner = span(0.46 - p.x * side, 0.0, 0.26);
    (p.z + mix(-0.60, 0.42, inner)).max(0.0) * inner.min(0.25) * 4.0
}
/// Quanto manca perché questi punti, ognuno col suo raggio, stiano fuori: lo spostamento da dare a tutti insieme.
/// `hands` sono i polsi, col loro lato: devono anche poterci arrivare senza passare nel petto.
fn eject(points: &[(Vec3, f32)], hands: &[(Vec3, f32)]) -> Vec3 {
    let mut by = Vec3::ZERO;
    for _ in 0..40 {
        let was = by;
        by.z -= hands.iter().map(|(p, side)| around(*p + by, *side)).fold(0.0, f32::max);
        for (p, side) in hands {
            let from = seat(if *side > 0.0 { Limb::ArmR } else { Limb::ArmL });
            let far = *p + by - from;
            by -= far.normalize_or_zero() * (far.length() - SPAN).max(0.0);
            // nessun gomito sta fuori: la mano si sposta dal suo lato e in avanti
            let to = *p + by;
            let deep = (0..12)
                .map(|k| {
                    let (u, f) = bend(from, to, Vec3::NEG_Y, k as f32 / 12.0 * TAU);
                    sunk(&u, &f)
                })
                .fold(9.0, f32::min);
            by += vec3(*side * 0.9, 0.0, -0.55) * deep;
        }
        let worst = points.iter().map(|(p, r)| (clear(*p + by) - r, *p + by)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, p)) = worst.filter(|w| w.0 < 0.0) {
            by += away(p) * (0.004 - d);
        }
        if by.distance(was) < 0.002 {
            break;
        }
    }
    by
}
/// Il braccio piegato con l'angolo `a` attorno alla linea spalla-polso, partendo da `out`. La spalla si sporge un poco
/// verso ciò che non arriva a prendere.
fn bend(from: Vec3, to: Vec3, out: Vec3, a: f32) -> (Transform, Transform) {
    let far = to - from;
    let more = (far.length() - (ARM.0 + ARM.1 - 0.03)).clamp(0.0, 0.115);
    let from = from + far.normalize_or_zero() * more;
    let dir = (to - from).normalize_or(Vec3::NEG_Y);
    let x = (out - dir * out.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    reach(from, to, x * a.cos() + dir.cross(x) * a.sin(), ARM, 1.0)
}
/// Quanto le due ossa entrano nel busto, in metri. L'attacco della spalla non conta: lì il braccio nasce.
pub fn sunk(upper: &Transform, fore: &Transform) -> f32 {
    let at = |t: &Transform, l: f32| t.translation - t.rotation * Vec3::Y * l;
    let up = [0.72, 1.0].map(|k| GIRTH.0 - clear(at(upper, ARM.0 * k)));
    // l'avambraccio si assottiglia dal gomito al polso
    let low = [0.25, 0.5, 0.75].map(|k| mix(GIRTH.1, THICK.2, k) - clear(at(fore, ARM.1 * k)));
    up.into_iter().chain(low).fold(0.0, f32::max)
}
/// Il braccio da spalla a polso, col gomito girato dove sta fuori dal busto. `last` è l'angolo del fotogramma prima.
fn arm(from: Vec3, to: Vec3, out: Vec3, last: &mut Option<f32>, dt: f32) -> (Transform, Transform) {
    let pose = |a: f32| bend(from, to, out, a);
    let cost = |a: f32| {
        let (u, f) = pose(a);
        let near = last.map_or(0.0, |l| 1.0 - (a - l).cos());
        sunk(&u, &f) * 60.0 + (1.0 - a.cos()) * 0.35 + near * 0.25
    };
    const N: usize = 24;
    let k = (0..N).min_by(|a, b| cost(on(*a, N)).total_cmp(&cost(on(*b, N)))).unwrap();
    // tra un angolo provato e l'altro si cerca il punto migliore
    let (mut best, mut wide) = (on(k, N), TAU / N as f32 * 0.5);
    for _ in 0..4 {
        best = [best - wide, best, best + wide].into_iter().min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap();
        wide *= 0.5;
    }
    let mut a = last.map_or(best, |l| l + wrap(best - l) * (1.0 - (-22.0 * dt).exp()));
    // il gomito arriva morbido, ma se la strada passa nel busto la salta
    for k in 1..=4 {
        let (u, f) = pose(a);
        if sunk(&u, &f) < 0.006 {
            break;
        }
        a += wrap(best - a) * k as f32 * 0.25;
    }
    *last = Some(a);
    pose(a)
}
fn on(k: usize, n: usize) -> f32 {
    k as f32 / n as f32 * TAU - PI
}

// ------------------------------------------------------------------------ passo

/// Dov'è un piede nel passo: `u` 0..1 nel ciclo, `duty` quanta parte del ciclo sta a terra, `cover` quanto terreno copre.
/// Restituisce avanzamento (positivo in avanti), alzata della caviglia, inclinazione (positiva: punta in su).
fn step(u: f32, duty: f32, cover: f32, lift: f32) -> (f32, f32, f32) {
    const TOE: f32 = 0.70;
    const HEEL: f32 = 0.26;
    if u < duty {
        // tallone, pianta, poi il tallone si stacca e spinge la punta
        let s = u / duty;
        let push = span(s, 0.60, 1.0);
        let tilt = HEEL * (1.0 - span(s, 0.0, 0.22)) - TOE * push;
        return (cover * (0.5 - s) + push * 0.035, (push * TOE).sin() * 0.15, tilt);
    }
    let v = (u - duty) / (1.0 - duty);
    let e = span(v, 0.0, 0.94);
    let up = (v * PI).sin();
    let tilt = mix(-TOE, HEEL, span(v, 0.25, 0.95)) - 0.25 * (v * PI * 2.0).sin().max(0.0);
    (cover * (e - 0.5) + 0.035 * (1.0 - e), up * lift * (1.25 - 0.5 * v) + TOE.sin() * 0.15 * (1.0 - v).powi(2), tilt)
}

/// Dove stanno i piedi da fermo; `side` 1 = destro. `lunge` apre l'affondo.
fn stand(side: f32, lunge: f32) -> Vec3 {
    vec3((0.265 + 0.05 * lunge.abs()) * side, 0.0, 0.10 * side + lunge * side * 0.26)
}

impl Gait {
    pub fn pose(&mut self, c: &Cue) -> Pose {
        let (p, dt, now) = (c.p, c.dt.clamp(1e-4, 0.05), c.now);
        let k = &p.kit;
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        if !self.on || self.plant[0].at.distance(c.at) > 6.0 {
            // appena arrivato, o spostato di colpo: i piedi ripartono da qui
            (self.on, self.yaw, self.was, self.held, self.old) = (true, c.yaw, p.vel, c.arm, c.arm);
            (self.swap, self.idle, self.shot) = (9.0, 0.0, p.since_shot);
            self.loose = (c.arm != Arm::Boiler) as i32 as f32;
            for (i, f) in self.plant.iter_mut().enumerate() {
                let at = c.at + Quat::from_rotation_y(c.yaw) * stand(1.0 - 2.0 * i as f32, 0.0);
                *f = Plant { at, yaw: c.yaw, from: (at, c.yaw), t: 1.0 };
            }
        }
        let mut steps = vec![];
        let home = Quat::from_rotation_y(-c.yaw);
        let vel = home * vec3(p.vel.x, 0.0, p.vel.z);
        let sp = vel.length();
        let spin = wrap(c.yaw - self.yaw).clamp(-0.5, 0.5);
        self.yaw = c.yaw;
        // la spinta di questo fotogramma: partenze, frenate, botte
        let push = home * (p.vel - self.was);
        self.was = p.vel;
        self.vel = self.vel.lerp(vel, ease(9.0));
        let slow = self.vel;

        // ---- cosa sta facendo
        let hit = p.since_hurt < self.hurt;
        self.hurt = p.since_hurt;
        let shot = p.since_shot < self.shot;
        self.shot = p.since_shot;
        if hit {
            let d = vec2(push.x, push.z).clamp_length_max(5.0);
            self.flinch.v += vec2(d.x, d.y) * 1.1 + vec2((now * 37.0).sin(), 1.0) * 1.2;
        }
        if c.arm != self.held {
            // dal punto in cui è arrivato il cambio: chi scorre in fretta le armi non riparte da capo
            if self.swap > SWAP * 0.42 {
                (self.old, self.swap) = (self.held, 0.0);
            }
            self.held = c.arm;
        }
        self.swap += dt;
        let away = self.swap < SWAP * 0.42;
        let shown = if away { self.old } else { c.arm };
        // 1 = arma abbassata al fianco, a metà del cambio
        let stow = span(self.swap, 0.0, SWAP * 0.42) * (1.0 - span(self.swap, SWAP * 0.42, SWAP * 1.15));
        let blade = shown == Arm::Scraper;
        let work = k.reload > 0.0 || k.swing.is_some() || k.push.is_some() || k.charge > 0.0;
        let up = if p.air > 0.09 { 1.0 } else { 0.0 };
        let fall = self.fall;
        self.air += (up - self.air) * ease(12.0);
        let air = self.air;
        self.fall = if up > 0.0 { p.vel.y } else { 0.0 };
        if up == 0.0 && fall < -2.5 {
            // atterra: le gambe incassano, e l'arma scende dopo
            self.squash.v -= (-fall * 0.17).min(1.7);
            self.heft.v.y -= (-fall * 0.12).min(1.2);
            steps.push((c.at, (-fall * 0.35).min(3.0)));
        }
        let aiming = p.aim || p.since_shot < 1.5 || k.press > 0.5 || work;
        let sprint = sp > (WALK + RUN) * 0.5 && !aiming;
        self.run += (sprint as i32 as f32 - self.run) * ease(6.0);
        let want = if aiming {
            1.0
        } else if sprint {
            0.0
        } else if blade {
            1.0
        } else {
            0.35
        };
        self.ready += (want - self.ready)
            * ease(if shot {
                40.0
            } else if want > self.ready {
                13.0
            } else {
                4.5
            });
        let (ready, run) = (self.ready, self.run);
        let calm = sp < 0.2 && up == 0.0 && spin.abs() < 0.002 && !aiming && p.halo.open.is_none() && self.swap > 1.0;
        self.idle = if calm { self.idle + dt } else { 0.0 };
        // ogni tanto, da fermo: controlla l'arma, si scrolla, si guarda attorno
        let (turnip, which) = ((self.idle - 3.0).max(0.0) % 7.0, ((self.idle - 3.0).max(0.0) / 7.0) as i32 % 3);
        let bored = if self.idle > 3.0 { span(turnip, 0.0, 0.5) * (1.0 - span(turnip, 2.4, 3.1)) } else { 0.0 };
        let quirk = |n: i32| if which == n { bored } else { 0.0 };

        // ---- passo: la cadenza è lenta e quasi costante, a cambiare è quanto terreno copre
        let fast = span(sp, 2.1, WALK) * 0.5 + span(sp, WALK, RUN) * 0.5;
        let (duty, cover) = if fast < 0.5 {
            (mix(0.52, 0.38, fast * 2.0), mix(0.68, 0.80, fast * 2.0))
        } else {
            (mix(0.38, 0.29, fast * 2.0 - 1.0), mix(0.80, 0.90, fast * 2.0 - 1.0))
        };
        let cover = cover * (0.30 + 0.70 * (sp / 2.1).min(1.0));
        let moving = sp > 0.35 && up == 0.0;
        self.go += (moving as i32 as f32 - self.go) * ease(if moving { 12.0 } else { 8.0 });
        let go = self.go * (1.0 - air);
        if moving {
            self.phase = (self.phase + sp * duty / cover * dt).fract();
        }
        let phase = self.phase;
        let wave = |u: f32| (u * TAU).sin();
        // a metà appoggio il corpo è più basso, a metà volo più alto; la discesa è più svelta della salita
        let u = (phase * 2.0 - duty + 0.10 * wave(phase * 2.0)).fract();
        let bounce = -(u * TAU).cos() * mix(0.022, 0.050, fast) * go;
        // il peso passa da una gamba all'altra
        let sway = wave(phase - duty * 0.5 + 0.25) * go;
        let way = slow.normalize_or(Vec3::NEG_Z);
        let back = if way.z > 0.35 { -1.0 } else { 1.0 };
        // il bacino si gira verso dove si va, camminando di lato
        let hips = if sp > 0.35 { (-way.x * back).atan2((-way.z * back).max(0.45)).clamp(-0.65, 0.65) } else { 0.0 };
        self.hips += (hips - self.hips) * ease(7.0);
        self.trail = ((self.trail - spin) * (-dt * mix(5.0, 13.0, ready)).exp()).clamp(-0.55, 0.55);

        // ---- molle del busto
        let hard = push.with_y(0.0).clamp_length_max(1.5);
        self.lean.v += vec2(hard.z, -hard.x) * 0.55;
        let lean = self.lean.to(
            vec2(slow.z * mix(0.022, 0.034, run), -slow.x * 0.024 + spin / dt * 0.010 * run),
            60.0,
            10.0,
            dt,
        );
        let squash = self.squash.to(0.0, 150.0, 15.0, dt).clamp(-0.20, 0.06);
        let flinch = self.flinch.to(Vec2::ZERO, 110.0, 12.0, dt).clamp(Vec2::splat(-0.45), Vec2::splat(0.45));
        if shot && !blade {
            if shown == Arm::Boiler {
                // più i colpi sono fitti, meno pesa ognuno: la spinta media sale, ma non inchioda le braccia indietro
                let tight = arms::cadence(k.press) / arms::cadence(0.0);
                self.kick.v += (7.0 + 5.0 * k.press) * tight;
                self.knock.v += 45.0;
            } else {
                self.kick.v += 26.0;
            }
        }
        let kick = self.kick.to(0.0, 260.0, if shown == Arm::Boiler { 24.0 } else { 19.0 }, dt).clamp(-0.4, 1.6);
        let kick = kick + self.knock.to(0.0, 2400.0, 60.0, dt).clamp(-0.1, 0.5);
        let breath = (now * 1.35).sin();
        // colpo d'ala
        let since = k.since_wing;
        let beat = (1.0 - span(since, 0.12, 0.62)) * (since < 0.7) as i32 as f32;

        // ---- miracoli: la sinistra lascia l'arma, si alza verso il mirino e lancia
        let open = p.halo.open.is_some();
        self.raised += (open as i32 as f32 - self.raised) * ease(if open { 14.0 } else { 9.0 });
        let cast = p.halo.last.filter(|l| l.2 < 0.85).map(|l| (ROLES[l.0], l.2));
        let (sign, sign_w, duck, wrench) = gesture(self.raised, cast, c.pitch);

        let stance = tools::stance(k, c.pitch * (0.92 - NOD));
        let stance = if blade { stance } else { tools::Stance::default() };

        // ---- gambe
        let dip = 0.045 + go * 0.105 * cover * cover - squash
            + duck
            + stance.dip * (1.0 - air)
            + beat * 0.03
            + 0.008 * (1.0 - breath) * (1.0 - go)
            + quirk(1) * 0.02;
        let root = Quat::from_rotation_y(c.yaw);
        let lunge = stance.lunge;
        let ground = |at: Vec3| {
            // sulle strutture non si sa dov'è il piano: lì il piede resta alla quota del corpo
            let here = (c.soil)(c.at);
            if (c.at.y - here).abs() < 0.12 { ((c.soil)(at) - c.at.y).clamp(-0.28, 0.28) } else { 0.0 }
        };
        let legs = [1.0f32, -1.0].map(|side| {
            let n = (side < 0.0) as usize;
            // da fermo: piantato nel mondo, e quando il corpo si allontana fa un passo solo
            let busy = self.plant[1 - n].t < 1.0;
            let goal = c.at + Quat::from_rotation_y(c.yaw + self.trail) * stand(side, lunge);
            let f = &mut self.plant[n];
            let off = (goal - f.at).with_y(0.0).length();
            let twist = wrap(c.yaw - f.yaw).abs();
            if f.t >= 1.0 && go < 0.3 && up == 0.0 && !busy && (off > 0.17 || twist > 0.50) {
                (f.from, f.t) = ((f.at, f.yaw), 0.0);
            }
            if f.t < 1.0 {
                f.t = (f.t + dt / if lunge != 0.0 { 0.17 } else { 0.30 }).min(1.0);
                let e = span(f.t, 0.0, 1.0);
                f.at = f.from.0.lerp(goal, e);
                f.yaw = f.from.1 + wrap(c.yaw - f.from.1) * e;
                if f.t >= 1.0 && go < 0.3 {
                    steps.push((f.at, 0.5));
                }
            }
            let hop = (f.t * PI).sin() * 0.085;
            let still = home * (f.at - c.at).with_y(0.0) + Vec3::Y * hop;
            let toe = wrap(f.yaw - c.yaw).clamp(-0.9, 0.9);
            // in cammino
            let u = (phase + if side > 0.0 { 0.0 } else { 0.5 }).fract();
            let (ahead, lift, tilt) = step(u, duty, cover, mix(0.12, 0.24, fast));
            let walk = way * ahead * vec3(0.72, 0.0, 1.0) + vec3((0.150 - 0.030 * run) * side, lift, 0.02);
            let landed = u < duty;
            if landed && !self.down[n] && go > 0.5 {
                steps.push((c.at + root * walk.with_y(0.0), mix(0.8, 1.7, fast)));
                self.squash.v -= mix(0.05, 0.12, fast);
                self.heft.v.y -= mix(0.04, 0.10, fast);
            }
            self.down[n] = landed;
            // in aria: salendo si raccoglie un ginocchio, scendendo le gambe cercano terra; nello scatto restano dietro
            let rise = span(p.vel.y, -3.0, 2.5);
            let (a, b) = if side > 0.0 {
                (vec3(0.18, 0.36, -0.24), vec3(0.23, 0.10, -0.16))
            } else {
                (vec3(-0.20, 0.10, 0.30), vec3(-0.23, 0.03, 0.10))
            };
            let fly = b.lerp(a, rise) - slow.with_y(0.0).clamp_length_max(9.0) * 0.045 * beat;
            let at = still.lerp(walk, go);
            let at = at + Vec3::Y * ground(c.at + root * at) * (1.0 - air);
            let at = at.lerp(fly, air) + Vec3::Y * ANKLE;
            if go > 0.3 || air > 0.3 {
                let w = c.at + root * at.with_y(0.0);
                self.plant[n] = Plant { at: w, yaw: c.yaw, from: (w, c.yaw), t: 1.0 };
            }
            // il bacino accompagna i colpi col corpo
            let q = Quat::from_rotation_y(self.hips * go + stance.twist * 0.35 * (1.0 - go));
            let hip = q * seat(if side > 0.0 { Limb::LegR } else { Limb::LegL }).with_y(0.0)
                + vec3(sway * 0.030, seat(Limb::LegR).y - dip + bounce, 0.0);
            let knee = q * vec3(0.20 * side * (1.0 - 0.6 * go), 0.0, -1.0);
            let (thigh, shin) = reach(hip, at, knee, LEG, -1.0);
            let ankle = shin.transform_point(Vec3::NEG_Y * LEG.1);
            let flat = way.z.abs().max(0.35);
            let foot = turn(
                self.hips * go + toe * (1.0 - go) - 0.24 * side * (1.0 - go) - 0.07 * side,
                tilt * go * back * flat - mix(0.30, 0.65, rise) * air,
                0.0,
            );
            (thigh, shin, Transform::from_translation(ankle).with_rotation(foot))
        });

        // ---- busto
        let mut moves = tools::moves(shown, k, p.since_shot, now);
        let square = match shown {
            Arm::Scraper => 0.0,
            Arm::Punch => mix(-0.05, 0.16, ready) - 0.40 * moves.look,
            _ => mix(-0.35, -0.75, ready),
        };
        let square = mix(square, square * 0.35, self.raised.max(stow * 0.5));
        let face = square + stance.twist + self.trail + wrench + self.hips * go * 0.30 * (1.0 - ready)
            - wave(phase + 0.25 - duty * 0.5) * mix(0.07, 0.15, run) * go
            + quirk(2) * (turnip * 1.5).sin() * 0.45;
        let chest = Transform::from_translation(vec3(
            sway * 0.030 + lean.y * 0.10,
            seat(Limb::Body).y - dip + bounce,
            lean.x * 0.12 + kick * 0.014,
        ))
        .with_rotation(turn(
            face,
            // guardando in alto o in basso si piega anche il busto, non solo le braccia
            -0.07 + c.pitch * NOD + lean.x + flinch.y * 0.5 + kick * 0.045 - stance.bow - beat * 0.22 - duck * 1.1
                + squash * 0.9
                + breath * 0.012 * (1.0 - go)
                - quirk(0) * 0.05,
            lean.y - sway * 0.045 - flinch.x * 0.5 + quirk(1) * (now * 17.0).sin() * 0.05,
        ));

        // ---- arma: puntata, portata, messa via; il peso la tiene indietro
        self.heft.v -= hard * 0.16 + Vec3::Y * (push.y * 0.02).clamp(-0.1, 0.1);
        let heft = self.heft.to(Vec3::ZERO, 95.0, 11.0, dt).clamp_length_max(0.09);
        self.lag.v += vec3(-spin * 9.0, 0.0, spin * 5.0) * mix(1.0, 0.45, ready);
        let lag = self.lag.to(Vec3::ZERO, 85.0, 12.0, dt).clamp_length_max(0.40);
        let bob = vec3(sway * 0.012, bounce * 0.5 + (phase * 2.0 * TAU + 1.0).sin() * 0.010 * go, 0.0);
        let set = |t: Transform| chest * t;
        let hold = |at: Vec3, yaw: f32, pitch: f32, roll: f32| {
            Transform::from_translation(at).with_rotation(turn(yaw, pitch, roll))
        };
        let swing = wave(phase) * go;
        let aim =
            Quat::from_rotation_y(lag.x) * Quat::from_rotation_x(c.pitch + kick * 0.09) * Quat::from_rotation_z(lag.z);
        let mut gun = if blade {
            // la impugna in fondo, con la destra: è lei che decide dove sta l'arma
            let r = chest.rotation * turn(stance.turn, stance.lift, 0.0) * Quat::from_rotation_x(-FRAC_PI_2);
            let hand = vec3(0.50 - stance.turn * 0.30, 0.10, -0.36 + stance.back * 0.6);
            // con due mani il manico sta davanti al petto
            let hand = hand.lerp(vec3(0.10, 0.24 + stance.high, -0.52), stance.both);
            let at = chest.transform_point(hand) - r * tools::grips(Arm::Scraper)[0].translation;
            let held = Transform::from_translation(at).with_rotation(r);
            // in corsa la lama striscia dietro, di taglio; per arrivarci passa in fuori, non attraverso il corpo
            let mid = set(hold(vec3(0.62, -0.05, -0.12), -1.45, -0.45, 0.6));
            let drag = set(hold(vec3(0.60 + 0.02 * swing, -0.16, 0.02 + 0.10 * swing), -2.95, -0.36, 1.45));
            let e = 1.0 - ready;
            if e < 0.5 { blend(held, mid, span(e, 0.0, 0.5)) } else { blend(mid, drag, span(e, 0.5, 1.0)) }
        } else {
            let (hip, off, low) = if shown == Arm::Punch {
                let low =
                    hold(vec3(0.50, -0.20 + 0.03 * swing.abs(), -0.14 - 0.16 * swing), 0.05, -0.75 + 0.25 * swing, 0.0);
                (vec3(0.34, 1.40, -0.10), vec3(0.0, -0.03, -0.60), low)
            } else {
                // di traverso davanti alla pancia, la canna in basso a sinistra
                let low = hold(vec3(0.20, 0.0, -0.52), 0.80 + 0.08 * swing, -0.36 + 0.05 * swing.abs(), -0.12);
                (vec3(0.24, 1.22, -0.26), vec3(0.0, -0.05, -0.26), low)
            };
            let high =
                Transform::from_translation(hip - Vec3::Y * (dip * 0.7 - bounce * 0.7) + aim * off).with_rotation(aim);
            blend(set(low), high, ready)
        };
        // da fermo ogni tanto la inclina e la controlla
        gun = gun * blend(Transform::IDENTITY, hold(vec3(0.0, 0.03, 0.0), 0.10, 0.22, -0.40), quirk(0));
        gun.translation += heft + bob + gun.rotation * Vec3::Z * kick * 0.045 + breath * Vec3::Y * 0.004 * (1.0 - go);
        gun = gun * moves.gun;
        if stow > 0.0 {
            // sotto e dietro il fianco destro, poi torna su con l'altra
            let hipward = if shown == Arm::Boiler {
                set(hold(vec3(0.36, -0.16, -0.56), 0.45, -1.10, 0.0))
            } else {
                set(hold(vec3(0.62, -0.16, -0.10), -0.2, -1.05, 0.25))
            };
            gun = blend(gun, hipward, stow);
        }

        // ---- mani
        let grip = tools::grips(shown);
        let to_chest = |t: Transform| Transform {
            translation: chest.rotation.inverse() * (t.translation - chest.translation),
            rotation: chest.rotation.inverse() * t.rotation,
            ..t
        };
        let wrist = |g: Transform| g.translation - g.rotation * PALM;
        // la sinistra tiene l'arma solo se serve: di corsa col Punzone o col Raschiatoio dondola
        let one = match shown {
            Arm::Punch => 1.0 - moves.left.1,
            Arm::Scraper => 1.0 - stance.both,
            _ => 0.0,
        };
        self.loose += (one.max(stow) - self.loose) * ease(16.0);
        let left = blend(grip[1], moves.left.0, moves.left.1);
        // prima l'arma intera esce dal busto, con tutto ciò che la tiene
        let mine = to_chest(gun);
        let hands = [mine * grip[0], mine * left];
        let held = 1.0 - self.loose.max(sign_w).max(moves.belt);
        let mut solid = vec![(hands[0].translation, GIRTH.2), (wrist(hands[0]), GIRTH.2)];
        for (at, r) in tools::bulk(shown) {
            solid.push((mine.transform_point(*at), *r));
        }
        let mut wrists = vec![(wrist(hands[0]), 1.0)];
        let mut by = if held < 1.0 { eject(&solid, &wrists) } else { Vec3::ZERO };
        if held > 0.0 {
            // con due mani si sposta quanto serve a entrambe; mentre la sinistra lascia o prende, una via di mezzo
            wrists.push((wrist(hands[1]), -1.0));
            solid.extend([(hands[1].translation, GIRTH.2), (wrist(hands[1]), GIRTH.2)]);
            by = by.lerp(eject(&solid, &wrists), held);
            if held < 1.0 {
                // la via di mezzo tra due punti fuori può stare dentro
                let near: Vec<_> = solid.iter().map(|(p, r)| (*p + by, *r)).take(solid.len() - 2).collect();
                by += eject(&near, &[(wrists[0].0 + by, 1.0)]);
            }
        }
        gun.translation += chest.rotation * by;
        let hands = hands.map(|h| h.with_translation(h.translation + by));
        // dove sta la sinistra quando non tiene l'arma: dondola, prende i colpi dalla cintura, lancia
        let dangle = Transform::from_translation(vec3(-0.56, -0.20 + 0.10 * swing.abs(), -0.08 + 0.30 * swing))
            .with_rotation(turn(-0.15, 0.25 + 0.9 * swing.max(0.0) + 0.25 * run, -0.10));
        // col Punzone puntato la sinistra resta davanti, chiusa, a bilanciare
        let guard = Transform::from_translation(vec3(-0.44, 0.06, -0.46)).with_rotation(turn(-0.45, 1.05, 0.0));
        let poised = if shown == Arm::Punch { ready * (1.0 - stow) } else { 0.0 };
        let dangle = blend(dangle, guard, poised);
        // col Raschiatoio fa da contrappeso: avanti mentre la lama si carica, indietro mentre taglia
        let fore = Transform::from_translation(vec3(-0.40, 0.24, -0.52)).with_rotation(turn(-0.30, 1.25, 0.0));
        let aft = Transform::from_translation(vec3(-0.80, 0.02, 0.16)).with_rotation(turn(0.5, -0.2, -0.7));
        let poised = if blade { span(stance.dip, 0.0, 0.07) * (1.0 - stow) } else { 0.0 };
        let dangle = blend(dangle, blend(fore, aft, span(stance.twist, -0.75, 0.70)), poised);
        let belt = Transform::from_translation(vec3(-0.42, -0.12, -0.32)).with_rotation(turn(-0.5, 0.5, 0.2));
        let mut l = blend(hands[1], dangle, self.loose);
        l = blend(l, belt, moves.belt);
        l = blend(l, sign, sign_w);
        let own = eject(&[(l.translation, GIRTH.2), (wrist(l), GIRTH.2)], &[(wrist(l), -1.0)]);
        l.translation += own;
        let targets = [hands[0], l];
        if moves.fed {
            // il caricatore sta nella mano finché non arriva al tamburo
            let inv = to_chest(gun);
            let q = inv.rotation.inverse();
            let there = moves.parts[4];
            let hand = q * (l.translation - inv.translation);
            moves.parts[4].translation = hand.lerp(there.translation, moves.left.1 * moves.left.1);
        }
        let arms = [0, 1].map(|i| {
            let from = seat(if i == 0 { Limb::ArmR } else { Limb::ArmL });
            let out = if i == 0 { vec3(1.3, -1.0, 0.35) } else { vec3(-1.4, -1.0, 0.15) };
            let (upper, fore) = arm(from, wrist(targets[i]), out, &mut self.elbow[i], dt);
            let end = fore.transform_point(Vec3::NEG_Y * ARM.1);
            (upper, fore, Transform::from_translation(end).with_rotation(targets[i].rotation))
        });

        // ---- telo, grembiule, turibolo
        let mut behind = 0.0f32;
        for l in &legs {
            behind = behind.max(l.2.translation.z);
        }
        let w = (sp / WALK).min(1.4);
        let drag = (-slow.z).clamp(-2.0, 7.0) * 0.085 + air * (0.35 - p.vel.y * 0.10).clamp(-0.1, 0.9);
        let flap = (now * 7.0).sin() * 0.035 * (w + air);
        let rest = vec2(-(drag + flap).max(behind * 0.95 - 0.10).clamp(-0.02, 1.25), -slow.x * 0.05 + sway * 0.08);
        self.cloth.v += vec2(squash * dt * 30.0, spin * 9.0);
        self.cloth.to(rest, 95.0, 10.0, dt);
        self.cloth.x = self.cloth.x.clamp(vec2(-1.4, -0.6), vec2(0.04, 0.6));
        self.drape(&legs, &chest, dt);
        let hang = vec2(-(-slow.z).clamp(-3.0, 7.0) * 0.045 - air * 0.15, 0.06 - slow.x * 0.05);
        self.censer.v += vec2(hard.z * 0.8 + kick * dt * 3.0 - beat * 22.0 * dt, spin * 5.0 - hard.x * 0.8);
        self.censer.v += vec2(wave(phase * 2.0) * 4.0, wave(phase) * 5.0) * go * w * dt;
        self.censer.to(hang, 55.0, 2.4, dt);
        self.censer.x = self.censer.x.clamp(vec2(-1.2, 0.02), vec2(0.7, 0.9));

        // ---- ali: si alzano, sbattono giù, le punte arrivano dopo
        let clap = if since < 0.7 {
            -0.75 * span(since, 0.0, 0.07) + 1.55 * span(since, 0.07, 0.22) - 0.80 * span(since, 0.26, 0.62)
        } else {
            0.0
        };
        let ruffle = quirk(1) * (now * 23.0).sin() * 0.12;
        let flare = air * mix(0.55, 0.80, span(-p.vel.y, 0.0, 6.0)) + beat + self.raised * 0.16 + sign_w * 0.10;
        let want = flare + go * 0.07 + breath * 0.012 + ruffle + quirk(1) * 0.15 - squash * 1.6 + stance.dip * 0.8;
        let spread = self.wing.to(want.clamp(0.0, 1.05), 160.0, 15.0, dt).clamp(0.0, 1.05);
        let tip = self.tip.to(clap + bounce * 2.2 + ruffle, 210.0, 13.0, dt);

        let look = quirk(2) * vec2((turnip * 1.5).sin() * 0.55, 0.05) + (quirk(0) + moves.look) * vec2(-0.18, -0.55);
        Pose {
            chest,
            face,
            legs,
            arms,
            gun,
            shown,
            moves,
            gaze: look,
            kick,
            spread,
            clap: clap + bounce * 1.4,
            tip,
            beat,
            sway,
            cloth: self.cloth.x,
            apron: self.apron.map(|a| [a[0].x, a[1].x]),
            censer: self.censer.x,
            heft: (heft, lag),
            walk: (phase, go),
            sink: -squash,
            stow,
            steps,
        }
    }

    /// Il grembiule: ogni telo sta appoggiato alla sua coscia, che lo spinge avanti; quando la gamba torna, ricade tardi.
    fn drape(&mut self, legs: &[(Transform, Transform, Transform); 2], chest: &Transform, dt: f32) {
        let to_chest = chest.compute_affine().inverse();
        for (k, flaps) in self.apron.iter_mut().enumerate() {
            let (hip, knee) = (legs[k].0.translation, legs[k].1.translation);
            let mut hinge = suit::APRON;
            // la falda di sopra scavalca metà coscia, quella di sotto il ginocchio
            for (n, over) in [[(0.35, 0.20), (0.50, 0.20)], [(0.75, 0.19), (1.0, 0.17)]].into_iter().enumerate() {
                let push = over.map(|(f, thick)| {
                    let p = to_chest.transform_point3(hip.lerp(knee, f));
                    let (ahead, down) = (hinge.z - p.z, hinge.y - p.y);
                    ahead.atan2(down) + (thick / ahead.hypot(down)).min(1.0).asin()
                });
                let push = push[0].max(push[1]).clamp(0.03, 1.6);
                let a = &mut flaps[n];
                a.y += ((push - a.x) * 90.0 - a.y * 11.0) * dt;
                a.x += a.y * dt;
                if a.x < push {
                    *a = vec2(push, a.y.max(0.0));
                }
                hinge -= vec3(0.0, a.x.cos(), a.x.sin()) * suit::FOLD;
            }
        }
    }
}

/// Il gesto della sinistra per i miracoli, nello spazio del busto: dove sta la mano, quanto conta, quanto ci si abbassa,
/// quanto il busto accompagna.
fn gesture(raised: f32, cast: Option<(Role, f32)>, pitch: f32) -> (Transform, f32, f32, f32) {
    let at = |x: f32, y: f32, z: f32, tilt: f32| {
        Transform::from_translation(vec3(x, y, z)).with_rotation(turn(-0.15, tilt, 0.0))
    };
    // la mano aperta verso il mirino, col braccio quasi teso
    let call = at(-0.34, 0.52 + pitch * 0.35, -0.50, 1.25);
    let Some((role, t)) = cast else { return (call, raised, 0.0, raised * -0.10) };
    let fade = 1.0 - span(t, 0.48, 0.80);
    let (cock, strike, duck, wrench) = match role {
        // un pugno in avanti
        Role::Attack => (at(-0.52, 0.34, -0.12, 0.9), at(-0.24, 0.44 + pitch * 0.4, -0.66, 1.45), 0.05, -0.42),
        // dall'alto a terra
        Role::Guard => (at(-0.42, 0.86, -0.36, 2.3), at(-0.42, -0.12, -0.46, 0.35), 0.17, -0.18),
        // spazza all'indietro
        Role::Move => (at(-0.40, 0.40, -0.50, 1.2), at(-0.68, 0.10, 0.26, -0.5), 0.06, 0.30),
    };
    let (a, b) = (span(t, 0.0, 0.09), span(t, 0.09, 0.20));
    let hand = blend(blend(call, cock, a), strike, b);
    (hand, fade, duck * b * fade, (0.22 * a * (1.0 - b) + wrench * b) * fade)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{DT, Input, World};

    /// Quanto entrano nel busto le braccia, le mani e l'arma, e quanto le mani mancano la presa.
    fn faults(o: &Pose) -> [(f32, &'static str); 5] {
        let c = o.chest;
        let gun = blend(o.gun, o.gun, 0.0);
        let mine = |p: Vec3| c.rotation.inverse() * (gun.transform_point(p) - c.translation);
        let palm = |k: usize| o.arms[k].2.transform_point(PALM);
        let bulk = tools::bulk(o.shown).iter().map(|(p, r)| r - suit::hull(mine(*p))).fold(0.0, f32::max);
        // contro la corazza disegnata, non contro la sagoma che usa la posa
        let deep = |k: usize| {
            let (u, f, _) = &o.arms[k];
            let at = |t: &Transform, l: f32| t.translation - t.rotation * Vec3::Y * l;
            let up = [0.6, 0.8, 1.0].map(|n| THICK.0 - suit::hull(at(u, ARM.0 * n)));
            let low = [0.2, 0.4, 0.6, 0.8, 1.0].map(|n| mix(THICK.1, THICK.2, n) - suit::hull(at(f, ARM.1 * n)));
            up.into_iter().chain(low).fold(0.0, f32::max)
        };
        [
            (deep(0), "braccio destro"),
            (deep(1), "braccio sinistro"),
            (GIRTH.2 - suit::hull(palm(0)).min(suit::hull(palm(1))), "mani"),
            (bulk, "arma"),
            (palm(0).distance(mine(tools::grips(o.shown)[0].translation)), "presa destra"),
        ]
    }

    /// Ogni arma, guardando in alto, dritto e in basso, facendo tutto ciò che il gioco permette.
    #[test]
    fn le_braccia_restano_fuori_dal_corpo() {
        type Do = fn(usize, &mut Input);
        let acts: [(&str, Do); 15] = [
            ("fermo", |_, _| {}),
            ("cammina", |_, i| i.mv = vec2(0.0, 1.0)),
            ("corre", |_, i| (i.mv, i.sprint) = (vec2(0.0, 1.0), true)),
            ("indietro", |_, i| i.mv = vec2(0.0, -1.0)),
            ("di lato", |n, i| i.mv = vec2(if n / 40 % 2 == 0 { 1.0 } else { -1.0 }, 0.0)),
            ("salta", |n, i| (i.jump, i.mv) = (n % 70 == 10, vec2(0.0, 1.0))),
            ("mira", |_, i| i.aim = true),
            ("spara", |n, i| (i.fire, i.heavy) = (n % 90 < 60, false)),
            ("catena", |n, i| i.fire = n % 5 == 0),
            ("spinge", |n, i| (i.fire, i.mv) = (n % 140 < 110, vec2(0.0, 1.0))),
            ("carica", |n, i| i.heavy = n % 110 < 40),
            ("ricarica", |n, i| (i.fire, i.reload) = (n < 25, n > 30)),
            ("ricarica di corsa", |n, i| (i.fire, i.reload, i.mv, i.sprint) = (n < 25, n > 30, vec2(0.0, 1.0), true)),
            ("scatta", |n, i| (i.dash, i.mv) = (n % 60 == 20, vec2(1.0, 0.0))),
            ("lancia", |n, i| (i.halo, i.fire, i.jump) = (n % 120 == 5, n % 120 == 38, false)),
        ];
        let mut worst: Vec<(f32, String)> = vec![];
        std::thread::scope(|s| {
            let jobs: Vec<_> = Arm::KIT
                .into_iter()
                .flat_map(|arm| [-1.2f32, -0.5, 0.0, 0.6, 1.2].map(|p| (arm, p)))
                .map(|(arm, pitch)| {
                    s.spawn(move || {
                        let mut out = vec![];
                        for (name, act) in acts {
                            let mut w = World::new(1);
                            w.players[0].pos = Vec3::ZERO;
                            let mut g = Gait::default();
                            let mut bad = [(0.0f32, 0usize); 5];
                            let mut say = [const { String::new() }; 5];
                            for n in 0..300 {
                                // lo sguardo gira un poco, e ogni tanto cambia arma
                                let yaw = (n as f32 * 0.03).sin() * 0.8;
                                let ray_d = turn(yaw, pitch, 0.0) * Vec3::NEG_Z;
                                let ray_o = w.players[0].pos + Vec3::Y * 1.62;
                                let mut i = Input { arm, yaw, pitch, ray_o, ray_d, ..Default::default() };
                                if n > 260 {
                                    i.arm = Arm::KIT[(n / 25) % 3];
                                }
                                act(n, &mut i);
                                w.step(&[i]);
                                let p = &w.players[0];
                                let soil = |_: Vec3| 0.0;
                                let now = n as f32 * DT;
                                let o = g.pose(&Cue { dt: DT, now, yaw, pitch, arm: i.arm, p, at: p.pos, soil: &soil });
                                for (k, f) in faults(&o).iter().enumerate() {
                                    if f.0 > bad[k].0 {
                                        bad[k] = (f.0, n);
                                        let a = &o.arms[(k == 1) as usize];
                                        say[k] = format!("gomito {:.2} polso {:.2}", a.1.translation, a.2.translation);
                                    }
                                }
                                assert!(o.legs.iter().all(|l| l.2.translation.is_finite()), "{arm:?} {name} {n}");
                            }
                            for (k, what) in ["br dx", "br sx", "mani", "arma", "presa dx"].into_iter().enumerate() {
                                out.push((bad[k].0, format!("{what} {arm:?} {pitch} {name} f{} {}", bad[k].1, say[k])));
                            }
                        }
                        out
                    })
                })
                .collect();
            worst = jobs.into_iter().flat_map(|j| j.join().unwrap()).collect();
        });
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        // il peggiore per ogni arma e azione
        let mut seen = std::collections::HashSet::new();
        for (d, s) in worst.iter().take_while(|w| w.0 > 0.01) {
            let w: Vec<&str> = s.split(' ').filter(|x| x.parse::<f32>().is_err()).collect();
            if seen.insert(w[..4].join(" ")) {
                println!("{:.1} cm  {s}", d * 100.0);
            }
        }
        // la misura vede davvero la corazza
        assert!(suit::hull(vec3(0.0, 0.3, 0.0)) < -0.1 && suit::hull(vec3(0.0, 0.3, -0.5)) > 0.1);
        for (d, s) in worst {
            assert!(d < if s.starts_with("presa") { 0.035 } else { 0.01 }, "{d:.3} {s}");
        }
    }
}

#[test]
fn il_rinculo_batte_anche_in_pressione() {
    // la Caldaia a tutta pressione, vista a 60 fotogrammi: l'arma deve muoversi a ogni colpo, senza restare indietro
    let (mut kick, mut knock) = (Spring::<f32>::default(), Spring::<f32>::default());
    let (dt, gap) = (1.0 / 60.0, arms::cadence(1.0));
    let (mut wait, mut seen) = (0.0, vec![]);
    for n in 0..180 {
        wait -= dt;
        if wait <= 0.0 {
            wait += gap;
            kick.v += 12.0 * gap / arms::cadence(0.0);
            knock.v += 45.0;
        }
        let x = kick.to(0.0, 260.0, 24.0, dt) + knock.to(0.0, 2400.0, 60.0, dt).clamp(-0.1, 0.5);
        if n > 60 {
            seen.push(x);
        }
    }
    let (lo, hi) = seen.iter().fold((9.0f32, -9.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
    println!("rinculo in pressione tra {lo:.2} e {hi:.2}");
    assert!(hi - lo > 0.10 && hi < 1.1, "{lo} {hi}");
}
