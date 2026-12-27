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
            Sort::Attack => "Attacco",
            Sort::Guard => "Difesa e cura",
            Sort::Help => "Supporto",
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
        name: "La Mano",
        key: "mano",
        brief: "Un palmo dal cielo schiaccia la zona",
        what: "Una mano scende dalle nubi, aspetta sopra l'orda e schiaccia tutto quello che sta sotto il palmo.",
        trace: "L'impronta resta nella terra, e ci si può riparare dentro.",
        heed: "Prende anche te.",
        print: Print::Crater(9.0),
        delay: 2.2,
        cost: 60.0,
        wait: 90.0,
        make: Make::Hand,
    },
    Card {
        wonder: Wonder::Star,
        sort: Sort::Attack,
        name: "La Stella",
        key: "stella",
        brief: "Cade una stella e resta un cratere",
        what: "Una stella si stacca dal cielo e viene giù dove miri. Dopo non c'è più niente.",
        trace: "Un cratere fondo, con l'orlo alto abbastanza da ripararsi.",
        heed: "Corri. Uccide anche te.",
        print: Print::Crater(14.0),
        delay: 5.0,
        cost: 80.0,
        wait: 150.0,
        make: Make::Star,
    },
    Card {
        wonder: Wonder::Pillar,
        sort: Sort::Attack,
        name: "La Colonna",
        key: "colonna",
        brief: "Una colonna di fuoco sul punto che miri",
        what: "Una colonna di fuoco cade dal cielo sul punto che miri e incendia chi c'è.",
        trace: "Quello che può bruciare brucia.",
        heed: "È stretta: mira bene.",
        print: Print::Crater(1.9),
        delay: 0.5,
        cost: 10.0,
        wait: 7.0,
        make: Make::Cast(Piece::Pillar, Element::Fire),
    },
    Card {
        wonder: Wonder::Spill,
        sort: Sort::Attack,
        name: "La Colata",
        key: "colata",
        brief: "Acido che corre a terra e cerca il nido",
        what: "Una striscia di acido corre a terra per 15 metri, scioglie chi tocca e piega verso il nido più vicino.",
        trace: "Carne e muri sciolti lungo la strada.",
        heed: "Segue il terreno, non il mirino.",
        print: Print::Groove(15.0, 2.5),
        delay: 0.2,
        cost: 10.0,
        wait: 7.0,
        make: Make::Cast(Piece::Spill, Element::Acid),
    },
    Card {
        wonder: Wonder::Ray,
        sort: Sort::Attack,
        name: "Il Raggio",
        key: "raggio",
        brief: "Dritto per 18 metri, passa i muri",
        what: "Un raggio di luce parte da te, va dritto per 18 metri e non si ferma davanti ai muri.",
        trace: "Il terreno sotto resta pulito.",
        heed: "Parte da te: mettili in fila.",
        print: Print::Groove(18.0, 2.0),
        delay: 0.4,
        cost: 13.0,
        wait: 8.0,
        make: Make::Cast(Piece::Ray, Element::Light),
    },
    Card {
        wonder: Wonder::Rubble,
        sort: Sort::Attack,
        name: "Le Macerie",
        key: "macerie",
        brief: "Strappa macerie e le scaglia giù",
        what: "Strappa pezzi da ciò che c'è attorno, li fa girare in aria e li scaglia giù uno dopo l'altro.",
        trace: "Blocchi veri, piantati dove sono caduti.",
        heed: "Ci mette un attimo a raccoglierle.",
        print: Print::Crater(2.6),
        delay: 1.3,
        cost: 13.0,
        wait: 8.0,
        make: Make::Cast(Piece::Rubble, Element::Rock),
    },
    Card {
        wonder: Wonder::Wire,
        sort: Sort::Attack,
        name: "Il Filo",
        key: "filo",
        brief: "Un filo teso: chi lo attraversa prende il colpo",
        what: "Un filo carico di folgore si tende tra due picchetti. Per 8 secondi chi lo attraversa prende il colpo.",
        trace: "Niente: dopo 8 secondi sparisce.",
        heed: "Mettilo dove devono passare.",
        print: Print::Groove(6.8, 0.5),
        delay: 0.4,
        cost: 18.0,
        wait: 9.0,
        make: Make::Cast(Piece::Wire, Element::Bolt),
    },
    Card {
        wonder: Wonder::Crows,
        sort: Sort::Attack,
        name: "I Corvi",
        key: "corvi",
        brief: "Strappano via un pezzo alla volta",
        what: "Uno stormo piomba su chi miri e per 5 secondi strappa via un pezzo alla volta.",
        trace: "Zampe e corazze sparse in giro.",
        heed: "Coi grossi serve pazienza.",
        print: Print::Rain(4.0),
        delay: 0.3,
        cost: 13.0,
        wait: 15.0,
        make: Make::Curse(Plague::Crows),
    },
    Card {
        wonder: Wonder::Locusts,
        sort: Sort::Attack,
        name: "Le Locuste",
        key: "locuste",
        brief: "Ne divorano uno, poi passano al più vicino",
        what: "Divorano un nemico in meno di due secondi, poi passano a quello più vicino, finché ne trovano.",
        trace: "Niente: mangiano tutto.",
        heed: "Se il branco si allarga, si fermano.",
        print: Print::Rain(2.5),
        delay: 0.3,
        cost: 30.0,
        wait: 25.0,
        make: Make::Curse(Plague::Locusts),
    },
    Card {
        wonder: Wonder::Wall,
        sort: Sort::Guard,
        name: "Il Muro",
        key: "muro",
        brief: "Un muro davanti a te, e subito un altro",
        what: "Alza un muro vero dove miri, davanti a te. Resti nel lancio, così puoi piazzarne subito un altro.",
        trace: "Un muro di pietra, finché regge.",
        heed: "Chiude anche la tua strada.",
        print: Print::Wall(4.8, 0.6),
        delay: 0.1,
        cost: 6.0,
        wait: 0.4,
        make: Make::Cast(Piece::Wall, Element::Rock),
    },
    Card {
        wonder: Wonder::Circle,
        sort: Sort::Guard,
        name: "Il Cerchio",
        key: "cerchio",
        brief: "Cura chi ci sta dentro",
        what: "Un cerchio di luce attorno a te: per 7 secondi chi ci sta dentro si cura, anche mentre lo colpiscono.",
        trace: "Il terreno sotto resta pulito.",
        heed: "Resta dove l'hai aperto.",
        print: Print::Rain(6.0),
        delay: 0.1,
        cost: 16.0,
        wait: 16.0,
        make: Make::Cast(Piece::Circle, Element::Light),
    },
    Card {
        wonder: Wonder::Shield,
        sort: Sort::Guard,
        name: "Lo Scudo",
        key: "scudo",
        brief: "Ogni colpo torna a chi l'ha dato",
        what: "Per 5 secondi ogni colpo che prendi torna a chi te l'ha dato, con una folgore.",
        trace: "Niente.",
        heed: "Dura poco: aprilo quando ti saltano addosso.",
        print: Print::Rain(1.5),
        delay: 0.1,
        cost: 16.0,
        wait: 14.0,
        make: Make::Cast(Piece::Shield, Element::Bolt),
    },
    Card {
        wonder: Wonder::Lazarus,
        sort: Sort::Guard,
        name: "Lazzaro",
        key: "lazzaro",
        brief: "I resti dei nemici diventano un soldato",
        what: "Raccogli i resti dei nemici morti e ne fai un soldato del Signore, che combatte per te. Più materia raccogli, più è grande.",
        trace: "Terreno sgombro dai resti.",
        heed: "Senza morti in giro non parte.",
        print: Print::Rain(6.0),
        delay: 1.2,
        cost: 50.0,
        wait: 60.0,
        make: Make::Lazarus,
    },
    Card {
        wonder: Wonder::Blood,
        sort: Sort::Guard,
        name: "L'Indulgenza",
        key: "indulgenza",
        brief: "La loro vita passa a te",
        what: "Chi colpisci è segnato: finché ti sta vicino, la sua vita passa a te.",
        trace: "Niente.",
        heed: "Funziona entro sei metri e mezzo da te.",
        print: Print::Rain(6.0),
        delay: 0.3,
        cost: 11.0,
        wait: 15.0,
        make: Make::Curse(Plague::Blood),
    },
    Card {
        wonder: Wonder::Organ,
        sort: Sort::Help,
        name: "L'Organo",
        key: "organo",
        brief: "Quindici canne sulle spalle, quindici razzi",
        what: "Un organo a canne ti si monta sulle spalle. Aggancia i nemici da solo e tira un razzo a testa, mentre tu continui a sparare.",
        trace: "Quindici buche, dov'erano i nemici.",
        heed: "Dopo dodici secondi si ripiega, anche se ha ancora colpi.",
        print: Print::Cone(40.0, 16.0),
        delay: 1.0,
        cost: 45.0,
        wait: 100.0,
        make: Make::Organ,
    },
    Card {
        wonder: Wonder::Chariot,
        sort: Sort::Help,
        name: "Il Carro di fuoco",
        key: "carro",
        brief: "Ti aggrappi, e travolgi tutto",
        what: "Un carro in fiamme passa a prenderti. Ti ci aggrappi e travolgi tutto fino a dove miri.",
        trace: "Due solchi che bruciano per qualche secondo.",
        heed: "Non frena.",
        print: Print::Groove(45.0, 5.0),
        delay: 1.0,
        cost: 35.0,
        wait: 60.0,
        make: Make::Chariot,
    },
    Card {
        wonder: Wonder::Swap,
        sort: Sort::Help,
        name: "Il Varco",
        key: "varco",
        brief: "Compari nel punto che guardi",
        what: "Ti teletrasporti nel punto che stai guardando. Prima di lanciare vedi la tua sagoma dove finirai.",
        trace: "Un lampo dove sei sparito, e uno dove arrivi.",
        heed: "Se ci arrivi in mezzo a loro, sei in mezzo a loro.",
        print: Print::Rain(2.0),
        delay: 0.1,
        cost: 9.0,
        wait: 6.0,
        make: Make::Cast(Piece::Swap, Element::Bolt),
    },
    Card {
        wonder: Wonder::Rush,
        sort: Sort::Help,
        name: "Lo Slancio",
        key: "slancio",
        brief: "Uno scatto che travolge tutto",
        what: "Scatti per 11 metri, scagli via chi c'è e lasci una scia che dura 4 secondi e mezzo.",
        trace: "Una scia di vento che ributta indietro.",
        heed: "Ti fermi contro i muri.",
        print: Print::Groove(11.0, 2.8),
        delay: 0.0,
        cost: 9.0,
        wait: 6.0,
        make: Make::Cast(Piece::Rush, Element::Wind),
    },
    Card {
        wonder: Wonder::Dive,
        sort: Sort::Help,
        name: "La Caduta",
        key: "caduta",
        brief: "Sali in cielo e scegli dove cadere",
        what: "Salti altissimo e resti in cielo fino a 5 secondi. Scegli un punto entro 20 metri e ci cadi sopra.",
        trace: "Blocchi di pietra attorno a dove sei caduto.",
        heed: "In cielo non spari.",
        print: Print::Crater(2.4),
        delay: 0.6,
        cost: 15.0,
        wait: 10.0,
        make: Make::Dive,
    },
    Card {
        wonder: Wonder::Tares,
        sort: Sort::Help,
        name: "La Zizzania",
        key: "zizzania",
        brief: "Si rivoltano contro i loro",
        what: "Chi colpisci per 7 secondi se la prende coi suoi invece che con te.",
        trace: "Un branco che si sbrana da solo.",
        heed: "Da soli non hanno con chi prendersela.",
        print: Print::Rain(5.0),
        delay: 0.3,
        cost: 11.0,
        wait: 15.0,
        make: Make::Curse(Plague::Tares),
    },
    Card {
        wonder: Wonder::Stigmata,
        sort: Sort::Help,
        name: "Le Stigmate",
        key: "stigmate",
        brief: "Ferisci uno, feriti tutti",
        what: "Per 9 secondi le ferite di uno passano a tutti gli altri che hai segnato.",
        trace: "Niente.",
        heed: "Segnane tanti: è lì che rende.",
        print: Print::Rain(7.0),
        delay: 0.3,
        cost: 8.0,
        wait: 12.0,
        make: Make::Curse(Plague::Stigmata),
    },
];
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
