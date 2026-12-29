//! Le materie: quanto sono dure, quanto pesano, come si rompono, se bruciano.
//!
//! Tutto il gioco legge da questa tabella: armi, crolli, fuoco, nemici. Aggiungere una materia vuol dire
//! aggiungere una riga qui e una riga di aspetto in `view/skin.rs`.
//!
//! Due numeri diversi, apposta: `hard` dice se il colpo riesce a entrare, `tough` quanto lavoro serve a
//! staccare un pezzo. Il vetro è duro ma fragile, la carne è tenera ma ne assorbe tanta.
use super::voxel::mat;

/// Modo di rompersi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Break {
    /// Si scava in crateri e basta: carne, pelle, organi.
    Pulp,
    /// Si strappa a ciuffi, senza peso: foglie, fieno.
    Tuft,
    /// Si sbriciola e scorre giù finché non trova appoggio.
    Crumble,
    /// Le crepe staccano blocchi interi.
    Chunk,
    /// Cede lungo la vena, in schegge lunghe.
    Splinter,
    /// Si ammacca; si strappa solo dove è già molto deformato.
    Bend,
    /// Le crepe corrono lontano dal colpo.
    Shatter,
}

#[derive(Clone, Copy, Debug)]
pub struct Matter {
    pub name: &'static str,
    pub kind: Break,
    /// Durezza: un colpo con meno penetrazione di così scalfisce appena.
    pub hard: f32,
    /// Danno che un cubetto assorbe prima di staccarsi.
    pub tough: f32,
    /// kg al metro cubo. Il ferro è lamiera e profilato, non pieno.
    pub density: f32,
    /// Quanto può sporgere senza niente sotto, in metri.
    pub span: f32,
    /// Peso che regge, in kg per metro quadro di sezione.
    pub load: f32,
    /// Lato dei blocchi in cui si spacca, in metri.
    pub block: f32,
    /// Urto (salto di velocità, m/s) che la spezza cadendo.
    pub jolt: f32,
    /// Secondi di fiamma per cubetto; 0 = non prende fuoco.
    pub burn: f32,
    /// Calore che serve ad accenderla, o a cuocerla se non prende fuoco; 0 = il calore non le fa niente.
    pub ignite: f32,
    /// Sforzo che regge piegandosi, in MPa: decide dove si spezza ciò che è lungo. Sono i valori
    /// veri, tranne il legno: sarebbe 45, ma un albero che cade intero senza perdere un ramo sembra di plastica, e il ferro, che si deve piegare e non spezzare.
    pub flex: f32,
    /// Quanto dura un urto contro di lei, in millesimi di secondo: più è morbida, meno rompe ciò che ci cade sopra.
    pub give: f32,
}

#[rustfmt::skip]
pub fn of(m: u8) -> Matter {
    use Break::*;
    //                                     nome                kind      hard  tough  density span  load      block jolt  burn ignite  flex   give
    let r = |name, kind, hard, tough, density, span, load, block, jolt, burn, ignite, flex: f32, give: f32| {
        Matter { name, kind, hard, tough, density, span, load, block, jolt, burn, ignite, flex: flex * 1e6, give: give * 1e-3 }
    };
    match m {
        mat::PLATE =>                    r("placca d'osso",    Chunk,    1.0,  1.5,   1700.0, 1.5,  60e3,     0.30, 7.0,  0.0, 1.3, 60.0,  3.0),
        // sporge molto: gli archi stanno su finché reggono i due piedi, poi li ribalta il peso
        mat::BONE =>                     r("osso",             Chunk,    0.9,  1.7,   1700.0, 14.0, 90e3,     0.24, 5.5,  0.0, 2.0, 110.0, 3.0),
        mat::TAR =>                      r("pelle nera",       Pulp,     0.3,  0.75,  1100.0, 0.9,  9e3,      0.50, 99.0, 4.0, 1.0, 1.0,   30.0),
        mat::FLESH =>                    r("carne",            Pulp,     0.2,  0.6,   1050.0, 0.9,  9e3,      0.50, 99.0, 5.0, 1.6, 1.0,   30.0),
        mat::TUMOR =>                    r("tumore",           Pulp,     0.2,  0.75,  1050.0, 0.9,  9e3,      0.50, 99.0, 5.0, 1.5, 1.0,   30.0),
        mat::BILE | mat::PHLEGM =>       r("umore",            Pulp,     0.1,  0.45,  1000.0, 0.5,  4e3,      0.50, 99.0, 0.0, 0.0, 1.0,   30.0),
        mat::MUSCLE | mat::MUSCLE_Z =>   r("muscolo vivo",     Pulp,     0.2,  0.8,   1050.0, 0.9,  9e3,      0.50, 99.0, 5.0, 1.5, 1.0,   30.0),
        // lavora in trazione: teso tra due appoggi attraversa anche qualche metro
        mat::SAIL =>                     r("pelle tesa",       Pulp,     0.2,  0.8,   1000.0, 2.0,  9e3,      0.50, 99.0, 5.0, 1.8, 1.0,   30.0),
        mat::SINEW =>                    r("tendine",          Pulp,     0.4,  1.0,   1100.0, 12.0, 9e3,      0.50, 99.0, 5.0, 1.8, 1.0,   30.0),
        mat::MAW =>                      r("fauci",            Pulp,     0.2,  0.75,  1050.0, 0.9,  9e3,      0.50, 99.0, 0.0, 0.0, 1.0,   30.0),
        mat::HEART =>                    r("nucleo",           Pulp,     0.3,  1.3,   1300.0, 0.9,  9e3,      0.50, 99.0, 0.0, 0.0, 1.0,   30.0),
        mat::FILTH =>                    r("sporco",           Pulp,     0.2,  0.7,   1100.0, 0.5,  4e3,      0.50, 99.0, 6.0, 0.8, 1.0,   30.0),
        mat::VEIN =>                     r("vena",             Pulp,     0.2,  0.7,   1100.0, 0.5,  4e3,      0.50, 99.0, 6.0, 0.8, 1.0,   30.0),
        mat::BLISTER | mat::PUS..=mat::PUS_FULL => r("membrana",         Pulp,     0.2,  0.7,   1100.0, 0.5,  4e3,      0.50, 99.0, 6.0, 0.8, 1.0,   30.0),
        // poroso e leggero, ma sporge più della pietra: è ciò che tiene su le volte
        mat::CRUST =>                    r("crosta",           Chunk,    0.4,  0.22,  700.0,  14.0, 220e3,     0.48, 4.5,  0.0, 0.0, 2.5,   6.0),
        mat::GLUE =>                     r("colla",            Pulp,     0.2,  0.7,   1100.0, 0.5,  4e3,      0.50, 99.0, 6.0, 0.8, 1.0,   30.0),
        mat::EYE =>                      r("organo",           Pulp,     0.1,  0.35,  1000.0, 0.5,  4e3,      0.50, 99.0, 0.0, 0.0, 1.0,   30.0),
        mat::STONE | mat::STONE_B =>     r("mattone",          Chunk,    1.0,  1.0,   1800.0, 1.04, 30e3,     0.85, 3.6,  0.0, 0.0, 1.6,   2.0),
        mat::MORTAR =>                   r("malta",            Chunk,    0.6,  0.7,   1800.0, 1.04, 30e3,     0.85, 3.6,  0.0, 0.0, 1.0,   2.0),
        mat::ROCK =>                     r("roccia",           Chunk,    1.2,  1.4,   2300.0, 1.6,  120e3,    0.55, 5.0,  0.0, 0.0, 9.0,   2.0),
        mat::SALT =>                     r("sale",             Shatter,  0.5,  0.40,  2100.0, 1.2,  20e3,     0.26, 2.2,  0.0, 0.0, 1.5,   3.0),
        mat::EARTH =>                    r("sabbia",           Crumble,  0.2,  0.3,   1600.0, 0.1,  20e3,     0.30, 1.5,  0.0, 0.0, 0.02,  25.0),
        mat::CONCRETE =>                 r("cemento",          Chunk,    1.5,  1.9,   2400.0, 1.3,  90e3,     0.34, 6.0,  0.0, 0.0, 7.0,   2.0),
        mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::GREEN | mat::BLUE =>
                                         r("legno",            Splinter, 0.6,  1.1,   600.0,  2.6,  44e3,     0.24, 8.0,  5.0, 1.0, 20.0,  6.0),
        mat::BEAM =>                     r("trave",            Splinter, 0.6,  1.1,   600.0,  16.0, 90e3,     0.24, 8.0,  5.0, 1.0, 20.0,  6.0),
        // spinge sui fianchi: un arco intero sta su, uno tagliato in chiave no
        mat::ASHLAR =>                   r("conci",            Chunk,    1.1,  1.2,   2000.0, 6.0,  160e3,    0.60, 4.4,  0.0, 0.0, 4.0,   2.0),
        mat::PAINT =>                    r("lamiera",          Bend,     1.6,  1.2,   900.0,  12.0, 40e3,     9.0,  99.0, 0.0, 0.0, 900.0, 3.0),
        mat::GLASS =>                    r("vetro",            Shatter,  0.4,  0.30,  2500.0, 1.4,  14e3,     0.20, 1.6,  0.0, 0.0, 30.0,  1.5),
        mat::IRON =>                     r("ferro",            Bend,     3.0,  2.2,   2600.0, 5.0,  40e3,     9.0,  99.0, 0.0, 0.0, 900.0, 3.0),
        mat::COAL =>                     r("carbone",          Crumble,  0.1,  0.15,  400.0,  0.5,  3e3,      0.20, 2.0,  0.0, 0.0, 0.6,   6.0),
        mat::EMBER =>                    r("brace"          ,  Splinter, 0.3,  0.4,   500.0,  1.3,  15e3,     0.24, 5.0,  0.0, 0.0, 8.0,   6.0),
        mat::SCORCH =>                   r("corazza cotta",    Chunk,    0.4,  0.7,   1500.0, 1.0,  30e3,     0.18, 4.0,  0.0, 0.0, 8.0,   4.0),
        mat::PLASTER | mat::PLASTER_B | mat::PLASTER_C | mat::PLASTER_D | mat::PLASTER_E | mat::PLASTER_F =>
                                         r("muro intonacato",  Chunk,    0.9,  0.8,   1500.0, 1.8,  90e3,     0.60, 3.8,  0.0, 0.0, 1.6,   2.0),
        mat::TILE =>                     r("coppi",            Shatter,  0.5,  0.35,  1300.0, 5.5,  30e3,     0.30, 2.0,  0.0, 0.0, 6.0,   2.0),
        // le chiome fermano poco e bruciano in fretta
        mat::LEAF | mat::LEAF_B =>       r("foglie",           Tuft,     0.05, 0.12,  8.0,    12.0, 9e3,      0.50, 99.0, 3.0, 0.5, 0.1,   30.0),
        mat::LEAF_C =>                   r("foglie secche",    Tuft,     0.05, 0.10,  6.0,    12.0, 9e3,      0.50, 99.0, 2.0, 0.2, 0.1,   30.0),
        mat::HAY =>                      r("fieno",            Tuft,     0.1,  0.35,  120.0,  1.5,  9e3,      0.50, 99.0, 5.0, 0.25, 0.05,  30.0),
        _ =>                             r("altro",            Pulp,     0.3,  0.6,   1000.0, 1.0,  20e3,     0.50, 99.0, 0.0, 0.0, 1.0,   30.0),
    }
}

/// Ferma qualcosa? Le chiome no: ci si passa in mezzo, e cadendo non si urtano con niente.
pub fn firm(m: u8) -> bool {
    !matches!(m, mat::AIR | mat::LEAF | mat::LEAF_B | mat::LEAF_C)
}

/// Quanta parte del colpo entra: tutta se penetra, quasi niente se la materia è più dura.
pub fn bite(pierce: f32, hard: f32) -> f32 {
    if pierce >= hard { 1.0 } else { (pierce / hard).powi(3) }
}
