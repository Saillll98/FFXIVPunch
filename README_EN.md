# FFXIVPunch

**A lightweight, zero-intrusion playtime tracker & punch-card app for Final Fantasy XIV on Windows 10/11.**

[简体中文](./README.md) | [Contributing](./CONTRIBUTING.md) | [Changelog](./CHANGELOG.md)

## Features

- **Zero-Intrusion Process Monitoring**: Detects `ffxiv_dx11.exe` / `ffxiv.exe` via standard Win32 read-only APIs without memory reading, DLL injection, or administrator privileges.
- **Crash & Sleep Resilience**: 30-second SQLite WAL heartbeat recovery, automatic session closing on Windows sleep/hibernate/shutdown, multi-instance deduplication, and silent system tray autostart.
- **Custom Day Cutoff Time**: Defaults to `04:00` AM. Cross-cutoff sessions are dynamically split across logical days while preserving raw records for lossless recalculation.
- **Rich Views**: Punch Records (with manual entry/edit/delete), Daily Work Hours summary, Monthly Heatmap Calendar, and customizable Settings.
- **Data Portability & Personalization**: JSON/CSV import & export, custom data directory migration, daily playtime reminder notifications, Light/Dark/System themes, avatar cropping, and custom frosted-glass background images.

## Tech Stack

- **Desktop & Backend**: Tauri 2 + Rust (`rusqlite`, `windows-rs`)
- **Frontend**: Vue 3 + TypeScript + Vite + Tailwind CSS + Pinia

## License

Released under the [MIT License](./LICENSE).
