//! Quanta pressione regge chi gioca. Il numero di nemici non c'entra: qui si decide ogni quanto uno di loro può colpire.
//!
//! Tre regole, prese da ciò che fanno i giochi con tanti nemici e misurate con `folla_pressione_*`:
//! - un colpo per volta (`GAP`): due nemici non caricano nello stesso istante, così ogni colpo si può vedere e schivare;
//! - dopo un colpo a segno gli altri aspettano un attimo (`SPARE`): non si passa da sani a morti senza poter fare niente;
//! - la tensione (`Strain::load`) sale coi danni, con le uccisioni da vicino e con chi sta addosso; in cima la folla si allarga e
//!   attacca in pochi finché non è scesa (`EASE`). Restano tutti lì attorno: è un respiro, non una pausa.
use super::flayed::flat;
use super::mind::Mood;
use super::{DT, World};

/// Secondi fra l'inizio di un attacco e il prossimo; con l'orda che si chiude sono meno.
const GAP: f32 = 0.50;
const RAGE: f32 = 0.45;
/// Secondi senza nuovi attacchi dopo un colpo a segno.
const SPARE: f32 = 0.95;
/// Quanta tensione portano un punto di vita perso, un nemico ucciso da vicino e un secondo con qualcuno addosso.
const PAIN: f32 = 0.017;
const KILL: f32 = 0.03;
const CROWD: f32 = 0.025;
/// Quanta ne va via al secondo mentre si combatte, e durante il respiro.
const FADE: (f32, f32) = (0.030, 0.10);
/// Il respiro finisce quando la tensione è scesa fin qui.
const EASE: f32 = 0.35;

#[derive(Clone, Debug, Default)]
pub struct Strain {
    /// 0 tranquillo, 1 al limite.
    pub load: f32,
    /// La folla gli sta lasciando un momento.
    ease: bool,
    /// Secondi dall'inizio dell'ultimo attacco, e dall'ultimo colpo a segno.
    swing: f32,
    hit: f32,
    kills: usize,
}
impl Strain {
    pub fn easing(&self) -> bool {
        self.ease
    }
    /// Nessuno può cominciare un attacco adesso.
    pub(super) fn hold(&self, rage: bool) -> bool {
        let k = if rage { RAGE } else { 1.0 };
        self.swing < GAP * k || self.hit < SPARE * k
    }
    pub(super) fn swung(&mut self) {
        self.swing = 0.0;
    }
    /// Un colpo a segno. I morsetti delle pozze non contano come un attacco.
    pub(super) fn struck(&mut self, dmg: f32) {
        self.load += dmg * PAIN;
        if dmg > 3.0 {
            self.hit = 0.0;
        }
    }
}

impl World {
    pub(super) fn run_strain(&mut self) {
        let kills = self.kills + self.squashed;
        for p in &mut self.players {
            let near = self.pack.iter().filter(|f| f.mind.mood == Mood::Hunt && flat(f.pos - p.pos).length() < 5.0).count();
            let s = &mut p.strain;
            (s.swing, s.hit) = (s.swing + DT, s.hit + DT);
            let fresh = kills.saturating_sub(std::mem::replace(&mut s.kills, kills));
            if near > 0 && !s.ease {
                s.load += KILL * fresh as f32 + CROWD * near.min(4) as f32 * DT;
            }
            s.load = (s.load - if s.ease { FADE.1 } else { FADE.0 } * DT).clamp(0.0, 1.15);
            s.ease = if s.ease { s.load > EASE } else { s.load >= 1.0 };
        }
    }
}
