# The computer in the Philippines as it really is: Windows, its PowerShell 5.1, rclone set up for one person, and the task of
# 6 AM, which has to run while nobody is signed in. A folder stands in for the storage. Needs node. Changes the computer it
# runs on, so only for a runner of GitHub. usage, as administrator: powershell -File ops/test/manila.ps1
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only for a runner of GitHub' }
$name = 'data_copy_philippines_windows_fetches_the_night_while_nobody_is_signed_in'
$task = 'Pickleball nightly copy'
$place = Join-Path $env:RUNNER_TEMP 'booking-copies'
$outside = Join-Path $env:RUNNER_TEMP 'outside'
$lastNight = [DateTime]::UtcNow.AddHours(8).ToString('yyyy-MM-dd')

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
    $kept = Join-Path $place 'kept'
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

$standIns = Start-Process node 'ops/test/stand-ins.mjs' -PassThru -NoNewWindow
$result = 'ok'
try { Test-Night } catch { "$_"; $result = 'FAILED' }
Stop-Process $standIns.Id
New-Item -ItemType Directory -Force results | Out-Null
"test $name ... $result" | Tee-Object -Variable line
Set-Content -Encoding Ascii results\manila.txt $line
if ($result -ne 'ok') { exit 1 }
