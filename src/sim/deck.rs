//! Il mazzo dei miracoli: che cosa sono, a chi servono, e i quattro che si portano in zona.
//!
//! Tutto ciò che si legge nelle schermate viene da `CARDS`: per aggiungere, togliere o cambiare un miracolo basta quella
//! tabella, più il suo segno in `tools/segni.py`. Finché l'elenco non è deciso, in zona valgono ancora le cartucce di
//! `miracle.rs`.

/// Il banco apre queste schermate invece del vecchio banco a pezzi: si accende quando i miracoli funzionano in zona.
pub const LIVE: bool = false;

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
    /// Quattro file di colpi: lunghe.
    Cross(f32),
    /// Dove piove: raggio. Il terreno non si tocca.
    Rain(f32),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Wonder {
    Hand,
    Star,
    Jericho,
    Ark,
    Spring,
    Lazarus,
    Organ,
    Chariot,
    Cherub,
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
}
pub const CARDS: [Card; 9] = [
    Card {
        wonder: Wonder::Hand,
        sort: Sort::Attack,
        name: "La Mano",
        key: "mano",
        brief: "Un palmo dal cielo schiaccia la zona",
        what: "Una mano grande come una casa cade dove miri e schiaccia tutto quello che sta sotto il palmo.",
        trace: "L'impronta resta nella terra, e ci si può riparare dentro.",
        heed: "Prende anche te.",
        print: Print::Crater(6.0),
        delay: 2.2,
        cost: 60.0,
        wait: 90.0,
    },
    Card {
        wonder: Wonder::Star,
        sort: Sort::Attack,
        name: "La Stella",
        key: "stella",
        brief: "Cade, e resta un cratere",
        what: "Una stella si stacca dal cielo e viene giù dove miri. Dopo non c'è più niente.",
        trace: "Un cratere fondo, con l'orlo alto abbastanza da ripararsi.",
        heed: "Corri. Uccide anche te.",
        print: Print::Crater(14.0),
        delay: 5.0,
        cost: 80.0,
        wait: 150.0,
    },
    Card {
        wonder: Wonder::Jericho,
        sort: Sort::Attack,
        name: "Gerico",
        key: "gerico",
        brief: "Uno squillo, e davanti crolla tutto",
        what: "Un solo squillo di tromba. Davanti a te muri, gole e nemici vanno in pezzi.",
        trace: "Macerie: chi arriva dopo deve scavalcarle.",
        heed: "Parte da te: girati dalla parte giusta.",
        print: Print::Cone(30.0, 26.0),
        delay: 1.0,
        cost: 45.0,
        wait: 60.0,
    },
    Card {
        wonder: Wonder::Ark,
        sort: Sort::Guard,
        name: "L'Arca",
        key: "arca",
        brief: "Una nave dal cielo, che resta come muro",
        what: "La prua di una nave cade dal cielo, schiaccia chi c'è sotto e resta piantata tra te e loro.",
        trace: "Un muro alto come una casa, finché non lo buttano giù.",
        heed: "Chiude anche la tua strada.",
        print: Print::Wall(18.0, 6.0),
        delay: 2.0,
        cost: 40.0,
        wait: 80.0,
    },
    Card {
        wonder: Wonder::Spring,
        sort: Sort::Guard,
        name: "La Sorgente",
        key: "sorgente",
        brief: "Acqua che cura te e rallenta loro",
        what: "L'acqua zampilla dalla terra e piove tutt'attorno: chi gioca si cura, i nemici si bagnano e vanno più piano.",
        trace: "Il terreno sotto la pioggia resta pulito.",
        heed: "La cura è sotto la pioggia, non lontano.",
        print: Print::Rain(13.0),
        delay: 0.7,
        cost: 40.0,
        wait: 70.0,
    },
    Card {
        wonder: Wonder::Lazarus,
        sort: Sort::Guard,
        name: "Lazzaro",
        key: "lazzaro",
        brief: "Se muori adesso, esplodi e ti rialzi",
        what: "Per pochi secondi morire conviene: esplodi, e ti rialzi in mezzo ai morti con metà della vita.",
        trace: "Una conca bruciata, dove eri caduto.",
        heed: "Se non muori in tempo, è sprecato.",
        print: Print::Crater(8.0),
        delay: 0.0,
        cost: 50.0,
        wait: 120.0,
    },
    Card {
        wonder: Wonder::Organ,
        sort: Sort::Help,
        name: "L'Organo",
        key: "organo",
        brief: "Sette canne in spalla, sette razzi",
        what: "Un organo a canne da portare in spalla. Un accordo solo, e partono sette razzi.",
        trace: "Sette buche, dove hai mirato.",
        heed: "Mentre lo porti non usi altre armi.",
        print: Print::Cone(40.0, 16.0),
        delay: 1.0,
        cost: 45.0,
        wait: 100.0,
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
    },
    Card {
        wonder: Wonder::Cherub,
        sort: Sort::Help,
        name: "Il Cherubino",
        key: "cherubino",
        brief: "Quattro facce che sparano",
        what: "Una sentinella a quattro facce scende e spara in quattro direzioni insieme.",
        trace: "Resta dove l'hai chiamata finché ha colpi.",
        heed: "Stalle dietro: non guarda chi passa davanti.",
        print: Print::Cross(20.0),
        delay: 2.0,
        cost: 45.0,
        wait: 110.0,
    },
];
impl Wonder {
    pub fn card(self) -> &'static Card {
        &CARDS[self as usize]
    }
}

/// Quanti se ne portano: il numero dei tasti attorno all'aureola.
pub const SEATS: usize = 4;
/// I quattro che si portano, di qualunque tipo, mai due volte lo stesso.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Deck(pub [Wonder; SEATS]);
impl Default for Deck {
    fn default() -> Deck {
        Deck([Wonder::Hand, Wonder::Jericho, Wonder::Spring, Wonder::Organ])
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
    assert_eq!(Deck::load("mano mano arca carro"), None);
    assert_eq!(Deck::load("mano arca"), None);
}
