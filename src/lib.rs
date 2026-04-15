use std::process::Command;
use std::time::Duration;

pub const URL: &str =
    "https://api.icecorp.be/v1/icecreamvanmarkerdata?company_id=8&has_working_day=1";
pub const MY_LAT: f64 = 51.0300359;
pub const MY_LON: f64 = 3.7376798;

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ApiResponse {
    #[serde(default)]
    pub data: Vec<Van>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Van {
    pub id: Option<u64>,
    pub latitude: Option<serde_json::Value>,
    pub longitude: Option<serde_json::Value>,
    pub title: Option<String>,
}

#[derive(Clone, Debug)]
pub struct VanDistance {
    pub distance_km: f64,
    pub van: Van,
}

pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let radius_km = 6371.0;
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * radius_km * a.sqrt().asin()
}

pub fn parse_coord(value: &serde_json::Value) -> Option<f64> {
    match value {
        serde_json::Value::Number(number) => number.as_f64(),
        serde_json::Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

pub fn poll() -> Result<Vec<VanDistance>, String> {
    let mut response = ureq::get(URL)
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call()
        .map_err(|err| err.to_string())?;
    let payload: ApiResponse = response
        .body_mut()
        .read_json()
        .map_err(|err| err.to_string())?;

    let mut vans = Vec::new();
    for van in payload.data {
        let lat = van.latitude.as_ref().and_then(parse_coord);
        let lon = van.longitude.as_ref().and_then(parse_coord);
        let (lat, lon) = match (lat, lon) {
            (Some(lat), Some(lon)) => (lat, lon),
            _ => continue,
        };

        let distance_km = haversine_km(MY_LAT, MY_LON, lat, lon);
        vans.push(VanDistance { distance_km, van });
    }

    vans.sort_by(|left, right| left.distance_km.total_cmp(&right.distance_km));
    Ok(vans)
}

pub fn timestamp() -> String {
    let output = Command::new("date").arg("+%Y-%m-%d %H:%M:%S").output();
    match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }
        _ => "unknown-time".to_owned(),
    }
}

pub fn show_alert(title: &str, distance_km: f64) {
    let safe_title = title.replace('"', "'");
    let message = format!("{safe_title} is {distance_km:.2} km away!");
    let script = format!("display alert \"Ice cream nearby\" message \"{message}\"");

    let _ = Command::new("osascript").arg("-e").arg(script).status();
}

pub fn test_notification() {
    show_alert("Test van", 0.42);
}

pub fn parse_arg(args: &[String], short: &str, long: &str, default: f64) -> f64 {
    let mut i = 0;
    while i < args.len() {
        let current = &args[i];
        if current == short || current == long {
            if let Some(value) = args.get(i + 1).and_then(|value| value.parse().ok()) {
                return value;
            }
        }
        i += 1;
    }
    default
}

pub fn has_flag(args: &[String], short: &str, long: &str) -> bool {
    args.iter().any(|arg| arg == short || arg == long)
}
