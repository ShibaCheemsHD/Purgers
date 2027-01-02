//! Il banco di prova: cambiare missione, chiamare nemici, spostarsi e barare senza ricostruire la zona. Lo usa solo il
//! menu di prova (`view/lab.rs`): in una partita vera `World::lab` resta com'è nato e non fa niente.
use super::clime::{Clime, Hour, Weather};
use super::gloom::depth;
use super::miracle::GRACE;
use super::mind::Mind;
use super::nest::Kind;
use super::quest::{Goal, State};
use super::shift::Phase;
use super::war::{Ambush, Work};
use super::{Mode, Out, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Le regole tolte finché si prova.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Lab {
    /// I colpi si sentono ma non tolgono vita, e le ombre non prendono nessuno.
    pub god: bool,
    /// Non arriva nessuno da solo: ci sono soltanto i nemici chiamati dal menu.
    pub quiet: bool,
    /// Miracoli sempre pronti.
    pub free: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe {
    Fleas,
    Flayed,
    Hoarder,
    Otre,
    Kite,
    Macina,
    Portal,
}
impl Foe {
    pub const ALL: [Foe; 7] = [Foe::Fleas, Foe::Flayed, Foe::Hoarder, Foe::Otre, Foe::Kite, Foe::Macina, Foe::Portal];
    pub fn name(self) -> &'static str {
        ["Fleas", "Flayed", "Hoarder", "Otre", "Kite", "Macina", "Flea portal"][self as usize]
    }
    pub fn what(self) -> &'static str {
        match self {
            Foe::Fleas => "Six at a time: they only want to open portals",
            Foe::Flayed => "Three at a time, of the breeds born in this zone",
            Foe::Hoarder => "One, already in armour",
            Foe::Otre => "Floats, and calls the horde when it sees you",
            Foe::Kite => "Flies over you. Not in the real game yet",
            Foe::Macina => "The wheel miniboss, forty metres ahead",
            Foe::Portal => "Already open, spitting fleas",
        }
    }
    /// Quanti ne arrivano per volta, e a quanti metri.
    fn lot(self) -> (usize, f32) {
        match self {
            Foe::Fleas => (6, 15.0),
            Foe::Flayed => (3, 16.0),
            Foe::Macina => (1, 40.0),
            Foe::Kite => (1, 34.0),
            _ => (1, 18.0),
        }
    }
}

impl World {
    /// A inizio passo: chi prova non muore, e non resta mai senza miracoli.
    pub(super) fn run_lab(&mut self) {
        let lab = self.lab;
        for p in &mut self.players {
            if lab.god {
                (p.hp, p.gloom) = (100.0, 0.0);
                p.hurt.part = Default::default();
            }
            if lab.free {
                (p.halo.grace, p.halo.wait) = (GRACE, Default::default());
            }
        }
    }
    /// Via tutti i nemici, e chi stava per arrivare. Restano nidi e gole.
    pub fn dismiss(&mut self) {
        self.pack.clear();
        self.fleas.clear();
        self.hoard.clear();
        self.otri.clear();
        self.kites.clear();
        self.wheels.clear();
        self.portals.clear();
        self.due.clear();
        self.spits.clear();
        self.pools.clear();
        self.rite = None;
    }
    /// Nemici davanti a chi gioca, girati verso di lui: `many` mandate. Rende quanti sono.
    pub fn summon(&mut self, foe: Foe, many: usize, yaw: f32, mode: Mode) -> usize {
        let (lot, far) = foe.lot();
        let n = (lot * many).min(if foe == Foe::Macina || foe == Foe::Portal { 3 } else { 60 });
        let me = self.players[0].pos;
        let ahead = |d: f32, side: f32| me + Quat::from_rotation_y(yaw) * vec3(side, 0.0, -d);
        let mid = super::gloom::hold(ahead(far, 0.0), 6.0);
        for i in 0..n {
            let at = match foe {
                Foe::Fleas | Foe::Flayed => self.berth(mid, i),
                // grossi: uno di fianco all'altro
                _ => {
                    let side = (i as f32 - 0.5 * (n - 1) as f32) * if foe == Foe::Macina { 16.0 } else { 5.0 };
                    self.clear_spot(self.soil.on(super::gloom::hold(ahead(far, side), 6.0)))
                }
            };
            let mind = if mode == Mode::Fight { Mind::sent() } else { Mind::default() };
            match foe {
                Foe::Fleas => {
                    let k = self.spawn_flea(at, yaw + PI, mode);
                    self.fleas[k].mind = mind;
                }
                Foe::Flayed => {
                    self.spawn_flayed(at, yaw + PI, mode);
                    self.pack.last_mut().unwrap().mind = mind;
                }
                Foe::Hoarder => {
                    self.spawn_hoarder(at, yaw + PI, mode);
                    self.hoard.last_mut().unwrap().mind = mind;
                }
                Foe::Otre => self.spawn_otre(at, mode),
                Foe::Kite => self.spawn_kite(at, mode),
                Foe::Macina => self.spawn_wheel(at, mode),
                Foe::Portal => self.open_portal(at, yaw),
            }
        }
        n
    }
    /// Ferma chi c'è, o lo rimette in moto.
    pub fn freeze(&mut self, mode: Mode) {
        self.pack.iter_mut().for_each(|f| f.mode = mode);
        self.fleas.iter_mut().for_each(|f| f.mode = mode);
        self.hoard.iter_mut().for_each(|f| f.mode = mode);
        self.otri.iter_mut().for_each(|f| f.mode = mode);
        self.kites.iter_mut().for_each(|f| f.mode = mode);
        self.wheels.iter_mut().for_each(|f| f.mode = mode);
    }

    // -------------------------------------------------------------------- spostarsi

    /// Mette chi gioca in `at`, in piedi e sano, che guarda verso `yaw`.
    pub fn put(&mut self, at: Vec3, yaw: f32) {
        self.unlimb(0);
        let p = &mut self.players[0];
        (p.limp, p.leap, p.fly, p.rush) = (None, None, None, None);
        (p.pos, p.prev, p.vel, p.yaw) = (at, at, Vec3::ZERO, yaw);
        (p.hp, p.gloom, p.dark, p.mire, p.jar) = (100.0, 0.0, 0.0, 0.0, 0.0);
        (p.drop, p.grounded, p.air) = (false, true, 0.0);
        p.hurt = Default::default();
        // la strada di chi insegue riparte da qui: meglio cercarla adesso che al primo passo
        self.paths.update([at].into_iter(), 1, &self.props, 0);
    }
    /// Un posto in piedi, libero e all'aperto, a circa `r` metri da `mid`; e da che parte guardare per vederlo.
    pub fn beside(&self, mid: Vec3, r: f32) -> (Vec3, f32) {
        let from = self.players[0].pos;
        let first = (from.x - mid.x).atan2(from.z - mid.z);
        let look = |p: Vec3| (p.x - mid.x).atan2(p.z - mid.z);
        let tries = (0..112).map(|k| {
            let a = first + TAU * (k % 16) as f32 / 16.0;
            self.soil.on(mid + vec3(a.sin(), 0.0, a.cos()) * (r + (k / 16) as f32 * 5.0))
        });
        let good = |p: &Vec3| {
            depth(vec2(p.x, p.z)) < -10.0
                && !self.in_nest(*p)
                && !self.soil.aboard(*p)
                && self.soil.slope(*p).length() < 0.5
                && self.props.probe(*p, 0.9, 0.15, 1.8).is_none()
        };
        // meglio dove si vede: non in mezzo al granturco, e niente di alto nei primi passi verso il posto
        let open = |p: &Vec3| (0..8).all(|k| super::meadow::Crop::of(self.meadow.at(p.lerp(mid, k as f32 * 2.0 / p.distance(mid).max(16.0)))).tall() < 1.0);
        let p = tries.clone().filter(|p| open(p)).find(good).or_else(|| tries.clone().find(good)).unwrap_or_else(|| self.clear_spot(self.soil.on(mid)));
        (p, look(p))
    }
    /// Da dove comincia la missione di adesso: già davanti a ciò che c'è da fare.
    fn outset(&self) -> (Vec3, f32) {
        let door = |k: usize| {
            let (at, d) = self.doorstep(k);
            (self.clear_spot(at), d.x.atan2(d.z))
        };
        let me = self.players[0].pos;
        let Some(s) = &self.shift else { return (me, self.players[0].yaw) };
        let far = |k: &usize| self.nests[*k].at.distance(me);
        let near = || (0..self.nests.len()).filter(|k| self.fresh(*k)).min_by(|a, b| far(a).total_cmp(&far(b)));
        let nest = match s.quest.goal {
            Goal::Purge | Goal::Mother => self.womb(),
            Goal::Close => near(),
            _ => None,
        };
        if let Some(k) = nest {
            return door(k);
        }
        if let Some(h) = &self.soil.hulk
            && s.quest.goal == Goal::Hunt
        {
            return self.beside(h.point(0.0, 0.0, 0.0).with_y(0.0), 140.0);
        }
        match s.quest.posts.iter().filter(|p| !p.over()).min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me))) {
            Some(p) => self.beside(p.at, 24.0),
            None => (me, self.players[0].yaw),
        }
    }
    pub fn begin(&mut self) {
        let (at, yaw) = self.outset();
        self.put(at, yaw);
    }

    // --------------------------------------------------------------------- missioni

    /// Un nido di questa zona ancora intero: si può ricominciare da lì.
    fn fresh(&self, k: usize) -> bool {
        let n = &self.nests[k];
        !n.lone() && n.aboard.is_none() && n.pure.is_none() && !n.throats.is_empty() && n.throats.iter().all(|t| t.alive)
    }
    fn womb(&self) -> Option<usize> {
        (0..self.nests.len()).find(|k| self.nests[*k].kind == Kind::Womb && self.fresh(*k))
    }
    /// Questa missione si può cominciare qui e subito? Se no serve una zona nuova: i nidi chiusi non si riaprono, e la
    /// creatura o c'è o non c'è.
    pub fn hosts(&self, goal: Goal) -> bool {
        let Some(s) = &self.shift else { return false };
        match goal {
            Goal::Purge | Goal::Mother => self.womb().is_some(),
            Goal::Close => (0..self.nests.len()).filter(|k| self.fresh(*k)).count() >= 2,
            Goal::Hunt => self.soil.hulk.as_ref().is_some_and(|h| h.dying.is_none() && h.heart > 0.0),
            _ => {
                let mut z = s.zone.clone();
                z.brief.goal = goal;
                z.stations().len() == goal.rule().many
            }
        }
    }
    /// Comincia un'altra missione in questa stessa zona, da capo.
    pub fn retask(&mut self, goal: Goal, rank: u32, work: Work, ambush: Option<Ambush>) {
        self.dismiss();
        let Some(mut s) = self.shift.take() else { return };
        for p in &s.quest.posts {
            self.trade(p.prop, p.at, 0.0, None);
        }
        s.zone.rank = rank;
        let b = &mut s.zone.brief;
        (b.goal, b.work, b.ambush) = (goal, Some(work), ambush);
        s.quest = self.assign(&s.zone);
        (s.phase, s.down, s.spares, s.next) = (Phase::Work, None, s.zone.brief.spares, 0.0);
        self.shift = Some(s);
        self.begin();
    }
    /// Porta a termine l'obiettivo di adesso, con tutto ciò che succede quando finisce davvero.
    pub fn fulfil(&mut self) {
        let Some(mut s) = self.shift.take() else { return };
        let mut out = Out::default();
        match s.quest.goal {
            goal @ (Goal::Purge | Goal::Close) => {
                let womb = |k: &usize| self.nests[*k].kind == Kind::Womb;
                let mut mine: Vec<usize> = (0..self.nests.len()).filter(|k| !self.nests[*k].lone() && self.nests[*k].aboard.is_none()).collect();
                mine.retain(|k| goal == Goal::Close || womb(k));
                // il Grembo per ultimo: serve intero ad altre due missioni
                mine.sort_by_key(womb);
                for k in mine.into_iter().take(2) {
                    self.nests[k].throats.iter_mut().for_each(|t| t.alive = false);
                }
            }
            Goal::Hunt => {
                if let Some(h) = self.soil.hulk.as_mut().filter(|h| h.dying.is_none()) {
                    (h.heart, h.dying) = (0.0, Some(0.0));
                }
            }
            _ => {
                for k in 0..s.quest.posts.len() {
                    if !s.quest.posts[k].over() {
                        self.finish(k, &mut s, &mut out);
                    }
                }
            }
        }
        self.queue.extend(out.groups);
        self.ev.append(&mut out.ev);
        self.shift = Some(s);
    }
    /// L'obiettivo sfuma adesso.
    pub fn flunk(&mut self) {
        if let Some(s) = self.shift.as_mut().filter(|s| !s.quest.done) {
            s.quest.doom = 1.0;
            s.quest.posts.iter_mut().filter(|p| !p.over()).for_each(|p| p.state = State::Lost);
            s.quest.lost = Some(1.5);
        }
    }
    /// Un cielo fermo, o quello che toccherebbe a questa zona.
    pub fn sky(&mut self, want: Option<(Hour, Weather)>) {
        if let Some(s) = &mut self.shift {
            let seed = s.zone.seed;
            s.clime = want.map_or_else(|| Clime::over(seed), |(h, w)| Clime::still(seed, h, w));
        }
    }
    /// Scorte piene, e la stazione pronta da chiamare.
    pub fn restock(&mut self) {
        let p = &mut self.players[0];
        let (mods, endless) = (p.kit.mods, p.kit.endless);
        p.kit = super::arms::Kit::with(mods);
        p.kit.endless = endless;
        p.hp = 100.0;
        p.hurt = Default::default();
        self.station.wait = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Input;
    use crate::sim::scape::Biome;
    use crate::sim::shift::{End, Zone};
    use std::sync::atomic::AtomicBool;

    fn run(w: &mut World, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            let yaw = w.players[0].yaw;
            w.step(&[Input { yaw, ..Default::default() }]);
        }
    }

    /// Una zona sola, e dentro tutte le missioni una dopo l'altra: è ciò che fa il menu di prova.
    #[test]
    fn si_cambia_missione_senza_rifare_la_zona() {
        let mut w = World::shift(Zone::of(3, Biome::Fields), 1, &AtomicBool::new(false)).unwrap();
        w.lab = Lab { god: true, quiet: true, free: true };
        for goal in [Goal::Hold, Goal::Souls, Goal::Plant, Goal::Raze, Goal::Raid, Goal::Belfry, Goal::Ashes, Goal::Close, Goal::Mother] {
            let props = w.props.len();
            assert!(w.hosts(goal), "{goal:?} non si può fare qui");
            w.retask(goal, 3, Work::Gullet, None);
            let s = w.shift.as_ref().unwrap();
            assert_eq!((s.quest.goal, s.quest.done, s.phase), (goal, false, Phase::Work));
            let posts = s.quest.posts.len();
            assert_eq!(posts, goal.rule().many, "{goal:?}");
            // si comincia vicino a ciò che c'è da fare, fuori dalle ombre
            let me = w.players[0].pos;
            assert!(depth(vec2(me.x, me.z)) < 0.0, "{goal:?} comincia nel buio");
            if goal.placed() && goal != Goal::Mother {
                let d = s.quest.posts.iter().map(|p| p.at.distance(me)).fold(f32::MAX, f32::min);
                assert!(d < 56.0, "{goal:?} comincia a {d:.0} m");
            }
            run(&mut w, 2.0);
            assert!(w.pack.is_empty() && w.fleas.is_empty(), "{goal:?}: è arrivato qualcuno");
            w.fulfil();
            run(&mut w, 0.5);
            assert!(w.won(), "{goal:?} non si chiude");
            println!("{goal:?}: {posts} posti, strutture {props} -> {}", w.props.len());
        }
        // i nidi chiusi non si riaprono, e la creatura qui non c'è
        assert!(!w.hosts(Goal::Purge) && !w.hosts(Goal::Hunt));
        // fallire porta davvero alla fine
        w.retask(Goal::Hold, 3, Work::Gullet, None);
        w.flunk();
        run(&mut w, 2.0);
        assert_eq!(w.shift.as_ref().unwrap().phase, Phase::Done(End::Failed));
        // e da lì si ricomincia
        w.retask(Goal::Hold, 3, Work::Gullet, None);
        run(&mut w, 1.0);
        assert_eq!(w.shift.as_ref().unwrap().phase, Phase::Work);
    }

    #[test]
    fn si_chiama_ogni_nemico_e_poi_si_sgombra() {
        let mut w = World::range(Mode::Dummy, 1);
        w.lab = Lab { god: true, quiet: true, free: true };
        w.dismiss();
        for foe in Foe::ALL {
            let n = w.summon(foe, 1, 0.0, Mode::Fight);
            let now = [w.fleas.len(), w.pack.len(), w.hoard.len(), w.otri.len(), w.kites.len(), w.wheels.len(), w.portals.len()];
            assert_eq!(now[foe as usize], n, "{foe:?}");
            assert_eq!(now.iter().sum::<usize>(), n, "{foe:?} ne porta altri");
            run(&mut w, 1.0);
            w.dismiss();
        }
        assert_eq!(w.players[0].hp, 100.0);
    }
}
