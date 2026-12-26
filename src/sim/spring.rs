//! La Sorgente: la terra si gonfia, poi un geyser la spacca. Chi ci sta sopra vola: i nemici e anche chi l'ha chiamata,
//! che però non si fa niente. L'acqua ricade per qualche secondo e cura tutti quelli che ci stanno sotto.
use super::flayed::flat;
use super::soil::Scar;
use super::{DT, Ev, Out, Shot, Way, World};
use bevy::math::{Vec2, Vec3, vec3};
use std::collections::BTreeMap;

/// Secondi: la terra che si gonfia, il getto, la pioggia che resta, e l'acqua nella buca.
pub const SWELL: f32 = 1.4;
pub const JET: f32 = 1.7;
pub const RAIN: f32 = 7.0;
pub const POOL: f32 = 45.0;
/// Raggio di chi viene lanciato, e raggio della pioggia.
pub const BURST: f32 = 15.0;
pub const WET: f32 = 26.0;
/// Fin dove l'onda solleva i nemici.
pub const WAVE: f32 = 30.0;
/// Vita al secondo sotto la pioggia.
const HEAL: f32 = 11.0;
/// Quanto in alto parte chi sta in mezzo, in metri al secondo.
const UP: f32 = 25.0;
/// Chi gioca viene lanciato un po' meno: deve poter mirare a dove ricade.
const RIDE: f32 = 17.0;
const MOST: usize = 12;
/// Danno di chi ricade: 1 è uno scorticato intero.
const FALL: f32 = 0.75;

pub enum Sign {
    Call { at: Vec3 },
    Burst { at: Vec3 },
}

pub struct Spring {
    pub t: f32,
    /// Quota del terreno com'era.
    pub at: Vec3,
    scar: Scar,
    seen: BTreeMap<u32, u32>,
}
impl Spring {
    /// Quanto è alto il getto, 0..1.
    pub fn jet(&self) -> f32 {
        let t = self.t - SWELL;
        (t / 0.16).clamp(0.0, 1.0) * (1.0 - ((t - JET) / 0.7).clamp(0.0, 1.0).powi(2))
    }
    /// Quanto piove, 0..1.
    pub fn rain(&self) -> f32 {
        let t = self.t - SWELL - 0.5;
        (t / 0.6).clamp(0.0, 1.0) * ((RAIN - t) / 1.2).clamp(0.0, 1.0)
    }
}

/// Il getto sfonda ciò che gli sta sopra.
const SPOUT: Shot = Shot { way: Way::Pierce, radius: 1.0, wide: 1.4, power: 30.0, force: 16.0, pierce: 6.0, crack: 0.0, heat: 0.0 };

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl World {
    pub fn call_spring(&mut self, at: Vec3) {
        let at = self.soil.on(at);
        let scar = Scar { deep: 3.0, rim: 1.9, ..Default::default() };
        self.springs.push(Spring { t: 0.0, at, scar, seen: BTreeMap::new() });
        self.ev.push(Ev::Spring(Sign::Call { at }));
    }

    pub(super) fn run_springs(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.springs) {
            let was = s.t;
            s.t += DT;
            let c = Vec2::new(s.at.x, s.at.z);
            if s.t < SWELL {
                // la gobba cresce a scatti, sempre più in fretta
                if self.tick.is_multiple_of(5) {
                    let k = (s.t / SWELL).powi(2);
                    self.gash(&mut s.scar, s.at, 14.0, |p| (0.0, k * ease((13.0 - p.distance(c)) / 11.0)));
                }
            } else if was < SWELL {
                self.erupt(&mut s, out);
            }
            if s.jet() > 0.0 {
                self.lift(&mut s, out);
            }
            if s.t < SWELL + JET + 6.0 {
                self.splat(&mut s, out);
            }
            if s.rain() > 0.0 {
                self.drench(&s, out);
            }
            if s.t < SWELL + POOL {
                self.springs.push(s);
            }
        }
    }

    fn erupt(&mut self, s: &mut Spring, out: &mut Out) {
        let at = s.at;
        let c = Vec2::new(at.x, at.z);
        out.ev.push(Ev::Spring(Sign::Burst { at }));
        self.gash(&mut s.scar, at, 17.0, |p| {
            let d = p.distance(c) + 0.7 * (super::soil::lump(p * 0.6, 77) - 0.5);
            (ease((9.0 - d) / 5.5), ease((d - 5.0) / 3.0) * ease((14.0 - d) / 6.0))
        });
        let under = move |p: Vec3| flat(p - at).length() < 7.5 && p.y > at.y - 3.5;
        self.gouge(at, 8.0, under, |c| flat(c - at) * 1.2 + Vec3::Y * 13.0, out);
        self.maul_throats(at, 8.0, &SPOUT, 4, out);
        self.blast_portals(at, 8.0, &SPOUT, out);
        for c in 0..self.chunks.len() {
            let d = flat(self.chunks[c].body.pose.translation - at);
            if d.length() < BURST {
                self.kick(c, d.normalize_or(Vec3::X) * 4.0 + Vec3::Y * 12.0 * (1.2 - d.length() / BURST));
            }
        }
        // chi gioca ci si può far lanciare apposta
        for p in &mut self.players {
            let d = flat(p.pos - at);
            let k = 1.0 - d.length() / (BURST * 0.6);
            if k > 0.0 && p.hp > 0.0 && !p.drop {
                p.vel = vec3(p.vel.x + d.x * 0.6, RIDE * (0.6 + 0.4 * k), p.vel.z + d.z * 0.6);
                p.pos.y += 0.1;
                p.grounded = false;
            }
        }
    }

    /// Finché l'acqua sale, chi ci entra parte con lei.
    fn lift(&mut self, s: &mut Spring, out: &mut Out) {
        let at = s.at;
        // il primo colpo prende tutti attorno, poi l'onda corre in fuori e solleva il resto dell'orda
        let t = s.t - SWELL;
        let wide = match t {
            _ if t < 0.25 => BURST,
            _ if t < 1.2 => BURST + (WAVE - BURST) * (t - 0.25) / 0.7,
            _ => 7.0,
        }
        .min(WAVE);
        let mut spin = self.rng.f();
        self.reap(
            &mut s.seen,
            MOST,
            |f| {
                let d = flat(f.at - at);
                let k = 1.0 - d.length() / (WAVE + f.r);
                (d.length() < wide + f.r).then(|| {
                    spin = (spin * 7.31 + 0.137).fract();
                    let up = UP * (0.42 + 0.58 * k) * (0.85 + 0.3 * spin);
                    (0.0, d.normalize_or(Vec3::X) * (3.0 + 4.0 * spin) + Vec3::Y * up)
                })
            },
            out,
        );
    }

    /// Chi è volato e tocca terra si schianta: le pulci ci restano, gli altri si fanno molto male.
    fn splat(&mut self, s: &mut Spring, out: &mut Out) {
        let now = self.tick;
        for foe in self.foes() {
            let Some(from) = s.seen.get_mut(&foe.id).filter(|t| **t < u32::MAX && now.wrapping_sub(**t) > 40) else {
                continue;
            };
            if foe.at.y - self.soil.at(foe.at) < 1.1 {
                *from = u32::MAX;
                let hurt = if flat(foe.at - s.at).length() < BURST + 4.0 { FALL } else { FALL * 0.4 };
                self.harm(foe, hurt, Vec3::NEG_Y, 3.0, out);
            }
        }
    }

    /// La pioggia: cura chi gioca e lava la terra.
    fn drench(&mut self, s: &Spring, out: &mut Out) {
        let k = s.rain();
        for p in &mut self.players {
            if p.hp > 0.0 && flat(p.pos - s.at).length() < WET {
                p.hp = (p.hp + HEAL * k * DT).min(100.0);
            }
        }
        if self.tick.is_multiple_of(6) {
            let (r, a) = (WET * 0.9 * self.rng.f().sqrt(), self.rng.f() * std::f32::consts::TAU);
            let p = self.soil.on(s.at + vec3(a.cos(), 0.0, a.sin()) * r);
            self.scour(p, 3.6, Vec3::Y, 3.0, |_| 1.2, out);
        }
    }
}
