# Timey

A small desktop time tracker for work done alongside AI tools. Each project's time
is split into two activities:

- **Active Tasking**: you are doing the work yourself, such as testing, prompting
  or reviewing.
- **AI Generating**: a model is generating and you are waiting on it.

One click, or one key, switches between them. Mark milestones as you reach them
to see how long each one took and how that time was split.

## Features

- A two-part switch for Active Tasking and AI Generating, plus pause and resume.
- The running timer shows in the window title, so you can see it from the taskbar.
- Milestones: the time since the previous milestone, split by activity, and a
  timeline of today with a flag at each milestone.
- Turns: each prompt counts as a turn, so every milestone shows how many prompts
  it took. A turn is counted when AI Generating starts from Active Tasking or
  from idle.
- Sessions: run several AI sessions in one project, such as more than one
  terminal. Every project has a Main session; add named ones and each gets a
  Prompt button that counts turns for that session alone.
- Pay: give a project a default hourly rate or fixed price per milestone, in its
  own currency, and change it for any one milestone. Hourly pay can cover all
  tracked time or Active Tasking only.
- Overview: totals and pay earned for today, this week (starting Monday) or all
  time, and a table of every project.
- Reports: hours per day for the current week, stacked by activity.
- Hours are also shown as decimals rounded to two places (30 minutes is 0.50),
  ready to enter on a timesheet.
- CSV export of time entries, and of milestones with their turns and pay.
- Dark theme. Narrow windows switch to a single scrolling column.

## Keyboard shortcuts

| Key | Action |
|-----|--------|
| `1` | Start Active Tasking |
| `2` | Start AI Generating |
| `Space` | Pause, or resume the last activity |
| `M` | Mark a milestone |
| `Ctrl+1` to `Ctrl+9` (`Cmd` on macOS) | Count a prompt in that session row, Main first |
| `Ctrl+N` (`Cmd+N` on macOS) | New project |

Shortcuts are ignored while you are typing in a text field or a dialog is open.

## Download

Windows builds come from GitHub Actions:

- Tagged versions are published on the
  [Releases page](https://github.com/Luke-6723/Timey/releases).
- The latest build from `master` is attached to the newest
  [CI run](https://github.com/Luke-6723/Timey/actions/workflows/ci.yml) as
  `timey-windows-x64`. You need to be signed in to GitHub to download it.

The exe is not code-signed, so Windows SmartScreen may warn the first time you run
it. Choose **More info**, then **Run anyway**.

## Build and run

You need a recent stable [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/Luke-6723/Timey.git
cd Timey
cargo run --release
```

Run the tests with `cargo test`.

CI runs fmt, clippy and the tests on Windows for every push and pull request, then
builds the release exe. Pushing a tag such as `v0.1.0` also publishes that exe as a
GitHub release.

Timey is built and tested on Windows. It uses cross-platform libraries and should
also build on macOS and Linux, but that has not been tested yet.

## Your data

Everything is kept in one JSON file, saved after every change:

- Windows: `%APPDATA%\Timey\data\timey.json`
- macOS and Linux: Timey's folder in the system's standard application data
  location

If the file cannot be read, Timey renames it to
`timey.corrupt-<date>-<time>.json`, starts with no data and tells you, so
nothing is overwritten.

Closing the window stops a running timer, so time is never counted while Timey is
closed.

## CSV export

**Export CSV…** offers two files.

**Time entries** lists every finished stretch of time, oldest first:

| Column | Example |
|--------|---------|
| `project` | `Timey` |
| `activity` | `Active Tasking` |
| `start` | `2026-12-18 10:00:00` |
| `end` | `2026-12-18 10:30:00` |
| `duration` | `0:30:00` |
| `duration_hours` | `0.50` |
| `duration_seconds` | `1800` |

A timer that is still running is not included until it is paused or switched.

**Milestones with pay** lists every milestone, oldest first:

| Column | Example |
|--------|---------|
| `project` | `Timey` |
| `milestone` | `Login flow working` |
| `reached` | `2026-12-18 11:00:00` |
| `duration` | `1:00:00` |
| `duration_hours` | `1.00` |
| `turns` | `7` |
| `session_turns` | `Main: 5; API terminal: 2` |
| `billed_hours` | `0.67` (hourly pay only) |
| `pay_type` | `hourly` or `fixed` |
| `hourly_rate` | `40.00` |
| `amount` | `26.80` |
| `currency` | `$` |

Times are in your local time zone. Hourly amounts are the hours shown, rounded to
0.01 h, times the rate.

## Licence

MIT. See [LICENSE](LICENSE).
