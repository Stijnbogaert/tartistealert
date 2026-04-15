# tartistealert

Polls the IceCorp ice cream van marker API and shows the vans ordered by
distance from a fixed location. Includes a CLI mode and a TUI mode, and shows
a macOS popup alert when a van comes within the configured distance.

## Requirements

- Rust toolchain with `cargo`
- `just` for the shortcut commands in `justfile`
- macOS (the popup alert uses `osascript`)

## Usage

Run the TUI with the repo shortcut:

```sh
just tui
```

Run the CLI binary directly:

```sh
cargo run --bin tartistealert -- [-d DISTANCE_KM] [-i INTERVAL_SECONDS]
```

Run the TUI binary directly:

```sh
cargo run --bin tui -- [-d DISTANCE_KM] [-i INTERVAL_SECONDS]
```

Current `justfile` commands:

```sh
just tui
```

### Options

| Flag | Description | Default |
| --- | --- | --- |
| `-d`, `--distance` | Alert threshold in kilometers | `1.5` |
| `-i`, `--interval` | Polling interval in seconds | `60` |
| `-t`, `--test-notification` | Show a test macOS alert and exit | n/a |

### Examples

Run with defaults (poll every 60s, alert when a van is within 1.5 km):

```sh
cargo run --bin tartistealert
```

Poll every 30 seconds and alert when within 3 km:

```sh
cargo run --bin tartistealert -- -d 3 -i 30
```

Send a test notification without polling:

```sh
cargo run --bin tartistealert -- --test-notification
```

Or from the TUI binary:

```sh
cargo run --bin tui -- --test-notification
```

Run the default TUI shortcut from `justfile`:

```sh
just tui
```

## Build

```sh
cargo build --release
```

Build a specific binary:

```sh
cargo build --release --bin tui
```

## Output

The CLI prints a line like:

```
[2026-04-15 14:03:12] closest: Van Gent — 0.87 km
```

When the closest van is within the threshold, a macOS alert dialog is
shown with the van's title and its distance.

## TUI

The TUI shows all vans sorted by ascending distance.

Each row includes:

- van title
- current distance
- inferred approach speed, only when the van is moving toward your location faster than `1 km/h`
- ETA until the van enters the notification range, when that ETA can be estimated from the current distance and inferred speed

Speed and ETA are derived from distance changes between polls, so they may be noisy when API updates are sparse or irregular.

## Configuration

The source location and API URL are set as constants at the top of
`src/lib.rs`:

- `MY_LAT`, `MY_LON` — your coordinates
- `URL` — the API endpoint
