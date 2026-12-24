mod biome;
mod block;
mod chunk;
mod generation;
mod hydrology;
mod mesh;
mod noise;

use std::{collections::{HashMap, HashSet}, sync::Arc};

use bevy::{
    prelude::*,
    tasks::{futures_lite::future, AsyncComputeTaskPool, Task},
};

pub use biome::Biome;
pub use block::BlockId;
pub use chunk::{ChunkCoord, VoxelWorld, CHUNK_HEIGHT, CHUNK_SIZE};

const MAX_CHUNK_UPLOADS_PER_FRAME: usize = 4;
const MAX_DIRTY_CHUNK_BUILDS_IN_FLIGHT: usize = 8;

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

#[derive(Resource, Default)]
struct ChunkMeshVersions(HashMap<ChunkCoord, u64>);

impl ChunkMeshVersions {
    fn bump(&mut self, coord: ChunkCoord) -> u64 {
        let version = self.0.entry(coord).or_default();
        *version = version.saturating_add(1);
        *version
    }

    fn is_current(&self, coord: ChunkCoord, version: u64) -> bool {
        self.0.get(&coord).copied().unwrap_or_default() == version
    }
}

#[derive(Resource, Default)]
struct DirtyChunkRebuilds {
    tasks: Vec<Task<DirtyChunkMeshes>>,
    in_flight: HashSet<ChunkCoord>,
    queued: HashSet<ChunkCoord>,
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

struct DirtyChunkMeshes {
    coord: ChunkCoord,
    version: u64,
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
            .init_resource::<ChunkMeshVersions>()
            .init_resource::<DirtyChunkRebuilds>()
            .add_systems(Startup, start_world_generation)
            .add_systems(
                Update,
                (
                    poll_world_generation,
                    poll_chunk_meshes,
                    poll_dirty_chunk_meshes,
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

fn poll_dirty_chunk_meshes(
    mut pending: ResMut<DirtyChunkRebuilds>,
    versions: Res<ChunkMeshVersions>,
    world: Res<VoxelWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    terrain_entities: Query<(&ChunkEntity, &Mesh3d)>,
    water_entities: Query<(&WaterChunkEntity, &Mesh3d)>,
) {
    let mut completed = Vec::new();
    let mut index = 0;

    while index < pending.tasks.len() {
        let result = future::block_on(future::poll_once(&mut pending.tasks[index]));
        let Some(result) = result else {
            index += 1;
            continue;
        };

        pending.tasks.swap_remove(index);
        pending.in_flight.remove(&result.coord);

        // Never publish an older mesh if another edit happened while this
        // worker was running. The dirty set is also checked because edits may
        // be waiting to have their version incremented in the next system.
        if versions.is_current(result.coord, result.version)
            && !world.dirty_chunks.contains(&result.coord)
        {
            completed.push(result);
        } else {
            pending.queued.insert(result.coord);
        }
    }

    for result in completed {
        for (chunk, mesh_handle) in &terrain_entities {
            if chunk.0 == result.coord {
                if let Some(mut mesh_asset) = meshes.get_mut(&mesh_handle.0) {
                    *mesh_asset = result.terrain;
                }
                break;
            }
        }

        for (chunk, mesh_handle) in &water_entities {
            if chunk.0 == result.coord {
                if let Some(mut mesh_asset) = meshes.get_mut(&mesh_handle.0) {
                    *mesh_asset = result.water;
                }
                break;
            }
        }
    }
}

fn rebuild_dirty_chunks(
    mut world: ResMut<VoxelWorld>,
    mut versions: ResMut<ChunkMeshVersions>,
    mut pending: ResMut<DirtyChunkRebuilds>,
) {
    // Coalesce multiple edits to the same chunk into one latest-version job.
    let dirty = std::mem::take(&mut world.dirty_chunks);
    for coord in dirty {
        versions.bump(coord);
        pending.queued.insert(coord);
    }

    let available = MAX_DIRTY_CHUNK_BUILDS_IN_FLIGHT
        .saturating_sub(pending.in_flight.len());
    if available == 0 || pending.queued.is_empty() {
        return;
    }

    // A chunk with an active worker stays queued, but never gets a second
    // concurrent job. Its newest snapshot is scheduled after that worker ends.
    let mut coordinates: Vec<_> = pending
        .queued
        .iter()
        .copied()
        .filter(|coord| !pending.in_flight.contains(coord))
        .collect();
    coordinates.sort_by_key(|coord| (coord.z, coord.x));
    coordinates.truncate(available);

    // One immutable snapshot is shared by this batch of background jobs.
    let snapshot = Arc::new(world.clone());
    let pool = AsyncComputeTaskPool::get();

    for coord in coordinates {
        pending.queued.remove(&coord);
        if !snapshot.chunks.contains_key(&coord) {
            continue;
        }

        let version = versions.0.get(&coord).copied().unwrap_or_default();
        let worker_snapshot = Arc::clone(&snapshot);
        pending.in_flight.insert(coord);
        pending.tasks.push(pool.spawn(async move {
            DirtyChunkMeshes {
                coord,
                version,
                terrain: mesh::build_chunk_mesh(&worker_snapshot, coord),
                water: mesh::build_water_mesh(&worker_snapshot, coord),
            }
        }));
    }
}

#[cfg(test)]
mod mesh_version_tests {
    use super::ChunkMeshVersions;
    use crate::world::ChunkCoord;

    #[test]
    fn newer_chunk_versions_invalidate_old_mesh_results() {
        let coord = ChunkCoord { x: -2, z: 3 };
        let mut versions = ChunkMeshVersions::default();

        let first = versions.bump(coord);
        let second = versions.bump(coord);

        assert!(versions.is_current(coord, second));
        assert!(!versions.is_current(coord, first));
    }
}
