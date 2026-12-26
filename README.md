# Arkadea

Arkadea is an original voxel sandbox written in Rust. The project is being built around exploration, creative construction, and a procedural world whose geography feels coherent before fantasy elements are introduced.

Its visual identity, setting, code, content, and progression are original. The game draws inspiration from the broad voxel-sandbox genre without copying another game's assets or presentation.

## Current development build

The current prototype contains:

- Bevy 0.20.1, pinned in `Cargo.toml`.
- A deterministic 256 × 256 geographic height/climate field.
- A 9 × 9 starting region of 16 × 16 voxel chunks.
- 96 vertical voxel levels per chunk.
- Continental-scale elevation noise, erosion detail, mountain uplift, and a fixed sea level.
- A Priority-Flood drainage pass and flow accumulation for river corridors.
- Seeded inland lake basins in suitable terrain.
- Ocean, beach, river, lake, meadow, temperate forest, mountain, alpine meadow, and tundra classifications.
- Oak, birch, and pine tree silhouettes.
- Temperate woodland flowers: bluebells, wood anemones, primroses, wild garlic, foxgloves, lily-of-the-valley, violets, snowdrops, and buttercups.
- Meadow flowers: daisies, poppies, and lavender.
- Greedy chunk meshing that fuses adjacent coplanar faces of the same block type.
- Separate translucent water meshes with greedy merging on exposed top surfaces and vertical banks, plus batched crossed flower geometry.
- Stable full-chunk AABBs on terrain and water meshes, enabling Bevy's built-in camera frustum culling while keeping bounds correct after voxel edits.
- Demand-driven chunk-mesh residency in a configurable circular radius around the player (default: three chunks), with up to eight background builds in flight and at most four mesh uploads per frame.
- Asynchronous dirty-chunk remeshing prioritized by player distance, with coalesced edits, eight-job limits, compact snapshots of edited chunks plus their cardinal neighbors, and per-chunk version checks that discard stale results.
- Runtime mesh-build metrics for completed initial/dirty jobs, average and peak build time, and discarded stale results.
- Live terrain/water geometry counters for quads, vertices, and indices; per-chunk replacements update totals instead of counting obsolete mesh revisions.
- A compact in-game hotbar, selected-block feedback, centered aiming marker, control hints, and an optional F3 runtime diagnostics panel.
- Explicit camera ambient lighting and one sun-like directional light with cascaded shadows for PBR terrain and vegetation.
- First-person movement, jumping, sprinting, block selection, and voxel editing.

This is an active prototype, not a finished or yet performance-certified game. The generated voxel dataset is still bounded to 9 × 9 chunks; only render meshes are streamed in and out around the player, while voxel data stays resident in memory. Infinite geographic generation, data-level eviction, persistent edits, caves, a full fluid simulation, inventory, crafting, saving/loading, multiplayer, and platform ports are still future work.

## Build and run

Requirements: a current stable Rust toolchain, Cargo, and a graphics driver supported by Bevy.

```bash
cargo run
```

Optimized build:

```bash
cargo run --release
```

## Controls

| Input | Action |
| --- | --- |
| W, A, S, D | Move |
| Mouse | Look around |
| Space | Jump |
| Left Shift | Sprint |
| Left mouse button | Remove the targeted solid block |
| Right mouse button | Place the selected block |
| 1–5 | Select grass, dirt, stone, sand, or wood |
| F3 | Show/hide runtime diagnostics |
| Middle mouse button | Capture the mouse |
| Escape | Release the mouse |

## Architecture

```text
src/
  main.rs
  player.rs
  ui.rs
  world/
    biome.rs
    block.rs
    chunk.rs
    generation.rs
    hydrology.rs
    mesh.rs
    noise.rs
```

Voxel data is independent from render meshes. The geographic map is also independent from chunk storage, so chunk boundaries do not change the shape of rivers, coastlines, or biome regions. Read [World Generation](docs/WORLD_GENERATION.md) for the current terrain pipeline and its limitations.

## Rendering and performance direction

The current renderer uses a custom greedy mesher, cross-batched flower geometry, a separate water pass, immutable world snapshots for worker tasks, version-checked asynchronous dirty-chunk rebuilds, and staged uploads. These are original implementations of general ideas explored in high-performance voxel renderers and chunk-generation mods.

They are not yet a claim of parity with specialized GPU renderers. The current runtime metrics measure CPU mesh-build duration; GPU timing, memory sampling, reproducible seed-based benchmarks, distance-based chunk unloading, occlusion culling, mesh reuse, and distance-based levels of detail remain future work. Per-camera frustum culling currently uses stable chunk-sized AABBs supplied to Bevy.

## Real gameplay captures

The `Gameplay capture` GitHub Actions workflow starts the compiled game in a virtual X11 display and uploads PNG captures of the running renderer, including a second capture with the F3 diagnostics panel. These are automated runtime captures, not concept art. Trigger the workflow from the Actions tab or use the initial run linked in the commit history.

## Performance measurement

Run the manual deterministic CPU benchmark for three fixed world seeds:

```bash
cargo test deterministic_world_mesh_benchmark -- --ignored --nocapture
```

It reports world-generation and terrain/water mesh-build time separately, plus the produced geometry counts. Timings are machine-dependent and should only be compared under the same build and hardware conditions.

## Roadmap

1. Validate the current build on desktop hardware and add correctness tests for meshing, rivers, lakes, and chunk boundaries.
2. Profile CPU time, GPU time, memory, and mesh size on representative worlds.
3. Extend streaming from render meshes to geographic tile generation, voxel-data persistence/eviction, and distance-based LOD; frustum culling and render-mesh residency are now implemented.
4. Improve terrain erosion, watershed outlets, coast transitions, forest structure, and seasonal vegetation.
5. Add caves, soil layers, resource distribution, and richer real-world biomes.
6. Add inventory, crafting, building tools, and versioned world persistence.
7. Introduce the fantasy geography layer—floating islands and impossible formations—only after the real-world baseline is stable.

## Production pillars

- **Creation first:** building should be immediate and reliable.
- **Exploration with geography:** coastlines, rivers, mountain ranges, and biome transitions should read as parts of one world.
- **A dependable foundation:** simulation data, rendering, generation, and persistence remain separate systems.
