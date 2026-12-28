//! Il tempo che passa e il tempo che fa: le ore scorrono, le nuvole arrivano, il temporale si annuncia col vento.
//!
//! Una zona ha una fila di tappe tirata dal suo numero; ognuna dura qualche minuto e scivola nella successiva. Tutto esce
//! dai secondi passati dall'atterraggio: niente da ricordare, e chi guarda la mappa sa già che cosa arriva.
//! Qui c'è solo ciò che conta per giocare; colori e luce stanno in `view/day.rs`.
use super::voxel::hash3;
use super::{BLAST, Ev, Out, World, matter};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hour {
    Dawn,
    Morning,
    Noon,
    Sunset,
    Night,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weather {
    Clear,
    Cloudy,
    Haze,
    Storm,
}
use Hour::*;
use Weather::*;
pub const HOURS: [(Hour, f32); 5] = [(Dawn, 1.5), (Morning, 3.0), (Noon, 3.0), (Sunset, 1.5), (Night, 0.8)];
pub const WEATHERS: [(Weather, f32); 4] = [(Clear, 4.0), (Cloudy, 3.0), (Haze, 1.0), (Storm, 1.5)];

/// Una tappa: che cielo c'è, per quanti secondi resta fermo, e quanti ne mette a diventare il prossimo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key {
    pub hour: Hour,
    pub weather: Weather,
    pub hold: f32,
    pub turn: f32,
}
/// L'aria di adesso.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Air {
    /// La tappa in corso, la prossima, e quanto si è già passati da una all'altra.
    pub from: Key,
    pub to: Key,
    pub k: f32,
    /// Verso dove tira il vento; lungo 1 è una brezza che si vede sull'erba.
    pub wind: Vec2,
    /// Quanto piove, e quanto è buio, 0..1.
    pub rain: f32,
    pub dark: f32,
    /// Quanto è fitta la foschia, 0..1.
    pub haze: f32,
}
impl Default for Air {
    fn default() -> Air {
        let k = Key { hour: Noon, weather: Clear, hold: f32::MAX, turn: 1.0 };
        Air { from: k, to: k, k: 0.0, wind: vec2(0.85, 0.5) * 0.5, rain: 0.0, dark: 0.0, haze: 0.0 }
    }
}
impl Air {
    /// Quanto lontano si viene visti e sentiti, rispetto a una giornata limpida: vale solo per chi non sa ancora niente.
    pub fn sight(&self) -> f32 {
        (1.0 - 0.22 * self.rain - 0.22 * self.dark - 0.18 * self.haze).max(0.6)
    }
    /// La pioggia copre passi e spari.
    pub fn hearing(&self) -> f32 {
        1.0 - 0.35 * self.rain
    }
}

pub fn pick<T: Copy>(list: &[(T, f32)], roll: f32) -> T {
    let mut left = roll * list.iter().map(|x| x.1).sum::<f32>();
    list.iter().find(|x| (left -= x.1, left < 0.0).1).unwrap_or(&list[0]).0
}
/// Come comincia una zona.
pub fn first(seed: u32) -> (Hour, Weather) {
    let h = |s| hash3(IVec3::new(seed as i32, 5, 1), s);
    (pick(&HOURS, h(11)), pick(&WEATHERS, h(12)))
}

const KEYS: usize = 16;
#[derive(Clone, Debug)]
pub struct Clime {
    pub keys: Vec<Key>,
    seed: u32,
    /// Da che secondo si comincia e quanto corre, per le prove (`--ora`, `--corri`).
    from: f32,
    rush: f32,
}
fn after(name: &str) -> Option<f32> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)?.parse().ok())
}
/// Il cielo chiesto da riga di comando con `--cielo`: decine l'ora, unità il tempo.
pub fn asked() -> Option<(Hour, Weather)> {
    let n = after("--cielo")? as usize;
    Some((HOURS[(n / 10).min(4)].0, WEATHERS[(n % 10).min(3)].0))
}
impl Clime {
    /// Il tempo di una zona. Con `--cielo` resta quello chiesto, con `--passa` parte da lì e poi cambia.
    pub fn over(seed: u32) -> Clime {
        let c = match asked() {
            Some((h, w)) if std::env::args().any(|a| a == "--passa") => Clime::starting(seed, h, w),
            Some((h, w)) => Clime::still(seed, h, w),
            None => Clime::roll(seed),
        };
        Clime { from: after("--ora").unwrap_or(0.0), rush: after("--corri").unwrap_or(1.0), ..c }
    }
    pub fn roll(seed: u32) -> Clime {
        let (mut hour, mut weather) = first(seed);
        let mut keys: Vec<Key> = vec![];
        let mut dry = 0;
        for i in 0..KEYS {
            let h = |s| hash3(IVec3::new(seed as i32, 17, i as i32), s);
            // il primo cielo dura meno: che le cose cambiano si deve capire presto
            let hold = if weather == Storm { 110.0 } else { 120.0 } + 70.0 * h(1) * if i == 0 { 0.3 } else { 1.0 };
            // due tappe per ogni ora, e si comincia a metà della prima
            let later = i % 2 == (seed % 2) as usize;
            let next = if later { [Morning, Noon, Sunset, Night, Dawn][hour as usize] } else { hour };
            dry = if weather == Storm { 0 } else { dry + 1 };
            // il temporale non cade mai dal sereno: prima si annuvola. E non si fa aspettare più di quattro tappe
            let then = match weather {
                Cloudy if dry >= 3 => Storm,
                Clear | Haze if dry >= 2 => Cloudy,
                Clear => pick(&[(Cloudy, 3.0), (Haze, 1.0)], h(2)),
                Cloudy => pick(&[(Storm, 3.0), (Clear, 2.0), (Haze, 1.0)], h(2)),
                Haze => pick(&[(Clear, 1.0), (Cloudy, 2.0)], h(2)),
                Storm => pick(&[(Clear, 2.0), (Haze, 1.5), (Cloudy, 1.0)], h(2)),
            };
            let turn = if next == Night || hour == Night && later { 130.0 } else { 70.0 };
            keys.push(Key { hour, weather, hold, turn });
            (hour, weather) = (next, then);
        }
        Clime { keys, seed, from: 0.0, rush: 1.0 }
    }
    /// Un cielo solo, sempre quello.
    pub fn still(seed: u32, hour: Hour, weather: Weather) -> Clime {
        Clime { keys: vec![Key { hour, weather, hold: f32::MAX, turn: 1.0 }], seed, from: 0.0, rush: 1.0 }
    }
    /// Comincia da un altro cielo e poi va avanti come al solito.
    pub fn starting(seed: u32, hour: Hour, weather: Weather) -> Clime {
        let same = |s: &u32| first(*s) == (hour, weather);
        Clime { seed, ..Clime::roll((seed..seed + 4000).find(same).unwrap_or(seed)) }
    }
    fn weigh(key: Key) -> (f32, f32, f32, f32) {
        // vento, pioggia, buio, foschia
        let wind = match key.weather {
            Clear => 0.55,
            Cloudy => 0.95,
            Haze => 0.18,
            Storm => 2.1,
        };
        (wind, (key.weather == Storm) as u8 as f32, (key.hour == Night) as u8 as f32, (key.weather == Haze) as u8 as f32)
    }
    /// Dove si è nella fila dopo `t` secondi.
    fn place(&self, mut t: f32) -> (usize, usize, f32) {
        let last = self.keys.len() - 1;
        for (i, k) in self.keys.iter().enumerate().take(last) {
            if t < k.hold + k.turn {
                return (i, i + 1, ((t - k.hold) / k.turn).max(0.0));
            }
            t -= k.hold + k.turn;
        }
        (last, last, 0.0)
    }
    pub fn at(&self, t: f32) -> Air {
        // le prove corrono solo da quando si comincia a guardare
        let t = if self.rush == 1.0 { self.from + t } else { self.from + (t - 5.0).max(0.0) * self.rush };
        let (a, b, k) = self.place(t);
        let (from, to) = (self.keys[a], self.keys[b]);
        let mix = |x: (f32, f32, f32, f32), y: (f32, f32, f32, f32), k: f32| {
            let l = |a: f32, b: f32| a + (b - a) * k;
            (l(x.0, y.0), l(x.1, y.1), l(x.2, y.2), l(x.3, y.3))
        };
        let (_, rain, dark, haze) = mix(Self::weigh(from), Self::weigh(to), k);
        // il vento arriva prima delle nuvole che lo portano: è l'avviso
        let (c, d, j) = self.place(t + 45.0);
        let wind = mix(Self::weigh(self.keys[c]), Self::weigh(self.keys[d]), j).0;
        let turn = hash3(IVec3::new(self.seed as i32, 23, 4), 7) * TAU + 0.5 * (t / 140.0).sin();
        let gust = 1.0 + 0.22 * (t * 0.21).sin() * (t * 0.083 + 1.0).sin();
        // la pioggia comincia quando il cielo è già scuro, e smette prima che schiarisca
        let rain = ((rain - 0.45) / 0.45).clamp(0.0, 1.0);
        Air { from, to, k, wind: Vec2::from_angle(turn) * wind * gust, rain, dark, haze }
    }
    /// Che cosa cambia dopo l'inizio, come lo si dice a chi parte: il primo temporale e il buio, se arrivano presto.
    pub fn later(&self) -> Option<&'static str> {
        let first = self.keys[0];
        let soon = &self.keys[1..self.keys.len().min(5)];
        let storm = first.weather != Storm && soon.iter().any(|k| k.weather == Storm);
        let night = first.hour != Night && soon.iter().any(|k| k.hour == Night);
        match (storm, night) {
            (true, true) => Some("poi temporale, e scende la notte"),
            (true, _) => Some("poi temporale"),
            (_, true) => Some("poi scende la notte"),
            _ => None,
        }
    }
}

/// Un fulmine: dove è caduto e quando, in secondi dall'atterraggio.
#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    pub at: Vec3,
    pub t: f32,
}
/// Secondi tra un fulmine e l'altro, e a che distanza da chi gioca possono cadere.
const EVERY: (f32, f32) = (9.0, 17.0);
const NEAR: f32 = 34.0;
const FAR: f32 = 210.0;

impl World {
    /// Aggiorna l'aria e, nel temporale, fa cadere i fulmini: sempre su qualcosa di alto, mai addosso a chi gioca.
    pub(super) fn run_clime(&mut self, out: &mut Out) {
        let Some(s) = &self.shift else { return };
        let t = s.time;
        self.air = s.clime.at(t);
        if self.air.rain < 0.6 {
            self.brew = t + 3.0;
            return;
        }
        if t < self.brew {
            return;
        }
        self.brew = t + EVERY.0 + (EVERY.1 - EVERY.0) * self.rng.f();
        let me = self.players[0].pos;
        // il più alto fra quelli a portata, con un po' di fortuna: gli alberi in cima ai colli ci vanno per primi
        let mut best: Option<(f32, usize)> = None;
        for _ in 0..60 {
            if self.props.is_empty() {
                break;
            }
            let w = (self.rng.f() * self.props.len() as f32) as usize % self.props.len();
            let p = &self.props[w];
            let d = p.body.pose.translation.distance(me);
            let top = p.body.grid.dims.y as f32 * p.body.grid.size;
            if (NEAR..FAR).contains(&d) && top > 4.0 && self.nests.iter().all(|n| n.inside(p.body.pose.translation) < -8.0) {
                let score = top + p.body.pose.translation.y * 0.3 - d * 0.03 + 5.0 * self.rng.f();
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, w));
                }
            }
        }
        let Some((_, w)) = best else { return };
        let (at, m) = {
            let g = &self.props[w].body.grid;
            // la cella più alta
            let Some(i) = g.solid().max_by_key(|&i| g.cell_of(i).y) else { return };
            let at = self.props[w].body.pose.transform_point(g.center(g.cell_of(i)));
            (at, matter::of(g.main()).kind)
        };
        self.bolts.push(Bolt { at, t });
        if self.bolts.len() > 4 {
            self.bolts.remove(0);
        }
        out.ev.push(Ev::Bolt(at));
        // colpito in cima e spaccato a mezza altezza: un albero si apre e cade, un camino salta. L'indice vale ancora: i
        // conti su che cosa resta in piedi li fa `ask`, più tardi
        let foot = self.soil.on(at);
        for up in [1.0, 0.45] {
            self.hit_prop(w, foot + (at - foot) * up, vec3(self.air.wind.x, 0.3, self.air.wind.y).normalize(), &BLAST, out);
        }
        if m == matter::Break::Splinter {
            self.meadow.kindle(foot, 0.8);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_cambia_e_si_annuncia() {
        let (mut storms, mut nights) = (0, 0);
        for seed in 0..300 {
            let c = Clime::roll(seed);
            assert_eq!((c.keys[0].hour, c.keys[0].weather), first(seed));
            // entro cinque minuti qualcosa è cambiato, e un temporale arriva solo dopo le nuvole
            assert!(c.at(300.0).from != c.keys[0] || c.at(300.0).k > 0.5, "zona {seed} ferma");
            for w in c.keys.windows(2) {
                assert!(w[1].weather != Storm || w[0].weather == Cloudy, "zona {seed}: temporale dal nulla");
            }
            storms += (0..900).any(|t| c.at(t as f32).rain > 0.5) as usize;
            nights += (0..1200).any(|t| c.at(t as f32).dark > 0.5) as usize;
            // niente salti: né nel vento né nella pioggia
            let mut was = c.at(0.0);
            for t in 1..4000 {
                let now = c.at(t as f32 * 0.5);
                assert!(now.wind.distance(was.wind) < 0.09 && (now.rain - was.rain).abs() < 0.03, "zona {seed}, salto a {t}: {was:?} {now:?}");
                was = now;
            }
        }
        println!("temporali {storms}, notti {nights} su 300");
        assert!(storms > 200 && nights > 120);
    }
}
