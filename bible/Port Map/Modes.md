# Modes

Game setup and the modes. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/instant.css` | Styles for the instant battle setup screen. | client | client/src/interface | to port |
| `public/js/game/dynamicmap.js` | Generates seeded procedural space skirmish maps from donor maps, packs them for peers, shows a seed bar and preview. | split | generateDynamicMap/classify/vocabulary -> crates/maps (room generates from the seed); packDynamicMap/shareDynamicMap -> replaced (room holds the map); seedBar/dockSeedBar/dynamicPreview/seed storage -> client/src/interface | to port |
| `public/js/game/instantbattle.js` | Builds instant battle rosters and budgets, places each team's fleet along the map border, and plays the opening fly-by. | split | instantRoster, armyCost, canAdd, randomArmy, placeInstantBattle, packFleet, InstantBattle.step -> crates/space; fleetIntro (camera fly-by) -> client/src/camera | to port |
| `public/js/game/instantmenu.js` | Shows the instant battle setup screen: teams, factions, map, budget, army picking, and multiplayer slots. | client | client/src/interface | to port |
| `public/js/game/instantrules.js` | Marks instant battle teams eliminated once they have no units left and declares the last team standing the winner. | rules | crates/space | to port |
| `public/js/game/lobby.js` | Skirmish staging screen: map, slots, teams, factions, colours, credits, population and advanced options, saved locally. | client | client/src/interface (skirmishCreditRange limits checked again in crates/room) | to port |
| `public/js/game/mapstarts.js` | Marks each team's start position on a setup screen's map preview, loading the map to find them. | client | client/src/interface | to port |
| `public/js/game/replay.js` | Space skirmish replays: captures setup and input log from the battle thread, reads and validates replay files, restarts them. | split | captureReplay, validateReplay, startReplay -> crates/room (record and re-run a room's orders from its seed); readReplayFile -> client/src/files | to port |
| `public/js/game/sandbox.js` | Sandbox battle tools: place any object for any team, take or hand over teams, heal, remove, copy, edit stats. | split | spaceSandboxWorld, landSandboxWorld and the edits (place, remove, give, heal, copy, calm, commander, invulnerable, fog) -> crates/room as sandbox orders; Sandbox panels and menus -> client/src/interface | to port |
| `public/js/game/sandboxmenu.js` | Sandbox setup screen: pick a space or land map, build a six-team empty battle setup, remember the choice. | client | client/src/interface; sandboxSetup -> protocol (room setup) | to port |
| `public/js/game/sandboxroster.js` | Lists every type the sandbox can place, grouped by kind and faction, from game data alone. | client | client/src/interface | to port |
| `public/js/game/sandboxstats.js` | Sandbox stat editor: changes object database values live, keeps them per game and mod set, exports them as XML. | split | write, set, reset, restoreGameValues -> crates/xml (per-room value overrides used by crates/room); field lists, persist, exportXml -> client/src/interface | to port |
| `public/js/game/slotrows.js` | Player slot colour palette and slot limits, plus scrolling rows and Add Slot buttons for setup dialogs. | client | client/src/interface | to port |
| `public/js/game/spectator.js` | Spectator overlay for space and land battles: player cards, event log, follow and fog toggles, graphs, end report. | client | client/src/interface | to port |
| `public/sandbox.css` | Styles for the sandbox setup screen and the in-battle sandbox tool rail and panels. | client | client/src/interface | to port |
| `public/spectator.css` | Styles for the spectator view: top bar, player rows, cards, fog switch, event log and end-of-battle report. | client | client/src/interface | to port |
