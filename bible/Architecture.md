# Architecture

How the port is built ([[Servers on Cloudflare, With No Shores' Lessons]]). What is built so far is in the
[[Hand-off]]; the rest is the plan each part is built to. Each choice below not in the owner's words is Claude's call,
for the owner to change.

## Code layout

Where each part of the port lives; the [[Port Map]] sends every file of the reference to one of these.

- **Formats** (`crates/`): `js` text and numbers read as the reference's JavaScript reads them; `meg` archives; `gamefs`
  the game's file system (archive order, patches, loose files, mods, languages); `xml` the game's XML and its object
  database with variant inheritance; `text` the MasterTextFile strings and the unit name files; `models` ALO and ALA
  models and animations (skeletons, meshes, proxies, hardpoints, collision, bounds, posing); `maps` map files (headers,
  markers, environments, terrain, passability, zones, objects).
- **Scripts**: `lua` a Lua 5.0 machine in pure Rust; `scripts` the game's script API that Lua calls.
- **Rules**: `game` what every rules crate stands on (each room's seeded random stream, game time in ticks, the rule
  mode, the names dealt to units); `paths` path search and routes; `tactical` what both battle kinds share (objects,
  health, shields, armour and damage, weapons and projectiles, abilities' common parts, victory); `space`, its own sight
  and fog of war among it ([[Space]], Claude's calls);
  `land`; `galaxy`; `ai` the computer players; `saves` a room's state saved and loaded.
- **Rooms**: `protocol` every message between a browser and a room; `room` a room (players, orders, ticks,
  snapshots for each player); `room-wasm` the room behind its WebAssembly door; `client-wasm` the client's door
  (formats for drawing, prediction of a craft flown); `bake` an install read into what rooms read.
- **Client** (`client/src/`): `boot` the page and the main thread's share; `files` the player's own copy; `textures`
  DDS decoding; `render` WebGPU drawing, the D3D9 effects translated; `camera`; `interface`; `audio`; `video` Bink;
  `network` the room's connection, snapshots, interpolation, prediction and the lobby; `debug`.
- **Elsewhere**: `server/` the Cloudflare Workers (the rooms' host, the lobby); `desktop/` the apps; `tools/`:
  `compare` the comparisons with the reference ([[Porting]], step 6), and `libm-wasm` the `libm` they give it.

## Rooms

- **One room for each shared space:** a skirmish battle in space or on land, a conquest's galaxy, and each battle a
  conquest opens. The room crate has no network and no clock: its host hands it each player's orders, ticks it at the
  reference's rate (space 30 a second, `spacebattleworker.js`), and sends each player what their side sees.
- **The host:** a Cloudflare Worker sends `/room/<name>` to one Durable Object for each room. The object keeps its room
  in WebAssembly behind a small door, bytes in and bytes out; the Worker's TypeScript carries only bytes and time
  (No Shores' `server/` and `room-wasm`).
- **When a battle outgrows an object:** a Durable Object gives one thread and 30 s of CPU an event (No Shores'
  measure). The room crate is written so the same code also runs natively in a Cloudflare Container, with threads, for
  a battle that needs it. Which battles need it is measured, not guessed.
- **Playing alone** (skirmish against the AI, a campaign offline) runs the same room in a worker of the page's own,
  heard as a server is heard, so the game still plays offline, as the reference does.

## Threads

- **Server:** rooms run side by side, each in its own object. A conquest's battle is a room beside its galaxy's, not
  a step inside it.
- **Browser:** one game worker holds the loop, the room's connection, the snapshots, the prediction and every draw,
  through WebGPU on an `OffscreenCanvas`. The main thread keeps only what browsers allow nowhere else: input, pointer
  lock, fullscreen, gamepads, sound and typing. Decoding the game's files (textures, video) runs in workers of its own,
  as the reference already does.
- **Messages, not shared memory:** shared memory needs cross-origin isolation headers, and Rust's WebAssembly threads
  still need the nightly compiler (No Shores' Platform Research, "Threads").

## Cost per tick

- **The room runs rules alone.** No animation, particles, sound, camera or drawing: the client makes those from the
  snapshots.
- **Each tick has a budget, measured.** Work that need not land in one tick is spread over several, as the
  reference's scan jobs spread target searches (`scanjobs.js`): path searches, target scans, the AI's plans.
- **Budgets count work, never time.** The reference budgets path searches by elapsed time, on which no two
  machines agree; the room counts the search's steps.
- **Nearby things are found through a grid**, never by testing every pair.
- **Hot paths split by authority:** the path search (`wasm/pathsearch.ts`) becomes the room's; the soldiers' poses
  (`wasm/landpose.ts`) stay the client's.
- **Measured at the reference's benchmark sizes**, 100 against 100 up to 400 ships a side, from the first space room.

## The battle's objects

What the battle rules act on: space's `Team`, `Player`, `Hardpoint`, `Unit`, `Squad` and `World` (`sim.js`), and
land's `LandUnit`, `LandSquad` and `LandWorld` (`land.js`).

- **Each battle kind keeps its own.** The two share no class: land's world holds its sides by number, space's by
  `Team` and `Player`. Space's go to `space`, land's to `land`; what both call (`bounty.js`, `tacticalobjects.js` and
  the parts already ported) is `tactical`'s.
- **Space first**, as the first room is a space battle.
- **Leaves first.** Each row the world calls is ported before it: `hitgrid.js`, `shots.js`, `fighterdecide.js`,
  `fighterflight.js` and `bounty.js`; then `pathcore.js` with `wasm/pathsearch.ts`, and `pathfind.js`'s path finder,
  into `paths`, and the reading of `abilities.js`. `spacegunner.js`, `superweapon.js`, `orders.js` and
  `tacticalobjects.js` act on the world's own objects (its firing arcs, time, players, units, launches and the map's
  placed objects, which `tacticalobjects.js`'s markers are made from and its hinted objects are found among), so they
  come with the slices that make those.
- **Then the world in slices**, a pull request each: teams, players and spawning; damage and kills; bonuses; a unit's
  turn; abilities in play; sight and the scan; orders and ships' movement; weapons; shots in flight and blasts;
  squadrons; squadrons' turns; then squadrons' flight, fighters' firing, building and reinforcing, and the step that
  runs them ([[Hand-off]]).
- **Checked as the reference runs it headless.** Its battle thread (`spacebattleworker.js`) builds the world with
  nothing drawn. The checks build it in Node the same way, on random databases and maps, and compare each slice's
  state; then whole seeded battles, tick by tick.
- **One world owns everything.** Units and squads live in the world by the reference's entity ids (its `nextId`), and
  its lists hold ids in the reference's order, since the order units are visited in decides which draws of the random
  stream each takes. Teams and players are held by number, a hardpoint by its unit and place. What the reference keeps
  module-wide (`nextId`, `shotIds`, the random stream, the rule mode) is the world's own.
- **References become ids.** Where the reference reads a unit after it leaves the world, held by another (a target's
  last place), the port keeps what is read while the dead stay in the world's list; once the step's end drops them
  (`updateEnd`), what names one let go treats it as dead, and a target let go is none ([[Space]], The world: the
  step).
- **Drawing and sound become events**, in the shape the battle thread's hooks (`spacebattlehooks.js`) give them. What
  the rules read from models (hardpoints, muzzles, proxies, bones, collision, clip lengths) comes from `models`,
  headless.

## The wire

- **FlatBuffers from one schema** (No Shores' choice); the protocol's version is the schema's hash.
- **Orders in:** each player's commands (move, attack, attack-move, guard, stop, abilities, building) numbered, one
  out of order refused, and each socket held to a budget of messages a second.
- **Snapshots out, cut for each player:** only what their side sees, so the fog of war is the room's and a client
  cannot show what it was never sent. Whole first, then only what changed against one the player holds; positions as
  small whole numbers measured from the room, not 64-bit floats; deflated by the WebSocket. No Shores measured small
  numbers at 55 to 59% smaller deflated, and only what changed at about 88%.
- **Prediction only where a player flies a craft** (the reference's Space Battlefront). Orders show when the room takes
  them; everything else is interpolated between snapshots.
- **WebSocket now.** No Cloudflare product accepts WebTransport yet; inputs that survive a loss and snapshots that fit
  a datagram come first, so it can follow.

## The game's data

- **The bake:** the rules need the game's XML database, maps, collision and scripts. A bake reads them from an install
  the operator owns, through `meg` and the game's file system (archive order, patches, loose files and mods, laid as
  the reference's `tools/megfs.mjs` lays them), and writes what each room reads.
- **Baked files are the game's data:** never in git, never served to a browser. No Shores serves its baked files to
  its rooms alone (`run_worker_first`).
- **The browser reads the player's own copy** for models, textures, sound and video, as the reference does.
- **Mods:** the bake takes a stack of mods in the reference's order, and a room opens on one baked stack.

## The desktop app

- Tauri, as the reference's ([[The Desktop App Is Claude's Call]]): its Rust side reads the player's install natively
  through `meg` and `gamefs`, finds Steam and GOG installs and Workshop mods as the reference's does, and serves
  Windows, macOS, Linux and Android from one app. Its page is the same client as the browser's.
- WebGPU in each system's web view is checked when the client first draws; Linux's WebKitGTK is the known risk.

## Scripts

- The story, tutorial and AI scripts are the game's Lua 5.0. The reference runs them on Fengari, a Lua 5.3, with
  `lua50.js` loading 5.0's compiled chunks. They decide outcomes, so they run in the room.
- That needs a Lua in pure Rust that builds for WebAssembly and agrees to the bit: our own Lua 5.0 machine, `lua`
  ([[Lua Machine]], [[The Lua Machine Is Claude's Call]]).

## The client

- Strict TypeScript drawing with WebGPU alone ([[The Client Is TypeScript Drawing With WebGPU]]), from the game
  worker ("Threads" above).
- The game's files are read through the format crates compiled to WebAssembly (`client-wasm`), so the bake and the
  client read them one way. Decoding that only serves drawing or sound (textures, video) is the client's own, in
  workers.
- The same door predicts a craft the player flies, with the room's own rules.
