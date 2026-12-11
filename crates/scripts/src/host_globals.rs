//! The host's globals that need no world (`globals`): the engine's functions scripts call that the reference leaves
//! doing nothing (`NATIVES`), `Thread`, `DiscreteDistribution`, `StringCompare`, `GetThreadID`, `_ScriptExit`,
//! `GetCurrentTime`, `GameRandom`, `GlobalValue`, `_CustomScriptMessage` and `Get_Game_Mode`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::host::{Battle, SharedRef};
use crate::host_instance::kill;
use crate::host_object::{HostObject, give, nothing, one};
use crate::host_values::{js_falsy, js_number, js_plus, js_string};
use crate::machine::Scripts;
use crate::require::upper;
use crate::value::HostValue;

/// The engine's functions the reference gives scripts doing nothing, until another global replaces them.
const NATIVES: &str = "Find_Hint Story_Event Create_Thread Find_Object_Type Find_All_Objects_Of_Type Find_Player \
Transition_Cinematic_Camera_Key Create_Generic_Object Lock_Controls Find_First_Object Spawn_Unit \
Set_Cinematic_Target_Key Set_Cinematic_Camera_Key Suspend_AI Fade_Screen_In Find_All_Objects_With_Hint \
Transition_Cinematic_Target_Key Add_Radar_Blip Find_Nearest Start_Cinematic_Camera End_Cinematic_Camera \
Start_Cinematic_Mode End_Cinematic_Mode Letter_Box_Out Fade_Screen_Out Letter_Box_In Remove_Radar_Blip \
Point_Camera_At Transition_To_Tactical_Camera EvaluatePerception Cancel_Fast_Forward FindTarget Allow_Localized_SFX \
Get_Story_Plot Get_Game_Mode FindDeadlyEnemy Create_Cinematic_Transport Assemble_Fleet Stop_All_Music \
Remove_All_Text Stop_All_Speech Cinematic_Zoom Resume_Mode_Based_Music Project_By_Unit_Range Weather_Audio_Pause \
Find_Marker FindPlanet Do_End_Cinematic_Cleanup Spawn_From_Reinforcement_Pool Promote_To_Space_Cinematic_Layer \
Set_Cinematic_Environment Play_Bink_Movie Find_Best_Local_Threat_Center Purge_Goals Reinforce_Unit \
Resume_Hyperspace_In Scroll_Camera_To Play_Music Enable_Distance_Fog Evaluate_In_Galactic_Context Stop_Bink_Movie \
Find_Nearest_Space_Field Start_Cinematic_Space_Retreat StringCompare Find_Path Zoom_Camera GiveDesireBonus \
Play_Lightning_Effect Is_Multiplayer_Mode Master_Volume_Restore Force_Weather Apply_Markup DumpCallStack \
Rotate_Camera_By WaitForStarbase EvaluateTypeList Add_Objective Get_Most_Defended_Position Remove_Planet_Highlight \
Add_Planet_Highlight Spawn_Special_Weapon MessagBox _MessagePopup _OuputDebug _ScriptMessage";

/// The most lines a file of `_CustomScriptMessage` keeps.
const MESSAGES_KEPT: usize = 20_000;

fn argument(arguments: &[HostValue], place: usize) -> &HostValue {
    arguments.get(place).unwrap_or(&HostValue::Nil)
}

fn engine(function: impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> crate::engine::Returned + 'static) -> HostValue {
    HostValue::Engine(crate::engine::EngineFunction::new(function))
}

pub(crate) fn define_globals<W: Battle>(scripts: &mut Scripts<'_>, shared: &SharedRef<W>) {
    for name in NATIVES.split(' ') {
        scripts.global(name.as_bytes(), &engine(nothing));
    }
    scripts.global(b"Thread", &thread(shared));
    scripts.global(b"DiscreteDistribution", &discrete_distribution(shared));
    let land = shared.world.borrow().land();
    scripts.global(b"Get_Game_Mode", &engine(move |_, _| one(HostValue::text(if land { "Land" } else { "Space" }))));
    scripts.global(
        b"StringCompare",
        &engine(|_, arguments| {
            let text = |value: &HostValue| upper(&if *value == HostValue::Nil { Vec::new() } else { js_string(value) });
            one(HostValue::Boolean(text(argument(&arguments, 0)) == text(argument(&arguments, 1))))
        }),
    );
    scripts.global(b"GetThreadID", &engine(|_, _| one(HostValue::Number(0.0))));
    let exiting = Rc::clone(shared);
    scripts.global(
        b"_ScriptExit",
        &engine(move |_, _| {
            let current = exiting.state.borrow().current.clone();
            if let Some(current) = current {
                current.borrow_mut().exit = true;
            }
            Ok(Vec::new())
        }),
    );
    scripts.global(b"GetCurrentTime", &current_time(shared));
    scripts.global(b"GameRandom", &game_random(shared));
    scripts.global(b"GlobalValue", &global_value(shared));
    let messages = Rc::clone(shared);
    scripts.global(
        b"_CustomScriptMessage",
        &engine(move |_, arguments| {
            let file = argument(&arguments, 0);
            let file = if js_falsy(file) { Vec::new() } else { js_string(file) };
            let text = js_string(argument(&arguments, 1));
            let mut state = messages.state.borrow_mut();
            let lines = state.messages.entry(file).or_default();
            if lines.len() < MESSAGES_KEPT {
                lines.push(text);
            }
            Ok(Vec::new())
        }),
    );
}

fn thread<W: Battle>(shared: &SharedRef<W>) -> HostValue {
    let (killing, all, current) = (Rc::clone(shared), Rc::clone(shared), Rc::clone(shared));
    HostObject::new("Thread")
        .method("Kill", move |_, arguments| {
            let current = killing.state.borrow().current.clone();
            if let Some(instance) = current {
                kill(&killing, &instance, argument(&arguments, 0));
            }
            Ok(Vec::new())
        })
        .method("Kill_All", move |_, _| {
            let Some(instance) = all.state.borrow().current.clone() else { return Ok(Vec::new()) };
            let ids: Vec<HostValue> =
                instance.borrow().threads.iter().map(|thread| HostValue::Number(thread.borrow().id)).collect();
            for id in ids {
                kill(&all, &instance, &id);
            }
            Ok(Vec::new())
        })
        .method("Get_Current_ID", move |_, _| {
            let instance = current.state.borrow().current.clone();
            let running = instance.and_then(|instance| instance.borrow().running.clone());
            one(HostValue::Number(running.map_or(0.0, |thread| thread.borrow().id)))
        })
        .absent("Thread")
        .into_value()
}

fn discrete_distribution<W: Battle>(shared: &SharedRef<W>) -> HostValue {
    let shared = Rc::clone(shared);
    HostObject::new("DiscreteDistribution")
        .absent("DiscreteDistribution")
        .method("Create", move |_, _| {
            let items: Rc<RefCell<Vec<(HostValue, f64)>>> = Rc::default();
            let (inserted, sampled, drawn) = (Rc::clone(&items), items, Rc::clone(&shared));
            let made = HostObject::new("DiscreteDistribution")
                .method("Is_Valid", |_, _| one(HostValue::Boolean(true)))
                .absent("DiscreteDistribution")
                .method("Insert", move |_, arguments| {
                    let weight = js_number(argument(&arguments, 1));
                    let weight = if weight.is_nan() { 0.0 } else { js::max(0.0, weight) };
                    inserted.borrow_mut().push((argument(&arguments, 0).clone(), weight));
                    Ok(Vec::new())
                })
                .method("Sample", move |_, _| {
                    let items = sampled.borrow();
                    let sum = items.iter().fold(0.0, |sum, (_, weight)| sum + weight);
                    let mut left = drawn.world.borrow_mut().draw() * sum;
                    for (value, weight) in items.iter() {
                        left -= weight;
                        if left <= 0.0 {
                            return one(value.clone());
                        }
                    }
                    Ok(items.last().map(|(value, _)| value.clone()).into_iter().collect())
                });
            one(made.into_value())
        })
        .into_value()
}

fn current_time<W: Battle>(shared: &SharedRef<W>) -> HostValue {
    let (called, frame) = (Rc::clone(shared), Rc::clone(shared));
    let story = |shared: &SharedRef<W>| {
        let current = shared.state.borrow().current.clone();
        current.is_some_and(|instance| instance.borrow().story)
    };
    HostObject::new("GetCurrentTime")
        .called(move |_, _| {
            let time = if story(&called) { called.state.borrow().story_time } else { called.world.borrow().time() };
            one(HostValue::Number(time))
        })
        .method("Frame", move |_, _| {
            let time = frame.world.borrow().time();
            let frame_number = if story(&frame) {
                let steps = (time * 30.0 + 1e-6).floor() as f32;
                f64::from(steps * (1.0_f32 / 30.0))
            } else {
                js::round(time * 30.0)
            };
            one(HostValue::Number(frame_number))
        })
        .into_value()
}

fn game_random<W: Battle>(shared: &SharedRef<W>) -> HostValue {
    let whole = |shared: SharedRef<W>| {
        move |_: &mut Scripts<'_>, arguments: Vec<HostValue>| {
            let (low, high) = (argument(&arguments, 0), argument(&arguments, 1));
            let drawn = shared.world.borrow_mut().draw();
            let sum = js_plus(low, drawn * (js_number(high) - js_number(low) + 1.0));
            one(HostValue::Number(js_number(&sum).floor()))
        }
    };
    let float = Rc::clone(shared);
    HostObject::new("GameRandom")
        .called(whole(Rc::clone(shared)))
        .method("Free_Random", whole(Rc::clone(shared)))
        .method("Get_Float", move |_, arguments| {
            let given = |place: usize, fallback: f64| match argument(&arguments, place) {
                HostValue::Nil => HostValue::Number(fallback),
                value => value.clone(),
            };
            let (low, high) = (given(0, 0.0), given(1, 1.0));
            let drawn = float.world.borrow_mut().draw();
            one(js_plus(&low, drawn * (js_number(&high) - js_number(&low))))
        })
        .into_value()
}

fn global_value<W: Battle>(shared: &SharedRef<W>) -> HostValue {
    let (got, set) = (Rc::clone(shared), Rc::clone(shared));
    HostObject::new("GlobalValue")
        .method("Get", move |_, arguments| {
            let key = js_string(argument(&arguments, 0));
            give(got.state.borrow().values.get(&key).cloned())
        })
        .method("Set", move |_, arguments| {
            let key = js_string(argument(&arguments, 0));
            set.state.borrow_mut().values.insert(key, argument(&arguments, 1).clone());
            Ok(Vec::new())
        })
        .into_value()
}
