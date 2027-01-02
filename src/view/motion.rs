//! Come si muove l'angelo: una corazza pesante che cammina. Qui ci sono solo conti, niente Bevy: da ciò che dice la
//! simulazione esce la posa di ogni pezzo, così i test possono guardarla senza aprire una finestra.
//!
//! Il passo parte da persone vere (`human.rs`); la corazza ci mette il peso. I piedi: a terra restano dove hanno appoggiato,
//! qualunque cosa faccia il corpo. Il corpo: bacino, vita e petto girano ognuno per conto suo. Le piastre: ognuna pende dal
//! suo cardine, il corpo la spinge, il peso la fa ricadere, e a fine corsa sbatte. Le braccia: prima si spinge fuori dal busto ciò che le mani tengono, poi il gomito gira finché sta fuori anche lui.
use super::angel::{Limb, seat};
use super::human;
use super::plunge::Plunge;
use super::suit::{self, ANKLE, ARM, BALL, LEG, PALM, PELVIS, THICK};
use super::brandish;
use super::tools::{self, Moves, Stance};
use super::tumble::{self, Frame};
use crate::sim::arms::{self, SWAP};
use crate::sim::deck::Wonder;
use crate::sim::{Arm, CREEP, Player, RUN, WALK, wrap};
use bevy::math::{EulerRot, Mat3, Quat, Vec2, Vec3, vec2, vec3};
use bevy::prelude::Transform;
use std::f32::consts::{PI, TAU};

/// Ciò che serve sapere in un fotogramma.
pub struct Cue<'a> {
    pub dt: f32,
    pub now: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub arm: Arm,
    pub p: &'a Player,
    /// A che punto si è tra un passo della simulazione e l'altro.
    pub alpha: f32,
    /// Dove si vede chi gioca, tra un passo e l'altro.
    pub at: Vec3,
    /// Altezza del terreno in un punto.
    pub soil: &'a dyn Fn(Vec3) -> f32,
    /// Il volo: il corpo intero lo stende chi disegna, qui cambiano gambe, braccia e ali.
    pub soar: super::fly::Soar,
    /// La carezza: il punto sul pelo e da che parte è fuori, nel mondo.
    pub pet: Option<(Vec3, Vec3)>,
}

/// La posa di un fotogramma, nello spazio dell'angelo (piedi nell'origine, sguardo verso -z).
pub struct Pose {
    pub hips: Transform,
    pub waist: Transform,
    pub chest: Transform,
    /// Quanto sono piegate le dita dei piedi.
    pub toes: [f32; 2],
    /// Gomitiere, nello spazio del busto, e ginocchiere.
    pub elbows: [Transform; 2],
    /// La sinistra è aperta: chiama o spinge un miracolo.
    pub open: bool,
    pub knees: [Transform; 2],
    /// Spallacci, nello spazio del busto; scarselloni, nello spazio del bacino.
    pub pads: [Transform; 2],
    pub tassets: [Transform; 2],
    /// La testa sospesa: quanto è rimasta indietro.
    pub crown: Vec3,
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
    /// Quanto le ali sono grandi: 1 come in volo.
    pub grand: f32,
    pub cloth: Vec2,
    pub train: f32,
    pub apron: [[f32; 2]; 2],
    pub censer: Vec2,
    /// Ritardo dell'arma, anche in prima persona: spostamento e giro.
    pub heft: (Vec3, Vec3),
    pub walk: (f32, f32),
    /// Quanto le gambe stanno incassando, in metri, e quanto l'arma è abbassata per cambiarla.
    pub sink: f32,
    pub stow: f32,
    /// Le mani servono tutte e due a un miracolo: l'arma non si vede.
    pub free: bool,
    /// Piedi che hanno toccato terra in questo fotogramma, nel mondo, con che forza.
    pub steps: Vec<(Vec3, f32)>,
}

/// Una molla smorzata.
#[derive(Clone, Copy, Default)]
pub(super) struct Spring<T> {
    pub x: T,
    pub v: T,
}
impl<T> Spring<T>
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f32, Output = T>,
{
    pub fn to(&mut self, goal: T, stiff: f32, brake: f32, dt: f32) -> T {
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

/// Un piede nel mondo.
#[derive(Clone, Copy, Default)]
struct Foot {
    /// Dove sta la caviglia col piede piatto a terra, e dove guarda la punta.
    at: Vec3,
    yaw: f32,
    /// In volo: da dove è partito (caviglia, giro, inclinazione, dita), e a che punto è, 0..1. Fermo se `None`.
    air: Option<(Vec3, f32, f32, f32, f32)>,
    /// Aspetta il suo turno: il primo passo lo fa l'altro.
    wait: bool,
    /// Com'è adesso: caviglia nel mondo, inclinazione (positiva con la punta in su), dita.
    now: (Vec3, f32, f32),
}

/// Una piastra appesa a un cardine: il corpo la spinge da sotto, il peso la fa ricadere, e quando tocca sbatte.
#[derive(Clone, Copy, Default)]
struct Plate {
    x: f32,
    v: f32,
}
impl Plate {
    /// `floor` = dove il corpo la ferma, `fall` = quanto la tira giù (radianti al secondo, al secondo), `drag` = attrito.
    fn hang(&mut self, floor: f32, top: f32, fall: f32, drag: f32, dt: f32) -> f32 {
        let n = (dt / 0.006).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as i32 {
            self.v -= (fall * (self.x - floor + 0.25).clamp(0.25, 1.0) + self.v * drag) * h;
            self.x += self.v * h;
            if self.x < floor {
                // ferro su ferro: rimbalza poco, e prende la spinta di ciò che la solleva
                self.x = floor;
                self.v = (-self.v * 0.46).max(0.0);
            }
            if self.x > top {
                (self.x, self.v) = (top, -self.v.abs() * 0.2);
            }
        }
        self.x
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
    /// Velocità in su o in giù dell'ultimo momento in aria: appena a terra le gambe sono ancora tese.
    plunge: f32,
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
    /// Quanto dura il cambio in corso.
    brisk: f32,
    feet: [Foot; 2],
    /// Sta frenando: il passo in corso diventa quello che ferma il corpo.
    halt: bool,
    brace: f32,
    /// Il corpo deve ancora passare sopra il piede che lo ferma; poi, quanto manca prima di riallineare i piedi.
    owed: bool,
    haste: f32,
    /// Quanto è piantato per sparare.
    dig: f32,
    /// Quale piede sta avanti da fermo: 1 = sinistro, -1 = destro.
    lead: f32,
    settle: f32,
    /// Accelerazione del corpo, addolcita, e velocità del bacino del fotogramma prima, nello spazio dell'angelo.
    rush: Vec3,
    hip: Vec3,
    hipv: Vec3,
    pelvis: Spring<Vec3>,
    /// Torsione del busto sotto un colpo.
    twist: Spring<f32>,
    crown: Spring<Vec3>,
    pads: [[Plate; 2]; 2],
    tassets: [Plate; 2],
    /// Il guscio del petto sta sulle spalle come uno zaino pieno: a ogni urto scende dopo il corpo e risale molleggiando.
    /// Le spalle fanno lo stesso, ognuna per conto suo.
    load: Spring<Vec3>,
    shrug: [Spring<f32>; 2],
    train: Spring<f32>,
    /// Vita del fotogramma prima, e quanto è stata colpita ogni gamba.
    hp: f32,
    sore: [f32; 2],
    /// Mano sinistra libera dall'arma.
    loose: f32,
    /// Polsi del fotogramma prima, nello spazio del busto, e la loro velocità: braccia e arma pesano, e il busto le sente.
    wrists: Option<[(Vec3, Vec3); 2]>,
    raised: f32,
    /// Quanto la sinistra accarezza, e dove era l'ultima volta (nello spazio dell'angelo).
    fond: f32,
    fur: Option<(Vec3, Vec3)>,
    /// A che punto erano il colpo di Raschiatoio e il gesto del miracolo nel fotogramma prima.
    blow: f32,
    call: f32,
    elbow: [Option<f32>; 2],
    /// Il Raschiatoio: cosa sta facendo, da quanto, da che posa è partito e in che posa è (busto e lama, poi gambe).
    deed: tools::Deed,
    bump: f32,
    puff: f32,
    since: f32,
    from: [Stance; 2],
    stance: [Stance; 2],
    /// Come sta ogni mano su ciò che tiene: giro attorno all'impugnatura e traverso.
    grasp: [Vec2; 2],
    idle: f32,
    hurt: f32,
    shot: f32,
    wing: Spring<f32>,
    tip: Spring<f32>,
    cloth: Spring<Vec2>,
    /// Per ogni gamba la falda di sopra e quella di sotto: angolo e velocità.
    apron: [[Vec2; 2]; 2],
    censer: Spring<Vec2>,
    /// L'ultima posa in piedi, e quanto è a terra: 0..1.
    stood: Option<Frame>,
    floor: f32,
    dive: Plunge,
    /// Il Raggio trasformato esce dalle mani: tutte e due avanti, l'arma posata.
    push: f32,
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
const SPAN: f32 = ARM.0 + ARM.1 + 0.12;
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
    let across = 0.16 * span(-p.x * side, 0.0, 0.25);
    (p.z + mix(0.0, 0.42 + across, inner)).max(0.0) * inner.min(0.25) * 4.0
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
/// Quanto la spalla si sporge verso ciò che la mano va a prendere: poco per volta, da quando il braccio passa la metà.
/// Un busto largo un metro senza questo non porta mai due mani davanti a sé.
fn protract(from: Vec3, to: Vec3) -> Vec3 {
    let far = to - from;
    let l = far.length();
    far / l.max(1e-4) * 0.15 * ((l - 0.50) / 0.35).clamp(0.0, 1.0)
}
/// Il braccio piegato con l'angolo `a` attorno alla linea spalla-polso, partendo da `out`.
fn bend(from: Vec3, to: Vec3, out: Vec3, a: f32) -> (Transform, Transform) {
    let from = from + protract(from, to);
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
/// Una mano su ciò che tiene. L'impugnatura decide solo il suo asse: il resto lo decide l'avambraccio, come in una mano vera.
#[derive(Clone, Copy)]
struct Hold {
    /// Centro della presa e verso di partenza (`suit::hand`: l'impugnatura corre lungo z, le dita verso -Y).
    at: Transform,
    /// Quanto può girare attorno all'impugnatura, e quanto l'impugnatura può stare di traverso nel palmo.
    free: f32,
    wrap: f32,
    /// Oltre questo il polso non si piega.
    bend: f32,
}
impl Hold {
    /// Come si mette la mano per un avambraccio che va verso `fore`: giro e traverso.
    fn settle(&self, fore: Vec3) -> Vec2 {
        let d = self.at.rotation.inverse() * fore;
        let a = d.x.atan2(-d.y).clamp(-self.free, self.free);
        let d = Quat::from_rotation_z(-a) * d;
        vec2(a, (-d.z).atan2(-d.y).clamp(-self.wrap, self.wrap))
    }
    fn hand(&self, g: Vec2) -> Quat {
        self.at.rotation * Quat::from_rotation_z(g.x) * Quat::from_rotation_x(g.y)
    }
    fn wrist(&self, g: Vec2) -> Vec3 {
        self.at.translation - self.hand(g) * PALM
    }
}
/// Quanto `x` passa il limite, in unità di `k`, al quadrato.
fn past(x: f32, k: f32) -> f32 {
    (x.max(0.0) / k).powi(2)
}

/// Il braccio da spalla a mano. Il gomito gira dove sta fuori dal busto, basso e poco aperto, e dove il polso resta dritto.
/// `last` è l'angolo del fotogramma prima, `grasp` come stava la mano.
fn arm(
    from: Vec3,
    hold: &Hold,
    out: Vec3,
    last: &mut Option<f32>,
    grasp: &mut Vec2,
    dt: f32,
) -> (Transform, Transform, Transform) {
    let along = |t: &Transform| t.rotation * Vec3::NEG_Y;
    let pose = |a: f32| {
        let mut g = *grasp;
        let mut o = bend(from, hold.wrist(g), out, a);
        for _ in 0..2 {
            g = hold.settle(along(&o.1));
            o = bend(from, hold.wrist(g), out, a);
        }
        (o.0, o.1, g)
    };
    let side = out.x.signum();
    let cost = |a: f32| {
        let (u, f, g) = pose(a);
        let near = last.map_or(0.0, |l| 1.0 - (a - l).cos());
        let up = along(&u);
        let wrist = along(&f).angle_between(hold.hand(g) * Vec3::NEG_Y);
        let open = (up.x * side).clamp(-1.0, 1.0).asin();
        let ease = past(wrist - 0.26, 0.26) + past((-up.y).acos() - 0.70, 0.32) + past(open - 0.38, 0.21) + past(-open - 0.44, 0.21);
        sunk(&u, &f) * 60.0 + ease * 0.10 + (1.0 - a.cos()) * 0.12 + near * 0.25
    };
    const N: usize = 24;
    let k = (0..N).map(|k| (k, cost(on(k, N)))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
    // tra un angolo provato e l'altro si cerca il punto migliore
    let (mut best, mut wide) = (on(k, N), TAU / N as f32 * 0.5);
    for _ in 0..4 {
        best = [best - wide, best, best + wide].into_iter().min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap();
        wide *= 0.5;
    }
    let mut a = last.map_or(best, |l| l + wrap(best - l) * (1.0 - (-18.0 * dt).exp()));
    // il gomito arriva morbido, ma se la strada passa nel busto la salta
    for k in 1..=4 {
        let (u, f, _) = pose(a);
        if sunk(&u, &f) < 0.006 {
            break;
        }
        a += wrap(best - a) * k as f32 * 0.25;
    }
    let want = pose(a).2;
    if last.is_none() {
        *grasp = want;
    }
    *last = Some(a);
    *grasp += (want - *grasp) * (1.0 - (-24.0 * dt).exp());
    let (mut u, mut f) = bend(from, hold.wrist(*grasp), out, a);
    // ciò che avanza lo prende il polso, fin dove si piega; oltre, è la mano che si storce sull'impugnatura senza lasciarla
    let mut hand = hold.hand(*grasp);
    for _ in 0..4 {
        let (tips, fore) = (hand * Vec3::NEG_Y, along(&f));
        let far = fore.angle_between(tips);
        if far <= hold.bend + 0.01 {
            break;
        }
        hand = Quat::IDENTITY.slerp(Quat::from_rotation_arc(tips, fore), 1.0 - hold.bend / far) * hand;
        (u, f) = bend(from, hold.at.translation - hand * PALM, out, a);
    }
    let end = f.transform_point(Vec3::NEG_Y * ARM.1);
    (u, f, Transform::from_translation(end).with_rotation(hand))
}
fn on(k: usize, n: usize) -> f32 {
    k as f32 / n as f32 * TAU - PI
}

// ------------------------------------------------------------------------ passo

/// Mezza lunghezza di una gamba tesa: le misure di `human.rs` sono in gambe.
const LIMB: f32 = LEG.0 + LEG.1;
/// Dove sta il tallone rispetto alla caviglia, e dove il piede si piega.
const HEEL: Vec3 = vec3(0.0, -ANKLE, 0.085);
const JOINT: Vec3 = vec3(0.0, -ANKLE, -BALL);
/// Di quanto si sposta la caviglia se il piede piatto si inclina di `tilt`: col tallone a terra gira sul tallone, con la
/// punta a terra gira dove si piegano le dita.
fn pivot(tilt: f32) -> Vec3 {
    let c = if tilt > 0.0 { HEEL } else { JOINT };
    c - Quat::from_rotation_x(tilt) * c
}
/// Dove stanno i piedi da fermo; `side` 1 = destro. `lunge` apre l'affondo.
/// `dig` è quanto si è piantato per reggere il rinculo.
fn stand(side: f32, lead: f32, lunge: f32, dig: f32) -> Vec3 {
    let long = 0.085 + 0.175 * dig;
    vec3((0.235 + 0.05 * lunge.abs() + 0.035 * dig) * side, 0.0, long * side * lead + 0.02 + 0.13 * dig + lunge * side * 0.26)
}
/// Cadenza e apertura del passo a ogni velocità: quanta parte del ciclo un piede sta a terra, quanta strada fa il corpo
/// intanto, e quanto somiglia a una corsa (0 passo, 1 corsetta, 2 corsa).
fn pace(sp: f32) -> (f32, f32, f32) {
    let (a, b) = (span(sp, CREEP, WALK), span(sp, WALK, RUN));
    let duty = mix(mix(0.57, 0.46, a), 0.30, b);
    let cover = mix(mix(0.84, 0.95, a), 1.02, b) * (0.35 + 0.65 * (sp / CREEP).min(1.0));
    (duty, cover, mix(0.42 * a, 1.75, b))
}

impl Gait {
    pub fn pose(&mut self, c: &Cue) -> Pose {
        let (p, dt, now) = (c.p, c.dt.clamp(1e-4, 0.05), c.now);
        let k = &p.kit;
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let down = p.limp.is_some();
        self.floor += (down as i32 as f32 - self.floor) * ease(if down { 12.0 } else { 5.0 });
        if !self.on || down || self.feet[0].at.distance(c.at) > 6.0 {
            // appena arrivato, o spostato di colpo: i piedi ripartono da qui
            (self.on, self.yaw, self.was, self.held, self.old) = (true, c.yaw, p.vel, c.arm, c.arm);
            (self.swap, self.idle, self.shot, self.hp) = (9.0, 0.0, p.since_shot, p.hp);
            if down {
                // comanda la fisica: sotto c'è già pronta la posa in piedi a cui tornare
                (self.go, self.air, self.fall, self.vel) = (0.0, 0.0, 0.0, Vec3::ZERO);
                (self.halt, self.owed, self.settle) = (false, false, 0.0);
            }
            self.loose = (c.arm != Arm::Boiler) as i32 as f32;
            self.lead = 1.0;
            for (i, f) in self.feet.iter_mut().enumerate() {
                let at = c.at + Quat::from_rotation_y(c.yaw) * stand(1.0 - 2.0 * i as f32, 1.0, 0.0, 0.0) + Vec3::Y * ANKLE;
                *f = Foot { at, yaw: c.yaw, now: (at, 0.0, 0.0), ..Default::default() };
            }
        }
        let mut steps = vec![];
        let home = Quat::from_rotation_y(-c.yaw);
        // in volo il corpo non corre: della velocità gli resta il vento addosso
        let soar = c.soar.k;
        let vel = if down { Vec3::ZERO } else { home * vec3(p.vel.x, 0.0, p.vel.z) };
        let vel = vel.clamp_length_max(mix(30.0, 3.0, span(soar, 0.0, 0.3)));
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
        // i colpi presi: da dove, quanto forti
        let lost = (self.hp - p.hp).max(0.0);
        self.hp = p.hp;
        if hit {
            let from = home * p.bite;
            let hard = (lost / 22.0).clamp(0.30, 1.25);
            // il busto va via dal colpo, e la spalla più vicina resta indietro
            self.flinch.v += vec2(-from.x, -from.z) * 5.2 * hard;
            let near = if from.x.abs() > 0.25 { from.x.signum() } else { (now * 37.0).sin().signum() };
            self.twist.v += near * (if from.z < 0.0 { -1.0 } else { 1.0 }) * 5.0 * hard;
            self.pelvis.v -= from * 1.05 * hard;
            self.squash.v -= 0.95 * hard;
            self.heft.v += vec3(-from.x * 0.7, -0.9, -from.z * 0.6) * hard;
            self.crown.v -= from * 1.6 * hard - Vec3::Y * 0.5 * hard;
            self.load.v -= from * 1.1 * hard + Vec3::Y * 0.9 * hard;
            for (n, pads) in self.pads.iter_mut().enumerate() {
                pads[0].v += (3.0 + 4.0 * hard) * if (n == 0) == (near > 0.0) { 1.3 } else { 0.7 };
            }
            self.sore[(near < 0.0) as usize] += hard;
        }
        let hurt = 1.0 - span(p.hp, 22.0, 62.0);
        self.sore = self.sore.map(|s| if p.hp > 85.0 { s * (1.0 - ease(1.5)) } else { s });
        // la gamba che ha preso di più è quella che zoppica
        let lame = (self.sore[1] > self.sore[0]) as usize;
        if c.arm != self.held {
            // dal punto in cui è arrivato il cambio: chi scorre in fretta le armi non riparte da capo
            if self.swap > self.brisk * 0.42 {
                (self.old, self.swap) = (self.held, 0.0);
            }
            // la mischia e l'aureola escono al volo
            self.brisk = SWAP * if c.arm.melee() || c.arm.ring() { 0.36 } else { 1.0 };
            self.held = c.arm;
        }
        self.swap += dt;
        let away = self.swap < self.brisk * 0.42;
        let shown = if away { self.old } else { c.arm };
        // 1 = arma abbassata al fianco, a metà del cambio
        let stow = span(self.swap, 0.0, self.brisk * 0.42) * (1.0 - span(self.swap, self.brisk * 0.42, self.brisk * 1.15));
        let blade = shown == Arm::Scraper;
        let work = k.reload > 0.0 || k.swing.is_some() || k.push.is_some() || k.slam.is_some();
        let up = if p.air > 0.09 && !p.grounded { 1.0 } else { 0.0 };
        let fall = self.fall;
        self.air += (up - self.air) * ease(if up > 0.0 { 12.0 } else { 32.0 });
        if up > 0.0 {
            self.plunge = p.vel.y;
        }
        let air = self.air;
        self.fall = if up > 0.0 { p.vel.y } else { 0.0 };
        if up == 0.0 && fall < -2.5 {
            // atterra: le gambe incassano, e l'arma scende dopo
            self.squash.v -= (-fall * 0.62).min(4.6);
            self.lean.v.x -= (-fall * 0.34).min(2.8);
            self.heft.v.y -= (-fall * 0.22).min(2.0);
            self.crown.v.y -= (-fall * 0.18).min(1.6);
            self.load.v.y -= (-fall * 0.26).min(2.2);
            for k in 0..2 {
                self.shrug[k].v -= (-fall * 0.20).min(1.5);
                self.pads[k][0].v += (-fall * 0.95).min(7.0);
                self.tassets[k].v += (-fall * 0.6).min(4.0);
            }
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
        let was_ready = self.ready;
        self.ready += (want - self.ready)
            * ease(if shot {
                40.0
            } else if want > self.ready {
                13.0
            } else {
                4.5
            });
        if shot && was_ready < 0.75 {
            // l'arma sale di colpo: il peso arriva alle spalle e le ginocchia lo prendono
            self.heft.v.y += 0.55;
            self.squash.v -= 0.70;
            self.lean.v.x -= 0.9;
        }
        let fires = !blade && p.since_shot < if shown == Arm::Boiler { 0.9 } else { 0.6 };
        self.dig += (fires as i32 as f32 - self.dig) * ease(if fires { 14.0 } else { 3.0 });
        if fires && p.since_shot < 0.1 {
            // col primo colpo torna alla guardia: piede sinistro avanti, spalla destra dietro
            self.lead = 1.0;
        }
        let dig = self.dig * (1.0 - air);
        let (ready, run) = (self.ready, self.run);
        let calm = sp < 0.2 && up == 0.0 && spin.abs() < 0.002 && !aiming && p.halo.open.is_none() && self.swap > 1.0;
        self.idle = if calm { self.idle + dt } else { 0.0 };
        // ogni tanto, da fermo: controlla l'arma, si scrolla, si guarda attorno
        let (turnip, which) = ((self.idle - 3.0).max(0.0) % 7.0, ((self.idle - 3.0).max(0.0) / 7.0) as i32 % 3);
        let bored = if self.idle > 3.0 { span(turnip, 0.0, 0.5) * (1.0 - span(turnip, 2.4, 3.1)) } else { 0.0 };
        let quirk = |n: i32| if which == n { bored } else { 0.0 };

        // ---- passo
        let (duty, cover, trot) = pace(sp);
        let moving = sp > 0.35 && up == 0.0;
        let way = if sp > 0.2 { vel / sp } else { slow.normalize_or(Vec3::NEG_Z) };
        // frena: la velocità scende e chi gioca non spinge più
        let braking = push.dot(way) / dt;
        self.brace = mix(self.brace, braking, ease(30.0));
        if self.brace > -2.0 || !moving {
            self.halt = false;
        }
        if moving && self.brace < -4.0 && !self.halt {
            (self.halt, self.owed, self.haste) = (true, true, sp);
            for f in &mut self.feet {
                // il piede in volo cambia meta: riparte da dov'è, senza saltarci (se sta già arrivando, appoggia)
                if f.air.is_some_and(|a| a.4 < 0.65) {
                    f.air = Some((f.now.0, f.yaw, f.now.1, f.now.2, 0.0));
                }
            }
        }
        self.settle -= dt;
        let halt = self.halt;
        let was = self.go;
        self.go += (moving as i32 as f32 - self.go) * ease(if moving { 9.0 } else { 7.0 });
        let go = self.go * (1.0 - air);
        let root = Quat::from_rotation_y(c.yaw);
        // il bacino si gira verso dove si va, camminando di lato
        let back = if way.z > 0.35 { -1.0 } else { 1.0 };
        let hips = if sp > 0.35 { (-way.x * back).atan2((-way.z * back).max(0.45)).clamp(-0.65, 0.65) } else { 0.0 };
        self.hips += (hips - self.hips) * ease(6.0);
        self.trail = ((self.trail - spin) * (-dt * mix(4.5, 12.0, ready)).exp()).clamp(-0.55, 0.55);
        if moving && was < 0.12 && self.feet.iter().all(|f| f.air.is_none()) {
            // il primo passo lo fa il piede rimasto più indietro
            let behind = |n: usize| (home * (self.feet[n].at - c.at)).dot(way);
            let first = (behind(1) < behind(0)) as usize;
            self.phase = (duty + 0.02 + 0.5 * first as f32).fract();
            self.feet[1 - first].wait = true;
        }
        if moving {
            // chi zoppica resta poco sulla gamba che fa male
            let u = (self.phase + 0.5 * lame as f32).fract();
            let limp = 1.0 + 0.42 * hurt * if u < duty { 1.0 } else { -0.55 };
            self.phase = (self.phase + sp * duty / cover * limp * dt).fract();
        }
        let phase = self.phase;
        let wave = |u: f32| (u * TAU).sin();
        let gait = human::trunk(phase, trot);
        // cambiando gesto il corpo parte da dov'è, in qualunque punto fosse il colpo
        let deed = tools::Deed::of(k);
        let blow = k.swing.as_ref().map_or(0.0, |s| s.t);
        if deed != self.deed || (k.swing.is_some() && blow < self.blow) {
            (self.deed, self.since, self.from) = (deed, 0.0, self.stance);
        }
        self.since += dt;
        // la catena di un colpo vero: prima i piedi e il bacino, poi il busto, per ultima la lama
        let posed = |n: usize| {
            if !blade {
                return Stance::default();
            }
            let early = [0.0, 0.07][n];
            let to = tools::stance(k, c.pitch * (0.92 - NOD), early);
            self.from[n].to(to, span(self.since + early * 0.5, 0.0, deed.time()))
        };
        self.stance = [posed(0), posed(1)];
        let [stance, low] = self.stance;

        // ---- miracoli: la sinistra lascia l'arma, si alza verso il mirino e lancia
        let open = p.halo.open.is_some();
        self.raised += (open as i32 as f32 - self.raised) * ease(if open { 11.0 } else { 7.0 });
        let cast = p.halo.last.filter(|l| l.1 < CAST).map(|l| (Gest::of(p.halo.at(l.0)), l.1));
        let mut sign = gesture(self.raised, cast, c.pitch);
        self.push += ((p.halo.beam > 0.0) as i32 as f32 - self.push) * ease(if p.halo.beam > 0.0 { 16.0 } else { 8.0 });
        let thrust = self.push;
        // spinge dritto davanti a sé, non di spalla
        sign.wrench *= 1.0 - thrust;
        // ---- la pacca: solo la sinistra, che scatta sul pelo e torna; il corpo fa quello che stava facendo
        self.fond += (c.pet.is_some() as i32 as f32 - self.fond) * ease(if c.pet.is_some() { 30.0 } else { 13.0 });
        if let Some((at, up)) = c.pet {
            let q = Quat::from_rotation_y(-c.yaw);
            let (at, up) = (q * (at - c.at), q * up);
            let was = self.fur.filter(|_| self.fond > 0.3).unwrap_or((at, up));
            self.fur = Some((was.0.lerp(at, ease(34.0)), was.1.lerp(up, ease(34.0))));
        }
        let pat = span(self.fond, 0.0, 1.0);
        // un accenno di spalla in avanti, se no la mano non arriva a una pecora
        sign.bow += 0.14 * pat;
        sign.wrench -= 0.22 * pat;
        let lunge = if blade && sign.lunge == 0.0 { low.lunge } else { sign.lunge };
        let drive = lunge * (1.0 - self.go) * (1.0 - air);

        // ---- il peso dei colpi: quando la lama finisce il giro, o la mano ha lanciato, tutto il corpo lo paga
        let passed = |was: f32, t: f32, at: f32| was < at && t >= at;
        if let Some(s) = &k.swing {
            if passed(self.blow, blow, s.beat().edge.1) {
                let (spin, fall, bow) = if s.side > 0.0 { (2.0, 0.60, 0.6) } else { (-2.0, 0.40, -0.5) };
                self.twist.v += spin;
                self.squash.v -= fall;
                self.lean.v += vec2(-bow, -spin * 0.35);
                self.heft.v -= Vec3::Y * fall * 0.5;
                self.crown.v -= vec3(spin * 0.25, fall * 0.4, bow * 0.3);
                for (n, pads) in self.pads.iter_mut().enumerate() {
                    pads[0].v += 1.4 + fall * 1.6 + if n == 0 { spin } else { -spin };
                }
                for t in &mut self.tassets {
                    t.v += 1.2 + fall;
                }
            }
        }
        self.blow = blow;
        // chi carica sente ogni corpo che la lama butta via
        let bump = k.push.as_ref().map_or(9.0, |p| p.since);
        if bump < self.bump && self.bump < 9.0 {
            let side = if self.phase < 0.5 { 1.0 } else { -1.0 };
            self.squash.v -= 0.7;
            self.lean.v += vec2(1.1, 0.7 * side);
            self.twist.v += 1.5 * side;
            self.heft.v += vec3(0.0, 0.35, 0.8);
            self.crown.v += vec3(0.0, -0.3, -0.5);
            for pads in &mut self.pads {
                pads[0].v += 3.4;
                pads[1].v += 1.6;
            }
        }
        self.bump = bump;
        let since = cast.map_or(9.0, |l| l.1);
        if let Some((role, t)) = cast {
            if passed(if self.call > t { 0.0 } else { self.call }, t, 0.17) {
                let (spin, fall, bow) = match role {
                    Gest::Push => (-2.2, 0.7, 1.2),
                    Gest::Smite => (-0.5, 1.5, 1.6),
                    Gest::Scoop => (2.2, 0.8, 0.6),
                    // chi solleva si stira verso l'alto invece di schiacciarsi
                    Gest::Heave => (0.8, -1.1, -0.9),
                    Gest::Ward => (2.0, -0.6, -0.8),
                    Gest::Sweep => (3.0, 0.5, 0.7),
                    Gest::Point => (-1.2, 0.4, 0.9),
                };
                self.twist.v += spin;
                self.squash.v -= fall;
                self.lean.v.x -= bow;
                self.crown.v -= vec3(0.0, fall * 0.35, bow * 0.3);
                for pads in &mut self.pads {
                    pads[0].v += 2.0 + fall;
                }
                for t in &mut self.tassets {
                    t.v += 1.0 + fall;
                }
                steps.push((c.at, 1.0 + fall));
            }
        }
        self.call = since;
        let ground = |at: Vec3| {
            // sulle strutture non si sa dov'è il piano: lì il piede resta alla quota del corpo
            let here = (c.soil)(c.at);
            if (c.at.y - here).abs() < 0.12 { ((c.soil)(at) - c.at.y).clamp(-0.28, 0.28) } else { 0.0 }
        };

        // ---- piedi, nel mondo
        let vow = root * vel;
        let lead = if lunge != 0.0 || open { 1.0 } else { self.lead };
        let rests = [1.0, -1.0].map(|side| {
            let to = stand(side, lead, lunge, (self.dig * 1.4).min(1.0));
            c.at + Quat::from_rotation_y(c.yaw + self.trail) * to + Vec3::Y * ANKLE
        });
        let astray = [0, 1].map(|n| (rests[n] - self.feet[n].at).with_y(0.0).length());
        for n in 0..2 {
            let side = 1.0 - 2.0 * n as f32;
            let u = (phase + 0.5 * n as f32).fract();
            let other = self.feet[1 - n];
            let f = &mut self.feet[n];
            let home_at = rests[n];
            let walks = moving && !halt;
            if u < duty {
                f.wait = false;
            }
            // si stacca
            if f.air.is_none() && up == 0.0 {
                let gone = (f.at - c.at).with_y(0.0).length();
                let off = (home_at - f.at).with_y(0.0).length();
                let turned = wrap(c.yaw - f.yaw).abs();
                let lift = if walks {
                    (u >= duty && !f.wait) || gone > 0.95
                } else if halt {
                    // frenando si allunga il passo che è già in aria; se sono a terra tutti e due, viene avanti quello dietro
                    other.air.is_none() && (home * (f.at - c.at)).dot(way) < -0.30
                } else {
                    let far = off >= astray[1 - n] - 0.01;
                    other.air.is_none() && (off > 0.19 && far && self.settle < 0.0 || off > 0.55 || turned > 0.45)
                };
                if lift {
                    f.air = Some((f.now.0, f.yaw, f.now.1, f.now.2, 0.0));
                }
            }
            if let Some((from, yaw0, tilt0, toe0, t)) = &mut f.air {
                let stride = cover / duty / sp.max(0.5);
                let long = if walks {
                    // segue la fase; se ha tardato a staccarsi, recupera
                    let left = if u >= duty { (1.0 - u) * stride } else { 0.05 };
                    let step = (1.0 - *t) * dt / left.max(dt);
                    *t = (*t + step).min(1.0);
                    (1.0 - *t) * (1.0 - duty) * stride
                } else {
                    // il passo che ferma è svelto e pesante; quello che riallinea, più calmo
                    let time = if halt || go > 0.45 || dig > 0.2 { 0.22 } else if lunge != 0.0 { 0.15 } else { 0.40 };
                    *t = (*t + dt / time).min(1.0);
                    (1.0 - *t) * time
                };
                let to = if walks {
                    let ahead = way * cover * mix(0.50, 0.42, trot * 0.5) * (1.0 - 0.10 * (1.0 - way.z.abs()));
                    let open = vec3((0.150 - 0.025 * trot) * side, 0.0, 0.0);
                    c.at + vow * long + root * (ahead + open)
                } else if halt {
                    // davanti a dove il corpo si fermerà, largo: è lui che prende tutto il peso
                    c.at + (vow * 0.17).clamp_length_max(0.42) + root * (way * 0.24 + vec3(0.235 * side, 0.0, 0.0))
                } else {
                    home_at
                };
                let to = vec3(to.x, c.at.y + ANKLE, to.z);
                let yaw = c.yaw + self.hips * go - 0.12 * side * (1.0 - 0.6 * go) - if walks { 0.0 } else { 0.12 * side };
                let fore = -way.z;
                let (glide, lift, tilt) = human::swing(*t, trot);
                let big = if walks || halt { 1.0 } else { 0.45 };
                let (g0, l0, t0) = human::swing(0.0, trot);
                let (_, l1, _) = human::swing(1.0, trot);
                let e = *t;
                // le curve partono da dov'era il piede e arrivano dove deve appoggiare
                let land = human::roll(0.0, trot) * big * fore;
                let tilt = tilt * big * if fore < 0.0 { -0.35 } else { fore.max(0.25) };
                let first = (1.0 - span(e, 0.0, 0.35)) * (*tilt0 - t0 * big * if fore < 0.0 { -0.35 } else { fore.max(0.25) });
                let tilt = mix(tilt + first, land, span(e, 0.80, 1.0));
                let end = to + Quat::from_rotation_y(yaw) * pivot(land);
                let flat = from.lerp(end, (glide - g0) / (1.0 - g0));
                let high = (lift - l0 * (1.0 - e) - l1 * e) * LIMB * big * mix(0.92, 0.80, trot * 0.5);
                let y = mix(from.y, end.y, span(e, 0.0, 1.0)) + high.max(if big < 1.0 { (e * PI).sin() * 0.07 } else { 0.0 });
                let y = y + ground(flat) * span(e, 0.3, 1.0);
                // la punta non passa mai sotto terra
                let y = y.max(c.at.y + ground(flat) + ANKLE + pivot(tilt).y);
                let sole = y - (c.at.y + ground(flat)) - ANKLE - pivot(tilt.min(0.0)).y;
                let toe = (-tilt - (sole / 0.115).clamp(0.0, 1.0).asin()).max(*toe0 * (1.0 - span(e, 0.0, 0.3)));
                f.now = (vec3(flat.x, y, flat.z), tilt, toe.clamp(0.0, 0.95));
                f.at = to + Vec3::Y * ground(to);
                f.yaw = *yaw0 + wrap(yaw - *yaw0) * span(e, 0.0, 0.9);
                if e >= 1.0 || (walks && u < duty && e > 0.85) {
                    f.air = None;
                    // tutto il peso arriva su questo piede
                    let hard = if walks { mix(0.75, 1.25, trot * 0.5) } else if halt { 1.0 + sp * 0.12 } else if lunge != 0.0 { 1.1 } else { 0.40 };
                    steps.push((f.at - Vec3::Y * ANKLE, hard * 1.25));
                    // e la botta sale: ginocchia, busto, spalle, piastre, testa. Chi punta l'arma ne tiene fuori una parte
                    let jar = hard * (1.0 - 0.40 * ready);
                    self.squash.v -= 0.34 * hard + 0.62 * jar;
                    self.heft.v -= vec3(-0.08 * side, 0.46, 0.0) * jar;
                    self.pelvis.v.x += 0.10 * side * hard;
                    self.load.v += vec3(0.26 * side, -1.15, -0.35) * jar;
                    self.lean.v -= vec2(0.62, 0.55 * side) * jar;
                    self.crown.v.y -= 0.34 * jar;
                    self.tip.v += 1.6 * jar;
                    for k in 0..2 {
                        let near = if k == n { 1.0 } else { 0.55 };
                        self.shrug[k].v -= 0.80 * near * jar;
                        self.pads[k][0].v += 6.2 * near * jar;
                        self.pads[k][1].v += 2.4 * near * jar;
                        self.tassets[k].v += 3.2 * near * jar;
                    }
                }
            }
            if f.air.is_none() && up == 0.0 {
                // a terra: dal tallone alla punta, girando dove tocca
                let s = if go < 0.05 || f.wait {
                    0.4
                } else if halt || !moving {
                    0.12
                } else {
                    (u / duty).min(1.0)
                };
                let fore = -way.z;
                let want = human::roll(s, trot) * if fore < 0.0 { -fore * -0.4 } else { fore.max(0.2) };
                // il corpo che se ne va stacca il tallone comunque
                let behind = -(home * (f.at - c.at)).dot(way) * go;
                let want = want.min(-span(behind, 0.30, 0.75) * 0.75 * fore.max(0.0));
                let tilt = mix(f.now.1, want * go.max(0.0), ease(if halt { 26.0 } else { 60.0 }));
                let at = f.at + Quat::from_rotation_y(f.yaw) * pivot(tilt);
                f.now = (at, tilt, (-tilt).clamp(0.0, 0.95));
            }
        }

        if self.owed && self.feet.iter().any(|f| f.air.is_none() && (home * (f.at - c.at)).dot(way) > 0.02) {
            // il piede davanti è piantato e il corpo gli passa sopra: le ginocchia cedono, il busto va avanti col peso
            // dell'armatura, poi si raddrizza; solo dopo l'altro piede si riallinea
            let k = (self.haste / 2.3).clamp(0.3, 1.9);
            self.owed = false;
            if way.z < -0.4 {
                let z = [0, 1].map(|n| (home * (self.feet[n].at - c.at)).z);
                self.lead = if z[1] < z[0] { 1.0 } else { -1.0 };
            }
            self.settle = 0.30 + 0.14 * k;
            self.lean.v += vec2(way.z, -way.x) * 3.3 * k;
            self.squash.v -= 1.05 * k;
            self.heft.v += way * 0.70 * k - Vec3::Y * 0.60 * k;
            self.crown.v += way * 0.5 * k;
            // il corpo è fermo, il ferro no: il petto va ancora avanti e le piastre si alzano tutte insieme
            self.load.v += way * 0.75 * k - Vec3::Y * 0.65 * k;
            for i in 0..2 {
                self.shrug[i].v -= 0.45 * k;
                self.pads[i][0].v += 2.6 * k;
                self.tassets[i].v += 1.6 * k;
            }
            steps.push((c.at + root * way * 0.25, 1.1 + 0.4 * k));
        }

        // ---- molle del corpo
        let hard = push.with_y(0.0).clamp_length_max(1.5);
        self.rush = self.rush.lerp(push.with_y(0.0) / dt, ease(16.0));
        let rush = self.rush.clamp_length_max(24.0);
        // in frenata si tira indietro, in partenza si butta avanti; poi c'è l'inclinazione della corsa
        let lean = self.lean.to(
            vec2(
                slow.z * mix(0.010, 0.022, run) + rush.z * 0.0075 - 0.150 * dig,
                -slow.x * 0.018 - rush.x * 0.0070 + spin / dt * 0.014 * run,
            ),
            52.0,
            8.5,
            dt,
        );
        let squash = self.squash.to(0.0, 135.0, 10.0, dt).clamp(-0.24, 0.07);
        self.load.v -= vec3(hard.x, 0.0, hard.z) * 0.30;
        let load = self.load.to(Vec3::ZERO, 310.0, 10.5, dt).clamp_length_max(0.075);
        let shrug = [0, 1].map(|n| self.shrug[n].to(0.0, 230.0, 9.5, dt).clamp(-0.05, 0.04));
        let flinch = self.flinch.to(Vec2::ZERO, 95.0, 10.0, dt).clamp(Vec2::splat(-0.55), Vec2::splat(0.55));
        let wrung = self.twist.to(0.0, 80.0, 9.5, dt).clamp(-0.6, 0.6);
        if shot && !blade {
            if shown == Arm::Boiler {
                // più i colpi sono fitti, meno pesa ognuno: la spinta media sale, ma non inchioda le braccia indietro
                let tight = arms::cadence(k.press) / arms::cadence(0.0);
                self.kick.v += (7.0 + 5.0 * k.press) * tight;
                self.knock.v += 45.0;
                self.pelvis.v.z += 0.30 * tight;
                self.twist.v -= 1.25 * tight;
                self.lean.v.x += 0.62 * tight;
                self.squash.v -= 0.10 * tight;
                self.load.v += vec3(0.0, 0.10, 0.34) * tight;
                self.shrug[0].v += 0.30 * tight;
            } else {
                self.kick.v += 26.0;
                self.pelvis.v.z += 0.42;
                self.twist.v -= 2.6;
                self.squash.v -= 0.30;
                self.load.v += vec3(0.10, 0.25, 0.95);
                self.shrug[0].v += 0.75;
            }
            for pads in &mut self.pads {
                pads[0].v += if shown == Arm::Boiler { 1.5 } else { 4.0 };
            }
        }
        let kick = self.kick.to(0.0, 260.0, if shown == Arm::Boiler { 24.0 } else { 19.0 }, dt).clamp(-0.4, 1.6);
        let kick = kick + self.knock.to(0.0, 2400.0, 60.0, dt).clamp(-0.1, 0.5);
        let shove = self.pelvis.to(Vec3::ZERO, 90.0, 11.0, dt).clamp_length_max(0.16);
        let breath = (now * 1.35).sin();
        // a secco di fiato si piega e ansima finché non gli torna
        self.puff += (k.spent as i32 as f32 - self.puff) * ease(if k.spent { 5.0 } else { 1.8 });
        let pant = self.puff * (now * 5.4).sin();
        // da fermo il peso passa ogni tanto da una gamba all'altra
        let rest = (1.0 - go) * (1.0 - air);
        let shift = ((now * 0.31).sin() * 2.2).clamp(-1.0, 1.0) * rest * (1.0 - 0.7 * ready);
        // colpo d'ala
        let since = k.since_wing;
        let beat = (1.0 - span(since, 0.12, 0.62)) * (since < 0.7) as i32 as f32;

        let Sign { hand: sign, w: sign_w, flex, duck, bow: stoop, wrench, .. } = sign;

        // ---- bacino
        // le misure valgono per chi va avanti: si girano nel verso in cui si va davvero, e di lato o all'indietro calano
        let right = vec3(-way.z, 0.0, way.x);
        let (fw, full) = (-way.z, go * (0.55 + 0.45 * way.z.abs()));
        let tilt = |pitch: f32, roll: f32| {
            let t = way * pitch * if fw < 0.0 { 0.5 } else { 1.0 } + right * roll;
            vec2(t.z, -t.x) * full
        };
        // la gamba che fa male cede sotto il peso
        let u = (phase + 0.5 * lame as f32).fract();
        let give = if u < duty { (u / duty * PI).sin() } else { 0.0 } * hurt * go;
        let sore = 1.0 - 2.0 * lame as f32;
        let [side, high, ahead] = gait.at;
        let drift = (right * side * 1.75 + way * ahead) * LIMB * full;
        let tip = tilt(gait.hips[1], gait.hips[2] * 1.10);
        let hip_yaw = self.hips * go - gait.hips[0] * 1.5 * full * fw.signum() + (low.twist * 0.62 + wrench * 0.5) * (1.0 - go)
            + self.trail * 0.55 * (1.0 - go) + wrung * 0.35;
        let dip = 0.17 * c.soar.crouch + 0.034 + 0.020 * ready + 0.055 * dig * (1.0 - 0.6 * go) + 0.030 * trot * 0.5 * go - squash
            + duck
            + low.dip * (1.0 - air)
            + beat * 0.03
            + 0.006 * (1.0 - breath) * rest
            + 0.012 * shift.abs()
            + 0.055 * hurt
            + 0.035 * self.puff - 0.010 * pant
            + 0.050 * give
            + quirk(1) * 0.02;
        let hip_rot = turn(
            hip_yaw,
            tip.x + lean.x * 0.35 + flinch.y * 0.25 - low.bow * 0.3 - stoop * 0.35 - 0.04 * run * go,
            tip.y + lean.y * 0.3 - flinch.x * 0.2 - 0.045 * shift - 0.05 * give * sore,
        );
        let mut hip_at = drift + shove
            + vec3(
                shift * 0.045 - sore * give * 0.03,
                seat(Limb::Hips).y - dip + high * LIMB * mix(1.40, 1.75, trot * 0.5) * go,
                lean.x * 0.05 + 0.075 * dig * (1.0 - go),
            )
            // caricando il peso va sul piede dietro, colpendo passa tutto su quello davanti
            + vec3(0.05 * (low.twist * -0.7).clamp(-1.0, 1.0) * (1.0 - go), 0.0, -0.165 * drive);
        // le gambe non si allungano: se un piede è lontano è il bacino che scende
        let ankles = [0, 1].map(|n| home * (self.feet[n].now.0 - c.at));
        let sockets = [Limb::LegR, Limb::LegL].map(|l| hip_rot * (seat(l) - seat(Limb::Hips)));
        if air < 0.5 {
            let low = [0, 1].map(|n| {
                let s = hip_at + sockets[n];
                let wide = (s - ankles[n]).with_y(0.0).length();
                let far = (LIMB - 0.007).powi(2) - wide * wide;
                // il piede in volo conta solo quando sta per toccare
                let free = self.feet[n].air.map_or(0.0, |a| (0.5 - a.4).abs().min(0.35) * -0.3 + 0.105);
                ankles[n].y + far.max(0.04).sqrt() - s.y + free
            });
            let need = low[0].min(low[1]);
            let soft = |x: f32| if x > 0.03 { 0.0 } else { -(0.03 - x).powi(2) / (0.06 + 0.03 - x).max(0.06) * 1.0 };
            // oltre un certo punto non scende più: il piede rimasto lontano striscia
            let drop = if need < 0.0 { need + soft(0.0) } else { soft(need) };
            hip_at.y += drop.max(-0.20) * (1.0 - air * 2.0).max(0.0);
        }
        let hips = Transform::from_translation(hip_at).with_rotation(hip_rot);
        let bounce = hip_at.y - (seat(Limb::Hips).y - dip);

        // ---- gambe
        let (rise, launch) = (span(self.plunge, -4.0, 1.5), span(self.plunge, 2.5, 5.6));
        let mut toes = [0.0; 2];
        let legs = [0, 1].map(|n| {
            let side = 1.0 - 2.0 * n as f32;
            let f = &mut self.feet[n];
            // in aria: si stacca con le gambe tese e le punte in giù, in cima raccoglie le ginocchia, poi le gambe cercano
            // terra; nello scatto restano dietro
            let [off, top, land] = if side > 0.0 {
                [vec3(0.17, 0.07, 0.08), vec3(0.17, 0.36, -0.22), vec3(0.23, 0.07, -0.16)]
            } else {
                [vec3(-0.18, 0.02, 0.26), vec3(-0.19, 0.17, 0.30), vec3(-0.23, 0.02, 0.12)]
            };
            let fly = land.lerp(top, rise).lerp(off, launch) - slow.with_y(0.0).clamp_length_max(9.0) * 0.045 * beat
                + Vec3::Y * ANKLE;
            // in volo: distese dietro, una appena più raccolta dell'altra, e a ogni battito d'ala vanno giù insieme
            let trail = vec3(0.13 * side, 0.03 + 0.06 * n as f32 + 0.03 * c.soar.clap(), 0.05 + 0.09 * n as f32) + Vec3::Y * ANKLE;
            // in curva la gamba interna si raccoglie; tutte e due arrivano dopo il corpo, come una coda
            let bent = span(c.soar.bank * side, 0.15, 0.9).max(0.75 * c.soar.ram * (n == 0) as i32 as f32);
            let trail = trail + vec3(c.soar.legs.x, 0.20 * bent, c.soar.legs.y - 0.16 * bent);
            let fly = fly.lerp(trail, soar);
            // frenando i piedi vanno avanti a cercare terra
            let fly = fly.lerp(vec3(0.24 * side, 0.10 + 0.08 * n as f32, -0.38 + 0.16 * n as f32) + Vec3::Y * ANKLE, c.soar.brake);
            let at = ankles[n].lerp(fly, air);
            let tilt = f.now.1 * (1.0 - air) - mix(mix(0.12, 0.60, rise) + 0.35 * launch, 0.95, soar) * air;
            let yaw = wrap(f.yaw - c.yaw).clamp(-1.0, 1.0) * (1.0 - air) - 0.10 * side * air;
            if air > 0.3 {
                let w = c.at + root * at;
                *f = Foot { at: vec3(w.x, c.at.y + ANKLE, w.z), yaw: c.yaw, now: (w, tilt, 0.0), ..Default::default() };
            }
            toes[n] = f.now.2 * (1.0 - air) + 0.35 * air;
            let hip = hip_at + sockets[n];
            // il ginocchio guarda a metà tra il bacino e la punta
            let knee = turn(mix(hip_yaw, yaw, 0.55) - 0.10 * side, 0.0, 0.0) * Vec3::NEG_Z;
            let (thigh, shin) = reach(hip, at, knee, LEG, -1.0);
            let ankle = shin.transform_point(Vec3::NEG_Y * LEG.1);
            (thigh, shin, Transform::from_translation(ankle).with_rotation(turn(yaw, tilt, 0.0)))
        });
        let knees = legs.map(|(t, s, _)| Transform::from_translation(s.translation).with_rotation(t.rotation.slerp(s.rotation, 0.5)));

        // ---- busto: gira contro il bacino, e quando punta l'arma smette quasi di ondeggiare
        let mut moves = tools::moves(shown, k, p.since_shot, now);
        let square = match shown {
            Arm::Scraper => 0.0,
            // di fianco, come al tiro a segno: il braccio esce dalla sagoma e la pistola si vede da dietro
            Arm::Punch | Arm::Seraph | Arm::Storm | Arm::Eclipse | Arm::Grasp => mix(-0.05, -0.70, ready) + 0.30 * moves.look,
            Arm::Jack | Arm::Founder => mix(-0.10, -0.25, ready),
            _ => mix(-0.35, -0.80, ready),
        };
        // in volo le spalle stanno in squadra: le due ali devono portare lo stesso peso
        let square = mix(square, square * 0.35, self.raised.max(stow * 0.5)) * (1.0 - soar);
        let steady = 1.0 - 0.45 * ready;
        let sway = side * 25.0 * go;
        let face = square + stance.twist * mix(0.25, 1.0, ready) + self.trail + wrench + self.hips * go * 0.30 * (1.0 - ready) + wrung
            - gait.chest[0] * 1.35 * full * steady * fw.signum()
            + quirk(2) * (turnip * 1.5).sin() * 0.45
            // la spalla sinistra va indietro con la mano che cerca nella cintura
            + moves.belt * 0.24
            + moves.heave.y;
        // le spalle rotolano da una gamba all'altra: il peso sta tutto sopra quella che regge
        let bend = tilt(gait.chest[1] + 0.02, gait.chest[2] * mix(1.45, 1.75, trot * 0.5)) * steady;
        // il peso piega il busto nel verso in cui va il corpo, da qualunque parte guardi; il resto segue lo sguardo
        let weigh = turn(
            0.0,
            // sul manico ci si butta verso dove va la lama, non verso dove guarda il petto
            bend.x + lean.x + flinch.y - 0.10 * hurt - stance.bow - 0.10 * self.puff + 0.030 * pant,
            bend.y + lean.y - flinch.x + 0.055 * shift + 0.10 * give * sore + 0.05 * hurt * sore + 0.13 * moves.belt + moves.heave.z,
        );
        let chest_rot = weigh
            * turn(
                face,
                // da fermo sta dritto, il petto in fuori; guardando in alto o in basso si piega anche il busto
                0.045 * rest - 0.02 + c.pitch * NOD + kick * 0.060 - beat * 0.22 - stoop + squash * 0.75
                    - 0.07 * hurt
                    + breath * 0.016 * rest * (1.0 + hurt)
                    - quirk(0) * 0.05
                    // chi ricarica si china sull'arma
                    - moves.look * 0.11
                    - moves.heave.x
                    // salendo si inarca, cadendo si prepara
                    + air * mix(-0.14, 0.13, span(p.vel.y, -5.0, 5.0)),
                quirk(1) * (now * 17.0).sin() * 0.05,
            );
        let mid_rot = hip_rot.slerp(chest_rot, 0.5);
        let joint = hip_at + hip_rot * Vec3::Y * (PELVIS - 0.075);
        let chest = Transform::from_translation(joint + mid_rot * Vec3::Y * 0.075 + Vec3::Z * kick * 0.016 + load)
            .with_rotation(chest_rot);
        let waist = Transform::from_translation(joint + mid_rot * Vec3::Y * 0.075 + load * 0.45).with_rotation(mid_rot);
        // quanto il petto si è spostato da dove starebbe fermo
        let carried = chest.translation - vec3(0.0, seat(Limb::Body).y, 0.0);

        // ---- arma: puntata, portata, messa via; il peso la tiene indietro
        self.heft.v -= hard * 0.16 + Vec3::Y * (push.y * 0.02).clamp(-0.1, 0.1);
        let heft = self.heft.to(Vec3::ZERO, 95.0, 11.0, dt).clamp_length_max(0.09);
        self.lag.v += vec3(-spin * 9.0, 0.0, spin * 5.0) * mix(1.0, 0.45, ready);
        let lag = self.lag.to(Vec3::ZERO, 85.0, 12.0, dt).clamp_length_max(0.40);
        let set = |t: Transform| chest * t;
        let hold = |at: Vec3, yaw: f32, pitch: f32, roll: f32| {
            Transform::from_translation(at).with_rotation(turn(yaw, pitch, roll))
        };
        // le braccia libere: quanto è avanti la destra, come in chi cammina davvero
        let loose = [0.0, 0.5].map(|half| human::hand(phase + half, trot).map(|x| x * (ARM.0 + ARM.1)));
        let swing = (loose[0][2] - 0.04) * 4.0 * go;
        // per ricaricare l'arma torna davanti al petto, dovunque si guardi
        let aim =
            Quat::from_rotation_y(lag.x) * Quat::from_rotation_x(c.pitch * (1.0 - 0.65 * moves.look) + kick * 0.09) * Quat::from_rotation_z(lag.z);
        let slim = matches!(shown, Arm::Punch | Arm::Seraph | Arm::Storm | Arm::Eclipse | Arm::Grasp);
        let mut gun = if blade {
            let held = set(hold(stance.at, stance.yaw, stance.lift, stance.roll));
            // la lama a terra: il manico si alza o si abbassa finché il filo tocca il suolo che ha davanti
            let reach = 1.74;
            let ahead = held.rotation * Vec3::NEG_Z;
            let floor = (c.soil)(c.at + root * (held.translation + ahead * reach)) - c.at.y;
            let want = -((held.translation.y - floor - 0.03) / reach).clamp(-0.95, 0.95).asin();
            let fix = want - ahead.y.clamp(-1.0, 1.0).asin();
            // sotto terra non ci va mai, neanche tornando in guardia
            let fix = mix(fix.max(0.0), fix, stance.floor);
            let held = held.with_rotation(Quat::from_axis_angle(ahead.cross(Vec3::Y).normalize_or(Vec3::X), fix) * held.rotation);
            // in corsa la porta di traverso davanti al petto, la lama alta oltre la spalla sinistra
            let run = set(hold(vec3(-0.05, 0.08 + 0.02 * swing.abs(), -0.55), 1.15 + 0.07 * swing, 0.92 - 0.05 * swing, 0.0));
            blend(run, held, ready)
        } else {
            // il punto sta nello spazio del busto: dove le due mani arrivano coi gomiti bassi e piegati
            let (seat, low) = if slim {
                let low =
                    hold(vec3(0.62, -0.18 + 0.03 * swing.abs(), -0.24 - 0.14 * swing), 0.08, -0.80 + 0.22 * swing, 0.15);
                (vec3(0.39, 0.33, -0.70), low)
            } else {
                // al fianco destro, la canna in avanti e un poco in basso: così spunta dal corpo anche per chi lo segue da dietro
                let low = hold(vec3(0.30, 0.02, -0.45), 0.25 + 0.06 * swing, -0.30 + 0.04 * swing.abs(), 0.0);
                (vec3(0.30, 0.14, -0.66), low)
            };
            // disteso in volo la canna va verso la testa: se no spunta tra i piedi
            let low = blend(low, hold(vec3(0.12, 0.02, -0.52), 0.75, 0.70, 0.0), soar);
            // metà la porta il busto che dondola, metà la tengono ferma le braccia
            let still = vec3(0.0, suit::WAIST, 0.0) + turn(face, 0.0, 0.0) * seat + carried * vec3(0.8, 0.75, 0.6);
            let at = chest.transform_point(seat).lerp(still, 0.5);
            let high = Transform::from_translation(at).with_rotation(turn(wrench * 0.7, 0.0, 0.0) * aim);
            blend(set(low), high, ready)
        };
        // da fermo ogni tanto la inclina e la controlla
        gun = gun * blend(Transform::IDENTITY, hold(vec3(0.0, 0.03, 0.0), 0.10, 0.22, -0.40), quirk(0));
        gun.translation += heft + gun.rotation * Vec3::Z * kick * 0.045 + breath * Vec3::Y * 0.004 * (1.0 - go);
        gun = blend(gun, set(moves.rest.0), moves.rest.1);
        gun = gun * moves.gun;
        if stow > 0.0 {
            // sotto e dietro il fianco destro, poi torna su con l'altra
            let hipward = if shown == Arm::Boiler {
                set(hold(vec3(0.36, -0.16, -0.56), 0.45, -1.10, 0.0))
            } else if blade {
                // il manico è lungo: la mano sta dietro, al fianco, e la lama scende davanti
                set(hold(vec3(0.60, -0.42, -0.30), 0.10, -1.05, 0.0))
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
        // la sinistra tiene l'arma solo se serve: di corsa col Punzone o col Raschiatoio dondola
        let one = match shown {
            Arm::Punch | Arm::Seraph | Arm::Storm | Arm::Eclipse => 1.0 - moves.left.1,
            Arm::Grasp => 1.0 - brandish::helped(shown, k),
            Arm::Snare => k.ring.wind().map_or(k.ring.away as i32 as f32, |u| span(u, 0.35, 0.60)),
            _ => 0.0,
        };
        self.loose += (one.max(stow).max(soar) - self.loose) * ease(16.0);
        let left = blend(grip[1], moves.left.0, moves.left.1);
        // prima l'arma intera esce dal busto, con tutto ciò che la tiene
        let mine = to_chest(gun);
        // quanto ogni mano può girare sull'impugnatura; mentre la sinistra passa da una presa all'altra segue il braccio
        let play = tools::play(shown);
        let held_by = |at: Transform, free: f32| Hold { at, free, wrap: 0.42, bend: 0.62 };
        let hands = [held_by(mine * grip[0], play[0]), held_by(mine * left, mix(play[1], 1.3, moves.left.1))];
        let grasp = self.grasp;
        let wrists_at = [0, 1].map(|n| hands[n].wrist(grasp[n]));

        let held = 1.0 - self.loose.max(sign_w).max(moves.belt).max(pat);
        let mut solid = vec![(hands[0].at.translation, GIRTH.2), (wrists_at[0], GIRTH.2)];
        for (at, r) in tools::bulk(shown) {
            solid.push((mine.transform_point(*at), *r));
        }
        let mut wrists = vec![(wrists_at[0], 1.0)];
        let mut by = if held < 1.0 { eject(&solid, &wrists) } else { Vec3::ZERO };
        if held > 0.0 {
            // con due mani si sposta quanto serve a entrambe; mentre la sinistra lascia o prende, una via di mezzo
            wrists.push((wrists_at[1], -1.0));
            solid.extend([(hands[1].at.translation, GIRTH.2), (wrists_at[1], GIRTH.2)]);
            by = by.lerp(eject(&solid, &wrists), held);
            if held < 1.0 {
                // la via di mezzo tra due punti fuori può stare dentro
                let near: Vec<_> = solid.iter().map(|(p, r)| (*p + by, *r)).take(solid.len() - 2).collect();
                by += eject(&near, &[(wrists[0].0 + by, 1.0)]);
            }
        }
        gun.translation += chest.rotation * by;
        let hands = hands.map(|h| Hold { at: h.at.with_translation(h.at.translation + by), ..h });
        // dove sta la sinistra quando non tiene l'arma: dondola, prende i colpi dalla cintura, lancia
        let [out, up_, on_] = loose[1];
        let relax = vec3(-0.150 - out.max(-0.02) - 0.05 * hurt, up_.min(-0.40) - 0.01, -on_ * 1.25 - 0.05);
        let hung = seat(Limb::ArmL) + vec3(-0.145, -0.655, -0.075);
        let dangle = hung.lerp(seat(Limb::ArmL) + relax, go) + vec3(0.0, 0.0, 0.10 * lean.x);
        // colpito, la sinistra scatta in fuori a cercare l'equilibrio
        let flail = (flinch.length() * 2.6).min(1.0);
        let dangle = dangle.lerp(vec3(-0.80, 0.16, -0.30), flail * 0.7);
        let dangle = Transform::from_translation(dangle)
            .with_rotation(turn(-0.15, 0.20 + (on_ * 2.6).max(0.0) * go + 0.25 * run + 0.6 * flail, -0.10));
        // allo stremo si tiene il fianco
        let press = Transform::from_translation(vec3(-0.34, -0.06, -0.40)).with_rotation(turn(-1.1, 0.75, 0.3));
        let dangle = blend(dangle, press, span(hurt, 0.45, 0.9) * (1.0 - run) * (1.0 - flail));
        // col Punzone puntato la sinistra resta davanti, chiusa, a bilanciare
        let guard = Transform::from_translation(vec3(-0.44, 0.06, -0.46)).with_rotation(turn(-0.45, 1.05, 0.0));
        let poised = if slim { ready * (1.0 - stow) } else { 0.0 };
        let dangle = blend(dangle, guard, poised);
        // in volo la sinistra sta lungo il fianco, tirata indietro dal vento; davanti a un muro sale a fare da scudo; frenando si apre
        let wind = (now * 9.0).sin() * 0.012 * c.soar.rush;
        let swept = Transform::from_translation(hung + vec3(-0.10 + wind, 0.05, 0.06 - wind)).with_rotation(turn(-0.10, 0.0, -0.25));
        let shield = Transform::from_translation(vec3(-0.30, 0.42, -0.50)).with_rotation(turn(-0.75, 1.20, 0.0));
        let wide = Transform::from_translation(vec3(-0.86, 0.02, -0.22)).with_rotation(turn(-0.15, 0.55, -0.10));
        let dangle = blend(dangle, blend(swept, shield, c.soar.ram), soar);
        let dangle = blend(dangle, wide, c.soar.brake);
        let belt = Transform::from_translation(vec3(-0.42, -0.12, -0.32)).with_rotation(turn(-0.5, 0.5, 0.2));
        // una mano libera segue l'avambraccio, tranne quando mostra il palmo
        let mix_in = |h: Hold, at: Transform, free: f32, wrap: f32, bend: f32, k: f32| Hold {
            at: blend(h.at, at, k),
            free: mix(h.free, free, k),
            wrap: mix(h.wrap, wrap, k),
            bend: mix(h.bend, bend, k),
        };
        let mut l = mix_in(hands[1], dangle, 1.2, 0.8, 0.22, self.loose);
        l = mix_in(l, belt, 1.0, 0.6, 0.45, moves.belt);
        l = mix_in(l, sign, 0.25, 0.30, flex, sign_w);
        if let Some((fur, up)) = self.fur.filter(|_| pat > 0.0) {
            // il palmo sul pelo, le dita in avanti
            let tips = vec3(0.12, -0.25, -1.0);
            let flat = laid(fur + up * 0.055, tips - up * tips.dot(up), -up);
            l = mix_in(l, to_chest(flat), 0.5, 0.45, 1.05, pat);
        }
        let own = eject(&[(l.at.translation, GIRTH.2), (l.wrist(grasp[1]), GIRTH.2)], &[(l.wrist(grasp[1]), -1.0)]);
        l.at.translation += own;
        let mut r = hands[0];
        if thrust > 0.01 {
            // i due palmi affiancati, uno specchio dell'altro, che tremano per lo sforzo
            let shake = vec3((now * 61.0).sin(), (now * 53.0).sin(), (now * 47.0).cos()) * 0.008;
            let near = laid(vec3(-0.17, 0.44 + c.pitch * 0.45, -0.86) + shake, vec3(-0.25, 0.86, -0.45), vec3(0.15, 0.0, -1.0));
            l = mix_in(l, near, 0.25, 0.30, 1.05, thrust);
            let q = near.rotation;
            let far = Transform { translation: near.translation * vec3(-1.0, 1.0, 1.0), rotation: Quat::from_xyzw(q.x, -q.y, -q.z, q.w), ..near };
            r = mix_in(r, far, 0.25, 0.30, 1.05, thrust);
        }
        let targets = [r, l];
        if moves.fed.is_some() {
            // il caricatore sta nella mano finché non arriva al tamburo
            let inv = to_chest(gun);
            let q = inv.rotation.inverse();
            let there = moves.parts[4];
            let hand = q * (l.at.translation - inv.translation);
            moves.parts[4].translation = hand.lerp(there.translation, moves.left.1 * moves.left.1);
        }
        let arms = [0, 1].map(|i| {
            let from = seat(if i == 0 { Limb::ArmR } else { Limb::ArmL }) + Vec3::Y * shrug[i];
            let out = vec3(if i == 0 { 0.5 } else { -0.5 }, -1.0, 0.3);
            arm(from, &targets[i], out, &mut self.elbow[i], &mut self.grasp[i], dt)
        });

        // ogni strappo, spinta o tamburo sbattuto passa dalle braccia al busto: quello che la mano accelera, il corpo lo paga
        // conta solo il gesto, non dove il busto porta le mani: se no si rincorrono
        let gripped = grip[1].translation.lerp(moves.left.0.translation, moves.left.1);
        let near = vec3(0.12, 0.30, -0.45);
        let now_at = [grip[0].translation, gripped].map(|p| near + moves.gun.transform_point(p));
        let felt = self.wrists.map(|w| [0, 1].map(|n| (now_at[n] - w[n].0) / dt));
        if let (Some(v), Some(w)) = (felt, self.wrists) {
            for n in 0..2 {
                let kg = if n == 0 { 0.034 } else { 0.026 };
                let force = (w[n].1 - v[n]).clamp_length_max(3.0) * kg * (work as i32 as f32) * (1.0 - 0.5 * go);
                let turn = (now_at[n] - vec3(0.0, 0.30, 0.0)).cross(force) * 14.0;
                self.twist.v += turn.y * 1.4;
                self.lean.v += vec2(turn.x, turn.z);
                self.pelvis.v += force * 1.6;
            }
        }
        self.wrists = Some([0, 1].map(|n| (now_at[n], felt.map_or(Vec3::ZERO, |v| v[n]))));
        let elbows = arms.map(|(u, f, _)| Transform::from_translation(f.translation).with_rotation(u.rotation.slerp(f.rotation, 0.5)));

        // ---- a terra, o mentre si rialza: la posa di prima è solo quella a cui tornare
        let stood = Frame::of(&tumble::Bones { hips, waist, chest, legs, arms }, toes, gun);
        let mut frame = stood;
        if let Some(l) = &p.limp {
            let root = Transform::from_translation(c.at).with_rotation(root);
            frame = tumble::pose(l, c.alpha, self.stood, stood, root, shown, c.soil);
        } else {
            self.stood = Some(stood);
        }
        // la Caduta ha pose tutte sue
        let level = |q: Vec3| (c.soil)(c.at + root * q) - c.at.y;
        let dive = self.dive.run(p, c.alpha, dt, c.yaw, &stood, shown, &level);
        if let Some(f) = dive.filter(|_| !down) {
            frame = f;
        }
        let posed = down || dive.is_some();
        if self.dive.hit() {
            // il ferro arriva dopo il corpo: tutte le piastre sbattono insieme
            self.load.v -= Vec3::Y * 2.6;
            self.crown.v -= vec3(0.0, 2.4, 0.8);
            self.tip.v += 7.0;
            for k in 0..2 {
                self.pads[k][0].v += 9.0;
                self.pads[k][1].v += 3.5;
                self.tassets[k].v += 6.0;
            }
            steps.push((c.at, 3.0));
        }
        let (hips, waist, chest, legs, arms, toes, gun, knees, elbows) = if posed {
            let b = frame.solve();
            let knees = b.legs.map(|(t, s, _)| {
                Transform::from_translation(s.translation).with_rotation(t.rotation.slerp(s.rotation, 0.5))
            });
            let elbows = b.arms.map(|(u, f, _)| {
                Transform::from_translation(f.translation).with_rotation(u.rotation.slerp(f.rotation, 0.5))
            });
            (b.hips, b.waist, b.chest, b.legs, b.arms, frame.toes, frame.gun, knees, elbows)
        } else {
            (hips, waist, chest, legs, arms, toes, gun, knees, elbows)
        };
        let hip_at = hips.translation;
        let floor = self.floor;

        // ---- la corazza: ogni piastra sente come si muove il corpo che la porta
        let hipv = (hip_at - self.hip) / dt;
        self.hip = hip_at;
        let jolt = ((hipv - self.hipv) / dt).clamp_length_max(60.0);
        self.hipv = hipv;
        // cadendo non pesano niente, atterrando pesano il doppio
        let heavy = (1.0 + jolt.y / 9.8 * 0.55).clamp(-0.6, 3.5) * if up > 0.0 { 0.35 } else { 1.0 };
        let pads = [0, 1].map(|n| {
            let side = 1.0 - 2.0 * n as f32;
            let d = arms[n].0.rotation * Vec3::NEG_Y;
            // quanto il braccio è alzato in fuori e in avanti: da un certo punto in poi la spalla spinge su la lastra
            let out = (d.x * side).atan2(-d.y).clamp(-0.4, 2.2);
            let on = (-d.z).atan2((-d.y).max(0.05)).clamp(-1.2, 2.2);
            let [lift, pitch] = &mut self.pads[n];
            lift.v += (jolt.x * side * -0.10 + (spin / dt).abs() * 0.05) * dt * 8.0;
            let floor = 0.36 * (out - 0.10).max(0.0) + 0.08 * (on.abs() - 0.35).max(0.0) - 0.05;
            let a = lift.hang(floor, floor + 0.55, 26.0 * heavy, 3.4, dt);
            // avanti e indietro segue il braccio, in ritardo
            let goal = 0.40 * on + (rush.z * 0.012).clamp(-0.2, 0.2);
            pitch.v += ((goal - pitch.x) * 85.0 - pitch.v * 8.0) * dt;
            pitch.x += pitch.v * dt;
            let q = Quat::from_rotation_z(a * side) * Quat::from_rotation_x(pitch.x.clamp(-0.6, 0.9));
            // la lastra sta sulla spalla: se la spalla si sporge, va con lei
            let l = [Limb::PadR, Limb::PadL][n];
            let rolled = (arms[n].0.translation - seat(l)).clamp_length_max(0.22) * 0.85;
            let hinge = suit::PAD * vec3(side, 1.0, 1.0) + rolled;
            Transform::from_translation(hinge + q * (seat(l) + rolled - hinge)).with_rotation(q)
        });
        let to_hips = hips.compute_affine().inverse();
        let tassets = [0, 1].map(|n| {
            let side = 1.0 - 2.0 * n as f32;
            let splay = Quat::from_rotation_y(-side * suit::SPLAY);
            let hinge = suit::TASSET * vec3(side, 1.0, 1.0);
            let (hip, knee) = (legs[n].0.translation, legs[n].1.translation);
            // la coscia la spinge in fuori: conta il punto che sporge di più
            let floor = [(0.25, 0.150), (0.55, 0.150), (0.85, 0.135)]
                .map(|(f, thick)| {
                    let p = to_hips.transform_point3(hip.lerp(knee, f)) - hinge;
                    let (ahead, down) = (p.dot(splay * Vec3::NEG_Z), -p.y);
                    ahead.atan2(down.max(0.02)) + (thick / ahead.hypot(down)).min(1.0).asin()
                })
                .into_iter()
                .fold(0.03, f32::max)
                .min(1.5);
            let a = &mut self.tassets[n];
            a.v += (rush.z * 0.55 - jolt.z * 0.12) * dt;
            let a = a.hang(floor, floor.max(0.9) + 0.5, 30.0 * heavy, 2.6, dt);
            Transform::from_translation(hinge).with_rotation(splay * Quat::from_rotation_x(a))
        });
        // l'occhio sospeso non finisce mai nel terreno
        let eye = chest.transform_point(seat(Limb::Head));
        let sunk = if down { ((c.soil)(c.at + root * eye) - c.at.y + 0.20 - eye.y).max(0.0) } else { 0.0 };
        let crown = Vec3::Y * sunk + self.crown.to(-carried * vec3(0.20, 0.70, 0.20) + rush * 0.0022, 120.0, 8.5, dt).clamp_length_max(0.12);

        // ---- telo, grembiule, turibolo
        let mut behind = 0.0f32;
        for l in &legs {
            // polpaccio e tallone spingono il telo
            let (heel, calf) = (to_hips.transform_point3(l.2.translation), to_hips.transform_point3(l.1.translation));
            behind = behind.max(heel.z).max(calf.z * 1.6);
        }
        let w = (sp / WALK).min(1.4);
        let drag = (-slow.z).clamp(-2.0, 7.0) * 0.050 + air * (0.35 - p.vel.y * 0.10).clamp(-0.1, 0.9);
        let flap = (now * 5.0).sin() * 0.025 * (w + air);
        let rest = vec2(-(drag + flap).max(behind * 0.62 - 0.06).clamp(-0.02, 1.25), -slow.x * 0.05 - gait.hips[2] * 0.6 * go);
        self.cloth.v += vec2(squash * dt * 30.0 - rush.z * dt * 0.8, spin * 9.0);
        // a pancia in su il telo cade verso terra
        let rest = rest - vec2((hips.rotation.inverse() * Vec3::NEG_Y).z.max(0.0) * 0.16 * floor, 0.0);
        self.cloth.to(rest, 60.0, 7.0, dt);
        self.cloth.x = self.cloth.x.clamp(vec2(-1.4, -0.6), vec2(0.04, 0.6));
        // l'orlo arriva dopo, e nella corsa si alza
        let hem = (-self.cloth.x.x * 0.35 - drag * 0.8 - flap * 2.0).clamp(-0.7, 0.9);
        let train = self.train.to(hem, 38.0, 4.6, dt).clamp(-0.9, 0.9);
        self.drape(&legs, &hips, dt);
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
        // chi solleva, chi protegge e chi chiama dal cielo apre le ali di colpo; gli altri appena
        let fan = match cast {
            Some((Gest::Heave | Gest::Ward, _)) => 0.72,
            Some((Gest::Smite, _)) => 0.45,
            _ => 0.10,
        };
        let flare = floor * 0.42 + air * mix(0.55, 0.80, span(-p.vel.y, 0.0, 6.0)) + beat + self.raised * 0.16 + sign_w * fan;
        // in volo si aprono del tutto e battono da sole
        let flare = mix(flare, 1.05, soar.max(c.soar.brake)).max(0.75 * c.soar.crouch) * (1.0 - 0.80 * c.soar.tuck);
        let clap = clap + c.soar.clap();
        let (flare, clap) = self.dive.wings().map_or((flare, clap), |w| (w.spread, w.clap));
        // l'Onda: si raccolgono mentre l'aureola si accende, e si spalancano con lo scoppio
        let flare = match c.p.kit.ring.load.filter(|_| c.p.kit.ring.blaze().is_some()) {
            Some(t) => flare * (1.0 - span(t, 0.0, 0.3)),
            None => flare.max(1.05 * (1.0 - span(c.p.kit.ring.since, 0.6, 1.2)) * c.p.kit.ring.blaze().is_some() as i32 as f32),
        };
        let want = flare + go * 0.07 + breath * 0.012 + ruffle + quirk(1) * 0.15 - squash * 1.6 + stance.dip * 0.8;
        // sono di ferro: a ogni passo le radici cedono e le punte frustano, girandosi restano indietro
        self.wing.v -= jolt.y * dt * 0.10;
        self.tip.v -= jolt.y * dt * 0.42 + (spin / dt).abs() * dt * 0.6;
        let spread = self.wing.to(want.clamp(0.0, 1.05), 160.0, 15.0, dt).clamp(0.0, 1.05);
        let tip = self.tip.to(clap + bounce * 2.2 + ruffle, 210.0, 13.0, dt);

        let look = quirk(2) * vec2((turnip * 1.5).sin() * 0.55, 0.05) + (quirk(0) + moves.look) * vec2(-0.18, -0.55);
        Pose {
            hips,
            waist,
            toes,
            elbows,
            open: (sign_w.max(pat).max(thrust) > 0.35 && !posed) || self.dive.palm(),
            knees,
            pads,
            tassets,
            crown,
            train,
            chest,
            face: face * (1.0 - floor) * (1.0 - self.dive.hold()),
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
            grand: self.dive.grand(),
            cloth: self.cloth.x,
            apron: self.apron.map(|a| [a[0].x, a[1].x]),
            censer: self.censer.x,
            heft: (heft, lag),
            walk: (phase, go),
            sink: -squash,
            stow,
            free: self.push > 0.35,
            steps,
        }
    }

    /// Il grembiule: ogni telo sta appoggiato alla sua coscia, che lo spinge avanti; quando la gamba torna, ricade tardi.
    fn drape(&mut self, legs: &[(Transform, Transform, Transform); 2], hips: &Transform, dt: f32) {
        let to_hips = hips.compute_affine().inverse();
        for (k, flaps) in self.apron.iter_mut().enumerate() {
            let (hip, knee) = (legs[k].0.translation, legs[k].1.translation);
            let mut hinge = suit::APRON;
            // la falda di sopra scavalca metà coscia, quella di sotto il ginocchio
            for (n, over) in [[(0.25, 0.165), (0.42, 0.165)], [(0.62, 0.155), (0.85, 0.145)]].into_iter().enumerate() {
                let push = over.map(|(f, thick)| {
                    let p = to_hips.transform_point3(hip.lerp(knee, f));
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

/// Quanto dura il gesto di un miracolo, dal lancio al ritorno in guardia.
const CAST: f32 = 1.15;

/// Con che gesto si chiama un miracolo: si deve capire da come si muove l'angelo, prima ancora che dall'effetto.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Gest {
    /// Tutto il corpo dietro il palmo.
    Push,
    /// Il pugno in cielo e poi a terra: ciò che cade dall'alto.
    Smite,
    /// Raccoglie davanti e spazza indietro: ci si dà la spinta.
    Scoop,
    /// Da terra a sopra la testa, a fatica: ciò che esce dal suolo.
    Heave,
    /// Il braccio chiuso sul petto che si spalanca: difese e cure.
    Ward,
    /// Un largo giro davanti a sé: ciò che si rovescia o si sparge.
    Sweep,
    /// Il braccio teso, il dito su qualcuno.
    Point,
}
impl Gest {
    fn of(w: Wonder) -> Gest {
        match w {
            Wonder::Ray | Wonder::Swap => Gest::Push,
            Wonder::Hand | Wonder::Star | Wonder::Pillar | Wonder::Wire | Wonder::Chariot => Gest::Smite,
            Wonder::Rush | Wonder::Dive => Gest::Scoop,
            Wonder::Rubble | Wonder::Wall | Wonder::Tares | Wonder::Lazarus => Gest::Heave,
            Wonder::Circle | Wonder::Shield | Wonder::Organ => Gest::Ward,
            Wonder::Spill | Wonder::Crows | Wonder::Locusts => Gest::Sweep,
            Wonder::Blood | Wonder::Stigmata => Gest::Point,
        }
    }
}

/// Il gesto dei miracoli: dove sta la sinistra nello spazio del busto e quanto conta, quanto ci si abbassa, quanto ci si
/// piega, quanto il busto gira, quanto si apre l'affondo.
#[derive(Default)]
struct Sign {
    hand: Transform,
    w: f32,
    /// Quanto si piega il polso: molto solo quando spinge col palmo.
    flex: f32,
    duck: f32,
    bow: f32,
    wrench: f32,
    lunge: f32,
}

/// Una mano aperta: dove sta, dove puntano le dita, dove guarda il palmo.
fn laid(p: Vec3, tips: Vec3, palm: Vec3) -> Transform {
    let y = -tips.normalize();
    let x = (palm - y * palm.dot(y)).normalize();
    Transform::from_translation(p).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}
/// Chiamando alza la mano aperta e apre il petto; poi ogni ruolo ha il suo colpo, dato con le gambe: si carica in un
/// decimo di secondo, perché il miracolo parte subito, ma il peso ci mette molto di più a tornare indietro.
fn gesture(raised: f32, cast: Option<(Gest, f32)>, pitch: f32) -> Sign {
    // dove sta la mano, dove puntano le dita, dove guarda il palmo
    let at = laid;
    // la mano aperta accanto alla testa, il gomito piegato, il palmo verso il mirino e il mento in su
    let call = at(vec3(-0.60, 0.86 + pitch * 0.12, -0.40), vec3(-0.05, 0.94, -0.32), vec3(0.20, -0.20, -1.0));
    let ask = Sign { hand: call, w: raised, flex: 0.45, duck: 0.035 * raised, bow: -0.09 * raised, wrench: -0.24 * raised, lunge: 0.0 };
    let Some((role, t)) = cast else { return ask };
    // carica, colpo, un poco oltre, e la posa tenuta prima di tornare
    let (a, b) = (span(t, 0.0, 0.10), span(t, 0.08, 0.19));
    let over = (span(t, 0.17, 0.27) - span(t, 0.27, 0.45)) * 0.18;
    let back = span(t, 0.62, CAST);
    let (cock, strike, load, blow) = match role {
        // tutto il corpo dietro il palmo: affondo in avanti
        Gest::Push => (
            at(vec3(-0.70, 0.36, -0.24), vec3(0.0, 0.85, -0.50), vec3(0.1, 0.2, -1.0)),
            at(vec3(-0.34, 0.50 + pitch * 0.4, -0.84), vec3(0.0, 0.86, -0.50), vec3(0.0, 0.0, -1.0)),
            [0.07, -0.08, 0.42, -0.6],
            [0.13, 0.20, -0.62, 1.0],
        ),
        // il pugno in cielo, poi a terra con le ginocchia che cedono
        Gest::Smite => (
            at(vec3(-0.54, 1.04, -0.26), vec3(0.10, 1.0, 0.05), vec3(0.30, 0.0, -1.0)),
            at(vec3(-0.40, -0.14, -0.62), vec3(0.15, -0.30, -1.0), vec3(0.0, -1.0, 0.30)),
            [-0.02, -0.18, 0.18, 0.0],
            [0.24, 0.44, -0.24, 0.8],
        ),
        // raccoglie davanti e spazza indietro, come chi si dà la spinta
        Gest::Scoop => (
            at(vec3(-0.26, 0.30, -0.62), vec3(0.75, 0.25, -0.60), vec3(0.55, 0.0, 0.80)),
            at(vec3(-0.92, 0.04, 0.20), vec3(-0.55, -0.75, 0.35), vec3(-0.30, 0.25, 0.90)),
            [0.05, 0.06, -0.40, 0.4],
            [0.14, 0.24, 0.52, 1.0],
        ),
        // in ginocchio col palmo sotto, poi su con tutto il corpo
        Gest::Heave => (
            at(vec3(-0.44, -0.26, -0.56), vec3(0.15, -0.35, -1.0), vec3(0.0, 1.0, -0.25)),
            at(vec3(-0.56, 1.02, -0.44), vec3(-0.10, 0.45, -0.90), vec3(0.10, 1.0, 0.35)),
            [0.27, 0.48, -0.22, 0.9],
            [-0.03, -0.24, 0.16, 0.6],
        ),
        Gest::Ward => (
            at(vec3(0.12, 0.26, -0.56), vec3(0.90, 0.40, -0.20), vec3(0.10, 0.0, 1.0)),
            at(vec3(-0.98, 0.42, -0.34), vec3(-0.70, 0.65, -0.30), vec3(-0.25, 0.0, -1.0)),
            [0.13, 0.30, 0.34, 0.2],
            [0.02, -0.22, -0.34, 0.5],
        ),
        Gest::Sweep => (
            at(vec3(0.16, 0.34, -0.62), vec3(0.70, 0.15, -0.70), vec3(-0.90, 0.0, -0.40)),
            at(vec3(-1.00, 0.20, -0.36), vec3(-0.80, -0.05, -0.60), vec3(-0.50, -0.15, -0.85)),
            [0.08, 0.12, -0.52, -0.3],
            [0.16, 0.24, 0.66, 0.9],
        ),
        Gest::Point => (
            at(vec3(-0.50, 0.72, -0.12), vec3(0.05, 1.0, 0.15), vec3(0.50, 0.0, -0.85)),
            at(vec3(-0.34, 0.46 + pitch * 0.45, -0.94), vec3(0.06, 0.06, -1.0), vec3(0.0, -1.0, 0.0)),
            [0.03, -0.12, 0.40, -0.4],
            [0.09, 0.15, -0.55, 0.8],
        ),
    };
    let body = |n: usize| {
        let from = [ask.duck, ask.bow, ask.wrench, 0.0][n];
        mix(mix(from, load[n], a), blow[n] * (1.0 + over), b) * (1.0 - back)
    };
    let hand = blend(blend(call, cock, a), strike, b);
    let lunge = if t > 0.55 { 0.0 } else { body(3) };
    let flex = match role {
        Gest::Push | Gest::Smite => mix(0.45, 1.05, b),
        Gest::Point => mix(0.45, 0.05, b),
        _ => 0.45,
    };
    Sign { hand, w: 1.0 - span(t, 0.60, 0.98), flex, duck: body(0), bow: body(1), wrench: body(2), lunge }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::deck::Deck;
    use crate::sim::{DT, Input, World};

    /// I pezzi principali al loro posto, nello spazio dell'angelo.
    fn placed(o: &Pose) -> Vec<(Limb, Transform)> {
        use Limb::*;
        let c = |t: Transform| o.chest * t;
        let h = |t: Transform| o.hips * t;
        let at = |l: Limb| Transform::from_translation(seat(l));
        let mut v = vec![(Hips, o.hips), (Waist, o.waist), (Body, o.chest)];
        let sided = [
            [LegR, ShinR, FootR, ToeR, KneeR, ArmR, ForeR, HandR, ElbowR, PadR, TassetR, ApronR, FlapR],
            [LegL, ShinL, FootL, ToeL, KneeL, ArmL, ForeL, HandL, ElbowL, PadL, TassetL, ApronL, FlapL],
        ];
        for (n, l) in sided.into_iter().enumerate() {
            let (a, g) = (&o.arms[n], &o.legs[n]);
            let sole = Vec3::NEG_Y * ANKLE;
            let q = Quat::from_rotation_x(o.toes[n]);
            let toe = Transform::from_translation(vec3(0.0, 0.0, -BALL) + sole - q * sole).with_rotation(q);
            let apron = h(at(l[11])) * Transform::from_rotation(Quat::from_rotation_x(o.apron[n][0]));
            let flap = Transform::from_translation(Vec3::NEG_Y * suit::FOLD)
                .with_rotation(Quat::from_rotation_x(o.apron[n][1] - o.apron[n][0]));
            v.extend([(l[0], g.0), (l[1], g.1), (l[2], g.2), (l[3], g.2 * toe), (l[4], o.knees[n])]);
            v.extend([(l[5], c(a.0)), (l[6], c(a.1)), (l[7], c(a.2)), (l[8], c(o.elbows[n])), (l[9], c(o.pads[n]))]);
            v.extend([(l[10], h(o.tassets[n])), (l[11], apron), (l[12], apron * flap)]);
        }
        // delle due mani sinistre se ne vede una sola: l'altra va sotto terra
        let away = |hide: bool| Transform::from_translation(Vec3::NEG_Y * if hide { 50.0 } else { 0.0 });
        let k = v.iter().position(|x| x.0 == HandL).unwrap();
        let left = v[k].1;
        v[k].1 = away(o.open) * left;
        v.push((PalmL, away(!o.open) * left));
        let tail = h(at(Tail)) * Transform::from_rotation(turn(0.0, o.cloth.x, o.cloth.y));
        v.push((Tail, tail));
        v.push((Train, tail * Transform::from_translation(Vec3::NEG_Y * suit::TRAIN).with_rotation(Quat::from_rotation_x(o.train))));
        let level = o.chest.rotation.inverse();
        v.push((Head, c(Transform::from_translation(seat(Head) + level * o.crown).with_rotation(level))));
        v
    }

    /// Chi cade usa le misure scritte nella simulazione: se la corazza cambia, vanno cambiate anche lì.
    #[test]
    fn lo_scheletro_che_cade_e_quello_disegnato() {
        let b = crate::sim::limp::BONES;
        assert_eq!((b.leg, b.arm, b.waist), (LEG, ARM, PELVIS));
        let (hips, leg, body, arm) = (seat(Limb::Hips), seat(Limb::LegR), seat(Limb::Body), seat(Limb::ArmR));
        assert!((b.hips - hips.y).abs() < 0.006 && (b.hip - (leg - hips).x).abs() < 0.006, "bacino {hips} anca {leg}");
        assert!((b.shoulder - arm).length() < 0.006, "spalla {arm}, petto {body}");
    }

    /// Per guardare un movimento senza aprire il gioco: scrive in `$POSE` le forme grosse dei pezzi e dove stanno, fotogramma
    /// per fotogramma. `cargo test --release provino -- --ignored`
    #[test]
    #[ignore]
    fn provino() {
        use std::fmt::Write;
        let dir = std::env::var("POSE").unwrap_or("/tmp/pose".into());
        std::fs::create_dir_all(&dir).unwrap();
        let mut w = World::new(1);
        w.players[0].pos = Vec3::ZERO;
        let mut g = Gait::default();
        let mut out = String::new();
        let mut list = vec![];
        let clip: usize = std::env::var("CLIP").map_or(0, |c| c.parse().unwrap());
        for f in 0..if clip == 2 { 900usize } else { 420 } {
            let mut i = Input { arm: Arm::Boiler, ray_o: vec3(0.0, 1.6, 0.0), ray_d: Vec3::NEG_Z, ..Default::default() };
            if clip == 0 {
                i.mv = if (30..170).contains(&f) || (230..330).contains(&f) { Vec2::Y } else { Vec2::ZERO };
                i.sprint = (250..330).contains(&f);
            } else if clip == 2 {
                // a terra: un pugno del Rigattiere in faccia, uno scoppio alle spalle, uno di lato, un morso che uccide
                let p = &mut w.players[0];
                let falls = [(20, vec3(0.6, 3.5, 7.0)), (270, vec3(-1.0, 3.4, -7.4)), (520, vec3(6.5, 3.2, 1.0))];
                if let Some((_, push)) = falls.iter().find(|b| b.0 == f) {
                    p.vel += *push;
                    w.floor_him(0, *push);
                }
                if f == 760 {
                    w.players[0].hp = 0.0;
                    w.floor_him(0, vec3(0.5, 0.0, 2.6));
                }
            } else if clip == 6 {
                // Raschiatoio: due colpi staccati, una raffica, la carica
                i.arm = Arm::Scraper;
                i.fire = [40, 80].iter().any(|t| (*t..*t + 4).contains(&f)) || (120..230).contains(&f);
                i.heavy = (280..380).contains(&f);
            } else if clip == 7 {
                // tre miracoli: attacco, difesa, movimento
                i.halo = f == 40 || f == 140 || f == 240;
                i.digit = [(60, 2), (160, 3), (260, 4)].iter().find(|d| d.0 == f).map_or(0, |d| d.1);
                i.fire = f == 73 || f == 173 || f == 273;
                w.players[0].halo.deck = Deck([Wonder::Hand, Wonder::Pillar, Wonder::Circle, Wonder::Rush]);
                w.players[0].halo.wait = [0.0; 4];
                w.players[0].halo.grace = 100.0;
            } else if clip == 5 {
                // salto da fermo, salto in corsa, colpo d'ala
                i.jump = f == 40 || f == 200;
                i.mv = if (130..330).contains(&f) { Vec2::Y } else { Vec2::ZERO };
                i.sprint = (150..240).contains(&f);
                i.dash = f == 290;
            } else if clip == 3 || clip == 4 {
                // ricarica, da fermo: 3 la Caldaia, 4 il Punzone
                i.arm = if clip == 3 { Arm::Boiler } else { Arm::Punch };
                i.fire = if clip == 3 { (20..90).contains(&f) } else { f < 110 && f % 22 == 0 };
                i.reload = f == 130;
            } else {
                i.fire = (50..66).contains(&f) || (100..150).contains(&f);
                let blow = [(190, vec3(0.0, 0.0, 1.2), 8.0), (225, vec3(-1.8, 0.0, 0.3), 16.0)];
                let more = [(262, vec3(0.6, 0.0, -2.0), 20.0), (300, vec3(0.8, 0.6, 3.4), 30.0)];
                if let Some((_, push, dmg)) = blow.iter().chain(&more).find(|b| b.0 == f) {
                    let p = &mut w.players[0];
                    (p.vel, p.hp, p.since_hurt) = (p.vel + *push, p.hp - dmg, 0.0);
                    p.bite = (-*push).with_y(0.0).normalize_or_zero();
                }
            }
            w.step(&[i]);
            let p = &w.players[0];
            let soil = |_: Vec3| 0.0;
            let o = g.pose(&Cue { dt: DT, now: f as f32 * DT, yaw: 0.0, pitch: 0.0, arm: i.arm, p, alpha: 1.0, at: p.pos, soil: &soil, soar: super::super::fly::Soar::default(), pet: None });
            let all = placed(&o);
            write!(out, "{} {} {}", p.pos.x, p.pos.y, p.pos.z).unwrap();
            for (_, t) in &all {
                let (a, q) = (t.translation, t.rotation);
                write!(out, " {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}", a.x, a.y, a.z, q.x, q.y, q.z, q.w).unwrap();
            }
            for arm in Arm::KIT {
                for k in 0..tools::PARTS {
                    let far = if arm == o.shown { 0.0 } else { 50.0 };
                    let t = Transform::from_translation(Vec3::NEG_Y * far) * o.gun * o.moves.parts[k];
                    let (a, q) = (t.translation, t.rotation);
                    write!(out, " {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}", a.x, a.y, a.z, q.x, q.y, q.z, q.w).unwrap();
                }
            }
            let a = o.gun;
            let tip = a.transform_point(tools::tip(o.shown));
            writeln!(out, " {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}", a.translation.x, a.translation.y, a.translation.z, tip.x, tip.y, tip.z).unwrap();
            list = all.iter().map(|x| x.0).collect();
        }
        std::fs::write(format!("{dir}/moto.txt"), out).unwrap();
        let tools: Vec<_> = Arm::KIT.into_iter().flat_map(|a| (0..tools::PARTS).map(move |k| (a, k))).collect();
        let names = list.iter().map(|l| format!("{l:?}\n")).chain(tools.iter().map(|(a, k)| format!("{a:?}{k}\n")));
        std::fs::write(format!("{dir}/pezzi.txt"), names.collect::<String>()).unwrap();
        if std::fs::exists(format!("{dir}/Body.txt")).unwrap() && std::env::var("FORME").is_err() {
            return;
        }
        let arms = tools.into_iter().map(|(a, k)| {
            let m = tools::form(a, k).map_or(vec![], |(lo, hi, v, f)| suit::coarse(lo, hi, v * 2.0, f));
            (format!("{a:?}{k}"), m)
        });
        for (l, m) in list.into_iter().map(|l| (format!("{l:?}"), suit::rough(l))).chain(arms) {
            let mut s = String::new();
            for (a, b, c, k) in m {
                writeln!(s, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {k}", a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z).unwrap();
            }
            std::fs::write(format!("{dir}/{l}.txt"), s).unwrap();
        }
    }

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
        let acts: [(&str, Do); 14] = [
            ("fermo", |_, _| {}),
            ("cammina", |_, i| i.mv = vec2(0.0, 1.0)),
            ("corre", |_, i| (i.mv, i.sprint) = (vec2(0.0, 1.0), true)),
            ("indietro", |_, i| i.mv = vec2(0.0, -1.0)),
            ("di lato", |n, i| i.mv = vec2(if n / 40 % 2 == 0 { 1.0 } else { -1.0 }, 0.0)),
            ("salta", |n, i| (i.jump, i.mv) = (n % 70 == 10, vec2(0.0, 1.0))),
            ("mira", |_, i| i.aim = true),
            ("spara", |n, i| (i.fire, i.heavy) = (n % 90 < 60, false)),
            ("colpisce", |n, i| i.fire = n % 90 < 60),
            ("carica", |n, i| i.heavy = n % 140 < 110),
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
                            // qui si guarda il gesto: la Mano, chiamata sui propri piedi, farebbe rotolare chi lancia
                            w.players[0].halo.deck = Deck([Wonder::Circle, Wonder::Pillar, Wonder::Wall, Wonder::Swap]);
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
                                let o = g.pose(&Cue { dt: DT, now, yaw, pitch, arm: i.arm, p, alpha: 1.0, at: p.pos, soil: &soil, soar: super::super::fly::Soar::default(), pet: None });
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

    /// In volo: partenza, curve, avvitamenti da tutte e due le parti, un muro sfondato, salita e frenata.
    #[test]
    fn in_volo_le_braccia_restano_fuori_dal_corpo() {
        for arm in Arm::KIT {
            let mut w = World::new(1);
            w.clear();
            w.lay();
            (w.players[0].pos, w.players[0].prev) = (vec3(0.0, 0.0, 40.0), vec3(0.0, 0.0, 40.0));
            w.add(vec3(-4.4, 0.0, -20.0), 0.0, crate::sim::prop::brick_wall(8.8, 3.6, &[], 3));
            let (mut g, mut soar) = (Gait::default(), super::super::fly::Soar::default());
            let (mut bad, mut ram, mut rolls) = ([(0.0f32, 0usize); 5], 0.0f32, 0);
            for n in 0..660 {
                let yaw = if n > 330 { ((n - 330) as f32 * 0.035).sin() * 0.9 } else { 0.0 };
                let pitch = if n > 480 { 0.45 } else { 0.0 };
                let roll = [(260, -1.0), (400, 1.0)].iter().find(|r| (r.0..r.0 + 40).contains(&n)).map_or(0.0, |r| r.1);
                let mut i = Input { mv: vec2(roll, 1.0), arm, yaw, pitch, wings: n < 200, dash: n == 260 || n == 400, ..Default::default() };
                if n > 590 {
                    i.mv = vec2(0.0, -1.0);
                }
                w.step(&[i]);
                let p = &w.players[0];
                soar.run(&w, p, yaw, DT);
                rolls += p.fly.as_ref().is_some_and(|f| f.twirl.0 != 0.0 && f.twirl.1 < DT * 1.5) as i32;
                ram = ram.max(soar.ram);
                let soil = |_: Vec3| 0.0;
                let o = g.pose(&Cue { dt: DT, now: n as f32 * DT, yaw, pitch, arm, p, alpha: 1.0, at: p.pos, soil: &soil, soar: soar.clone(), pet: None });
                for (k, f) in faults(&o).iter().enumerate() {
                    if f.0 > bad[k].0 {
                        bad[k] = (f.0, n);
                    }
                }
                assert!(o.legs.iter().all(|l| l.2.translation.is_finite()), "{arm:?} {n}");
                assert!((100..590).contains(&n) == p.fly.is_some() || !(100..590).contains(&n), "{arm:?} {n}: non vola");
            }
            println!("IN VOLO {arm:?}: {bad:.3?} spallata {ram:.2} avvitamenti {rolls}");
            assert!(ram > 0.5 && rolls >= 2, "{arm:?}: la prova non passa da tutte le pose");
            for (k, (d, n)) in bad.into_iter().enumerate() {
                assert!(d < if k == 4 { 0.035 } else { 0.01 }, "{arm:?} {k}: {d:.3} al passo {n}");
            }
        }
    }

    /// La Caduta intera, con ogni arma: a terra le mani tengono ciò che devono, in nessun momento passano nel petto, e un
    /// fotogramma dopo l'altro nessun pezzo salta.
    #[test]
    fn nella_caduta_le_braccia_restano_fuori_dal_corpo() {
        use super::super::plunge::Step;
        let mut all = vec![];
        for arm in Arm::KIT {
            let mut w = World::new(1);
            w.clear();
            w.lay();
            let start = vec3(0.0, 0.0, 10.0);
            (w.players[0].pos, w.players[0].prev) = (start, start);
            w.players[0].leap = Some(crate::sim::miracle::Leap::Perch { from: start, t: 0.0 });
            let mut g = Gait::default();
            let (mut bad, mut seen, mut last) = ([(0.0f32, None); 5], vec![], None::<[Vec3; 5]>);
            let mut leap = (0.0f32, None);
            let mut each: Vec<(Option<Step>, [f32; 5])> = vec![];
            for n in 0..330 {
                let i = Input { arm, pitch: -0.8, fire: n == 130, ray_o: vec3(0.0, 11.0, 10.0), ray_d: vec3(0.0, -0.8, -0.6), ..Default::default() };
                w.step(&[i]);
                let p = &w.players[0];
                let soil = |q: Vec3| w.soil.at(q);
                let o = g.pose(&Cue { dt: DT, now: n as f32 * DT, yaw: 0.0, pitch: -0.8, arm, p, alpha: 1.0, at: p.pos, pet: None, soil: &soil, soar: Default::default() });
                let at = [o.hips.translation, o.chest * o.arms[1].2.translation, o.gun.translation, o.legs[0].2.translation, o.legs[1].2.translation];
                if let Some(was) = last {
                    // nel capriola finale le gambe girano attorno al corpo: lì fin dove ci sta una mano in un fotogramma
                    let far = at.iter().zip(was).map(|(a, b)| a.distance(b)).fold(0.0, f32::max);
                    if far > leap.0 {
                        leap = (far, g.dive.step);
                    }
                }
                last = Some(at);
                if g.dive.step.is_some() && !seen.contains(&g.dive.step) {
                    seen.push(g.dive.step);
                }
                for (k, f) in faults(&o).iter().enumerate() {
                    if g.dive.step.is_some() && f.0 > bad[k].0 {
                        bad[k] = (f.0, g.dive.step);
                    }
                    if each.last().is_none_or(|e| e.0 != g.dive.step) {
                        each.push((g.dive.step, [0.0; 5]));
                    }
                    let e = &mut each.last_mut().unwrap().1[k];
                    *e = e.max(f.0);
                }
            }
            println!("CADUTA {arm:?}: salto {leap:.2?}");
            each.iter().for_each(|e| println!("   {:?}: {:.3?}", e.0, e.1));
            all.push((arm, seen, bad, leap, g.dive.step));
        }
        for (arm, seen, bad, leap, end) in all {
            assert!(seen.len() == 6 && seen.last() == Some(&Some(Step::Land)) && end.is_none(), "{arm:?}: {seen:?}");
            assert!(bad.iter().all(|b| b.0 < 0.05) && leap.0 < 0.75, "{arm:?}: {bad:.3?} {leap:.2?}");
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
