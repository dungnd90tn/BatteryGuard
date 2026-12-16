[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
$pc = Get-CimInstance Win32_ComputerSystem
$basic = @(Get-CimInstance Win32_Battery)
function Read-WmiBattery($class) {
    try { Get-CimInstance -Namespace root/wmi -ClassName $class } catch {}
}
$static = @(Read-WmiBattery BatteryStaticData)
$full = @(Read-WmiBattery BatteryFullChargedCapacity)
$cycles = @(Read-WmiBattery BatteryCycleCount)
$status = @(Read-WmiBattery BatteryStatus)
$names = @(($static + $full + $status) | Select-Object -ExpandProperty InstanceName -Unique)
$batteries = @(foreach ($key in $names) {
    $d = $static | Where-Object InstanceName -eq $key | Select-Object -First 1
    $f = $full | Where-Object InstanceName -eq $key | Select-Object -First 1
    $c = $cycles | Where-Object InstanceName -eq $key | Select-Object -First 1
    $s = $status | Where-Object InstanceName -eq $key | Select-Object -First 1
    [ordered]@{
        model=$d.DeviceName
        design_mwh=$d.DesignedCapacity
        full_mwh=$f.FullChargedCapacity
        remaining_mwh=$s.RemainingCapacity
        cycle_count=$c.CycleCount
        charging=$s.Charging
        discharging=$s.Discharging
        online=$s.PowerOnline
        voltage_mv=$s.Voltage
    }
})
$cfg=$null
$why=$null
$hold=$null
$restore=$null
$backup=$null
$soc=-1
$file=Join-Path $env:LOCALAPPDATA 'BatteryGuard/hold.json'
if ($basic.Count -eq 1 -and $null -ne $basic[0].EstimatedChargeRemaining -and $batteries.Count -le 1) {
    $soc=[int]$basic[0].EstimatedChargeRemaining
}
try {
    $cfg=Read-Config $pc.Manufacturer
    $backup=Read-Backup $file
    if ($backup) {
        if ($backup.model -eq $pc.Model -and (Same-Config $backup.target $cfg)) {$restore=$backup.before}
        else {$why='Saved limit differs from BIOS. Check BatteryGuard/hold.json before changing settings.'}
    } else {$hold=Get-Hold $cfg $soc}
} catch {$why=$_.Exception.Message}
if ($writeRequest) {
    if ($why -or !$cfg) {throw "Cannot write BIOS. $why"}
    Apply-Request $writeRequest $pc.Manufacturer $pc.Model $soc $file
    Write-Output 'BatteryGuard-Verified'
    return
}
[ordered]@{
    platform='windows'
    vendor=$pc.Manufacturer
    model=$pc.Model
    batteries=$batteries
    win32_batteries=@($basic | Select-Object Name,EstimatedChargeRemaining,BatteryStatus)
    firmware_settings=$cfg
    hold=$hold
    restore=$restore
    control_error=$why
} | ConvertTo-Json -Depth 6 -Compress
