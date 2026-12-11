# Home

The port's notes. Each says how things work now; decisions are kept apart, in the owner's words.

- [[Hand-off]]: where the work stands and what comes next.
- [[Rules]]: what every change keeps to.
- [[Architecture]]: how the port is built: rooms on Cloudflare, threads, cost per tick, the wire, the game's data.
- [[Porting]]: how a piece of the reference becomes the port's.
- `Systems/`: how each part of the port works now.
  - [[Game Files]]: finding a file of the game.
  - [[Object Database]]: reading its data files.
  - [[Text]]: its strings and unit names.
  - [[Models]]: its models and animations.
  - [[Maps]]: its maps.
  - [[Lua]]: the machine that runs its scripts.
  - [[Scripts]]: the script API its Lua calls.
  - [[Script Host]]: the battle's script host, the AI's plans and goals that run through it.
  - [[Reading as the Reference Does]]: values read as JavaScript reads them.
  - [[Game]]: the random stream and the names dealt to units, which every rule stands on.
  - [[Tactical]]: the rules both kinds of battle share.
  - [[Space]]: space battles' rules.
  - [[Galaxy]]: galactic conquest's rules.
  - [[Land]]: land battles' rules.
  - [[AI]]: the computer players.
  - [[Paths]]: path search and routes.
- `Research/`: what was looked into before a choice.
  - [[Lua Machine]]: which Lua runs the scripts.
- `Decisions/`: the owner's decisions.
