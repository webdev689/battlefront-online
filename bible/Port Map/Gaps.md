# Gaps

The 48 features the reference's `progression.md` marks partial (45) or missing (3), with what each lacks against
the original game. Filling them is part of the port ([[A True Port, the Reference Its Measure]], [[Porting]], step
7). "Lands in" says which side the filling goes to: rules, data, client, platform, or replaced by server authority.

## Data formats

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Compiled shaders (.fxo) | The stock compiled shaders are never executed or translated; terrain, water, planet, mesh lighting and shield effects are hand-written equivalents, checked only by screenshot comparison against the original. | data+client |
| Game UI font rendering | Legacy tactical and menu text still bypasses the game glyphs, default-font order for mods with differing defaults is unhandled, and glyph atlases need Windows GDI with a CSS fallback elsewhere; image comparisons are few and narrow-window wrapping was never observed in the original. | data+client |
| Bink movies | Only command-bar movies play, through a heavy FFmpeg worker; full-screen cinematics, Bink audio, movie music and the XML pause flags are missing, and intermittent decoder memory warnings on mod campaign reloads are unexplained. | data+client |
| Save games | The original game's .sav files cannot be read; saves use an invented format kept in browser storage or downloaded. | data+rules |
| Campaign and story XML | The full catalogue of story events and rewards is not yet covered, and campaign state is not serialized in the original save layout. | data+rules |

## Rendering

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Shield shell: scrolling energy, edge glow, flash and swell on hits | The shell is rebuilt from its material parameters rather than run from the original effect, and the flash and swell on hits is an added emphasis with no counterpart in the original. | client |
| Shadows | A shadow map stands in for the original stencil shadow volumes, and shadows are off unless switched on in the menu. | client |
| Heat haze from heat particle emitters | Distortion strength is tuned by eye rather than matched to the original, and the effect is off by default. | client |
| Bloom | Brightness cutoff and strength are guessed by eye rather than taken from the original, and bloom is off by default. | client |
| Lens flare from LensFlares.xml | Only ships occlude the flare, the planet does not, and the flare is off by default. | client |
| Space battle camera | Zoom goes past Distance_Max to an invented 9000, distance changes are not eased over Distance_Smooth_Time, and there is no tactical overview; the C and Alt+C orbiting follow cameras are additions not in the original. | client |
| Cinematic camera: letterbox, self-directed shots, cut to large ships dying | Shots come from an invented director; the authored glory camera scripts (.tec) are unused because their coordinate frame is unknown. | data+client |

## Abilities

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Ability feedback effects | Heal flash strength and colour scaling, and placing the owner particle on the first existing attachment bone, are guesses; the healer range blob (Heal_Range_Blob_Material, twice Heal_Range) is missing, and the LURE particle does not follow the team centre with its scale. | client |

## Skirmish AI

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Goal system (goals weighed by the perceptual equations) | The decision layer is reconstructed: it scouts in half of games and late (about 248 s) where the original sends 3 to 26 scouts, never varies its opening, and reaches station levels 3 and 5 late; the original rule pausing pad rushes is unknown. | rules |
| Space AI: checked against logs of the original (a logging mod, re/ailog) | Only the Empire AI on Kuat at easy and medium against an idle human has been compared; Rebel and Underworld AI, other maps, mods, allied AI and games where the human fights need new, manually started runs of the original. | rules |

## Interface

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Planet special weapon (ion cannon, hypervelocity gun) and its button | Manual hardpoints lack the armed flag and disable state, the icon follows weapon index not player faction (the Underworld starbase cannon lacks its own), and the shot in flight, starbase cannon pointer and a live Underworld level 3 cannon shot are unverified. | rules+client |
| Original main menu and screens | Missing the original story-campaign entry, the main-menu tactical backdrop scenes, tutorial-completion profile import, advanced campaign overrides, the generated campaign preview, and the multiplayer and mod management screens. | client |
| Keyboard options and key bindings | Original default keys are unknown; chords and three keys per command exceed the original one key plus modifier; an invented sixth page and Use Ability 1 to 5 replace per-ability rows; many greyed rows (select like, retreat, beacon, quick save) are unimplemented. | client |
| Dialog placement, battle loading screen and battle end screen | Story mission loading dialogs (the MT/MB texts) are missing, and the planet texts do not use the theme text colour. | client |
| Mouse cursors | Pointer requests from the galactic map and menus (wait, grab, drop) are missing, as are pointers for ability validity, out of range, and the attack-only and move-only modes. | client |

## Audio

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Spotted-enemy lines | Lines fire when a listed enemy type comes into view, but when the original actually triggers them is unknown, since its logic could not be read from the game code. | rules+client |

## Platform

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Build stamp and self-reload | Never exercised by a real deploy, so the version stamp and automatic reload on update are untested. | platform |
| Android app | Not yet run on a phone (speed, WebGPU, memory); there is no release signing or release job, game files must be copied from a computer over USB, old WebViews may render black, desktop extras are absent, and iOS is not built. | platform |
| macOS and Linux apps | The builds have never been run on a Mac or Linux machine, the macOS app is not notarized, and they lack installed game fonts, process stats, bug-report screenshots and GOG detection. | platform |
| Touch and mobile | Untested on real phones and tablets; the HUD is not sized for phones, hover tooltips and hotkey-only actions (groups, abilities by key, speed) have no touch path, the iPhone flicker fix is unconfirmed, and land terrain layers still need S3TC. | client+platform |
| Other languages | Language is not taken from Steam or the OS as the original does, splash screens are not localized, and nothing has been compared with translated installs of the original; test data hold only English. | client+platform |

## What a mod can change

| Feature | What the reference lacks | Lands in |
|---|---|---|
| The lists the game follows | MousePointerFiles is not followed as an index to the files it names, so pointer files a mod adds that way may be missed; the Mouse cursors entry claims mod pointers load, so this may be stale. The inventory may be out of date here. | data |
| The rule files beside them | LightSources, UnitAbilityTypes, BlackMarketItems, TradeRouteLines and the Enum folder are not read, and the space camera ignores the TacticalCameras distance limit for its own wider range. | data+rules |
| Behaviours and abilities of units | Lucky shot, the superlaser and deploy squad work only in space, though mods give lucky shot to ground heroes; the rule tying a stolen vehicle's fate to its ejected thief comes from memory, not the game data. | rules |
| Object scripts | About 37 global script functions (mostly cinematics, camera, radar blips, interface toggles) return nothing, some twenty object functions (Highlight, special weapons, bombardment, invasion) are absent, and a dozen newer ones such as Turn_To_Face, Sell and Lock_Tech are unobserved in battle. | rules+client |
| Free-store scripts (what the AI does with units no plan holds) | Garrisons are not reported to free-store scripts, and land FindTarget judges fog by the single cell under an object's centre instead of every cell it covers; galactic free stores are left to the campaign. | rules |
| Story scripts, interventions, galactic AI plans | Missing interventions, remaining tactical story event producers and rewards, mission dialogs and cinematics, the original stored-entry iteration order and other galactic AI services; Fleet.Move_To, TimeSinceConversion and in-production BudgetFractionToBuild are approximated, and whether the original keeps an emptied plan (Deploy_Saboteur) running is unknown. | rules+client |
| Shaders | Ground layer blend factors are a guess (source alpha over earlier layers), ground glows and unit occlusion are absent on translated ground, stencil-darken and heat particle modes use the reference's own programs, and the GPU cost of very long shaders is unmeasured. | data+client |
| Movies (missing) | Mod-supplied Bink movies are marked unsupported with no detail; since command-bar loops from mod archives already play, the likely gap is full-screen cinematics and Bink audio from mods. | data+client |

## Game modes

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Instant battle (space, our own mode) | Not an original mode; multiplayer saves are missing, the attacker Tactical_Intro speech has never been heard in testing, team arrivals are not staggered, and units beyond Space_Tactical_Unit_Cap are not held back as reinforcements. | rules+client |
| Sandbox (space and land, our own mode) | Not an original mode; sandbox battles cannot be saved, there is no Lua console for scripted setups, land structures placed off base sites skip the build-grid check, and it runs in the page outside the battle simulation worker. | rules+client |
| Dynamic maps (space, our own feature) | Not an original feature; there is no land version, AI play with many teams is unchecked over a full game, and only the last seed per map size is remembered. | rules+client |
| Land skirmish | The computer opponent is a stand-in commander, not the original land AI. The inventory may be out of date here. | rules |
| Galactic conquest | The galaxy is only partly playable, and space battles started from it open with an invented letterboxed fleet shot instead of the original arrival cinematic. | rules+client |
| Story campaigns | No campaign has been played through to the end, so completeness is unproven, and mission Retry restarts the mission where the original reloads its autosave. | rules |
| Tutorials | The arrow aims at a component's middle rather than its attach bone, the planet label flash is a guessed white glow, Continue fires an invented generic trigger, the effect of HIDE_CURSOR_ON_CLICK is unknown, and no tutorial has been played through. | rules+client |
| Multiplayer | Peer lockstep leaves cross-browser floating-point divergence and the original same-frame save on every machine unresolved, and the chat line position and sender-coloured messages are invented. Server authority makes lockstep, state hashing and desync recovery moot. | replaced+client |
| Save and load | Saves use an invented format; a script paused inside a game function call when saving loses its state and restarts, and mod campaign story scripts are unverified in saved battles. | rules |
| Spectator (space and land, our own feature) | Not an original feature; the battle log omits cancelled purchases, and its battle report replaces the original victory and defeat summary for players too. | client |
| Mod support | The start-page folder picker has only been tried with a small invented mod, not a large real one, and direct folder reading works only in Chromium browsers, others needing a .tar import. | data+platform |
| Replays (missing) | The reference records and replays space skirmishes (`replay.js`), though the inventory lists replays as missing; land and galactic battles have none. | rules+client |
| Map editor (missing) | No editor exists for building or changing TED maps; the inventory gives no further detail. | data+client |

## Land battles

| Feature | What the reference lacks | Lands in |
|---|---|---|
| Garrisoning buildings and transports | One squad per slot is inferred from the data, not confirmed; leaving units head as one squad to the first unit's exit spot instead of each to its own, so they overlap, and building exits, the no-bone fallback and immobile set-down are untested live. | rules |
