//! Le opzioni di chi gioca, salvate in un file di testo accanto al gioco.
use crate::sim::deck::Deck;
use crate::sim::miracle::Loadout;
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
    Map,
}
pub const DOS: usize = 12;
/// Nome nel file, a schermo, e tasto di partenza.
pub const KEYS: [(Do, &str, &str, KeyCode); DOS] = [
    (Do::Ahead, "avanti", "Avanti", KeyCode::KeyW),
    (Do::Back, "indietro", "Indietro", KeyCode::KeyS),
    (Do::Left, "sinistra", "A sinistra", KeyCode::KeyA),
    (Do::Right, "destra", "A destra", KeyCode::KeyD),
    (Do::Run, "corri", "Corri", KeyCode::ShiftLeft),
    (Do::Jump, "salta", "Salta", KeyCode::Space),
    (Do::Wing, "ala", "Colpo d'ala; tenuto: volo", KeyCode::ControlLeft),
    (Do::Reload, "ricarica", "Ricarica", KeyCode::KeyR),
    (Do::Halo, "aureola", "Aureola: lancia un miracolo", KeyCode::KeyQ),
    (Do::Use, "usa", "Usa, apri, chiama il montacarichi", KeyCode::KeyE),
    (Do::Supply, "rifornimento", "Chiama il rifornimento", KeyCode::KeyT),
    (Do::Map, "mappa", "Mappa e miracoli", KeyCode::Tab),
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
        (Space, "SPAZIO"),
        (Tab, "TAB"),
        (ShiftLeft, "SHIFT"),
        (ShiftRight, "SHIFT DES"),
        (ControlLeft, "CTRL"),
        (ControlRight, "CTRL DES"),
        (AltLeft, "ALT"),
        (AltRight, "ALT GR"),
        (CapsLock, "MAIUSC"),
        (ArrowUp, "SU"),
        (ArrowDown, "GIÙ"),
        (ArrowLeft, "SINISTRA"),
        (ArrowRight, "DESTRA"),
        (Comma, "VIRGOLA"),
        (Period, "PUNTO"),
        (Slash, "TRATTINO"),
        (Backquote, "TILDE"),
        (IntlBackslash, "MINORE"),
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
    pub set: Loadout,
    /// I quattro miracoli giganti scelti al banco.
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
pub const LIST: [Entry; 17] = [
    entry("mouse", "Sensibilità", "Quanto gira la visuale muovendo il mouse", "MOUSE", (1, 20, 1), 10),
    entry("mira", "Sensibilità in mira", "Lo stesso, mentre miri in prima persona", "MOUSE", (1, 20, 1), 10),
    entry("inverti", "Inverti su e giù", "Spingendo il mouse in avanti si guarda in basso", "MOUSE", (0, 1, 1), 0),
    entry("scossoni", "Scossoni", "Quanto trema la visuale per colpi ed esplosioni", "VISUALE", (0, 10, 1), 10),
    entry("visuale", "Campo visivo", "Quanto mondo si vede ai lati", "VISUALE", (75, 110, 5), 90),
    entry("volume", "Volume", "Tutti i suoni del gioco", "SUONO", (0, 10, 1), 8),
    entry("schermo", "Schermo intero", "Il gioco occupa tutto lo schermo", "SCHERMO", (0, 1, 1), 0),
    entry(
        "sincronia",
        "Sincronia verticale",
        "Toglie gli strappi dell'immagine, ma limita i fotogrammi",
        "SCHERMO",
        (0, 1, 1),
        1,
    ),
    entry(
        "dettaglio",
        "Dettaglio",
        "Abbassalo se il gioco va a scatti: ombre, bordi e cose lontane più semplici",
        "SCHERMO",
        (0, 2, 1),
        1,
    ),
    entry(
        "punti",
        "Risoluzione del mondo",
        "Con meno punti il gioco corre molto di più. Scritte e segni restano nitidi",
        "SCHERMO",
        (0, 2, 1),
        2,
    ),
    entry(
        "regola",
        "Si regola da solo",
        "Se la scheda video non sta al passo abbassa risoluzione e dettaglio, finché non chiudi il gioco",
        "SCHERMO",
        (0, 1, 1),
        1,
    ),
    entry("ombre", "Ombre dei fari", "Spegnile se il gioco va a scatti", "SCHERMO", (0, 1, 1), 1),
    entry(
        "scritte",
        "Grandezza",
        "Ingrandisce o rimpicciolisce tutte le scritte e i segni",
        "INTERFACCIA",
        (80, 130, 5),
        100,
    ),
    entry("mirino", "Colore del mirino", "Scegli quello che vedi meglio", "INTERFACCIA", (0, 3, 1), 0),
    entry("bussola", "Bussola", "Il nastro in alto con nidi, montacarichi e ritrovamenti", "INTERFACCIA", (0, 1, 1), 1),
    entry("consigli", "Suggerimenti", "Spiegano i comandi la prima volta che servono", "INTERFACCIA", (0, 1, 1), 1),
    entry(
        "fotogrammi",
        "Mostra i fotogrammi",
        "Quanti fotogrammi al secondo, in alto a destra",
        "INTERFACCIA",
        (0, 1, 1),
        0,
    ),
];
/// Dove stanno le voci che servono al resto del gioco.
fn at(key: &str) -> usize {
    LIST.iter().position(|e| e.key == key).unwrap()
}

/// Nomi nel file delle righe che non sono voci.
const ROUNDS: &str = "miracoli";
const DECK: &str = "mazzo";
const TIPS: &str = "letti";

impl Default for Opts {
    fn default() -> Opts {
        Opts { list: std::array::from_fn(|k| LIST[k].usual), keys: KEYS.map(|k| k.3), set: Loadout::default(), deck: Deck::default(), tips: 0, ease: 0 }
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
                ROUNDS => o.set = Loadout::load(v).unwrap_or_default(),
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
        let set = [(ROUNDS, self.set.save()), (DECK, self.deck.save()), (TIPS, self.tips.to_string())];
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
            "dettaglio" => ["basso", "medio", "alto"][v as usize].into(),
            "punti" => ["un terzo", "metà", "piena"][v as usize].into(),
            "mirino" => ["osso", "azzurro", "verde", "rosa"][v as usize].into(),
            _ if e.max == 1 => if v == 1 { "sì" } else { "no" }.into(),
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
    o.set.rounds[0].second = !o.set.rounds[0].second;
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
