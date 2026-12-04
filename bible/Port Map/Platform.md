# Platform

Page startup, storage, importing the game, workers, the apps. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/index.html` | Start page: picks game edition, game folder or archive import, mods and profiles, player name, desktop app strip, launch. | client | client/src/files (edition, install folder, archive import, mods, profiles); player name, desktop strip and launch -> client/src/boot | to port |
| `public/js/appinvite.js` | On Windows browsers, asks once whether to open a multiplayer invite in the desktop app or stay. | client | client/src/boot | to port |
| `public/js/appupdate.js` | Start page strip offering the desktop or Android download, or in the app its version, update check and channel. | client | client/src/boot | to port |
| `public/js/build.js` | Build stamp, rewritten by the build tool; 'dev' in the source tree. | client | client/src/boot | to port |
| `public/js/content.js` | Describes the running edition and mods for saves, replays and listings, and lists differences from a saved set. | client | client/src/files | to port |
| `public/js/cursorlock.js` | Tells the desktop app when to clip the mouse to the window: pointer lock, fullscreen capture or edge panning. | client | client/src/boot | to port |
| `public/js/deploy.js` | Constants: the lobby server URL, the site URL and the ffmpeg core location. | client | client/src/boot | to port |
| `public/js/discordpresence.js` | Sends the current mode, map, factions and mods to the desktop app for Discord rich presence. | client | client/src/boot | to port |
| `public/js/edition.js` | Stores which game is played, Empire at War or Forces of Corruption. | client | client/src/files | to port |
| `public/js/fetchworker.js` | Worker that fetches a URL and hands back its bytes, keeping fetches off the main thread. | client | client/src/files | to port |
| `public/js/game/plainobject.js` | Tells plain data objects apart and copies data out of other page windows so closed battle frames can be freed. | client | not ported (cross-window copy and plain-object test; a single-window client and serde need neither) | not ported |
| `public/js/game/transit.js` | Carries the next screen's setup across page loads via session storage or IndexedDB; main menu and load navigation. | client | client/src/boot | to port |
| `public/js/game/workeroverlay.js` | In a worker, asks the page over messages for files from the player's mod overlay. | client | client/src/boot | to port |
| `public/js/gpucheck.js` | Detects software or integrated graphics and tells the player how to get the fast GPU. | client | client/src/boot | to port |
| `public/js/keycodefallback.js` | Fills in KeyboardEvent.code from keyCode or key when the system leaves it empty. | client | client/src/boot | to port |
| `public/js/leaveguard.js` | Asks before leaving a running game and marks deliberate reloads and navigations. | client | client/src/boot | to port |
| `public/js/localfolder.js` | In the desktop app, reads local game and mod folders through its api/local endpoints as file handles. | client | client/src/files | to port |
| `public/js/nativeui.js` | Blocks the browser's context menu and image dragging except on text fields, links and selected text. | client | client/src/boot | to port |
| `public/js/opfswriter.js` | Worker writing a file into the origin private file system through a sync access handle. | client | client/src/files | to port |
| `public/js/pack.js` | Starts the service worker and imports the game or mod archive (tar) into origin private storage with an index. | client | client/src/files | to port |
| `public/js/platform.js` | Tells whether the page runs inside the desktop app and whether it is the top frame. | client | client/src/boot | to port |
| `public/js/pointertrap.js` | Fullscreen and pointer lock with a virtual cursor that re-dispatches mouse events to page elements and frames. | client | client/src/boot | to port |
| `public/js/splash.js` | Shows or hides the loading splash and writes start-up messages on the play page. | client | client/src/boot | to port |
| `public/js/touch.js` | Turns touch gestures into mouse clicks, drags and holds, and two-finger camera pan, zoom and turn. | client | client/src/boot | to port |
| `public/js/update.js` | Reloads the page and clears cached shell files when the site has a newer build than this one. | client | client/src/boot | to port |
| `public/js/vfs.js` | Game file reads: mod overlay first, else the asset server; ranged reads, file search, Lua 5.0 translation, chunk reader. | client | client/src/files (reads through the player's copy); ChunkReader -> crates/models (ported), which crates/maps reads with | porting |
| `public/js/windowsize.js` | Lists and sets the desktop app's window sizes and restores the saved size. | client | client/src/boot | to port |
| `public/play.html` | Game page shell: HUD, menus, loading and dialog markup, stylesheets, and reloads after failed module loads. | client | client/src/boot (page shell); HUD and menu markup -> client/src/interface | to port |
| `public/sw.js` | Service worker serving game files from the imported archive, caching the site shell, and adding cross-origin isolation headers. | client | client/src/files (service worker) | to port |
| `src-tauri/build.rs` | Tauri build script: makes sure the app's page folder exists, then runs the Tauri build step. | desktop | desktop/ | to port |
| `src-tauri/gen/android/app/build.gradle.kts` | Gradle module for the Android app: SDK levels, debug and release builds, dependencies and the Rust build plugin. | desktop | desktop/ | to port |
| `src-tauri/gen/android/app/src/main/java/com/playeaw/browseredition/MainActivity.kt` | Android activity: edge to edge with hidden system bars, creates the shared game folder, focuses the web view. | desktop | desktop/ | to port |
| `src-tauri/gen/android/build.gradle.kts` | Top-level Gradle file of the Android project: plugin versions, repositories and a clean task. | desktop | desktop/ | to port |
| `src-tauri/gen/android/buildSrc/build.gradle.kts` | Gradle build of the buildSrc module that registers the Rust build plugin. | desktop | desktop/ | to port |
| `src-tauri/gen/android/buildSrc/src/main/java/com/playeaw/browseredition/kotlin/BuildTask.kt` | Gradle task running the Tauri CLI to build the Rust library for an Android target. | desktop | desktop/ | to port |
| `src-tauri/gen/android/buildSrc/src/main/java/com/playeaw/browseredition/kotlin/RustPlugin.kt` | Gradle plugin adding per-ABI flavours and Rust build tasks for each Android architecture. | desktop | desktop/ | to port |
| `src-tauri/installer-hooks.nsh` | Windows installer hooks: reuse an older install folder, register and remove the playeaw:// link handler. | desktop | desktop/ | to port |
| `src-tauri/src/audio.rs` | On Windows, names the app's and its WebView2 processes' audio sessions in the volume mixer. | desktop | desktop/ | to port |
| `src-tauri/src/cursorclip.rs` | Clips the mouse to the game window on Windows, reapplied after Alt+Tab, with a short log for reports. | desktop | desktop/ | to port |
| `src-tauri/src/discord.rs` | Discord rich presence client on its own thread, showing the status the page sends. | desktop | desktop/ | to port |
| `src-tauri/src/gog.rs` | Finds the GOG install of the game in the Windows registry. | desktop | desktop/ | to port |
| `src-tauri/src/lib.rs` | App shell: opens the game with mods, serves pages, game files and the api/ endpoints, windows, fullscreen, invites. | desktop | desktop/ | to port |
| `src-tauri/src/main.rs` | App entry point calling the library's run, without a console window in release builds on Windows. | desktop | desktop/ | to port |
| `src-tauri/src/mobile/discord.rs` | Mobile stand-in for Discord presence that accepts and drops the status. | desktop | desktop/ | to port |
| `src-tauri/src/mobile/update.rs` | Mobile stand-in for the updater: reports the version and nothing to install. | desktop | desktop/ | to port |
| `src-tauri/src/nightly.rs` | Serves the app's pages from the nightly site, keeping each build on disk for offline use. | desktop | desktop/ | to port |
| `src-tauri/src/setup.rs` | App settings and folders: data folder, player folder, copied game, found game and mod sources. | desktop | desktop/ | to port |
| `src-tauri/src/steam.rs` | Finds Steam libraries, the game's install and Workshop mods with their titles and versions. | desktop | desktop/ | to port |
| `src-tauri/src/update.rs` | Desktop self-update: checks for a release, downloads and installs it, reports progress. | desktop | desktop/ | to port |
