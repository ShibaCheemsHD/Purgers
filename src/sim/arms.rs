//! Le armi di chi gioca: Caldaia, Punzone, Raschiatoio, e il colpo d'ala.
//!
//! Ognuna ha una regola sola. Caldaia: più spari più la pressione sale, e ricaricare la sfiata in avanti.
//! Punzone: il colpo passa da parte a parte. Raschiatoio: un colpo
//! leggero che si ripete finché si vuole; il destro spala, o schianta la lama dall'alto (`plow.rs`).
//! Corsa, scatto e carica pescano dallo stesso fiato.
use super::flayed::flat;
use super::pay::{Mod, Mods};
use super::plow::{Push, Slam};
use super::{Arm, BURST, DT, Ev, Input, Out, Shot, Snd, Target, Way, World, wrap};
use bevy::math::{Quat, Vec3, vec3};

/// Colpi in un serbatoio di Caldaia e in un tamburo di Punzone.
pub const TANK: u32 = 200;
pub const DRUM: u32 = 8;
/// Colpi di riserva con cui si parte in turno, e oltre i quali non se ne raccolgono altri.
pub const SPARE_TANK: u32 = TANK * 6;
pub const SPARE_DRUM: u32 = DRUM * 9;
/// Secondi per ricaricare.
pub const REFILL: f32 = 2.8;
pub const RELOAD: f32 = 2.5;
/// Secondi per mettere via un'arma e impugnare l'altra.
pub const SWAP: f32 = 0.56;
/// Da quando si può già usare: sta ancora finendo di salire.
pub const GRIP: f32 = 0.42;
/// Lo stesso per la mischia, che ha un tasto suo, e per l'aureola.
pub const SNATCH: f32 = 0.14;
/// Pressione che ogni colpo aggiunge, e che si perde al secondo dopo un po' che non si spara.
const PUMP: f32 = 0.045;
const LEAK: f32 = 0.22;
/// Secondi tra un colpo e l'altro della Caldaia, a freddo e in rosso: più spinge, più accelera.
const CADENCE: (f32, f32) = (0.115, 0.033);
/// Da questa pressione in su è in rosso: il colpo passa a chi sta dietro.
pub const RED: f32 = 0.7;
/// In rosso, quanti corpi passa dopo il primo.
pub const DEEP: usize = 6;
/// In rosso il getto è grosso come un pugno: butta giù anche le pulci che sfiora, entro questi metri.
const THICK: f32 = 0.5;
/// Il Punzone apre un corridoio: fin dove arriva, e quanto largo uccide e scaraventa.
const BORE: f32 = 45.0;
const BORE_WIDE: (f32, f32) = (1.1, 2.6);
/// Metri che il corridoio fa in un istante: chi è in fondo cade un attimo dopo.
const BORE_STEP: f32 = 3.0;

/// Il corridoio che il Punzone sta aprendo.
pub struct Bore {
    at: Vec3,
    dir: Vec3,
    left: f32,
    hit: Vec<u32>,
    /// Quanto largo uccide e scaraventa.
    wide: (f32, f32),
}

pub const PUNCH: Shot =
    Shot { way: Way::Pierce, radius: 0.32, wide: 0.42, power: 6.4, force: 9.0, pierce: 3.0, crack: 0.95, heat: 0.0 };
/// Lama del Raschiatoio: un colpo leggero, che conta perché ne arriva subito un altro.
pub const BLADE: Shot =
    Shot { way: Way::Cut, radius: 0.17, wide: 0.24, power: 2.7, force: 4.2, pierce: 1.5, crack: 0.6, heat: 0.0 };
/// Quanto forte la lama sposta uno scorticato, in metri al secondo.
const SHOVE: f32 = 8.5;

/// Un colpo di lama: quanto dura, quando taglia, quanto porta avanti chi cammina, in metri.
pub struct Beat {
    pub long: f32,
    pub edge: (f32, f32),
    pub stride: f32,
}
/// L'unico colpo del Raschiatoio: finito uno ne può partire un altro, senza fine.
pub const BLOW: Beat = Beat { long: 0.52, edge: (0.15, 0.31), stride: 0.25 };
/// Dopo questi secondi senza colpire la lama è tornata a riposo, e riparte da destra.
const REST: f32 = 0.7;
pub const REACH: f32 = 3.2;
pub const ARC: f32 = 1.25;
/// Fiato, da 0 a 1: quanto ne costano al secondo la corsa e la carica con la lama a terra, e quanto uno scatto.
const TROT: f32 = 0.09;
const PLOW: f32 = 0.42;
/// Il colpo dall'alto.
const HEAVE: f32 = 0.16;
pub const WING: f32 = 0.25;
/// Secondi senza sforzi prima che torni, e quanto ne torna al secondo.
const CATCH: f32 = 0.6;
const BREATH: f32 = 0.20;
/// Rimasto a secco non si corre finché non ne è tornato tanto così.
const WIND: f32 = 0.20;
/// Un clic destro dato un attimo prima di poter partire vale lo stesso.
const EAGER: f32 = 0.20;

/// Un colpo di Raschiatoio in corso.
#[derive(Clone, Default)]
pub struct Swing {
    pub t: f32,
    /// Da che lato parte: 1 da destra. Si alterna, così la lama va e viene.
    pub side: f32,
    /// Chi ha già preso la lama in questo colpo.
    hit: Vec<u32>,
}
impl Swing {
    pub fn beat(&self) -> &'static Beat {
        &BLOW
    }
    /// A che punto del taglio è la lama: 0 prima, 1 dopo.
    pub fn cut(&self) -> f32 {
        let (a, b) = self.beat().edge;
        ((self.t - a) / (b - a)).clamp(0.0, 1.0)
    }
}

/// Quanto è carica ogni cosa che ha in mano.
#[derive(Clone)]
pub struct Kit {
    pub tank: u32,
    pub drum: u32,
    /// Colpi di riserva. Con `endless` non calano: nel deposito e nel campo prova.
    pub spare_tank: u32,
    pub spare_drum: u32,
    pub endless: bool,
    /// Le modifiche montate alle armi.
    pub mods: Mods,
    /// Secondi che mancano alla fine della ricarica.
    pub reload: f32,
    /// Ricariche lasciate a metà cambiando arma, Caldaia e Punzone: si riprende da lì.
    half: [f32; 2],
    /// Pressione della Caldaia, 0..1.
    pub press: f32,
    pub swing: Option<Swing>,
    /// La lama a terra, col suo rotolo.
    pub push: Option<Push>,
    /// La lama alzata sopra la testa.
    pub slam: Option<Slam>,
    /// Da quanto tiene premuto il tasto d'attacco.
    pub(super) held: f32,
    /// Il destro era già premuto, e per quanto vale ancora la pressione.
    right: bool,
    pub(super) eager: f32,
    /// Da che lato è partito l'ultimo colpo.
    side: f32,
    /// Fiato, 0..1: corsa, colpo d'ala e carica. Secondi dall'ultimo sforzo, e se si è rimasti a secco.
    pub breath: f32,
    rest: f32,
    pub spent: bool,
    pub since_wing: f32,
    /// Il tasto dello scatto premuto un attimo prima vale lo stesso; e da quanto non c'è una schivata all'ultimo.
    pub(super) early: f32,
    pub since_clean: f32,
    /// Una pressione arrivata mentre il colpo di prima stava finendo.
    pub(super) tap: bool,
    /// Il grilletto a vuoto si è già sentito: aspetta che venga rilasciato.
    pub(super) dry: bool,
    /// Ciò che serve alle armi nuove.
    pub rack: super::rack::Rack,
    /// L'aureola: vedi `aureole.rs`.
    pub ring: super::aureole::Ring,
    /// Ciò che si porta: primaria, secondaria, corpo a corpo, classe dell'aureola.
    pub load: [Arm; 4],
}
impl Default for Kit {
    fn default() -> Kit {
        Kit {
            tank: TANK,
            drum: DRUM,
            spare_tank: SPARE_TANK,
            spare_drum: SPARE_DRUM,
            endless: true,
            mods: Mods::default(),
            reload: 0.0,
            half: [0.0; 2],
            press: 0.0,
            swing: None,
            push: None,
            slam: None,
            held: 0.0,
            right: false,
            eager: 0.0,
            side: -1.0,
            breath: 1.0,
            rest: 9.0,
            spent: false,
            since_wing: 9.0,
            early: 0.0,
            since_clean: 9.0,
            tap: false,
            dry: false,
            rack: Default::default(),
            ring: Default::default(),
            load: Arm::KIT,
        }
    }
}

impl Kit {
    /// Quanto manca alla ricarica che comincia: intera, o quel che restava di una interrotta. L'ultimo gesto si rifà sempre.
    fn resume(&mut self, k: usize, full: f32) -> f32 {
        match std::mem::take(&mut self.half[k]) {
            h if h > 0.0 => h.max(0.5),
            _ => full,
        }
    }

    /// Uno sforzo: toglie fiato, e per un attimo non ne torna.
    pub(super) fn toil(&mut self, much: f32) {
        (self.breath, self.rest) = ((self.breath - much).max(0.0), 0.0);
        self.spent |= self.breath <= 0.0;
    }
    /// Fiato che torna subito.
    pub(super) fn gift(&mut self, much: f32) {
        self.breath = (self.breath + much).min(1.0);
        self.spent = false;
    }
    pub(super) fn trot(&mut self) {
        self.toil(TROT * DT);
    }
    pub(super) fn plow(&mut self) {
        self.toil(PLOW * DT * if self.mods.has(Mod::Haft) { 0.5 } else { 1.0 });
    }
    pub(super) fn heave(&mut self) {
        self.toil(HEAVE * if self.mods.has(Mod::Haft) { 0.5 } else { 1.0 });
    }
    pub(super) fn breathe(&mut self) {
        self.since_clean += DT;
        self.rest += DT;
        if self.rest > CATCH {
            self.breath = (self.breath + BREATH * DT).min(1.0);
        }
        self.spent &= self.breath < WIND;
    }
    /// Colpi di riserva per quest'arma. Il Raschiatoio e le armi da banco non ne usano.
    pub fn spare(&self, arm: Arm) -> u32 {
        match arm {
            _ if self.endless => u32::MAX,
            Arm::Boiler => self.spare_tank,
            Arm::Punch => self.spare_drum,
            _ => arm.nth().map_or(u32::MAX, |k| self.rack.spare[k]),
        }
    }
    /// Quanti colpi di riserva ci stanno: Caldaia, Punzone.
    pub fn most(&self) -> (u32, u32) {
        let more = |n: u32, m: Mod| if self.mods.has(m) { n * 3 / 2 } else { n };
        (more(SPARE_TANK, Mod::Reserve), more(SPARE_DRUM, Mod::Shells))
    }
    /// Raccoglie colpi fin dove ci stanno; dice quanti ne ha presi.
    pub fn stock(&mut self, tank: u32, drum: u32) -> (u32, u32) {
        let (x, y) = self.most();
        let (a, b) = (tank.min(x.saturating_sub(self.spare_tank)), drum.min(y.saturating_sub(self.spare_drum)));
        (self.spare_tank, self.spare_drum) = (self.spare_tank + a, self.spare_drum + b);
        (a, b)
    }
    /// Riempie dalla scorta: i colpi rimasti nell'arma non vanno persi.
    fn refill(&mut self, arm: Arm) {
        let endless = self.endless;
        let (now, most, spare) = match arm {
            Arm::Boiler => (&mut self.tank, TANK, &mut self.spare_tank),
            _ => (&mut self.drum, DRUM, &mut self.spare_drum),
        };
        let n = if endless { most - *now } else { (most - *now).min(*spare) };
        *now += n;
        if !endless {
            *spare -= n;
        }
    }
    /// Sta ricaricando: chi aspetta il momento lo nota.
    pub fn busy(&self) -> bool {
        self.reload > 0.0
    }
    /// Un colpo in meno, e nella Caldaia la pressione che sale.
    pub(super) fn spend(&mut self, arm: Arm) {
        match arm {
            Arm::Boiler => {
                self.tank -= 1;
                self.press = (self.press + PUMP * if self.mods.has(Mod::Pressure) { 1.6 } else { 1.0 }).min(1.0);
            }
            Arm::Punch => self.drum -= 1,
            _ => {}
        }
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Fin dove arriva lo sfiato. In rosso diventa una cannonata.
pub fn reach(q: f32) -> f32 {
    2.8 + 3.0 * q + if q > RED { 3.6 } else { 0.0 }
}
/// Lo sfiato in rosso prende anche chi sta di fianco e alle spalle, entro questi metri.
const ROUND: f32 = 3.8;
/// Secondi fino al prossimo colpo della Caldaia.
pub fn cadence(q: f32) -> f32 {
    mix(CADENCE.0, CADENCE.1, q)
}
/// Il colpo della Caldaia secondo la pressione. In rosso spinge oltre 3: chi muore così scoppia.
pub fn steam(q: f32) -> Shot {
    Shot {
        radius: mix(0.14, 0.22, q),
        wide: mix(0.18, 0.27, q),
        power: mix(2.0, 4.8, q),
        force: mix(1.6, 3.6, q),
        pierce: mix(1.0, 2.0, q),
        crack: mix(0.34, 0.60, q),
        ..BURST
    }
}

impl World {
    /// Ciò che passa da solo: pressione che cala, ricarica, colpo di lama in corso. Vero se l'arma è occupata.
    pub(super) fn handle(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let p = &mut self.players[i];
        if inp.arm != p.held {
            // cambiare arma interrompe tutto, ma la ricarica resta al punto in cui era
            match p.held {
                Arm::Boiler => p.kit.half[0] = if p.kit.reload > 0.0 { p.kit.reload } else { p.kit.half[0] },
                Arm::Punch => p.kit.half[1] = if p.kit.reload > 0.0 { p.kit.reload } else { p.kit.half[1] },
                _ => {}
            }
            (p.kit.reload, p.kit.swing, p.kit.push, p.kit.slam) = (0.0, None, None, None);
            p.kit.rack.stow();
            p.kit.ring.stow();
            p.held = inp.arm;
            // la lama e l'aureola escono al volo: si chiamano nel mezzo di tutto
            p.cd = p.cd.max(if inp.arm.melee() || inp.arm.ring() { SNATCH } else { GRIP });
        }
        if inp.arm.ring() {
            return self.encircle(i, inp, out);
        }
        if inp.arm.feed().is_some() {
            return self.wield(i, inp, out);
        }
        let k = &mut p.kit;
        // chi torna a sparare ricomincia la ricarica da capo
        match inp.arm {
            Arm::Boiler if p.since_shot < DT * 1.5 => k.half[0] = 0.0,
            Arm::Punch if p.since_shot < DT * 1.5 => k.half[1] = 0.0,
            _ => {}
        }
        if p.since_shot > 0.7 || inp.arm != Arm::Boiler {
            k.press = (k.press - LEAK * DT).max(0.0);
        }
        if k.reload > 0.0 {
            k.reload -= DT;
            if k.reload <= 0.0 {
                k.refill(inp.arm);
                out.ev.push(Ev::Sound(Snd::Latch, p.pos + Vec3::Y, 1.0));
            }
            return true;
        }
        let spare = k.spare(inp.arm);
        let empty = match inp.arm {
            Arm::Boiler => k.tank == 0,
            Arm::Punch => k.drum == 0,
            _ => false,
        };
        if empty && spare == 0 {
            // a secco: scatta a vuoto. La pressione rimasta si può ancora sfiatare
            if inp.reload && inp.arm == Arm::Boiler && k.press > 0.1 {
                let q = std::mem::take(&mut k.press);
                self.vent(i, q, out);
            } else if inp.fire && !k.dry {
                out.ev.push(Ev::Dry);
                out.ev.push(Ev::Sound(Snd::Metal, p.pos + Vec3::Y, 0.35));
            }
            self.players[i].kit.dry = inp.fire;
            return true;
        }
        match inp.arm {
            Arm::Boiler if k.tank == 0 || inp.reload && (k.tank < TANK && spare > 0 || k.press > 0.1) => {
                let q = std::mem::take(&mut k.press);
                k.reload = k.resume(0, REFILL);
                self.vent(i, q, out);
                true
            }
            Arm::Punch if k.drum == 0 || inp.reload && k.drum < DRUM && spare > 0 => {
                k.reload = k.resume(1, RELOAD);
                out.ev.push(Ev::Sound(Snd::Drum, p.pos + Vec3::Y, 1.0));
                true
            }
            Arm::Scraper => {
                self.scrape(i, inp, out);
                true
            }
            _ => false,
        }
    }

    /// Lo sfiato: una vampata di vapore a cono. Più pressione c'era, più va lontano e più spinge.
    fn vent(&mut self, i: usize, q: f32, out: &mut Out) {
        let p = &self.players[i];
        let (from, ahead) = (p.pos, Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z);
        let far = reach(q);
        out.ev.push(Ev::Steam { player: i, power: q });
        out.ev.push(Ev::Sound(Snd::Steam, from + Vec3::Y, 0.6 + 0.6 * q));
        // quanto prende chi sta in quel punto: 0 fuori dal cono
        let feel = |c: Vec3| {
            let d = flat(c - from);
            let l = d.length();
            // in rosso esplode anche tutt'attorno: è la via d'uscita quando si è circondati
            let round = if q > RED { ROUND } else { 0.0 };
            let wide = if l < round {
                -1.1
            } else if l < 1.2 {
                -0.2
            } else {
                0.62
            };
            if l > far || c.y > from.y + 2.6 || d.normalize_or(ahead).dot(ahead) < wide {
                0.0
            } else {
                1.0 - 0.55 * l / far
            }
        };
        let away = |c: Vec3| flat(c - from).normalize_or(ahead);
        self.prick(|c| (feel(c) > 0.0).then(|| (0.4 + q, away(c))), out);
        for f in &mut self.fleas {
            let k = feel(f.center());
            if k > 0.0 && q > RED {
                f.die(away(f.pos), 2.0, &mut self.rng, out);
            } else if k > 0.0 && !f.held() {
                f.toss(away(f.pos) * (4.0 + 6.0 * q) * k + Vec3::Y * (2.5 + 2.0 * q), &mut self.rng);
            }
        }
        for f in &mut self.pack {
            let k = feel(f.center());
            if k > 0.0 && q > 0.55 {
                let (c, o) = (f.center(), from + Vec3::Y);
                let d = (c - o).normalize_or(ahead);
                if q > RED
                    && let Some((t, bit, ..)) = f.raycast(o, d, far + 1.0)
                {
                    // cotto da vicino, scottato da lontano
                    let shot = Shot { radius: 0.36, wide: 0.42, power: 3.0 + 6.0 * k, ..steam(1.0) };
                    f.damage(bit, o + d * t, d, &shot, &mut self.rng, out);
                }
                f.toss(away(f.pos) * (3.0 + 5.0 * q) * k + Vec3::Y * (2.0 + 2.2 * q), &mut self.rng, out);
            } else if k > 0.0 {
                f.shove(away(f.pos) * (4.0 + 7.0 * q) * k);
            }
        }
        for h in &mut self.hoard {
            let k = feel(h.center());
            if k > 0.0 {
                h.shove(away(h.pos) * (1.0 + 3.0 * q) * k);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let k = feel(b.center_of_mass());
            if k > 0.0 {
                let push = (away(b.center_of_mass()) + Vec3::Y * 0.35) * (3.0 + 5.0 * q) * k;
                b.apply_impulse(push * b.mass().min(120.0), true);
            }
        }
        let got = self.scour(from, far, ahead, 5.0, |c| feel(c) * (0.7 + 0.6 * q), out);
        self.reward(got.shut);
    }

    fn scrape(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        let k = &mut p.kit;
        // una pressione a colpo quasi finito vale per il prossimo; prima no, o la lama andrebbe avanti da sola
        k.tap |= inp.fire && k.held <= 0.0 && k.swing.as_ref().is_none_or(|s| s.t > BLOW.edge.1);
        k.held = if inp.fire { k.held + DT } else { 0.0 };
        // in aria la pressione aspetta: si parte appena si tocca terra
        if p.grounded {
            k.eager -= DT;
        }
        if !std::mem::replace(&mut k.right, inp.heavy) && inp.heavy {
            k.eager = EAGER;
        }
        if k.push.is_some() {
            return self.push(i, inp, out);
        }
        if k.slam.is_some() {
            return self.heft_blade(i, inp, out);
        }
        // il destro tronca il colpo in corso
        if k.eager > 0.0 && p.grounded && !k.spent {
            (k.swing, k.tap, k.eager) = (None, false, 0.0);
            k.slam = Some(Slam::default());
            out.ev.push(Ev::Sound(Snd::Whoosh, p.pos + Vec3::Y * 1.4, 0.7));
            return;
        }
        let Some(s) = &mut k.swing else {
            if (k.tap || inp.fire) && p.cd <= 0.0 {
                k.tap = false;
                k.side = if p.since_shot > REST { 1.0 } else { -k.side };
                k.swing = Some(Swing { side: k.side, ..Default::default() });
                p.since_shot = 0.0;
                out.ev.push(Ev::Sound(Snd::Whoosh, p.pos + Vec3::Y * 1.1, 1.0));
            }
            return;
        };
        let was = s.t;
        s.t += DT;
        let (t, side) = (s.t, s.side);
        if t >= BLOW.long {
            k.swing = None;
            return;
        }
        // chi va avanti ci mette anche il passo, a meno che ci sia già qualcuno addosso; da fermi si resta fermi
        if t < BLOW.edge.1 && inp.mv.y > 0.1 && p.grounded {
            let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
            let pos = p.pos;
            let close = |c: Vec3, r: f32| flat(c - pos).length() < r && flat(c - pos).dot(ahead) > 0.0;
            if !self.pack.iter().any(|f| close(f.center(), 1.5)) && !self.hoard.iter().any(|h| close(h.center(), 2.2)) {
                let v = &mut self.players[i].vel;
                *v += ahead * (BLOW.stride / BLOW.edge.1 - v.dot(ahead)).max(0.0);
            }
        }
        // da che angolo a che angolo è passata la lama in questo istante
        let at = |t: f32| {
            let u = ((t - BLOW.edge.0) / (BLOW.edge.1 - BLOW.edge.0)).clamp(0.0, 1.0);
            side * ARC * (1.0 - 2.0 * u)
        };
        let (a, b) = (at(was), at(t));
        if a != b {
            let mut hit = std::mem::take(&mut self.players[i].kit.swing.as_mut().unwrap().hit);
            self.slice(i, inp, a.min(b), a.max(b), &mut hit, out);
            if let Some(s) = &mut self.players[i].kit.swing {
                s.hit = hit;
            }
        }
    }

    /// Il tratto di arco tra due angoli (positivo a destra) taglia ciò che incontra, una volta per colpo.
    fn slice(&mut self, i: usize, inp: &Input, lo: f32, hi: f32, done: &mut Vec<u32>, out: &mut Out) {
        let p = &self.players[i];
        let (pos, yaw) = (p.pos, p.yaw);
        let blade = Shot { power: BLADE.power * if p.kit.mods.has(Mod::Teeth) { 1.5 } else { 1.0 }, ..BLADE };
        let o = pos + Vec3::Y * 1.05;
        let dir_of = |a: f32| Quat::from_rotation_y(yaw - a) * Vec3::NEG_Z;
        // chi è addosso viene preso comunque
        let passes = |c: Vec3, r: f32| {
            let d = flat(c - pos);
            let l = d.length();
            let a = wrap(yaw - (-d.x).atan2(-d.z));
            let slack = if l < 0.9 { 0.5 } else { 0.0 };
            l < REACH + r && a >= lo - slack && a <= hi + slack
        };
        // si taglia dove si guarda: in basso le zampe, in alto il corpo
        let high = |l: f32| (pos.y + 1.55 + inp.pitch.tan() * l).clamp(pos.y + 0.12, pos.y + 2.2);
        let across = dir_of((lo + hi) * 0.5 + if lo + hi > 0.0 { 0.0 } else { 0.001 });
        let sweep = across.cross(Vec3::Y) * -p.kit.swing.as_ref().map_or(1.0, |s| s.side);
        let push = (across * 0.7 + sweep * 0.7).normalize();
        // chi viene preso va dalla parte in cui gira la lama
        let fling = (across * 0.35 + sweep * 0.94).normalize();

        // spighe e steli sotto la lama
        let (from, mid) = (bevy::math::vec2(pos.x, pos.z), dir_of((lo + hi) * 0.5));
        let wedge = |p: bevy::math::Vec2| {
            let d = p - from;
            let a = wrap(yaw - (-d.x).atan2(-d.y));
            a >= lo - 0.1 && a <= hi + 0.1
        };
        self.cut_grass(pos, REACH, mid * 0.4 + sweep + Vec3::Y * 0.4, 3.0, wedge, out);

        self.ascend(|c, r| passes(c, r) && (c.y - pos.y).abs() < 2.6 + r, out);
        // l'otre passa basso apposta: la lama ci arriva
        self.prick(|c| (passes(c, 0.35) && c.y < pos.y + 2.9).then_some((1.0, fling)), out);
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            if passes(f.center(), 0.2) && f.center().y < pos.y + 2.4 && !done.contains(&f.id) {
                done.push(f.id);
                out.ev.push(Ev::Cut(f.center()));
                f.cleave(fling * 5.5, &mut self.rng, out);
                self.touch(self.fleas[k].id);
            }
        }
        for k in 0..self.pack.len() {
            let f = &self.pack[k];
            let c = f.center();
            if !passes(c, 0.55) || c.y > pos.y + 2.6 || done.contains(&f.id) {
                continue;
            }
            done.push(f.id);
            self.touch(self.pack[k].id);
            let l = flat(c - pos).length();
            let y = high(l).min(c.y + 0.16).max(c.y - 1.2);
            let side = flat(c - pos).normalize_or(across).cross(Vec3::Y);
            self.pack[k].swat(vec3(c.x, y, c.z) - across * 0.4, fling * SHOVE, out);
            let mut any = false;
            for s in [0.0, -0.36, 0.36] {
                let to = vec3(c.x, y, c.z) + side * s;
                let d = (to - o).normalize_or(across);
                let f = &mut self.pack[k];
                if let Some((t, b, _, m)) = f.raycast(o, d, REACH + 0.9) {
                    let at = o + d * t;
                    if !any {
                        out.ev.push(Ev::Sound(super::knock(m, false), at, 1.0));
                        out.ev.push(Ev::Cut(at));
                    }
                    // la botta è una sola: i lati della lama tagliano e basta
                    let edge = if any { Shot { force: 0.6, ..blade } } else { blade };
                    any = true;
                    f.damage(b, at, fling, &edge, &mut self.rng, out);
                }
            }
        }
        for k in 0..self.hoard.len() {
            let h = &self.hoard[k];
            if !passes(h.center(), 1.0) || done.contains(&(u32::MAX - 5000 - k as u32)) {
                continue;
            }
            done.push(u32::MAX - 5000 - k as u32);
            let to = h.center();
            let side = flat(to - pos).normalize_or(across).cross(Vec3::Y);
            for s in [-0.5, 0.0, 0.5] {
                let to = vec3(to.x, high(flat(to - pos).length()).min(to.y + 0.8).max(to.y - 1.2), to.z) + side * s;
                let d = (to - o).normalize_or(across);
                if let Some((t, b, _, m)) = self.hoard[k].raycast(o, d, REACH + 0.6) {
                    let at = o + d * t;
                    out.ev.push(Ev::Cut(at));
                    out.ev.push(Ev::Sound(super::knock(m, false), at, 0.8));
                    self.hoard[k].damage(b, at, fling, &blade, &mut self.rng, out);
                }
            }
        }
        // il resto lo trova un raggio per volta: gole, portali, muri, macerie
        let d = (across * 2.0 + Vec3::Y * (high(2.0) - o.y)).normalize_or(across);
        let (t, target, n, m) = self.raycast(o, d, REACH);
        let key = |t: &Target| match t {
            Target::Portal(k) => Some((u32::MAX - 400 - *k as u32, 2)),
            Target::Throat(.., id) => Some((*id, 2)),
            Target::Prop(k) => Some((u32::MAX - 1000 - *k as u32, 3)),
            Target::Chunk(k) => Some((self.chunks[*k].body.id, 1)),
            _ => None,
        };
        if let Some((id, _)) = key(&target).filter(|(id, most)| done.iter().filter(|x| *x == id).count() < *most) {
            done.push(id);
            let at = o + d * t;
            out.ev.push(Ev::Cut(at));
            self.land(target, at, (d + push * 0.5).normalize(), n, m, &blade, out);
        }
        // la lama passa rasoterra e si porta via lo sporco
        let clean = |c: Vec3| {
            let l = flat(c - pos).length();
            if l < 0.7 || passes(c, 0.0) { 0.85 } else { 0.0 }
        };
        let got = self.scour(pos, REACH, push, 4.0, clean, out);
        self.reward(got.shut);
    }

    /// Il colpo passa da parte a parte e prosegue: `most` cose in fila, i muri lo indeboliscono molto più dei corpi.
    /// Restituisce fin dove è arrivato e chi ha già preso.
    pub(super) fn through(
        &mut self,
        first: Target,
        at: Vec3,
        dir: Vec3,
        shot: &Shot,
        most: usize,
        out: &mut Out,
    ) -> (Vec3, Vec<u32>) {
        let (mut last, mut o, mut left) = (first, at, *shot);
        let (mut walls, mut hit) = (0, vec![]);
        for n in 0..=most {
            match last {
                Target::Flayed(k, _) => hit.push(self.pack[k].id),
                Target::Flea(k, _) => hit.push(self.fleas[k].id),
                _ => {}
            }
            // quanto è spesso ciò che ha appena bucato, e quanto lo rallenta
            let (deep, slow) = match last {
                Target::Flayed(..) => (1.1, 0.92),
                Target::Flea(..) => (0.4, 1.0),
                Target::Chunk(_) => (0.5, 0.8),
                Target::Prop(_) => (0.35, 0.8),
                _ => return (o, hit),
            };
            walls += matches!(last, Target::Prop(_)) as usize;
            if n == most || walls > 3 {
                return (o, hit);
            }
            let from = o + dir * deep;
            left.power *= slow;
            left.force *= slow;
            let (t, target, n, m) = self.raycast(from, dir, (BORE - from.distance(at)).max(0.1));
            if matches!(target, Target::Nothing) {
                return (at + dir * BORE, hit);
            }
            // dentro lo stesso muro: è troppo spesso, si ferma
            if target == last && t < 0.05 {
                return (o, hit);
            }
            o = from + dir * t;
            out.ev.push(Ev::Sparks(o, -dir));
            self.land(target, o, dir, n, m, &left, out);
            last = target;
        }
        (o, hit)
    }

    /// Il colpo in rosso butta giù le pulci che sfiora lungo la strada.
    pub(super) fn graze(&mut self, from: Vec3, to: Vec3, out: &mut Out) {
        let (len, dir) = ((to - from).length(), (to - from).normalize_or(Vec3::NEG_Z));
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            let d = f.center() - from;
            let l = d.dot(dir);
            let side = d - dir * l;
            if f.alive && l > 0.0 && l < len + 0.3 && side.length() < THICK {
                f.die((dir + side * 0.6).normalize(), 3.0, &mut self.rng, out);
                self.touch(self.fleas[k].id);
            }
        }
    }

    /// Il Punzone porta con sé tutto ciò che sfiora, da `from` a `to`.
    pub(super) fn bore(&mut self, i: usize, from: Vec3, to: Vec3, hit: Vec<u32>) {
        let d = to - from;
        let k = if self.players[i].kit.mods.has(Mod::Bore) { 1.4 } else { 1.0 };
        let wide = (BORE_WIDE.0 * k, BORE_WIDE.1 * k);
        self.bores.push(Bore { at: from, dir: d.normalize_or(Vec3::NEG_Z), left: d.length(), hit, wide });
    }

    pub(super) fn run_bores(&mut self, out: &mut Out) {
        let mut bores = std::mem::take(&mut self.bores);
        for b in &mut bores {
            let (a, step, dir) = (b.at, b.left.min(BORE_STEP), b.dir);
            (b.at, b.left) = (a + dir * step, b.left - step);
            out.ev.push(Ev::Bore { from: a, to: b.at });
            // quanto uno è lontano dall'asse, e da che parte: solo chi sta in questo tratto
            let off = |c: Vec3| {
                let l = (c - a).dot(dir);
                let side = c - a - dir * l;
                (l > -0.5 && l <= step).then(|| (side.length(), flat(side).normalize_or(dir.cross(Vec3::Y))))
            };
            self.prick(|c| off(c).filter(|o| o.0 < b.wide.1).map(|_| (1.0, dir)), out);
            for k in 0..self.fleas.len() {
                let f = &mut self.fleas[k];
                let Some((far, side)) = off(f.center()).filter(|_| f.alive) else { continue };
                if far < b.wide.0 {
                    f.die((dir + side * 0.5).normalize(), 3.4, &mut self.rng, out);
                    self.touch(self.fleas[k].id);
                } else if far < b.wide.1 && !f.held() {
                    f.toss(side * 7.0 + dir * 3.0 + Vec3::Y * 3.5, &mut self.rng);
                }
            }
            for k in 0..self.pack.len() {
                let f = &mut self.pack[k];
                let c = f.center();
                let Some((far, side)) = off(c).filter(|_| f.alive && !b.hit.contains(&f.id)) else { continue };
                if far > b.wide.1 {
                    continue;
                }
                b.hit.push(f.id);
                f.shove(side * 6.0 + dir * 2.0);
                if far < b.wide.0 {
                    let o = a + dir * (c - a).dot(dir);
                    let d = (c - o).normalize_or(dir);
                    if let Some((t, bit, ..)) = f.raycast(o - d * 0.6, d, 2.4) {
                        let shot = Shot { power: PUNCH.power * 0.85, ..PUNCH };
                        f.damage(bit, o + d * (t - 0.6), dir, &shot, &mut self.rng, out);
                        self.touch(self.pack[k].id);
                    }
                }
            }
        }
        bores.retain(|b| b.left > 0.0);
        self.bores = bores;
    }
}
