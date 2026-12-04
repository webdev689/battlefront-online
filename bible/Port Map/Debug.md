# Debug

Overlays, stats, bug reports and benchmarks. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/aidebug.js` | AI decision and Lua call log panels, which lift the fog while recording, plus the backquote dev console and commands. | client | client/src/debug (log panels, console); the recording becomes trace events from crates/ai and crates/scripts | to port |
| `public/js/benchoverlay.js` | Benchmark overlay: frame time graph, histogram, FPS, draw counts and process stats while a benchmark runs. | client | client/src/debug | to port |
| `public/js/bugreport.js` | Builds a bug report zip: screenshot, console, system, GPU, settings, game state, save, replay, performance. | client | client/src/debug | to port |
| `public/js/bugreportui.js` | Bug report hotkey and console command: captures the tab, saves the report, shows a toast. | client | client/src/debug | to port |
| `public/js/consolelog.js` | Keeps the last console messages and errors in memory for bug reports. | client | client/src/debug | to port |
| `public/js/diag.js` | Frame timing diagnostics: stage laps, hitches, long tasks, object counts, and the F2 frame-time panel. | client | client/src/debug | to port |
| `public/js/game/benchfleet.js` | Picks the ten unit types each faction fields in benchmark space battles from its build lists. | tool | tools/ (space benchmark scenario) | to port |
| `public/js/game/galacticbenchmark.js` | Galactic AI benchmark: observer mode, gives factions credits and forces, times AI updates, counts AI activity. | tool | tools/ (galactic AI benchmark); its overlay -> client/src/debug | to port |
| `public/js/game/spaceaudit.js` | Console audit that forces each space AI goal for a player and records what spawns in window.AUDIT; imported nowhere. | tool | not ported (imported nowhere; crates/ai tests cover space goals) | not ported |
| `public/js/game/switchsides.js` | Finds the next player slot whose faction may be switched to, optionally stopping at a named faction. | rules | crates/room (which player slot a person controls) | to port |
| `public/js/perfreport.js` | Performance part of bug reports: renderer snapshot, CPU profile, frame stats, and warnings about slow setups. | client | client/src/debug | to port |
| `public/js/perfsampler.js` | Samples frame intervals each second over the last fifteen minutes for performance reports. | client | client/src/debug | to port |
| `public/js/procstats.js` | Samples CPU, memory, GPU and I/O of the app's processes, or the page's heap, for benchmarks and reports. | client | client/src/debug | to port |
| `public/js/zipwriter.js` | Writes zip files for bug reports, deflating with the browser's CompressionStream except already-packed files. | client | client/src/debug | to port |
| `src-tauri/src/procstats.rs` | Measures CPU, memory, GPU and I/O of the app and its WebView2 processes for benchmarks and reports. | desktop | desktop/ | to port |
| `src-tauri/src/report.rs` | Bug report support: window screenshot, saving the report file, and power and battery state. | desktop | desktop/ | to port |
