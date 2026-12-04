# battlefront-online

A port to Rust of the engine in Empire at War: Browser Edition (our fork, pinned under `reference/`), with the server
the sole authority. The game's rules run in rooms on Cloudflare; a player's browser sends orders and draws what the
room says happened, from the player's own copy of *Empire at War* and *Forces of Corruption*.

The plan: port the reference in full and fill the gaps it lists, then design the online game it becomes.

## Start

```sh
cargo xtask check               # everything CI runs
cargo xtask repo                # only the repo checks, in about a second
git submodule update --init     # the reference, to read and compare against
```

Rust 1.97.0 is pinned in `rust-toolchain.toml`; `rustup` installs it on first use.

## Notes

`bible/` is an Obsidian vault: open the folder as a vault and start at `bible/Home.md`. `bible/Hand-off.md` says
where the work stands.

## Game data

Nothing of the game is in this repository, and nothing made from it. To play you need your own copy of *Star Wars:
Empire at War - Gold Pack* (the base game and *Forces of Corruption*).

## License

GPL-3.0-or-later, as the reference it is ported from. See [LICENSE](LICENSE).

## Legal

A non-commercial fan project, not affiliated with or endorsed by Lucasfilm, Disney, Petroglyph or Electronic Arts.
*Star Wars*, *Empire at War* and the names of their games are their owners' trademarks. The license covers only this
project's own code; it grants no rights to the games, their data or their names.
