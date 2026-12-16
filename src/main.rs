use serde_json::{json, Value};
use std::{
    env,
    process::ExitCode,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(windows, test))]
mod windows;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
use windows as platform;

fn health(full: Option<u64>, design: Option<u64>) -> Option<f64> {
    let d = design.filter(|v| *v > 0)?;
    Some((full? as f64 * 1000. / d as f64).round() / 10.)
}
fn snapshot() -> Result<Value> {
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
fn save(db: &rusqlite::Connection, v: &Value) -> Result<()> {
    db.execute("CREATE TABLE IF NOT EXISTS snapshots(id INTEGER PRIMARY KEY, utc_s INTEGER NOT NULL, report TEXT NOT NULL)",[])?;
    db.execute(
        "INSERT INTO snapshots(utc_s,report) VALUES (?1,?2)",
        rusqlite::params![v["timestamp_utc_s"].as_i64(), v.to_string()],
    )?;
    Ok(())
}
fn run() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let a = args.iter().map(String::as_str).collect::<Vec<_>>();
    match a.as_slice() {
 []|["discover"]|["status"]=>println!("{}",serde_json::to_string_pretty(&snapshot()?)?),
 ["record",path]|["watch",path,_]=>{
 let interval=a.get(2).map(|s|s.parse::<u64>()).transpose()?;
 if matches!(interval,Some(0..=4)){return Err("Minimum interval is 5 seconds".into())}
 let db=rusqlite::Connection::open(path)?;
 loop{
 let report=snapshot()?;
 save(&db,&report)?;
 println!("{report}");
 if let Some(s)=interval{std::thread::sleep(Duration::from_secs(s))}else{break}
 }
 }
 #[cfg(target_os="linux")]
 ["pause"|"resume",id]|["thresholds",id,_,_]=>{
 linux::control(std::path::Path::new("/sys/class/power_supply"),id,&a)?;
 println!("BatteryGuard: setting verified");
 }
 ["help"|"--help"|"-h"]=>println!("BatteryGuard 0.1.0\n  discover | status\n  record DB\n  watch DB SECONDS\nLinux only (requires driver support):\n  thresholds BAT0 START STOP\n  pause BAT0\n  resume BAT0"),
 _=>return Err("Unsupported command or platform. Try batteryguard --help".into())
 }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("BatteryGuard: {e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn records() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        for _ in 0..2 {
            save(&db, &json!({"timestamp_utc_s":1})).unwrap()
        }
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM snapshots", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
    #[test]
    fn ratios() {
        assert_eq!(health(Some(52), Some(80)), Some(65.));
        assert_eq!(health(Some(1), Some(0)), None);
    }
}
