# Audio and Video

Sound, music, voices and movies. Columns and values: [[Port Map]].

| Reference file | What it does | Authority | Goes to | Status |
|---|---|---|---|---|
| `public/js/audio.js` | Web Audio player for SFX events, positional voices with stealing, unit voices, ambient loops, music playlists and volumes. | client | client/src/audio | to port |
| `public/js/bink.js` | Plays Bink movies on a canvas from frames decoded in a worker, with sound and looping. | client | client/src/video | to port |
| `public/js/binkdata.js` | Reads a Bink movie header (frames, size, rate, alpha) and picks the decode chunk size. | client | client/src/video | to port |
| `public/js/binkworker.js` | Worker decoding Bink video and sound with the ffmpeg WebAssembly core, streaming frames through a shared ring. | client | client/src/video | to port |
| `public/js/game/galacticmovies.js` | Loads movie definitions and plays Bink movies in holo frames on the HUD. | client | client/src/video | to port |
| `public/js/game/galacticmusic.js` | Starts strategic map music and script-requested music in the galactic mode. | client | client/src/audio | to port |
| `public/js/game/subtitles.js` | Reads and writes the movie subtitles preference in local storage. | client | client/src/video | to port |
| `public/js/game/tacticalintro.js` | Plays the faction's battle intro speech, chosen by present units, with the command bar movie. | client | client/src/audio | to port |
| `public/js/game/tacticalmovies.js` | Plays Bink movies, text crawls and credits in battles with captions; can pause the mode while playing. | client | client/src/video | to port |
| `public/js/game/tacticalspeech.js` | Loads speech and on-screen tutorial text for battles; reports finished story speech back to the story. | split | how long story speech lasts, which the story waits on -> crates/scripts (lengths baked from the game's files); playing speech and showing text -> client/src/audio and client/src/interface | to port |
| `public/js/localizedmedia.js` | Localized speech and audio file names per language, and the localized menu overlay picture. | client | client/src/audio | to port |
| `public/js/speech.js` | Reads SpeechEvents.xml and plays speech events in a queue with localized files, volumes and listeners. | client | client/src/audio | to port |
| `public/js/wavadpcm.js` | Decodes Microsoft ADPCM WAV files into PCM WAV the browser can play. | client | client/src/audio | to port |
| `public/vendor/ffmpeg/` | the FFmpeg core in WebAssembly that decodes Bink movies | vendor | replaced by our own Bink decoding in `client/src/video` | not ported |
