//! The battle's script host: game scoring's script started, served on the battle's time, told the battle's events,
//! and the globals it gives scripts that need no world, as the reference's `ScriptHost` does them.

use std::cell::RefCell;
use std::rc::Rc;

use scripts::{Battle, HostSetup, HostValue, Record, ScriptFile, ScriptHost};

/// A world of time alone, whose random stream gives the numbers it is handed, in turn.
struct Clock {
    time: f64,
    draws: Vec<f64>,
    drawn: usize,
}

impl Battle for Clock {
    fn time(&self) -> f64 {
        self.time
    }

    fn draw(&mut self) -> f64 {
        self.drawn += 1;
        self.draws.get(self.drawn - 1).copied().unwrap_or(0.5)
    }
}

const SCORING: &str = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA";

fn file(path: &str, text: &str) -> ScriptFile {
    ScriptFile { path: path.to_owned(), text: text.as_bytes().to_vec() }
}

fn host_of(scoring: &str, draws: &[f64]) -> (ScriptHost<Clock>, Rc<RefCell<Clock>>) {
    let world = Rc::new(RefCell::new(Clock { time: 0.0, draws: draws.to_vec(), drawn: 0 }));
    let files = vec![file(SCORING, scoring)];
    let setup =
        HostSetup { map_file: "Space_Kuat.ted".to_owned(), global_values: Record::new(), ..HostSetup::default() };
    (ScriptHost::new(Rc::clone(&world), files, setup), world)
}

/// The battle's steps: time passing, then the host's step.
fn steps(host: &mut ScriptHost<Clock>, world: &RefCell<Clock>, seconds: f64, count: usize) {
    for _ in 0..count {
        world.borrow_mut().time += seconds;
        host.update();
    }
}

fn written(host: &ScriptHost<Clock>, file: &str) -> Vec<String> {
    let messages = host.messages();
    let lines = messages.iter().find(|(name, _)| name == file.as_bytes()).map(|(_, lines)| lines.clone());
    lines.unwrap_or_default().iter().map(|line| String::from_utf8_lossy(line).into_owned()).collect()
}

#[test]
fn scoring_is_told_the_mode_starting_once_it_starts_and_served_each_second() {
    let script = "function Game_Mode_Starting_Event(mode, map) _CustomScriptMessage('log', mode .. ' ' .. map) end
        function main() while true do _CustomScriptMessage('log', GetCurrentTime()) coroutine.yield() end end";
    let (mut host, world) = host_of(script, &[0.5]);
    assert_eq!(host.scoring_state(), "new");
    host.prime();
    assert_eq!(host.scoring_state(), "run");
    assert_eq!(written(&host, "log"), ["Space Space_Kuat"]);
    // Started at 0 with a draw of a half: first served at 0.15, then a second after each service.
    steps(&mut host, &world, 0.1, 30);
    assert_eq!(written(&host, "log"), ["Space Space_Kuat", "0.2", "1.2", "2.2000000000000006"]);
}

#[test]
fn a_script_ends_when_its_main_returns_yields_false_or_exits() {
    for main in ["return", "coroutine.yield(false)", "_ScriptExit() coroutine.yield()"] {
        let (mut host, world) = host_of(&format!("function main() {main} end"), &[]);
        steps(&mut host, &world, 0.5, 3);
        assert_eq!(host.scoring_state(), "over", "{main}");
    }
    let (mut host, world) = host_of("ServiceRate = 0 function main() coroutine.yield(true) end", &[]);
    steps(&mut host, &world, 0.5, 3);
    assert_eq!(host.scoring_state(), "run");
}

#[test]
fn errors_are_kept_by_script_and_a_thread_s_apart() {
    let script = "function worker() error('in the thread', 0) end
        function main() Create_Thread('worker') coroutine.yield() error('in main', 0) end";
    let (mut host, world) = host_of(script, &[0.0]);
    steps(&mut host, &world, 1.0, 4);
    let errors: Vec<(String, String)> = host
        .errors()
        .iter()
        .map(|(name, error)| (String::from_utf8_lossy(name).into_owned(), String::from_utf8_lossy(error).into_owned()))
        .collect();
    assert_eq!(
        errors,
        [
            ("GameScoring (thread)".to_owned(), "in the thread".to_owned()),
            ("GameScoring".to_owned(), "in main".to_owned())
        ]
    );
}

#[test]
fn threads_are_numbered_kept_apart_and_killed() {
    let script = "function worker(name) ThreadValue.Set('name', name) while true do
            _CustomScriptMessage('log', ThreadValue('name') .. ' ' .. Thread.Get_Current_ID()) coroutine.yield() end end
        function main()
            first = Create_Thread('worker', 'one') second = Create_Thread('worker', 'two')
            _CustomScriptMessage('log', Create_Thread('nothing'))
            coroutine.yield()
            Thread.Kill(first)
            _CustomScriptMessage('log', tostring(Create_Thread.Is_Thread_Active(first)))
            while true do coroutine.yield() end
        end";
    let (mut host, world) = host_of(script, &[0.0]);
    steps(&mut host, &world, 1.0, 3);
    assert_eq!(written(&host, "log"), ["-1", "one 1", "two 2", "false", "two 2"]);
}

#[test]
fn what_scoring_is_told_before_it_starts_waits_for_it() {
    let script = "function Told(a) _CustomScriptMessage('log', a) return a end function main() coroutine.yield() end";
    let (mut host, world) = host_of(script, &[0.0]);
    assert_eq!(host.tell(b"Told", vec![HostValue::text("early")]), HostValue::Nil);
    steps(&mut host, &world, 0.1, 1);
    assert_eq!(host.tell(b"Told", vec![HostValue::text("later")]), HostValue::text("later"));
    assert_eq!(written(&host, "log"), ["early", "later"]);
}

#[test]
fn random_numbers_come_from_the_battle_s_stream() {
    let script = "function main()
        _CustomScriptMessage('log', GameRandom(1, 6))
        _CustomScriptMessage('log', GameRandom.Get_Float(2, 4))
        local d = DiscreteDistribution.Create() d.Insert('a', 1) d.Insert('b', 3) d.Insert('never', -2)
        _CustomScriptMessage('log', d.Sample())
        coroutine.yield() end";
    // The start's draw, then the script's three, served the step after it starts.
    let (mut host, world) = host_of(script, &[0.0, 0.5, 0.25, 0.3]);
    steps(&mut host, &world, 0.1, 2);
    assert_eq!(written(&host, "log"), ["4", "2.5", "b"]);
}

#[test]
fn global_values_and_names_are_read_as_text() {
    let script = "function main()
        GlobalValue.Set(1, 'one') _CustomScriptMessage('log', GlobalValue.Get('1'))
        _CustomScriptMessage('log', tostring(StringCompare('Kuat', 'KUAT')))
        _CustomScriptMessage('log', Get_Game_Mode()) _CustomScriptMessage(nil, 'unnamed')
        Lock_Controls(1) coroutine.yield() end";
    let (mut host, world) = host_of(script, &[0.0]);
    steps(&mut host, &world, 0.1, 2);
    assert_eq!(written(&host, "log"), ["one", "true", "Space"]);
    assert_eq!(written(&host, ""), ["unnamed"]);
    assert_eq!(host.global_values(), [(b"1".to_vec(), HostValue::text("one"))]);
}

#[test]
fn a_game_without_scoring_has_none_to_tell() {
    let world = Rc::new(RefCell::new(Clock { time: 0.0, draws: Vec::new(), drawn: 0 }));
    let mut host = ScriptHost::new(world, Vec::new(), HostSetup::default());
    assert_eq!(host.scoring_state(), "none");
    assert_eq!(host.tell(b"Anything", Vec::new()), HostValue::Nil);
}
