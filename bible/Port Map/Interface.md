# Interface

HUD, menus, dialogs, screens, fonts and cursors. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/canvasurlworker.js` | Worker turning an ImageBitmap into a PNG blob, so dialog pictures get object URLs off the main thread. | client | client/src/interface | to port |
| `public/js/fontname.js` | Reads a TrueType or OpenType font's family name and metrics from its tables. | client | client/src/interface | to port |
| `public/js/fontpolicy.js` | Picks the font face substitute and charset per language, and converts game font sizes to pixels. | client | client/src/interface | to port |
| `public/js/fonts.js` | Loads the game's and mods' font files in mod order and maps game font names to page font families. | client | client/src/interface | to port |
| `public/js/game/abilitytext.js` | Looks up an ability's localized name and description from its own text IDs or tooltip fallbacks. | client | client/src/interface | to port |
| `public/js/game/advisor.js` | Tactical advisor: cycles faction hint texts on a timer, plays hint sounds, opens the droid log dialog. | client | client/src/interface | to port |
| `public/js/game/advisorhints.js` | Holds a player's Galactic, Space and Land advisor-hint flags, saved with the galaxy and set by story scripts. | rules | crates/galaxy (player flags the client reads) | to port |
| `public/js/game/barskins.js` | Finds and decodes per-faction command bar skin textures, models and XML for the tactical HUD. | client | client/src/interface | to port |
| `public/js/game/battleplanet.js` | Returns the display name of the planet a battle is fought on. | client | client/src/interface | to port |
| `public/js/game/blackmarketpanel.js` | Black market panel: lists offered items with prices and tech, sends the buy choice, plays purchase sounds. | client | client/src/interface | to port |
| `public/js/game/campaignmenu.js` | Campaign selection menu: lists campaigns per faction, campaign options dialog and preview map spot. | client | client/src/interface | to port |
| `public/js/game/campaignscore.js` | Shows the end-of-campaign victory or defeat score dialog with efficiency ratings. | client | client/src/interface | to port |
| `public/js/game/commandbargroups.js` | Lays out the tactical command bar selection into panels, stacks and slots in the engine's ability order. | client | client/src/interface | to port |
| `public/js/game/componenttext.js` | Measures, wraps and paints text on GUI components with native fonts. | client | client/src/interface | to port |
| `public/js/game/corruptionpanel.js` | Corruption choice panel: lists corruption types with requirements and sends the chosen one. | client | client/src/interface | to port |
| `public/js/game/creditsroll.js` | Parses the credits text file and scrolls it with native fonts and fading. | client | client/src/interface | to port |
| `public/js/game/dialogs.js` | Builds game dialogs from GUIDialogs.rc and GUIDialogs.xml: controls, skins, fonts, lists and sliders. | client | client/src/interface | to port |
| `public/js/game/dialogtext.js` | Dialog text helpers: UI text height, font pixels, and wrapping static and dialog text. | client | client/src/interface | to port |
| `public/js/game/directview.js` | Draws the firing-arc fans of a directly controlled unit as a translucent overlay mesh. | client | client/src/render | to port |
| `public/js/game/doubleclick.js` | Detects double clicks by time and distance thresholds. | client | client/src/interface | to port |
| `public/js/game/eawskin.js` | Installs CSS that skins HTML frames, buttons, checks, sliders and bars with the game's dialog skin images. | client | client/src/interface | to port |
| `public/js/game/frontend.js` | Main menu front end: menu artwork, campaign and tutorial menus, options column, background movies. | client | client/src/interface | to port |
| `public/js/game/galacticencyclopedia.js` | Encyclopedia tooltip panel: unit and planet text, stats and ability icons drawn with native fonts. | client | client/src/interface | to port |
| `public/js/game/galactichistory.js` | Draws the galactic history chart with labelled faction lines. | client | client/src/interface | to port |
| `public/js/game/galactichud.js` | Galactic command bar: credits, income, production lists, build buttons and planet info, sending orders. | client | client/src/interface | to port |
| `public/js/game/galacticlog.js` | Droid log dialog with history, tech tree and summary tabs; queues advisor messages and galactic hints. | client | client/src/interface | to port |
| `public/js/game/galacticpopup.js` | Neutralize-hero popup: lists choices and returns the picked one. | client | client/src/interface | to port |
| `public/js/game/galacticradar.js` | Galactic radar minimap: draws planets, fleets and view box; clicks select and recenter. | client | client/src/interface | to port |
| `public/js/game/galacticradardata.js` | Radar minimap maths and looks: planet points, colours, view box, selection and flashes. | client | client/src/interface | to port |
| `public/js/game/galacticscreentext.js` | Script screen text on the galactic screen: wrapping, placing and drawing it with native fonts. | client | client/src/interface | to port |
| `public/js/game/galacticsearch.js` | Planet finder panel: search, planet list, per-planet event log with filters, jump to a planet. | client | client/src/interface | to port |
| `public/js/game/galacticstorydialog.js` | Parses story dialog scripts and shows the galactic story dialog and story summary window with text, movies, speech. | client | client/src/interface | to port |
| `public/js/game/galacticsummary.js` | Draws the galactic log summary page: sortable planet table of income, population, production, fleets, with rendered planet portraits. | client | client/src/interface | to port |
| `public/js/game/galactictechtree.js` | Fills the galactic log's tech tree page with unit icons, greyed when locked or above the player's tech level. | client | client/src/interface | to port |
| `public/js/game/galacticwitness.js` | Works out which galaxy fleet moves the local player saw, for the planet search's recent events list. | client | client/src/interface | to port |
| `public/js/game/hackpanel.js` | Shows the galactic panel for hacking a superweapon: cost, description text, accept and cancel buttons. | client | client/src/interface | to port |
| `public/js/game/healthbars.js` | Picks the pixel width of the health bar drawn over a space or land unit. | client | client/src/interface | to port |
| `public/js/game/hud.js` | Builds the tactical command bar from the game's HUD models: build slots, queues, abilities, heroes, info panel, credits; sends commands. | client | client/src/interface | to port |
| `public/js/game/keybinds.js` | Keeps the player's key bindings, mouse and scroll settings, stored locally, and matches key events to actions. | client | client/src/boot | to port |
| `public/js/game/landhud.js` | Land battle HUD: command bar, minimap with fog, ability and bombing targeting, garrison buttons; sends orders. | client | client/src/interface | to port |
| `public/js/game/loadscreen.js` | Shows the battle loading dialog with the map's picture, text and a progress bar, and closes it. | client | client/src/interface | to port |
| `public/js/game/menuartwork.js` | Loads the main menu's overlay artwork for the current language and refreshes it when the language changes. | client | client/src/interface | to port |
| `public/js/game/menus.js` | In-game menu stack: pause menu, save and load lists, confirmations, and options pages for keys, audio, video, gameplay, tweaks. | client | client/src/interface | to port |
| `public/js/game/nativeabilityicons.js` | Maps unit ability kinds to the game's native ability icon names and lists a type's ability icons for the encyclopedia. | client | client/src/interface | to port |
| `public/js/game/nativepanel.js` | Base for galactic panels drawn from the game's UI models: tinted shell art, icons, scaled native text and buttons. | client | client/src/interface | to port |
| `public/js/game/neutralizeshell.js` | Neutralize-hero popup on the galactic command bar: hero rows with prices, greyed when unaffordable, picks handed to the story. | client | client/src/interface; control() (GUI names a choice order may carry) -> crates/scripts | to port |
| `public/js/game/objectivepanel.js` | Draws the story objective list panel with the game's HUD art, fonts and per-state colours. | client | client/src/interface | to port |
| `public/js/game/pauseshell.js` | Shows the command bar's pause shell with Game Paused text and a Resume button, galactic and tactical. | client | client/src/interface | to port |
| `public/js/game/placehand.js` | Placement preview: unit icons under the cursor, block and line layouts for reinforcements being placed or units moved. | client | client/src/interface | to port |
| `public/js/game/planetinfo.js` | Planet info dialog: renders a picture of the planet and fills the dialog with description, owner, income and images. | client | client/src/interface (dialog), client/src/render (planet picture) | to port |
| `public/js/game/planetinfodata.js` | Builds what the planet info dialog shows (names, owner colour, income, descriptions); opens only for discovered planets. | client | client/src/interface | to port |
| `public/js/game/planetlinks.js` | Finds planet names in log and story text so double-clicking one focuses and selects that planet on the map. | client | client/src/interface | to port |
| `public/js/game/planetoverview.js` | Planet overview panel: visible fleets, garrison and structures; drag units between fleets, sell units, drop onto ability slots. | client | client/src/interface; overviewContents' fog filter comes from crates/galaxy snapshots; its offline direct calls (activateSlot, dropOverviewUnits) become orders | to port |
| `public/js/game/pointers.js` | Mouse pointers from the game's pointer XML and textures, animated frames, and which pointer each tactical state shows. | client | client/src/interface | to port |
| `public/js/game/radar.js` | Tactical minimap: terrain and field layers, unit icons and blips, events and beacons; decides which enemies a player sees. | split | radarOn and the enemy filter in drawIcons (fog, cloak, radar) -> crates/tactical per-player snapshots; drawing, icons, events, clicks -> client/src/interface | to port |
| `public/js/game/retrydialog.js` | Retry or quit dialog after a lost mission; retry restarts the same setup. | client | client/src/interface | to port |
| `public/js/game/sabotagepanel.js` | Galactic sabotage panel: buildings to sabotage with prices, greyed when unaffordable; hands the choice to the game. | client | client/src/interface | to port |
| `public/js/game/scriptui.js` | Script-controlled galactic command bar: story scripts show, hide, enable and flash buttons; clicks go to the story. | split | state, enable, click checks of script GUI controls -> crates/scripts; shells, buttons, text, flashes, animations -> client/src/interface | to port |
| `public/js/game/slicepanel.js` | Galactic slicer dialog listing slice targets with prices; a pick calls the game's slice action. | client | client/src/interface | to port |
| `public/js/game/spacecampaignview.js` | Page-side stand-in for a worker-run campaign story: lists story goals, forwards clicks, selections and speech-done signals. | client | client/src/interface | to port |
| `public/js/game/spacemenus.js` | Space Battlefront deploy menu, map, settings and end screen, built as styled HTML. | client | client/src/interface | to port |
| `public/js/game/storycampaignmenu.js` | Main campaign menu dialog and the tutorial suggestion prompt; picks campaign and difficulty, then starts. | client | client/src/interface | to port |
| `public/js/game/summary.js` | Battle summary dialog: losses by hero and unit, bounty line, battle time and planet name. | client | client/src/interface | to port |
| `public/js/game/superlaserswitch.js` | Space command bar superlaser button and recharge bar; pressing arms the superlaser ability. | client | client/src/interface | to port |
| `public/js/game/tacticalnotice.js` | Story dialog and new-goal notice in battles: advisor text, mission-added sound, flashing story button. | client | client/src/interface | to port |
| `public/js/game/tacticalsuperweaponhud.js` | Superweapon firing HUD panel built from command bar components, with its button and win-lose font. | client | client/src/interface | to port |
| `public/js/game/tooltipgate.js` | Delays, fades and gates encyclopedia tooltips by hover target and the delayed-tooltip setting. | client | client/src/interface | to port |
| `public/js/game/tutorialfx.js` | Tutorial highlights: 3D arrows over objects and flashing interface elements. | client | client/src/interface | to port |
| `public/js/game/ui.js` | Space battle interface: selection, orders, placement, abilities, direct flight controls, overlays, minimap, command bar refresh. | client | client/src/interface (input through client/src/boot) | to port |
| `public/js/icons.js` | Reads the command bar icon atlas (MTD plus TGA or DDS) and serves icons as image URLs. | client | client/src/interface | to port |
| `public/js/nativefont.js` | Draws game text with native-looking raster font pages, from the app's or server's rasters or rasterized from mod fonts. | client | client/src/interface | to port |
| `public/js/softcursor.js` | Hardware mouse option: when off, hides the system cursor and draws the game pointer on the page. | client | client/src/interface | to port |
| `public/style.css` | Main game page styles: HUD command bar, build queues, selection, encyclopedia, dialogs, loading, benchmark panels. | client | client/src/interface | to port |
| `src-tauri/src/fonts.rs` | Rasterizes the game's and mods' fonts with Windows GDI into glyph pages for the page's native text. | desktop | desktop/ | to port |
| `tools/gdi-font.ps1` | Windows PowerShell worker that rasterises one code page of a game font with GDI into widths and masks. | desktop | desktop/ (src-tauri fonts.rs already draws glyph pages with GDI) | to port |
| `tools/native-fonts.mjs` | Dev-server font raster service: registers game fonts, drives the GDI worker, caches glyph pages on disk. | desktop | desktop/ (fonts.rs does the same); the web client has no GDI | to port |
