use std::collections::HashMap;
use std::f64::consts::TAU;
use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use ratatui::prelude::*;
use ratatui::symbols;
use ratatui::text::Span;
use ratatui::widgets::canvas::{Canvas, Line, Points};
use ratatui::widgets::{Block, Borders, Paragraph};
use tartistealert::{
    MY_LAT, MY_LON, VanDistance, parse_arg, parse_coord, poll, show_alert, timestamp,
};

const MIN_MAP_RADIUS_KM: f64 = 2.0;
const MAX_MAP_RADIUS_KM: f64 = 20.0;
const STABLE_SPEED_THRESHOLD_KMH: f64 = 1.0;
const VAN_MARKER: &str = "◆";

#[derive(Clone, Copy)]
enum Trend {
    Approaching,
    Receding,
    Stable,
    Unknown,
}

const TICK_RATE: Duration = Duration::from_millis(100);
const TRUCK: &str = "🍨";
const ROAD_CHAR: char = '·';
const POINT_A: &str = "👉";
const POINT_B: &str = "🏢";

struct VanRow {
    title: String,
    distance_km: f64,
    x_km: f64,
    y_km: f64,
    trend: Trend,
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
    previous_distances: HashMap<String, f64>,
    show_lines: bool,
    show_threshold_ring: bool,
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
            show_lines: true,
            show_threshold_ring: true,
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

                let mut next_distances: HashMap<String, f64> = HashMap::new();
                self.vans = vans
                    .iter()
                    .map(|entry| self.to_van_row(entry, &mut next_distances))
                    .collect();
                self.previous_distances = next_distances;

                let best = &vans[0];
                let title = best
                    .van
                    .title
                    .clone()
                    .unwrap_or_else(|| "unknown".to_owned());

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

    fn to_van_row(&self, entry: &VanDistance, next_distances: &mut HashMap<String, f64>) -> VanRow {
        let lat = entry
            .van
            .latitude
            .as_ref()
            .and_then(parse_coord)
            .unwrap_or(MY_LAT);
        let lon = entry
            .van
            .longitude
            .as_ref()
            .and_then(parse_coord)
            .unwrap_or(MY_LON);
        let title = entry
            .van
            .title
            .clone()
            .unwrap_or_else(|| "unknown".to_owned());
        let key = match entry.van.id {
            Some(id) => format!("id:{id}"),
            None => format!("{title}:{lat:.5}:{lon:.5}"),
        };
        let previous_distance = self.previous_distances.get(&key).copied();
        next_distances.insert(key.clone(), entry.distance_km);

        let approach_speed_kmh = previous_distance.map(|previous_distance| {
            (previous_distance - entry.distance_km) / self.interval.as_secs_f64() * 3600.0
        });
        let trend = match approach_speed_kmh {
            Some(speed) if speed > STABLE_SPEED_THRESHOLD_KMH => Trend::Approaching,
            Some(speed) if speed < -STABLE_SPEED_THRESHOLD_KMH => Trend::Receding,
            Some(_) => Trend::Stable,
            None => Trend::Unknown,
        };
        let eta_to_threshold = approach_speed_kmh.and_then(|speed| {
            if speed <= STABLE_SPEED_THRESHOLD_KMH
                || entry.distance_km <= self.distance_threshold_km
            {
                return None;
            }

            let remaining_distance_km = entry.distance_km - self.distance_threshold_km;
            Some(Duration::from_secs_f64(
                remaining_distance_km / speed * 3600.0,
            ))
        });
        let center_lat_radians = MY_LAT.to_radians();
        let x_km = (lon - MY_LON) * 111.320 * center_lat_radians.cos();
        let y_km = (lat - MY_LAT) * 110.574;

        VanRow {
            title,
            distance_km: entry.distance_km,
            x_km,
            y_km,
            trend,
            approach_speed_kmh,
            eta_to_threshold,
        }
    }

    fn map_radius_km(&self) -> f64 {
        let farthest = self
            .vans
            .iter()
            .map(|van| van.distance_km)
            .fold(0.0_f64, f64::max);
        farthest.clamp(MIN_MAP_RADIUS_KM, MAX_MAP_RADIUS_KM)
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

fn trend_color(trend: Trend) -> Color {
    match trend {
        Trend::Approaching => Color::Green,
        Trend::Receding => Color::Red,
        Trend::Stable => Color::White,
        Trend::Unknown => Color::White,
    }
}

fn circle_points(radius_km: f64) -> Vec<(f64, f64)> {
    let steps = 96;
    (0..steps)
        .map(|step| {
            let angle = step as f64 / steps as f64 * TAU;
            (radius_km * angle.cos(), radius_km * angle.sin())
        })
        .collect()
}

fn ui(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let sections = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(5),
        Constraint::Length(3),
        Constraint::Min(3),
        Constraint::Length(3),
    ])
    .margin(1)
    .split(area);

    frame.render_widget(
        Paragraph::new("tartistealert tui\nPress q to quit")
            .block(Block::default().borders(Borders::ALL).title("Controls")),
        sections[0],
    );

    let updated = app.last_updated.as_deref().unwrap_or("never");
    let error_line = app.error_line.as_deref().unwrap_or("No errors");
    frame.render_widget(
        Paragraph::new(format!(
            "{}\nLast update: {}\nRefresh interval: {:.0}s\nErrors: {}",
            app.status_line,
            updated,
            app.interval.as_secs_f64(),
            error_line
        ))
        .block(Block::default().borders(Borders::ALL).title("Status")),
        sections[1],
    );

    let content = Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(sections[3]);

    // Animation: ice cream truck driving from A to B across the interval.
    let progress = app.interval_progress();
    let inner_width = sections[2].width.saturating_sub(2) as usize;
    let road_width = inner_width
        .saturating_sub(POINT_A.len())
        .saturating_sub(POINT_B.len())
        .saturating_sub(2);
    let truck_char_width = 2;
    let track_len = road_width.saturating_sub(truck_char_width);
    let truck_pos = ((progress * track_len as f64).round() as usize).min(track_len);
    let road_before: String = (0..truck_pos).map(|_| ROAD_CHAR).collect();
    let road_after: String = (0..(track_len - truck_pos)).map(|_| ROAD_CHAR).collect();
    let animation_line = format!(
        "{} {}{}{}{} {:.0}s",
        POINT_A,
        road_before,
        TRUCK,
        road_after,
        POINT_B,
        app.interval.as_secs_f64() * (1.0 - progress)
    );
    frame.render_widget(
        Paragraph::new(animation_line)
            .block(Block::default().borders(Borders::ALL).title("Next Refresh")),
        sections[2],
    );

    let map_radius_km = app.map_radius_km();
    let map = Canvas::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("Map (radius {:.1} km, cap 20 km)", map_radius_km)),
        )
        .marker(symbols::Marker::Braille)
        .x_bounds([-map_radius_km, map_radius_km])
        .y_bounds([-map_radius_km, map_radius_km])
        .paint(|ctx| {
            if app.show_threshold_ring {
                let threshold_ring = circle_points(app.distance_threshold_km);
                ctx.draw(&Points {
                    coords: &threshold_ring,
                    color: Color::DarkGray,
                });
            }
            ctx.draw(&Points {
                coords: &[(0.0, 0.0)],
                color: Color::Cyan,
            });
            ctx.print(
                0.2,
                0.2,
                Span::styled("You", Style::default().fg(Color::Cyan)),
            );

            for van in app.vans.iter().rev() {
                let color = trend_color(van.trend);
                if app.show_lines {
                    ctx.draw(&Line {
                        x1: 0.0,
                        y1: 0.0,
                        x2: van.x_km,
                        y2: van.y_km,
                        color,
                    });
                }
                ctx.print(
                    van.x_km,
                    van.y_km,
                    Span::styled(VAN_MARKER, Style::default().fg(Color::White)),
                );
                let label = format!("{} {:.2}km", van.title, van.distance_km);
                ctx.print(
                    van.x_km + map_radius_km * 0.03,
                    van.y_km + map_radius_km * 0.03,
                    Span::styled(label, Style::default().fg(color)),
                );
            }
        });
    frame.render_widget(map, content[0]);

    let mut van_lines = Vec::new();
    for van in &app.vans {
        let speed_text = match van.approach_speed_kmh {
            Some(speed) if speed > STABLE_SPEED_THRESHOLD_KMH => format!("{speed:.2} km/h toward"),
            Some(speed) if speed < -STABLE_SPEED_THRESHOLD_KMH => {
                format!("{:.2} km/h away", speed.abs())
            }
            _ => String::new(),
        };
        let eta_text = van.eta_to_threshold.map(format_eta).unwrap_or_default();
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
        Paragraph::new(van_lines.join("\n")).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Vans By Distance"),
        ),
        content[1],
    );

    let hotkeys = format!(
        "q quit  l lines:{}  r ring:{}",
        if app.show_lines { "on" } else { "off" },
        if app.show_threshold_ring { "on" } else { "off" }
    );
    frame.render_widget(
        Paragraph::new(hotkeys)
            .block(Block::default().borders(Borders::ALL).title("Hotkeys")),
        sections[4],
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
        {
            match key.code {
                KeyCode::Char('q') => break Ok(()),
                KeyCode::Char('l') => app.show_lines = !app.show_lines,
                KeyCode::Char('r') => app.show_threshold_ring = !app.show_threshold_ring,
                _ => {}
            }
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
