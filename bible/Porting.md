# Porting

How a piece of the reference becomes the port's ([[A True Port, the Reference Its Measure]]).

1. **Take it from the map.** The Port Map (still to be written, [[Hand-off]]) lists every file of the reference, what
   it does, where its port goes (a rules crate, the client, the host, or nowhere) and how far it has come. Take a row
   whose dependencies are ported.
2. **Read it whole**, and what it calls. Note each behaviour by its file and function.
3. **Split by authority.** What decides an outcome goes to a rules crate, run by the room; what only shows or sounds
   goes to the client. A file that does both is split along that line.
4. **Port into small files.** The reference's largest (`shooter.js` 10,544 lines, `land.js` 9,667, `sim.js` 8,213)
   become several modules each, split by what they do, none over 600 lines ([[Rules]]).
5. **Test the behaviour** through the crate's public functions. Where the reference has a test (`tools/test-*.mjs`),
   its cases come over with the code.
6. **Measure against the reference.** The same seeded battle runs in the reference and in the room, and their
   outcomes are compared within a tolerance: the reference uses the platform's maths, the port does not. The harness
   is built with the first rules crate.
7. **Fill the gaps.** Where the reference's `progression.md` marks a feature partial or missing, or the reference
   departs from the original, the original's behaviour is worked out from its data and its play, and the map's row
   says what was filled and how.
8. **Update the map and the notes** in the same change.
