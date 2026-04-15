#!/usr/bin/env python3
import time
import math
import urllib.request
import json
import subprocess
import argparse

URL = "https://api.icecorp.be/v1/icecreamvanmarkerdata?company_id=8&has_working_day=1"
MY_LAT = 51.0300359
MY_LON = 3.7376798


def haversine_km(lat1, lon1, lat2, lon2):
    R = 6371.0
    p1, p2 = math.radians(lat1), math.radians(lat2)
    dp = math.radians(lat2 - lat1)
    dl = math.radians(lon2 - lon1)
    a = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return 2 * R * math.asin(math.sqrt(a))


def poll():
    with urllib.request.urlopen(URL, timeout=30) as r:
        payload = json.load(r)
    items = payload.get("data", [])
    best = None
    for it in items:
        lat = it.get("latitude")
        lon = it.get("longitude")
        if lat is None or lon is None:
            continue
        d = haversine_km(MY_LAT, MY_LON, float(lat), float(lon))
        if best is None or d < best[0]:
            best = (d, it)
    return best


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("-d", "--distance", type=float, default=1.5,
                        help="alert threshold in km (default: 1.5)")
    parser.add_argument("-i", "--interval", type=float, default=60,
                        help="polling interval in seconds (default: 60)")
    args = parser.parse_args()

    while True:
        ts = time.strftime("%Y-%m-%d %H:%M:%S")
        try:
            best = poll()
            if best is None:
                print(f"[{ts}] no items")
            else:
                d, it = best
                title = it.get("title", "unknown")
                print(f"[{ts}] closest: {title} — {d:.2f} km")
                if d < args.distance:
                    safe_title = title.replace('"', "'")
                    msg = f"{safe_title} is {d:.2f} km away!"
                    subprocess.run([
                        "osascript", "-e",
                        f'display alert "Ice cream nearby" message "{msg}"'
                    ], check=False)
        except Exception as e:
            print(f"[{ts}] error: {e}")
        time.sleep(args.interval)
