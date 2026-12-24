mod biome;
mod block;
mod chunk;
mod generation;
mod hydrology;
mod mesh;
mod noise;

use bevy::{
    prelude::*,
    tasks::{futures_lite::future, AsyncComputeTaskPool, Task},
};

pub use biome::Biome;
pub use block::BlockId;
pub use chunk::{ChunkCoord, VoxelWorld, CHUNK_HEIGHT, CHUNK_SIZE};

#[derive(Component)]
struct ChunkEntity(ChunkCoord);

#[derive(Component)]
struct WaterChunkEntity(ChunkCoord);

#[derive(Resource, Default)]
struct WorldGenerationTask(Option<Task<VoxelWorld>>);

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VoxelWorld>()
            .init_resource::<WorldGenerationTask>()
            .add_systems(Startup, start_world_generation)
            .add_systems(Update, (poll_world_generation, rebuild_dirty_chunks).chain());
    }
}

fn start_world_generation(
    mut task_state: ResMut<WorldGenerationTask>,
    world: Res<VoxelWorld>,
) {
    let seed = world.seed;
    let pool = AsyncComputeTaskPool::get();

    task_state.0 = Some(pool.spawn(async move {
        let mut generated = VoxelWorld::default();
        generated.seed = seed;
        generation::generate_world(&mut generated);
        generated
    }));
}

fn poll_world_generation(
    mut task_state: ResMut<WorldGenerationTask>,
    mut world: ResMut<VoxelWorld>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let generated = {
        let Some(task) = task_state.0.as_mut() else {
            return;
        };
        future::block_on(future::poll_once(task))
    };

    let Some(generated) = generated else {
        return;
    };

    task_state.0 = None;
    *world = generated;

    let terrain_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        ..default()
    });
    let water_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.16, 0.49, 0.76, 0.72),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.16,
        ..default()
    });

    let mut coordinates: Vec<ChunkCoord> = world.chunks.keys().copied().collect();
    coordinates.sort_by_key(|coord| (coord.z, coord.x));

    for coord in coordinates {
        let terrain_mesh = mesh::build_chunk_mesh(&world, coord);
        commands.spawn((
            Mesh3d(meshes.add(terrain_mesh)),
            MeshMaterial3d(terrain_material.clone()),
            Transform::from_xyz(
                (coord.x * CHUNK_SIZE) as f32,
                0.0,
                (coord.z * CHUNK_SIZE) as f32,
            ),
            ChunkEntity(coord),
        ));

        let water_mesh = mesh::build_water_mesh(&world, coord);
        commands.spawn((
            Mesh3d(meshes.add(water_mesh)),
            MeshMaterial3d(water_material.clone()),
            Transform::from_xyz(
                (coord.x * CHUNK_SIZE) as f32,
                0.0,
                (coord.z * CHUNK_SIZE) as f32,
            ),
            WaterChunkEntity(coord),
        ));
    }

    commands.spawn((
        DirectionalLight {
            illuminance: 18_000.0,
            shadows_enabled: true,
            ..default()
        },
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
    terrain_entities: Query<(&ChunkEntity, &Mesh3d)>,
    water_entities: Query<(&WaterChunkEntity, &Mesh3d)>,
) {
    if world.dirty_chunks.is_empty() {
        return;
    }

    let dirty = std::mem::take(&mut world.dirty_chunks);

    for coord in dirty {
        if let Some((_, mesh_handle)) = terrain_entities
            .iter()
            .find(|(chunk, _)| chunk.0 == coord)
        {
            let updated_mesh = mesh::build_chunk_mesh(&world, coord);
            if let Some(mesh_asset) = meshes.get_mut(&mesh_handle.0) {
                *mesh_asset = updated_mesh;
            }
        }

        if let Some((_, mesh_handle)) = water_entities
            .iter()
            .find(|(chunk, _)| chunk.0 == coord)
        {
            let updated_mesh = mesh::build_water_mesh(&world, coord);
            if let Some(mesh_asset) = meshes.get_mut(&mesh_handle.0) {
                *mesh_asset = updated_mesh;
            }
        }
    }
}
