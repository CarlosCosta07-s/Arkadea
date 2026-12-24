use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};

use crate::world::{BlockId, VoxelWorld, WorldStartupSet};

const EYE_HEIGHT: f32 = 1.65;
const GRAVITY: f32 = 22.0;
const JUMP_SPEED: f32 = 8.0;
const MOUSE_SENSITIVITY: f32 = 0.0024;

#[derive(Component)]
struct PlayerCamera;

#[derive(Component)]
struct PlayerMotion {
    yaw: f32,
    pitch: f32,
    vertical_velocity: f32,
    grounded: bool,
}

#[derive(Resource)]
pub struct SelectedBlock(pub BlockId);

impl Default for SelectedBlock {
    fn default() -> Self {
        Self(BlockId::Grass)
    }
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedBlock>()
            .add_systems(Startup, spawn_player.after(WorldStartupSet))
            .add_systems(Update, (move_player, interact_with_world).chain());
    }
}

fn spawn_player(mut commands: Commands, world: Res<VoxelWorld>) {
    let ground = world.highest_ground_y(0, 8).unwrap_or(12) as f32;
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, ground + 1.0 + EYE_HEIGHT, 8.0),
        PlayerCamera,
        PlayerMotion {
            yaw: 0.0,
            pitch: 0.0,
            vertical_velocity: 0.0,
            grounded: true,
        },
    ));
}

fn move_player(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    world: Res<VoxelWorld>,
    mut player: Single<(&mut Transform, &mut PlayerMotion), With<PlayerCamera>>,
    mut cursor: Single<&mut CursorOptions>,
) {
    let (mut transform, mut motion) = player.into_inner();

    if keyboard.just_pressed(KeyCode::Escape) {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    } else if cursor.grab_mode != CursorGrabMode::Locked
        && mouse_buttons.just_pressed(MouseButton::Middle)
    {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
        return;
    }

    if cursor.grab_mode == CursorGrabMode::Locked {
        let delta = mouse_motion.delta;
        motion.yaw -= delta.x * MOUSE_SENSITIVITY;
        motion.pitch = (motion.pitch - delta.y * MOUSE_SENSITIVITY)
            .clamp(-1.53, 1.53);
    }

    transform.rotation =
        Quat::from_euler(EulerRot::YXZ, motion.yaw, motion.pitch, 0.0);

    let delta_seconds = time.delta_secs().min(0.05);
    let forward = transform.forward().as_vec3();
    let right = transform.right().as_vec3();
    let mut direction = Vec3::ZERO;

    if keyboard.pressed(KeyCode::KeyW) {
        direction += Vec3::new(forward.x, 0.0, forward.z);
    }
    if keyboard.pressed(KeyCode::KeyS) {
        direction -= Vec3::new(forward.x, 0.0, forward.z);
    }
    if keyboard.pressed(KeyCode::KeyD) {
        direction += Vec3::new(right.x, 0.0, right.z);
    }
    if keyboard.pressed(KeyCode::KeyA) {
        direction -= Vec3::new(right.x, 0.0, right.z);
    }

    if direction.length_squared() > 0.0 {
        direction = direction.normalize();
        let speed = if keyboard.pressed(KeyCode::ShiftLeft) {
            8.5
        } else {
            5.2
        };

        let candidate = transform.translation + direction * speed * delta_seconds;
        if can_occupy(&world, candidate) {
            transform.translation.x = candidate.x;
            transform.translation.z = candidate.z;
        }
    }

    let ground_y = world
        .highest_ground_y(
            transform.translation.x.floor() as i32,
            transform.translation.z.floor() as i32,
        )
        .map(|y| y as f32 + 1.0 + EYE_HEIGHT);

    if let Some(ground_y) = ground_y {
        if motion.vertical_velocity <= 0.0
            && transform.translation.y <= ground_y + 0.08
        {
            transform.translation.y = ground_y;
            motion.vertical_velocity = 0.0;
            motion.grounded = true;
        } else if motion.grounded && ground_y <= transform.translation.y + 1.05 {
            transform.translation.y = ground_y;
        } else {
            motion.grounded = false;
        }
    } else {
        motion.grounded = false;
    }

    if motion.grounded && keyboard.just_pressed(KeyCode::Space) {
        motion.vertical_velocity = JUMP_SPEED;
        motion.grounded = false;
    }

    if !motion.grounded {
        motion.vertical_velocity -= GRAVITY * delta_seconds;
        transform.translation.y += motion.vertical_velocity * delta_seconds;

        if let Some(ground_y) = ground_y {
            if transform.translation.y <= ground_y {
                transform.translation.y = ground_y;
                motion.vertical_velocity = 0.0;
                motion.grounded = true;
            }
        }
    }
}

fn can_occupy(world: &VoxelWorld, eye_position: Vec3) -> bool {
    let feet_y = eye_position.y - EYE_HEIGHT;
    for offset_x in [-0.25, 0.25] {
        for offset_z in [-0.25, 0.25] {
            for offset_y in [0.15, 0.85, 1.45] {
                let position = IVec3::new(
                    (eye_position.x + offset_x).floor() as i32,
                    (feet_y + offset_y).floor() as i32,
                    (eye_position.z + offset_z).floor() as i32,
                );

                if world.get_block(position).is_solid() {
                    return false;
                }
            }
        }
    }

    true
}

fn interact_with_world(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Single<&CursorOptions>,
    camera: Single<&Transform, With<PlayerCamera>>,
    mut world: ResMut<VoxelWorld>,
    mut selected: ResMut<SelectedBlock>,
) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        selected.0 = BlockId::Grass;
    } else if keyboard.just_pressed(KeyCode::Digit2) {
        selected.0 = BlockId::Dirt;
    } else if keyboard.just_pressed(KeyCode::Digit3) {
        selected.0 = BlockId::Stone;
    } else if keyboard.just_pressed(KeyCode::Digit4) {
        selected.0 = BlockId::Sand;
    } else if keyboard.just_pressed(KeyCode::Digit5) {
        selected.0 = BlockId::Wood;
    }

    if cursor.grab_mode != CursorGrabMode::Locked {
        return;
    }

    let remove = mouse.just_pressed(MouseButton::Left);
    let place = mouse.just_pressed(MouseButton::Right);
    if !remove && !place {
        return;
    }

    let origin = camera.translation;
    let direction = camera.forward().as_vec3();
    let Some((hit, adjacent)) = trace_voxel(&world, origin, direction) else {
        return;
    };

    if remove {
        world.set_block(hit, BlockId::Air);
    } else if place {
        let player_cell = origin.floor().as_ivec3();
        if adjacent != player_cell && world.get_block(adjacent) == BlockId::Air {
            world.set_block(adjacent, selected.0);
        }
    }
}

fn trace_voxel(
    world: &VoxelWorld,
    origin: Vec3,
    direction: Vec3,
) -> Option<(IVec3, IVec3)> {
    let mut previous = origin.floor().as_ivec3();

    // Small fixed steps keep this first interaction pass easy to audit. A
    // voxel DDA traversal will replace it as part of the interaction upgrade.
    for step in 1..=240 {
        let distance = step as f32 * 0.035;
        let cell = (origin + direction * distance).floor().as_ivec3();

        if cell == previous {
            continue;
        }

        if world.get_block(cell).is_solid() {
            return Some((cell, previous));
        }

        previous = cell;
    }

    None
}
