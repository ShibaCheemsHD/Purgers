//! Registro dell'avvio. Il gioco non ha console: senza questo, un errore all'avvio sarebbe invisibile.
//! Tutto quello che Bevy stampa finisce in `purgers-log.txt`, accanto all'eseguibile o nella cartella temporanea.
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

const NAME: &str = "purgers-log.txt";

pub fn start() {
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(NAME)));
    let places = beside.into_iter().chain([std::env::temp_dir().join(NAME)]);
    let Some((path, file)) = places.filter_map(|p| File::create(&p).ok().map(|f| (p, f))).next() else { return };
    let _ =
        writeln!(&file, "Purgers {} su {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
    os::redirect(&file);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        let trace = std::backtrace::Backtrace::force_capture();
        let _ = writeln!(&file, "\nERRORE: {info}\n{trace}");
        // un errore può trascinarne altri: la finestra basta una volta
        static SHOWN: std::sync::Once = std::sync::Once::new();
        SHOWN.call_once(|| complain(&path, &info.to_string()));
    }));
}

/// Righe per `purgers-prestazioni.txt`, da qualunque filo: durate del caricamento, scatti, materiali preparati in ritardo.
static NOTES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
pub fn note(s: String) {
    NOTES.lock().unwrap_or_else(|e| e.into_inner()).push(s);
}
pub fn notes() -> Vec<String> {
    std::mem::take(&mut *NOTES.lock().unwrap_or_else(|e| e.into_inner()))
}
/// Un cronometro a tappe.
pub struct Laps(&'static str, std::time::Instant, String);
impl Laps {
    pub fn new(what: &'static str) -> Laps {
        Laps(what, std::time::Instant::now(), String::new())
    }
    pub fn lap(&mut self, name: &str) {
        let s = self.1.elapsed().as_secs_f32();
        self.1 = std::time::Instant::now();
        self.2 += &format!(" {name} {s:.1}");
    }
}
impl Drop for Laps {
    fn drop(&mut self) {
        note(format!("{}:{} (secondi)", self.0, self.2));
    }
}

fn complain(path: &PathBuf, what: &str) {
    os::message(&format!("Purgers stopped because of an error.\n\n{what}\n\nDetails are in:\n{}", path.display()));
}

#[cfg(windows)]
mod os {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    const OUT: u32 = -11i32 as u32;
    const ERR: u32 = -12i32 as u32;

    /// Se chi avvia il gioco ha già rediretto l'uscita, la lascio com'è.
    pub fn redirect(file: &std::fs::File) {
        for which in [OUT, ERR] {
            // SAFETY: il file resta aperto per tutta la vita del processo, perché lo tiene il gancio degli errori.
            unsafe {
                if GetStdHandle(which).is_null() {
                    SetStdHandle(which, file.as_raw_handle());
                }
            }
        }
    }
    pub fn message(text: &str) {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide("Purgers"));
        // SAFETY: le due stringhe finiscono con zero e vivono fino alla chiusura della finestra.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
    }
}

#[cfg(not(windows))]
mod os {
    pub fn redirect(_: &std::fs::File) {}
    pub fn message(_: &str) {}
}
