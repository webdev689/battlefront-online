# Galactic Conquest

The galaxy: its rules, its screens and its battles. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/game/abilityoverride.js` | Keeps per-player story switches that enable or disable a unit type's ability, else its Initially_Enabled value. | rules | crates/galaxy | ported |
| `public/js/game/abilityslots.js` | Finds which galactic ability slot a unit offers at a planet and activates it through the story host. | rules | crates/galaxy | ported |
| `public/js/game/baselayout.js` | Planet base-layout panel: draws markers and units, drags to swap, embark or land companies, sending orders. | client | client/src/interface | to port |
| `public/js/game/baselayoutdata.js` | Assigns structures and companies to a planet's layout markers; swaps, embarks or lands companies on them. | rules | crates/galaxy | porting |
| `public/js/game/blackmarket.js` | Loads black market items, prices and offers them, locks unbought abilities, buys for players and AI. | rules | crates/galaxy | ported |
| `public/js/game/campaignsettings.js` | Galactic campaign options: credit, tech and population-cap limits and defaults, applying them, and the dialog controls. | split | campaignLimits/campaignDefaults/applyCampaignSettings/setPopCaps/applyGroundAutoResolve -> crates/galaxy; popCapRowsLayout/popCapSliders/optionBoxes -> client/src/interface | porting |
| `public/js/game/fleetmanagement.js` | Transfers units between orbital fleets, picks fleet pathfinders, turns overview drag-drops into transfers or landings. | split | transferFleetUnits/orbitalFleet/aiPathfinder/markPathfinder/reachableFleetPlanets, and dropOverviewUnits (it changes the galaxy, run by the drop order) -> crates/galaxy; the drag itself -> client/src/interface (sends the drop order) | ported |
| `public/js/game/fleetretreat.js` | Picks the planet a retreating fleet or company withdraws to, by ownership tiers and distance. | rules | crates/galaxy | ported |
| `public/js/game/fleets.js` | Galactic fleet movement: hyperspace speed, route path search, blockades, bribes, arrival slots, stepping legs. | rules | crates/galaxy | ported |
| `public/js/game/galactic.js` | The galactic conquest game: steps economy, AI, production, fleets, battles, victory; draws the galaxy; handles input, camera, panels. | split | simulate/netStep/applyResult/battleSetup/landBattleSetup/startBattle/land/raid/mergeFleets/execute/takeOver/holdForDialog/dialogDone -> crates/galaxy; storySelect/storyZoom/scriptClick -> the story, through crates/galaxy's hooks; startNet/hashState -> replaced by room; frame/present/draw*/routes/names -> client/src/render; bindInput/tips/panels -> client/src/interface; zoom/pan/fit -> client/src/camera | porting |
| `public/js/game/galacticautoresolve.js` | Auto-resolves galactic battles: combatant strength, contrast table, force subtraction, overruns and bombing runs. | rules | crates/galaxy | ported |
| `public/js/game/galacticbattles.js` | Finds galactic conflicts, queues space and land battles, auto-resolves or launches them, handles retreats and bombing. | rules | crates/galaxy | ported |
| `public/js/game/galacticbounty.js` | Pays galactic kill bounties and adjusts corruption when a planet changes owner. | rules | crates/galaxy | ported |
| `public/js/game/galacticbribe.js` | Bribe costs and payments for moving fleets through corrupted or enemy planets. | rules | crates/galaxy | ported |
| `public/js/game/galacticcorruption.js` | Underworld corruption: types, requirements, starting, stepping and removing it, siphons, AI choice, success and failure holograms. | split | startCorruption/stepCorruption/removal/siphon/requirements/aiPick/executeCorruption -> crates/galaxy; playHologram speech, hologram movie and subtitle -> client/src/audio | porting |
| `public/js/game/galacticdetect.js` | Detects stealthed heroes at planets with anti-stealth units, sending them to respawn and clearing siphons. | rules | crates/galaxy | ported |
| `public/js/game/galacticeconomy.js` | Planet and player income, fiscal cycles, credit caps and credit changes. | rules | crates/galaxy | ported |
| `public/js/game/galacticfog.js` | Galactic fog of war: per-player planet intelligence, stealth, unit visibility and what each viewer may know. | rules | crates/galaxy | ported |
| `public/js/game/galactichack.js` | Hack superweapon ability: who can hack, its cost, and its effect on the planet. | rules | crates/galaxy | ported |
| `public/js/game/galacticherorespawn.js` | Schedules and performs hero respawns after death or ability use. | rules | crates/galaxy | ported |
| `public/js/game/galacticlogdata.js` | Droid log state, faction history samples, summary rows and tech tree data for the galactic log. | split | sampleHistory/updateHistory (every faction's power and economy) -> crates/galaxy; logState/appendLog/logRows/logLegend/historyChart/techTreeDialog -> client/src/interface | porting |
| `public/js/game/galacticobliterate.js` | Story effects that wipe a faction's forces at a planet or hand the planet to another faction. | rules | crates/galaxy | ported |
| `public/js/game/galacticowner.js` | Changes a galactic unit's owner in place, and gives a ship's owner within its fleet. | rules | crates/galaxy | ported |
| `public/js/game/galacticpause.js` | Counts galactic pause requests to stop game time, restarts music, shows the pause shell. | split | pause counting -> crates/galaxy; music restart and pause shell -> client/src/audio and client/src/interface | porting |
| `public/js/game/galacticpending.js` | Pending battle prompt: whether auto-resolve is allowed, multiplayer votes and timeouts, and the battle dialog. | split | forbidden/storyLocked/groundAuto/netBegin/tick/answer/tally -> crates/galaxy; show/paint/openVote/present dialogs -> client/src/interface | porting |
| `public/js/game/galacticpolitics.js` | Planet political control: influence from presence and abilities, and controller changes over time. | rules | crates/galaxy | ported |
| `public/js/game/galacticproduction.js` | Galactic production: tech levels, costs, build times, population caps, prerequisites, queues and stepping builds. | rules | crates/galaxy | ported |
| `public/js/game/galacticrelation.js` | Diplomacy between factions, story-set relations, hidden fleets and conflict checks at a planet. | rules | crates/galaxy | ported |
| `public/js/game/galacticsabotage.js` | Sabotage ability: targets, prices, destroying a structure, and rewards. | rules | crates/galaxy | ported |
| `public/js/game/galacticsell.js` | Sells galactic units for half their build cost. | rules | crates/galaxy | ported |
| `public/js/game/galacticslicer.js` | Slicer ability: tech theft options, rolls and effects. | rules | crates/galaxy | ported |
| `public/js/game/galacticspeed.js` | Galactic game speed steps and their time multipliers, and the speed remembered in local storage. | split | STRATEGIC_FRAMES/strategicMultiplier -> crates/galaxy (room speed); remembered speed in local storage -> client/src/interface | porting |
| `public/js/game/galacticspy.js` | System spy ability: what it reveals, for how long, and activating it. | rules | crates/galaxy | ported |
| `public/js/game/galacticvictory.js` | Tests the campaign's galactic victory conditions (planets, credits, leaders, homeworld, cycles) and ends the campaign for the winner. | rules | crates/galaxy | ported |
| `public/js/game/galaxy.js` | Builds the starting galaxy from a campaign (planets, forces, players), stamps ids and names, snapshots and restores galaxy state. | rules | crates/galaxy (startingGalaxy, placeStartingForce, stampIds, nameGalacticUnits; forceKind in crates/tactical); snapshotGalaxy/applyGalaxy -> crates/saves; loadCampaignData -> crates/xml | porting |
| `public/js/game/humanroute.js` | Decides which planets a human player's fleet may route through or reach, given hostile presence, stealth and corruption. | rules | crates/galaxy | ported |
| `public/js/game/invasion.js` | Galactic landing rules: which units can land, carrying companies on transports, raising ground forces, and applying invasion results. | rules | crates/galaxy; `companyTransport` in crates/tactical | ported |
| `public/js/game/linkedmission.js` | Launches a story's linked tactical battle in an iframe over the galaxy, then hands its result and flags back. | split | linkedMissionVictory (story flags) -> crates/galaxy; launch, return and abort of the battle iframe -> client/src/boot (the room runs the battle itself) | to port |
| `public/js/game/linkednet.js` | In multiplayer, auto-resolves a linked mission nobody plays, applying the story flags its tactical plot sets on victory. | rules | crates/galaxy | to port |
| `public/js/game/linktactical.js` | Turns a story's linked tactical request into a battle setup from the galaxy, then applies the result back. | rules | crates/galaxy | to port |
| `public/js/game/orbitpanes.js` | Decides which fleets at a planet a viewer can see (stealth, starbase stealth) and groups them into orbit display slots. | split | fleetsVisibleAt, fleetStealthed, orbitController -> crates/galaxy (per-player visibility); orbitPanes slot grouping -> client/src/interface | porting |
| `public/js/game/panelside.js` | Routes a galactic ability's choice to the AI or a human's panel, recording the offer a pick must match. | rules | crates/galaxy | ported |
| `public/js/game/planetabilities.js` | Planet abilities: technology price cuts, galaxy-wide and corruption upgrades carried into battles, free upgrades, gambling income rolls. | rules | crates/galaxy; `giveFreeUpgrades` in crates/tactical, which both battles read | ported |
| `public/js/game/planetdestruction.js` | Planet destruction and ground-activated hero abilities: checks, wipes the planet, story events, dispatches market, corruption, sabotage, hack, spy. | rules | crates/galaxy | ported |
| `public/js/game/planetstats.js` | Reads a planet's credit value, political control, maximum starbase level and ground structure slots, honouring campaign overrides. | rules | crates/galaxy | ported |
| `public/js/game/raid.js` | Decides whether a fleet counts as a raid force and may raid a given planet under the raid limits. | rules | crates/galaxy | ported |
| `public/js/game/tacticalcampaign.js` | Rebuilds the galaxy inside a campaign battle; handles planet destruction, its victory condition and the galaxy result. | rules | crates/galaxy | to port |
