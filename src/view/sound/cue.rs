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
    HaloWeak,
    HaloEmpty,
    /// Un elemento che arriva: numero di `Element`, e se è il colpo grosso.
    El(u8, bool),
    /// Lo stesso colpo grosso senza voci: gli angeli non si parlano addosso.
    Blast(u8),
    React,
    Parry,
    Gulp,
    Swarm,
    Caw,
    Pulse,
    Found,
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
}

/// Volume nel gioco. Nella banca tutti arrivano alla stessa forza.
pub fn gain(c: Cue) -> f32 {
    use Cue::*;
    match c {
        El(_, true) => 1.05,
        Blast(_) => 0.85,
        El(_, false) => 0.50,
        LoopFire | LoopHiss | LoopArc | LoopHum | LoopScrape => 0.50,
        Boom => 1.20,
        Punch | Purify => 1.10,
        React | Gulp => 1.00,
        Gore | Slam | Collapse | HaloFull => 0.95,
        // più forti dei sassi che le sfondano: si deve capire cosa ha ceduto
        Splinter | Shatter => 0.90,
        Parry => 0.85,
        Stone | Splash | Roar | Bell | Call => 0.80,
        Boiler(2) => 0.78,
        Meat | Salt => 0.75,
        Found | Metal => 0.70,
        Boiler(1) => 0.68,
        Snap => 0.65,
        Boiler(0) => 0.62,
        Concrete | Heave | Vent | Wing | Pop | Groan | Winch | Crumble | Tile => 0.60,
        Wood => 0.58,
        Bone | HaloWeak => 0.55,
        Glass | Thud | Caw => 0.50,
        Flesh | Dirt | Leaf | Swish | HaloOpen | HaloEmpty => 0.45,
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
        Cue::Boom | Cue::Gulp | Cue::Collapse | Cue::Purify => 0.75,
        Cue::El(_, true) | Cue::React | Cue::HaloFull => 0.65,
        Cue::Gore | Cue::Parry | Cue::Slam => 0.52,
        Cue::Punch => 0.45,
        Cue::Meat | Cue::Splash | Cue::Blast(_) => 0.33,
        Cue::Boiler(_) | Cue::Pop => 0.20,
        _ => 0.0,
    }
}
/// Quanto manda nella stanza. Poco: un suono arcade è asciutto, e chi ha voce o scoppio la coda ce l'ha già dentro.
pub fn wet(c: Cue) -> f32 {
    match c {
        Cue::Boiler(_) => 0.05,
        Cue::Punch | Cue::Boom | Cue::Collapse | Cue::Slam => 0.14,
        Cue::Roar | Cue::Groan | Cue::Call => 0.22,
        Cue::El(..) | Cue::HaloFull | Cue::HaloOpen | Cue::React | Cue::Purify | Cue::Bell | Cue::Found => 0.04,
        _ => 0.09,
    }
}
/// Il filo su cui suona, e quanti ce ne stanno insieme: vedi `Play::line`. Serve a chi arriva a raffica.
pub fn line(c: Cue) -> (u8, usize) {
    use Cue::*;
    match c {
        Boiler(_) => (1, 1),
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
/// Di quanto cambia velocità da una volta all'altra. Chi ha una nota giusta niente, o il giro di basso e gli accordi
/// stonano. Le materie tanto: due sassi non suonano mai uguali, e lo stesso rumore ripetuto stanca.
pub fn sway(c: Cue) -> f32 {
    use Cue::*;
    match c {
        Boiler(_) | HaloOpen | HaloFull | HaloWeak | HaloEmpty => 0.0,
        El(_, true) | React | Parry | Found | Purify | Bell | Winch => 0.0,
        Thud | Splash | Ricochet | Trill => 0.07,
        _ if line(c).0 > 1 => 0.07,
        _ => 0.012,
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
        HaloWeak,
        HaloEmpty,
        React,
        Parry,
        Gulp,
        Swarm,
        Caw,
        Pulse,
        Found,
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
    ]
};
