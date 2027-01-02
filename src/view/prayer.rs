//! Le preghiere: come stanno le mani mentre si è nella modalità dei miracoli (Marco, 02/01/2027: Q, poi "varie imposizioni
//! delle mani e preghiere", niente oggetti). Una per miracolo, prese dai gesti veri della liturgia, e diverse abbastanza da
//! riconoscere con la coda dell'occhio quale si sta per lanciare. Da lì parte il gesto del lancio (`gesture` in own.rs).
use super::mitt::{BLESS, CUP, FIST, FLAT, GRIP, Grasp, LOOSE, WIDE};
use super::own::{Mit, mit};
use crate::sim::deck::Wonder;
use bevy::math::{Vec3, vec3};

/// Le mani si giungono, sempre, e da lì si aprono nella preghiera: quando arrivano, e quando sono aperte.
pub const JOIN: f32 = 0.16;
pub const OPEN: f32 = 0.36;
/// Mani giunte.
pub const JOINED: Mit = mit(vec3(-0.050, -0.175, -0.54), vec3(0.17, 1.0, -0.25), vec3(1.0, 0.0, 0.0), FLAT);

/// Le dita incrociate con quelle dell'altra mano.
const LACED: Grasp = Grasp { base: [0.50, 0.52, 0.54, 0.56], curl: [0.55, 0.55, 0.55, 0.55], splay: 0.45, thumb: 0.75, play: 0.0 };

/// La sinistra, e la destra scritta come se fosse una sinistra.
pub fn posture(w: Wonder) -> (Mit, Mit) {
    let v = vec3;
    let both = |m: Mit| (m, m);
    // la mano posata sul petto, mentre l'altra fa
    let heart = mit(v(-0.07, -0.285, -0.45), v(0.92, 0.28, -0.25), v(0.1, 0.0, 1.0), FLAT);
    match w {
        // l'imposizione: i due palmi stesi sopra il mondo
        Wonder::Hand => both(mit(v(-0.19, -0.05, -0.68), v(0.10, 0.30, -1.0), v(0.05, -1.0, -0.35), WIDE)),
        // l'invocazione: una mano chiede al cielo, l'altra sul cuore
        Wonder::Star => (mit(v(-0.24, 0.02, -0.62), v(-0.10, 0.60, -0.75), v(0.15, 0.80, 0.55), CUP), heart),
        // l'orante: braccia aperte, palmi al cielo
        Wonder::Pillar => both(mit(v(-0.36, -0.04, -0.66), v(-0.30, 1.0, -0.20), v(0.35, 0.25, -0.9), FLAT)),
        // l'abluzione: le mani a coppa, una dentro l'altra
        Wonder::Spill => both(mit(v(-0.062, -0.20, -0.56), v(0.55, 0.10, -0.85), v(0.30, 1.0, 0.05), CUP)),
        // le mani giunte
        Wonder::Ray => both(mit(v(-0.050, -0.16, -0.54), v(0.17, 1.0, -0.20), v(1.0, 0.0, 0.0), FLAT)),
        // l'offertorio: palmi in su, a sollevare
        Wonder::Rubble => both(mit(v(-0.22, -0.25, -0.62), v(0.15, 0.05, -1.0), v(0.10, 1.0, 0.0), FLAT)),
        // le dita che si toccano in punta
        Wonder::Wire => both(mit(v(-0.088, -0.15, -0.55), v(0.62, 0.78, -0.25), v(0.78, -0.62, 0.10), WIDE)),
        // i pollici intrecciati e le mani aperte ai lati: la colomba
        Wonder::Crows => both(mit(v(-0.085, -0.12, -0.58), v(-0.72, 0.68, -0.20), v(0.05, 0.10, 1.0), WIDE)),
        // la supplica: le mani aperte davanti al viso, come un libro
        Wonder::Locusts => both(mit(v(-0.072, -0.13, -0.54), v(-0.05, 0.92, -0.45), v(0.15, 0.40, 0.95), FLAT)),
        // il fermo: tutti e due i palmi in faccia a chi viene
        Wonder::Wall => both(mit(v(-0.16, -0.06, -0.76), v(0.08, 1.0, -0.10), v(0.0, 0.05, -1.0), WIDE)),
        // la benedizione: due dita alzate, l'altra mano tiene il mondo
        Wonder::Circle => (mit(v(-0.17, -0.02, -0.60), v(0.05, 1.0, -0.15), v(0.15, 0.0, -1.0), BLESS), mit(v(-0.17, -0.27, -0.55), v(0.45, 0.10, -0.9), v(0.0, 1.0, 0.1), CUP)),
        // le braccia in croce sul petto
        Wonder::Shield => (mit(v(0.09, -0.15, -0.54), v(0.64, 0.78, -0.1), v(0.2, 0.0, 1.0), FLAT), mit(v(0.09, -0.14, -0.61), v(0.64, 0.78, -0.1), v(0.2, 0.0, 1.0), FLAT)),
        // l'imposizione su uno solo: una mano stesa su chi è a terra, l'altra sul cuore
        Wonder::Lazarus => (mit(v(-0.08, -0.17, -0.80), v(0.20, -0.10, -1.0), v(0.0, -1.0, 0.15), WIDE), heart),
        // il calice: i polsi uniti, le dita aperte in su
        Wonder::Blood => both(mit(v(-0.088, -0.13, -0.55), v(-0.42, 0.90, -0.25), v(0.85, 0.45, 0.20), CUP)),
        // le dita intrecciate
        Wonder::Organ => both(mit(v(-0.046, -0.17, -0.54), v(0.60, 0.68, -0.40), v(0.78, -0.55, 0.30), LACED)),
        // un pugno sull'altro, tenuti alti
        Wonder::Chariot => (mit(v(-0.02, -0.09, -0.60), v(1.0, 0.10, -0.2), v(0.1, 0.0, 1.0), FIST), mit(v(-0.02, -0.20, -0.60), v(1.0, 0.10, -0.2), v(0.1, 0.0, 1.0), FIST)),
        // una mano sopra e una sotto: qualcosa di invisibile in mezzo
        Wonder::Swap => (mit(v(-0.03, -0.03, -0.58), v(0.90, 0.15, -0.35), v(0.0, -1.0, 0.0), FLAT), mit(v(-0.03, -0.27, -0.58), v(0.90, 0.10, -0.35), v(0.0, 1.0, 0.0), FLAT)),
        // giunte, ma puntate avanti
        Wonder::Rush => both(mit(v(-0.048, -0.19, -0.62), v(0.13, 0.18, -1.0), v(1.0, 0.0, 0.0), FLAT)),
        // i palmi spinti al cielo
        Wonder::Dive => both(mit(v(-0.22, 0.03, -0.60), v(0.45, 0.25, -0.75), v(0.0, 1.0, 0.15), WIDE)),
        // l'imposizione bassa, sulla terra: i pollici si toccano
        Wonder::Tares => both(mit(v(-0.105, -0.25, -0.66), v(0.18, -0.25, -1.0), v(0.0, -1.0, 0.2), WIDE)),
        // due dita tese avanti, pronte a segnare
        Wonder::Stigmata => (mit(v(-0.12, -0.07, -0.66), v(0.15, 0.55, -0.85), v(0.55, -0.7, -0.3), BLESS), heart),
    }
}
/// Ciò che fa la destra durante il lancio, quando il gesto è della sinistra sola: resta raccolta, o regge un pugno.
pub fn aside(w: Wonder) -> Mit {
    let m = posture(w).1;
    // due palmi alzati insieme non restano a mezz'aria da soli: l'altra mano torna al cuore
    let busy = m.at.y > -0.15;
    if busy { mit(vec3(-0.09, -0.29, -0.47), vec3(0.85, 0.35, -0.3), vec3(0.15, 0.0, 1.0), if matches!(w, Wonder::Crows) { LOOSE } else { GRIP }) } else { m }
}
