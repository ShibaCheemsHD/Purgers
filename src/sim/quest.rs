//! L'obiettivo principale di una zona: il Grembo da purificare, un faro da riaccendere e difendere, o le anime chiuse
//! nelle gabbie. Fatto quello il turno è compiuto; il resto è paga in più.
//!
//! Quale tocca lo dice il seme della zona, senza che la pianta cambi. Qui sta anche quanto è dura una zona.
use super::mind::Mind;
use super::model::{add, both, bx, cap, disc};
use super::nest::Kind;
use super::outpost::Spot;
use super::shift::{Shift, Zone};
use super::voxel::{Grid, hash3, mat};
use super::{DT, Ev, Out, Snd, World};
use super::gloom::depth;
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// Purificare il nido più grande.
    Purge,
    /// Riaccendere un faro, e restarci finché non arde da solo.
    Hold,
    /// Aprire le gabbie delle anime.
    Souls,
}
impl Goal {
    /// Quale tocca a un seme: a caso, ma sempre lo stesso.
    pub fn of(seed: u32) -> Goal {
        Goal::ALL[(hash3(IVec3::new(seed as i32 & 0xffff, (seed >> 16) as i32, 77), 4242) * 2.999) as usize]
    }
    pub const ALL: [Goal; 3] = [Goal::Purge, Goal::Hold, Goal::Souls];
    /// Il titolo, e che cosa c'è da fare.
    pub fn name(self) -> &'static str {
        match self {
            Goal::Purge => "Purge the Womb",
            Goal::Hold => "Hold the Beacon",
            Goal::Souls => "Free the Souls",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Goal::Purge => "Break into the biggest nest, and close every throat in it.",
            Goal::Hold => "Relight the beacon and stay by it until it burns on its own. They will all come.",
            Goal::Souls => "Three cages, three guarded places. Open them and hold until each soul is out.",
        }
    }
}
/// Quante anime, quanto tempo resta aperta una gabbia prima che l'anima salga, e quanto ci mette il faro.
pub const SOULS: usize = 3;
pub const RISE: f32 = 15.0;
pub const BURN: f32 = 90.0;
/// Quanto vicino bisogna restare: alla gabbia, al faro. Più lontano il tempo si ferma.
pub const CAGE: f32 = 10.0;
pub const BEACON: f32 = 24.0;
/// Da che distanza si usa.
const REACH: f32 = 2.6;
/// Chi arriva mentre si resta: ogni quanti secondi, quanti, e quanti vivi al massimo.
const WAVE: (f32, usize, usize) = (8.0, 4, 16);
const CROWD: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Shut,
    /// In corso, da quanti secondi.
    Busy(f32),
    Done,
}
/// Un posto dell'obiettivo: il faro, o una gabbia.
pub struct Post {
    pub at: Vec3,
    yaw: f32,
    pub state: State,
    prop: Option<u32>,
    /// Secondi alla prossima ondata.
    next: f32,
}
pub struct Quest {
    pub goal: Goal,
    pub posts: Vec<Post>,
    pub done: bool,
}
impl Quest {
    pub fn count(&self) -> usize {
        self.posts.iter().filter(|p| p.state == State::Done).count()
    }
    /// Quello in corso: dove, quanto manca, quanto dura in tutto, e quanto lontano si può andare.
    pub fn busy(&self) -> Option<(Vec3, f32, f32, f32)> {
        let (long, far) = self.span();
        self.posts.iter().find_map(|p| if let State::Busy(t) = p.state { Some((p.at, long - t, long, far)) } else { None })
    }
    fn span(&self) -> (f32, f32) {
        if self.goal == Goal::Hold { (BURN, BEACON) } else { (RISE, CAGE) }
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
        let k = heat(self.zone.rank) * (1.0 + LATE.1 * (self.time / LATE.0).min(1.0));
        let more = |n: usize| if n == 0 { 0 } else { ((n as f32 * k).round() as usize).max(1) };
        let (a, b) = (more(big).min(24.max(big)), more(small));
        (a, b.min(86usize.saturating_sub(a).max(small)))
    }
}

// ------------------------------------------------------------------------------ dove

impl Zone {
    pub fn goal(&self) -> Goal {
        Goal::of(self.seed)
    }
    /// I posti dell'obiettivo fra quelli di interesse, dal più adatto. Vuoto se l'obiettivo è un nido.
    pub fn stations(&self) -> Vec<usize> {
        let goal = self.goal();
        if goal == Goal::Purge {
            return vec![];
        }
        let h = |k: usize| hash3(IVec3::new(k as i32, 5, 91), self.seed % 9000 + 7);
        let fit = |s: Spot| match s {
            Spot::Mast => goal == Goal::Hold,
            Spot::Yard(_) | Spot::Cistern | Spot::Culvert | Spot::Crags => goal == Goal::Souls,
            _ => false,
        };
        let any = |s: Spot| !matches!(s, Spot::Gorge | Spot::Pod | Spot::Shrine | Spot::Carcass | Spot::Only(_));
        let many = if goal == Goal::Hold { 1 } else { SOULS };
        let mut out: Vec<usize> = vec![];
        // prima come si deve; se la pianta è avara ci si accontenta, ma il numero è sempre quello
        for (strict, apart) in [(true, 170.0), (false, 120.0), (false, 40.0), (false, 0.0)] {
            let mut all: Vec<usize> = (0..self.yards.len()).filter(|k| if strict { fit(self.yards[*k].2) } else { any(self.yards[*k].2) }).collect();
            all.sort_by(|a, b| h(*a).total_cmp(&h(*b)));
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

// ------------------------------------------------------------------------------ gioco

impl World {
    /// Monta i posti dell'obiettivo di una zona appena costruita.
    pub(super) fn assign(&mut self, zone: &Zone) -> Quest {
        let goal = zone.goal();
        let form = if goal == Goal::Hold { brazier } else { cage };
        _ = form(true);
        let mut posts = vec![];
        for k in zone.stations() {
            let (at, turn, spot) = zone.yards[k];
            // davanti al posto, dove c'è spazio per combattere
            let d = spot.yard().normalize_or(Vec2::Y) * (spot.yard().length() + 3.4);
            let at = self.clear_spot(self.soil.on(vec3(at.x, 0.0, at.y)) + Quat::from_rotation_y(turn) * vec3(d.x, 0.0, d.y));
            let n = self.add(at, turn, form(false).clone());
            posts.push(Post { at, yaw: turn, state: State::Shut, prop: Some(self.props[n].body.id), next: 0.0 });
        }
        Quest { goal, posts, done: false }
    }
    /// L'obiettivo principale della zona è fatto?
    pub fn won(&self) -> bool {
        self.shift.as_ref().is_some_and(|s| s.quest.done)
    }
    /// Chi gioca apre la gabbia, o accende il faro.
    pub(super) fn use_post(&mut self, s: &mut Shift, k: usize, out: &mut Out) {
        let hold = s.quest.goal == Goal::Hold;
        let p = &mut s.quest.posts[k];
        (p.state, p.next) = (State::Busy(0.0), 1.5);
        let at = p.at;
        if hold {
            p.prop = self.trade(p.prop, at, p.yaw, Some(brazier(true)));
        }
        out.ev.push(Ev::Label(if hold { "The beacon is lit: hold this ground" } else { "The cage gives way: hold until the soul is out" }.into()));
        out.ev.push(Ev::Supplied(at + Vec3::Y));
        out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
        out.ev.push(Ev::Sound(Snd::Roar, at, 1.0));
    }
    pub(super) fn run_quest(&mut self, s: &mut Shift, out: &mut Out) {
        if s.quest.done {
            return;
        }
        let me = self.players[0].pos;
        let up = self.players[0].hp > 0.0;
        let (long, far) = s.quest.span();
        for k in 0..s.quest.posts.len() {
            let State::Busy(t) = s.quest.posts[k].state else { continue };
            let at = s.quest.posts[k].at;
            if !up || (me - at).with_y(0.0).length() > far {
                continue;
            }
            let (goal, t) = (s.quest.goal, t + DT);
            s.quest.posts[k].state = State::Busy(t);
            if goal == Goal::Hold && self.tick % 6 == 0 {
                let r = self.rng.s();
                out.ev.push(Ev::Fire(vec![at + vec3(0.25 * r, 2.6, 0.2 * self.rng.s())]));
            }
            if t >= long {
                let p = &mut s.quest.posts[k];
                p.state = State::Done;
                if goal == Goal::Souls {
                    let (old, yaw) = (p.prop, p.yaw);
                    let new = self.trade(old, at, yaw, Some(cage(true)));
                    s.quest.posts[k].prop = new;
                    let cells = (0..60).map(|i| {
                        let a = i as f32 * 2.4;
                        (at + vec3(a.cos() * 0.4, 0.7 + 0.03 * i as f32, a.sin() * 0.4), mat::HALO)
                    });
                    out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.06, dir: Vec3::Y, force: 7.0 });
                    let left = s.quest.posts.len() - s.quest.count();
                    if left > 0 {
                        out.ev.push(Ev::Label(format!("A soul goes home. {left} to go")));
                    }
                }
                out.ev.push(Ev::Supplied(at + Vec3::Y));
                out.ev.push(Ev::Sound(Snd::Bell, at, 1.0));
                continue;
            }
            // negli ultimi secondi non arriva più nessuno: si finisce chi c'è
            let p = &mut s.quest.posts[k];
            p.next -= DT;
            if p.next < 0.0 && t < long - 6.0 {
                p.next = WAVE.0;
                if self.alive() + self.due.len() < CROWD
                    && let Some(from) = self.offstage(None)
                {
                    let (a, b) = s.swell((WAVE.1, WAVE.2));
                    self.gather_at(from, a, b, Mind::awake());
                    out.ev.push(Ev::Sound(Snd::Roar, from, 1.0));
                }
            }
        }
        s.quest.done = match s.quest.goal {
            Goal::Purge => self.nests.iter().any(|n| n.kind == Kind::Womb && !n.lone() && n.pure.is_some()),
            _ => !s.quest.posts.is_empty() && s.quest.count() == s.quest.posts.len(),
        };
        if s.quest.done {
            out.ev.push(Ev::Label("Objective complete. Call the lift, or stay for the extra pay".into()));
            out.ev.push(Ev::Sound(Snd::Bell, me + Vec3::Y * 2.0, 1.0));
        }
    }
}
impl Shift {
    /// Il posto dell'obiettivo che chi sta in `p` può usare adesso. Uno alla volta.
    pub fn near_post(&self, p: Vec3) -> Option<usize> {
        if self.quest.busy().is_some() {
            return None;
        }
        self.quest.posts.iter().position(|q| q.state == State::Shut && q.at.distance(p) < REACH)
    }
}
