# The Client Is TypeScript Drawing With WebGPU

> Asked whether to port the reference's client to TypeScript and WebGPU in a worker, as No Shores' client is, or keep
> its JavaScript and three.js client with only its rules replaced: "Typescript and WebGPU"

## What it settles

- The client is ported to strict TypeScript and draws with WebGPU, as No Shores' does. The reference's three.js
  client is not kept.

## Claude's calls

- WebGPU alone: the reference's WebGL path is not ported, as No Shores draws with WebGPU only.
- The client reads the game's files through the format crates compiled to WebAssembly, so the bake and the client
  read them one way ([[Architecture]], "The client").
