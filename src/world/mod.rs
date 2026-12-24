mod biome;
mod block;
mod chunk;
mod generation;
mod hydrology;
mod mesh;
mod noise;

use std::sync::Arc;

use bevy::{
    prelude::*,
    tasks::{futures_lite::future, AsyncComputeTaskPool, Task},
};

pub use biome::Biome;
pub use block::BlockId;
pub use chunk::{ChunkCoord, VoxelWorld, CHUNK_HEIGHT, CHUNK_SIZE};

const MAX_CHUNK_UPLOADS_PER_FRAME: usize = 4;

#[derive(Component)]
struct ChunkEntity(ChunkCoord);

#[derive(Component)]
struct WaterChunkEntity(ChunkCoord);

#[derive(Resource, Default)]
struct WorldGenerationTask(Option<Task<VoxelWorld>>);

#[derive(Resource, Default)]
struct PendingChunkMeshes {
    tasks: Vec<Task<ChunkMeshes>>,
}

#[derive(Resource, Clone)]
struct ChunkMaterials {
    terrain: Handle<StandardMaterial>,
    water: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
pub struct WorldReady(pub bool);

struct ChunkMeshes {
    coord: ChunkCoord,
    terrain: Mesh,
    water: Mesh,
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VoxelWorld>()
            .init_resource::<WorldReady>()
            .init_resource::<WorldGenerationTask>()
            .init_resource::<PendingChunkMeshes>()
            .add_systems(Startup, start_world_generation)
            .add_systems(
                Update,
                (
                    poll_world_generation,
                    poll_chunk_meshes,
                    rebuild_dirty_chunks,
                )
                    .chain(),
            );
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
    mut pending: ResMut<PendingChunkMeshes>,
    mut world: ResMut<VoxelWorld>,
    mut commands: Commands,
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
    commands.insert_resource(ChunkMaterials {
        terrain: terrain_material,
        water: water_material,
    });

    // One immutable world snapshot is shared by all chunk workers. This avoids
    // cloning the voxel map once per chunk and keeps mesh jobs off the main
    // thread, following the concurrent chunk-work principle used by C2ME.
    let snapshot = Arc::new(world.clone());
    let pool = AsyncComputeTaskPool::get();
    let mut coordinates: Vec<ChunkCoord> = world.chunks.keys().copied().collect();
    coordinates.sort_by_key(|coord| (coord.z, coord.x));

    for coord in coordinates {
        let worker_snapshot = Arc::clone(&snapshot);
        pending.tasks.push(pool.spawn(async move {
            ChunkMeshes {
                coord,
                terrain: mesh::build_chunk_mesh(&worker_snapshot, coord),
                water: mesh::build_water_mesh(&worker_snapshot, coord),
            }
        }));
    }
}

fn poll_chunk_meshes(
    mut pending: ResMut<PendingChunkMeshes>,
    materials: Option<Res<ChunkMaterials>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut world_ready: ResMut<WorldReady>,
    world: Res<VoxelWorld>,
) {
    let Some(materials) = materials else {
        return;
    };
    let terrain_material = materials.terrain.clone();
    let water_material = materials.water.clone();
    let mut completed_this_frame = 0;

    let mut index = 0;
    while index < pending.tasks.len()
        && completed_this_frame < MAX_CHUNK_UPLOADS_PER_FRAME
    {
        let result = future::block_on(future::poll_once(&mut pending.tasks[index]));
        let Some(chunk_meshes) = result else {
            index += 1;
            continue;
        };

        pending.tasks.swap_remove(index);

        let coord = chunk_meshes.coord;
        let transform = Transform::from_xyz(
            (coord.x * CHUNK_SIZE) as f32,
            0.0,
            (coord.z * CHUNK_SIZE) as f32,
        );

        commands.spawn((
            Mesh3d(meshes.add(chunk_meshes.terrain)),
            MeshMaterial3d(terrain_material.clone()),
            transform,
            ChunkEntity(coord),
        ));
        commands.spawn((
            Mesh3d(meshes.add(chunk_meshes.water)),
            MeshMaterial3d(water_material.clone()),
            transform,
            WaterChunkEntity(coord),
        ));

        completed_this_frame += 1;
    }

    if pending.tasks.is_empty() && !world.chunks.is_empty() {
        world_ready.0 = true;
    }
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
