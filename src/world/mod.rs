mod block;
mod chunk;
mod generation;
mod mesh;

use bevy::prelude::*;

pub use block::BlockId;
pub use chunk::{ChunkCoord, VoxelWorld, CHUNK_HEIGHT, CHUNK_SIZE};

#[derive(SystemSet, Debug, Clone, Copy, Eq, Hash, PartialEq)]
pub struct WorldStartupSet;

#[derive(Component)]
struct ChunkEntity(ChunkCoord);

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VoxelWorld>()
            .add_systems(Startup, setup_world.in_set(WorldStartupSet))
            .add_systems(Update, rebuild_dirty_chunks);
    }
}

fn setup_world(
    mut commands: Commands,
    mut world: ResMut<VoxelWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    generation::generate_world(&mut world);

    let terrain_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        ..default()
    });

    for &coord in world.chunks.keys() {
        let chunk_mesh = mesh::build_chunk_mesh(&world, coord);
        commands.spawn((
            Mesh3d(meshes.add(chunk_mesh)),
            MeshMaterial3d(terrain_material.clone()),
            Transform::from_xyz(
                (coord.x * CHUNK_SIZE) as f32,
                0.0,
                (coord.z * CHUNK_SIZE) as f32,
            ),
            ChunkEntity(coord),
        ));
    }

    world.dirty_chunks.clear();

    commands.spawn((
        DirectionalLight::default(),
        Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            -1.0,
            -0.7,
            0.0,
        )),
    ));
}

fn rebuild_dirty_chunks(
    mut world: ResMut<VoxelWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    chunk_entities: Query<(&ChunkEntity, &Mesh3d)>,
) {
    if world.dirty_chunks.is_empty() {
        return;
    }

    let dirty = std::mem::take(&mut world.dirty_chunks);

    for coord in dirty {
        let Some((_, mesh_handle)) = chunk_entities
            .iter()
            .find(|(chunk, _)| chunk.0 == coord)
        else {
            continue;
        };

        let updated_mesh = mesh::build_chunk_mesh(&world, coord);
        if let Some(mesh_asset) = meshes.get_mut(&mesh_handle.0) {
            *mesh_asset = updated_mesh;
        }
    }
}
