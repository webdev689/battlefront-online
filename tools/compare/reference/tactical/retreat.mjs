// Retreats through the reference's own `retreat.js`, on databases read by its `loadGameData`: a `RetreatCoordinator`
// for a space or a land battle, campaign or not, its adapter answering for players of factions written every way and
// what they field (types that stop a retreat, protect from its losses or are named heroes, held one in another), and
// telling the battle what happens; then random runs of requests (by a player, a faction, a script and a plan), asks,
// cancels, steps through countdowns and flights, changes to what blocks a side, and saves taken up again. Each call
// the adapter is given, each answer, and the coordinator as saved after each step; `hasRetreatPrevention` for each
// type. The draws are the reference's own stream, seeded for each case.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
// The case's files, by the reference's own key for a path, as windows-1252's bytes; none for any other path.
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const { seedSim } = await load('game/simrandom.js');
const { RetreatCoordinator, hasRetreatPrevention, retreatDisabledList, setRetreatDisabled, setRetreatDisabledList } =
  await load('game/retreat.js');

const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const ASKED = ['Empire', 'empire', ' EMPIRE', 'Rebel', 'REBEL', 'Underworld', 'Pirates', 'Hutts', ''];
const WORDS = ['yes', 'Yes', 'YES', 'true', 'TRUE', '1', 'no', 'false', '0', '', 'No', 'FALSE', 'yess', '01'];
const SPACES = [' ', ' ', '\t', '\n'];
const ODD = ['0', '-0', '1e3', '.5', '5.', 'Infinity', 'NaN', '', 'abc', '12abc', '-1', '1e400'];
const STEPS = [1 / 30, 1 / 30, 0.1, 0.25, 0.5, 1, 2, 5, 0, 10, 31, 1 / 60, 0.04];
const CAMERA = [undefined, undefined, 0, 150, 300, 450, -5, 20, 1, 89.5, NaN];

const spaces = () => (random.chance(0.8) ? '' : random.pick(SPACES));
const spaced = text => spaces() + text + spaces();
const lower = text => text.replace(/[A-Z]/g, letter => letter.toLowerCase());
const upper = text => text.replace(/[a-z]/g, letter => letter.toUpperCase());
const cased = text => random.pick([text, text, lower(text), upper(text)]);
const numberText = (usual = ['10', '5', '0', '30', '1', '2.5']) =>
  random.chance(0.7) ? random.pick(usual) : random.chance(0.6) ? String(random.number(-5, 60)) : random.pick(ODD);
const field = (tag, text) => `<${tag}>${spaced(text)}</${tag}>`;
const some = (chance, tag, text) => (random.chance(chance) ? field(tag, text()) : '');
const sound = () => random.pick(['SFX_A', 'SFX_B', ' SFX_C ', '', ' ', 'SFX_D']);

// Each faction's retreat tags for both kinds of battle, now and then left out or not numbers.
function factionsFile() {
  let inner = '';
  for (const name of FACTIONS) {
    if (random.chance(0.1)) continue;
    let tags = some(0.95, 'Is_Playable', () => (random.chance(0.8) ? random.pick(['Yes', 'yes', 'TRUE', ' 1 ']) : random.pick(WORDS)));
    for (const prefix of ['Space', 'Land']) {
      const tag = name => `${prefix}_Retreat_${name}`;
      tags += some(0.8, tag('Countdown_Seconds'), () => numberText(['10', '5', '3', '0.5', '0', '20']));
      tags += some(0.7, tag('Countdown_Text_ID'), () => random.pick(['TEXT_RETREAT', 'TEXT_GO', '']));
      tags += some(0.7, tag('Countdown_Color_RGBA'), () => random.pick(['255,0,0,255', '0 255 0 255', '']));
      for (const name of ['Begin_SFXEvent', 'Enemy_Begin_SFXEvent', 'Cancel_SFXEvent', 'Not_Allowed_SFXEvent',
        'Not_Allowed_Reason_1_SFXEvent', 'Not_Allowed_Reason_2_SFXEvent', 'Not_Allowed_Reason_3_SFXEvent'])
        tags += some(0.6, tag(name), sound);
      tags += some(0.5, tag('Pursue_Max_Speed_Mod_Factor'), () => numberText(['0.5', '1.5', '2']));
      tags += some(0.5, tag('Units_Damaged_Mod_Factor'), () => numberText(['0.5', '1.5', '2']));
    }
    tags += some(0.6, 'Space_Retreat_Unit_Increment_Wait_Frames', () => numberText(['1', '2', '5', '0', '3']));
    tags += some(0.6, 'Space_Retreat_Flight_Move_Increment', () => numberText(['500', '100', '0']));
    inner += `<Faction Name="${name}">${tags}</Faction>`;
  }
  return `<Factions>${inner}</Factions>`;
}

function constantsFile() {
  let inner = '';
  for (const prefix of ['Space', 'Land']) {
    inner += some(0.8, `${prefix}_Retreat_Allowed_Countdown_Seconds`, () => numberText(['0', '0', '5', '30', '1']));
    inner += some(0.8, `${prefix}_Retreat_Attrition_Factor`, () => numberText(['0', '0.25', '0.5', '1', '0.1', '2']));
  }
  inner += some(0.7, 'Blockade_Run_Attrition_Factor', () => numberText(['0.25', '0.5', '0', '1']));
  return `<GameConstants>${inner}</GameConstants>`;
}

// Types with the abilities that stop or protect a retreat, written every way, made of others, and named heroes.
function unitsFile() {
  const names = Array.from({ length: random.whole(2, 7) }, (_, index) => `Unit${index}`);
  let text = '';
  for (const name of names) {
    let inner = some(0.15, 'Variant_Of_Existing_Type', () => random.pick(names));
    for (let count = random.pick([0, 0, 1, 1, 2]); count > 0; count--) {
      let block = '';
      for (let each = random.whole(1, 3); each > 0; each--) {
        const kind = random.pick(['prevent', 'protect', 'protect', 'other']);
        if (kind === 'prevent')
          block += `<${cased('Retreat_Prevention_Ability')} Name="p">${some(0.6, 'Initially_Enabled', () => random.pick(WORDS))}</${cased('Retreat_Prevention_Ability')}>`;
        else if (kind === 'protect')
          block += `<${cased('Retreat_Protection_Ability')} Name="q">${some(0.9, 'Retreat_Loss_Mitigation', () => numberText(['0.25', '0.5', '0.1', '1', '-0.5', '0.99']))}${some(0.6, 'Stacking_Category', () => numberText(['0', '1', '2', '-0']))}</${cased('Retreat_Protection_Ability')}>`;
        else block += '<Income_Stream_Mod_Ability Name="x"><Income_Multiplier>2</Income_Multiplier></Income_Stream_Mod_Ability>';
      }
      inner += `<Abilities SubObjectList="Yes">${block}</Abilities>`;
    }
    inner += some(0.2, 'Is_Named_Hero', () => random.pick(WORDS));
    inner += some(0.2, 'Prevents_Blockade_Run_Attrition', () => random.pick(WORDS));
    inner += some(0.4, 'SFXEvent_Retreat_Start', sound);
    inner += some(0.4, 'SFXEvent_Retreat_Cancel', sound);
    inner += some(0.2, 'Company_Units', () => Array.from({ length: random.whole(1, 3) }, () => random.pick([...names, 'Missing'])).join(', '));
    inner += some(0.2, 'Squadron_Units', () => Array.from({ length: random.whole(1, 3) }, () => random.pick([...names, 'Missing'])).join(' '));
    text += `<SpaceUnit Name="${name}">${inner}</SpaceUnit>`;
  }
  return { text: `<Units>${text}</Units>`, names };
}

const bytes = text => Uint8Array.from(text, character => character.charCodeAt(0)).buffer;

// The battle a case's coordinator serves: its players and what they field, and what may change as it runs.
function battleSetup(names) {
  const kind = random.pick(['Space', 'Space', 'Land']);
  const players = Array.from({ length: random.whole(1, 5) }, (_, index) => ({
    index,
    faction: random.chance(0.93) ? spaced(cased(random.pick(FACTIONS))) : random.pick(['Hutts', '']),
    team: random.whole(0, 2),
    side: random.chance(0.9),
    local: random.chance(0.25),
    blockaded: random.chance(0.4),
    reachable: random.chance(0.7)
  }));
  const entities = [];
  for (const player of players)
    for (let count = random.pick([0, 1, 2, 3, 4, 6]); count > 0; count--)
      entities.push({ id: entities.length + 1, player: player.index, type: random.chance(0.9) ? cased(random.pick([...names, 'Missing'])) : null,
        carried: random.chance(0.1) ? random.pick(names) : null, dead: random.chance(0.08), kept: random.chance(0.3) });
  for (const entity of entities) {
    entity.parts = { fighters: [], members: [], holds: [], cargo: [] };
    if (random.chance(0.25))
      for (let count = random.whole(1, 3); count > 0; count--)
        entity.parts[random.pick(['fighters', 'members', 'holds', 'cargo'])].push(random.pick(entities).id);
  }
  for (const player of players) {
    const own = entities.filter(entity => entity.player === player.index).map(entity => entity.id);
    player.units = own.filter(() => random.chance(0.85));
    if (player.units.length && random.chance(0.05)) player.units.push(random.pick(player.units));
  }
  const flies = kind === 'Space' ? random.chance(0.85) : random.chance(0.1);
  return {
    kind,
    campaign: random.chance(0.92),
    principals: random.chance(0.85) ? null : Array.from({ length: random.whole(0, 2) }, () => spaced(cased(random.pick(FACTIONS)))),
    skirmish: random.chance(0.05),
    time: random.pick([0, 0, 10, 100.5]),
    players,
    entities,
    blockers: players.map(() => random.pick([0, 0, 0, 0, 3, 4, 6, 7])),
    disabled: random.chance(0.8) ? [] : [cased(random.pick(FACTIONS))],
    flies,
    // The frames each readying of the camera gives, none written as null.
    camera: flies && random.chance(0.7) ? Array.from({ length: 4 }, () => random.pick(CAMERA)).map(total => (total === undefined ? null : encode(total))) : null,
    reach: random.chance(0.5),
    keeps: random.chance(0.5),
    seed: random.whole(0, 2 ** 32 - 1)
  };
}

// The adapter, as the battles' own are made, each call it is given told in `log`.
function adapterOf(setup, world, log, coordinator) {
  const ids = list => [...list].map(entity => entity.id);
  const stateOf = state =>
    state && [state.player.index, ids(state.list), state.phase,
      world.players.map(player => encodeAll([state.pursue(player), state.damaged(player)]))];
  let cameras = 0;
  return {
    prefix: setup.kind,
    campaign: setup.campaign,
    skirmishRules: () => world.skirmish,
    principals: setup.principals,
    time: () => world.time,
    generic: name => log.push(['generic', name]),
    players: () => world.players,
    factionOf: player => player.faction,
    teamOf: player => player.team,
    isLocal: player => player.local,
    isSide: player => player.side,
    units: player => player.units.map(id => world.entities[id - 1]),
    everything: player => world.entities.filter(entity => entity.player === player.index && !entity.dead),
    blocker: player => world.blockers[player.index],
    blockaded: setup.kind === 'Land' ? player => player.blockaded : undefined,
    begin: state => log.push(['begin', stateOf(state)]),
    cancelled: state => log.push(['cancelled', stateOf(state)]),
    flightStart: (state, list) => log.push(['flightStart', stateOf(state), ids(list)]),
    flightEnd: state => log.push(['flightEnd', stateOf(state)]),
    move: setup.flies ? (entity, distance) => log.push(['move', entity.id, encode(distance)]) : undefined,
    cameraStart: setup.camera
      ? (state, list) => {
          const written = setup.camera[cameras++ % setup.camera.length],
            total = written === null ? undefined : written === 'NaN' ? NaN : written;
          log.push(['cameraStart', stateOf(state), ids(list)]);
          return total;
        }
      : undefined,
    cameraFrame: frame => log.push(['cameraFrame', encode(frame)]),
    cameraEnd: () => log.push(['cameraEnd']),
    released: entity => log.push(['released', entity.id]),
    explode: player => log.push(['explode', player.index]),
    end: (enemy, player) => log.push(['end', enemy ? enemy.index : null, player.index]),
    remove: (entity, lost) => {
      log.push(['remove', entity.id, lost]);
      entity.dead = true;
    },
    play: (sfx, player) => log.push(['play', sfx, player.index]),
    show: line => {
      const active = coordinator().active;
      log.push(['show', line ? [active.text, line.color, encode(active.left)] : null]);
    },
    retreatReachable: setup.reach ? player => player.reachable : undefined,
    keptAnyway: setup.keeps ? entity => entity.kept : undefined
  };
}

const saved = coordinator => {
  const out = coordinator.snapshot(entity => entity.id);
  if (out.active) out.active.left = encode(out.active.left);
  if (out.flight) for (const key of ['frame', 'released', 'wait', 'acc', 'total']) out.flight[key] = encode(out.flight[key]);
  out.start = encode(out.start);
  return out;
};

const cases = [];
const tally = { cases: 0, begun: 0, refused: 0, cancelled: 0, gone: 0, flown: 0, lost: 0, removed: 0, frames: 0, saves: 0,
  preventing: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const units = unitsFile();
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': units.text
  };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), bytes(text));
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions, db.sfx, db.music]) table.clear();
  await loadGameData();
  const prevention = units.names.map(name => hasRetreatPrevention(db.type(name)));
  tally.preventing += prevention.filter(Boolean).length;
  const setup = battleSetup(units.names);
  const world = {
    time: setup.time,
    skirmish: setup.skirmish,
    blockers: [...setup.blockers],
    players: setup.players.map(player => ({ ...player })),
    entities: setup.entities.map(entity => ({ ...entity }))
  };
  for (const entity of world.entities) {
    entity.type = entity.type === null ? undefined : db.type(entity.type);
    entity.carries = entity.carried === null ? undefined : db.type(entity.carried);
    for (const [key, list] of Object.entries(entity.parts)) entity[key] = list.map(id => world.entities[id - 1]);
  }
  setRetreatDisabledList(setup.disabled);
  seedSim(setup.seed);
  const log = [];
  let coordinator = null;
  const adapter = adapterOf(setup, world, log, () => coordinator);
  coordinator = new RetreatCoordinator(adapter);
  const steps = [];
  const playerOf = () => random.pick(world.players);
  for (let count = random.whole(5, 60); count > 0; count--) {
    log.length = 0;
    const kind = random.pick(['request', 'request', 'request', 'faction', 'script', 'plan', 'can', 'cancel', 'step',
      'step', 'step', 'step', 'run', 'run', 'change', 'save']);
    const step = { kind };
    if (kind === 'request') {
      const player = playerOf();
      step.player = player.index;
      step.answer = coordinator.request(player);
      if (step.answer === 0) tally.begun++;
      else tally.refused++;
    } else if (kind === 'faction' || kind === 'script') {
      step.faction = random.pick(ASKED);
      step.answer = kind === 'faction' ? coordinator.requestByFaction(step.faction) : coordinator.requestByScript(step.faction);
    } else if (kind === 'plan') {
      const player = random.chance(0.9) ? playerOf() : null;
      step.player = player ? player.index : null;
      step.answer = coordinator.requestByPlan(player);
    } else if (kind === 'can') {
      step.answer = world.players.map(player => [coordinator.canRetreat(player),
        [1, 2, 3, 4, 5, 6, 7].map(code => coordinator.refusal(player, code))]);
    } else if (kind === 'cancel') {
      step.automatic = random.chance(0.3);
      coordinator.cancel(step.automatic);
      tally.cancelled++;
    } else if (kind === 'step' || kind === 'run') {
      step.seconds = random.pick(STEPS);
      step.times = kind === 'run' ? random.whole(10, 200) : 1;
      for (let time = 0; time < step.times; time++) {
        world.time += step.seconds;
        coordinator.step(step.seconds);
      }
    } else if (kind === 'change') {
      const what = random.pick(['blocker', 'skirmish', 'disable', 'enable', 'kill']);
      step.what = what;
      if (what === 'blocker') {
        step.player = playerOf().index;
        step.code = random.pick([0, 0, 3, 4, 6]);
        world.blockers[step.player] = step.code;
      } else if (what === 'skirmish') world.skirmish = step.on = random.chance(0.15);
      else if (what === 'disable' || what === 'enable') {
        step.faction = cased(random.pick(FACTIONS));
        setRetreatDisabled(step.faction, what === 'disable');
      } else if (world.entities.length) {
        step.entity = random.pick(world.entities).id;
        world.entities[step.entity - 1].dead = true;
      }
    } else if (kind === 'save') {
      const out = coordinator.snapshot(entity => entity.id);
      coordinator = new RetreatCoordinator(adapter);
      coordinator.restore(out, id => world.entities[id - 1]);
      tally.saves++;
    }
    for (const [name, , lost] of log) {
      if (name === 'remove') tally[lost ? 'lost' : 'removed']++;
      if (name === 'cameraFrame') tally.frames++;
      if (name === 'end') tally.gone++;
      if (name === 'flightEnd' && setup.flies) tally.flown++;
    }
    step.told = [...log];
    step.saved = saved(coordinator);
    step.disabled = retreatDisabledList();
    steps.push(step);
  }
  tally.cases++;
  cases.push({ files: texts, names: units.names, prevention, setup, steps });
}

write(given, cases, tally);
