//! The comparisons with the reference: in each, the reference's own code answers random cases (`reference/`, run in
//! Node with libm's maths in place of the platform's), the port answers the same, and every answer is compared,
//! numbers to the bit. Run by `cargo xtask compare`, and a few cases of each by `cargo xtask check`.
#![allow(clippy::print_stdout, reason = "a command-line tool reports to the terminal")]

mod ai;
mod cases;
mod galaxy;
mod javascript;
mod land;
mod paths;
mod scripts;
mod space;
mod tactical;
mod xml;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use cases::Tally;
use serde_json::Value;

const USAGE: &str = "usage:
  compare <quick|full> <seed> <libm.wasm> <work folder>   the reference's side run, then the port's on its cases
  compare cases <comparison> <cases.json>                  the port's side alone, on cases written before";

struct Comparison {
    name: &'static str,
    /// Its reference side, under `tools/compare/reference/`.
    script: &'static str,
    /// The cases a quick run and a full run make.
    quick: u32,
    full: u32,
    compare: fn(&[Value], &mut Tally),
}

const COMPARISONS: &[Comparison] = &[
    Comparison {
        name: "ai-space-mind",
        script: "ai/space-mind.mjs",
        quick: 100,
        full: 10_000,
        compare: ai::space_mind::compare,
    },
    Comparison { name: "ai-brain", script: "ai/brain.mjs", quick: 100, full: 10_000, compare: ai::brain::compare },
    Comparison {
        name: "ai-equations",
        script: "ai/equations.mjs",
        quick: 300,
        full: 30_000,
        compare: ai::equations::compare,
    },
    Comparison { name: "ai-budget", script: "ai/budget.mjs", quick: 200, full: 20_000, compare: ai::budget::compare },
    Comparison { name: "ai-forces", script: "ai/forces.mjs", quick: 200, full: 20_000, compare: ai::forces::compare },
    Comparison {
        name: "ai-picture",
        script: "ai/picture.mjs",
        quick: 100,
        full: 10_000,
        compare: ai::picture::compare,
    },
    Comparison {
        name: "ai-network",
        script: "ai/network.mjs",
        quick: 100,
        full: 10_000,
        compare: ai::network::compare,
    },
    Comparison { name: "ai-route", script: "ai/route.mjs", quick: 200, full: 20_000, compare: ai::route::compare },
    Comparison {
        name: "galaxy-autoresolve",
        script: "galaxy/autoresolve.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::autoresolve::compare,
    },
    Comparison {
        name: "galaxy-battles",
        script: "galaxy/battles.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::battles::compare,
    },
    Comparison {
        name: "galaxy-corruption",
        script: "galaxy/corruption.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::corruption::compare,
    },
    Comparison {
        name: "galaxy-destruction",
        script: "galaxy/destruction.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::destruction::compare,
    },
    Comparison {
        name: "galaxy-detect",
        script: "galaxy/detect.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::detect::compare,
    },
    Comparison {
        name: "galaxy-economy",
        script: "galaxy/economy.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::economy::compare,
    },
    Comparison {
        name: "galaxy-fight",
        script: "galaxy/fight.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::fight::compare,
    },
    Comparison {
        name: "galaxy-fleets",
        script: "galaxy/fleets.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::fleets::compare,
    },
    Comparison {
        name: "galaxy-fog",
        script: "galaxy/fog.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::fog::compare,
    },
    Comparison {
        name: "galaxy-hack",
        script: "galaxy/hack.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::hack::compare,
    },
    Comparison {
        name: "galaxy-history",
        script: "galaxy/history.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::history::compare,
    },
    Comparison {
        name: "galaxy-invasion",
        script: "galaxy/invasion.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::invasion::compare,
    },
    Comparison {
        name: "galaxy-orders",
        script: "galaxy/orders.mjs",
        quick: 60,
        full: 10_000,
        compare: galaxy::orders::compare,
    },
    Comparison {
        name: "galaxy-landing",
        script: "galaxy/landing.mjs",
        quick: 60,
        full: 10_000,
        compare: galaxy::landing::compare,
    },
    Comparison {
        name: "galaxy-layout",
        script: "galaxy/layout.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::layout::compare,
    },
    Comparison {
        name: "galaxy-leaves",
        script: "galaxy/leaves.mjs",
        quick: 200,
        full: 20_000,
        compare: galaxy::leaves::compare,
    },
    Comparison {
        name: "galaxy-market",
        script: "galaxy/market.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::market::compare,
    },
    Comparison {
        name: "galaxy-merge",
        script: "galaxy/merge.mjs",
        quick: 300,
        full: 30_000,
        compare: galaxy::merge::compare,
    },
    Comparison {
        name: "galaxy-obliterate",
        script: "galaxy/obliterate.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::obliterate::compare,
    },
    Comparison {
        name: "galaxy-orbit",
        script: "galaxy/orbit.mjs",
        quick: 200,
        full: 20_000,
        compare: galaxy::orbit::compare,
    },
    Comparison {
        name: "galaxy-pause",
        script: "galaxy/pause.mjs",
        quick: 300,
        full: 30_000,
        compare: galaxy::pause::compare,
    },
    Comparison {
        name: "galaxy-pending",
        script: "galaxy/pending.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::pending::compare,
    },
    Comparison {
        name: "galaxy-politics",
        script: "galaxy/politics.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::politics::compare,
    },
    Comparison {
        name: "galaxy-production",
        script: "galaxy/production.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::production::compare,
    },
    Comparison {
        name: "galaxy-respawn",
        script: "galaxy/respawn.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::respawn::compare,
    },
    Comparison {
        name: "galaxy-sabotage",
        script: "galaxy/sabotage.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::sabotage::compare,
    },
    Comparison {
        name: "galaxy-victory",
        script: "galaxy/victory.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::victory::compare,
    },
    Comparison {
        name: "galaxy-sell",
        script: "galaxy/sell.mjs",
        quick: 200,
        full: 20_000,
        compare: galaxy::sell::compare,
    },
    Comparison {
        name: "galaxy-settings",
        script: "galaxy/settings.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::settings::compare,
    },
    Comparison {
        name: "galaxy-simulate",
        script: "galaxy/simulate.mjs",
        quick: 60,
        full: 10_000,
        compare: galaxy::simulate::compare,
    },
    Comparison {
        name: "galaxy-slicer",
        script: "galaxy/slicer.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::slicer::compare,
    },
    Comparison {
        name: "galaxy-slots",
        script: "galaxy/slots.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::slots::compare,
    },
    Comparison {
        name: "galaxy-start",
        script: "galaxy/start.mjs",
        quick: 100,
        full: 10_000,
        compare: galaxy::start::compare,
    },
    Comparison {
        name: "galaxy-stealth",
        script: "galaxy/stealth.mjs",
        quick: 200,
        full: 20_000,
        compare: galaxy::stealth::compare,
    },
    Comparison {
        name: "galaxy-waiting",
        script: "galaxy/waiting.mjs",
        quick: 60,
        full: 10_000,
        compare: galaxy::waiting::compare,
    },
    Comparison {
        name: "js-number",
        script: "javascript/number.mjs",
        quick: 20_000,
        full: 400_000,
        compare: javascript::number::compare,
    },
    Comparison {
        name: "land-economy",
        script: "land/economy.mjs",
        quick: 100,
        full: 10_000,
        compare: land::economy::compare,
    },
    Comparison {
        name: "land-ground",
        script: "land/ground.mjs",
        quick: 200,
        full: 10_000,
        compare: land::ground::compare,
    },
    Comparison { name: "land-grid", script: "land/grid.mjs", quick: 100, full: 5_000, compare: land::grid::compare },
    Comparison {
        name: "land-rooms",
        script: "land/rooms.mjs",
        quick: 100,
        full: 10_000,
        compare: land::rooms::compare,
    },
    Comparison {
        name: "land-routes",
        script: "land/routes.mjs",
        quick: 100,
        full: 10_000,
        compare: land::routes::compare,
    },
    Comparison {
        name: "land-sight",
        script: "land/sight.mjs",
        quick: 100,
        full: 10_000,
        compare: land::sight::compare,
    },
    Comparison { name: "land-spawn", script: "land/spawn.mjs", quick: 50, full: 10_000, compare: land::spawn::compare },
    Comparison {
        name: "land-surfaces",
        script: "land/surfaces.mjs",
        quick: 200,
        full: 20_000,
        compare: land::surfaces::compare,
    },
    Comparison {
        name: "land-types",
        script: "land/types.mjs",
        quick: 100,
        full: 10_000,
        compare: land::types::compare,
    },
    Comparison {
        name: "land-world",
        script: "land/world.mjs",
        quick: 100,
        full: 10_000,
        compare: land::world::compare,
    },
    Comparison {
        name: "paths-geometry",
        script: "paths/geometry.mjs",
        quick: 40_000,
        full: 400_000,
        compare: paths::geometry::compare,
    },
    Comparison {
        name: "paths-land",
        script: "paths/land.mjs",
        quick: 100,
        full: 10_000,
        compare: paths::land::compare,
    },
    Comparison {
        name: "paths-pathfinder",
        script: "paths/pathfinder.mjs",
        quick: 10,
        full: 200,
        compare: paths::pathfinder::compare,
    },
    Comparison {
        name: "paths-reading",
        script: "paths/reading.mjs",
        quick: 4_000,
        full: 40_000,
        compare: paths::reading::compare,
    },
    Comparison {
        name: "paths-scene",
        script: "paths/scene.mjs",
        quick: 200,
        full: 1_000,
        compare: paths::scene::compare,
    },
    Comparison {
        name: "paths-search",
        script: "paths/search.mjs",
        quick: 100,
        full: 1_000,
        compare: paths::search::compare,
    },
    Comparison {
        name: "paths-zones",
        script: "paths/zones.mjs",
        quick: 200,
        full: 20_000,
        compare: paths::zones::compare,
    },
    Comparison {
        name: "scripts-bridge",
        script: "scripts/bridge.mjs",
        quick: 100,
        full: 5_000,
        compare: scripts::bridge::compare,
    },
    Comparison {
        name: "scripts-engine",
        script: "scripts/engine.mjs",
        quick: 100,
        full: 5_000,
        compare: scripts::engine::compare,
    },
    Comparison {
        name: "scripts-global-values",
        script: "scripts/global-values.mjs",
        quick: 500,
        full: 50_000,
        compare: scripts::global_values::compare,
    },
    Comparison {
        name: "scripts-host",
        script: "scripts/host.mjs",
        quick: 100,
        full: 5_000,
        compare: scripts::host::compare,
    },
    Comparison {
        name: "scripts-tables",
        script: "scripts/tables.mjs",
        quick: 200,
        full: 5_000,
        compare: scripts::tables::compare,
    },
    Comparison {
        name: "scripts-types",
        script: "scripts/types.mjs",
        quick: 100,
        full: 5_000,
        compare: scripts::types::compare,
    },
    Comparison {
        name: "space-abilities",
        script: "space/abilities.mjs",
        quick: 200,
        full: 20_000,
        compare: space::abilities::compare,
    },
    Comparison {
        name: "space-world",
        script: "space/world.mjs",
        quick: 100,
        full: 5_000,
        compare: space::world::compare,
    },
    Comparison {
        name: "xml-land-tables",
        script: "xml/land-tables.mjs",
        quick: 200,
        full: 20_000,
        compare: xml::land_tables::compare,
    },
    Comparison {
        name: "xml-parse",
        script: "xml/parse.mjs",
        quick: 2_000,
        full: 100_000,
        compare: xml::parse::compare,
    },
    Comparison {
        name: "tactical-bounty",
        script: "tactical/bounty.mjs",
        quick: 300,
        full: 20_000,
        compare: tactical::bounty::compare,
    },
    Comparison {
        name: "tactical-retreat",
        script: "tactical/retreat.mjs",
        quick: 300,
        full: 20_000,
        compare: tactical::retreat::compare,
    },
];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let passed = match arguments.as_slice() {
        [scale, seed, libm, work] if scale == "quick" || scale == "full" => {
            let quick = scale == "quick";
            let root = repo_root();
            let mut failed = Vec::new();
            for comparison in COMPARISONS {
                let count = if quick { comparison.quick } else { comparison.full };
                if !run(comparison, &root, &Given { seed, count, libm, work }) {
                    failed.push(comparison.name);
                }
            }
            if !failed.is_empty() {
                println!("comparisons that differ or did not run: {}", failed.join(", "));
            }
            failed.is_empty()
        }
        [cases, name, file] if cases == "cases" => {
            match COMPARISONS.iter().find(|comparison| comparison.name == name) {
                Some(comparison) => compare_cases(comparison, file),
                None => {
                    println!("no comparison named {name}");
                    false
                }
            }
        }
        _ => {
            println!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

struct Given<'a> {
    seed: &'a str,
    count: u32,
    libm: &'a str,
    work: &'a str,
}

/// The reference's side run in Node, its cases written to the work folder, then the port's side on them.
fn run(comparison: &Comparison, root: &Path, given: &Given) -> bool {
    let out = Path::new(given.work).join(format!("{}.json", comparison.name));
    let count = given.count.to_string();
    let mut node = Command::new("node");
    node.arg(root.join("tools/compare/reference").join(comparison.script))
        .args(["--libm", given.libm, "--work", given.work, "--seed", given.seed, "--count", &count])
        .arg("--reference")
        .arg(root.join("reference"))
        .arg("--out")
        .arg(&out);
    println!("== {}: {count} cases, seed {}", comparison.name, given.seed);
    let output = match node.output() {
        Ok(output) => output,
        Err(error) => {
            println!("node did not start: {error}");
            return false;
        }
    };
    if !output.status.success() {
        println!("the reference's side failed:\n{}", String::from_utf8_lossy(&output.stderr).trim_end());
        return false;
    }
    println!("reference: {}", String::from_utf8_lossy(&output.stdout).trim_end());
    compare_cases(comparison, &out.to_string_lossy())
}

fn compare_cases(comparison: &Comparison, file: &str) -> bool {
    let cases = match cases::read(file) {
        Ok(cases) => cases,
        Err(error) => {
            println!("{file}: {error}");
            return false;
        }
    };
    let mut tally = Tally::default();
    (comparison.compare)(&cases, &mut tally);
    tally.report(comparison.name)
}

fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.ancestors().nth(2).map_or_else(|| manifest.to_path_buf(), Path::to_path_buf)
}
