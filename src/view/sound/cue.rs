//! I suoni del gioco per nome: quanto forti, quanto abbassano gli altri, quanto rimbombano. I suoni stessi stanno in
//! `bank.rs`; qui si decide solo il loro posto nel mixer.

/// Un suono da suonare.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cue {
    // armi
    /// La Caldaia a bassa, media e alta pressione.
    Boiler(u8),
    Punch,
    Vent,
    Latch,
    Drum,
    Swish,
    Heave,
    Wing,
    /// Le ali che si spalancano per volare.
    Unfurl,
    // ciò che viene colpito
    Flesh,
    Meat,
    Bone,
    Stone,
    Concrete,
    Glass,
    /// Tegole e terracotta.
    Tile,
    Wood,
    Metal,
    Salt,
    Dirt,
    /// Foglie, fieno, erba.
    Leaf,
    Goo,
    /// Il rotolo di sporco che si spacca.
    Splash,
    /// La lama calata a terra.
    Slam,
    /// Un colpo sul ferro: lamiera graffiata e scintille.
    Ricochet,
    // ciò che si rompe
    Snap,
    Gore,
    Shatter,
    Splinter,
    Crumble,
    Collapse,
    Boom,
    Thud,
    // creature
    Roar,
    Grunt,
    Groan,
    /// Una pulce che avvisa le altre.
    Trill,
    /// Il richiamo di chi chiama il branco.
    Call,
    // miracoli
    HaloOpen,
    HaloFull,
    HaloEmpty,
    /// Un elemento che arriva: numero di `Element`, e se è il colpo grosso.
    El(u8, bool),
    /// Lo stesso colpo grosso senza voci: gli angeli non si parlano addosso.
    Blast(u8),
    React,
    Parry,
    Swarm,
    Caw,
    Pulse,
    Purify,
    /// Una chiazza di sporco che salta via.
    Pop,
    Flame,
    Bell,
    Winch,
    // suoni continui
    LoopFire,
    LoopHiss,
    LoopArc,
    LoopHum,
    /// La lama che spinge lo sporco.
    LoopScrape,
    /// Il vento addosso a chi vola.
    LoopWind,
    // il mondo
    Thunder,
    /// Un branco di uccelli che si alza.
    Flock,
    /// Il verso di pecore e capre, lo sbuffo del cervo, la mano sul pelo; il verso corto di chi prende una pacca.
    Bleat,
    Squeak,
    Snort,
    Fur,
    LoopRain,
    /// Il vento del temporale nei rami.
    LoopGale,
}

/// Volume nel gioco. Nella banca tutti arrivano alla stessa forza.
pub fn gain(c: Cue) -> f32 {
    use Cue::*;
    match c {
        El(_, true) => 1.05,
        Blast(_) => 0.85,
        El(_, false) => 0.50,
        LoopFire | LoopHiss | LoopArc | LoopHum | LoopScrape | LoopWind | LoopRain | LoopGale => 0.50,
        Boom | Thunder => 1.20,
        Punch | Purify => 1.10,
        React => 1.00,
        Gore | Slam | Collapse | HaloFull => 0.95,
        // più forti dei sassi che le sfondano: si deve capire cosa ha ceduto
        Splinter | Shatter => 0.90,
        Parry => 0.85,
        Stone | Metal | Splash | Roar | Bell | Call => 0.85,
        Boiler(2) => 0.78,
        Meat | Salt => 0.75,
        Boiler(1) => 0.68,
        Snap => 0.65,
        Boiler(0) => 0.62,
        Concrete | Wood => 0.72,
        Heave | Vent | Wing | Unfurl | Pop | Groan | Winch | Crumble | Tile => 0.60,
        Bone | Dirt | Flock | Bleat | Squeak => 0.62,
        Snort | Fur => 0.42,
        Glass | Thud | Caw => 0.50,
        Flesh | Leaf | Swish | HaloOpen | HaloEmpty => 0.45,
        Grunt | Trill => 0.42,
        Goo | Pulse | Swarm => 0.40,
        Drum | Ricochet => 0.35,
        Latch | Flame => 0.30,
        Boiler(_) => 0.78,
    }
}
/// Quanto un suono fa abbassare tutti gli altri per un istante: è ciò che lo fa sembrare enorme.
pub fn weight(c: Cue) -> f32 {
    match c {
        Cue::Boom | Cue::Collapse | Cue::Purify => 0.75,
        Cue::Thunder => 0.40,
        Cue::El(_, true) | Cue::React | Cue::HaloFull => 0.65,
        Cue::Gore | Cue::Parry | Cue::Slam => 0.52,
        Cue::Punch => 0.45,
        Cue::Meat | Cue::Splash | Cue::Blast(_) => 0.33,
        Cue::Boiler(_) | Cue::Pop => 0.20,
        _ => 0.0,
    }
}
/// Quanto manda nella stanza. Gli spari, gli scoppi e il coro la loro eco ce l'hanno già dentro, registrata.
pub fn wet(c: Cue) -> f32 {
    match c {
        Cue::Boiler(_) | Cue::Punch | Cue::Boom | Cue::Wing | Cue::Unfurl => 0.03,
        Cue::El(..) | Cue::HaloFull | Cue::HaloOpen | Cue::React | Cue::Purify | Cue::Bell => 0.02,
        Cue::Collapse | Cue::Slam | Cue::Splinter => 0.12,
        Cue::Roar | Cue::Groan | Cue::Call => 0.14,
        _ => 0.08,
    }
}
/// Il filo su cui suona, e quanti ce ne stanno insieme: vedi `Play::line`. Serve a chi arriva a raffica.
pub fn line(c: Cue) -> (u8, usize) {
    use Cue::*;
    match c {
        // le code restano una sull'altra, come in una raffica vera
        Boiler(2) => (1, 3),
        Boiler(_) => (1, 4),
        Flesh => (2, 2),
        Bone | Snap => (3, 2),
        Stone | Concrete | Dirt | Salt => (4, 2),
        Glass | Tile | Metal | Wood | Leaf => (5, 2),
        Goo | Pop => (6, 2),
        Meat => (7, 2),
        Crumble | Collapse => (8, 3),
        Splinter | Shatter => (9, 3),
        _ => (0, 0),
    }
}
/// Di quanto cambia velocità da una volta all'altra: nel vero due suoni uguali non esistono. Chi canta non cambia.
pub fn sway(c: Cue) -> f32 {
    use Cue::*;
    match c {
        HaloOpen | HaloFull | HaloEmpty | El(_, true) | React | Parry | Purify | Bell => 0.0,
        Boiler(_) | Punch => 0.025,
        _ => 0.06,
    }
}

/// Tutti tranne quelli degli elementi: serve a controllare che la banca li abbia.
#[cfg(test)]
pub const ALL: &[Cue] = {
    use Cue::*;
    &[
        Boiler(0),
        Boiler(1),
        Boiler(2),
        Punch,
        Vent,
        Latch,
        Drum,
        Swish,
        Heave,
        Wing,
        Unfurl,
        Flesh,
        Meat,
        Bone,
        Stone,
        Concrete,
        Glass,
        Tile,
        Wood,
        Metal,
        Salt,
        Dirt,
        Leaf,
        Goo,
        Splash,
        Slam,
        Ricochet,
        Snap,
        Gore,
        Shatter,
        Splinter,
        Crumble,
        Collapse,
        Boom,
        Thud,
        Roar,
        Grunt,
        Groan,
        Trill,
        Call,
        HaloOpen,
        HaloFull,
        HaloEmpty,
        React,
        Parry,
        Swarm,
        Caw,
        Pulse,
        Purify,
        Pop,
        Flame,
        Bell,
        Winch,
        LoopFire,
        LoopHiss,
        LoopArc,
        LoopHum,
        LoopScrape,
        LoopWind,
        Thunder,
        Flock,
        Bleat,
        Squeak,
        Snort,
        Fur,
        LoopRain,
        LoopGale,
    ]
};
