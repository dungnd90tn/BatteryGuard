use super::*;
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
        "$writeRequest=$null"
    };
    let code = format!(
        "{}\n{}\n{}",
        include_str!("charge.ps1"),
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
    parse(&run(None)?)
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
    }
    Ok(report)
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
