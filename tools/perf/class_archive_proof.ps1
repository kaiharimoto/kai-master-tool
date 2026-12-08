# The class archive proven on Windows (docs/PERFORMANCE.md §2.5b), run by .github/workflows/class-archive.yml.
# Installers A and B (test versions) in -Proof; the app installed per user as a release is, started and closed as a person
# does (the window asked to close, never killed, unless the case is a kill), its log read for each start's lines.
# Writes report.md (also the step summary) and copies the logs beside it. Measuring only.
param(
    [string]$Proof = "proof",
    [string]$VersionA = "9.9.1",
    [string]$VersionB = "9.9.2",
    # class-archive: as built. class-archive-relocation0: every start with the archive mapped where it was dumped, if it can
    # be (-XX:ArchiveRelocationMode=0), to see whether the 140 MB private of the first real proof (48017205923) is relocation's.
    [string]$Variant = "class-archive"
)
$ErrorActionPreference = 'Continue'
# The soaks' own window finding and closing (KaiWin, Get-ProcessTree): a window found across the launcher's whole tree.
. (Join-Path $PSScriptRoot '..\configs\windows.ps1')
$Proof = (Resolve-Path $Proof).Path
$data = Join-Path $env:APPDATA 'NeueMasterTool'
$log = Join-Path $data 'logs\neue.log'
$report = Join-Path $Proof 'report.md'
Set-Content $report "## Class archive on Windows ($Variant)`n"
$jvmBase = switch ($Variant) {
    'class-archive-relocation0' { '-XX:+UnlockDiagnosticVMOptions -XX:ArchiveRelocationMode=0' }
    default { '' }
}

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

# The app's own process, by the pid its log names for this start. The launcher jpackage installs runs the app as a second
# process: on 47994252740 the launcher read 1 MB private and had no window, the app's log named another pid, and every close,
# measure and wait went to the launcher, so no app was ever closed and 27 ran side by side. Everything here is the app's, as
# kai's own Update waits for the app's own pid.
$script:pids = @()
$script:notes = @()
function AppProcess([int]$before, [int]$seconds = 150) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline) {
        $m = @(Lines | Select-Object -Skip $before) | Select-String 'started · .* · process (\d+)' | Select-Object -First 1
        if ($m) {
            $q = Get-Process -Id ([int]$m.Matches[0].Groups[1].Value) -ErrorAction SilentlyContinue
            if ($q) { $null = $q.Handle } # kept, or the exit code is lost once it ends
            return $q
        }
        Start-Sleep -Milliseconds 250
    }
    return $null
}
# Nothing of an earlier start left running: a start measured beside another is no measurement. Said when it happens.
function Leftovers([string]$label) {
    $left = @($script:pids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object { $_ -and -not $_.HasExited })
    $left += @(Get-Process -Name 'NeueMasterTool' -ErrorAction SilentlyContinue | Where-Object { $script:pids -notcontains $_.Id })
    if ($left.Count) {
        $script:notes += "before '$label': $($left.Count) process(es) still running (pids $(($left | ForEach-Object { $_.Id }) -join ', ')), ended by force"
        $left | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
    }
}

# A start: the app run until its first frame and $Hold seconds more (or until $Until is in its log), its private bytes
# read, then its window asked to close; how long it lived after that. $Kill: killed that many ms after "closed" is written.
# An app still alive 180 s after it was asked to close is ended by force, and its code says so.
$script:rows = @()
function Run([string]$Label, [string]$Options = '', [int]$Hold = 30, [string]$Until = '', [int]$Kill = -1, [scriptblock]$WhileOpen = $null) {
    Leftovers $Label
    $before = (Lines).Count
    $crashesBefore = Crashes
    $all = "$jvmBase $Options".Trim()
    if ($all) { $env:JAVA_TOOL_OPTIONS = $all } else { Remove-Item Env:JAVA_TOOL_OPTIONS -ErrorAction SilentlyContinue }
    $launcher = Start-Process -FilePath (Exe) -PassThru
    $null = $launcher.Handle
    Remove-Item Env:JAVA_TOOL_OPTIONS -ErrorAction SilentlyContinue
    $script:pids += $launcher.Id
    $p = AppProcess $before
    if ($p) {
        $script:pids += $p.Id
        if (-not $script:saidLauncher) {
            $script:notes += "the launcher (pid $($launcher.Id)) runs the app as pid $($p.Id)$(if ($launcher.Id -eq $p.Id) { ', one process' } else { ', a second process' })"
            $script:saidLauncher = $true
        }
    } else {
        $script:notes += "'$Label': no start line in the log within 150 s; the launcher measured instead"
        $p = $launcher
    }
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
    if (-not $p.HasExited) { $p.Refresh(); $private = [int]($p.PrivateMemorySize64 / 1MB) }
    if ($WhileOpen) { & $WhileOpen $p }
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $closed = $false
    if (-not $p.HasExited) {
        # As the soaks close it (tools/configs/windows.ps1): WM_CLOSE to the app's window, found across the launcher's tree,
        # as a person's close does. Else the process's main window; else taskkill without /F, which asks its windows to close.
        $h = [KaiWin]::Find([uint32[]](@(Get-ProcessTree $launcher.Id) + $p.Id))
        if ($h -ne [IntPtr]::Zero) {
            $closed = if ([KaiWin]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)) { 'WM_CLOSE' } else { $false }
        }
        if (-not $closed) { $p.Refresh(); if ($p.CloseMainWindow()) { $closed = 'main window' } }
        if (-not $closed) { & taskkill /PID $p.Id 2>&1 | Out-Null; $closed = 'taskkill' }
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
    $forced = $false
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $forced = $true; $null = $p.WaitForExit(10000) }
    $null = $launcher.WaitForExit(30000)
    $new = @(Lines | Select-Object -Skip $before)
    $frame = ($new | Select-String 'first frame drawn, (\d+) ms after the process began' | Select-Object -First 1)
    $frameMs = if ($frame) { [int]$frame.Matches[0].Groups[1].Value } else { $null }
    $archive = ($new | Select-String 'class archive: .*' | Select-Object -First 1)
    $archiveLine = if ($archive) { $archive.Matches[0].Value } else { '(no class archive line)' }
    $hasClosed = [bool]($new -match ' closed · ')
    $code = if ($forced) { 'forced after 180 s' } else { try { $p.ExitCode } catch { '?' } }
    $row = [pscustomobject]@{
        start = $Label; pid = $p.Id; firstFrameMs = $frameMs; privateMb = $private; exitMs = [int]$watch.ElapsedMilliseconds; code = $code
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
$started = "started · Neue Master Tool $([regex]::Escape($VersionB))"
$deadline = (Get-Date).AddMinutes(6)
while ((Get-Date) -lt $deadline) {
    if (@(Lines | Select-Object -Skip $before) -match $started) { break }
    Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 40
Say "- the update's own log: $((Get-Content $updateLog -ErrorAction SilentlyContinue) -join ' / ')"
# B's own lines only: from its start line on (A's start and first frame came before it)
$afterUpdate = @(Lines | Select-Object -Skip $before)
$at = [array]::FindIndex([string[]]$afterUpdate, [Predicate[string]] { param($l) $l -match $started })
if ($at -ge 0) {
    $mine = @($afterUpdate | Select-Object -Skip $at)
    Say "- B's start: $(($mine | Select-String "$started|class archive:|first frame drawn" | ForEach-Object { $_.Line }) -join ' / ')"
    $bid = ($mine[0] | Select-String 'process (\d+)').Matches[0].Groups[1].Value
    $b = Get-Process -Id $bid -ErrorAction SilentlyContinue
    if ($b) {
        $null = $b.Handle
        $script:pids += $b.Id
        $hb = [KaiWin]::Find([uint32[]]@($b.Id))
        if ($hb -eq [IntPtr]::Zero -or -not [KaiWin]::PostMessage($hb, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)) {
            $b.Refresh(); if (-not $b.CloseMainWindow()) { & taskkill /PID $b.Id 2>&1 | Out-Null }
        }
        if (-not $b.WaitForExit(120000)) { Stop-Process -Id $b.Id -Force; $script:notes += "B's first run was alive 120 s after it was asked to close, ended by force" }
    }
} else {
    Say "- B's start: none within six minutes"
}
Listing "after B's first run"
Run "B ($VersionB) again" | Out-Null
Listing 'after it'

# ---- uninstall ----------------------------------------------------------------------------------------------------------------
$appRoot = Split-Path (Exe)
Leftovers 'uninstall'
$code = (Start-Process msiexec -ArgumentList @('/x', "`"$Proof\B.msi`"", '/qn', '/norestart') -Wait -PassThru).ExitCode
# 1605: B is not installed (the update did not reach it): A is what is there to take away
if ($code -eq 1605) {
    $aMsi = '"' + (Join-Path $Proof 'A.msi') + '"'
    $codeA = (Start-Process msiexec -ArgumentList @('/x', $aMsi, '/qn', '/norestart') -Wait -PassThru).ExitCode
    $code = "B 1605 (not installed); A $codeA"
}
Say "`nUninstalled B: code $code. Left in $appRoot`: $((Get-ChildItem $appRoot -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object { "$($_.FullName.Substring($appRoot.Length + 1)) $([math]::Round($_.Length / 1MB)) MB" }) -join ', ')"

if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force }
$script:rows | ConvertTo-Json | Set-Content (Join-Path $Proof 'rows.json')
Copy-Item (Join-Path $data 'logs\*') $Proof -ErrorAction SilentlyContinue
Copy-Item (Join-Path $data 'crashes') (Join-Path $Proof 'crashes') -Recurse -ErrorAction SilentlyContinue
if ($script:notes.Count) { Say "`n### Notes`n"; $script:notes | ForEach-Object { Say "- $_" } }
Say "`nA hosted runner has no GPU: Direct3D there is Microsoft's WARP adapter, so a first frame includes WARP's own start; class loading is the CPU's and the disk's either way."
