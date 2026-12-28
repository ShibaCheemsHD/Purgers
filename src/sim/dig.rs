//! Scavare mentre si gioca: chi scava, quanto, e tutto ciò che se ne deve accorgere.
//!
//! All'aperto si toglie la crosta (`Soil::scoop`), al massimo `soil::CRUST` metri. Attorno ai nidi, sulle pareti e sotto
//! terra, si apre il vuoto di `vault.rs`: lì chi ha l'arma giusta si fa la sua galleria.
use super::soil::Soil;
use super::vault::KNEE;
use super::voxel::mat;
use super::{Break, Ev, G_DEBRIS, G_LIMP, G_STATIC, Out, Shot, Snd, World, groups, matter};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::ColliderHandle;
use std::collections::HashMap;

/// Da quanta perforazione e quanta spinta in su un colpo smuove la terra: il Punzone sì, Caldaia e fiamma no.
const PIERCE: f32 = 2.5;
const FORCE: f32 = 5.0;
/// Il buco di un Punzone all'aperto e in una parete, e quello di uno scoppio.
const PUNCH: (f32, f32) = (1.15, 0.62);
const BITE: f32 = 1.30;
const BLAST: (f32, f32) = (2.1, 1.05);
/// Fin dove attorno a un nido si può scavare sotto terra.
const NEAR: f32 = 75.0;

/// Le pareti delle gallerie nella fisica, cubo per cubo, e com'era il cubo quando le ho fatte.
pub type Caves = HashMap<IVec3, (u32, Option<ColliderHandle>)>;

pub fn digs(shot: &Shot) -> bool {
    shot.heat == 0.0 && shot.pierce >= PIERCE && shot.force >= FORCE
}

impl World {
    /// La terra è cambiata in questo rettangolo: se ne accorgono la fisica, le strade, lo sporco e ciò che ci sta sopra.
    pub(super) fn resurface(&mut self, lo: Vec2, hi: Vec2, out: &mut Out) {
        self.soil.vault.nudge(lo, hi);
        if let Some((at, much)) = self.soil.cave_in(lo - 1.0, hi + 1.0) {
            self.soil.cuts.push((lo - 2.0, hi + 2.0));
            let cells = (0..(much * 3.0).min(60.0) as u32).map(|_| {
                let q = vec3(self.rng.s(), -0.4 * self.rng.f(), self.rng.s()) * (much.sqrt() * 0.55);
                (at + q, if self.rng.f() < 0.3 { mat::STONE } else { mat::MORTAR })
            });
            let cells = cells.collect();
            out.ev.push(Ev::Voxels { cells, size: 0.20, dir: Vec3::NEG_Y, force: 1.5 });
            out.ev.push(Ev::Dust(at, (0.6 + much * 0.08).min(2.2)));
            out.ev.push(Ev::Sound(Snd::Crumble, at, 0.9));
        }
        for k in Soil::slabs(lo - 1.0, hi + 1.0) {
            let new = self.soil.collider(k);
            if let Some(c) = self.floor.get(k) {
                self.phys.colliders[*c].set_shape(new.shape.clone());
            }
        }
        self.meadow.sink(lo, hi);
        self.shore();
        let mid = (lo + hi) * 0.5;
        self.wake(vec3(mid.x, self.soil.at(vec3(mid.x, 0.0, mid.y)), mid.y));
        self.paths.dig(lo - 1.0, hi + 1.0, &self.soil);
        for n in &mut self.nests {
            n.filth.sink(lo, hi, &self.soil);
        }
        let near = |p: Vec3| p.x > lo.x && p.x < hi.x && p.z > lo.y && p.z < hi.y;
        for b in self.boxes.iter_mut().filter(|b| near(b.at)) {
            b.at.y = self.soil.at(b.at);
        }
        self.undermine(lo, hi);
    }
    /// Rifà nella fisica le pareti dei cubi cambiati.
    pub(super) fn shore(&mut self) {
        for i in 0..self.soil.vault.keys.len() {
            let key = self.soil.vault.keys[i];
            let rev = self.soil.vault.rev(key);
            let old = self.caves.get(&key).copied();
            if old.is_some_and(|c| c.0 == rev) {
                continue;
            }
            if let Some(c) = old.and_then(|c| c.1) {
                self.phys.remove_collider(c);
            }
            let new = self.soil.hollow(key).map(|c| {
                let c = c.friction(0.9).collision_groups(groups(G_STATIC, G_DEBRIS | G_LIMP));
                self.phys.insert_collider(c, None)
            });
            self.caves.insert(key, (rev, new));
        }
    }
    /// Ciò che poggiava sulla terra portata via: se non ha più appoggio cade.
    fn undermine(&mut self, lo: Vec2, hi: Vec2) {
        let mid = (lo + hi) * 0.5;
        let at = self.soil.bare_on(vec3(mid.x, 0.0, mid.y));
        for w in self.props.touched(at, (hi - lo).max_element() * 0.5) {
            let soil = &self.soil;
            if self.props[w].unseat(|p| soil.at(p), |p| soil.dug(vec2(p.x, p.z)) > 0.25 || soil.open(p)) {
                self.ask(w, at);
            }
        }
    }
    /// Un cratere all'aperto, o un vuoto se si è sotto terra.
    pub(super) fn crater(&mut self, at: Vec3, (r, deep): (f32, f32), out: &mut Out) {
        let top = self.soil.bare(at);
        if self.soil.vault.near(at) && at.y < top - 1.0 {
            return self.burrow(at, r * 0.9, out);
        }
        let slab = self.soil.flat();
        let (got, wide) = self.soil.scoop(vec2(at.x, at.z), r, deep);
        if slab {
            return self.lay();
        }
        if got > 0.02 {
            // il prato attorno se ne va con la terra
            self.cut_grass(at.with_y(top), wide * 1.2, Vec3::Y, 2.0, |_| true, out);
        }
        self.resurface(vec2(at.x, at.z) - wide * 1.6, vec2(at.x, at.z) + wide * 1.6, out);
    }
    /// Un morso nella terra piena: pareti dei nidi e gallerie.
    fn burrow(&mut self, at: Vec3, r: f32, out: &mut Out) {
        if self.soil.vault.bite(at, r) <= 0.0 {
            return;
        }
        let (lo, hi) = (vec2(at.x, at.z) - r * 1.3, vec2(at.x, at.z) + r * 1.3);
        if at.y + r * 1.3 > self.soil.bare(at) - 1.2 {
            self.soil.cuts.push((lo, hi));
        }
        self.resurface(lo, hi, out);
    }
    /// Un colpo pesante arriva a terra.
    pub(super) fn dig_shot(&mut self, at: Vec3, dir: Vec3, n: Vec3, out: &mut Out) {
        let top = self.soil.bare(at);
        let home = self.nests.iter().any(|m| (m.at - at).with_y(0.0).length() < m.reach + NEAR);
        let under = self.soil.vault.near(at) && at.y < top - 0.4;
        // una parete a picco non si abbassa: ci si entra
        let cliff = n.y < 0.62 && self.soil.dug(vec2(at.x, at.z)) < 0.3 && at.y < top + KNEE;
        if under || home && cliff {
            // e all'ingresso del morso: tra uno e il prossimo non deve restare una strozzatura in cui non si passa
            self.burrow(at - dir * BITE * 0.35, BITE, out);
            self.burrow(at + dir * BITE * 0.55, BITE, out);
        } else {
            self.crater(at + dir.with_y(0.0) * 0.4, PUNCH, out);
        }
        let m = match self.soil.skin(at) {
            0 => mat::MORTAR,
            // la carne dei nidi è una pelle: sotto c'è terra
            m if !under && matter::of(m).kind == Break::Pulp && self.soil.dug(vec2(at.x, at.z)) < 1.2 => m,
            _ => mat::MORTAR,
        };
        let up = (dir.reflect(n) + n * 1.2).normalize_or(n);
        let cells = (0..34).map(|k| {
            let q = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.5;
            (at + n * 0.15 + q, if k % 5 == 0 { mat::STONE } else { m })
        });
        let cells = cells.collect();
        out.ev.push(Ev::Voxels { cells, size: 0.11, dir: up, force: 5.5 });
        out.ev.push(Ev::Dust(at + n * 0.2, 0.55));
        out.ev.push(Ev::Thud(at, 0.7));
    }
    /// Uno scoppio vicino a terra.
    pub(super) fn dig_blast(&mut self, at: Vec3, out: &mut Out) {
        let near = self.soil.room(at);
        if near < 1.4 {
            self.crater(at, BLAST, out);
        }
    }
    /// Toglie dalla fisica tutte le pareti delle gallerie: il terreno si rifà da capo.
    pub(super) fn bury(&mut self) {
        for (_, c) in std::mem::take(&mut self.caves).into_values() {
            if let Some(c) = c {
                self.phys.remove_collider(c);
            }
        }
    }
}
