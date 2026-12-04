# Rendering

Drawing. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/d3d9/effect.js` | Reads compiled D3D9 effects (.fxo): parameters, techniques, passes, states, constant tables and CPU constant programs. | client | client/src/render | to port |
| `public/js/d3d9/fixedfunction.js` | Writes D3D9 fixed-function vertex lighting and the texture stage cascade as shader code for passes without shaders. | client | client/src/render | to port |
| `public/js/d3d9/limits.js` | Constant register and texture slot limits for translated effects. | client | client/src/render | to port |
| `public/js/d3d9/material.js` | Compiles a mod's or game's effect into materials: translated shaders, render states, and per-draw constants from game values. | client | client/src/render | to port |
| `public/js/d3d9/shadercode.js` | Decodes D3D9 shader bytecode (vertex and pixel shaders 1.1 to 3.0) into instructions. | client | client/src/render | to port |
| `public/js/d3d9/translate.js` | Translates decoded D3D9 shader instructions into GLSL or WGSL, keeping D3D9 arithmetic rules. | client | client/src/render | to port |
| `public/js/dds.js` | Parses DDS and TGA textures, decodes or mips them in workers, caches textures, caps sizes, makes canvases for dialogs. | client | client/src/textures | to port |
| `public/js/ddsdecode.js` | Software decoders for DXT1/3/5 and RGTC (BC4, BC5) blocks into RGBA pixels. | client | client/src/textures | to port |
| `public/js/ddsmips.js` | Builds mip chains for textures without them and re-encodes the levels to DXT. | client | client/src/textures | to port |
| `public/js/ddsworker.js` | Worker decoding DXT and PNG pictures and building mips off the main thread. | client | client/src/textures | to port |
| `public/js/fxo.js` | Reads a compiled effect's samplers and techniques and picks a technique for the detail level. | client | client/src/render | to port |
| `public/js/game/baylook.js` | Builds textured, lit interior geometry and materials for hangar and troop-bay views per faction look. | client | client/src/render | to port |
| `public/js/game/chaseview.js` | Third-person chase camera behind a unit with pointer-lock mouse look and zoom. | client | client/src/camera | to port |
| `public/js/game/cinematic.js` | Cinematic free camera: letterbox, picks subjects and shots, overrides the renderer camera. | client | client/src/camera | to port |
| `public/js/game/collectjobs.js` | Shared-memory job threads that multiply instance part matrices into render batches. | client | client/src/render | to port |
| `public/js/game/collectworker.js` | Worker entry that waits on shared memory and runs render collect jobs. | client | client/src/render | to port |
| `public/js/game/corruptionvisuals.js` | Draws galactic corruption glows, funnels and growing corruption lines between planets. | client | client/src/render | to port |
| `public/js/game/extrafx.js` | Optional cinematic lighting: colour grade and bloom settings, and a feed of bolt lights for shaders. | client | client/src/render | to port |
| `public/js/game/fleetlines.js` | Draws galactic fleet route lines as textured coloured ribbons for visible moving fleets. | client | client/src/render | to port |
| `public/js/game/gaitsynth.js` | Procedural soldier walk, run, crouch and roll cycles from gait parameters with per-soldier personality. | client | client/src/render | to port |
| `public/js/game/galacticfade.js` | Fades galactic models by camera distance. | client | client/src/render | to port |
| `public/js/game/galacticlighting.js` | Interpolates galactic light direction and intensity between outer and zoomed-in settings. | client | client/src/render | to port |
| `public/js/game/galacticroutes.js` | Hyperspace route line styles, spark animation and shaders. | client | client/src/render | to port |
| `public/js/game/galacticscenes.js` | Places galactic models and renders background, midground and main scenes in layers. | client | client/src/render | to port |
| `public/js/game/guiflash.js` | Flashes an object's model tint a set number of times when a tutorial or script highlights it. | client | client/src/render | to port |
| `public/js/game/instances.js` | Batches space ship parts into instanced and merged meshes per type, culls them, and draws them in few calls. | client | client/src/render | to port |
| `public/js/game/landbolts.js` | Draws jagged lightning bolts between units or bones as batched textured quads. | client | client/src/render | to port |
| `public/js/game/landcine.js` | Land cinematic camera mode: letterbox and random automatic shots orbiting or chasing units around the battlefield. | client | client/src/camera | to port |
| `public/js/game/landdecals.js` | Draws ground decals on land maps: scorch marks, tank tracks and footprints, batched with a custom shader. | client | client/src/render | to port |
| `public/js/game/landinstances.js` | Batches land units' meshes into instanced and merged draws, culls them by view, and skips posing far units. | client | client/src/render | to port |
| `public/js/game/landlife.js` | Places ambient wildlife on land maps and wanders and animates it with page randomness, apart from the battle. | client | client/src/render | to port |
| `public/js/game/landshots.js` | Draws land projectiles: laser beams and kites batched, or projectile models, following the battle's shots. | client | client/src/render | to port |
| `public/js/game/laser.js` | Batches laser bolts into one instanced mesh with a shader, as beams or kites, added or painted over. | client | client/src/render | to port |
| `public/js/game/lens.js` | Full-screen lens shader: motion blur, edge focus blur, saturation, contrast, tint and vignette for the shooter view. | client | client/src/render | to port |
| `public/js/game/planetportrait.js` | Builds and frames a copy of a planet model for portrait pictures in dialogs and lists. | client | client/src/render | to port |
| `public/js/game/posecache.js` | Caches baked bone poses per model and animation frame for land units, with a WebAssembly path, posing bones lazily. | client | client/src/render | to port |
| `public/js/game/post.js` | Post-processing passes over the battle scene: bloom, edge smoothing and heat haze. | client | client/src/render | to port |
| `public/js/game/ragdoll.js` | Verlet ragdolls for soldiers dying in Battlefront mode, pushed by the killing hit, driving the model's bones. | client | client/src/render | to port |
| `public/js/game/render.js` | Battle renderer: camera rig, selection rings, units, shadows, fog, particles, explosions, shot effects, turret poses, post effects. | client | client/src/render; CameraRig -> client/src/camera | to port |
| `public/js/game/routebatch.js` | Draws galactic travel routes as batched textured quads with moving sparks. | client | client/src/render | to port |
| `public/js/game/shadowfit.js` | Fits the shadow camera around the visible ground area. | client | client/src/render | to port |
| `public/js/game/shotmodels.js` | Draws projectiles that have their own models, pooled per model file, with attached particles. | client | client/src/render | to port |
| `public/js/game/spacecinematic.js` | Picks salient units and builds orbit, pass, fly-by and hardpoint camera shots for space cinematic views. | client | client/src/camera | to port |
| `public/js/game/storycinematic.js` | Draws the story dialog's animated character model with fixed lights and cinematic field of view. | client | client/src/render | to port |
| `public/js/game/superlaserbeam.js` | Draws superlaser beams as animated camera-facing textured strips from owner bone to target. | client | client/src/render | to port |
| `public/js/game/tacticalcameradata.js` | Parses TacticalCameras.xml for clip distances, fades, pitch, yaw, field of view and zoom limits per camera. | data | crates/xml (TacticalCameras.xml), handed through client-wasm to client/src/camera | to port |
| `public/js/game/tacticalcrawl.js` | Opening text crawl: reads crawl definitions, renders text to textures on the scrolling model, fades it. | client | client/src/render | to port |
| `public/js/game/tacticalsuperweaponcamera.js` | Camera easing and the scripted camera shot that follows a superweapon firing at its target. | client | client/src/camera | to port |
| `public/js/game/teamcolor.js` | Chooses a unit's team colour: player colour, or the type's or faction's no-colorization colour. | client | client/src/render | to port |
| `public/js/game/trackcam.js` | Camera that follows a tracked unit or group's centre, with pointer lock for looking around. | client | client/src/camera | to port |
| `public/js/game/tractorbeam.js` | Draws tractor beams as textured strips with lightning arcs between holder and target. | client | client/src/render | to port |
| `public/js/game/weatherlightning.js` | Random lightning flash timing and direction for weather, stepped at 30 frames a second. | client | client/src/render | to port |
| `public/js/gfx.js` | Stored graphics settings (shadows, bloom, scale, detail), frame rate caps, gamma, and the game's graphics presets. | client | client/src/render | to port |
| `public/js/gpu/env.js` | Shared WebGPU flags, and falling back to WebGL by reload when the GPU device keeps failing. | client | client/src/render | to port |
| `public/js/gpu/programs-galactic.js` | WGSL programs for the galaxy map: planets with atmosphere and clouds, and route lines. | client | client/src/render | to port |
| `public/js/gpu/programs-lens.js` | WGSL program for the full-screen lens post effect: motion, tint, focus and saturation. | client | client/src/render | to port |
| `public/js/gpu/programs-space.js` | WGSL programs for space effects: sprites, beams, ring cuts, space fog and lens flares. | client | client/src/render | to port |
| `public/js/gpu/programs.js` | WGSL program families for the WebGPU renderer: models, D3D9 effects, terrain, particles, water, shields, sky, lasers. | client | client/src/render | to port |
| `public/js/gpu/renderer.js` | WebGPU renderer drawing three.js scenes: pipelines, uniform arenas, skinning, instancing, passes, device-loss fallback. | client | client/src/render | to port |
| `public/js/mirror.js` | Stand-in three.js renderer streaming scene graph changes to a render worker's offscreen canvas; used by land battles. | client | client/src/render (drawing in a worker from draw lists, not a mirrored scene graph) | to port |
| `public/js/model.js` | Builds drawable model instances from ALO data: materials, shaders, geometry, skinning, bones, team colour; headless for battle workers. | client | client/src/render (materials, meshes, instances, billboards); the headless bone and bounds instance battles use -> crates/models | porting |
| `public/js/particles.js` | Parses particle emitters from ALO files and draws particle systems in batches, simulated here or in a worker. | client | client/src/render (particle batches, effect materials); parseParticles -> crates/models via client-wasm | to port |
| `public/js/particlesim.js` | Particle simulation: emitter spawning, tracks, weather wrap, wind, and per-frame vertex output, on page or worker. | client | client/src/render | to port |
| `public/js/particleworker.js` | Worker running the particle simulation and sending back vertex buffers each step. | client | client/src/render | to port |
| `public/js/planetlighting.js` | Turns a map environment's lights into the planet shader's lighting values. | client | client/src/render | to port |
| `public/js/planetshader.js` | GLSL vertex and fragment shaders for planets: lighting, atmosphere, clouds and night side. | client | client/src/render | to port |
| `public/js/png.js` | Decodes PNG images (palette, grey, RGB, alpha) into RGBA pixels. | client | client/src/textures | to port |
| `public/js/rendererrelease.js` | Removes a put-away WebGL renderer's dispose handlers from shared textures, materials and geometries so it can be freed. | client | not ported (works around three.js keeping finished WebGL renderers alive; the new client has no three.js) | not ported |
| `public/js/renderworker.js` | Render worker: rebuilds the mirrored scene from streamed changes and draws it with three.js WebGL or WebGPU. | client | client/src/render (drawing in a worker) | to port |
| `public/js/skyreflect.js` | Renders the skydome into a six-face atlas that models sample for sky reflections. | client | client/src/render | to port |
| `public/vendor/three/` | three.js, the 3D library the reference draws with | vendor | replaced by our own WebGPU renderer in `client/src/render` | not ported |
| `wasm/landpose.ts` | AssemblyScript SIMD kernels composing animated bone matrices and blending poses for land units' skinned models. | client | client/src/render (bone posing, through client-wasm) | to port |
