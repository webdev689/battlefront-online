# Tactical

Rules both battle kinds share, and their presentation. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/game/battlepowers.js` | Story power switches in battle: carries faction ability on/off overrides from the galaxy and back, plus galaxy rewards. | rules | crates/tactical | porting |
| `public/js/game/beacons.js` | Multiplayer map beacons: per-owner placement cooldown and lifetime, and drawing their models in the scene. | split | Beacons (placement cooldown, lifetime) -> crates/tactical; BeaconView (beacon models) -> client/src/render | porting |
| `public/js/game/bounty.js` | Kill bounty values per type and category, and bounty abilities that pay credits for kills. | rules | crates/tactical | ported |
| `public/js/game/combatmods.js` | Combat bonus modifiers (damage, defense, speed, fire rate and more) from abilities and auras, with stacking and caps. | rules | crates/tactical | ported |
| `public/js/game/diminishing.js` | Diminishing firepower: a spline from constants that scales repeated normal hits on one target. | rules | crates/tactical | ported |
| `public/js/game/firemodes.js` | Which ability modes let a hardpoint fire, and its weapon delay multipliers in those modes. | rules | crates/tactical | ported |
| `public/js/game/losingbonus.js` | Pays the trailing teams of a three-team battle a share of the leader's income lead, split among their players. | rules | crates/tactical | ported |
| `public/js/game/priorities.js` | Loads targeting priority sets from XML and ranks a target type for a unit, with exclusions and hardpoint priorities. | rules | crates/tactical (prioritySet, priorityOf, namedSet); loadPrioritySets parsing -> crates/xml | ported |
| `public/js/game/projectilemods.js` | Projectile combat mods: timed stat changes a hit puts on units of matching categories, refreshed and expired. | rules | crates/tactical | ported |
| `public/js/game/projflight.js` | Projectile flight maths: categories, intercept, inaccuracy, rocket and boomerang paths, splines, swept hit tests, lead aiming. | rules | crates/tactical | ported |
| `public/js/game/retreat.js` | Tactical retreat: whether a side may retreat, countdown, attrition and protection, script and AI requests; draws the countdown line. | split | RetreatCoordinator, hasRetreatPrevention, retreat-disabled list -> crates/tactical (ported; the space battle's adapter in crates/space, the land battle's to come); showRetreatLine -> client/src/interface | porting |
| `public/js/game/simrandom.js` | Seeded 32-bit random generator with draw count and saveable state; one global stream for the whole page. | rules | crates/game (one seeded stream per room, which every rules crate draws from) | ported |
| `public/js/game/survivors.js` | Picks destruction survivors for a dying object from its weighted table using the battle's random stream. | rules | crates/tactical | ported |
| `public/js/game/tacticalautoresolve.js` | Mid-battle auto resolve: builds both sides' rosters and resolves them; also opens the retreat or auto-resolve dialog. | split | spaceRosters, landRosters, resolveTactical -> crates/tactical; openRetreatDialog -> client/src/interface | to port |
| `public/js/game/tacticalbattle.js` | Sets up a campaign battle's campaign link, victory tracker and superweapon manager; plays superweapon music and voice. | split | installTacticalBattle (campaign link, victory, superweapon manager wiring) -> crates/tactical; superweaponMusic, superweaponVoice -> client/src/audio | to port |
| `public/js/game/tacticalobjects.js` | Map markers as script-visible objects, and lookup of hinted map objects by type and hint name. | rules | crates/tactical | to port |
| `public/js/game/tacticalrules.js` | Battle rule mode (campaign, skirmish, corrupted) held module-wide, and the build costs and buildable lists it selects. | rules | RuleMode -> crates/game; tacticalCost, padCost, buildListTag -> crates/tactical | ported |
| `public/js/game/tacticalvictory.js` | Victory requests with countdown frames, held while disabled, retry offer; picks win or lose sound, music and text. | split | TacticalVictory (requests, countdown, held while disabled, retry) -> crates/tactical; tacticalAnnouncement (win or lose sound, music, text) -> client/src/audio | porting |
| `public/js/game/unitnames.js` | Deals unit names from ship-name text files in seeded shuffled order, adding Roman numerals when lists repeat. | rules | crates/game (dealing, its saved state, names taken by what a battle makes); name file reading -> crates/text; which parts of what a battle makes carry a name -> the battle crates | ported |
| `public/js/game/weaponswap.js` | Weapon swap rules: which projectile's fire timings apply, starting weapon, grenade reach; picks fire sounds. | split | swapMode, fireNum, startingWeapon, thrownReach, fixedMuzzle, swapped -> crates/tactical; fireSound, weaponFireSound -> client/src/audio | porting |
