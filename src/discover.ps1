[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
$pc = Get-CimInstance Win32_ComputerSystem
$admin = $false
try {
    $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    $admin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
} catch {}
$biosVersion = try { (Get-CimInstance Win32_BIOS).SMBIOSBIOSVersion } catch { $null }
$basic = @(Get-CimInstance Win32_Battery)
function Read-WmiBattery($class) {
    try { Get-CimInstance -Namespace root/wmi -ClassName $class } catch {}
}
$static = @(Read-WmiBattery BatteryStaticData)
$full = @(Read-WmiBattery BatteryFullChargedCapacity)
$cycles = @(Read-WmiBattery BatteryCycleCount)
$temperatures = @(Read-WmiBattery BatteryTemperature)
$status = @(Read-WmiBattery BatteryStatus)
$names = @(($static + $full + $status) | Select-Object -ExpandProperty InstanceName -Unique)
$batteries = @(foreach ($key in $names) {
    $d = $static | Where-Object InstanceName -eq $key | Select-Object -First 1
    $f = $full | Where-Object InstanceName -eq $key | Select-Object -First 1
    $c = $cycles | Where-Object InstanceName -eq $key | Select-Object -First 1
    $s = $status | Where-Object InstanceName -eq $key | Select-Object -First 1
    $temp = $temperatures | Where-Object {
        $_.InstanceName -eq $key -and $_.Active -ne $false -and
        (!$s.Tag -or !$_.Tag -or $_.Tag -eq $s.Tag)
    } | Select-Object -First 1
    [ordered]@{
        model=$d.DeviceName
        design_mwh=$d.DesignedCapacity
        full_mwh=$f.FullChargedCapacity
        remaining_mwh=$s.RemainingCapacity
        cycle_count=$c.CycleCount
        _temperature_dk=$temp.Temperature
        charging=$s.Charging
        discharging=$s.Discharging
        online=$s.PowerOnline
        voltage_mv=$s.Voltage
    }
})
# AggregateBattery describes the whole system. Never assign its readings to one of several packs.
if (!$writeRequest -and $basic.Count -eq 1 -and $batteries.Count -le 1) {
    try {
        $api = Read-Aggregate
        if (!$api) {throw 'Battery report unavailable'}
        if (!$batteries.Count) { $batteries = @([ordered]@{}) }
        $pack = $batteries[0]
        foreach ($pair in @(
            @('design_mwh',$api.DesignCapacityInMilliwattHours),
            @('full_mwh',$api.FullChargeCapacityInMilliwattHours),
            @('remaining_mwh',$api.RemainingCapacityInMilliwattHours)
        )) {
            $old = $pack[$pair[0]]
            $valid = $pair[1] -gt 0 -or ($pair[0] -eq 'remaining_mwh' -and $pair[1] -eq 0)
            if (($null -eq $old -or $old -eq 4294967295 -or ($old -eq 0 -and $pair[0] -ne 'remaining_mwh')) -and $valid) {
                $pack[$pair[0]] = $pair[1]
            }
        }
        if ($null -ne $api.ChargeRateInMilliwatts) {
            $pack.power_mw = [Math]::Abs([long]$api.ChargeRateInMilliwatts)
        }
        if ($null -eq $pack.charging) { $pack.status = [string]$api.Status }
    } catch {}
}
$cfg=$null
$script:hpAdaptive=@()
$denied=$false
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
} catch {
    $why=$_.Exception.Message
    $denied=($_.CategoryInfo.Category -eq 'PermissionDenied' -or $_.Exception.StatusCode -eq 'AccessDenied' -or $_.FullyQualifiedErrorId -match '80041003|80070005')
}
if ($writeRequest) {
    if ($why -or !$cfg) {throw "Cannot write BIOS. $why"}
    Apply-Request $writeRequest $pc.Manufacturer $pc.Model $soc $file
    Write-Output 'BatteryGuard-Verified'
    return
}
$script:nextCycleCache=$null
$single=($basic.Count -eq 1 -and $batteries.Count -eq 1)
if ($single -and $pc.Manufacturer -match '^(HP\b|Hewlett)' -and !$denied) {
    try {
        $sensors = Get-CimInstance -Namespace root/HP/InstrumentedBIOS -ClassName HP_BIOSNumericSensor -ErrorAction Stop
        $reading = Read-HpBatteryTemperature $sensors
        if ($null -ne $reading) {
            $batteries[0].temperature_c=$reading
            $batteries[0].temperature_source='hp_bios'
        }
    } catch {}
}
foreach ($pack in $batteries) {
    try {
        Set-CycleInfo $pack $single ($pc.Manufacturer -match '^(HP\b|Hewlett)') ($basic.DeviceID -join '|')
    } catch {
        $pack.cycle_count=$null
        $pack.cycle_source='unknown'
    }
}
[ordered]@{
    _cycle_cache=$script:nextCycleCache
    platform='windows'
    is_admin=$admin
    bios_version=$biosVersion
    hp_adaptive=$script:hpAdaptive
    control_denied=$denied
    vendor=$pc.Manufacturer
    model=$pc.Model
    batteries=$batteries
    win32_batteries=@($basic | Select-Object Name,EstimatedChargeRemaining,BatteryStatus)
    firmware_settings=$cfg
    hold=$hold
    restore=$restore
    control_error=$why
} | ConvertTo-Json -Depth 6 -Compress
