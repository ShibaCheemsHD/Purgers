//! Il foglio della guerra, sopra al tavolo grande: le carte delle missioni che si sbattono sulla mappa, la carta coperta
//! dei demoni, i nomi delle zone, e che cosa sta succedendo mentre `board.rs` lo mette in scena. Qui si decide anche
//! quando si può scegliere e quando si guarda.
use super::board::{Board, tone};
use super::bench::{spot, stage};
use super::flow::{Act, Ask, Flow, Sheet};
use super::icons::Icon;
use super::sheet::Leaf;
use super::ui::{self, ALARM, BLOOD, BONE, COAL, COLD, GRACE, LAMP, Panel, RUST, SOOT, column, free, middle, row};
use super::{Look, View};
use crate::sim::pay::Ledger;
use crate::sim::shift::Zone;
use crate::sim::war::{BATTLES, BONUS_PAY, Beat, CROWD_PAY, EYES, Finale, Mission, Move, Now, Offer, War, Work};
use crate::sim::{Ev, Snd};
use bevy::math::Rect;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Che cosa mostra il foglio.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Show {
    #[default]
    None,
    /// Le tre battaglie fra cui scegliere.
    Start,
    /// Si guarda ciò che è successo.
    Tale,
    Pick,
    /// Una carta sola: l'ultima resistenza o la battaglia finale.
    One,
    End,
}
/// La guerra com'è sul tavolo, che può essere più indietro di com'è davvero: ciò che manca lo si sta per vedere.
#[derive(Default)]
pub struct Front {
    pub show: Show,
    pub clock: f32,
    /// Quando sono state date le carte, quando si è scoperta quella dei demoni, quando è cominciato il fatto che si vede.
    dealt: f32,
    flip: Option<f32>,
    told: f32,
    /// La carta che sta volando sulla mappa: quale, su che zona, da quando, e se ha già colpito.
    slam: Option<(usize, usize, f32, bool)>,
    /// La missione scelta, che si gioca buttandosi nella botola.
    pub mission: Option<usize>,
    /// Ciò che si vedrà appena aperto il tavolo, e com'era la guerra prima.
    pending: Option<(War, Vec<Beat>)>,
    /// La guerra che si potrebbe cominciare: il suo seme, e quale battaglia se ne sta guardando.
    seed: u32,
    battle: usize,
    /// Il tavolo va apparecchiato.
    relay: bool,
}
impl Front {
    pub fn new(seed: u32) -> Front {
        Front { seed, battle: 1, relay: true, ..default() }
    }
}
/// Quanto dura il volo di una carta, quando colpisce, e quando si torna al deposito.
const SLAM: (f32, f32, f32) = (0.24, 0.52, 1.25);

// ------------------------------------------------------------------------------ regole

impl Flow {
    /// La guerra che sta sul tavolo quando non c'è niente da raccontare.
    fn laid(&self) -> War {
        match (&self.front.pending, &self.ledger.war) {
            (Some((w, _)), _) => w.clone(),
            (_, Some(w)) => w.clone(),
            _ => War::new(self.front.battle, self.front.seed, self.ledger.stale),
        }
    }
    /// C'è una missione scelta?
    pub fn sent(&self) -> Option<(&War, usize)> {
        self.ledger.war.as_ref().zip(self.front.mission)
    }
    /// Come si chiama ciò che si va a fare, e dove.
    pub fn errand(&self) -> Option<String> {
        let (w, k) = self.sent()?;
        Some(match w.now {
            Now::Choose => {
                let o = w.offers.get(k)?;
                format!("{} at the {}", o.mission.name(), w.cells[o.cell].name())
            }
            Now::Stand => "Last stand".into(),
            Now::Finale(f) => f.name().into(),
            Now::Over(_) => return None,
        })
    }
    /// Quanto rende di più o di meno questa missione rispetto alla paga normale.
    pub fn stake(&self) -> f32 {
        let Some((w, k)) = self.sent() else { return 1.0 };
        w.offers.get(k).filter(|_| w.now == Now::Choose).map_or(1.0, |o| CROWD_PAY[w.cells[o.cell].crowd as usize])
    }
    /// La missione è finita, bene o male: tocca ai demoni. Rende quante medaglie si sono vinte.
    pub fn report(&mut self, won: bool, eyes: u32) -> u32 {
        let Some(k) = self.front.mission.take() else { return 0 };
        let Some(w) = &mut self.ledger.war else { return 0 };
        let before = w.clone();
        let beats = w.play(k, won, eyes);
        let medals = beats.iter().map(|b| if let Beat::Won(n) | Beat::Beaten(n) = b { *n } else { 0 }).sum();
        if beats.iter().any(|b| matches!(b, Beat::Broken(Move::Build, _))) {
            self.spoils = BONUS_PAY;
        }
        self.ledger.stale = w.stale();
        self.ledger.medals += medals;
        self.ledger.wins += (self.ledger.war.as_ref().is_some_and(|w| w.now == Now::Over(true))) as u32;
        self.ledger.eyes = (self.ledger.eyes + eyes).min(EYES.0);
        self.front.pending = Some((before, beats));
        self.front.relay = true;
        medals
    }
    /// Un comando del foglio della guerra.
    pub fn order(&mut self, act: Act, board: &mut Board) {
        let f = &mut self.front;
        match act {
            Act::Skip => board.skip(),
            Act::Battle(k) => {
                let w = War::new(k, f.seed, self.ledger.stale);
                board.morph(&w);
                self.ledger.war = Some(w);
                f.mission = None;
                self.keep();
            }
            Act::Again => {
                // un altro fronte, con la terra nuova
                self.ledger.war = None;
                (f.seed, f.battle) = (super::flow::next_seed(f.seed), 1);
                let w = self.laid();
                board.lay(&w);
                board.deal();
            }
            Act::Deploy(k) if f.slam.is_none() => {
                let Some(w) = &self.ledger.war else { return };
                let cell = match w.now {
                    Now::Choose => w.offers[k].cell,
                    Now::Stand => 0,
                    _ => w.cells.iter().position(|c| c.heart()).unwrap_or(0),
                };
                f.slam = Some((k, cell, f.clock, false));
            }
            Act::Eye | Act::Linger => {
                let Some(w) = &mut self.ledger.war else { return };
                let eye = act == Act::Eye;
                if w.seen || w.now != Now::Choose || eye && self.ledger.eyes == 0 {
                    return;
                }
                self.ledger.eyes -= eye as u32;
                w.spy(eye);
                let k = w.spots.first().copied().unwrap_or(0);
                if eye { board.send_eye(k) } else { board.burn(k) }
                // la carta si gira quando la colomba si posa
                (f.flip, f.mission) = (Some(f.clock + 1.9), None);
                f.dealt = f.clock + 2.3;
                self.keep();
            }
            _ => {}
        }
        self.dirty = true;
    }
    /// Ogni fotogramma, col tavolo aperto o chiuso: tiene insieme la guerra, il tavolo e il foglio.
    pub fn tend(&mut self, dt: f32, board: &mut Board, view: &mut View, look: &Look) {
        self.front.clock += dt;
        let open = self.sheet == Sheet::Table;
        if self.front.relay && view.sim.fence.is_some() {
            self.front.relay = false;
            board.lay(&self.laid());
        }
        if board.open != open {
            board.open = open;
            if open {
                self.front.show = Show::None;
                self.front.slam = None;
                if let Some((_, beats)) = self.front.pending.take() {
                    board.tell(beats);
                }
            } else {
                // chi chiude a metà del racconto ritrova tutto al suo posto
                board.skip_all();
                self.front.relay = true;
            }
        }
        board.marks.clear();
        (board.gaze, board.tray) = (None, false);
        if !open {
            return;
        }
        let f = &mut self.front;
        // la carta arriva sulla mappa
        if let Some((_, cell, from, hit)) = &mut f.slam {
            let t = f.clock - *from;
            board.gaze = Some(*cell);
            if t > SLAM.1 && !*hit {
                *hit = true;
                board.slam(*cell);
            }
            if t > SLAM.2 {
                let k = f.slam.take().unwrap().0;
                f.mission = Some(k);
                let zone = self.ledger.war.as_ref().unwrap().zone(k);
                self.aim(zone);
                self.sheet = Sheet::None;
                view.pending.push(Ev::Sound(Snd::Latch, look.cam.translation, 0.8));
            }
            return;
        }
        let show = match &self.ledger.war {
            _ if board.busy() => Show::Tale,
            None => Show::Start,
            Some(w) => match w.now {
                Now::Choose => Show::Pick,
                Now::Stand | Now::Finale(_) => Show::One,
                Now::Over(_) => Show::End,
            },
        };
        if show != f.show {
            // tutto fermo un attimo prima di dare le carte
            (f.show, f.dealt) = (show, f.clock + 0.15);
            f.flip = self.ledger.war.as_ref().filter(|w| w.seen).map(|_| -9.0);
            (self.dirty, self.pick) = (true, 0);
        }
        if show == Show::Tale && board.fresh_beat() {
            (f.told, self.dirty) = (f.clock, true);
        }
        board.tray = matches!(show, Show::Start | Show::Pick | Show::One);
        let on = self.acts.get(self.pick).copied();
        match (show, &self.ledger.war) {
            (Show::Start, _) => {
                // guardando una battaglia la mappa si dispone com'è all'inizio di quella
                if let Some(Act::Battle(k)) = on
                    && k != f.battle
                {
                    f.battle = k;
                    board.morph(&War::new(k, f.seed, self.ledger.stale));
                }
            }
            (Show::Pick, Some(w)) => {
                let shown = f.flip.is_some_and(|t| f.clock > t + 0.3);
                if shown {
                    board.marks.extend(w.spots.iter().map(|k| (*k, vec3(1.0, 0.08, 0.04), 0.9)));
                }
                for (k, o) in w.offers.iter().enumerate().filter(|_| f.clock > f.dealt) {
                    let mine = on == Some(Act::Deploy(k));
                    let red = shown && w.spots.contains(&o.cell);
                    let c = if red && !mine { vec3(1.0, 0.16, 0.04) } else { vec3(1.0, 0.60, 0.15) };
                    board.marks.retain(|m| m.0 != o.cell);
                    board.marks.push((o.cell, c, if mine { 1.6 } else { 0.55 }));
                    if mine {
                        board.gaze = Some(o.cell);
                    }
                }
            }
            (Show::One, Some(w)) => {
                let heart = matches!(w.now, Now::Finale(_));
                board.marks.extend((0..w.cells.len()).filter(|k| if heart { w.cells[*k].heart() } else { w.cells[*k].col == 0 }).map(|k| (k, vec3(1.0, 0.10, 0.03), 1.3)));
            }
            _ => {}
        }
    }
    fn aim(&mut self, zone: Zone) {
        self.take_zone(zone);
        self.dirty = true;
    }
}

// ------------------------------------------------------------------------------ figure

fn face(m: Mission) -> Icon {
    match m {
        Mission::Raid => Icon::Wing,
        Mission::Groundwork => Icon::Charge,
        Mission::Breakthrough => Icon::Womb,
        Mission::Demolition => Icon::Tower,
        Mission::Defence => Icon::Shield,
        Mission::Evacuation => Icon::Spare,
        Mission::Cleansing => Icon::Portal,
    }
}
fn deed(m: Move) -> Icon {
    match m {
        Move::Push => Icon::Flayed,
        Move::Assault => Icon::Horde,
        Move::Build => Icon::Tower,
        Move::Muster => Icon::Horn,
        Move::Rest => Icon::Moon,
    }
}
fn end(f: Finale) -> Icon {
    match f {
        Finale::Mother => Icon::Womb,
        Finale::Belfry => Icon::Bell,
        Finale::Ashes => Icon::Flame,
        Finale::Draft => Icon::Beast,
    }
}
fn a(w: Work) -> &'static str {
    if w == Work::Aviary { "An" } else { "A" }
}
/// Che cosa si dice mentre succede: titolo, spiegazione, colore, figura.
fn caption(b: &Beat, name: &dyn Fn(usize) -> &'static str) -> (String, String, Color, Icon) {
    let s = |s: &str| s.to_string();
    match b {
        Beat::Played { offer, won } => {
            let t = format!("{} at the {}", offer.mission.name(), name(offer.cell));
            if *won { (t, s("Done."), GRACE, face(offer.mission)) } else { (t, s("Failed. They throw us back."), ALARM, face(offer.mission)) }
        }
        Beat::Taken(k) => (format!("The {} is ours", name(*k)), s("The line moves forward."), GRACE, Icon::Check),
        Beat::Lost(k) => (format!("The {} has fallen", name(*k)), s("The flesh takes it back."), ALARM, Icon::Horde),
        Beat::Razed(k, w) => (format!("The {} at the {} comes down", w.name(), name(*k)), format!("No more of this: {}.", w.what()), GRACE, Icon::Tower),
        Beat::Raised(k, w) => (format!("{} {} grows at the {}", a(*w), w.name(), name(*k)), format!("From now on, everywhere: {}.", w.what()), ALARM, Icon::Tower),
        Beat::Dug(k) => (format!("Trenches at the {}", name(*k)), s("They will stop the next attack there."), GRACE, Icon::Shield),
        Beat::Held(k) => (format!("The {} holds", name(*k)), s("The attack breaks on the trenches."), GRACE, Icon::Shield),
        Beat::Primed => (s("The charges are in place"), s("The next zone you take brings one more with it."), GRACE, Icon::Charge),
        Beat::Revealed(m) => (
            format!("Their move: {}", m.name()),
            s(match m {
                Move::Push => "They go for one of our zones.",
                Move::Assault => "They storm two zones at once.",
                Move::Build => "They raise a new work.",
                Move::Muster => "They mass behind the line.",
                Move::Rest => "They lick their wounds.",
            }),
            ALARM,
            deed(*m),
        ),
        Beat::Broken(m, _) => (format!("Their {} is broken", m.name()), format!("You were right on it: {}.", m.bonus()), GRACE, deed(*m)),
        Beat::Mustered(_) => (s("They are massing"), s("More demons in those zones. More pay, too."), ALARM, Icon::Horn),
        Beat::Scattered(_) => (s("The horde scatters"), s("Few demons left along the line."), GRACE, Icon::Horde),
        Beat::Rested => (s("They are resting"), s("Few demons awake in their zones."), BONE, Icon::Moon),
        Beat::Eye => (s("An Eye for the front"), s("Send it to see their next move."), GRACE, Icon::Eye),
        Beat::Cornered => (s("They took everything"), s("One last stand. Lose it and the front is lost."), ALARM, Icon::Horde),
        Beat::Reckoning => (s("The reckoning"), s("No time left. It ends now, one way or the other."), ALARM, Icon::Bell),
        Beat::Opened(f) => (format!("The Heart opens: {}", f.name()), format!("Because {}.", f.why()), LAMP, end(*f)),
        Beat::Won(n) => (s("The front is yours"), format!("{n} medal{}. The Heart is dead.", if *n == 1 { "" } else { "s" }), GRACE, Icon::Medal),
        Beat::Beaten(n) => (s("The front is lost"), s(if *n > 0 { "The flesh has it all, for now. One medal for trying the hardest one." } else { "The flesh has it all, for now." }), ALARM, Icon::Horde),
    }
}

// ------------------------------------------------------------------------------ foglio

/// Un pezzo del foglio che si muove da solo.
#[derive(Component)]
pub struct Fly {
    what: Moves,
    hover: f32,
}
enum Moves {
    /// La carta `k` di `n`.
    Card(usize, usize),
    /// La carta dei demoni, e che faccia ha.
    Foe,
    /// La stessa, grande in mezzo, mentre si racconta: si gira, o si strappa in due metà.
    Told,
    Half(f32),
    /// Il nome sopra la zona.
    Name(usize),
    /// La scritta di ciò che succede.
    Say,
}
/// Una faccia di una carta che si gira: `true` quella scritta.
#[derive(Component)]
pub struct Side(bool);
fn fly(what: Moves) -> impl Bundle {
    (Fly { what, hover: 0.0 }, UiTransform::IDENTITY)
}

const CARD: Vec2 = vec2(300.0, 336.0);
const LOW: f32 = 548.0;
/// Dove sta il mezzo della carta `k` di `n`.
fn seat(k: usize, n: usize) -> Vec2 {
    vec2(800.0 + (k as f32 - (n as f32 - 1.0) * 0.5) * (CARD.x + 16.0), LOW + CARD.y * 0.5)
}

pub fn page(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board) {
    let f = &l.flow.front;
    let show = f.show;
    let shot = (l.flow.ledger.clone(), l.flow.front.mission);
    p.spawn(stage()).with_children(|p| match show {
        Show::None => {}
        Show::Tale => tale(l, p, b),
        Show::Start => start(l, p, &shot.0),
        Show::Pick | Show::One | Show::End => {
            let Some(w) = shot.0.war.clone() else { return };
            names(l, p, b, &w, show == Show::Pick);
            status(l, p, &w, &shot.0);
            match show {
                Show::Pick => pick(l, p, &w, &shot.0, shot.1),
                Show::One => one(l, p, &w),
                _ => over(l, p, &w),
            }
        }
    });
}
/// Una striscia di cuoio con dentro qualcosa.
fn hide(l: &mut Leaf, p: &mut ChildSpawnerCommands, node: Node, f: impl FnOnce(&mut Leaf, &mut ChildSpawnerCommands)) {
    let skin = l.skin(Panel::plate(1.0));
    p.spawn((skin, node)).with_children(|p| f(l, p));
}
fn title(l: &mut Leaf, p: &mut ChildSpawnerCommands, s: &str) {
    p.spawn(spot(0.0, 22.0, 900.0, 80.0)).with_children(|p| l.sash(p, s, 40.0, 48.0));
}
fn footer(l: &mut Leaf, p: &mut ChildSpawnerCommands, all: &[(&str, &str)]) {
    p.spawn(spot(30.0, 850.0, 300.0, 40.0)).with_children(|p| l.foot(p, all));
}
/// I nomi delle zone, che seguono la mappa.
fn names(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board, w: &War, offers: bool) {
    for (k, c) in w.cells.iter().enumerate() {
        // il Cuore è due tessere e un nome solo; anche l'Approdo
        if (c.heart() || c.col == 0) && c.row > 0 || k >= b.count() {
            continue;
        }
        let nth = w.offers.iter().position(|o| offers && o.cell == k);
        let node = Node { flex_direction: FlexDirection::Column, ..middle(220.0, 44.0) };
        let node = Node { position_type: PositionType::Absolute, left: px(-110), top: px(-22), ..node };
        let tone = if nth.is_some() { LAMP } else if c.ours { BONE } else { COLD.with_alpha(0.8) };
        p.spawn((fly(Moves::Name(k)), node)).with_children(|p| {
            l.head(p, c.name(), if nth.is_some() { 20.0 } else { 15.0 }, tone);
            if let Some(w) = c.work.filter(|_| !c.ours) {
                l.head(p, w.name(), 14.0, ALARM);
            }
        });
    }
}
/// A sinistra: a che punto è l'operazione, e che cosa stanno facendo a tutti le loro strutture.
fn status(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War, g: &Ledger) {
    let r = w.rules();
    title(l, p, r.name);
    p.spawn(Node { width: px(322), left: px(34), top: px(114), position_type: PositionType::Absolute, ..column(5.0) }).with_children(|p| {
        let shade = |l: &Leaf, p: &mut ChildSpawnerCommands, s: String, size: f32, c: Color| {
            p.spawn((l.kit.say(s, size, c), ui::shade()));
        };
        shade(l, p, format!("Mission {}. The reckoning comes after {}", w.turn + 1, r.limit()), 19.0, COLD);
        if w.now == Now::Choose {
            shade(l, p, format!("Gates to the Heart: {} of {}", w.gates().min(r.need), r.need), 23.0, BONE);
        }
        if w.primed {
            shade(l, p, "Charges ready: next zone taken, one more falls".into(), 18.0, GRACE);
        }
        for (_, k) in w.works() {
            p.spawn(row(8.0)).with_children(|p| {
                p.spawn(l.kit.icon(Icon::Tower, 34.0, ALARM));
                p.spawn(Node { width: px(270), ..column(0.0) }).with_children(|p| {
                    l.head(p, k.name(), 17.0, ALARM);
                    shade(l, p, k.what().into(), 17.0, BONE);
                });
            });
        }
        p.spawn(Node { margin: UiRect::top(px(6)), ..row(6.0) }).with_children(|p| {
            for k in 0..EYES.0 {
                p.spawn(l.kit.icon(Icon::Eye, 32.0, if k < g.eyes { BONE } else { COLD.with_alpha(0.22) }));
            }
            p.spawn(l.kit.icon(Icon::Medal, 34.0, GRACE));
            l.head(p, g.medals.to_string(), 24.0, GRACE);
        });
    });
}
/// Una carta di smalto: la fascia del colore della terra, la figura, il nome, il resto. `act` è ciò che fa.
#[allow(clippy::too_many_arguments)]
fn card(l: &mut Leaf, p: &mut ChildSpawnerCommands, act: Act, (k, n): (usize, usize), band: Color, top: &str, icon: Icon, name: &str, rest: f32, f: impl FnOnce(&mut Leaf, &mut ChildSpawnerCommands)) {
    let q = seat(k, n) - CARD * 0.5;
    let holder = spot(q.x, q.y, CARD.x, CARD.y);
    p.spawn((fly(Moves::Card(k, n)), holder)).with_children(|p| {
        let node = Node {
            width: px(CARD.x),
            height: px(CARD.y),
            align_items: AlignItems::Center,
            padding: UiRect::new(px(18), px(20), px(13), px(12)),
            ..column(3.0)
        };
        l.hot(p, act, node, 1.0, rest, |l, p, _| {
            let strip = Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::axes(px(10), px(2)), width: percent(100), border_radius: BorderRadius::all(px(4)), ..row(0.0) };
            p.spawn((strip, BackgroundColor(band))).with_children(|p| {
                l.head(p, top, 18.0, BONE);
                l.key(p, &(k + 1).to_string(), 22.0);
            });
            p.spawn(l.kit.icon(icon, 98.0, COAL));
            p.spawn(l.kit.head(name, 27.0, COAL));
            f(l, p);
        });
    });
}
fn text(l: &Leaf, p: &mut ChildSpawnerCommands, s: &str, size: f32, c: Color) {
    p.spawn((l.kit.say(s, size, c), TextLayout::justify(Justify::Center), Node { width: percent(100), ..default() }));
}
fn pick(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War, g: &Ledger, mission: Option<usize>) {
    for (k, Offer { cell, mission: m }) in w.offers.iter().copied().enumerate() {
        let c = &w.cells[cell];
        let hit = w.seen && w.spots.contains(&cell);
        card(l, p, Act::Deploy(k), (k, w.offers.len()), tone(c.land), &format!("The {}", c.name()), face(m), m.name(), if mission == Some(k) { 0.7 } else { 0.0 }, |l, p| {
            text(l, p, m.what(), 19.0, SOOT);
            text(l, p, if hit { w.plan.bonus() } else { m.gain() }, 19.0, if hit { BLOOD } else { RUST });
            // quanti demoni, e quanto rende
            let at = free(|n| (n.left, n.right, n.bottom, n.justify_content, n.align_items) = (px(20), px(22), px(12), JustifyContent::SpaceBetween, AlignItems::Center));
            p.spawn(at).with_children(|p| {
                p.spawn(row(1.0)).with_children(|p| {
                    for i in 0..3 {
                        p.spawn(l.kit.icon(Icon::Flayed, 25.0, if i < c.crowd.max(1) { BLOOD } else { SOOT.with_alpha(0.18) }));
                    }
                });
                let pay = CROWD_PAY[c.crowd as usize] * if hit && w.plan == Move::Build { BONUS_PAY } else { 1.0 };
                p.spawn(l.kit.head(format!("Pay x{pay:.2}"), 17.0, SOOT));
            });
        });
    }
    foe(l, p, w);
    // spiare: con una colomba, o perdendo tempo
    if !w.seen {
        p.spawn(Node { left: px(1290), top: px(430), width: px(290), position_type: PositionType::Absolute, align_items: AlignItems::Center, ..column(8.0) }).with_children(|p| {
            if g.eyes > 0 {
                l.button(p, Act::Eye, "SEND AN EYE", 26.0);
            }
            l.button(p, Act::Linger, "WASTE TIME", 26.0);
            text(l, p, if g.eyes > 0 { "An Eye sees their move. Wasting time does too, but they set an ambush." } else { "You see their move, but they set an ambush. No Eyes left: free them in the zones." }, 16.0, COLD);
        });
    }
    footer(l, p, &[("ENTER", "play the card"), ("ESC", "leave")]);
    p.spawn(Node { left: px(34), top: px(790), position_type: PositionType::Absolute, ..default() }).with_children(|p| l.button(p, RETREAT, "GIVE UP", 20.0));
}
/// La carta dei demoni in alto a destra: coperta finché qualcuno non la guarda.
fn foe(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War) {
    p.spawn((fly(Moves::Foe), spot(1320.0, 60.0, 232.0, 330.0))).with_children(|p| {
        back(l, p, 232.0, 330.0);
        let skin = l.skin(Panel::sign(1.0));
        let node = Node { align_items: AlignItems::Center, padding: UiRect::new(px(16), px(18), px(12), px(12)), row_gap: px(4), flex_direction: FlexDirection::Column, ..spot(0.0, 0.0, 232.0, 330.0) };
        p.spawn((Side(true), skin, node, Visibility::Hidden)).with_children(|p| {
            p.spawn(l.kit.head("THEIR MOVE", 16.0, BLOOD));
            p.spawn(l.kit.icon(deed(w.plan), 104.0, BLOOD));
            p.spawn(l.kit.head(w.plan.name(), 28.0, COAL));
            text(l, p, w.plan.what(), 19.0, SOOT);
            let place = w.spots.iter().map(|k| w.cells[*k].name()).collect::<Vec<_>>().join(", ");
            if !place.is_empty() {
                text(l, p, &format!("At: {place}"), 18.0, BLOOD);
            }
            if let Some(a) = w.ambush {
                text(l, p, &format!("Ambush: {}", a.what()), 16.0, RUST);
            }
        });
    });
}
/// Il dorso: cuoio nero, e un occhio che guarda.
fn back(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: f32, h: f32) {
    let skin = l.skin(Panel::plate(1.0));
    let node = Node { flex_direction: FlexDirection::Column, row_gap: px(10), position_type: PositionType::Absolute, left: px(0), top: px(0), ..middle(w, h) };
    p.spawn((Side(false), skin, node, Visibility::Hidden)).with_children(|p| {
        p.spawn(l.kit.icon(Icon::Horde, w * 0.62, Color::srgb(0.62, 0.10, 0.06)));
        l.head(p, "THEIR MOVE", 18.0, ALARM);
        l.say(p, "unknown", 18.0, COLD);
    });
}
fn one(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War) {
    let k = (0, 1);
    match w.now {
        Now::Finale(f) => {
            card(l, p, Act::Deploy(0), k, Color::srgb(0.55, 0.07, 0.05), "The Heart", end(f), f.name(), 0.0, |l, p| {
                text(l, p, f.what(), 17.0, SOOT);
                text(l, p, if w.last { "Lose this and the front is lost." } else { "Win this and the front is yours." }, 18.0, BLOOD);
            });
            // che cosa portano le missioni già fatte
            let all: Vec<Mission> = Mission::ALL.iter().copied().filter(|m| w.did(*m) && !m.help().is_empty()).collect();
            p.spawn(Node { left: px(1000), top: px(610), width: px(520), position_type: PositionType::Absolute, ..column(6.0) }).with_children(|p| {
                if !all.is_empty() {
                    l.head(p, "WHAT YOU DID COUNTS NOW", 19.0, LAMP);
                }
                for m in all {
                    p.spawn(row(8.0)).with_children(|p| {
                        p.spawn(l.kit.icon(face(m), 34.0, GRACE));
                        p.spawn((l.kit.say(format!("{}: {}", m.name(), m.help()), 19.0, BONE), ui::shade()));
                    });
                }
            });
        }
        _ => card(l, p, Act::Deploy(0), k, Color::srgb(0.30, 0.24, 0.20), "The Landing", Icon::Shield, "Last Stand", 0.0, |l, p| {
            text(l, p, "Hold the beacon. It is all we have left.", 18.0, SOOT);
            text(l, p, "Lose this and the front is lost.", 18.0, BLOOD);
        }),
    }
    footer(l, p, &[("ENTER", "play the card"), ("ESC", "leave")]);
}
fn start(l: &mut Leaf, p: &mut ChildSpawnerCommands, g: &Ledger) {
    title(l, p, "PICK YOUR BATTLE");
    p.spawn(spot(34.0, 112.0, 420.0, 80.0)).with_children(|p| {
        p.spawn((l.kit.say("How much of the front is still theirs is how hard it gets.", 21.0, BONE), ui::shade()));
    });
    for (k, b) in BATTLES.iter().enumerate() {
        let (band, icon, how) = [
            (Color::srgb(0.30, 0.42, 0.16), Icon::Shield, "Short. A good squad nearly always wins."),
            (Color::srgb(0.62, 0.42, 0.12), Icon::Wing, "A full war. You win more than you lose."),
            (Color::srgb(0.55, 0.07, 0.05), Icon::Horde, "The hardest. Good squads win half of these."),
        ][k];
        card(l, p, Act::Battle(k), (k, BATTLES.len()), band, ["EASY", "NORMAL", "HARD"][k], icon, b.name, 0.0, |l, p| {
            text(l, p, b.what, 17.0, SOOT);
            text(l, p, how, 17.0, RUST);
            let at = free(|n| (n.left, n.right, n.bottom, n.justify_content) = (px(20), px(22), px(10), JustifyContent::Center));
            p.spawn(at).with_children(|p| {
                for _ in 0..b.medals {
                    p.spawn(l.kit.icon(Icon::Medal, 32.0, RUST));
                }
            });
        });
    }
    let _ = g;
    footer(l, p, &[("ENTER", "begin"), ("ESC", "leave")]);
}
fn over(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War) {
    let won = w.now == Now::Over(true);
    let node = Node { padding: UiRect::new(px(44), px(50), px(30), px(38)), left: px(540), top: px(600), position_type: PositionType::Absolute, ..column(12.0) };
    let (t, say) = if won { ("THE FRONT IS YOURS", "Spend the medals at the miracle bench, on the ones obols cannot buy.") } else { ("THE FRONT IS LOST", if w.battle == 2 { "One medal, for trying the hardest one. There is always another front." } else { "No medals this time. There is always another front." }) };
    l.plate(p, node, |l, p| {
        l.sash(p, t, 36.0, 60.0);
        l.say(p, say, 20.0, BONE);
        if won {
            p.spawn(row(6.0)).with_children(|p| {
                for _ in 0..w.rules().medals {
                    p.spawn(l.kit.icon(Icon::Medal, 58.0, GRACE));
                }
            });
        }
        l.button(p, Act::Again, "NEW FRONT", 30.0);
    });
    footer(l, p, &[("ESC", "leave")]);
}
fn tale(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board) {
    if let Some(beat) = b.now() {
        let (head, say, c, icon) = caption(beat, &|k| b.name(k));
        // la carta dei demoni, grande: si gira, o si strappa
        match beat {
            Beat::Revealed(m) => {
                p.spawn((fly(Moves::Told), spot(675.0, 170.0, 250.0, 356.0))).with_children(|p| {
                    back(l, p, 250.0, 356.0);
                    let skin = l.skin(Panel::sign(1.0));
                    let node = Node { flex_direction: FlexDirection::Column, row_gap: px(8), position_type: PositionType::Absolute, left: px(0), top: px(0), ..middle(250.0, 356.0) };
                    p.spawn((Side(true), skin, node, Visibility::Hidden)).with_children(|p| {
                        p.spawn(l.kit.icon(deed(*m), 180.0, BLOOD));
                        p.spawn(l.kit.head(m.name(), 34.0, COAL));
                    });
                });
            }
            Beat::Broken(m, _) => {
                let (w, h) = (125.0, 356.0);
                for (side, x) in [(-1.0, 675.0), (1.0, 800.0)] {
                    p.spawn((fly(Moves::Half(side)), spot(x, 170.0, w, h))).with_children(|p| {
                        let skin = l.skin(Panel::sign(1.0));
                        p.spawn((skin, spot(0.0, 0.0, w, h)));
                        // mezza figura per parte
                        let half = Rect::new(if side < 0.0 { 0.0 } else { 96.0 }, 0.0, if side < 0.0 { 96.0 } else { 192.0 }, 192.0);
                        let image = ImageNode { rect: Some(half), color: BLOOD, image: l.kit.image(deed(*m), 180.0, BLOOD), ..default() };
                        p.spawn((image, spot(if side < 0.0 { w - 90.0 } else { 0.0 }, 80.0, 90.0, 180.0)));
                    });
                }
            }
            _ => {}
        }
        let at = spot(300.0, 690.0, 1000.0, 130.0);
        p.spawn((fly(Moves::Say), Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..at })).with_children(|p| {
            hide(l, p, Node { padding: UiRect::new(px(30), px(40), px(14), px(20)), ..row(20.0) }, |l, p| {
                p.spawn(l.kit.icon(icon, 84.0, c));
                p.spawn(column(2.0)).with_children(|p| {
                    l.head(p, head, 32.0, c);
                    l.say(p, say, 22.0, BONE);
                });
            });
        });
    }
    // chi non vuole guardare passa oltre
    p.spawn(spot(1380.0, 834.0, 200.0, 50.0)).with_children(|p| l.button(p, Act::Skip, "SKIP", 24.0));
}

// ------------------------------------------------------------------------------ movimento

/// Fa muovere carte, nomi e scritte.
#[allow(clippy::type_complexity)]
pub fn animate(
    time: Res<Time>,
    flow: Res<Flow>,
    board: Res<Board>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    ui: Res<UiScale>,
    mut all: Query<(&mut Fly, &mut UiTransform, Option<&Children>)>,
    mut sides: Query<(&Side, &mut Visibility)>,
) {
    if flow.sheet != Sheet::Table {
        return;
    }
    let f = &flow.front;
    let t = f.clock;
    let dt = time.delta_secs();
    let half = window.size() * 0.5 / ui.0;
    let (pose, fov) = board.shot();
    // un punto del tavolo, sul foglio da 1600 per 900
    let project = |k: usize| {
        let v = pose.rotation.inverse() * (board.point(k) - pose.translation);
        vec2(800.0, 450.0) + vec2(v.x, -v.y) / (-v.z).max(0.1) / (fov * 0.5).tan() * half.y
    };
    let over = |u: f32| {
        let v = u - 1.0;
        1.0 + 2.6 * v * v * v + 1.6 * v * v
    };
    for (mut m, mut to, kids) in &mut all {
        let (mut at, mut turn, mut size) = (Vec2::ZERO, 0.0, Vec2::ONE);
        let mut flip = None;
        match m.what {
            Moves::Card(k, n) => {
                let mid = k as f32 - (n as f32 - 1.0) * 0.5;
                let u = ((t - f.dealt - 0.10 * k as f32) / 0.42).clamp(0.0, 1.0);
                let e = over(u);
                let on = matches!(flow.acts.get(flow.pick), Some(Act::Deploy(j) | Act::Battle(j)) if *j == k);
                m.hover += (on as u8 as f32 - m.hover) * (1.0 - (-16.0 * dt).exp());
                at = vec2(mid * -30.0 * (1.0 - e), 480.0 * (1.0 - e) + 10.0 * mid * mid - 26.0 * m.hover);
                turn = 0.035 * mid * (1.0 - m.hover) + 0.7 * (1.0 - e);
                size = Vec2::splat(1.0 + 0.045 * m.hover);
                if let Some((j, cell, from, _)) = f.slam {
                    let s = t - from;
                    if j == k {
                        // si alza, prende la mira, e va giù di taglio
                        let up = (s / SLAM.0).clamp(0.0, 1.0);
                        let go = ((s - SLAM.0) / (SLAM.1 - SLAM.0)).clamp(0.0, 1.0);
                        let gone = ((s - SLAM.1 - 0.45) / 0.25).clamp(0.0, 1.0);
                        let there = project(cell) - seat(k, n);
                        let lift = at + vec2(0.0, -70.0 * up);
                        at = lift.lerp(there, go * go);
                        turn = -0.10 * up * (1.0 - go) + go * go * TAU;
                        size = Vec2::splat((1.045 + 0.13 * up).lerp(0.36, go * go) * (1.0 - gone));
                    } else {
                        at.y += 700.0 * (s / 0.45).min(1.0).powi(2);
                    }
                }
            }
            Moves::Foe => {
                let e = over(((t - f.dealt.min(f.told + 99.0) + 0.1) / 0.4).clamp(0.0, 1.0));
                let e = if f.flip.is_some_and(|t| t > 0.0) { 1.0 } else { e };
                at = vec2(360.0 * (1.0 - e), 0.0);
                turn = 0.03 + 0.012 * (t * 1.3).sin();
                let u = f.flip.map_or(0.0, |x| ((t - x) / 0.45).clamp(0.0, 1.0));
                flip = Some(u);
                size *= 1.0 + 0.22 * (u * PI).sin();
                if f.slam.is_some() {
                    at.x += 420.0 * ((t - f.slam.unwrap().2) / 0.4).min(1.0).powi(2);
                }
            }
            Moves::Told => {
                let s = t - f.told;
                let e = over((s / 0.32).clamp(0.0, 1.0));
                let out = ((s - 1.35) / 0.3).clamp(0.0, 1.0);
                at = vec2(620.0 * (1.0 - e), -640.0 * out * out);
                turn = 0.5 * (1.0 - e) - 0.03;
                let u = ((s - 0.42) / 0.34).clamp(0.0, 1.0);
                flip = Some(u);
                size *= 1.0 + 0.16 * (u * PI).sin();
            }
            Moves::Half(x) => {
                let s = t - f.told;
                let e = over((s / 0.28).clamp(0.0, 1.0));
                // trema, poi si strappa e i due pezzi cadono
                let rip = (s - 0.50).max(0.0);
                let shake = if (0.28..0.50).contains(&s) { (s * 95.0).sin() * 5.0 } else { 0.0 };
                at = vec2(620.0 * (1.0 - e) + shake + x * (190.0 * rip + 5.0 * (rip > 0.0) as u8 as f32), -160.0 * rip + 900.0 * rip * rip);
                turn = 0.4 * (1.0 - e) + x * 1.5 * rip;
            }
            Moves::Name(k) => {
                at = project(k) + vec2(0.0, 34.0);
                let e = ((t - f.dealt) / 0.3).clamp(0.0, 1.0) * if f.slam.is_some() { 0.0 } else { 1.0 };
                size = Vec2::splat(e);
            }
            Moves::Say => {
                let e = over(((t - f.told) / 0.26).clamp(0.0, 1.0));
                at.y = 130.0 * (1.0 - e);
                size = Vec2::splat(0.86 + 0.14 * e);
            }
        }
        if let Some(u) = flip {
            let wide = (u * PI).cos();
            size.x *= wide.abs().max(0.02);
            for k in kids.into_iter().flatten() {
                if let Ok((s, mut v)) = sides.get_mut(*k) {
                    v.set_if_neq(if s.0 == (wide < 0.0) { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
        }
        *to = UiTransform { translation: Val2::px(at.x, at.y), scale: size, rotation: Rot2::radians(turn) };
    }
}

/// `Sure(Ask::Retreat)` lascia perdere l'operazione in corso.
pub const RETREAT: Act = Act::Open(Sheet::Sure(Ask::Retreat));
