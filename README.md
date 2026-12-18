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
- Overview: totals for today, this week (starting Monday) or all time, and a
  table of every project.
- Reports: hours per day for the current week, stacked by activity.
- Hours are also shown as decimals rounded to two places (30 minutes is 0.50),
  ready to enter on a timesheet.
- CSV export of all finished time entries.
- Dark theme. Narrow windows switch to a single scrolling column.

## Keyboard shortcuts

| Key | Action |
|-----|--------|
| `1` | Start Active Tasking |
| `2` | Start AI Generating |
| `Space` | Pause, or resume the last activity |
| `M` | Mark a milestone |
| `Ctrl+N` (`Cmd+N` on macOS) | New project |

Shortcuts are ignored while you are typing in a text field or a dialog is open.

## Build and run

You need a recent stable [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/Luke-6723/Timey.git
cd Timey
cargo run --release
```

Run the tests with `cargo test`.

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

**Export CSV…** writes every finished time entry, oldest first, with these
columns:

| Column | Example |
|--------|---------|
| `project` | `Timey` |
| `activity` | `Active Tasking` |
| `start` | `2026-12-18 10:00:00` |
| `end` | `2026-12-18 10:30:00` |
| `duration` | `0:30:00` |
| `duration_hours` | `0.50` |
| `duration_seconds` | `1800` |

Times are in your local time zone. A timer that is still running is not included
until it is paused or switched.

## Licence

MIT. See [LICENSE](LICENSE).
