mod biome;
mod block;
mod chunk;
mod generation;
mod hydrology;
mod mesh;
mod noise;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

use bevy::{
    camera::primitives::Aabb,
    prelude::*,
    tasks::{futures_lite::future, AsyncComputeTaskPool, Task},
};

pub use biome::Biome;
pub use block::BlockId;
pub use chunk::{ChunkCoord, VoxelWorld, CHUNK_HEIGHT, CHUNK_SIZE};

const MAX_CHUNK_UPLOADS_PER_FRAME: usize = 4;
const MAX_DIRTY_CHUNK_BUILDS_IN_FLIGHT: usize = 8;
const MAX_INITIAL_CHUNK_BUILDS_IN_FLIGHT: usize = 8;

#[derive(Component)]
struct ChunkEntity(ChunkCoord);

#[derive(Component)]
struct WaterChunkEntity(ChunkCoord);

/// Stable local-space bounds for every mesh belonging to a chunk. The full
/// voxel volume remains valid after edits, so Bevy's frustum culling never
/// relies on bounds from an older mesh revision.
fn chunk_local_bounds() -> Aabb {
    Aabb::from_min_max(
        Vec3::ZERO,
        Vec3::new(CHUNK_SIZE as f32, CHUNK_HEIGHT as f32, CHUNK_SIZE as f32),
    )
}

#[derive(Resource, Default)]
pub struct ChunkFocus(pub Vec2);

#[derive(Resource, Default)]
pub struct WorldPerformanceMetrics {
    pub total_mesh_builds: u64,
    pub initial_mesh_builds: u64,
    pub dirty_mesh_builds: u64,
    pub stale_mesh_results_discarded: u64,
    pub last_mesh_build_ms: f64,
    pub average_mesh_build_ms: f64,
    pub peak_mesh_build_ms: f64,
    /// Current visible-world geometry totals, updated when a chunk mesh is replaced.
    pub terrain_quads: u64,
    pub terrain_vertices: u64,
    pub terrain_indices: u64,
    pub water_quads: u64,
    pub water_vertices: u64,
    pub water_indices: u64,
    total_mesh_build_ms: f64,
    chunk_geometry: HashMap<ChunkCoord, ChunkGeometryStats>,
}

#[derive(Clone, Copy, Default)]
struct ChunkGeometryStats {
    terrain: mesh::MeshBuildStats,
    water: mesh::MeshBuildStats,
}

impl WorldPerformanceMetrics {
    fn record_chunk_geometry(
        &mut self,
        coord: ChunkCoord,
        terrain: mesh::MeshBuildStats,
        water: mesh::MeshBuildStats,
    ) {
        if let Some(previous) = self.chunk_geometry.insert(
            coord,
            ChunkGeometryStats { terrain, water },
        ) {
            self.terrain_quads = self.terrain_quads.saturating_sub(previous.terrain.quads);
            self.terrain_vertices = self.terrain_vertices.saturating_sub(previous.terrain.vertices);
            self.terrain_indices = self.terrain_indices.saturating_sub(previous.terrain.indices);
            self.water_quads = self.water_quads.saturating_sub(previous.water.quads);
            self.water_vertices = self.water_vertices.saturating_sub(previous.water.vertices);
            self.water_indices = self.water_indices.saturating_sub(previous.water.indices);
        }

        self.terrain_quads = self.terrain_quads.saturating_add(terrain.quads);
        self.terrain_vertices = self.terrain_vertices.saturating_add(terrain.vertices);
        self.terrain_indices = self.terrain_indices.saturating_add(terrain.indices);
        self.water_quads = self.water_quads.saturating_add(water.quads);
        self.water_vertices = self.water_vertices.saturating_add(water.vertices);
        self.water_indices = self.water_indices.saturating_add(water.indices);
    }

    fn record_build(&mut self, duration: Duration, dirty: bool) {
        let elapsed_ms = duration.as_secs_f64() * 1000.0;
        self.total_mesh_builds = self.total_mesh_builds.saturating_add(1);
        if dirty {
            self.dirty_mesh_builds = self.dirty_mesh_builds.saturating_add(1);
        } else {
            self.initial_mesh_builds = self.initial_mesh_builds.saturating_add(1);
        }
        self.last_mesh_build_ms = elapsed_ms;
        self.total_mesh_build_ms += elapsed_ms;
        self.average_mesh_build_ms = self.total_mesh_build_ms / self.total_mesh_builds as f64;
        self.peak_mesh_build_ms = self.peak_mesh_build_ms.max(elapsed_ms);
    }
}

#[derive(Resource, Default)]
struct WorldGenerationTask(Option<Task<VoxelWorld>>);

#[derive(Resource, Default)]
struct PendingChunkMeshes {
    tasks: Vec<Task<ChunkMeshes>>,
    queue: VecDeque<ChunkCoord>,
    snapshot: Option<Arc<VoxelWorld>>,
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
    terrain: mesh::MeshBuild,
    water: mesh::MeshBuild,
    build_time: Duration,
}

struct DirtyChunkMeshes {
    coord: ChunkCoord,
    version: u64,
    terrain: mesh::MeshBuild,
    water: mesh::MeshBuild,
    build_time: Duration,
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VoxelWorld>()
            .init_resource::<WorldReady>()
            .init_resource::<ChunkFocus>()
            .init_resource::<WorldPerformanceMetrics>()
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

fn chunk_priority(coord: ChunkCoord, focus: &ChunkFocus) -> (i64, i32, i32) {
    let focus_x = (focus.0.x / CHUNK_SIZE as f32).floor() as i32;
    let focus_z = (focus.0.y / CHUNK_SIZE as f32).floor() as i32;
    let dx = coord.x as i64 - focus_x as i64;
    let dz = coord.z as i64 - focus_z as i64;
    (dx * dx + dz * dz, coord.z, coord.x)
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
    focus: Res<ChunkFocus>,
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
    let mut coordinates: Vec<ChunkCoord> = world.chunks.keys().copied().collect();
    coordinates.sort_by_key(|coord| chunk_priority(*coord, &focus));
    pending.queue = coordinates.into();
    pending.snapshot = Some(snapshot);
}

fn poll_chunk_meshes(
    mut pending: ResMut<PendingChunkMeshes>,
    materials: Option<Res<ChunkMaterials>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut world_ready: ResMut<WorldReady>,
    mut metrics: ResMut<WorldPerformanceMetrics>,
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
        metrics.record_build(chunk_meshes.build_time, false);

        let coord = chunk_meshes.coord;
        metrics.record_chunk_geometry(
            coord,
            chunk_meshes.terrain.stats,
            chunk_meshes.water.stats,
        );
        let transform = Transform::from_xyz(
            (coord.x * CHUNK_SIZE) as f32,
            0.0,
            (coord.z * CHUNK_SIZE) as f32,
        );

        commands.spawn((
            Mesh3d(meshes.add(chunk_meshes.terrain.mesh)),
            MeshMaterial3d(terrain_material.clone()),
            transform,
            chunk_local_bounds(),
            ChunkEntity(coord),
        ));
        commands.spawn((
            Mesh3d(meshes.add(chunk_meshes.water.mesh)),
            MeshMaterial3d(water_material.clone()),
            transform,
            chunk_local_bounds(),
            WaterChunkEntity(coord),
        ));

        completed_this_frame += 1;
    }

    let available = MAX_INITIAL_CHUNK_BUILDS_IN_FLIGHT.saturating_sub(pending.tasks.len());
    if available > 0 {
        if let Some(snapshot) = pending.snapshot.as_ref().cloned() {
            let pool = AsyncComputeTaskPool::get();
            for _ in 0..available {
                let Some(coord) = pending.queue.pop_front() else {
                    break;
                };
                let worker_snapshot = Arc::clone(&snapshot);
                pending.tasks.push(pool.spawn(async move {
                    let started = Instant::now();
                    let terrain = mesh::build_chunk_mesh(&worker_snapshot, coord);
                    let water = mesh::build_water_mesh(&worker_snapshot, coord);
                    ChunkMeshes {
                        coord,
                        terrain,
                        water,
                        build_time: started.elapsed(),
                    }
                }));
            }
        }
    }

    if pending.tasks.is_empty() && pending.queue.is_empty() && !world.chunks.is_empty() {
        pending.snapshot = None;
        world_ready.0 = true;
    }
}

fn poll_dirty_chunk_meshes(
    mut pending: ResMut<DirtyChunkRebuilds>,
    versions: Res<ChunkMeshVersions>,
    mut metrics: ResMut<WorldPerformanceMetrics>,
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

        metrics.record_build(result.build_time, true);

        // Never publish an older mesh if another edit happened while this
        // worker was running. The dirty set is also checked because edits may
        // be waiting to have their version incremented in the next system.
        if versions.is_current(result.coord, result.version)
            && !world.dirty_chunks.contains(&result.coord)
        {
            completed.push(result);
        } else {
            metrics.stale_mesh_results_discarded = metrics.stale_mesh_results_discarded.saturating_add(1);
            pending.queued.insert(result.coord);
        }
    }

    for result in completed {
        let coord = result.coord;
        let terrain_stats = result.terrain.stats;
        let water_stats = result.water.stats;
        let mut terrain_updated = false;
        let mut water_updated = false;

        for (chunk, mesh_handle) in &terrain_entities {
            if chunk.0 == coord {
                if let Some(mut mesh_asset) = meshes.get_mut(&mesh_handle.0) {
                    *mesh_asset = result.terrain.mesh;
                    terrain_updated = true;
                }
                break;
            }
        }

        for (chunk, mesh_handle) in &water_entities {
            if chunk.0 == coord {
                if let Some(mut mesh_asset) = meshes.get_mut(&mesh_handle.0) {
                    *mesh_asset = result.water.mesh;
                    water_updated = true;
                }
                break;
            }
        }

        if terrain_updated && water_updated {
            metrics.record_chunk_geometry(coord, terrain_stats, water_stats);
        }
    }
}

fn rebuild_dirty_chunks(
    mut world: ResMut<VoxelWorld>,
    mut versions: ResMut<ChunkMeshVersions>,
    mut pending: ResMut<DirtyChunkRebuilds>,
    focus: Res<ChunkFocus>,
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
    coordinates.sort_by_key(|coord| chunk_priority(*coord, &focus));
    coordinates.truncate(available);

    // One immutable snapshot is shared by this batch of background jobs.
    let snapshot = Arc::new(world.mesh_snapshot(&coordinates));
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
            let started = Instant::now();
            let terrain = mesh::build_chunk_mesh(&worker_snapshot, coord);
            let water = mesh::build_water_mesh(&worker_snapshot, coord);
            DirtyChunkMeshes {
                coord,
                version,
                terrain,
                water,
                build_time: started.elapsed(),
            }
        }));
    }
}

#[cfg(test)]
mod world_benchmarks {
    use std::time::Instant;

    use super::{generation, mesh, ChunkCoord, VoxelWorld};
    use super::mesh::MeshBuildStats;

    /// Manual deterministic benchmark. Run with:
    /// cargo test deterministic_world_mesh_benchmark -- --ignored --nocapture
    ///
    /// Timings are descriptive only; compare runs on the same machine/build.
    #[test]
    #[ignore = "manual performance benchmark"]
    fn deterministic_world_mesh_benchmark() {
        const SEEDS: [u32; 3] = [0xA17A_DEA1, 0x1234_5678, 0xC0FF_EE11];

        for seed in SEEDS {
            let mut world = VoxelWorld::default();
            world.seed = seed;

            let generation_started = Instant::now();
            generation::generate_world(&mut world);
            let generation_time = generation_started.elapsed();

            let mut coordinates: Vec<ChunkCoord> = world.chunks.keys().copied().collect();
            coordinates.sort_by_key(|coord| (coord.z, coord.x));

            let meshing_started = Instant::now();
            let mut terrain = MeshBuildStats::default();
            let mut water = MeshBuildStats::default();

            for coord in coordinates.iter().copied() {
                let terrain_mesh = mesh::build_chunk_mesh(&world, coord);
                terrain.quads += terrain_mesh.stats.quads;
                terrain.vertices += terrain_mesh.stats.vertices;
                terrain.indices += terrain_mesh.stats.indices;

                let water_mesh = mesh::build_water_mesh(&world, coord);
                water.quads += water_mesh.stats.quads;
                water.vertices += water_mesh.stats.vertices;
                water.indices += water_mesh.stats.indices;
            }

            let meshing_time = meshing_started.elapsed();
            assert!(!coordinates.is_empty());
            assert!(terrain.quads > 0);

            println!(
                "seed={seed:#010x} chunks={} generation_ms={:.3} meshing_ms={:.3} terrain_quads={} terrain_vertices={} terrain_indices={} water_quads={} water_vertices={} water_indices={}",
                coordinates.len(),
                generation_time.as_secs_f64() * 1000.0,
                meshing_time.as_secs_f64() * 1000.0,
                terrain.quads,
                terrain.vertices,
                terrain.indices,
                water.quads,
                water.vertices,
                water.indices,
            );
        }
    }
}

#[cfg(test)]
mod mesh_version_tests {
    use std::time::Duration;

    use bevy::prelude::Vec2;

    use super::{
        chunk_local_bounds, chunk_priority, ChunkFocus, ChunkMeshVersions,
        WorldPerformanceMetrics, ChunkCoord, CHUNK_HEIGHT, CHUNK_SIZE,
    };
    use crate::world::mesh::MeshBuildStats;

    #[test]
    fn geometry_metrics_replace_previous_chunk_totals_instead_of_accumulating_rebuilds() {
        let coord = ChunkCoord { x: -1, z: 2 };
        let mut metrics = WorldPerformanceMetrics::default();

        metrics.record_chunk_geometry(
            coord,
            MeshBuildStats { quads: 6, vertices: 24, indices: 36 },
            MeshBuildStats { quads: 5, vertices: 20, indices: 30 },
        );
        assert_eq!(metrics.terrain_quads, 6);
        assert_eq!(metrics.water_quads, 5);

        metrics.record_chunk_geometry(
            coord,
            MeshBuildStats { quads: 3, vertices: 12, indices: 18 },
            MeshBuildStats::default(),
        );
        assert_eq!(metrics.terrain_quads, 3);
        assert_eq!(metrics.terrain_vertices, 12);
        assert_eq!(metrics.terrain_indices, 18);
        assert_eq!(metrics.water_quads, 0);
        assert_eq!(metrics.water_vertices, 0);
        assert_eq!(metrics.water_indices, 0);
    }

    #[test]
    fn chunk_bounds_cover_the_entire_editable_voxel_volume() {
        let bounds = chunk_local_bounds();

        assert_eq!(bounds.min().to_array(), [0.0, 0.0, 0.0]);
        assert_eq!(
            bounds.max().to_array(),
            [CHUNK_SIZE as f32, CHUNK_HEIGHT as f32, CHUNK_SIZE as f32]
        );
    }

    #[test]
    fn newer_chunk_versions_invalidate_old_mesh_results() {
        let coord = ChunkCoord { x: -2, z: 3 };
        let mut versions = ChunkMeshVersions::default();

        let first = versions.bump(coord);
        let second = versions.bump(coord);

        assert!(versions.is_current(coord, second));
        assert!(!versions.is_current(coord, first));
    }

    #[test]
    fn chunk_priority_prefers_nearby_chunks_including_negative_coordinates() {
        let focus = ChunkFocus(Vec2::new(-16.0, 16.0));
        let nearby = chunk_priority(ChunkCoord { x: -1, z: 1 }, &focus);
        let distant = chunk_priority(ChunkCoord { x: 2, z: -2 }, &focus);

        assert!(nearby.0 < distant.0);
    }

    #[test]
    fn mesh_metrics_track_build_counts_and_durations() {
        let mut metrics = WorldPerformanceMetrics::default();
        metrics.record_build(Duration::from_millis(4), false);
        metrics.record_build(Duration::from_millis(8), true);

        assert_eq!(metrics.total_mesh_builds, 2);
        assert_eq!(metrics.initial_mesh_builds, 1);
        assert_eq!(metrics.dirty_mesh_builds, 1);
        assert_eq!(metrics.last_mesh_build_ms, 8.0);
        assert_eq!(metrics.average_mesh_build_ms, 6.0);
        assert_eq!(metrics.peak_mesh_build_ms, 8.0);
    }
}
