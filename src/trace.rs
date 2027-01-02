//! Solo con `--features misura`: quanto dura ogni sistema di Bevy e nostro, in media per fotogramma, tappa per tappa della prova
//! `folla`. Serve sul computer vero: senza scheda video il disegno occupa i processori e falsa tutto.
use bevy::log::tracing::{Id, Subscriber, span::Attributes};
use bevy::log::tracing_subscriber::{Layer, layer::Context, registry::LookupSpan};
use bevy::log::{BoxedLayer, tracing};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

#[derive(Default)]
struct Stat {
    sum: AtomicU64,
    max: AtomicU64,
    count: AtomicU64,
}
static ALL: LazyLock<Mutex<HashMap<String, Arc<Stat>>>> = LazyLock::new(Default::default);
thread_local! {
    static OPEN: RefCell<Vec<Instant>> = const { RefCell::new(vec![]) };
}

struct Name(String);
impl tracing::field::Visit for Name {
    fn record_str(&mut self, _: &tracing::field::Field, v: &str) {
        self.0 += " ";
        self.0 += v;
    }
    fn record_debug(&mut self, _: &tracing::field::Field, v: &dyn std::fmt::Debug) {
        self.0 += &format!(" {v:?}");
    }
}

struct Clock;
impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Clock {
    fn on_new_span(&self, a: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let what = a.metadata().name();
        // i pezzetti in cui un sistema si divide fra i processori sono migliaia, e stanno già nel conto del sistema
        if !matches!(what, "system" | "system_commands" | "schedule" | "sub app" | "main app" | "finish_command_buffers" | "queue_submit" | "present_frames" | "extract") {
            return;
        }
        let mut name = Name(what.into());
        // il numero di pezzi cambia ogni volta, e farebbe una voce per ognuno
        if !matches!(what, "queue_submit" | "finish_command_buffers") {
            a.record(&mut name);
        }
        let stat = ALL.lock().unwrap().entry(name.0).or_default().clone();
        if let Some(s) = ctx.span(id) {
            s.extensions_mut().insert(stat);
        }
    }
    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        if ctx.span(id).is_some_and(|s| s.extensions().get::<Arc<Stat>>().is_some()) {
            OPEN.with_borrow_mut(|o| o.push(Instant::now()));
        }
    }
    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(s) = ctx.span(id) else { return };
        let ext = s.extensions();
        let Some(stat) = ext.get::<Arc<Stat>>() else { return };
        let Some(from) = OPEN.with_borrow_mut(|o| o.pop()) else { return };
        let t = from.elapsed().as_nanos() as u64;
        stat.sum.fetch_add(t, Relaxed);
        stat.max.fetch_max(t, Relaxed);
        stat.count.fetch_add(1, Relaxed);
    }
}
pub fn layer(_: &mut bevy::prelude::App) -> Option<BoxedLayer> {
    Some(Box::new(Clock))
}

/// Scrive la tappa appena finita in `purgers-sistemi.txt` e ricomincia da zero.
pub fn turn(leg: &str) {
    let all = ALL.lock().unwrap();
    let take = |s: &Stat| (s.sum.swap(0, Relaxed) as f64 / 1e6, s.max.swap(0, Relaxed) as f64 / 1e6, s.count.swap(0, Relaxed));
    let mut rows: Vec<_> = all.iter().map(|(n, s)| (n, take(s))).filter(|r| r.1.2 > 0).collect();
    let frames = rows.iter().filter(|r| r.0.starts_with("main app")).map(|r| r.1.2).max().unwrap_or(1).max(1) as f64;
    rows.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    let Some(path) = std::env::current_exe().ok().map(|p| p.with_file_name("purgers-sistemi.txt")) else { return };
    let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) else { return };
    _ = writeln!(f, "\n=== {leg}: {frames} fotogrammi. Millesimi per fotogramma, volte per fotogramma, il peggiore");
    for (n, (sum, max, count)) in rows.iter().filter(|r| r.1.0 / frames > 0.01) {
        _ = writeln!(f, "{:7.3} {:6.1}x {max:7.2}  {n}", sum / frames, *count as f64 / frames);
    }
}
