use super::*;
#[cfg_attr(test, allow(dead_code))]
pub fn discover() -> Result<Value> {
    let out = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("discover.ps1"),
        ])
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string().into());
    }
    parse(&out.stdout)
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
fn windows_json() {
    assert_eq!(
        parse(br#"{"batteries":[{"full_mwh":60,"design_mwh":80}]}"#).unwrap()["batteries"][0]
            ["health_percent"],
        75.0
    );
}
