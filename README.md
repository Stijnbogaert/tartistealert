# icecream_poll

Polls the IceCorp ice cream van marker API and prints the distance to the
closest van from a fixed location. Shows a macOS popup alert when a van
comes within the configured distance.

## Requirements

- Python 3 (uses only the standard library)
- macOS (the popup alert uses `osascript`)

## Usage

```sh
python3 icecream_poll.py [-d DISTANCE_KM] [-i INTERVAL_SECONDS]
```

### Options

| Flag | Description | Default |
| --- | --- | --- |
| `-d`, `--distance` | Alert threshold in kilometers | `1.5` |
| `-i`, `--interval` | Polling interval in seconds | `60` |

### Examples

Run with defaults (poll every 60s, alert when a van is within 1.5 km):

```sh
python3 icecream_poll.py
```

Poll every 30 seconds and alert when within 3 km:

```sh
python3 icecream_poll.py -d 3 -i 30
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
`icecream_poll.py`:

- `MY_LAT`, `MY_LON` — your coordinates
- `URL` — the API endpoint
