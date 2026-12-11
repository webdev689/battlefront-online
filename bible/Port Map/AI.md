# AI

The computer players. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/game/ai.js` | Space skirmish AI: economy, production, attack waves and plans by difficulty, issuing move, attack and ability orders. | rules | crates/ai | to port |
| `public/js/game/aiplans.js` | Reads AI plan Lua task-force definitions, then staffs, buys, runs and tracks tactical AI plans in space and land. | rules | crates/ai (reading plan files: readForce, readPlan, forceLines, hardpointKind, collisionBits); crates/scripts (Plans, which runs them through the host) | to port |
| `public/js/game/airoute.js` | Filters galactic routes for AI fleets by movement status, threat, ownership and known planets. | rules | crates/ai | ported |
| `public/js/game/evaluatetypelist.js` | EvaluateTypeList: which types or categories of a weighted list stand at a planet for a player's opponents. | rules | crates/ai | ported |
| `public/js/game/galacticai.js` | Galactic AI player: reads AI player XML, perceives the galaxy, runs goals, budget, plans and free store. | rules | crates/ai | to port |
| `public/js/game/galacticbudget.js` | Galactic AI budget: splits credits across spending categories by weights. | rules | crates/ai | ported |
| `public/js/game/galacticforces.js` | Strategic categories and power of types, and the AI's picture of space and ground forces per planet. | rules | crates/galaxy (the weights), crates/ai (GalacticForces) | ported |
| `public/js/game/galacticfreestore.js` | Galactic AI free store: moves and lands units that no plan holds. | rules | crates/ai | to port |
| `public/js/game/galacticnetwork.js` | Route distance matrix and paths between planets for the galactic AI, per controller. | rules | crates/ai | ported |
| `public/js/game/galacticplanning.js` | Galactic AI planning: goals, task forces, production, fleet moves and invasions. | rules | crates/ai | to port |
| `public/js/game/landai.js` | Land AI army commander: picks defend, secure, scout, destroy, garrison and bombing plans and marches free squads to them. | rules | crates/ai | to port |
| `public/js/game/landbrain.js` | Reads the AI equation and goal set files and evaluates AI perception equations and goal desires for a side. | rules | crates/ai (all but the land perceptions, Mind) | porting |
| `public/js/game/landgoals.js` | Land AI goal system: weighs each goal of the side's goal sets against targets and starts the best plans. | rules | crates/ai | to port |
| `public/js/game/landzones.js` | Routes between a land map's AI zones over their links and scores zone threat for AI goals and plans. | rules | crates/paths | ported |
| `public/js/game/spacebrain.js` | Loads space AI equations and goal sets per faction; SpaceMind computes perception values over units and map regions. | rules | crates/ai | ported |
| `public/js/game/spacegoals.js` | Space AI goal system: splits the map into evaluator regions and feeds goal scripts their targets. | rules | crates/ai | to port |
