# tartistealert

Polls the IceCorp ice cream van marker API and prints the distance to the
closest van from a fixed location. Shows a macOS popup alert when a van
comes within the configured distance.

## Requirements

- Rust toolchain with `cargo`
- macOS (the popup alert uses `osascript`)

## Usage

```sh
cargo run -- [-d DISTANCE_KM] [-i INTERVAL_SECONDS]
```

Run the TUI binary:

```sh
cargo run --bin tui -- [-d DISTANCE_KM] [-i INTERVAL_SECONDS]
```

### Options

| Flag | Description | Default |
| --- | --- | --- |
| `-d`, `--distance` | Alert threshold in kilometers | `1.5` |
| `-i`, `--interval` | Polling interval in seconds | `60` |

### Examples

Run with defaults (poll every 60s, alert when a van is within 1.5 km):

```sh
cargo run
```

Poll every 30 seconds and alert when within 3 km:

```sh
cargo run -- -d 3 -i 30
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

Each poll prints a line like:

```
[2026-04-15 14:03:12] closest: Van Gent — 0.87 km
```

When the closest van is within the threshold, a macOS alert dialog is
shown with the van's title and its distance.

## Configuration

The source location and API URL are set as constants at the top of
`src/main.rs`:

- `MY_LAT`, `MY_LON` — your coordinates
- `URL` — the API endpoint
