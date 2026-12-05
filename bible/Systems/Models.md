# Models

How the port reads the game's models and animations, and sizes and poses them for the rules: `crates/models`.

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

## Posing

What the rules read weapon, hardpoint and effect positions from: a model's bones posed without drawing them, as
`buildModel` builds them headless and `AnimState` plays a clip on them.

- `Pose::new`: each bone's place, turn and scale taken from its matrix as three.js's `decompose` takes them, a matrix
  that mirrors read as one whose first axis is turned about. A bone whose parent is not one of the bones, or that has
  no pose, makes the reference throw; the port refuses the model with `BrokenSkeleton`. A bone that is its own parent
  or ancestor hangs from nothing: three.js never reaches it, so its matrix stays as made, with no place or turn.
- `PosedBone::world`: the bone's matrix against the model's root, its parent's times its own, sixteen numbers column
  after column as three.js keeps them.
- `Pose::bone`: a bone by its name in any case, the last of that name; else by the part of a body its name says
  (`rigKey`): `Bip01 L Hand`, `L_Hand`, `LeftHand` and `Hand_L` are each the left hand. The spine, chest and torso are
  the spine's bones above the head, in order; no name finds the spine itself, as none finds it in the reference.
- `AnimationState`: a clip's moment, moved on by `step` or `advance` at its speed. Looping, it comes round after all
  but its last frame; else it stops 0.0001 seconds short of its end. Each track moves the bone at its place when that
  bone has its name, else the last bone of its name in any case, else, with no name, the bone at its place. A bone
  takes its place between the two frames' positions, its turn between their turns the short way round (`slerp`), a
  held turn when the track has no frames of turns, and its visibility from the first frame's bit. A bone an
  animation hid shows as it did before once a track without bits plays on it.
- `Pose::rest`: every bone back as the file stands and shows it (`restPose` in `sim.js`), each hidden one marked as
  hidden by an animation, so the next track without bits for it shows it, as in the reference.
- `three`: the three.js maths, in its steps and order, in 64 bits. Only `slerp`'s sine and arc tangent are `libm`'s.

## Bounds

`model_bounds`: the box and radius of a model built headless, which size a space unit and its hit shape and space a
campaign's fleets. The box is around each sub-mesh `buildModel` makes a part for (one with a material, triangles and
vertices, and a shader not for collision, shadows, light or heat) whose mesh is shown and whose shader is solid (not
additive, nebula, shield, alpha, tree or grass). Each is placed by its mesh's bone at rest, a skinned mesh by the root.

- Of each chain of levels of detail (names ending `_LOD` and a digit), only the first with the most triangles counts.
- A name whose first `_ALT` with digits has any but `0` is an alternate, and left out.
- A sub-mesh's own box is around all its vertices; a vertex with a part that is not a finite number stands where the
  first whole vertex does.
- Nothing counted gives the box from -1 to 1. The radius is half the box's larger width across x and y.

A model whose skeleton `buildModel` throws on is refused, as for posing.

Claude's calls on posing, for the owner to change:

- Bones are read against the model's root standing at rest. The reference reads them through the unit's place in the
  world and back out by the root's inverse, which agrees to within rounding.
- What only drawing does to bones stays with the client: the first update's showing of a hidden bone that holds
  others, so its children draw (`syncSkins`), and updates put off for distant units (`lazy`).
- Where a head hangs in a ring of parents, the port stops at the ring, where the reference never returns.

## Particles

`parse_particles`: an effect's particle system from its ALO file, as `parseParticles` reads it. Each emitter keeps
its settings, where its particles start (`position`) and which way they set off (`velocity`), and its seven tracks
baked into 32 values over a life; with what the reference works out once it is read: a weather emitter falls in a
cube half its size across, without pushes or bursts, and every emitter has its fastest speed, its texture grid, the
time between bursts or particles, and whether its bursts end within 5 seconds. `ParticleSystem::reach` is
`particleReach`: how far from the effect any emitter shown may send its particles, at most 50,000.

- The numbers are JavaScript's, in 64 bits and the tracks in 32 as its `Float32Array` holds them, each sum in the
  reference's order, with `js`'s `Math.hypot`, `Math.min`, `Math.max` and `sort`, and `libm`'s cosine.
- A value read past the end of the file reads no system (an error), where the reference throws and its loader gives
  none.
- An index two emitters give names the last of them, as the reference's map keeps the last.

Claude's calls on particles, for the owner to change:

- Every emitter is kept, in order, and `listed` leaves out those for weather unless all are, where the reference
  drops them: a trail may be one left out, and names its emitter by its place among all.
- A group the file does not give has zeros and no edges where the reference's has no fields; its simulation reads
  either alike.

## Checked

50,000 random and damaged files and names, read by the reference's own `parseALO`, `parseALA`, `frameKeys`,
`loopTime` and `animName` and its model file rule: no differences. 20,000 random models, lists and pairs through its
`collmesh.js`, `sort`, `Math.min` and `Math.max`, with segments cast at each tree: no differences.

40,000 random skeletons, clips and runs of steps, seeks, rests and lookups, through the reference's own
`buildModel` (headless), `AnimState`, `bone` and `restPose`, with V8's sine swapped for `libm`'s: no differences, to
the bit, over about 26,000 turns between frames. With V8's own sine, 171 cases differ, in numbers only and by under
10⁻¹⁵ of the bone's largest: V8 takes its sine from glibc, which differs from `libm`'s in the last bit for about 1
argument in 100. The arc tangent agreed on all of 200,000 arguments. A skeleton with a ring of parents was not looked
up in, as the reference may never return.

40,000 more, with meshes (chains of detail, alternates, every kind of shader, hidden, skinned and broken vertices), read
for positions only as the battle reads them: the box and radius of all 31,658 models `buildModel` built, and their
poses, the same to the bit with the sine swapped; with V8's own sine, the boxes still the same to the bit.

162,000 random and damaged particle files, read by the reference's own `loadParticles` and `particleReach` with V8's
cosine swapped for `libm`'s: every field of every emitter shown, its tracks, its trail and the reach the same to the
bit, the same 397 files refused, and 86,099 holding a system. Read with V8's own cosine, 20,000 of them were the same
too: its cosine differs from `libm`'s in the last bit for 953 of their 134,304 arguments, never enough to change a
track's 32-bit value there.
