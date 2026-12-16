# All values come from a fresh firmware enumeration. No command text from the UI.
function Read-Dell($name) {
    (Get-Item -Path ("DellSmbios:\PowerManagement\" + $name) -ErrorAction Stop).CurrentValue
}
function Read-Config($vendor) {
    if ($vendor -match '^Dell') {
        Import-Module DellBIOSProvider -Global -WarningAction SilentlyContinue -ErrorAction Stop
        $mode = [string](Read-Dell PrimaryBattChargeCfg)
        $lo = [int](Read-Dell CustomChargeStart)
        $hi = [int](Read-Dell CustomChargeStop)
        if ($mode -notin 'Custom','Adaptive','Standard','ExpressCharge','PrimACUse','Primarily AC Use','Express Charge' -or $lo -lt 50 -or $hi -gt 100 -or $hi -lt ($lo+5)) {throw 'Cannot read Dell custom thresholds'}
        return [pscustomobject]@{kind='Dell';mode=$mode;low=$lo;high=$hi}
    }
    if ($vendor -match '^(HP\b|Hewlett)') {
        $ns = 'root/HP/InstrumentedBIOS'
        $settings = @(Get-CimInstance -Namespace $ns -ClassName HP_BIOSEnumeration -ErrorAction Stop)
        $script:hpAdaptive = @($settings | Where-Object {
            $_.Name -in 'Adaptive Battery Extender','Adaptive Battery Extender Status','Adaptive Battery Optimizer','Adaptive Battery Optimizer Status'
        } | Select-Object Name,CurrentValue)
        foreach ($name in 'Battery Care Function','Battery Health Manager','HP Battery Health Manager') {
            $s = $settings | Where-Object { $_.Name -eq $name -and !$_.IsReadOnly } | Select-Object -First 1
            if (!$s) { continue }
            $choices = @($s.PossibleValues | Where-Object { $_ -is [string] -and $_.Length -gt 0 })
            $active = [string]$s.CurrentValue
            if (!$active) { $active = [string](($s.Value -split ',') | Where-Object { $_ -like '[*]*' } | Select-Object -First 1); $active=$active.TrimStart('*') }
            if ($choices.Count -lt 2 -or $choices -notcontains $active) {continue}
            return [pscustomobject]@{kind='HP';name=$s.Name;mode=$active;choices=$choices}
        }
        throw 'HP BIOS does not expose a supported writable battery profile'
    }
    throw 'Only Dell and HP are supported'
}
function Same-Config($a,$b) {
    if ($a.kind -ne $b.kind -or $a.mode -ne $b.mode) {return $false}
    if ($a.kind -eq 'Dell') {return ($a.low -eq $b.low -and $a.high -eq $b.high)}
    return $a.name -eq $b.name
}
function Write-Dell($key,$value) {
    Set-Item -Path ("DellSmbios:\PowerManagement\" + $key) -Value ([string]$value) -ErrorAction Stop | Out-Null
}
function Write-Config($vendor,$goal) {
    $old = Read-Config $vendor
    if ($old.kind -ne $goal.kind) {throw 'Vendor changed'}
    if (Same-Config $old $goal) {return}
    if ($old.kind -eq 'Dell') {
        if ($goal.mode -notin 'Custom','Adaptive','Standard','ExpressCharge','PrimACUse','Primarily AC Use','Express Charge' -or
            [int]$goal.low -lt 50 -or [int]$goal.high -gt 100 -or [int]$goal.high -lt (5+[int]$goal.low)) {throw 'Invalid Dell configuration'}
        if ($old.mode -ne 'Custom') {Write-Dell PrimaryBattChargeCfg Custom}
        $lo = [int](Read-Dell CustomChargeStart)
        $hi = [int](Read-Dell CustomChargeStop)
        if ($goal.high -gt $hi) {Write-Dell CustomChargeStop ([int]$goal.high)}
        if ($goal.low -ne $lo) {Write-Dell CustomChargeStart ([int]$goal.low)}
        if ($goal.high -lt $hi) {Write-Dell CustomChargeStop ([int]$goal.high)}
        if ($goal.mode -ne 'Custom') {Write-Dell PrimaryBattChargeCfg $goal.mode}
    } else {
        if ($old.name -ne $goal.name -or $old.choices -notcontains $goal.mode) {throw 'Unknown HP profile'}
        $iface = Get-CimInstance -Namespace root/HP/InstrumentedBIOS -ClassName HP_BIOSSettingInterface
        $result = Invoke-CimMethod -InputObject $iface -MethodName SetBIOSSetting -Arguments @{Name=$old.name;Value=[string]$goal.mode;Password=''}
        if ($null -eq $result.ReturnValue -or $result.ReturnValue -ne 0) {throw "HP BIOS error $($result.ReturnValue)"}
    }
    if (!(Same-Config (Read-Config $vendor) $goal)) {throw 'BIOS readback mismatch. Check settings and reboot requirements.'}
}
function Get-Hold($cfg,$soc) {
    if ($soc -lt 0 -or $soc -gt 100) {return}
    $target=$cfg.PSObject.Copy()
    if ($cfg.kind -eq 'Dell') {
        if ($soc -lt 55 -or ($cfg.mode -eq 'Custom' -and $cfg.high -le $soc)) {return}
        $target.mode='Custom';$target.low=50;$target.high=[int][Math]::Floor([double]$soc)
    } else {
        $best=0
        foreach ($option in $cfg.choices) {
            $limit=0
            if ($option -match '^(50|80)\s*%$') {$limit=[int]$Matches[1]}
            elseif ($option -eq 'Maximize My Battery Health') {$limit=80}
            if ($limit -gt 0 -and $limit -le $soc) {
                if ($option -eq $cfg.mode) {return}
                if ($limit -gt $best) {$target.mode=$option;$best=$limit}
            }
        }
        if (!$best) {return}
    }
    return $target
}
function Read-Backup($file) {
    if (Test-Path -LiteralPath $file) {return (Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json)}
}
function Apply-Request($req,$vendor,$model,$soc,$file) {
    $current=Read-Config $vendor
    if (!(Same-Config $current $req.expected)) {throw 'Configuration changed. Refresh first.'}
    $saved=Read-Backup $file
    $target=$current.PSObject.Copy()
    if ($req.action -eq 'resume') {
        if (!$saved -or $saved.model -ne $model -or !(Same-Config $saved.target $current) -or !(Same-Config $req.goal $saved.before)) {throw 'Saved configuration no longer matches'}
        $target=$saved.before
    } else {
        if ($saved) {throw 'Restore or clear the previous temporary limit first'}
        if ($req.action -eq 'hold') {
            $target=Get-Hold $current $soc
            if (!$target -or !(Same-Config $target $req.goal)) {throw 'Battery level changed. Review the limit again.'}
        } elseif ($req.action -eq 'apply') {
            if ($current.kind -eq 'Dell') {
                $target.mode='Custom';$target.low=[int]$req.goal.low;$target.high=[int]$req.goal.high
            } else {$target.mode=[string]$req.goal.mode}
        } else {throw 'Invalid operation'}
    }
    if ($req.action -eq 'hold') {
        $dir=Split-Path $file
        [IO.Directory]::CreateDirectory($dir) | Out-Null
        $json=@{model=$model;before=$current;target=$target} | ConvertTo-Json -Depth 6
        $stream=[IO.File]::Open($file,'CreateNew','Write','None')
        try {$bytes=[Text.Encoding]::UTF8.GetBytes($json);$stream.Write($bytes,0,$bytes.Length);$stream.Flush($true)} finally {$stream.Dispose()}
    }
    try {Write-Config $vendor $target}
    catch {
        $failure=$_.Exception.Message
        try {Write-Config $vendor $current} catch {throw "$failure / Rollback failed: $_"}
        if ($req.action -eq 'hold') {[IO.File]::Delete($file)}
        throw "$failure / Previous settings read back"
    }
    if ($req.action -eq 'resume') {[IO.File]::Delete($file)}
}
function Read-Aggregate {
    [Windows.Devices.Power.Battery,Windows.Devices.Power,ContentType=WindowsRuntime]::AggregateBattery.GetReport()
}

# HP CMI numeric sensor values use BaseUnits * 10^UnitModifier.
function Read-HpBatteryTemperature($sensors) {
    foreach ($sensor in $sensors) {
        if ($sensor.Name -notmatch '^(Primary )?Battery( [0-9]+)? Temp(erature)?( Sensor)?$') {continue}
        if ($null -eq $sensor.CurrentReading -or $null -eq $sensor.UnitModifier -or
            $sensor.CurrentReading -ge 4294967295) {continue}
        $value = $sensor.CurrentReading * [Math]::Pow(10, $sensor.UnitModifier)
        switch ($sensor.BaseUnits) {
            2 { $c = $value }
            3 { $c = ($value - 32) / 1.8 }
            4 { $c = $value - 273.15 }
            default { $c = $null }
        }
        if ($null -ne $c -and $c -ge -100 -and $c -le 150) {
            return [Math]::Round($c, 1, [MidpointRounding]::AwayFromZero)
        }
    }
}
