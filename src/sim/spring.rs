//! La Sorgente: l'acqua zampilla e piove tutt'attorno. Cura chi gioca e bagna i nemici, che rallentano.
//! La terra non si muove e nessuno vola: è una cura, a uccidere ci pensano gli altri miracoli.
use super::flayed::flat;
use super::{DT, Ev, Out, World};
use bevy::math::{Vec3, vec3};

/// Secondi: l'acqua che preme, il getto che cala, la pioggia, e la pozza che si asciuga.
pub const SWELL: f32 = 0.7;
pub const JET: f32 = 5.0;
pub const RAIN: f32 = 6.0;
pub const POOL: f32 = 12.0;
/// Raggio della pioggia: chi ci sta dentro si cura, o si bagna.
pub const WET: f32 = 13.0;
/// Vita al secondo sotto la pioggia.
const HEAL: f32 = 14.0;
/// Secondi che un nemico resta bagnato dopo l'ultima goccia, e quanto va più piano.
const SOAK: f32 = 5.0;
pub const SLOW: f32 = 0.55;

pub enum Sign {
    Call { at: Vec3 },
    Burst { at: Vec3 },
}

pub struct Spring {
    pub t: f32,
    pub at: Vec3,
}
impl Spring {
    /// Quanto è alto il getto, 0..1.
    pub fn jet(&self) -> f32 {
        let t = self.t - SWELL;
        (t / 0.18).clamp(0.0, 1.0) * (1.0 - ((t - JET) / 0.8).clamp(0.0, 1.0).powi(2))
    }
    /// Quanto piove, 0..1.
    pub fn rain(&self) -> f32 {
        let t = self.t - SWELL - 0.3;
        (t / 0.5).clamp(0.0, 1.0) * ((RAIN - t) / 1.0).clamp(0.0, 1.0)
    }
}

impl World {
    pub fn call_spring(&mut self, at: Vec3) {
        let at = self.soil.on(at);
        self.springs.push(Spring { t: 0.0, at });
        self.ev.push(Ev::Spring(Sign::Call { at }));
    }

    pub(super) fn run_springs(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.springs) {
            let was = s.t;
            s.t += DT;
            if was < SWELL && s.t >= SWELL {
                out.ev.push(Ev::Spring(Sign::Burst { at: s.at }));
            }
            if s.rain() > 0.0 {
                self.drench(&s, out);
            }
            if s.t < SWELL + POOL {
                self.springs.push(s);
            }
        }
    }

    /// La pioggia: cura chi gioca, bagna i nemici, lava la terra.
    fn drench(&mut self, s: &Spring, out: &mut Out) {
        let k = s.rain();
        let under = |p: Vec3| flat(p - s.at).length() < WET;
        for p in &mut self.players {
            if p.hp > 0.0 && under(p.pos) {
                p.hp = (p.hp + HEAL * k * DT).min(100.0);
            }
        }
        self.pack.iter_mut().filter(|f| under(f.pos)).for_each(|f| f.wet = SOAK);
        self.fleas.iter_mut().filter(|f| under(f.pos)).for_each(|f| f.wet = SOAK);
        self.hoard.iter_mut().filter(|f| under(f.pos)).for_each(|f| f.wet = SOAK);
        self.otri.iter_mut().filter(|f| under(f.pos)).for_each(|f| f.wet = SOAK);
        if self.tick.is_multiple_of(6) {
            let (r, a) = (WET * 0.9 * self.rng.f().sqrt(), self.rng.f() * std::f32::consts::TAU);
            let p = self.soil.on(s.at + vec3(a.cos(), 0.0, a.sin()) * r);
            self.scour(p, 3.6, Vec3::Y, 3.0, |_| 1.2, out);
        }
    }
}
