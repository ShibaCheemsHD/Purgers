//! Simulazione del gioco, separata dalla grafica.
//!
//! `World::step` avanza a passo fisso dati i comandi dei giocatori e produce eventi da mostrare.
//! È fatta così per il co-op: chi ospita fa girare questo, gli altri mandano `Input`.
pub mod arms;
pub mod avalanche;
pub mod boon;
pub mod bot;
pub mod carnal;
pub mod chariot;
pub mod clime;
pub mod fauna;
pub mod traces;
mod climb;
pub mod breed;
pub mod crash;
pub mod crows;
pub mod lazarus;
pub mod locusts;
pub mod deck;
pub mod depot;
pub mod dash;
pub mod dig;
pub mod flayed;
pub mod skinned;
pub mod flea;
pub mod flora;
pub mod fly;
pub mod gait;
pub mod gloom;
pub mod brawn;
mod burrow;
mod gore;
pub mod hand;
pub mod hoarder;
pub mod hulk;
pub mod hurt;
pub mod home;
pub mod parish;
pub mod organ;
pub mod kite;
pub mod kiting;
pub mod macina;
pub mod mantice;
pub mod wheel;
pub mod bellows;
pub mod otre;
pub mod anatomy;
pub mod lair;
pub mod limp;
pub mod matter;
pub mod meadow;
pub mod mind;
pub mod miracle;
pub mod model;
pub mod nest;
pub mod outpost;
pub mod places;
pub mod plus;
pub mod path;
pub mod plan;
pub mod plow;
pub mod prop;
pub mod bastion;
pub mod quest;
pub mod pay;
pub mod erode;
pub mod foot;
pub mod scape;
pub mod shift;
pub mod site;
pub mod soil;
pub mod star;
mod stand;
pub mod supply;
pub mod swarm;
pub mod spit;
pub mod strain;
pub mod throat;
pub mod truss;
pub mod tumor;
pub mod vault;
pub mod war;
pub mod town;
pub mod warren;
pub mod voxel;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod scavi;

use bevy::math::{IVec3, Vec2, Vec3, vec3};
use flayed::{Flayed, SIZE, flat};
use flea::Flea;
use hoarder::Hoarder;
use matter::Break;
pub use nest::Kind;
use prop::Prop;
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::{
    ActiveCollisionTypes, ActiveHooks, Capsule, Collider, ColliderBuilder, ColliderHandle, Group as Mask, ImpulseJointHandle,
    InteractionGroups, InteractionTestMode, PhysicsWorld, Pose, QueryFilter, RigidBodyBuilder, RigidBodyHandle,
    SharedShape, SphericalJointBuilder,
};
use soil::{Firm, Land, Soil};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use swarm::{Portal, Rite};
use voxel::{Grid, mat};

pub const DT: f32 = 1.0 / 60.0;
const MAX_CHUNKS: usize = 220;
/// Quanti pezzi nuovi entrano nella fisica in un passo, circa: tre corpi interi.
const FRESH: usize = 20;
/// Fin dove si può camminare, dal centro.
pub const ARENA: f32 = soil::HALF - 5.0;
/// I nidi del campo prova: che nido è, dove sta, da che parte guarda l'ingresso.
pub const NESTS: [(Kind, Vec3, Vec3); 3] = [
    (Kind::Womb, Vec3::new(0.0, 0.0, -150.0), Vec3::Z),
    (Kind::Ossuary, Vec3::new(-130.0, 0.0, 110.0), Vec3::X),
    (Kind::Crypt, Vec3::new(130.0, 0.0, 110.0), Vec3::NEG_X),
];
/// Sotto questo peso, in kg, un pezzo non ferma chi cammina: lo si calcia via.
const LIGHT: f32 = 14.0;
/// Quanti incendi scaldano ciò che hanno attorno a ogni passo.
const KINDLE: usize = 3;
/// Da quanto lontano le fiamme possono toccare uno scorticato, in metri dal suo centro.
const BULK: f32 = 3.0;
/// Gradino che si sale camminando.
const STEP: f32 = 0.42;

const G_STATIC: Mask = Mask::GROUP_1;
const G_DEBRIS: Mask = Mask::GROUP_2;
const G_BODY: Mask = Mask::GROUP_3;
/// L'angelo a terra.
const G_LIMP: Mask = Mask::GROUP_4;

fn groups(a: Mask, b: Mask) -> InteractionGroups {
    InteractionGroups::new(a, b, InteractionTestMode::And)
}

/// Sotto questa misura un pezzo è solo polvere.
/// Sotto questi metri cubi un avanzo non resta: attaccato a una struttura si sbriciola subito, a terra quando si ferma.
const SCRAP: f32 = 0.020;
/// Fino a questi metri cubi un detrito fermo si sbriciola, ma con più calma.
const RUBBLE: f32 = 0.060;
/// Secondi da quando nasce un pezzo a quando può sbriciolarsi, per le due misure.
const FADE: [f32; 2] = [1.8, 9.0];
/// La carne resta di più, se no il mucchio sparisce mentre si forma.
const FADE_GORE: [f32; 2] = [14.0, 40.0];

/// Dopo quanti secondi un pezzo che pesa meno di questi chili dorme anche se si muove ancora un poco.
const CALM: f32 = 3.0;
const TWIG: f32 = 400.0;
/// E dopo quanti secondi vale per tutti, con più prudenza.
const OLD: f32 = 8.0;
/// Una maceria è posata se in tanti secondi non si è spostata di più di tanto (metri, radianti); e quanto le resta a ogni passo
/// del suo tremolio.
const SETTLED: f32 = 0.4;
const STAY: (f32, f32) = (0.05, 0.05);
const HUSH: f32 = 0.5;
/// E dopo quanti secondi così può addormentarsi, e con lei il mucchio.
const PERCHED: f32 = 1.0;
/// Fin qui, in chili, è un sasso: il resto, per la stessa regola, aspetta il triplo e non si frena.
const STONE: f32 = 6000.0;

fn min_cells(size: f32, kind: Break) -> usize {
    let vol = match kind {
        Break::Shatter => 0.0008,
        Break::Splinter | Break::Bend => 0.0015,
        _ => 0.0045,
    };
    ((vol / size.powi(3)) as usize).max(if vol < 0.002 { 3 } else { 8 })
}

pub struct Rng(u64);
impl Rng {
    pub fn new(s: u64) -> Rng {
        Rng(s.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// -1..1
    pub fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

/// Un pezzo visibile: la grafica disegna questi e basta.
pub struct Body {
    pub id: u32,
    pub grid: Grid,
    pub pose: Pose,
    pub prev: Pose,
    /// Pietrificato: si vede tutto di sale.
    pub salt: bool,
    /// Ingrandito: un suo punto `p` si vede in `p * k + base`.
    pub lens: Option<(f32, Vec3)>,
    /// Da chi si è staccato, o 0: finché non ha la sua superficie al suo posto si vede ancora quello.
    pub from: u32,
}
impl Body {
    pub fn new(id: u32, grid: Grid, pose: Pose) -> Body {
        Body { id, grid, pose, prev: pose, salt: false, lens: None, from: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snd {
    /// Una materia colpita, o un suo pezzo che cade.
    Hit(u8),
    Fall(u8),
    Shot,
    Slug,
    Plate,
    Flesh,
    Stone,
    Crack,
    Roar,
    Grunt,
    Groan,
    Whoosh,
    Thud,
    Splat,
    Boom,
    Crumble,
    Glass,
    Wood,
    Metal,
    Flame,
    /// Vapore sotto pressione.
    Steam,
    /// La pulce che avvisa le altre, e lo scorticato che chiama il branco.
    Trill,
    Call,
    /// Zona purificata.
    Bell,
    /// Il montacarichi: motore e catene.
    Winch,
    /// Il serbatoio nuovo che si aggancia, e il tamburo che si apre, gira e si chiude.
    Latch,
    Drum,
}

/// Cosa è successo in questo passo: particelle, suoni, scritte.
pub enum Ev {
    Voxels {
        cells: Vec<(Vec3, u8)>,
        size: f32,
        dir: Vec3,
        force: f32,
    },
    Tracer {
        player: usize,
        to: Vec3,
        heavy: bool,
        hit: bool,
    },
    Sound(Snd, Vec3, f32),
    /// Un avviso per chi gioca.
    Label(String),
    /// Che cosa è successo a un nemico preciso: interessa solo nel campo prova.
    Note(String),
    Severed(Vec3),
    Burst(Vec3),
    Died(Vec3, bool),
    Dust(Vec3, f32),
    /// Una lingua d'aria che corre da qui a lì: secondi che ci mette, e quanto è larga.
    Draft { from: Vec3, to: Vec3, time: f32, wide: f32 },
    /// Un pezzo di qualcosa è arrivato a terra: di che materia, e quanto conta da 0 a 1.
    Fell { at: Vec3, m: u8, bulk: f32 },
    Thud(Vec3, f32),
    Step(Vec3, f32),
    Hurt,
    /// Fiamme che escono da questi punti.
    Fire(Vec<Vec3>),
    /// Un colpo arriva su qualcosa: materia, verso della superficie, verso e forza del colpo. Dice a schermo e suoni
    /// che cosa ha toccato; `foe` se è un nemico.
    Impact {
        at: Vec3,
        n: Vec3,
        dir: Vec3,
        m: u8,
        force: f32,
        foe: bool,
    },
    /// Il colpo rimbalza: scintille verso `dir`.
    Sparks(Vec3, Vec3),
    /// Lingua di fuoco dell'arma.
    Jet {
        player: usize,
        to: Vec3,
    },
    Blast(Vec3),
    /// Un fulmine cade in questo punto.
    Bolt(Vec3),
    /// Uno stormo si alza da qui.
    Flock(Vec3),
    /// Una pacca dell'angelo a una bestia, la quantesima di fila; e il verso di una bestia per conto suo.
    Pet(Vec3, fauna::Breed, u32),
    Bleat(Vec3, fauna::Breed),
    /// La lama manda in cielo una bestia, o un corvo; un colpo dell'angelo che a una bestia non fa niente; una bestia
    /// spiaccicata da ciò che crolla.
    Ascend(Vec3, Option<fauna::Breed>),
    Spared(Vec3),
    Squish(Vec3, fauna::Breed),
    /// Sfiato della Caldaia, potenza 0..1.
    Steam {
        player: usize,
        power: f32,
    },
    /// La carne di `body` rientra in `at` verso `dir`, e l'onda si allarga; `deep` in metri.
    Dent {
        body: u32,
        at: Vec3,
        dir: Vec3,
        deep: f32,
    },
    /// Raccolte munizioni in questo punto.
    Supplied(Vec3),
    /// Grilletto premuto senza più un colpo, neanche di scorta.
    Dry,
    /// La lama ha preso qualcosa.
    Cut(Vec3),
    /// Chi carica col Raschiatoio ha travolto qualcuno.
    Shove {
        at: Vec3,
        dir: Vec3,
    },
    /// La lama spinta sta staccando sporco; `load` = quanto è grosso il rotolo, 0..1.
    Peel {
        at: Vec3,
        dir: Vec3,
        load: f32,
        half: f32,
    },
    /// La lama si schianta a terra dall'alto.
    Slam {
        at: Vec3,
        dir: Vec3,
    },
    /// Il rotolo parte.
    Hurl {
        at: Vec3,
        dir: Vec3,
        load: f32,
    },
    /// Un tratto del corridoio aperto dal Punzone.
    Bore {
        from: Vec3,
        to: Vec3,
    },
    /// Il rotolo si spacca.
    Splat {
        at: Vec3,
        load: f32,
    },
    /// Una chiazza finita salta via; `streak` = quante di fila, da 1.
    Patch {
        at: Vec3,
        streak: usize,
    },
    /// Colpo d'ala, da dove parte.
    Wing(Vec3),
    /// Lo scatto: da dove, verso dove, e se ha schivato un colpo all'ultimo.
    Dash { at: Vec3, way: Vec3, clean: bool },
    /// Il volo: le ali si aprono, sfonda qualcosa di materia `m`, ci si pianta contro.
    Unfurl {
        at: Vec3,
        dir: Vec3,
    },
    Smash {
        at: Vec3,
        dir: Vec3,
        m: u8,
    },
    Crash {
        at: Vec3,
        dir: Vec3,
    },
    Purified(Vec3),
    /// Chi gioca arriva dal cielo e tocca terra.
    Landed(Vec3),
    Miracle(miracle::Sign),
    /// La Mano, e gli altri miracoli giganti.
    Hand(hand::Sign),
    Star(star::Sign),
    Organ(organ::Sign),
    Chariot(chariot::Sign),
    Lazarus(lazarus::Sign),
}

/// Come un colpo lascia il corpo che uccide.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// Lo buca e lo butta a terra, intero.
    Pierce,
    /// Lo taglia in due.
    Cut,
    /// Lo fa a pezzi: solo ciò che esplode davvero.
    Burst,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub way: Way,
    /// Cratere sui corpi e, più largo, sulle strutture.
    pub radius: f32,
    pub wide: f32,
    pub power: f32,
    /// Spinta.
    pub force: f32,
    /// Fino a che durezza entra: vedi `matter::Matter::hard`.
    pub pierce: f32,
    /// Fin dove arrivano le crepe.
    pub crack: f32,
    pub heat: f32,
}
pub const BURST: Shot =
    Shot { way: Way::Pierce, radius: 0.11, wide: 0.14, power: 1.3, force: 1.0, pierce: 1.0, crack: 0.34, heat: 0.0 };
pub const SLUG: Shot =
    Shot { way: Way::Pierce, radius: 0.22, wide: 0.30, power: 2.6, force: 6.0, pierce: 2.5, crack: 0.80, heat: 0.0 };
pub const FLAME: Shot =
    Shot { way: Way::Pierce, radius: 0.12, wide: 0.10, power: 0.12, force: 0.2, pierce: 0.35, crack: 0.0, heat: 0.45 };
pub const BLAST: Shot =
    Shot { way: Way::Burst, radius: 0.45, wide: 0.62, power: 4.5, force: 12.0, pierce: 2.2, crack: 1.35, heat: 0.6 };
/// Quanto rientra la carne sotto un colpo, in metri.
pub fn dent(force: f32) -> f32 {
    0.034 * force.powf(0.62)
}
/// Una molla che scatta con un colpo e torna a zero.
#[derive(Clone, Copy, Default)]
pub struct Give {
    pub at: Vec3,
    pub vel: Vec3,
}
impl Give {
    pub fn run(&mut self, stiff: f32, brake: f32, most: f32, dt: f32) {
        self.vel += (-self.at * stiff - self.vel * brake) * dt;
        self.at = (self.at + self.vel * dt).clamp_length_max(most);
    }
}
/// Un nemico pesante che passa attraverso qualcosa.
const RAM: Shot =
    Shot { way: Way::Burst, radius: 0.95, wide: 0.95, power: 6.0, force: 8.0, pierce: 2.6, crack: 1.3, heat: 0.0 };

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Arm {
    #[default]
    Burst,
    Slug,
    Flame,
    Blast,
    /// Primaria: la Caldaia.
    Boiler,
    /// Secondaria: il Punzone.
    Punch,
    /// Corpo a corpo: il Raschiatoio.
    Scraper,
}
impl Arm {
    /// Ciò che porta chi gioca. Le prime quattro sono solo armi di misura, per test e prove automatiche.
    pub const KIT: [Arm; 3] = [Arm::Boiler, Arm::Punch, Arm::Scraper];
    pub fn shot(self) -> &'static Shot {
        match self {
            Arm::Burst => &BURST,
            Arm::Slug => &SLUG,
            Arm::Flame => &FLAME,
            Arm::Blast => &BLAST,
            Arm::Boiler => &BURST,
            Arm::Punch => &arms::PUNCH,
            Arm::Scraper => &arms::BLADE,
        }
    }
    /// Secondi tra un colpo e l'altro.
    pub fn pause(self) -> f32 {
        match self {
            Arm::Burst => 0.105,
            Arm::Slug => 0.85,
            Arm::Flame => 0.05,
            Arm::Blast => 1.3,
            Arm::Boiler => 0.115,
            Arm::Punch => 0.42,
            Arm::Scraper => 0.1,
        }
    }
}

/// Pezzi che passano alla fisica, uniti da articolazioni (a, b, punto in a, punto in b).
pub struct Group {
    pub items: Vec<(Grid, Pose)>,
    pub links: Vec<(usize, usize, Vec3, Vec3)>,
    pub vel: Vec3,
    pub ang: Vec3,
}

#[derive(Default)]
pub struct Out {
    pub ev: Vec<Ev>,
    pub groups: Vec<Group>,
    /// (punto, direzione, velocità)
    pub smash: Vec<(Vec3, Vec3, f32)>,
    /// (spinta, danno)
    pub hurt: Vec<(Vec3, f32)>,
}

pub trait WallProbe {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)>;
    /// Quota del terreno sotto un punto.
    fn ground(&self, _p: Vec3) -> f32 {
        0.0
    }
    /// Di che materia è fatto un punto; 0 è aria.
    fn what(&self, _p: Vec3) -> u8 {
        0
    }
}

/// Tiene la base di un corpo sul terreno. Se il terreno manca di colpo il corpo resta in aria e scende.
fn follow(base: &mut f32, y: &mut f32, ground: f32, dt: f32) {
    let was = *base;
    *base += (ground - was).clamp(-9.0 * dt, 9.0 * dt);
    // chi è in volo non sale e scende col terreno che ha sotto
    if *y > 1.0 {
        *y = (*y - (*base - was)).max(1.0);
    }
}

pub struct Chunk {
    pub body: Body,
    rb: RigidBodyHandle,
    vel: Vec3,
    spin: Vec3,
    /// Ha foglie, e quando gliene sono state strappate l'ultima volta.
    leafy: bool,
    plucked: f32,
    /// Frenato a un passo dal muro (`brake`): come andava, come va, e da quando. La botta vera arriva dopo.
    held: Option<(Vec3, Vec3, f32)>,
    /// Fino a quando non conta altre botte: quella appena presa si smaltisce in più passi.
    numb: f32,
    /// Ciò che gli appoggi gli stanno dando, in m/s²: zero in volo libero. Smussato su qualche passo, o conterebbe il tremolio.
    load: Vec3,
    /// La stessa spinta, di questo solo passo.
    jolt: Vec3,
    /// Materia più presente: decide suono, attrito e come si spezza.
    main: u8,
    splits: u8,
    age: f32,
    /// Solo la carne: i punti con cui tocca terra, e da quanto è ferma.
    tips: Vec<Vec3>,
    rest: f32,
    /// Dove sta, e da quanti secondi non se ne allontana.
    perch: (Pose, f32),
    /// Quante volte, da quando è fermo, si è guardato se regge (`poise`).
    looks: u8,
    /// Quante volte ha già ceduto lui, o il pezzo da cui viene (`give_way`).
    given: u8,
    /// Per quanto ancora si considera incastrato (`crash::pinched`).
    pinch: f32,
}
struct Link {
    joint: ImpulseJointHandle,
    ends: [(u32, Vec3); 2],
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub mv: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub sprint: bool,
    pub aim: bool,
    pub fire: bool,
    /// Tasto destro col Raschiatoio in mano: finché è premuto si carica.
    pub heavy: bool,
    pub reload: bool,
    /// Avvolge una garza: appena premuto.
    pub mend: bool,
    /// Colpo d'ala: appena premuto.
    pub dash: bool,
    /// Lo stesso tasto finché resta giù: tenendolo si vola.
    pub wings: bool,
    /// Tasto per usare ciò che si ha davanti.
    pub hand: bool,
    /// Chiama la stazione di rifornimento: appena premuto.
    pub call: bool,
    /// Tasto destro premuto, qualunque cosa faccia l'arma in mano: esce dal lancio.
    pub right: bool,
    /// Entra nel lancio dei miracoli, o ne esce: appena premuto.
    pub halo: bool,
    /// Tasto 1-4 appena premuto, o zero.
    pub digit: u8,
    /// Scatti di rotella in questo passo, in giù positivi.
    pub turn: i8,
    pub arm: Arm,
    /// Raggio di mira: parte dalla telecamera di chi gioca.
    pub ray_o: Vec3,
    pub ray_d: Vec3,
}

pub struct Player {
    pub pos: Vec3,
    pub prev: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub aim: bool,
    pub arm: Arm,
    pub cd: f32,
    pub hp: f32,
    pub since_hurt: f32,
    /// Parti ferite e garze: vedi `hurt`.
    pub hurt: hurt::Wounds,
    /// Verso dove sta chi l'ha colpito per ultimo, in piano; zero se non si sa.
    pub bite: Vec3,
    /// Quanto le ombre al bordo della zona l'hanno già preso, 0..1.
    pub gloom: f32,
    /// Il buio di una cantina sugli occhi, 1..0.
    pub dark: f32,
    pub grounded: bool,
    /// Sta scendendo dal deposito: toccando terra fa un cratere.
    pub drop: bool,
    /// Secondi da quando ha perso il terreno, e per cui vale ancora un salto o un colpo chiesto un attimo prima.
    pub air: f32,
    /// Muco che incolla le gambe, 1..0: un colpo d'ala lo strappa via.
    pub mire: f32,
    /// Per quanti secondi ancora passa in mezzo alla carne morta, che lo rallenta soltanto: vedi `walk`.
    pub wade: f32,
    /// Botta dell'atterraggio, 1..0: finché dura si cammina a fatica.
    pub jar: f32,
    want_jump: f32,
    want_fire: f32,
    pub since_shot: f32,
    /// Lo scatto in corso.
    pub rush: Option<dash::Rush>,
    /// Quanto lo stanno premendo: vedi `strain`.
    pub strain: strain::Strain,
    /// Arma che aveva in mano al passo prima.
    held: Arm,
    pub kit: arms::Kit,
    pub halo: miracle::Halo,
    /// A terra, buttato giù da una botta o morto: finché c'è non comanda chi gioca.
    pub limp: Option<limp::Limp>,
    /// Secondi per cui una botta non lo butta giù di nuovo.
    steady: f32,
    /// Corteccia dell'albero cavo: danni che assorbe prima della vita.
    pub bark: f32,
    /// Il salto di una Caduta: finché dura non comanda chi gioca, e niente lo ferisce.
    pub leap: Option<miracle::Leap>,
    /// Sta volando: vedi `fly`. E da quanto tiene premuto il tasto.
    pub fly: Option<fly::Fly>,
    hold: f32,
}

/// Passo, corsa e passo in mira di chi gioca, in m/s: una corazza che pesa. Deep Rock Galactic sta a 3 e 4,35.
pub const WALK: f32 = 2.8;
pub const RUN: f32 = 5.1;
pub const CREEP: f32 = 1.8;
/// Velocità minima appena si preme un tasto.
const FIRST: f32 = 1.2;
/// Slancio del salto e gravità: basso e pesante, ma scavalca le stesse cose di prima.
const JUMP: f32 = 6.0;
const FALL: f32 = 17.5;

/// Come si comporta un nemico: fermo da studiare, o all'attacco.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Dummy,
    Fight,
}
/// Angolo riportato tra -PI e PI.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Nothing,
    Flayed(usize, flayed::Bit),
    /// Uno scorticato cresciuto con Golia.
    Flea(usize, flea::Bit),
    Otre(usize),
    Kite(usize, kiting::Hit),
    Wheel(usize, wheel::Hit),
    Bellows(usize, bellows::Hit),
    Hoarder(usize, hoarder::Hit),
    Portal(usize),
    /// Un petalo o il boccone di una gola: nido, gola, corpo colpito.
    Throat(usize, usize, u32),
    Prop(usize),
    Chunk(usize),
    Ground,
}

pub struct World {
    pub phys: PhysicsWorld,
    pub players: Vec<Player>,
    /// Branco di scorticati, solo i vivi.
    pub pack: Vec<Flayed>,
    pub kills: usize,
    /// Sciame di pulci, solo le vive.
    pub fleas: Vec<Flea>,
    pub squashed: usize,
    /// Rigattieri, solo i vivi.
    pub hoard: Vec<Hoarder>,
    pub junked: usize,
    pub rite: Option<Rite>,
    pub portals: Vec<Portal>,
    pub nests: Vec<nest::Nest>,
    pub miracles: miracle::Miracles,
    /// Il tempo che fa, i fulmini appena caduti e quando tocca al prossimo.
    pub air: clime::Air,
    pub bolts: Vec<clime::Bolt>,
    brew: f32,
    /// Corvi e bestie: solo nel turno.
    pub fauna: fauna::Fauna,
    /// Casse di munizioni, e la stazione che si chiama dal cielo.
    pub boxes: Vec<supply::Crate>,
    /// Rotoli di sporco in corsa.
    pub rolls: Vec<plow::Roll>,
    bores: Vec<arms::Bore>,
    /// Chiazze chiuse di fila, e secondi per chiuderne un'altra.
    pub streak: (u32, f32),
    pub station: supply::Station,
    /// Tutti nutriti come sullo sporco, tutti corazzati: lo fanno le strutture della guerra.
    pub curse: (bool, bool),
    /// Il turno in corso; niente nel deposito e nel campo prova.
    pub shift: Option<shift::Shift>,
    /// Metà misura della stanza da cui non si esce: c'è solo nel deposito.
    pub fence: Option<Vec3>,
    pub hands: Vec<hand::Hand>,
    pub stars: Vec<star::Star>,
    /// Colpi in aria e pozze degli scorticati che sparano, e quanto manca perché ne tocchi a un altro.
    pub spits: Vec<spit::Spit>,
    pub pools: Vec<spit::Pool>,
    hush: f32,
    pub organs: Vec<organ::Organ>,
    /// I massi scagliati dai miracoli trasformati.
    pub hurled: Vec<plus::Shell>,
    pub balls: Vec<avalanche::Ball>,
    pub chariots: Vec<chariot::Chariot>,
    pub soldiers: Vec<lazarus::Soldier>,
    /// Colture, erba e sottobosco.
    pub meadow: meadow::Meadow,
    pub soil: Soil,
    /// La sagoma fisica di ogni stampo: le copie intatte ne usano una sola.
    shells: std::collections::HashMap<usize, SharedShape>,
    pub paths: path::Paths,
    /// Dove si sale a prendere ciascun giocatore, quando sta in cima a qualcosa.
    rungs: Vec<climb::Rungs>,
    /// Meta del giocatore automatico: le strade portano anche lì.
    pub beacon: Option<Vec3>,
    /// La campana del borgo che suona: dove, e da quanto.
    pub toll: Option<(Vec3, f32)>,
    /// Le lastre del terreno nella fisica.
    /// Le gallerie attorno a ogni nido, nello stesso ordine.
    pub warrens: Vec<warren::Warren>,
    /// Le pareti delle gallerie.
    caves: dig::Caves,
    floor: Vec<ColliderHandle>,
    /// Pezzi scagliati dal rigattiere: chi sono e da quanto volano.
    pub flung: Vec<(u32, f32)>,
    /// Secondi prima del prossimo rito.
    pub calm: f32,
    pub otri: Vec<otre::Otre>,
    /// Aquiloni, solo i vivi.
    pub kites: Vec<kiting::Kite>,
    pub wheels: Vec<wheel::Wheel>,
    pub bellows: Vec<bellows::Bellows>,
    /// Solo da guardare, ferme; quella viva sta in `wheels`.
    pub macine: Vec<macina::Macina>,
    /// Le razze di scorticato di ogni nido, nello stesso ordine dei nidi. Chi non nasce da un nido pesca fra tutte.
    pub breeds: Vec<[std::sync::Arc<flayed::Kind>; breed::LITTER]>,
    /// Chi sta per comparire: dove, se è uno scorticato, e che cosa sa.
    pub due: Vec<(Vec3, bool, mind::Mind, Option<usize>)>,
    /// Quando si chiude l'ultima orda partita da un nido.
    pub close: f32,
    /// Quante orde sono partite dai nidi avvisati.
    pub stirred: usize,
    pub props: site::Props,
    pub tick: u32,
    /// Pezzi staccati che aspettano di entrare nella fisica.
    queue: std::collections::VecDeque<Group>,
    pub chunks: Vec<Chunk>,
    links: Vec<Link>,
    /// Carcasse grandi: i loro pezzi, dov'erano mezzo secondo fa, da quanto si muovono.
    hulls: Vec<(Vec<u32>, Vec3, f32)>,
    /// Ciò che si è rotto ma non ancora staccato.
    hinges: Vec<crash::Hinge>,
    /// Conti sulla stabilità in corso.
    sums: Vec<stand::Sum>,
    /// Lo stesso conto, per un pezzo caduto che si è fermato alto.
    poised: Option<stand::Poise>,
    pub rng: Rng,
    pub time: f32,
    ids: u32,
    /// Chi si sta rompendo adesso: i pezzi che nascono sono suoi (`Body::from`).
    parent: u32,
    pub ev: Vec<Ev>,
}

/// Che suono fa una materia: colpita, o quando cade a terra. Come suona ognuna lo decide `view/sound`.
fn knock(m: u8, fall: bool) -> Snd {
    if fall { Snd::Fall(m) } else { Snd::Hit(m) }
}

/// Sposta l'origine di un pezzo nel suo baricentro, senza muoverlo.
fn pivot(grid: &mut Grid, pose: &mut Pose) {
    let c = grid.centroid();
    pose.translation = pose.transform_point(c);
    grid.origin -= c;
    grid.home += c;
}

/// Metri al secondo verso l'alto che può prendere un pezzo appena nato da un crollo.
const HOP: f32 = 2.0;
/// Chili che uno scoppio riesce a lanciare: oltre, la stessa spinta si divide su più peso.
const HEAVE: f32 = 800.0;

/// Molto più sottile che largo.
fn slabby(g: &Grid) -> bool {
    let mut d = g.dims.to_array();
    d.sort();
    d[0] * 5 < d[1] * 2
}

/// Il fuoco avanza ogni sei passi; ognuno ha il suo turno, così cento incendi non cadono tutti nello stesso passo.
fn turn(id: u32, tick: u32) -> bool {
    id.wrapping_add(tick) % 6 == 0
}

/// Lo sfasamento di ognuno, da sommare a un tempo. Il numero intero è troppo grande per un f32: il tempo ci sparirebbe dentro
/// e chi ondeggia andrebbe a scatti, sempre peggio a ogni partita.
pub fn own(id: u32) -> f32 {
    (id & 0xfff) as f32
}

/// Ogni mondo numera i suoi pezzi da un punto diverso: passando da uno all'altro la grafica non li confonde.
#[cfg(not(test))]
fn block() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    (NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 4000) << 20
}
/// Nelle prove ogni filo conta per conto suo: dai numeri dipendono turni e tremolii, e una prova non deve cambiare esito
/// secondo quali altre sono passate prima. `MONDO=n` parte da un altro numero, per vedere quanto conta la fortuna.
#[cfg(test)]
fn block() -> u32 {
    std::thread_local!(static NEXT: std::cell::Cell<u32> = std::cell::Cell::new(std::env::var("MONDO").map_or(0, |n| n.parse().unwrap())));
    (NEXT.replace(NEXT.get() + 1) % 4000) << 20
}

impl World {
    pub fn new(players: usize) -> World {
        let mut phys = PhysicsWorld::new();
        phys.gravity = vec3(0.0, -13.0, 0.0);
        phys.integration_parameters.dt = DT;
        // seguire i pezzi veloci costava metà della fisica: ci pensa `brake`, con un raggio solo
        phys.integration_parameters.max_ccd_substeps = 0;
        // due pezzi appena rotti si incastrano ancora uno nell'altro: il motore li separa piano, se no quella che è solo una
        // sovrapposizione diventa corsa, e mezzo tetto parte verso l'alto
        phys.integration_parameters.normalized_max_corrective_velocity = 1.0;
        let mut w = World {
            players: (0..players)
                .map(|i| Player {
                    pos: vec3(i as f32 * 1.5, 0.0, 5.0),
                    prev: vec3(i as f32 * 1.5, 0.0, 5.0),
                    vel: Vec3::ZERO,
                    yaw: 0.0,
                    pitch: 0.0,
                    aim: false,
                    arm: Arm::Burst,
                    cd: 0.0,
                    hp: 100.0,
                    since_hurt: 99.0,
                    limp: None,
                    hurt: Default::default(),
                    steady: 0.0,
                    bark: 0.0,
                    bite: Vec3::ZERO,
                    gloom: 0.0,
                    dark: 0.0,
                    mire: 0.0,
                    wade: 0.0,
                    grounded: true,
                    drop: false,
                    air: 0.0,
                    jar: 0.0,
                    want_jump: 0.0,
                    want_fire: 0.0,
                    since_shot: 99.0,
                    rush: None,
                    strain: Default::default(),
                    held: Arm::Burst,
                    kit: Default::default(),
                    halo: Default::default(),
                    leap: None,
                    fly: None,
                    hold: 0.0,
                })
                .collect(),
            pack: vec![],
            kills: 0,
            fleas: vec![],
            squashed: 0,
            hoard: vec![],
            junked: 0,
            rite: None,
            portals: vec![],
            nests: vec![],
            miracles: Default::default(),
            air: Default::default(),
            bolts: vec![],
            brew: 0.0,
            fauna: Default::default(),
            boxes: vec![],
            rolls: vec![],
            bores: vec![],
            streak: (0, 0.0),
            station: Default::default(),
            shift: None,
            curse: (false, false),
            fence: None,
            hands: vec![],
            stars: vec![],
            spits: vec![],
            pools: vec![],
            hush: 0.0,
            organs: vec![],
            hurled: vec![],
            balls: vec![],
            chariots: vec![],
            soldiers: vec![],
            meadow: Default::default(),
            shells: Default::default(),
            soil: Soil::default(),
            paths: Default::default(),
            rungs: vec![],
            beacon: None,
            toll: None,
            warrens: vec![],
            caves: Default::default(),
            floor: vec![],
            flung: vec![],
            calm: swarm::CALM,
            otri: vec![],
            kites: vec![],
            wheels: vec![],
            bellows: vec![],
            macine: vec![],
            breeds: vec![],
            due: vec![],
            stirred: 0,
            close: -99.0,
            props: Default::default(),
            tick: 0,
            queue: Default::default(),
            chunks: vec![],
            links: vec![],
            hulls: vec![],
            hinges: vec![],
            sums: vec![],
            poised: None,
            rng: Rng::new(7),
            time: 0.0,
            ids: block(),
            parent: 0,
            phys,
            ev: vec![],
        };
        w.lay();
        // porta e finestra: (x0, x1, y0, y1)
        let holes = [(1.6, 2.9, -1.0, 2.3), (5.2, 6.4, 1.2, 2.3)];
        w.add(vec3(4.0, 0.0, 0.0), 0.0, prop::brick_wall(8.8, 3.6, &holes, 3));
        w.add(vec3(12.4, 0.0, 0.0), FRAC_PI_2, prop::brick_wall(5.0, 3.2, &[(1.6, 2.8, 1.1, 2.1)], 8));
        w.phys.detect_collisions(&(), &());
        w
    }

    /// Campo prova: un blocco per ogni materia davanti, dietro le strutture miste.
    pub fn range(mode: Mode, players: usize) -> World {
        let mut w = World::new(players);
        w.clear();
        for (k, m) in prop::SAMPLES.into_iter().enumerate() {
            let (edge, g) = prop::sample(m);
            w.add(vec3(-9.3 + k as f32 * 2.4 - edge, 0.0, -2.5 - edge), 0.0, g);
        }
        for (x, z, g) in [
            (-10.2, -10.5, prop::shed()),
            (-5.4, -10.5, prop::portal()),
            (0.0, -10.2, prop::greenhouse()),
            (2.6, -11.6, prop::sandbox()),
            (7.6, -11.6, prop::tower()),
            (12.2, -9.6, prop::container()),
        ] {
            w.add(vec3(x, 0.0, z), 0.0, g);
        }
        w.spawn_flayed(vec3(4.6, 0.0, 0.4), std::f32::consts::PI + 0.5, mode);
        w.spawn_flea(vec3(2.9, 0.0, 1.4), std::f32::consts::PI + 0.3, mode);
        w.add(
            vec3(-4.0, 0.0, -16.0),
            0.0,
            prop::brick_wall(8.8, 3.6, &[(1.6, 2.9, -1.0, 2.3), (5.2, 6.4, 1.2, 2.3)], 3),
        );
        let lids = NESTS.iter().flat_map(|n| n.0.plan().turn(bevy::math::vec2(n.2.x, n.2.z)).lids());
        lair::warm(lids.map(|l| l.2).collect());
        for (kind, at, dir) in NESTS {
            w.spawn_nest(kind, at, dir);
        }
        w.lay();
        w
    }

    /// Mette nella fisica il terreno com'è ora.
    pub(crate) fn lay(&mut self) {
        self.paths.lay(&self.soil);
        self.bury();
        for c in std::mem::take(&mut self.floor) {
            self.phys.remove_collider(c);
        }
        let mut put = |c: ColliderBuilder| {
            let c = c.friction(0.9).collision_groups(groups(G_STATIC, G_DEBRIS | G_LIMP));
            self.floor.push(self.phys.insert_collider(c, None));
        };
        if self.soil.flat() {
            put(ColliderBuilder::cuboid(soil::HALF, 1.0, soil::HALF).translation(vec3(0.0, -1.0, 0.0)));
            return;
        }
        (0..soil::SLABS * soil::SLABS).for_each(|k| put(self.soil.collider(k)));
        // attorno alla zona coi dislivelli resta piatto
        let (h, w) = (soil::HALF, 12.0);
        for s in [-1.0, 1.0] {
            put(ColliderBuilder::cuboid(w, 1.0, h + 2.0 * w).translation(vec3(s * (h + w), -1.0, 0.0)));
            put(ColliderBuilder::cuboid(h, 1.0, w).translation(vec3(0.0, -1.0, s * (h + w))));
        }
        self.shore();
    }

    pub fn add(&mut self, at: Vec3, yaw: f32, grid: Grid) -> usize {
        self.add_leaning(at, yaw, 0.0, grid)
    }
    /// Come `add`, col lato lungo inclinato di `lean` radianti: muretti e siepi seguono il pendio.
    pub fn add_leaning(&mut self, at: Vec3, yaw: f32, lean: f32, grid: Grid) -> usize {
        self.ids += 1;
        let mut prop = Prop::new(self.ids, at, yaw, grid);
        prop.body.pose.rotation *= bevy::math::Quat::from_rotation_z(lean);
        // anche la posa di prima: chi sta fermo non la riallinea mai, e disegnato a metà fra le due traballava a ogni fotogramma
        prop.body.prev = prop.body.pose;
        let g = &prop.body.grid;
        let made = || crash::planted(g).unwrap_or_else(|| SharedShape::ball(0.01));
        let shell = match g.twin() {
            Some(t) => self.shells.entry(t).or_insert_with(made).clone(),
            None => made(),
        };
        // i cubetti della sagoma contano da zero, la forma comincia dove vuole: senza questo spostamento ogni albero aveva
        // un doppione invisibile qualche metro più in là
        let col = ColliderBuilder::new(shell)
            .position(prop.body.pose * Pose::from_translation(g.origin))
            .friction(0.8)
            .collision_groups(groups(G_STATIC, G_DEBRIS | G_LIMP));
        prop.collider = Some(self.phys.insert_collider(col, None));
        prop.root(|p| self.soil.at(p), self.soil.flat());
        prop.body.grid.lost();
        prop.body.grid.lair = true;
        self.props.push(prop);
        self.props.len() - 1
    }

    /// Uno scorticato in più.
    pub fn spawn_flayed(&mut self, at: Vec3, yaw: f32, mode: Mode) {
        self.spawn_bred(None, at, yaw, mode);
    }
    /// Uno di una razza del nido `nest`, o di tutti i nidi insieme se gira per conto suo.
    pub fn spawn_bred(&mut self, nest: Option<usize>, at: Vec3, yaw: f32, mode: Mode) {
        let kind = self.breed(nest);
        self.pack.push(Flayed::new(kind, self.soil.on(at), yaw, mode, &mut self.ids, &mut self.rng));
    }
    pub(super) fn breed(&mut self, nest: Option<usize>) -> std::sync::Arc<flayed::Kind> {
        if self.breeds.is_empty() {
            // `RAZZE=1`: le prove senza nidi girano con corpi generati invece che con quello di prima
            #[cfg(test)]
            if std::env::var("RAZZE").is_ok() {
                static SOME: std::sync::OnceLock<Vec<[std::sync::Arc<flayed::Kind>; breed::LITTER]>> = std::sync::OnceLock::new();
                let all = SOME.get_or_init(|| (0..3).map(|s| breed::litter(s, false)).collect());
                let k = self.ids as usize / 7;
                return all[k % 3][k / 3 % breed::LITTER].clone();
            }
            return flayed::Kind::first();
        }
        let n = nest.filter(|n| *n < self.breeds.len()).unwrap_or_else(|| (self.rng.f() * self.breeds.len() as f32) as usize % self.breeds.len());
        self.breeds[n][(self.rng.f() * breed::LITTER as f32) as usize % breed::LITTER].clone()
    }
    /// Un branco che arriva da lontano, davanti a chi gioca.
    pub fn spawn_pack(&mut self, n: usize, mode: Mode) {
        let p = &self.players[0];
        let front = bevy::math::Quat::from_rotation_y(p.yaw);
        let c = p.pos;
        for i in 0..n {
            let (row, col) = ((i / 3) as f32, (i % 3) as f32 - 1.0);
            let j = vec3(self.rng.s(), 0.0, self.rng.s()) * 0.4;
            let mut at = c + front * (vec3(col * 2.1 + row * 0.7, 0.0, -13.0 - row * 2.2) + j);
            at = self.soil.on(vec3(at.x, 0.0, at.z).clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA)));
            // mai dentro una struttura
            for _ in 0..12 {
                match self.props.probe(at, 0.8, 0.1, 1.2) {
                    Some((push, _)) => at += push + front * vec3(0.0, 0.0, 0.5),
                    None => break,
                }
            }
            let d = c - at;
            self.spawn_flayed(at, (-d.x).atan2(-d.z), mode);
        }
    }

    /// Ferite inferte a un giocatore nell'ultimo passo.
    fn wound(&mut self, who: usize, out: &mut Out) {
        if self.parry(who, out) {
            return;
        }
        let least = if self.shift.is_some() { 0.0 } else { 1.0 };
        for (push, dmg) in std::mem::take(&mut out.hurt) {
            let p = &mut self.players[who];
            if p.hp <= 0.0 || p.drop || p.leap.is_some() || p.veiled() {
                continue;
            }
            p.vel += push;
            // i morsetti scuotono ma non tolgono i piedi da terra: se no sotto uno sciame non si comanda più niente
            if push.length() > 1.5 {
                p.grounded = false;
                p.pos.y += 0.05;
            }
            // la corteccia si strappa prima della pelle
            let soak = p.bark.min(dmg);
            p.bark -= soak;
            let dmg = self.lodge(who, dmg - soak, out);
            let p = &mut self.players[who];
            p.hp = (p.hp - dmg).max(least); // si muore solo durante un turno
            p.hurt.last = dmg + if p.since_hurt < 0.8 { p.hurt.last } else { 0.0 };
            p.since_hurt = 0.0;
            p.strain.struck(dmg);
            p.bite = (-push).with_y(0.0).normalize_or_zero();
            out.ev.push(Ev::Hurt);
            out.ev.push(Ev::Sound(Snd::Thud, p.pos, 1.0));
            let (dead, steady) = (p.hp <= 0.0, p.steady > 0.0);
            if dead || push.length() > limp::TOPPLE && !steady {
                // chi muore di un morso cade comunque dalla parte opposta
                self.floor_him(who, if push.length() < 3.0 { -self.players[who].bite * 3.0 } else { push });
            }
        }
    }

    /// Chi gioca sta in cima a qualcosa, e chi lo cerca da `at` è abbastanza vicino: dove attaccarsi per salire.
    fn rung(&self, at: Vec3, who: usize) -> Option<Vec3> {
        let r = self.rungs.get(who)?.near(at)?;
        (flat(r - at).length() < 15.0 && self.players[who].pos.y - at.y > 1.2).then(|| r.with_y(self.players[who].pos.y))
    }
    fn nearest(&self, at: Vec3) -> usize {
        let d = |i: &usize| self.players[*i].pos.distance(at);
        (0..self.players.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(0)
    }

    /// Il branco: ognuno va per conto suo, ma si spingono e inciampano uno sull'altro.
    fn run_pack(&mut self, out: &mut Out) {
        for i in 0..self.pack.len() {
            if self.asleep(&self.pack[i].mind, self.pack[i].pos) {
                self.pack[i].bodies_mut().for_each(|b| b.prev = b.pose);
                continue;
            }
            let who = self.nearest(self.pack[i].pos);
            let target = self.players[who].pos;
            let rival = self.rival(self.pack[i].id, self.pack[i].pos);
            // chi ce l'ha coi suoi gli corre dietro a tutta, e mira dove stanno andando loro
            let flee = rival.as_ref().map(|r| {
                let of = |v: Vec3| vec3(v.x, 0.0, v.z);
                let pack = self.pack.iter().find(|f| f.id == r.id).map(|f| of(f.vel));
                pack.or_else(|| self.fleas.iter().find(|f| f.id == r.id).map(|f| of(f.vel))).unwrap_or(Vec3::ZERO)
            });
            let f = &mut self.pack[i];
            if let Some(v) = flee {
                (f.order, f.prey, f.haste) = (None, v, 0.9);
            }
            let climbing = f.grip.on && rival.is_none();
            let at = f.pos;
            let to = target;
            let target = match rival {
                Some(r) => r.at,
                None if climbing && !self.soil.aboard(at) => target,
                None => self.paths.way(&self.soil, at, target, who),
            };
            // dentro la creatura, se c'è una strada, si segue quella
            let road = target != to && self.soil.aboard(at);
            let rung = if climbing || rival.is_some() || road { None } else { self.rung(at, who) };
            let calm = self.players[who].strain.hold(self.raging());
            let f = &mut self.pack[i];
            f.rung = rung;
            f.wait = calm && rival.is_none();
            f.unseen = {
                let p = &self.players[who];
                flat(at - p.pos).normalize_or_zero().dot(mind::view(p)) < 0.35
            };
            let ready = !f.striking(0.0);
            f.update(DT, target, &Land { props: &self.props, soil: &self.soil }, &mut self.rng, out);
            if ready && f.poised() && rival.is_none() {
                self.players[who].strain.swung();
            }
            let f = &mut self.pack[i];
            if let Some(out) = self.soil.hulk.as_ref().and_then(|h| h.sunk(f.pos)) {
                f.surface(out);
            }
            f.pos = gloom::hold(f.pos, 0.0);
            match rival {
                Some(r) => self.betray(r, out),
                None => self.wound(who, out),
            }
        }
        self.run_guns(out);
        self.run_spits(out);
        for f in &mut self.pack {
            f.over = (f.over - 1.5 * DT).max(0.0);
        }
        for i in 0..self.pack.len() {
            let (a, b) = self.pack.split_at_mut(i + 1);
            let a = &mut a[i];
            for b in b {
                // in parete o su piani diversi non si toccano
                if (b.pos.y - a.pos.y).abs() > 1.1 {
                    continue;
                }
                let d = vec3(b.pos.x - a.pos.x, 0.0, b.pos.z - a.pos.z);
                let l = d.length();
                // chi è a terra si scavalca, tra chi è in piedi ci si spintona
                let mixed = a.down() != b.down();
                let (gap, k) = if mixed { (1.15 * SIZE, 0.02) } else { (1.5 * SIZE, 0.12) };
                if l > gap {
                    continue;
                }
                let n = d.normalize_or(Vec3::X);
                if mixed {
                    // gli passa sopra, o ci inciampa
                    let (x, n) = if b.down() { (&mut *a, n) } else { (&mut *b, -n) };
                    x.over = (x.over + 4.0 * DT).min(0.34 * SIZE);
                    if x.vel.dot(n) > 2.6 && self.rng.f() < 0.05 {
                        x.trip(&mut self.rng, out);
                    }
                }
                // chi è scaraventato si porta dietro il compagno
                Flayed::knock_on(a, b, n);
                let push = n * (gap - l) * k;
                a.pos -= push;
                b.pos += push;
            }
        }
        // i morti sono già passati alla fisica: chi segue può inciamparci
        let fallen: Vec<Vec3> = self.pack.iter().filter(|f| !f.alive).map(|f| f.pos).collect();
        self.kills += fallen.len();
        fallen.iter().for_each(|p| self.grieve(*p, true));
        let dead: Vec<u32> = self.pack.iter().filter(|f| !f.alive).map(|f| f.id).collect();
        dead.into_iter().for_each(|id| self.alms(id, miracle::ALMS[0]));
        self.pack.retain(|f| f.alive);
        for f in &mut self.pack {
            if fallen.iter().any(|p| p.distance(f.pos) < 1.9 * SIZE && f.vel.dot(*p - f.pos) > 1.0)
                && self.rng.f() < 0.5
            {
                f.trip(&mut self.rng, out);
            }
        }
    }

    /// I pezzi dei nemici in piedi; `bodies` comincia da questi.
    pub fn beasts(&self) -> impl Iterator<Item = &Body> {
        self.pack
            .iter()
            .flat_map(|f| f.bodies())
            .chain(self.fleas.iter().flat_map(|f| f.bodies()))
            .chain(self.hoard.iter().flat_map(|h| h.bodies()))
            .chain(self.otri.iter().flat_map(|o| o.bodies()))
            .chain(self.kites.iter().flat_map(|k| k.bodies()))
            .chain(self.wheels.iter().flat_map(|w| w.bodies()))
            .chain(self.macine.iter().flat_map(|s| &s.parts))
            .chain(self.bellows.iter().flat_map(|b| b.bodies()))
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.movers().chain(self.props.iter().map(|w| &w.body))
    }
    /// Tutti i pezzi tranne le strutture ferme; comincia da `beasts`.
    pub fn movers(&self) -> impl Iterator<Item = &Body> {
        self.beasts()
            .chain(self.portals.iter().flat_map(|p| p.bodies()))
            .chain(self.nests.iter().flat_map(|n| &n.throats).flat_map(|t| t.bodies()))
            .chain(self.chunks.iter().map(|c| &c.body))
            .chain(&self.station.body)
            .chain(self.hands.iter().flat_map(|h| &h.bodies))
            .chain(self.stars.iter().map(|s| &s.body))
            .chain(self.spits.iter().flat_map(|s| s.bodies()))
            .chain(self.pools.iter().map(|p| &p.body))
            .chain(self.chariots.iter().flat_map(|c| &c.bodies))
            .chain(self.soldiers.iter().flat_map(|s| s.bodies()))
            .chain(self.organs.iter().filter(|o| o.held()).flat_map(|o| &o.racks))
            .chain(self.organs.iter().flat_map(|o| &o.rockets).map(|r| &r.body))
            .chain(self.hurled.iter().filter(|s| s.flying()).map(|s| &s.body))
            .chain(self.balls.iter().map(|b| &b.body))
    }

    // ---------------------------------------------------------------- passo

    /// Quanti nemici ci sono adesso.
    pub fn foes_alive(&self) -> usize {
        self.pack.len() + self.fleas.len() + self.hoard.len() + self.otri.len() + self.kites.len() + self.wheels.len() + self.bellows.len()
    }
    pub fn step(&mut self, inputs: &[Input]) {
        self.time += DT;
        self.parent = 0;
        for c in &mut self.chunks {
            c.body.prev = c.body.pose;
        }
        let mut out = Out::default();
        for (i, inp) in inputs.iter().enumerate().take(self.players.len()) {
            if self.sprawl(i, inp.yaw, inp.pitch, &mut out) {
                continue;
            }
            if self.players[i].gloom >= 1.0 {
                continue;
            }
            if self.players[i].hp <= 0.0 || self.shift.as_ref().is_some_and(|s| s.riding()) {
                self.players[i].prev = self.players[i].pos;
                continue;
            }
            let inp = &self.tend(i, inp, &mut out);
            let inp = &self.halo(i, inp, &mut out);
            self.move_player(i, inp, &mut out);
            self.barge(i, &mut out);
            self.fire(i, inp, &mut out);
        }
        self.run_miracles(&mut out);
        self.run_hands(&mut out);
        self.run_stars(&mut out);
        self.run_organs(&mut out);
        self.run_shells(&mut out);
        self.run_balls(&mut out);
        self.run_chariots(&mut out);
        self.run_soldiers(&mut out);

        let goals = self.players.iter().map(|p| p.pos).chain(self.toll.map(|t| t.0).or(self.beacon));
        self.paths.update(goals, self.players.len(), &self.props, self.tick);
        self.rungs.resize_with(self.players.len(), Default::default);
        for (r, p) in self.rungs.iter_mut().zip(&self.players) {
            r.look(p.pos, self.tick, &Land { props: &self.props, soil: &self.soil });
        }
        self.run_clime(&mut out);
        self.run_strain();
        self.sense(&mut out);
        self.lead(&mut out);
        self.run_pack(&mut out);
        self.run_swarm(&mut out);
        self.run_hoard(&mut out);
        self.run_otri(&mut out);
        self.run_kites(&mut out);
        self.run_wheels(&mut out);
        self.run_bellows(&mut out);
        self.run_flung(&mut out);
        self.run_nests(&mut out);
        self.run_gloom(&mut out);
        self.run_shift(inputs, &mut out);
        self.run_supply(inputs, &mut out);
        self.run_rolls(&mut out);
        self.run_bores(&mut out);
        self.run_fauna(&mut out);
        for (at, dir, speed) in std::mem::take(&mut out.smash) {
            for w in self.props.touched(at, 2.0) {
                self.hit_prop(w, at, dir, &Shot { force: speed * 1.1, ..RAM }, &mut out);
            }
        }
        self.run_sums(&mut out);
        self.live(&mut out);
        self.absorb(&mut out);

        self.run_hulk(&mut out);
        // fisica dei pezzi staccati
        self.brake();
        self.phys.step_with_events(&crash::Loose::new(&self.chunks, &self.soil), &());
        self.run_gore();
        self.settle_chunks(&mut out);
        if self.tick % 12 == 0 {
            self.dissolve(&mut out);
        }
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }

    /// Porta nella fisica i gruppi di pezzi prodotti da danni e crolli.
    fn absorb(&mut self, out: &mut Out) {
        self.queue.extend(out.groups.drain(..));
        // una strage ne produce centinaia insieme: gli altri arrivano nei passi dopo
        let mut left = FRESH;
        while left > 0
            && let Some(g) = self.queue.pop_front()
        {
            left = left.saturating_sub(g.items.len());
            let offs: Vec<Vec3> = g.items.iter().map(|(g, _)| g.centroid()).collect();
            let center = g.items.first().map_or(Vec3::ZERO, |(_, p)| p.transform_point(offs[0]));
            let ids: Vec<u32> = g
                .items
                .into_iter()
                .zip(&offs)
                .map(|((grid, pose), mid)| {
                    let c = pose.transform_point(*mid);
                    let v = g.vel + g.ang.cross(c - center);
                    self.spawn_chunk(grid, pose, v, g.ang, 0)
                })
                .collect();
            for (a, b, la, lb) in g.links {
                self.link((ids[a], la - offs[a]), (ids[b], lb - offs[b]));
            }
        }
        while self.chunks.len() > MAX_CHUNKS {
            // via i più piccoli, mai quelli appena nati: a togliere i più vecchi sparivano le lastre, e il crollo si scioglieva
            let k = (0..self.chunks.len())
                .max_by(|a, b| {
                    let s = |c: &Chunk| c.age.min(2.0) / (c.body.grid.count as f32 * c.body.grid.size.powi(3));
                    s(&self.chunks[*a]).total_cmp(&s(&self.chunks[*b]))
                })
                .unwrap();
            self.remove_chunk(k);
        }
    }

    /// Come la fisica vede un pezzo sciolto; niente se è solo un ciuffo di foglie.
    fn collider(grid: &Grid) -> Option<ColliderBuilder> {
        let mt = grid.matter_of_main();
        if mt.kind != Break::Pulp {
            let slick = matches!(mt.kind, Break::Shatter | Break::Bend);
            let (shape, vol) = crash::shape(grid)?;
            // le schegge non si urtano tra loro: sono tante, e in un mucchio non si nota
            let with = if vol < RUBBLE * 2.0 { G_STATIC | G_BODY | G_LIMP } else { G_STATIC | G_DEBRIS | G_BODY | G_LIMP };
            return Some(
                shape
                    .friction(if slick { 0.45 } else { 0.8 })
                    .restitution(0.08)
                    .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
                    .collision_groups(groups(G_DEBRIS, with))
                    .active_collision_types(ActiveCollisionTypes::default()),
            );
        }
        // la carne tocca terra e muri a modo suo: vedi `gore`
        let boxes = grid.boxes(3);
        let vol: f32 = 8.0 * boxes.iter().map(|(_, h)| (*h * 0.94).element_product()).sum::<f32>();
        let parts = boxes
            .into_iter()
            .map(|(c, h)| {
                let h = h * 0.94;
                (Pose::from_translation(c), SharedShape::cuboid(h.x, h.y, h.z))
            })
            .collect();
        let c = ColliderBuilder::compound(parts)
            .density(grid.mass() / vol.max(1e-5))
            // molle e appiccicosa: è così che resta in mucchio
            .friction(1.4)
            .restitution(0.0)
            .collision_groups(groups(G_DEBRIS, G_DEBRIS | G_BODY))
            .active_collision_types(ActiveCollisionTypes::default());
        Some(c)
    }

    /// Il pezzo nuovo ha l'origine nel suo baricentro: ruota attorno a sé e non a un punto lontano.
    pub(crate) fn spawn_chunk(&mut self, mut grid: Grid, mut pose: Pose, vel: Vec3, ang: Vec3, splits: u8) -> u32 {
        let main = grid.main();
        let hard = !matches!(matter::of(main).kind, Break::Pulp);
        pivot(&mut grid, &mut pose);
        let shape = Self::collider(&grid);
        let leafy = grid.solid().any(|i| !matter::firm(grid.cells[i]));
        // un ciuffo senza legno plana e non tocca niente; una chioma frena un poco la caduta
        let (slow, turn) = match shape {
            None => (3.6, 2.0),
            // un albero intero ha dalla sua il peso: l'aria non lo rallenta quasi
            _ if leafy && matter::of(main).kind != Break::Tuft && grid.mass() > crash::LOG => (0.03, 0.08),
            _ if leafy => (0.12, 0.5),
            // un tronco non rotola all'infinito
            _ if matter::of(main).kind == Break::Splinter => (0.08, 0.7),
            // una lastra spessa un palmo si corica: a frenarla poco, un pezzo di tetto tagliato tondo rotolava via come una ruota
            _ if hard && slabby(&grid) => (0.08, 1.1),
            _ => (0.08, if hard { 0.3 } else { 1.2 }),
        };
        let mut rb = RigidBodyBuilder::dynamic().pose(pose).linear_damping(slow).angular_damping(turn);
        if shape.is_none() {
            rb = rb.additional_mass_properties(crash::heft(&grid));
        }
        let rb = self.phys.insert_body(rb.build());
        if let Some(s) = shape {
            self.phys.insert_collider(s, Some(rb));
        }
        self.phys.bodies[rb].recompute_mass_properties_from_colliders(&self.phys.colliders);
        self.phys.bodies[rb].set_angvel(ang, true);
        if hard {
            // fermo per mezzo secondo, dorme: di norma ce ne mette due
            self.phys.bodies[rb].activation_mut().time_until_sleep = 0.5;
        }
        // la velocità vale per il baricentro, non per l'origine del pezzo
        self.phys.bodies[rb].set_linvel(vel.clamp_length_max(24.0), true);
        self.ids += 1;
        let tips = gore::tips(&grid, main);
        let mut body = Body::new(self.ids, grid, pose);
        body.from = self.parent;
        self.chunks.push(Chunk { body, rb, vel, spin: ang, leafy, plucked: 0.0, held: None, numb: 0.0, load: Vec3::ZERO, jolt: Vec3::ZERO, main, splits, age: 0.0, tips, rest: 0.0, perch: (pose, 0.0), looks: 0, given: 0, pinch: 0.0 });
        self.ids
    }

    fn chunk(&self, id: u32) -> Option<usize> {
        self.chunks.iter().position(|c| c.body.id == id)
    }

    fn link(&mut self, a: (u32, Vec3), b: (u32, Vec3)) {
        let (Some(i), Some(j)) = (self.chunk(a.0), self.chunk(b.0)) else { return };
        let mut joint = SphericalJointBuilder::new().contacts_enabled(false).local_anchor1(a.1).local_anchor2(b.1);
        use rapier3d::prelude::JointAxis::{AngX, AngY, AngZ};
        for (ax, l) in [(AngX, 1.3), (AngY, 0.5), (AngZ, 0.9)] {
            joint = joint.limits(ax, [-l, l]);
        }
        let joint = self.phys.insert_impulse_joint(self.chunks[i].rb, self.chunks[j].rb, joint.build());
        self.links.push(Link { joint, ends: [a, b] });
    }

    /// Come `link`, ma la giuntura riposa dov'è adesso e si piega al massimo di `give`.
    fn splice(&mut self, a: (u32, Vec3), b: (u32, Vec3), turn: bevy::math::Quat, give: f32) {
        let (Some(i), Some(j)) = (self.chunk(a.0), self.chunk(b.0)) else { return };
        use rapier3d::prelude::JointAxis::{AngX, AngY, AngZ};
        let mut joint = SphericalJointBuilder::new().contacts_enabled(false);
        for ax in [AngX, AngY, AngZ] {
            joint = joint.limits(ax, [-give, give]);
        }
        let mut joint: rapier3d::prelude::GenericJoint = joint.build().into();
        joint.set_local_frame1(Pose::from_parts(a.1, turn));
        joint.set_local_frame2(Pose::from_parts(b.1, bevy::math::Quat::IDENTITY));
        let joint = self.phys.insert_impulse_joint(self.chunks[i].rb, self.chunks[j].rb, joint);
        self.links.push(Link { joint, ends: [a, b] });
    }

    fn remove_chunk(&mut self, k: usize) -> Body {
        let c = self.chunks.swap_remove(k);
        self.parent = c.body.id;
        self.links.retain(|l| l.ends.iter().all(|e| e.0 != c.body.id));
        self.phys.remove_body(c.rb);
        c.body
    }

    /// Un pezzo tanto veloce da saltare un muro in un passo solo perde la spinta che ce lo porterebbe dentro.
    /// Contro il terreno non serve: chi ci finisce sotto lo riporta su `settle_chunks`.
    fn brake(&mut self) {
        for c in &mut self.chunks {
            let b = &self.phys.bodies[c.rb];
            let (o, v) = (b.center_of_mass(), b.linvel());
            let far = v.length() * DT;
            // più lento di così resta sempre a contatto per almeno un passo
            if far < 0.12 || matches!(matter::of(c.main).kind, Break::Pulp) {
                continue;
            }
            let d = v.normalize();
            let hit = self
                .props
                .along(o, d, far)
                .filter_map(|(_, p)| {
                    let h = voxel::raycast_world(&p.body.grid, &p.body.pose, o, d, far)?;
                    // le chiome si attraversano
                    matter::firm(p.body.grid.get(h.cell)).then(|| (h.t, p.body.pose.rotation * h.normal))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, n)) = hit {
                let into = v.dot(n).min(0.0);
                let slow = v - n * into * (1.0 - t / far);
                self.phys.bodies[c.rb].set_linvel(slow, true);
                c.held = Some((c.held.map_or(v, |h| h.0), slow, c.age));
            }
        }
    }

    /// Quanto sta sotto terra il mezzo della parte più bassa di un pezzo sciolto.
    fn buried(&self, c: &rapier3d::prelude::Collider) -> f32 {
        let Some(parts) = c.shape().as_compound() else { return 0.0 };
        let deep = |p: Vec3| {
            let p = c.position().transform_point(p);
            self.soil.at(p) - p.y
        };
        let part = |(at, s): &(Pose, rapier3d::prelude::SharedShape)| match s.as_capsule() {
            Some(c) => deep(at.transform_point(c.segment.a)).max(deep(at.transform_point(c.segment.b))),
            None => deep(at.translation),
        };
        parts.shapes().iter().map(part).fold(0.0, f32::max)
    }

    /// I pezzi di una carcassa si addormentano e si svegliano tutti insieme. Lasciati al motore si assopivano uno per
    /// volta: quello sveglio perdeva l'appoggio degli altri, cadeva sotto terra e ne usciva sparato in cielo.
    fn doze(&mut self) {
        let mut hulls = std::mem::take(&mut self.hulls);
        hulls.retain_mut(|(ids, spot, age)| {
            ids.retain(|id| self.chunk(*id).is_some());
            let rbs: Vec<_> = ids.iter().filter_map(|id| Some(self.chunks[self.chunk(*id)?].rb)).collect();
            let up = rbs.iter().filter(|r| !self.phys.bodies[**r].is_sleeping()).count();
            if up == 0 {
                return !ids.is_empty();
            }
            if up < rbs.len() {
                // qualcosa l'ha urtata: si risveglia intera, e ha tempo di riassestarsi
                *age = age.min(5.0);
            }
            *age += DT;
            // le velocità non dicono niente: coi pezzi di peso tanto diverso il motore trema sempre un poco, anche da fermi.
            // Conta quanto si è spostata davvero in mezzo secondo; e dopo un po' è ferma comunque
            let (sum, mass) = rbs.iter().map(|r| &self.phys.bodies[*r]).fold((Vec3::ZERO, 0.0), |(p, m), b| (p + b.center_of_mass() * b.mass(), m + b.mass()));
            let rest = if (*age % 0.5) < DT { let far = (sum / mass).distance(std::mem::replace(spot, sum / mass)); *age > 1.5 && far < 0.03 } else { false } || *age > 6.0;
            for r in &rbs {
                let b = &mut self.phys.bodies[*r];
                b.activation_mut().normalized_linear_threshold = -1.0;
                if rest {
                    b.sleep();
                } else if b.is_sleeping() {
                    b.wake_up(true);
                }
            }
            true
        });
        self.hulls = hulls;
    }

    fn settle_chunks(&mut self, out: &mut Out) {
        self.doze();
        // uno scoppio forte può cacciare un pezzo sotto il terreno: lo riporto su. Il terreno è una pelle senza spessore, e a
        // chi ci cade dentro in fretta con mezzo corpo non dà più appoggio: restava piantato a tremare, e scuoteva i vicini
        let mut sunk = None;
        for c in &self.chunks {
            let b = &self.phys.bodies[c.rb];
            let p = b.center_of_mass();
            let mut deep = self.soil.at(p) - p.y;
            // chi è legato a una carcassa no: tirarlo su a scatti la spingeva tutta in cielo
            if c.tips.is_empty() && !b.is_sleeping() && turn(c.body.id, self.tick) && !self.tied(c.body.id) {
                let low = b.colliders().iter().map(|c| self.buried(&self.phys.colliders[*c])).fold(0.0, f32::max);
                // mezza casa non torna su da sola: il muro che ha piantato a terra si sbriciola, e lei resta dov'è
                if deep < 0.15 && low > 0.15 && b.mass() > STONE && crash::wall(c) {
                    sunk = Some(c.body.id);
                    continue;
                }
                deep = deep.max(low.min(0.6));
            }
            if deep > 0.15 {
                let b = &mut self.phys.bodies[c.rb];
                b.set_translation(b.translation() + Vec3::Y * (deep + 0.15), true);
                b.set_linvel(b.linvel() * vec3(0.5, 0.0, 0.5), true);
            }
        }
        if let Some(id) = sunk {
            self.mince(id, out);
        }
        let mut knocks = Vec::new();
        for c in self.chunks.iter_mut() {
            let b = &self.phys.bodies[c.rb];
            c.body.pose = *b.position();
            c.age += DT;
            let b = &self.phys.bodies[c.rb];
            let (now, was) = (*b.position(), c.perch.0);
            let still = now.translation.distance(was.translation) < STAY.0 && now.rotation.angle_between(was.rotation) < STAY.1;
            c.perch = if still { (was, c.perch.1 + DT) } else { (now, 0.0) };
            c.looks = if still { c.looks } else { 0 };
            let held = c.load.y > 5.0 && c.tips.is_empty();
            c.pinch = if c.age > 0.5 && c.perch.1 > 0.1 && !b.is_sleeping() && b.mass() > STONE && crash::pinched(&self.phys, c.rb) { 0.3 } else { c.pinch - DT };
            // un ramo tondo su un prato piano rotola pian piano per sempre, e basta lui a tenere sveglio il mucchio che
            // tocca: dopo un po' anche così è fermo. Il motore guarda la punta più veloce, e lascia passare il doppio.
            // Chi poi è appoggiato e non va da nessuna parte da un pezzo può dormire comunque tremi
            let light = b.mass() < STONE;
            let calm: f32 = if held && c.perch.1 > if light { PERCHED } else { 3.0 * PERCHED } { 2.5 } else if c.age > CALM && b.mass() < TWIG { 0.9 } else if c.age > OLD { 0.6 } else { 0.0 };
            // sotto zero: qualcuno lo tiene sveglio apposta
            if c.tips.is_empty() && b.activation().normalized_linear_threshold >= 0.0 {
                let b = self.phys.bodies[c.rb].activation_mut();
                b.normalized_linear_threshold = calm.max(rapier3d::dynamics::RigidBodyActivation::default_normalized_linear_threshold());
            }
            // una maceria posata che non va da nessuna parte ma vibra sugli spigoli: gli urti veri ne mangiano subito l'energia, il
            // motore no. Se le manca l'appoggio non la porta più niente (`load`), e non la si tocca; e nemmeno un pezzo grosso: una torre
            // che comincia a piegarsi va piano anche lei, e frenata resterebbe ferma a pensarci
            let b = &self.phys.bodies[c.rb];
            let (v, w) = (b.linvel(), b.angvel());
            if held && light && c.perch.1 > SETTLED && !b.is_sleeping() {
                let b = &mut self.phys.bodies[c.rb];
                b.set_linvel(v * HUSH, false);
                b.set_angvel(w * HUSH, false);
            }
            let b = &self.phys.bodies[c.rb];
            let v = b.linvel();
            // appena frenato e non ancora arrivato: la botta è rimandata, non sparita
            if let Some((full, slow, since)) = c.held {
                if c.age < since + 3.5 * DT && (v - slow).length() < 1.0 {
                    (c.vel, c.spin) = (full, b.angvel());
                    continue;
                }
                c.held = None;
            }
            // i pezzi di un crollo nascono a contatto e il motore li spinge via: di lato va bene, ma non devono saltare in aria
            let leaps = c.splits > 0 && c.age < 1.0 && v.y > HOP;
            let v = if leaps { v.with_y(HOP) } else { v };
            if leaps {
                self.phys.bodies[c.rb].set_linvel(v, true);
            }
            let b = &self.phys.bodies[c.rb];
            let jerk = (v - c.vel).length();
            let was = (std::mem::replace(&mut c.vel, v), std::mem::replace(&mut c.spin, b.angvel()));
            c.jolt = (v - was.0) / DT - self.phys.gravity;
            c.load = c.load.lerp(c.jolt, 0.3);
            // un tronco lungo può battere una punta e girare, senza che il suo mezzo se ne accorga
            let swing = (b.angvel() - was.1).length() * c.body.grid.dims.max_element() as f32 * c.body.grid.size * 0.3;
            let hard = c.tips.is_empty() && c.age > c.numb.max(0.05) && jerk.max(swing) > 1.5;
            if hard && !b.colliders().is_empty() {
                let (id, weight) = (c.body.id, b.mass());
                knocks.push(crash::Knock { id, vel: was.0, spin: was.1, jerk: jerk.max(swing), weight });
            }
            if jerk > 2.5 && c.age > 0.05 {
                let at = b.center_of_mass();
                // conta quanto è grosso o quanto pesa: un masso di pochi cubetti non cade in silenzio
                let bulk = (c.body.grid.count as f32 / 900.0).min(1.0).max((b.mass() / 500.0).sqrt().min(0.9));
                let vol = bulk * (jerk / 8.0).min(1.0);
                if vol > 0.08 {
                    out.ev.push(Ev::Sound(knock(c.main, true), at, vol));
                    // un corpo che cade non alza polvere: i cubetti dei nemici sono fini, quelli dei muri no
                    let dusty = !matches!(matter::of(c.main).kind, Break::Bend | Break::Shatter | Break::Pulp);
                    if dusty && c.body.grid.size > 0.05 {
                        out.ev.push(Ev::Fell { at, m: c.main, bulk: vol });
                    }
                }
            }
        }
        self.run_crash(knocks, out);
        self.unfold(out);
        self.snap(out);
        self.sag(out);
        self.poise(out);
        self.lean_on();
        self.mend(out);
    }

    /// Un gruppo di cubetti diventa pezzo fisico, o polvere se è troppo piccolo.
    #[allow(clippy::too_many_arguments)]
    fn piece(
        &mut self,
        grid: &mut Grid,
        cells: &[usize],
        pose: Pose,
        splits: u8,
        out: &mut Out,
        vel: impl Fn(Vec3, &mut Rng) -> Vec3,
    ) {
        let c = cells.iter().map(|&i| grid.center(grid.cell_of(i))).sum::<Vec3>() / cells.len() as f32;
        let v = vel(pose.transform_point(c), &mut self.rng);
        let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.8;
        self.shard(grid, cells, pose, (v, ang), splits, out);
    }

    // ------------------------------------------------------------ giocatore

    fn move_player(&mut self, i: usize, inp: &Input, out: &mut Out) {
        // chi spinge ha la lama davanti: lo sporco non lo rallenta, il rotolo sì
        let push = self.players[i].kit.push.as_ref().map(|k| k.pace());
        let slam = self.players[i].kit.slam.is_some();
        let mud = if push.is_some() { 1.0 } else { 1.0 - 0.30 * self.dirt(self.players[i].pos) };
        let p = &mut self.players[i];
        p.prev = p.pos;
        p.yaw = inp.yaw;
        p.pitch = inp.pitch;
        p.aim = inp.aim;
        p.arm = inp.arm;
        p.cd -= DT;
        p.since_hurt += DT;
        p.since_shot += DT;
        p.steady -= DT;
        if let Some(l) = &mut p.leap {
            let (at, done) = l.step();
            p.vel = Vec3::ZERO;
            (p.pos, p.grounded, p.air) = (at, done, 1.0);
            if done {
                p.leap = None;
                // la Caduta trasformata risale e ricade
                if p.halo.falls > 0 && p.hp > 0.0 {
                    p.halo.falls -= 1;
                    p.leap = Some(miracle::Leap::Perch { from: p.pos, t: 0.0 });
                    out.ev.push(Ev::Wing(p.pos));
                }
            }
            return;
        }
        if self.soar(i, inp, out) {
            return;
        }
        let p = &mut self.players[i];
        let (s, c) = inp.yaw.sin_cos();
        let mut mv = inp.mv.clamp_length_max(1.0);
        if push.is_some() {
            // si corre dove guarda la lama, senza altri tasti; di lato si corregge, indietro si frena
            mv = Vec2::new(mv.x * 0.35, if mv.y < -0.1 { 0.25 } else { 1.0 });
        }
        let dir = vec3(mv.x * c - mv.y * s, 0.0, -mv.x * s - mv.y * c);
        let speed = if let Some(v) = push {
            v
        } else if inp.aim {
            CREEP
        } else if inp.sprint && mv.y > 0.1 && !p.kit.spent {
            // la corsa costa fiato sempre, anche lontano dai nemici
            p.kit.trot();
            RUN
        } else {
            WALK * (1.0 - 0.18 * (-mv.y).max(0.0))
        };
        // lo sporco appiccica le suole, e un atterraggio pesante inchioda per un attimo
        let speed = speed * mud * (1.0 - 0.55 * p.gloom) * (1.0 - 0.6 * p.jar) * (1.0 - spit::DRAG * p.mire);
        p.jar = (p.jar - DT / 0.30).max(0.0);
        // con la lama sopra la testa si va piano
        let want = dir * speed * if slam { 0.45 } else { 1.0 };
        // una corazza così non parte e non si ferma di colpo: si lancia in fretta fino al passo, poi prende la rincorsa
        let had = vec3(p.vel.x, 0.0, p.vel.z);
        let grip = match () {
            _ if p.air >= 0.1 => 2.0,
            // si ferma in un passo, non in un fotogramma
            _ if want.length() < 0.1 => mix_grip(had.length()),
            // la carica parte di scatto
            _ if push.is_some() => 7.0,
            _ if had.length() > WALK * 0.9 && want.dot(had) > 0.0 => 3.4,
            _ => 6.5,
        };
        let k = 1.0 - (-grip * DT).exp();
        p.vel.x += (want.x - p.vel.x) * k;
        p.vel.z += (want.z - p.vel.z) * k;
        // il primo passo si sente subito, e basta a salire un gradino contro cui ci si era fermati
        let on = dir.dot(p.vel);
        if p.air < 0.1 && dir != Vec3::ZERO && on < FIRST * mud {
            p.vel += dir.normalize() * (FIRST * mud - on).min(FIRST);
        }
        // un salto premuto un attimo prima di atterrare, o un attimo dopo il bordo, vale lo stesso
        p.want_jump = if inp.jump { 0.13 } else { p.want_jump - DT };
        p.air = if p.grounded { 0.0 } else { p.air + DT };
        if p.want_jump > 0.0 && p.air < 0.10 {
            p.vel.y = JUMP;
            (p.grounded, p.want_jump, p.air) = (false, 0.0, 1.0);
        }
        self.flap(i, inp, out);
        let p = &mut self.players[i];
        let rush = p.rush.as_ref().map(|r| r.vel());
        if let Some(v) = rush {
            // finché le ali spingono non c'è peso né attrito
            (p.vel, p.grounded, p.air) = (v, false, 1.0);
        }
        // coi piedi a terra non si preme contro il terreno: il passo si incepperebbe
        if !p.grounded && rush.is_none() {
            p.vel.y -= FALL * DT;
        }
        let (from, want, rising) = (p.pos, p.vel * DT, p.vel.y > 0.0);
        // a questa velocità un passo intero scavalcherebbe un muretto sottile
        let (moved, ground) = if rush.is_some() {
            let (a, _) = self.walk(i, from, want * 0.5, rising);
            let (b, g) = self.walk(i, from + a, want * 0.5, rising);
            (a + b, g)
        } else {
            self.walk(i, from, want, rising)
        };
        let p = &mut self.players[i];
        p.pos += moved;
        // contro un ostacolo la velocità si perde, non si accumula
        let got = moved / DT;
        if let Some(v) = rush
            && flat(got).length() < flat(v).length() * 0.35
            && got.y < v.y * 0.5 + 0.1
        {
            // contro un muro lo scatto finisce lì
            p.rush = None;
        }
        for a in [0, 2] {
            if got[a].abs() < p.vel[a].abs() * 0.5 {
                p.vel[a] = got[a];
            }
        }
        if rising && moved.y < want.y * 0.5 {
            p.vel.y = 0.0;
        }
        let near = 0.35 + 0.40 * SIZE;
        // chi scatta non rimbalza sui corpi: li travolge (`barge`)
        for f in self.pack.iter().filter(|_| rush.is_none()) {
            let c = f.center();
            let d = vec3(p.pos.x - c.x, 0.0, p.pos.z - c.z);
            if d.length() < near && p.pos.y < c.y + 0.2 && c.y < p.pos.y + 2.2 {
                p.pos += d.normalize_or(Vec3::Z) * (near - d.length()) * 0.5;
            }
        }
        let foot = p.pos.y;
        for (c, r) in self.hoard.iter().flat_map(|h| h.girth()).chain(self.wheels.iter().flat_map(|w| w.girth(foot))).chain(self.bellows.iter().flat_map(|b| b.girth())) {
            let d = vec3(p.pos.x - c.x, 0.0, p.pos.z - c.z);
            if d.length() < r && p.pos.y < c.y + 1.3 {
                p.pos += d.normalize_or(Vec3::Z) * (r - d.length()) * 0.6;
            }
        }
        let wide = self.fence.unwrap_or(vec3(ARENA, 0.0, ARENA));
        p.pos = p.pos.clamp(vec3(-wide.x, -20.0, -wide.z), vec3(wide.x, 80.0, wide.z));
        // il terreno: ci sta attaccato in discesa, e dove è troppo ripido scivola giù
        let was = p.grounded;
        let drop = -p.vel.y;
        p.grounded = !rising && ground;
        let y = self.soil.at(p.pos);
        if let Some(s) = self.soil.slip(p.pos).filter(|_| p.pos.y < y + 0.05) {
            p.pos += s;
            p.pos.y = p.pos.y.max(self.soil.at(p.pos));
        } else if p.pos.y <= y || was && !rising && !p.grounded && p.pos.y < y + 0.30 {
            p.pos.y = y;
            p.grounded = true;
        }
        if p.grounded {
            if !was && drop > 3.5 {
                p.jar = ((drop - 2.5) / 6.0).min(1.0);
            }
            p.vel.y = p.vel.y.max(0.0);
        }
    }

    /// Muove chi gioca tra strutture e macerie: ci sbatte, ci sale, scavalca i gradini bassi, e sposta ciò che può.
    /// Restituisce lo spostamento vero e se ha qualcosa sotto i piedi.
    fn walk(&mut self, i: usize, from: Vec3, want: Vec3, rising: bool) -> (Vec3, bool) {
        // la carne morta cede sotto chi spinge: chi resta fermo contro un mucchio lo scosta tutto, coi corpi che stanno
        // dietro a reggerlo, e intanto ci passa in mezzo a passo lento, perché non deve chiudere una porta
        let dead = |c: &Chunk| matter::of(c.main).kind == matter::Break::Pulp || matches!(c.main, voxel::mat::BONE | voxel::mat::PLATE);
        let wade = &mut self.players[i].wade;
        *wade = (*wade - DT).max(0.0);
        let wading = *wade > 0.0;
        let mut flesh = std::collections::HashSet::new();
        if wading {
            flesh.extend(self.chunks.iter().filter(|c| dead(c)).map(|c| c.rb));
        }
        let want = if wading { vec3(want.x * 0.6, want.y, want.z * 0.6) } else { want };
        let shape = Capsule::new(Vec3::Y * -0.53, Vec3::Y * 0.53, 0.32);
        let mid = Vec3::Y * 0.85;
        // qui solo i pezzi caduti: il terreno è il piano y = 0, e contro una lastra il passo ogni tanto si fermava.
        // Le strutture in piedi si guardano sotto, cubetto per cubetto: costa molto meno
        let heavy = |_: ColliderHandle, c: &Collider| match c.parent() {
            Some(b) => c.mass() >= LIGHT && !flesh.contains(&b),
            None => false,
        };
        let filter = QueryFilter::default().groups(groups(G_DEBRIS, G_STATIC | G_DEBRIS)).predicate(&heavy);
        let q = self.phys.query_pipeline_with_filter(filter);
        let legs = KinematicCharacterController {
            offset: CharacterLength::Absolute(0.02),
            autostep: Some(CharacterAutostep {
                max_height: CharacterLength::Absolute(STEP),
                min_width: CharacterLength::Absolute(0.12),
                include_dynamic_bodies: true,
            }),
            max_slope_climb_angle: 0.9,
            min_slope_slide_angle: 1.0,
            snap_to_ground: (!rising).then_some(CharacterLength::Absolute(0.25)),
            ..Default::default()
        };
        // prima esce da ciò che gli è finito addosso, poi cammina
        let out = legs.move_shape(DT, &q, &shape, &Pose::from_translation(from + mid), Vec3::ZERO, |_| {});
        let at = from + out.translation;
        let mut hits = vec![];
        let go = legs.move_shape(DT, &q, &shape, &Pose::from_translation(at + mid), want, |c| {
            hits.push(c.handle);
        });
        // a passo lento il gradino a volte non viene riconosciuto, soprattutto con un detrito incastrato davanti: chi
        // resta fermo ci riprova con una falcata più lunga, e vale solo se lo porta su
        let (flat_want, got) = (want.with_y(0.0), go.translation.with_y(0.0).length());
        let mut go = go;
        if !rising && flat_want.length() > 0.01 && got < flat_want.length() * 0.4 {
            let long = flat_want.normalize() * 0.12 + Vec3::Y * want.y;
            let more = legs.move_shape(DT, &q, &shape, &Pose::from_translation(at + mid), long, |_| {});
            if more.translation.y > 0.03 {
                go = more;
            }
        }
        let stuck = go.translation.with_y(0.0).length() < flat_want.length() * 0.4;
        let heap = wading || stuck && hits.iter().filter_map(|h| self.phys.colliders[*h].parent()).any(|rb| self.chunks.iter().any(|c| c.rb == rb && dead(c)));
        for h in hits {
            let Some(rb) = self.phys.colliders[h].parent() else { continue };
            let b = &mut self.phys.bodies[rb];
            let d = b.center_of_mass() - at;
            let push = vec3(want.x, 0.0, want.z) / DT;
            // solo ciò che sta davanti, non ciò su cui cammina
            if d.y > 0.2 && push.dot(d) > 0.0 && b.linvel().dot(push) < push.length_squared() * 0.5 {
                b.apply_impulse(push * b.mass().min(45.0) * 0.12, true);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let d = b.center_of_mass() - at;
            let push = vec3(want.x, 0.0, want.z) / DT;
            if heap && dead(c) && (-0.8..1.4).contains(&d.y) && vec3(d.x, 0.0, d.z).length() < 1.5 && push.dot(d) > 0.0 && b.linvel().dot(push) < push.length_squared() * 0.5 {
                b.apply_impulse((push * 0.9 + Vec3::Y * 1.1) * b.mass(), true);
            } else if b.mass() < LIGHT && d.y < 1.8 && vec3(d.x, 0.0, d.z).length() < 0.5 && push.dot(d) > 0.0 {
                b.apply_impulse((push * 0.25 + Vec3::Y * 0.3) * b.mass(), true);
            }
        }
        // finché è nel mucchio ci resta dentro: a tornare solido lì in mezzo ne sarebbe spinto fuori all'indietro
        let near = |c: &Chunk| {
            let b = &self.phys.bodies[c.rb];
            let d = b.center_of_mass() - at;
            dead(c) && b.mass() >= LIGHT && (-0.3..1.9).contains(&d.y) && d.with_y(0.0).length() < 0.9
        };
        if heap && (!wading || self.chunks.iter().any(near)) {
            self.players[i].wade = 0.3;
        }
        let mut to = at + go.translation;
        let mut grounded = go.grounded;
        // la testa contro un soffitto. In uno scatto il passo entra di parecchio nel muro che si ha davanti, prima di esserne
        // spinto fuori: lì la testa si guarda sopra dov'era, se no il muro farebbe da soffitto e non si salirebbe
        let head = if flat_want.length() > 0.12 { vec3(at.x, to.y, at.z) } else { to };
        if rising && self.soil.hulk.as_ref().is_some_and(|h| h.dist(head + Vec3::Y * 1.80) < 0.12) {
            to.y = to.y.min(at.y);
        }
        if rising && self.props.near(head, 0.22).any(|w| w.probe(head, 0.22, 1.72, 1.88).is_some()) {
            to.y = to.y.min(at.y);
        }
        if let Some((push, _)) = self.props.probe(to, 0.34, STEP + 0.02, 1.7) {
            to += push;
        }
        if let Some(push) = self.soil.hulk.as_ref().and_then(|h| h.probe(to, 0.34, 0.95, 1.65)) {
            to += push;
        }
        // le gallerie: pareti di lato, e sopra la testa la volta
        if self.soil.vault.near(to) {
            for _ in 0..2 {
                let Some(push) = self.soil.wall(to, 0.42, STEP + 0.02, 1.7) else { break };
                to += push;
            }
            if rising && self.soil.room(to + Vec3::Y * 1.95) < 0.0 {
                to.y = to.y.min(at.y);
            }
        }
        let below = if rising { 0.0 } else { -0.25 };
        let floor =
            self.props.near(to, 0.24).filter_map(|w| w.floor(to, 0.24, below, STEP + 0.02)).max_by(f32::total_cmp);
        if let Some(y) = floor.filter(|y| !rising || *y > to.y) {
            // sale in fretta ma non di scatto; in discesa resta attaccato
            to.y = if y > to.y {
                y.min(to.y + 0.09)
            } else if want.y / DT > -2.0 {
                y
            } else {
                to.y.max(y)
            };
            grounded |= to.y <= y + 0.01;
        }
        (to - from, grounded)
    }

    /// Bocca dell'arma, uguale per tutti i giocatori.
    pub fn muzzle(p: &Player) -> Vec3 {
        let q = bevy::math::Quat::from_rotation_y(p.yaw) * bevy::math::Quat::from_rotation_x(p.pitch);
        let eye = p.pos + Vec3::Y * 1.62;
        eye + q * if p.aim { vec3(0.10, -0.12, -0.75) } else { vec3(0.30, -0.22, -0.8) }
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> (f32, Target, Vec3, u8) {
        let mut best = self.look(o, d, max);
        for (i, c) in self.chunks.iter().enumerate() {
            if let Some(h) = voxel::raycast_world(&c.body.grid, &c.body.pose, o, d, best.0) {
                best = (h.t, Target::Chunk(i), c.body.pose.rotation * h.normal, c.body.grid.get(h.cell));
            }
        }
        best
    }
    /// Come `raycast`, ma guarda oltre i pezzi sciolti: un mucchio di carne non deve fermare la mira di un miracolo.
    fn look(&self, o: Vec3, d: Vec3, max: f32) -> (f32, Target, Vec3, u8) {
        let mut best = (max, Target::Nothing, -d, 0);
        if let Some(t) = self.soil.raycast(o, d, max) {
            let m = self.soil.flesh(o + d * t).unwrap_or(voxel::mat::MORTAR);
            best = (t, Target::Ground, self.soil.normal(o + d * t), m);
        }
        for (i, f) in self.pack.iter().enumerate() {
            if let Some((t, b, n, m)) = f.raycast(o, d, best.0) {
                best = (t, Target::Flayed(i, b), n, m);
            }
        }
        for (i, f) in self.fleas.iter().enumerate() {
            if let Some((t, b, n, m)) = f.raycast(o, d, best.0) {
                best = (t, Target::Flea(i, b), n, m);
            }
        }
        for (i, f) in self.otri.iter().enumerate() {
            if let Some((t, n, m)) = f.raycast(o, d, best.0) {
                best = (t, Target::Otre(i), n, m);
            }
        }
        for (i, k) in self.kites.iter().enumerate() {
            if let Some((t, b, n, m)) = k.raycast(o, d, best.0) {
                best = (t, Target::Kite(i, b), n, m);
            }
        }
        for (i, w) in self.wheels.iter().enumerate() {
            if let Some((t, b, n, m)) = w.raycast(o, d, best.0) {
                best = (t, Target::Wheel(i, b), n, m);
            }
        }
        for (i, w) in self.bellows.iter().enumerate() {
            if let Some((t, b, n, m)) = w.raycast(o, d, best.0) {
                best = (t, Target::Bellows(i, b), n, m);
            }
        }
        for (i, h) in self.hoard.iter().enumerate() {
            if let Some((t, b, n, m)) = h.raycast(o, d, best.0) {
                best = (t, Target::Hoarder(i, b), n, m);
            }
        }
        for (i, g) in self.nests.iter().enumerate() {
            for (k, th) in g.throats.iter().enumerate().filter(|t| t.1.alive) {
                if let Some((t, id, n, m)) = th.raycast(o, d, best.0) {
                    best = (t, Target::Throat(i, k, id), n, m);
                }
            }
        }
        let mut test = |b: &Body, t: Target| {
            if let Some(h) = voxel::raycast_world(&b.grid, &b.pose, o, d, best.0) {
                best = (h.t, t, b.pose.rotation * h.normal, b.grid.get(h.cell));
            }
        };
        for (i, p) in self.portals.iter().enumerate().filter(|p| p.1.alive) {
            p.bodies().for_each(|b| test(b, Target::Portal(i)));
        }
        for (i, w) in self.props.along(o, d, max) {
            test(&w.body, Target::Prop(i));
        }
        best
    }

    fn fire(&mut self, i: usize, inp: &Input, out: &mut Out) {
        if self.handle(i, inp, out) {
            self.players[i].want_fire = 0.0;
            return;
        }
        let p = &mut self.players[i];
        // un clic dato appena prima che l'arma sia pronta non va perso
        p.want_fire = if inp.fire { 0.25 } else { p.want_fire - DT };
        if p.want_fire <= 0.0 || p.cd > 0.0 {
            return;
        }
        p.want_fire = 0.0;
        let q = p.kit.press;
        let shot = &if inp.arm == Arm::Boiler { arms::steam(q) } else { *inp.arm.shot() };
        let heavy = matches!(inp.arm, Arm::Slug | Arm::Blast | Arm::Punch);
        // con la pressione la Caldaia si fa sentire di più
        let loud = if inp.arm == Arm::Boiler { 0.9 + 0.5 * q } else { 1.0 };
        p.cd = if inp.arm == Arm::Boiler { arms::cadence(q) } else { inp.arm.pause() };
        p.since_shot = 0.0;
        p.kit.spend(inp.arm);
        let muzzle = Self::muzzle(p);
        let eye = p.pos + Vec3::Y * 1.62;
        // il soffio della fiamma dura più di un colpo: ne basta uno ogni tanto
        if inp.arm != Arm::Flame || self.tick % 15 < 3 {
            let snd = match inp.arm {
                Arm::Burst | Arm::Boiler => Snd::Shot,
                Arm::Flame => Snd::Flame,
                _ => Snd::Slug,
            };
            out.ev.push(Ev::Sound(snd, muzzle, loud));
        }

        // Prima dove guarda il mirino, poi dalla bocca dell'arma verso quel punto:
        // così non si spara attraverso uno spigolo che copre solo l'arma.
        let spread = match inp.arm {
            Arm::Flame => 0.05,
            Arm::Boiler if inp.aim => 0.002 + 0.007 * q,
            _ if inp.aim => 0.002,
            Arm::Burst => 0.011,
            Arm::Boiler => 0.008 + 0.016 * q,
            _ => 0.004,
        };
        let r = &mut self.rng;
        let d = (inp.ray_d + vec3(r.s(), r.s(), r.s()) * spread).normalize_or(Vec3::NEG_Z);
        let skip = (eye - inp.ray_o).dot(d).max(0.0);
        let (t, ..) = self.look(inp.ray_o + d * skip, d, 260.0);
        let aim_at = inp.ray_o + d * (skip + t);
        let dir = (aim_at - muzzle).normalize_or(d);
        let far = aim_at.distance(muzzle) + 0.5;
        let (mut t, mut target, mut n, mut m) = self.raycast(muzzle, dir, far);
        // la carne morta si strappa ma non fa da scudo: dietro un mucchio i vivi si devono poter colpire
        if let Target::Chunk(k) = target
            && matter::of(self.chunks[k].main).kind == Break::Pulp
            && !matches!(inp.arm, Arm::Flame | Arm::Blast)
        {
            self.land(target, muzzle + dir * t, dir, n, m, shot, out);
            (t, target, n, m) = self.look(muzzle, dir, far);
        }
        let mut at = muzzle + dir * t;
        if inp.arm == Arm::Flame {
            // la fiamma arriva solo fin qui
            let far = t > 8.0;
            at = muzzle + dir * t.min(8.0);
            out.ev.push(Ev::Jet { player: i, to: at });
            if far {
                return;
            }
        } else {
            out.ev.push(Ev::Tracer {
                player: i,
                to: at,
                heavy,
                hit: matches!(
                    target,
                    Target::Flayed(..)
                        | Target::Flea(..)
                        | Target::Otre(_)
                        | Target::Kite(..)
                        | Target::Wheel(..)
                        | Target::Bellows(..)
                        | Target::Hoarder(..)
                        | Target::Portal(_)
                        | Target::Throat(..)
                ),
            });
        }
        if inp.arm == Arm::Blast && target != Target::Nothing {
            self.blast(at - dir * 0.05, out);
            return;
        }
        self.land(target, at, dir, n, m, shot, out);
        if inp.arm == Arm::Boiler && q >= arms::RED {
            if matches!(target, Target::Flea(..) | Target::Flayed(..)) {
                let (end, _) = self.through(target, at, dir, shot, arms::DEEP, out);
                self.graze(muzzle, end, out);
            }
        }
        if inp.arm == Arm::Punch {
            let (end, hit) = self.through(target, at, dir, shot, 14, out);
            self.bore(i, muzzle, end, hit);
        }
    }

    /// Un colpo arriva su qualcosa.
    #[allow(clippy::too_many_arguments)]
    fn land(&mut self, target: Target, at: Vec3, dir: Vec3, n: Vec3, m: u8, shot: &Shot, out: &mut Out) {
        if shot.heat == 0.0 && target != Target::Nothing {
            let foe = matches!(
                target,
                Target::Flayed(..)
                    | Target::Flea(..)
                    | Target::Otre(_)
                    | Target::Kite(..)
                    | Target::Wheel(..)
                    | Target::Bellows(..)
                    | Target::Hoarder(..)
                    | Target::Portal(_)
            );
            // a terra lo sporco si sente e schizza come sporco
            let m = if target == Target::Ground && self.dirt(at) > 0.0 { voxel::mat::FILTH } else { m };
            out.ev.push(Ev::Impact { at, n, dir, m, force: shot.force, foe });
        }
        if target == Target::Ground && dig::digs(shot) {
            self.dig_shot(at, dir, n, out);
        }
        match target {
            Target::Flayed(i, b) => {
                self.touch(self.pack[i].id);
                self.pack[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Otre(i) => {
                self.touch(self.otri[i].id);
                self.otri[i].damage(dir, shot, &mut self.rng, out);
            }
            Target::Kite(i, b) => {
                self.touch(self.kites[i].id);
                self.kites[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Wheel(i, b) => {
                // l'osso suona e manda schegge: è così che si capisce dove non serve sparare
                if matches!(b, wheel::Hit::Shell(_)) {
                    self.ring(m, at, dir.reflect(n), shot, out);
                }
                self.touch(self.wheels[i].id);
                self.wheels[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Bellows(i, b) => {
                if matches!(b, bellows::Hit::Shell(_)) {
                    self.ring(m, at, dir.reflect(n), shot, out);
                }
                self.touch(self.bellows[i].id);
                self.bellows[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Flea(i, b) => {
                self.touch(self.fleas[i].id);
                self.fleas[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Hoarder(i, b) => {
                if let hoarder::Hit::Slab(_) = b {
                    self.ring(m, at, dir.reflect(n), shot, out);
                }
                self.touch(self.hoard[i].id);
                self.hoard[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Portal(i) => {
                if let Some(b) = self.portals[i].bodies().min_by(|a, b| {
                    let d = |b: &Body| b.pose.transform_point(b.grid.centroid()).distance(at);
                    d(a).total_cmp(&d(b))
                }) {
                    out.ev.push(Ev::Dent { body: b.id, at, dir, deep: dent(shot.force) });
                }
                self.portals[i].damage(at, dir, shot, out);
            }
            Target::Throat(i, k, id) => {
                if shot.heat == 0.0 {
                    out.ev.push(Ev::Sound(knock(m, false), at, 1.0));
                }
                self.nests[i].throats[k].damage(id, at, dir, shot, out);
            }
            Target::Prop(w) => {
                self.ring(m, at, dir.reflect(n), shot, out);
                // la carne rientra e ondeggia
                if shot.heat == 0.0 && matter::of(m).kind == Break::Pulp {
                    let body = self.props[w].body.id;
                    out.ev.push(Ev::Dent { body, at, dir, deep: dent(shot.force) * 1.4 });
                }
                self.hit_prop(w, at + dir * 0.03, dir, shot, out);
            }
            Target::Chunk(c) => {
                self.ring(m, at, dir.reflect(n), shot, out);
                self.hit_chunk(c, at, dir, shot, out);
            }
            Target::Ground if self.soil.flesh(at).is_some() => {
                self.ring(m, at, dir.reflect(n), shot, out);
                if shot.heat == 0.0 {
                    out.ev.push(Ev::Sound(knock(m, false), at, 0.8));
                }
                self.gore_hulk(at, dir, shot, out);
            }
            Target::Ground if shot.heat > 0.0 => self.meadow.kindle(at, 0.4),
            Target::Ground if self.dirt(at) > 0.0 => {
                // il getto lava: più è largo il colpo, più ne porta via
                let r = 0.30 + shot.wide * 1.7;
                let f = |p: Vec3| 1.1 * shot.power / 1.3 * (1.0 - 0.6 * p.distance(at) / r);
                let got = self.scour(at, r, dir.reflect(n), shot.force * 0.8 + 1.0, f, out);
                self.reward(got.shut);
            }
            Target::Ground => {
                self.cut_grass(at, 0.3 + shot.wide, dir.reflect(n), shot.force * 0.6, |_| true, out);
                // schizza ciò di cui è fatta la terra in quel punto
                let m = self.soil.crumb(at);
                out.ev.push(Ev::Voxels {
                    cells: (0..if shot.force > 4.0 { 14 } else { 4 }).map(|_| (at + n * 0.05, m)).collect(),
                    size: 0.05,
                    dir: dir.reflect(n),
                    force: shot.force * 0.6,
                });
            }
            Target::Nothing => {}
        }
    }

    /// Scintille se il colpo non entra.
    fn ring(&mut self, m: u8, at: Vec3, away: Vec3, shot: &Shot, out: &mut Out) {
        if shot.heat > 0.0 {
            return;
        }
        let mt = matter::of(m);
        if mt.kind == Break::Bend || mt.hard >= 1.0 && matter::bite(shot.pierce, mt.hard) < 0.5 {
            out.ev.push(Ev::Sparks(at, away));
        }
    }

    /// Esplosione: tutto ciò che è vicino prende il colpo nel verso opposto al centro.
    pub fn blast(&mut self, at: Vec3, out: &mut Out) {
        out.ev.push(Ev::Blast(at));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.0));
        // ogni scoppio scuote le strutture da radere: una quindicina ne butta giù una
        for p in self.shift.iter_mut().flat_map(|s| &mut s.quest.posts).filter(|p| p.at.distance(at) < 11.0) {
            p.shaken += 0.055;
        }
        self.meadow.kindle(at, 1.1);
        self.gore_hulk(at, Vec3::ZERO, &BLAST, out);
        for w in self.props.touched(at, BLAST.crack) {
            let b = &self.props[w].body;
            let p = b.pose.inverse_transform_point(at);
            let far = b.grid.origin + b.grid.dims.as_vec3() * b.grid.size;
            let near = p.clamp(b.grid.origin, far);
            if near.distance(p) < BLAST.crack {
                let mid = b.pose.transform_point((b.grid.origin + far) * 0.5);
                let dir = vec3(mid.x - at.x, 0.4, mid.z - at.z).normalize_or(Vec3::Y);
                self.hit_prop(w, at, dir, &BLAST, out);
            }
        }
        let ids: Vec<u32> = self.chunks.iter().map(|c| c.body.id).collect();
        for id in ids {
            let Some(k) = self.chunk(id) else { continue };
            let c = self.chunks[k].body.pose.translation;
            let d = c.distance(at);
            if d < 0.8 {
                self.hit_chunk(k, at, (c - at).normalize_or(Vec3::Y), &BLAST, out);
            } else if d < 5.0 {
                let b = &mut self.phys.bodies[self.chunks[k].rb];
                // la forza di uno scoppio è quella: un sasso vola, mezzo edificio non se ne accorge
                b.apply_impulse(((c - at) / d + Vec3::Y * 0.6) * b.mass().min(HEAVE) * 9.0 / (1.0 + d), true);
            }
        }
        // il branco: chi è vicino si apre, chi è un po' più in là vola
        for f in &mut self.pack {
            let d = f.center() - at;
            let l = d.length();
            if l > 3.4 {
                continue;
            }
            let dir = d.normalize_or(Vec3::Y);
            if let Some((t, b, ..)) = f.raycast(at - dir * 0.4, dir, 1.7) {
                f.damage(b, at + dir * (t - 0.4), dir, &BLAST, &mut self.rng, out);
            }
            let k = 1.0 - l / 3.4;
            f.toss(vec3(dir.x, 0.0, dir.z) * (2.0 + 6.0 * k) + Vec3::Y * (3.0 + 4.5 * k), &mut self.rng, out);
        }
        self.blast_swarm(at, &BLAST, out);
        self.maul_throats(at, 1.6, &BLAST, 2, out);
        self.scour(at, 2.6, Vec3::Y, 6.0, |p| 1.6 - 0.5 * p.distance(at), out);
        self.dig_blast(at, out);
        self.blast_hoard(at, out);
        self.prick(|c| (c.distance(at) < 3.4).then(|| (1.0, (c - at).normalize_or(Vec3::Y))), out);
        for i in 0..self.players.len() {
            let p = &mut self.players[i];
            let d = p.pos + Vec3::Y - at;
            if d.length() < 3.0 {
                let push = (d.normalize_or(Vec3::Y) + Vec3::Y * 0.4) * (3.0 - d.length()) * 3.0;
                p.vel += push;
                p.grounded = false;
                p.since_hurt = 0.0;
                p.bite = (-d).with_y(0.0).normalize_or_zero();
                out.ev.push(Ev::Hurt);
                if d.length() < 2.2 && p.steady <= 0.0 {
                    self.floor_him(i, push);
                }
            }
        }
    }

    /// Una cava dalle pareti a picco, per le prove.
    pub fn quarry(&mut self, at: Vec2, r: f32, deep: f32) {
        self.soil.dig(&[soil::Dig::Room { at, r, deep }], |_| true);
        self.lay();
    }

    /// Un colpo solo su una struttura, da test e prove automatiche.
    /// Uno sparo da `eye` a `to`, che prende la prima cosa che incontra: per le prove con immagini.
    pub fn try_shot(&mut self, eye: Vec3, to: Vec3, shot: &Shot) {
        let d = (to - eye).normalize();
        let (t, target, n, m) = self.raycast(eye, d, 60.0);
        let mut out = Out::default();
        self.land(target, eye + d * t, d, n, m, shot, &mut out);
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }
    pub fn strike(&mut self, w: usize, at: Vec3, dir: Vec3, shot: &Shot) {
        let mut out = Out::default();
        if self.chisel(w, at, dir, shot, &mut out) {
            self.settle(w, at, &mut out);
        }
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }

    fn hit_prop(&mut self, w: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        if self.chisel(w, at, dir, shot, out) {
            self.ask(w, at);
        }
    }

    /// Scava e basta: vero se qualcosa è venuto via, e allora qualcuno deve chiamare `ask`: i conti su
    /// una struttura grande costano molto più dello scavo.
    fn chisel(&mut self, w: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) -> bool {
        let prop = &mut self.props[w];
        let pose = prop.body.pose;
        let (p, d) = (pose.inverse_transform_point(at), pose.rotation.inverse() * dir * shot.force);
        let g = &mut prop.body.grid;
        // troppo lontano per toccarla: niente conti, che su tutte le strutture di una zona insieme pesano
        let far = p.clamp(g.origin, g.origin + g.dims.as_vec3() * g.size).distance(p);
        if far > (shot.wide * 3.0).max(shot.crack) + g.size {
            return false;
        }
        prop.blow = dir.with_y(0.0).normalize_or(prop.blow);
        if shot.heat > 0.0 {
            g.warm(p, shot.wide * 3.0, shot.heat);
        }
        let gone = g.strike(p, d, shot.wide, shot.power, shot.pierce);
        let blocks = if shot.crack > 0.0 { g.cracks(p, shot.crack, shot.power, shot.pierce) } else { vec![] };
        let sand = g.loosen(p, shot.wide * 3.0) || prop.flowing;
        prop.flowing = sand;
        if gone.is_empty() && blocks.is_empty() {
            return false;
        }
        let size = g.size;
        out.ev.push(Ev::Voxels {
            cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
            size,
            dir,
            force: shot.force.max(1.0),
        });
        let reach = shot.crack * 1.5 + 0.4;
        self.drop(w, blocks, out, |c, r| {
            let near = (1.0 - c.distance(at) / reach).max(0.1);
            dir * shot.force * 0.6 * near + vec3(r.s(), r.f(), r.s()) * 0.5
        });
        true
    }

    /// Pezzi di una struttura che passano alla fisica.
    fn drop(&mut self, w: usize, pieces: Vec<Vec<usize>>, out: &mut Out, vel: impl Fn(Vec3, &mut Rng) -> Vec3) {
        if pieces.is_empty() {
            return;
        }
        let pose = self.props[w].body.pose;
        self.parent = self.props[w].body.id;
        let none = Grid::build(Vec3::ZERO, Vec3::ONE, 1.0, |_, _| 0);
        let mut grid = std::mem::replace(&mut self.props[w].body.grid, none);
        for cells in pieces {
            self.piece(&mut grid, &cells, pose, 0, out, &vel);
        }
        self.props[w].body.grid = grid;
    }

    /// Toglie i detriti troppo piccoli una volta fermi: a terra restano solo pezzi che si riconoscono.
    fn dissolve(&mut self, out: &mut Out) {
        for k in (0..self.chunks.len()).rev() {
            let c = &self.chunks[k];
            // le foglie non fanno un pezzo: conta il legno che c'è sotto
            let bulk = |g: &Grid| g.solid().map(|i| if matter::firm(g.cells[i]) { 1.0 } else { 0.03 }).sum::<f32>();
            let n = if c.leafy { bulk(&c.body.grid) } else { c.body.grid.count as f32 };
            let vol = n * c.body.grid.size.powi(3);
            let wait = if c.tips.is_empty() { FADE } else { FADE_GORE }[(vol >= SCRAP) as usize];
            let tied = self.links.iter().any(|l| l.ends.iter().any(|e| e.0 == c.body.id));
            // chi non si ferma mai (in bilico, spinto) va via lo stesso, più tardi
            let still = c.vel.length() < 0.5 || c.age > wait * 3.0;
            // un ciuffo si disfa appena tocca terra
            let tuft = self.phys.bodies[c.rb].colliders().is_empty() && {
                let p = c.body.pose.translation;
                c.age > 4.0 || p.y < self.soil.at(p) + 0.6
            };
            if !tuft && (vol >= RUBBLE || c.age < wait || tied || !still) {
                continue;
            }
            let b = self.remove_chunk(k);
            let g = &b.grid;
            let cells = g.solid().map(|i| (b.pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
            out.ev.push(Ev::Voxels { cells, size: g.size, dir: Vec3::Y, force: 0.4 });
        }
    }

    /// Sveglia ciò che stava appoggiato lì vicino.
    fn wake(&mut self, at: Vec3) {
        for c in &self.chunks {
            if c.body.pose.translation.distance(at) < 12.0 {
                self.phys.bodies[c.rb].wake_up(true);
            }
        }
    }

    /// Ciò che va avanti da solo: sabbia che scorre, fuoco, strutture che scricchiolano.
    fn live(&mut self, out: &mut Out) {
        self.tick += 1;
        let t = self.tick;
        // chi brucia, e dove ha le fiamme
        let mut hot: Vec<(u32, Vec<Vec3>)> = vec![];
        for w in 0..self.props.len() {
            let prop = &mut self.props[w];
            let pose = prop.body.pose;
            let mid = pose.transform_point(prop.body.grid.dims.as_vec3() * prop.body.grid.size * 0.5);
            if prop.flowing && t % 3 == 0 {
                let moves = prop.body.grid.flow();
                prop.flowing = !moves.is_empty();
                if let Some(v) = prop.collider.and_then(|c| self.phys.colliders[c].shape_mut().as_voxels_mut()) {
                    for (from, to) in &moves {
                        v.set_voxel(*from, false);
                        v.set_voxel(*to, true);
                    }
                }
                if moves.len() > 12 && t % 12 == 0 {
                    let g = &prop.body.grid;
                    let at = pose.transform_point(g.center(moves[t as usize % moves.len()].1));
                    out.ev.push(Ev::Dust(at, 2.0));
                    out.ev.push(Ev::Sound(Snd::Whoosh, at, 0.25));
                }
                if !prop.flowing || t % 30 == 0 {
                    self.ask(w, mid);
                }
            }
            let prop = &mut self.props[w];
            if prop.body.grid.burning() && turn(prop.body.id, t) {
                let id = prop.body.id;
                let (flames, _) = prop.body.grid.burn(DT * 6.0, 1.0);
                let flames: Vec<Vec3> = flames.iter().map(|p| pose.transform_point(*p)).collect();
                if (t + id) % 36 < 6 {
                    out.ev.push(Ev::Sound(Snd::Flame, flames.first().copied().unwrap_or(mid), 0.5));
                    self.ask(w, mid);
                }
                hot.push((id, flames));
            }
        }
        let (mut spent, mut out_of_fire) = (vec![], vec![]);
        for (k, c) in self.chunks.iter_mut().enumerate() {
            if c.body.grid.burning() && turn(c.body.id, t) {
                let (flames, _) =
                    c.body.grid.burn(DT * 6.0, if matter::of(c.main).kind == Break::Pulp { 0.35 } else { 1.0 });
                let pose = c.body.pose;
                let flames: Vec<Vec3> = flames.iter().take(3).map(|p| pose.transform_point(*p)).collect();
                hot.push((c.body.id, flames));
                if c.body.grid.count < min_cells(c.body.grid.size, Break::Splinter) {
                    spent.push(k);
                } else if !c.body.grid.burning() {
                    out_of_fire.push(c.body.id);
                }
            }
        }
        for k in spent.into_iter().rev() {
            self.remove_chunk(k);
        }
        for id in out_of_fire {
            self.burnt(id, out);
        }
        let grass = self.run_meadow();
        for f in grass.chunks(3) {
            hot.push((u32::MAX, f.to_vec()));
        }
        for f in self.pack.iter_mut().filter(|f| turn(f.id, t)) {
            let flames = f.blaze(DT * 6.0, &mut self.rng, out);
            if !flames.is_empty() {
                hot.push((f.id, flames));
            }
        }
        hot.append(&mut self.blaze_swarm(out));
        hot.append(&mut self.blaze_hoard(out));
        // con tanti incendi insieme si fa a turno, e chi ha il turno scalda anche per quelli saltati
        let turns = hot.len().div_ceil(KINDLE).max(1);
        for (k, (id, flames)) in hot.into_iter().enumerate() {
            if (k + t as usize / 6) % turns == 0 {
                self.kindle(id, &flames, 0.25 * turns as f32);
            }
            out.ev.push(Ev::Fire(flames));
        }
    }

    /// Il fuoco di `id` scalda ciò che sta vicino alle sue fiamme.
    fn kindle(&mut self, id: u32, flames: &[Vec3], heat: f32) {
        const WIDE: f32 = 0.25;
        for f in flames.iter().take(3).map(|f| *f + Vec3::Y * 0.1) {
            for w in self.props.touched(f, WIDE) {
                let b = &mut self.props[w].body;
                if b.id != id {
                    b.grid.warm(b.pose.inverse_transform_point(f), WIDE, heat);
                }
            }
            let chunks = self.chunks.iter_mut().map(|c| &mut c.body);
            let pack = self.pack.iter_mut().filter(|e| e.id != id && e.pos.distance(f) < BULK);
            let hoard = self.hoard.iter_mut().filter(|h| h.pos.distance(f) < BULK * 2.0);
            let foes = pack.flat_map(|e| e.bodies_mut()).chain(hoard.flat_map(|h| h.bodies_mut()));
            for b in chunks.chain(foes).filter(|b| b.id != id) {
                // l'ingombro è una sfera attorno al centro della griglia
                let half = b.grid.dims.as_vec3() * b.grid.size * 0.5;
                if b.pose.transform_point(b.grid.origin + half).distance(f) < half.length() + WIDE {
                    b.grid.warm(b.pose.inverse_transform_point(f), WIDE, heat);
                }
            }
        }
    }

    fn hit_chunk(&mut self, k: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let c = &mut self.chunks[k];
        let (pose, id, splits) = (c.body.pose, c.body.id, c.splits);
        let kind = matter::of(c.main).kind;
        let local = pose.inverse_transform_point(at + dir * shot.radius * 0.4);
        if shot.heat > 0.0 {
            c.body.grid.warm(local, shot.radius * 3.0, shot.heat);
        }
        let d = pose.rotation.inverse() * dir * shot.force;
        let gone = c.body.grid.strike(local, d, shot.radius, shot.power, shot.pierce);
        // i cadaveri si scavano soltanto; il resto si spacca
        let blocks = if kind == Break::Pulp || self.links.iter().any(|l| l.ends.iter().any(|e| e.0 == id)) {
            vec![]
        } else {
            c.body.grid.cracks(local, shot.crack * 0.7, shot.power, shot.pierce)
        };
        let size = c.body.grid.size;
        out.ev.push(Ev::Voxels {
            cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
            size,
            dir,
            force: shot.force,
        });
        let b = &mut self.phys.bodies[c.rb];
        let push = shot.force * (18.0 + b.mass() * 0.25).min(90.0);
        b.apply_impulse_at_point(dir * push + Vec3::Y * push * 0.25, at, true);
        if gone.is_empty() && blocks.is_empty() {
            return;
        }
        let vel = b.linvel();
        let mut grid = c.body.grid.clone();
        if blocks.len() > 1 || blocks.first().is_some_and(|b| b.len() < grid.count) {
            for cells in &blocks {
                self.piece(&mut grid, cells, pose, splits, out, |_, r| vel + dir * 2.0 + vec3(r.s(), r.f(), r.s()));
            }
        }
        if kind != Break::Pulp {
            let bits = grid.scraps(0.0);
            let cells = bits.iter().map(|&i| (pose.transform_point(grid.center(grid.cell_of(i))), grid.remove(i)));
            let cells: Vec<_> = cells.collect();
            if !cells.is_empty() {
                out.ev.push(Ev::Voxels { cells, size, dir, force: 0.6 });
            }
        }
        let k = self.chunk(id).unwrap();
        let c = &mut self.chunks[k];
        c.body.grid = grid;
        if c.body.grid.count < min_cells(size, kind) {
            let g = &c.body.grid;
            let cells = g.solid().map(|i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
            out.ev.push(Ev::Voxels { cells, size, dir, force: shot.force });
            self.remove_chunk(k);
            return;
        }
        self.parent = id;
        let comps = c.body.grid.components();
        let mut grid = c.body.grid.clone();
        let old = self.phys.bodies[c.rb].colliders().to_vec();
        for h in old {
            self.phys.remove_collider(h);
        }
        // articolazioni rimaste senza carne attorno
        let near =
            |cs: &[usize], g: &Grid, p: Vec3| cs.iter().filter(|&&i| g.center(g.cell_of(i)).distance(p) < 0.22).count();
        let mut moved = Vec::new();
        let mut dead = Vec::new();
        for (li, l) in self.links.iter().enumerate() {
            for e in 0..2 {
                if l.ends[e].0 != id {
                    continue;
                }
                let best = (0..comps.len()).max_by_key(|&i| near(&comps[i], &grid, l.ends[e].1)).unwrap_or(0);
                if near(&comps[best], &grid, l.ends[e].1) < 20 {
                    dead.push(li);
                } else if best != 0 {
                    dead.push(li);
                    moved.push((best, l.ends[e].1, l.ends[1 - e]));
                }
            }
        }
        dead.sort();
        dead.dedup();
        for li in dead.into_iter().rev() {
            let l = self.links.remove(li);
            self.phys.remove_impulse_joint(l.joint);
        }
        for (i, cells) in comps.iter().enumerate().skip(1) {
            let n = self.chunks.len();
            let off = cells.iter().map(|&i| grid.center(grid.cell_of(i))).sum::<Vec3>() / cells.len() as f32;
            self.piece(&mut grid, cells, pose, splits, out, |_, r| vel + dir * 1.5 + vec3(r.s(), r.f(), r.s()));
            if self.chunks.len() > n {
                let new = self.chunks[n].body.id;
                for (b, anchor, other) in &moved {
                    if *b == i {
                        self.link((new, *anchor - off), *other);
                    }
                }
            }
        }
        let c = &mut self.chunks[k];
        match Self::collider(&grid) {
            Some(s) => _ = self.phys.insert_collider(s, Some(c.rb)),
            None => {
                let b = &mut self.phys.bodies[c.rb];
                b.set_additional_mass_properties(crash::heft(&grid), true);
                b.set_linear_damping(3.6);
            }
        }
        c.tips = gore::tips(&grid, c.main);
        c.body.grid = grid;
    }
}

/// Quanto in fretta si ferma chi andava a `sp`: dalla corsa si scivola di più.
fn mix_grip(sp: f32) -> f32 {
    7.0 - 2.2 * ((sp - WALK) / (RUN - WALK)).clamp(0.0, 1.0)
}
