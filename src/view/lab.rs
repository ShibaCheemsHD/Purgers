//! Il menu di prova (F1): una missione, un miracolo, un nemico o un posto in due clic, senza riavviare e senza toccare
//! né la guerra né la paga. Ciò che fa al mondo sta in `sim/lab.rs`; qui ci sono le voci, il foglio e il giro.
//!
//! Per aggiungere una cosa da provare basta una voce in `Test`: che cosa dice (`what`), che cosa fa (`Flow::test`) e
//! dove sta nel foglio (`missions`, `enemies`, `rules`...). Missioni, miracoli, strutture e modifiche nuove compaiono
//! da sole: gli elenchi sono quelli del gioco.
use super::bench::{figure, spot, stage};
use super::flow::{Act, Flow, Sheet, Stage};
use super::icons::Icon;
use super::load::{Job, Order};
use super::opts::Opts;
use super::sheet::Leaf;
use super::ui::{self, BONE, COAL, COLD, LAMP, Panel, RUST, SOOT, Sign, middle, row};
use super::{Look, View, chart, prova};
use crate::sim::clime::{Hour, Weather};
use crate::sim::deck::{CARDS, SEATS, Sort, Wonder};
use crate::sim::depot;
use crate::sim::lab::{Foe, Lab as Rules};
use crate::sim::pay::{Mod, Mods, PARTS};
use crate::sim::quest::{Brief, Goal, rank_name};
use crate::sim::scape::Biome;
use crate::sim::shift::{End, Zone};
use crate::sim::war::{Ambush, Work};
use crate::sim::{Ev, Mode, Snd, World as Sim};
use bevy::prelude::*;

/// Una voce del menu di prova.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Test {
    Tab(usize),
    Mission(Goal),
    Arena,
    // ciò che cambia la prossima missione; quelli con più scelte vanno avanti e indietro
    NewMap,
    Country,
    Rank,
    Target,
    Standing,
    Trap,
    Sky,
    // sulla missione di adesso
    Win,
    Fail,
    Restart,
    Cast(Wonder),
    Spawn(Foe),
    Many,
    Still,
    Clear,
    Go(usize),
    God,
    Quiet,
    Free,
    Ammo,
    Speed,
    Fit(Mod),
    Restock,
}
impl Test {
    /// Ha più valori: le frecce di lato lo cambiano.
    pub fn turns(self) -> bool {
        use Test::*;
        matches!(self, Country | Rank | Target | Standing | Trap | Sky | Many | Speed)
    }
    pub fn what(self) -> &'static str {
        use Test::*;
        match self {
            Mission(g) => g.what(),
            Arena => "The small flat range: loads in a moment, good for miracles and enemies",
            NewMap => "The next mission is built on a map you have not seen",
            Country => "What the next map is mostly made of. Needs a new map",
            Rank => "How many enemies, and how hard. Takes effect with the next mission you start",
            Target => "What you have to blow up in Bring It Down and Hit and Run",
            Standing => "A demon structure already at work in the zone. Needs a new map",
            Trap => "What the demons have ready for you when the mission starts",
            Sky => "Changes right now, and stays",
            Win => "Completes the objective at once, to see what happens next",
            Fail => "Fails the objective at once",
            Restart => "Starts the same thing again. F4 does it without opening this menu",
            Cast(w) => w.card().brief,
            Spawn(f) => f.what(),
            Many => "How many times over, for each click",
            Still => "Frozen enemies stand there and take it. F2 switches too",
            Clear => "Removes every enemy. Nests stay",
            God => "You feel the hits, but you never lose health",
            Quiet => "No packs, no sieges, no ambushes: only the enemies you call from here",
            Free => "No recharge, no Grace to pay",
            Ammo => "The Boiler and the Punch never run out",
            Speed => "Slow motion to look at an animation, double speed to skip a wait",
            Fit(m) => PARTS[m as usize].what,
            Restock => "Full health, full ammo, station ready",
            Go(_) => "Puts you right in front of it",
            Tab(_) => "",
        }
    }
}

const TABS: [&str; 5] = ["MISSIONS", "MIRACLES", "ENEMIES", "PLACES", "RULES"];
const MANY: [usize; 4] = [1, 2, 4, 8];
const SPEEDS: [f32; 4] = [1.0, 0.5, 0.25, 2.0];
const TRAPS: [&str; 4] = ["None", "Horde at landing", "Late station", "Hoarder hunt"];
const SKIES: [(&str, Option<(Hour, Weather)>); 10] = [
    ("As it comes", None),
    ("Dawn", Some((Hour::Dawn, Weather::Clear))),
    ("Morning", Some((Hour::Morning, Weather::Clear))),
    ("Noon", Some((Hour::Noon, Weather::Clear))),
    ("Cloudy noon", Some((Hour::Noon, Weather::Cloudy))),
    ("Noon storm", Some((Hour::Noon, Weather::Storm))),
    ("Sunset", Some((Hour::Sunset, Weather::Clear))),
    ("Hazy sunset", Some((Hour::Sunset, Weather::Haze))),
    ("Night", Some((Hour::Night, Weather::Clear))),
    ("Night storm", Some((Hour::Night, Weather::Storm))),
];

/// Un posto dove farsi portare.
struct Stop {
    name: String,
    icon: Icon,
    at: Vec3,
    /// Davanti a un nido ci si mette alla porta; altrove a questi metri.
    nest: Option<usize>,
    near: f32,
    far: f32,
}
pub struct Lab {
    /// La zona di adesso è una prova: non conta per la guerra, per la paga, per niente.
    pub on: bool,
    tab: usize,
    goal: Goal,
    biome: usize,
    rank: u32,
    work: usize,
    /// La struttura già in piedi, da 1 in su; 0 nessuna.
    standing: usize,
    trap: usize,
    sky: usize,
    seed: u32,
    /// La prossima missione vuole una mappa nuova.
    stale: bool,
    still: bool,
    rules: Rules,
    ammo: bool,
    speed: usize,
    many: usize,
    pub mods: Mods,
    /// La zona della guerra, messa da parte finché si prova.
    real: Option<Zone>,
    /// Il mazzo è stato toccato da qui: quello vero torna quando si esce.
    dealt: bool,
    /// Da fare appena il mondo nuovo è pronto; e l'ultima cosa provata, per rifarla con F3.
    after: Option<Test>,
    last: Option<Test>,
    stops: Vec<Stop>,
    /// Quali missioni cominciano subito, su questa mappa.
    here: [bool; Goal::ALL.len()],
    /// La missione è finita: chiudendo il foglio ricomincia.
    over: bool,
    told: String,
}
impl Lab {
    pub fn new(seed: u32) -> Lab {
        Lab {
            on: false,
            tab: 0,
            goal: Goal::Hold,
            biome: 0,
            rank: 3,
            work: 0,
            standing: 0,
            trap: 0,
            sky: 0,
            seed,
            stale: false,
            still: false,
            rules: Rules { god: true, quiet: false, free: true },
            ammo: true,
            speed: 0,
            many: 0,
            mods: Mods::default(),
            real: None,
            dealt: false,
            after: None,
            last: None,
            stops: vec![],
            here: [false; Goal::ALL.len()],
            over: false,
            told: String::new(),
        }
    }
    pub fn told(&self) -> &str {
        &self.told
    }
    fn mode(&self) -> Mode {
        if self.still { Mode::Dummy } else { Mode::Fight }
    }
    fn trap(&self) -> Option<Ambush> {
        self.trap.checked_sub(1).map(|k| Ambush::ALL[k])
    }
    fn zone(&mut self) -> Zone {
        let biome = Biome::ALL[self.biome];
        let brief = Brief {
            work: Some(Work::ALL[self.work]),
            works: if self.standing > 0 { 1 << Work::ALL[self.standing - 1] as u8 } else { 0 },
            ambush: self.trap(),
            ..Brief::plain(self.goal)
        };
        // qualche pianta non ha posto per questa missione: si passa alla prossima
        for _ in 0..20 {
            let mut z = if self.goal == Goal::Hunt { Zone::hunt(self.seed, biome) } else { Zone::of(self.seed, biome) };
            (z.brief, z.rank) = (brief, self.rank);
            if !self.goal.placed() || z.stations().len() == self.goal.rule().many {
                return z;
            }
            self.seed = super::flow::next_seed(self.seed);
        }
        unreachable!("nessuna pianta per {:?}", self.goal)
    }
    fn look_around(&mut self, sim: &Sim) {
        self.here = Goal::ALL.map(|g| !self.stale && sim.hosts(g));
        let me = sim.players[0].pos;
        let stop = |name: String, icon, at: Vec3, nest, near| Stop { name, icon, at, nest, near, far: at.distance(me) };
        self.stops = if sim.shift.is_some() {
            let keep = |p: &chart::Place| !matches!(p.name.as_str(), "Throat" | "Ammo crate" | "Pack" | "Coming down");
            let all = chart::places(sim);
            all.into_iter()
                .filter(keep)
                .map(|p| {
                    let nest = sim.nests.iter().position(|n| !n.lone() && n.aboard.is_none() && n.at == p.at);
                    stop(p.name, p.icon, p.at, nest, if p.icon == Icon::Beast { 130.0 } else { p.near.max(4.0) + 5.0 })
                })
                .collect()
        } else {
            let nests = sim.nests.iter().enumerate().filter(|(_, n)| !n.lone());
            nests.map(|(k, n)| stop(chart::nest_name(n), n.kind.icon(), n.at, Some(k), 0.0)).collect()
        };
        self.stops.truncate(32);
    }
}

impl Flow {
    /// Si sta provando: una missione di prova, o il campo prova.
    pub fn testing(&self) -> bool {
        self.lab.on || self.stage == Stage::Range
    }
    pub fn open_lab(&mut self, sim: &Sim) {
        self.lab.look_around(sim);
        self.open(Sheet::Lab);
        self.pick = self.lab.tab;
    }
    /// Chiude il foglio. Se la missione era finita, la ricomincia.
    pub fn close_lab(&mut self, view: &mut View, look: &mut Look, opts: &mut Opts) {
        if self.stage == Stage::Menu {
            self.open(Sheet::Main);
        } else if self.lab.over {
            self.test(Test::Restart, 1, view, look, opts);
        } else {
            self.sheet = Sheet::None;
        }
    }
    /// I tasti che valgono a foglio chiuso e aperto.
    pub fn lab_keys(&mut self, keys: &ButtonInput<KeyCode>, view: &mut View, look: &mut Look, opts: &mut Opts) {
        if keys.just_pressed(KeyCode::F1) {
            match self.sheet {
                Sheet::Lab => self.close_lab(view, look, opts),
                _ if self.stage == Stage::Shift && !self.lab.on => {
                    view.pending.push(Ev::Label("Test menu: only from the depot, or inside a test".into()))
                }
                Sheet::None | Sheet::Main | Sheet::Pause if matches!(self.stage, Stage::Menu | Stage::Depot | Stage::Range | Stage::Shift) => {
                    self.open_lab(&view.sim)
                }
                _ => {}
            }
        }
        if !self.testing() || self.stage == Stage::Drop || !matches!(self.sheet, Sheet::None | Sheet::Lab) {
            return;
        }
        for (key, t) in [(KeyCode::F2, Some(Test::Still)), (KeyCode::F3, self.lab.last), (KeyCode::F4, Some(Test::Restart))] {
            if keys.just_pressed(key)
                && let Some(t) = t
            {
                self.test(t, 1, view, look, opts);
                if self.sheet == Sheet::None && !self.lab.told.is_empty() {
                    view.pending.push(Ev::Label(self.lab.told.clone()));
                }
            }
        }
    }
    /// Si esce dalle prove: tornano la zona e il mazzo della partita vera.
    pub fn leave_lab(&mut self, opts: &mut Opts) {
        if let Some(d) = self.kept.take()
            && (self.lab.dealt || self.ledger.allow(opts.deck) != opts.deck)
        {
            opts.deck = d;
        }
        if let Some(z) = self.lab.real.take() {
            self.take_zone(z);
        }
        (self.lab.on, self.lab.over, self.lab.dealt, self.lab.after) = (false, false, false, None);
    }
    /// Verso un mondo nuovo, dal deposito: quello di prima se ne va subito, due zone insieme non stanno in memoria.
    fn launch_test(&mut self, order: Order, range: bool, view: &mut View, look: &mut Look, opts: &Opts) {
        super::flow::home(view, look);
        let p = &mut view.sim.players[0];
        p.pos = depot::HATCH - Vec3::Y * 2.0;
        (p.prev, p.grounded) = (p.pos, false);
        view.pending.push(Ev::Sound(Snd::Whoosh, p.pos, 1.4));
        if self.kept.is_none() {
            self.kept = Some(opts.deck);
        }
        (self.job, self.baked) = (Some(Job::start(order)), None);
        (self.range, self.glide, self.lab.over) = (range, false, false);
        self.white = if range { 1.0 } else { 0.6 };
        self.sheet = Sheet::None;
        self.go(Stage::Drop);
    }
    fn arena(&mut self, after: Option<Test>, view: &mut View, look: &mut Look, opts: &mut Opts) {
        self.leave_lab(opts);
        // il banco lasciato a metà non conta: il mazzo di prima è già tornato
        self.lab.after = after;
        self.launch_test(Order::Range, true, view, look, opts);
    }
    fn mission(&mut self, view: &mut View, look: &mut Look, opts: &mut Opts) {
        let lab = &mut self.lab;
        lab.told = format!("{}, {}", lab.goal.name(), rank_name(lab.rank));
        if lab.on && self.stage == Stage::Shift && !lab.stale && view.sim.hosts(lab.goal) {
            view.sim.retask(lab.goal, lab.rank, Work::ALL[lab.work], lab.trap());
            view.sim.sky(SKIES[lab.sky].1);
            lab.over = false;
            (look.yaw, look.pitch, look.aim_t) = (view.sim.players[0].yaw, -0.06, 0.0);
            (self.white, self.sheet) = (0.7, Sheet::None);
            return;
        }
        let z = lab.zone();
        lab.stale = false;
        // dal campo prova si ritrova prima il mazzo vero, poi si riparte da capo
        if !lab.on {
            self.leave_lab(opts);
            self.lab.real = Some(self.zone.clone());
            self.lab.on = true;
        }
        self.take_zone(z.clone());
        self.launch_test(Order::Trial(z), false, view, look, opts);
    }
    /// Il mondo nuovo è pronto e ci si è appena entrati.
    pub fn landed(&mut self, view: &mut View, look: &mut Look, opts: &mut Opts) {
        if self.lab.on {
            view.sim.sky(SKIES[self.lab.sky].1);
            look.pitch = -0.06;
        }
        if let Some(t) = self.lab.after.take() {
            if matches!(t, Test::Spawn(_)) {
                view.sim.dismiss();
            }
            self.test(t, 1, view, look, opts);
            self.sheet = Sheet::None;
        }
    }
    /// La missione di prova è finita: si torna al foglio a dire com'è andata.
    pub fn trial_over(&mut self, end: End, view: &View) {
        if self.lab.over {
            return;
        }
        let how = match end {
            End::Left if view.sim.won() => "completed, and you made it out",
            End::Left => "you left before the objective was done",
            End::Lost => "you fell with no light left",
            End::Failed => "objective failed",
        };
        (self.lab.over, self.lab.told) = (true, format!("{}: {how}. Close this menu to play it again", self.lab.goal.name()));
        self.lab.tab = 0;
        self.open_lab(&view.sim);
    }
    /// Che cosa fa una voce; `by` è da che parte si cambia.
    pub fn test(&mut self, t: Test, by: i32, view: &mut View, look: &mut Look, opts: &mut Opts) {
        self.dirty = true;
        let ready = self.testing() && self.stage != Stage::Drop;
        let turn = |v: &mut usize, n: usize| *v = (*v as i32 + by).rem_euclid(n as i32) as usize;
        if matches!(t, Test::Mission(_) | Test::Arena | Test::Cast(_) | Test::Spawn(_)) {
            self.lab.last = Some(t);
        }
        let lab = &mut self.lab;
        match t {
            Test::Tab(k) => {
                (lab.tab, self.pick) = (k, k);
                lab.look_around(&view.sim);
            }
            Test::Mission(g) => {
                lab.goal = g;
                self.mission(view, look, opts);
            }
            Test::Arena => {
                lab.told = "Arena".into();
                self.arena(None, view, look, opts);
            }
            Test::NewMap => {
                lab.seed = super::flow::next_seed(lab.seed);
                lab.stale = true;
                lab.told = "Now pick a mission: it will be on a new map".into();
            }
            Test::Country => {
                turn(&mut lab.biome, Biome::ALL.len());
                lab.stale = true;
            }
            Test::Rank => lab.rank = (lab.rank as i32 - 1 + by).rem_euclid(5) as u32 + 1,
            Test::Target => turn(&mut lab.work, Work::ALL.len()),
            Test::Standing => {
                turn(&mut lab.standing, Work::ALL.len() + 1);
                lab.stale = true;
            }
            Test::Trap => turn(&mut lab.trap, TRAPS.len()),
            Test::Sky => {
                turn(&mut lab.sky, SKIES.len());
                view.sim.sky(SKIES[lab.sky].1.filter(|_| lab.on));
            }
            Test::Win | Test::Fail if !lab.on || lab.over => lab.told = "Start a mission first".into(),
            Test::Win => {
                view.sim.fulfil();
                self.sheet = Sheet::None;
            }
            Test::Fail => {
                view.sim.flunk();
                self.sheet = Sheet::None;
            }
            Test::Restart if lab.on => self.mission(view, look, opts),
            Test::Restart => self.arena(None, view, look, opts),
            Test::Cast(w) if ready && !lab.over => {
                if self.kept.is_none() {
                    self.kept = Some(opts.deck);
                }
                lab.dealt = true;
                let k = opts.deck.seat(w).unwrap_or(SEATS - 1);
                opts.deck.put(k, w);
                let h = &mut view.sim.players[0].halo;
                (h.deck, h.pick, h.wait[k], h.loan) = (opts.deck, k, 0.0, false);
                (h.grace, h.open) = (crate::sim::miracle::GRACE, Some(0.0));
                lab.told = format!("{}: aim and click. F3 casts it again", w.card().name);
                self.sheet = Sheet::None;
            }
            Test::Spawn(f) if ready && !lab.over => {
                let n = view.sim.summon(f, MANY[lab.many], look.yaw, lab.mode());
                let w = &view.sim;
                let alive = w.pack.len() + w.fleas.len() + w.hoard.len() + w.otri.len() + w.kites.len() + w.wheels.len();
                lab.told = format!("{}: {n} more in front of you, {alive} enemies around", f.name());
            }
            Test::Cast(_) | Test::Spawn(_) => self.arena(Some(t), view, look, opts),
            Test::Many => turn(&mut lab.many, MANY.len()),
            Test::Still => {
                lab.still = !lab.still;
                look.mode = lab.mode();
                view.sim.freeze(look.mode);
                lab.told = if lab.still { "Enemies stand still" } else { "Enemies fight" }.into();
            }
            Test::Clear => {
                view.sim.dismiss();
                lab.told = "No enemies left".into();
            }
            Test::Go(k) => {
                let Some(s) = lab.stops.get(k).filter(|_| ready && !lab.over) else { return };
                lab.told = s.name.clone();
                let (at, yaw) = match s.nest {
                    Some(n) => {
                        let (at, d) = view.sim.doorstep(n);
                        (at, d.x.atan2(d.z))
                    }
                    None => view.sim.beside(s.at, s.near),
                };
                view.sim.put(at, yaw);
                (look.yaw, look.pitch) = (yaw, -0.06);
                (self.white, self.sheet) = (0.7, Sheet::None);
            }
            Test::God => lab.rules.god = !lab.rules.god,
            Test::Quiet => lab.rules.quiet = !lab.rules.quiet,
            Test::Free => lab.rules.free = !lab.rules.free,
            Test::Ammo => lab.ammo = !lab.ammo,
            Test::Speed => turn(&mut lab.speed, SPEEDS.len()),
            Test::Fit(m) => lab.mods.fit(m),
            Test::Restock => {
                view.sim.restock();
                lab.told = "Full health and ammo".into();
            }
        }
    }
}

/// Le regole scelte valgono solo mentre si prova: a ogni fotogramma si rimettono com'erano o come si vogliono.
pub fn sync(flow: Res<Flow>, mut view: ResMut<View>, mut time: ResMut<Time<Virtual>>) {
    let (lab, test) = (&flow.lab, flow.testing());
    if prova::running() && !lab.on && lab.last.is_none() {
        return; // le scene automatiche del campo prova hanno le loro regole
    }
    view.sim.lab = if test { lab.rules } else { Rules::default() };
    if test {
        let p = &mut view.sim.players[0];
        (p.kit.mods, p.kit.endless) = (lab.mods, lab.ammo);
    }
    let speed = if test && flow.live() { SPEEDS[lab.speed] } else { 1.0 };
    if time.relative_speed() != speed {
        time.set_relative_speed(speed);
    }
}

// ------------------------------------------------------------------------------------------------- il foglio

pub fn page(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let lab = &l.flow.lab;
    let (tab, told) = (lab.tab, lab.told.clone());
    p.spawn(stage()).with_children(|p| {
        p.spawn(spot(38.0, 30.0, 900.0, 100.0)).with_children(|p| l.sash(p, "TEST MENU", 50.0, 460.0));
        let now = match l.flow.stage {
            Stage::Shift => format!("Now testing: {}, {}", lab.goal.name(), rank_name(lab.rank)),
            Stage::Range => "Now testing: the arena".into(),
            _ => "Nothing here counts: no pay, no war, no save".into(),
        };
        let at = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::End, ..spot(700.0, 38.0, 842.0, 80.0) };
        p.spawn(at).with_children(|p| {
            l.head(p, now, 24.0, LAMP);
            l.say(p, told, 22.0, BONE);
        });
        p.spawn(Node { column_gap: px(10), ..spot(58.0, 138.0, 1484.0, 56.0) }).with_children(|p| {
            for (k, name) in TABS.into_iter().enumerate() {
                let rest = if k == tab { 0.75 } else { 0.0 };
                l.hot(p, Act::Lab(Test::Tab(k)), middle(286.0, 52.0), 1.0, rest, |l, p, i| l.hot_head(p, i, name, 24.0, COAL));
            }
        });
        let skin = l.skin(Panel::plate(1.0));
        p.spawn((skin, spot(40.0, 214.0, 1520.0, 566.0)));
        match tab {
            0 => missions(l, p),
            1 => miracles(l, p),
            2 => enemies(l, p),
            3 => places(l, p),
            _ => rules(l, p),
        }
        p.spawn(spot(62.0, 790.0, 1476.0, 34.0)).with_children(|p| l.hint(p, 22.0, BONE));
        p.spawn(Node { align_items: AlignItems::Center, ..spot(62.0, 832.0, 760.0, 50.0) }).with_children(|p| {
            l.foot(p, &[("F1", "open, close"), ("F2", "freeze enemies"), ("F3", "last test again"), ("F4", "start over")]);
        });
        let at = Node { justify_content: JustifyContent::End, align_items: AlignItems::Center, column_gap: px(12), ..spot(842.0, 832.0, 700.0, 50.0) };
        p.spawn(at).with_children(|p| {
            if l.flow.testing() {
                l.button(p, Act::Lab(Test::Restart), "START OVER", 24.0);
                l.button(p, Act::Lab(Test::Restock), "REFILL", 24.0);
                l.button(p, Act::Depot, "BACK TO DEPOT", 24.0);
            }
            l.button(p, Act::Back, "CLOSE", 24.0);
        });
    });
}
/// Una casella con un segno, un nome e una riga sotto.
fn tile(l: &mut Leaf, p: &mut ChildSpawnerCommands, t: Test, icon: Icon, name: &str, sub: &str, (w, h): (f32, f32), rest: f32) {
    let node = Node {
        width: px(w),
        height: px(h),
        flex_shrink: 0.0,
        padding: UiRect::new(px(14), px(12), px(0), px(4)),
        ..row(10.0)
    };
    l.hot(p, Act::Lab(t), node, 1.0, rest, |l, p, i| {
        p.spawn(l.kit.icon(icon, h * 0.60, COAL));
        p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
            l.hot_head(p, i, name, 20.0, COAL);
            l.hot_say(p, i, sub, 17.0, SOOT);
        });
    });
}
/// Una riga con un nome e il valore di adesso.
fn line(l: &mut Leaf, p: &mut ChildSpawnerCommands, t: Test, name: &str, value: &str, wide: f32) {
    let node = Node {
        width: px(wide),
        height: px(42),
        padding: UiRect::new(px(14), px(34), px(0), px(0)),
        justify_content: JustifyContent::SpaceBetween,
        ..row(10.0)
    };
    l.hot(p, Act::Lab(t), node, 0.0, 0.0, |l, p, i| {
        l.hot_say(p, i, name, 22.0, BONE);
        l.hot_head(p, i, value, 20.0, if value == "OFF" { COLD } else { LAMP });
    });
}
fn grid(x: f32, y: f32, w: f32, h: f32, gap: f32) -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        align_content: AlignContent::FlexStart,
        column_gap: px(gap),
        row_gap: px(gap),
        ..spot(x, y, w, h)
    }
}
fn list(x: f32, y: f32, w: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..spot(x, y, w, 540.0) }
}
fn title(l: &Leaf, p: &mut ChildSpawnerCommands, s: &str) {
    p.spawn((l.kit.head(s, 20.0, LAMP), ui::shade(), Node { margin: UiRect::vertical(px(6)), ..default() }));
}
const ON: [&str; 2] = ["OFF", "ON"];

fn missions(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let lab = &l.flow.lab;
    let (here, goal, on) = (lab.here, lab.goal, lab.on);
    p.spawn(grid(80.0, 240.0, 900.0, 520.0, 10.0)).with_children(|p| {
        for (k, g) in Goal::ALL.into_iter().enumerate() {
            let sub = if here[k] { "Starts at once" } else { "Loads a new map" };
            let rest = if on && g == goal { 0.6 } else { 0.0 };
            tile(l, p, Test::Mission(g), chart::goal_icon(g), g.name(), sub, (290.0, 92.0), rest);
        }
        tile(l, p, Test::Arena, Icon::Shield, "The arena", "Loads in a moment", (290.0, 92.0), 0.0);
    });
    p.spawn(Node { column_gap: px(12), ..spot(80.0, 682.0, 900.0, 60.0) }).with_children(|p| {
        if on {
            l.button(p, Act::Lab(Test::Win), "COMPLETE IT NOW", 24.0);
            l.button(p, Act::Lab(Test::Fail), "FAIL IT NOW", 24.0);
        }
    });
    p.spawn(list(1004.0, 234.0, 520.0)).with_children(|p| {
        title(l, p, "NEXT MISSION");
        let standing = lab.standing.checked_sub(1).map_or("None", |k| Work::ALL[k].name());
        let map = if lab.stale { "New" } else { "Same" };
        for (t, name, value) in [
            (Test::Rank, "Difficulty", rank_name(lab.rank)),
            (Test::Trap, "Ambush", TRAPS[lab.trap].into()),
            (Test::Target, "Structure to blow up", Work::ALL[lab.work].name().into()),
            (Test::Sky, "Sky", SKIES[lab.sky].0.into()),
            (Test::Country, "Country", Biome::ALL[lab.biome].name().into()),
            (Test::Standing, "Structure at work", standing.into()),
            (Test::NewMap, "Map", map.into()),
        ] {
            line(l, p, t, name, &value, 510.0);
        }
    });
}
fn miracles(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    for (k, sort) in Sort::ALL.into_iter().enumerate() {
        let x = 80.0 + 486.0 * k as f32;
        p.spawn(spot(x + 4.0, 230.0, 470.0, 36.0)).with_children(|p| title(l, p, sort.name()));
        p.spawn(grid(x, 272.0, 468.0, 500.0, 8.0)).with_children(|p| {
            for c in CARDS.iter().filter(|c| c.sort == sort) {
                let node = Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..middle(150.0, 118.0) };
                l.hot(p, Act::Lab(Test::Cast(c.wonder)), node, 1.0, 0.0, |l, p, i| {
                    figure(l, p, c, 70.0, COAL, RUST);
                    l.hot_head(p, i, c.name, 16.0, COAL);
                });
            }
        });
    }
}
fn enemies(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let lab = &l.flow.lab;
    p.spawn(grid(80.0, 240.0, 900.0, 520.0, 10.0)).with_children(|p| {
        for f in Foe::ALL {
            let (icon, sub) = match f {
                Foe::Fleas => (Icon::Flea, "Six"),
                Foe::Flayed => (Icon::Flayed, "Three"),
                Foe::Hoarder => (Icon::Hoarder, "One"),
                Foe::Otre => (Icon::Horde, "One"),
                Foe::Kite => (Icon::Wing, "One, not in the game yet"),
                Foe::Macina => (Icon::Beast, "One"),
                Foe::Portal => (Icon::Portal, "One"),
            };
            tile(l, p, Test::Spawn(f), icon, f.name(), sub, (290.0, 100.0), 0.0);
        }
    });
    p.spawn(list(1004.0, 234.0, 520.0)).with_children(|p| {
        title(l, p, "EVERY CLICK");
        line(l, p, Test::Many, "How many", &format!("x{}", MANY[lab.many]), 510.0);
        line(l, p, Test::Still, "Enemies", if lab.still { "Stand still" } else { "Fight" }, 510.0);
        line(l, p, Test::Quiet, "Only the ones I call", ON[lab.rules.quiet as usize], 510.0);
        line(l, p, Test::Clear, "Remove every enemy", "", 510.0);
    });
}
fn places(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let stops = &l.flow.lab.stops;
    let ready = l.flow.testing();
    p.spawn(grid(80.0, 240.0, 1480.0, 530.0, 8.0)).with_children(|p| {
        if !ready || stops.is_empty() {
            let text = Node { width: px(1400), ..default() };
            p.spawn(text).with_children(|p| l.say(p, "Start a mission or open the arena: its places will be listed here.", 24.0, BONE));
            tile(l, p, Test::Arena, Icon::Shield, "The arena", "Loads in a moment", (290.0, 92.0), 0.0);
            return;
        }
        for (k, s) in stops.iter().enumerate() {
            tile(l, p, Test::Go(k), s.icon, &s.name, &format!("{:.0} m away", s.far), (279.0, 66.0), 0.0);
        }
    });
}
fn rules(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let lab = &l.flow.lab;
    p.spawn(list(78.0, 234.0, 680.0)).with_children(|p| {
        title(l, p, "WHILE TESTING");
        for (t, name, on) in [
            (Test::God, "You cannot die", lab.rules.god),
            (Test::Free, "Miracles always ready", lab.rules.free),
            (Test::Ammo, "Endless ammo", lab.ammo),
            (Test::Quiet, "Only the enemies I call", lab.rules.quiet),
        ] {
            line(l, p, t, name, ON[on as usize], 660.0);
        }
        line(l, p, Test::Speed, "Speed", &format!("x{}", SPEEDS[lab.speed]), 660.0);
        line(l, p, Test::Sky, "Sky", SKIES[lab.sky].0, 660.0);
    });
    p.spawn(list(800.0, 234.0, 720.0)).with_children(|p| {
        title(l, p, "WEAPON MODS");
        for m in &PARTS {
            line(l, p, Test::Fit(m.part), m.name, ON[lab.mods.has(m.part) as usize], 700.0);
        }
    });
}
