# Tributary — Design

A Linux download manager in Rust. The user wants a working app, built in stages and tested after each one.

## Goals
- Segmented HTTP downloads: 8 connections by default, 32 at most. Work is re-split dynamically: when a segment finishes, the largest remaining segment is split in half. Falls back to one connection when the server ignores `Range` or gives no length.
- Pause, resume and retry that survive restarts. Segment progress is saved in SQLite.
- Multiple mirrors per download, with failover. A mirror that fails is skipped. Optional SHA-256 check.
- Queue (N downloads at once), scheduler (start/stop times), global and per-download speed limits, and automatic folders by file type.
- Slint GUI with a dark theme (deep teal accent) and a light theme.
- Firefox and Chrome extension: a right-click "Download with Tributary" item, plus an optional takeover of all downloads above a size threshold (off by default).
- Packages: .deb, .rpm and AppImage.

## Non-goals / anti-goals
- No DRM bypass and no stream ripping. Downloads are plain HTTP(S) only.
- Respect the server: honour `Retry-After` and 429/503, back off exponentially, and use fewer connections when a server refuses more (it resets connections or returns 429). Send a clear User-Agent.

## Architecture (Cargo workspace)
- `tributary-core` (library): engine, SQLite store, queue, scheduler, limiter (token bucket), categories, config.
- `tributary` (binary): the CLI (`add`, `list`, `pause`, `resume`, `remove`, `daemon`, `config`) and the GUI (`tributary gui`, or launched with no arguments).
- One daemon process owns the engine. The GUI hosts the engine in-process; the CLI talks to a running instance over a Unix socket (JSON lines), and runs the engine itself if none is running.
- `tributary-host`: the native-messaging bridge, which forwards links from the browser to the socket and starts the app if needed.
- `extension/`: one WebExtension (Manifest V3) for both Firefox and Chrome, with per-browser manifests.

## Stack
tokio, reqwest (rustls), rusqlite (bundled), Slint, sha2, clap, serde.

## Storage
- `~/.local/share/tributary/tributary.db` holds downloads, segments, mirrors and settings.
- Data is written to `<name>.part`, which is preallocated, and renamed when the download completes.
- Default save folders: `~/Downloads/{Video,Music,Archives,Documents,Programs,Images,Other}`.

## Testing
Unit tests, plus integration tests against a local test HTTP server (with and without Range support, flaky mirrors, rate-limit responses). Built and run on Ubuntu under WSL.

## Left to the builder
Exact UI layout, the column set, the socket protocol details, and the scheduler UI.
