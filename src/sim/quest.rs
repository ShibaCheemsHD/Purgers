//! L'obiettivo principale di una zona: il Grembo da purificare, un faro da riaccendere e difendere, o le anime chiuse
//! nelle gabbie. Fatto quello il turno è compiuto; il resto è paga in più.
//!
//! Quale tocca lo dice il seme della zona, senza che la pianta cambi. Qui sta anche quanto è dura una zona.
use super::bastion;
use super::mind::Mind;
use super::model::{add, both, bx, cap, disc};
use super::nest::Kind;
use super::outpost::Spot;
use super::shift::{Shift, Zone};
use super::voxel::{Grid, hash3, mat};
use super::war::{Ambush, Mission, Work};
use super::{DT, Ev, Mode, Out, Snd, World};
use super::gloom::depth;
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Goal {
    /// Purificare il nido più grande.
    Purge,
    /// Riaccendere un faro, e restarci finché non arde da solo.
    Hold,
    /// Aprire le gabbie delle anime.
    Souls,
    /// Far saltare una struttura prima che finisca di crescere.
    Raze,
    /// Lo stesso, ma di corsa: poi la zona si sveglia e bisogna andarsene.
    Raid,
    /// Tre cariche da piazzare e tenere finché non sono innescate.
    Plant,
    /// Due nidi qualsiasi, prima che le gole si riaprano.
    Close,
    /// Finali: la carica in fondo al Grembo, la campana, radere tutto al suolo, la creatura.
    Mother,
    Belfry,
    Ashes,
    Hunt,
}
impl Goal {
    /// Quale tocca a un seme, per le zone fuori dalla guerra: a caso, ma sempre lo stesso.
    pub fn of(seed: u32) -> Goal {
        Goal::ALL[(hash3(IVec3::new(seed as i32 & 0xffff, (seed >> 16) as i32, 77), 4242) * 2.999) as usize]
    }
    pub const ALL: [Goal; 11] =
        [Goal::Purge, Goal::Hold, Goal::Souls, Goal::Raze, Goal::Raid, Goal::Plant, Goal::Close, Goal::Mother, Goal::Belfry, Goal::Ashes, Goal::Hunt];
    /// Il titolo, e che cosa c'è da fare.
    pub fn name(self) -> &'static str {
        match self {
            Goal::Purge => "Break the Womb",
            Goal::Hold => "Hold the Beacon",
            Goal::Souls => "Free the Souls",
            Goal::Raze => "Bring It Down",
            Goal::Raid => "Hit and Run",
            Goal::Plant => "Plant the Charges",
            Goal::Close => "Close the Nests",
            Goal::Mother => "The Mother Nest",
            Goal::Belfry => "All of Them",
            Goal::Ashes => "Raze It All",
            Goal::Hunt => "The First Draft",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Goal::Purge => "Break into the biggest nest and close every throat. Once it is open, the breach will not last.",
            Goal::Hold => "Relight the beacon and defend it until it burns on its own. If they overrun it, the position falls.",
            Goal::Souls => "Three cages. Open them and keep the demons off each soul until it is out. Lose two and it is over.",
            Goal::Raze => "Blow up what they are building before it is finished.",
            Goal::Raid => "Blow up their work, then run for the lift before the whole zone wakes.",
            Goal::Plant => "Three charges. Keep the demons off each one until it is armed. Lose two and it is over.",
            Goal::Close => "Purge any two nests before their throats open again.",
            Goal::Mother => "Carry the charge to the bottom of the biggest nest, plant it, and get out before it blows.",
            Goal::Belfry => "Ring the bell and hold it until the choir ends. All of them are coming.",
            Goal::Ashes => "Everything they built must burn. Your miracles come back at once: use them.",
            Goal::Hunt => "Get inside the giant and destroy its core before it walks away.",
        }
    }
    /// Come si chiama la barra che dice quanto si è vicini a perdere, e che cosa si dice quando è piena.
    pub fn doom(self) -> (&'static str, &'static str) {
        match self {
            Goal::Purge => ("The breach is closing", "The breach has closed"),
            Goal::Hold | Goal::Belfry => ("The position is falling", "The position has fallen"),
            Goal::Souls => ("Souls lost", "Too many souls lost"),
            Goal::Raze => ("It is almost grown", "It has finished growing"),
            Goal::Raid => ("The zone is waking", "The whole zone is awake"),
            Goal::Plant => ("Charges lost", "Too many charges lost"),
            Goal::Close => ("The throats are opening again", "The throats are open again"),
            Goal::Mother => ("The charge is about to blow", ""),
            Goal::Ashes => ("The Heart is healing", "The Heart has healed"),
            Goal::Hunt => ("The giant is leaving", "The giant has walked away"),
        }
    }
    /// Il nome di un posto dell'obiettivo; che cosa ci si fa col tasto, e che cosa succede dopo.
    pub fn post(self) -> &'static str {
        match self {
            Goal::Hold => "Beacon",
            Goal::Belfry => "Bell",
            Goal::Plant => "Charge site",
            Goal::Mother => "The bottom of the nest",
            Goal::Raze | Goal::Raid | Goal::Ashes => "Demon work",
            _ => "Caged soul",
        }
    }
    pub fn verb(self) -> (&'static str, &'static str) {
        match self {
            Goal::Hold => ("Light the beacon", "Every one of them will see it. Do not let them take it"),
            Goal::Belfry => ("Ring the bell", "All of them will hear it. Do not let them take it"),
            Goal::Plant => ("Plant the charge", "Keep them off it until it is armed"),
            Goal::Mother => ("Plant the charge", "Then run: you have little time to get out"),
            Goal::Raze => ("Plant the charge", "Stay close until it goes off"),
            Goal::Raid => ("Plant the charge", "It wakes everyone. Then run for the lift"),
            _ => ("Break the cage", "Keep them off the soul until it is out"),
        }
    }
    /// Il lavoro si fa a un posto da raggiungere?
    pub fn placed(self) -> bool {
        !matches!(self, Goal::Purge | Goal::Close | Goal::Hunt)
    }
    pub fn rule(self) -> Rule {
        let r = Rule { many: 1, long: 20.0, far: 12.0, wave: (7.0, 6, 22), crowd: 90, limit: 0.0, spare: 0 };
        match self {
            Goal::Purge => Rule { many: 0, limit: 540.0, ..r },
            Goal::Hold => Rule { long: BURN, far: BEACON, ..r },
            Goal::Souls => Rule { many: SOULS, long: RISE, far: CAGE, spare: 1, ..r },
            Goal::Raze => Rule { long: 30.0, far: 18.0, limit: 780.0, ..r },
            Goal::Raid => Rule { long: 10.0, far: 18.0, limit: 170.0, wave: (5.5, 6, 22), ..r },
            Goal::Plant => Rule { many: 3, long: 20.0, spare: 1, ..r },
            Goal::Close => Rule { many: 0, limit: 420.0, ..r },
            Goal::Mother => Rule { long: 60.0, far: 1e9, wave: (6.0, 5, 20), ..r },
            Goal::Belfry => Rule { long: 170.0, far: BEACON, wave: (6.0, 8, 28), crowd: 125, ..r },
            Goal::Ashes => Rule { many: 6, limit: 720.0, ..r },
            Goal::Hunt => Rule { many: 0, limit: 1500.0, ..r },
        }
    }
}
/// I numeri di un obiettivo, tutti qui: si tarano giocando.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Quanti posti, quanti secondi ci vuole a ognuno, e quanto ci si può allontanare.
    pub many: usize,
    pub long: f32,
    pub far: f32,
    /// Chi arriva mentre si resta: ogni quanti secondi, quanti grossi e piccoli, e quanti vivi al massimo.
    wave: (f32, usize, usize),
    crowd: usize,
    /// Secondi prima che sia tardi; quando partono lo dice l'obiettivo.
    pub limit: f32,
    /// Quanti posti si possono perdere.
    pub spare: usize,
}
/// Che missione è: la decide la guerra. Fuori da lì (prove, campo prova) valgono questi valori di partenza.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Brief {
    pub goal: Goal,
    pub spares: u32,
    /// Quanti demoni in più o in meno ci sono in quella zona.
    pub crowd: f32,
    /// Le strutture in piedi, un bit ciascuna; che cosa hanno preparato i demoni; gli aiuti per la battaglia finale.
    pub works: u8,
    pub ambush: Option<Ambush>,
    pub helps: u8,
    /// Quale struttura c'è da abbattere.
    pub work: Option<Work>,
}
impl Brief {
    pub fn plain(goal: Goal) -> Brief {
        Brief { goal, spares: super::shift::SPARES, crowd: 1.0, works: 0, ambush: None, helps: 0, work: None }
    }
    pub fn has(&self, w: Work) -> bool {
        self.works & 1 << w as u8 != 0
    }
    pub fn helped(&self, m: Mission) -> bool {
        self.helps & 1 << m as u8 != 0
    }
}
/// Quante anime, quanto tempo resta aperta una gabbia prima che l'anima salga, e quanto ci mette il faro.
pub const SOULS: usize = 3;
pub const RISE: f32 = 18.0;
pub const BURN: f32 = 90.0;
/// Quanto vicino bisogna restare: alla gabbia, al faro. Più lontano il tempo si ferma.
pub const CAGE: f32 = 12.0;
pub const BEACON: f32 = 24.0;
/// Da che distanza si usa: le strutture sono larghe.
const REACH: f32 = 3.2;
const WIDE: f32 = 7.5;
/// La posizione sotto attacco: quanti nemici addosso contano al massimo, e in quanti secondi cade con tutti quelli sopra;
/// in quanti cade se la si abbandona, e in quanti si riprende se è libera.
const FALLS: (f32, f32, f32, f32) = (14.0, 62.0, 26.0, 45.0);
/// Lo stesso per un'anima o una carica: chi conta sta entro questi metri.
const SNUFF: (f32, f32, f32, f32, f32) = (5.5, 7.0, 13.0, 22.0, 18.0);
/// Quanto indietro torna il tempo per ogni gola chiusa: chi avanza non viene punito.
const GAIN: f32 = 0.10;
/// Fallita la missione, secondi prima che si venga tirati su.
const GIVE_UP: f32 = 6.0;
/// Una struttura da radere è a terra quando le resta meno di questa parte.
const RUIN: f32 = 0.90;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Shut,
    /// In corso, da quanti secondi.
    Busy(f32),
    Done,
    /// I demoni se la sono presa.
    Lost,
}
/// Un posto dell'obiettivo: il faro, una gabbia, una struttura.
pub struct Post {
    pub at: Vec3,
    yaw: f32,
    pub state: State,
    /// Quanto regge ancora, da 1 a 0.
    pub life: f32,
    pub(super) prop: Option<u32>,
    /// Quanti cubetti aveva da intera.
    whole: usize,
    /// Quanto l'hanno già scossa gli scoppi, 0..1.
    pub(super) shaken: f32,
    /// Secondi alla prossima ondata.
    next: f32,
    pub work: Option<Work>,
}
impl Post {
    pub fn over(&self) -> bool {
        matches!(self.state, State::Done | State::Lost)
    }
}
pub struct Quest {
    pub goal: Goal,
    pub posts: Vec<Post>,
    pub done: bool,
    /// Quanto si è vicini a perdere, 0..1. Si vede sempre.
    pub doom: f32,
    warned: bool,
    /// Persa: secondi che mancano a essere tirati su.
    pub lost: Option<f32>,
    /// Gole ancora vive all'ultimo sguardo.
    throats: usize,
    /// L'imboscata deve ancora scattare.
    trap: Option<Ambush>,
}
impl Quest {
    pub fn count(&self) -> usize {
        self.posts.iter().filter(|p| p.state == State::Done).count()
    }
    /// Quello in corso: dove, quanto manca, quanto dura in tutto, e quanto lontano si può andare.
    pub fn busy(&self) -> Option<(Vec3, f32, f32, f32)> {
        let r = self.goal.rule();
        self.posts.iter().find_map(|p| if let State::Busy(t) = p.state { Some((p.at, r.long - t, r.long, r.far)) } else { None })
    }
    /// Quanto regge il posto in corso.
    pub fn life(&self) -> Option<f32> {
        self.posts.iter().find(|p| matches!(p.state, State::Busy(_))).map(|p| p.life)
    }
}

// ----------------------------------------------------------------------- quanto è dura

/// I livelli che si possono scegliere: nome, e quanto rende di più la paga.
pub const RANKS: [(&str, f32); 5] = [("Dusting", 0.7), ("Scrubbing", 0.85), ("Purging", 1.0), ("Scouring", 1.4), ("Damnation", 1.9)];
/// Quanti nemici in più o in meno, all'arrivo; e quanti se ne aggiungono dopo venti minuti.
fn heat(rank: u32) -> f32 {
    match rank {
        0 | 1 => 0.6,
        2 => 0.8,
        3 => 1.0,
        4 => 1.25,
        n => (1.5 + 0.12 * (n - 5) as f32).min(2.0),
    }
}
const LATE: (f32, f32) = (1200.0, 0.4);
/// Quanto moltiplica la paga un livello; proseguendo si può andare oltre l'ultimo che si sceglie.
pub fn worth(rank: u32) -> f32 {
    match rank as usize {
        n @ 1..=5 => RANKS[n - 1].1,
        n => RANKS[4].1 + 0.3 * n.saturating_sub(5) as f32,
    }
}
pub fn rank_name(rank: u32) -> String {
    match rank as usize {
        n @ 1..=5 => RANKS[n - 1].0.into(),
        n => format!("{} +{}", RANKS[4].0, n.saturating_sub(5)),
    }
}
impl Shift {
    /// Un gruppo ingrossato o assottigliato: grossi e piccoli. Mai più di quanti ne stanno in campo.
    pub fn swell(&self, (big, small): (usize, usize)) -> (usize, usize) {
        let b = &self.zone.brief;
        let less = if b.helped(Mission::Demolition) { 0.8 } else { 1.0 };
        // la campana la accorcia già l'incursione: altrove chi sanguina manda meno gente
        let less = if b.helped(Mission::Raid) && b.goal != Goal::Belfry { less * 0.88 } else { less };
        let k = less * self.zone.brief.crowd * heat(self.zone.rank) * (1.0 + LATE.1 * (self.time / LATE.0).min(1.0));
        let more = |n: usize| if n == 0 { 0 } else { ((n as f32 * k).round() as usize).max(1) };
        let (a, b) = (more(big).min(24.max(big)), more(small));
        (a, b.min(86usize.saturating_sub(a).max(small)))
    }
}

// ------------------------------------------------------------------------------ dove

impl Zone {
    pub fn goal(&self) -> Goal {
        self.brief.goal
    }
    /// I posti dell'obiettivo fra quelli di interesse, dal più adatto. Vuoto se non sta in un posto di questi.
    pub fn stations(&self) -> Vec<usize> {
        let goal = self.goal();
        let many = if goal == Goal::Mother { 0 } else { goal.rule().many };
        if many == 0 {
            return vec![];
        }
        let h = |k: usize| hash3(IVec3::new(k as i32, 5, 91), self.seed % 9000 + 7);
        let fit = |s: Spot| match goal {
            Goal::Hold | Goal::Belfry => s == Spot::Mast,
            _ => matches!(s, Spot::Yard(_) | Spot::Cistern | Spot::Culvert | Spot::Crags),
        };
        let any = |s: Spot| !matches!(s, Spot::Gorge | Spot::Pod | Spot::Shrine | Spot::Carcass | Spot::Only(_));
        let mut out: Vec<usize> = vec![];
        // prima come si deve; se la pianta è avara ci si accontenta, ma il numero è sempre quello
        for (strict, apart) in [(true, 170.0), (false, 120.0), (false, 40.0), (false, 0.0)] {
            let mut all: Vec<usize> = (0..self.yards.len()).filter(|k| if strict { fit(self.yards[*k].2) } else { any(self.yards[*k].2) }).collect();
            if goal == Goal::Raid {
                // si colpisce e si scappa: né addosso al montacarichi né dall'altra parte della zona
                all.sort_by_key(|k| (self.yards[*k].0.distance(self.lift) - 190.0).abs() as i32);
            } else {
                all.sort_by(|a, b| h(*a).total_cmp(&h(*b)));
            }
            for k in all {
                let at = self.yards[k].0;
                let clear = at.distance(self.land) > apart && depth(at) < -20.0 && out.iter().all(|o| self.yards[*o].0.distance(at) > apart);
                if out.len() < many && clear && !out.contains(&k) {
                    out.push(k);
                }
            }
        }
        out
    }
    /// Dove può stare una gabbia di colombe: un posto lontano da chi atterra. Non c'è in tutte le zone.
    pub fn cote(&self) -> Option<usize> {
        let h = |k: usize| hash3(IVec3::new(k as i32, 9, 17), self.seed % 9000 + 3);
        if h(999) > 0.75 || !self.route.is_empty() {
            return None;
        }
        let busy = self.stations();
        let ok = |k: &usize| !busy.contains(k) && !matches!(self.yards[*k].2, Spot::Gorge | Spot::Pod) && self.yards[*k].0.distance(self.land) > 90.0 && depth(self.yards[*k].0) < -20.0;
        (0..self.yards.len()).filter(ok).min_by(|a, b| h(*a).total_cmp(&h(*b)))
    }
}

// ----------------------------------------------------------------------------- forma

/// Il faro: un braciere di ferro alto su tre gambe. Spento c'è solo cenere, acceso arde.
fn brazier(lit: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    &KEPT.get_or_init(|| {
        [false, true].map(|lit| {
            Grid::sculpt(vec3(-1.0, 0.0, -1.0), vec3(1.0, if lit { 3.3 } else { 2.5 }, 1.0), 0.05, |p| {
                let far = vec2(p.x, p.z).length();
                let a = p.z.atan2(p.x);
                let step = TAU / 3.0;
                let a = a - (a / step).round() * step;
                let q = vec3(far * a.cos(), p.y, far * a.sin());
                let mut o = (mat::IRON, cap(q, vec3(0.78, 0.0, 0.0), vec3(0.34, 1.75, 0.0), 0.075, 0.06));
                o = add(o, mat::STEEL, disc(p, vec3(0.0, 0.62, 0.0), Vec3::Y, 0.62, 0.035, 0.01).max(0.50 - far));
                // la coppa: un guscio di mezza sfera con l'orlo
                let c = p - Vec3::Y * 2.15;
                let bowl = both(both(c.length() - 0.72, 0.62 - c.length()), c.y);
                o = add(o, mat::IRON, bowl);
                let rim = both((far - 0.70).abs() - 0.07, (p.y - 2.16).abs() - 0.07);
                o = add(o, mat::STRIPE, rim);
                for k in 0..6 {
                    let d = Vec2::from_angle(k as f32 * TAU / 6.0) * 0.72;
                    o = add(o, mat::BRASS, bx(p, vec3(d.x, 2.30, d.y), vec3(0.05, 0.16, 0.05), 0.01));
                }
                o = add(o, mat::DARK, both(c.length() - 0.62, (c.y + 0.12).abs() - 0.10));
                if lit {
                    let wave = 0.07 * (a * 9.0 + p.y * 7.0).sin();
                    o = add(o, mat::FIRE, far - 0.46 * (1.0 - (p.y - 2.05).max(0.0) / 1.2) - wave + (2.0 - p.y).max(0.0));
                    o = add(o, mat::HALO, far - 0.24 * (1.0 - (p.y - 2.05).max(0.0) / 1.0) + (2.0 - p.y).max(0.0));
                }
                (if o.1 < 0.0 { o.0 } else { mat::AIR }, o.1)
            })
        })
    })[lit as usize]
}
/// La gabbia: sbarre d'osso e ferro attorno a un'anima. Aperta è vuota, con le sbarre spezzate da una parte.
fn cage(open: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    &KEPT.get_or_init(|| {
        [false, true].map(|open| {
            Grid::sculpt(vec3(-1.0, 0.0, -1.0), vec3(1.0, 2.7, 1.0), 0.05, |p| {
                let far = vec2(p.x, p.z).length();
                let a = p.z.atan2(p.x);
                let step = TAU / 9.0;
                let k = (a / step).round();
                let b = a - k * step;
                let q = vec3(far * b.cos(), p.y, far * b.sin());
                let mut o = (mat::IRON, disc(p, vec3(0.0, 0.10, 0.0), Vec3::Y, 0.88, 0.10, 0.02));
                // le sbarre si piegano in dentro verso la cima, come costole
                let bar = cap(q, vec3(0.76, 0.1, 0.0), vec3(0.80, 1.35, 0.0), 0.055, 0.050).min(cap(q, vec3(0.80, 1.35, 0.0), vec3(0.22, 2.35, 0.0), 0.050, 0.035));
                let gone = open && k.abs() < 2.0;
                let bar = if gone { both(bar, p.y - 0.42 - 0.12 * (k * 2.3).sin()) } else { bar };
                o = add(o, mat::BONE, bar);
                for (y, r) in [(0.55, 0.79), (1.35, 0.82)] {
                    let hoop = vec2(far - r, p.y - y).length() - 0.045;
                    o = add(o, mat::IRON, if open { hoop.max(p.x - 0.30) } else { hoop });
                }
                o = add(o, mat::STEEL, disc(p, vec3(0.0, 2.38, 0.0), Vec3::Y, 0.26, 0.06, 0.02));
                if !open {
                    // l'anima: una fiammella chiara, più larga in basso
                    let c = p - Vec3::Y * 1.05;
                    let wide = 0.30 * (1.0 - (c.y / 0.75).clamp(0.0, 1.0));
                    o = add(o, mat::HALO, both(c.length() - 0.75, vec2(c.x, c.z).length() - wide - 0.02) + (-0.28 - c.y).max(0.0));
                }
                (if o.1 < 0.0 { o.0 } else { mat::AIR }, o.1)
            })
        })
    })[open as usize]
}

/// La carica: una cassa di ferro coi candelotti e l'aureola che si accende da innescata.
fn charge(armed: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    &KEPT.get_or_init(|| {
        [false, true].map(|armed| {
            Grid::sculpt(vec3(-0.9, 0.0, -0.9), vec3(0.9, 2.1, 0.9), 0.05, |p| {
                let mut o = (mat::IRON, disc(p, vec3(0.0, 0.10, 0.0), Vec3::Y, 0.80, 0.10, 0.02));
                for k in 0..5 {
                    let d = Vec2::from_angle(k as f32 * TAU / 5.0) * 0.36;
                    o = add(o, if k % 2 == 0 { mat::STRIPE } else { mat::COAL }, cap(p, vec3(d.x, 0.2, d.y), vec3(d.x, 1.15, d.y), 0.20, 0.20));
                }
                let far = vec2(p.x, p.z).length();
                for y in [0.42, 0.95] {
                    o = add(o, mat::BRASS, vec2(far - 0.58, p.y - y).length() - 0.05);
                }
                o = add(o, mat::BRASS, cap(p, vec3(0.0, 1.1, 0.0), vec3(0.0, 1.55, 0.0), 0.10, 0.07));
                let ring = vec2(vec2(p.x, p.y - 1.72).length() - 0.27, p.z).length() - 0.05;
                o = add(o, if armed { mat::HALO } else { mat::STEEL }, ring);
                (if o.1 < 0.0 { o.0 } else { mat::AIR }, o.1)
            })
        })
    })[armed as usize]
}
/// La campana: due stanti di legno, il ceppo e il bronzo.
fn bell() -> &'static Grid {
    static KEPT: OnceLock<Grid> = OnceLock::new();
    KEPT.get_or_init(|| {
        Grid::sculpt(vec3(-2.2, 0.0, -1.2), vec3(2.2, 4.6, 1.2), 0.07, |p| {
            let q = vec3(p.x.abs(), p.y, p.z.abs());
            let mut o = (mat::WOOD, cap(q, vec3(1.75, 0.0, 0.85), vec3(1.55, 3.9, 0.0), 0.16, 0.13));
            o = add(o, mat::WOOD_X, bx(p, vec3(0.0, 3.95, 0.0), vec3(2.0, 0.17, 0.17), 0.03));
            o = add(o, mat::WOOD_X, bx(q, vec3(1.68, 1.3, 0.0), vec3(0.09, 0.10, 0.62), 0.02));
            let (far, y) = (vec2(p.x, p.z).length(), p.y - 1.75);
            // il profilo: largo all'orlo, stretto alla spalla
            let wide = 0.62 + 0.40 * (1.0 - (y / 1.7).clamp(0.0, 1.0)).powi(3);
            let shell = both(both(far - wide, wide - 0.13 - far), both(-y, y - 1.75));
            o = add(o, mat::BRASS, shell);
            o = add(o, mat::BRASS, disc(p, vec3(0.0, 3.50, 0.0), Vec3::Y, 0.62, 0.10, 0.04));
            o = add(o, mat::HALO, vec2(far - 0.98, y - 0.12).length() - 0.06);
            o = add(o, mat::IRON, cap(p, vec3(0.0, 3.4, 0.0), vec3(0.0, 1.75, 0.0), 0.05, 0.05).min(p.distance(vec3(0.0, 1.68, 0.0)) - 0.17));
            (if o.1 < 0.0 { o.0 } else { mat::AIR }, o.1)
        })
    })
}
/// Una gabbietta d'ottone su un palo, con la colomba dentro o già aperta.
fn cote(open: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    &KEPT.get_or_init(|| {
        [false, true].map(|open| {
            Grid::sculpt(vec3(-0.6, 0.0, -0.6), vec3(0.6, 2.5, 0.6), 0.035, |p| {
                let far = vec2(p.x, p.z).length();
                let a = p.z.atan2(p.x);
                let step = TAU / 12.0;
                let k = (a / step).round();
                let b = a - k * step;
                let q = vec3(far * b.cos(), p.y, far * b.sin());
                let mut o = (mat::WOOD, cap(p, Vec3::ZERO, vec3(0.0, 1.25, 0.0), 0.10, 0.09));
                o = add(o, mat::BRASS, disc(p, vec3(0.0, 1.28, 0.0), Vec3::Y, 0.46, 0.035, 0.01));
                if !(open && k.abs() < 2.0) {
                    o = add(o, mat::BRASS, cap(q, vec3(0.42, 1.28, 0.0), vec3(0.42, 1.80, 0.0), 0.036, 0.036).min(cap(q, vec3(0.42, 1.80, 0.0), vec3(0.03, 2.22, 0.0), 0.036, 0.036)));
                }
                o = add(o, mat::BRASS, p.distance(vec3(0.0, 2.27, 0.0)) - 0.07);
                if !open {
                    let c = p - vec3(0.0, 1.62, 0.0);
                    // un gambo lo regge
                    o = add(o, mat::BRASS, cap(p, vec3(0.0, 1.28, 0.0), vec3(0.0, 1.46, 0.0), 0.06, 0.05));
                    o = add(o, mat::SALT, c.length() - 0.21);
                    let off = c.y.hypot(c.z);
                    o = add(o, mat::HALO, (c.length() - 0.225).max(off - 0.12).max(-c.x));
                    o = add(o, mat::DARK, (c.length() - 0.24).max(off - 0.055).max(-c.x));
                }
                (if o.1 < 0.0 { o.0 } else { mat::AIR }, o.1)
            })
        })
    })[open as usize]
}
/// La gabbia delle colombe di una zona.
pub struct Cote {
    pub at: Vec3,
    yaw: f32,
    prop: Option<u32>,
    pub open: bool,
}

// ------------------------------------------------------------------------------ gioco

impl World {
    /// Monta i posti dell'obiettivo di una zona appena costruita.
    pub(super) fn assign(&mut self, zone: &Zone) -> Quest {
        let (goal, brief) = (zone.goal(), zone.brief);
        let mut posts = vec![];
        let new = |at, yaw, prop, whole, work| Post { at, yaw, state: State::Shut, life: 1.0, prop, whole, shaken: 0.0, next: 0.0, work };
        for (n, k) in zone.stations().into_iter().enumerate() {
            let (at, turn, spot) = zone.yards[k];
            let big = matches!(goal, Goal::Raze | Goal::Raid | Goal::Ashes);
            // davanti al posto, dove c'è spazio per combattere
            let d = spot.yard().normalize_or(Vec2::Y) * (spot.yard().length() + if big { 7.5 } else { 3.4 });
            let at = self.soil.on(vec3(at.x, 0.0, at.y)) + Quat::from_rotation_y(turn) * vec3(d.x, 0.0, d.y);
            let at = if big { self.soil.on(at) } else { self.clear_spot(at) };
            let work = big.then(|| if goal == Goal::Ashes { Work::ALL[n % Work::ALL.len()] } else { brief.work.unwrap_or(Work::Gullet) });
            let form = match goal {
                Goal::Hold => brazier(false),
                Goal::Belfry => bell(),
                Goal::Plant => charge(false),
                _ if let Some(w) = work => bastion::grid(w),
                _ => cage(false),
            };
            let n = self.add(at, turn, form.clone());
            let b = &self.props[n].body;
            posts.push(new(at, turn, Some(b.id), b.grid.count, work));
        }
        if goal == Goal::Mother
            && let Some(n) = self.nests.iter().find(|n| n.kind == Kind::Womb && !n.lone())
        {
            // la stanza più lontana dall'ingresso
            let far = |r: &super::plan::Room| (r.at - n.plan.rooms[0].at).length();
            if let Some(r) = n.plan.rooms.iter().max_by(|a, b| far(a).total_cmp(&far(b))) {
                let at = self.clear_spot(self.soil.on(n.at + vec3(r.at.x, -r.deep, r.at.y)));
                posts.push(new(at, 0.0, None, 0, None));
            }
        }
        Quest { goal, posts, done: false, doom: 0.0, warned: false, lost: None, throats: usize::MAX, trap: brief.ambush }
    }
    /// La gabbia delle colombe, se in questa zona c'è.
    pub(super) fn perch(&mut self, zone: &Zone) -> Option<Cote> {
        let (at, turn, spot) = zone.yards[zone.cote()?];
        let d = spot.yard().normalize_or(Vec2::Y) * (spot.yard().length() + 2.0);
        let side = vec3(d.x + 2.4, 0.0, d.y);
        let at = self.clear_spot(self.soil.on(vec3(at.x, 0.0, at.y)) + Quat::from_rotation_y(turn) * side);
        let n = self.add(at, turn, cote(false).clone());
        Some(Cote { at, yaw: turn, prop: Some(self.props[n].body.id), open: false })
    }
    /// Chi gioca libera le colombe: due se ne vengono con lui.
    pub(super) fn free_eyes(&mut self, s: &mut Shift, out: &mut Out) {
        let Some(c) = s.cote.as_mut() else { return };
        c.open = true;
        let (at, yaw, old) = (c.at, c.yaw, c.prop);
        c.prop = self.trade(old, at, yaw, Some(cote(true)));
        s.eyes += 1;
        let cells = (0..46).map(|i| (at + vec3((i as f32 * 2.4).cos() * 0.3, 1.5 + 0.02 * i as f32, (i as f32 * 2.4).sin() * 0.3), mat::SALT));
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.05, dir: Vec3::Y, force: 6.0 });
        out.ev.push(Ev::Label("An Eye joins you. Send it from the war table to see their next move".into()));
        out.ev.push(Ev::Supplied(at + Vec3::Y));
        out.ev.push(Ev::Sound(Snd::Bell, at, 0.7));
    }
    /// L'obiettivo principale della zona è fatto?
    pub fn won(&self) -> bool {
        self.shift.as_ref().is_some_and(|s| s.quest.done && s.quest.lost.is_none())
    }
    /// Quanta gente sveglia c'è addosso a un posto: i piccoli contano un terzo, i Rigattieri tre volte.
    fn crowd_on(&self, at: Vec3, r: f32) -> f32 {
        let near = |p: Vec3| (p - at).with_y(0.0).length() < r && (p.y - at.y).abs() < 6.0;
        self.pack.iter().filter(|f| f.mind.aware() && near(f.pos)).count() as f32
            + 0.34 * self.fleas.iter().filter(|f| f.mind.aware() && near(f.pos)).count() as f32
            + 3.0 * self.hoard.iter().filter(|f| f.mind.aware() && near(f.pos)).count() as f32
    }
    /// Chi gioca apre la gabbia, o accende il faro.
    pub(super) fn use_post(&mut self, s: &mut Shift, k: usize, out: &mut Out) {
        let goal = s.quest.goal;
        let p = &mut s.quest.posts[k];
        (p.state, p.next) = (State::Busy(0.0), 1.5);
        let (at, yaw, prop) = (p.at, p.yaw, p.prop);
        match goal {
            Goal::Hold => p.prop = self.trade(prop, at, yaw, Some(brazier(true))),
            Goal::Mother => p.prop = self.trade(None, at, yaw, Some(charge(true))),
            _ => {}
        }
        let say = match goal {
            Goal::Hold => "The beacon is lit: do not let them take it",
            Goal::Belfry => "The bell is ringing. Here they come, all of them",
            Goal::Plant => "Charge planted: keep them off it",
            Goal::Mother => "Charge planted. GET OUT",
            Goal::Raze | Goal::Raid => "Charge planted: stay close until it blows",
            _ => "The cage gives way: keep them off the soul",
        };
        out.ev.push(Ev::Label(say.into()));
        out.ev.push(Ev::Supplied(at + Vec3::Y));
        out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
        out.ev.push(Ev::Sound(Snd::Roar, at, 1.0));
        if goal == Goal::Belfry && s.zone.brief.helped(Mission::Groundwork) {
            // le cariche piazzate durante la guerra saltano al primo rintocco, tutto attorno
            for i in 0..8 {
                let d = Vec2::from_angle(i as f32 * TAU / 8.0) * 17.0;
                let p = self.soil.on(at + vec3(d.x, 0.0, d.y));
                self.blast(p + Vec3::Y * 0.4, out);
            }
        }
    }
    /// La struttura salta in aria: ciò che era va in pezzi e scende dal cielo.
    fn ruin(&mut self, k: usize, s: &mut Shift, out: &mut Out) {
        let p = &mut s.quest.posts[k];
        let (at, yaw, old) = (p.at, p.yaw, p.prop.take());
        let mut cells = vec![];
        if let Some(b) = self.props.iter().find(|w| Some(w.body.id) == old).map(|w| &w.body) {
            let n = (b.grid.count / 900).max(1);
            cells.extend(b.grid.solid().step_by(n).map(|i| (b.pose.transform_point(b.grid.center(b.grid.cell_of(i))), b.grid.cells[i])));
        }
        self.trade(old, at, yaw, None);
        let mut lots: Vec<Vec<(Vec3, u8)>> = vec![vec![]; 4];
        cells.into_iter().enumerate().for_each(|(i, c)| lots[i % 4].push(c));
        for (i, cells) in lots.into_iter().enumerate() {
            out.ev.push(Ev::Voxels { cells, size: 0.20, dir: Vec3::Y, force: 9.0 + 3.0 * i as f32 });
        }
        for y in [0.6, 3.5, 7.0] {
            self.blast(at + Vec3::Y * y, out);
        }
        for i in 0..5 {
            let d = Vec2::from_angle(i as f32 * TAU / 5.0) * 4.0;
            self.blast(at + vec3(d.x, 0.8, d.y), out);
        }
        out.ev.push(Ev::Thud(at, 20.0));
    }
    /// Quanti cubetti restano a una struttura.
    fn left(&self, p: &Post) -> f32 {
        let now = self.props.iter().find(|w| Some(w.body.id) == p.prop).map_or(0, |w| w.body.grid.count);
        now as f32 / p.whole.max(1) as f32
    }
    /// Quanto si è vicini a perdere, passo per passo. Rende di quanto cambia la barra.
    fn sink(&mut self, s: &mut Shift) -> f32 {
        let (goal, r) = (s.quest.goal, s.quest.goal.rule());
        let slow = if s.zone.brief.helped(Mission::Defence) { 0.7 } else { 1.0 };
        let clock = DT / r.limit.max(1.0) * slow;
        let busy = s.quest.posts.iter().any(|p| matches!(p.state, State::Busy(_)));
        match goal {
            Goal::Purge | Goal::Close => {
                // il tempo parte con la prima gola chiusa, e ogni gola chiusa ne ridà un po'
                let mine = |n: &super::nest::Nest| !n.lone() && n.aboard.is_none() && (goal == Goal::Close || n.kind == Kind::Womb);
                let left = self.nests.iter().filter(|n| mine(n)).map(|n| n.alive()).sum::<usize>();
                let all = self.nests.iter().filter(|n| mine(n)).map(|n| n.throats.len()).sum::<usize>();
                let was = std::mem::replace(&mut s.quest.throats, left);
                let back = if was != usize::MAX { was.saturating_sub(left) as f32 * GAIN } else { 0.0 };
                if left < all { clock - back } else { 0.0 }
            }
            Goal::Raze => if busy { 0.0 } else { clock },
            Goal::Raid => {
                let hit = s.quest.posts.iter().any(|p| p.state == State::Done);
                match s.phase {
                    super::shift::Phase::Rise(_) | super::shift::Phase::Done(_) => 0.0,
                    _ if hit => clock,
                    // prima del botto conta solo farsi sentire
                    _ => clock * 0.45 * (self.alive() as f32 / 30.0).min(1.0),
                }
            }
            Goal::Ashes | Goal::Hunt => clock,
            Goal::Mother => 0.0,
            Goal::Hold | Goal::Belfry => {
                let Some(k) = s.quest.posts.iter().position(|p| matches!(p.state, State::Busy(_))) else { return 0.0 };
                let at = s.quest.posts[k].at;
                let away = (self.players[0].pos - at).with_y(0.0).length() > r.far || self.players[0].hp <= 0.0;
                let foes = self.crowd_on(at, 13.0);
                let up = if away { DT / FALLS.2 } else { 0.0 } + (foes - 2.0).clamp(0.0, FALLS.0) / FALLS.0 * DT / FALLS.1;
                if up > 0.0 { up * slow } else { -DT / FALLS.3 }
            }
            Goal::Souls | Goal::Plant => {
                let lost = s.quest.posts.iter().filter(|p| p.state == State::Lost).count() as f32;
                let now = s.quest.life().map_or(0.0, |l| 1.0 - l);
                (lost + now * 0.98) / (r.spare + 1) as f32 - s.quest.doom
            }
        }
    }
    fn trap(&mut self, s: &mut Shift, out: &mut Out) {
        let due = match s.quest.trap {
            Some(Ambush::Horde) => 2.0,
            Some(Ambush::Hunters) => 25.0,
            _ => return,
        };
        if s.time < due || !self.players[0].grounded || self.lab.quiet {
            return;
        }
        let what = s.quest.trap.take().unwrap();
        for k in 0..3 {
            let Some(at) = self.offstage(Some(k as f32 * TAU / 3.0)) else { continue };
            if what == Ambush::Horde {
                let (a, b) = s.swell((4, 16));
                self.gather_at(at, a, b, Mind::sent());
            } else if k < 2 {
                self.spawn_hoarder(at, 0.0, Mode::Fight);
                if let Some(h) = self.hoard.last_mut() {
                    h.mind = Mind::sent();
                }
            }
            out.ev.push(Ev::Sound(Snd::Roar, at, 1.3));
        }
        out.ev.push(Ev::Label(if what == Ambush::Horde { "AMBUSH: they knew where you would land" } else { "AMBUSH: a pack of Hoarders is after you" }.into()));
    }
    pub(super) fn run_quest(&mut self, s: &mut Shift, out: &mut Out) {
        if let Some(t) = &mut s.quest.lost {
            *t -= DT;
            if *t <= 0.0 && !matches!(s.phase, super::shift::Phase::Rise(_) | super::shift::Phase::Done(_)) {
                s.phase = super::shift::Phase::Done(super::shift::End::Failed);
            }
            return;
        }
        self.trap(s, out);
        let goal = s.quest.goal;
        if goal == Goal::Ashes {
            // qui si rade tutto al suolo: i miracoli tornano quattro volte più in fretta
            for p in &mut self.players {
                p.halo.wait.iter_mut().for_each(|w| *w = (*w - 3.0 * DT).max(0.0));
                p.halo.grace = (p.halo.grace + 3.0 * DT).min(super::miracle::GRACE);
            }
        }
        if s.quest.done && goal != Goal::Raid {
            return;
        }
        let me = self.players[0].pos;
        let up = self.players[0].hp > 0.0;
        let r = goal.rule();
        let by = self.sink(s);
        s.quest.doom = (s.quest.doom + by).clamp(0.0, 1.0);
        if s.quest.doom > 0.66 && !s.quest.warned {
            s.quest.warned = true;
            out.ev.push(Ev::Label(format!("RADIO: {}!", goal.doom().0)));
            out.ev.push(Ev::Sound(Snd::Bell, me + Vec3::Y * 2.0, 0.6));
        }
        s.quest.warned &= s.quest.doom > 0.45;
        if s.quest.doom >= 1.0 && goal != Goal::Mother {
            s.quest.lost = Some(GIVE_UP);
            out.ev.push(Ev::Label(format!("MISSION FAILED. {}: pulling you out", goal.doom().1)));
            out.ev.push(Ev::Sound(Snd::Roar, me, 1.6));
            return;
        }
        // chi si ammassa dove si resta: ondata dopo ondata
        let surge = |w: &mut World, s: &mut Shift, k: usize, out: &mut Out| {
            let p = &mut s.quest.posts[k];
            p.next -= DT;
            if p.next < 0.0 {
                p.next = r.wave.0;
                if w.alive() + w.due.len() < r.crowd
                    && let Some(from) = w.offstage(None)
                {
                    let (a, b) = s.swell((r.wave.1, r.wave.2));
                    w.gather_at(from, a, b, Mind::awake());
                    out.ev.push(Ev::Sound(Snd::Roar, from, 1.0));
                }
            }
        };
        for k in 0..s.quest.posts.len() {
            let at = s.quest.posts[k].at;
            if goal == Goal::Ashes && !s.quest.posts[k].over() && self.tick % 20 == k as u32 % 20 {
                s.quest.posts[k].life = ((self.left(&s.quest.posts[k]) - RUIN) / (1.0 - RUIN) - s.quest.posts[k].shaken).clamp(0.0, 1.0);
                if s.quest.posts[k].life <= 0.0 {
                    self.ruin(k, s, out);
                    s.quest.posts[k].state = State::Done;
                    let left = s.quest.posts.len() - s.quest.count();
                    if left > 0 {
                        out.ev.push(Ev::Label(format!("One less. {left} still standing")));
                    }
                }
            }
            if goal == Goal::Ashes && !s.quest.posts[k].over() && at.distance(me) < 45.0 {
                surge(self, s, k, out);
            }
            let State::Busy(t) = s.quest.posts[k].state else { continue };
            // la vita di un'anima o di una carica: la mangia chi le sta addosso
            if matches!(goal, Goal::Souls | Goal::Plant) {
                let foes = self.crowd_on(at, SNUFF.0);
                let away = !up || (me - at).with_y(0.0).length() > r.far;
                let by = if foes > 0.6 { -(foes / SNUFF.1).min(1.0) / SNUFF.2 } else if away { -1.0 / SNUFF.3 } else { 1.0 / SNUFF.4 };
                let p = &mut s.quest.posts[k];
                p.life = (p.life + by * DT).min(1.0);
                if p.life <= 0.0 {
                    p.state = State::Lost;
                    let (old, yaw) = (p.prop, p.yaw);
                    if goal == Goal::Souls {
                        s.quest.posts[k].prop = self.trade(old, at, yaw, Some(cage(true)));
                    } else {
                        s.quest.posts[k].prop = self.trade(old, at, yaw, None);
                        self.blast(at + Vec3::Y * 0.5, out);
                    }
                    out.ev.push(Ev::Label(if goal == Goal::Souls { "They have snuffed out a soul" } else { "They have destroyed a charge" }.into()));
                    out.ev.push(Ev::Sound(Snd::Groan, at, 1.4));
                    continue;
                }
            }
            if goal != Goal::Mother && (!up || (me - at).with_y(0.0).length() > r.far) {
                continue;
            }
            let t = t + DT;
            s.quest.posts[k].state = State::Busy(t);
            if goal == Goal::Hold && self.tick % 6 == 0 {
                let r = self.rng.s();
                out.ev.push(Ev::Fire(vec![at + vec3(0.25 * r, 2.6, 0.2 * self.rng.s())]));
            }
            if goal == Goal::Belfry && self.tick % 210 == 0 {
                out.ev.push(Ev::Sound(Snd::Bell, at + Vec3::Y * 2.0, 1.4));
            }
            // la carica scandisce il tempo, sempre più in fretta
            if matches!(goal, Goal::Raze | Goal::Raid | Goal::Mother | Goal::Plant) {
                let every = if r.long - t < 5.0 { 12 } else { 40 };
                if self.tick % every == 0 {
                    out.ev.push(Ev::Sound(Snd::Latch, at + Vec3::Y, 0.8));
                }
            }
            let long = if goal == Goal::Belfry && s.zone.brief.helped(Mission::Raid) { r.long * 0.8 } else { r.long };
            if t >= long {
                self.finish(k, s, out);
                continue;
            }
            // negli ultimi secondi non arriva più nessuno: si finisce chi c'è
            if t < long - 6.0 {
                surge(self, s, k, out);
            }
        }
        if s.quest.done {
            return;
        }
        let pure = |k: fn(Kind) -> bool| self.nests.iter().filter(|n| k(n.kind) && !n.lone() && n.aboard.is_none() && n.pure.is_some()).count();
        s.quest.done = match goal {
            Goal::Purge => pure(|k| k == Kind::Womb) > 0,
            Goal::Close => pure(|_| true) >= 2,
            Goal::Hunt => self.hunted().unwrap_or(true),
            _ => !s.quest.posts.is_empty() && s.quest.posts.iter().all(|p| p.over()),
        };
        if s.quest.done {
            if goal == Goal::Plant {
                // tutte insieme
                for p in s.quest.posts.iter().filter(|p| p.state == State::Done) {
                    self.blast(p.at + Vec3::Y * 0.5, out);
                }
            }
            if goal != Goal::Raid {
                s.quest.doom = 0.0;
            }
            out.ev.push(Ev::Label(if goal == Goal::Raid { "It is down. RUN FOR THE LIFT" } else { "Objective complete. Call the lift, or stay for the extra pay" }.into()));
            out.ev.push(Ev::Sound(Snd::Bell, me + Vec3::Y * 2.0, 1.0));
        }
    }
    /// Un posto ha finito.
    pub(super) fn finish(&mut self, k: usize, s: &mut Shift, out: &mut Out) {
        let goal = s.quest.goal;
        let p = &mut s.quest.posts[k];
        p.state = State::Done;
        let (at, yaw, old) = (p.at, p.yaw, p.prop);
        match goal {
            Goal::Souls => {
                s.quest.posts[k].prop = self.trade(old, at, yaw, Some(cage(true)));
                let cells = (0..60).map(|i| {
                    let a = i as f32 * 2.4;
                    (at + vec3(a.cos() * 0.4, 0.7 + 0.03 * i as f32, a.sin() * 0.4), mat::HALO)
                });
                out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.06, dir: Vec3::Y, force: 7.0 });
            }
            Goal::Plant => s.quest.posts[k].prop = self.trade(old, at, yaw, Some(charge(true))),
            Goal::Raze | Goal::Raid => self.ruin(k, s, out),
            Goal::Mother => {
                // crolla tutto: chi è ancora dentro ci resta
                s.quest.posts[k].prop = self.trade(old, at, yaw, None);
                self.blast(at + Vec3::Y, out);
                if let Some(n) = self.nests.iter().position(|n| n.kind == Kind::Womb && !n.lone()) {
                    let me = self.players[0].pos;
                    if self.nests[n].inside(me) > 0.0 && self.soil.roofed(me) {
                        self.players[0].hp = 0.0;
                    }
                    self.nests[n].throats.iter_mut().for_each(|t| t.alive = false);
                    let mid = self.nests[n].at;
                    let rooms: Vec<Vec3> = self.nests[n].plan.rooms.iter().map(|r| mid + vec3(r.at.x, 0.0, r.at.y)).collect();
                    for r in rooms {
                        let p = self.soil.on(r.with_y(80.0));
                        self.blast(p + Vec3::Y * 0.4, out);
                    }
                    out.ev.push(Ev::Thud(mid, 40.0));
                    out.ev.push(Ev::Sound(Snd::Crumble, mid, 2.0));
                }
            }
            _ => {}
        }
        let left = s.quest.posts.iter().filter(|p| !p.over()).count();
        if left > 0 {
            out.ev.push(Ev::Label(match goal {
                Goal::Plant => format!("Charge armed. {left} to go"),
                _ => format!("A soul goes home. {left} to go"),
            }));
        }
        out.ev.push(Ev::Supplied(at + Vec3::Y));
        out.ev.push(Ev::Sound(Snd::Bell, at, 1.0));
    }
}
impl Shift {
    /// Il posto dell'obiettivo che chi sta in `p` può usare adesso. Uno alla volta.
    pub fn near_post(&self, p: Vec3) -> Option<usize> {
        if self.quest.busy().is_some() || self.quest.lost.is_some() || self.quest.goal == Goal::Ashes {
            return None;
        }
        let far = |q: &Post| if q.work.is_some() { WIDE } else if self.quest.goal == Goal::Belfry { REACH + 1.2 } else { REACH };
        self.quest.posts.iter().position(|q| q.state == State::Shut && q.at.distance(p) < far(q))
    }
    pub fn near_cote(&self, p: Vec3) -> bool {
        self.cote.as_ref().is_some_and(|c| !c.open && c.at.distance(p) < REACH)
    }
    /// Quanto ci mette il montacarichi: chi scappa da un'incursione non può aspettare un minuto.
    pub fn wait(&self) -> f32 {
        if self.quest.goal == Goal::Raid { 25.0 } else { super::shift::WAIT }
    }
}

#[test]
fn le_gabbie_degli_occhi_stanno_in_piedi() {
    for open in [false, true] {
        let p = super::prop::Prop::new(1, Vec3::ZERO, 0.0, cote(open).clone());
        let c = p.check();
        let at: Vec<_> = c.crushed.iter().map(|i| p.body.grid.cell_of(*i)).collect();
        assert!(at.is_empty() && c.loose.is_empty(), "aperta {open}: cedono {at:?}, sciolti {}, carico {}", c.loose.len(), c.load);
    }
}
