mod player;
mod ui;
mod world;

use bevy::{prelude::*, window::WindowResolution};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arkadea".to_owned(),
                    resolution: WindowResolution::new(1440, 900),
                    resizable: true,
                    ..default()
                }),
                ..default()
            }),
        )
        .insert_resource(ClearColor(Color::srgb(0.58, 0.78, 0.96)))
        .add_plugins((world::WorldPlugin, player::PlayerPlugin, ui::HudPlugin))
        .run();
}
