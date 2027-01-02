// Su Windows niente finestra nera della console nella versione finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::type_complexity)]

mod diary;
mod sim;
mod view;

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{PresentMode, WindowMode};

fn main() {
    diary::start();
    let script = view::prova::from_args();
    let window = Window {
        title: view::NAMED.into(),
        present_mode: PresentMode::AutoVsync,
        resolution: view::prova::size(),
        mode: WindowMode::Windowed,
        // appare quando ha qualcosa da mostrare: vedi `view/dawn.rs`
        visible: script.is_some(),
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }).set(RenderPlugin {
        // nelle immagini di controllo niente fotogrammi neri in attesa dei materiali
        synchronous_pipeline_compilation: script.is_some(),
        ..default()
    }))
    .add_plugins(view::ViewPlugin);
    if let Some(s) = script {
        app.insert_resource(s).add_plugins(view::prova::plugin);
    }
    app.run();
}
