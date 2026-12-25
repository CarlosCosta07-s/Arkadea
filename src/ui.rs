use bevy::prelude::*;

use crate::{
    player::SelectedBlock,
    world::{BlockId, ChunkFocus, ChunkRenderSettings, VoxelWorld, WorldPerformanceMetrics, WorldReady},
};

#[derive(Component)]
struct DebugOverlayPanel;

#[derive(Component)]
struct DebugOverlayText;

#[derive(Component)]
struct HotbarSlot(BlockId);

#[derive(Component)]
struct SelectedBlockLabel;

#[derive(Resource, Default)]
struct DebugOverlayState {
    visible: bool,
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugOverlayState>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (
                    toggle_debug_overlay,
                    update_debug_overlay,
                    update_hotbar,
                    update_selected_block_label,
                )
                    .chain(),
            );
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Text::new(
            "ARKADEA  /  FIELD TEST\n\n\
             WASD  Move     Mouse  Look\n\
             Space  Jump    Shift  Sprint\n\
             LMB  Break     RMB  Place\n\
             1–5  Select material\n\
             F3  Performance overlay\n\
             Middle mouse  Capture\n\
             Esc  Release cursor",
        ),
        TextFont {
            font_size: bevy::text::FontSize::Px(14.0),
            ..default()
        },
        TextColor(Color::srgb(0.94, 0.97, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: px(18),
            left: px(18),
            width: px(252),
            padding: UiRect::all(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.025, 0.04, 0.06, 0.78)),
    ));

    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: bevy::text::FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgb(0.90, 0.95, 0.98)),
        Node {
            position_type: PositionType::Absolute,
            top: px(18),
            right: px(18),
            width: px(330),
            padding: UiRect::all(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.025, 0.04, 0.06, 0.86)),
        Visibility::Hidden,
        DebugOverlayPanel,
        DebugOverlayText,
    ));

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: px(22),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        },
    ))
    .with_children(|bar| {
        let slots = [
            (BlockId::Grass, "Grass"),
            (BlockId::Dirt, "Dirt"),
            (BlockId::Stone, "Stone"),
            (BlockId::Sand, "Sand"),
            (BlockId::Wood, "Wood"),
        ];

        for (index, (block, label)) in slots.into_iter().enumerate() {
            let selected = index == 0;
            bar.spawn((
                Node {
                    width: px(74),
                    height: px(54),
                    padding: UiRect::all(px(6)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(if selected {
                    Color::srgba(0.20, 0.34, 0.23, 0.96)
                } else {
                    Color::srgba(0.025, 0.04, 0.06, 0.84)
                }),
                HotbarSlot(block),
            ))
            .with_children(|slot| {
                slot.spawn((
                    Text::new(format!("{}\n{}", index + 1, label)),
                    TextFont {
                        font_size: bevy::text::FontSize::Px(14.0),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(Color::srgb(0.95, 0.97, 0.98)),
                ));
            });
        }
    });

    commands.spawn((
        Text::new("Selected: Grass"),
        TextFont {
            font_size: bevy::text::FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgb(0.96, 0.97, 0.90)),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: px(84),
            justify_content: JustifyContent::Center,
            ..default()
        },
        SelectedBlockLabel,
    ));

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .with_children(|center| {
        center.spawn((
            Text::new("·"),
            TextFont {
                font_size: bevy::text::FontSize::Px(24.0),
                ..default()
            },
            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.9)),
        ));
    });
}

fn toggle_debug_overlay(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<DebugOverlayState>,
    mut panels: Query<&mut Visibility, With<DebugOverlayPanel>>,
) {
    if !keyboard.just_pressed(KeyCode::F3) {
        return;
    }

    state.visible = !state.visible;
    for mut visibility in &mut panels {
        *visibility = if state.visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_debug_overlay(
    state: Res<DebugOverlayState>,
    ready: Res<WorldReady>,
    world: Res<VoxelWorld>,
    focus: Res<ChunkFocus>,
    settings: Res<ChunkRenderSettings>,
    metrics: Res<WorldPerformanceMetrics>,
    mut labels: Query<&mut Text, With<DebugOverlayText>>,
) {
    if !state.visible {
        return;
    }

    let status = if ready.0 { "READY" } else { "GENERATING" };
    let chunk_x = (focus.0.x / 16.0).floor() as i32;
    let chunk_z = (focus.0.y / 16.0).floor() as i32;

    let value = format!(
        "ARKADEA  /  RUNTIME DIAGNOSTICS\n\
         WORLD  {status}     SEED  0x{:08X}\n\
         DATA CHUNKS  {}     FOCUS  ({chunk_x}, {chunk_z})\n\
         RENDER RADIUS  {} chunks     RESIDENT  {}\n\n\
         MESH BUILDS\n\
         Initial  {}     Edited  {}\n\
         Last  {:.2} ms     Average  {:.2} ms     Peak  {:.2} ms\n\
         Stale results  {}     Out of range  {}\n\n\
         TERRAIN  {} quads  /  {} vertices  /  {} indices\n\
         WATER    {} quads  /  {} vertices  /  {} indices\n\n\
         Press F3 to hide this panel",
        world.seed,
        world.chunks.len(),
        settings.view_distance_chunks,
        metrics.render_resident_chunks,
        metrics.initial_mesh_builds,
        metrics.dirty_mesh_builds,
        metrics.last_mesh_build_ms,
        metrics.average_mesh_build_ms,
        metrics.peak_mesh_build_ms,
        metrics.stale_mesh_results_discarded,
        metrics.mesh_results_discarded_out_of_range,
        metrics.terrain_quads,
        metrics.terrain_vertices,
        metrics.terrain_indices,
        metrics.water_quads,
        metrics.water_vertices,
        metrics.water_indices,
    );

    for mut label in &mut labels {
        label.0.clone_from(&value);
    }
}

fn update_hotbar(
    selected: Res<SelectedBlock>,
    mut slots: Query<(&HotbarSlot, &mut BackgroundColor)>,
) {
    if !selected.is_changed() {
        return;
    }

    for (slot, mut background) in &mut slots {
        background.0 = if slot.0 == selected.0 {
            Color::srgba(0.20, 0.34, 0.23, 0.96)
        } else {
            Color::srgba(0.025, 0.04, 0.06, 0.84)
        };
    }
}

fn update_selected_block_label(
    selected: Res<SelectedBlock>,
    mut labels: Query<&mut Text, With<SelectedBlockLabel>>,
) {
    if !selected.is_changed() {
        return;
    }

    for mut label in &mut labels {
        label.0 = format!("Selected: {}", selected.0.display_name());
    }
}
