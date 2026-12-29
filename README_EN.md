# FFXIVPunch

<p align="center">
  <strong>A lightweight, zero-intrusion playtime tracker & punch-card app for Final Fantasy XIV on Windows 10/11.</strong>
</p>

<p align="center">
  <a href="https://github.com/Saillll98/FFXIVPunch/releases/latest">
    <img src="https://img.shields.io/github/v/release/Saillll98/FFXIVPunch?style=flat-square&color=1b6cf5" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20(x64)-0078D6?style=flat-square" alt="Platform" />
  <a href="./LICENSE">
    <img src="https://img.shields.io/github/license/Saillll98/FFXIVPunch?style=flat-square&color=10b981" alt="License" />
  </a>
</p>

<p align="center">
  <a href="./README.md">简体中文</a> ·
  <a href="https://github.com/Saillll98/FFXIVPunch/releases/latest">Download</a> ·
  <a href="./CONTRIBUTING.md">Contributing</a> ·
  <a href="./CHANGELOG.md">Changelog</a>
</p>

---

## Features

- **Zero-Intrusion Process Monitoring**: Detects `ffxiv_dx11.exe` / `ffxiv.exe` via standard Win32 read-only APIs without memory reading, DLL injection, or administrator privileges (excludes launchers).
- **Crash, Sleep & Disconnect Resilience**: 30-second SQLite WAL heartbeat recovery, automatic session closing on Windows sleep/hibernate/shutdown, multi-instance deduplication, configurable short-gap reconnect auto-merge (3 min by default), and silent system tray autostart.
- **Custom Day Cutoff Time**: Defaults to `04:00` AM. Cross-cutoff sessions are dynamically split across logical days while preserving raw records for lossless recalculation.
- **Dedicated Static / Raid Progression Tracker**: Create custom duties with difficulty tags (`Ultimate` / `Savage` / `Other`) and status (`Progging` / `Cleared`), log raid sessions by time range or quick duration presets (`1CD = 2h`), view all-time or monthly stats, and optionally display raid badges in the monthly calendar without double-counting game playtime.
- **Auto-Resetting Daily / Weekly Checklist**: Built-in FFXIV daily/weekly presets with automatic reset countdowns (`23:00` daily and `Tuesday 16:00` weekly by default, fully customizable).
- **In-App One-Click Updates & Personalization**: Stream-download new Windows installers directly inside the app with live progress and optional GitHub mirror prefix support; Light/Dark/System themes, 1:1 avatar cropping, custom frosted-glass background images, and JSON/CSV import & export.

## Download & Installation

1. Visit the **[Latest Release page](https://github.com/Saillll98/FFXIVPunch/releases/latest)**.
2. Expand **Assets** and download `FFXIVPunch_x.x.x_x64-setup.exe` (recommended, ~4 MB) or the `.msi` installer.
3. Run the installer on Windows 10/11 (x64). If Windows SmartScreen appears for an unsigned open-source binary, click **More info → Run anyway**.

## Quick Tour

### Punch Records & Monthly Summary
Automatically logs every login/logout session, splits cross-cutoff overnight sessions (`04:00` by default), and displays monthly total, daily average, and longest single day at the top.

![Punch Records](./docs/images/01-punch-records.png)

### Daily Work Hours & Monthly Heatmap Calendar
Inspect earliest login / latest logout per logical day (with expandable session details) or visualize your monthly activity in a 5-level heatmap calendar with optional raid badges and quick manual entry.

![Daily Work Hours](./docs/images/03-work-hours.png)

![Monthly Heatmap Calendar](./docs/images/04-calendar-heatmap.png)

### Static Raid Progression Tracker
Organize custom duties (`Ultimate` / `Savage` / `Other`), track cumulative or monthly progression hours separately from overall game playtime, and log sessions via start/end time or quick `1CD / 1.5CD / 2CD` presets.

![Raid Progression Tracker](./docs/images/06-raid-prog.png)

![Quick Raid Session Entry](./docs/images/07-raid-entry-modal.png)

### Daily & Weekly Auto-Resetting Checklist
Keep track of roulettes, tribal quests, weekly tomestones, savage reclears, and Wondrous Tails with live reset countdowns.

![Daily and Weekly Checklist](./docs/images/08-todo-list.png)

### Personalization & Dark Mode
Customize your character name, crop and upload an avatar, switch between Light / Dark / System themes, and apply a custom background image with opacity & blur sliders.

![Personalization Dark Mode](./docs/images/05-settings-dark.png)

## Tech Stack

- **Desktop & Backend**: Tauri 2 + Rust (`rusqlite`, `windows-rs`)
- **Frontend**: Vue 3 + TypeScript + Vite + Tailwind CSS + Pinia

## License

Released under the [MIT License](./LICENSE).
