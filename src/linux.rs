use super::*;
use std::{fs, path::Path};
const START: &str = "charge_control_start_threshold";
const STOP: &str = "charge_control_end_threshold";
const MODE: &str = "charge_behaviour";
fn get(p: &Path, k: &str) -> Option<String> {
    Some(fs::read_to_string(p.join(k)).ok()?.trim().to_owned())
}
fn number(p: &Path, k: &str) -> Option<u64> {
    get(p, k)?.parse().ok()
}
fn supports(s: &str, k: &str) -> bool {
    s.split_whitespace()
        .any(|v| v.trim_matches(['[', ']']) == k)
}
fn battery(p: &Path) -> Value {
    let n = |k| number(p, k);
    let mode = get(p, MODE).unwrap_or_default();
    let h = health(n("energy_full"), n("energy_full_design"))
        .or_else(|| health(n("charge_full"), n("charge_full_design")));
    json!({"id":p.file_name().unwrap().to_string_lossy(),"manufacturer":get(p,"manufacturer"),"model":get(p,"model_name"),
 "status":get(p,"status"),"percent":n("capacity"),"health_percent":h,"cycle_count":n("cycle_count"),
 "energy_now_uwh":n("energy_now"),"energy_full_uwh":n("energy_full"),"energy_design_uwh":n("energy_full_design"),
 "voltage_uv":n("voltage_now"),"current_ua":get(p,"current_now").and_then(|v|v.parse::<i64>().ok()),"power_uw":n("power_now"),
 "temperature_c":get(p,"temp").and_then(|v|v.parse::<i32>().ok()).map(|v|v as f64/10.),
 "start_percent":n(START),"stop_percent":n(STOP),"charge_behaviour":mode,
 "thresholds_exposed":n(START).is_some()&&n(STOP).is_some(),"pause_exposed":supports(&mode,"inhibit-charge")&&supports(&mode,"auto")})
}
fn present(p: &Path) -> bool {
    get(p, "type").as_deref() == Some("Battery")
        && get(p, "present").as_deref() != Some("0")
        && get(p, "scope").as_deref() != Some("Device")
}
pub fn discover() -> Result<Value> {
    let d = Path::new("/sys/class/dmi/id");
    let mut batteries = vec![];
    for entry in fs::read_dir("/sys/class/power_supply")? {
        let p = entry?.path();
        if present(&p) {
            batteries.push(battery(&p))
        }
    }
    Ok(
        json!({"platform":"linux","vendor":get(d,"sys_vendor"),"model":get(d,"product_name"),"batteries":batteries}),
    )
}
fn set(p: &Path, k: &str, v: &str) -> Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(p.join(k))?
        .write_all(format!("{v}\n").as_bytes())?;
    let actual = get(p, k).ok_or("Readback failed")?;
    if actual != v && !(k == MODE && actual.split_whitespace().any(|x| x == format!("[{v}]"))) {
        return Err(format!("Unexpected {k}: {actual}").into());
    }
    Ok(())
}
use std::io::Write;
pub fn control(root: &Path, id: &str, args: &[&str]) -> Result<()> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err("Invalid battery ID".into());
    }
    let p = &root.join(id);
    if !present(p) {
        return Err("Battery unavailable".into());
    }
    match args {
        [op @ ("pause" | "resume"), _] => {
            let modes = get(p, MODE).ok_or("No charge_behaviour")?;
            let target = if *op == "pause" {
                "inhibit-charge"
            } else {
                "auto"
            };
            if !supports(&modes, target) || !supports(&modes, "auto") {
                return Err("Unsupported charge behaviour".into());
            }
            set(p, MODE, target)
        }
        ["thresholds", _, a, b] => {
            let (a, b) = (a.parse::<u64>()?, b.parse::<u64>()?);
            if a < 50 || b > 100 || a > 95 || a + 5 > b {
                return Err("Use start 50..95, stop <=100, gap >=5".into());
            }
            let x = number(p, START).ok_or("No start threshold")?;
            let y = number(p, STOP).ok_or("No stop threshold")?;
            let mut changes = [(START, a, x), (STOP, b, y)];
            if a > x {
                changes.reverse()
            }
            eprintln!("Previous thresholds: {x} {y}");
            for (i, (k, v, old)) in changes.iter().enumerate() {
                if v == old {
                    continue;
                }
                if let Err(e) = set(p, k, &v.to_string()) {
                    for (key, _, prior) in changes[..=i].iter().rev() {
                        if number(p, key) != Some(*prior)
                            && set(p, key, &prior.to_string()).is_err()
                        {
                            eprintln!("Restore failed for {key}. Check firmware settings.")
                        }
                    }
                    return Err(e);
                }
            }
            if number(p, START) != Some(a) || number(p, STOP) != Some(b) {
                return Err("Thresholds changed during verification. Check firmware.".into());
            }
            Ok(())
        }
        _ => Err("Invalid operation".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mock_battery() -> Result<()> {
        let root = std::env::temp_dir().join(format!("bg-test-{}", std::process::id()));
        fs::create_dir(&root)?;
        let p = root.join("BAT0");
        fs::create_dir(&p)?;
        for (k, v) in [
            ("type", "Battery"),
            ("charge_full", "70"),
            ("charge_full_design", "80"),
            (START, "50"),
            (STOP, "60"),
            (MODE, "[auto] inhibit-charge"),
        ] {
            fs::write(p.join(k), v)?;
        }
        assert_eq!(battery(&p)["health_percent"], 87.5);
        assert!(control(&root, "../BAT0", &["pause", "BAT0"]).is_err());
        assert!(control(&root, "BAT0", &["thresholds", "BAT0", "80", "81"]).is_err());
        control(&root, "BAT0", &["thresholds", "BAT0", "75", "90"])?;
        assert_eq!(number(&p, START), Some(75));
        assert_eq!(number(&p, STOP), Some(90));
        control(&root, "BAT0", &["pause", "BAT0"])?;
        assert_eq!(get(&p, MODE).unwrap(), "inhibit-charge");
        fs::write(p.join(MODE), "auto [inhibit-charge]")?;
        control(&root, "BAT0", &["resume", "BAT0"])?;
        assert_eq!(get(&p, MODE).unwrap(), "auto");
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
