use super::*;
#[cfg(windows)]
#[path = "temperature.rs"]
mod temperature;

fn celsius(tenths_kelvin: u64) -> Option<f64> {
    // Round in integer hundredths to avoid floating-point ties at x.x5 °C.
    if !(1732..=4231).contains(&tenths_kelvin) {
        return None;
    }
    Some(((tenths_kelvin as i64 * 10 - 27315) as f64 / 10.).round() / 10.)
}
// Reuse the hourly powercfg summary across short-lived PowerShell readers.
static CYCLE_CACHE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
fn run(request: Option<&Value>) -> Result<Vec<u8>> {
    let root = std::env::var_os("SystemRoot").ok_or("Missing SystemRoot")?;
    let path =
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut cmd = std::process::Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let init = if let Some(r) = request {
        cmd.env("BG_REQUEST", r.to_string());
        "$writeRequest=$env:BG_REQUEST | ConvertFrom-Json"
    } else {
        cmd.env_remove("BG_CYCLE_CACHE");
        if let Some(cache) = CYCLE_CACHE.lock().unwrap().as_ref() {
            cmd.env("BG_CYCLE_CACHE", cache);
        }
        "$writeRequest=$null; $cycleCache=if ($env:BG_CYCLE_CACHE) {$env:BG_CYCLE_CACHE | ConvertFrom-Json}"
    };
    let code = format!(
        "{}\n{}\n{}\n{}",
        include_str!("charge.ps1"),
        include_str!("cycles.ps1"),
        init,
        include_str!("discover.ps1")
    );
    let out = cmd
        .args(["-NoProfile", "-NonInteractive", "-Command", &code])
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .chars()
            .take(600)
            .collect::<String>()
            .into());
    }
    Ok(out.stdout)
}
pub fn discover() -> Result<Value> {
    let mut report = parse(&run(None)?)?;
    #[cfg(windows)]
    if report["batteries"].as_array().is_some_and(|b| b.len() == 1)
        && report["win32_batteries"]
            .as_array()
            .is_some_and(|b| b.len() == 1)
    {
        let b = &mut report["batteries"][0];
        if b["temperature_c"].is_null() {
            match temperature::read() {
                Ok(raw) => {
                    if let Some(t) = celsius(raw.into()) {
                        b["temperature_c"] = json!(t);
                        b["temperature_source"] = json!("battery_driver");
                    }
                }
                Err(e) => b["temperature_driver_error"] = json!(e.raw_os_error()),
            }
        }
    }
    let cache = report
        .as_object_mut()
        .and_then(|obj| obj.remove("_cycle_cache"));
    *CYCLE_CACHE.lock().unwrap() = cache.filter(Value::is_object).map(|c| c.to_string());
    Ok(report)
}
#[cfg(windows)]
pub fn control(request: &Value) -> Result<()> {
    let raw = run(Some(request))?;
    if String::from_utf8_lossy(&raw).trim() != "BatteryGuard-Verified" {
        return Err("Missing BIOS confirmation".into());
    }
    Ok(())
}
fn parse(bytes: &[u8]) -> Result<Value> {
    let mut report: Value = serde_json::from_slice(bytes)?;
    for b in report["batteries"]
        .as_array_mut()
        .ok_or("Invalid battery list")?
    {
        b["health_percent"] = json!(health(b["full_mwh"].as_u64(), b["design_mwh"].as_u64()));
        let wmi = b
            .as_object_mut()
            .and_then(|o| o.remove("_temperature_dk"))
            .and_then(|v| v.as_u64())
            .and_then(celsius);
        if let Some(t) = wmi {
            b["temperature_c"] = json!(t);
            b["temperature_source"] = json!("wmi");
        } else if !b["temperature_c"].is_number() {
            b["temperature_c"] = Value::Null;
            b["temperature_source"] = json!("unavailable");
        }
    }
    Ok(report)
}
#[cfg(test)]
#[test]
fn temperature_units_and_sources() {
    assert_eq!(celsius(3032), Some(30.1));
    assert_eq!(celsius(0), None);
    assert_eq!(celsius(u32::MAX as u64), None);
    let report = parse(
        br#"{"batteries":[
        {"_temperature_dk":3051},
        {"_temperature_dk":0,"temperature_c":32.1,"temperature_source":"hp_bios"},
        {"_temperature_dk":4294967295}
    ]}"#,
    )
    .unwrap();
    let packs = &report["batteries"];
    assert_eq!(packs[0]["temperature_c"], 32.0);
    assert_eq!(packs[0]["temperature_source"], "wmi");
    assert_eq!(packs[1]["temperature_c"], 32.1);
    assert_eq!(packs[1]["temperature_source"], "hp_bios");
    assert!(packs[2]["temperature_c"].is_null());
    assert_eq!(packs[2]["temperature_source"], "unavailable");
}
#[cfg(test)]
#[test]
fn full_capacity_is_independent_of_charge_level() {
    for now in [0, 12000, 36530] {
        let v = json!({"batteries":[{"remaining_mwh":now,"full_mwh":36530,"design_mwh":43300}]});
        let report = parse(v.to_string().as_bytes()).unwrap();
        assert_eq!(report["batteries"][0]["health_percent"], 84.4);
    }
}
#[cfg(test)]
#[test]
fn windows_json() {
    assert_eq!(
        parse(br#"{"batteries":[{"full_mwh":60,"design_mwh":80}]}"#).unwrap()["batteries"][0]
            ["health_percent"],
        75.0
    );
}
