//! Golia: uno scorticato cresciuto. Dentro resta della sua misura e cammina in un mondo rimpicciolito; tutto ciò
//! che entra ed esce passa da qui. Così ogni regola del corpo vale uguale, a qualunque grandezza.
use super::flayed::{Bit, Flayed, SIZE};
use super::site::Props;
use super::soil::{Land, Soil};
use super::{DT, Ev, Out, Rng, WallProbe};
use bevy::math::Vec3;

/// Quanto diventa grande, in quanto tempo, e per quanto resta così.
const BIG: f32 = 3.2;
const SWELL: f32 = 0.55;
const LAST: f32 = 7.0;
/// Il tempo gli scorre più lento: è pesante. Avanza comunque il doppio di prima.
const SLOW: f32 = 0.62;

pub struct Giant {
    pub f: Flayed,
    pub k: f32,
    /// Un punto `p` di dentro sta in `p * k + base` nel mondo.
    base: Vec3,
    t: f32,
}

/// Il mondo visto da dentro.
struct Lens<'a> {
    w: Land<'a>,
    k: f32,
    base: Vec3,
}
impl WallProbe for Lens<'_> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        // ciò che gli arriva sotto il ginocchio lo scavalca
        let hit = self.w.probe(pos * self.k + self.base, r * self.k * 0.7, lo.max(0.55) * self.k, hi * self.k);
        hit.map(|(v, n)| (v / self.k, n))
    }
    fn ground(&self, p: Vec3) -> f32 {
        (self.w.ground(p * self.k + self.base) - self.base.y) / self.k
    }
}

impl Giant {
    pub fn new(mut f: Flayed) -> Giant {
        f.pool = f.pool.max(0.5) + 0.5;
        // così grosso non lo tiene nessuna parete
        f.grip = Default::default();
        Giant { f, k: 1.0, base: Vec3::ZERO, t: 0.0 }
    }
    pub fn foot(&self) -> Vec3 {
        self.f.pos * self.k + self.base
    }
    pub fn center(&self) -> Vec3 {
        self.f.center() * self.k + self.base
    }
    fn small(&self, p: Vec3) -> Vec3 {
        (p - self.base) / self.k
    }
    /// Il tempo è passato ed è tornato della sua misura.
    pub fn done(&self) -> bool {
        self.t > LAST + SWELL
    }
    pub fn shrink(mut self) -> Flayed {
        self.f.bodies_mut().for_each(|b| b.lens = None);
        self.f.carry(self.base);
        self.f.pool = self.f.pool.min(1.0);
        self.f
    }

    pub fn update(&mut self, target: Vec3, props: &Props, soil: &Soil, rng: &mut Rng, out: &mut Out) {
        self.t += DT;
        let foot = self.foot();
        let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
        self.k = 1.0 + (BIG - 1.0) * ease(self.t / SWELL) * (1.0 - ease((self.t - LAST) / SWELL));
        self.base = foot - self.f.pos * self.k;
        let (k, base, to) = (self.k, self.base, self.small(target));
        let lens = Lens { w: Land { props, soil }, k, base };
        let was = out.hurt.len();
        // un muro intero non lo ferma: ci passa attraverso
        let ahead = foot + self.f.forward() * 1.1 * k;
        if self.k > 2.0 && (self.t / DT) as u32 % 14 == 0 && props.probe(ahead, 0.5 * k, 0.9, 3.0).is_some() {
            out.smash.push((ahead + Vec3::Y * 1.3, self.f.forward(), 6.0));
        }
        self.inside(out, |f, out| f.update(DT * (1.0 + (SLOW - 1.0) * (k - 1.0) / (BIG - 1.0)), to, &lens, rng, out));
        out.hurt[was..].iter_mut().for_each(|h| *h = (h.0 * 1.6, h.1 * 2.0));
        self.f.bodies_mut().for_each(|b| b.lens = Some((k, base)));
    }

    /// Fa qualcosa al corpo e riporta nel mondo, ingrandito, tutto ciò che ne esce.
    pub fn inside(&mut self, out: &mut Out, act: impl FnOnce(&mut Flayed, &mut Out)) {
        let mut o = Out::default();
        act(&mut self.f, &mut o);
        let (k, base) = (self.k, self.base);
        let at = |p: &mut Vec3| *p = *p * k + base;
        for e in &mut o.ev {
            match e {
                Ev::Voxels { cells, size, .. } => {
                    cells.iter_mut().for_each(|c| at(&mut c.0));
                    *size *= k;
                }
                Ev::Sound(_, p, v) => {
                    at(p);
                    *v *= 1.3;
                }
                Ev::Severed(p) | Ev::Burst(p) | Ev::Died(p, _) | Ev::Dust(p, _) | Ev::Cut(p) => at(p),
                Ev::Thud(p, v) | Ev::Step(p, v) => {
                    at(p);
                    *v *= k;
                }
                _ => {}
            }
        }
        // l'onda sulla pelle è misurata nel mondo: qui verrebbe piccola e storta
        o.ev.retain(|e| !matches!(e, Ev::Dent { .. }));
        for g in &mut o.groups {
            for (grid, pose) in &mut g.items {
                *grid = grid.scaled(k);
                at(&mut pose.translation);
            }
            for l in &mut g.links {
                (l.2, l.3) = (l.2 * k, l.3 * k);
            }
        }
        for s in &mut o.smash {
            at(&mut s.0);
        }
        out.ev.append(&mut o.ev);
        out.groups.append(&mut o.groups);
        out.smash.append(&mut o.smash);
        out.hurt.append(&mut o.hurt);
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Bit, Vec3, u8)> {
        let hit = self.f.raycast(self.small(o), d, max / self.k);
        hit.map(|(t, b, n, m)| (t * self.k, b, n, m))
    }
    /// Un colpo d'arma: sul gigante il cratere è largo quanto sugli altri.
    pub fn damage(&mut self, bit: Bit, at: Vec3, dir: Vec3, shot: &super::Shot, rng: &mut Rng, out: &mut Out) {
        let p = self.small(at);
        let small = super::Shot { radius: (shot.radius / self.k * 1.6).max(0.06 / SIZE), ..*shot };
        self.inside(out, |f, out| f.damage(bit, p, dir, &small, rng, out));
    }
}
