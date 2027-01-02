# The computer in the Philippines as it really is: Windows, its PowerShell 5.1, rclone set up for one person, and the task of
# 6 AM, which has to run while nobody is signed in. A folder stands in for the storage. Needs node. Changes the computer it
# runs on, so only for a runner of GitHub. usage, as administrator: powershell -File ops/test/manila.ps1
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only for a runner of GitHub' }
$task = 'Pickleball nightly copy'
$place = Join-Path $env:RUNNER_TEMP 'booking-copies'
$kept = Join-Path $place 'kept'
$outside = Join-Path $env:RUNNER_TEMP 'outside'
function Get-Night([int]$Ago) { [DateTime]::UtcNow.AddHours(8).AddDays(-$Ago).ToString('yyyy-MM-dd') }
$lastNight = Get-Night 0

function Install-Rclone {
    $zip = Join-Path $env:RUNNER_TEMP 'rclone.zip'
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -OutFile $zip 'https://github.com/rclone/rclone/releases/download/v1.76.1/rclone-v1.76.1-windows-amd64.zip'
    if ((Get-FileHash $zip).Hash -ne 'dd427474e0cdb8bf1461c742340c893f153ec7bede92e5c1c80659248ec1dfa8') { throw 'rclone is damaged' }
    Expand-Archive $zip $env:RUNNER_TEMP
    $folder = Join-Path $env:RUNNER_TEMP 'rclone-v1.76.1-windows-amd64'
    # As winget does it: only for the person who installs it.
    [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ";$folder", 'User')
    $env:Path += ";$folder"
}

# One night and one month, each with a file and its check sum.
function New-Copy([string]$Folder) {
    New-Item -ItemType Directory -Force $Folder | Out-Null
    $file = Join-Path $Folder 'abc-tables.dump.age'
    Set-Content -Encoding Ascii $file "closed, $Folder"
    $sum = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLower()
    Set-Content -Encoding Ascii (Join-Path $Folder 'about.json') "{`"files`":[{`"name`":`"abc-tables.dump.age`",`"sha256`":`"$sum`"}]}"
}

function Test-Night {
    Install-Rclone
    New-Copy (Join-Path $outside "pickleball-live\nightly\$lastNight")
    New-Copy (Join-Path $outside 'pickleball-live\tax_archive\2027-02')
    & rclone config create copies alias "remote=$outside" | Out-Null
    New-Item -ItemType Directory $place | Out-Null
    Copy-Item ops\fetch-nightly.ps1 $place
    @{ storage = 'copies:pickleball-live'; folder = $kept; watcher = 'http://localhost:8025/watch/nightly-copy' } |
        ConvertTo-Json | Set-Content -Encoding Ascii (Join-Path $place 'fetch-nightly.json')

    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $place 'fetch-nightly.ps1') -Install
    if ($LASTEXITCODE -ne 0) { throw 'the task was not made' }
    $made = Get-ScheduledTask $task
    if ($made.Principal.LogonType -ne 'S4U') { throw "the task runs only while somebody is signed in: $($made.Principal.LogonType)" }
    $next = (Get-ScheduledTaskInfo $task).NextRunTime
    if ($next.Hour -ne 6) { throw "the task runs at $next" }

    Start-ScheduledTask $task
    $log = Join-Path $kept 'fetch-nightly.log'
    for ($i = 0; $i -lt 60 -and -not (Test-Path $log); $i++) { Start-Sleep 1 }
    if (-not (Test-Path $log)) { throw "nothing happened, result $((Get-ScheduledTaskInfo $task).LastTaskResult)" }
    Get-Content $log
    if (-not (Select-String -Quiet 'is here and complete' $log)) { throw 'the night is not here' }
    foreach ($copy in "nightly\$lastNight", 'tax_archive\2027-02') {
        if (-not (Test-Path (Join-Path $kept "$copy\abc-tables.dump.age"))) { throw "$copy is not here" }
    }
    for ($i = 0; $i -lt 20; $i++) {
        $signals = Invoke-RestMethod 'http://localhost:8025/signals'
        if ($signals | Where-Object { $_.name -eq 'nightly-copy' -and $_.ok }) { return }
        Start-Sleep 1
    }
    throw 'the watcher heard nothing'
}

# The computer was off for most of the last weeks, so far fewer than 14 folders are here. Uses what Test-Night has set up.
function Test-MissedNights {
    $nights = Join-Path $kept 'nightly'
    $script = Join-Path $place 'fetch-nightly.ps1'
    $tonight = Join-Path $outside "pickleball-live\nightly\$lastNight"
    foreach ($ago in 13, 14, 40) { New-Copy (Join-Path $nights (Get-Night $ago)) }

    # The app is down and made no copy tonight: the old ones may be all that is left.
    Remove-Item -Recurse $tonight, (Join-Path $nights $lastNight)
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -eq 0) { throw 'a night without a copy counted as done' }
    if (@(Get-ChildItem $nights).Count -ne 3) { throw 'an old copy went although no new one is here' }

    New-Copy $tonight
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -ne 0) { throw 'the night is not here' }
    $left = (Get-ChildItem $nights | Sort-Object Name).Name -join ' '
    if ($left -ne "$(Get-Night 13) $lastNight") { throw "these nights are left: $left" }
}

# Somebody has the key of the storage and changes an older night there, with check sums that fit.
function Test-ChangedNight {
    $before = Get-Night 1
    $theirs = Join-Path $outside "pickleball-live\nightly\$before"
    $ours = Join-Path $kept "nightly\$before\abc-tables.dump.age"
    $script = Join-Path $place 'fetch-nightly.ps1'
    New-Copy $theirs
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -ne 0) { throw 'the night is not here' }
    $good = Get-Content -Raw $ours

    $file = Join-Path $theirs 'abc-tables.dump.age'
    Set-Content -Encoding Ascii $file 'made by somebody else'
    $sum = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLower()
    Set-Content -Encoding Ascii (Join-Path $theirs 'about.json') "{`"files`":[{`"name`":`"abc-tables.dump.age`",`"sha256`":`"$sum`"}]}"
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -ne 0) { throw 'the changed night kept the new one from being fetched' }
    if ((Get-Content -Raw $ours) -ne $good) { throw 'the older night on this computer was replaced by the changed one' }
}

# A file of somebody else, and an about.json whose check sum fits it.
function Set-Theirs([string]$Folder) {
    New-Item -ItemType Directory -Force $Folder | Out-Null
    $file = Join-Path $Folder 'xyz-tables.dump.age'
    Set-Content -Encoding Ascii $file 'made by somebody else'
    $sum = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLower()
    Set-Content -Encoding Ascii (Join-Path $Folder 'about.json') "{`"files`":[{`"name`":`"xyz-tables.dump.age`",`"sha256`":`"$sum`"}]}"
}

# Somebody has the key of the storage. The files of an older night stay, but its about.json now names one that was added.
function Test-AddedFile {
    $before = Get-Night 2
    $theirs = Join-Path $outside "pickleball-live\nightly\$before"
    $ours = Join-Path $kept "nightly\$before\about.json"
    $script = Join-Path $place 'fetch-nightly.ps1'
    New-Copy $theirs
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -ne 0) { throw 'the night is not here' }
    $good = Get-Content -Raw $ours

    Set-Theirs $theirs
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -ne 0) { throw 'the changed night kept the new one from being fetched' }
    if ((Get-Content -Raw $ours) -ne $good) { throw 'the older night on this computer names a file of somebody else' }
}

# Two more venues in the same storage. One has no copy of this night: that is reported, and the others are fetched anyway.
function Test-OtherVenues {
    $script = Join-Path $place 'fetch-nightly.ps1'
    $good = Join-Path $outside 'pickleball-live\venue_second_example'
    $late = Join-Path $outside 'pickleball-live\venue_a_late_example'
    New-Copy (Join-Path $good "nightly\$lastNight")
    New-Copy (Join-Path $good 'tax_archive\2027-02')
    New-Copy (Join-Path $late "nightly\$(Get-Night 1)")
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -eq 0) { throw 'a venue without a copy of this night counted as done' }
    if (-not (Select-String -Quiet 'NOT DONE: venue_a_late_example: ' (Join-Path $kept 'fetch-nightly.log'))) { throw 'the log does not name the venue' }
    foreach ($copy in "nightly\$lastNight", 'tax_archive\2027-02') {
        if (-not (Test-Path (Join-Path $kept "venue_second_example\$copy\abc-tables.dump.age"))) { throw "$copy of the second venue is not here" }
    }

    # A third one has left. Only its tax archive is still in the storage, because that is locked.
    New-Copy (Join-Path $outside 'pickleball-live\venue_gone_example\tax_archive\2027-02')
    New-Copy (Join-Path $late "nightly\$lastNight")
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -ne 0) { throw 'every night is there, and it was not done' }

    # Its copies disappear from the storage.
    Remove-Item -Recurse $late
    Remove-Item -Recurse (Join-Path $kept "venue_a_late_example\nightly\$lastNight")
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if ($LASTEXITCODE -eq 0) { throw 'nobody hears that the copies of a venue are gone' }
    Remove-Item -Recurse (Join-Path $outside 'pickleball-live\venue_*'), (Join-Path $kept 'venue_*')
}

# Somebody has the key of the storage and puts the night of tomorrow there today. Tomorrow the app writes the real one over
# it. For that the clock of the runner goes on by a day, so this test comes last.
function Test-PlantedNight {
    $tomorrow = Get-Night -1
    $theirs = Join-Path $outside "pickleball-live\nightly\$tomorrow"
    $ours = Join-Path $kept "nightly\$tomorrow"
    $script = Join-Path $place 'fetch-nightly.ps1'
    Set-Theirs $theirs
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script
    if (Test-Path $ours) { throw 'a night that has not been yet is here already, and the real one will not replace it' }

    # Otherwise Windows starts the 6 AM run that it seems to have missed, and two runs delete the same old night.
    Disable-ScheduledTask $task | Out-Null
    New-Copy $theirs
    $real = Get-Content -Raw (Join-Path $theirs 'about.json')
    $began = [Diagnostics.Stopwatch]::StartNew()
    $today = Get-Date
    try {
        Set-Date $today.AddDays(1) | Out-Null
        if ((Get-Night 0) -ne $tomorrow) { throw 'the clock of the runner did not go on' }
        & powershell -NoProfile -ExecutionPolicy Bypass -File $script
        $ended = $LASTEXITCODE
    } finally { Set-Date ($today + $began.Elapsed) | Out-Null }
    if ($ended -ne 0) { throw 'the real night is not here' }
    if ((Get-Content -Raw (Join-Path $ours 'about.json')) -ne $real) { throw 'the planted night is here, not the real one' }
}

$tests = [ordered]@{
    data_copy_philippines_windows_fetches_the_night_while_nobody_is_signed_in = 'Test-Night'
    data_erasure_complete_after_missed_nights_nothing_older_than_14_nights_is_left = 'Test-MissedNights'
    nfr_10_a_changed_older_night_does_not_replace_the_one_here = 'Test-ChangedNight'
    nfr_10_a_file_added_to_an_older_night_is_not_named_there = 'Test-AddedFile'
    fr_63_nights_of_every_venue_are_fetched_and_a_missing_one_is_told = 'Test-OtherVenues'
    nfr_10_a_planted_night_of_tomorrow_makes_way_for_the_real_one = 'Test-PlantedNight'
}
$standIns = Start-Process node 'ops/test/stand-ins.mjs' -PassThru -NoNewWindow
$lines = foreach ($name in $tests.Keys) {
    $result = 'ok'
    try { & $tests[$name] | Out-Host } catch { "$_" | Out-Host; $result = 'FAILED' }
    "test $name ... $result"
}
Stop-Process $standIns.Id
New-Item -ItemType Directory -Force results | Out-Null
$lines
Set-Content -Encoding Ascii results\manila.txt $lines
if ($lines -match 'FAILED') { exit 1 }
