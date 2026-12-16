# Run in a fresh pwsh process. Every vendor API is replaced by a local fake.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../src/charge.ps1"
. "$PSScriptRoot/../src/cycles.ps1"
function Read-CycleHistory {}
$folder=Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$file=Join-Path $folder 'hold.json'
function Assert-True($condition,$desc) {
 if (!$condition) {throw "FAILED: $desc"}
 Write-Output "PASS $desc"
}
function Expect-Failure($block,$desc) {
 $failed=$false
 try {& $block} catch {$failed=$true}
 Assert-True $failed $desc
}
function Import-Module {}
function Read-Aggregate {
 [pscustomobject]@{DesignCapacityInMilliwattHours=43300; FullChargeCapacityInMilliwattHours=36530; RemainingCapacityInMilliwattHours=0; ChargeRateInMilliwatts=-10412; Status='Discharging'}
}
function Get-Item($Path) {
 $key=($Path -split '\\')[-1]
 [pscustomobject]@{CurrentValue=$script:values[$key]}
}
function Set-Item($Path,$Value) {
 $key=($Path -split '\\')[-1]
 if ($key -eq $script:failKey) {$script:failKey='';throw 'Test failure'}
 if ($key -eq 'CustomChargeStop' -and [int]$Value -lt (5+[int]$script:values.CustomChargeStart)) {throw 'invalid order'}
 if ($key -eq 'CustomChargeStart' -and ([int]$Value+5) -gt [int]$script:values.CustomChargeStop) {throw 'invalid order'}
 $script:values[$key]=$Value
}
function Get-CimInstance($ClassName,$Namespace) {
 switch ($ClassName) {
 'BatteryTemperature' {$script:tempRows}
 'BatteryStatus' {$script:statusRow}
 'HP_BIOSNumericSensor' {$script:hpSensor}
 'HP_BIOSEnumeration' {$script:hpSetting}
 'HP_BIOSSettingInterface' {[pscustomobject]@{Test=$true}}
 'Win32_ComputerSystem' {[pscustomobject]@{Manufacturer=$script:vendor;Model='Laptop'}}
 'Win32_Battery' {[pscustomobject]@{EstimatedChargeRemaining=87}}
 }
}
function Invoke-CimMethod($InputObject,$MethodName,$Arguments) {
 if ($MethodName -ne 'SetBIOSSetting' -or $Arguments.Name -ne $script:hpSetting.Name) {throw 'bad call'}
 if (!$script:denied) {$script:hpSetting.CurrentValue=$Arguments.Value}
 [pscustomobject]@{ReturnValue=if($script:denied){6}else{0}}
}
function Request($action,$cfg,$goal,$soc=87) {
 Apply-Request ([pscustomobject]@{action=$action;expected=$cfg;goal=$goal}) $script:vendor Laptop $soc $file
}
$script:values=@{PrimaryBattChargeCfg='Adaptive';CustomChargeStart=50;CustomChargeStop=60}
$script:vendor='Dell Inc.'
$orig=Read-Config $vendor
Assert-True (!(Get-Hold $orig 54)) 'Dell below 55'
$hold=Get-Hold $orig 87
Expect-Failure {Request hold $orig $hold 86} 'changed SOC'
Request hold $orig $hold
Assert-True ((Same-Config $hold (Read-Config $vendor)) -and (Test-Path $file)) 'Dell hold with backup'
Request resume $hold $orig
Assert-True ((Same-Config $orig (Read-Config $vendor)) -and !(Test-Path $file)) 'Dell restore Adaptive'
$goal=[pscustomobject]@{kind='Dell';mode='Custom';low=80;high=95}
$script:failKey='CustomChargeStart'
Expect-Failure {Request apply $orig $goal} 'Dell partial error'
Assert-True (Same-Config $orig (Read-Config $vendor)) 'Dell rollback'
Request apply $orig $goal
Assert-True (Same-Config $goal (Read-Config $vendor)) 'Dell raise stop first'
Expect-Failure {Request apply $orig $goal} 'stale request'
Request apply $goal ([pscustomobject]@{low=50;high=55})
Assert-True ((Read-Config $vendor).high -eq 55) 'Dell lower start first'
$script:vendor='HP'
$script:hpSetting=[pscustomobject]@{Name='Battery Health Manager';CurrentValue='Let HP Manage My Battery Health';PossibleValues=@('Let HP Manage My Battery Health','Maximize My Battery Health');IsReadOnly=0}
$orig=Read-Config HP
Assert-True (!(Get-Hold $orig 79)) 'HP below 80'
$hold=Get-Hold $orig 87
$script:denied=$true
Expect-Failure {Request hold $orig $hold} 'HP rejects BIOS write'
Assert-True (!(Test-Path $file)) 'no stale backup after rejection'
$script:denied=$false
Request hold $orig $hold
Assert-True ((Read-Config HP).mode -eq 'Maximize My Battery Health') 'HP BHM hold'
Request resume $hold $orig
Assert-True (Same-Config $orig (Read-Config HP)) 'HP resume'
$script:hpSetting.Name='Battery Care Function'
$script:hpSetting.PossibleValues=@('50%','80%','100%')
$script:hpSetting.CurrentValue='100%'
$orig=Read-Config HP
Assert-True ((Get-Hold $orig 65).mode -eq '50%') 'HP care 50'
Expect-Failure {Request apply $orig ([pscustomobject]@{mode='unsupported'})} 'HP unlisted choice'
$env:LOCALAPPDATA=$folder
$writeRequest=$null
$r=(. "$PSScriptRoot/../src/discover.ps1" | ConvertFrom-Json)

Assert-True ($r.hold.mode -eq '80%') 'HP discovery'
Assert-True ($r.batteries[0].design_mwh -eq 43300 -and $r.batteries[0].full_mwh -eq 36530) 'Windows capacity fallback'
Assert-True ($r.batteries[0].power_mw -eq 10412 -and $r.batteries[0].remaining_mwh -eq 0) 'Windows discharge and empty battery'
$writeRequest=[pscustomobject]@{action='hold';expected=$r.firmware_settings;goal=$r.hold}
$verified=(. "$PSScriptRoot/../src/discover.ps1")
Assert-True ($verified -eq 'BatteryGuard-Verified') 'HP desktop write confirmation'
$writeRequest=$null
$r=(. "$PSScriptRoot/../src/discover.ps1" | ConvertFrom-Json)
Assert-True ($r.restore.mode -eq '100%') 'restore after restart'
$script:hpSetting.CurrentValue='50%'
$r=(. "$PSScriptRoot/../src/discover.ps1" | ConvertFrom-Json)
Assert-True ($r.control_error -and !$r.restore) 'external change blocks restore'
$script:hpSetting.CurrentValue='80%'
Request resume (Read-Config HP) $orig
$script:hpSetting.IsReadOnly=1
Expect-Failure {Read-Config HP} 'HP read only'
$script:hpSetting=[pscustomobject]@{Name='Adaptive Battery Extender Status';CurrentValue='Activated';IsReadOnly=1}
$r=(. "$PSScriptRoot/../src/discover.ps1" | ConvertFrom-Json)
Assert-True ($r.hp_adaptive[0].CurrentValue -eq 'Activated' -and !$r.firmware_settings -and !$r.hold) 'HP adaptive status without writable thresholds'
$script:hpSensor=[pscustomobject]@{Name='Primary Battery Temperature';CurrentReading=318;UnitModifier=-1;BaseUnits=2}
$r=(. "$PSScriptRoot/../src/discover.ps1" | ConvertFrom-Json)
Assert-True ($r.batteries[0].temperature_c -eq 31.8 -and $r.batteries[0].temperature_source -eq 'hp_bios') 'HP numeric sensor scaling'
$script:hpSensor.BaseUnits=3
$script:hpSensor.CurrentReading=860
Assert-True ((Read-HpBatteryTemperature $script:hpSensor) -eq 30) 'HP Fahrenheit conversion'
$script:hpSensor.Name='CPU Temperature'
Assert-True ($null -eq (Read-HpBatteryTemperature $script:hpSensor)) 'Ignore CPU temperature'
$script:statusRow=[pscustomobject]@{InstanceName='BAT0';Tag=2}
$script:tempRows=@(
 [pscustomobject]@{InstanceName='BAT1';Temperature=3020;Tag=2;Active=$true}
 [pscustomobject]@{InstanceName='BAT0';Temperature=3030;Tag=1;Active=$true}
 [pscustomobject]@{InstanceName='BAT0';Temperature=3040;Tag=2;Active=$false}
 [pscustomobject]@{InstanceName='BAT0';Temperature=3050;Tag=2;Active=$true}
)
$r=(. "$PSScriptRoot/../src/discover.ps1" | ConvertFrom-Json)
Assert-True ($r.batteries[0]._temperature_dk -eq 3050) 'Only active temperature with matching instance and tag'
[IO.Directory]::Delete((Join-Path $folder BatteryGuard))
[IO.Directory]::Delete($folder)

# Counter selection and aggregation use synthetic inputs only.
function Get-CimInstance($ClassName,$Namespace,$Filter) {
 if ($ClassName -eq 'HP_BIOSSetting') {$script:counter}
}
$script:counter=[pscustomobject]@{Name='Primary Battery Cycle Count';Value='38 / 1000'}
$pack=@{cycle_count=31}
Set-CycleInfo $pack $true $true 'A'
Assert-True ($pack.cycle_count -eq 38 -and $pack.cycle_source -eq 'hp_bios') 'HP priority and rated limit excluded'
$script:counter.Name='Design Cycle Count'
$pack=@{cycle_count=31}
Set-CycleInfo $pack $true $true 'A'
Assert-True ($pack.cycle_count -eq 31 -and $pack.cycle_source -eq 'wmi') 'WMI when HP has only design rating'
$pack=@{cycle_count=0}
Set-CycleInfo $pack $false $true 'A'
Assert-True ($null -eq $pack.cycle_count -and $pack.cycle_source -eq 'unknown') 'Never assign system totals to separate batteries'
$script:sampleXml=[xml]@'
<BatteryReport>
 <Batteries><Battery><RelativeCapacity>0</RelativeCapacity><DesignCapacity>50000</DesignCapacity><CycleCount>0</CycleCount></Battery></Batteries>
 <History>
  <HistoryEntry StartDate="2026-03-01" EndDate="2026-03-04" DesignCapacity="50000" BatteryChanged="0" ActiveDcEnergy="400000"/>
  <HistoryEntry StartDate="2026-03-04" EndDate="2026-03-05" DesignCapacity="50000" BatteryChanged="1" ActiveDcEnergy="40000"/>
  <HistoryEntry StartDate="2026-03-05" EndDate="2026-03-12" DesignCapacity="50000" BatteryChanged="0" ActiveDcEnergy="20000" CsDcEnergy="5000"/>
  <HistoryEntry StartDate="2026-03-11" EndDate="2026-03-13" DesignCapacity="50000" BatteryChanged="0" ActiveDcEnergy="15000"/>
  <HistoryEntry StartDate="2026-03-13" EndDate="2026-03-14" DesignCapacity="50000" BatteryChanged="0" ActiveDcEnergy="25000"/>
 </History>
</BatteryReport>
'@
$script:reads=0
function Read-CycleHistory { $script:reads++; $script:sampleXml }
$pack=@{cycle_count=0;design_mwh=50000}
Set-CycleInfo $pack $true $false 'A'
Assert-True ($null -eq $pack.cycle_count -and $pack.cycle_efc -eq 1 -and $pack.cycle_history.skipped -eq 1) 'Partial discharges, standby, replacement and overlap'
$cycleCache=$nextCycleCache | ConvertTo-Json -Depth 6 | ConvertFrom-Json
$pack=@{cycle_count=0;design_mwh=50000}
Set-CycleInfo $pack $true $false 'A'
Assert-True ($script:reads -eq 1 -and $pack.cycle_efc -eq 1) 'No repeated battery reports during refresh'
$script:sampleXml.BatteryReport.Batteries.Battery.CycleCount='12'
$pack=@{cycle_count=0;design_mwh=50000}
Set-CycleInfo $pack $true $false 'B'
Assert-True ($script:reads -eq 2 -and $pack.cycle_count -eq 12 -and $pack.cycle_source -eq 'powercfg') 'New device invalidates cache and uses Windows counter'
Assert-True ($null -eq (Measure-CycleHistory $script:sampleXml 40000)) 'Reject mismatched design capacity'
