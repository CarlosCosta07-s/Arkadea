# Arkadea

**Arkadea** is an original voxel sandbox project written in Rust. Its first milestone is a small, playable desktop world focused on exploration and creative building.

The project takes inspiration from the broad voxel-sandbox genre. Its setting, code, visual identity, progression systems, and future content are being developed as original work.

## Current prototype

The first playable slice is intentionally small and measurable:

- A deterministic, seed-based terrain generator.
- A 5 × 5 region of 16 × 16 voxel chunks.
- Grass, dirt, stone, sand, wood, and leaf blocks.
- Procedural hills and simple tree clusters.
- One mesh per chunk, with faces hidden whenever they touch another solid voxel.
- First-person movement, jumping, and sprinting.
- A five-slot block palette.
- Block removal and placement with the mouse.
- Dirty-chunk mesh rebuilding after edits.

This is a development prototype, not a feature-complete sandbox. The initial world is bounded; chunk streaming, inventory, crafting, saving/loading, weather, water, additional biomes, and mobile controls are not implemented yet.

## Requirements

- A current stable Rust toolchain.
- Cargo.
- A graphics driver supported by Bevy.

Bevy 0.20.1 is pinned in Cargo.toml so the project does not silently move to a breaking engine release.

## Run

    cargo run

For an optimized build:

    cargo run --release

## Controls

| Input | Action |
| --- | --- |
| W, A, S, D | Move |
| Mouse | Look around |
| Space | Jump |
| Left Shift | Sprint |
| Left mouse button | Remove the targeted block |
| Right mouse button | Place the selected block |
| 1–5 | Select grass, dirt, stone, sand, or wood |
| Middle mouse button | Capture the mouse |
| Escape | Release the mouse |

## Architecture

    src/
      main.rs              Application setup
      player.rs            First-person controller and block interaction
      ui.rs                In-game HUD
      world/
        mod.rs             World plugin and chunk entity lifecycle
        block.rs           Block identifiers and material colors
        chunk.rs           Chunk storage and world access
        generation.rs      Deterministic terrain and tree generation
        mesh.rs             Visible-face chunk meshing

World data is stored separately from render meshes. That boundary is deliberate: future work can replace the baseline mesher with greedy meshing, add asynchronous chunk generation, and persist voxel data without rewriting the player controller.

## Development roadmap

1. **Foundation** — stable build, reliable movement, voxel editing, and profiling.
2. **World systems** — greedy meshing, chunk streaming, biomes, water, caves, and deterministic points of interest.
3. **Creative systems** — inventory, hotbar customization, building tools, undo, and blueprints.
4. **Survival systems** — resources, crafting, farming, needs, and world events.
5. **Persistence** — versioned world format, autosaves, recovery, and settings.
6. **Polish** — sound, particles, accessibility, graphics options, and performance presets.
7. **Expansion** — modding interfaces, multiplayer research, and additional platforms after the desktop core is stable.

## Project direction

Arkadea is being designed around three production pillars:

- **Creation first:** building should be immediate, responsive, and satisfying.
- **A world worth exploring:** generation should produce readable terrain, distinct regions, and memorable places.
- **A dependable foundation:** world data, rendering, simulation, and persistence should remain separate systems.

The short-term goal is not to accumulate features. It is to make the core loop—explore, collect, build, and reshape—reliable before expanding its scope.
