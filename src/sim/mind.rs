//! La testa dei nemici: chi ha notato chi gioca, chi avvisa gli altri, chi gira attorno e chi attacca.
//!
//! Nessuno parte all'attacco appena nasce. Un nemico tranquillo pascola attorno al suo posto; quando vede o sente
//! chi gioca si alza e chiama, e solo se finisce il verso i vicini lo sanno.
//!
//! Da lì in poi ognuno decide da sé, e ci ripensa ogni pochi secondi: caricare, girare attorno, fare una finta,
//! mettersi in agguato. Contano il suo carattere (`temper`, che non cambia mai) e il momento: chi gioca è girato,
//! sta ricaricando, è ferito. Quanti attaccano insieme ha un tetto, uno solo per tutte le specie (`budget`):
//! gli altri aspettano, in giro, ognuno a modo suo. Ogni specie fa le stesse scelte con un corpo diverso:
//! - la pulce saltella al largo, arriva a zig-zag, scarta quando la si mira, morde da dove non si guarda e scappa;
//! - lo scorticato cammina di fianco stringendo il cerchio, taglia la strada a chi corre, e dopo il colpo sfila oltre;
//! - il rigattiere bada alla sua roba, avverte una volta, e poi viene avanti dritto senza più fermarsi.
use super::flayed::{Act, flat};
use super::flea::{self, Goal};
use super::{Arm, DT, Ev, Mode, Out, Player, Snd, World, wrap};
use bevy::math::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Di che umore è un nemico.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mood {
    /// Pascola: non sa che c'è qualcuno.
    #[default]
    Calm,
    /// Ha appena notato chi gioca, o ha sentito la chiamata di un compagno.
    Alert,
    /// Gli gira attorno.
    Stalk,
    /// Attacca.
    Hunt,
}

/// Cosa ha deciso di fare un nemico che ha notato chi gioca.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Plan {
    /// Gira attorno e aspetta.
    #[default]
    Circle,
    /// Va dritto addosso.
    Charge,
    /// Parte come se caricasse, poi scarta di lato.
    Feint,
    /// Si nasconde o si tiene lontano, fermo, finché non viene il momento.
    Lurk,
}

/// Un ordine per chi cammina: dove andare, dove guardare, quanto in fretta. Con un ordine non si attacca.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Order {
    pub go: Vec3,
    pub look: Vec3,
    /// Metri al secondo da sano.
    pub pace: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Mind {
    pub mood: Mood,
    /// Secondi in questo umore.
    pub t: f32,
    /// Il posto attorno a cui pascola. Si fissa dove nasce.
    pub home: Option<Vec3>,
    /// Pattuglia: ogni tanto sposta il suo posto verso chi gioca, senza sapere che è lì.
    pub roams: bool,
    /// I due capi del giro di una pattuglia.
    beat: Option<[Vec3; 2]>,
    /// Per quanti secondi ancora corre dove l'ha chiamato la campana.
    drawn: f32,
    /// Mandato da un nido: finché non arriva sotto non perde le tracce.
    sent: bool,
    /// Accerchia: da che parte di chi gioca deve mettersi, come angolo, e quando si stringe tutti insieme.
    wing: Option<(f32, f32)>,
    /// Sta girando al largo: per adesso la strada più corta non gli interessa.
    pub aside: bool,
    /// Fa parte di un'orda: non perde mai le tracce.
    horde: bool,
    /// Sospetto, 0..1: a uno ha capito.
    pub hunch: f32,
    /// Ferito in questo passo: sa subito da dove.
    pub stung: bool,
    /// È lui a dover avvisare gli altri.
    pub caller: bool,
    /// Secondi prima che gli arrivi la chiamata di un compagno.
    news: Option<f32>,
    seen: bool,
    /// Secondi da quando ha visto chi gioca l'ultima volta.
    pub lost: f32,
    /// Dove sta pascolando, e quanto ci resta.
    graze: Option<Vec3>,
    rest: f32,
    /// Raggio del cerchio, che si stringe, e angolo attorno alla preda.
    pub ring: f32,
    pub slot: f32,
    pub plan: Plan,
    /// Secondi prima di ripensarci.
    pub mull: f32,
    /// Dove sta in agguato.
    lair: Option<Vec3>,
    /// Colpi dati in questa carica.
    pub blows: u32,
    /// Secondi in cui, dopo il colpo, passa oltre.
    pub pass: f32,
    /// Dolore e compagni visti morire, 0..1: passa col tempo. I prudenti stanno più larghi, gli impulsivi si buttano.
    pub fear: f32,
    /// Secondi prima che possa scartare di nuovo.
    pub dodge: f32,
    /// In che strato della folla sta: 0 combatte e decide, dall'uno in su preme da dietro finché davanti si libera un posto.
    pub layer: u8,
}

/// Oltre questa distanza chi non sa niente non vede.
const SIGHT: f32 = 26.0;
/// Entro questa se ne accorge anche di spalle.
const CLOSE: f32 = 5.0;
/// Gli spari si sentono fin qui; una lama molto meno.
pub const HEAR: f32 = 20.0;
const HEAR_BLADE: f32 = 7.0;
/// La chiamata arriva più lontano degli spari: per questo conviene zittire chi chiama.
pub const CRY: f32 = 32.0;
/// Secondi di verso prima che la chiamata parta.
pub const CRY_FOR: f32 = 0.75;
/// Se ne dimentica chi resta così lontano, e senza vederlo, per tanti secondi.
/// Passo svelto di chi gira attorno, da sano.
const TROT: f32 = 3.9;
/// Quanto corre in più una folla che deve ancora arrivare sotto.
const RUSH: f32 = 2.2;
const FORGET: (f32, f32) = (48.0, 9.0);
/// Ogni quanti passi ognuno guarda se la strada è libera: costa, e non serve di più.
const BLINK: u32 = 10;
/// Un calmo così lontano non si muove nemmeno: nessuno lo vede.
const ASLEEP: f32 = 70.0;

impl Mind {
    /// I posti che ricorda si spostano con ciò che li porta.
    pub fn ferry(&mut self, d: &rapier3d::prelude::Pose) {
        let beat = self.beat.iter_mut().flatten();
        beat.chain([&mut self.home, &mut self.graze, &mut self.lair].into_iter().flatten()).for_each(|p| *p = d.transform_point(*p));
    }
    /// Uscito da un nido o da un portale: sa già tutto.
    pub fn awake() -> Mind {
        Mind { mood: Mood::Stalk, ring: 9.0, mull: 1.5, ..Default::default() }
    }
    /// Uno dell'orda che un nido avvisato manda contro chi gioca, per quanto sia lontano.
    pub fn sent() -> Mind {
        Mind { sent: true, ..Mind::awake() }
    }
    /// Come `sent`, ma prima si mette al largo all'angolo `a` attorno a chi gioca, e aspetta lì fino a `until`:
    /// l'orda si chiude tutta insieme, da ogni parte.
    pub fn wing(a: f32, until: f32) -> Mind {
        Mind { wing: Some((wrap(a), until)), horde: true, ..Mind::sent() }
    }
    /// Dove deve stare chi aggira `c`. Se chi gioca gli va incontro arretra nella foschia; se se lo trova addosso, attacca.
    fn skirt(&mut self, at: Vec3, c: Vec3, time: f32) -> Option<Vec3> {
        let (to, until) = self.wing?;
        let d = flat(at - c);
        let turn = wrap(to - angle(d));
        // chi non è ancora dalla sua parte ha qualche secondo in più
        if time > until && turn.abs() < 0.5 || time > until + 6.0 || d.length() < 14.0 {
            self.wing = None;
            self.slot = to;
            return None;
        }
        // ancora lontano: la strada più breve, come tutti
        if d.length() > WIDE + 12.0 {
            return Some(c);
        }
        let a = angle(d) + turn.clamp(-0.45, 0.45);
        // chi è arrivato non sta fermo: va e viene al limite della vista
        let deep = temper((at.x * 7.0 + at.z * 13.0) as i32 as u32 & 3);
        Some(c + spoke(a + 0.10 * (time * 0.8 + to * 5.0).sin()) * (WIDE + 4.0 * deep))
    }
    /// Una pattuglia: gira la zona senza sapere di chi gioca.
    pub fn patrol(from: Vec3, to: Vec3) -> Mind {
        Mind { roams: true, home: Some(to), beat: Some([to, from]), t: 9.0, ..Default::default() }
    }
    /// Chiamato da una campana: ci corre, e quando tace torna da dov'era venuto.
    pub fn drawn(from: Vec3, to: Vec3, long: f32) -> Mind {
        Mind { drawn: long, aside: long > 0.0, ..Mind::patrol(from, to) }
    }
    /// Dove sta correndo, se è stato chiamato e non è ancora arrivato.
    fn called(&mut self, at: Vec3) -> Option<Vec3> {
        if self.drawn <= 0.0 {
            return None;
        }
        self.drawn -= DT;
        self.aside = self.drawn > 0.0;
        self.home.filter(|h| flat(*h - at).length() > 3.0)
    }
    /// Dove sta andando una pattuglia.
    pub fn bound(&self) -> Option<Vec3> {
        self.beat.map(|b| b[0])
    }
    pub fn turn(&mut self, m: Mood) {
        if self.mood != m {
            (self.mood, self.t) = (m, 0.0);
        }
    }
    /// Ha notato chi gioca, o ha capito che c'è.
    pub fn aware(&self) -> bool {
        self.mood != Mood::Calm
    }
    /// Dove pascola: un punto vicino a casa, poi una sosta, poi un altro.
    fn wander(&mut self, at: Vec3, reach: f32, rng: &mut super::Rng) -> Option<Vec3> {
        let home = *self.home.get_or_insert(at);
        self.rest -= DT;
        if let Some(g) = self.graze {
            if flat(g - at).length() > 0.6 && self.rest > 0.0 {
                return Some(g);
            }
            self.graze = None;
            self.rest = 1.2 + 3.2 * rng.f();
        }
        if self.rest > 0.0 {
            return None;
        }
        let a = rng.f() * TAU;
        let far = if flat(home - at).length() > reach + 2.0 { 0.0 } else { reach * rng.f().sqrt() };
        self.graze = Some(home + vec3(a.sin(), 0.0, a.cos()) * far);
        // non ci arriva: prima o poi lascia perdere
        self.rest = 6.0 + flat(home - at).length();
        self.graze
    }
}

/// Da che parte guarda chi gioca, sul piano.
pub(super) fn view(p: &Player) -> Vec3 {
    vec3(-p.yaw.sin(), 0.0, -p.yaw.cos())
}
fn angle(d: Vec3) -> f32 {
    d.x.atan2(d.z)
}
fn spoke(a: f32) -> Vec3 {
    vec3(a.sin(), 0.0, a.cos())
}

/// Quanti possono attaccare insieme, su `n` che lo sanno: scorticati e pulci si dividono gli stessi posti.
pub fn budget(n: usize) -> usize {
    (1 + n / 5).min(6) + (n.saturating_sub(30) / 12).min(6)
}
impl super::Player {
    /// A terra, o appena rialzato e ancora senza fiato.
    fn floored(&self) -> bool {
        self.limp.is_some() || self.steady > 0.0
    }
}
/// Toglie uno a chi è di troppo; falso quando non ce n'è più.
fn k_over(over: &mut usize) -> bool {
    let some = *over > 0;
    *over = over.saturating_sub(1);
    some
}
/// Quanti scorticati saltano addosso nello stesso momento.
const LEAPS: usize = 3;
/// Chi gioca è a terra, o si è appena rialzato, e non può difendersi: la folla gli si stringe attorno, ma lo mordono in pochi.
fn mercy(places: usize, down: bool) -> usize {
    if down { (places / 3).max(1) } else { places }
}
/// Quanti ne tiene ogni strato attorno a chi gioca, e quanto sta più larga la fila rispetto alla prima.
const FILES: [(usize, f32); 4] = [(24, 0.0), (40, 5.5), (70, 11.0), (usize::MAX, 17.0)];
/// Quanto è una folla, 0..1: da sei in su si fanno coraggio a vicenda, corrono sotto e si nascondono meno.
pub fn tide(n: usize) -> f32 {
    ((n as f32 - 6.0) / 12.0).clamp(0.0, 1.0)
}
/// Quanto stanno lontane le pulci da chi gioca, in metri.
pub(super) const AWAY: f32 = 11.0;

/// A che distanza l'orda gli gira attorno: appena oltre la foschia, dove si intravede e basta.
const WIDE: f32 = 52.0;

/// Secondi di furia da quando l'orda si chiude.
const FURY: f32 = 16.0;

/// Il carattere di un nemico, da 0 prudente a 1 impulsivo. È suo dalla nascita.
pub fn temper(id: u32) -> f32 {
    super::voxel::hash3(bevy::math::IVec3::new(id as i32, 3, 11), 77)
}

/// Il carattere cambiato da ciò che ha passato: `fear` spinge ognuno dalla parte verso cui già pende.
fn nerve(id: u32, fear: f32) -> f32 {
    let t = temper(id);
    (t + (t - 0.5) * 1.4 * fear - 0.12 * fear).clamp(0.0, 1.0)
}

/// Il momento, visto da uno di loro.
struct Moment {
    /// C'è ancora posto tra chi attacca.
    room: bool,
    /// Chi gioca è girato, ricarica o è messo male.
    open: bool,
    dist: f32,
    /// Quanti altri lo stanno braccando.
    others: usize,
    /// Quanto è ancora in forze per saltare e correre, 0..1.
    fit: f32,
}
fn decide(m: &mut Mind, id: u32, now: &Moment, rng: &mut super::Rng) {
    // il dolore toglie coraggio ai prudenti; gli impulsivi si infuriano
    let hot = nerve(id, m.fear);
    let tide = tide(now.others + 1);
    let eager = if now.room && now.dist < 13.0 + 11.0 * tide {
        (0.15 + 1.6 * hot) * if now.open { 3.0 } else { 1.0 }
    } else {
        0.0
    };
    // da solo non ha nessuno che lo copra: niente agguati lunghi, prima o poi si butta
    let alone = now.others == 0;
    let mut weigh = [
        (Plan::Circle, 1.0),
        (Plan::Charge, eager * if alone { 1.6 } else { 1.0 + 2.0 * tide }),
        (Plan::Feint, if now.dist < 12.0 && now.fit > 0.75 { 0.35 + 0.5 * hot } else { 0.0 }),
        (
            Plan::Lurk,
            if alone || now.dist < 6.0 || now.dist > 16.0 {
                0.0
            } else {
                (1.1 + m.fear) * (1.0 - hot) * (1.0 - 0.6 * tide)
            },
        ),
    ];
    // non rifà subito la stessa cosa, a parte girare attorno
    for w in weigh.iter_mut().filter(|w| w.0 == m.plan && w.0 != Plan::Circle) {
        w.1 *= 0.2;
    }
    let mut pick = rng.f() * weigh.iter().map(|w| w.1).sum::<f32>();
    m.plan = weigh
        .iter()
        .find(|w| {
            pick -= w.1;
            pick <= 0.0
        })
        .map_or(Plan::Circle, |w| w.0);
    m.lair = None;
    m.mull = match m.plan {
        Plan::Circle => 2.0 + 2.5 * rng.f(),
        Plan::Charge => 6.0,
        Plan::Feint => 3.0,
        Plan::Lurk => 5.0 + 4.0 * rng.f(),
    };
    // in una folla ci si pensa meno
    if m.plan != Plan::Charge {
        m.mull *= 1.0 - 0.45 * tide;
    }
}

impl World {
    /// Niente in mezzo tra due punti?
    pub fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let d = to - from;
        let l = d.length();
        if l < 0.1 {
            return true;
        }
        let d = d / l;
        self.soil.raycast(from, d, l - 0.2).is_none()
            && !self.props.blocks(from, d, l)
    }

    /// Cosa nota uno dei nemici. Restituisce vero se in questo passo ha capito da solo.
    fn feel(&self, m: &mut Mind, id: u32, at: Vec3, high: f32, face: Vec3) -> bool {
        m.t += DT;
        m.lost += DT;
        m.pass -= DT;
        m.dodge -= DT;
        m.fear = (m.fear + if m.stung { 0.10 } else { 0.0 } - 0.05 * DT).clamp(0.0, 1.0);
        let p = &self.players[self.nearest(at)];
        let to = flat(p.pos - at);
        let d = to.length();
        let there = p.hp > 0.0 && !p.drop;
        // chi è già in caccia non si fa fermare dalla pioggia né dal buio
        let dim = if m.aware() { 1.0 } else { self.air.sight() };
        if (self.tick + id).is_multiple_of(BLINK) {
            let facing = d < CLOSE || m.aware() || face.dot(to / d.max(0.01)) > 0.2;
            m.seen = there && facing && d < SIGHT * dim && self.sees(at + Vec3::Y * high, p.pos + Vec3::Y * 1.3);
        }
        m.sent &= d > 30.0 || m.horde;
        if m.seen || m.sent {
            m.lost = 0.0;
        }
        if m.aware() {
            if d > FORGET.0 && m.lost > FORGET.1 && there {
                // ha perso le tracce: resta dov'è
                *m = Mind { home: Some(at), roams: m.roams, beat: m.beat, ..Default::default() };
            }
            return false;
        }
        // da lontano ci mette un paio di secondi, da vicino un attimo
        m.hunch += if m.seen { 0.5 + 4.0 * (1.0 - d / SIGHT).max(0.0).powi(2) } else { -0.35 } * DT;
        let loud = if p.arm == Arm::Scraper { HEAR_BLADE } else { HEAR } * self.air.hearing();
        if std::mem::take(&mut m.stung) || there && p.since_shot == 0.0 && d < loud {
            m.hunch = 1.0;
        }
        m.hunch = m.hunch.clamp(0.0, 1.0);
        if let Some(t) = &mut m.news {
            *t -= DT;
            if *t <= 0.0 {
                (m.news, m.caller) = (None, false);
                m.turn(Mood::Alert);
            }
            return false;
        }
        m.hunch >= 1.0
    }

    /// I sensi di tutti, e le chiamate.
    pub(super) fn sense(&mut self, out: &mut Out) {
        let mut minds: Vec<(Vec3, f32, Vec3, u32, Mind)> = vec![];
        let (a, b) = (self.pack.len(), self.pack.len() + self.fleas.len());
        for f in &mut self.pack {
            let m = std::mem::take(&mut f.mind);
            let m = if f.mode == Mode::Fight { m } else { Mind::default() };
            minds.push((f.pos, 0.7, f.forward(), f.id, m));
        }
        for f in &mut self.fleas {
            let m = std::mem::take(&mut f.mind);
            let m = if f.mode == Mode::Fight { m } else { Mind::default() };
            minds.push((f.pos, 0.4, -spoke(f.yaw), f.id, m));
        }
        for h in &mut self.hoard {
            let m = std::mem::take(&mut h.mind);
            let m = if h.mode == Mode::Fight { m } else { Mind::default() };
            minds.push((h.pos, 1.2, h.forward(), h.id, m));
        }
        let live = |k: usize| match k {
            k if k < a => self.pack[k].mode == Mode::Fight && self.pack[k].still <= 0.0,
            k if k < b => self.fleas[k - a].mode == Mode::Fight && self.fleas[k - a].still <= 0.0,
            _ => self.hoard[k - b].mode == Mode::Fight && self.hoard[k - b].still <= 0.0,
        };
        let live: Vec<bool> = (0..minds.len()).map(live).collect();
        let mut woke = vec![];
        for (k, (at, high, face, id, m)) in minds.iter_mut().enumerate() {
            m.home.get_or_insert(*at);
            if live[k] && self.feel(m, *id, *at, *high, *face) {
                woke.push(k);
            }
        }
        for k in woke {
            // il rigattiere non avvisa nessuno; degli altri chiama uno solo, chi gli sta accanto lo aspetta
            let at = minds[k].0;
            let heard = minds.iter().any(|o| o.4.caller && o.4.mood == Mood::Alert && o.0.distance(at) < 14.0);
            let m = &mut minds[k].4;
            (m.caller, m.news) = (k < b && !heard, None);
            m.turn(Mood::Alert);
        }
        // la chiamata parte solo se chi grida arriva in fondo
        for k in 0..b {
            let calls = minds[k].4.caller && minds[k].4.mood == Mood::Alert;
            let up = if k < a { self.pack[k].act == Act::Alarm } else { self.fleas[k - a].act == flea::Act::Alarm };
            if !calls || !up || minds[k].4.t < CRY_FOR {
                continue;
            }
            let at = minds[k].0;
            minds[k].4.caller = false;
            let mut n = 0;
            for (j, o) in minds.iter_mut().enumerate().take(b) {
                let d = o.0.distance(at);
                if live[j] && !o.4.aware() && o.4.news.is_none() && d < CRY {
                    // l'allarme corre: prima i vicini, poi i lontani
                    o.4.news = Some(0.15 + d / 34.0 + 0.3 * self.rng.f());
                    n += 1;
                }
            }
            if n > 0 {
                out.ev.push(Ev::Label("The call went out: now the others know where you are".into()));
            }
        }
        // gli strati, tre volte al secondo: conta chi è più vicino, ma chi è già davanti cede il posto malvolentieri
        if self.tick.is_multiple_of(20) {
            for (k, (at, .., m)) in
                minds.iter_mut().enumerate().filter(|(_, o)| !matches!(o.4.mood, Mood::Stalk | Mood::Hunt))
            {
                // chi non sa niente non è in nessuna fila: qui conta solo quanto lo si vede da vicino
                let d = flat(self.players[self.nearest(*at)].pos - *at).length() + if m.layer > 0 { 2.0 } else { 0.0 };
                m.layer = [16.0, 28.0, 42.0].iter().filter(|s| k < b && d > **s).count() as u8;
            }
            for who in 0..self.players.len() {
                let c = self.players[who].pos;
                let mut line: Vec<(f32, usize)> = minds[..b]
                    .iter()
                    .enumerate()
                    .filter(|(k, o)| {
                        live[*k] && matches!(o.4.mood, Mood::Stalk | Mood::Hunt) && self.nearest(o.0) == who
                    })
                    .map(|(k, o)| (flat(o.0 - c).length() + 2.0 * o.4.layer as f32, k))
                    .collect();
                line.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut line = line.into_iter();
                for (n, (size, _)) in FILES.iter().enumerate() {
                    let size = if n == 0 && self.raging() { size * 3 } else { *size };
                    line.by_ref().take(size).for_each(|(_, k)| minds[k].4.layer = n as u8);
                }
            }
        }
        for (k, (.., m)) in minds.into_iter().enumerate() {
            match k {
                k if k < a => self.pack[k].mind = m,
                k if k < b => self.fleas[k - a].mind = m,
                _ => self.hoard[k - b].mind = m,
            }
        }
    }

    /// Il prossimo passo di chi gira al largo: le strade note portano solo da chi gioca, qui si va a vista, scartando
    /// da un lato o dall'altro finché c'è via libera.
    fn round(&self, m: &mut Mind, at: Vec3, c: Vec3) -> Option<Vec3> {
        m.aside = false;
        let to = m.skirt(at, c, self.time)?;
        if to == c {
            return Some(c);
        }
        m.aside = true;
        let d = flat(to - at);
        let ahead = angle(d);
        let long = d.length().min(12.0);
        [0.0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9]
            .iter()
            .map(|a| self.soil.on(at + spoke(ahead + a) * long))
            .find(|p| self.paths.clear(&self.soil, at, *p))
            .or(Some(at))
    }
    /// L'orda di un nido si sta chiudendo: per qualche secondo attaccano in molti di più.
    pub(super) fn raging(&self) -> bool {
        (0.0..FURY).contains(&(self.time - self.close))
    }

    /// Chi vede morire un compagno lì accanto se lo ricorda.
    pub(super) fn grieve(&mut self, at: Vec3, big: bool) {
        let k = if big { 0.30 } else { 0.12 };
        let near = |p: Vec3| p.distance(at) < 9.0;
        self.pack.iter_mut().filter(|f| near(f.pos)).for_each(|f| f.mind.fear += k * 0.7);
        self.fleas.iter_mut().filter(|f| near(f.pos)).for_each(|f| f.mind.fear += k);
    }

    /// Lontano da tutti e all'oscuro di tutto: si può lasciare fermo.
    pub(super) fn asleep(&self, m: &Mind, at: Vec3) -> bool {
        !m.aware() && m.drawn <= 0.0 && self.players.iter().all(|p| p.pos.distance(at) > ASLEEP)
    }

    /// Le pattuglie vanno avanti e indietro tra due posti della mappa: si incontrano, non cercano nessuno.
    fn patrol(&self, m: &mut Mind, at: Vec3) {
        if m.mood == Mood::Calm
            && m.drawn <= 0.0
            && let Some([a, b]) = m.beat
            && flat(a - at).length() < 7.0
        {
            (m.beat, m.home, m.graze) = (Some([b, a]), Some(b), None);
        }
    }

    /// Un posto da cui chi gioca non lo vede, non troppo lontano. Se non c'è, uno lontano dal suo sguardo.
    fn hideout(&mut self, at: Vec3, c: Vec3, face: Vec3, high: f32) -> Vec3 {
        let mut best = (f32::MAX, at);
        for _ in 0..7 {
            let a = angle(at - c) + self.rng.s() * 1.5;
            let p = self.soil.on(c + spoke(a) * (8.5 + 5.0 * self.rng.f()));
            if self.props.probe(p, 0.7, 0.1, 1.0).is_some() || self.paths.way(&self.soil, at, p, 0) != p {
                continue;
            }
            let hidden = !self.sees(c + Vec3::Y * 1.5, p + Vec3::Y * high);
            let cost = flat(p - at).length() + if hidden { 0.0 } else { 9.0 + 5.0 * face.dot(spoke(a)) };
            if cost < best.0 {
                best = (cost, p);
            }
        }
        best.1
    }
    /// Quanti braccano chi gioca, e quanti lo stanno attaccando adesso.
    fn press(&self) -> (usize, usize) {
        let aware = |m: &Mind| matches!(m.mood, Mood::Stalk | Mood::Hunt);
        // le pulci non contano: a chi gioca non saltano mai addosso
        let all = self.pack.iter().filter(|f| aware(&f.mind)).count();
        (all, self.pack.iter().filter(|f| f.mind.mood == Mood::Hunt).count())
    }

    // ------------------------------------------------------------ scorticati

    /// Ordini al branco.
    pub(super) fn lead(&mut self, out: &mut Out) {
        let crowd = self.press().0;
        for who in 0..self.players.len() {
            let p = &self.players[who];
            let (c, v, face, hp) = (p.pos, flat(p.vel), view(p), p.hp);
            let busy = p.kit.busy();
            // tre salti insieme si schivano, sei no
            let queue = self.pack.iter().filter(|f| f.leaping()).count() >= LEAPS;
            let mut ring: Vec<usize> = vec![];
            for i in 0..self.pack.len() {
                let at = self.pack[i].pos;
                if self.nearest(at) != who || self.pack[i].mode != Mode::Fight {
                    continue;
                }
                let mut m = std::mem::take(&mut self.pack[i].mind);
                self.patrol(&mut m, at);
                let f = &mut self.pack[i];
                f.order = None;
                f.haste = 0.9 * tide(crowd);
                (f.prey, f.queue) = (v, queue);
                let call = if m.mood == Mood::Calm { m.called(at) } else { None };
                match m.mood {
                    Mood::Calm if call.is_some() => {
                        // la strada per la campana sta in coda a quelle per chi gioca
                        let go = self.paths.way(&self.soil, at, call.unwrap(), self.players.len());
                        f.order = Some(Order { go, look: go, pace: TROT + RUSH });
                    }
                    Mood::Calm => {
                        let to = m.wander(at, 5.0, &mut self.rng);
                        // da fermo gira il muso di qua e di là, in cerca di un odore
                        let sniff = at - spoke(f.yaw + 0.9 * (m.t * 0.8 + at.x).sin());
                        let pace = if m.roams { 1.9 } else { 1.0 };
                        let far = to.map(|g| self.paths.way(&self.soil, at, g, who)).filter(|g| Some(*g) == to);
                        let go = far.or(to).unwrap_or(at);
                        let look = if to.is_some() { go } else { sniff };
                        f.order = Some(Order { go, look, pace: if to.is_some() { pace } else { 0.0 } });
                    }
                    Mood::Alert => {
                        f.order = Some(Order { go: at, look: c, pace: 0.0 });
                        let calls = m.caller && matches!(f.act, Act::Run | Act::Idle | Act::Alarm);
                        if calls && f.act != Act::Alarm {
                            f.alarm();
                            m.t = 0.0;
                            out.ev.push(Ev::Sound(Snd::Call, f.center(), 1.0));
                            out.ev.push(Ev::Label("It has seen you: drop it before it finishes calling".into()));
                        }
                        let wait = 0.45 + 0.5 * (super::own(f.id) * 0.37).fract();
                        if !m.caller && m.t > wait && f.act != Act::Alarm || m.t > 1.6 {
                            m.caller = false;
                            m.turn(Mood::Stalk);
                            m.ring = flat(at - c).length().clamp(6.0, 11.0);
                            m.slot = angle(at - c);
                        }
                    }
                    Mood::Stalk | Mood::Hunt => {
                        if m.ring == 0.0 {
                            (m.ring, m.slot) = (flat(at - c).length().clamp(6.0, 9.0), angle(at - c));
                        }
                        ring.push(i)
                    }
                }
                self.pack[i].mind = m;
            }
            if hp <= 0.0 {
                // niente più da cacciare: ognuno torna a pascolare lì attorno
                for &i in &ring {
                    let at = self.pack[i].pos;
                    self.pack[i].mind = Mind { home: Some(at), ..Default::default() };
                    self.pack[i].order = Some(Order { go: at, look: at + self.pack[i].forward(), pace: 0.0 });
                }
                continue;
            }
            // ognuno il suo lato, senza incrociarsi: si ordinano come stanno già, visti da chi gioca
            let front = angle(face);
            ring.sort_by(|&a, &b| {
                let s = |i: usize| wrap(angle(self.pack[i].pos - c) - front);
                s(a).total_cmp(&s(b))
            });
            let n = ring.len();
            let (all, hot) = self.press();
            // con tante pulci in giro un posto resta a loro
            let raging = self.raging();
            let easing = self.players[who].strain.easing();
            let places = if easing { (1 + all / 20) << raging as u32 } else { budget(all) << raging as u32 };
            let places = mercy(places, self.players[who].floored());
            let mut over = hot.saturating_sub(places);
            let mut left = places.saturating_sub(hot).min((3 + all / 15) << raging as u32);
            if all > n && places > 1 && !self.fleas.iter().any(|f| f.biting()) {
                left = left.saturating_sub(1);
            }
            // decide prima chi non è guardato
            let mut line: Vec<usize> = (0..n).collect();
            line.sort_by(|&a, &b| {
                let s = |k: usize| face.dot(flat(self.pack[ring[k]].pos - c).normalize_or_zero());
                s(a).total_cmp(&s(b))
            });
            for k in line {
                let i = ring[k];
                let at = self.pack[i].pos;
                let near = self.paths.way(&self.soil, at, c, who);
                let open = near == c;
                let mut m = std::mem::take(&mut self.pack[i].mind);
                let skirt = self.round(&mut m, at, c);
                let f = &mut self.pack[i];
                let d = flat(at - c);
                let dist = d.length();
                let seen = face.dot(d / dist.max(0.01)) > 0.4;
                let hot = nerve(f.id, m.fear);
                let [l, r] = f.sides();

                if m.stung && m.mood == Mood::Stalk && !f.mad() {
                    // colpito: l'impulsivo si butta, il prudente scarta di lato
                    if hot > 0.45 && left > 0 {
                        left -= 1;
                        m.turn(Mood::Hunt);
                        m.blows = 0;
                    } else if m.pass <= 0.0 {
                        m.pass = 0.7;
                        m.slot = wrap(m.slot + if f.id.is_multiple_of(2) { 0.9 } else { -0.9 });
                    }
                }
                m.stung = false;
                // chi è ridotto male o brucia non aspetta più niente
                // ma anche lui aspetta che si liberi un posto, a meno che bruci: se no ogni ferito in più era un attacco in più
                if f.mad() && m.mood == Mood::Stalk && (left > 0 || f.burning) {
                    left = left.saturating_sub(1);
                    m.turn(Mood::Hunt);
                }
                if easing && m.mood == Mood::Hunt && k_over(&mut over) && !f.burning && dist > 3.0 && matches!(f.act, Act::Run) {
                    // il momento di respiro: chi non è già sotto si riallarga
                    m.turn(Mood::Stalk);
                    (m.plan, m.mull) = (Plan::Circle, 1.5);
                }
                let most = 1 + (hot > 0.6) as u32;
                if m.mood == Mood::Hunt && m.blows >= most && !f.mad() && matches!(f.act, Act::Run) {
                    // ha colpito: gli sfila accanto e si rimette in giro dall'altra parte
                    m.turn(Mood::Stalk);
                    (m.blows, m.pass, m.ring, m.mull) = (0, 1.2, 7.0, 1.5);
                    m.plan = Plan::Circle;
                    m.slot = wrap(angle(d) + if self.rng.f() < 0.5 { 1.5 } else { -1.5 });
                }
                if m.layer > 0 && m.mood == Mood::Hunt && !f.mad() && dist > 8.0 && matches!(f.act, Act::Run) {
                    // superato da altri mentre arrivava: rientra nella sua fila
                    m.turn(Mood::Stalk);
                    m.mull = 1.0;
                }
                if m.mood == Mood::Stalk {
                    m.mull -= DT;
                    if m.layer > 0 || skirt.is_some() {
                        // non tocca ancora a lui: preme da dietro
                        (m.plan, m.mull) = (Plan::Circle, m.mull.max(0.3));
                    }
                    let now = Moment {
                        room: left > 0,
                        open: !seen || busy || hp < 45.0,
                        dist,
                        others: all - 1,
                        fit: f.fit(),
                    };
                    // in un passaggio stretto non c'è posto per girare attorno
                    if open && dist < 7.0 && f.blocked() > 1.2 && now.room {
                        (m.plan, m.mull) = (Plan::Charge, 4.0);
                    } else if m.mull <= 0.0
                        || m.plan == Plan::Lurk && now.open && now.room && dist < 12.0 && m.mull < 4.0
                    {
                        decide(&mut m, f.id, &now, &mut self.rng);
                    }
                    if m.plan == Plan::Charge && m.pass <= 0.0 {
                        if left > 0 && f.ready() && dist < 14.0 + 11.0 * tide(all) {
                            left -= 1;
                            m.turn(Mood::Hunt);
                            m.blows = 0;
                            out.ev.push(Ev::Sound(Snd::Roar, at, 0.5));
                        } else if left == 0 {
                            m.plan = Plan::Circle;
                            m.mull = 1.0;
                        }
                    }
                    if m.plan == Plan::Lurk && m.lair.is_none() {
                        m.lair = Some(self.hideout(at, c, face, 0.6));
                    }
                }
                let f = &mut self.pack[i];
                if m.mood == Mood::Stalk {
                    // da solo dondola da un lato all'altro; in tanti si spartiscono il giro
                    let off = if n == 1 {
                        1.7 * (m.t * 0.42 + super::own(f.id)).sin()
                    } else {
                        ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * 2.7
                    };
                    // una folla non è un cerchio: ognuno ha il suo scarto, d'angolo e di distanza, e ci vaga piano
                    let (own, deep) = (temper(f.id ^ 0x2a51) - 0.5, temper(f.id ^ 0x71c3));
                    let loose = tide(all);
                    let off = off + loose * (1.1 * own + 0.3 * (m.t * 0.23 + own * 40.0).sin());
                    let stray = loose * deep * if m.layer > 0 { 6.5 } else { 2.6 };
                    // azzoppato da un lato gira dalla parte delle zampe buone, che spingono meglio
                    let off = off + (l - r) * 1.2;
                    if m.pass <= 0.0 {
                        let want = wrap(front + off - m.slot);
                        m.slot = wrap(m.slot + want.clamp(-0.55 * DT, 0.55 * DT));
                    }
                    if dist < m.ring + 3.0 {
                        let least = 5.0 + 1.6 * (1.0 - hot) + 1.5 * m.fear + FILES[m.layer as usize].1 + stray + if easing { 3.0 } else { 0.0 };
                        // chi avanza di fila non ci mette mezzo minuto; chi torna indietro si allarga piano
                        m.ring = if m.ring > least {
                            (m.ring - if m.ring > least + 3.0 { 2.5 } else { 0.35 } * DT).max(least)
                        } else {
                            (m.ring + 1.5 * DT).min(least)
                        };
                    }
                    // ci gira attorno, non gli passa in mezzo ai piedi
                    let now = angle(d);
                    let turn = wrap(m.slot - now);
                    let a = if dist < m.ring + 2.5 { now + turn.clamp(-0.7, 0.7) } else { m.slot };
                    let mut spot = c + spoke(a) * m.ring;
                    let flees = v.length() > super::WALK * 1.15;
                    // avanza a scatti, poi si ferma un attimo a guardare
                    let beat = (m.t * 0.42 + super::own(f.id) * 0.31).fract();
                    let mut pace = None;
                    match m.plan {
                        Plan::Lurk => {
                            spot = m.lair.unwrap_or(at);
                            pace = (flat(spot - at).length() < 0.8).then_some(0.0);
                        }
                        Plan::Feint if m.pass <= 0.0 => {
                            // parte a testa bassa, e all'ultimo scarta
                            (spot, pace) = (c, Some(TROT));
                            if dist < 3.9 {
                                m.pass = 0.9;
                                (m.plan, m.mull) = (Plan::Circle, 1.2);
                                m.ring = 6.5;
                                m.slot = wrap(angle(d) + if f.id.is_multiple_of(2) { 1.3 } else { -1.3 });
                                out.ev.push(Ev::Sound(Snd::Grunt, at, 0.8));
                            }
                        }
                        // chi sta sui fianchi taglia la strada a chi corre
                        _ if flees && off.abs() < 1.9 => spot += (v * 1.3).clamp_length_max(8.0),
                        _ => {}
                    }
                    if let Some(s) = skirt {
                        (spot, pace) = (s, Some(TROT + RUSH));
                    }
                    let way = if open || skirt.is_some_and(|s| s != c) { spot } else { near };
                    let gap = flat(way - at).length();
                    let pace = pace.unwrap_or(if !open || gap > 5.0 || flees || m.pass > 0.0 || dist < m.ring - 1.5 {
                        // in tanti, da lontano, si buttano avanti di corsa
                        let rush = RUSH * if raging { 1.6 } else { 1.0 };
                        TROT + rush * tide(all) * ((dist - m.ring - 2.0) / 4.0).clamp(0.0, 1.0)
                    } else if beat > 0.72 {
                        0.0
                    } else if gap > 2.0 {
                        2.8
                    } else {
                        1.9 * (gap / 0.6).min(1.0)
                    });
                    let (go, look) = if m.pass > 0.0 {
                        // sfila di lato verso il suo nuovo posto, a testa bassa
                        let past = c + spoke(m.slot) * 7.5;
                        (past, past)
                    } else {
                        // da lontano corre dritto, da vicino cammina di fianco senza staccargli gli occhi di dosso
                        (way, if !open || dist > m.ring + 5.0 { way } else { c })
                    };
                    f.order = Some(Order { go, look, pace });
                }
                self.pack[i].mind = m;
            }
        }
    }

    // ----------------------------------------------------------------- pulci

    /// Ordini allo sciame: a chi pascola, a chi avvisa, e il cerchio attorno alla preda.
    pub(super) fn herd(&mut self, out: &mut Out) {
        let seats: Vec<u32> = self.rite.iter().flat_map(|r| r.seats.iter().flatten().copied()).collect();
        for who in 0..self.players.len() {
            let p = &self.players[who];
            let (c, v, face, hp, busy) = (p.pos, flat(p.vel), view(p), p.hp, p.kit.busy());
            let aim = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch) * Vec3::NEG_Z;
            let eye = c + Vec3::Y * 1.62;
            let mut free: Vec<usize> = vec![];
            for i in 0..self.fleas.len() {
                let at = self.fleas[i].pos;
                if self.nearest(at) != who || self.fleas[i].mode != Mode::Fight || seats.contains(&self.fleas[i].id) {
                    continue;
                }
                let mut m = std::mem::take(&mut self.fleas[i].mind);
                self.patrol(&mut m, at);
                if hp <= 0.0 && m.aware() {
                    m = Mind { home: Some(at), ..Default::default() };
                }
                let f = &mut self.fleas[i];
                let call = if m.mood == Mood::Calm { m.called(at) } else { None };
                match m.mood {
                    Mood::Calm if call.is_some() => {
                        f.goal = Goal::Dart(self.paths.way(&self.soil, at, call.unwrap(), self.players.len()));
                    }
                    Mood::Calm => {
                        let to = m.wander(at, 4.0, &mut self.rng);
                        let long = if m.roams { 1.9 } else { 0.8 };
                        f.goal = Goal::Graze(to.map_or(at, |g| at + flat(g - at).clamp_length_max(long)));
                    }
                    Mood::Alert => {
                        f.goal = Goal::Graze(at);
                        if m.caller && f.act == flea::Act::Sit {
                            f.alarm(c);
                            m.t = 0.0;
                            out.ev.push(Ev::Sound(Snd::Trill, f.center(), 0.9));
                        }
                        let wait = 0.25 + 0.5 * (super::own(f.id) * 0.37).fract();
                        if !m.caller && m.t > wait && f.act != flea::Act::Alarm || m.t > 1.6 {
                            m.caller = false;
                            m.turn(Mood::Stalk);
                            f.slot = angle(at - c);
                        }
                    }
                    _ => free.push(i),
                }
                self.fleas[i].mind = m;
            }
            let n = free.len();
            free.sort_by(|&a, &b| self.fleas[a].slot.total_cmp(&self.fleas[b].slot));
            let slots: Vec<f32> = free.iter().map(|&i| self.fleas[i].slot).collect();
            for (k, &i) in free.iter().enumerate() {
                // si allarga verso il vuoto più grande: così il cerchio si chiude da solo
                let next = slots[(k + 1) % n] + if k + 1 == n { TAU } else { 0.0 };
                let prev = slots[(k + n - 1) % n] - if k == 0 { TAU } else { 0.0 };
                let f = &mut self.fleas[i];
                f.slot += ((next + prev) * 0.5 - slots[k]) * 2.0 * DT + 0.30 * DT;
                if f.slot > PI {
                    f.slot -= TAU;
                }
                f.rush = tide(n + self.pack.len());
                f.prey = v;
            }
            for &i in &free {
                let mut m = std::mem::take(&mut self.fleas[i].mind);
                let f = &self.fleas[i];
                let (at, id) = (f.pos, f.id);
                let d = flat(at - c);
                let dist = d.length();
                m.stung = false;
                m.mull -= DT;
                let sit = matches!(f.act, flea::Act::Sit);
                let skirt = self.round(&mut m, at, c);
                if (m.layer > 0 || skirt.is_some()) && f.goal != Goal::Strike {
                    (m.plan, m.mull) = (Plan::Circle, m.mull.max(0.3));
                }
                if sit && f.goal != Goal::Strike && m.mull <= 0.0 {
                    let now = Moment {
                        // chiamano i portali e basta: né morsi né finte
                        room: false,
                        open: false,
                        dist,
                        others: n - 1,
                        fit: 0.0,
                    };
                    decide(&mut m, id, &now, &mut self.rng);
                }
                if m.plan == Plan::Lurk && m.lair.is_none() {
                    m.lair = Some(self.hideout(at, c, face, 0.35));
                }
                let f = &mut self.fleas[i];
                // finito con un rivale
                if f.goal == Goal::Strike {
                    f.goal = Goal::Graze(at);
                    (m.plan, m.mull) = (Plan::Circle, 1.6);
                }
                if f.goal != Goal::Strike {
                    // alla larga: sotto tiro delle armi, fuori da quello della lama
                    let r = AWAY
                        + 2.0 * (1.0 - nerve(id, m.fear))
                        + 0.9 * (m.t * 0.7 + f.seed).sin()
                        + FILES[m.layer as usize].1
                        + if m.layer > 0 { 5.0 * temper(id ^ 0x71c3) } else { 0.0 };
                    // chi deve andare dall'altra parte ci gira attorno
                    let now = angle(d);
                    let a = if dist < r + 2.5 { now + wrap(f.slot - now).clamp(-0.9, 0.9) } else { f.slot };
                    let spot = c + spoke(a) * r;
                    f.goal = match m.plan {
                        _ if skirt.is_some() => Goal::Dart(skirt.unwrap()),
                        Plan::Lurk => Goal::Lurk(m.lair.unwrap_or(at)),
                        // troppo vicina: scappa
                        _ if dist < AWAY * 0.6 => Goal::Dart(at + d.normalize_or(Vec3::X) * 5.0),
                        _ if dist > r + 4.0 => Goal::Dart(spot),
                        _ => Goal::Ring(spot),
                    };
                }
                self.fleas[i].mind = m;
                let f = &mut self.fleas[i];
                // presa di mira: si accuccia un attimo e scarta di lato
                let to = f.center() - eye;
                let l = to.length();
                let aimed = (4.5..26.0).contains(&l) && aim.dot(to / l) > (0.03 + 0.30 / l).cos();
                if aimed && f.mind.dodge <= 0.0 && f.act == flea::Act::Sit && f.legs() == 2 {
                    f.mind.dodge = 1.2 + 2.2 * self.rng.f();
                    if self.rng.f() < 0.55 {
                        let side = Quat::from_rotation_y(if self.rng.f() < 0.5 { FRAC_PI_2 } else { -FRAC_PI_2 });
                        f.sidestep(side * flat(to).normalize_or(Vec3::X) * 1.9);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ rigattiere

    /// Umore del rigattiere, e dove andrebbe se nessuno lo disturbasse.
    pub(super) fn grudge(&mut self, h: &mut super::hoarder::Hoarder, who: usize, out: &mut Out) -> Vec3 {
        let p = &self.players[who];
        let (c, at) = (p.pos, h.pos);
        let d = flat(c - at).length();
        let mut m = std::mem::take(&mut h.mind);
        if p.hp <= 0.0 && m.aware() {
            m = Mind { home: Some(at), ..Default::default() };
        }
        let mut goal = c;
        match m.mood {
            Mood::Calm => goal = m.wander(at, 6.0, &mut self.rng).unwrap_or(at),
            Mood::Alert | Mood::Stalk => {
                if m.t <= DT * 1.5 && h.warn() {
                    out.ev.push(Ev::Sound(Snd::Roar, at, 0.7));
                    out.ev.push(Ev::Label("The Hoarder is warning you: stay away from its junk".into()));
                }
                if m.stung || d < 10.0 && m.t > 1.4 || m.t > 9.0 && m.lost < 1.0 {
                    m.turn(Mood::Hunt);
                    out.ev.push(Ev::Sound(Snd::Roar, at, 1.0));
                } else if m.t > 9.0 && m.lost > 4.0 {
                    m = Mind { home: Some(at), ..Default::default() };
                }
            }
            Mood::Hunt => {}
        }
        m.stung = false;
        h.mind = m;
        goal
    }

    /// I pezzi scagliati: finché volano fanno male a chi gioca.
    pub(super) fn run_flung(&mut self, out: &mut Out) {
        for k in (0..self.flung.len()).rev() {
            let (id, age) = &mut self.flung[k];
            *age += DT;
            let (id, age) = (*id, *age);
            let Some(j) = self.chunk(id).filter(|_| age < 2.5) else {
                self.flung.swap_remove(k);
                continue;
            };
            let (at, v) = (self.chunks[j].body.pose.translation, self.chunks[j].vel);
            if age > 0.15 && v.length() < 5.0 {
                self.flung.swap_remove(k);
                continue;
            }
            let hit = (0..self.players.len()).find(|&i| {
                let l = at - self.players[i].pos;
                flat(l).length() < 0.75 && (-0.2..2.0).contains(&l.y)
            });
            if let Some(i) = hit {
                self.flung.swap_remove(k);
                out.hurt.push((flat(v) * 0.45 + Vec3::Y * 2.0, 20.0));
                self.wound(i, out);
            }
        }
    }

    /// Tutti sanno già dov'è chi gioca e attaccano: per le prove che misurano solo il combattimento.
    pub fn rouse(&mut self) {
        let hunt = || Mind { mood: Mood::Hunt, ring: 5.0, ..Default::default() };
        self.pack.iter_mut().for_each(|f| f.mind = hunt());
        self.fleas.iter_mut().for_each(|f| f.mind = Mind { mood: Mood::Stalk, ..hunt() });
        self.hoard.iter_mut().for_each(|h| h.mind = hunt());
    }
}
