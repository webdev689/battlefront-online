# Formats

Reading the game's files and building its database. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/ala.js` | Parses ALA animation files and caches them; AnimState plays a clip onto a model instance's bones. | data | crates/models (parseALA, frameKeys, loopTime, animName, file names; AnimState posing for the rules); drawing posed bones -> client/src/render | porting |
| `public/js/alo.js` | Parses ALO models: bones, meshes, materials, proxies; loads whole models or a cheap outline read by ranged requests. | data | crates/models (parseALO, model file names); the outline's ranged reads (`loadALOOutline`) -> client/src/files | porting |
| `public/js/game/animkinds.js` | Lists which numbered ALA animation clips exist for a model, grouped by animation suffix. | data | crates/models | ported |
| `public/js/game/collmesh.js` | Builds collision meshes, extent boxes and shapes from model data, and ray-tests against them. | data | crates/models | ported |
| `public/js/gamedata.js` | Loads the XML object database: types with variant inheritance, hardpoints, sound events, factions, constants, armour table, text. | data | crates/xml (object database, variants, hardpoints, SFX, factions, music, constants, armour table, categories, type CRCs, spawn lists, skirmish stations and factions, particle files); text loading -> crates/text; unit names -> crates/game; UI colour helpers -> client/src/interface | porting |
| `public/js/language.js` | Game language list, active language, text file per language with fallback, and refreshing views on a change. | data | crates/gamefs (language ids, text file names, fallback order) and crates/text (reading the text in that order); refreshing views on a change -> client/src/interface | porting |
| `public/js/mods.js` | Stores the game folder and mods in IndexedDB, indexes MEG archives and loose files, layers them into one view. | data | crates/gamefs and crates/meg via client-wasm (megafiles.xml order, MEG index, patches, loose files, mod layers, languages); folder picking, IndexedDB, profiles -> client/src/files | porting |
| `public/js/ted.js` | Parses TED map files: headers, players, markers, environments, zones, terrain, objects; lists skirmish maps; picks environment. | data | crates/maps (parseTED, headers, markers, zones, terrain, objects; ported); environment pick -> crates/room; map previews -> client/src/interface | porting |
| `public/js/xml.js` | Lenient XML parser into a node tree with child, value and number helpers. | data | crates/xml | ported |
| `src-tauri/src/vfs.rs` | Game file system: megafiles.xml order, MEG indexes, patches, loose files, mod layers and language views, with ranged reads. | data | crates/gamefs and crates/meg; opening files and HTTP ranges (`read_at`, `range_of`) -> desktop/ | porting |
| `tools/megfs.mjs` | Opens an install in Node: MEG indexes, loose files, mods, language audio views and fonts inside the exe. | data | crates/gamefs (MEG index part to crates/meg) | ported |
