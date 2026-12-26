use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};

use crate::world::{BlockId, ChunkFocus, VoxelWorld, WorldReady};

const EYE_HEIGHT: f32 = 1.65;
const GRAVITY: f32 = 22.0;
const JUMP_SPEED: f32 = 8.0;
const MOUSE_SENSITIVITY: f32 = 0.0024;
const WORLD_MIN: f32 = -63.5;
const WORLD_MAX: f32 = 79.5;
const INTERACTION_REACH: f32 = 8.0;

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
            .add_systems(
                Update,
                (spawn_player_when_ready, move_player, interact_with_world).chain(),
            );
    }
}

fn spawn_player_when_ready(
    mut commands: Commands,
    world: Res<VoxelWorld>,
    world_ready: Res<WorldReady>,
    existing_camera: Query<Entity, With<PlayerCamera>>,
) {
    if !world_ready.0 || world.chunks.is_empty() || !existing_camera.is_empty() {
        return;
    }

    // Search outward from the world origin for a dry, walkable starting cell.
    // The generated seed is free to place its coastlines and lakes naturally.
    let mut spawn = None;
    'search: for radius in 0_i32..=56 {
        for z in -radius..=radius {
            for x in -radius..=radius {
                if x.abs().max(z.abs()) != radius {
                    continue;
                }
                let Some(ground_y) = world.highest_ground_y(x, z) else {
                    continue;
                };
                let feet_cell = IVec3::new(x, ground_y + 1, z);
                let feet_block = world.get_block(feet_cell);
                let head_block = world.get_block(feet_cell + IVec3::Y);
                if !feet_block.is_solid()
                    && !feet_block.is_water()
                    && !head_block.is_solid()
                    && !head_block.is_water()
                {
                    spawn = Some((x, ground_y, z));
                    break 'search;
                }
            }
        }
    }

    let Some((x, ground_y, z)) = spawn else {
        return;
    };

    commands.spawn((
        Camera3d::default(),
        AmbientLight {
            color: Color::srgb(0.72, 0.82, 1.0),
            brightness: 145.0,
            ..default()
        },
        Transform::from_xyz(
            x as f32 + 0.5,
            ground_y as f32 + 1.0 + EYE_HEIGHT,
            z as f32 + 0.5,
        ),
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
    mut player: Query<(&mut Transform, &mut PlayerMotion), With<PlayerCamera>>,
    mut cursor: Single<&mut CursorOptions>,
    mut focus: ResMut<ChunkFocus>,
) {
    let Ok((mut transform, mut motion)) = player.single_mut() else {
        return;
    };
    focus.0 = Vec2::new(transform.translation.x, transform.translation.z);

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

        let raw_candidate = transform.translation + direction * speed * delta_seconds;
        let mut candidate = Vec3::new(
            raw_candidate.x.clamp(WORLD_MIN, WORLD_MAX),
            raw_candidate.y,
            raw_candidate.z.clamp(WORLD_MIN, WORLD_MAX),
        );

        // A one-block step allowance keeps the controller usable on voxel
        // terrain without introducing a heavyweight physics dependency.
        if motion.grounded {
            if let Some(next_ground) = world
                .highest_ground_y(candidate.x.floor() as i32, candidate.z.floor() as i32)
                .map(|y| y as f32 + 1.0 + EYE_HEIGHT)
            {
                if (next_ground - transform.translation.y).abs() <= 1.05 {
                    candidate.y = next_ground;
                }
            }
        }

        if can_occupy(&world, candidate) {
            transform.translation = candidate;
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

    focus.0 = Vec2::new(transform.translation.x, transform.translation.z);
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

fn block_intersects_player(block: IVec3, eye_position: Vec3) -> bool {
    let block_min = Vec3::new(block.x as f32, block.y as f32, block.z as f32);
    let block_max = block_min + Vec3::ONE;
    let player_min = Vec3::new(
        eye_position.x - 0.25,
        eye_position.y - EYE_HEIGHT,
        eye_position.z - 0.25,
    );
    let player_max = Vec3::new(
        eye_position.x + 0.25,
        eye_position.y + 0.15,
        eye_position.z + 0.25,
    );

    block_min.x < player_max.x
        && block_max.x > player_min.x
        && block_min.y < player_max.y
        && block_max.y > player_min.y
        && block_min.z < player_max.z
        && block_max.z > player_min.z
}

fn interact_with_world(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Single<&CursorOptions>,
    camera: Query<&Transform, With<PlayerCamera>>,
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

    let Ok(camera) = camera.single() else {
        return;
    };
    let origin = camera.translation;
    let direction = camera.forward().as_vec3();
    let Some((hit, adjacent)) = trace_voxel(&world, origin, direction) else {
        return;
    };

    if remove {
        world.set_block(hit, BlockId::Air);
    } else if place
        && world.get_block(adjacent) == BlockId::Air
        && !block_intersects_player(adjacent, origin)
    {
        world.set_block(adjacent, selected.0);
    }
}

/// Amanatides–Woo voxel traversal: visits each crossed cell once and returns
/// the exact empty cell adjacent to the first solid block.
fn trace_voxel(
    world: &VoxelWorld,
    origin: Vec3,
    direction: Vec3,
) -> Option<(IVec3, IVec3)> {
    let mut cell = origin.floor().as_ivec3();
    let step = IVec3::new(
        sign_step(direction.x),
        sign_step(direction.y),
        sign_step(direction.z),
    );

    let infinity = f32::INFINITY;
    let delta = Vec3::new(
        if direction.x == 0.0 { infinity } else { direction.x.abs().recip() },
        if direction.y == 0.0 { infinity } else { direction.y.abs().recip() },
        if direction.z == 0.0 { infinity } else { direction.z.abs().recip() },
    );

    let mut max = Vec3::new(
        first_boundary_distance(origin.x, cell.x, direction.x),
        first_boundary_distance(origin.y, cell.y, direction.y),
        first_boundary_distance(origin.z, cell.z, direction.z),
    );

    if world.get_block(cell).is_solid() {
        return Some((cell, cell));
    }

    let mut previous = cell;
    for _ in 0..256 {
        let distance;
        if max.x <= max.y && max.x <= max.z {
            distance = max.x;
            cell.x += step.x;
            max.x += delta.x;
        } else if max.y <= max.z {
            distance = max.y;
            cell.y += step.y;
            max.y += delta.y;
        } else {
            distance = max.z;
            cell.z += step.z;
            max.z += delta.z;
        }

        if distance > INTERACTION_REACH {
            break;
        }

        if world.get_block(cell).is_solid() {
            return Some((cell, previous));
        }

        previous = cell;
    }

    None
}

#[inline]
fn sign_step(value: f32) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

#[inline]
fn first_boundary_distance(origin: f32, cell: i32, direction: f32) -> f32 {
    if direction > 0.0 {
        (cell as f32 + 1.0 - origin) / direction
    } else if direction < 0.0 {
        (origin - cell as f32) / -direction
    } else {
        f32::INFINITY
    }
}
