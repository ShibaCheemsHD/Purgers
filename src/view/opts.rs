//! Le opzioni di chi gioca, salvate in un file di testo accanto al gioco.
use crate::sim::deck::Deck;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PresentMode, WindowMode};
use std::path::PathBuf;

/// Le cose che si fanno da tastiera e che si possono spostare su un altro tasto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Ahead,
    Back,
    Left,
    Right,
    Run,
    Jump,
    Wing,
    Reload,
    Halo,
    Use,
    Supply,
    Mend,
    Map,
    Melee,
}
pub const DOS: usize = 14;
/// Nome nel file, a schermo, e tasto di partenza.
pub const KEYS: [(Do, &str, &str, KeyCode); DOS] = [
    (Do::Ahead, "avanti", "Forward", KeyCode::KeyW),
    (Do::Back, "indietro", "Back", KeyCode::KeyS),
    (Do::Left, "sinistra", "Left", KeyCode::KeyA),
    (Do::Right, "destra", "Right", KeyCode::KeyD),
    (Do::Run, "corri", "Run", KeyCode::ShiftLeft),
    (Do::Jump, "salta", "Jump", KeyCode::Space),
    (Do::Wing, "ala", "Wing beat; hold to fly", KeyCode::ControlLeft),
    (Do::Reload, "ricarica", "Reload", KeyCode::KeyR),
    (Do::Halo, "aureola", "Pray: cast a miracle", KeyCode::KeyQ),
    (Do::Use, "usa", "Use, open, call the lift", KeyCode::KeyE),
    (Do::Supply, "rifornimento", "Call the supply station", KeyCode::KeyT),
    (Do::Mend, "garza", "Wrap a gauze: heals everything", KeyCode::KeyG),
    (Do::Map, "mappa", "Map and miracles", KeyCode::Tab),
    (Do::Melee, "mischia", "Melee: tap to strike, hold to wield", KeyCode::KeyF),
];
/// I tasti che si possono scegliere, e come si chiamano a schermo. Gli altri servono al gioco o ai menu.
const NAMES: [(KeyCode, &str); 48] = {
    use KeyCode::*;
    [
        (KeyA, "A"),
        (KeyB, "B"),
        (KeyC, "C"),
        (KeyD, "D"),
        (KeyE, "E"),
        (KeyF, "F"),
        (KeyG, "G"),
        (KeyH, "H"),
        (KeyI, "I"),
        (KeyJ, "J"),
        (KeyK, "K"),
        (KeyL, "L"),
        (KeyM, "M"),
        (KeyN, "N"),
        (KeyO, "O"),
        (KeyP, "P"),
        (KeyQ, "Q"),
        (KeyR, "R"),
        (KeyS, "S"),
        (KeyT, "T"),
        (KeyU, "U"),
        (KeyV, "V"),
        (KeyW, "W"),
        (KeyX, "X"),
        (KeyY, "Y"),
        (KeyZ, "Z"),
        (Space, "SPACE"),
        (Tab, "TAB"),
        (ShiftLeft, "SHIFT"),
        (ShiftRight, "R SHIFT"),
        (ControlLeft, "CTRL"),
        (ControlRight, "R CTRL"),
        (AltLeft, "ALT"),
        (AltRight, "ALT GR"),
        (CapsLock, "CAPS"),
        (ArrowUp, "UP"),
        (ArrowDown, "DOWN"),
        (ArrowLeft, "LEFT"),
        (ArrowRight, "RIGHT"),
        (Comma, "COMMA"),
        (Period, "PERIOD"),
        (Slash, "SLASH"),
        (Backquote, "TILDE"),
        (IntlBackslash, "BACKSLASH"),
        (Numpad0, "NUM 0"),
        (NumpadAdd, "NUM +"),
        (NumpadSubtract, "NUM -"),
        (NumpadDecimal, "NUM ,"),
    ]
};
pub fn name(k: KeyCode) -> &'static str {
    NAMES.iter().find(|n| n.0 == k).map_or("?", |n| n.1)
}
/// Il primo tasto, tra quelli che si possono scegliere, appena premuto.
pub fn pressed(keys: &ButtonInput<KeyCode>) -> Option<KeyCode> {
    NAMES.iter().map(|n| n.0).find(|k| keys.just_pressed(*k))
}

/// Ciò che si sceglie una volta e resta: le voci delle opzioni, i tasti, i miracoli del banco, i suggerimenti già letti.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Opts {
    pub list: [i32; LIST.len()],
    pub keys: [KeyCode; DOS],
    /// I quattro miracoli scelti al banco.
    pub deck: Deck,
    /// Un bit per ogni suggerimento già seguito.
    pub tips: u32,
    /// Di quanti gradini si è abbassato da solo: vale finché il gioco è aperto. Vedi `tier.rs`.
    pub ease: usize,
}
/// Ogni voce è un numero intero tra un minimo e un massimo; gli interruttori vanno da 0 a 1.
pub struct Entry {
    /// Nome nel file e a schermo.
    key: &'static str,
    pub name: &'static str,
    /// Una riga che la spiega.
    pub what: &'static str,
    pub group: &'static str,
    pub min: i32,
    pub max: i32,
    step: i32,
    usual: i32,
}
const fn entry(
    key: &'static str,
    name: &'static str,
    what: &'static str,
    group: &'static str,
    range: (i32, i32, i32),
    usual: i32,
) -> Entry {
    Entry { key, name, what, group, min: range.0, max: range.1, step: range.2, usual }
}
pub const LIST: [Entry; 18] = [
    entry("mouse", "Sensitivity", "How much the view turns with the mouse", "MOUSE", (1, 20, 1), 10),
    entry("mira", "Aim sensitivity", "The same, while aiming down the sights", "MOUSE", (1, 20, 1), 10),
    entry("inverti", "Invert up and down", "Pushing the mouse forward looks down", "MOUSE", (0, 1, 1), 0),
    entry("scossoni", "Camera shake", "How much hits and explosions shake the view", "VIEW", (0, 10, 1), 10),
    entry("visuale", "Field of view", "How much of the world you see at the sides", "VIEW", (70, 120, 5), 95),
    entry("occhi", "First person", "Off: the camera follows from behind, as it did before", "VIEW", (0, 1, 1), 1),
    entry("volume", "Volume", "Every sound in the game", "SOUND", (0, 10, 1), 8),
    entry("schermo", "Fullscreen", "The game fills the whole screen", "DISPLAY", (0, 1, 1), 0),
    entry(
        "sincronia",
        "Vertical sync",
        "Removes image tearing, but caps the frame rate",
        "DISPLAY",
        (0, 1, 1),
        1,
    ),
    entry(
        "dettaglio",
        "Detail",
        "Lower it if the game stutters: simpler shadows, edges and distance",
        "DISPLAY",
        (0, 2, 1),
        1,
    ),
    entry(
        "punti",
        "World resolution",
        "Lower runs much faster. Text and icons stay sharp",
        "DISPLAY",
        (0, 2, 1),
        2,
    ),
    entry(
        "regola",
        "Adjusts by itself",
        "If the graphics card falls behind it lowers resolution and detail, until you quit",
        "DISPLAY",
        (0, 1, 1),
        1,
    ),
    entry("ombre", "Lamp shadows", "Turn them off if the game stutters", "DISPLAY", (0, 1, 1), 1),
    entry(
        "scritte",
        "Size",
        "Makes all text and icons larger or smaller",
        "INTERFACE",
        (80, 130, 5),
        100,
    ),
    entry("mirino", "Crosshair colour", "Pick the one you see best", "INTERFACE", (0, 3, 1), 0),
    entry("bussola", "Compass", "The strip at the top with objective, nests, lift and finds", "INTERFACE", (0, 1, 1), 1),
    entry("consigli", "Hints", "They explain controls the first time you need them", "INTERFACE", (0, 1, 1), 1),
    entry(
        "fotogrammi",
        "Show frame rate",
        "Frames per second, top right",
        "INTERFACE",
        (0, 1, 1),
        0,
    ),
];
/// Dove stanno le voci che servono al resto del gioco.
fn at(key: &str) -> usize {
    LIST.iter().position(|e| e.key == key).unwrap()
}

/// Nomi nel file delle righe che non sono voci.
const DECK: &str = "mazzo";
const TIPS: &str = "letti";

impl Default for Opts {
    fn default() -> Opts {
        Opts { list: std::array::from_fn(|k| LIST[k].usual), keys: KEYS.map(|k| k.3), deck: Deck::default(), tips: 0, ease: 0 }
    }
}
fn file() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("purgers-opzioni.txt"))
}
impl Opts {
    pub fn parse(text: &str) -> Opts {
        let mut o = Opts::default();
        let mut keys = [None; DOS];
        for l in text.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                DECK => o.deck = Deck::load(v).unwrap_or_default(),
                TIPS => o.tips = v.parse().unwrap_or(0),
                _ => {}
            }
            if let (Some(i), Ok(v)) = (LIST.iter().position(|e| e.key == k), v.parse::<i32>()) {
                o.list[i] = v.clamp(LIST[i].min, LIST[i].max);
            }
            if let (Some(i), Some(key)) = (KEYS.iter().position(|e| e.1 == k), NAMES.iter().find(|n| n.1 == v)) {
                keys[i] = Some(key.0);
            }
        }
        // passando dallo scambio, due azioni non finiscono mai sullo stesso tasto
        for (i, k) in keys.into_iter().enumerate() {
            if let Some(k) = k {
                o.bind(i, k);
            }
        }
        o
    }
    fn write(&self) -> String {
        let list = LIST.iter().zip(self.list).map(|(e, v)| format!("{} = {v}\n", e.key));
        let keys = KEYS.iter().zip(self.keys).map(|(e, k)| format!("{} = {}\n", e.1, name(k)));
        let set = [(DECK, self.deck.save()), (TIPS, self.tips.to_string())];
        let rest = set.map(|(k, v)| format!("{k} = {v}\n"));
        list.chain(keys).chain(rest).collect()
    }
    /// Le voci in una riga sola, per il registro delle prestazioni.
    pub fn brief(&self) -> String {
        LIST.iter().zip(self.list).map(|(e, v)| format!("{} {v}", e.key)).collect::<Vec<_>>().join(", ")
    }
    pub fn put(&mut self, key: &str, v: i32) {
        self.list[at(key)] = v;
    }
    pub fn load() -> Opts {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(Opts::default(), |t| Opts::parse(&t))
    }
    /// Quelle di fabbrica per le scene di prova, salvo `--dettaglio 0..2` e `--punti 0..2`.
    pub fn tried() -> Opts {
        let mut o = Opts::default();
        let a: Vec<String> = std::env::args().collect();
        if a.iter().any(|x| x == "--terza") {
            o.put("occhi", 0);
        }
        for key in ["dettaglio", "punti"] {
            if let Some(n) = a.iter().position(|x| x.strip_prefix("--") == Some(key)).and_then(|i| a.get(i + 1)?.parse::<i32>().ok()) {
                o.put(key, n.clamp(0, 2));
            }
        }
        o
    }
    pub fn save(&self) {
        // in una cartella protetta non si può scrivere: le opzioni valgono solo finché il gioco è aperto
        if let Some(f) = file() {
            _ = std::fs::write(f, self.write());
        }
    }
    /// Mette l'azione `i` su un tasto; se era di un'altra, quella prende il tasto lasciato libero.
    pub fn bind(&mut self, i: usize, k: KeyCode) {
        if let Some(j) = self.keys.iter().position(|x| *x == k) {
            self.keys[j] = self.keys[i];
        }
        self.keys[i] = k;
    }
    pub fn key(&self, d: Do) -> KeyCode {
        self.keys[d as usize]
    }
    /// Come si chiama il tasto di un'azione.
    pub fn say(&self, d: Do) -> &'static str {
        name(self.key(d))
    }
    /// Passa al valore dopo o prima; gli interruttori e le scelte girano in tondo.
    pub fn turn(&mut self, k: usize, by: i32) {
        let e = &LIST[k];
        let v = self.list[k] + by * e.step;
        self.list[k] = if e.max < 4 { v.rem_euclid(e.max + 1) } else { v.clamp(e.min, e.max) };
    }
    /// Porta la voce al punto `x` della sua barra, 0..1.
    pub fn slide(&mut self, k: usize, x: f32) {
        let e = &LIST[k];
        let n = ((e.max - e.min) / e.step) as f32;
        self.list[k] = e.min + (x.clamp(0.0, 1.0) * n).round() as i32 * e.step;
    }
    /// Quanto è piena la sua barra, se ne ha una.
    pub fn level(&self, k: usize) -> Option<f32> {
        let e = &LIST[k];
        (e.max >= 4).then(|| (self.list[k] - e.min) as f32 / (e.max - e.min) as f32)
    }
    pub fn show(&self, k: usize) -> String {
        let (e, v) = (&LIST[k], self.list[k]);
        match e.key {
            "visuale" => format!("{v}°"),
            "scritte" => format!("{v}%"),
            "dettaglio" => ["low", "medium", "high"][v as usize].into(),
            "punti" => ["third", "half", "full"][v as usize].into(),
            "mirino" => ["bone", "blue", "green", "pink"][v as usize].into(),
            _ if e.max == 1 => if v == 1 { "yes" } else { "no" }.into(),
            _ => v.to_string(),
        }
    }
    fn get(&self, key: &str) -> i32 {
        self.list[at(key)]
    }
    fn on(&self, key: &str) -> bool {
        self.get(key) == 1
    }
    /// Quanto gira la visuale; `aim` va da 0 a 1 mentre si passa in mira.
    pub fn mouse(&self, aim: f32) -> Vec2 {
        let v = self.get("mouse") as f32 * (1.0 - aim) + self.get("mira") as f32 * aim;
        vec2(v, if self.on("inverti") { -v } else { v }) / 10.0
    }
    /// Campo visivo verticale in radianti: quello mostrato è orizzontale, su uno schermo 16:9.
    pub fn fov(&self) -> f32 {
        2.0 * (((self.get("visuale") as f32).to_radians() * 0.5).tan() * 9.0 / 16.0).atan()
    }
    /// Si gioca dai propri occhi.
    pub fn first(&self) -> bool {
        self.on("occhi")
    }
    pub fn volume(&self) -> f32 {
        // l'orecchio sente a gradini, non in proporzione
        (self.get("volume") as f32 / 8.0).powi(2)
    }
    /// 0 basso, 1 medio, 2 alto: quello scelto, o meno se il gioco si è dovuto regolare.
    pub fn detail(&self) -> usize {
        (self.get("dettaglio") as usize).min(self.stair().0)
    }
    /// Il mondo si disegna con un punto ogni quanti della finestra, per lato.
    pub fn each(&self) -> u32 {
        (3 - self.get("punti") as u32).max(self.stair().1)
    }
    pub fn eases(&self) -> bool {
        self.on("regola")
    }
    fn stair(&self) -> (usize, u32) {
        super::tier::STAIRS[if self.eases() { self.ease } else { 0 }]
    }
    pub fn shades(&self) -> bool {
        self.on("ombre")
    }
    pub fn shake(&self) -> f32 {
        self.get("scossoni") as f32 / 10.0
    }
    pub fn scale(&self) -> f32 {
        self.get("scritte") as f32 / 100.0
    }
    pub fn cross(&self) -> Color {
        [
            Color::srgb(0.97, 0.94, 0.88),
            Color::srgb(0.35, 0.90, 1.0),
            Color::srgb(0.45, 1.0, 0.45),
            Color::srgb(1.0, 0.45, 0.85),
        ][self.get("mirino") as usize]
    }
    pub fn compass(&self) -> bool {
        self.on("bussola")
    }
    pub fn hints(&self) -> bool {
        self.on("consigli")
    }
    pub fn frames(&self) -> bool {
        self.on("fotogrammi")
    }
}

/// Porta nella finestra le opzioni appena cambiate.
pub fn apply(opts: Res<Opts>, script: Option<Res<super::prova::Script>>, mut window: Single<&mut Window>) {
    if !opts.is_changed() || script.is_some() {
        return;
    }
    let mode = if opts.on("schermo") {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    let sync = if opts.on("sincronia") { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if window.mode != mode {
        window.mode = mode;
    }
    if window.present_mode != sync {
        window.present_mode = sync;
    }
}

#[test]
fn le_opzioni_si_salvano_e_si_rileggono() {
    let mut o = Opts::default();
    o.turn(0, 1);
    o.turn(at("visuale"), -1);
    o.turn(at("schermo"), 1);
    o.deck.put(1, crate::sim::deck::Wonder::Tares);
    o.bind(Do::Wing as usize, KeyCode::KeyF);
    o.tips = 5;
    assert_eq!(Opts::parse(&o.write()), o);
    // righe rotte o fuori misura non fanno danni
    let odd = Opts::parse("volume = 999\nmouse\nboh = 3\nscossoni = ciao\nusa = F13\n");
    assert_eq!((odd.get("volume"), odd.get("scossoni"), odd.key(Do::Use)), (10, 10, KeyCode::KeyE));
}

#[test]
fn due_azioni_non_stanno_sullo_stesso_tasto() {
    let mut o = Opts::default();
    o.bind(Do::Halo as usize, KeyCode::KeyE);
    assert_eq!((o.key(Do::Halo), o.key(Do::Use)), (KeyCode::KeyE, KeyCode::KeyQ));
    // nemmeno se qualcuno cambia il file a mano
    let odd = Opts::parse("salta = E\nusa = E\n");
    assert!((0..DOS).all(|i| (0..i).all(|j| odd.keys[i] != odd.keys[j])));
    // ogni azione sta al suo posto, e ogni tasto di partenza ha un nome
    assert!(KEYS.iter().enumerate().all(|(k, e)| e.0 as usize == k && name(e.3) != "?"));
}
