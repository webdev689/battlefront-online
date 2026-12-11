# Space

Space battles' rules: `crates/space`. So far what the world's projectile step stands on, its fighters' steering
decisions and flight, units' abilities as their types give them, and the world's first twenty-three slices: its sides
and the units made from their types, then damage and kills, then the bonuses units give each other, then a unit's own
turn short of moving and firing, then abilities in play, then sight and the scan, then orders and ships' movement, then
weapons and the shots they launch, then shots in flight and blasts, then squadrons and what units keep, then squadrons'
turns, then squadrons' flight, then fighters' firing, then hyperspace and reinforcing, then building, then the step,
then group orders, then attacks and forces, then special weapons, then tactical superweapons, then fields, then swarms,
then players' commands ([[Architecture]], The battle's objects).

## The hit grid

`HitGrid` is `hitgrid.js`: each step the world files the units shots can hit by the square cells their reach touches
(256 map units in the world), and a shot looks only at those filed in the cells its step crosses (`find`). A unit is
named by its place in the world's list of them, and a cell gives its units in that order.

- `build` files each unit in the cells from the one holding its centre less its reach to the one holding its centre
  plus its reach, on both axes; a reach below 0 files it nowhere. With lists (each a team's: what that team's shots
  can hit), a unit goes into every list but its own team's; the world also files a single list of every unit, for
  shots of a team with no unit filed.
- Over the play area the cells are one block of runs, one for each cell and list, each its units in order. A cell off
  the area finds the units whose reach passes the area's edge and covers it. Whether a cell is on the block decides
  how its units are found, never which.
- `cell` is the cell a coordinate falls in.

## Shots in flight

`ShotStore` is `shots.js`'s store: each shot in flight has a row (`ShotRow`) of what changes every step (where it is,
its velocity, how long and how far it has flown, whether it is dead or hidden) and what the step reads of it (its id,
speed, reach, life, team, whether it homes, and its kind: a plain bolt flies straight from its row alone; any other
is general).

- `take` gives a new shot a row as `World.launch` makes it: a free row, the last freed first, else a new one after
  the last. A life of 0 or below, or not a number, is none (0).
- `release` ends its shot. Its row keeps the shot's last place and loses its team, and `next_step` frees it once 4
  steps have passed (`STEPS_BEFORE_REUSE`), so whatever still holds the shot for a moment reads its last place, not
  another's.
- `homing` counts the shots in flight that home.

The shot's other fields, as `World.launch` makes them (its type, target, owner, path and the rest), are `Shot`'s, in
The world: weapons and the shots they launch.

## Fighter decisions

`decide_squadron` is `fighterdecide.js`'s `decideSquad`: each step a squadron that is not dogfighting decides, for its
leader and then each wingman in order, where each flies, how fast, whether it may loop and what it fires at
(`Decision`). The world gives it the squadron (`Squadron`) and its fighters (`Fighter`) as they are, and how far a
squadron on a route may stray (`SideErrors`: the game's FormationMinimumSideError and FormationMaximumSideError, 0.1
and 30 where it has none).

- Attacking a live target, a squadron closing on it flies at its aim, out of formation. Otherwise its leader runs in
  at the aim or goes on as it heads, and its wingmen keep their slots at the aim's height, and their slots' rise where
  the formation is stacked.
- Moving, the leader flies at the squadron's cruising speed times its order's pace, to its goal or along its route.
  Off the route by more than the least stray, it steers back, and slows where it could not brake onto it in time.
- Idle, the leader circles the point the squadron keeps about (its own place where it has none) at its least speed,
  on the tightest circle it can turn, and from far off heads back to it. Its wingmen fly ahead of it, three quarters
  out in their slots. An idle squadron with no target may not loop.
- In formation, a wingman flies ahead of its slot at the speed its leader set, faster to catch up and slower to drop
  back once its formation is out by more than it may be, and may turn harder than its type in proportion.
- A player flying the squadron sets its turn and throttle and whether it fires. Otherwise a fighter firing on no
  target fires on its squadron's, if that is alive; under orders to idle, only a fighter that fires while idle.
- A fighter with a least speed never wants less. Hit, it wants that, or half its top speed where it guards a target
  and that is less.

## Fighter flight

`move_fighter` is `fighterflight.js`'s `moveFighter`: each step a fighter that asked to move on a course (`Course`, as
`FighterMoves.request` takes it) looks ahead, then flies (`Flight`). `fly_toward` is its `flyRow` alone, as
`FighterMoves.flyOne` flies a fighter with no look.

- The look runs along the way it heads, as far as it turns in two seconds, twice that for a leader. It takes the
  obstacles the world filed in its map cell (`ProbeGrid`, cells 1,024 units square) in the order filed, but itself
  and any whose box on the map it is more than a step off. Each is looked at by its model's COLLISIONBOX, or else
  its collision mesh. The first ahead is avoided; one whose box it is already inside ends the look.
- Avoiding, it steers straight away from the obstacle's centre, at the speed it wants once hit, then goes on as it
  heads for half a second.
- Where its goal is more than 170 degrees round, a fighter with lift that may loop loops over: up where the goal's
  climb is above its pitch, else down, rolling level, until the goal is within a quarter turn. Past the vertical it
  comes out turned round and rolled over.
- Otherwise, with a spin time (Space Battlefront) its turn builds over it, held to what still stops on the bearing,
  and it banks as it turns. Without, it banks toward the turn, and turns once rolled that way or all but level, the
  short way round once the roll it must undo is reckoned.
- Its speed goes toward the one it wants by its thrust, or its own acceleration where it has none, times its turn
  factor. With lift it climbs toward the goal's height, easing as it nears, by at most its lift; without, its height
  eases to the goal's. Its goal and its place are kept within the map.

## Abilities

`abilities` is `abilities.js`'s `parseAbilities`: a type's abilities (`Ability`), from the Unit_Ability elements of
its Unit_Abilities_Data, or its parent's where it has none, one of each kind, the first written. `automatic_abilities`
is its `autoSpecials`: the laser defences a type runs of itself.

- An ability's kind is its Type in capitals. It is kept where it multiplies a modifier, is aimed at a point or a unit,
  acts on its owner, or sets off a projectile; any other is passed over. Each Mod_Multiplier names a modifier and its
  number, split at a comma; one named twice keeps its first place and its later number, and one not finite is none.
- Its spec is the element of the type's Abilities, its own or a parent's on up, whose Name is its
  GUI_Activated_Ability_Name, trimmed and in any case. Some kinds take their duration and reach from it, and it can
  make the ability one to buy on the black market.
- A kind aimed at nothing with no handler of its own sets off its Spawned_Object_Type on its owner, where that is a
  projectile; of the kinds that act on their owner, HARMONIC_BOMB alone does.
- It lasts its Expiration_Seconds, but where its kind says other: BLAST its spec's Charge_Up_Seconds and 3 more,
  LASER_DEFENSE and LEECH_SHIELDS their spec's own (30 and 25 where none), TRACTOR_BEAM 20, FULL_SALVO 7 and
  SELF_DESTRUCT 3.5 where it gives none, CORRUPT_SYSTEMS, LUCKY_SHOT and DEPLOY_SQUAD none, and SUPER_LASER its
  spec's Fire_Frame in seconds and its own (2 where none).
- Its reach is its spec's Activation_Max_Range, else its Effective_Radius, else 700 for ION_CANNON_SHOT and
  BUZZ_DROIDS, else for LUCKY_SHOT nine tenths of how far its Projectile_Types_Override flies (1,800 where none).
- One that multiplies a modifier for no time, aimed at nothing and setting nothing off, is switched on and off, as
  are HUNT, SPOILER_LOCK, INTERDICT, LURE, MISSILE_SHIELD and SWAP_WEAPONS.
- A Mod_Flag of ALLOW_TARGET_DIMINISHING_FIREPOWER, with or without _FLAG, not set yes, true or 1, turns diminishing
  firepower off for what it hits.
- An automatic laser defence is a Laser_Defense_Ability in a global, combat, space or skirmish automatic style, not
  switched off at the start, and not named by a Unit_Ability's GUI_Activated_Ability_Name; as the reference has it,
  a Unit_Ability naming none passes over every one with no Name. It lasts its Defense_Duration_In_Secs (30 where
  none), and is always on.

## The world: sides and units

`World` is `sim.js`'s `World`, so far its sides and its units. It counts what it makes from 1 (`nextId`), draws from
its own seeded stream ([[Game]]), and holds its rule mode, whether it is a skirmish or a campaign, and the names it
deals ([[Game]]), where the reference keeps these for the page.

- **Sides.** A `Team` is numbered by its place; a `Player` joins a team and takes its faction. The neutral side is a
  player numbered -1 on a team of its own, of the database's neutral faction. A player's tech level is what their
  campaign gives, else their team's main station's Base_Level while it lives, else 1, and 1 more for each upgrade
  their team holds that raises it (`techLevel`).
- **Making a unit** (`spawn`, the `Unit` constructor and `setup`): what it is (fighter, mobile, pad, station,
  structure), its layers, speeds and turns (times 30 steps and the space speed multiplier), armour, hull and shields,
  energy where powered, reach, population and size class, as its type gives them. Then its hardpoints (`Hardpoint`),
  each drawing its first wait to fire, each with the first of its collision mesh as its route; then, where its type
  names projectiles and no hardpoint fires, its own weapons, each drawing its first wait in whole steps, the one in use
  the first swap ability's that is on and not held back. Then its income, its heals, whether it modifies its side's
  income, and for a player's unit what it builds and the units it keeps at its player's tech level; its capture point;
  its abilities' states, firing by themselves for a bot, or for a human where they or the battle say; and its
  player's adjustment to health and shields. It draws its scan timer first, then its hardpoints', then its weapons'.
- A station made for a team whose main station is gone or dead takes its place. Each making counts population again
  (`recountPop`): a player's limit is the setup's fixed one where above 0, else their faction's where above 0, else
  the room their units give (a station's to every player of its team); outside a campaign the reinforcements waiting
  count too.
- **Setting up** (`set_up`, `spacebattleworker.js`'s `setUp`): the teams, then the players with what the setup gives
  them, then each object the map places for its owner (one of an unknown type or owner left out), then each team's
  main station by the map object the setup names, whosever it is.

Squadrons and companies are made as The world: squadrons and what units keep says. A unit's model's shape (its radius,
hit and collision shapes, hardpoints' and muzzles' places) comes with the slice that first reads it; until then it is as
the reference makes a unit without a model. The bonus sources a type offers and takes came with bonuses and the income
modifiers' effects with a unit's turn; map markers and saved battles come with their slices; the map's fields are in The
world: fields; units jumping in are in The world: hyperspace and reinforcing, and a campaign's tactical superweapons in
The world: tactical superweapons.

## The world: damage and kills

`damage` is `sim.js`'s `damage` and `applyDamage`, `kill` its `kill`, with `removeUnit`, `collectBounty`,
`respawnLater` and `checkVictory`, and `respawn_due` its `respawnDue`. A `Hit` says what a hit is: its damage type,
the hardpoint struck, the player whose fire it is, the unit that fired it and its projectile, whether it may strike the
shields and the hull, and whether a script deals it.

- **What a hit is worth.** A dead unit, one out of the battle (`limbo`) and an invulnerable one that no script hits
  take nothing. A normal hit from a unit whose hits diminish is worth what Diminishing_Firepower gives for the seconds
  since the target's last such hit ([[Tactical]]), a shot from a unit since let go as its hits did when it went; then
  the target's damage taken and defense scale it. A projectile's
  combat mod is set on the target ([[Tactical]], its projectile mods) and its bonuses worked out again
  (`applyBonuses`), and the attacker's damage adjustment scales a hit on another player's unit. A hit worth 0 or less
  ends there.
- **What it leaves.** The rate the unit is losing health, fading by e^(-t/2); who hurt it, where the unit that fired
  lives, fading by e^(-t/6), all forgotten once more than 12 are kept; when the step next fades them, every 150 steps
  at a phase by the unit's number; and when it was hit. A team with a human player hears that its station is under
  attack, once in 30 seconds.
- **Shields** take it first where it may strike them, by its damage type against their armour (Damage_To_Armor_Mod).
  Emptied, they are down for Depleted_Shield_Disable_Time (5 seconds); a hit while they are down holds them down
  Depleted_Shield_Damage_Increment longer (0.25 seconds, in whole steps), to that time at most. What passes them goes
  on as it was before their armour.
- **Energy.** A projectile with Projectile_Does_Energy_Damage drains a powered unit's energy next.
- **The hull** takes the rest, by its damage type against the hull's armour, or the hardpoint struck does where the
  first of its collision mesh can fall. A unit dies at 0 health, or with the last of its hardpoints that can fall
  where its type says it falls with them. A hardpoint falling (`destroyHardpoint`) takes the shields down with the
  last shield generator, and a station's level with its share of its hardpoints (`stationLevel`).
- **A kill.** A unit that cannot die keeps 1 health at least. Otherwise it is dead, its map object gone and kept to
  come back after Tactical_Respawn_Time_In_Secs, a capture point the neutral side's. Its survivors are made around it
  ([[Tactical]], `survivorPicks`), each at an angle drawn, its hit radius (or 20) and 20 more away; its hardpoints
  die; its wreck's type is drawn from its Death_Clone pairs for normal damage, and a wreck that spins away draws
  whether it does. Its owner's loss and its killer's kill are counted, the bounties it earns are paid ([[Tactical]],
  bounties) times each player's credit adjustment, within their credit cap, and outside a campaign a team whose main
  station falls is beaten, the one left standing winning (`checkVictory`). Then population is counted again.
- **Coming back** (`respawnDue`): each map object whose time has come is made again where it stood, its owner's, or the
  neutral side's where its owner's team is beaten, and takes its place among the map's objects.

What the reference tells its page (`onEvent`) the world keeps as `Event`s, in order: a base attacked, a station's
level lost, a unit killed and died, a team beaten and the battle won.

A unit's cover while it jumps and the defense a reinforcement lacks as it arrives are in The world: hyperspace and
reinforcing. A pad's part in a kill is in The world: building, and an ion storm's hold on shields in The world: fields.
Its cover while it retreats and Space Battlefront's hook on hits come with their slices. The hull's share against its
hardpoints (`pullPools`) and the fading of who hurt a unit (`decayAttackers`) came with a unit's turn. Hits' and kills'
effects, sounds, alarms and voices, a shield's flash and where it was struck, the radar's mark, the parts a model shows
damaged, the wreck and the music's sense of battle are the client's.

Claude's calls, for the owner to change:

- A unit whose centre or reach is not a number is filed nowhere. The reference counts it nowhere, then files it in
  the cell (0, 0) over the place of the next unit filed there, which is then not found.
- A unit reaching past the area is found off it by its reach, where the reference files it in each cell off the area
  its reach touches, by a key that two far cells can share (`x * 65536 + y`), so that a unit is found in a cell it
  does not touch; for a reach without end, or far past the area, filing never ends.
- The block holds at most 4,194,304 runs, and a unit at most 16,384 places in it; past those, units are kept by their
  reach alone, and found the same, more slowly. The reference makes a block over any area, and fails where it cannot.
- A list the grid was not built with finds nothing, where the reference reads another cell's run.
- Cells are whole numbers held in 64-bit floating point, as the reference reckons them, where it stores a unit's in
  32-bit integers that wrap.
- A shot's row is a record of plain fields, where the reference keeps columns of numbers for speed and gives the shot
  properties that read them.
- A shot ends once: ending it again, or ending a row not in use, does nothing. In the reference each end frees the row
  again, and two shots are then given it.
- A row's team is whatever the room names teams by.
- A squadron and its fighters, and a fighter in flight and its obstacles, are records, where the reference packs
  them into columns of numbers to share with its job threads; a room has none.
- An ability's icon, sounds and owner particle, and its name and description (`abilitytext.js`), are the client's,
  read from the element and spec the ability keeps: a room runs rules alone ([[Architecture]], Cost per tick).
- The probe grid keys a cell by both its coordinates, where the reference keys it `x * 65536 + y`, so that cells
  65,536 apart share a key; the two agree for cells within 33 million units of 0. A cell not finite holds nothing:
  the reference finds none, and filing one never ends.
- The world holds plain data: a unit holds its type by its place among the database's types, and what reads its type
  is given the database. Units are found by their number, players by theirs and teams by theirs.
- Two players of one number are refused: the reference adds both but finds only the first by it, so the second's units
  would be the first's.
- Making a unit for a player the world lacks makes nothing, where the reference would make one owned by nobody; its
  setup never asks for one.
- A setup naming a faction the database lacks for a player, or a database with no neutral faction, is refused, where
  the reference fails.
- The black market's say is the world's: for each faction, the abilities it still holds back, worked out by the
  campaign, none outside one. The reference asks its page-wide list of items and what the faction bought.
- A player's colour is the client's, as are a heal's look and sound and an income stream's source.
- Fighters and bombers are made at their size (`craftScale` 1); the world keeps the scale for Space Battlefront.
- A unit's pitch and its spawn delay start as 0 and none, where the reference leaves them unset and reads unset as 0;
  a player's population room starts at 0, where the reference leaves it unset until counted, as it never counts the
  neutral side's.
- A hit names the hardpoint struck by its unit's number and its place on it, and its attacker by player number, where
  the reference passes the objects. The unit the reference last saw attack a unit (`lastAttacker`) and the time of
  the last hit by a player (`lastCombat`) are not kept: nothing reads them.
- The keys of the mods projectiles put on are counted by each world, where the reference counts them across every
  battle on the page; only their order is read, which is the same.
- A unit never hit diminishingly has no time of its last such hit, where the reference keeps -1; both read it as long
  ago.
- A bonus's key is a record of its holder, type, ability and source, where the reference joins them in text; two keys
  are the same where the reference's texts are. A holder lists each unit it gave to once, where the reference may list
  one again; it takes a bonus from each once either way. A group is found among the world's holders by its type and
  owner, where the reference keeps a second map of them.

## The world: bonuses

`bonuses` is `sim.js`'s `bonusSource`, `takeBonuses`, `giveBonus`, `refreshBonuses` and `tickBonuses`. A type's
sources of bonuses are its combat bonus abilities and the battlefield modifiers that widen sight ([[Tactical]],
`bonusSourceDefs`); a holder of them gives their combat modifiers to the units they fit while it lives, each under a
key that names the holder, the type, the ability and the source.

- **Holders.** A unit made (`spawn`) holds its type's sources, then takes what every live holder gives. Units of one
  type and owner hold them together, as a group: the first makes it and gives to every live unit, and once a second
  joins, the first takes the group's bonuses too. A holder that is not a group, held by one unit or by none (an
  upgrade's, `applyUpgrade`, which gives to a variant of a type it names), gives to every live unit as it begins. A
  holder whose unit carries it for a type it came with (a company's) gives to that unit too.
- **Giving** (`giveBonus`), to a live unit, each source where: a lone host is not given its own kind's bonus, nor a
  unit its own holder's, unless the ability applies to itself (Apply_Special_Ability_To_Self_On_Creation, and every
  battlefield modifier); the battle's story powers or its Initially_Enabled switch it on; it fits the unit's type
  (`bonusTypeFits`, an upgrade's by the type's parent too) and side (`bonusOwnerFits`). A unit whose modifiers changed
  is counted among those given to and works its bonuses out again (`applyBonuses`).
- **Story powers** (`refreshBonuses`): a type's holders take their bonuses back from the units they gave to, then,
  while they live, give to every live unit again. A holder held by no unit keeps no list of them, so takes nothing back.
- **The step's turn** (`tickBonuses`): a group forgets its dead hosts; a lone host left gives back its own kind's
  bonuses that do not apply to themselves; a group with none left, and a holder whose unit died, take their bonuses back
  and go. Until then a dead group still gives to a unit made.

The bonuses a squadron's fighters hold and take and a company's carried by the unit it makes (`carryBonuses`) came with
squadrons, and the upgrade bought that offers its own (`applyUpgrade`) with a unit's turn; a reinforcement's as it
arrives (`bonusArrival`) is in The world: hyperspace and reinforcing, and a saved battle's carried bonuses (`carry`,
`carriedBy`) with saves.

## The world: a unit's turn

`update_units` is `sim.js`'s `updateSome` and `update_unit` its `updateUnit`, short of moving and firing, with
`decayAttackers`, `pullPools`, `updateHeal`, `updateCapture`, `applyUpgrade` and the end of projectiles' mods in
`updateEnd` (`expire_projectile_mods`). Each live unit takes its turn in order, who hurt it fading first where due.

- **Energy and shields.** Energy refills by its refill times the unit's regen mod every EnergyRechargeIntervalInSecs
  (5 seconds) times its interval mod, at least 0.05, held between 0 and its cap. Shields count down the time they are
  held down, and recharge every ShieldRechargeIntervalInSecs (3, at least 0.05) times their interval mod, by their rate
  times that base, their regen mod and the share of their shield generators standing, held between 0 and their limit,
  and while held down to Depleted_Shield_Regen_Cap (0.25) at most. A powered unit pays EnergyToShieldExchangeRate (5)
  energy for each point gained, and gains none where it cannot pay.
- **Hull and hardpoints** (`pullPools`), for a unit with hardpoints that can fall: a hull that dies with them is held
  to their share of their health and Hull_Vs_Hard_Points_Health_Constraint (0.2) more; standing hardpoints above the
  hull's share and as much give up the excess, each by its share of their limit, and fall where none is left.
- **Heals**, a player's unit's (`updateHeal`), each once its interval has passed. One without reach mends the unit
  itself where hurt; one with reach, the hurt units of its team within it on the plane, but itself and structures, that
  its types and categories allow (`ALL` any, `HERO` a hero's in space too): each of them, or the one with the least
  standing, the first of equals, which the room is told of. Mending puts back a share of the limit and an amount,
  within 0 and the limit, on the weakest standing hardpoint that can fall, else on the hull. How much a unit has
  standing (`healShare`) and its share of its health (`healthFrac`) are its hardpoints' where it dies with them.
- **Income**, a player's unit's, but none in a campaign where it pays only in a skirmish. Its value is multiplied by
  its team's upgrades' income modifiers (`applyUpgrade`) that name its type among their sources, or name none, and
  added to by them; those of a stacking category count by the largest. Its team's live units' own modifiers whose
  source is its type and that give now (on at the start or by a hardpoint that enables them, reversed where they say)
  join the categories, their owner's alone unless they reach all allies, and stretch its interval by the largest of each
  category. Each turn it pays each player of its team its rate times the turn, by their credit adjustment and within
  their limit, counted as earned.
- **Capture points** (`updateCapture`). A point's holder is the player holding a build pad, else its own player unless
  neutral; a held point waits Space_Capture_Allowed_Countdown_Seconds (30) into the battle. A pad with something
  standing on it is not taken. The units that count stand within its reach in three dimensions: live, not pads, not
  neutral, of a faction its Affiliation names where it names any, and of a type that Influences_Capture_Point. A held
  point is kept while only its holder's team stands, and a capture point, as against a pad, while none stands either;
  one not held goes to the one team that stands, to its first player found. Progress towards where it goes builds by the
  turn and falls back while it stays; once at its time a pad changes holder, and a capture point owner, with its build
  list, its build queues emptied, and the room is told it was captured or lost.
- **Fly-bys and scans.** A unit that flies by with a sound draws when it may next be heard
  (`SFXEvent_Ambient_Moving_Min_Delay_Seconds` to Max), and draws again each time that comes; a player's armed unit
  counts down to its next scan, as does one in a squadron, and draws the wait after (0.4 seconds, 1.2 for a fighter,
  and up to 0.2 more), then scans where it is no fighter (The world: sight and the scan).
- **What it keeps** (`updateGarrison`), but a skirmish's station's: The world: squadrons and what units keep.
- **Fading** (`decayAttackers`): each record of who hurt a unit falls by AI_SpaceThreatDecayStep (0.05) of its health
  and shields, those left with none forgotten; the next fading is 5 seconds on while any is left.
- **Projectiles' mods** whose time is up come off, each unit losing what its projectile gave and working its bonuses
  out again where that changed them; those on dead units go unseen ([[Tactical]], its projectile mods).

A player's upgrade (`applyUpgrade`) is held by their team by name, but one that raises a station (The world: building);
it offers its bonus sources as an alias (The world: bonuses), and gives the team its income modifiers and bounties
([[Tactical]], bounties).

A unit's turn starts with its abilities and statuses (The world: abilities in play); while ions stun it its shields hold
(The world: shots in flight and blasts). Then a building rising on a pad counts down, and does nothing more, and a
builder's queues count down (The world: building). Its shields note an ion storm as they come due, and after its
garrison's turn it takes its turn among the fields (The world: fields). A swarm takes its own turn after its abilities'
(The world: swarms). A unit retreating comes with its slice, and the turn passes over it. A unit jumping in takes its jump's turn in its place (The world: hyperspace and
reinforcing). A capture point looks through the unit grid (The world: sight and the scan). A heal's look and sound, the
shields' flash and bar, an income's floating text, a capture's and a pad's sounds and a fly-by's sound are the client's.

## The world: abilities in play

`use_ability` is `abilities.js`'s `useAbility`; a unit with abilities or statuses starts its turn with its
`tickAbilities` (`tick_abilities`); `add_status` is its `addStatus` and `Unit::refresh_mods` its `refreshMods`.

- **Using one.** It is found by its kind among the unit's ("No such ability"). To start, it may not be held back from
  the unit's faction by a campaign's black market ("Must be bought on the Black Market") nor switched off by a story for
  the faction's units of its type ("Not available"), nor held by a nebula ("Abilities do not work inside a nebula", and
  once out of it "Abilities are still recovering from the nebula"). One in play that runs for a time or is switched,
  used with no new target, is left as it is; a defence is refused while an ion storm holds the shields ("Shields do not
  work inside an ion storm", after an ion stun's refusal); an interdiction needs its gravity well ("The gravity well is
  destroyed"); one recharging waits ("Recharging (8s)", its seconds rounded up as JavaScript writes them). One aimed at
  a unit needs a live enemy ("Select an enemy target") its spec allows: never a type it excludes; else any where it
  names no category, `ALL` or the unit's type, or one of a category it names ("Cannot be used on that target"); and in
  its reach, their hit radii added ("Out of range"). One aimed at a point needs one, a unit standing for its place
  ("Select a location"), in its reach: a barrage's its owner's longest and 15% more, a reveal's none. Then one in play
  that runs for a time takes the new target, keeping how long it has run; else it starts, or stops, where not already so
  ("Not ready").
- **Starting.** One that runs for a time or is switched comes into play for its duration; any other recharges at once,
  its Recharge_Seconds by its owner's recharge modifier, none below 0. Interdicting tells the room; one aimed at
  something ends the unit's stealth; a swap turns to the other weapon. A reveal shows its point to the team for 15
  seconds, out to its Spawned_Object_Type's Space_FOW_Reveal_Range (1,000). A weakening puts WEAKEN from the team on
  each live enemy within its object's radius (300) of the point, their hit radii added, for its duration (15), the
  damage they take raised and deal cut by its percents (none and a fifth). A focus of fire marks its target with
  CONCENTRATE from the team for its Expiration_Seconds (15), the damage it takes raised by its spec's percent (a half),
  and recharges. A corruption puts CORRUPT from the unit on its target for its spec's seconds (12), draining its shields
  (60 a second) and cutting the damage it deals to 0.6. Buzz droids put BUZZ from the unit on the nearest enemy a shot
  can hit, out of hyperspace, within 200 of the point, for 20 seconds: 12 damage a second past the shields, as its
  player's, with sparks; where their spec names a type, they make a swarm of it at the point instead (The world:
  swarms). A beam's owner is set on its target.
- **Statuses.** One takes the place of the same kind from the same source, and lasts its duration from now; none goes
  on a dead unit. Each turn, the last first, one ends when its time is up or the unit that put it on is dead; else it
  drains the shields and deals its damage, and its sparks fly six times a second on average, each drawing twice more.
- **In play.** One waiting starts: an automatic one comes into play, any other is used, its answer going nowhere. One
  not in play recharges by the turn. One in play counts its time and acts by its kind. A blast fires once charged
  (Charge_Up_Seconds, 5), readying the unit's guns. A tractor beam holds its live target while in its reach and 15%
  more, slowing it by Target_Speed_Decrease_Percent (three quarters), and ends once not. A shield leech takes its
  target's shields by Shield_Damage_Per_Second (100), up to its owner's limit, while in its reach and 10% more. A laser
  defence counts to its next shot (Recharge_Time_In_Secs, 0.5); a lure counts. A jammer marks the moving enemies within
  its Effective_Radius, in three dimensions, as jammed now; an interdiction stands where its unit is for the step. Then
  one that runs for a time, but an automatic one and a super laser, counts down and ends; a self-destruction kills its
  unit instead.
- **What they scale** (`refreshMods`): each ability in play's multipliers, a fire rate dividing the weapons' delay (by
  0.1 at least), one that holds the unit still stopping it, one that turns diminishing off doing so, and a fired blast
  multiplying the damage it deals (Damage_Multiplier, 5); then each status's speed, damage taken and dealt, weapons'
  delay and shields' recharge. A stealth in play cloaks the unit.
- **Ended by others.** Shields falling to none switch a shield boost off; the last engine falling, boosts and S-foils;
  a gravity well falling, the interdiction. A projectile that drains power and disables engines stops them
  (ENGINES_OFF) for its Projectile_Disable_Engines_Duration.

What abilities fire and set off is in The world: shots in flight and blasts; an energy weapon's and a super laser's fire
come with models; the swarms buzz droids make are in The world: swarms. A squadron's fighters using one
together, a lure's pull and deploying are in The world: squadrons and what units keep. Closing on a target out of reach
(`approach`), checked as each step begins (`checkPending`), clearing the interdictors (`updateBegin`) and the abilities
units use by themselves (`aiUseAbilities`'s automatic part) are in The world: the step. A nebula's hold on abilities and
an ion storm's on shields are in The world: fields; a unit in a jump, whose abilities wait, is in The world: hyperspace
and reinforcing; with scripts, telling them an ability ended; and with the AI, the rest of its use of them. Beams,
flashes, particles and sounds are the client's.

Claude's calls, for the owner to change:

- A corruption whose type gives it no spec, which the reference fails on, lasts 12 seconds and drains 60 a second,
  the numbers it reads where a spec lacks them.
- A unit's abilities are read from its type each time they act, as the unit keeps their states but not them; reading
  them once for each type can come with the work on speed.
- The comparison takes turns and uses abilities only in the three cases in five whose abilities are all of kinds ported;
  the others hold the kinds whose play comes with models (an energy weapon and a super laser). Where units play
  abilities, one in ten is drawn to replenish wingmen, its recharge half a second to two, and among the steps a live
  fighter is killed, so that squadrons bring members back within a case. No self-destruction in its databases is on by
  default, as a type whose survivors are its own kind would multiply without end, in the reference as in the port.

## The world: sight and the scan

`begin_turns` is what `sim.js`'s `updateBegin` does to file the world for the units' turns (The world: the step);
`update_sight` is its `updateVisibility` short of what the page is shown, `fired_on` its `firedOn`, `scan` its
`scan` and `holdScan`, and `ScanAhead` the lists `scanjobs.js`'s `ScanAhead` gathers.

- **The unit grid.** As a step begins its live units are filed by the cell their centres fall in (`UNIT_CELL`, 1,024
  across), a unit whose cell is not a number nowhere; those made since are looked at one by one, after those filed, and
  where none is filed yet every unit is. Each lookup reaches 200 beyond what it asks (`UNIT_PAD`), as a unit may have
  moved since. `near` lists the units filed in the cells within a reach of a point, in their order, the dead too.
  `nearest_unit` finds the live unit nearest a point on the plane that passes a test, ring by ring about the point's
  cell, stopping only as a ring starts, of equals the first; `units_around` those that pass whose hit circles could
  reach within either of two reaches, the widest hit radius filed added. `seek_target` finds what a homing shot seeks:
  the nearest enemy within its scan in three dimensions, live, a target, of a player, not of the shot's team and not
  jammed (for Sensor_Jamming_Time, half a second), of equals the first. A capture point looks through `near`.
- **The scan's lists.** As the step begins, each unit due to scan in it (live, of a player, armed, no fighter, its
  scan's timer running out) has gathered for it the units filed then that are of a player, targets, of another team
  and seen by its team, within its longest reach and 250 more on the plane, in their order: none past 32,768 units, and
  at most 32,768 lists. Those no scan read are dropped as the step ends.
- **The scan**, on a player's armed unit's turn, but a fighter's. A unit of a team held calm (`holdScan`) lists no
  enemies and targets only what it is ordered to attack, where that lives and is no friend: of a player on its team.
  Any other lists the enemies gathered for it, those since dead left out; or else those filed near it that are live,
  of a player, of another team, targets, in the battle, open to fire and seen by its team, within its reach and 250
  more; then those made since. It targets what it is ordered to attack, where that lives and is no friend; else
  nothing, where it may not open fire; else its target, if still live, a target, seen by its team and within its reach
  to its edge, where its rank in the unit's priority set is 1, as every target's is without a set, or it would fall
  within the type's Targeting_Stickiness_Time_Threshold: its health to take (its hull's, or its destroyable
  hardpoints' standing where they carry its health) and shields, over the damage it is taking (what it took when last
  hit, fading by e every 2 seconds). Else, until it may pick again, the target it has; else it picks, and may pick
  again a second on and up to half more: of the enemies listed within its reach (Targeting_Max_Attack_Distance, or its
  longest) to their edge and not excluded by its set, first those low on health (Health_Low_Percent_Threshold, a
  third), then the higher ranked, then the nearer, of equals the first.
- **Sight** (`updateVisibility`), every quarter second as the step ends (`fogTimer`). Without fog every team sees every
  live unit, and the neutral side's are always seen. Otherwise a player's live unit is seen by its own team; unless
  cloaked, by the teams the fog is lifted for (`fogLifted`), those whose revealed places it stands within and those
  its firing showed it to while it stays within the cells shown; and by a team with a unit whose sight reaches it: that
  unit's reveal range and its own hit radius, or 160 where it is cloaked. A team that saw it, not cloaked, keeps it
  while it stays in the fog cell it was last seen in (DesiredSpaceFOWCellSize, 100) for SpaceFOWRegrowTime (6
  seconds), and a structure stays seen by every team that has seen it.
- **Firing shows a unit** (`firedOn`): under fog, to the team of the player's unit it fires on, unless its own, about
  the fog cell it stands in out to its size in cells, for the regrow time.

A unit that shows itself firing (REVEAL, `revealsFiring`) does so as it launches each shot, through `fired_on`. With
squadrons' flight come fighters' neighbour scans
(`scanjobs.js`'s grids and job threads); with scripts, holding a unit from
opening fire (`noOpportunity`); with the sandbox, holding a team calm (`calmTeams`); and with the model's shape, the
size a unit firing is shown by, its model's radius by its scale: until then 10, the reference's for a unit with no
model. What each player is shown of what their team sees is the room's and the client's.

Claude's calls, for the owner to change:

- Sight is the space world's own and lives in `crates/space`, as `updateVisibility` reads only the world's units,
  teams and revealed places; what both battles share of fog, if anything, goes to `tactical` with land battles.
- The scan's lists are gathered in the step, as it begins, where the reference gathers them on its job threads: the
  same lists, as they are made from the units as they stood when filed.
- `bestTarget`, which nothing in the reference calls, is not ported.
- Sensor_Jamming_Time and the fog's cell and regrow time are read from the database each time, where the reference
  keeps them on the world once read: the same, as a battle's database does not change.

## The world: orders and ships' movement

`set_order` and `arrived` are a unit's `setOrder` and `arrived` in `sim.js`, and `update_ship` the world's
`updateShip`, with `updateHunt`, `guardSpot`, `attackFacing`, `facingOffset`, `sideFirepower`, `turnSlowdown` and
`bankIntoTurn`; `lead_point` is `orders.js`'s `leadPoint`. The world calls the path finder ([[Paths]]) as `sim.js`
does.

- **Orders.** A unit's order is to idle, move, attack-move, attack or guard, with what each may carry: a point, a
  target, a facing at the end, when to set off, a pace, a reach, a formation's place off its target and when it meets
  it, the fields it may pass through and how many ships it moves. A move's or attack move's point is held 100 within the
  map's edges, and a new order drops those queued unless they are kept. A move ends where the ship arrives: the next
  queued order takes its place, or else an idle order keeping the move's facing.
- **The path finder.** As the step begins, once the units are filed by cell, those in ships' way are filed for the path
  finder (`solid`): the live, but fighters, pads that are no station, fields and structures flown through (those neither
  mobile nor space obstacles), each with the extent it takes and a structure's obstacle offset, worked out the first
  time; and the path finder files them (`sync`). A ship asks it for the next point on its way to its goal (`next`), and
  a formation where its target will be (`trackOf`).
- **A ship's turn**, a player's mobile unit's but a fighter's, after its scan: first its hunt, then what its order has
  it do, then it steers. A move holds its speed until it sets off, then goes to its point; an attack move halts to face
  a target within 0.8 of its reach. An attack ends where its target is gone or a friend. In a formation it goes to its
  place off where the target will be when the formation meets it, holding until it sets off; otherwise it closes to its
  reach (as ordered, else 0.9 of its weapons' reach past the target's hit radius, no nearer than its least attack
  distance), chasing a target that moves half its weapons' reach. There it faces its target and has reached it while it
  stays between its least attack distance and its weapons' reach past the hit radius. A guard ends where the unit it
  guards is dead or gone from the battle, else keeps within 120 past the two's radii (60 for a radius of none), or 30 of
  a point, of its spot: where that unit moves and it is within reach, the unit's own point, followed at no more than
  twice its speed and 20 at least; else where it found that unit, found again once that unit is out of reach of it (half
  the type's longest attack distance, or its weapons' reach, or 800, and no more than Space_Guard_Range, 750). An idle
  ship keeps the place its order found it as its home: armed, no structure and with a target, it chases a target beyond
  0.8 of its reach and within its reach past the type's idle chase range of home (stretched where the target is after
  it) to within 0.7 of its reach, where its type stops for targets on a move; with no target and no goal, it goes home
  once it strays 150 from it. A guard at its spot, an attack move halted and an idle ship not chasing face their target
  only where the ship turns to targets by itself: it has no hardpoints, or Auto_Rotate_For_Space_Targeting says every
  ship does.
- **Steering.** Its speed is its type's, by its bonuses and mods, Engines_Disabled_Speed_Modifier with no engine
  standing and its order's pace. It steers by the path finder's next point, at that leg's speed; where it gives none, or
  one outside the map, straight for its goal, but where it gives none past the last point of a route onto a move's
  facing, the ship arrives once that point is behind it, else heads on along the facing. Short of its goal it turns at
  its rate, at full speed facing the goal, slower the further off, 0.3 of it a radian off; stopping to turn where it is
  near and 0.6 off, and braking so as to stop there. With no goal it turns where it stands, at its rate slowed by its
  layer (TurnInPlaceSlowdown, 2 for a corvette, 3 a frigate, 4 a capital ship), to face its target, once 10° off, or its
  idle order's facing. It speeds up at its acceleration and slows at half again, leans into its turns at no more than
  its rate of roll, and goes no further than the map's edges.
- **The hunt** (`updateHunt`), once a second while a unit's HUNT ability is on and it idles, guards or hunts: it attacks
  the nearest enemy its team sees, a structure counted twice as far, of equals the first, keeping a live target it
  hunts; else it searches a point drawn at random on the map, each coordinate times 0.85, moved clear of the fields
  that harm it (The world: fields), and another once it is within 400 of it or has come no 100 nearer in 5 seconds.
- **Facing to fire** (`attackFacing`): at its target, turned where its type's own AI does so (UNIT_AI) to bring its
  strongest broadside to bear: its type's AI combat power, shared among its weapon hardpoints by their projectiles' own,
  counted on each side a standing one's fire cone reaches, where it does hitpoint damage; a quarter turn to the side
  that carries most, to port where the two are as strong and that is the nearer turn. The firepower is worked out the
  first time it is asked.

What comes with later slices: a ship a player flies (`pilot`, from `hangar.js`) and one steered directly (`direct`); a
unit the story suspends, which stands still (`suspended`); orders refused while the Space Battlefront director or the
overlord holds a unit (`held`) or by the director's gate (`orderGate`); the Space Battlefront director's height and
turning (`altitude`, `turnWeight`); a retreat's pursuit, 1 until then; the hardpoint a player aims at, with commands;
squadrons' flight. The fields ships steer round and the points clear of them (`clearOf`) are The world: fields. The
moves, guards and stops the player and the AI give are The world: group orders, and their attacks The world: attacks and
forces. Until models, a hardpoint's fire is straight ahead (`fireYaw`, read from the model's bones; 0 headless), so a
ship faces its target; and a unit's extent for the path finder is taken from its type, without the model's box.

Claude's calls, for the owner to change:

- An order is numbered as it is given (from the world's count), where the reference tells orders apart by identity: an
  idle ship's home and the path finder's keeping a route found for the order a ship is still under compare the number.
- A ship's turn slowdown is read from the database each time, where the reference keeps it on the unit once read: the
  same, as a battle's database does not change.

## The world: weapons and the shots they launch

`update_weapons` and `update_turret` are the world's `updateWeapons` and `updateTurret` in `sim.js`, with
`hardpointTarget`, `aimHardpoint`, `orderHp`, `pickHardpoint`, `nearestHp`, `canBear`, `bearsFrom`, `arcOf`, `inArc`,
`restricted`, `placeOnUnit`, `canShoot` and `spendShot`; `launch`, `fire_hardpoint` and `fire_point` are its `launch`,
`fireHardpoint` and `firePoint`, with `leadOf`, `velocityOf`, `fixedScatter` and `shotDamage`. The ion cannon and lucky
shots of `abilities.js` launch through `launch`.

- **A unit's turn** (`updateSome`, `updateUnit`): as it begins, every unit but a fighter keeps where it was at its last
  two turns (`shiftHistory`), which shots lead by; after its movement, a unit of a player, a fighter aside, fires its
  hardpoints, then its own weapon where it has one. None fires while it is cloaked or holds its fire.
- **Arcs.** A hardpoint bears on a unit it is not kept from (its size class or one of its type's categories among
  Fire_Category_Restrictions) that is within its reach to the unit's edge and not within its least reach, with the
  unit, or a live hardpoint of it, in its arc: a turret's, as far as it turns either way; else half its cone across and
  half its height up, from the unit's pose, its pitch then its bank undone.
- **Targets.** A hardpoint fired only where a player sets it (Requires_Manual_Target_Assignment) fires at the unit set
  while that lives and it bears on it. Otherwise it fires at its unit's attack's target, where that is the unit's target
  and lives (a squadron attacked can hold a dead fighter first) and it bears on it; else, where the unit may open fire
  and the hardpoint may now, the unit it held while it still bears on it and ranks first or it is not yet time to look
  again; else, once each half second, the enemy its unit lists of the best rank, the nearest among them, within its
  reach to the enemy's edge, that it bears on. Whether it may now is as its rules say, while idle and while attacking
  (Allow_Opportunity_Fire_When_Idle, _When_Targeting), for a player's hardpoint and one that recharges beyond
  Hardpoint_Recharge_Cutoff_For_Opportunity_Fire (3 seconds); an AI's quicker one may whatever they say. An attack on a
  unit whose hardpoints carry its health aims at the hardpoint of it its priority set picks, of those that may fall: of
  the kinds it names first by its order, else the nearest on the plane; let go of past the hardpoint's reach and 40.
  Shots at such a unit otherwise aim at its nearest targetable one.
- **Volleys.** Between volleys a hardpoint recharges, between its least and most recharge, by its unit's weapon delay
  and its abilities' recharge delays, over its fire rate; finding no target, it looks again in a quarter to half a
  second. Its pulses fire a delay apart, by its abilities' delays: each at its target while that lives and it bears on
  it, else at another it would pick now; one that fires at neither waits for the next turn. A volley over lets go of
  the target a player set.
- **A unit's own weapon** fires at its target while that is within its reach to its edge, else, where it may open fire,
  at the nearest enemy it lists so, and aims there. Recharged, with a target and the energy for a shot, it fires its
  pulses a delay apart, each paying its energy where launched; a pulse that finds the energy short waits.
- **Launching.** A shot is aimed at the hardpoint given, else, where the target's hardpoints carry its health, the one
  the shooter's priority set picks. It leads its target where they would meet within the projectile's flight and the
  target's size: round the circle of the target's last two places where it has them, else straight on as it moves; one
  that must stay in its hardpoint's arc is not fired where its aim falls out of it. It strays as its gun's inaccuracy
  for the target's categories says, scaled by its distance over the shooter's reach, or as the shooter's fixed scatter
  says, where its category strays (all but missiles, bombs, static and cluster bombs and light sabers). A bomb sets off
  along its shooter's heading, and one fired ahead along that way, straying none. It flies its range, else its
  projectile's, past the target's size and the height between them; its damage is the hardpoint's, else the
  projectile's, else its blast's, by the shooter's damage bonus and mods and the multiplier given. A missile homes on a
  point off its target's centre, held in the target's own frame; a rocket flies its path. A unit that shows itself
  firing is shown to its target's team.

What comes with later slices: with models, where hardpoints sit, their fire bones, turrets that turn and units' muzzles
(until then a hardpoint sits and fires at its unit's centre, and a unit's own weapon from half its height up);
gunners, pilots, direct control and a captained ship firing over its deck; the priority sets
the AI's plans give; and the squadron leader that alone fires a squadron's lucky shot. What only draws or sounds a shot,
and hiding it under a viewer's fog, are the client's.

Claude's calls, for the owner to change:

- Shots are numbered from 1 in each world, where the reference counts on across every world it runs; the comparison
  compares them from the first of each case.
- A fighter's place before last is held as not a number until fighters' moves shift it, where the reference leaves it
  unset: shots lead by it alike.
- The ion options a launch may take are not ported: no launch in space sets them.

## The world: shots in flight and blasts

`update_projectiles` is `sim.js`'s `updateProjectiles`, with `shotFliesOn` and `shotEnded`; `make_hit_grid`,
`shot_strike` and `shot_struck` are its `makeHitGrid` (with `fileEveryHitter` and `fileHitters`), `shotStrike` and
`shotStruck`; `area_damage` is its `areaDamage`, with `blastSurface`, `blastTier` and `blastHit`; `detonate`,
`instant_heal`, `restore` (`mend`), `delay` (`delayed`), `ion_hit`, `ion_stun` and `launch_point` (`launchPoint`) are
its own. A barrage, cluster bombs, the projectiles abilities set off, a laser defence's shots and a self-destruction's
blast are `abilities.js`'s.

- **The step.** As a step ends the shots in flight fly, in the order fired (`update_end`); as the next begins, what
  waits and is due happens, in the order set (`begin_turns`). A shot a defence shot down leaves at once.
- **What shots strike.** The live targets projectiles collide with (Collidable_By_Projectile_Living), of a player or of
  the map's and coming back once destroyed, are filed by cell (256 across) as the step's shots set off: with one to
  seven teams among them, once for each team, as what its shots may strike; with more, or for a shot of a team with
  none filed, once whole. A shot looks in the cells its step passes, at those within their reach and its step of where
  it ends, and strikes the first it meets along its step, live and not of its team, of equals the first filed.
- **Flying.** A plain bolt flies straight. A shot waiting counts down. One fired at a point goes off there once within
  its step and 4 of it, flying straight till then and striking nothing; past its reach it ends. A homing shot whose
  target is dead looks for another within its scan (`seek_target`), and turns, by its turn a second, toward its target
  where that is not jammed (at the hardpoint it was aimed at while that stands, off its centre in its frame where aimed
  off on every axis), or straight away from the first enemy whose missile shield it is within: the radius of its first
  jammer where on, else of its first missile shield where on, else its type's passive one. A rocket flies its path; a
  bomb falls, faster each second by its fall rate; any other flies straight.
- **Striking.** A shot that strikes a unit hits it where its step met it, as its owner's, with its damage, at the
  hardpoint it was aimed at where the unit is its target; stuns with ions where its projectile does so on detonation;
  and blasts what is about that point but the unit, or but the hardpoint struck where the unit's hardpoints can fall.
  It ends.
- **Ending.** A shot ends once it has flown its reach, or, with none, lived its life; one of the default category that
  explodes on reaching its target's radius, once as far from where it set off as the point it was aimed at. One that
  ends having hit nothing sets off its blast where it is. Each that ends, but at a point, leaves its projectile's
  survivors for its owner where it is, facing the way it flew.
- **Blasts.** A blast hits each live target projectiles collide with whose edge it reaches on the plane, of a player
  not on its owner's team; or, where its projectile names a faction immune to it, of any other faction. Where its
  projectile's blast falls off, each takes the share of its tier (5 tiers where none) by its distance from the edge;
  where its damage comes late (Max_Secs_For_AE_Delayed_Damage), it comes that share of the time later, as the
  projectile's internal damage type (Damage_Normal), if the unit then lives. A unit whose hardpoints can fall takes it
  on those that stand within reach in three dimensions, shared among all within reach. No more are hit than its
  projectile allows (5,000).
- **Set off.** A projectile set off at a point blasts there with its reach (150) and blast damage, else its damage
  (100). One that heals as it goes off mends its owner's team's units within its heal's radius (100), of the categories
  it names, by its increase: the hull and every standing hardpoint by the same share, the hull held below whole by the
  hardpoints lost where the unit dies with them.
- **Ion stuns.** A unit ions stun (ION_STUN_EFFECT), hit by a projectile's ions, is stunned for its duration, on from
  the stun it is under where stuns stack: slowed and firing slower by the shares its projectile takes (none below 0, at
  most 99%), its shields held; a defence it has on goes off, and is refused while it lasts ("Disabled by an ion stun").
  A projectile that stuns about it stuns instead its owner's enemies within its stun radius, where its stun lasts
  some frames.
- **Abilities.** A shot at a point flies at its projectile's speed, 60 a second at least, 50 past the point, with its
  unit's damage bonus. A cluster bomb drops its spec's bombs (12) from 10 above its unit, each 0.08 seconds after the
  last, at points within 170 of its target. A barrage fires at points within its radius (320) of its target, 1.5 a
  second for each standing gun of its unit and 2 at least, each from one picked at random, its override's projectile
  else the gun's. A laser defence, each Recharge_Time_In_Secs (0.5), shoots down the first enemy shot within its
  protection radius (500) in three dimensions, of the categories it targets, else a missile, that has flown past its
  least distance. An ability that sets off a projectile on its unit does so there, a harmonic bomb after its countdown
  (1.5 seconds) where the unit stood; a self-destruction kills its unit, then sets off its Spawned_Object_Type there.

What comes with later slices: with models, the hit boxes, collision meshes and spheres units are struck as, the
hardpoint a mesh tells was struck, the edge a blast meets on a mesh and a hardpoint's own share of a hull (until then a
unit is a sphere of its hit radius, and what falls on a hardpoint falls on its hull), beams and an energy weapon's and a
super laser's fire; a squadron's leader alone setting off its blast. A tactical superweapon's fire is no shot: it
destroys its target outright (The world: tactical superweapons). The losing
team's bonus, overrun and dropping the dead are in The world: the step. What draws, sounds or hides a shot, a blast, a
stun or a heal is the client's.

Claude's calls, for the owner to change:

- A shot fired at a point has no category, where the reference gives it -1, nor a target; where it set off and its aim
  are not numbers, where the reference has none.
- The comparison's projectiles leave as survivors an unarmed wreck of its own, as shots of armed survivors leave more
  without end, in the reference as in the port.

## The world: squadrons and what units keep

`make_squad` and `set_squad_order` are `sim.js`'s `Squad` (its constructor and `setOrder`); `spawn` makes squadrons
and companies as its `spawn` does, with `companySpaceUnits` (`company_space_units`) and `carryBonuses`
(`carry_bonuses`); `resolve_target`, `stand_of` (`posOf`) and `gone` look up a unit or squadron by its number;
`update_garrison`, `deploy_squad`, `place_starting_spawns`, `bay_flyout_spot` and `free_spot` are its `updateGarrison`,
`deploySquad`, `placeStartingSpawns`, `bayFlyoutSpot` and `freeSpot`, with `boxHalfOf`. A squadron's part in a kill, in
the population, in the scan and in a hunt is in `kill`, `recountPop`, `scan` and `updateHunt`; its fighters' use of an
ability together and a lure's pull are `abilities.js`'s `useAbility` and `tickAbilities`.

- **Squadrons.** A squadron's type, a lone fighter's (FIGHTER_LOCOMOTOR) or a type that leads a squadron's team makes
  a squadron, of a player the world has. Its fighters are one for each of its Squadron_Units the database has (a lone
  fighter's, itself), each in its slot about the point given by its Squadron_Offsets (back 30 a place and out 30 to
  each side by turns where it has none), turned the squadron's way, at 0.8 of its top speed, holding its type's bonus
  sources and taking what every live holder gives. Where any offset rises, its fighters rise 35 and their own rise.
  The squadron holds its type's bonus sources, goes at its slowest fighter's top speed, is of its first fighter's size
  class, draws when it first scans, and counts its population once, where no unit launched it. Its fighters share
  their abilities: the first fighter's, each replaced by the squadron's or its team's (Create_Team_Type) of the same
  kind where that says more, and the kinds only they have after. A fighter with REPLENISH_WINGMEN leads the squadron's
  replenishing, by its recharge (60 where none).
- **Companies.** A company makes each of its space units in turn: for each of its Company_Units the database has, the
  unit its Unique_Space_Unit names, then itself; or, where that makes none, its transports; each once, of those with a
  space model or a squadron's units. The last made carries the bonuses of the company's type and its units' that it
  did not make, and stands for the company.
- **Orders and targets.** A squadron is ordered as a unit is. An attack on a squadron is on its first fighter, alive
  or not, while the squadron lives. The scan takes no target of an attack on a live friend's squadron, whatever its
  first fighter; a ship's attack ends on a friend only where that fighter is a live one, so it holds on a friend's
  squadron whose first fighter lies dead. A guard on a squadron stands by its first fighter, or the squadron where it
  has none, follows at twice its speed and keeps its reach (60). A fighter in a squadron lists the enemies it may fire
  on but picks no target, as its squadron picks. A hunt's prey that is a fighter is attacked as its squadron.
- **Kills.** A fighter killed leaves its squadron, paying its bounty; the squadron dies with its last. A fighter is no
  map object, so none comes back.
- **Abilities.** A squadron's ability is its fighters': the first is checked (its reach from the squadron's place, and
  a story's switch for the squadron's type too), then each takes it as a unit would; not ready where none did. A lure,
  each second, draws the squadrons of other teams within 900 of its squadron's leader, but those moving, to attack the
  lure's squadron.
- **What units keep.** A unit keeps the units its type spawns. Those it starts with are set down once, where it is to
  keep any: out ahead of it by half its extents' diagonal, or the flyout distance of a bone drawn among those it names;
  each where clear about that point (on rings 1.2 times its widest extent apart, from 45° before its heading round by
  22.5°, out to 2,500), facing its way. Squadrons and fighters wait for its bays where it has one up. Each turn, but a
  skirmish's station's, what it keeps forgets the dead; where one was full and loses one, it waits its delay
  (Spawned_Squadron_Delay_Seconds, 5) before launching again, as long as those before it were full. With a fighter bay
  up its wait runs down, and then, within the step's two launches, it launches one of a kind it is short of and has
  left, from a kind drawn round: from a bay drawn among those up, a squadron at the bay facing its way, a ship where the
  bay sets it down clear (its flyout distance ahead, else on rings 200 apart out to 800, each from ahead round by
  eighths), or none where none is clear, waiting again. A squadron launched rises from the unit's height, and guards a
  mobile unit or else moves out the unit's flyout distance (else its radius) ahead of the bay, held within the map. It
  then waits its delay. A unit with DEPLOY_SQUAD launches only when that is used, at once and past the step's two.

What comes with later slices: a squadron's splitting (`splitSquad`) and centring (`centerSquad`); with models, where a
bay sits and faces, a bone's place and a type's extents (until then a bay is at its unit's centre facing ahead, and a
type's extents are its custom hard ones). A spec's swarm of a squadron's type is made as a squadron (The world:
swarms). Squadrons jumping in are in
The world: hyperspace and reinforcing. What a squadron shows, its selection and its health bar are the client's.

Claude's calls, for the owner to change:

- A squadron takes no bonus. Where its type has categories a bonus fits, the reference fails, calling on the squadron
  a unit's method (`applyBonuses`) it lacks; the comparison's squadrons have no categories.
- A slot's offset that is not a number is held as NaN, as the reference's; its fighter stands nowhere on the map.

## The world: squadrons' turns

`update_squad` is `sim.js`'s `updateSquad` short of what the next paragraphs leave for later, with `replenish`;
`squad_pick` is its `squadPick`, with `canFire`, `inCone`, `inConeFrom` and `hurtBy`; `closing`, `squad_route` and
`idle_cell` are its `closing`, `squadRoute` and `idleCell`; `dog_choose`, `dog_centre`, `dog_join`, `dog_remove`,
`dog_enemy`, `dog_answer`, `auto_attack` and `attack_over` are its `dogChoose`, `dogCentre`, `dogJoin` (with `dogAdd`),
`dogRemove`, `dogEnemy`, `dogAnswer`, `autoAttack` and `attackOver`. A squadron's hunt and guard spot are `updateHunt`
and `guardSpot` as a unit's. Each step, after the scan's lists are set aside and before shots fly, each live squadron
takes its turn, as `updateEnd` has it.

- **Replenishing.** While its replenishing leader lives and members are lost, a squadron's recharge runs down; when it
  runs out it is full again, and each lost member is made again about the leader, as at first but at the leader's
  height, and the players' population is counted again. Otherwise the recharge waits full.
- **What it attacks.** A target that died is dropped, and the squadron looks again at once. A calm team's squadron
  keeps only an attack it was ordered to. On an attack it attacks the order's target while that lives and is no
  friend; in a dogfight, a lost target (on an attack or not) gives way to the first enemy squadron in its cell that is
  not held from opening fire, where neither it nor its first fighter is; an attack left with none is over. Off an
  attack, each time its wait (1 to 1.5 seconds, drawn) runs out it takes where its first fighter is as home where it
  idles under a new order, and picks anew, unless held from opening fire.
- **The pick.** Of live units of another team, targetable, of a player and seen by its team, ranked by its first
  fighter's priority set (those ranked below 0 passed over), it fires on the best: at low health first, then the
  better rank, then one its guns bear on where it is armed, then the nearest. What it fired on stays while within
  reach or answered, where that ranks first or the squadron would kill it within its type's stickiness time. Off a
  move, it goes after the best of those it answers, else keeps a target it still answers. It answers what comes within
  its first fighter's reach (its type's longest attack distance, else its weapons', else 400) idling or guarding; else,
  by its type's range for idling, guarding or an attack move, what comes within that range and reach of the point it
  keeps about (home idling, the guarded one guarding, else its first fighter), its first fighter within the range of
  that point but on an attack move; farther by its type's extension for what hurt it or the one it guards. Idling where
  it was not left alone, it answers only what hurt it. A fighter it picks stands for its squadron.
- **Where it goes.** It stands where its first fighter is, at its slowest fighter's top speed. With a target, it fights
  (aiming at a squadron's first fighter, else the hardpoint it picks of a unit whose hardpoints carry its health,
  keeping it while it stands, else the unit). Out of its first fighter's strafe distance and the target's width (a
  squadron's 60), unless both fight in the same dogfight cell, it leaves any dogfight and chases where the target
  stood, looking again each second and going for where it stands now once that is more than half its reach from the
  point, along a straight route; a type that keeps moving in battle closes on it out of formation instead. Within that
  of a unit it runs in where the aim is within a quarter turn ahead, across and up, and within reach. With none it
  leaves any dogfight and chase: on a move, along its route until its first fighter passes the point, when the move is
  over (the next order queued, else idling facing the way it was told, as one left alone); guarding, to its spot until
  within 150 and the guarded one's width, idling alone once the guarded one is dead; idling, home until within 180.
  Otherwise it idles about a cell of the idle grid (120 wide, odd rows set half over): its point's, else ring by ring
  the free cell nearest it, else, after 64 looked at, the point; found afresh where it was not idle or the point moved.
- **Formation.** How far its wingmen are out of their slots along and up from its first fighter's way and pitch, the
  worst of them, a stacked squadron's heights counted.
- **Dogfights.** A dogfight is fought in a cell of the dogfight grid (400 wide, odd rows set half over): about a point,
  the first cell of its own and those about it already fought in, else the empty one whose middle is nearest. A
  squadron set upon there attacks the one that set upon it of itself, unless it has no fighters, is held from opening
  fire, moves, plays an ion cannon shot or a lucky shot, or already fights a live squadron; the attack keeps its queue
  and, once over, goes back to the order it broke off (but an attack), as one left alone where that idled or it so
  stood before. A squadron leaves its dogfight when it dies. Squadrons join and answer as the fighters' `dogfight` has
  them, which comes with their flight.

What comes with later slices: an attack order's own hardpoint; players' direct control (`direct`) and Space
Battlefront's pilots (`pilot`). Squadrons in hyperspace (`hyper`) and units in a jump passed over in the pick (`inJump`)
are in The world: hyperspace and reinforcing.

Claude's calls, for the owner to change:

- The reference tells orders apart as objects: the home a squadron took, its route and an automatic attack's way back
  are kept by the order they were for. The world numbers each order, and an order a squadron goes back to keeps its
  number, as the reference's object stays itself; a chase is numbered the same way. The order an automatic attack goes
  back to is kept by the squadron, read only while it is on that attack.
- Where an idle cell has no point to look from (one not a number), it keeps about the point, not a cell; the reference
  looks for a cell for ever. The comparison's slots are numbers so that no squadron's first fighter stands nowhere,
  and a case in which fighters flying infinitely fast come to stand nowhere, and the reference looks for ever, is
  left out.

## The world: squadrons' flight

`decide_fighters` is `fighterdecisions.js`'s `FighterDecisions.run` with `fitsKernel`, `pack` and `unpack`;
`update_fighter`, `dogfight` and `tail` are `sim.js`'s `updateFighter`, `dogfight` and `tail`, and `handling` its
`flight`; `file_obstacles` and `move_fighters` are the obstacles `updateBegin` files and its `moveFighters`, with
`fightermoves.js`'s `FighterMoves.run`. A fighter of a player, in its turn, waits to decide with the others; once the
units' turns are over and before the squadrons take theirs, the fighters decide and fly, as `updateEnd` has it.

- **Obstacles.** As the step begins, each live unit of a type fighters look ahead at (no field, on the capital,
  frigate, corvette, structure or supercapital layer) is filed in every probe cell within its reach (its radius or
  hit radius, the greater) and 80 past; one of no reach is not.
- **Deciding.** The fighters that waited are taken a squadron at a time, in the order the first of each waited. A
  squadron is decided whole by the decision kernel ([[#Fighter decisions]]) where all its fighters waited, live and
  in formation, it fights no squadron out of formation, it has an aim where it fights and a route or goal where it
  moves; otherwise one fighter at a time, its first fighter leading, as the kernel decides it but where it fights
  another squadron out of formation. The fighters decided one at a time ask to fly first, then those decided whole.
  What the first fighter sets its squadron's travel speed to is kept. A travel speed not a number is none to the
  kernel, which keeps to the wingmen's top speed and leaves the squadron's as it was; decided one at a time, it is
  kept, and the wingmen want no number (`updateFighter`'s `travel ?? top`).
- **A dogfight.** Where the enemy squadron fights in no cell, its first fighter takes its own out of any cell, sets
  it on the cell about the enemy's first fighter (the squadron's place where it has none) and flies there at full
  speed; its wingmen keep their slots. Within about 283 of its cell's middle a fighter has its squadron join the
  cell and the enemy answer it. It tails the one it keeps to for ten seconds while that lives and stands in its
  quarter-turn cone, across and up, within its reach, else flies at it at full speed; its time up, it takes up the
  first live fighter of another team in the cell, free of its own, in that cone, which for the same time can
  neither take one up nor be taken; with none, and farther out (where the squadron joins the cell), the first
  fighter flies at the cell's middle at full speed and the wingmen keep their slots.
- **Tailing.** A fighter on another's tail flies at it, at its own least speed where nearer than its type's
  Minimum_Follow_Distance, else at the other's speed.
- **Flying.** Every live fighter that has taken a turn keeps where it stood before it flies. Each that asked flies
  its course ([[#Fighter flight]]) in the order asked, round the obstacles as they stand, with its type's lift, roll
  (5 degrees a step where none), thrust and bank, its loop, steering clear and turn kept from step to step.

What comes with later slices: Space Battlefront's keeping out (`keepOut`); players' direct control (`direct`), Space
Battlefront's pilots and steering (`pilot`, `smoothTail`, `flightWing`, `detour`, `evade`); and `splitSquad`, which
nothing ported calls. Squadrons in hyperspace and `centerSquad` are in The world: hyperspace and reinforcing. With
models, the boxes and meshes fighters look ahead at, and the reach a unit is filed by.

Claude's calls, for the owner to change:

- A fighter in no squadron, which the reference fails on, is passed over. None is made.
- A pitch the flight leaves not a number is held as 0, as the reference's is read back as none.
- An enemy squadron with no fighters stands for its own place, which has no height. Decided one fighter at a time,
  the course of a first fighter flying at it to start a dogfight, or of one closing on it out of formation, has no
  height (NaN) and the fighter flies level; decided whole, one closing on it flies at its own height. Both are the
  reference's: its kernel reads the height as not a number, its `updateFighter` as none. Closing is decided one
  fighter at a time only where a fighter takes no turn, which comes with retreats: a squadron's fighters jump in and
  land together.
- Until models, no obstacle has a box or mesh, so fighters steer round none, as the reference's do without models;
  the steering itself was compared alone ([[#Fighter flight]]).

## The world: fighters' firing

`fire_fighters` is the end of `sim.js`'s `moveFighters`, with its `fireFighterWeapons`, `pulseDone`,
`updateFighterHardpoints`, `fireFighter` and `nearestOf`; `launch` takes the cone `fireFighter` gives it
(`fireConeOf`). Once the fighters have flown, each live one that asked fires, in the order they flew, at what it was
set to fire at as it decided, which it then forgets.

- **Its own weapon.** Nothing while cloaked. Between volleys the weapon recharges; recharged, it fires where the unit
  it was set on, or that squadron's live fighter nearest it, stands within the weapon's reach to that one's edge on
  the plane, and it has the energy. Its pulses go a delay apart: one at a unit now dead or a squadron dead or with no
  fighters ends the volley, and one it lacks the energy for, or that does not launch, waits for its next turn; a
  volley whose first pulse does not launch ends there. Its last pulse fired, it recharges a whole number of steps up
  to ten past its recharge, the longer for its mods and the shorter for its fire rate bonus.
- **A pulse.** From 8 ahead of the fighter, turned with its pitch, at the unit, or at the squadron's live fighter
  nearest that point; at the hardpoint its squadron aims at, where the unit is the squadron's target and that hardpoint
  is the unit's and lives, else at one `launch` picks; straight ahead where its type fires so, a bomb along its heading
  whatever its turret, else only where its aim is within its turret's cone (Turret_Rotate_Extent_Degrees across, 360
  where unset, and Turret_Elevate_Extent_Degrees up, 180 where unset and without limit where Turret_XY_Only). Launched,
  it pays the shot's energy.
- **Hardpoints.** A fighter with no weapon of its own fires its hardpoints, none while it holds its fire: each live
  weapon hardpoint in the modes its squadron's abilities allow (its first fighter's; a fighter in none, its own).
  Recharged, one takes the unit, or the squadron's live fighter nearest the fighter, where it may fire at it, it lives
  and it stands within the hardpoint's reach to its edge, past its least range and within its half-arc (0.4 at the
  least) of the fighter's heading on the plane; the first pulse fires the turn after. Its pulses fire a delay apart at
  that target where it lives, whether or not they launch, and it recharges once they come to exactly none.

What comes with later slices: a fighter breaking off (Space Battlefront's), a free point to fire at (direct control)
and a fighter suspended (scripts); with models, a fighter's muzzles. Its sounds are the client's.

Claude's calls, for the owner to change:

- A squadron's aimed hardpoint is fired at only where it is the unit's own. The reference fires at it wherever the
  squadron's target is that unit: a squadron given a new target between its turn and its fighters' keeps the old
  one's hardpoint, and its fighters' shots then fly at the old target's hardpoint and, striking the new target, hurt
  the old one's hardpoint. Mended as a fault ([[Perfect, and Better Than the Source]]).
- A fighter's guns bear on, and it fires at, a target whose lead is exactly the map's centre. The reference refuses
  any aim there, in `canFire` and in `launch`'s turret check, as if every part 0 meant no aim; its leads are points on
  the map, so a target standing at the centre could never be fired on by a turreted fighter. Mended as a fault
  ([[Perfect, and Better Than the Source]]); an aim not a number is still refused, by the cone.
- Until models, a fighter fires its own weapon from 8 ahead of it, as the reference's does without one.

## The world: hyperspace and reinforcing

`start_hyperspace`, `update_hyper`, `arrival_fire` and `center_squad` are `sim.js`'s `HYPER`, `startHyperspace`,
`updateHyper`, `arrivalFire` and `centerSquad`, with `elevatedVulnerability`, `elevateVulnerability`, `defenseOf`,
`reinforcementVulnerabilityOff` and `disablesReinforcementVulnerability`; `cant_reinforce`, `deploy_reinforcement`,
`pop_room`, `inside_prevention`, `start_facing` and `carry_on_arrival` are its `cantReinforce`, `laneFor`, `laneHits`,
`segSeg2`, `laneLayers`, `laneExtentsOf`, `obstacleCircleOf`, `deployReinforcement`, `popRoom`, `insidePrevention`,
`startFacing`, `carryOnArrival` and `bonusArrival`. `arrivalDefense` is `crates/tactical`'s `defense_with`.

- **A jump.** What is made from hyperspace (`spawn_from_hyperspace`), a squadron or a unit that moves, starts
  10,803.76 behind where it is made along its heading and flies there over 150 frames, 30 to the second: still for
  25, 750 a frame to 35, slowing to 8.125 by 45, steady to 120 and slowing to a stop at 150, where it lands. It takes
  its jump's turn in place of its own: no abilities, shields, heals, movement or scan of its own. Until it shows, at
  frame 35, it is out of the battle: nothing hurts, blasts, strikes, homes on, hunts, picks or lists it, and a unit
  aiming at it lets it go. While it finishes, a ship of a player with weapons fires as on arrival: it scans when its
  timer runs out, drawing the next in 0.4 to 0.6 seconds, then fires and turns its turret. For the whole jump it is
  none of ships' solids, of the units fighters steer round, of a capture point's, of those healed, ion-stunned or set
  down clear of, nor stands in a reinforcement's lane. A squadron counts its jump's five seconds down standing at the
  middle of its fighters, and stands as one arrived (`alone`). The world can hold every jump where it is
  (`hold_hyperspace`, a campaign's opening).
- **Arrival vulnerability.** What jumps in, each live fighter of a squadron, takes more damage for
  Space_Elevated_Vulnerability_Duration seconds (15 where unset): its defense counts one more modifier,
  Space_Elevated_Vulnerability_Factor (-3 where unset), in category 0 with its own defense modifiers, each category's
  highest, the sum held to 0.75; once the time is up it is forgotten. None where either constant is 0, nor where a live
  unit of the player's team is of a type with a Battlefield_Modifier_Ability whose Disable_Reinforcement_Vulnerability
  is yes or true, in any case, and it is the player's own or such an ability of its says Apply_To_All_Allies.
- **Calling in.** A player brings in a type waiting among their reinforcements (`deploy_reinforcement`) where their
  population has room for it (its population rounded; their cap less what they field, which outside a campaign does
  not count what waits) and nothing keeps it out (`cant_reinforce`, in the reference's words, `Barred`): it must be
  within the battle's bounds; no live unit out of hyperspace may stand in its lane; no live unit of another team,
  neutral ones too, may keep it out within its Reinforcement_Prevention_Radius (an interdictor's a gravity well, any
  other's an enemy structure); and where the battle has fog its team must see the point, within the reveal range of
  one of its live units, those jumping in too, or of a place shown to it. It leaves the waiting list, jumps in facing
  the way given (0 where none), takes the bonuses its company left for it (`carry_on_arrival`), and the room is told it
  was built. It faces the way given where finite as it is checked, else as its side's reinforcements face: its team's
  first spawn point's way, where finite, else 0 (`start_facing`).
- **The lane.** A type comes in along a lane from Space_Reinforcement_Collision_Check_Distance (200 where unset) plus
  its length past its breadth behind the point to that length ahead, as wide as its breadth; a squadron's reach is its
  members' hard extents, each out by its offset. The lane is on the type's own layers (Space_Layer's capital, frigate,
  corvette, static object and supercapital, in any case, between bars, commas and white space), a squadron's with none
  the corvettes'; a type on none has no lane. A unit stands in it where it is on the static layer, or on one of the
  lane's but a corvette in a squadron's, and no fighter: an obstacle by the circle it keeps clear (its soft footprint
  radius, else its obstacle radius, scaled, set off by its obstacle offset turned with it), any other by the greater of
  its hard extents, reckoned on along its heading for 115 frames where it is not static and moves faster than 0.5. An
  ion storm, a nebula or an asteroid field in the lane is named; anything else is in the way.

What comes with later slices: the AI's own call-ins (`reinforceStep`, whose pool is the AI's); a campaign's and scripts'
hooks (`buildGate`, `reinforcementsOff`, `onReinforce`); with the step's start, abilities fired by themselves, which
pass over a unit jumping; and retreats. Asteroids' strikes pass over a unit jumping too (The world: fields). A jump's
streak, its scale and sounds, and a reinforcement's sound are the client's.

Claude's calls, for the owner to change:

- A ship that shows while it finishes its jump is listed by the scan ahead (`ScanAhead`) as by the scan itself. The
  reference's scan-ahead job passes over every unit with a jump (`scanjobs.js`, `!o.hyper`), its scan over only those
  not yet shown, so such a ship was a target or not by which of the two a scan used. Mended as a fault
  ([[Perfect, and Better Than the Source]]); the comparison mirrors the mend (`mendArrivalLists`).
- `cantReinforce`'s footprint, which it no longer reads, is not ported.

## The world: building

`build.rs` is `sim.js`'s `buildCost`, `buildTime`, `isUpgradeType`, `ownedCount`, `holdQueues`, `withQueues`,
`queuedCount`, `queuesOf`, `buildOptions`, `cantBuild`, `companyCount`, `queuedPop` and `buildersOf`; `construct.rs` is
its `startBuild`, `raiseOnPad`, `scriptBuild`, `cancelBuild`, `completeBuild`, `arrive`, `finishConstruction`,
`upgradeObject` and `upgradeStation`, and `updateUnit`'s turn of a building rising and of build queues. `kill`'s freeing
of a pad is `free_pad`; `applyUpgrade` now raises a station.

- **What may be built.** A builder offers a player its own build list where it is theirs, and a station's or community
  property's to its team; a pad, what its type builds for its holder's faction while nothing stands on it. Of what is
  offered, a type is refused (`cant_build`, in the reference's words) where the builder is locked; an upgrade its team
  holds or has queued; where what it requires is neither held, an upgrade, nor owned (live units but fighters, the
  team's stations, and squadrons of it or leading its team, by name in any case); where a limit is reached, of what
  stands (owned, queued, in companies, waiting to come in) or was ever bought, by the player or their whole team; a unit
  that would take the population past the cap with what they queue; a type scripts lock them out of; a human's queue at
  a builder with Max_Build_Queue (5 where unset) in it; and what they cannot afford.
- **Building.** A player pays for a type and counts it bought. On a pad it rises at once; else it waits in the builder's
  queue for its production queue (the player's number and Tactical_Production_Queue, Tactical_Units where unset), for
  its build time (its tactical time, else its time, else 10) stretched by their adjustment and the builder's build
  modifiers. Cancelled, they are paid back and count it bought once less. Each turn the first of each of a builder's
  queues counts down and, once done, is built: an upgrade takes effect there, and makes its own object for scripts where
  its type runs one; a human's unit waits to be called in (The world: hyperspace and reinforcing); else it comes in from
  hyperspace at its team's spawn points in turn, by how many the player has built, facing each one's way, else 400
  beyond the builder, and up to 160 off each way. The builders that hold queues are kept in the order they first did,
  and those dead let go as they are next passed.
- **Pads.** What rises on a pad is made where the pad stands and faces, stands on it, and, a unit, rises for its build
  time by its player's adjustment, taking that turn in place of its own; risen, it leaves the world and what its type
  becomes (Tactical_Buildable_Constructed) is made on the pad for its player. Scripts may raise a type there for the
  pad's holder, free but counted bought, where nothing stands on it and, if asked, they could build it. A pad with
  something on it is not captured; once what stands on it dies, it holds nothing and nobody, its capture starts again,
  and where its type goes with its child (Destroy_When_Child_Dies) and may be razed, it leaves the world, to come back
  in time.
- **A station raised.** An upgrade with a Starbase_Upgrade_Ability, which its team does not then hold by name, raises
  the station it was built at, else the player's main one, where it lives and its type names a Next_Level_Base. The old
  leaves the world and the next is made where it stood, on its pad, with the pad's holder; it takes the old one's
  queues, the squadrons and units it carried, each garrison those of its type and the first the rest, and the old one's
  share of health, at least half, for itself and its hardpoints. It is the main station where the old was, and the room
  is told.

What comes with later slices: with a campaign's battle (`spacefleet.js`), its hold on what may be built (`buildGate`);
with the AI, what is built going into its pool; with scripts, locking a player out of types (`lockedTech`) and handing a
station over (`handOverStation`). The sounds, a pad's look and what is selected are the client's.

Claude's calls, for the owner to change:

- A station's queues pass to the station raised in its place, which its turn goes on through. The reference shares one
  queue map between the two, so the old one, gone from the world, still names them: what is built, asked or cancelled
  through the old one reaches the new one's queues (`queue_holder`, following `replaced_by`), and the comparison reads
  the old one's from the new one's.
- What is still needed is named by its text's key, and its words in the player's language are the client's; the
  reference words it in the room's language.
- A spawn point facing no number is faced as 0, as in a call-in.
- A next level that makes no unit, a squadron or nothing, stops once made and takes nothing of the old one's, where the
  reference fails part way through; the comparison leaves a squadron's out.
- A squadron raised on a pad stands on it, but neither rises nor knows its pad.
- A pad raising a type that makes nothing raises nothing, the purchase paid and counted. The reference fails there; the
  comparison leaves such a case out (`PAD_FAILS`).
- A pad's build list is worked out each time it is asked, where the reference keeps it for each player.
- Upgrades' objects are never let go, as nothing ends one until scripts come; the reference lets go of those ended as it
  makes each.

## The world: the step

`step.rs` is `sim.js`'s `update`, `updateBegin` and `updateEnd`, with `losingTeamBonus` and `checkOverrun`;
`repairs.rs` is its `repairHardpoint` and `tickRepairs`; `ability_auto.rs` is `abilities.js`'s `useAbility` closing on
a target (`approach`), `sim.js`'s `checkPending`, and `abilities.js`'s `aiUseAbilities`, `blastUseful`, `hurtAlly`,
`supportSwarm` and `canSee`, which the step runs for automatic abilities alone.

- **A step.** Time passes and launches are counted from none; the map's objects due come back; hardpoints being
  repaired take their step; no unit interdicts yet; the world is filed for the turns (The world: sight and the scan);
  every half second, the abilities waiting for their targets, then those used by themselves, take their turn. Then
  each unit's turn. Then the fighters decide and fly, the gathered enemies no scan read are dropped, each live
  squadron takes its turn, bonuses and projectiles' mods run out, a skirmish pays the losing sides every half second,
  the shots in flight take their step, sight is worked out every quarter second, a campaign battle checks for an
  overrun every 15 steps, and the dead are dropped every 3 seconds that more than 64 units are held.
- **Repairs.** A player asks to repair a hardpoint of a live station, by its place on it: refused where it has fallen,
  is whole, or the player already pays for it. Each step, each player paying, in turn, pays the hardpoint's
  Repair_Cost_Per_Frame and mends it Repair_Amount_Per_Frame a frame (30 to the second, none where unset), the hull
  raised to keep up with the hardpoints' share of health; one who cannot pay stops. Once it is whole or none pays, it
  is let be; so too once its station dies or it falls.
- **Abilities that wait.** A player's use of an ability aimed at a unit out of its reach (`use_ability_closing`) sets a
  squadron, or a unit that moves, to attack it (its squadron, where it is in one), closing to 0.85 of the reach and its
  own hit radius, and it waits 90 seconds to use it there. It gives up where it leads no fighter, its target is dead,
  its time is up, it no longer attacks that target (or its squadron) closing to a reach, or it lacks the ability; once
  the target is within reach, it uses it, the attack now closing to its weapons' reach.
- **Abilities used by themselves.** Each live unit of a player, out of hyperspace, with an ability set to fire by
  itself uses its automatic abilities as the AI would (a squadron's for it, by its first fighter). First, one ready
  that sets off a blast about it, where that is of use: one that heals, where it would mend a unit of its side; any
  other, where an enemy it sees, out of hyperspace and targetable, stands within 0.8 of the blast's range (150 where
  unset). Then, at its target (a squadron's, or that squadron's first fighter), one drawn among those ready with a
  spec that may be used on it and reach it, each first passing its Activation_Chance: buzz droids that help go to the
  most hurt ally in reach, under 0.9 of its health, no swarm; any other is used at the target or where it stands.
- **The losing sides' bonus.** A skirmish of three teams with players of playable factions pays the sides behind
  Multiplayer_Losing_Team_Bonus_Credit_Percentage of their lead's earnings (`losing_side_bonus`, The tactical rules):
  each team's earnings are what its players' live, finished units earn by the second, and a team is paid while its
  main station stands; each player is paid as their handicap pays them, and counts it earned.
- **An overrun.** A campaign battle under fog, once it has run Minimum_Tactical_Overrun_Time_In_Secs (30 where unset),
  weighs its two sides' AI_Combat_Power: where the stronger, the first of equals, holds more than
  Tactical_Overrun_Multiple of the other's, the fog lifts for it, the first time, and the room is told.
- **The dead dropped.** The dead units and squadrons are let go, with the units whose income modifiers count and the
  dead's routes; the unit grid is let go until the next step files it. Those whose hits did not diminish are noted:
  the reference keeps a shot's unit, as it went, for as long as the shot flies. Those that stood in ships' way stay
  there for the path finder as they died, until the next step files them: the reference's list holds the units.

What comes with later slices: wings are merged (`mergeWings`) with group orders (The world: group orders), forces
rechecked (`recheckForces`) with attacks (The world: attacks and forces) and special weapons' turns taken with theirs
(The world: special weapons) and tactical superweapons' with theirs (The world: tactical superweapons), and a nebula's
hold on the blasts units set off by themselves (`abilityLock`) with fields (The world: fields), and the swarms a hurt
ally is not looked for among with swarms (The world: swarms). Beams are the page's, and the path finder answers at once, as its lockstep mode does.

Claude's calls, for the owner to change:

- The dead are let go once dropped, where the reference keeps those still named by what lives. What names one treats it
  as dead: a status from a source let go runs out as from the dead. A unit whose target is let go has none: the
  reference keeps the dead one until its next scan, an idle ship turning to where it died; the comparison mirrors it.
  The unit grid made stale is let go; the reference keeps it unread, and the comparison reports it as none.
- A squadron whose live fighters belong to more than one team (one captured from it) sees fighter by fighter, each for
  its own team. The reference's sight looks through a squadron's fighters together for its first's team, so a fighter
  captured showed the other team what its squadron saw. Mended as a fault ([[Perfect, and Better Than the Source]]);
  the comparison mirrors the mend (`mendMixedSight`).

## The world: group orders

`formation.rs` is `orders.js`'s `occupation`, `formationSlots`, `travelTime`, `formationSpeeds`, `staggerStarts`,
`keepGuard`, `orderMove`, `orderPlaced`, `orderGuard` and `orderStop`; `wings.rs` is its `layered`, `wingTop`,
`wingLow`, `typeSpeeds`, `boxOf`, `posOf`, `newWing`, `composeWings`, `wingSpeed`, `dropEscort`, `inWing`,
`canMergeWings`, `absorbWing` and `mergeWings`, with `sim.js`'s `guardAfter`; `escort.rs` is `sim.js`'s `escortGoal`,
`escortOffset` and `escortSpeed`.

- **A move.** Those given that move (squadrons, and units that move) each go to a spot of a formation about the point:
  one alone to the point itself; else the squadrons, and the ships of each layer, apart, nearest their own centre
  first, the first beyond the point by its room along its way from that centre, each other stepped out along its own
  way by a quarter of its room (50 at least) until clear of those placed, 30 steps at most, else at the point. A
  unit's room is its radius (40 where none) by OccupationRadiusCoefficientSpace (1.2) and its turning circle by
  WaitOperatorSpeedCoefficient (0.2). Each goes at the share of its speed that brings the group in together, its
  travel time's share of the longest and SpaceIdleMovementSpeed at least; a squadron, one alone, or a group none of
  which has far to go, at all of it. The ships of each layer set off in turn, the one furthest ahead towards the point
  first, each SpacePathfindFrameDelayDelta frames (2) after the last. The squadrons travel in wings. A squadron moved
  with the ship it guarded goes back to guarding it once there. A move added after those under way goes to the end of
  each one's queue, the formation reckoned from where each will be, with no wings or starts; a rush goes at full speed
  with no wings. How many it moves is answered.
- **Points of the player's own.** Each goes to its own point, the ships facing the way given, at paces, in wings and
  setting off in turn as a move's, all reckoned from the points' centre.
- **A guard and a stop.** A guard is of the unit or squadron given, else of each one's formation spot about the point.
  A stop idles those that move, and each unit lets its target go.
- **Wings.** The squadrons of a move make wings: nearest the point first (by its first fighter), a squadron leads a
  wing of its own, and those yet to join whose fighters' box comes within twice the leader's, or a third of its way,
  each way across, and whose speeds sit with the leader's (neither's least over 0.9 of the other's top), join it. Each
  wing escorts the live ship of a layer among those moved that is nearest its first squadron, and waits for it where
  it stands. A wing goes at the pace of its slowest squadron still in it. Each step, before the squadrons' turns, the
  squadrons no longer in a wing leave it, a wing with none left goes, and each wing joins the first before it going
  the same way that it can: neither's first squadron has orders queued, their types' speeds sit together, and the
  first squadrons' boxes come within twice their sizes each way. Its squadrons go over, their orders with them.
- **Escorts.** A squadron of a wing that escorts a ship goes by the ship. The wing lets go of a ship dead or jumping at
  once; every second it looks at the ship, and lets go of one that has stopped short of its goal (no longer going, or
  still for three looks) or come within reach on an attack, its squadrons then going on to their own points. Else it
  follows the ship where its first squadron's first fighter is within half its reach of its place (750 at most), and
  otherwise waits where the ship stood until the ship, a second on, is out of the fighter's reach from its place. Its
  place: where the squadron's and the ship's orders are moves to points, it goes from where the squadron stood off the
  ship to where its own point stands off the ship's, as the ship covers its way; else beside the ship and half the
  ship's radius behind, by its place in the wing, 140 apart. Following, it keeps the ship's pace, eased by how far
  ahead of its place it is, the wing's at most. On an attack it answers what threatens its ship, keeping what it took
  on, and fires on its target only when it has nothing else. A squadron's goal set to its escort point follows the
  point each time it is worked out again, even once the squadron no longer goes there, as the reference's goal is the
  one object it writes the point into (`escortAt`).
- **Once there.** A squadron whose move ends with nothing queued guards the ship its order kept, else the one its wing
  escorts or last escorted, where that ship lives on its side; else it idles, alone.

A safe move's spots are each moved clear of the fields that harm its unit or squadron (`clearOf`, The world: fields).
What comes with later slices: split squadrons' speeds. Attacks are The world: attacks and forces.

Claude's calls, for the owner to change:

- A wing is named by its number, on squadrons' orders and their kept places beside a ship, where the reference holds
  the wing itself. Wings go the same way where their order, point, target and ship are the same, the point compared as
  the reference's key text compares it (not a number as not a number, -0 as 0).
- A squadron type's speeds are worked out each time, where the reference keeps them on the type from the first
  squadron of it asked: the same while a squadron's members are its type's, which only split squadrons change.

## The world: attacks and forces

`attack.rs` is `orders.js`'s `orderAttack`, `recheckForces` and `recheckLayer`; `attack_slots.rs` is its `posOf`,
`reachOf`, `tooCloseOf`, `sweep`, `meetTime`, `spotsHeldAgainst`, `obstacleAt`, `blocks`, `nearPath`, `ring` and
`attackSlots`, reading where a target will be as `leadPoint` does.

- **An attack.** Those given with weapons that move (ships) go to spots off the target; units with weapons that do not
  move attack where they stand; those without weapons are not ordered; squadrons fly in wings, as a move's do. Each
  unit aims at the hardpoint given (`targetHp`), a squadron's order carries it, and a unit sent at a squadron is set on
  its first fighter. Where there are ships they go as a force, numbered from the world's count, which waits until they
  have set off: SpacePathfindFrameDelayDelta frames (2) for each ship of its largest layer. How many it orders is
  answered.
- **Spots off the target.** Each layer apart. It meets the target when the first of its ships could catch it, going as
  it goes, less the share of the way the layer's shortest reach saves (`meetTime`), where the target will be then. A
  ship within its reach of the target where it stands now (the target's hit radius counted) and beyond its least
  attack distance keeps its offset from that point, at its own pace, and sets off now. The rest go in rings about the
  point, the furthest from it first: as many as fit, by their rooms, along half a turn at 0.9 of their least reach,
  then fewer; a ring at 0.9 of their least reach at most and their least attack distance at least, behind the target
  where it has come in that far; the middle ship first, on the free spot nearest the ships' way round, then those to
  each side, every spot within the turn their sizes take. A ring that fits none moves in, 200 at least. A spot is free
  within the map, clear of the spots taken (the group's own, and those of other attacks on the target in the layer)
  by both rooms, and blocked by no unit: a structure within its radius and the room, and
  SpaceStaticObstacleAvoidanceBonusDistance across the way; a ship of the layer whose course comes within its own
  radius and the room, or without a course within both rooms. Fighters, build pads, fields put down as objects and the
  group's own block none. Each goes at the share of its speed its travel time takes of the longest, the room's
  SpaceIdleMovementSpeed at least, and they set off in turn, those nearest the target first, each
  SpacePathfindFrameDelayDelta frames (2) after the last.
- **A ship on an attack** is parked by the path finder at its attack slot (`slotAt`), which an escorting wing keeps by.
  Where the hardpoint it aims at lives it closes to that, from its reach without the target's hit radius, faces it, and
  fires at it before the hardpoint its order would pick; a squadron fires at its order's hardpoint while that lives.
  An order other than an attack lets a unit's hardpoint go. It leads the target as `leadPoint` does, asking the path
  finder for the target's course only while the meeting is still to come, so a ship late for it leaves the courses
  as they were.
- **Forces.** Each step, once wings merge, a force whose number matches the frame (the time by 30, rounded) modulo
  MovementReevaluationFrameCount (10) is looked at. Its ships and squadrons dead or ordered otherwise leave it; with
  none left it goes. Once its ships have set off, while its target lives: a unit's hardpoint lost is picked again from
  where its first ship stands, for its ships and squadrons; then each layer's ships with spots. Where its team sees the
  target, and the target is no squadron attacking one of the force, a layer any ship of which would no longer come
  within reach of where the target will be from the end of its way (its route's end, its attack slot, or where it
  stands), nor of the target (or its hardpoint) from where it stands, or stands nearer than its least attack distance,
  has its spots worked out again, at its first ship's pace; the force waits for them to set off and counts it.

A spot keeps clear of the fields but those the attack passes through (`through`, The world: fields). What comes with
later slices: the attacks the AI and the player's commands give.

Claude's calls, for the owner to change:

- The reference files the units that could block a spot by cell, to look at fewer (`spotBlockers`); the port looks at
  each, which finds the same, and works out ships' courses at the moment the reference does.
- A force, its ships, squadrons and target are named by number, and its hardpoint by its unit's number and place,
  where the reference holds the objects.
- Where a ring's bound is not a number (sizes not numbers), the reference turns round the ring until a spot is free, for
  ever where none is; the port lets the ring fail after 1440 looks, every spot ten times over. Mended as a fault
  ([[Perfect, and Better Than the Source]]).

## The world: special weapons

`special_weapon.rs` is `superweapon.js`'s `SpecialWeapon`, `useUpgrades`, `specialWeaponSource` and
`placeSpecialWeapons`: an ion cannon or a hypervelocity gun, fired from off the map at what a player picks.

- **Placed.** A skirmish places, for every player of a faction, the special weapons in space
  (`Is_Special_Weapon_In_Space`) its faction names first and second (`Standalone_Space_Maps_Special_Weapon_A` and
  `_B`), once the players are set up: at the map's first object of a type that is a special weapon's source
  (`DUMMY_SPECIAL_WEAPON_SOURCE`, its height 0 where it has none), else the map's middle. Those placed before are let
  go.
- **Charge.** A weapon is ready from the start. Fired, it charges from then until its recharge
  (`Projectile_Fire_Recharge_Seconds`, 30 where none, 0.1 at least) is over.
- **Firing** at a unit or squadron, it must be charged to 0.99; enabled (outside a skirmish always; in one, while its
  player's team holds an upgrade of a type that is a skirmish superweapon or enables special weapons); and able to be
  fired at what is picked: a unit or squadron that lives, no build pad, and of no player of its own team, of a
  category it may be fired at (`Special_Weapon_Valid_Targets`; any where it names none; a squadron's are its first
  fighter's, none where it has none). Its type must name a projectile, the first of its `Projectile_Types`. What
  stops it is answered, in the reference's words. In a skirmish, firing takes the upgrades that let it fire.
- **Pulses.** It fires its pulses (`Projectile_Fire_Pulse_Count`, 1 at least), the first at once and each
  `Projectile_Fire_Pulse_Delay_Seconds` after the last, at its target (a squadron's first fighter); once the target is
  dead, or a squadron with no fighters, the pulses left are dropped. A pulse is launched as a unit's shot is, from
  where the weapon is, heading 0: with no bonus to its damage, the hardpoint it aims at picked by its type's
  priorities, no arc to keep to and no spread, and no unit named as the shot's, so it reveals no one.
- **Its turn.** At the end of each step, once the projectiles' modifiers have run down, each weapon fires the pulses
  due; one charged again and enabled is ready, and says so (`specialWeaponOnline`).

What a player fires at will is in The world: players' commands, and a campaign's placed in The world: a campaign's
battle. The sounds announcing it firing and ready (`announce`) are the client's.

Claude's calls, for the owner to change:

- `spacegunner.js`'s gunner seats come with Space Battlefront (`spaceshooter.js`), the only file that uses them, not
  with special weapons as the [[Hand-off]] had them.
- A special weapon fires as a shooter that is no unit, where the reference hands `launch` the weapon itself, made to
  look enough like a unit; its events name it by its place among the world's and its target by number.

## The world: tactical superweapons

`tactical_superweapon.rs` and `tactical_superweapon_turn.rs` are `tacticalsuperweapon.js`'s `TacticalSuperweapons`: a
Death Star brought to a campaign's battle, which closes on the planet's stand-in on the map and, ordered to fire,
destroys it and the planet.

- **Installed.** A battle that has them is given its planet (its type, and whether it is destroyed already), the team
  defending it and the map's targets (`DUMMY_TACTICAL_SUPER_WEAPON_TARGET`) in the map's order, none once the planet
  is destroyed. Then every standing unit of a type that is one (`TACTICAL_SUPER_WEAPON`) is taken, and each made
  after; one made from hyperspace does not jump.
- **The planet** may be destroyed while there is one, it stands and its type does not forbid it
  (`Planet_Is_Destroyable_By_TSW`). Until then no superweapon closes, fires or takes an order.
- **Placed.** On its first turn a superweapon is set, turned to 0, on the line from the nearest standing target not of
  its side to where it stands: at its attack distance (`TSW_Attack_Distance_From_Target`) where its player's team
  defends the planet, else at its start distance (`TSW_Start_Distance_From_Target`), and left where it is where that is
  0 or less. Its height is the target's where its type says so (`TSW_Start_Pos_Match_Targets_Z`), then raised by its
  `TSW_Z_Adjust_Relative_To_Target_Pos`. A defender is in range at once; any other closes on the target. With no
  target it stays, turned to the map's middle.
- **Closing.** Turned to its target, it gains its thrust (`Max_Thrust`) in speed each step up to its fastest
  (`Max_Speed`, with its bonuses and modifiers) and moves straight at the target; once it stood within its attack
  distance at a step's start it is in range, and loses its thrust each step to a stop. At full speed it is warned of
  as it passes 60, 30, 15 and 5 seconds from range, and again on coming in range.
- **Orders.** A player's order to a superweapon of theirs that stands, taken while the planet may be destroyed, is
  carried out at the next step, where the superweapon stands and is theirs yet: an idle one closes, one in range
  fires.
- **Firing.** One in range fires at its standing target: the camera turns to it, it powers up for its
  `TSW_Power_Up_Countdown_Seconds` (30 steps a second), its music plays (`TSW_MusicEvent_Activation_Start`), and the
  battle's victory is held back until the firing ends. Turned to the target, its attack plays out for its
  `TSW_Attack_Anim_Duration_Seconds`; then the target is destroyed where it stood, with an explosion picked at random
  from its type's `Death_Explosions`, and the planet with it where it stands yet. Its
  `TSW_Explosion_Debris_Creation_Frame_Delay` steps later, what the target's type leaves (`Death_By_TSW_Replacements`)
  is put down where it stood, and its `TSW_Post_Destruction_Wait_Frames` steps after that the controls show afresh,
  the music stops and the victory is let go. A target that falls before it is destroyed leaves the superweapon idle.

What comes with later slices: with a campaign's battle, whether the planet's fall wins it (`destroyPlanet`,
`requestVictory`) and a saved battle's superweapons (`restoreTacticalSuperweapons`); with scripts, asking whether one is
ready and firing it (`Is_Tactical_Superweapon_Ready`, `Fire_Tactical_Superweapon`); with the AI, leaving superweapons
out of its orders (`noAI`, which the AI reads from the records). Its sounds, animations, camera, voice, music and
controls (`tacticalsuperweaponhud.js`, `tacticalsuperweaponcamera.js`) are the client's: the world tells them as
events.

Mended, as [[Perfect, and Better Than the Source]] has it, and mirrored by the comparison:

- A defender in range at once knows its target's type, as one that closed on it does. The reference left it unknown,
  so what the target leaves was never put down.
- A firing cut short, its superweapon fallen or its target fallen before it fired, ends as a finished one does: the
  controls show afresh, the music stops and the victory is no longer held back. The reference held it back for the
  rest of the battle.
- A fallen superweapon neither closes nor fires. The reference's would where a script asked, its controls and music
  starting for a dead Death Star; the comparison found one closing.

Claude's calls, for the owner to change:

- A squadron is never taken as a tactical superweapon, where the reference's `add` would take one of a type with the
  behaviour: a superweapon is placed, turned and moved as a unit is, which a squadron is only through its fighters.
- The targets are the manager's own, by their place in the map's order, with where each stood and how it was turned
  and scaled, where the reference keeps the map's objects; what the reference hands its battle's hooks (`camera`,
  `music`, `voice`, `replace`, `resetHUD`, a target's `remove`, `destroyPlanet`) the world tells as events.

## The world: fields

`fields.rs` is `sim.js`'s `addField`, `fieldsNear`, `ionFieldAt`, `inIonStorm`, `updateFields`, `randomHardpoint`,
`hazardous`, `inHazard` and `clearOf`, with `orders.js`'s `fieldPassed` and the fields in its `obstacleAt`: the
asteroid fields, nebulae and ion storms on the map.

- **Made.** The host makes each of the map's fields as the page's `placeMap` does (`field_of`, `addField`): a map
  object of a type that is an asteroid field, a nebula, an ion storm or more than one at once (`Is_Asteroid_Field`,
  `Is_Nebula`, `Is_Ion_Storm`), reaching its type's `Space_Obstacle_Radius` by the object's scale; none of another
  type, or reaching no further than 0. The world keeps them in the map's order.
- **A unit's turn among them.** While the battle has fields, a player's unit looks at them every quarter second after
  its garrison's turn, its first look a share of one on by its number (0.03 seconds for each of its number's remainder
  by 8): which kinds of field its middle is within, the edge counted in. A unit of the neutral side never looks.
- **Nebulae.** In a nebula a unit's abilities are held until Nebula_Ability_Disable_Time (5) seconds after its last
  look in one. On entering one, each of its abilities in play is switched off, a fighter's through its squadron, but
  those a nebula keeps (hunts, lures, lucky shots, deploying troopers, self-destruction, sprints, ion cannon shots,
  spoiler locks, maximum firepower and stim packs). While held, no ability starts (The world: abilities in play), and
  the blasts units set off by themselves are passed over (The world: the step).
- **Ion storms.** Each time a unit's shields come due to recharge, it notes whether it stands in an ion storm. From
  when they came due in one, until Ion_Storm_Shield_Disable_Time (5) seconds after or until they come due outside one,
  the storm holds its shields: a hit passes them by to the hull, first switching off its defence where it is in play,
  and a defence is refused.
- **Asteroids.** A ship that asteroids harm (`ASTEROID_FIELD_DAMAGE`, on a frigate's, capital ship's or super capital
  ship's layer), that moves and is out of hyperspace, is struck at each look among asteroid fields: for each one it is
  in, eight draws (a quarter second's steps), each a strike at Asteroid_Field_Damage_Rate (0.2). Where any strike, each
  deals Asteroid_Field_Damage (20) as `Damage_Asteroid`, while the ship lives, to a hardpoint drawn (where its hull is
  held to its hardpoints, the first that can fall and stands, looked for on from one drawn) or else the hull. Where
  they strike and whether they show (not again for 0.6 to 1.2 seconds, drawn) are drawn as the reference draws them.
- **Harm.** A field harms a unit or squadron (`hazardous`) where it is an asteroid field and the unit's lead (a
  squadron's first fighter) takes their damage, or an ion storm and the lead has shields; but not where any of its
  kinds is one its order (a fighter's, its squadron's) flies through (`fieldPassed`: 4 asteroid fields, 8 ion storms,
  16 nebulae). A unit or squadron stands in harm (`in_hazard`) inside one, its edge left out.
- **Clear of them.** A point is moved clear of the fields that harm a unit or squadron (`clear_of`): up to six times,
  the first such field, but one of a kind given to pass through, whose radius and half the room the unit keeps (its
  radius, else 40, and 60; a squadron's radius is 60) reach the point pushes it straight out from the field's middle to
  its radius and that room, within the map; from the very middle, out away from the map's middle. A safe move's spots
  are moved so (The world: group orders), and so is the point a hunt searches (The world: orders and ships' movement).
- **Attack spots.** A spot near a target is kept from a ship (`obstacleAt`) where it falls within a field's radius and
  the ship's room, each field taken as the first of an asteroid field, an ion storm and a nebula it is: but not one of
  a kind the attack flies through, an asteroid field that does not harm the ship, nor one of a kind the ship or the
  target stands in already, its edge left out (The world: attacks and forces).
- **Routes.** The path finder steers ships round the fields that harm them ([[Paths]]).

What comes with later slices: with scripts, telling them an ability was cancelled (`Unit_Ability_Cancelled`). The
sounds and debris of asteroids striking, and how fields look, are the client's.

Claude's calls, for the owner to change:

- The fields a unit stands in are found by looking through all of them, where the reference files them in cells of
  1,024 (`fieldsNear`). The two find the same fields, save that the reference never finishes filing one of endless
  reach.
- The path finder is given the fields with which are nebulae, as the reference's battle thread reads its own when it
  finds routes itself (in Node and with `?pathsync`). Its route thread's copy leaves out which are nebulae, so there a
  ship standing in a field that is a nebula too still steers round others that are nebulae ([[Paths]]).

## The world: swarms

`swarms.rs` is `sim.js`'s `spawnSwarm` and `updateSwarm`, with the swarms buzz droids make in `ability_use.rs` and
those passed over as a hurt ally in `ability_auto.rs`.

- **Made.** Buzz droids whose spec names a type the database has (Object_Type) make a swarm of it at their point, for
  the unit's player, facing as the unit faces; of a squadron, its first fighter's alone. Where the type makes a
  squadron, or nothing, it is made as it is. A unit made takes its swarm from the spec: the reach it chases within
  (Chase_Radius), its damage radius (Damage_Radius), the damage a second it deals each enemy (Enemy_Damage_Per_Second)
  and takes itself (Own_Damage_Per_Second), each 0 where unset; and its speed, its type's Max_Speed (1 where unset) in
  steps a second by Object_Max_Speed_Multiplier_Space. Otherwise it is a unit as any other of its type.
- **Its turn.** After its abilities' turn, while it lives: it loses its own damage for the time, where that is above
  0, and dies, as no one's kill, at none left. Then, where it deals damage above 0, it goes for the nearest enemy
  within its reach: alive, out of hyperspace and limbo, one that may be targeted, and a player's of another team; of
  those as near, the last. It turns to face it and flies at it by its speed, until half the enemy's hit radius off.
  Then each such enemy within its damage radius and their hit radius, the units a sting's kill makes among them, takes
  its damage for the time as `Damage_Default` from its player, past the shields; where it lives, a draw below six
  times the time throws sparks, at two points drawn.
- **Helping droids** go to no swarm as a hurt ally (The world: the step).

What comes with later slices: a saved battle's swarms. Where sparks fly and how they look are the client's.

## The world: players' commands

`commands.rs` is `commands.js`'s `execute`, and `player_special.rs` is `superweapon.js`'s `factionWeaponIndex`,
`playerSpecial` and `specialTargets` with `sim.js`'s `assignManual`: what a player sends the battle, and what each
answers (nothing, an ability used, or why not).

- **What a command names.** Units, fighters and squadrons by number, a live one only, 0 naming nothing; each command
  acts on those of the player's own. Its points are held within the battle, and its numbers not finite are taken as
  0. Ordering any to move, face, attack or guard first stops the hunt of those hunting.
- **Moves** (`move`) order those that move or are armed, and squadrons: attacking on the way, added after moves under
  way, or fast, each at its top speed and, but for an attack, through every field (The world: group orders). Placed
  (`formmove`), each that moves goes to its own point, a ship to face the heading given there.
- **Facing** (`face`) turns the player's ships (units that move, but structures): their queues dropped, each waits
  facing the heading, folded to within a half turn.
- **Attacks** (`attack`) are at a unit or squadron of an enemy, or of the map's that would come back, and no build
  pad; at the hardpoint of it at the place given, where it has one (The world: attacks and forces).
- **Guards** (`guard`) are of an ally named, else of the point; one named that is not an ally's does nothing.
- **Stops** (`stop`) end the hunt of ships on a layer (`Space_Layer`) alone, then stop all named.
- **Repairs** (`repair`) are of a hardpoint, by its place, of a station of the player's team; one not taken (The
  world: the step) answers "Nothing to repair".
- **Abilities** (`ability`) are used, or stopped, by those named that hold one of the kind: at the unit or squadron
  named (one not found answers "Not a valid target"), else at the point given, else at nothing; one switched on at a
  unit beyond its reach closes on it first. Used where any took it, else the first refusal. `auto` sets whether the
  first of a kind of each named, a squadron's fighters each, fires by itself, where it may (`Supports_Autofire`);
  `autofire` sets it for every such ability of all the player's units, and a human's choice for those made after.
- **Beacons** (`beacon`) are of the faction's type ([[Tactical]], beacons), at the point and height given, once the
  wait since the player's last is over; one placed is told as an event.
- **Building** (`build`) asks for a type at a builder the player may build at, 1 to 5 times (a whole number from 32
  bits), until one is refused; why is answered where it was asked for once. **Cancelling** (`cancel`) takes from a
  queue of the player's (named from their number) the type at the place given, else its last of the type.
- **Reinforcing** (`reinforce`) calls in a type waiting, by name, at the point, facing the heading; why not is
  answered (The world: hyperspace and reinforcing).
- **What a player fires at will** (`playerSpecial`, `special`): where their faction names a special weapon
  (`Standalone_Space_Maps_Special_Weapon_A`'s `Special_Weapon_Index`, -1 where none), theirs of that index on the
  field, fired at the unit or squadron named where it may be fired at it ("Not a valid target" else), what stops it
  answered (The world: special weapons). Else, for a faction that gains from corruption (`Benefits_From_Corruption`),
  the first live station of their team and its first hardpoint fired by hand (`Requires_Manual_Target_Assignment`):
  set on the unit named where that hardpoint lives and is not set already, and the unit (a squadron's first fighter)
  lives, is an enemy's of a player, is seen by the station's player and is borne on; "Not a valid target" else. Once it
  has fired its volley the hardpoint is let go, and its setter waits its `Manual_Hardpoint_Firing_Cooldown_Secs`, to a
  thirtieth of a second, until it shows charged again (0 with no such hardpoint, or one destroyed).
- **What it may be fired at** (`specialTargets`), for the client to show: a special weapon's, as it may be fired; a
  station's hardpoint's, a live unit (a squadron's first fighter) of a player not of the station's team, no build
  pad, that the hardpoint is not barred from.
- **Leaving** (`left`) marks the player as gone; asking to **retreat** (`retreat`) is a campaign's battle's.

What comes with later slices: reading commands off the wire and checking who may send them, with the room and
`protocol`. Asking to retreat is handed to the campaign's battle, which holds the retreat (The world: a campaign's
battle fought).

Claude's calls, for the owner to change:

- Commands are typed (`Command`) and answered as typed (`Answer`), a refusal kept as what refused it (`Why`) for the
  client to word, where the reference answers in English; the comparison words them as the reference does.
- An ability's point is taken on the plane, the height a command sends left out: no ability ported reads it.
- The world keeps its beacons from the start (`beacons`), where the reference makes them at the first one placed.
- A special weapon is found among the world's by its player and index; the reference also passes over one fallen,
  which none ever is.

## The world: a campaign's battle

`campaign_battle.rs` is `campaignbattle.js`'s `placeCampaignBattle` and `markers`, the steps `main.js` takes after it,
and `superweapon.js`'s `placeCampaignSpecialWeapons`; `campaign_fleet.rs` and `campaign_layout.rs` are its `shipClass`,
`flagshipRider`, `ridesFlagship`, `flagshipScore`, `pickFlagship`, `splitForCap`, `smallCraftOrder`, `groupSize` and
`arrange`; `campaign_result.rs` is its `spaceVictoryRelevant`, `sideBeaten` and `battleResult`. The galaxy hands the
battle (`CampaignBattle`): each side's team and what it brings, by gid, type, company, name and whether it leads the
fleet (its pathfinder); the defender's station and orbital structures; a linked battle's hero; the upgrades each
faction carries; and the planet, its owner and its special weapons.

- **Markers** are matched by name in capitals, each run of spaces and underscores one space. The defender's anchor is
  the first Defending Forces Position, else the middle; the attacker's the Attacker Entry Position nearest it, else
  across the middle from it (2,000 west of a defender in the middle). The retreat goes back along the first entry
  marker's turn, from that marker. A linked battle shown as a cinematic holds hyperspace (The world: hyperspace and
  reinforcing).
- **The defender's station** stands at a Space Station Position the battle's stream draws, else at its anchor, facing
  as its marker does (0 at an anchor without one), and is its team's station. Its orbital structures stand each at the
  next Orbital Special Structure Position; one without a marker is not made.
- **Each side**, the defender's first, then the attacker's, is played by its team's first human, else its first
  player. A company's type crosses space in its transport, carrying it. What takes the field: in a linked battle, the
  attacker's hero it is fought for, else its pathfinder where the battle asks, with its tactical superweapons; else a
  fleet with a pathfinder, its pathfinders and superweapons; else, under the faction's Space_Tactical_Unit_Cap (none at
  0 or below), what costs less than 1, then one of each type while it fits, then each type's share of the room left,
  then any that fit. The rest wait as their owner's reinforcements, a company carried on arrival.
- **Lined up** about the anchor, facing the other side's: supers on the anchor; the first group (capital ships, else
  corvettes and frigates, else small craft) in rows a cell apart; the next screening it in an arc; small craft leading
  farther out, bombers and fighters in pairs; transports in rows behind. Each ship is 30 each way, as the reference
  makes one without a model. A super stands at the map's Death Star Position, where it has one. The attacker's jump in,
  but tactical superweapons.
- **The flagship**, where a side has a ship fit to lead, is the best of those made by hull and shields, with its
  modifiers and its player's adjustment (no company's ship, squadron or super). It is marked where a company rides, or
  could ride, aboard. A company all of whose units ride aboard (`Attach_To_Flagship_During_Space_Battle`, with no ship
  of its own nor a model in space) is not made: the flagship takes its riders and their bonuses. Another company's
  ship takes its bonuses, but for its riders', which go to the flagship where there is one.
- **Then** each team without a place to bring reinforcements in is given its anchor, facing as its marker does, else
  toward the middle, and the population is counted. Opening the battle (`open_campaign_battle`) also weighs its two
  sides for an overrun (The world: the step), places the planet's special weapons for its owner's first human, else
  first player, else for a side of the owner's faction added for the map, and gives the upgrades the galaxy carries
  that a faction's players lack: before the station, all but those that raise one; after it, those too.
- **What is called down or built** in the battle is kept with its type (`note_built`).
- **The result** (`battle_result`): the ships not made; each made that lives, on the side it came for (the neutral
  side's is none of the world's teams), and has not lost a whole team; of each side's squadrons of a type, the fighters
  left filling the first in turn, each kept while filled to the refill share (`Squadron_Refill_Threshold`, a half
  where unset); of those waiting, each still waiting, else the first of its type called down and not yet counted,
  while it lives; the orbital structures not made or living; the station, and its level (as raised, else its type's
  Base_Level); and who won. A linked battle hands back the first live station of a player. A team is beaten
  (`side_beaten`) when nothing of its players is left that is Victory_Relevant or Space_Victory_Relevant, but pads.

A ship or squadron that retreated (`retreated`) lives on in the result: a whole team lost does not count against it,
and a squadron that retreated counts all its members. The world keeps what retreated by number, with a squadron's
type and its count of members, once the dead are dropped, as the reference's book keeps the entity.

What comes with later slices: the rest of a campaign's battle (`spacecampaign.js`: the treasury, power overrides,
victory and auto-resolve); giving the attacker its entry markers (`giveEntryMarkersToAttacker`) with the map's
markers as objects; the AI's pool of those waiting (`aiPool`) with the AI; and Space Battlefront's survivors (`split`,
`parentModeDeaths`) with it. The room
hands the galaxy's battle to the world and its result back ([[Galaxy]]).

Claude's calls, for the owner to change:

- `forceKind`, `companyTransport` and `giveFreeUpgrades` moved from `galaxy` to `tactical`, which both battles read;
  `galaxy` re-exports them.
- The battle comes typed (`CampaignBattle`), its types by their place in the database, and the book (`CampaignBook`)
  keeps no anchors: the reference keeps them for its intro, which is the client's.
- What is called down is kept with its type from the event (`Event::Built`'s `unit_kind`), as the reference keeps the
  entity, which outlives the world's lists.
- The flagships and their riders are the world's (`flagships`, `flagship_riders`), where the reference marks the
  entity.
- The black market's holds (`held_back`) are the caller's to set.
- A player's room beyond the population (`pop_extra`) is not a number until first counted, as the reference leaves it
  unset.

## The world: a campaign's battle fought

`campaign_play.rs` and `campaign_retreat.rs` are `spacecampaign.js`'s `spaceRetreat`, `startCinematicRetreat` and
`stepCinematicJumps`, with `sim.js`'s part in a retreat (`pursuit`, and the retreat's hold in `damage`, `updateSome`
and the scans). `CampaignPlay` holds what the reference's battle thread keeps beside its world: the attacker's and
defender's teams, the campaign's rules for retreating, the retreat ([[Tactical]], Retreats), victory, the cinematic's
jumps, and what is told for the client (`CampaignTold`: sounds, the retreat's camera and line, a story's events). Its
`step` follows the world's: the retreat's, then the jumps.

- **Who may retreat**: the two sides' players, of the factions the galaxy names where it names them. A side is
  stopped by an enemy's interdictor this step (3), a unit of its own that prevents retreats (4) or a tactical
  superweapon of its own (6).
- **What goes**: each live unit and squadron of the player's that is no structure, pad or station, not under
  construction nor jumping, that jumps to hyperspace (its type does, or a fighter's squadron's, or one of a
  squadron's live fighters'), and is no ship whose engines have all fallen.
- **As it counts down** what goes holds its fire, cannot be targeted and idles; a cancel lets it fire and be targeted
  as before. Damage to it is scaled by its faction's Space_Retreat_Units_Damaged_Mod_Factor, and enemies pursuing go
  at their faction's Space_Retreat_Pursue_Max_Speed_Mod_Factor (ships' and fighters' top speeds).
- **Flying out**, it takes no damage, its units take no turn and no scan, and they turn to the retreat's way (west
  where the battle gives none). The flight lasts 450 frames with ships and a live station, 150 with ships alone,
  300 with the station alone; with neither it ends at once. Ships move along the way; a squadron's fighters fly by
  themselves. A ship let go plays its SFXEvent_Retreat_Engines_Jump, else its faction's
  SFXEvent_Exit_Into_Hyperspace, at its place (a squadron's first fighter's). The station blows up with its
  Retreat_Self_Destruct_Explosion, raised by its Ranged_Target_Z_Adjust, and is killed.
- **The end** lets go of the tactical superweapons' hold on victory, and the first enemy side's team wins (kind 12,
  210 frames). What went is gone (`retreated`), the rest lost.
- **A cinematic's jumps** (`start_cinematic_retreat`): each live unit and squadron of the player's that is no
  structure, pad, station or under construction jumps the seconds given after now, the faction's
  Space_Retreat_Unit_Increment_Wait_Frames apart; until then a ship cruises along its heading at 8.125 a frame, then
  goes at its faction's Space_Retreat_Flight_Move_Increment (500 where unset), its sound played, and is gone after 90
  frames.

What comes with later slices: victory, auto-resolve and the result with the treasury; a story's hold on victory
(`tacticalStory.disableDepth`), its retry and its events with the scripts' host; a saved retreat taken up again with
saves; the AI's reading of the defender (`defenderTeam`) with the AI.

Claude's calls, for the owner to change:

- What the reference plays for the player on its page alone is told for the player named; the room serves each
  player their own. A player is local to the room where they are human, as in the reference's network game.
- A battle whose retreating side has no enemy ends with no winner, where the reference fails; the galaxy never hands
  a battle of one team against itself.
- Victory offers no retry; the story that asks for one comes with the scripts' host.
- What retreated is kept by number on the world (`retreated`), where the reference marks the entity.

## Checked

20,300 random grids through the reference's own `hitgrid.js`: play areas of every size, a cell wide, none and
reversed; up to 60 units, inside, on cells' edges, at -0 and far off the area, reaching 0, -0, below 0 and up to
20,000; a single list and up to seven teams' lists, with units of no team, of teams not filed and of each; every cell
of the area and three around it, each unit's own and 20 far off, in every list. And 20,300 random runs of up to 400
shots launched, ended and stepped through the reference's `shots.js`, with lives below 0, 0, not a number and missing,
teams and none, homing and not: the row given, the homing count, the row as launched and an ended row's team. 26,113,850
checks, no difference. 4,000 random grids of extreme input (centres, reaches and areas not numbers, infinite and of
10^300), against what the grid finds by its definition: 4,415,219 lookups, no difference and no failure. Each of 17
changes to the port was caught; four that cannot change a result (the block a column wider, no block, every unit kept
by its reach, none) changed none.

100,000 random squadrons through the reference's own `fighterdecide.js`, with its sine and cosine taken from `libm`:
every mode, with and without a route, a player or a target, closing and not; fighters on and about their points and
routes, numbers not a number, infinite, 0 and -0, strays of 0 and below. 2,845,780 checks, no difference. Each of 22
changes to the port was caught; one that cannot change a result (a pitch of -0 kept, not made 0) changed none.

100,000 random runs through the reference's own `fighterflight.js`, with its sine, cosine and arc tangent taken from
`libm`: up to five fighters flying one to four steps, of every kind of turn, looping and flipping, steering clear, at
the map's edges, and up to six obstacles posed and scaled, with look boxes (some on a look's very edge), meshes and
neither, filed in the cells of the fighters near them. 3,300,363 checks, no difference. Of 44 changes to the port,
43 were caught; the one missed changes a result only where a look grazes a box's edge within 10^-9.

60,000 random databases through the reference's own `abilities.js`, read by its `loadGameData`: unit files of up to
four units, some variants of others and in loops, with Unit_Abilities_Data and Abilities blocks, empty ones and
others' elements among them; abilities of every kind and none, in any case and with letters past plain capitals (ß,
ÿ, µ, é); modifiers and flags written every way, numbers not numbers and infinite, values given twice; specs named in
any case and spacing, by a type or a parent, with no Name and with a small `name`; projectiles and types of other
tags set off and shot; automatic laser defences in every style. 6,191,411 checks, no difference. Each of 52 changes to
the port was caught, by the quick run too, but one that cannot change a result: looking for a spec in each parent's
nearest blocks, which visits the same blocks in the same order. The comparison is kept in `tools/compare`
(`space-abilities`).

20,000 random databases and setups through the reference's own `World`, `Team`, `Player` and `spawn`, read by its
`loadGameData`, with the steps of `spacebattleworker.js`'s `setUp` that need no model: hardpoint and unit files of
ships, pads, stations under their tag in any case, projectiles, upgrades and squadrons; factions with and without a
neutral one; constants whose multipliers are 0, 1 and a half; values not numbers, infinite and past the largest number;
incomes, heals, weapon swaps, unit abilities and automatic laser defences; teams of factions the database lacks, players
with adjustments, campaign tech levels and caps, map objects of types and owners there are not; then units killed and
made after. Each unit, its hardpoints, weapons, income, heals, build list, garrison, capture point, abilities' states
and bonus, each player and team, and the random stream: 14,227,207 checks, no difference. Of 78 changes to the port, 75
were caught: 71 by the comparison (69 by its quick run), and four more by the crate's tests alone, as no random database
reaches them: the craft scale, 1 in every battle until Space Battlefront; a build list naming a faction; a team's bit
past 31; and a map object's height not a number. The three missed cannot change a result: trimming again two values the
reader has already trimmed, and holding to 180° the half of a cone whose width is held to 360°. The comparison is kept
in `tools/compare` (`space-world`).

25,000 random databases and setups through the reference's own `World`'s `damage`, `kill` and `respawnDue`, made as
the first slice's are with constants for diminishing firepower, depleted shields, armour and bounties added, then up
to 16 steps, in some cases after bounties bought and kills by players: hits of every damage type on units and their
hardpoints, worth 0, less, not a number and without end, by players and units there and not, by projectiles that
diminish, drain energy and put on combat mods, held off the shields or the hull, dealt by scripts; kills by players,
the neutral side and nobody; units invulnerable, out of the battle and that cannot die; time passing, map objects
coming back, bounties bought and turned off. Each unit with what hits left on it, each player's credits, bounty and
counts, the world's events, the map objects waiting and gone, the winner, the alerts and the random stream:
18,791,364 checks, no difference. Of 98 changes to the port, 92 were caught: 76 by the comparison (51 by its quick
run), and 16 more by the crate's tests alone, as few random cases reach them or none: a script's hit through
invulnerability, the shields' wait at its edges, drains by armour, hits on hardpoints that cannot fall or have fallen,
a station's level at its edges, more than 12 that hurt one unit, the fading's and the alert's edges, a map object due
the moment it is asked for, and a heading not a number. The six missed cannot change a result: the two mods only
abilities in play set (hits that do not diminish, the damage a unit takes); a shield generator that cannot fall
counted as standing only while alive, which it always is; the world's own check that bounties are on, which the
bounty book makes again; a neutral killer's bounties, which pay no one, as no player is of the neutral side's team;
and combat mods' factor asked of none, which is 1.

25,000 random databases and setups through the reference's own `World`'s `bonusSource`, `takeBonuses`, `giveBonus`,
`refreshBonuses` and `tickBonuses`, made as the second slice's are with combat bonus abilities and sight modifiers on
ships and upgrades, in every way the reference reads them (each bonus, stacking categories, activation styles,
Initially_Enabled, the types and categories they apply to and exclude, a faction of their own, a unit unique to its
type, sources that apply to themselves), then up to 20 steps among which sources are offered, held by units there and
not, as aliases and carried, story powers are switched and the step's turn for bonuses is taken. Each unit's combat
modifiers, their count and each kind's sum, and each holder with its hosts and the live units it gave to: 22,241,801
checks, no difference. Each of 53 changes to the port was caught: 47 by the comparison (39 by its quick run), and six
more by the crate's tests alone, as few random cases reach them or none: a unit made, or a story power switched, while a
holder's unit lies dead and the step has yet to forget it; a story power looked up by the faction a bonus reaches rather
than its giver's; two units carrying one type's sources told apart; and a holder whose unit died keeping what it gave.

25,000 random databases and setups through the reference's own `World`'s `updateSome` and `updateUnit` (the scan,
moving, firing and the units a unit launches left out), `applyUpgrade` and the end of projectiles' mods, made as the
third slice's are with heals, incomes and their modifiers on units and upgrades, capture points and build pads of
factions named and not, units that fly by and the constants a turn reads, then up to 20 steps among which, in the two
cases in five with no ability in play, the units take their turns: energy and shields coming back and paid for, hulls
and hardpoints held together, heals of one unit and of many by types and categories, incomes with their modifiers by
category, switched by hardpoints and reversed, points taken, contested, kept and lost, fly-bys and scans drawn and who
hurt a unit fading; with upgrades taking effect and projectiles' mods running out. Each unit's energy, shields and
timers, its income's rate, its capture point and pad's holder, each team's income modifiers, the world's events and the
random stream: 21,932,576 checks, no difference. Of 134 changes to the port, 130 were caught: 105 by the comparison (63
by its quick run), and 25 more by the crate's tests alone, as few random cases reach them or none: fadings due the very
moment and faded to none exactly; energy drained below none and recharge mods, which abilities in play set; shields'
generators and the defaults of the held cap and the energy they cost; a fallen hardpoint with health on it, as a
station's upgrade leaves one; a scan due the very moment; five of the projectile mods' end; heals of hardpoints that
cannot fall, of `ALL` and `HERO`, of a whole hull over a hurt hardpoint, and the shares a heal reads past whole and of
fallen hardpoints; an income modifier switched by a fallen hardpoint, an enemy's, and a category's shortened interval;
an upgrade that raises the station and an upgrade's bounties. The four missed cannot change a result: the hardpoints'
share where none stands, which sums none; a heal reading a unit's name with no types or exclusions to find it in;
trimming again a name the reader has already trimmed; and the largest of a category taken past a NaN, which a modifier's
value, finite as read, never is.

25,000 random databases and setups through the reference's own `useAbility`, `tickAbilities`, `addStatus` and
`refreshMods` (`abilities.js`), through its `World`'s `updateSome`, `damage` and `kill`, made as the fourth slice's are
with abilities of every kind on the types, their specs, mods and flags; then up to 20 steps among which, in the three
cases in five whose abilities are all of kinds ported, the units take turns and use their abilities, on and off, most by
their places among the units that have them, at enemies, units and points: switches, boosts and defences, weakenings, a
focus of fire, pings, corruptions, buzz droids, tractor beams, leeches, blasts, self-destructions, jamming, lures,
interdictions and swaps. What each use answered; after each step every unit with statuses, with them and the mods they
set; and at the end each unit's abilities, statuses and mods, its cloak, what it is set on and when it was jammed, the
places shown, the units interdicting, the world's events and the random stream: 24,273,308 checks, no difference. Of 151
changes to the port, 147 were caught: 110 by the comparison (50 by its quick run), and 37 more by the crate's tests
alone, as few random cases reach them or none: reach and jamming at their very edge, a weakening reaching past its
targets' edges and its default reach, the types a spec names, a gravity well fallen, the black market and story powers,
a barrage's reach, a beam's owner set on a new target, a lure's count, a stealth ended by aiming another ability and two
statuses of a kind from two sources; buzz droids passing over what cannot be targeted, ties and a swarm sent instead;
statuses ending the very moment, drains held at none, the damage buzz droids do, past shields and for their owner, and
their sparks' rate and draws; a blast firing once; a tractor beam's and a leech's reach and the dead they let go, and a
leech's default drain; engines stopped by a drain, for how long and only where it drains; and boosts and interdictions
switched off by the hardpoints they need, a boost only once no engine stands. The four missed cannot change a result: a
status's weapon delay and shield regeneration, which no status sets; a status put on a dead unit, which nothing does;
and a tractor beam's turn going on once it let go, as letting go has already ended it.

25,000 random databases and setups through the reference's own unit grid (`updateBegin`'s, `near`, `nearestUnit`,
`unitsAround` and `seekTarget`), `scan`, `holdScan`, `updateVisibility` and `firedOn` (`sim.js`) and `ScanAhead`
(`scanjobs.js`), made as the fifth slice's are with targeting priority sets (ranks of types, categories and
properties, some not numbers, and exclusions) named by the types, stickiness, and constants for the fog's cells and
regrow time, low health and jamming, under fog and not, lifted for some teams; then up to 20 steps among which, in the
three cases in five whose abilities are all of kinds ported, units scan in their turns and out of them, are ordered to
attack and held from opening fire, teams are held calm, sight is worked out, units are shown by firing, and the grid is
asked about points near the map's objects. After each step that scans or works sight out, each unit's sight, target,
enemies and when it may next pick; after each look, what the grid found; and at the end each unit's sight (who sees
it, who has, who last saw it where and when, and whom its firing showed it to), its order, enemies, target and holding
from fire, the grid's count, reach and span, the sight's timer, the teams held calm and the fog lifted: 26,277,612
checks, no difference. Of 121 changes to the port, 113 were caught: 73 by the comparison (39 by its quick run), and 40
more by the crate's tests alone, as few random cases reach them or none: the reach of a revealed place, of a unit's
sight, of a firing's cells and the regrow time at their very edges; a cloaked unit's revealed places, firing and
memory; a unit seen from as far as its hit circle reaches, and a firing shown again; the nearest of equals and above
the plane; a homing shot's jamming and scan at their edges, in height and as far as a unit may have moved; the scan's
timer and reach at their edges, the neutral side's armed units, units in limbo or held from fire gathered and not, the
dead and those made since, and every unit where none is filed; an order on a friend while calm, on the dead and on the
neutral side; reach to a target's edge, the low on health at the threshold, ties, a target no longer seen or no target,
a held target's rank, the damage rate's fading and the health hardpoints carry. The eight missed cannot change a
result: holding a lookup's cells to those filed, which only drops cells holding no one; walking the box of cells or the
cells filed, which find the same (two); the nearest search stopping a ring later; dropping a sight's reach not a
number, which sees nothing either way; the gathered lists' pad, as units stand where they were filed when the lists are
gathered; whether the best is low read again rather than kept; and a target weighed against itself, which it never
beats. The reference keeps its priority sets from one battle to the next, so the comparison writes each set in every
case.

25,000 random databases and setups through the reference's own `setOrder`, `arrived`, `updateHunt`, `nearestHuntTarget`,
`huntSearchOver` and `updateShip` with its helpers (`sim.js`), `leadPoint` (`orders.js`) and its path finder, synced as
`updateBegin` does, made as the sixth slice's are with ships' handling (speeds, turning, acceleration, banking and roll,
layers, AI combat power and fire cones), sizes, scales, obstacles and their offsets, and the constants movement reads;
then up to 20 steps, some long, among which units are given orders of every kind, queued and kept, at the map's units
and points, with facings, starts, paces, reaches, formation places and meeting times, fields passed through and groups,
and hunts are switched on. After each step, each unit's order, queue, home, guard, sides, route and where it is, heads
and how fast it goes: 30,194,710 checks, no difference. The reference's path finder takes ages over a ship very fast,
very large or slow to turn or speed up (one case drew a top speed of 485,835 a second), so the cases keep handling,
sizes and obstacle offsets to numbers it searches in time, with odd ones now and then. Of 169 changes to the port, 147
were caught: 86 by the comparison (15 by its quick run), and 61 more by the crate's tests alone, as few random cases
reach them or none: a torpedo's and a fallen hardpoint's firepower, a fire cone's side, its width past 180° and reach at
its very edge, and ties between broadsides; the turn slowdowns' defaults, a turn's share of the rate, a step of no time
and Engines_Disabled_Speed_Modifier; an attack's reach and least distance at their edges and past the target's hit
radius, an ordered reach, an attack move past a dead target, and a formation's lead (a target's course, top speed and
pace, slow and stopped), start, slot and meeting time; a guard's reach and spot at their edges, a charge of no radius,
its facing at its spot and its following at twice its charge's speed; an idle chase's reach and its stretch for a target
after it; a chase's new way once the target has moved half its reach; a hunt's ties, arrival and progress at their
edges, a structure counted twice as far, and a hunt's attack on a dead target given up; a move's point not a number;
routes' legs and last points for ships slower than 1, the speed held to the cap, stopping, braking and turning where it
stands at their edges; and a structure's obstacle offset, a move's goal given the path finder, a route's facing and
fields flown through. Of the 22 missed, 17 cannot change a result: a structure's chase, and a fighter's home and turn
(only a mobile unit moves, and no fighter is made until the squads slice); an idle ship's way home asked only with no
goal, which it has with no target; the facing and parking asked only of moves, whose goal is always ordered and whose
stop is 12; a lead of less than no time, a fighter target counted mobile and a course asked at its first point's very
time; a guard's spot for a unit gone, which the guard has already left; an attack or a search checked as the hunt's,
which only the hunt's orders reach, and the look for any ability on before the HUNT one; an obstacle offset for no
structure, never read; the fields a ship may pass, as the path finder is given no fields until their slice (two); and a
route's last point asked a point early, which is only asked at its end. Five change a result only where no case reached:
a route's slow legs where the path finder's slow is within 1% of top speed and the ship goes at full speed; heading on
along a facing past a route's last point where the path finder gives a point outside the map, where the last point is
exactly the stop ahead, and where the ship would brake or turn for the point 1,000 ahead it steers by; and the group a
ship's order moves, which keeps a route only where a search for a new order finds no way and no detour.

25,000 random databases and setups through the reference's own `updateWeapons`, `updateTurret`, `hardpointTarget`,
`aimHardpoint`, `canBear`, `fireHardpoint` and `launch` (`sim.js`) and the ion cannon and lucky shots of `useAbility`
(`abilities.js`), made as the seventh slice's are with hardpoints' reach and least reach, cones across and up, turrets,
recharges, pulses and their delays, fire rules and restrictions; units' own weapons and their energy per shot;
inaccuracy tables, fixed scatter and the abilities that override it, and firing ahead; projectiles of every category
(some none), speeds (some none), homing turns and scans, blasts and rocket paths; priority sets with hardpoint
priorities and exclusions, the opportunity cutoff, and units held from firing. After each turn, each hardpoint's target
and wait and the own weapon's; at the end, how each unit aims; and every shot launched: 33,996,380 checks over 5,310
shots, no difference. Of 182 changes to the port, 159 were caught: 99 by the comparison (46 by its quick run), and 60
more by the crate's tests alone, as few random cases reach them or none: an arc's bank and pitch undone, a turret's turn
at its very edge and one that turns not at all, reach and least reach at their edges, and a hardpoint's restriction; a
fallen hardpoint neither borne on nor picked, priority sets' hardpoint kinds, order, exclusions and ranks with their
ties, and a target's hardpoint let go of past its reach and 40; the opportunity cutoff at its edge, a held target's
rank, next look and bearing, a dead or far enemy, and ties with the held one; a lead's climb, its circle and its
straight way, an aim that falls out of its arc, a shot fired ahead and its way, and the reach a shot flies; inaccuracy
tables read in order and the widest, and abilities' scatter; a unit that shows itself firing; a pulse at a target it no
longer bears on, and pulse delays and recharges by modes and weapon delay; the own weapon's nearest enemy, its wait
without a target and its energy at cost; and lucky shots' multipliers. None of the 23 missed can change a result: 15
read where a hardpoint sits and faces, which is its unit's centre, ahead, until models (its place, facing, nearest, lead
offset and the hardpoints a unit is borne on by); a yaw asked at a hardpoint's very place; a target's hardpoint let go
of exactly at its reach and 40, which a target it bears on never reaches; a held target that is the attack's, which
comes to that check only where it does not bear; a negative inaccuracy, which strays none either way; a hardpoint that
cannot fall, never picked; an attack's reach looked for before the type's own, which equals it where given; aiming again
at the hardpoint's own target, which fails the same way and draws nothing; and energy held to its cap, which it never
passes.

25,000 random databases and setups through the reference's own `updateProjectiles` and what it calls (`makeHitGrid`,
`shotStrike`, `shotStruck`, `shotFliesOn`, `shotEnded`), `areaDamage`, `delayed`, `detonate`, `instantHeal`, `ionHit`,
`ionStun` and `launchPoint` (`sim.js`), and the barrage, cluster bombs, projectiles set off, laser defence and
self-destruction of `useAbility` and `tickAbilities` (`abilities.js`), made as the eighth slice's are with projectiles
that blast, fall off by tiers, hit late, spare a faction, stun with ions, heal as they go off and leave survivors, and
units with missile shields and jammers. After each turn, every shot in flight (where it is, its way, how far it has
flown and its target) and the waits counted; at the end, each unit as the earlier slices compare it: 34,022,196 checks
over 4,315 shots launched, 633 strikes, 3,061 shots ended, 1,231 blasts, 122 shots at points, 171 ion hits and 77 waits,
no difference. The cases are drawn from the first five seeds: on the sixth, a ship of no size moving makes the
reference's path finder sweep a step of some 10^17 cells, which the port does not ([[Paths]], Claude's calls). Of 184
changes to the port, 166 were caught: 66 by the comparison (13 by its quick run), and 100 more by the crate's tests
alone, as few random cases reach them or none: what shots strike (the dead, the untargetable, the map's neutrals that
come back and those that do not, more than seven teams, a target a shot sets off within, and a unit another shot killed
on the same step); where a shot strikes and the blast it sets off there with its shooter's bonus, and none of no damage;
homing (a jammed target, an aim off the centre turned with the target, a deflector high above, the first of two, a
jammer over a missile shield, a shield of no radius of its own and one switched off, and a target dead with none to
seek); ending (a bolt of no reach, its life run out on the moment, a shot at a point past its reach, of no blast reach
and its survivors' facing, shots that go off at what they were aimed at, the blasts of shots that run out, and a cluster
bomb falling); blasts (an edge reached on the plane, the untargetable, the neutrals named immune, five tiers where none
are named, a tiered blast of no reach, hardpoints beyond reach above and fallen, late hits at once within a unit of the
centre and due on the very moment, as the projectile's damage type and on the shields, and a projectile set off of no
reach named); mending (to whole, the hardpoints' share, a whole hull with hardpoints to mend, what fallen hardpoints
hold it to, heals only where the projectile says so, and the heal's radius, named and not, at its edge); ions (about
where the shot struck, not the neutrals, the stun radius at its edge, no stacking where not said, no stun of no frames,
the slow-downs held between none and 99%, a defence held off and shields held as a stun is about to end); and abilities
(a barrage from the guns that stand, a laser defence's reach where none is named, in three dimensions, and the kinds it
names, and a cluster bomb's twelve). Of the 18 missed, 15 cannot change a result: five read where a hardpoint sits or
the part a hit falls on, which until models is its unit's centre and the hull (the hardpoint aimed at counted only on
the target, kept on a new target, homed on fallen, and within reach on the plane and at all once one is); a dead unit
filed for shots, which a shot passes over; a faction named with spaces, which the XML reader trims; a blast's owner of
no team, as only units of no player have none and the neutral are passed over first; a tier's distance below 0, which
falls in the first tier and comes at once either way; hardpoints hit on after their unit dies and a late hit on the
dead, which damage passes over; a plain bolt's shortcut for running out, as the full check decides after; a shot that
does not home looking for a new target, which only a homing shot steers by; a default shot's going off at its aim taken
as said, as only one that says so takes that step; and a shot at a point fired at its own place, which goes off before
it moves. Every unit taken as a deflector of no radius turns nothing away, and the turn of nothing it puts a homing shot
with nothing to home on through changed no result in the comparison or the tests. Two change a result only on exact ties
no case reached: an aim off the centre where a random spread comes out exactly 0 on one axis, and a deflector exactly
level with a shot across its way.

25,000 random databases and setups through the reference's own `World`'s `Squad`, `spawn`, `kill`, `updateGarrison`
and `deploySquad` (`sim.js`) and `useAbility` and `tickAbilities` (`abilities.js`), made as the ninth slice's are with
fighters among the ships; three squadrons of up to four ships that keep nothing, some missing, their slots placed in
every way the reference reads one and now and then none, some bombers, some flying as a team, a container or another
squadron; two companies of ships, squadrons, a hero and missing types, some with transports; and units that start
with and hold in reserve ships, squadrons and companies, with delays, bones and flyout distances; then steps among
which squadrons are ordered, with queues, and units told to launch. At the end of each case, each squadron (its
fighters, order and queue, target, carrier, place and numbers, and its replenishing), each unit's place in its
squadron, what launched it and what it keeps, what each launch by hand answered, and each unit as the earlier slices
compare it: 42,447,653 checks over 42,662 squadrons (3,071 dead) of 56,116 fighters, 9,253 units and squadrons a unit
launched (884 fighters from bays), 9,190 kept alive, and 2,509 launches by hand (1,245 launching), no difference. Of
179 changes to the port, 168 were caught: 138 by the comparison (72 by its quick run), and 30 more by the crate's tests
alone, as few random cases reach them or none: a squadron's number gone where the world has none; a squadron's name and
a team of itself; a dock setting ships down over a squadron's ship and a supercapital, and its bay's flyout ahead and
round from its heading; a loss's wait where a kind before was not full or the lost one was not; a ship set down on a
ring past 1,500, launched on its bay's last ring with no flyout named, at its flyout point where clear, by eighths, and
none where none is clear, waiting; a lone fighter launched at its unit, sent out held within the map; a hero's space
unit made before it; a story's switch for a squadron's type; an ability aimed at a squadron's first fighter; a super
laser firing, not ready; a fighter recharging that sits out its squadron's use; a lure passing over squadrons that move;
a laser defence shooting down a shot at a place not a number; a friend judged by the squadron ordered against in the
scan and by its first fighter in an attack; and a guard held to twice a moving squadron's speed. The 11 missed cannot
change a result: an ability's kind trimmed again where the reader trims it; a dead squadron's fighters, which it has
none of; a fighter not counted in the way of a set-down, as every fighter is in a squadron; the last bearing of a ring,
the first again; the wait set again where it already was; none left to set down, which placing never reaches; a
fighter's map object, as no fighter is one (twice); a respawned type taken as a squadron, which none is; the host's own
type among those made, which always is; and a squadron's radius of 0, which also comes to 60. The friend check's faults
were made on the scan judging a friend by the squadron, as `scan` and `holdScan` do, which only the tests reach.

25,000 random databases and setups through the reference's own `World`'s `updateSquad` and what it calls (`sim.js`),
made as the tenth slice's are, their squadrons' types given chase ranges, extensions and attack distances and their
fighters strafe distances and turret extents, and among the steps squadrons held from opening fire, put in a dogfight
cell, set upon there and taken out as the fighters' `dogfight` does it. Each live squadron takes its turn each step; at
the end of each case, what each is set on (its mode, what it fires on, its dogfight cell, home, aim and the hardpoint
aimed at, goal, idle cell, chase, route, guard, formation error and the order an automatic attack goes back to) and each
unit as the earlier slices compare it: 42,676,007 checks over 42,127 squadrons (3,155 dead), no difference. Over the
squadrons' turns, 629,160 idled, 142,369 moved and 23,438 fought; 96,017 chased, 11,730 closed out of formation and
1,270 ran in; 125,650 fired on something, 29,397 at a hardpoint; 759,430 kept about an idle cell; 12,402 guarded, 10,838
hunted and 2,402 routes were done; 278 were in a dogfight, and 4,303 attacked of themselves, 4,252 with an order to go
back to. Of 272 changes to the port, 246 were caught: 147 by the comparison (97 by its quick run), and 99 more by the
crate's tests alone, as few random cases reach them or none: replenishing (a dead leader, the wait at exactly 0, a
member made at the leader's height, only those lost made again, the population counted again); what it fires on dropped
where gone or an empty squadron; a lost target given way to a dogfight's enemy in cell 0, as the attack order's own
target; the same dogfight cell, the strafe distance's edge, running in up and across; the guard kept at exactly 150 and
its width, home at 180; an idle cell found afresh only idling where the point moved; a hardpoint aimed at kept for its
own target, and where it is on its unit; the formation error pitched and stacked; a move's queue; a chase numbered anew;
a route's way at its point, done short of 40, passed within a thousandth, and moved only across; the idle grid's odd
rows, ring edges, ties, and the 64th look, which ends the search even where it ends a ring with a free cell, the middle
cell looked at in every ring; the dogfight grid's odd rows as 32-bit whole numbers, its columns, ties, its cells counted
down and its last rows; guns bearing on a mover at the shot's speed a second, pitched, at a point at the origin, on a
cloaked friend and level only; the pick's reach (400 where none is given) and ranges at their edges, what hurt a
squadron by another fighter of the squadron that did, a parked squadron answering only what hurt it, a guarded
squadron's width and what hurt it, one guarded gone, the grid looked through as far as the extension and the width, low
health first (and its share, 0.33), an unarmed fighter's guns never weighed, and what it fires on sticking with its
shields counted, at the time's exact edge, ranked 0 and never excluded; in a dogfight, an ally and a squadron with no
fighters never fought, no answer playing an ion cannon or lucky shot, held or already firing on a live squadron, and an
answer to one whose target is dead; an attack of its own keeping its queue, going back to the order before the first,
standing as before, never to an order left from before an ordered attack, forgetting its home, and alone after where it
goes back to idling. The 26 missed cannot change a result: a cruise only escorts set; a target, twice, and standing
alone, set where the turn sets them again before they are read; a home read only idling, where it is home; an idle
squadron with no point to keep about, which has one; the height of a slot in a squadron not stacked, 0; the first
fighter's own error, 0; a route's done set again where it is; a point not a cell counted taken, which lies in a taken
cell; a column clamped twice; a dogfight cell of -1 left; a squadron in a cell twice or its key without the cell, which
never part (twice); going back to an attack, which an attack of its own never has; turret extents' defaults past the
widest an angle can be (twice); a unit with no type; what a sticky pick and a move look at, as a sticky pick has its
chase or looks no further and a move answers nothing (five times); what hurt a squadron read where it is neither parked
nor extended; an extension not a number, which is never; and the start of an attack move, which is its first fighter.
The comparison's checker counts a value the reference lacks as a difference, which three of the changes rely on.

Replenishing in play: where units play abilities, the comparison now draws replenishing wingmen often and with a short
recharge, and kills live fighters among its steps (Claude's calls, under The world: abilities in play). On the first
five seeds, 25,000 cases: 42,747,242 checks, 129 wingmen brought back, no difference. Four changes to the port's
replenishing (a member made off the leader's height, the population not counted again, the recharge set wrong, and the
wait at exactly 0 not yet over) were each caught on the first seed's first 1,000 cases.

25,000 random databases and setups through the reference's own `World`'s `updateFighter`, `dogfight`, `tail` and
`flight` (`sim.js`), its `FighterDecisions` and `FighterMoves` (`fighterdecisions.js`, `fightermoves.js`) and the
obstacles its `updateBegin` files, made as the eleventh slice's are, with map objects now and then within 300 of each
other, half of them squadrons, fighters kept as often as not, fighters' types given lift, thrust and a follow distance,
and two squadrons set on each other among the steps. Each step the fighters decide and fly as `updateEnd` has them;
after each, each fighter's flight (its partner, attack, what it fires on, lock, loop, steering clear, turn and the move
it asked for), and at the end of each case each squadron and unit as the earlier slices compare them: 45,741,621 checks,
no difference. 869,829 fighters' turns were flown, 7,913 on another's tail and 33,348 in a loop; 612,276 squadrons'
turns were decided whole, and 27,083 were in a dogfight. Two differences were mended: a fighter of a squadron set on an
empty squadron, decided one at a time, was given a height to fly to where the reference's has none and flies level; and
a status set by a squadron (buzz droids) ended at once, as the port looked for a unit by its number. Three cases of the
25,000 are left out: fighters flying infinitely fast came to stand nowhere and the reference then looked for an idle
cell for ever. Of 161 changes to the port, 135 were caught: 107 by the comparison (85 by its quick run), and 28 more by
the crate's tests alone, as few random cases reach them or none: tailing at the other's speed out to the follow distance
and a pairing's end at its very time; obstacles by any of their layers however written, filed by the greater reach and
the pad; a fighter dead after the units' turns, and a fire target dead by then; braking onto a route by the type's
deceleration at its own speed; closing on an empty squadron decided whole; and the dogfight, the loop and a hollow
squadron's height. 23 of the 26 missed cannot change a result: the order fighters fly in; a squadron's fighters dead or
out of it (twice); a fighting squadron's aim and a moving one's goal, which it always has (five times); a cruise only
escorts set; an empty squadron in a dogfight cell, which it never is; the dead in their cell and squadron (twice); a
negative reach, passed over either way; an obstacle's heading and scale, read only with models (twice); a dead fighter
flown; steering clear, as no obstacle is seen until models; the yaw rate, read only with a spin time (twice); the order
obstacles and units are filed in; a dogfight given to a squadron with no target; and closing decided one fighter at a
time (twice), which comes with retreats. The other three change a result only where no case reached: a
formation error not a number, which only a slot not a number makes, and a first fighter's wanted speed not a number
(twice).

25,000 random databases and setups through the reference's own `World`'s `fireFighterWeapons`, `pulseDone`,
`updateFighterHardpoints`, `fireFighter` and `nearestOf` (`sim.js`), made as the twelfth slice's are, but with what
squadrons are made of armed more often, now and then with hardpoints alone, and projectiles given more often. Each step
the fighters fire as `moveFighters` has them once they have flown: 46,818,707 checks, no difference. Fighters were set
to fire 197,783 times; their own weapons fired 2,170 shots and their hardpoints 2,809, in 1,653 volleys. No case reached
either mend: the comparison mirrors the aimed hardpoint's (`mendAimedHardpoints`), the centre's lying inside `launch`
and `canFire`. Five cases of the 25,000 are left out, where a step of the reference never ends: two of fighters flying
infinitely fast that then look for an idle cell for ever, one of survivors that blast, and two of ships routed far off
the map; the comparison counts each kind. Two such kinds are new: survivors that blast in their first turn and kill a
unit whose survivors do the same, all in one `updateSome`, found past 1,000 spawned in one (the most in a case kept was
44); and a ship routed far off the map, whose path finder's sweep would look through more than 100,000,000 cells (the
widest in a case kept, 327,488). Of 98 changes to the port, 78 were caught: 60 by the crate's tests, 21 of them by those
written once the first tests and the comparison had run (pulse counts not whole, waits to recharge not a number, slower
weapons and a faster fire rate, hardpoints' modes and their delays, the hardpoint aimed at and the mend, a squadron
moved off, the fighter nearest the muzzle, a dead gun, a bomb past its turret and the map's centre); and 18 more by the
comparison, run on what the tests missed (4 by its quick run). 15 of the 20 missed cannot change a result: a fighter
dead between flying and firing, and a unit dead that it was set on (twice), as none dies there; a dead fighter in its
squadron, a dead squadron with fighters, and what it was set on gone from the world, none of which is kept; hardpoints
fired by a fighter none of whose hardpoints fire; the muzzle's offset to the left, 0 until models; energy above its
capacity; a fighter of no squadron; a hardpoint's target dead, and its aimed hardpoint left set, which a fighter's never
are (twice); a cone given to a fighter firing ahead, which it never is; and a turret's extents where unset, each of
which already reaches every way (three times). The other five change a result only where no case reached: reach and the
least range at their very edges (three times), a least range below 0, and a volley going on as its fighter is set on a
squadron made hollow.

25,000 random databases and setups through the reference's own `World`'s `spawn` from hyperspace, `startHyperspace`,
`updateHyper`, `arrivalFire`, `centerSquad`, `defenseOf`, `cantReinforce`, `deployReinforcement` and `carryOnArrival`
(`sim.js`), made as the thirteenth slice's are, with units and squadrons made from hyperspace, jumps held and freed, the
vulnerability's constants set and not, types that spare it, and reinforcements waiting, called in at points in and out
of sight, bounds and enemies' reach, and left bonuses to carry: 47,448,261 checks, no difference. 4,264 jumps were
started; 702 landed, and arrivals fired 8,081 times while they finished; 32 hits landed on units while vulnerable; 3,013
call-ins came in and 7,960 were refused (4,775 not waiting, 1,732 unseen, 743 at the population cap, 388 near an enemy
structure, 286 outside the battle, 22 in the way, 13 in a gravity well and one in an ion storm). The scan ahead's mend
listed 372 ships it would have passed over. Of 186 changes to the port, 177 were caught: 97 by the comparison, 29 by the
crate's first tests, and 51 by those written once both had run, as few random cases reach them or none: an ally's type
sparing arrivals by its first ability, and a dead one not; a squadron already out jumping alone, its dead fighters not
made vulnerable; a unit turned as it jumps; a scan timer run out exactly; the vulnerability held to its limit and
stacked in its category; the lanes of capitals, supercapitals and types on two layers; a mover's 115 frames; obstacles
set off across their heading or facing no way; a squadron's members' offsets, a squadron with layers of its own, and the
corvettes in its lane; each end of the lane's segment test; a lane that is a point; static units that move; the edges of
a lane's reach, an enemy's prevention radius and the battle's least corner; a dead enemy; a spawn point facing an
infinite way; a company's bonuses carried in once; and each place the battle passes over what is still in hyperspace
(the scan and the lists gathered as a step begins, blasts, heals and stuns, set-down spots, hunts, homing, picks,
strikes, fighters' obstacles and ships' solids). The nine missed cannot change a result: the jump's easing at its middle
and the frames where its steps meet, which come to the same distance (three times); its table looked up only within its
frames; a weapon of a unit's own counted apart from its weapons, among which it always is; turning the turret of a unit
with none; a parallel lane's closest points sought from its middle, which find the same gap; a squadron's jump time
below 0, which it never falls to; and an empty side's defense modifiers, of which it has none.

25,000 random databases and setups through the reference's own `World`'s `startBuild`, `cantBuild`, `cancelBuild`,
`scriptBuild`, `completeBuild`, `arrive`, `upgradeStation`, `applyUpgrade`, `buildOptions`, `buildersOf`, `ownedCount`,
`queuedCount`, `queuedPop` and `kill`, and its turn (`sim.js`), made as the fourteenth slice's are, with builders, pads
and stations, build lists, prerequisites, limits, population caps, credits, locked pads and types, upgrades that raise
stations, and queues cancelled, done and run down: 48,947,109 checks, no difference. 757 builds were started and 1,402
refused (749 not available, 190 at the population cap, 158 for what they require, 92 not the player's, 84 for credits,
65 in progress, 43 at a limit, 12 locked and 9 already researched); scripts asked for 1,685 buildings on pads; 719
builds were done, 43 buildings rose and 76 were still rising at the end; a station was raised, or asked to be, 4,405
times. Left out are the cases where the reference fails, 36 raising a station to a squadron and 10 a pad raising a type
that makes nothing, and two that never end. The comparison found two places the port had not followed: a pad with
something on it was captured, and a capture point that is no pad kept its queues as it changed hands; both now follow
the reference. Of 216 changes to the port, 207 were caught: 140 by the comparison (85 by its quick run, and 15 by
failing outright or never ending), 44 by the crate's first tests, and 23 by those written once both had run: an upgrade
by its tag in any case; a company's distinct space units, and a type that is no company; a squadron counted by the name
of the unit leading it; one player's queues apart from another's whose number begins the same; an upgrade's population,
and a unit that fits the cap exactly; what waits to come in counted to a limit, and an ally's queue not to the player's
own; items left at a builder that changed sides; the last item cancelled at the faction's price, and a count bought at
none; a script building on a unit held as a pad that is none; an item whose time is not a number; an upgrade's object at
no height facing no way; two raising upgrades done in one turn; a pad freed but kept; and a capture point that is no pad
changing hands. The nine missed cannot change a result: holders kept with no queues, which hold nothing to count; a
builder's player not checked to be the world's, which it always is; a human's queue limit checked at a pad, which holds
no queue; the limit's team falling back to nobody, as every player's team is there; the builder's modifiers read when it
has none, a factor of 1; a script's own check of what the pad offers, which `cant_build` makes first; a Lua_Script not
trimmed, which the XML reader already is; the pad's holder not set again as a station rises, which nothing between
changes; and a dead pad freed, which `razable` refuses.

25,000 random databases and setups through the reference's own `World`'s step (`updateBegin` and `updateEnd`,
`sim.js`), made as the fifteenth slice's are, with stations' hardpoints worn and repaired, abilities waiting for their
targets and used by themselves, campaign battles under fog, skirmishes of three teams paying the sides behind, and more
than 64 units held: 74,826,715 checks, no difference. Repairs were asked for and taken 1,199 times, and 471 hardpoints
were being repaired at the end; 282 abilities were waiting at the end, and waits were checked 8,442 times; a side
overran the other 7 times; 654 of the dead were dropped; the sides behind were paid in 670 steps; and sight was worked
out 185 times with a squadron of more than one team. Left out are the cases where the reference fails, 42 raising a
station to a squadron, 2 a pad raising a type that makes nothing and 14 reading a dead fighter dropped but kept in its
squadron, and three that never end. The comparison found two places the port had not followed: a squadron's fighters
started or stopped an ability as each one's own definition said, where the reference goes by its first's; and the dead
dropped left their routes behind and their ids as live units' targets. Both now follow the reference, the targets let
go at once (Claude's calls, above). It also found the reference's fault in a squadron of more than one team's sight,
mended. Of 199 changes to the port, 184 were caught: 125 by the comparison (75 by its quick run), 9 by the crate's
first tests, and 50 by those written once both had run: launches counted from none and units in a jump using nothing
as a step begins; an overrun weighed every fifteen steps, the first of equal sides winning and seeing at once; the
sides behind paid by their handicaps, past a rate not a number, and only among three teams; repairs refused on what
is no station and on a dead one, and a hull held to its most; abilities closing on a target out of reach and the wait
given up; blasts used by themselves where switched off, healing, and of a range left unset; what is aimed at, at the
edges of reach and chance; helping droids at the most hurt ally in reach, off the user's line, and none of the
neutral side's; the neutral side seeing all under fog; a squadron's abilities by its first fighter, and a wingman
brought back aimed anew as its first's say; and a status from one let go ending as from the dead. The fifteen missed
cannot change a result: launches and the scan's lists left as they were, which `begin_turns` sets again; the check for
abilities that fire by themselves dropped, where a unit with none uses nothing and draws nothing; the dropping timer
read where not a number, which it never is; the neutral side counted playable, which is in no team; the bonus looked
for among other than three teams, which `losing_side_bonus` pays only among; the overrun's multiple read by
`number_or`, which reads it the same; a hull at its share exactly, which scales by 1, and the hull held after it is
mended, which it was already and the share at most 1 keeps it; a blast cooling looked at, which `use_ability` refuses
and asking whether it would be of use changes nothing; a draw equal to the chance, an exact tie; an ability aimed at a
point given the unit, which `use_ability` takes as where it stands; a blank chance, which reads as 1 either way; a
toggle counted as lasting, as toggles are never aimed; and a projectile's mod kept on a unit let go until its time,
which ends it unread.

25,000 random databases and setups through the reference's own `World` and its `orders.js`, made as the step's are,
with groups of units and squadrons moved to points (on attack moves, after moves under way, and as rushes), sent to
points of their own, set to guard a unit or the spots about a point, and stopped: 76,010,074 checks, no difference.
6,984 group orders were given and 3,451 wings made; at the ends of the cases 176 wings still escorted a ship, 70 of
them following it, 246 squadrons kept a place fixed beside one, and 894 guarded a ship. The comparison found two
places the port had not followed: a squadron's goal set to its escort point was a copy of the point, where the
reference's is the one object it writes the point into again each time (`escortAt`); and a station an upgrade
replaced kept building into its old queues, where the reference hands the new station the queues themselves (mended
in its own change). Both now follow the reference. Of 229 changes to the port, 199 were caught: 142 by the comparison
(118 by its quick run), 14 by the crate's first tests, and 43 by those written once both had run: ships standing on
the point itself; the idle movement speed as the least pace; a guard kept from a move that kept one and on a
waypoint, and not of a dead ship; wings joined only going to the same point on the same order (a point of no number
as one), by boxes counting the fighters' radii each way and their heights, into the first going their way that can
take them even after one that could not, not where the wing to join has orders queued, nor of types too slow to
count; a leader taking in those within twice its box each way; a squadron on an attack of its own kept in its wing,
the wing it goes back to carried over as wings join; a wing's pace worked out once a time, of its living squadrons
still in it, and anew once another joins it; a ship let go stopped near its goal (its radius counted), jumping, dead,
on another order to a point, or within reach on an attack; the first squadron still in the wing leading its look;
places lined up among the living still in the wing, fixed only by a ship moving to a point, done where its way was
within 1, and kept for their own wing; following within reach and not at it, looking where the ship heads, at the
ship's cruise; a squadron come where it waits keeping to the point it was routed to; and an escort on an attack move
taking no enemy from its dogfight cell. Of the thirty missed, nineteen cannot change a result: a unit's radius of 40
where it has none, and a fighter's hit radius where it has no radius, as every unit's radius is a number above 0;
squadrons kept apart from units of layer 0, as no unit's layer mask is 0; a squadron's death checked beside its
fighters, as one in a wing dies with its last fighter; its fighters checked beside its life, as a live one with none is
of a type that names no units and is never in a wing; an escort's turn without a fighter, as only live squadrons take
turns; the box, top speed and type speeds of a squadron with no live fighters, which joins nothing; the other's top
speed checked for 0, where its least over it fails then anyway; a wing letting go of no ship, as it lets go only while
it escorts one; a squadron checked again as it goes over to another wing, among those just kept, which joining changes
nothing of; the ship last escorted read where one is still escorted, as a squadron's move ends only once its wing has
let its ship go; an order counted reached other than on an attack, as only an attack's is; where a wing waits set where
none was, as one escorting always has it; a place kept for its wing whatever the ship, as a wing escorts only the ship
it was made with; and a guard order's wing, as a guard carries none. The other eleven come with attacks in wings (a
wing's target, an attack order's wing, and what an escort on an attack keeps, picks and fires on), which only
`orderAttack` gives; they were checked again once it was ported, and are caught (attacks and forces, below).

25,000 random databases and setups through the reference's own `World` and its `orders.js`, made as the group orders'
are, with groups sent at units and squadrons besides (at a hardpoint of them or none, ships, structures and squadrons
together, up to twelve ships at once, the target now and then moved away from them), and long runs of turns after for
the ships to close and the forces to be looked at again: 79,835,654 checks, no difference. 1,305 forces were made, 1,076
of them still at the ends of the cases, and their spots were worked out again 1,166 times; at the ends 1,898 ships held
spots off their targets and 835 units and squadrons aimed at a hardpoint. Left out, as before, are the cases where the
reference fails (47 raising a station to a squadron, 2 a pad raising a type that makes nothing, 24 reading a dead
fighter dropped but kept in its squadron) and four that never end. The comparison found one place the port had not
followed: a shot whose shooter the step had let go no longer diminished as its hits did, where the reference keeps the
shooter while the shot flies (mended in its own change). Of 210 changes to the port, 187 were caught: 141 by the
comparison (79 by its quick run), 5 by the crate's first tests, and 41 by those written once both had run: where a
target on its course is met, and one all but as fast as its attackers, or stood on by one; ships at the very edge of
their reach and of their least distance; spots kept clear of structures, the room given across the way counted, and
of ships of the layer on courses within their rooms, and not by the dead, fields put down or ships of another layer;
the floor on a slow ship's pace; spots held by other attacks on the target; rings round batteries and behind the
target once those before it are full, going on the way they turned and holding no more than their depth lets, and a
middle ship looking to one side and then the other (two crowds a search of random layouts found); courses kept a third
of a second for the next attack; a force set off a hair after its frame by rounding looked at, and one whose target
has died but is not let go not; a ship at its very reach left where it stands; a squadron target's dead first fighter
looked at again; closing to a hardpoint from its reach while it lives and is of the target; a hardpoint since fallen
picked again; a squadron aiming at its order's hardpoint while it lives; and a ship escorted from its attack slot only
on an attack. The twenty-three missed: seventeen cannot change a result. A squadron with no fighters heads somewhere
only times a speed of 0; a root of less than 0 is not a number, skipped the same; a time of 0 makes 0 either way; an
arc tangent of numbers not below 0 is a quarter turn at most; ring neighbours stand further apart than their rooms, a
full turn is beyond the bound and a room not a number makes the radius not one; the end of a force's wait is always a
number; hardpoints stand where their units do until models (four); a meet time of 0 gives 0 seconds, and an offset
always comes with one; only an attack carries a hardpoint, and of its own target (three); only attacks carry an
offset; fighters are always mobile; and every unit's radius is 30 until models. Six change a result only where no
test or case came: a band one unit wide beyond reach behind the target; a chord exactly twice its ring's radius; one
side's rooms outweighing the other's by twice the ring's width (none in 1,500 random layouts); a turn exactly at its
bound; a course of one point, from a route found empty; and a route ending away from its slot, so the reach flips.
The eleven changes the group orders' run left for this slice, which come with attacks in wings, were run again: 8 were
caught by the comparison, and 3 by tests written for them (wings sent at targets standing at one point join only where
the target is the same; an escort on an attack keeps what it fires on in passing, and lets go a target of its own
come over to its side).

25,000 random databases and setups through the reference's own `World` and its `superweapon.js`, made as the attacks'
are, with special weapons besides: placed for a skirmish's players at a source on the map or none, fired now and then at
any unit or squadron of the world's or at a live enemy, with and without the upgrades that let them, and turns after for
their pulses and charge: 87,938,698 checks, no difference. 13,645 special weapons were placed, and 6,613 cases had a
source on the map; they fired 726 times and were ready again 393 times, and 10 were still pulsing at the ends of the
cases. Firing was refused 5,032 times for want of an upgrade, 2,588 for a target not valid, 897 for a missing projectile
and 323 for want of charge. Left out, as before, are the cases where the reference fails (51 raising a station to a
squadron, 1 a pad raising a type that makes nothing, 29 reading a dead fighter dropped but kept in its squadron) and
seven that never end: six fighters searching for an idle cell, and one world that grows without end, units whose
destruction leaves thousands of survivors of their own kind, now left out once it passes 3,000 units (the most in a case
kept was 1,675). The comparison writes each case as it is made, as holding 5,000 of them ran out of memory. Two more
sets, half their steps firing a special weapon: 300 cases gave 1,831,446 checks and 1,500 cases 8,187,491, no
difference. The comparison found one place the port had not followed: a ship late for its attack's meeting worked its
target's course out afresh, where `leadPoint` asks for it only while the meeting is still to come (mended in its own
change). Of 86 changes to the port, 78 were caught: 60 by the crate's first tests, 14 more by the comparison, and 4 by
tests written once both had run: placing again starts afresh and passes over a player numbered below 0; a squadron of
two types is judged by its first fighter; and a shot aims at the hardpoint the weapon's own priority set picks. The
eight missed cannot change a result: the charge's divisor is held at a tenth of a second, which every recharge already
is at least; the charge is held at 0, and the clock never goes back; a faction's weapon is trimmed, and the type lookup
trims it again; a neutral's player is numbered below 0, so never shares a weapon's team; launching tells of nothing, so
the order of its telling is the same; a dead squadron keeps no fighters; the kind of gun is read only for units; and a
weapon with no pulses left returns before it looks.

25,000 random databases and setups through the reference's own `World` and its `tacticalsuperweapon.js`, made as the
special weapons' are, with a campaign's battle besides in about a third of them: two superweapon types, their targets,
planets and what a target leaves written every way, a planet now and then destroyed already, a defending team or none,
the map's targets, and steps that order superweapons, by their players or another, close or fire them straight, kill
them and make more of them, some from hyperspace: 98,863,349 checks, no difference. In 7,837 battles 17,089 superweapons
were taken and 5,707 targets; at the ends of the cases 1,665 were closing, 979 in range and 29 still firing. They fired
406 times, destroying 384 targets and 382 planets; they were warned of 4,188 times, 330 targets left what their types
do, and 377 firings ended, 7 more cut short. A fallen superweapon was asked to close or fire 1,146 times. Left out, as
before, are the cases where the reference fails (43 raising a station to a squadron, 42 reading a dead fighter dropped
but kept in its squadron) and five that never end: four fighters searching for an idle cell, and one world that grows
past 3,000 units (the most in a case kept was 2,995). Two more sets, every battle with superweapons and half their steps
about them: 300 cases gave 1,408,732 checks and 2,000 cases 10,041,881, no difference; superweapons fired 132 times in
them and destroyed 128 targets. The comparison found three places that had not been followed: a fallen superweapon
closing, mended as above; a squadron's travel speed not a number, which the reference's fighters decided one at a time
keep, where the port's took their top speed; and, in the comparison itself, arriving ships the mended scan-ahead lists
took though the job walks no cell they are filed in (each mended in its own change). Of 146 changes to the port, 135
were caught: 100 by the crate's first tests, 17 more by the comparison, and 18 by tests written once both had run: its
steps are counted from seconds rounded as a single and cut toward nothing (two); it is not ready as it fires; a battle
without superweapons takes none, and one installed is taken once; a player of no faction name is of the neutral side;
the nearest target is nearest in all three dimensions, and the first of any as near; an order whose superweapon changed
hands before the step is dropped; a superweapon fallen and taken off the map as it fires lets the victory go; one
standing at its target stays there, raised or not; its top speed is scaled by its modifiers and rounded as a single; it
is warned of as its distance from range comes exactly to a mark (two), and is in range as it starts a step exactly at
its attack distance; and its own target is let go once it destroys the planet. The eleven missed cannot change a result:
a superweapon has one record; the planet's type is always the database's; a target falls only to a superweapon, which
destroys the planet with it; values read from files are trimmed as they are read; an order to a fallen superweapon is
turned away by closing and firing themselves; the first state is never set, in either; its speed is always 0 as it
starts closing; warnings come only at marks above 0, so a distance from range below 0 is as 0; every unit's player has a
team, a neutral's numbered below 0; at a top speed of 0 a warning's test is never met; and the step its target is
destroyed always has one.

25,000 random databases and setups through the reference's own `World` with its fields (`addField`, `updateFields`,
`inIonStorm`, `hazardous`, `inHazard` and `clearOf`), made as the tactical superweapons' are, with field types of every
mix of asteroid field, nebula and ion storm and of none, their reach now and then 0, below it or not a number, set down
where units stand and scaled; ships that asteroids harm; and steps that set a field down over a unit, some moving it on
through. Each unit's and squadron's turns among the fields, whether a field harms it and where it would stand clear of
them, the world's fields, and all the earlier slices check: 106,011,638 checks, no difference. Of 51,075 fields asked
for, 14,820 were set down; at the ends of the cases units stood 7,356 times in asteroid fields, 8,086 in nebulae and
7,777 in ion storms, 7,029 were held by a nebula and 1,593 by an ion storm, and 3,173 stood in harm; asteroids struck
2,946 times, 106 units showing it at the end, and 189 uses were refused for a nebula or an ion storm. Left out, as
before, are the cases where the reference fails (40 raising a station to a squadron, 3 a pad raising a type that makes
nothing, 27 reading a dead fighter dropped but kept in its squadron) and 11 that never end: nine fighters searching for
an idle cell, one world that grows without end, and a ship whose path finder's sweep would look through too many cells
(the most units in a case kept was 1,548). The comparison found two places the port had not followed: a squadron keeps
60 of room about it among fields, where the port read its radius; and the point a hunt searches is moved clear of the
fields that harm the hunter (both mended in this change). Of 92 changes to the port, 87 were caught: 41 by the crate's
first tests, 28 more by the comparison (21 by its first thousand cases), and 18 by tests written once both had run: a
nebula leaves in play each ability it keeps (three); a unit on a field's very edge is in it, and a ship on a nebula's
very edge outside it as spots are kept; an ion storm noted at time 0, and held its full five seconds; a draw at the
chance itself strikes; a strike shows again the moment it is due; asteroids deal `Damage_Asteroid`, stop once the ship
falls and pass over hardpoints that cannot fall; the room of a unit without a radius; a point at a field's middle and
one within 1 of it (two); and a spot kept by an asteroid field that harms the ship, but not one the attack is sent
through (three). Four of the five missed cannot change a result: the kinds an order passes are looked at only where it
passes any; a unit in hyperspace is never given a turn among fields; a blast passed over while a nebula holds would be
refused anyway; and the path finder is given the fields afresh each time it is asked. The fifth changes a result only
where a spot lies exactly a field's radius and the ship's room from its middle.

25,000 random databases and setups through the reference's own `World` with its swarms (`spawnSwarm` and `updateSwarm`),
made as the fields' are, with buzz droids among the abilities units play; specs naming the type a swarm is made of (a
ship's, a squadron's, one that makes nothing, or none) and its reach, damage radius and damages a second, now and then
0, below it or not a number; and steps in which a unit with buzz droids uses them at an enemy or about one, then turns.
Each unit's swarm, its turns and stings, and all the earlier slices check: 106,082,375 checks, no difference. 1,300
swarms were made; in 111,773 turns they stung 16,704 times, 466 wore away in them, and 772 stood at the ends. 1,200
cases more, where every world plays abilities and buzz droids and their steps are about three times as common, give
6,185,839 checks, no difference: 391 swarms made, 22,649 turns, 5,165 stings, 223 worn away and 163 standing. Left out,
as before, are the cases where the reference fails (51 raising a station to a squadron, 3 a pad raising a type that
makes nothing, 34 reading a dead fighter dropped but kept in its squadron) and 14 that never end: eight fighters
searching for an idle cell, four worlds that grow without end, and two where the dead's survivors die in turn without
end, one of them by a shot's blast, which the comparison's guard now watches as it does units' turns (the most units in
a case kept was 2,980). The comparison found two places the port had not followed, each mended in its own change before
this one: the dead dropped that stood in ships' way stay there until the next step files them (#154), and a hardpoint
fires at an attack's target only while it lives (#157). Porting found a third, mended here: buzz droids that go to an
enemy pass over those in hyperspace (`abilities.js`'s `start`). Of 47 changes to the port, all were caught: 32 by the
crate's first tests, 12 more by the comparison (11 by its first 600 focused cases), and 3 by tests written once both had
run: a swarm passes over an enemy in limbo and one jumping in, and its sting is `Damage_Default`.

18,000 random databases and setups through the reference's own `World` with players' commands (`commands.js`'s
`execute`), made as the swarms' are, a station now and then listing first a hardpoint fired by hand; and steps in which
a player sends a command of any kind, some naming nothing, 0, others' units and squadrons, and points and numbers not
finite, and asks what it fires at will (`playerSpecial`) and at what (`specialTargets`). What each command answers, each
player's special, its charge and targets, who has left, the beacons placed, and all the earlier slices check: 76,965,613
checks, no difference. Of 12,218 commands, of every kind, 2,959 changed the world; abilities were used 62 times and
refused 35, 242 repairs found nothing to repair, 163 specials were not at a valid target and 25 refused else, and 28
builds and 8 reinforcements were refused, each answered as the reference words it. Players asked their special 1,792
times, a station's 1,033, 237 of them with a hardpoint fired by hand; 352 beacons were placed and 244 players left. 700
cases more, where commands are five times as common, give 2,622,170 checks, no difference. Left out, as before, are the
cases where the reference fails (27 raising a station to a squadron, 1 a pad raising a type that makes nothing, 21
reading a dead fighter dropped but kept in its squadron) and 9 that never end: eight fighters searching for an idle
cell, and one world that grows without end (the most units in a case kept was 1,944). A hardpoint set by hand is rare in
random worlds (once), as it needs a station of a faction that gains from corruption, with such a hardpoint alive, and an
enemy's unit it sees and bears on; the crate's tests carry it. Of 58 changes to the port, 53 were caught: 38 by the
crate's first tests, 5 more by the comparison, and 10 by tests written once both had run: a waypoint queued behind a
move under way; a moving structure not faced; a map's unit that comes back attacked only once on the map; an ability
used at a unit beyond its reach closing on it first; a cancel at the place given; a reinforcement's heading; no build
pad, nor a unit its hardpoint is barred from, among a station's targets; and no hardpoint set that is destroyed, or at a
unit its station's player does not see. The five missed cannot change a result: a face's queue dropped again, which its
order has dropped; a hardpoint's place one past the last let through, which the attack checks again; a guard's point
kept with an ally named, which guarding passes over; a layer trimmed again that the reader has trimmed; and the charge
at its very end, 1 either way.

18,000 random databases and setups through the reference's own `World`, made as the commands' are, with a campaign's
battle in about a third of them, set out as `main.js` sets one out (`campaignbattle.js`'s `placeCampaignBattle` and
`battleResult`, `superweapon.js`'s `placeCampaignSpecialWeapons`, `planetabilities.js`'s `giveFreeUpgrades`): 4,588
battles of ships, squadrons and companies, some riding aboard, some heroes and pathfinders, 1,157 of them linked, under
caps and none; stations and orbital structures with and without their markers; maps of up to eleven markers, named in
any case and spacing; the upgrades each faction carries, in lines and not; and the planet's owner and its special
weapons. What each side placed (24,288), left waiting (12,905) and could not make (1,641), the station and orbital
structures, what was called down (401), the flagships (135) and their riders (78), the retreat's way and marker, the
hold, each team beaten and the result handed back, through the steps after, and all the earlier slices check:
89,129,680 checks, no difference. 2,000 cases more with a battle in nine of ten give 13,903,922 checks, no difference.
Left out are 169 cases whose station is a squadron's type, which the reference's team then holds as its station where
the port's world looks for a team's station among its units; 94 where the side added for the planet's owner takes a
number a player already has, which the reference allows and the port refuses; and, as before, 52 where the reference
fails (33 raising a station to a squadron, 5 a pad raising a type that makes nothing, 14 reading a dead fighter kept in
its squadron) and 10 that never end. Every map has a defending marker: a station without one stands at the very
middle, where the reference refuses a lead and the port does not (The world: fighters' firing); the crate's tests
carry a map without markers. Of 28 changes to the port, all were caught: 23 by the comparison, 2 more by the crate's
first tests (the attacker's default entry, bombers' extra rounded up), and 3 by tests written once both had run: the
flagship weighed by its player's shield adjustment, the cap's last pass taking a ship that fits exactly, and a ship
called down counted for one of those waiting alone.
