# Only use a named counter. Neither battery health nor a rated cycle limit is a count.
function Read-HpCycles {
    foreach ($class in 'HP_BIOSSetting','HP_BIOSSensor') {
        try {
            $rows = Get-CimInstance -Namespace root/HP/InstrumentedBIOS -ClassName $class -Filter "Name LIKE '%Cycle%'" -ErrorAction Stop
            foreach ($row in $rows) {
                if ($row.Name -notmatch '^(Primary )?Battery (Charge )?Cycle Count$') {continue}
                $value = if ($class -eq 'HP_BIOSSensor') {$row.CurrentReading} else {$row.Value}
                if ([string]$value -match '^\s*([0-9]{1,5})(?:\s*/\s*[0-9]+)?\s*$' -and [int]$Matches[1] -lt 65535) {
                    return [int]$Matches[1]
                }
            }
        } catch {}
    }
}

function Read-CycleHistory {
    $path = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()+'.xml')
    try {
        & "$env:SystemRoot\System32\powercfg.exe" /batteryreport /xml /output $path | Out-Null
        if ($LASTEXITCODE -ne 0) {return}
        [xml]([IO.File]::ReadAllText($path))
    } finally {
        if ([IO.File]::Exists($path)) {[IO.File]::Delete($path)}
    }
}

function Measure-CycleHistory([xml]$report, [long]$design) {
    $packs = @($report.BatteryReport.Batteries.Battery)
    if ($packs.Count -ne 1 -or $packs[0].RelativeCapacity -ne '0') {return}
    $capacity = [long]$packs[0].DesignCapacity
    if ($capacity -le 0 -or $capacity -ge 4294967295 -or ($design -gt 0 -and $design -ne $capacity)) {return}
    $reported = [long]$packs[0].CycleCount
    if ($reported -gt 0 -and $reported -lt 65535) {
        return @{cycle_count=$reported;cycle_source='powercfg'}
    }
    # History already aggregates active and connected standby discharge. Never add EnergyDrains again.
    $energy = 0L
    $end = $null
    $start = $null
    $skipped = 0
    foreach ($entry in ($report.BatteryReport.History.HistoryEntry | Sort-Object StartDate)) {
        if ($entry.BatteryChanged -ne '0' -or [long]$entry.DesignCapacity -ne $capacity) {
            $energy = 0L
            $end = $null
            $start = $null
            $skipped = 0
            continue
        }
        # Windows can overlap weekly and daily buckets. Discard the overlapping bucket.
        if (!$entry.StartDate -or $entry.EndDate -le $entry.StartDate -or ($end -and $entry.StartDate -lt $end)) {
            $skipped++
            continue
        }
        $active = [long]$entry.ActiveDcEnergy
        $standby = [long]$entry.CsDcEnergy
        if ($active -lt 0 -or $standby -lt 0 -or $active -ge 4294967295 -or $standby -ge 4294967295) {
            $skipped++
            continue
        }
        if (!$start) {$start=$entry.LocalStartDate}
        $end = $entry.EndDate
        $localEnd = $entry.LocalEndDate
        $energy += $active + $standby
    }
    if ($energy -gt 0) {
        return @{cycle_source='energy_history';cycle_efc=[Math]::Round($energy / $capacity, 1)
            cycle_history=@{discharged_mwh=$energy;design_mwh=$capacity;start=$start;end=$localEnd;skipped=$skipped}}
    }
}

function Set-CycleInfo($pack, $single, $hp, $device) {
    $raw = $pack.cycle_count
    $pack.cycle_count = $null
    $pack.cycle_source = 'unknown'
    if ($single -and $hp) {
        $count = Read-HpCycles
        if ($null -ne $count) {
            $pack.cycle_count = $count
            $pack.cycle_source = 'hp_bios'
            return
        }
    }
    if ($raw -gt 0 -and $raw -lt 65535) {
        $pack.cycle_count = $raw
        $pack.cycle_source = 'wmi'
        return
    }
    if (!$single) {return}
    $key = "$device|$($pack.design_mwh)|$(Get-Date -Format yyyyMMddHH)"
    if ($cycleCache -and $cycleCache.key -eq $key) {
        $info = $cycleCache.info
    } else {
        $info = Measure-CycleHistory (Read-CycleHistory) $pack.design_mwh
    }
    $script:nextCycleCache = @{key=$key;info=$info}
    if ($info) {
        foreach ($name in 'cycle_count','cycle_source','cycle_efc','cycle_history') {
            if ($null -ne $info.$name) {$pack[$name]=$info.$name}
        }
    }
}
