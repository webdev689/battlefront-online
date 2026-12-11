// Counting the galaxy's pauses through the reference's own `galacticpause.js` (its music swapped for a count of
// restarts, as music is the client's): pauses from every count, paused or not, by the player or not; then random
// steps: pauses asked for and let go, and the player pausing and unpausing, with whether the music restarted and the
// interface pause followed.
import { Random, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const [pause] = await loadChanged(given, 'galaxy-pause', [
  ['public/js/game/galacticpause.js', [["import { startStrategicMusic } from './galacticmusic.js';", 'const startStrategicMusic = game => game.calls.push(\'music\');']]]
]);

const state = game => [game.galacticPauseCount ?? 0, game.paused, game.userPaused];
const cases = [];
const tally = { steps: 0, music: 0, shown: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const count = random.pick([undefined, 0, 0, 1, 2]);
  const game = { ...(count === undefined ? {} : { galacticPauseCount: count }), paused: random.chance(), userPaused: random.chance(), calls: [],
    setUIPause: (reason, on) => game.calls.push(['ui', reason, on]), showPauseShell: on => game.calls.push(['shell', on]) };
  const start = state(game);
  const steps = Array.from({ length: random.whole(1, 12) }, () => {
    game.calls = [];
    const user = random.chance(0.4), on = random.chance();
    if (user) pause.userPauseGalactic(game, on);
    else pause.pauseGalactic(game, on);
    tally.music += game.calls.filter(c => c === 'music').length;
    tally.shown += game.calls.filter(c => c[0] === 'shell').length;
    return { user, on, calls: game.calls, after: state(game) };
  });
  tally.steps += steps.length;
  cases.push({ start, steps });
}
write(given, cases, tally);
