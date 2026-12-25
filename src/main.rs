// Su Windows niente finestra nera della console nella versione finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::type_complexity)]

mod diary;
mod sim;
mod view;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowMode, WindowResolution};

fn main() {
    diary::start();
    let script = view::prova::from_args();
    let window = Window {
        title: "Purgers - prova smembramento".into(),
        present_mode: PresentMode::AutoVsync,
        resolution: if script.is_some() { WindowResolution::new(1600, 900) } else { WindowResolution::new(1600, 900) },
        mode: WindowMode::Windowed,
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .add_plugins(view::ViewPlugin);
    if let Some(s) = script {
        app.insert_resource(s).add_plugins(view::prova::plugin);
    }
    app.run();
}
