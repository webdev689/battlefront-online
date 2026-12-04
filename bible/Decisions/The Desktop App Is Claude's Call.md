# The Desktop App Is Claude's Call

> Asked whether the port carries the reference's desktop app, Tauri (Windows, macOS, Linux, Android), or No Shores'
> Electron: "Whatever is best"

## What it settles

- Which the desktop app is built on is Claude's call.

## Claude's calls

- Tauri, as the reference's is. Its side of the app is Rust, so it reads the game's files natively through the same
  crates as the bake (`meg`, `gamefs`), and one app serves Windows, macOS, Linux and Android. Electron has no Android.
- The risk: Tauri draws in each system's own web view, and the client draws with WebGPU alone. Windows' is Chromium's;
  macOS's has WebGPU from macOS 26; Linux's (WebKitGTK) has no WebGPU confirmed yet. Each is checked when the client
  first draws, and the Linux app is decided again on what that finds.
