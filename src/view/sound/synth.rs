//! Tutti i suoni del gioco, costruiti a strati dal codice: nessun file esterno e nessuna licenza da gestire.
//!
//! Un colpo che soddisfa è fatto di parti diverse: lo schiocco dei primi due millisecondi, la botta bassa, il corpo
//! della materia (i suoi modi di risuonare) e ciò che resta dopo, cioè schegge, gocce, soffio. Ogni ricetta qui sotto
//! le somma su un [`Tape`]. Lo spazio attorno, la distanza e il volume li mette il mixer.
use std::f32::consts::TAU;

pub const RATE: f32 = 48_000.0;

/// Un suono da suonare.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cue {
    // armi
    /// La Caldaia a bassa, media e alta pressione.
    Boiler(u8),
    Punch,
    Casing,
    Vent,
    Latch,
    Drum,
    Swish,
    Heave,
    Wing,
    // ciò che viene colpito
    Flesh,
    Meat,
    Bone,
    Stone,
    Concrete,
    Glass,
    Wood,
    Metal,
    Salt,
    Dirt,
    Goo,
    /// Il rotolo di sporco che si spacca.
    Splash,
    /// La lama calata a terra.
    Slam,
    /// Rimbalzo di un colpo che non entra.
    Ricochet,
    // ciò che si rompe
    Snap,
    Gore,
    Shatter,
    Splinter,
    Crumble,
    Collapse,
    Boom,
    Thud,
    // creature
    Roar,
    Grunt,
    Groan,
    /// Tacche d'osso sfregate: una pulce che avvisa le altre.
    Trill,
    /// Il richiamo di chi chiama il branco.
    Call,
    // miracoli
    HaloOpen,
    HaloFull,
    HaloWeak,
    HaloEmpty,
    /// Un elemento che arriva: numero di `Element`, e se è il colpo grosso.
    El(u8, bool),
    React,
    Parry,
    Gulp,
    Swarm,
    Caw,
    Pulse,
    Found,
    Purify,
    /// Un rintocco per ogni uccisione della serie, sempre più in alto: la variante è la nota.
    Chime,
    /// Una chiazza di sporco che salta via: come `Chime`, la variante è la nota.
    Pop,
    /// Una pulce che scoppia di vapore: ne arrivano a raffica, quindi è corto e asciutto.
    Burst,
    Flame,
    Bell,
    Winch,
    // suoni continui
    LoopFire,
    LoopHiss,
    LoopArc,
    LoopHum,
    /// La lama che spinge lo sporco.
    LoopScrape,
}

/// Quante versioni diverse, forza a cui portare il suono, volume nel gioco.
pub fn spec(c: Cue) -> (usize, f32) {
    use Cue::*;
    match c {
        Boiler(_) => (6, 0.46),
        Punch => (4, 0.95),
        Casing => (6, 0.13),
        Vent => (2, 0.80),
        Latch | Drum => (2, 0.45),
        Swish => (4, 0.50),
        Heave => (2, 0.60),
        Wing => (3, 0.70),
        Flesh => (8, 0.50),
        Meat => (5, 0.74),
        Bone | Stone | Concrete | Wood | Dirt | Goo | Salt => (6, 0.46),
        Glass | Metal => (6, 0.42),
        Ricochet => (6, 0.26),
        Snap => (5, 0.72),
        Gore => (5, 0.88),
        Shatter => (4, 0.62),
        Splinter => (4, 0.66),
        Crumble => (4, 0.62),
        Collapse => (3, 0.90),
        Boom => (3, 1.10),
        Thud => (4, 0.62),
        Roar => (4, 0.72),
        Grunt => (6, 0.44),
        Groan => (4, 0.60),
        Trill => (4, 0.42),
        Call => (3, 0.85),
        HaloOpen => (1, 0.42),
        HaloFull => (2, 0.85),
        HaloWeak => (2, 0.50),
        HaloEmpty => (1, 0.40),
        El(_, true) => (3, 1.0),
        El(_, false) => (4, 0.44),
        React => (2, 0.90),
        Parry => (3, 0.80),
        Gulp => (1, 1.05),
        Swarm => (2, 0.45),
        Caw => (4, 0.50),
        Pulse => (2, 0.40),
        Found => (1, 0.60),
        Purify => (1, 1.0),
        Chime => (8, 0.30),
        Pop => (10, 0.85),
        Burst => (7, 0.62),
        Splash => (3, 0.95),
        Slam => (3, 1.0),
        Flame => (4, 0.28),
        Bell => (1, 0.80),
        Winch => (1, 0.70),
        LoopFire | LoopHiss | LoopArc | LoopHum | LoopScrape => (1, 0.5),
    }
}
/// Quanto un suono fa abbassare tutti gli altri per un istante: è ciò che lo fa sembrare enorme.
pub fn weight(c: Cue) -> f32 {
    match c {
        Cue::Punch | Cue::Meat | Cue::Pop | Cue::Splash => 0.35,
        Cue::Boom | Cue::Gulp | Cue::Collapse | Cue::Purify => 0.75,
        Cue::El(_, true) | Cue::React => 0.60,
        Cue::HaloFull | Cue::Gore | Cue::Parry | Cue::Slam => 0.45,
        _ => 0.0,
    }
}
/// Quanto manda nella stanza: la nebbia del cantiere rimanda i colpi forti, non i ticchettii.
pub fn wet(c: Cue) -> f32 {
    match c {
        Cue::Boiler(_) => 0.10,
        Cue::Punch | Cue::Boom | Cue::Collapse | Cue::El(_, true) => 0.32,
        Cue::HaloFull | Cue::React | Cue::Purify | Cue::Bell | Cue::Chime | Cue::Pop | Cue::Found | Cue::HaloOpen => {
            0.45
        }
        Cue::Roar | Cue::Groan => 0.35,
        _ => 0.16,
    }
}
pub fn all() -> Vec<Cue> {
    use Cue::*;
    let mut v = vec![
        Boiler(0),
        Boiler(1),
        Boiler(2),
        Punch,
        Casing,
        Vent,
        Latch,
        Drum,
        Swish,
        Heave,
        Wing,
        Flesh,
        Meat,
        Bone,
        Stone,
        Concrete,
        Glass,
        Wood,
        Metal,
        Salt,
        Dirt,
        Goo,
        Ricochet,
        Snap,
        Gore,
        Shatter,
        Splinter,
        Crumble,
        Collapse,
        Boom,
        Thud,
        Roar,
        Grunt,
        Groan,
        HaloOpen,
        HaloFull,
        HaloWeak,
        HaloEmpty,
        React,
        Parry,
        Gulp,
        Swarm,
        Caw,
        Pulse,
        Found,
        Purify,
        Chime,
        Flame,
        Bell,
        Winch,
        LoopFire,
        LoopHiss,
        LoopArc,
        LoopHum,
        LoopScrape,
        Burst,
        Pop,
        Splash,
        Trill,
        Call,
        Slam,
    ];
    v.extend((0..8).flat_map(|e| [El(e, true), El(e, false)]));
    v
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }
    fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    /// Attorno a uno, più o meno `k`.
    fn near(&mut self, k: f32) -> f32 {
        1.0 + self.s() * k
    }
}

/// Filtro a stato variabile: resta stabile anche mentre la frequenza corre.
#[derive(Default)]
struct Svf(f32, f32);
impl Svf {
    /// Basso, banda, alto.
    fn run(&mut self, x: f32, hz: f32, q: f32) -> (f32, f32, f32) {
        let g = (std::f32::consts::PI * (hz / RATE).clamp(0.0002, 0.45)).tan();
        let k = 1.0 / q;
        let a = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.1;
        let v1 = a * self.0 + g * a * v3;
        let v2 = self.1 + g * v1;
        self.0 = 2.0 * v1 - self.0;
        self.1 = 2.0 * v2 - self.1;
        (v2, v1, x - k * v1 - v2)
    }
}

#[derive(Clone, Copy)]
enum Pass {
    Low,
    /// Banda, con quanto è stretta.
    Band(f32),
    High,
}
use Pass::*;

/// Un nastro su cui sommare strati.
struct Tape {
    buf: Vec<f32>,
    r: Rng,
}
/// Un valore che corre da `a` a `b`, veloce all'inizio.
#[derive(Clone, Copy)]
struct Glide(f32, f32, f32);
impl Glide {
    fn at(self, t: f32) -> f32 {
        self.1 + (self.0 - self.1) * (-t * self.2).exp()
    }
}

impl Tape {
    fn new(secs: f32, seed: u32) -> Tape {
        let mut r = Rng(seed.wrapping_mul(2_654_435_761) | 1);
        (0..8).for_each(|_| _ = r.next());
        Tape { buf: vec![0.0; (secs * RATE) as usize], r }
    }
    fn lay(&mut self, at: f32, secs: f32, mut f: impl FnMut(f32, &mut Rng) -> f32) {
        let from = (at.max(0.0) * RATE) as usize;
        let to = (from + (secs * RATE) as usize).min(self.buf.len());
        for i in from..to {
            let t = (i - from) as f32 / RATE;
            // ogni strato finisce a zero, senza schiocchi
            let end = ((to - i) as f32 / (0.004 * RATE)).min(1.0);
            self.buf[i] += f(t, &mut self.r) * end;
        }
    }
    /// La botta bassa: un tono che precipita, spinto finché si schiaccia. Metà è rumore cupo alla stessa altezza e la
    /// coda si chiude in fretta: un tono puro che si spegne piano sembra una batteria elettronica, non un urto.
    fn thump(&mut self, at: f32, pitch: Glide, fall: f32, gain: f32, drive: f32) {
        let (mut ph, v) = (0.0f32, self.r.near(0.05));
        let (mut air, mut wob) = (Svf::default(), Svf::default());
        self.lay(at, fall * 5.0, |t, r| {
            let w = r.s();
            let hz = pitch.at(t) * v;
            ph += hz * (1.0 + wob.run(w, 60.0, 0.7).0 * 5.0) / RATE;
            let e = (-(t / fall).powf(1.35)).exp() * (t * 1400.0).min(1.0);
            let x = (ph * TAU).sin() + 0.22 * (ph * 2.0 * TAU).sin();
            let y = ((x * e + air.run(w, hz * 3.2, 0.8).0 * 5.0 * e) * drive).tanh();
            y * gain * 0.62
        });
    }
    /// Fruscio filtrato con attacco e caduta.
    fn hiss(&mut self, at: f32, pass: Pass, hz: Glide, rise: f32, fall: f32, gain: f32) {
        let mut f = Svf::default();
        let v = self.r.near(0.10);
        self.lay(at, rise + fall * 7.0, |t, r| {
            let e = if t < rise { t / rise } else { (-(t - rise) / fall).exp() };
            let (l, b, h) = f.run(r.s(), hz.at(t) * v, if let Band(q) = pass { q } else { 0.707 });
            e * gain
                * match pass {
                    Low => l * 2.2,
                    Band(q) => b * (1.0 + q * 0.5),
                    High => h,
                }
        });
    }
    /// Lo schiocco: due millisecondi che dicono all'orecchio "adesso".
    fn click(&mut self, at: f32, gain: f32) {
        self.lay(at, 0.006, |t, r| r.s() * (-t * 1400.0).exp() * gain);
    }
    /// Un corpo che risuona: frequenza, forza e durata di ogni suo modo.
    fn ring(&mut self, at: f32, tune: f32, modes: &[(f32, f32, f32)], gain: f32) {
        let all = self.r.near(0.05) * tune;
        for (f, a, d) in modes {
            let (f, a) = (f * all * self.r.near(0.018), a * self.r.near(0.35) * gain);
            if f < RATE * 0.45 {
                self.lay(at, d * 7.0, |t, _| (t * f * TAU).sin() * a * (-t / d).exp() * (t * 6000.0).min(1.0));
            }
        }
    }
    /// Tanti eventi piccoli sparsi nel tempo, fitti all'inizio: schegge, gocce, scintille. A ognuno va il suo istante
    /// e la sua forza.
    fn grains(&mut self, at: f32, span: f32, n: usize, mut f: impl FnMut(&mut Tape, f32, f32)) {
        for _ in 0..n {
            let u = self.r.f().powf(1.9);
            let k = (1.0 - u * 0.8) * (0.25 + 0.75 * self.r.f().powi(2));
            f(self, at + u * span, k);
        }
    }
    /// Una bolla o una goccia: un fischio minuscolo che sale.
    fn drop(&mut self, at: f32, hz: f32, len: f32, gain: f32) {
        let up = 1.0 + self.r.f() * 1.6;
        let mut ph = 0.0f32;
        self.lay(at, len * 5.0, |t, _| {
            ph += hz * (1.0 + up * t / len * 0.35) / RATE;
            (ph * TAU).sin() * (-t / len).exp() * (t * 900.0).min(1.0) * gain
        });
    }
    /// Carne bagnata: gocce basse fitte e un fruscio che si apre e si chiude.
    fn squelch(&mut self, at: f32, span: f32, gain: f32) {
        let (mut f, mut w) = (Svf::default(), Svf::default());
        let (hz, rate) = (500.0 * self.r.near(0.3), 26.0 * self.r.near(0.4));
        self.lay(at, span, |t, r| {
            let u = t / span;
            let slow = w.run(r.s(), rate, 0.7).0 * 9.0;
            let e = (u * 14.0).min(1.0) * (1.0 - u).powi(2);
            f.run(r.s(), (hz * (1.6 - u) * (1.0 + slow)).clamp(120.0, 3200.0), 2.6).1 * e * gain * 2.0
        });
        self.grains(at, span * 0.8, (span * 60.0) as usize, |s, t, k| {
            let hz = 180.0 + 700.0 * s.r.f().powi(2);
            let len = 0.010 + 0.012 * s.r.f();
            s.drop(t, hz, len, k * gain * 0.55);
        });
    }
    /// Uno schianto secco di qualcosa di rigido.
    fn crack(&mut self, at: f32, tune: f32, gain: f32) {
        self.click(at, gain * 1.1);
        self.ring(
            at,
            tune,
            &[(720.0, 0.5, 0.013), (1510.0, 0.5, 0.010), (2680.0, 0.35, 0.007), (4300.0, 0.2, 0.004)],
            gain,
        );
        self.hiss(at, High, Glide(2600.0 * tune, 1400.0, 60.0), 0.0005, 0.010, gain * 0.7);
    }
    /// Sassi che rotolano e si fermano.
    fn rubble(&mut self, at: f32, span: f32, n: usize, tune: f32, gain: f32) {
        self.grains(at, span, n, |s, t, k| {
            let size = tune * (0.5 + 1.6 * s.r.f());
            s.ring(t, size, &[(430.0, 0.6, 0.012), (1080.0, 0.5, 0.008), (2300.0, 0.3, 0.005)], k * gain);
            s.hiss(t, Band(0.8), Glide(1500.0 * size, 900.0, 40.0), 0.0005, 0.009, k * gain * 0.6);
        });
    }
    /// Una gola: corde vocali rovinate dentro una cassa con le sue risonanze. `pitch` riceve 0..1.
    fn throat(&mut self, at: f32, span: f32, pitch: impl Fn(f32) -> f32, size: f32, rasp: f32, gain: f32) {
        let mut f: [Svf; 4] = Default::default();
        let mut slow = Svf::default();
        let (mut ph, mut last, v) = (0.0f32, 0.0f32, self.r.near(0.10));
        let open = 0.35 + 0.4 * self.r.f();
        self.lay(at, span, |t, r| {
            let u = t / span;
            let shake = slow.run(r.s(), 34.0, 0.7).0 * 6.0 * rasp;
            ph += pitch(u) * v * (1.0 + shake * 0.5) / RATE;
            let step = ph.floor();
            // un periodo su due è più debole: è la voce che si spezza
            let odd = if step as i64 % 2 == 0 { 1.0 } else { 1.0 - 0.6 * rasp };
            let p = ph - step;
            let pulse = if p < open { (p / open * std::f32::consts::PI).sin().powi(2) } else { 0.0 } * odd;
            let src = (pulse - last) * 9.0 + pulse * 0.25 + r.s() * (0.05 + 0.35 * rasp * pulse);
            last = pulse;
            let wide = 1.0 + 0.45 * (u * std::f32::consts::PI).sin();
            let hz = [260.0 * wide, 640.0 * wide, 1350.0, 2500.0];
            let amp = [1.0, 0.8, 0.42, 0.22];
            let v: f32 = (0..4).map(|k| f[k].run(src, hz[k] / size, 5.0).1 * amp[k]).sum();
            let e = (u * 16.0).min(1.0) * (1.0 - u).powf(0.7);
            (v * 2.2).tanh() * e * gain
        });
    }
    /// Un coro: più voci sulla stessa vocale, un po' stonate tra loro.
    fn choir(&mut self, at: f32, span: f32, notes: &[f32], rise: f32, gain: f32) {
        for n in notes {
            for _ in 0..3 {
                let hz = n * self.r.near(0.006);
                let (mut f, mut ph, wob) = ([Svf::default(), Svf::default(), Svf::default()], self.r.f(), self.r.f());
                self.lay(at, span, |t, r| {
                    ph += hz * (1.0 + 0.005 * ((t * 5.2 + wob) * TAU).sin()) / RATE;
                    let saw = (ph.fract() * 2.0 - 1.0) * 0.5 + r.s() * 0.04;
                    let v = f[0].run(saw, 720.0, 6.0).1
                        + f[1].run(saw, 1180.0, 7.0).1 * 0.6
                        + f[2].run(saw, 2900.0, 8.0).1 * 0.25;
                    v * (t / rise).min(1.0) * (1.0 - t / span).powf(1.6) * gain / notes.len() as f32
                });
            }
        }
    }
    /// Una campana: le parziali vere del bronzo, con quella di terza minore; le alte muoiono prima.
    fn bell(&mut self, at: f32, hz: f32, long: f32, gain: f32) {
        for (k, a, d) in [
            (0.5, 0.5, 1.3),
            (1.0, 0.9, 1.0),
            (1.19, 0.5, 0.7),
            (1.5, 0.35, 0.55),
            (2.0, 0.6, 0.45),
            (2.67, 0.3, 0.26),
            (4.1, 0.22, 0.14),
            (5.4, 0.14, 0.08),
        ] {
            let f = hz * k;
            let beat = 1.0 + 0.0012 * self.r.s();
            self.lay(at, long * d * 6.0, |t, _| {
                ((t * f * TAU).sin() + (t * f * beat * TAU + 0.4).sin() * 0.6)
                    * a
                    * gain
                    * 0.6
                    * (-t / (long * d)).exp()
                    * (t * 2500.0).min(1.0)
            });
        }
        self.hiss(at, High, Glide(5000.0, 3500.0, 20.0), 0.0005, 0.006, gain * 0.5);
    }
    /// Scariche: rumore che si accende e si spegne a caso.
    fn sizzle(&mut self, at: f32, span: f32, hz: f32, fall: f32, gain: f32) {
        let (mut on, mut left, mut f) = (0.0f32, 0i32, Svf::default());
        self.lay(at, span, |t, r| {
            left -= 1;
            if left < 0 {
                on = if r.f() < 0.5 { 0.0 } else { 0.3 + 0.7 * r.f() };
                left = (RATE * (0.0006 + 0.010 * r.f().powi(3))) as i32;
            }
            let x = f.run(r.s() * on, hz, 0.9);
            (x.1 + x.2 * 0.7) * (-t / fall).exp() * gain
        });
    }
    /// Satura tutto il nastro: più denso, più forte a pari picco.
    fn press(&mut self, drive: f32) {
        let top = self.buf.iter().fold(1e-6f32, |a, x| a.max(x.abs()));
        self.buf.iter_mut().for_each(|x| *x = (*x / top * drive).tanh());
    }
}

/// Modi di una lastra di ferro.
const PLATE: [(f32, f32, f32); 7] = [
    (310.0, 0.7, 0.26),
    (567.0, 0.6, 0.22),
    (840.0, 0.5, 0.17),
    (1215.0, 0.45, 0.13),
    (1674.0, 0.35, 0.09),
    (2511.0, 0.28, 0.06),
    (3890.0, 0.2, 0.035),
];
const PANE: [(f32, f32, f32); 5] =
    [(2350.0, 0.5, 0.075), (3720.0, 0.5, 0.06), (5130.0, 0.4, 0.045), (7050.0, 0.3, 0.03), (9200.0, 0.2, 0.02)];

fn paint(c: Cue, k: usize, seed: u32) -> Tape {
    use Cue::*;
    let n = |secs: f32| Tape::new(secs, seed);
    match c {
        Boiler(q) => {
            let q = q as f32 / 2.0;
            let mut s = n(0.34 + 0.16 * q);
            s.click(0.0, 1.1);
            s.thump(
                0.0,
                Glide(210.0 + 50.0 * q, 54.0 - 8.0 * q, 46.0),
                0.040 + 0.022 * q,
                1.10 + 0.30 * q,
                2.4 + 2.0 * q,
            );
            s.hiss(0.0, Low, Glide(7800.0, 620.0, 42.0), 0.0006, 0.028 + 0.014 * q, 1.25);
            s.hiss(0.0, Band(0.9), Glide(1500.0, 640.0, 30.0), 0.0008, 0.026, 1.7);
            // la valvola che torna a posto, e il serbatoio che risuona
            s.hiss(0.034, Band(2.0), Glide(3300.0, 2500.0, 40.0), 0.001, 0.007, 0.42);
            s.ring(0.002, 1.0 + 0.10 * q, &[(405.0, 0.4, 0.045), (1090.0, 0.28, 0.030), (2260.0, 0.18, 0.018)], 0.5);
            s.hiss(0.02, High, Glide(5200.0, 3600.0, 10.0), 0.010, 0.030 + 0.075 * q, 0.10 + 0.24 * q);
            s.press(1.5 + 0.9 * q);
            s
        }
        Punch => {
            let mut s = n(1.1);
            s.click(0.0, 1.6);
            s.thump(0.0, Glide(165.0, 34.0, 24.0), 0.13, 1.7, 4.0);
            s.thump(0.0, Glide(420.0, 90.0, 60.0), 0.030, 1.0, 2.0);
            s.hiss(0.0, Low, Glide(11000.0, 260.0, 26.0), 0.0005, 0.060, 1.5);
            s.hiss(0.0, Band(0.8), Glide(1900.0, 700.0, 30.0), 0.0005, 0.036, 2.2);
            // il pistone che batte a fine corsa, poi torna indietro
            s.ring(0.022, 0.92, &PLATE, 0.34);
            s.click(0.120, 0.3);
            s.ring(0.120, 1.5, &PLATE, 0.10);
            s.hiss(0.03, Low, Glide(900.0, 160.0, 7.0), 0.01, 0.17, 0.75);
            s.press(2.3);
            s
        }
        Casing => {
            let mut s = n(0.6);
            let (mut t, mut gap, mut g) = (0.0, 0.13 + 0.05 * s.r.f(), 1.0);
            let tune = s.r.near(0.12);
            for _ in 0..4 {
                s.ring(
                    t,
                    tune,
                    &[(3150.0, 0.6, 0.045), (5240.0, 0.5, 0.035), (7900.0, 0.35, 0.02), (1420.0, 0.2, 0.02)],
                    g,
                );
                s.click(t, 0.25 * g);
                (t, gap, g) = (t + gap, gap * 0.52, g * 0.5);
            }
            s
        }
        Vent => {
            let mut s = n(1.5);
            s.click(0.0, 0.8);
            s.thump(0.0, Glide(130.0, 42.0, 22.0), 0.09, 1.1, 2.0);
            s.hiss(0.0, Band(0.7), Glide(5200.0, 900.0, 3.2), 0.006, 0.30, 1.1);
            s.hiss(0.0, High, Glide(6000.0, 2600.0, 2.0), 0.004, 0.24, 0.55);
            s.hiss(0.0, Low, Glide(700.0, 140.0, 6.0), 0.004, 0.16, 1.0);
            s.hiss(0.02, Band(14.0), Glide(2700.0, 1150.0, 3.0), 0.03, 0.22, 0.40);
            s.sizzle(0.25, 1.0, 5200.0, 0.30, 0.10);
            s.press(1.7);
            s
        }
        Latch => {
            let mut s = n(0.6);
            s.click(0.0, 0.5);
            s.ring(0.0, 2.3, &PLATE, 0.20);
            s.hiss(0.02, Band(3.0), Glide(1400.0, 2600.0, 16.0), 0.02, 0.02, 0.18);
            s.click(0.085, 1.0);
            s.thump(0.085, Glide(260.0, 80.0, 50.0), 0.030, 0.9, 2.0);
            s.ring(0.085, 1.35, &PLATE, 0.5);
            s.press(1.4);
            s
        }
        Drum => {
            // il tamburo che si apre, gira e si chiude
            let mut s = n(1.75);
            s.crack(0.0, 0.7, 0.6);
            s.ring(0.0, 1.9, &PLATE, 0.20);
            let mut t = 0.32;
            for i in 0..11 {
                s.click(t, 0.35);
                s.ring(t, 3.2, &PLATE[..5], 0.07 + 0.004 * i as f32);
                t += 0.045 + 0.006 * i as f32;
            }
            s.click(1.36, 1.1);
            s.thump(1.36, Glide(240.0, 70.0, 45.0), 0.035, 1.0, 2.2);
            s.ring(1.36, 1.2, &PLATE, 0.42);
            s.press(1.3);
            s
        }
        Swish | Heave | Wing => {
            let (len, lo, hi, body) = match c {
                Swish => (0.34, 420.0, 2300.0, 0.25),
                Heave => (0.46, 260.0, 1300.0, 0.6),
                _ => (0.62, 150.0, 1050.0, 1.2),
            };
            let mut s = n(len + 0.05);
            let v = s.r.near(0.12);
            let (mut a, mut b, mut d) = (Svf::default(), Svf::default(), Svf::default());
            s.lay(0.0, len, |t, r| {
                let u = t / len;
                // l'aria si apre e si richiude: il massimo arriva presto, col filo della lama
                let e = (-((u - 0.36) / 0.17).powi(2)).exp();
                let w = r.s();
                let hz = (lo + (hi - lo) * e) * v;
                a.run(w, hz, 1.8).1 * e * 1.5
                    + b.run(w, hz * 2.7, 3.0).1 * e * e * 0.7
                    + d.run(w, 230.0, 0.7).0 * e * body
            });
            if c == Swish {
                s.ring(len * 0.30, 1.0, &[(3420.0, 0.5, 0.05), (5130.0, 0.4, 0.04), (7260.0, 0.3, 0.03)], 0.05);
            }
            if c == Wing {
                // le penne che sbattono dietro il colpo d'aria
                s.thump(0.10, Glide(120.0, 45.0, 20.0), 0.06, 0.8, 1.5);
                s.grains(0.10, 0.4, 14, |s, t, k| {
                    s.hiss(t, Band(1.2), Glide(1800.0, 900.0, 30.0), 0.004, 0.012, k * 0.4)
                });
            }
            s
        }
        Flesh => {
            let mut s = n(0.26);
            s.click(0.0, 0.8);
            s.thump(0.0, Glide(260.0, 74.0, 60.0), 0.028, 1.25, 2.2);
            s.hiss(0.0, Low, Glide(3400.0, 480.0, 60.0), 0.0006, 0.020, 1.1);
            s.squelch(0.008, 0.15, 0.8);
            s.press(1.7);
            s
        }
        Meat => {
            let mut s = n(0.55);
            s.click(0.0, 1.2);
            s.thump(0.0, Glide(210.0, 48.0, 34.0), 0.062, 1.6, 3.0);
            s.hiss(0.0, Low, Glide(5200.0, 380.0, 40.0), 0.0006, 0.034, 1.3);
            s.crack(0.012, 0.75, 0.55);
            s.squelch(0.015, 0.36, 1.25);
            s.press(2.0);
            s
        }
        Bone => {
            let mut s = n(0.22);
            s.crack(0.0, 1.0, 0.9);
            s.ring(0.0, 1.0, &[(560.0, 0.8, 0.022), (1270.0, 0.6, 0.016)], 0.8);
            s.thump(0.0, Glide(300.0, 120.0, 60.0), 0.016, 0.7, 1.6);
            s.rubble(0.02, 0.12, 5, 1.9, 0.20);
            s
        }
        Stone | Concrete => {
            let low = if c == Stone { 1.0 } else { 0.72 };
            let mut s = n(0.45);
            s.click(0.0, 1.0);
            s.thump(0.0, Glide(240.0 * low, 88.0 * low, 55.0), 0.024, 1.0, 2.0);
            s.ring(
                0.0,
                low,
                &[(470.0, 0.7, 0.018), (1130.0, 0.6, 0.012), (2040.0, 0.45, 0.009), (3350.0, 0.3, 0.006)],
                0.9,
            );
            s.hiss(0.0, Band(0.7), Glide(2600.0, 900.0 * low, 40.0), 0.0005, 0.026, 0.9);
            s.rubble(0.03, 0.32, 13, 1.4 * low, 0.34);
            s.press(1.4);
            s
        }
        Glass => {
            let mut s = n(0.5);
            s.click(0.0, 0.9);
            s.ring(0.0, 1.0, &PANE, 0.6);
            s.grains(0.01, 0.28, 9, |s, t, k| {
                let tune = 0.8 + 0.9 * s.r.f();
                s.ring(t, tune, &PANE[..4], k * 0.30);
            });
            s
        }
        Wood => {
            let mut s = n(0.32);
            s.click(0.0, 0.7);
            s.ring(
                0.0,
                1.0,
                &[(205.0, 0.9, 0.040), (530.0, 0.7, 0.028), (965.0, 0.5, 0.018), (1720.0, 0.35, 0.010)],
                1.0,
            );
            s.hiss(0.0, Band(0.9), Glide(2100.0, 1000.0, 50.0), 0.0005, 0.014, 0.8);
            s.grains(0.01, 0.12, 6, |s, t, k| s.crack(t, 1.4, k * 0.25));
            s
        }
        Metal => {
            let mut s = n(1.3);
            s.click(0.0, 1.0);
            let tune = 0.75 + 0.6 * s.r.f();
            s.ring(0.0, tune, &PLATE, 0.9);
            s.ring(0.0, tune * 1.013, &PLATE[..5], 0.4);
            s.thump(0.0, Glide(260.0, 110.0, 50.0), 0.022, 0.8, 1.6);
            s.hiss(0.0, High, Glide(4200.0, 3000.0, 30.0), 0.0005, 0.012, 0.5);
            s
        }
        Salt => {
            let mut s = n(0.4);
            s.click(0.0, 0.8);
            s.thump(0.0, Glide(220.0, 90.0, 50.0), 0.020, 0.7, 1.6);
            s.grains(0.0, 0.26, 26, |s, t, k| {
                let tune = 0.8 + 0.8 * s.r.f();
                s.ring(t, tune, &[(1900.0, 0.4, 0.010), (3300.0, 0.4, 0.008), (5600.0, 0.3, 0.005)], k * 0.5);
                s.hiss(t, High, Glide(5000.0, 4000.0, 20.0), 0.0004, 0.004, k * 0.4);
            });
            s
        }
        Dirt => {
            let mut s = n(0.4);
            s.thump(0.0, Glide(170.0, 58.0, 45.0), 0.034, 1.1, 1.8);
            s.hiss(0.0, Low, Glide(2600.0, 420.0, 35.0), 0.001, 0.034, 1.2);
            s.grains(0.03, 0.26, 18, |s, t, k| {
                s.hiss(t, Band(1.0), Glide(1700.0, 1100.0, 20.0), 0.001, 0.006, k * 0.4)
            });
            s
        }
        Goo => {
            let mut s = n(0.42);
            s.thump(0.0, Glide(150.0, 60.0, 40.0), 0.030, 0.9, 1.6);
            s.squelch(0.0, 0.34, 1.5);
            s.drop(0.03, 190.0, 0.05, 0.6);
            s
        }
        Ricochet => {
            // fischio che scende e gira
            let mut s = n(0.55);
            let (hz, mut ph) = (2600.0 + 1700.0 * s.r.f(), 0.0f32);
            s.click(0.0, 0.9);
            s.ring(0.0, 1.6, &PLATE[2..], 0.35);
            s.lay(0.004, 0.45, |t, r| {
                ph += hz * (1.0 - 0.9 * t) * (1.0 + 0.012 * (t * 190.0).sin()) * (1.0 + 0.004 * r.s()) / RATE;
                (ph * TAU).sin() * (-t * 9.0).exp() * (t * 200.0).min(1.0) * (0.75 + 0.25 * (t * 250.0).sin()) * 0.5
            });
            s
        }
        Snap => {
            let mut s = n(0.6);
            let tune = s.r.near(0.15);
            s.crack(0.0, tune * 0.8, 0.8);
            let (a, b) = (0.020 + 0.012 * s.r.f(), 0.055 + 0.02 * s.r.f());
            s.crack(a, tune * 1.1, 0.7);
            s.crack(b, tune * 0.65, 1.3);
            s.thump(b, Glide(230.0, 62.0, 40.0), 0.045, 1.2, 2.4);
            s.squelch(b + 0.01, 0.30, 0.9);
            s.press(1.7);
            s
        }
        Gore => {
            let mut s = n(1.1);
            s.click(0.0, 1.2);
            s.thump(0.0, Glide(190.0, 38.0, 24.0), 0.095, 1.7, 3.2);
            s.hiss(0.0, Low, Glide(7000.0, 340.0, 24.0), 0.001, 0.055, 1.4);
            s.crack(0.008, 0.7, 0.7);
            s.squelch(0.0, 0.55, 1.6);
            // i pezzi che ricadono
            s.grains(0.12, 0.85, 34, |s, t, k| {
                s.hiss(t, Band(1.1), Glide(1500.0, 700.0, 40.0), 0.0008, 0.008, k * 0.55);
                let hz = 230.0 + 500.0 * s.r.f();
                s.drop(t, hz, 0.012, k * 0.35);
            });
            s.press(1.9);
            s
        }
        Shatter => {
            let mut s = n(1.3);
            s.click(0.0, 1.4);
            s.thump(0.0, Glide(260.0, 90.0, 40.0), 0.03, 0.8, 1.8);
            s.hiss(0.0, High, Glide(3800.0, 6000.0, 8.0), 0.0005, 0.05, 0.9);
            s.ring(0.0, 0.8, &PANE, 0.5);
            s.grains(0.0, 1.0, 70, |s, t, k| {
                let tune = 0.7 + 1.1 * s.r.f();
                s.ring(t, tune, &PANE[..4], k * 0.32);
            });
            s
        }
        Splinter => {
            let mut s = n(0.8);
            // la vena che cede prima dello schianto
            s.grains(0.0, 0.11, 9, |s, t, k| s.crack(t, 1.3, k * 0.4));
            s.crack(0.10, 0.6, 1.3);
            s.ring(0.10, 0.8, &[(190.0, 1.0, 0.06), (470.0, 0.7, 0.04), (900.0, 0.5, 0.025)], 1.2);
            s.thump(0.10, Glide(200.0, 66.0, 40.0), 0.045, 1.1, 2.2);
            s.grains(0.12, 0.45, 20, |s, t, k| {
                let tune = 1.0 + 0.8 * s.r.f();
                s.crack(t, tune, k * 0.30);
            });
            s.press(1.4);
            s
        }
        Crumble | Collapse => {
            let big = c == Collapse;
            let len = if big { 2.6 } else { 1.1 };
            let mut s = n(len);
            s.click(0.0, 0.9);
            let hits = if big { 6 } else { 2 };
            s.grains(0.0, len * 0.45, hits, |s, t, k| {
                let low = if big { 34.0 } else { 52.0 };
                s.thump(t, Glide(150.0, low, 26.0), 0.09, 0.6 + k, 2.4);
                s.hiss(t, Low, Glide(3000.0, 300.0, 18.0), 0.001, 0.07, 0.4 + 0.6 * k);
            });
            let (mut f, mut w) = (Svf::default(), Svf::default());
            s.lay(0.0, len, |t, r| {
                let e = (t * 30.0).min(1.0) * (-t * 3.2 / len).exp() * (1.0 + 7.0 * w.run(r.s(), 9.0, 0.7).0).max(0.1);
                f.run(r.s(), if big { 150.0 } else { 240.0 }, 0.8).0 * e * 2.6
            });
            s.rubble(0.0, len * 0.85, if big { 150 } else { 46 }, if big { 0.75 } else { 1.0 }, 0.55);
            s.press(1.7);
            s
        }
        Boom => {
            let mut s = n(2.8);
            s.click(0.0, 2.0);
            s.thump(0.0, Glide(150.0, 25.0, 11.0), 0.36, 2.0, 4.0);
            s.thump(0.0, Glide(360.0, 60.0, 36.0), 0.06, 1.2, 2.5);
            s.hiss(0.0, Low, Glide(14000.0, 170.0, 9.0), 0.0006, 0.26, 2.0);
            s.hiss(0.05, Low, Glide(420.0, 90.0, 2.0), 0.05, 0.60, 1.3);
            s.sizzle(0.08, 1.0, 2400.0, 0.24, 0.22);
            s.rubble(0.25, 2.0, 46, 0.9, 0.22);
            s.press(2.6);
            s
        }
        Thud => {
            let mut s = n(0.55);
            s.thump(0.0, Glide(130.0, 40.0, 26.0), 0.080, 1.5, 2.6);
            s.hiss(0.0, Low, Glide(1700.0, 220.0, 26.0), 0.001, 0.045, 1.2);
            s.rubble(0.03, 0.3, 9, 1.1, 0.16);
            s.press(1.5);
            s
        }
        Roar => {
            let mut s = n(1.5);
            let (a, b) = (70.0 * s.r.near(0.1), s.r.near(0.2));
            s.throat(0.0, 1.45, |u| a * (0.8 + 0.7 * (u * 3.0 * b).sin().max(0.0)), 1.15, 0.95, 1.0);
            s.throat(0.02, 1.35, |u| a * 1.49 * (0.9 + 0.5 * (u * 2.7).sin()), 0.95, 1.0, 0.55);
            s.hiss(0.05, Band(1.2), Glide(900.0, 1500.0, 3.0), 0.12, 0.30, 0.25);
            s.press(1.9);
            s
        }
        Grunt => {
            let mut s = n(0.42);
            let a = 105.0 * s.r.near(0.16);
            s.throat(0.0, 0.38, |u| a * (1.25 - 0.55 * u), 0.90, 0.8, 1.0);
            s.squelch(0.0, 0.16, 0.3);
            s.press(1.5);
            s
        }
        Groan => {
            let mut s = n(1.35);
            let a = 88.0 * s.r.near(0.12);
            s.throat(0.0, 1.3, |u| a * (1.25 - 0.75 * u.sqrt()), 1.1, 0.75, 1.0);
            s.squelch(0.5, 0.6, 0.35);
            s.press(1.5);
            s
        }
        HaloOpen => {
            // sale per tutto il tempo in cui l'aureola si stringe, e batte sempre più fitta: si può andare a orecchio
            let len = super::CLOSING;
            let mut s = n(len + 0.12);
            let (mut a, mut beat) = (0.0f32, 0.0f32);
            s.lay(0.0, len + 0.02, |t, r| {
                let u = (t / len).min(1.0);
                a += 440.0 * 2f32.powf(u) / RATE;
                beat += (7.0 + 26.0 * u * u) / RATE;
                let tone = (a * TAU).sin() + 0.5 * (a * 2.0 * TAU).sin() + 0.35 * (a * 3.01 * TAU).sin();
                let gate = 0.45 + 0.55 * (beat * TAU).sin().max(0.0);
                (tone * 0.4 + r.s() * 0.05 * u) * gate * (0.15 + 0.85 * u * u)
            });
            s.hiss(0.0, Band(3.0), Glide(900.0, 5200.0, 3.0), len * 0.9, 0.02, 0.35);
            s.ring(0.0, 1.0, &[(1320.0, 0.4, 0.06), (2640.0, 0.3, 0.05), (3960.0, 0.2, 0.03)], 0.5);
            s
        }
        HaloFull => {
            let mut s = n(1.9);
            s.click(0.0, 1.0);
            s.thump(0.0, Glide(170.0, 44.0, 24.0), 0.14, 1.5, 2.6);
            for (f, g) in [(880.0, 0.9), (1108.7, 0.6), (1318.5, 0.7), (1760.0, 0.55)] {
                s.bell(0.0, f, 0.34, g * 0.55);
            }
            s.hiss(0.0, High, Glide(3000.0, 9000.0, 6.0), 0.002, 0.13, 0.45);
            s.grains(0.03, 0.9, 22, |s, t, k| {
                let f = [1760.0, 2217.5, 2637.0, 3520.0, 4435.0][(s.r.f() * 4.99) as usize];
                s.ring(t, 1.0, &[(f, 0.5, 0.09)], k * 0.22);
            });
            s
        }
        HaloWeak => {
            let mut s = n(0.6);
            s.thump(0.0, Glide(180.0, 70.0, 30.0), 0.06, 1.0, 1.8);
            s.bell(0.0, 415.0, 0.07, 0.6);
            s.bell(0.0, 440.0, 0.06, 0.4);
            s.hiss(0.0, Band(1.0), Glide(1600.0, 400.0, 14.0), 0.002, 0.05, 0.6);
            s
        }
        HaloEmpty => {
            let mut s = n(0.4);
            for t in [0.0, 0.11] {
                s.thump(t, Glide(190.0, 105.0, 40.0), 0.030, 1.0, 2.0);
                s.ring(t, 0.9, &[(330.0, 0.5, 0.03), (770.0, 0.3, 0.02)], 0.7);
            }
            s
        }
        El(e, big) => element(e, big, seed),
        React => {
            // due elementi che si incontrano: l'aria viene risucchiata, poi tutto salta
            let mut s = n(2.2);
            s.lay(0.0, 0.16, |t, r| r.s() * (t / 0.16).powi(4) * 0.8);
            s.click(0.16, 1.8);
            s.thump(0.16, Glide(260.0, 30.0, 13.0), 0.30, 2.0, 3.6);
            s.hiss(0.16, Low, Glide(12000.0, 260.0, 12.0), 0.0006, 0.16, 1.5);
            for f in [293.7, 440.0, 587.3, 880.0] {
                s.bell(0.16, f, 0.42, 0.30);
            }
            s.sizzle(0.18, 0.9, 3600.0, 0.25, 0.20);
            s.press(2.0);
            s
        }
        Parry => {
            let mut s = n(1.3);
            s.click(0.0, 1.5);
            let tune = 1.5 * s.r.near(0.08);
            s.ring(0.0, tune, &PLATE, 0.9);
            s.ring(0.0, tune * 2.02, &PLATE[..5], 0.5);
            s.thump(0.0, Glide(240.0, 60.0, 34.0), 0.06, 1.3, 2.6);
            s.bell(0.0, 1174.7, 0.22, 0.45);
            s.press(1.5);
            s
        }
        Gulp => {
            let mut s = n(2.6);
            s.throat(0.0, 0.6, |u| 48.0 + 40.0 * u, 1.9, 0.9, 1.1);
            s.click(0.42, 1.5);
            s.thump(0.42, Glide(170.0, 26.0, 12.0), 0.30, 2.0, 3.6);
            s.hiss(0.42, Low, Glide(5000.0, 200.0, 12.0), 0.001, 0.14, 1.6);
            s.crack(0.43, 0.5, 1.0);
            s.squelch(0.45, 1.0, 1.4);
            s.throat(0.95, 1.4, |u| 62.0 - 26.0 * u, 2.0, 0.7, 0.7);
            s.press(2.0);
            s
        }
        Swarm => {
            let mut s = n(0.9);
            for _ in 0..9 {
                let (hz, a, mut ph) = (150.0 + 130.0 * s.r.f(), s.r.f() * 6.0, 0.0f32);
                s.lay(0.0, 0.88, |t, r| {
                    ph += hz * (1.0 + 0.08 * (t * 17.0 + a).sin() + 0.02 * r.s()) / RATE;
                    let p = ph.fract();
                    let e = (t * 9.0).min(1.0) * (1.0 - t / 0.88) * (0.6 + 0.4 * (t * 11.0 + a).sin());
                    (if p < 0.22 { 1.0 } else { -0.28 }) * e * 0.16
                });
            }
            s.sizzle(0.0, 0.8, 5200.0, 0.4, 0.22);
            s
        }
        Caw => {
            let mut s = n(0.42);
            let a = 430.0 * s.r.near(0.14);
            s.throat(0.0, 0.34, |u| a * (1.12 - 0.35 * u), 0.52, 0.9, 1.0);
            s.press(1.6);
            s
        }
        Pulse => {
            let mut s = n(0.7);
            for (t, g) in [(0.0, 1.0), (0.17, 0.7)] {
                s.thump(t, Glide(105.0, 44.0, 30.0), 0.050, g, 1.8);
            }
            s.squelch(0.02, 0.4, 0.5);
            s
        }
        Found => {
            let mut s = n(1.8);
            for (k, f) in [587.3, 740.0, 880.0, 1174.7].iter().enumerate() {
                s.bell(k as f32 * 0.07, *f, 0.30, 0.5);
            }
            s.hiss(0.0, High, Glide(4000.0, 8000.0, 6.0), 0.05, 0.20, 0.16);
            s
        }
        Purify => {
            // la carne muore, poi la stanza torna a respirare
            let mut s = n(4.6);
            s.thump(0.0, Glide(140.0, 28.0, 8.0), 0.45, 1.8, 3.0);
            s.hiss(0.0, Low, Glide(9000.0, 300.0, 5.0), 0.002, 0.35, 1.0);
            s.choir(0.10, 4.2, &[146.8, 220.0, 293.7, 370.0, 440.0], 0.5, 1.5);
            for (t, f) in [(0.12, 293.7), (0.34, 440.0), (0.56, 587.3), (0.80, 740.0), (1.1, 880.0)] {
                s.bell(t, f, 0.75, 0.34);
            }
            s.hiss(0.2, High, Glide(4000.0, 9000.0, 1.5), 0.7, 0.8, 0.12);
            s
        }
        Chime => {
            // re maggiore a cinque note: qualunque passo suona bene sul precedente
            const SCALE: [f32; 8] = [587.3, 659.3, 740.0, 880.0, 987.8, 1174.7, 1318.5, 1480.0];
            let mut s = n(0.9);
            let f = SCALE[k % 8];
            // senza accordatura a caso: qui le note devono essere giuste
            for (m, a, d) in [(1.0, 0.9, 0.17), (2.0, 0.45, 0.10), (2.756, 0.35, 0.06), (5.404, 0.22, 0.025)] {
                s.lay(0.0, d * 5.0, |t, _| (t * f * m * TAU).sin() * a * (-t / d).exp() * (t * 6000.0).min(1.0));
            }
            s.click(0.0, 0.18);
            s
        }
        Trill => {
            // ogni tacca è uno schiocco d'osso, sempre più fitte e più acute
            let mut s = n(0.85);
            let (mut t, mut gap, up) = (0.0f32, 0.042, s.r.near(0.12));
            while t < 0.62 {
                let u = t / 0.62;
                s.ring(
                    t,
                    up * (1.0 + 0.7 * u),
                    &[(980.0, 0.7, 0.007), (2150.0, 0.5, 0.005), (3900.0, 0.25, 0.003)],
                    0.9 * (1.0 - u * 0.6),
                );
                s.hiss(t, Band(1.4), Glide(2600.0 * up, 2000.0, 30.0), 0.0006, 0.005, 0.5 * (1.0 - u * 0.5));
                (t, gap) = (t + gap, gap * 0.955);
            }
            s
        }
        Call => {
            // sale, si spezza e resta in alto: tra i ruggiti si riconosce subito
            let mut s = n(1.9);
            let v = s.r.near(0.08);
            let pitch = move |u: f32| v * (105.0 + 270.0 * (u * 2.2).min(1.0) - 50.0 * u + 14.0 * (u * 95.0).sin());
            s.throat(0.0, 1.7, pitch, 1.25, 0.85, 1.0);
            s.throat(0.03, 1.5, move |u| pitch(u) * 1.51, 1.05, 0.9, 0.5);
            s.hiss(0.05, Band(1.2), Glide(1300.0, 2100.0, 2.0), 0.15, 0.32, 0.25);
            s.press(1.7);
            s
        }
        Pop => {
            // lo strappo, il tappo che salta, e sotto la nota: una scala che sale e non torna mai indietro
            const SCALE: [f32; 10] = [293.7, 329.6, 370.0, 440.0, 493.9, 587.3, 659.3, 740.0, 880.0, 987.8];
            let mut s = n(1.1);
            let f = SCALE[k % 10];
            s.squelch(0.0, 0.07, 0.9);
            s.click(0.045, 1.5);
            // il tappo: una bolla che si apre e sale di un'ottava in tre centesimi
            let mut ph = 0.0f32;
            s.lay(0.045, 0.22, |t, _| {
                ph += f * (1.0 + 1.0 * (1.0 - (-t * 95.0).exp())) / RATE;
                (ph * TAU).sin() * 1.5 * (-t / 0.030).exp() * (t * 2500.0).min(1.0)
            });
            s.thump(0.045, Glide(170.0, 62.0, 40.0), 0.045, 0.9, 2.0);
            for (m, a, d) in [(2.0, 0.55, 0.20), (4.0, 0.22, 0.10), (5.51, 0.18, 0.05), (3.0, 0.14, 0.14)] {
                s.lay(0.055, d * 5.0, |t, _| (t * f * m * TAU).sin() * a * (-t / d).exp() * (t * 3000.0).min(1.0));
            }
            // l'aria pulita dopo, più lunga quando la serie è alta
            s.hiss(0.06, High, Glide(5200.0, 8800.0, 9.0), 0.012, 0.030 + 0.008 * k as f32, 0.22);
            s
        }
        Burst => {
            // il guscio che cede, il ventre che scoppia, uno sbuffo: tutto in due decimi
            let mut s = n(0.34);
            let k = 0.86 + 0.29 * s.r.f();
            s.click(0.0, 1.3);
            s.thump(0.0, Glide(330.0 * k, 88.0 * k, 46.0), 0.034, 1.2, 2.2);
            s.squelch(0.002, 0.07, 1.0);
            s.hiss(0.004, High, Glide(2600.0 * k, 6800.0, 16.0), 0.002, 0.032, 0.8);
            for _ in 0..4 {
                let (t, hz) = (0.05 + 0.13 * s.r.f(), 420.0 + 900.0 * s.r.f());
                s.drop(t, hz, 0.010, 0.30);
            }
            s.press(1.4);
            s
        }
        Splash => {
            let mut s = n(1.2);
            s.click(0.0, 1.0);
            s.thump(0.0, Glide(150.0, 40.0, 24.0), 0.10, 1.6, 2.8);
            s.hiss(0.0, Low, Glide(4200.0, 260.0, 20.0), 0.002, 0.075, 1.4);
            s.squelch(0.0, 0.60, 2.0);
            s.squelch(0.07, 0.40, 1.1);
            s.grains(0.14, 0.9, 40, |s, t, k| {
                let hz = 170.0 + 620.0 * s.r.f();
                s.drop(t, hz, 0.016, k * 0.55);
            });
            s.press(1.7);
            s
        }
        Slam => {
            // tre strati: l'acciaio, la terra che risponde, i sassi che ricadono
            let mut s = n(1.5);
            s.click(0.0, 1.8);
            s.thump(0.0, Glide(165.0, 34.0, 19.0), 0.16, 1.8, 3.2);
            s.ring(0.0, 0.55, &PLATE[..5], 0.55);
            s.hiss(0.0, Low, Glide(5200.0, 240.0, 18.0), 0.001, 0.085, 1.3);
            s.crack(0.006, 0.6, 0.9);
            s.rubble(0.05, 0.95, 30, 0.8, 0.26);
            s.press(2.0);
            s
        }
        Flame => {
            let mut s = n(0.6);
            s.hiss(0.0, Low, Glide(900.0, 420.0, 4.0), 0.08, 0.10, 1.2);
            s.hiss(0.0, Band(0.8), Glide(2600.0, 1200.0, 5.0), 0.05, 0.07, 0.35);
            s.grains(0.0, 0.5, 14, |s, t, k| s.crack(t, 1.8, k * 0.22));
            s
        }
        Bell => {
            let mut s = n(4.5);
            s.bell(0.0, 146.8, 1.2, 1.0);
            s.thump(0.0, Glide(120.0, 60.0, 30.0), 0.05, 0.5, 1.5);
            s
        }
        Winch => {
            let mut s = n(4.0);
            s.lay(0.0, 4.0, |t, _| {
                let u = t / 4.0;
                let m = ((t * 46.0 * TAU).sin() * 2.5).tanh() * 0.5
                    + (t * 92.6 * TAU).sin() * 0.25
                    + (t * 277.0 * TAU).sin() * 0.05;
                m * (t * 5.0).min(1.0) * (1.0 - u).sqrt()
            });
            let (mut t, mut gap) = (0.0, 0.085);
            while t < 3.7 {
                s.click(t, 0.5);
                s.ring(t, 1.7, &PLATE[..5], 0.16);
                (t, gap) = (t + gap, gap * 1.022);
            }
            s
        }
        LoopFire => {
            let mut s = n(3.4);
            let (mut a, mut b, mut w) = (Svf::default(), Svf::default(), Svf::default());
            s.lay(0.0, 3.4, |_, r| {
                let slow = 1.0 + 12.0 * w.run(r.s(), 4.0, 0.7).0;
                (a.run(r.s(), 260.0, 0.7).0 * 2.2 + b.run(r.s(), 1300.0, 0.8).1 * 0.35) * slow.max(0.2)
            });
            for _ in 0..70 {
                let (t, k, tune) = (s.r.f() * 3.3, s.r.f().powi(3), 1.2 + s.r.f());
                s.crack(t, tune, k * 0.8);
            }
            s
        }
        LoopHiss => {
            let mut s = n(2.4);
            let (mut a, mut b) = (Svf::default(), Svf::default());
            s.lay(0.0, 2.4, |t, r| {
                a.run(r.s(), 5200.0, 0.9).1 * (0.8 + 0.2 * (t * 31.0 * TAU).sin()) + b.run(r.s(), 2350.0, 18.0).1 * 1.6
            });
            s
        }
        LoopArc => {
            let mut s = n(2.4);
            s.sizzle(0.0, 2.4, 3200.0, 99.0, 0.7);
            s.lay(0.0, 2.4, |t, _| {
                let p = (t * 100.0).fract();
                if p < 0.12 { 0.5 } else { -0.068 }
            });
            s
        }
        LoopScrape => {
            // acciaio su cemento, con la roba molle che si arrotola davanti
            let mut s = n(2.6);
            let (mut a, mut b, mut c, mut w) = (Svf::default(), Svf::default(), Svf::default(), Svf::default());
            s.lay(0.0, 2.6, |_, r| {
                let slow = (1.0 + 9.0 * w.run(r.s(), 9.0, 0.8).0).clamp(0.25, 2.2);
                let x = r.s();
                (a.run(x, 1750.0, 2.6).1 * 0.55 + b.run(x, 3900.0, 3.5).1 * 0.22 + c.run(x, 210.0, 1.2).0 * 1.5) * slow
            });
            for _ in 0..26 {
                let (t, k, hz) = (s.r.f() * 2.4, s.r.f().powi(2), 150.0 + 300.0 * s.r.f());
                s.drop(t, hz, 0.020, k * 0.7);
            }
            s
        }
        LoopHum => {
            let mut s = n(4.4);
            for f in [146.8, 220.0, 293.7] {
                s.lay(0.0, 4.4, |t, _| {
                    ((t * f * TAU).sin() + (t * f * 1.004 * TAU).sin() + 0.4 * (t * f * 2.0 * TAU).sin())
                        * 0.3
                        * (0.8 + 0.2 * (t * 2.5 * TAU).sin())
                });
            }
            s
        }
    }
}
/// Ogni elemento ha la sua voce. Nell'ordine di `Element::ALL`: vedi `audio::element`.
fn element(e: u8, big: bool, seed: u32) -> Tape {
    let k = if big { 1.0 } else { 0.35 };
    let mut s = Tape::new(if big { 2.0 } else { 0.6 }, seed);
    if big {
        s.click(0.0, 1.6);
        s.thump(0.0, Glide(190.0, 34.0, 17.0), 0.17, 1.15, 3.2);
    } else {
        s.click(0.0, 0.7);
        s.thump(0.0, Glide(240.0, 80.0, 45.0), 0.028, 0.8, 1.8);
    }
    match e {
        // folgore: lo strappo dell'aria, poi le scariche che corrono a terra
        0 => {
            s.hiss(0.0, High, Glide(1800.0, 5000.0, 20.0), 0.0003, 0.035, 2.0);
            s.sizzle(0.0, 1.4 * k, 2600.0, 0.30 * k, 1.3);
            s.sizzle(0.05, 1.6 * k, 6200.0, 0.40 * k, 0.6);
            let fall = 0.22 * k;
            s.lay(0.0, 1.2 * k, |t, _| if (t * 98.0).fract() < 0.14 { 0.8 } else { -0.13 } * (-t / fall).exp());
            if big {
                s.hiss(0.06, Low, Glide(800.0, 120.0, 4.0), 0.02, 0.40, 1.1);
            }
        }
        // sale: cristalli
        1 => {
            s.ring(0.0, 0.6, &PANE, 0.5);
            s.grains(0.0, 1.3 * k, (90.0 * k) as usize, |s, t, g| {
                let tune = 0.55 + 0.9 * s.r.f();
                s.ring(
                    t,
                    tune,
                    &[(1700.0, 0.4, 0.014), (3250.0, 0.4, 0.012), (5400.0, 0.3, 0.008), (8100.0, 0.2, 0.005)],
                    g * 0.5,
                );
            });
            s.hiss(0.0, High, Glide(5200.0, 3800.0, 8.0), 0.001, 0.10 * k, 0.7);
        }
        // fuoco: la vampa che prende aria
        2 => {
            s.hiss(0.0, Low, Glide(300.0, 1500.0, 9.0), 0.05 * k, 0.24 * k, 2.2);
            s.hiss(0.0, Band(0.7), Glide(3800.0, 700.0, 6.0), 0.02 * k, 0.20 * k, 1.1);
            s.grains(0.04, 1.4 * k, (46.0 * k) as usize, |s, t, g| s.crack(t, 1.5, g * 0.45));
        }
        // acqua
        3 => {
            s.hiss(0.0, Band(0.6), Glide(4600.0, 800.0, 7.0), 0.004, 0.20 * k, 1.7);
            s.hiss(0.06 * k, High, Glide(3500.0, 5200.0, 5.0), 0.05 * k, 0.28 * k, 0.45);
            s.grains(0.03, 1.5 * k, (110.0 * k) as usize, |s, t, g| {
                let hz = 320.0 + 1500.0 * s.r.f().powi(2);
                s.drop(t, hz, 0.014, g * 0.5);
            });
        }
        // vento: due fischi che si inseguono
        4 => {
            for (a, b) in [(320.0, 0.0), (505.0, 0.07)] {
                let (mut f, len) = (Svf::default(), 1.6 * k);
                s.lay(b * k, len, |t, r| {
                    let u = t / len;
                    let hz = a * (1.0 + 1.6 * (u * 3.14).sin());
                    f.run(r.s(), hz, 7.0).1 * (u * 9.0).min(1.0) * (1.0 - u).powi(2) * 4.5
                });
            }
            s.hiss(0.0, Band(0.6), Glide(1800.0, 500.0, 7.0), 0.02, 0.16 * k, 1.0);
        }
        // roccia
        5 => {
            s.hiss(0.0, Low, Glide(3600.0, 220.0, 14.0), 0.0008, 0.16 * k, 1.8);
            s.ring(0.0, 0.45, &[(470.0, 0.8, 0.05), (1130.0, 0.6, 0.03), (2040.0, 0.4, 0.02)], 0.9);
            s.rubble(0.02, 1.7 * k, (110.0 * k) as usize, 0.75, 0.6);
        }
        // acido: frigge e ribolle
        6 => {
            s.sizzle(0.0, 1.8 * k, 5400.0, 0.55 * k, 0.8);
            s.hiss(0.0, High, Glide(4200.0, 6000.0, 4.0), 0.01, 0.35 * k, 0.5);
            s.grains(0.0, 1.5 * k, (50.0 * k) as usize, |s, t, g| {
                let hz = 130.0 + 330.0 * s.r.f();
                s.drop(t, hz, 0.030, g * 0.8);
            });
            s.squelch(0.0, 0.5 * k, 0.9);
        }
        // luce: un coro che si apre di colpo
        _ => {
            s.choir(0.0, 1.9 * k, &[293.7, 440.0, 587.3, 740.0], 0.018, 2.4);
            s.bell(0.0, 1174.7, 0.30 * k, 0.5);
            s.hiss(0.0, High, Glide(6000.0, 9000.0, 5.0), 0.003, 0.18 * k, 0.4);
        }
    }
    s.press(if big { 2.0 } else { 1.4 });
    s
}

/// Un suono finito: tra -1 e 1, tutti alla stessa forza sentita, così i volumi di [`spec`] vogliono dire qualcosa.
pub fn render(c: Cue, k: usize) -> Vec<f32> {
    let id = all().iter().position(|x| *x == c).unwrap_or(0) as u32;
    let mut s = paint(c, k, id * 97 + k as u32 * 13 + 5).buf;
    let looped = matches!(c, Cue::LoopFire | Cue::LoopHiss | Cue::LoopArc | Cue::LoopHum | Cue::LoopScrape);
    // via la corrente continua: consuma volume e non si sente
    let mut f = Svf::default();
    s.iter_mut().for_each(|x| *x = f.run(*x, 24.0, 0.707).2);
    if looped {
        // la coda si scioglie nell'inizio: gira senza giunta
        let n = (0.35 * RATE) as usize;
        let keep = s.len() - n;
        for i in 0..n {
            let u = i as f32 / n as f32;
            s[i] = s[i] * u.sqrt() + s[keep + i] * (1.0 - u).sqrt();
        }
        s.truncate(keep);
    } else {
        let n = s.len();
        let tail = ((0.05 * RATE) as usize).min(n / 4);
        for i in 0..tail {
            s[n - 1 - i] *= i as f32 / tail as f32;
        }
    }
    let peak = s.iter().fold(1e-6f32, |a, x| a.max(x.abs()));
    // la forza sentita è quella dei 40 ms più pieni, contando poco i bassi come fa l'orecchio
    let mut ear = Svf::default();
    let heard: Vec<f32> = s.iter().map(|x| ear.run(*x, 180.0, 0.6).2.mul_add(0.8, x * 0.2)).collect();
    let loud = heard
        .chunks((0.04 * RATE) as usize)
        .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
        .fold(1e-6f32, f32::max);
    let gain = (0.26 / loud).min(1.6 / peak);
    s.iter_mut().for_each(|x| {
        let y = *x * gain;
        // chi sporge si piega invece di tagliarsi
        *x = if y.abs() > 0.7 { y.signum() * (0.7 + 0.3 * ((y.abs() - 0.7) / 0.3).tanh()) } else { y };
    });
    s
}
