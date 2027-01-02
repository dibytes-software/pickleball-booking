# Brings the nightly copies and the tax archives of every venue to this computer in the Philippines (NFR-10).
# The files stay encrypted. The key that opens them must not be on this computer.
#
#   .\fetch-nightly.ps1 -Install     once, as administrator: runs this every day at 6 AM, or as soon as the computer is on
#   .\fetch-nightly.ps1              now
#   .\fetch-nightly.ps1 -CheckAll    now, and looks at every tax archive again (yearly check)
#
# Needs rclone, and fetch-nightly.json in the same folder:
#   { "storage": "copies:<bucket>", "folder": "D:\\Pickleball copies", "watcher": "<address of the signal>" }
# "copies" is the name given in "rclone config" to a key that can only read. docs/RUNBOOK.md has every step.
param([switch]$Install, [switch]$CheckAll, [string]$Settings = (Join-Path $PSScriptRoot 'fetch-nightly.json'))
$ErrorActionPreference = 'Stop'
$nightsKept = 14

if ($Install) {
    $run = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    $when = New-ScheduledTaskTrigger -Daily -At '6:00'
    $how = New-ScheduledTaskSettingsSet -StartWhenAvailable -WakeToRun -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 10)
    # Without this it would run only while this person is signed in. No password is stored.
    $who = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType S4U
    Register-ScheduledTask -TaskName 'Pickleball nightly copy' -Action $run -Trigger $when -Settings $how -Principal $who -Force | Out-Null
    'Done. It runs every day at 6 AM, also when nobody is signed in.'
    exit 0
}

$my = Get-Content -Raw $Settings | ConvertFrom-Json

# The Philippines are 8 hours ahead of world time all year.
$lastNight = [DateTime]::UtcNow.AddHours(8).ToString('yyyy-MM-dd')

function Copy-FromStorage([string]$From, [string]$To, [string[]]$Options) {
    & rclone copy $From $To @Options
    if ($LASTEXITCODE -ne 0) { throw "rclone could not fetch $From" }
}

function Get-Folders([string]$At) {
    $found = & rclone lsf $At --dirs-only
    if ($LASTEXITCODE -ne 0) { throw "rclone could not look into $At" }
    $found | ForEach-Object { $_.TrimEnd('/') }
}

# Every file that about.json names is there and has the right check sum.
function Test-Copy([string]$Folder) {
    $about = Join-Path $Folder 'about.json'
    if (-not (Test-Path $about)) { throw "$Folder was cut off" }
    foreach ($file in (Get-Content -Raw $about | ConvertFrom-Json).files) {
        $path = Join-Path $Folder $file.name
        if (-not (Test-Path $path)) { throw "$path is missing" }
        if ((Get-FileHash -Algorithm SHA256 $path).Hash -ne $file.sha256) { throw "$path is damaged" }
    }
}

# One venue, from its place in the storage to its folder here.
function Update-Venue([string]$From, [string]$To) {
    # A night that is here already stays as it is, so whoever has the keys of the storage cannot spoil it. Not --immutable:
    # after a restore the app may write a night again, and that is no reason to report every morning that nothing is done.
    $nights = Join-Path $To 'nightly'
    Copy-FromStorage "$From/nightly" $nights @('--ignore-existing')
    # An archive that is here already is never written over, even if the one in the storage changed.
    $archives = Join-Path $To 'tax_archive'
    if (@(Get-Folders $From) -contains 'tax_archive') {
        Copy-FromStorage "$From/tax_archive" $archives @('--immutable')
    }
    # Somebody may have put nights that are still to come into the storage. If they stayed, the real ones would not be fetched.
    Get-ChildItem -Directory $nights | Where-Object { $_.Name -match '^\d{4}-\d\d-\d\d$' -and $_.Name -gt $lastNight } | Remove-Item -Recurse
    Test-Copy (Join-Path $nights $lastNight)
    if (Test-Path $archives) {
        $months = @(Get-ChildItem -Directory $archives | Sort-Object Name)
        if (-not $CheckAll) { $months = @($months | Select-Object -Last 1) }
        foreach ($month in $months) { Test-Copy $month.FullName }
        # 10 years after the year of the sale.
        $firstYear = [int]$lastNight.Substring(0, 4) - 10
        Get-ChildItem -Directory $archives | Where-Object { [int]$_.Name.Substring(0, 4) -lt $firstYear } | Remove-Item -Recurse
    }
    # Only now, with a good new copy here, may an old one go. By its date: after missed nights the newest 14 folders reach
    # back further than 14 nights, and hold data of people who have been deleted since.
    $firstNight = ([DateTime]$lastNight).AddDays(1 - $nightsKept).ToString('yyyy-MM-dd')
    Get-ChildItem -Directory $nights | Where-Object { $_.Name -match '^\d{4}-\d\d-\d\d$' -and $_.Name -lt $firstNight } | Remove-Item -Recurse
}

# The first venue lies at the top, each other one in a folder with its name. One that is here but no longer in the storage
# is looked for too, so that nobody can make it disappear without a message. Trouble at one does not keep the others away.
$trouble = @()
$others = @()
try {
    $others = @(@(Get-Folders $my.storage) + @(Get-ChildItem -Directory $my.folder -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) |
        Where-Object { $_ -cmatch '^venue_[a-z0-9_]+$' } | Sort-Object -Unique)
} catch { $trouble += "$_" }
try { Update-Venue $my.storage $my.folder } catch { $trouble += "$_" }
foreach ($venue in $others) {
    $from = "$($my.storage)/$venue"
    $to = Join-Path $my.folder $venue
    try {
        # Of a venue that has left, only the locked tax archives are still there: docs/RUNBOOK.md, part 11 D.
        if (-not (Test-Path $to) -and @(Get-Folders $from) -notcontains 'nightly') { continue }
        Update-Venue $from $to
    } catch { $trouble += "${venue}: $_" }
}
if ($trouble) {
    $address = "$($my.watcher)/fail"
    $result = "NOT DONE: $($trouble -join '; ')"
} else {
    $address = $my.watcher
    $result = "The copy of $lastNight is here and complete."
}
$result
"$([DateTime]::Now.ToString('yyyy-MM-dd HH:mm'))  $result" | Out-File -Append -Encoding utf8 (Join-Path $my.folder 'fetch-nightly.log')
Invoke-RestMethod -Method Post -Uri $address -TimeoutSec 30 | Out-Null
if ($result.StartsWith('NOT DONE')) { exit 1 }
