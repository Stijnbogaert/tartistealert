use std::thread;
use std::time::Duration;
use tartistealert::{has_flag, parse_arg, poll, show_alert, test_notification, timestamp};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if has_flag(&args, "-t", "--test-notification") {
        test_notification();
        println!("Test notification sent");
        return;
    }

    let distance_threshold_km = parse_arg(&args, "-d", "--distance", 1.5);
    let interval_seconds = parse_arg(&args, "-i", "--interval", 60.0);

    loop {
        let current_time = timestamp();
        match poll() {
            Ok(vans) if vans.is_empty() => println!("[{current_time}] no items"),
            Ok(vans) => {
                let best = &vans[0];
                let title = best
                    .van
                    .title
                    .clone()
                    .unwrap_or_else(|| "unknown".to_owned());
                let distance_km = best.distance_km;
                println!("[{current_time}] closest: {title} - {distance_km:.2} km");
                if distance_km < distance_threshold_km {
                    show_alert(&title, distance_km);
                }
            }
            Err(error) => println!("[{current_time}] error: {error}"),
        }

        thread::sleep(Duration::from_secs_f64(interval_seconds));
    }
}
