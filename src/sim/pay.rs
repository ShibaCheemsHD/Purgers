//! La paga: quanto rende un turno, che cosa ci si compra al deposito, e ciò che resta tra una partita e l'altra.
use super::arms::Kit;
use super::deck::{CARDS, Deck, Wonder};
use super::plus::Gifts;
use super::quest;
use super::Arm;
use super::war::{EYES, Finale, War};

/// Quanto rendono, prima del livello: l'obiettivo, ogni altro nido, la Macina, un rigattiere, dieci uccisi.
const GOAL: u32 = 100;
const NEST: u32 = 45;
const MACINA: u32 = 40;
const JUNK: u32 = 4;
const TEN: u32 = 2;
/// Oltre questi le uccisioni non pagano più: restare a macinare pulci non deve convenire.
const MOST: u32 = 60;

/// Una modifica per un'arma. Se ne monta una per arma.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Mod {
    Pressure,
    Reserve,
    Bore,
    Shells,
    Teeth,
    Haft,
}
pub struct Part {
    pub part: Mod,
    pub arm: Arm,
    pub name: &'static str,
    pub what: &'static str,
    key: &'static str,
    pub price: u32,
}
pub const PARTS: [Part; 6] = [
    Part { part: Mod::Pressure, arm: Arm::Boiler, name: "Hot Valve", what: "Pressure climbs 60% faster", key: "valve", price: 140 },
    Part { part: Mod::Reserve, arm: Arm::Boiler, name: "Twin Tanks", what: "Half again as much spare ammo", key: "tanks", price: 110 },
    Part { part: Mod::Bore, arm: Arm::Punch, name: "Wide Bore", what: "The corridor it opens is 40% wider", key: "bore", price: 160 },
    Part { part: Mod::Shells, arm: Arm::Punch, name: "Shell Belt", what: "Half again as many spare shells", key: "belt", price: 110 },
    Part { part: Mod::Teeth, arm: Arm::Scraper, name: "Saw Teeth", what: "Light swings cut 50% deeper", key: "teeth", price: 140 },
    Part { part: Mod::Haft, arm: Arm::Scraper, name: "Light Haft", what: "Shovel and smash cost half the breath", key: "haft", price: 110 },
];
/// Le modifiche montate, un bit per ognuna.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Mods(pub u8);
impl Mods {
    pub fn has(self, m: Mod) -> bool {
        self.0 & 1 << m as u8 != 0
    }
    /// La monta togliendo l'altra della stessa arma; se c'era già la toglie.
    pub fn fit(&mut self, m: Mod) {
        let had = self.has(m);
        let arm = PARTS[m as usize].arm;
        PARTS.iter().filter(|p| p.arm == arm).for_each(|p| self.0 &= !(1 << p.part as u8));
        if !had {
            self.0 |= 1 << m as u8;
        }
    }
}
impl Kit {
    /// Una dotazione piena, con le sue modifiche.
    pub fn with(mods: Mods) -> Kit {
        let mut k = Kit::default();
        k.mods = mods;
        (k.spare_tank, k.spare_drum) = k.most();
        k
    }
}

/// Ciò che un turno ha fruttato, voce per voce.
#[derive(Clone, Default, Debug)]
pub struct Bill {
    pub lines: Vec<(String, u32)>,
    pub total: u32,
}
/// Il conto di un turno: `won` se l'obiettivo è fatto, `nests` quelli ripuliti in più.
pub fn bill(won: bool, nests: usize, macina: bool, junk: usize, kills: usize, rank: u32) -> Bill {
    let mut lines = vec![];
    let mut put = |s: String, n: u32| {
        if n > 0 {
            lines.push((s, n));
        }
    };
    put("Objective".into(), GOAL * won as u32);
    put(if nests == 1 { "1 extra nest".into() } else { format!("{nests} extra nests") }, NEST * nests as u32);
    put("The Grinder".into(), MACINA * macina as u32);
    put("Kills".into(), (JUNK * junk as u32 + TEN * (kills as u32 / 10)).min(MOST));
    let sum: u32 = lines.iter().map(|l| l.1).sum();
    let total = (sum as f32 * quest::worth(rank)).round() as u32;
    Bill { lines, total }
}

/// Miracoli con cui si comincia.
const FIRST: [Wonder; 7] = [Wonder::Hand, Wonder::Pillar, Wonder::Ray, Wonder::Circle, Wonder::Wall, Wonder::Rush, Wonder::Dive];

pub fn price(w: Wonder) -> u32 {
    // i più grossi costano di più, a cifre tonde
    ((50.0 + w.card().cost * 2.2) / 10.0).round() as u32 * 10
}

/// Quante medaglie costa: i miracoli più grossi non si comprano con gli oboli, si vincono in guerra.
pub fn medals(w: Wonder) -> u32 {
    match w.card().cost {
        _ if FIRST.contains(&w) => 0,
        c if c >= 45.0 => 2,
        c if c >= 30.0 => 1,
        _ => 0,
    }
}

/// Ciò che resta: paga da spendere, miracoli e modifiche comprati, la guerra in corso, quanto si è fatto.
#[derive(Clone, PartialEq, Debug)]
pub struct Ledger {
    pub bank: u32,
    owned: u32,
    parts: u8,
    pub mods: Mods,
    /// Le tre armi che si porta in missione.
    pub load: [Arm; 4],
    /// Medaglie da spendere e colombe da mandare.
    pub medals: u32,
    pub eyes: u32,
    /// L'operazione in corso, e l'ultima battaglia finale giocata.
    pub war: Option<War>,
    pub stale: Option<Finale>,
    /// I miracoli trasformati in questa operazione.
    pub gifts: Gifts,
    pub shifts: u32,
    /// Quanti fronti si sono vinti.
    pub wins: u32,
}
impl Default for Ledger {
    fn default() -> Ledger {
        let owned = FIRST.iter().fold(0, |a, w| a | 1 << *w as u32);
        Ledger { bank: 0, owned, parts: 0, mods: Mods::default(), load: Arm::KIT, medals: 0, eyes: EYES.1, war: None, stale: None, gifts: Gifts::default(), shifts: 0, wins: 0 }
    }
}
impl Ledger {
    pub fn owns(&self, w: Wonder) -> bool {
        self.owned & 1 << w as u32 != 0
    }
    pub fn has(&self, m: Mod) -> bool {
        self.parts & 1 << m as u8 != 0
    }
    fn spend(&mut self, n: u32) -> bool {
        let ok = self.bank >= n;
        if ok {
            self.bank -= n;
        }
        ok
    }
    pub fn buy(&mut self, w: Wonder) -> bool {
        let n = medals(w);
        let ok = !self.owns(w) && if n > 0 { self.medals >= n } else { self.spend(price(w)) };
        if ok {
            self.medals -= n;
            self.owned |= 1 << w as u32;
        }
        ok
    }
    /// Compra una modifica e la monta; se c'è già, la monta o la smonta. Falso se non bastano i soldi.
    pub fn take(&mut self, m: Mod) -> bool {
        if !self.has(m) {
            if !self.spend(PARTS[m as usize].price) {
                return false;
            }
            self.parts |= 1 << m as u8;
        }
        self.mods.fit(m);
        true
    }
    /// Un mazzo con dentro solo ciò che si possiede.
    pub fn allow(&self, mut d: Deck) -> Deck {
        for k in 0..d.0.len() {
            if !self.owns(d.0[k])
                && let Some(w) = FIRST.into_iter().find(|w| d.seat(*w).is_none())
            {
                d.0[k] = w;
            }
        }
        d
    }
    pub fn save(&self) -> String {
        let owned: Vec<_> = CARDS.iter().filter(|c| self.owns(c.wonder)).map(|c| c.key()).collect();
        let keys = |f: &dyn Fn(Mod) -> bool| PARTS.iter().filter(|p| f(p.part)).map(|p| p.key).collect::<Vec<_>>().join(" ");
        format!(
            "bank = {}\nmiracles = {}\nparts = {}\nfitted = {}\nweapons = {}\nmedals = {}\ndoves = {}\nshifts = {}\nwins = {}\nlast = {}\ngifts = {}\nwar = {}\n",
            self.bank,
            owned.join(" "),
            keys(&|m| self.has(m)),
            keys(&|m| self.mods.has(m)),
            Arm::write(self.load),
            self.medals,
            self.eyes,
            self.shifts,
            self.wins,
            self.stale.map_or(0, |f| f as u32 + 1),
            self.gifts.save(),
            self.war.as_ref().map_or(String::new(), |w| w.save())
        )
    }
    pub fn load(text: &str) -> Ledger {
        let mut l = Ledger::default();
        for (k, v) in text.lines().filter_map(|s| s.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            let n = v.parse::<u32>().ok();
            match k {
                "bank" => l.bank = n.unwrap_or(0),
                "miracles" => CARDS.iter().filter(|c| v.split_whitespace().any(|w| w == c.key())).for_each(|c| l.owned |= 1 << c.wonder as u32),
                "parts" => PARTS.iter().filter(|p| v.split_whitespace().any(|w| w == p.key)).for_each(|p| l.parts |= 1 << p.part as u8),
                "fitted" => {
                    for p in PARTS.iter().filter(|p| v.split_whitespace().any(|w| w == p.key)) {
                        if l.has(p.part) && !l.mods.has(p.part) {
                            l.mods.fit(p.part);
                        }
                    }
                }
                "weapons" => l.load = Arm::read(v),
                "medals" => l.medals = n.unwrap_or(0),
                "eyes" => l.eyes = n.unwrap_or(0).min(EYES.0),
                "war" => l.war = War::load(v),
                "last" => l.stale = n.unwrap_or(0).checked_sub(1).and_then(|k| Finale::ALL.get(k as usize).copied()),
                "gifts" => l.gifts = Gifts::load(v),
                "shifts" => l.shifts = n.unwrap_or(0),
                "wins" => l.wins = n.unwrap_or(0),
                _ => {}
            }
        }
        l
    }
}

#[test]
fn la_paga_si_salva_e_si_spende() {
    let mut l = Ledger { bank: 400, ..Default::default() };
    assert!(PARTS.iter().enumerate().all(|(k, p)| p.part as usize == k));
    // i più grossi vogliono medaglie, gli altri oboli
    let big = CARDS.iter().find(|c| medals(c.wonder) == 2).unwrap().wonder;
    let small = CARDS.iter().find(|c| medals(c.wonder) == 0 && !l.owns(c.wonder)).unwrap().wonder;
    assert!(!l.owns(big) && !l.buy(big) && !l.buy(Wonder::Hand));
    l.medals = 3;
    assert!(l.buy(big) && l.owns(big) && l.medals == 1 && l.bank == 400);
    assert!(l.buy(small) && l.bank == 400 - price(small));
    let left = l.bank;
    assert!(l.take(Mod::Teeth) && l.bank == left - 140 && l.mods.has(Mod::Teeth));
    // non basta: non cambia niente
    l.bank = 20;
    let was = l.clone();
    assert!(!l.take(Mod::Bore) && l == was);
    l.war = Some(War::new(2, 77, None));
    l.stale = Some(Finale::Belfry);
    l.load = [Arm::Mixer, Arm::Grasp, Arm::Founder, Arm::Snare];
    assert_eq!(Ledger::load(&l.save()), l);
    // rimontarla o toglierla non costa
    assert!(l.take(Mod::Teeth) && l.bank == was.bank && !l.mods.has(Mod::Teeth));
    // nel mazzo entra solo ciò che si possiede, mai due volte
    let d = l.allow(Deck([Wonder::Organ, Wonder::Hand, big, Wonder::Tares]));
    assert!(d.0.iter().all(|w| l.owns(*w)) && Deck::load(&d.save()) == Some(d) && d.0[2] == big);
    println!("MEDAGLIE: {:?}", CARDS.iter().filter(|c| medals(c.wonder) > 0).map(|c| (c.name, medals(c.wonder))).collect::<Vec<_>>());
    // un file rotto non fa danni, e uno di prima della guerra si legge ancora
    assert_eq!(Ledger::load("bank = tanti\nlevel = 99\nfitted = teeth\nwar = 1 2 boh\neyes = 90\n"), Ledger { eyes: EYES.0, ..Default::default() });
}
#[test]
fn si_paga_di_piu_dove_e_piu_dura() {
    let at = |r| bill(true, 1, false, 0, 100, r).total;
    assert!((1..9).all(|r| at(r) < at(r + 1)));
    assert_eq!(bill(false, 0, false, 0, 0, 3).total, 0);
}
