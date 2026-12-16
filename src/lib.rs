use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[cfg(any(target_os = "linux", test))]
pub mod linux;
#[cfg(any(windows, test))]
pub mod windows;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
use windows as platform;

fn health(full: Option<u64>, design: Option<u64>) -> Option<f64> {
    let d = design.filter(|v| *v > 0)?;
    Some((full? as f64 * 1000. / d as f64).round() / 10.)
}
pub fn snapshot() -> Result<Value> {
    let mut report = platform::discover()?;
    if ["batteries", "win32_batteries"]
        .iter()
        .all(|k| report[*k].as_array().is_none_or(Vec::is_empty))
    {
        report["message"] =
            json!("Không phát hiện pin hệ thống. Đây là trạng thái bình thường trên PC để bàn.");
    }
    report["timestamp_utc_s"] = json!(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ratios() {
        assert_eq!(health(Some(52), Some(80)), Some(65.));
        assert_eq!(health(Some(1), Some(0)), None);
    }
}
