//! Come cadono i pezzi di carne.
//!
//! Per il motore fisico un pezzo di carne contro una struttura di cubetti costa quanto un masso: con una ventina di
//! corpi aperti insieme erano 15 ms a passo. La carne però non deve spingere né reggere le strutture: qui tocca terra e muri
//! solo con sei punti, le sue estremità. Volo, giunture, peso e urti tra un pezzo e l'altro restano al motore fisico,
//! così i pezzi si ammucchiano.
use super::matter::{self, Break};
use super::voxel::Grid;
use super::{Chunk, DT, World};
use bevy::math::{IVec3, Vec3};

/// Quanto frena strisciare, e quanto rimbalza.
const GRIP: f32 = 0.7;
const BOUNCE: f32 = 0.1;

/// Le estremità di un pezzo di carne; vuoto per le materie dure, che si urtano davvero.
pub fn tips(g: &Grid, main: u8) -> Vec<Vec3> {
    if matter::of(main).kind != Break::Pulp || g.count == 0 {
        return vec![];
    }
    let mut best = [(f32::MIN, Vec3::ZERO); 6];
    for i in g.solid() {
        let p = g.center(g.cell_of(i));
        for (k, b) in best.iter_mut().enumerate() {
            let v = p[k / 2] * if k % 2 == 0 { 1.0 } else { -1.0 };
            if v > b.0 {
                *b = (v, p);
            }
        }
    }
    best.map(|b| b.1).to_vec()
}

impl World {
    /// Se il punto è dentro qualcosa: da che parte uscirne e di quanto.
    fn sunk(&self, p: Vec3, mid: Vec3) -> Option<(Vec3, f32)> {
        let y = self.soil.at(p);
        if p.y < y {
            let n = self.soil.normal(p);
            return Some((n, (y - p.y) * n.y));
        }
        self.props.near(p, 0.0).filter(|w| !w.soft).find_map(|w| {
            let g = &w.body.grid;
            let c = ((w.body.pose.inverse_transform_point(p) - g.origin) / g.size).floor().as_ivec3();
            if !matter::firm(g.get(c)) {
                return None;
            }
            // se in alto c'è posto sale, se no torna da dove è venuto
            Some(match (1..4).find(|&k| g.get(c + IVec3::Y * k) == 0) {
                Some(k) => (Vec3::Y, (k as f32 - 0.5) * g.size),
                None => ((mid - p).with_y(0.0).normalize_or(Vec3::Y), g.size),
            })
        })
    }

    pub(super) fn run_gore(&mut self) {
        let mut chunks = std::mem::take(&mut self.chunks);
        let ferry = self.soil.hulk.is_some();
        for (k, c) in chunks.iter_mut().enumerate().filter(|c| !c.1.tips.is_empty()) {
            // sulla creatura il motore fisico risveglia tutto a ogni passo, perché si sposta con lei: chi si era fermato e
            // non ha preso colpi torna dov'era, e solo ogni tanto si guarda se gli manca il pavimento
            let b = &mut self.phys.bodies[c.rb];
            let still = ferry && c.rest > 0.4 && b.linvel().length() < 0.3 && b.angvel().length() < 0.6;
            if still && !b.is_sleeping() && !(self.tick as usize + k).is_multiple_of(30) {
                b.set_translation(b.translation() - b.linvel() * DT, false);
                b.set_linvel(Vec3::ZERO, false);
                b.set_angvel(Vec3::ZERO, false);
                b.sleep();
                continue;
            }
            self.flop(c);
        }
        self.chunks = chunks;
    }
    /// Poggia su un altro pezzo?
    fn piled(&self, c: &Chunk) -> bool {
        let on = |h: &_| self.phys.narrow_phase.contact_pairs_with(*h).any(|p| p.has_any_active_contact());
        self.phys.bodies[c.rb].colliders().iter().any(on)
    }
    fn flop(&mut self, c: &mut Chunk) {
        let b = &self.phys.bodies[c.rb];
        if b.is_sleeping() {
            return;
        }
        let (pose, mid, mass) = (*b.position(), b.center_of_mass(), b.mass());
        let hits: Vec<(Vec3, Vec3, f32)> = c
            .tips
            .iter()
            .filter_map(|t| {
                let p = pose.transform_point(*t);
                self.sunk(p, mid).map(|(n, deep)| (p, n, deep))
            })
            .collect();
        if hits.is_empty() && !self.piled(c) {
            c.rest = 0.0;
            return;
        }
        let b = &mut self.phys.bodies[c.rb];
        let lag = b.mass_properties().effective_world_inv_inertia;
        for (p, n, _) in &hits {
            let arm = *p - mid;
            let v = b.linvel() + b.angvel().cross(arm);
            let vn = v.dot(*n);
            if vn >= 0.0 {
                continue;
            }
            // più il punto è lontano dal centro, più l'urto fa girare e meno ferma; col peso vero, se no il pezzo rimbalza
            // più forte di come è arrivato
            let push = *n * -vn;
            let turn = arm.cross(push.normalize());
            let m = 1.0 / (1.0 / mass + turn.dot(lag * turn));
            let slide = v - *n * vn;
            let grip = (GRIP * -vn / slide.length().max(1e-3) + 0.10).min(1.0);
            b.apply_impulse_at_point((*n * (-vn * (1.0 + BOUNCE)) - slide * grip) * m, *p, true);
        }
        let out = hits.iter().map(|h| h.1 * h.2).fold(Vec3::ZERO, |a, b| if b.length() > a.length() { b } else { a });
        b.set_translation(b.translation() + out.clamp_length_max(0.25) * 0.5, true);
        // sfregare contro il suolo lo ferma; una volta fermo dorme finché qualcosa non lo tocca
        let slow = b.linvel().length() < 1.0;
        let (run, spin) = if slow { (0.80, 0.70) } else { (0.97, 0.90) };
        b.set_linvel(b.linvel() * run, true);
        b.set_angvel(b.angvel() * spin, true);
        let calm = b.linvel().length() < 0.35 && b.angvel().length() < 1.0;
        c.rest = if calm { c.rest + DT } else { 0.0 };
        if c.rest > 0.4 {
            b.set_linvel(Vec3::ZERO, false);
            b.set_angvel(Vec3::ZERO, false);
            b.sleep();
        }
    }
}
