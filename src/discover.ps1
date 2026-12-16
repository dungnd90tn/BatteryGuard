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
        online=$s.PowerOnline
        voltage_mv=$s.Voltage
    }
})
$settings = $null
if ($pc.Manufacturer -match 'Dell') {
    try {
        Import-Module DellBIOSProvider -ErrorAction Stop
        $settings = @(Get-ChildItem 'DellSmbios:\PowerManagement' |
            Where-Object Attribute -match 'BattCharge|CustomCharge' |
            Select-Object Attribute,CurrentValue,PossibleValues)
    } catch { $settings = $null }
} elseif ($pc.Manufacturer -match 'HP|Hewlett') {
    try {
        $settings = @(Get-CimInstance -Namespace root/HP/InstrumentedBIOS -ClassName HP_BIOSEnumeration |
            Where-Object Name -match 'Battery|Charg' |
            Select-Object Name,CurrentValue,PossibleValues)
    } catch { $settings = $null }
}
[ordered]@{
    platform='windows'
    vendor=$pc.Manufacturer
    model=$pc.Model
    batteries=$batteries
    win32_batteries=@($basic | Select-Object Name,EstimatedChargeRemaining,BatteryStatus)
    firmware_settings=$settings
} | ConvertTo-Json -Depth 6 -Compress
