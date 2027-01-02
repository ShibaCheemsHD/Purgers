//! Il mazzo dei miracoli: che cosa sono, a chi servono, e i quattro che si portano in zona.
//!
//! Tutto ciò che si legge nelle schermate viene da `CARDS`: per aggiungere, togliere o cambiare un miracolo basta quella
//! tabella, più il suo segno. Ogni miracolo è finito: niente elementi da scegliere, niente pezzi da combinare.
use super::miracle::{Element, Piece, Plague};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Attack,
    Guard,
    Help,
}
impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Attack, Sort::Guard, Sort::Help];
    pub fn name(self) -> &'static str {
        match self {
            Sort::Attack => "Attack",
            Sort::Guard => "Defence and healing",
            Sort::Help => "Support",
        }
    }
}
/// Il segno che resta a terra visto dall'alto, in metri.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Print {
    /// Un solco: lungo, largo.
    Groove(f32, f32),
    /// Una conca: raggio.
    Crater(f32),
    /// Un ventaglio davanti a chi lancia: lungo, largo in fondo.
    Cone(f32, f32),
    /// Un muro: largo, spesso.
    Wall(f32, f32),
    /// Dove piove: raggio. Il terreno non si tocca.
    Rain(f32),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Wonder {
    Hand,
    Star,
    Pillar,
    Spill,
    Ray,
    Rubble,
    Wire,
    Crows,
    Locusts,
    Wall,
    Circle,
    Shield,
    Lazarus,
    Blood,
    Organ,
    Chariot,
    Swap,
    Rush,
    Dive,
    Tares,
    Stigmata,
}
/// Come si fa un miracolo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Make {
    /// Una forma sola, della materia che le è propria: la fa `miracle::plan`.
    Cast(Piece, Element),
    /// Una Piaga su tutti quelli che stanno attorno al punto mirato.
    Curse(Plague),
    /// Su in cielo, poi giù dove si sceglie.
    Dive,
    Hand,
    Star,
    Lazarus,
    Organ,
    Chariot,
}
pub struct Card {
    pub wonder: Wonder,
    pub sort: Sort,
    pub name: &'static str,
    /// Nel file delle opzioni.
    key: &'static str,
    /// In una riga, per l'elenco; e per intero, per la sua pagina.
    pub brief: &'static str,
    pub what: &'static str,
    /// Che cosa resta dopo, e a che cosa stare attenti.
    pub trace: &'static str,
    pub heed: &'static str,
    /// Che cosa diventa quando è trasformato: completa "The Hand, transformed: ".
    pub plus: &'static str,
    pub print: Print,
    /// Secondi tra il lancio e l'effetto, Grazia che consuma, secondi per riaverlo.
    pub delay: f32,
    pub cost: f32,
    pub wait: f32,
    pub make: Make,
}
pub const CARDS: [Card; 21] = [
    Card {
        wonder: Wonder::Hand,
        sort: Sort::Attack,
        name: "The Hand",
        key: "mano",
        brief: "A palm from the sky flattens the area",
        what: "A hand comes down through the clouds, waits above the horde and crushes everything under its palm.",
        trace: "The handprint stays in the ground, and you can take cover in it.",
        heed: "It hits you too.",
        plus: "six fists pound the area for five seconds, then the palm comes down",
        print: Print::Crater(9.0),
        delay: 2.2,
        cost: 60.0,
        wait: 90.0,
        make: Make::Hand,
    },
    Card {
        wonder: Wonder::Star,
        sort: Sort::Attack,
        name: "The Star",
        key: "stella",
        brief: "A star falls and leaves a crater",
        what: "A star breaks loose from the sky and comes down where you aim. After that there is nothing left.",
        trace: "A deep crater, with a rim high enough for cover.",
        heed: "Run. It kills you too.",
        plus: "eight burning shards break off and hunt down whoever is left",
        print: Print::Crater(14.0),
        delay: 5.0,
        cost: 80.0,
        wait: 150.0,
        make: Make::Star,
    },
    Card {
        wonder: Wonder::Pillar,
        sort: Sort::Attack,
        name: "The Pillar",
        key: "colonna",
        brief: "A pillar of fire where you aim",
        what: "A pillar of fire drops from the sky where you aim and sets everyone there alight.",
        trace: "Whatever can burn, burns.",
        heed: "It is narrow: aim well.",
        plus: "a tornado of fire: for ten seconds it hunts them down and sucks them in",
        print: Print::Crater(1.9),
        delay: 0.5,
        cost: 10.0,
        wait: 7.0,
        make: Make::Cast(Piece::Pillar, Element::Fire),
    },
    Card {
        wonder: Wonder::Spill,
        sort: Sort::Attack,
        name: "Wormwood",
        key: "colata",
        brief: "Acid that runs along the ground, looking for the nest",
        what: "A stream of acid runs 15 metres along the ground, melts whoever it touches and bends towards the nearest nest.",
        trace: "Melted flesh and walls along the way.",
        heed: "It follows the ground, not your aim.",
        plus: "the acid keeps coming back along the same path for twelve seconds",
        print: Print::Groove(15.0, 2.5),
        delay: 0.2,
        cost: 10.0,
        wait: 7.0,
        make: Make::Cast(Piece::Spill, Element::Acid),
    },
    Card {
        wonder: Wonder::Ray,
        sort: Sort::Attack,
        name: "The Ray",
        key: "raggio",
        brief: "Straight for 18 metres, right through walls",
        what: "A ray of light starts from you, goes straight for 18 metres and does not stop at walls.",
        trace: "The ground under it is left clean.",
        heed: "It starts from you: line them up.",
        plus: "five seconds of light out of your hands, and you steer it",
        print: Print::Groove(18.0, 2.0),
        delay: 0.4,
        cost: 13.0,
        wait: 8.0,
        make: Make::Cast(Piece::Ray, Element::Light),
    },
    Card {
        wonder: Wonder::Rubble,
        sort: Sort::Attack,
        name: "The Rubble",
        key: "macerie",
        brief: "Rips up rubble and hurls it down",
        what: "Tears pieces off whatever is around, spins them in the air and hurls them down one after another.",
        trace: "Real blocks, planted where they fell.",
        heed: "It takes a moment to gather them.",
        plus: "fuses into one huge boulder that crushes, swallows walls, then leaps and shatters on the crowd",
        print: Print::Crater(2.6),
        delay: 1.3,
        cost: 13.0,
        wait: 8.0,
        make: Make::Cast(Piece::Rubble, Element::Rock),
    },
    Card {
        wonder: Wonder::Wire,
        sort: Sort::Attack,
        name: "The Wire",
        key: "filo",
        brief: "A taut wire: whoever crosses it takes the hit",
        what: "A wire charged with lightning stretches between two stakes. For 8 seconds, whoever crosses it takes the hit.",
        trace: "Nothing: it is gone after 8 seconds.",
        heed: "Put it where they have to pass.",
        plus: "six stakes instead of two: a cage around whoever is there",
        print: Print::Groove(6.8, 0.5),
        delay: 0.4,
        cost: 18.0,
        wait: 9.0,
        make: Make::Cast(Piece::Wire, Element::Bolt),
    },
    Card {
        wonder: Wonder::Crows,
        sort: Sort::Attack,
        name: "The Ravens",
        key: "corvi",
        brief: "They tear off one piece at a time",
        what: "A flock swoops on your target and tears off one piece at a time for 5 seconds.",
        trace: "Legs and armour scattered around.",
        heed: "Big ones take patience.",
        plus: "every piece they tear off brings you Grace and ammo",
        print: Print::Rain(4.0),
        delay: 0.3,
        cost: 13.0,
        wait: 15.0,
        make: Make::Curse(Plague::Crows),
    },
    Card {
        wonder: Wonder::Locusts,
        sort: Sort::Attack,
        name: "The Locusts",
        key: "locuste",
        brief: "They devour one, then move to the nearest",
        what: "They devour an enemy in under two seconds, then move to the nearest one, for as long as they find any.",
        trace: "Nothing: they eat it all.",
        heed: "If the pack spreads out, they stop.",
        plus: "whoever they eat feeds two new swarms",
        print: Print::Rain(2.5),
        delay: 0.3,
        cost: 30.0,
        wait: 25.0,
        make: Make::Curse(Plague::Locusts),
    },
    Card {
        wonder: Wonder::Wall,
        sort: Sort::Guard,
        name: "The Wall",
        key: "muro",
        brief: "A wall in front of you, and another right after",
        what: "Raises a real wall where you aim, in front of you. You stay in casting, so you can place another right away.",
        trace: "A stone wall, for as long as it holds.",
        heed: "It blocks your way too.",
        plus: "when its time is up it comes down forwards, on top of them",
        print: Print::Wall(4.8, 0.6),
        delay: 0.1,
        cost: 6.0,
        wait: 0.4,
        make: Make::Cast(Piece::Wall, Element::Rock),
    },
    Card {
        wonder: Wonder::Circle,
        sort: Sort::Guard,
        name: "The Circle",
        key: "cerchio",
        brief: "Heals whoever stands inside",
        what: "A circle of light around you: for 7 seconds whoever stands inside heals, even while being hit.",
        trace: "The ground under it is left clean.",
        heed: "It stays where you opened it.",
        plus: "it follows you",
        print: Print::Rain(6.0),
        delay: 0.1,
        cost: 16.0,
        wait: 16.0,
        make: Make::Cast(Piece::Circle, Element::Light),
    },
    Card {
        wonder: Wonder::Shield,
        sort: Sort::Guard,
        name: "The Shield",
        key: "scudo",
        brief: "Every blow goes back to whoever dealt it",
        what: "For 5 seconds every blow you take goes back to its owner, with a bolt of lightning.",
        trace: "Nothing.",
        heed: "It is short: open it when they are on you.",
        plus: "it stores every blow it takes, and gives them all back in one burst",
        print: Print::Rain(1.5),
        delay: 0.1,
        cost: 16.0,
        wait: 14.0,
        make: Make::Cast(Piece::Shield, Element::Bolt),
    },
    Card {
        wonder: Wonder::Lazarus,
        sort: Sort::Guard,
        name: "Lazarus",
        key: "lazzaro",
        brief: "Enemy remains become a soldier",
        what: "Gather the remains of dead enemies into a soldier of the Lord who fights for you. The more you gather, the bigger he is.",
        trace: "Ground cleared of remains.",
        heed: "It will not start without dead around.",
        plus: "with every kill he grows, and lasts longer",
        print: Print::Rain(6.0),
        delay: 1.2,
        cost: 50.0,
        wait: 60.0,
        make: Make::Lazarus,
    },
    Card {
        wonder: Wonder::Blood,
        sort: Sort::Guard,
        name: "The Indulgence",
        key: "indulgenza",
        brief: "Their life passes to you",
        what: "Whoever you hit is marked: while they stay close, their life passes to you.",
        trace: "Nothing.",
        heed: "It works within six and a half metres of you.",
        plus: "the life you cannot hold hardens into bark, up to a hundred",
        print: Print::Rain(6.0),
        delay: 0.3,
        cost: 11.0,
        wait: 15.0,
        make: Make::Curse(Plague::Blood),
    },
    Card {
        wonder: Wonder::Organ,
        sort: Sort::Help,
        name: "The Organ",
        key: "organo",
        brief: "Fifteen pipes on your shoulders, fifteen rockets",
        what: "A pipe organ mounts on your shoulders. It locks on by itself and fires one rocket each, while you keep shooting.",
        trace: "Fifteen holes where enemies used to be.",
        heed: "It folds after twelve seconds, even with rockets left.",
        plus: "each rocket splits into three",
        print: Print::Cone(40.0, 16.0),
        delay: 1.0,
        cost: 45.0,
        wait: 100.0,
        make: Make::Organ,
    },
    Card {
        wonder: Wonder::Chariot,
        sort: Sort::Help,
        name: "Chariot of Fire",
        key: "carro",
        brief: "Grab on, and run everything over",
        what: "A burning chariot comes by for you. Grab on and run over everything up to where you aim.",
        trace: "Two furrows that burn for a few seconds.",
        heed: "It has no brakes.",
        plus: "you drive it: six seconds, wherever you look",
        print: Print::Groove(45.0, 5.0),
        delay: 1.0,
        cost: 35.0,
        wait: 60.0,
        make: Make::Chariot,
    },
    Card {
        wonder: Wonder::Swap,
        sort: Sort::Help,
        name: "The Gate",
        key: "varco",
        brief: "Appear where you are looking",
        what: "Teleport to the spot you are looking at. Before casting you see your outline where you will end up.",
        trace: "A flash where you vanished, and one where you arrive.",
        heed: "Land in the middle of them and you are in the middle of them.",
        plus: "you leave an explosion where you vanish",
        print: Print::Rain(2.0),
        delay: 0.1,
        cost: 9.0,
        wait: 6.0,
        make: Make::Cast(Piece::Swap, Element::Bolt),
    },
    Card {
        wonder: Wonder::Rush,
        sort: Sort::Help,
        name: "The Rush",
        key: "slancio",
        brief: "A dash that knocks everything aside",
        what: "Dash 11 metres, throw aside whoever is there and leave a trail that lasts four and a half seconds.",
        trace: "A trail of wind that pushes them back.",
        heed: "Walls stop you.",
        plus: "three dashes for the price of one",
        print: Print::Groove(11.0, 2.8),
        delay: 0.0,
        cost: 9.0,
        wait: 6.0,
        make: Make::Cast(Piece::Rush, Element::Wind),
    },
    Card {
        wonder: Wonder::Dive,
        sort: Sort::Help,
        name: "The Fall",
        key: "caduta",
        brief: "Go up into the sky and choose where to fall",
        what: "Leap sky-high and stay up for as long as 5 seconds. Pick a spot within 20 metres and crash onto it.",
        trace: "Blocks of stone around where you fell.",
        heed: "You cannot shoot up there.",
        plus: "three falls in a row, each one wider",
        print: Print::Crater(2.4),
        delay: 0.6,
        cost: 15.0,
        wait: 10.0,
        make: Make::Dive,
    },
    Card {
        wonder: Wonder::Tares,
        sort: Sort::Help,
        name: "The Tares",
        key: "zizzania",
        brief: "They turn on their own",
        what: "For 7 seconds, whoever you hit goes for their own kind instead of you.",
        trace: "A pack tearing itself apart.",
        heed: "Alone, they have nobody to turn on.",
        plus: "it is catching: whoever a traitor wounds turns traitor too",
        print: Print::Rain(5.0),
        delay: 0.3,
        cost: 11.0,
        wait: 15.0,
        make: Make::Curse(Plague::Tares),
    },
    Card {
        wonder: Wonder::Stigmata,
        sort: Sort::Help,
        name: "The Stigmata",
        key: "stigmate",
        brief: "Wound one, wound them all",
        what: "For 9 seconds, one enemy's wounds pass to all the others you marked.",
        trace: "Nothing.",
        heed: "Mark a lot of them: that is when it pays.",
        plus: "when one of them dies, the others lose half the life they have left",
        print: Print::Rain(7.0),
        delay: 0.3,
        cost: 8.0,
        wait: 12.0,
        make: Make::Curse(Plague::Stigmata),
    },
];
impl Card {
    pub fn key(&self) -> &'static str {
        self.key
    }
}
impl Wonder {
    pub fn card(self) -> &'static Card {
        &CARDS[self as usize]
    }
    /// Si può lanciare di nuovo senza rifare Q: si piazza un pezzo dopo l'altro.
    pub fn stays(self) -> bool {
        self == Wonder::Wall
    }
}

/// Quanti se ne portano: quanti posti ha l'aureola.
pub const SEATS: usize = 4;
/// I quattro che si portano, di qualunque tipo, mai due volte lo stesso.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Deck(pub [Wonder; SEATS]);
impl Default for Deck {
    fn default() -> Deck {
        Deck([Wonder::Hand, Wonder::Pillar, Wonder::Circle, Wonder::Dive])
    }
}
impl Deck {
    pub fn seat(&self, w: Wonder) -> Option<usize> {
        self.0.iter().position(|x| *x == w)
    }
    /// Mette `w` nel posto `k`. Se era già in un altro posto, i due si scambiano.
    pub fn put(&mut self, k: usize, w: Wonder) {
        if let Some(old) = self.seat(w) {
            self.0[old] = self.0[k];
        }
        self.0[k] = w;
    }
    pub fn save(&self) -> String {
        self.0.map(|w| w.card().key).join(" ")
    }
    pub fn load(s: &str) -> Option<Deck> {
        let mut d = Deck::default();
        let mut n = 0;
        for (k, w) in s.split_whitespace().enumerate() {
            let w = CARDS.iter().find(|c| c.key == w)?.wonder;
            if k >= SEATS || d.0[..k].contains(&w) {
                return None;
            }
            d.0[k] = w;
            n += 1;
        }
        (n == SEATS).then_some(d)
    }
}

#[test]
fn il_mazzo_non_porta_doppioni() {
    assert!(CARDS.iter().enumerate().all(|(k, c)| c.wonder as usize == k));
    let mut d = Deck::default();
    for k in 0..SEATS {
        for c in &CARDS {
            d.put(k, c.wonder);
            assert_eq!(d.0[k], c.wonder);
            assert!(Deck::load(&d.save()) == Some(d), "{d:?}");
        }
    }
    assert_eq!(Deck::load("mano mano muro carro"), None);
    assert_eq!(Deck::load("mano muro"), None);
}
