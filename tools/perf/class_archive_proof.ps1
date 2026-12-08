# The class archive proven on Windows (docs/PERFORMANCE.md §2.5b), run by .github/workflows/class-archive.yml.
# Installers A and B (test versions) in -Proof; the app installed per user as a release is, started and closed as a person
# does (the window asked to close, never killed, unless the case is a kill), its log read for each start's lines.
# Writes report.md (also the step summary) and copies the logs beside it. Measuring only.
param(
    [string]$Proof = "proof",
    [string]$VersionA = "9.9.1",
    [string]$VersionB = "9.9.2"
)
$ErrorActionPreference = 'Continue'
$Proof = (Resolve-Path $Proof).Path
$data = Join-Path $env:APPDATA 'NeueMasterTool'
$log = Join-Path $data 'logs\neue.log'
$report = Join-Path $Proof 'report.md'
Set-Content $report "## Class archive on Windows`n"

function Say([string]$t) { Add-Content $report $t; Write-Host $t }
function Exe { (Get-ChildItem $env:LOCALAPPDATA -Recurse -Filter 'NeueMasterTool.exe' -ErrorAction SilentlyContinue | Select-Object -First 1).FullName }
function AppDir { Join-Path (Split-Path (Exe)) 'app' }
function Lines { if (Test-Path $log) { @(Get-Content $log) } else { @() } }
function Listing([string]$what) {
    $dir = AppDir
    $jsa = @(Get-ChildItem $dir -Filter 'neue-*' -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -like '*.jsa*' } |
        ForEach-Object { if ($_.PSIsContainer) { "$($_.Name)/ (folder)" } else { "$($_.Name) $([math]::Round($_.Length / 1MB)) MB" } })
    Say "- $what, beside the app: $(if ($jsa.Count) { $jsa -join ', ' } else { 'no archive' })"
}
function Crashes { @(Get-ChildItem (Join-Path $data 'crashes') -Filter '*.json' -ErrorAction SilentlyContinue).Count }

# A start: the app run until its first frame and $Hold seconds more (or until $Until is in its log), its private bytes
# read, then its window asked to close; how long it lived after that. $Kill: killed that many ms after "closed" is written.
$script:rows = @()
function Run([string]$Label, [string]$Options = '', [int]$Hold = 30, [string]$Until = '', [int]$Kill = -1, [scriptblock]$WhileOpen = $null) {
    $before = (Lines).Count
    $crashesBefore = Crashes
    if ($Options) { $env:JAVA_TOOL_OPTIONS = $Options } else { Remove-Item Env:JAVA_TOOL_OPTIONS -ErrorAction SilentlyContinue }
    $p = Start-Process -FilePath (Exe) -PassThru
    $null = $p.Handle # kept, or the exit code is lost once it ends
    Remove-Item Env:JAVA_TOOL_OPTIONS -ErrorAction SilentlyContinue
    $deadline = (Get-Date).AddSeconds(150)
    while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
        if (@(Lines | Select-Object -Skip $before) -match 'first frame drawn') { break }
        Start-Sleep -Milliseconds 250
    }
    if ($Until) {
        $deadline = (Get-Date).AddMinutes(12)
        while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
            if (@(Lines | Select-Object -Skip $before) -match [regex]::Escape($Until)) { break }
            Start-Sleep -Seconds 1
        }
    }
    Start-Sleep -Seconds $Hold
    $private = $null
    if (-not $p.HasExited) { $q = Get-Process -Id $p.Id -ErrorAction SilentlyContinue; if ($q) { $private = [int]($q.PrivateMemorySize64 / 1MB) } }
    if ($WhileOpen) { & $WhileOpen $p }
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $closed = $false
    if (-not $p.HasExited) {
        $p.Refresh()
        $closed = $p.CloseMainWindow()
        # No main window found for it (the launcher's): taskkill without /F asks the process's windows to close, as a person's
        # close does; never a kill.
        if (-not $closed) { & taskkill /PID $p.Id | Out-Null; $closed = 'taskkill' }
    }
    $killedAlive = $null
    if ($Kill -ge 0 -and -not $p.HasExited) {
        $until = (Get-Date).AddSeconds(30)
        while ((Get-Date) -lt $until -and -not (@(Lines | Select-Object -Skip $before) -match ' closed · ')) { Start-Sleep -Milliseconds 20 }
        Start-Sleep -Milliseconds $Kill
        $killedAlive = -not $p.HasExited
        if ($killedAlive) { Stop-Process -Id $p.Id -Force }
    }
    $null = $p.WaitForExit(180000)
    $watch.Stop()
    $new = @(Lines | Select-Object -Skip $before)
    $frame = ($new | Select-String 'first frame drawn, (\d+) ms after the process began' | Select-Object -First 1)
    $frameMs = if ($frame) { [int]$frame.Matches[0].Groups[1].Value } else { $null }
    $archive = ($new | Select-String 'class archive: .*' | Select-Object -First 1)
    $archiveLine = if ($archive) { $archive.Matches[0].Value } else { '(no class archive line)' }
    $hasClosed = [bool]($new -match ' closed · ')
    $code = try { $p.ExitCode } catch { '?' }
    $row = [pscustomobject]@{
        start = $Label; firstFrameMs = $frameMs; privateMb = $private; exitMs = [int]$watch.ElapsedMilliseconds; code = $code
        closedLine = $hasClosed; asked = $closed; killedWhileAlive = $killedAlive; newCrashEntries = (Crashes) - $crashesBefore; line = $archiveLine
    }
    $script:rows += $row
    Say "| $Label | $frameMs | $private | $([int]$watch.ElapsedMilliseconds) | $code | $hasClosed | $(if ($null -ne $killedAlive) { "killed, alive: $killedAlive" } else { '' }) | $((Crashes) - $crashesBefore) | $archiveLine |"
    return $p
}
function Table([string]$title) {
    Say "`n### $title`n"
    Say "| start | first frame ms | private MB | exit ms | code | closed | kill | new crash entries | the log's line |"
    Say "|---|---|---|---|---|---|---|---|---|"
}

# ---- A, installed ---------------------------------------------------------------------------------------------------------
$code = (Start-Process msiexec -ArgumentList @('/i', "`"$Proof\A.msi`"", '/qn', '/norestart') -Wait -PassThru).ExitCode
Say "A ($VersionA) installed per user: code $code, at $(Split-Path (Exe))"
$cfg = Get-ChildItem (AppDir) -Filter '*.cfg' | Select-Object -First 1
Say "- the launcher's options: $((Get-Content $cfg.FullName | Where-Object { $_ -like 'java-options=-XX*' }) -join '; ')"
$base = Get-ChildItem (Split-Path (Exe)) -Recurse -Filter 'classes*.jsa' -ErrorAction SilentlyContinue
Say "- the runtime's base archive: $(if ($base) { ($base | ForEach-Object { "$($_.FullName.Substring((Split-Path (Exe)).Length + 1)) $([math]::Round($_.Length / 1MB)) MB" }) -join ', ' } else { 'NONE' })"
Listing 'installed'

# The stand-in for DeepSeek, for the session that works as kai's does (a crew, Chessy docked on the Builder).
$server = Start-Process -FilePath python -ArgumentList @('tools/perf/fake_deepseek.py', '18765', '24', '0.15') -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
$crew = '-Dneue.soak.crews=1 -Dneue.soak.server=http://127.0.0.1:18765/v1'

Table 'Writing, then using (1, 6)'
Run 'first start: a crew, then closed (writes)' -Options $crew -Until 'soak: every crew ended' -Hold 5 | Out-Null
Listing 'after it'
foreach ($k in 1..3) { Run "uses it ($k)" | Out-Null }

Table 'The way off: before, as the app was (3)'
New-Item -ItemType File -Force (Join-Path $data 'class-archive-off') | Out-Null
Run 'off asked (this run had it mapped)' | Out-Null
Listing 'after it'
foreach ($k in 1..3) { Run "off ($k): no class sharing at all" | Out-Null }
Remove-Item (Join-Path $data 'class-archive-off') -Force
Run 'back on (this run without)' | Out-Null
Run 'writes again (a short session)' | Out-Null
Run 'uses it' | Out-Null
Listing 'after it'

Table 'Garbage between starts (2)'
$jsa = Join-Path (AppDir) "neue-$VersionA.jsa"
$bytes = New-Object byte[] (5MB); (New-Object Random 7).NextBytes($bytes); [IO.File]::WriteAllBytes($jsa, $bytes)
foreach ($k in 1..3) { Run "after garbage ($k)" | Out-Null }

Table 'A writing exit killed part-way, as a shutdown does (2)'
Remove-Item $jsa -Force -ErrorAction SilentlyContinue
foreach ($ms in @(300, 1200)) {
    Remove-Item $jsa -Force -ErrorAction SilentlyContinue
    Run "writing, killed $ms ms after closed" -Kill $ms | Out-Null
    Listing 'after the kill'
    foreach ($k in 1..3) { Run "after the kill ($k)" | Out-Null }
}

Table 'The app''s folder denied (4)'
Remove-Item $jsa -Force -ErrorAction SilentlyContinue
$dir = AppDir
& icacls $dir /deny "$($env:USERNAME):(WD,AD)" | Out-Null
foreach ($k in 1..2) { Run "folder denied ($k)" | Out-Null }
& icacls $dir /remove:d "$($env:USERNAME)" | Out-Null
Listing 'after it'
Say "- the marker: $(Get-Content (Join-Path $data 'updates\class-archive.json') -ErrorAction SilentlyContinue)"
Run 'folder allowed again (writes)' | Out-Null
Run 'uses it' | Out-Null

# ---- A to B through kai's own Update (Unattended.windowsManual, the script the bar's Install writes), A's exit a writing one --
Table 'Update A to B through kai''s own Update script, A''s exit writing (1, 5)'
Remove-Item $jsa -Force -ErrorAction SilentlyContinue
$jars = (Get-ChildItem (AppDir) -Filter '*.jar' | ForEach-Object { $_.FullName }) -join ';'
$updateLog = Join-Path $Proof 'update.log'
$quit = Join-Path $Proof 'quit'
$update = {
    param($p)
    $jsh = Join-Path $Proof 'script.jsh'
    # a Java string literal: each backslash doubled (in a .NET replacement a backslash is itself)
    $q = { param($s) '"' + ($s -replace '\\', '\\') + '"' }
    $call = "com.kaiharimoto.mastertool.core.operator.Unattended.INSTANCE.windowsManual($(& $q "$Proof\B.msi"), $(& $q (Exe)), $($p.Id)L, $(& $q $updateLog), $(& $q $quit))"
    # written by the app's own code, byte for byte as the bar's Install writes it
    Set-Content $jsh "java.nio.file.Files.writeString(java.nio.file.Path.of($(& $q "$Proof\update.cmd")), $call);`n/exit"
    & "$env:JAVA_HOME\bin\jshell.exe" --class-path $jars -q $jsh
    Start-Process -FilePath cmd -ArgumentList @('/c', "`"$Proof\update.cmd`"") -WindowStyle Hidden | Out-Null
}
$before = (Lines).Count
Run "A ($VersionA), absent, updated as it closes" -WhileOpen $update | Out-Null
# The script waits for A to end (its archive written), installs B and starts it.
$deadline = (Get-Date).AddMinutes(6)
while ((Get-Date) -lt $deadline) {
    if (@(Lines | Select-Object -Skip $before) -match "started · Neue Master Tool $([regex]::Escape($VersionB))") { break }
    Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 40
Say "- the update's own log: $((Get-Content $updateLog -ErrorAction SilentlyContinue) -join ' / ')"
$b = Get-Process -Name 'NeueMasterTool' -ErrorAction SilentlyContinue | Select-Object -First 1
Say "- B's start: $((@(Lines | Select-Object -Skip $before) | Select-String "started · Neue Master Tool $([regex]::Escape($VersionB))|class archive:|first frame") -join ' / ')"
if ($b) { $b.Refresh(); if (-not $b.CloseMainWindow()) { & taskkill /PID $b.Id | Out-Null }; $null = $b.WaitForExit(120000) }
Listing "after B's first run"
Run "B ($VersionB) again" | Out-Null
Listing 'after it'

# ---- uninstall ----------------------------------------------------------------------------------------------------------------
$appRoot = Split-Path (Exe)
$code = (Start-Process msiexec -ArgumentList @('/x', "`"$Proof\B.msi`"", '/qn', '/norestart') -Wait -PassThru).ExitCode
Say "`nUninstalled B: code $code. Left in $appRoot`: $((Get-ChildItem $appRoot -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object { "$($_.FullName.Substring($appRoot.Length + 1)) $([math]::Round($_.Length / 1MB)) MB" }) -join ', ')"

if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force }
$script:rows | ConvertTo-Json | Set-Content (Join-Path $Proof 'rows.json')
Copy-Item (Join-Path $data 'logs\*') $Proof -ErrorAction SilentlyContinue
Copy-Item (Join-Path $data 'crashes') (Join-Path $Proof 'crashes') -Recurse -ErrorAction SilentlyContinue
Say "`nA hosted runner has no GPU: Direct3D there is Microsoft's WARP adapter, so a first frame includes WARP's own start; class loading is the CPU's and the disk's either way."
