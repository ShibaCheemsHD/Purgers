//! Il foglio della guerra, sopra al tavolo grande: le carte delle missioni che si sbattono sulla mappa, la carta coperta
//! dei demoni, i nomi delle zone, e che cosa sta succedendo mentre `board.rs` lo mette in scena. Qui si decide anche
//! quando si può scegliere e quando si guarda.
use crate::sim::depot;
use super::board::{Aim, Board, Mark, tone};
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
    /// L'Occhio è in volo, o il tempo sta passando: che cos'è dei due, e quando si saprà.
    scout: Option<(bool, f32)>,
    /// La carta che sta volando sulla mappa: quale, su che zona, da quando, e se ha già colpito.
    slam: Option<(usize, usize, f32, bool)>,
    /// La missione scelta, che si gioca buttandosi nella botola.
    pub mission: Option<usize>,
    /// La voce scelta nel pannello, e la zona sotto il mouse.
    pub chosen: usize,
    pub over: Option<usize>,
    /// Nel racconto: 0 ciò che ha fatto chi gioca, 1 la risposta dei demoni.
    phase: usize,
    /// Quando si è cambiata scelta.
    turned: f32,
    /// Ciò che si vedrà appena aperto il tavolo, e com'era la guerra prima.
    pending: Option<(War, Vec<Beat>)>,
    /// La guerra che si potrebbe cominciare: il suo seme, e quale battaglia se ne sta guardando.
    seed: u32,
    battle: usize,
    /// Il tavolo va apparecchiato.
    relay: bool,
    /// La contrada sotto i piedi di chi cammina sulla mappa.
    pub foot: Option<usize>,
}
impl Front {
    pub fn new(seed: u32) -> Front {
        Front { seed, battle: 1, chosen: 1, relay: true, ..default() }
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
    /// Nel foglio c'è un elenco fra cui scegliere.
    pub fn listing(&self) -> bool {
        self.sheet == Sheet::Table && matches!(self.front.show, Show::Start | Show::Pick) && self.front.slam.is_none()
    }
    /// Quante voci ha l'elenco.
    pub fn listed(&self) -> usize {
        match (self.front.show, &self.ledger.war) {
            (Show::Start, _) => BATTLES.len(),
            (Show::Pick, Some(w)) => w.offers.len(),
            _ => 0,
        }
    }
    /// La missione che si gioca sulla zona `k`, se si può.
    pub fn offer_at(&self, k: usize) -> Option<usize> {
        let w = self.ledger.war.as_ref().filter(|_| self.front.show == Show::Pick)?;
        w.offers.iter().position(|o| o.cell == k)
    }
    /// Il comando grande in fondo al pannello.
    pub fn launch(&self) -> Act {
        if self.front.show == Show::Start { Act::Battle(self.front.chosen) } else { Act::Deploy(self.front.chosen) }
    }
    /// Un comando del foglio della guerra.
    pub fn order(&mut self, act: Act, board: &mut Board) {
        // chi fa altro mentre l'Occhio è in volo sa già tutto
        if !matches!(act, Act::Choose(_) | Act::Eye | Act::Linger) {
            self.learn();
        }
        let f = &mut self.front;
        match act {
            Act::Skip => board.skip(),
            Act::Finish => board.skip_all(),
            Act::Choose(k) => {
                f.chosen = k;
                f.turned = f.clock;
                if f.show == Show::Start && k != f.battle {
                    // guardando una battaglia la mappa si dispone com'è all'inizio di quella
                    f.battle = k;
                    board.morph(&War::new(k, f.seed, self.ledger.stale));
                }
            }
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
                (f.seed, f.battle, f.chosen) = (super::flow::next_seed(f.seed), 1, 1);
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
                let Some(w) = &self.ledger.war else { return };
                let eye = act == Act::Eye;
                if w.seen || f.scout.is_some() || w.now != Now::Choose || eye && self.ledger.eyes == 0 {
                    return;
                }
                let k = w.spots.first().copied().unwrap_or(0);
                if eye { board.send_eye(k) } else { board.burn(k) }
                // si sa soltanto quando l'Occhio arriva: fino ad allora le carte restano come sono
                f.scout = Some((eye, f.clock + 1.9));
            }
            _ => {}
        }
        self.dirty = true;
    }
    /// L'Occhio è arrivato, o l'ora è passata: si paga e si scopre la mossa dei demoni.
    fn learn(&mut self) {
        let Some((eye, _)) = self.front.scout.take() else { return };
        let f = &mut self.front;
        let Some(w) = &mut self.ledger.war else { return };
        self.ledger.eyes -= eye as u32;
        w.spy(eye);
        (f.flip, f.mission) = (Some(f.clock), None);
        f.chosen = w.offers.iter().position(|o| w.spots.contains(&o.cell)).unwrap_or(0);
        f.turned = f.clock;
        self.keep();
        self.dirty = true;
    }
    /// Ogni fotogramma, col tavolo aperto o chiuso: tiene insieme la guerra, il tavolo e il foglio.
    pub fn tend(&mut self, dt: f32, board: &mut Board, view: &mut View, look: &Look) {
        self.front.clock += dt;
        let open = self.sheet == Sheet::Table;
        if self.front.scout.is_some_and(|(_, t)| !open || self.front.clock > t) {
            self.learn();
        }
        if self.front.relay && view.sim.fence.is_some() {
            self.front.relay = false;
            board.lay(&self.laid());
        }
        if board.open != open {
            board.open = open;
            if open {
                self.front.show = Show::None;
                self.front.slam = None;
                if self.ledger.war.is_none() && self.front.pending.is_none() {
                    board.deal();
                }
                if let Some((_, beats)) = self.front.pending.take() {
                    board.tell(beats);
                }
            } else {
                self.front.show = Show::None;
                // chi chiude a metà del racconto ritrova tutto al suo posto
                board.skip_all();
                self.front.relay = true;
            }
        }
        board.marks.clear();
        (board.gaze, board.tray) = (None, false);
        board.aims.clear();
        board.posts.clear();
        let me = view.sim.players[0].pos;
        let walk = self.stage == super::flow::Stage::Depot && self.sheet == Sheet::None && view.sim.fence.is_some() && depot::on_map(me);
        if walk != self.walk {
            (self.walk, self.front.show, self.dirty) = (walk, Show::None, true);
        }
        if walk && self.front.pending.is_some() {
            // intanto i demoni si sono mossi: si guarda subito dall'alto che cosa è cambiato
            self.open(Sheet::Table);
            (self.t, self.toured) = (0.0, true);
            return;
        }
        if !open && !walk {
            return;
        }
        let foot = board.foot(me).filter(|_| walk);
        if foot != self.front.foot {
            (self.front.foot, self.dirty) = (foot, true);
            self.front.turned = self.front.clock;
            if foot.is_some() {
                view.pending.push(Ev::Sound(Snd::Wood, me, 0.12));
            }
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
                self.launch = true;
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
            (f.phase, f.turned) = (0, f.dealt);
            f.chosen = match show {
                Show::Start => f.battle,
                Show::Pick => f.mission.filter(|k| *k < 3).unwrap_or(0),
                _ => 0,
            };
        }
        if show == Show::Tale && board.fresh_beat() {
            (f.told, self.dirty) = (f.clock, true);
            if matches!(board.now(), Some(Beat::Revealed(_) | Beat::Broken(..))) {
                f.phase = 1;
            }
        }
        board.tray = open && matches!(show, Show::Start | Show::Pick | Show::One);
        let (gold, red) = (vec3(1.0, 0.60, 0.15), vec3(1.0, 0.08, 0.04));
        match (show, &self.ledger.war) {
            (Show::Pick, Some(w)) => {
                let shown = w.seen && f.flip.is_some_and(|t| f.clock > t + 0.3);
                // le loro frecce, se si sono viste
                if shown {
                    for k in &w.spots {
                        board.marks.push(Mark { zone: *k, hue: red, power: 0.9, fill: 0.7, hatch: true });
                        if w.cells[*k].ours
                            && let Some(from) = board.gate(*k, false)
                        {
                            board.aims.push(Aim { from, to: *k, ours: false });
                        }
                    }
                }
                for (k, o) in w.offers.iter().enumerate().filter(|_| f.clock > f.dealt) {
                    let (mine, hover) = if walk { (f.foot == Some(o.cell), false) } else { (f.chosen == k, f.over == Some(o.cell)) };
                    let hit = shown && w.spots.contains(&o.cell);
                    board.marks.retain(|m| m.zone != o.cell);
                    let (power, fill) = if mine { (1.3, 0.55) } else if hover { (1.0, 0.4) } else { (0.55, 0.12) };
                    board.marks.push(Mark { zone: o.cell, hue: if hit && !mine { red } else { gold }, power, fill, hatch: hit });
                    board.posts.push((o.cell, if hit && !mine { red } else { gold }, if mine { 1.0 } else { 0.55 }));
                    if mine {
                        board.gaze = Some(o.cell);
                        if !w.cells[o.cell].ours
                            && let Some(from) = board.gate(o.cell, true)
                        {
                            board.aims.push(Aim { from, to: o.cell, ours: true });
                        }
                    }
                }
                if let Some(k) = f.over.or(f.foot)
                    && board.marks.iter().all(|m| m.zone != k)
                {
                    board.marks.push(Mark { zone: k, hue: vec3(0.95, 0.90, 0.75), power: 0.28, fill: 0.10, hatch: false });
                }
            }
            (Show::One, Some(w)) => {
                let heart = matches!(w.now, Now::Finale(_));
                let all = (0..w.cells.len()).filter(|k| if heart { w.cells[*k].heart() } else { w.cells[*k].col == 0 });
                board.marks.extend(all.map(|zone| Mark { zone, hue: vec3(1.0, 0.10, 0.03), power: 1.2, fill: 0.35, hatch: false }));
                let k = w.cells.iter().position(|c| if heart { c.heart() } else { c.col == 0 }).unwrap_or(0);
                board.posts.push((k, vec3(1.0, 0.10, 0.03), 1.0));
                if let Some(from) = board.gate(k, heart) {
                    board.aims.push(Aim { from, to: k, ours: heart });
                }
            }
            _ => {}
        }
    }
    /// Camminando sulla mappa: la missione che si può giocare proprio qui.
    pub fn here(&self) -> Option<usize> {
        let (w, foot) = self.ledger.war.as_ref().zip(self.front.foot).filter(|_| self.walk)?;
        match w.now {
            Now::Choose => w.offers.iter().position(|o| o.cell == foot),
            Now::Stand => (w.cells[foot].col == 0).then_some(0),
            Now::Finale(_) => w.cells[foot].heart().then_some(0),
            Now::Over(_) => None,
        }
    }
    /// Si parte da dove si è.
    pub fn depart(&mut self, k: usize) {
        self.front.mission = Some(k);
        let zone = self.ledger.war.as_ref().unwrap().zone(k);
        self.aim(zone);
        self.launch = true;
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
}
enum Moves {
    /// Il pannello di destra, e la riga `k` che ci entra.
    Desk,
    Line(usize),
    /// Ciò che si legge della voce scelta.
    Detail,
    /// Il riquadro della loro mossa, e la carta che ci sta dentro e si gira.
    Foe,
    Flip,
    /// La carta dei demoni grande in mezzo, mentre si racconta: si gira, o si strappa in due metà.
    Told,
    Half(f32),
    /// Il nome sotto il luogo, lo spillo sopra una zona che si può scegliere, il cartellino di quella sotto il mouse.
    /// Il nome di un luogo; `true` se lì si può attaccare, e allora sta a fianco dello spillo.
    Name(usize, bool),
    Pin(usize, usize),
    Tip(usize),
    /// Il sigillo della missione che vola sulla mappa.
    Seal,
    /// Un punto del mondo, col segno che gli sta sopra.
    Spot(Vec3),
    /// La scritta di ciò che succede.
    Say,
}
/// Una faccia di una carta che si gira: `true` quella scritta.
#[derive(Component)]
pub struct Side(bool);
fn fly(what: Moves) -> impl Bundle {
    (Fly { what }, UiTransform::IDENTITY)
}

/// Il pannello di destra: angolo e misure.
pub const DESK: Rect = Rect { min: vec2(1122.0, 24.0), max: vec2(1576.0, 876.0) };
/// Dov'è il sigillo prima di partire.
const SEAL: Vec2 = vec2(1200.0, 420.0);

/// Chi cammina sulla mappa legge solo ciò che ha attorno: a che punto è la guerra in alto, i segni delle missioni sulla
/// terra, e la scheda della contrada sotto i piedi.
fn scope(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    use super::{chart, ui::Sign};
    let z = l.flow.zone.clone();
    p.spawn(stage()).with_children(|p| {
        title(l, p, "CHOOSE YOUR CRASH POINT");
        // ciò che c'è laggiù, scritto sopra la pianta; l'obiettivo più grande degli altri
        let nests = z.nests.iter().map(|n| (n.at, n.kind.icon(), n.kind.name(), ALARM));
        let posts = z.stations().into_iter().map(|k| (z.yards[k].0, chart::goal_icon(z.goal()), "OBJECTIVE", LAMP));
        let beast = z.route.first().map(|p| (*p, Icon::Beast, "THE BEAST", ALARM));
        for (at, icon, name, tone) in nests.chain(posts).chain(beast).chain([(z.lift, Icon::Lift, "WAY OUT", GRACE)]) {
            let aimed = name == "WOMB" && z.goal() == crate::sim::quest::Goal::Purge;
            let (tone, name) = if aimed { (LAMP, "OBJECTIVE") } else { (tone, name) };
            let node = Node { position_type: PositionType::Absolute, left: px(-90), top: px(-62), width: px(180), align_items: AlignItems::Center, ..column(0.0) };
            p.spawn((fly(Moves::Spot(super::launch::inked(at) - Vec3::Y * 0.55)), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() })).with_children(|p| {
                p.spawn(node).with_children(|p| {
                    p.spawn(l.kit.icon(icon, if tone == LAMP { 52.0 } else { 38.0 }, tone));
                    let tag = Node { padding: UiRect::new(px(8), px(8), px(0), px(2)), border_radius: BorderRadius::all(px(4)), ..default() };
                    p.spawn((tag, BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.82)))).with_children(|p| l.head(p, name, 16.0, tone));
                });
            });
        }
        // in basso a destra, quanto si cammina da lì a ciò che conta
        let node = Node { right: px(34), bottom: px(40), width: px(420), position_type: PositionType::Absolute, padding: UiRect::new(px(28), px(30), px(18), px(38)), ..column(6.0) };
        hide(l, p, node, |l, p| {
            let goal = z.goal();
            heading(l, p, chart::goal_icon(goal), goal.name(), "From where you stand");
            for (k, (icon, what, tone)) in [(Icon::Check, "to the objective", LAMP), (Icon::Horde, "to the nearest nest", ALARM), (Icon::Lift, "to the way out", GRACE)].into_iter().enumerate() {
                p.spawn(row(12.0)).with_children(|p| {
                    p.spawn(l.kit.icon(icon, 32.0, tone));
                    p.spawn(Node { width: px(96), ..default() }).with_children(|p| _ = p.spawn((Gauge(k), l.kit.head("0 m", 24.0, tone))));
                    l.say(p, what, 20.0, BONE);
                });
            }
            p.spawn((Gauge(3), l.kit.say("", 20.0, ALARM), Node { min_height: px(26), ..default() }));
        });
    });
}
/// Un numero che segue i passi di chi sceglie.
#[derive(Component)]
pub struct Gauge(usize);
pub fn gauge(flow: Res<Flow>, view: Res<super::View>, mut all: Query<(&Gauge, &mut Text)>) {
    if !flow.scope {
        return;
    }
    let (z, at) = (&flow.zone, super::launch::ashore(view.sim.players[0].pos));
    let goal = z.stations().into_iter().map(|k| z.yards[k].0).chain(z.route.first().copied().filter(|_| z.goal() == crate::sim::quest::Goal::Hunt));
    let near = |it: &mut dyn Iterator<Item = Vec2>| it.map(|p| p.distance(at)).min_by(f32::total_cmp);
    let nests = near(&mut z.nests.iter().map(|n| n.at));
    for (g, mut t) in &mut all {
        let far = match g.0 {
            // dove non c'è un posto, l'obiettivo sono i nidi
            0 => near(&mut goal.clone()).or(nests),
            1 => nests,
            2 => Some(z.lift.distance(at)),
            _ => None,
        };
        let say = match (g.0, super::launch::barred(z, at)) {
            (3, Some(_)) => "Too close to the nest: the ground is hollow here".into(),
            (3, None) => String::new(),
            _ => far.map_or("-".into(), |f| format!("{:.0} m", (f / 5.0).round() * 5.0)),
        };
        if t.0 != say {
            t.0 = say;
        }
    }
}
pub fn walk(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board) {
    let f = &l.flow.front;
    let (foot, here) = (f.foot, l.flow.here());
    if l.flow.scope {
        return scope(l, p);
    }
    let Some(w) = l.flow.ledger.war.clone() else {
        p.spawn(stage()).with_children(|p| {
            title(l, p, "WAR ROOM");
            p.spawn(Node { width: px(420), left: px(34), top: px(112), position_type: PositionType::Absolute, ..column(6.0) }).with_children(|p| {
                shaded(l, p, "No campaign under way. Rise to the dome to choose one.", 21.0, BONE);
            });
        });
        return;
    };
    p.spawn(stage()).with_children(|p| {
        let near = |k: usize| foot == Some(k) || w.now == Now::Choose && w.offers.iter().any(|o| o.cell == k) || w.now != Now::Choose && w.cells[k].heart();
        names(l, p, b, &w, (w.now == Now::Choose).then_some(here.unwrap_or(9)), &near);
        title(l, p, w.rules().name);
        p.spawn(Node { width: px(330), left: px(34), top: px(112), position_type: PositionType::Absolute, ..column(6.0) }).with_children(|p| march(l, p, &w));
        let Some(k) = foot else { return };
        let c = &w.cells[k];
        let node = Node { left: px(1146), bottom: px(40), width: px(420), position_type: PositionType::Absolute, padding: UiRect::new(px(28), px(30), px(18), px(24)), ..column(8.0) };
        let offer = here.filter(|_| w.now == Now::Choose).map(|n| w.offers[n].mission);
        p.spawn((fly(Moves::Detail), Node { position_type: PositionType::Absolute, width: px(1600), height: px(900), ..default() })).with_children(|p| {
            hide(l, p, node, |l, p| {
                let crowd = if c.ours { "Held by us" } else { ["Few demons", "Few demons", "Many demons", "Packed with demons"][c.crowd as usize] };
                if let Some(m) = offer {
                    let hit = w.seen && w.spots.contains(&k);
                    heading(l, p, face(m), m.name(), &format!("The {}. {crowd}", c.name()));
                    l.say(p, m.what(), 20.0, BONE);
                    stake(l, p, Icon::Check, "IF YOU WIN", m.gain(), GRACE);
                    if hit {
                        stake(l, p, deed(w.plan), "AND YOU BREAK THEIR MOVE", w.plan.bonus(), LAMP);
                    }
                    stake(l, p, Icon::Horde, "IF YOU FAIL", "They take one of our zones.", ALARM);
                    return;
                }
                if here.is_some() {
                    heading(l, p, Icon::Horde, if w.now == Now::Stand { "LAST STAND" } else { "THE HEART" }, "Everything is decided here");
                    return;
                }
                l.head(p, c.name(), 24.0, if c.ours { GRACE } else { ALARM });
                l.say(p, if c.heart() { "Their Heart. It opens when you hold the gates" } else { crowd }, 20.0, BONE);
                if c.dug {
                    l.say(p, "Trenches: the next attack here breaks", 18.0, GRACE);
                }
                if let Some(x) = c.work.filter(|_| !c.ours) {
                    l.say(p, format!("{}: {}, in every mission", x.name(), x.what()), 18.0, ALARM);
                }
                if !c.ours && c.col == 3 {
                    l.say(p, "A gate to the Heart", 18.0, LAMP);
                }
            });
        });
    });
}
pub fn page(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board) {
    let f = &l.flow.front;
    let (show, chosen, over) = (f.show, f.chosen, f.over);
    let g = l.flow.ledger.clone();
    // a sinistra si legge sopra la mappa: sotto le scritte scurisce
    if !matches!(show, Show::None | Show::Tale) {
        let dark = |a: f32| Color::srgba(0.02, 0.015, 0.012, a);
        let fade = LinearGradient::to_right(vec![ColorStop::new(dark(0.88), percent(0)), ColorStop::new(dark(0.70), percent(45)), ColorStop::new(dark(0.0), percent(100))]);
        p.spawn((free(|n| (n.left, n.top, n.width, n.height) = (px(0), px(0), percent(33), percent(100))), BackgroundGradient::from(fade)));
    }
    p.spawn(stage()).with_children(|p| match show {
        Show::None => {}
        Show::Tale => tale(l, p, b),
        Show::Start => {
            names(l, p, b, &l.flow.laid(), None, &|_| true);
            start(l, p, chosen);
        }
        Show::Pick | Show::One | Show::End => {
            let Some(w) = g.war.clone() else { return };
            names(l, p, b, &w, (show == Show::Pick).then_some(chosen), &|_| true);
            status(l, p, &w, &g);
            match show {
                Show::Pick => {
                    pick(l, p, &w, chosen);
                    foe(l, p, &w, &g);
                    if let Some(k) = over {
                        tip(l, p, &w, k);
                    }
                }
                Show::One => one(l, p, &w),
                _ => finished(l, p, &w),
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
    p.spawn(spot(34.0, 22.0, 900.0, 80.0)).with_children(|p| l.sash(p, s, 36.0, 80.0));
}
fn shaded(l: &Leaf, p: &mut ChildSpawnerCommands, s: impl Into<String>, size: f32, c: Color) {
    p.spawn((l.kit.say(s, size, c), ui::shade()));
}
/// I nomi dei luoghi, che seguono la mappa, e gli spilli numerati delle missioni.
fn names(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board, w: &War, chosen: Option<usize>, near: &dyn Fn(usize) -> bool) {
    for (k, c) in w.cells.iter().enumerate().filter(|c| near(c.0)) {
        // il Cuore è due contrade e un nome solo; anche l'Approdo
        if (c.heart() || c.col == 0) && c.row > 0 || k >= b.count() {
            continue;
        }
        let nth = chosen.and_then(|_| w.offers.iter().position(|o| o.cell == k));
        let node = Node { flex_direction: FlexDirection::Column, ..middle(240.0, 44.0) };
        let node = Node { position_type: PositionType::Absolute, left: px(-120), top: px(-22), ..node };
        let node = if nth.is_some() { Node { left: px(0), align_items: AlignItems::FlexStart, ..node } } else { node };
        let tone = if nth.is_some() { LAMP } else if c.ours { BONE } else { Color::srgb(0.96, 0.72, 0.62) };
        p.spawn((fly(Moves::Name(k, nth.is_some())), node)).with_children(|p| {
            // un cartiglio scuro dietro al nome: si legge su qualunque terra
            let edge = if nth.is_some() { LAMP } else if c.ours { GRACE } else { ALARM };
            let tag = Node { padding: UiRect::new(px(9), px(9), px(1), px(3)), border: UiRect::bottom(px(2)), border_radius: BorderRadius::all(px(4)), ..default() };
            p.spawn((tag, BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.82)), BorderColor::all(edge.with_alpha(0.9)))).with_children(|p| l.head(p, c.name(), if nth.is_some() { 21.0 } else { 17.0 }, tone));
            if let Some(w) = c.work.filter(|_| !c.ours) {
                let tag = Node { padding: UiRect::new(px(5), px(8), px(0), px(2)), margin: UiRect::top(px(2)), border_radius: BorderRadius::all(px(4)), ..row(3.0) };
                p.spawn((tag, BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.82)))).with_children(|p| {
                    p.spawn(l.kit.icon(Icon::Tower, 20.0, ALARM));
                    l.head(p, w.name(), 15.0, ALARM);
                });
            }
        });
    }
    for (n, o) in w.offers.iter().enumerate().filter(|_| chosen.is_some()) {
        let on = chosen == Some(n);
        let node = Node { position_type: PositionType::Absolute, left: px(-34), top: px(-34), ..middle(68.0, 68.0) };
        let skin = l.skin(Panel::sign(1.0).lit(if on { 1.0 } else { 0.0 }));
        p.spawn((fly(Moves::Pin(n, o.cell)), skin, node)).with_children(|p| {
            p.spawn(l.kit.icon(face(o.mission), 52.0, COAL));
            p.spawn(spot(46.0, -10.0, 30.0, 30.0)).with_children(|p| l.key(p, &(n + 1).to_string(), 26.0));
        });
    }
}
/// Il cartellino della zona sotto il mouse.
fn tip(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War, k: usize) {
    let c = &w.cells[k];
    let node = Node { padding: UiRect::new(px(16), px(18), px(8), px(12)), position_type: PositionType::Absolute, left: px(-130), top: px(0), width: px(260), ..column(1.0) };
    p.spawn((fly(Moves::Tip(k)), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..default() }, GlobalZIndex(12))).with_children(|p| {
        hide(l, p, node, |l, p| {
            l.head(p, c.name(), 20.0, if c.ours { GRACE } else { ALARM });
            let who = if c.ours { "Held by us" } else if c.heart() { "Their Heart. It opens when you hold the gates" } else { ["Few demons", "Few demons", "Many demons", "Packed with demons"][c.crowd as usize] };
            l.say(p, who, 18.0, BONE);
            if c.dug {
                l.say(p, "Trenches: the next attack here breaks", 17.0, GRACE);
            }
            if let Some(w) = c.work.filter(|_| !c.ours) {
                l.say(p, format!("{}: {}, in every mission", w.name(), w.what()), 17.0, ALARM);
            }
            if !c.ours && c.col == 3 {
                l.say(p, "A gate to the Heart", 17.0, LAMP);
            }
        });
    });
}
/// Quanti cancelli e quante missioni restano.
fn march(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War) {
    let r = w.rules();
    if w.now == Now::Choose {
        let (have, need) = (w.gates().min(r.need), r.need);
        l.head(p, if need == 1 { "TAKE A GATE TO THE HEART".into() } else { format!("GATES TO THE HEART: {have} OF {need}") }, 18.0, BONE);
        // quante missioni restano: una tacca ciascuna, e in fondo la campana
        p.spawn(row(5.0)).with_children(|p| {
            for k in 0..r.limit() {
                let c = if k < w.turn { COLD.with_alpha(0.35) } else if k == w.turn { LAMP } else { BONE };
                let size = if k == w.turn { 20.0 } else { 14.0 };
                p.spawn((Node { width: px(size), height: px(size), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(if k < w.turn { Color::BLACK.with_alpha(0.4) } else { c }), BorderColor::all(COAL)));
            }
            p.spawn(l.kit.icon(Icon::Bell, 32.0, ALARM));
        });
        let left = r.limit().saturating_sub(w.turn);
        shaded(l, p, if left == 1 { "Last mission before the reckoning".into() } else { format!("{left} missions left before the reckoning") }, 18.0, if left < 3 { ALARM } else { COLD });
    }
}
/// A sinistra: a che punto è l'operazione, quanto manca, e che cosa stanno facendo a tutti le loro strutture.
fn status(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War, g: &Ledger) {
    let r = w.rules();
    title(l, p, r.name);
    p.spawn(Node { width: px(330), left: px(34), top: px(112), position_type: PositionType::Absolute, ..column(6.0) }).with_children(|p| {
        march(l, p, w);
        if w.primed {
            shaded(l, p, "Charges ready: the next zone you take brings one more", 18.0, GRACE);
        }
        let works: Vec<Work> = w.works().map(|w| w.1).collect();
        if !works.is_empty() {
            p.spawn(Node { margin: UiRect::top(px(8)), ..default() }).with_children(|p| l.head(p, "THEIR WORKS HURT YOU EVERYWHERE", 15.0, ALARM));
        }
        for k in works {
            p.spawn(row(8.0)).with_children(|p| {
                p.spawn(l.kit.icon(Icon::Tower, 30.0, ALARM));
                p.spawn(Node { width: px(280), ..column(0.0) }).with_children(|p| {
                    l.head(p, k.name(), 16.0, BONE);
                    shaded(l, p, k.what(), 17.0, BONE);
                });
            });
        }
    });
    // medaglie in alto, fuori dalla mappa
    p.spawn(Node { left: px(1010), top: px(30), position_type: PositionType::Absolute, ..row(4.0) }).with_children(|p| {
        p.spawn(l.kit.icon(Icon::Medal, 38.0, GRACE));
        l.head(p, g.medals.to_string(), 26.0, GRACE);
    });
}
/// Il pannello di destra, vuoto.
fn desk(l: &mut Leaf, p: &mut ChildSpawnerCommands, f: impl FnOnce(&mut Leaf, &mut ChildSpawnerCommands)) {
    let size = DESK.size();
    p.spawn((fly(Moves::Desk), spot(DESK.min.x, DESK.min.y, size.x, size.y))).with_children(|p| {
        let node = Node { width: px(size.x), height: px(size.y), padding: UiRect::new(px(38), px(40), px(24), px(20)), ..column(8.0) };
        hide(l, p, node, f);
    });
}
/// Una voce fra cui scegliere: tasto, figura, nome, che cos'è, e a destra ciò che la distingue.
#[allow(clippy::too_many_arguments)]
fn line(l: &mut Leaf, p: &mut ChildSpawnerCommands, k: usize, on: bool, band: Color, icon: Icon, name: &str, sub: &str, end: impl FnOnce(&mut Leaf, &mut ChildSpawnerCommands)) {
    p.spawn(fly(Moves::Line(k))).insert(Node { width: percent(100), height: px(78), flex_shrink: 0.0, ..default() }).with_children(|p| {
        let node = Node { width: percent(100), height: px(76), padding: UiRect::new(px(10), px(14), px(6), px(8)), ..row(9.0) };
        l.hot(p, Act::Choose(k), node, 1.0, if on { 0.85 } else { 0.0 }, |l, p, _| {
            p.spawn((Node { width: px(7), height: px(50), border_radius: BorderRadius::all(px(3)), flex_shrink: 0.0, ..default() }, BackgroundColor(band)));
            l.key(p, &(k + 1).to_string(), 26.0);
            p.spawn(l.kit.icon(icon, 54.0, COAL));
            p.spawn(Node { flex_grow: 1.0, ..column(0.0) }).with_children(|p| {
                p.spawn((l.kit.head(name, 22.0, COAL), TextLayout::no_wrap()));
                p.spawn((l.kit.say(sub, 18.0, SOOT), TextLayout::no_wrap()));
            });
            end(l, p);
        });
    });
}
/// Quanti demoni ci sono: tre facce, piene o vuote.
fn horde(l: &Leaf, p: &mut ChildSpawnerCommands, crowd: u8, size: f32, full: Color, none: Color) {
    p.spawn(row(0.0)).with_children(|p| {
        for i in 0..3 {
            p.spawn(l.kit.icon(Icon::Flayed, size, if i < crowd.max(1) { full } else { none }));
        }
    });
}
/// Una riga di conseguenze: figura, titolo, frase.
fn stake(l: &Leaf, p: &mut ChildSpawnerCommands, icon: Icon, head: &str, say: &str, c: Color) {
    p.spawn(Node { column_gap: px(10), align_items: AlignItems::FlexStart, ..default() }).with_children(|p| {
        p.spawn(l.kit.icon(icon, 40.0, c));
        p.spawn(Node { width: px(322), ..column(0.0) }).with_children(|p| {
            l.head(p, head, 17.0, c);
            l.say(p, say, 20.0, BONE);
        });
    });
}
/// Il bottone grande in fondo al pannello.
fn go(l: &mut Leaf, p: &mut ChildSpawnerCommands, act: Act, s: &str) {
    let at = free(|n| (n.left, n.right, n.bottom) = (px(34), px(36), px(26)));
    p.spawn(at).with_children(|p| {
        let node = Node { width: percent(100), height: px(72), justify_content: JustifyContent::Center, padding: UiRect::bottom(px(6)), ..row(14.0) };
        l.hot(p, act, node, 1.0, 0.62, |l, p, _| {
            p.spawn(l.kit.head(s, 34.0, COAL));
            l.key(p, "ENTER", 26.0);
        });
    });
}
/// Il titolo di ciò che si è scelto: figura grande, nome, dove.
fn heading(l: &mut Leaf, p: &mut ChildSpawnerCommands, icon: Icon, name: &str, place: &str) {
    p.spawn(row(14.0)).with_children(|p| {
        p.spawn(l.kit.icon(icon, 92.0, LAMP));
        p.spawn(column(0.0)).with_children(|p| {
            l.head(p, name, 31.0, BONE);
            l.say(p, place, 21.0, COLD);
        });
    });
}
fn pick(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War, chosen: usize) {
    desk(l, p, |l, p| {
        l.head(p, "WHERE DO WE STRIKE?", 22.0, LAMP);
        for (k, Offer { cell, mission: m }) in w.offers.iter().copied().enumerate() {
            let c = &w.cells[cell];
            let hit = w.seen && w.spots.contains(&cell);
            line(l, p, k, k == chosen, tone(c.land), face(m), m.name(), &format!("The {}", c.name()), |l, p| {
                p.spawn(Node { align_items: AlignItems::FlexEnd, ..column(0.0) }).with_children(|p| {
                    horde(l, p, c.crowd, 24.0, BLOOD, SOOT.with_alpha(0.18));
                    if hit {
                        p.spawn(l.kit.head("BREAKS THEIR MOVE", 12.0, BLOOD));
                    }
                });
            });
        }
        let Some(Offer { cell, mission: m }) = w.offers.get(chosen).copied() else { return };
        let c = &w.cells[cell];
        let hit = w.seen && w.spots.contains(&cell);
        p.spawn((fly(Moves::Detail), Node { margin: UiRect::top(px(10)), ..column(11.0) })).with_children(|p| {
            heading(l, p, face(m), m.name(), &format!("The {}. {}", c.name(), ["Few demons", "Few demons", "Many demons", "Packed with demons"][c.crowd as usize]));
            l.say(p, m.what(), 21.0, BONE);
            stake(l, p, Icon::Check, "IF YOU WIN", m.gain(), GRACE);
            if hit {
                stake(l, p, deed(w.plan), "AND YOU BREAK THEIR MOVE", w.plan.bonus(), LAMP);
            }
            stake(l, p, Icon::Horde, "IF YOU FAIL", "Their move goes through, and they take one of our zones.", ALARM);
            let pay = CROWD_PAY[c.crowd as usize] * if hit && w.plan == Move::Build { BONUS_PAY } else { 1.0 };
            let more = ((pay - 1.0) * 100.0).round() as i32;
            let say = match more {
                0 => "Normal pay".into(),
                n if n > 0 => format!("Pays {n}% more"),
                n => format!("Pays {}% less", -n),
            };
            l.say(p, say, 19.0, COLD);
        });
        go(l, p, Act::Deploy(chosen), "GO");
    });
    seal(l, p, w.offers.get(chosen).map_or(Icon::Wing, |o| face(o.mission)));
    p.spawn(Node { left: px(34), top: px(852), position_type: PositionType::Absolute, ..row(14.0) }).with_children(|p| {
        l.button(p, RETREAT, "GIVE UP", 17.0);
        l.foot(p, &[("ESC", "back to the cathedral")]);
    });
}
/// Il sigillo che si stampa sulla mappa quando si parte: fino ad allora non si vede.
fn seal(l: &mut Leaf, p: &mut ChildSpawnerCommands, icon: Icon) {
    let skin = l.skin(Panel::sign(1.0).lit(1.0));
    let node = Node { position_type: PositionType::Absolute, left: px(SEAL.x - 85.0), top: px(SEAL.y - 85.0), ..middle(170.0, 170.0) };
    p.spawn((fly(Moves::Seal), skin, node, GlobalZIndex(13))).with_children(|p| _ = p.spawn(l.kit.icon(icon, 130.0, COAL)));
}
/// Che cosa stanno per fare i demoni: coperto finché non si spia, e come si fa a spiare.
fn foe(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War, g: &Ledger) {
    p.spawn((fly(Moves::Foe), spot(366.0, 716.0, 730.0, 160.0))).with_children(|p| {
        hide(l, p, Node { width: px(730), height: px(160), padding: UiRect::new(px(16), px(20), px(12), px(14)), ..row(18.0) }, |l, p| {
            p.spawn((fly(Moves::Flip), Node { width: px(104), height: px(130), flex_shrink: 0.0, ..default() })).with_children(|p| {
                let skin = l.skin(Panel::plate(1.0));
                let whole = || Node { position_type: PositionType::Absolute, left: px(0), top: px(0), ..middle(104.0, 130.0) };
                p.spawn((Side(false), skin, whole(), Visibility::Hidden)).with_children(|p| _ = p.spawn(l.kit.icon(Icon::Horde, 78.0, Color::srgb(0.62, 0.10, 0.06))));
                let skin = l.skin(Panel::sign(1.0));
                p.spawn((Side(true), skin, whole(), Visibility::Hidden)).with_children(|p| _ = p.spawn(l.kit.icon(deed(w.plan), 88.0, BLOOD)));
            });
            if w.seen {
                let place = w.spots.iter().map(|k| w.cells[*k].name()).collect::<Vec<_>>().join(" and the ");
                p.spawn(Node { width: px(560), ..column(2.0) }).with_children(|p| {
                    l.head(p, format!("THEIR NEXT MOVE: {}", w.plan.name()), 21.0, ALARM);
                    let what = w.plan.what().trim_end_matches('.');
                    l.say(p, if place.is_empty() { format!("{what}.") } else { format!("{what}: the {place}.") }, 20.0, BONE);
                    l.say(p, format!("Win there and it never happens. {}", w.plan.bonus()), 19.0, GRACE);
                    if let Some(a) = w.ambush {
                        l.say(p, format!("The price: {}.", a.what()), 18.0, LAMP);
                    }
                });
                return;
            }
            if let Some((eye, _)) = l.flow.front.scout {
                p.spawn(Node { width: px(560), ..column(8.0) }).with_children(|p| {
                    l.head(p, if eye { "THE EYE IS OVER THEM" } else { "THE HOURS GO BY" }, 24.0, LAMP);
                    l.say(p, if eye { "Look where it lands: that is where they will strike." } else { "Sooner or later they show themselves. They will be waiting for you." }, 20.0, BONE);
                });
                return;
            }
            p.spawn(Node { width: px(560), ..column(8.0) }).with_children(|p| {
                l.head(p, "THEIR NEXT MOVE IS HIDDEN", 21.0, ALARM);
                l.say(p, "Win right where they are about to strike and you stop them.", 19.0, BONE);
                p.spawn(row(14.0)).with_children(|p| {
                    if g.eyes > 0 {
                        spy(l, p, Act::Eye, "Q", "SEND AN EYE", &format!("{} left", g.eyes));
                    }
                    spy(l, p, Act::Linger, "R", "WASTE TIME", "you get ambushed");
                });
            });
        });
    });
}
fn spy(l: &mut Leaf, p: &mut ChildSpawnerCommands, act: Act, key: &str, s: &str, price: &str) {
    let node = Node { height: px(56), padding: UiRect::new(px(12), px(16), px(4), px(7)), ..row(10.0) };
    l.hot(p, act, node, 1.0, 0.0, |l, p, _| {
        l.key(p, key, 24.0);
        p.spawn(column(0.0)).with_children(|p| {
            p.spawn(l.kit.head(s, 18.0, COAL));
            p.spawn(l.kit.say(price, 16.0, SOOT));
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
    });
}
fn one(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War) {
    let (icon, name, place, what, win, fail) = match w.now {
        Now::Finale(f) => (
            end(f),
            f.name(),
            "The Heart. The last battle",
            f.what(),
            "The Heart dies and the front is yours.",
            if w.last { "The front is lost." } else { "They throw you back from one of the gates." },
        ),
        _ => (Icon::Shield, "Last Stand", "The Landing", "Hold the beacon. It is all we have left.", "You get the beach back, and the war goes on.", "The front is lost."),
    };
    desk(l, p, |l, p| {
        l.head(p, if matches!(w.now, Now::Finale(_)) { "THIS IS IT" } else { "NOWHERE LEFT TO GO" }, 22.0, LAMP);
        p.spawn((fly(Moves::Detail), Node { margin: UiRect::top(px(6)), ..column(12.0) })).with_children(|p| {
            heading(l, p, icon, name, place);
            l.say(p, what, 21.0, BONE);
            stake(l, p, Icon::Check, "IF YOU WIN", win, GRACE);
            stake(l, p, Icon::Horde, "IF YOU FAIL", fail, ALARM);
            // che cosa portano le missioni già fatte
            let all: Vec<Mission> = Mission::ALL.iter().copied().filter(|m| w.did(*m) && !m.help().is_empty()).collect();
            if matches!(w.now, Now::Finale(_)) && !all.is_empty() {
                l.head(p, "WHAT YOU DID COUNTS NOW", 17.0, LAMP);
                for m in all {
                    p.spawn(row(8.0)).with_children(|p| {
                        p.spawn(l.kit.icon(face(m), 32.0, GRACE));
                        p.spawn(Node { width: px(350), ..default() }).with_children(|p| {
                            p.spawn(l.kit.say(format!("{}: {}", m.name(), m.help()), 18.0, BONE));
                        });
                    });
                }
            }
        });
        go(l, p, Act::Deploy(0), "GO");
    });
    seal(l, p, icon);
    p.spawn(spot(34.0, 852.0, 300.0, 40.0)).with_children(|p| l.foot(p, &[("ESC", "back to the cathedral")]));
}
fn start(l: &mut Leaf, p: &mut ChildSpawnerCommands, chosen: usize) {
    title(l, p, "A NEW FRONT");
    p.spawn(Node { width: px(360), left: px(34), top: px(112), position_type: PositionType::Absolute, ..column(4.0) }).with_children(|p| {
        shaded(l, p, "Push from the coast to the Heart, one zone at a time. After every mission, they answer.", 21.0, BONE);
    });
    let kinds = [
        (Color::srgb(0.30, 0.42, 0.16), Icon::Shield, "Easy", "Short. A good squad nearly always wins."),
        (Color::srgb(0.62, 0.42, 0.12), Icon::Wing, "Normal", "A full war. You win more than you lose."),
        (Color::srgb(0.55, 0.07, 0.05), Icon::Horde, "Hard", "The hardest. Good squads win half of these."),
    ];
    desk(l, p, |l, p| {
        l.head(p, "HOW MUCH IS STILL THEIRS?", 22.0, LAMP);
        for (k, b) in BATTLES.iter().enumerate() {
            let (band, icon, how, _) = kinds[k];
            line(l, p, k, k == chosen, band, icon, b.name, how, |l, p| {
                p.spawn(Node { column_gap: px(-8), ..row(0.0) }).with_children(|p| {
                    for _ in 0..b.medals {
                        p.spawn(l.kit.icon(Icon::Medal, 28.0, RUST));
                    }
                });
            });
        }
        let (b, (_, icon, how, odds)) = (&BATTLES[chosen.min(2)], kinds[chosen.min(2)]);
        p.spawn((fly(Moves::Detail), Node { margin: UiRect::top(px(10)), ..column(11.0) })).with_children(|p| {
            heading(l, p, icon, b.name, how);
            l.say(p, b.what, 21.0, BONE);
            l.say(p, odds, 21.0, BONE);
            stake(l, p, Icon::Medal, "IF YOU WIN", &format!("{} medal{}, for the miracles obols cannot buy.", b.medals, if b.medals == 1 { "" } else { "s" }), GRACE);
            stake(l, p, Icon::Bell, "THE CLOCK", &format!("{} missions at most, then the last battle comes anyway.", b.limit()), LAMP);
        });
        go(l, p, Act::Battle(chosen), "BEGIN");
    });
    p.spawn(spot(34.0, 852.0, 300.0, 40.0)).with_children(|p| l.foot(p, &[("ESC", "back to the cathedral")]));
}
fn finished(l: &mut Leaf, p: &mut ChildSpawnerCommands, w: &War) {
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
    p.spawn(spot(34.0, 852.0, 300.0, 40.0)).with_children(|p| l.foot(p, &[("ESC", "back to the cathedral")]));
}
fn tale(l: &mut Leaf, p: &mut ChildSpawnerCommands, b: &Board) {
    // a che punto si è: prima ciò che hai fatto, poi ciò che fanno loro, poi si sceglie di nuovo
    let phase = l.flow.front.phase;
    p.spawn(Node { justify_content: JustifyContent::Center, ..spot(400.0, 26.0, 800.0, 54.0) }).with_children(|p| {
        hide(l, p, Node { padding: UiRect::new(px(24), px(28), px(8), px(12)), ..row(16.0) }, |l, p| {
            for (k, s) in ["YOUR MISSION", "THEIR ANSWER", "YOUR NEXT STRIKE"].into_iter().enumerate() {
                if k > 0 {
                    l.head(p, ">", 18.0, COLD.with_alpha(0.5));
                }
                l.head(p, s, if k == phase { 22.0 } else { 18.0 }, if k == phase { [GRACE, ALARM, LAMP][k] } else { COLD.with_alpha(0.55) });
            }
        });
    });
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
    p.spawn(Node { left: px(1290), top: px(832), position_type: PositionType::Absolute, ..row(12.0) }).with_children(|p| {
        l.button(p, Act::Skip, "NEXT", 24.0);
        l.button(p, Act::Finish, "SKIP ALL", 24.0);
    });
}

// ------------------------------------------------------------------------------ movimento

/// Fa muovere carte, nomi e scritte.
#[allow(clippy::type_complexity)]
pub fn animate(
    flow: Res<Flow>,
    board: Res<Board>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    ui: Res<UiScale>,
    cam: Single<(&Transform, &Projection), With<super::Cam>>,
    mut all: Query<(&Fly, &mut UiTransform, Option<&Children>)>,
    mut sides: Query<(&Side, &mut Visibility)>,
) {
    if flow.sheet != Sheet::Table && !flow.walk {
        return;
    }
    let f = &flow.front;
    let t = f.clock;
    let half = window.size() * 0.5 / ui.0;
    let (pose, fov) = if flow.walk {
        (*cam.0, if let Projection::Perspective(p) = cam.1 { p.fov } else { 1.25 })
    } else {
        board.shot()
    };
    // camminando, chi sta alle spalle o troppo di lato non si scrive
    let seen = |k: usize| {
        let v = pose.rotation.inverse() * (board.point(k) - pose.translation);
        !flow.walk || v.z < -1.0 && v.x.abs() < -v.z * 1.6
    };
    // un punto del tavolo, sul foglio da 1600 per 900
    let project = |k: usize| {
        let v = pose.rotation.inverse() * (board.point(k) - pose.translation);
        vec2(800.0, 450.0) + vec2(v.x, -v.y) / (-v.z).max(0.1) / (fov * 0.5).tan() * half.y
    };
    let over = |u: f32| {
        let v = u - 1.0;
        1.0 + 2.6 * v * v * v + 1.6 * v * v
    };
    for (m, mut to, kids) in &mut all {
        let (mut at, mut turn, mut size) = (Vec2::ZERO, 0.0, Vec2::ONE);
        let mut flip = None;
        match m.what {
            Moves::Desk => {
                // entra da destra, e quando si parte se ne va
                let u = ((t - f.dealt) / 0.42).clamp(0.0, 1.0);
                let out = f.slam.map_or(0.0, |s| ((t - s.2 - 0.12) / 0.4).clamp(0.0, 1.0));
                at = vec2(560.0 * ((1.0 - u).powi(3) + out * out), 0.0);
            }
            Moves::Line(k) => {
                let u = ((t - f.dealt - 0.12 - 0.07 * k as f32) / 0.34).clamp(0.0, 1.0);
                // chi è scelto sporge verso la mappa
                let out = if f.chosen == k { 20.0 * over(((t - f.turned) / 0.22).clamp(0.0, 1.0)) } else { 0.0 };
                at = vec2(300.0 * (1.0 - u).powi(3) - out, 0.0);
            }
            Moves::Detail => {
                let u = ((t - f.turned.max(f.dealt + 0.18)) / 0.22).clamp(0.0, 1.0);
                at = vec2(26.0 * (1.0 - u).powi(3), 0.0);
                size = Vec2::splat(if u <= 0.0 { 0.0 } else { 1.0 });
            }
            Moves::Foe => {
                let e = over(((t - f.dealt - 0.25) / 0.4).clamp(0.0, 1.0));
                let out = f.slam.map_or(0.0, |s| ((t - s.2) / 0.35).clamp(0.0, 1.0));
                at = vec2(0.0, 260.0 * (1.0 - e + out * out));
            }
            Moves::Flip => {
                let u = f.flip.map_or(0.0, |x| ((t - x) / 0.45).clamp(0.0, 1.0));
                flip = Some(u);
                turn = 0.02 * (t * 1.3).sin();
                size *= 1.0 + 0.22 * (u * PI).sin();
            }
            Moves::Pin(n, k) => {
                let e = over(((t - f.dealt - 0.30 - 0.10 * n as f32) / 0.36).clamp(0.0, 1.0));
                let chosen = if flow.walk { f.foot == Some(k) } else { f.chosen == n };
                let big = if chosen { over(((t - f.turned) / 0.22).clamp(0.0, 1.0)) } else if f.over == Some(k) { 0.7 } else { 0.0 };
                let hop = if chosen { 5.0 * (t * 3.4).sin().abs() } else { 0.0 };
                at = project(k) + vec2(0.0, -16.0 - 5.0 * big - hop - 90.0 * (1.0 - e));
                size = Vec2::splat(if f.slam.is_some() || t < f.dealt + 0.3 || !seen(k) { 0.0 } else { 0.82 + 0.26 * big });
            }
            Moves::Spot(p) => {
                let v = pose.rotation.inverse() * (p - pose.translation);
                let ahead = v.z < -0.8 && v.x.abs() < -v.z * 1.7;
                at = vec2(800.0, 450.0) + vec2(v.x, -v.y) / (-v.z).max(0.1) / (fov * 0.5).tan() * half.y;
                size = Vec2::splat(if ahead { (7.0 / -v.z).clamp(0.55, 1.05) } else { 0.0 });
            }
            Moves::Tip(k) => {
                let q = project(k);
                // sotto il nome; in basso si ribalta sopra
                at = vec2(q.x.clamp(150.0, 970.0), if q.y > 540.0 { q.y - 235.0 } else { q.y + 62.0 });
                size = Vec2::splat(if f.slam.is_some() || t < f.dealt + 0.6 { 0.0 } else { 1.0 });
            }
            Moves::Seal => {
                size = Vec2::ZERO;
                if let Some((_, cell, from, _)) = f.slam {
                    // si alza, prende la mira, e va giù di taglio
                    let s = t - from;
                    let up = (s / SLAM.0).clamp(0.0, 1.0);
                    let go = ((s - SLAM.0) / (SLAM.1 - SLAM.0)).clamp(0.0, 1.0);
                    let gone = ((s - SLAM.1 - 0.45) / 0.25).clamp(0.0, 1.0);
                    at = vec2(-60.0 * up, -70.0 * up).lerp(project(cell) - SEAL, go * go);
                    turn = -0.14 * up * (1.0 - go) + go * go * TAU;
                    size = Vec2::splat(up * 1.25f32.lerp(0.55, go * go) * (1.0 - gone));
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
            Moves::Name(k, pinned) => {
                at = project(k) + if pinned { vec2(38.0, -16.0) } else { vec2(0.0, 26.0) };
                let e = ((t - f.dealt - if f.show == Show::Start { 1.6 } else { 0.1 }) / 0.3).clamp(0.0, 1.0) * if f.slam.is_some() || !seen(k) { 0.0 } else { 1.0 };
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
