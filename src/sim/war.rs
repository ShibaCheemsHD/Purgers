//! La guerra: un'operazione a turni sulla mappa del fronte. Chi gioca sceglie una missione su una zona, i demoni
//! rispondono con la mossa che avevano già deciso, e così finché il Cuore non cade o l'ultima linea non cede.
//!
//! Le regole vengono dalla prova cliccabile approvata da Marco (`gdd/guerra/prova.js`). Tutti i numeri stanno qui sotto,
//! in cima al file: si cambiano solo qui. `view/table.rs` mette in scena ciò che `Beat` racconta.
use super::Rng;
use super::quest::{Brief, Goal};
use super::scape::Biome;
use super::shift::Zone;
use bevy::math::{Vec2, vec2};

// ------------------------------------------------------------------------------ numeri

/// Una battaglia che si può scegliere: è la difficoltà del gioco.
pub struct Battle {
    pub name: &'static str,
    pub what: &'static str,
    pub medals: u32,
    /// Zone già prese oltre all'Approdo; -1 vuol dire metà Approdo perso.
    taken: i32,
    /// Strutture in piedi all'inizio, e quanti demoni per zona.
    works: usize,
    crowd: u8,
    /// Zone davanti al Cuore da prendere perché si apra.
    pub need: usize,
    /// Dopo quante missioni i demoni si stancano, e dopo quante si va alla resa dei conti.
    tired: u32,
    limit: u32,
    /// Durezza delle missioni (`quest::RANKS`) e quante volte l'aureola rialza chi è caduto da solo.
    pub rank: u32,
    pub spares: u32,
}
pub const BATTLES: [Battle; 3] = [
    Battle { name: "The Last Push", what: "The front is almost yours. Close it.", medals: 1, taken: 2, works: 1, crowd: 1, need: 1, tired: 0, limit: 5, rank: 2, spares: 3 },
    Battle { name: "The Landing", what: "From the first beachhead to the Heart. Anything can happen.", medals: 2, taken: 0, works: 2, crowd: 2, need: 1, tired: 2, limit: 7, rank: 3, spares: 2 },
    Battle { name: "The Reconquest", what: "They took nearly everything. Take it back, and two of the three gates to the Heart.", medals: 5, taken: -1, works: 4, crowd: 3, need: 2, tired: 2, limit: 8, rank: 4, spares: 1 },
];
/// Colombe: quante se ne possono tenere, con quante si comincia.
pub const EYES: (u32, u32) = (5, 2);
/// Strutture in piedi al massimo, tutte insieme.
const WORKS: usize = 6;
/// Zone per colonna: la prima è l'Approdo, l'ultima il Cuore.
pub const COLUMNS: [usize; 5] = [2, 3, 4, 3, 2];
const GATE: u8 = 3;
const HEART: u8 = 4;
/// Quanto rende in più una zona piena di demoni, e in meno una quasi vuota; e quanto rende rompere un piano.
pub const CROWD_PAY: [f32; 4] = [1.0, 0.85, 1.0, 1.3];
pub const BONUS_PAY: f32 = 2.0;

// ------------------------------------------------------------------------------ parole

macro_rules! kinds {
    ($(#[$m:meta])* $name:ident { $($k:ident),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum $name { $($k),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$k),*];
            fn from(n: u32) -> Option<$name> {
                Self::ALL.get(n as usize).copied()
            }
        }
    };
}
kinds!(
    /// Le missioni che si possono fare su una zona.
    Mission { Raid, Groundwork, Breakthrough, Demolition, Defence, Evacuation, Cleansing }
);
kinds!(
    /// Le mosse dei demoni.
    Move { Push, Assault, Build, Muster, Rest }
);
kinds!(
    /// Le strutture dei demoni: ognuna cambia tutte le missioni finché la sua zona non cade.
    Work { Broodpit, Furnace, Gullet, Taproot, Thorns, Aviary }
);
kinds!(
    /// Le battaglie finali.
    Finale { Mother, Belfry, Ashes, Draft }
);
kinds!(
    /// L'imboscata di chi ha perso tempo a spiare.
    Ambush { Horde, Late, Hunters }
);
/// L'Aviario mette in cielo gli Aquiloni, che aspettano il sì di Marco.
const READY_WORKS: [Work; 5] = [Work::Broodpit, Work::Furnace, Work::Gullet, Work::Taproot, Work::Thorns];
const READY_FINALES: [Finale; 4] = [Finale::Mother, Finale::Belfry, Finale::Ashes, Finale::Draft];

impl Mission {
    pub fn name(self) -> &'static str {
        ["Raid", "Groundwork", "Breakthrough", "Demolition", "Defence", "Evacuation", "Cleansing"][self as usize]
    }
    /// Che cosa si fa.
    pub fn what(self) -> &'static str {
        match self {
            Mission::Raid => "Strike behind the lines, blow up their work, and leave before the zone wakes.",
            Mission::Groundwork => "Plant three charges and clear the road for the troops.",
            Mission::Breakthrough => "Break into the biggest nest and open the line.",
            Mission::Demolition => "Bring down what the demons have built here.",
            Mission::Defence => "Hold the position until the assault breaks.",
            Mission::Evacuation => "Get the captured souls out before the horde arrives.",
            Mission::Cleansing => "Close the last nests in front of the Heart.",
        }
    }
    /// Che cosa cambia sulla mappa.
    pub fn gain(self) -> &'static str {
        match self {
            Mission::Raid => "Their work falls. You do not take the zone.",
            Mission::Groundwork => "The next zone you take brings one more with it.",
            Mission::Breakthrough | Mission::Cleansing => "You take the zone.",
            Mission::Demolition => "You take the zone, and their work falls.",
            Mission::Defence => "Breaks an attack on this zone, or leaves trenches that stop the next one.",
            Mission::Evacuation => "You take the zone back, and one more next to it.",
        }
    }
    /// Che cosa porta alla battaglia finale.
    pub fn help(self) -> &'static str {
        match self {
            Mission::Raid => "the Heart is already bleeding, they cannot last as long",
            Mission::Groundwork => "your sappers left mines, and twice the ammo",
            Mission::Breakthrough => "the breach is open, your station is ready as you land",
            Mission::Demolition => "no reinforcements will reach them",
            Mission::Defence => "trenches cover your back",
            Mission::Evacuation => "the souls you saved are praying for you",
            Mission::Cleansing => "",
        }
    }
}
impl Move {
    pub fn name(self) -> &'static str {
        ["Push", "Assault", "Build", "Muster", "Rest"][self as usize]
    }
    pub fn what(self) -> &'static str {
        match self {
            Move::Push => "They are about to take a zone back.",
            Move::Assault => "They are about to storm two zones at once.",
            Move::Build => "They are about to raise a new work.",
            Move::Muster => "They are massing near the line.",
            Move::Rest => "They are resting.",
        }
    }
    /// Che cosa si guadagna a vincere proprio lì.
    pub fn bonus(self) -> &'static str {
        match self {
            Move::Push | Move::Assault => "You strike back and take a zone nearby.",
            Move::Build => "Nothing gets built, and the stolen parts pay double.",
            Move::Muster => "The horde scatters: few demons in the zones around.",
            Move::Rest => "You catch them asleep and take one more zone.",
        }
    }
}
impl Work {
    pub fn name(self) -> &'static str {
        ["Broodpit", "Furnace", "Gullet", "Taproot", "Thorns", "Aviary"][self as usize]
    }
    pub fn what(self) -> &'static str {
        match self {
            Work::Broodpit => "new throats open around whatever you came for",
            Work::Furnace => "the Flayed shrug off more damage",
            Work::Gullet => "every Flayed can spit",
            Work::Taproot => "filth feeds them everywhere",
            Work::Thorns => "bone thorns bar the roads",
            Work::Aviary => "Kites in the sky",
        }
    }
}
impl Finale {
    pub fn name(self) -> &'static str {
        ["The Mother Nest", "All of Them", "Raze It All", "The First Draft"][self as usize]
    }
    pub fn what(self) -> &'static str {
        match self {
            Finale::Mother => "Carry a charge to the bottom of the biggest nest, then get out while it all comes down.",
            Finale::Belfry => "They throw everything they have left at you. Hold the bell until the choir ends.",
            Finale::Ashes => "The flesh has taken every house. Miracles without waiting: leave nothing standing.",
            Finale::Draft => "The giant is walking towards you.",
        }
    }
    pub fn why(self) -> &'static str {
        match self {
            Finale::Mother => "they have been building more than anything else",
            Finale::Belfry => "they have been attacking without rest",
            Finale::Ashes => "they have dug in",
            Finale::Draft => "you were nearly beaten",
        }
    }
}
impl Ambush {
    pub fn what(self) -> &'static str {
        ["a horde is waiting where you land", "the supply station comes late", "a pack of Hoarders is looking for you"][self as usize]
    }
}

// ------------------------------------------------------------------------------ mappa

/// Il paesaggio di una zona, e il suo nome.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Land {
    Fields,
    Town,
    Woods,
    Flesh,
}
const PLACES: [&str; 12] = [
    "Landing", "Heart", "Mill", "Silos", "Farmyard", "Market", "Aqueduct", "Graveyard", "Crossroads", "Sawmill", "Stone Circle", "Hollow Tree",
];
#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub col: u8,
    pub row: u8,
    pub ours: bool,
    /// Quanti demoni ci sono, 0..3.
    pub crowd: u8,
    pub work: Option<Work>,
    /// Trincee: fermano il primo attacco.
    pub dug: bool,
    pub land: Land,
    name: u8,
}
impl Cell {
    pub fn name(&self) -> &'static str {
        PLACES[self.name as usize]
    }
    /// Il centro della tessera, in lati di esagono, con la mappa centrata sull'origine: x verso il Cuore.
    pub fn at(&self) -> Vec2 {
        let n = COLUMNS[self.col as usize] as f32;
        vec2((self.col as f32 - 2.0) * 1.5, (self.row as f32 - (n - 1.0) * 0.5) * 3f32.sqrt())
    }
    pub fn heart(&self) -> bool {
        self.col == HEART
    }
    /// Il bioma in cui si gioca la missione. Per ora uno solo: come unirli si decide con Marco.
    pub fn biome(&self) -> Biome {
        match self.land {
            Land::Fields => Biome::Fields,
            Land::Town | Land::Flesh => Biome::Town,
            Land::Woods => Biome::Wood,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Offer {
    pub cell: usize,
    pub mission: Mission,
}

/// Un fatto da far vedere sul tavolo, nell'ordine in cui succede.
#[derive(Clone, PartialEq, Debug)]
pub enum Beat {
    /// La carta giocata riesce o no.
    Played { offer: Offer, won: bool },
    /// Una zona passa a noi, o a loro.
    Taken(usize),
    Lost(usize),
    /// Una struttura cade, o cresce.
    Razed(usize, Work),
    Raised(usize, Work),
    /// Trincee scavate; un attacco che ci si rompe contro; cariche pronte.
    Dug(usize),
    Held(usize),
    Primed,
    /// La carta dei demoni si scopre; il loro piano si rompe.
    Revealed(Move),
    Broken(Move, usize),
    /// Si ammassano attorno a una zona, si disperdono, riposano.
    Mustered(Vec<usize>),
    Scattered(Vec<usize>),
    Rested,
    /// Una colomba trovata.
    Eye,
    /// L'ultima linea; la resa dei conti; il Cuore si apre con la sua battaglia.
    Cornered,
    Reckoning,
    Opened(Finale),
    Won(u32),
    /// Il fronte è perso; la riconquista lascia comunque una medaglia.
    Beaten(u32),
}

/// Che cosa si gioca adesso.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Now {
    Choose,
    /// Ultima resistenza: una missione che non si può sbagliare.
    Stand,
    Finale(Finale),
    Over(bool),
}
#[derive(Clone, PartialEq, Debug)]
pub struct War {
    pub battle: usize,
    pub cells: Vec<Cell>,
    /// Missioni già fatte.
    pub turn: u32,
    /// Cariche pronte: la prossima conquista prende una zona in più.
    pub primed: bool,
    /// La mossa dei demoni, su quali zone, e se chi gioca l'ha vista.
    pub plan: Move,
    pub spots: Vec<usize>,
    pub seen: bool,
    pub ambush: Option<Ambush>,
    pub offers: Vec<Offer>,
    pub now: Now,
    /// Fallita questa battaglia finale il fronte è perso.
    pub last: bool,
    /// Missioni riuscite, un bit ciascuna; quante volte i demoni hanno fatto ogni mossa.
    done: u32,
    moves: [u32; 5],
    /// L'ultimo finale giocato: non torna subito.
    stale: Option<Finale>,
    luck: u32,
}

struct Dice(Rng);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        ((self.0.f() * n as f32) as usize).min(n.saturating_sub(1))
    }
    fn hit(&mut self, p: f32) -> bool {
        self.0.f() < p
    }
    fn one<T: Copy>(&mut self, a: &[T]) -> Option<T> {
        (!a.is_empty()).then(|| a[self.below(a.len())])
    }
    fn mix<T>(&mut self, mut a: Vec<T>) -> Vec<T> {
        for i in (1..a.len()).rev() {
            let j = self.below(i + 1);
            a.swap(i, j);
        }
        a
    }
}

impl Battle {
    /// Dopo quante missioni si va alla resa dei conti.
    pub fn limit(&self) -> u32 {
        self.limit
    }
}
impl War {
    /// La missione `pick`, pronta da giocare: la zona, che cosa c'è da fare, e tutto ciò che la guerra ci mette dentro.
    pub fn zone(&self, pick: usize) -> Zone {
        let b = self.rules();
        let cell = match self.now {
            Now::Choose => self.offers.get(pick).map_or(0, |o| o.cell),
            Now::Finale(_) => self.all(|c| c.heart()).first().copied().unwrap_or(0),
            _ => 0,
        };
        let c = &self.cells[cell];
        let goal = match self.now {
            Now::Finale(Finale::Mother) => Goal::Mother,
            Now::Finale(Finale::Belfry) => Goal::Belfry,
            Now::Finale(Finale::Ashes) => Goal::Ashes,
            Now::Finale(Finale::Draft) => Goal::Hunt,
            Now::Stand | Now::Over(_) => Goal::Hold,
            Now::Choose => match self.offers.get(pick).map(|o| o.mission) {
                Some(Mission::Raid) => Goal::Raid,
                Some(Mission::Groundwork) => Goal::Plant,
                Some(Mission::Demolition) => Goal::Raze,
                Some(Mission::Defence) => Goal::Hold,
                Some(Mission::Evacuation) => Goal::Souls,
                Some(Mission::Cleansing) => Goal::Close,
                _ => Goal::Purge,
            },
        };
        let end = matches!(self.now, Now::Finale(_));
        // ogni missione ha la sua pianta, e la stessa missione ha sempre la stessa
        let seed = self.luck % 900_001 + self.turn * 7919 + cell as u32 * 31 + pick as u32;
        let mut z = if goal == Goal::Hunt { Zone::hunt(seed, c.biome()) } else { Zone::of(seed, c.biome()) };
        z.rank = b.rank;
        z.brief = Brief {
            goal,
            spares: b.spares,
            crowd: if end { 1.0 } else { [1.0, 0.8, 1.0, 1.25][c.crowd as usize] },
            works: self.works().fold(0, |a, (_, w)| a | 1 << w as u8),
            ambush: self.ambush,
            helps: if end { self.done as u8 } else { 0 },
            work: c.work,
        };
        z
    }
    pub fn new(battle: usize, seed: u32, stale: Option<Finale>) -> War {
        let b = &BATTLES[battle];
        let mut d = Dice(Rng::new(seed as u64 + 1));
        (0..8).for_each(|_| _ = d.0.f());
        let mut cells: Vec<Cell> = vec![];
        for (col, n) in COLUMNS.into_iter().enumerate() {
            for row in 0..n {
                let col = col as u8;
                cells.push(Cell { col, row: row as u8, ours: col == 0, crowd: 0, work: None, dug: false, land: Land::Fields, name: 0 });
            }
        }
        // campi e boschi ai due lati, il borgo in mezzo: un paesaggio solo
        let mut mid: Vec<usize> = (0..cells.len()).filter(|k| (1..HEART).contains(&cells[*k].col)).collect();
        mid.sort_by(|a, b| cells[*a].at().y.total_cmp(&cells[*b].at().y));
        let flip = d.hit(0.5);
        let mut names = [d.mix(vec![2u8, 3, 4]), d.mix(vec![5u8, 6, 7, 8]), d.mix(vec![9u8, 10, 11])];
        for (i, k) in mid.into_iter().enumerate() {
            let side = if i < 3 { 0 } else if i < 7 { 1 } else { 2 };
            let side = if flip { 2 - side } else { side };
            cells[k].land = [Land::Fields, Land::Town, Land::Woods][side];
            cells[k].name = names[side].pop().unwrap_or(4);
        }
        cells.iter_mut().filter(|c| c.heart()).for_each(|c| (c.land, c.name) = (Land::Flesh, 1));
        if b.taken < 0 {
            let k = d.below(COLUMNS[0]);
            cells[k].ours = false;
        }
        let first: Vec<usize> = (0..cells.len()).filter(|k| cells[*k].col == 1).collect();
        d.mix(first).into_iter().take(b.taken.max(0) as usize).for_each(|k| cells[k].ours = true);
        for c in &mut cells {
            c.crowd = if c.ours {
                0
            } else if c.heart() {
                3
            } else {
                (b.crowd - d.hit(0.4) as u8).max(1)
            };
        }
        let free: Vec<usize> = (0..cells.len()).filter(|k| !cells[*k].ours && (1..HEART).contains(&cells[*k].col)).collect();
        for (k, w) in d.mix(free).into_iter().zip(d.mix(READY_WORKS.to_vec())).take(b.works) {
            cells[k].work = Some(w);
        }
        let plan = d.one(&[Move::Push, Move::Build, Move::Muster, Move::Push, Move::Assault]).unwrap();
        let mut w = War {
            battle,
            cells,
            turn: 0,
            primed: false,
            plan,
            spots: vec![],
            seen: false,
            ambush: None,
            offers: vec![],
            now: Now::Choose,
            last: false,
            done: 0,
            moves: [0; 5],
            stale,
            luck: seed,
        };
        w.aim(&mut d);
        w.offer(&mut d);
        w
    }
    pub fn rules(&self) -> &'static Battle {
        &BATTLES[self.battle]
    }
    /// Sorte nuova a ogni mossa, ma sempre la stessa per la stessa partita: riaprire il gioco non la cambia.
    fn dice(&mut self) -> Dice {
        self.luck = self.luck.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut d = Dice(Rng::new((self.luck >> 3) as u64 + 1));
        (0..8).for_each(|_| _ = d.0.f());
        d
    }
    pub fn near(&self, k: usize) -> impl Iterator<Item = usize> + '_ {
        let at = self.cells[k].at();
        (0..self.cells.len()).filter(move |j| *j != k && self.cells[*j].at().distance(at) < 1.9)
    }
    fn all(&self, f: impl Fn(&Cell) -> bool) -> Vec<usize> {
        (0..self.cells.len()).filter(|k| f(&self.cells[*k])).collect()
    }
    /// Sta sulla linea del fronte.
    pub fn edge(&self, k: usize) -> bool {
        self.near(k).any(|j| self.cells[j].ours != self.cells[k].ours)
    }
    fn open(&self) -> Vec<usize> {
        (0..self.cells.len()).filter(|k| !self.cells[*k].ours && !self.cells[*k].heart() && self.edge(*k)).collect()
    }
    fn wall(&self) -> Vec<usize> {
        (0..self.cells.len()).filter(|k| self.cells[*k].ours && self.edge(*k)).collect()
    }
    /// Le strutture in piedi: valgono in ogni missione.
    pub fn works(&self) -> impl Iterator<Item = (usize, Work)> + '_ {
        self.cells.iter().enumerate().filter(|(_, c)| !c.ours).filter_map(|(k, c)| Some((k, c.work?)))
    }
    pub fn gates(&self) -> usize {
        self.cells.iter().filter(|c| c.col == GATE && c.ours).count()
    }
    pub fn did(&self, m: Mission) -> bool {
        self.done & 1 << m as u32 != 0
    }
    /// Che missione tocca su una zona dei demoni.
    fn kind(&self, k: usize, d: &mut Dice) -> Mission {
        let c = &self.cells[k];
        match c.col {
            _ if c.work.is_some() => Mission::Demolition,
            0 => Mission::Evacuation,
            GATE => Mission::Cleansing,
            _ if self.primed || d.hit(0.75) => Mission::Breakthrough,
            _ => Mission::Groundwork,
        }
    }
    /// Le tre missioni fra cui scegliere.
    fn offer(&mut self, d: &mut Dice) {
        let open = d.mix(self.open());
        let ahead = open.iter().copied().max_by_key(|k| self.cells[*k].col);
        let built = open.iter().copied().find(|k| self.cells[*k].work.is_some());
        let mut list: Vec<usize> = vec![];
        for k in ahead.into_iter().chain(built).chain(open.iter().copied()) {
            if !list.contains(&k) {
                list.push(k);
            }
        }
        let wall = self.wall();
        let threat = self.seen && matches!(self.plan, Move::Push | Move::Assault);
        let hold = !wall.is_empty() && (threat || d.hit(0.6));
        let mut out: Vec<Offer> = vec![];
        for cell in list.into_iter().take(if hold { 2 } else { 3 }) {
            let mut mission = self.kind(cell, d);
            // mai due carte uguali, finché c'è altro da fare
            let used = |m: Mission| out.iter().any(|o| o.mission == m);
            if mission == Mission::Breakthrough && used(mission) {
                mission = if !used(Mission::Evacuation) && d.hit(0.6) { Mission::Evacuation } else { Mission::Groundwork };
                if used(mission) {
                    mission = Mission::Breakthrough;
                }
            }
            out.push(Offer { cell, mission });
        }
        if (hold || out.len() < 3)
            && let Some(cell) = d.one(&wall)
        {
            out.push(Offer { cell, mission: Mission::Defence });
        }
        if out.len() < 3
            && let Some(cell) = open.iter().copied().find(|k| out.iter().all(|o| o.cell != *k))
        {
            out.push(Offer { cell, mission: Mission::Groundwork });
        }
        if out.iter().filter(|o| o.mission == Mission::Groundwork).count() > 1 {
            out.iter_mut().find(|o| o.mission == Mission::Groundwork).unwrap().mission = Mission::Breakthrough;
        }
        // l'incursione: l'unica che raggiunge le strutture lontane dalla linea
        let far = self.all(|c| !c.ours && c.work.is_some()).into_iter().filter(|k| !self.edge(*k)).collect::<Vec<_>>();
        if d.hit(0.55)
            && let Some(cell) = d.one(&far)
        {
            let raid = Offer { cell, mission: Mission::Raid };
            match out.iter().position(|o| matches!(o.mission, Mission::Defence | Mission::Groundwork)) {
                Some(k) => out[k] = raid,
                None if out.len() > 2 => out[2] = raid,
                None => out.push(raid),
            }
        }
        self.offers = out;
    }
    /// Dove colpiranno. Quello che si vede spiando è quello che succede.
    fn aim(&mut self, d: &mut Dice) {
        if self.turn > self.rules().tired {
            match self.plan {
                Move::Assault => self.plan = Move::Push,
                Move::Push if d.hit(0.5) => self.plan = Move::Rest,
                _ => {}
            }
        }
        let open = self.open();
        let free: Vec<usize> = open.iter().copied().filter(|k| self.cells[*k].work.is_none() && self.cells[*k].col > 0).collect();
        let spare = READY_WORKS.iter().any(|w| self.cells.iter().all(|c| c.work != Some(*w)));
        if self.plan == Move::Build && (free.is_empty() || !spare || self.works().count() >= WORKS) {
            self.plan = Move::Muster;
        }
        // di solito colpiscono dove siamo più avanti
        let mut wall: Vec<(f32, usize)> = self.wall().into_iter().map(|k| (self.cells[k].col as f32 + (d.0.f() - 0.5) * 2.2, k)).collect();
        wall.sort_by(|a, b| b.0.total_cmp(&a.0));
        let many = match self.plan {
            Move::Push => 1,
            Move::Assault => 2,
            _ => 0,
        };
        self.spots = match self.plan {
            Move::Push | Move::Assault => wall.into_iter().take(many).map(|w| w.1).collect(),
            Move::Build => d.one(&free).into_iter().collect(),
            _ => d.one(&open).into_iter().collect(),
        };
    }
    /// Scopre la mossa dei demoni: con una colomba, o perdendo tempo, e allora ci si trova un'imboscata.
    pub fn spy(&mut self, eye: bool) {
        if self.seen || self.now != Now::Choose {
            return;
        }
        let mut d = self.dice();
        self.seen = true;
        if !eye {
            self.ambush = d.one(Ambush::ALL);
        }
        let Some(spot) = self.spots.first().copied() else { return };
        let bold = |m| if m == Mission::Groundwork { Mission::Breakthrough } else { m };
        // una delle missioni è sempre lì
        if let Some(o) = self.offers.iter_mut().find(|o| self.spots.contains(&o.cell)) {
            o.mission = bold(o.mission);
            return;
        }
        let mission = if self.cells[spot].ours { Mission::Defence } else { bold(self.kind(spot, &mut d)) };
        let new = Offer { cell: spot, mission };
        match self.offers.get_mut(2) {
            Some(o) => *o = new,
            None => self.offers.push(new),
        }
    }
    fn take(&mut self, k: usize, out: &mut Vec<Beat>) {
        let c = &mut self.cells[k];
        (c.ours, c.crowd) = (true, 0);
        if let Some(w) = c.work.take() {
            out.push(Beat::Razed(k, w));
        }
        out.push(Beat::Taken(k));
    }
    /// Una zona accanto a `k` che si può prendere in più: mai una davanti al Cuore, mai una con una struttura.
    fn extra(&self, k: usize, d: &mut Dice) -> Option<usize> {
        let all: Vec<usize> = self.near(k).filter(|j| !self.cells[*j].ours && self.cells[*j].col < GATE && self.cells[*j].work.is_none()).collect();
        let far = all.iter().map(|j| self.cells[*j].col).max()?;
        d.one(&all.into_iter().filter(|j| self.cells[*j].col == far).collect::<Vec<_>>())
    }
    /// Una zona sotto attacco: le trincee la salvano una volta.
    fn fall(&mut self, k: usize, out: &mut Vec<Beat>) {
        let c = &mut self.cells[k];
        if std::mem::take(&mut c.dug) {
            out.push(Beat::Held(k));
        } else {
            (c.ours, c.crowd) = (false, 3);
            out.push(Beat::Lost(k));
        }
    }
    /// Una missione è finita. `pick` è la carta giocata, `doves` le colombe trovate. Racconta che cosa succede.
    pub fn play(&mut self, pick: usize, won: bool, eyes: u32) -> Vec<Beat> {
        let mut d = self.dice();
        let mut out = vec![];
        self.turn += 1;
        match self.now {
            Now::Over(_) => return out,
            Now::Finale(_) if won => {
                self.now = Now::Over(true);
                for c in &mut self.cells {
                    (c.ours, c.crowd, c.work) = (true, 0, None);
                }
                out.push(Beat::Won(self.rules().medals));
                return out;
            }
            Now::Finale(_) if self.last => return self.beaten(out),
            Now::Finale(_) => {
                // il Cuore resiste e li ricaccia da una delle zone davanti
                if let Some(k) = self.all(|c| c.ours && c.col == GATE).first().copied() {
                    self.cells[k].dug = false;
                    self.fall(k, &mut out);
                }
                self.now = Now::Choose;
                self.react(None, &mut d);
                return self.next(out, d);
            }
            Now::Stand if !won => return self.beaten(out),
            Now::Stand => {
                for k in 0..COLUMNS[0] {
                    self.take(k, &mut out);
                }
                self.now = Now::Choose;
                self.react(Some(Mission::Evacuation), &mut d);
                return self.next(out, d);
            }
            Now::Choose => {}
        }
        let Some(offer) = self.offers.get(pick).copied() else { return out };
        let Offer { cell, mission } = offer;
        out.push(Beat::Played { offer, won });
        if won {
            self.done |= 1 << mission as u32;
            match mission {
                Mission::Groundwork => {
                    self.primed = true;
                    out.push(Beat::Primed);
                }
                Mission::Raid => {
                    if let Some(w) = self.cells[cell].work.take() {
                        out.push(Beat::Razed(cell, w));
                    }
                    self.cells[cell].crowd = 1;
                }
                Mission::Defence => {}
                _ => {
                    self.take(cell, &mut out);
                    let more = (mission == Mission::Evacuation) as usize + std::mem::take(&mut self.primed) as usize;
                    for _ in 0..more {
                        if let Some(k) = self.extra(cell, &mut d) {
                            self.take(k, &mut out);
                        }
                    }
                }
            }
        }
        if self.gates() >= self.rules().need {
            self.finale(&mut out, &mut d);
            return out;
        }
        // tocca a loro
        self.moves[self.plan as usize] += 1;
        let (plan, spots) = (self.plan, self.spots.clone());
        if won && spots.contains(&cell) {
            out.push(Beat::Broken(plan, cell));
            match plan {
                Move::Push | Move::Assault | Move::Rest => {
                    if let Some(k) = self.extra(cell, &mut d) {
                        self.take(k, &mut out);
                    }
                }
                Move::Muster => {
                    let open = self.open();
                    open.iter().for_each(|k| self.cells[*k].crowd = 1);
                    out.push(Beat::Scattered(open));
                }
                Move::Build => {}
            }
        } else {
            if won && mission == Mission::Defence {
                self.cells[cell].dug = true;
                out.push(Beat::Dug(cell));
            }
            out.push(Beat::Revealed(plan));
            self.strike(plan, &spots, won, &mut out, &mut d);
        }
        for _ in 0..eyes {
            out.push(Beat::Eye);
        }
        self.react(won.then_some(mission), &mut d);
        self.next(out, d)
    }
    fn strike(&mut self, plan: Move, spots: &[usize], won: bool, out: &mut Vec<Beat>, d: &mut Dice) {
        match plan {
            Move::Build => {
                if let Some(k) = spots.iter().copied().find(|k| !self.cells[*k].ours) {
                    let left: Vec<Work> = READY_WORKS.into_iter().filter(|w| self.cells.iter().all(|c| c.work != Some(*w))).collect();
                    if let Some(w) = d.one(&left) {
                        self.cells[k].work = Some(w);
                        out.push(Beat::Raised(k, w));
                    }
                }
            }
            Move::Muster => {
                if let Some(k) = spots.first().copied() {
                    let all: Vec<usize> = std::iter::once(k).chain(self.near(k)).filter(|j| !self.cells[*j].ours).collect();
                    all.iter().for_each(|j| self.cells[*j].crowd = 3);
                    out.push(Beat::Mustered(all));
                }
            }
            Move::Rest => {
                self.cells.iter_mut().filter(|c| !c.ours && !c.heart()).for_each(|c| c.crowd = 1);
                out.push(Beat::Rested);
            }
            Move::Push | Move::Assault => {
                for k in spots {
                    if self.cells[*k].ours {
                        self.fall(*k, out);
                    }
                }
                return;
            }
        }
        // chi fallisce arretra comunque
        if !won {
            let wall = self.wall();
            let far = wall.iter().copied().max_by_key(|k| self.cells[*k].col);
            let k = if d.hit(0.7) { far } else { d.one(&wall) };
            if let Some(k) = k {
                self.fall(k, out);
            }
        }
    }
    /// I demoni reagiscono a com'è andata: la prossima mossa, che non si vede.
    fn react(&mut self, after: Option<Mission>, d: &mut Dice) {
        use Move::*;
        let from: &[Move] = match after {
            None => &[Assault, Push, Build],
            Some(Mission::Raid) => &[Muster, Rest, Push],
            Some(Mission::Groundwork) => &[Push, Push, Assault],
            Some(Mission::Breakthrough) => &[Assault, Push, Muster],
            Some(Mission::Demolition) => &[Build, Build, Rest, Push],
            Some(Mission::Defence) => &[Build, Muster],
            Some(Mission::Evacuation) => &[Push, Rest, Build],
            Some(Mission::Cleansing) => &[Push, Muster],
        };
        self.plan = d.one(from).unwrap();
        (self.seen, self.ambush) = (false, None);
    }
    fn next(&mut self, mut out: Vec<Beat>, mut d: Dice) -> Vec<Beat> {
        if self.cells.iter().all(|c| !c.ours) {
            self.now = Now::Stand;
            (self.offers, self.spots) = (vec![], vec![]);
            out.push(Beat::Cornered);
        } else if self.turn >= self.rules().limit {
            self.last = true;
            out.push(Beat::Reckoning);
            self.finale(&mut out, &mut d);
        } else {
            self.aim(&mut d);
            self.offer(&mut d);
        }
        out
    }
    fn finale(&mut self, out: &mut Vec<Beat>, d: &mut Dice) {
        let m = self.moves.map(|n| n as f32);
        let weight = |f: Finale| match f {
            Finale::Mother => 2.0 * m[Move::Build as usize],
            Finale::Belfry => m[Move::Push as usize] + 2.0 * m[Move::Assault as usize],
            Finale::Ashes => 1.5 + m[Move::Muster as usize],
            Finale::Draft => if self.battle == 2 { 3.0 } else { 1.0 },
        };
        let list: Vec<Finale> = READY_FINALES.into_iter().filter(|f| Some(*f) != self.stale).collect();
        let f = d.mix(list).into_iter().max_by(|a, b| weight(*a).total_cmp(&weight(*b))).unwrap();
        (self.now, self.stale) = (Now::Finale(f), Some(f));
        (self.offers, self.spots, self.seen, self.ambush) = (vec![], vec![], false, None);
        out.push(Beat::Opened(f));
    }
    fn beaten(&mut self, mut out: Vec<Beat>) -> Vec<Beat> {
        self.now = Now::Over(false);
        for k in self.all(|c| c.ours) {
            self.cells[k].dug = false;
            self.fall(k, &mut out);
        }
        out.push(Beat::Beaten((self.battle == 2) as u32));
        out
    }
    pub fn stale(&self) -> Option<Finale> {
        self.stale
    }

    // ------------------------------------------------------------------------ salvataggio

    pub fn save(&self) -> String {
        let (now, f) = match self.now {
            Now::Choose => (0, 0),
            Now::Stand => (1, 0),
            Now::Finale(f) => (2, f as u32),
            Now::Over(w) => (3, w as u32),
        };
        let some = |v: Option<u32>| v.map_or(0, |n| n + 1);
        let mut n = vec![1, self.battle as u32, self.turn, self.primed as u32, self.plan as u32, self.seen as u32];
        n.extend([some(self.ambush.map(|a| a as u32)), now, f, self.last as u32, self.done, some(self.stale.map(|f| f as u32)), self.luck]);
        n.extend(self.moves);
        n.push(self.spots.len() as u32);
        n.extend(self.spots.iter().map(|k| *k as u32));
        n.push(self.offers.len() as u32);
        n.extend(self.offers.iter().flat_map(|o| [o.cell as u32, o.mission as u32]));
        for c in &self.cells {
            n.extend([c.ours as u32, c.crowd as u32, some(c.work.map(|w| w as u32)), c.dug as u32, c.land as u32, c.name as u32]);
        }
        n.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" ")
    }
    /// Un salvataggio storpiato non è una guerra: si ricomincia.
    pub fn load(text: &str) -> Option<War> {
        let all: Vec<u32> = text.split_whitespace().map(|s| s.parse().ok()).collect::<Option<_>>()?;
        let mut it = all.into_iter();
        let mut n = || it.next();
        if n()? != 1 {
            return None;
        }
        let battle = n()? as usize;
        BATTLES.get(battle)?;
        let mut w = War::new(battle, 1, None);
        let size = w.cells.len();
        let cell = |v: u32| (v < size as u32).then_some(v as usize);
        (w.turn, w.primed, w.plan, w.seen) = (n()?, n()? > 0, Move::from(n()?)?, n()? > 0);
        w.ambush = n()?.checked_sub(1).and_then(Ambush::from);
        let (now, f) = (n()?, n()?);
        w.now = match now {
            0 => Now::Choose,
            1 => Now::Stand,
            2 => Now::Finale(Finale::from(f)?),
            _ => Now::Over(f > 0),
        };
        (w.last, w.done) = (n()? > 0, n()?);
        w.stale = n()?.checked_sub(1).and_then(Finale::from);
        w.luck = n()?;
        for m in &mut w.moves {
            *m = n()?;
        }
        w.spots = (0..n()?.min(9)).map(|_| cell(n()?)).collect::<Option<_>>()?;
        w.offers = (0..n()?.min(3)).map(|_| Some(Offer { cell: cell(n()?)?, mission: Mission::from(n()?)? })).collect::<Option<_>>()?;
        for c in &mut w.cells {
            (c.ours, c.crowd) = (n()? > 0, n()?.min(3) as u8);
            c.work = n()?.checked_sub(1).and_then(Work::from);
            c.dug = n()? > 0;
            c.land = *[Land::Fields, Land::Town, Land::Woods, Land::Flesh].get(n()? as usize)?;
            c.name = n()?.min(PLACES.len() as u32 - 1) as u8;
        }
        (w.now != Now::Choose || !w.offers.is_empty()).then_some(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gioca un'operazione intera vincendo con probabilità `p`; sceglie come farebbe una persona attenta.
    fn run(battle: usize, seed: u32, p: f32, check: bool) -> (bool, u32) {
        let mut w = War::new(battle, seed, None);
        let mut r = Rng::new(seed as u64 * 7 + 3);
        (0..8).for_each(|_| _ = r.f());
        loop {
            if check {
                assert_eq!(War::load(&w.save()).as_ref(), Some(&w), "il salvataggio perde qualcosa");
                if w.now == Now::Choose {
                    assert_eq!(w.offers.len(), 3, "{battle} {seed}: {:?}", w.offers);
                    assert!((0..3).all(|a| (0..a).all(|b| w.offers[a] != w.offers[b])), "{:?}", w.offers);
                }
                assert!(w.turn < 14);
            }
            if r.f() < 0.4 {
                w.spy(r.f() < 0.5);
                assert!(!check || w.now != Now::Choose || w.spots.is_empty() || w.offers.iter().any(|o| w.spots.contains(&o.cell)));
            }
            let value = |o: &Offer| {
                let c = &w.cells[o.cell];
                let hit = (w.seen && w.spots.contains(&o.cell)) as u32 * 3;
                hit + match o.mission {
                    Mission::Cleansing => 6,
                    Mission::Demolition => 4 + c.col as u32,
                    Mission::Breakthrough | Mission::Evacuation => 3 + c.col as u32,
                    _ => 1,
                }
            };
            let pick = (0..w.offers.len()).max_by_key(|k| value(&w.offers[*k])).unwrap_or(0);
            let beats = w.play(pick, r.f() < p, 0);
            assert!(!beats.is_empty());
            if let Now::Over(won) = w.now {
                return (won, w.turn);
            }
        }
    }
    #[test]
    fn la_guerra_finisce_sempre() {
        for battle in 0..3 {
            for seed in 0..400 {
                run(battle, seed * 977 + 5, 0.1 + 0.2 * (seed % 5) as f32, true);
            }
        }
    }
    /// L'obiettivo di Marco: una squadra brava vince metà delle riconquiste, 7-8 volte su 10 dall'inizio, 9 su 10 la più facile.
    #[test]
    fn la_guerra_e_dura_quanto_deve() {
        let rate = |b: usize, p: f32| {
            let all: Vec<_> = (0..3000).map(|s| run(b, s * 131 + 9, p, false)).collect();
            let won = all.iter().filter(|r| r.0).count() as f32 / all.len() as f32;
            let long = all.iter().map(|r| r.1).sum::<u32>() as f32 / all.len() as f32;
            println!("GUERRA {} con {p}: vinte {won:.2}, missioni {long:.1}", BATTLES[b].name);
            won
        };
        for p in [0.5, 0.6, 0.7, 0.8] {
            (0..3).for_each(|b| _ = rate(b, p));
        }
        assert!((0.35..0.65).contains(&rate(2, 0.6)));
        assert!((0.62..0.86).contains(&rate(1, 0.65)));
        assert!(rate(0, 0.7) > 0.75);
    }
    #[test]
    fn un_salvataggio_rotto_non_fa_danni() {
        let good = War::new(1, 9, None).save();
        assert!(War::load(&good).is_some());
        assert!(["", "1", "ciao", "2 0 0", &good[..good.len() / 2], "1 9 0 0"].iter().all(|s| War::load(s).is_none()));
    }
}
