# Models

How the port reads the game's models and animations: `crates/models`.

## Chunks

ALO and ALA files are lists of chunks: a type and a size, four bytes each, little-endian, the size's top bit saying the
chunk holds others. A chunk running past its parent ends the list. Inside a chunk, mini chunks have a type and a size
of one byte each. Values are read within the whole file, not their chunk, as the reference reads them. A value past
the file's end, or an array whose bytes are not a whole number of its values, refuses the file, where the reference
throws.

## ALO

`parse_alo` reads a model:

- **Bones**, in order: a name, the parent's place (below 0 for none), whether it shows, how it turns to face the
  camera, and its pose against its parent, three rows of four.
- **Meshes**: a name, a box, hidden, collision, and sub-meshes. Each sub-mesh has the material last named in its mesh
  before it, and its geometry.
- **Materials**: the shader's file in small letters, `.fxo` read as `.fx`, and parameters by name: a whole number, a
  number, three or four numbers, a texture, or nothing the reference reads. A repeated name keeps its last value.
- **Geometry**: counts, the vertex format, triangles' indices, the bone map, and vertices of 128 bytes or 144. A
  format ending in `C` has colours; one naming `RSkin` or `B4I4` is skinned, `RSkin` binding each vertex wholly to its
  first bone. Vertices running past the file leave the sub-mesh with none.
- **Connections** hang meshes on bones, counting the meshes and lights seen so far; **proxies** mark where effects and
  weapons attach. A particle system's chunk marks the file as one.

`Keep` says what to keep: everything, for drawing; vertex positions only, as the battles keep them; or no materials
and geometry at all. Shadow volumes always keep positions only: they are never drawn.

`load_model` reads `Data/Art/Models/` and the name, else the `.ALO` of its stem: its file name before the first dot,
in capitals. As the reference's pattern does, only folders before a line break are cut. A model that cannot be read
is none, as the reference's callers take a failed load. The reference keeps loaded models by stem, so two names with
one stem get the model first loaded; whatever keeps models in the port keeps them the same way.

## ALA

`parse_ala` reads an animation: its frames (at least 1), its rate (30 when the file gives none or not a number), and a
track a bone. A track has the bone's name and place, an offset and a scale for its 16-bit positions, its turns as
quaternions of 16-bit parts, and a bit a frame for whether the bone shows.

A track's positions and turns are its own, else its column of the block every track shares, when it names a column
and the file gives the block's width. Own turns too few for every frame are not used: the first is held throughout.

`duration` is frames over rate; `loop_time` leaves out the last frame, which is the first again; `frame_keys` gives
the two frames a moment lies between. `animation_name` names a model's clip of a kind (`TIE_IDLE_00.ALA`), and
`animation_kinds` lists the clips a model has of each of the reference's 119 kinds, numbered from 00 until one is
missing.

## Collision

What the rules test shots and placement against, from a model's bones at rest: each bone's pose is its parent's
times its own. A bone whose parent is not one of the bones, or that is its own ancestor, makes the reference throw;
the port refuses the model with `BrokenSkeleton`.

- `collision_mesh`: the collision meshes, leaving out shields.
- `shape_mesh`: the shown meshes, leaving out hidden and collision meshes and any named for a shadow, light,
  alternate (`_ALT1` to `_ALT9`), shield or stealth effect.
- `collision_box`: the first mesh named COLLISIONBOX that has a box, as twelve triangles.
- `collision_half_extents`, `visible_half_extents`: half the size of the box around the collision meshes' boxes, or
  the shown ones' leaving out shadows, each placed by its bone; 1 each way when there are none.

A mesh's vertices are placed by its bone, unless it is skinned. Triangles with a corner past the vertices or not a
finite number are left out. The triangles are kept in a tree of boxes: a box of more than four is split at the middle
of their centres, sorted along its longest side as the reference's `sort` orders them. `Collision::hit` gives where a
segment first meets a triangle, as a fraction of its length.

Numbers are worked in 64 bits and kept in 32 where the reference keeps them in a `Float32Array`, so the tree and every
hit agree with the reference's to the bit. The reference keeps each result per model; whatever keeps models in the
port keeps these with them.

## Checked

50,000 random and damaged files and names, read by the reference's own `parseALO`, `parseALA`, `frameKeys`,
`loopTime` and `animName` and its model file rule: no differences. 20,000 random models, lists and pairs through its
`collmesh.js`, `sort`, `Math.min` and `Math.max`, with segments cast at each tree: no differences.

Still to come in this crate: posing models for the rules (`AnimState`), and particle systems (`parseParticles`).
