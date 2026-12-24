use bevy::prelude::*;

pub struct HudPlugin;

#[derive(Component)]
struct HudPanel;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud);
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Text::new(
            "ARKADEA  /  FIRST LAND\n\n             WASD  Move     Mouse  Look\n             Space  Jump    Shift  Sprint\n             LMB  Remove    RMB  Place\n             1 Grass   2 Dirt   3 Stone\n             4 Sand    5 Wood\n\n             Click to capture mouse  |  Esc to release",
        ),
        TextFont {
            font_size: 15.0,
            ..default()
        },
        TextColor(Color::srgb(0.94, 0.97, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: px(18),
            left: px(18),
            padding: UiRect::all(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.025, 0.04, 0.06, 0.78)),
        HudPanel,
    ));
}
