use std::io;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use tartistealert::{parse_arg, poll, show_alert, timestamp, VanDistance};

const TICK_RATE: Duration = Duration::from_millis(100);
const TRUCK: &str = "🍨";
const ROAD_CHAR: char = '·';
const POINT_A: &str = "👉";
const POINT_B: &str = "🏢";

struct VanRow {
    title: String,
    distance_km: f64,
    approach_speed_kmh: Option<f64>,
    eta_to_threshold: Option<Duration>,
}

struct App {
    distance_threshold_km: f64,
    interval: Duration,
    interval_start: Instant,
    last_updated: Option<String>,
    status_line: String,
    error_line: Option<String>,
    last_alerted_title: Option<String>,
    vans: Vec<VanRow>,
    previous_distances: HashMap<u64, f64>,
}

impl App {
    fn new(distance_threshold_km: f64, interval: Duration) -> Self {
        Self {
            distance_threshold_km,
            interval,
            interval_start: Instant::now(),
            last_updated: None,
            status_line: "Waiting for first poll".to_owned(),
            error_line: None,
            last_alerted_title: None,
            vans: Vec::new(),
            previous_distances: HashMap::new(),
        }
    }

    /// Returns a value in [0.0, 1.0] representing how far through the current
    /// refresh interval we are (0 = just refreshed, 1 = about to refresh).
    fn interval_progress(&self) -> f64 {
        let elapsed = self.interval_start.elapsed().as_secs_f64();
        let total = self.interval.as_secs_f64();
        (elapsed / total).clamp(0.0, 1.0)
    }

    fn refresh(&mut self) {
        self.interval_start = Instant::now();
        let current_time = timestamp();
        self.last_updated = Some(current_time.clone());

        match poll() {
            Ok(vans) if vans.is_empty() => {
                self.status_line = "No vans with coordinates available".to_owned();
                self.vans.clear();
                self.error_line = None;
                self.last_alerted_title = None;
            }
            Ok(vans) => {
                self.status_line = format!("Loaded {} vans at {current_time}", vans.len());
                self.error_line = None;

                let mut next_distances = HashMap::new();
                self.vans = vans
                    .iter()
                    .map(|entry| self.to_van_row(entry, &mut next_distances))
                    .collect();
                self.previous_distances = next_distances;

                let best = &vans[0];
                let title = best.van.title.clone().unwrap_or_else(|| "unknown".to_owned());

                if best.distance_km < self.distance_threshold_km
                    && self.last_alerted_title.as_deref() != Some(title.as_str())
                {
                    show_alert(&title, best.distance_km);
                    self.last_alerted_title = Some(title);
                } else if best.distance_km >= self.distance_threshold_km {
                    self.last_alerted_title = None;
                }
            }
            Err(error) => {
                self.status_line = format!("Last poll failed at {current_time}");
                self.error_line = Some(error);
            }
        }
    }

    fn to_van_row(&self, entry: &VanDistance, next_distances: &mut HashMap<u64, f64>) -> VanRow {
        let van_id = entry.van.id.unwrap_or(0);
        let previous_distance = self.previous_distances.get(&van_id).copied();
        next_distances.insert(van_id, entry.distance_km);

        let approach_speed_kmh = previous_distance.map(|previous_distance| {
            (previous_distance - entry.distance_km) / self.interval.as_secs_f64() * 3600.0
        });
        let eta_to_threshold = approach_speed_kmh.and_then(|speed| {
            if speed <= 1.0 || entry.distance_km <= self.distance_threshold_km {
                return None;
            }

            let remaining_distance_km = entry.distance_km - self.distance_threshold_km;
            Some(Duration::from_secs_f64(remaining_distance_km / speed * 3600.0))
        });

        VanRow {
            title: entry
                .van
                .title
                .clone()
                .unwrap_or_else(|| format!("van-{van_id}")),
            distance_km: entry.distance_km,
            approach_speed_kmh,
            eta_to_threshold,
        }
    }
}

fn format_eta(duration: Duration) -> String {
    let total_minutes = duration.as_secs() / 60;
    let hours = total_minutes / 60;
    let minutes = total_minutes % 60;

    if hours > 0 {
        format!("ETA {hours}h {minutes}m")
    } else {
        format!("ETA {minutes}m")
    }
}

fn ui(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let sections = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(5),
        Constraint::Length(3),
        Constraint::Min(3),
    ])
    .margin(1)
    .split(area);

    frame.render_widget(
        Paragraph::new("tartistealert tui\nPress q to quit")
            .block(Block::default().borders(Borders::ALL).title("Controls")),
        sections[0],
    );

    let updated = app.last_updated.as_deref().unwrap_or("never");
    frame.render_widget(
        Paragraph::new(format!(
            "{}\nLast update: {}\nRefresh interval: {:.0}s",
            app.status_line,
            updated,
            app.interval.as_secs_f64()
        ))
        .block(Block::default().borders(Borders::ALL).title("Status")),
        sections[1],
    );

    // Animation: ice cream truck driving from A to B across the interval
    let progress = app.interval_progress();
    let inner_width = sections[2].width.saturating_sub(2) as usize; // subtract borders
    let road_width = inner_width
        .saturating_sub(POINT_A.len())
        .saturating_sub(POINT_B.len())
        .saturating_sub(2); // spaces around labels
    let truck_char_width = 2; // emoji is 2 columns wide
    let track_len = road_width.saturating_sub(truck_char_width);
    let truck_pos = ((progress * track_len as f64).round() as usize).min(track_len);
    let road_before: String = (0..truck_pos).map(|_| ROAD_CHAR).collect();
    let road_after: String = (0..(track_len - truck_pos)).map(|_| ROAD_CHAR).collect();
    let animation_line = format!(
        "{} {}{}{}{} {}",
        POINT_A, road_before, TRUCK, road_after, POINT_B,
        format!("{:.0}s", app.interval.as_secs_f64() * (1.0 - progress))
    );
    frame.render_widget(
        Paragraph::new(animation_line)
            .block(Block::default().borders(Borders::ALL).title("Next Refresh")),
        sections[2],
    );

    let mut van_lines = Vec::new();
    for van in &app.vans {
        let speed_text = match van.approach_speed_kmh {
            Some(speed) if speed > 1.0 => format!("{speed:.2} km/h toward"),
            _ => String::new(),
        };
        let eta_text = van
            .eta_to_threshold
            .map(format_eta)
            .unwrap_or_default();
        let details = match (speed_text.is_empty(), eta_text.is_empty()) {
            (false, false) => format!("{speed_text}  {eta_text}"),
            (false, true) => speed_text,
            (true, false) => eta_text,
            (true, true) => String::new(),
        };
        van_lines.push(format!(
            "{:<18} {:>6.2} km  {}",
            van.title, van.distance_km, details
        ));
    }
    if van_lines.is_empty() {
        van_lines.push("No vans to display".to_owned());
    }

    frame.render_widget(
        Paragraph::new(van_lines.join("\n"))
            .block(Block::default().borders(Borders::ALL).title("Vans By Distance")),
        sections[3],
    );

    let error_text = app.error_line.as_deref().unwrap_or("No errors");
    let overlay = Rect {
        x: area.x.saturating_add(2),
        y: area.height.saturating_sub(5),
        width: area.width.saturating_sub(4),
        height: 3,
    };
    frame.render_widget(
        Paragraph::new(error_text)
            .block(Block::default().borders(Borders::ALL).title("Errors")),
        overlay,
    );
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let distance_threshold_km = parse_arg(&args, "-d", "--distance", 1.5);
    let interval = Duration::from_secs_f64(parse_arg(&args, "-i", "--interval", 60.0));

    enable_raw_mode()?;
    let mut terminal = ratatui::init();
    let mut app = App::new(distance_threshold_km, interval);
    app.refresh();
    let mut next_refresh = Instant::now() + interval;

    let result = loop {
        terminal.draw(|frame| ui(frame, &app))?;

        // Use a short tick so the animation updates smoothly, but never
        // wait longer than the remaining time until the next data refresh.
        let time_to_refresh = next_refresh.saturating_duration_since(Instant::now());
        let timeout = time_to_refresh.min(TICK_RATE);

        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.code == KeyCode::Char('q')
        {
            break Ok(());
        }

        if Instant::now() >= next_refresh {
            app.refresh();
            next_refresh = Instant::now() + interval;
        }
    };

    disable_raw_mode()?;
    ratatui::restore();
    result
}
