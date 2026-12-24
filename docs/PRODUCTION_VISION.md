# Arkadea — Production Vision

## Product identity

Arkadea is a first-person voxel sandbox about shaping a living, discoverable world. The player should be able to arrive in an unfamiliar landscape, understand its materials quickly, and begin making the place their own.

The game should have a distinct identity rather than reproduce another game's assets, terminology, interface, or progression.

## Design pillars

### 1. Creative freedom
The building loop must stay fast. Block selection, placement, removal, and later larger-scale building tools should be predictable and responsive.

### 2. Exploration with purpose
Terrain, biomes, landmarks, caves, and resource distribution should create reasons to travel. Procedural generation must be deterministic for a given world seed.

### 3. Readable world feedback
Material identity, block targeting, interaction range, placement validity, and environmental changes should be easy to understand without filling the screen with permanent interface elements.

### 4. A world that can be trusted
Saving, loading, recovery, and version migration are core systems—not late polish. World data must never depend on a particular render mesh.

## Technical direction

- **Language:** Rust.
- **Engine:** Bevy 0.20.1, pinned until a deliberate upgrade is tested.
- **World representation:** chunked voxel storage, with block identifiers independent from rendering.
- **Rendering:** chunk meshes with hidden-face removal first; greedy meshing and asynchronous rebuilds next.
- **Generation:** deterministic seed-based terrain and decoration.
- **Simulation:** separate gameplay systems from rendering and UI.
- **Persistence:** versioned binary or compact structured format, with metadata and recovery strategy.
- **Platforms:** desktop first; other targets only after input, rendering, memory, and performance are measured.

## First playable milestone

The first milestone is complete when a player can launch into a generated region, move reliably, select a material, remove blocks, place blocks, and see only the affected chunks rebuild.

The current repository contains the initial implementation of that milestone. It does not yet claim infinite terrain, persistence, multiplayer, or a finished survival loop.

## Production sequence

1. Make the current prototype compile and behave consistently across supported desktop targets.
2. Profile world generation, mesh construction, frame time, and memory before optimizing.
3. Replace per-voxel face emission with greedy meshing and add chunk boundary tests.
4. Add camera-targeting feedback and a configurable hotbar.
5. Add chunk streaming with generation and meshing off the main thread.
6. Build inventory, resource gathering, crafting, farming, and world persistence.
7. Add content variety and audiovisual polish only after the foundational loop is reliable.

## Scope discipline

Every new feature must answer two questions:

- Does it strengthen exploration, creation, or the reliability of the world?
- Can it be added without coupling world data to rendering or input?

If not, it should wait.
