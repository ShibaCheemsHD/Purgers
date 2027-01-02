//! La Stella: si stacca dal cielo, cade dove si è mirato e al suo posto resta un cratere. Uccide chiunque, anche chi
//! l'ha chiamata.
use super::flayed::flat;
use super::model::{add, ell};
use super::soil::Scar;
use super::voxel::{Grid, mat};
use super::{BLAST, Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Secondi dal lancio all'urto; negli ultimi `FALL` la si vede cadere.
pub const CALL: f32 = 5.0;
pub const FALL: f32 = 1.5;
/// Raggio del cratere, orlo compreso: è il cerchio dell'avviso.
pub const R: f32 = 14.0;
/// Fin dove la botta sbalza via.
pub const WAVE: f32 = 25.0;
/// Dove si muore di sicuro.
const CORE: f32 = 11.5;
const DEEP: f32 = 3.2;
const RIM: f32 = 1.1;
/// Da quanto in alto arriva, e quanto di traverso.
const SKY: (f32, f32) = (120.0, 70.0);
const RUSH: f32 = 60.0;
const MOST: usize = 8;
/// Quante strutture tocca in un passo.
const PER: usize = 2;
const FIST: Shot = Shot { way: Way::Pierce, radius: 1.4, wide: 1.6, power: 60.0, force: 16.0, pierce: 12.0, crack: 0.0, heat: 0.4 };

pub enum Sign {
    Call { at: Vec3 },
    Slam { at: Vec3, dir: Vec3 },
}
pub struct Star {
    pub t: f32,
    pub at: Vec3,
    /// Verso in cui viaggia, a terra: lo stesso di chi l'ha chiamata.
    pub dir: Vec3,
    base: f32,
    scar: Scar,
    seen: BTreeMap<u32, u32>,
    /// Le strutture che l'urto deve ancora toccare, dalla più lontana alla più vicina.
    left: Vec<u32>,
    /// Trasformata: l'urto stacca otto schegge, ognuna per un nemico.
    plus: bool,
    pub body: Body,
}
impl Star {
    /// Dov'è, a `t` secondi dal lancio.
    pub fn place(&self, t: f32) -> Vec3 {
        let k = ((t - (CALL - FALL)) / FALL).clamp(0.0, 1.0);
        self.at + (Vec3::Y * SKY.0 - self.dir * SKY.1) * (1.0 - k.powf(1.6))
    }
    /// Quanto manca all'urto, 1..0; negativo dopo.
    pub fn dread(&self) -> f32 {
        1.0 - self.t / CALL
    }
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Un masso caduto dal cielo, il muso fuso verso -y. Com'è spaccato si vede in `view/relic.rs`.
pub fn grid() -> &'static Grid {
    static ONE: OnceLock<Grid> = OnceLock::new();
    ONE.get_or_init(|| {
        let shape = |p: Vec3| {
            let lumps = 0.12 * ((p.x * 3.1).sin() + (p.y * 2.7 + 1.0).sin() + (p.z * 2.9 + 2.0).sin());
            let split = ((p.x * 2.3 + p.y * 1.7).sin() * (p.z * 2.6 - p.x * 1.1).sin()).abs() < 0.16;
            let m = if split || p.y < -1.0 { mat::FIRE } else { mat::SCORCH };
            add((0, 9.0), m, ell(p, Vec3::ZERO, vec3(1.40, 1.85, 1.30)) + lumps)
        };
        Grid::sculpt(vec3(-2.1, -2.4, -2.1), vec3(2.1, 2.4, 2.1), 0.10, shape).stamp()
    })
}

impl World {
    /// Chiama la Stella su un punto. Una alla volta.
    pub fn call_star(&mut self, who: usize, at: Vec3) -> bool {
        if !self.stars.is_empty() {
            return false;
        }
        // chi chiama da sotto terra la fa cadere sulla volta
        let at = if self.soil.roofed(at) { self.soil.sky_on(at) } else { self.soil.on(at) };
        let dir = flat(at - self.players[who].pos).normalize_or(Vec3::NEG_Z);
        self.ids += 1;
        let body = Body::new(self.ids, grid().clone(), Pose::from_translation(at + Vec3::Y * SKY.0));
        let scar = Scar { deep: DEEP, rim: RIM, ..Default::default() };
        let mut s = Star { t: 0.0, at, dir, base: at.y, scar, seen: BTreeMap::new(), left: vec![], plus: self.players[who].halo.blest(super::deck::Wonder::Star), body };
        let from = Pose::from_translation(s.place(0.0));
        (s.body.pose, s.body.prev) = (from, from);
        self.stars.push(s);
        self.ev.push(Ev::Star(Sign::Call { at }));
        true
    }

    pub(super) fn run_stars(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.stars) {
            let was = s.t;
            s.t += DT;
            s.body.prev = s.body.pose;
            // il muso fuso in avanti, e gira su sé stessa mentre cade
            let back = (Vec3::Y * SKY.0 - s.dir * SKY.1).normalize();
            let turn = Quat::from_rotation_arc(Vec3::Y, back) * Quat::from_rotation_y(s.t * 2.2);
            s.body.pose = Pose::from_parts(s.place(s.t), turn);
            if was < CALL - 0.7 && s.t >= CALL - 0.7 {
                out.ev.push(Ev::Sound(Snd::Whoosh, s.at + Vec3::Y * 10.0, 2.5));
            }
            if was < CALL && s.t >= CALL {
                self.impact(&mut s, out);
            }
            if s.t >= CALL {
                self.gale(&mut s, out);
                self.raze(&mut s, out);
            }
            if s.t < CALL + WAVE / RUSH + 0.25 || !s.left.is_empty() {
                self.stars.push(s);
            }
        }
    }

    /// L'urto: il cratere, e tutto ciò che ci stava dentro.
    fn impact(&mut self, s: &mut Star, out: &mut Out) {
        let at = s.at;
        if s.plus {
            for (k, (to, prey)) in self.targets(at, (WAVE - 3.0, 75.0), 8).into_iter().enumerate() {
                self.hurl(at + Vec3::Y * 2.0, to, prey, true, 0.25 + 0.09 * k as f32, 4.2, 2.2);
            }
        }
        out.ev.push(Ev::Star(Sign::Slam { at, dir: s.dir }));
        self.gash(&mut s.scar, at, R + 3.0, |p| {
            let q = p - bevy::math::vec2(at.x, at.z);
            // l'orlo non è un compasso
            let a = q.y.atan2(q.x);
            let l = q.length() * (1.0 + 0.05 * (a * 3.0 + 1.0).sin() + 0.03 * (a * 7.0).sin());
            (ease((R - 2.0 - l) / 7.5), ease((l - R + 3.5) / 2.0) * ease((R + 2.2 - l) / 3.0))
        });
        let throats: Vec<u32> = self.nests.iter().flat_map(|n| &n.throats).filter(|g| g.alive).map(|g| g.prop).collect();
        let near = self.props.near(at, R + 4.0).filter(|p| !throats.contains(&p.body.id));
        let mut near: Vec<(f32, u32)> = near.map(|p| (p.body.pose.translation.distance(at), p.body.id)).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        s.left = near.into_iter().map(|n| n.1).collect();
        self.scour(at, R, Vec3::Y, 9.0, |_| 3.0, out);
        self.meadow.kindle(at, R * 0.7);
        self.maul_throats(at, CORE, &FIST, 14, out);
        self.blast_portals(at, CORE, &FIST, out);
        for i in 0..self.players.len() {
            let d = self.players[i].pos - at;
            let l = flat(d).length();
            if l > WAVE {
                continue;
            }
            let k = 1.0 - l / WAVE;
            let push = flat(d).normalize_or(s.dir) * (5.0 + 14.0 * k) + Vec3::Y * (3.0 + 7.0 * k);
            let hurt = if l < CORE { 400.0 } else { 45.0 * ((R + 2.0 - l) / (R + 2.0 - CORE)).max(0.0) };
            if hurt > 0.0 {
                self.bruise(i, push, hurt, out);
            }
        }
    }
    /// Una struttura alla volta, dal centro in fuori: tutte nello stesso passo sarebbero uno scatto.
    fn raze(&mut self, s: &mut Star, out: &mut Out) {
        let (at, base) = (s.at, s.base);
        let mid = at + Vec3::Y * 1.0;
        let inside = move |p: Vec3| p.distance(mid) < CORE && p.y > base - DEEP - 0.5;
        let away = |c: Vec3| (c - at).normalize_or(Vec3::Y) * 13.0 + Vec3::Y * 6.0;
        for _ in 0..PER {
            let Some(id) = s.left.pop() else { return };
            self.carve(id, at, &inside, &away, out);
            // ciò che resta in piedi se la sente
            let Some(w) = self.props.iter().position(|p| p.body.id == id) else { continue };
            let d = flat(self.props[w].body.pose.translation - at);
            let hit = at + d.clamp_length_max(R + 2.0) + Vec3::Y * 1.2;
            self.hit_prop(w, hit, d.normalize_or(Vec3::X), &BLAST, out);
        }
        self.wake(at);
    }
    /// L'onda corre fuori dal cratere: dentro si muore, fuori si vola.
    fn gale(&mut self, s: &mut Star, out: &mut Out) {
        let at = s.at;
        let front = (s.t - CALL) * RUSH;
        self.reap(
            &mut s.seen,
            MOST,
            |f| {
                let d = flat(f.at - at);
                let (away, l) = (d.normalize_or(Vec3::X), d.length());
                if l > front + 4.0 {
                    return None;
                }
                let k = 1.0 - l / WAVE;
                let v = away * (4.0 + 12.0 * k) + Vec3::Y * (3.0 + 7.0 * k);
                match l {
                    _ if l < CORE + f.r => Some((9.0, v)),
                    _ if l < R + 1.0 => Some((1.2, v)),
                    _ if l < WAVE => Some((0.0, v)),
                    _ => None,
                }
            },
            out,
        );
        self.gust(at, front, WAVE, (12.0, 6.0));
    }
}
