# Saves

Saving and loading. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/game/galacticplansave.js` | Saves and restores galactic AI plan state in a saved game. | rules | crates/saves | to port |
| `public/js/game/galacticstorysave.js` | Saves and restores the galactic story: plots, events, goals, flags, script instances and their Lua state. | rules | crates/saves (Lua state through crates/lua persistence) | to port |
| `public/js/game/resume.js` | Saves a single-player game when the page is hidden and offers to resume it on the next visit. | replaced | the room keeps its own state (crates/saves on room storage); client/src/network reconnects | not ported |
| `public/js/game/savegame.js` | Saves and loads space, land and galactic games: snapshot, version upgrade, restore, camera and selection, browser storage, files. | split | snapshot, restore, upgrade, validate, campaign and superweapon restores -> crates/saves; restoreView -> client/src/interface; listSaves, putSave, getSave, downloadSave, importSaveFile -> client/src/files; packSave/unpackSave for peers replaced | to port |
| `public/js/game/tacticalsave.js` | Saves and restores battle script state: Lua globals, script unit flags, AI plans and goals, story, diversions. | rules | crates/saves | to port |
| `public/js/luapersist.js` | Serializes and restores a whole Lua state (tables, closures, upvalues, threads, engine references) for saved games. | rules | crates/lua (machine state persistence, ported: `save` and `restore`; engine objects in a state come with the bridge), used by crates/saves | porting |
