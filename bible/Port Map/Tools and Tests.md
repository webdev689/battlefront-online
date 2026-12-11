# Tools and Tests

The reference's development tools and tests. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/game/landaudit.js` | Dev audit: starts every land AI goal plan for one side in a running battle, recording whether each acts. | tool | not ported (unreferenced in-page audit; crates/ai tests should start each goal plan) | not ported |
| `public/land.html` | Redirects to play.html starting a land battle on the named map. | tool | not ported (a dev shortcut that redirects to a land battle on play.html) | not ported |
| `public/planet-audit.html` | Page comparing the browser planet shader with native D3D9 renders of Planet.fxo for fixed inputs. | tool | client/src/render tests (planet shader against native D3D9 captures) | to port |
| `public/test/planet-audit.js` | Draws fixture planets with the browser shader and compares them with native captures; renders installed portraits too. | tool | client/src/render tests | to port |
| `public/viewer.html` | Dev model viewer: lists the install's ALO models and draws the chosen one with orbit controls. | tool | tools/ (a model viewer over client/src/render) | to port |
| `server.mjs` | Local dev server: serves the site and a mounted install's files with mods, file search and native font rasters. | tool | tools/ (dev server; in production reads come from the player's copy and the bake) | to port |
| `tools/abilities.mjs` | Dumps the ability XML of every unit the skirmish star bases can build, read through the running dev server. | tool | tools/ (a data inspection command on crates/xml) | to port |
| `tools/bench-galactic.mjs` | Runs a campaign headless with story, AI and economy and reports time per galaxy step and per part. | tool | crates/galaxy benches (story, AI, income, production, fleets, battles, fog per step) | to port |
| `tools/bench-space.mjs` | Steps the benchmark space battle headless and reports step, record and route-wait costs per step. | tool | crates/space benches (step cost of the benchmark battle) | to port |
| `tools/bones.mjs` | Prints an ALO model's bones in world space, its meshes with shaders, and its proxies. | tool | tools/ (a model inspection command on crates/models) | to port |
| `tools/build-android.mjs` | Builds the Tauri Android APK for phones or the emulator, optionally signed with tester or release keys. | tool | tools/ (Android build of desktop/) | to port |
| `tools/build-app.mjs` | Stages public/ with build id and lobby address into dist-app and runs the Tauri desktop build. | tool | tools/ (desktop/ build) | to port |
| `tools/build.mjs` | Builds dist/ for the website: copies public, stamps build and lobby addresses, minifies, checks the module graph. | tool | tools/ (client build and Cloudflare Pages deploy) | to port |
| `tools/landprobe.mjs` | Wraps a land battle's object methods with timers to show which methods made a slow tick. | tool | not ported: Rust profilers and tracing spans replace wrapping methods | not ported |
| `tools/lockstep-baseline.mjs` | Keeps per-machine step-time baselines for the lockstep tests as the median of three runs. | tool | not ported: cargo bench keeps its own baselines | not ported |
| `tools/meshinfo.mjs` | Prints an ALO model's meshes matching a pattern: bone, shader, texture, counts and first vertices. | tool | tools/ (a model inspection command on crates/models) | to port |
| `tools/minify-html.mjs` | Minifies the inline styles, scripts and JSON blocks of built HTML pages with esbuild. | tool | not ported: the client bundler minifies pages | not ported |
| `tools/modshaders.mjs` | Lists a mod's shaders that differ from the game's and whether each translates or keeps our own program. | tool | tools/ (report on client/src/render's effect translation) | to port |
| `tools/planet-native-reference.py` | Renders the original planet shader through native Direct3D 9 on Windows and saves reference pixel fixtures. | tool | tools/ (fixtures for client/src/render planet shader tests) | to port |
| `tools/progress.mjs` | Holds a hand-kept feature inventory and writes the progression page and coverage chart from it. | tool | not ported: hand-kept feature inventory of the reference | not ported |
| `tools/release-app.mjs` | Bumps the app version, builds and signs per-system bundles, tags and publishes releases with the updater feed. | tool | tools/ (desktop/ release and updater feed) | to port |
| `tools/run-tests.mjs` | Runs every test script in parallel, lockstep ones alone, optionally skipping tests that need the install. | tool | not ported: cargo test and the client's test runner; keep the needs-install split | not ported |
| `tools/scan-unit-sfx.mjs` | Audits units' sound events: missing events, unreadable or unsupported wave files, sound tags the code never reads. | tool | tools/ (sound data audit on crates/xml) | to port |
| `tools/shaderscan.mjs` | Lists the shaders the game's or a mod's models use and how the renderer handles each one. | tool | tools/ (report on client/src/render shader handling) | to port |
| `tools/shells.mjs` | Lists command bar component models and their mesh names, filtered by a pattern, via the dev server. | tool | tools/ (a model inspection command on crates/models) | to port |
| `tools/stress-story-persist.mjs` | Repeatedly saves and restores a campaign story mid-run and checks both copies continue identically. | tool | crates/scripts tests (story save and restore stress) | to port |
| `tools/tauri-parity.mjs` | Drives the desktop app over the DevTools protocol and compares its served files, lookups and font pages with megfs. | tool | not ported: desktop/ will read through crates/gamefs, leaving no second implementation to compare | not ported |
| `tools/test-ability-override.mjs` | Checks story power switches enable or disable a unit type's ability for one player over its initial state. | tool | crates/galaxy tests | to port |
| `tools/test-ability-slots.mjs` | Checks which galactic hero abilities are offered by planet, corruption state and black market restrictions. | tool | crates/galaxy tests | to port |
| `tools/test-ai-activation.mjs` | Checks AI plan unit reservations across activation passes: release, re-reserve, kept goals and finished plans. | tool | crates/ai tests | to port |
| `tools/test-ai-goals.mjs` | Checks the AI goal system: brain tables, difficulty adjustment, goal set size, category walk order, evaluation cadence. | tool | crates/ai tests | to port |
| `tools/test-ai-lua.mjs` | Runs AI plan task-force calls in a space battle: hardpoint attacks, guarding, ambush, exploring and their events. | tool | crates/scripts tests (AI task force API); crates/ai tests | to port |
| `tools/test-ai-route.mjs` | Checks the galactic AI's fleet routes by risk status: avoiding enemies, stealth, star bases, story reveals. | tool | crates/ai tests | to port |
| `tools/test-attack-slots.mjs` | Checks the attack spot search round a target gives up off the map and finds spots for reachable targets. | tool | crates/space tests | to port |
| `tools/test-audio-follow.mjs` | Checks positional sounds follow moving craft, stay put without a source, and engine loops track their ships. | tool | client/src/audio tests | to port |
| `tools/test-audio-instances.mjs` | Checks per-event instance caps on sounds: nearer shots replace the farthest, nothing counted twice. | tool | client/src/audio tests | to port |
| `tools/test-baselayout.mjs` | Checks the galactic base layout: map markers, structure and troop slots, landings, snapshots, spy previews, projection. | tool | crates/galaxy tests (markers, landings, snapshots); crates/maps tests (layout header); client/src/interface tests (projection) | to port |
| `tools/test-battle-end.mjs` | Checks the battle summary screen's loss rows, counts and bounty line from real unit types. | tool | client/src/interface tests | to port |
| `tools/test-battle-planet.mjs` | Checks a battle's planet name and the retreat destination chosen for space and land retreats. | tool | crates/galaxy tests | to port |
| `tools/test-battle-station.mjs` | Checks campaign battle results remove destroyed star bases and orbital structures only from what fought. | tool | crates/galaxy tests | to port |
| `tools/test-bench-process-stats.mjs` | Checks benchmark process figures are summarised as min, average and max and written to the overlay and bug report. | tool | client/src/debug tests | to port |
| `tools/test-bink.mjs` | Plays real Bink movies: advancing, hologram transparency, native frame rate, pause time and chunk release. | tool | client/src/video tests | to port |
| `tools/test-black-market.mjs` | Checks black market purchases switch unit abilities on in battles, and the prices at each item level. | tool | crates/galaxy tests | to port |
| `tools/test-bonus-groups.mjs` | Checks combat bonus groups in a space battle: allies share one bonus per category, taken back with its sources. | tool | crates/space tests (`tests/all/bonuses.rs`) | ported |
| `tools/test-bounty.mjs` | Checks bounty values per type, overrides, category defaults and the bounty book paying allies. | tool | crates/tactical tests | ported |
| `tools/test-buildable-unit-tech.mjs` | Checks unlocking the last slicer-locked type at a level raises the Rebel tech level and tells the story. | tool | crates/galaxy tests | to port |
| `tools/test-campaign-menu.mjs` | Checks the campaign menu rows from campaign set data, their variants, dialog choice and Escape handling. | tool | client/src/interface tests | to port |
| `tools/test-campaign-settings.mjs` | Checks campaign setup values: engine defaults, starting credit slider stops and credits given to each player. | tool | crates/galaxy tests | to port |
| `tools/test-cinematictransport.mjs` | Checks land cinematic transports: landing and takeoff timing from animations, pause, held frames, water height. | tool | crates/land tests | to port |
| `tools/test-combat-bonus.mjs` | Checks hero combat bonuses in space and on land: which units get them, stacking, and keeping them through saves. | tool | crates/tactical tests | to port |
| `tools/test-combat-mods.mjs` | Checks combat modifier stacking: largest per key, keys add, removal falls back, speed and defence caps. | tool | crates/tactical tests | ported |
| `tools/test-combat-recharge.mjs` | Checks ability recharge bonuses shorten land and space ability countdowns per stacking category. | tool | crates/tactical tests | to port |
| `tools/test-component-text.mjs` | Checks command bar component text: native glyph fit, outlines, alignment, bold atlases, caching and pixel snapping. | tool | client/src/interface tests | to port |
| `tools/test-controls-tilt-heroes.mjs` | Checks ship banking limits and roll rate, double-click rush moves, and hero icon encyclopedia hovers. | tool | crates/space tests (banking, double-click rush); client/src/interface tests (hero hovers) | to port |
| `tools/test-coop-galaxy-fixes.mjs` | Checks co-op galaxy fixes: story popups holding the galaxy, per-player script buttons, land minimap move orders. | tool | crates/galaxy tests (popup holds); client/src/interface tests (script buttons, minimap orders) | to port |
| `tools/test-corruption-particles.mjs` | Checks corruption particle effects load and grow far enough to reach their middle. | tool | client/src/render tests | to port |
| `tools/test-corruption.mjs` | Checks corruption: offers, one transition at a time, mission offers, success bonus paid, units unlocked. | tool | crates/galaxy tests | to port |
| `tools/test-dialog-layout.mjs` | Checks dialog layout against native metrics: sprite insets, button heights, frames, radio buttons, tabs, encyclopedia. | tool | client/src/interface tests | to port |
| `tools/test-economy.mjs` | Checks the galactic economy: price reductions, stacking categories, one payday per call, production waits and cancels. | tool | crates/galaxy tests | to port |
| `tools/test-engine-hash.mjs` | Checks the engine's CRC hash table growth and bucket order that story plots are walked in. | tool | crates/scripts tests | to port |
| `tools/test-fire-modes.mjs` | Checks hardpoint fire mode flags: which weapons fire in normal and rocket attack modes, and their delays. | tool | crates/tactical tests | ported |
| `tools/test-fleet-ids.mjs` | Checks galaxy orders name fleets and units by stable ids and are dropped when their target is gone. | tool | crates/galaxy tests | to port |
| `tools/test-fleet-layout.mjs` | Checks how a campaign fleet is arranged at battle start: capital rows, screen arcs and lead ships. | tool | crates/space tests (`campaign.rs`) | ported |
| `tools/test-fleet-pathfinder.mjs` | Checks fleet pathfinder slots: one per fleet, AI picks preferred types, drawing and dragging in the slot. | tool | crates/galaxy tests; client/src/interface tests (pathfinder slot) | to port |
| `tools/test-fleet-transfers.mjs` | Checks fleet transfers, embarking and landing, battle results and units that changed sides on a real campaign. | tool | crates/galaxy tests | to port |
| `tools/test-fog-units.mjs` | Checks galactic unit visibility: stealthed heroes, fleet contents, major and minor hero sight, structures. | tool | crates/galaxy tests | to port |
| `tools/test-fog.mjs` | Checks galactic fog: unknown planets, reveal delays, visits surviving snapshots, discovery kept after leaving. | tool | crates/galaxy tests | to port |
| `tools/test-fotr-space.mjs` | Checks space fixes from a mod skirmish: squadron double-click moves, heal pulse, asteroid respawn, hero bars. | tool | crates/space tests; client/src/interface tests (hero bars, queue popup) | to port |
| `tools/test-frame-cap-memory.mjs` | Checks frame caps per refresh rate, render target disposal, particle batch shrinking, laser uploads, copied orders. | tool | client/src/render tests (lockstep copy cases dropped) | to port |
| `tools/test-galactic-ai-execution.mjs` | Runs the galactic AI on a campaign: reserved units, plan production, attacks, budgets surviving snapshots. | tool | crates/ai tests | to port |
| `tools/test-galactic-ai.mjs` | Checks galactic AI equations and perceptions against native rules, difficulty parameters and controller switches. | tool | crates/ai tests | to port |
| `tools/test-galactic-autoresolve.mjs` | Checks galactic auto-resolve: power contrast, attrition, survivors, damage debit, transports, category overrides. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-blockade.mjs` | Checks orbit blockades: enemy fleets blockade, moving or empty fleets do not, the first fleet decides. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-bounty.mjs` | Checks galactic bounty from corruption upgrades and that only the right planet owner collects it. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-bribe.mjs` | Checks galactic bribe prices per faction, fleet order by visibility, and whether corruption is needed. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-budget.mjs` | Checks the AI budget: category allocation, exclusive reservations, future income backing, installment stalls, release. | tool | crates/ai tests | to port |
| `tools/test-galactic-controller.mjs` | Checks planet controller changes: fleets claim space-only and destroyed planets, planets go neutral when troops leave. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-controls.mjs` | Checks galactic interface meshes: pause image bounds, radar hit triangles and scripted button layout. | tool | client/src/interface tests | to port |
| `tools/test-galactic-detect.mjs` | Checks detection of stealthed heroes and siphons: intervals, evade chance, elimination and return queue. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-fade.mjs` | Checks galactic model distance fade, exclusion flags and fade refresh on camera clip changes. | tool | client/src/render tests | to port |
| `tools/test-galactic-log.mjs` | Checks the galactic log, history graphs, tech tree, encyclopedia lines, advisor hints and per-player hint flags. | tool | client/src/interface tests; crates/galaxy tests (per-player hint flags) | to port |
| `tools/test-galactic-network.mjs` | Checks the galactic route cost matrix builds rows on demand and finds the cheapest paths between planets. | tool | crates/paths tests (galactic route costs the AI plans with) | to port |
| `tools/test-galactic-pause.mjs` | Checks counted galactic pauses: script pauses, nested requests and the player pause button stay independent. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-pending.mjs` | Checks pending battles: auto-resolve permission, clock hold, movies, overruns, and the panel's shell and buttons. | tool | crates/galaxy tests (auto-resolve rules, overruns); client/src/interface tests (pending battle panel) | to port |
| `tools/test-galactic-politics.mjs` | Checks planet political control: values, protection, caps per faction and political income effects. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-radar.mjs` | Checks the galactic radar: blip alpha and colours for unknown planets, flash colour wrap, zoom transitions. | tool | client/src/interface tests | to port |
| `tools/test-galactic-routes.mjs` | Checks trade route line styles, textures, blending and spark placement on the galaxy map. | tool | client/src/render tests | to port |
| `tools/test-galactic-scenes.mjs` | Checks galactic scene model placement and scale factors. | tool | client/src/render tests | to port |
| `tools/test-galactic-screen-text.mjs` | Checks galactic screen text: wrapping, rows, replacement, lifetime, teletype and language refresh. | tool | client/src/interface tests | to port |
| `tools/test-galactic-spy.mjs` | Checks the ground-activated spy: valid targets, revealed counts, duration and leaving the map. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-starting-forces.mjs` | Checks campaign starting forces: placement from XML, random markers, spawn returns and no startup replay. | tool | crates/galaxy tests | to port |
| `tools/test-galactic-story-dialog.mjs` | Checks the story dialog: parsing chapters and commands, row insertion, selection and summary headers. | tool | client/src/interface tests | to port |
| `tools/test-galactic-story-pause.mjs` | Checks the galactic story runs on real time but no game time while paused, during movies and holds. | tool | crates/scripts tests | to port |
| `tools/test-galactic-story.mjs` | Runs the installed galactic story scripts: hint modes, campaign startup, story flags and forced pauses. | tool | crates/scripts tests | to port |
| `tools/test-galactic-victory.mjs` | Checks galactic victory conditions: registration, political ownership, latched results, killer attribution. | tool | crates/galaxy tests | to port |
| `tools/test-gc-qol.mjs` | Checks galaxy conveniences: planet search, location log, ground auto-resolve option, recent events and fleet watch. | tool | crates/galaxy tests (ground auto-resolve option, events seen); client/src/interface tests (search, logs) | to port |
| `tools/test-gpu-vertex-upload.mjs` | Checks the WebGPU renderer uploads only the changed vertex rows of rewritten geometry. | tool | client/src/render tests | to port |
| `tools/test-health-bars.mjs` | Checks health bar widths for ships, hero cruisers and squadrons by hull size and icon. | tool | client/src/interface tests | to port |
| `tools/test-hero-respawn.mjs` | Checks hero respawn scheduling: named heroes only, default and ranged times, one entry per hero. | tool | crates/galaxy tests | to port |
| `tools/test-hover-cursor.mjs` | Checks the tactical pointer holds steady over enemies, and how pointer animation frames are named. | tool | client/src/interface tests | to port |
| `tools/test-hud-slot-frames.mjs` | Checks tactical unit and build slots draw a ground or space pad frame under their icons. | tool | client/src/interface tests | to port |
| `tools/test-human-route.mjs` | Checks human fleet routes go round seen enemy planets unless they are the destination, weighing extra cost. | tool | crates/galaxy tests | to port |
| `tools/test-invasion.mjs` | Checks invasions: embarking and landing companies, fleet slots, transports, brigades left with only spotters. | tool | crates/galaxy tests | to port |
| `tools/test-land-ai-moves.mjs` | Checks AI land move tracking: arrivals, drop-outs, stopping short, fighting on the way, diversions. | tool | crates/ai tests | to port |
| `tools/test-land-attack-move.mjs` | Checks land attack-moves: response range, whole-group attacks, the leash along the route, chase limits. | tool | crates/land tests | to port |
| `tools/test-land-attack-ring.mjs` | Checks the shortened group attack ring search gives the full search's places while asking far less. | tool | crates/land tests | to port |
| `tools/test-land-bombard.mjs` | Checks orbital bombardment: availability, recharge, sounds, script switches and ships required in orbit. | tool | crates/land tests | to port |
| `tools/test-land-build-hidden.mjs` | Checks land build options hidden by tech level become buyable once the level is reached. | tool | crates/land tests | to port |
| `tools/test-land-build-menu.mjs` | Checks land build pad menus: six options, one-per-player types, enemy pads and pads being built on. | tool | crates/land tests | to port |
| `tools/test-land-clutter.mjs` | Checks the land clutter grid gives the same answers as a plain walk over squads, nested and after moves. | tool | crates/land tests | to port |
| `tools/test-land-collide.mjs` | Checks land collisions: current speed, separating overlapping vehicles, going round blockers and hero clashes. | tool | crates/land tests | to port |
| `tools/test-land-combat-targeting.mjs` | Checks land targeting: structure edges in range, priority sets, excluded categories and ordered attacks. | tool | crates/land tests | to port |
| `tools/test-land-deflect.mjs` | Checks blaster deflection: block or redirect by shooter category, reaction arc, disabled abilities, chance modifiers. | tool | crates/land tests | to port |
| `tools/test-land-desync.mjs` | Runs a land lockstep battle twice with different file load orders and compares members, hashes and random draws. | replaced | crates/room tests: only the room runs the battle, so load order cannot split players | not ported |
| `tools/test-land-divert.mjs` | Checks script diversions of land units: what can be diverted, resumed orders, and saving diversions. | tool | crates/scripts tests | to port |
| `tools/test-land-energy.mjs` | Checks land weapon energy: shot costs, generator pool bonuses, holding fire when drained, same shots each run. | tool | crates/land tests | to port |
| `tools/test-land-foe-pick.mjs` | Checks the faster land foe pick matches the plain method over random fields of foes. | tool | crates/land tests | to port |
| `tools/test-land-formations.mjs` | Checks land formation places: no overlap, round the ordered point, inside its zone, teams walk together. | tool | crates/land tests | to port |
| `tools/test-land-hero-carriers.mjs` | Checks heroes that come as a vehicle ride their carrier into campaign land battles, and saves keep them. | tool | crates/land tests | to port |
| `tools/test-land-hit-damage.mjs` | Checks diminishing firepower on land hits, the maximum firepower exemption and unit damage overriding weapons. | tool | crates/land tests | to port |
| `tools/test-land-neutral-targets.mjs` | Checks neutral mission actors on land: map ownership, no alliance or fog reveal, skipped by automatic targeting. | tool | crates/land tests | to port |
| `tools/test-land-perceptions.mjs` | Checks land AI perceptions: hint set zone values, friendly shields and distances measured in 3D. | tool | crates/ai tests | to port |
| `tools/test-land-reachable-target.mjs` | Checks the land AI reachable-target query keeps zones by threat tolerance from a source. | tool | crates/ai tests | to port |
| `tools/test-land-sight-grid.mjs` | Checks the land sight grid matches brute-force team and viewer sight and reuses its records. | tool | crates/land tests | to port |
| `tools/test-land-structure-collide.mjs` | Checks structures in land collisions: turrets, vehicle-class structures, obstacle heights for infantry and vehicles. | tool | crates/land tests | to port |
| `tools/test-land-surface.mjs` | Checks land surfaces: water depth, wading status, slow ground icon and colour, grass layers, terrain modifiers. | tool | crates/land tests; client/src/interface tests (status icon) | to port |
| `tools/test-land-targeting.mjs` | Checks land target choice: priority weights, low health threshold, can-fire-now preference, damage tracking. | tool | crates/land tests | to port |
| `tools/test-land-unit-abilities.mjs` | Checks land unit special abilities such as remote bombs: placing, carriers, detonation and friendly damage. | tool | crates/land tests | to port |
| `tools/test-landpath.mjs` | Checks land path search: zone checks, moving the goal into the mover's zone, clearance searches, straight runs. | tool | crates/paths tests | to port |
| `tools/test-linked-net.mjs` | Checks linked tactical missions: queued in single player, counted as won without a battle in network games. | tool | crates/galaxy tests | to port |
| `tools/test-linked-tactical.mjs` | Checks story-linked tactical missions: reading them, deploying, map-only missions, loss timing, pauses, callbacks. | tool | crates/scripts tests | to port |
| `tools/test-lobby-limits.mjs` | Checks the lobby worker: origin checks, per-address socket and listing limits, host locks and dropping peers. | tool | server/ tests (lobby) | to port |
| `tools/test-lobby-modhash.mjs` | Checks hosted game content: edition class, join hash, ordered mod-list hash, local mod privacy, lobby validation. | tool | server/ tests (lobby validation); client/src/network tests (join hash) | to port |
| `tools/test-localfolder.mjs` | Checks desktop app local folder access keeps system paths opaque and joins names for older app builds. | tool | client/src/files tests | to port |
| `tools/test-localized-fonts.mjs` | Checks localized font policy: exclusions, the Russian clamp, substitute faces, component preload, font language. | tool | client/src/interface tests | to port |
| `tools/test-localized-media.mjs` | Checks localized audio, speech and artwork names, language views of archives and mods, and live language switches. | tool | crates/gamefs tests (language views); client/src/audio and interface tests | to port |
| `tools/test-lockstep-galaxy.mjs` | Runs a two-human galaxy lockstep twice, compares state hashes and checks step time against a baseline. | replaced | crates/room benches (galaxy step time); one authoritative run needs no twin-run hash check | not ported |
| `tools/test-lockstep-land.mjs` | Runs a land lockstep battle twice, compares hashes, and bounds step time and path searches per tick. | replaced | crates/room benches (land tick time, path searches per tick); no twin-run hash check | not ported |
| `tools/test-lockstep.mjs` | Runs a space skirmish with AI and scripts twice, compares state hashes and checks step time against baselines. | replaced | crates/room benches (space tick time); no twin-run hash check | not ported |
| `tools/test-losing-bonus.mjs` | Checks the multiplayer losing-side credit bonus in space and on land: who is paid and when. | tool | crates/tactical tests | to port |
| `tools/test-lua-compat.mjs` | Checks Lua 5.0 behaviour the scripts rely on, such as pairs order over arrays and hashes, and formatting. | tool | crates/lua tests (`tests/all/pairs.rs`, `tests/all/machine`); its `__iter` case comes with crates/scripts | ported |
| `tools/test-lua-persist.mjs` | Checks Lua state persistence: table order, numbers, strings, metatables, functions, permanent and host objects. | tool | crates/lua tests (persistence for crates/saves) | to port |
| `tools/test-lua-require-wait.mjs` | Checks a Lua require waits while the module source is still loading and goes on once it arrives. | tool | crates/lua tests | to port |
| `tools/test-lua-sandbox.mjs` | Checks the Lua sandbox hides ways out to the host, keeps tracebacks and stops scripts that run too long. | tool | crates/lua tests | to port |
| `tools/test-lua50.mjs` | Checks compiled Lua 5.0 chunks, built as 5.0 compiles them, turned into source and run, give what 5.0 gives. | tool | crates/lua tests (`tests/all/machine`), each case run on the machine | ported |
| `tools/test-map-environment.mjs` | Checks map environment choice: one seed gives one environment, cinematic ones skipped, every weather reachable. | tool | crates/maps tests | to port |
| `tools/test-menu-camera.mjs` | Checks menu and cinematic shot cameras use the unlocked tactical camera clip planes, not a fixed far plane. | tool | client/src/camera tests | to port |
| `tools/test-meshgloss-emissive.mjs` | Checks gloss mesh materials with different specular values do not share an emissive-only cached material. | tool | client/src/render tests | to port |
| `tools/test-module-graph.mjs` | Checks the page's import map and that page and worker module graphs reach every module they need. | tool | not ported: the TypeScript compiler and bundler check imports | not ported |
| `tools/test-mp-battle-result.mjs` | Checks a peer's reported multiplayer battle result: planet, sides, credit cap, superweapons, story events, timeouts. | replaced | crates/room applies battle results itself; treasury cap and story event cases to crates/galaxy tests | not ported |
| `tools/test-mp-setup.mjs` | Checks multiplayer galaxy setup: human sides, computer slots on human sides, and whether a game is playable. | tool | crates/room tests (seats to galaxy players) | to port |
| `tools/test-native-font-limits.mjs` | Checks the dev server's font raster requests are bounded: stretch, height, face names, memory and disk cache. | tool | desktop/ tests (fonts.rs request bounds) | to port |
| `tools/test-native-rendering.mjs` | Checks native rendering details: shader sampler defaults, text masks and outlines, glyph padding, font weights, lighting. | tool | client/src/render and interface tests | to port |
| `tools/test-net-admission.mjs` | Checks a host session ignores peers until admitted, closes declined links and tells the lobby to drop them. | tool | server/ tests (room admission; no host peer) | to port |
| `tools/test-net-commands.mjs` | Checks malformed galaxy orders from another machine are refused before they touch the galaxy. | tool | crates/galaxy tests (order validation) | to port |
| `tools/test-orbit-panes.mjs` | Checks which fleets the orbit panes show by owner, slot, intelligence and super ships. | tool | client/src/interface tests | to port |
| `tools/test-overview.mjs` | Checks the planet overview's pads: survivors, arrivals, unknown counts, mod pad counts and spy portraits. | tool | client/src/interface tests | to port |
| `tools/test-panel-commands.mjs` | Checks hero panels open only for the local player and market purchases run as orders at the offered price. | tool | crates/galaxy tests (market orders); client/src/interface tests | to port |
| `tools/test-parity-galactic.mjs` | Checks galactic AI script calls against native behaviour: difficulty, owner wrappers, unit origins, desire bonuses. | tool | crates/scripts tests (galactic AI script API); crates/ai tests | to port |
| `tools/test-parity-landspace-ai.mjs` | Checks land and space AI perceptions, income streams and task force calls against the game's XML and Lua. | tool | crates/ai tests | to port |
| `tools/test-parity-runtime.mjs` | Checks script runtime parity in battle: object wrappers, table shapes, threat centres and measured damage rates. | tool | crates/scripts tests | to port |
| `tools/test-particle-additive.mjs` | Checks additive and alpha particle blend factors and colour math in the particle programs. | tool | client/src/render tests | to port |
| `tools/test-particle-energy.mjs` | Checks particle emitter pool sizing and the energy share for flagged emitters. | tool | client/src/render tests | to port |
| `tools/test-particle-vertex-cadence.mjs` | Checks vertex emitters keep every overlapping glow lit on every frame. | tool | client/src/render tests | to port |
| `tools/test-particle-weather.mjs` | Checks weather particles: spawning in a cube round the camera, wrapping, hiding when near, fading with distance. | tool | client/src/render tests | to port |
| `tools/test-pending-vote.mjs` | Checks the multiplayer battle vote: only the two sides vote, waiting, default on timeout, lone human sides. | tool | crates/galaxy tests | to port |
| `tools/test-plan-persist.mjs` | Checks running galactic AI plans are saved and restored and go on as an unsaved run does. | tool | crates/ai tests (with crates/saves) | to port |
| `tools/test-planet-abilities.mjs` | Checks planet abilities such as galaxy-wide upgrades: owner shares, switched off by intimidation, destroyed planets. | tool | crates/galaxy tests | to port |
| `tools/test-planet-info.mjs` | Checks the planet info panel contents, wrapping and availability, destroyed planets included. | tool | client/src/interface tests | to port |
| `tools/test-planet-links.mjs` | Checks planet names in logs and popups resolve to planets for double-click focus, ignoring case and accents. | tool | client/src/interface tests | to port |
| `tools/test-planet-portraits.mjs` | Checks planet portrait captures: effect parsing, techniques, lighting bindings and native projection coverage. | tool | client/src/render tests | to port |
| `tools/test-population-cap.mjs` | Checks the galactic population cap counts the player's own planets and, in multiplayer, its allies'. | tool | crates/galaxy tests | to port |
| `tools/test-production-limits.mjs` | Checks production limit counts include the company itself and only the player's own units. | tool | crates/galaxy tests | to port |
| `tools/test-projectile-mods.mjs` | Checks projectile combat effects: read from projectiles, category masks, refreshed by hits, ended after duration. | tool | crates/tactical tests | ported |
| `tools/test-queue-cancel.mjs` | Checks the browser menu guard on game screens and build queue cancels with refunds in battle and galaxy. | tool | client/src/interface tests (menu guard); crates/space and crates/galaxy tests (cancel refunds) | to port |
| `tools/test-raid.mjs` | Checks raid force limits: company counts, free heroes, hero-only fleets and the faction restriction. | tool | crates/galaxy tests | to port |
| `tools/test-random-story.mjs` | Checks generated random story plots: triggers, completion events, rewards, targets and chapter scripts. | tool | crates/scripts tests | to port |
| `tools/test-relation.mjs` | Checks faction relations from enemy and ally lists and how neutral is ranked. | tool | crates/galaxy tests | to port |
| `tools/test-retreat.mjs` | Checks battle retreat: campaign only, timer, gravity wells, countdown, voiced refusals, other players retreating. | tool | crates/tactical tests | to port |
| `tools/test-sabotage.mjs` | Checks sabotage: priced structures, corrupted planets only, destruction and the hero returning. | tool | crates/galaxy tests | to port |
| `tools/test-sandbox-objectives.mjs` | Checks sandbox battle story plots set the right objectives and weather lines. | tool | crates/scripts tests | to port |
| `tools/test-save-roundtrip.mjs` | Checks save and load keep script-set state: unit flags, planet attackers, story speech, handles, galaxy flags. | tool | crates/saves tests | to port |
| `tools/test-save-unpack.mjs` | Checks packed saves from other players unpack with a size limit that stops compression bombs. | tool | crates/saves tests (bounded unpack of an uploaded save) | to port |
| `tools/test-scriptui-clicks.mjs` | Checks scripted interface button clicks: forced presses, story signals, silent presses while paused, pause trials. | tool | crates/scripts tests (story button events); client/src/interface tests | to port |
| `tools/test-shooter-melee.mjs` | Checks Battlefront melee: melee units, swing targeting and lunges, one strike per swing, combo chains. | tool | crates/land tests | to port |
| `tools/test-shooter-reload.mjs` | Checks Battlefront gun magazines: no firing when empty, automatic and manual reloads, bots reloading. | tool | crates/land tests | to port |
| `tools/test-shooter-shuttle.mjs` | Checks Battlefront shuttle waves: boarding, holding above the landing zone, wave timing and vehicle shuttles. | tool | crates/land tests | to port |
| `tools/test-skirmish-parity.mjs` | Checks space skirmish parity: pad captures in fog per viewer, heard sounds, heal pulses, reinforcement arrival, update order. | tool | crates/space tests; crates/room tests (what each viewer sees and hears) | to port |
| `tools/test-slicer.mjs` | Checks the slicer: offered types, story locks, chances, tech level effects and return timing. | tool | crates/galaxy tests | to port |
| `tools/test-space-abilities.mjs` | Checks space ability parsing and use, such as a tender's automatic hardpoint repair. | tool | crates/space tests | to port |
| `tools/test-space-ability-feedback.mjs` | Checks point defence beams and heal effects are made with width and bones and passed to the page. | tool | crates/space tests (beam and effect events); client/src/render tests | to port |
| `tools/test-space-asteroid-route.mjs` | Checks space routes on asteroid maps: search budget, WebAssembly and JS searches agree, route thread results. | tool | crates/paths tests | to port |
| `tools/test-space-coordinator.mjs` | Checks space group moves: path delays, squadron formations shared by speed, separate groups far off. | tool | crates/space tests | to port |
| `tools/test-space-detour.mjs` | Checks a ship flies our detour round fields when the engine search finds no route, and arrives. | tool | crates/space tests | to port |
| `tools/test-space-direct.mjs` | Checks direct control of a ship or squadron: taking and releasing it, thrust, turning and firing at the cursor. | tool | crates/space tests (direct control orders); client/src/network tests (prediction) | to port |
| `tools/test-space-energy.mjs` | Checks space weapon energy: powered fighters, shot costs, satellites, holding fire when drained. | tool | crates/space tests | to port |
| `tools/test-space-escort.mjs` | Checks squadrons moved with a fleet escort its ships, fight on attack-moves and guard again afterwards. | tool | crates/space tests | to port |
| `tools/test-space-facing.mjs` | Checks ships turn their strongest weapon side to targets, rework sides after hardpoint losses, ion damage shares. | tool | crates/space tests | to port |
| `tools/test-space-fighters.mjs` | Checks fighter flight: leading turning targets, look-ahead tree contents, squadron loss and bounties. | tool | crates/space tests | to port |
| `tools/test-space-health.mjs` | Checks space health: multipliers, hull versus hardpoints, deaths, repairs and asteroid damage. | tool | crates/space tests | to port |
| `tools/test-space-hit-damage.mjs` | Checks space damage: diminishing firepower, projectile overrides, blast dropoff, shields in ion storms, sensor jamming. | tool | crates/space tests; crates/tactical tests (diminishing firepower) | to port |
| `tools/test-space-hooks.mjs` | Checks battle events from the battle thread are made plain for the page and guarded against errors. | replaced | crates/protocol tests (battle events sent to clients) | not ported |
| `tools/test-space-mirror.mjs` | Runs a space battle on a worker and checks the page mirror matches every unit, hardpoint, ability and event. | replaced | crates/room snapshot tests and client/src/network tests | not ported |
| `tools/test-space-proximity-range.mjs` | Checks script proximity searches with huge ranges are clipped to the grid cells that hold units. | tool | crates/space tests | ported |
| `tools/test-space-stuck-idle.mjs` | Checks fixes for idle squadrons and stalled ships: escort replies, detours near fields, steering at map edges. | tool | crates/space tests | to port |
| `tools/test-space-visibility.mjs` | Checks space visibility matches a scan from every observer. | tool | crates/space tests | ported |
| `tools/test-spawn-reward.mjs` | Checks story spawn rewards: planet choice, counts, nearest owned planet, radar flash for the local player only. | tool | crates/scripts tests; client/src/interface tests (radar flash) | to port |
| `tools/test-speech.mjs` | Checks speech playback: localized file paths, queueing, completion without estimates, one transition per update. | tool | client/src/audio tests | to port |
| `tools/test-squadron-refill.mjs` | Checks battle results merge surviving fighters into earlier squadrons and disband small remnants. | tool | crates/space tests (`campaign.rs`) | ported |
| `tools/test-starbase-rules.mjs` | Checks star base building: no skipped levels, one in the queue, blocked by enemies in orbit, orbit cleared. | tool | crates/galaxy tests | to port |
| `tools/test-start-placement.mjs` | Checks starting forces stay in orbit or land according to flags, enemies in orbit and stealth. | tool | crates/galaxy tests | to port |
| `tools/test-story-arrival.mjs` | Checks story arrival events: fleet and planet filters, raid fleets, landings, friendly-only filters. | tool | crates/scripts tests | to port |
| `tools/test-story-cinematic.mjs` | Checks story cinematic field of view for a 4:3 picture and holding the first frame before its start. | tool | client/src/camera tests | to port |
| `tools/test-story-events.mjs` | Checks story event propagation: prerequisites, chained dependants, perpetual events and elapsed timers. | tool | crates/scripts tests | to port |
| `tools/test-story-lua-methods.mjs` | Checks story Lua methods: highlight effects, suspended locomotors, alliances and splitting sides. | tool | crates/scripts tests | to port |
| `tools/test-story-multiplayer-tag.mjs` | Checks story events tagged for multiplayer are skipped or kept by the kind of game. | tool | crates/scripts tests | to port |
| `tools/test-story-net-gates.mjs` | Checks peers service story ticks alike by battle frame state, and network warm-up waits for slow loads. | replaced | crates/scripts: the room services the story every tick; no per-peer gates | not ported |
| `tools/test-story-obliterate.mjs` | Checks planet obliteration removes bases, structures, the player's landed companies and orbiting fleets. | tool | crates/galaxy tests | to port |
| `tools/test-story-persist.mjs` | Checks story Lua state saves and restores cleanly and reports save sizes by kind. | tool | crates/scripts tests (with crates/saves) | to port |
| `tools/test-story-planet-rewards.mjs` | Checks story planet rewards: placeholder planets replaced, skipped events, filters and planet values. | tool | crates/scripts tests | to port |
| `tools/test-story-side-copies.mjs` | Checks co-op story copies per human side: own branches, shared text, shared random draws, timed events. | tool | crates/scripts tests | to port |
| `tools/test-story-spawn-rewards.mjs` | Checks story spawner rewards, tutorial rewards and profile, linked map loads and side switches. | tool | crates/scripts tests; client/src/files tests (tutorial profile) | to port |
| `tools/test-story-unit-events.mjs` | Checks tactical story unit events: range, unit type filters, the local player's units and plots, revealed positions. | tool | crates/scripts tests | to port |
| `tools/test-tactical-autoresolve.mjs` | Checks auto-resolving a running battle: rosters, the larger force wins, losses, waiting reinforcements count. | tool | crates/tactical tests | to port |
| `tools/test-tactical-bribe.mjs` | Checks the land bribe ability: targets, prices, squads changing sides and being marked bribed. | tool | crates/land tests | to port |
| `tools/test-tactical-camera-data.mjs` | Checks tactical camera XML: defaults, mod overrides, float suffixes, partial entries and shared loading. | tool | client/src/camera tests | to port |
| `tools/test-tactical-cinematics.mjs` | Checks tactical cinematic camera offsets, key positions, projection and environment overrides. | tool | client/src/camera tests | to port |
| `tools/test-tactical-crawl.mjs` | Checks the opening text crawl: definition, camera, opacity and text pixels on its model. | tool | client/src/render tests | to port |
| `tools/test-tactical-hints.mjs` | Checks hinted map objects for scripts: team types, case-insensitive hint names, no invented positions. | tool | crates/scripts tests | to port |
| `tools/test-tactical-movies.mjs` | Checks tactical movie definitions, handles, pause independence and crawl rendering for authored text. | tool | client/src/video tests | to port |
| `tools/test-tactical-rules.mjs` | Checks build costs by battle kind: multiplayer costs in skirmish, campaign costs in campaign battles. | tool | crates/tactical tests | ported |
| `tools/test-tactical-story.mjs` | Checks tactical story hosting: pending Lua per plot, flags while paused, superweapon bridge, separate environments. | tool | crates/scripts tests | to port |
| `tools/test-tactical-superweapon.mjs` | Checks tactical superweapons: ownership checks, victory blockers, retreat announcements and the firing camera. | tool | crates/tactical tests; client/src/camera tests (superweapon shot) | to port |
| `tools/test-tech-research.mjs` | Checks tech research items: paid up front, raise the level, capped, not offered again. | tool | crates/galaxy tests | to port |
| `tools/test-tech-setter.mjs` | Checks story tech raises: unlocking types below the level, clamping, telling the story and the local player. | tool | crates/galaxy tests | to port |
| `tools/test-texture-cap.mjs` | Checks planet texture caps keep whole compressed blocks and WebGPU skips textures of partial blocks. | tool | client/src/textures and render tests | to port |
| `tools/test-tooltip-gate.mjs` | Checks tooltip delays: shown after the rest delay, rebuilt only when their content changes. | tool | client/src/interface tests | to port |
| `tools/test-ui-meshes.mjs` | Checks interface mesh hierarchies and bone transforms of galactic interface models, mods included. | tool | client/src/interface tests | to port |
| `tools/test-wav-adpcm.mjs` | Checks MS ADPCM wave files convert to PCM with the right predictors and deltas. | tool | client/src/audio tests | to port |
| `tools/test-weapon-scatter.mjs` | Checks weapon scatter: projectile counts, inaccuracy by hardpoint and target category, doubled in space. | tool | crates/space tests (`tests/all/firing.rs`) | ported |
| `tools/test-weather-lightning.mjs` | Checks weather lightning flash timing and frames. | tool | client/src/render tests | to port |
| `tools/test-wind-disturbance.mjs` | Checks particle wind from moving units: wake weight, the front sector and the radius. | tool | client/src/render tests | to port |
| `tools/test-xml-nested-list.mjs` | Checks a value list nested inside a second copy of its own tag is still read. | tool | crates/xml tests | ported |
| `tools/typeinfo.mjs` | Prints an object type's and its parents' properties and blocks matching a pattern, via the dev server. | tool | tools/ (a data inspection command on crates/xml) | to port |
| `tools/vendor.mjs` | Copies three.js, the ffmpeg core and fengari from node_modules into public/vendor. | tool | not ported: packages come through npm; three.js and fengari are dropped | not ported |
