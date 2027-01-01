# The grey boxes of kai's page (docs/release/kais-week.md), run as they stand there, by a person who follows it on Windows:
#   week-boxes.ps1 -Page <the page> -Folder <a made-up data folder, in a .tar> -Kotlin <.msi> -Trial <the folder of the trial's files> -Out <an empty folder>
#
# The boxes are taken out of the page at each run, so whoever changes one changes what is run here. What the page says stands on the screen
# afterwards is asked of what was printed, and that the page still says so too. as-somebody.ps1 signs in as somebody whose name has a space
# and an accent, with no administrator's rights. It lays a data folder where Neue's stands, so it runs only on a machine made to be thrown
# away: NEUE_THROWAWAY=1. Windows PowerShell 5.1, which is what "PowerShell" in the Start menu opens.
param([string] $Page, [string] $Folder, [string] $Kotlin, [string] $Trial, [string] $Out)
$ErrorActionPreference = 'Stop'
if ($env:NEUE_THROWAWAY -ne '1') { throw 'NEUE_THROWAWAY=1 says this machine may be changed' }
New-Item -ItemType Directory -Force $Out | Out-Null
$data = "$env:APPDATA\NeueMasterTool"
$week = "$env:USERPROFILE\Neue week"
$copy = "$env:USERPROFILE\neue-copy"
$try = "$env:USERPROFILE\neue-try"
$left = 'card-art', 'card-art-hd', 'voice', 'browser', 'secrets', 'cli-run'
$script:failed = 0

function Say([string] $words) { Write-Host $words; Add-Content -Encoding utf8 "$Out\report.md" $words }
function Holds([bool] $so, [string] $words) {
    if ($so) { Say "- $words" } else { $script:failed++; Say "- **FAILED: $words**" }
}

# The page: each box with the number that stands before it.
$text = [IO.File]::ReadAllText((Resolve-Path $Page).Path, [Text.Encoding]::UTF8).Replace("`r`n", "`n")
$box = [ordered]@{}
foreach ($one in [regex]::Matches($text, '(?ms)^\*\*(\d+)\.\*\*(?:(?!^```|^\*\*\d+\.\*\*).)*?^```powershell\n(.*?)\n```')) { $box[$one.Groups[1].Value] = $one.Groups[2].Value }
$fences = [regex]::Matches($text, '(?m)^```powershell').Count
$known = '6', '10', '11', '12', '13', '14', '16'
if (($box.Keys -join ' ') -ne ($known -join ' ') -or $fences -ne $box.Count) {
    Say "**FAILED: the page has the boxes $($box.Keys -join ', ') and $fences fences; this knows $($known -join ', '). Say here what the new one is to print.**"; exit 1
}
foreach ($n in $box.Keys) { if ($box[$n] -match '[^\x20-\x7e]') { Say "**FAILED: box $n has a line's end or a letter that is not plain: pasted, it may not be what stands there**"; exit 1 } }
# What the page says stands there afterwards is what is asked below.
foreach ($words in 'You see an empty folder called `Neue week`', 'Under FAILED each must be 0', 'The file is not in Neue week', 'You see one line that ends in `NeueMasterTool.exe`',
    'You see one line with "nothing lost" in it', 'The last line should say "each of them is as it was"', 'They hold numbers and names of settings, no deck and no card') {
    Holds ($text.Contains($words)) "the page says: $words"
}

# A PowerShell window of the person's own: no profile of the runner's, the code page such a window has, and none of the runner's own words.
function Open-Window {
    $how = New-Object Diagnostics.ProcessStartInfo
    $how.FileName = $env:ComSpec
    $how.Arguments = '/d /c powershell.exe -NoLogo -NoProfile -Command - 2>&1'
    $how.UseShellExecute = $false; $how.CreateNoWindow = $true
    $how.RedirectStandardInput = $true; $how.RedirectStandardOutput = $true
    $how.StandardOutputEncoding = [Text.Encoding]::GetEncoding([Globalization.CultureInfo]::CurrentCulture.TextInfo.OEMCodePage)
    $how.WorkingDirectory = $env:USERPROFILE
    foreach ($one in 'NEUE_THROWAWAY', 'PYTHONUTF8') { $how.EnvironmentVariables.Remove($one) }
    $window = [Diagnostics.Process]::Start($how)
    $window.StandardInput.WriteLine('')
    $script:reading = $null
    $window
}
# Box <n> pasted into the window: every line it printed until the prompt came back, or $null where it did not in <minutes>.
function Paste($window, [string] $n, [int] $minutes = 10) {
    $over = "over-$([Guid]::NewGuid().ToString('N'))"
    $window.StandardInput.WriteLine($box[$n])
    $window.StandardInput.WriteLine("[Console]::Out.WriteLine('$over')")
    $window.StandardInput.Flush()
    $lines = New-Object Collections.Generic.List[string]
    $began = Get-Date; $line = $null
    while ($true) {
        if (-not $script:reading) { $script:reading = $window.StandardOutput.ReadLineAsync() }
        if (-not $script:reading.Wait(1000)) {
            if ((Get-Date) -gt $began.AddMinutes($minutes)) { break }
            continue
        }
        $line = $script:reading.Result; $script:reading = $null
        if ($null -eq $line) { break }
        if ($line -eq $over) { break }
        $lines.Add($line)
    }
    $whole = $line -eq $over
    Add-Content -Encoding utf8 "$Out\printed.txt" "=== box $n, $([int]((Get-Date) - $began).TotalSeconds) seconds$(if (-not $whole) { ', and its prompt did not come back' })", $lines
    Say ''; Say "### Box $n, $([int]((Get-Date) - $began).TotalSeconds) seconds"; Say '```'
    foreach ($one in @($lines | Select-Object -First 6) + @($lines | Select-Object -Skip ([Math]::Max(6, $lines.Count - 12)))) { Say "$one" }
    Say '```'
    [pscustomobject]@{ Whole = $whole; Lines = @($lines | Where-Object { $_.Trim() }) }
}
function Close-Window($window) {
    taskkill /pid $window.Id /t /f *> $null
    $script:reading = $null
}
# Every file in <folder>, by its place there and its sum. A file the app holds open is not asked for: it is closed by then.
function Sums([string] $folder, [string[]] $without = @()) {
    if (-not (Test-Path $folder)) { return }
    $root = (Get-Item $folder).FullName
    Get-ChildItem -LiteralPath $root -Recurse -File -Force | ForEach-Object {
        $place = $_.FullName.Substring($root.Length + 1)
        $part = $place.Split('\')
        if (-not ($part.Count -gt 1 -and (@($part[0..($part.Count - 2)] | Where-Object { $without -contains $_ }).Count))) { "$((Get-FileHash -LiteralPath $_.FullName).Hash) $place" }
    } | Sort-Object
}
# Robocopy's table: what stands under FAILED for Dirs, Files and Bytes. Empty where there is no table.
function Failed-Of($lines) {
    foreach ($row in $lines) { if ($row -match '^\s*(Dirs|Files|Bytes)\s*:\s*(.+)$') {
        # Total, Copied, Skipped, Mismatch, FAILED, Extras: a number may have k, m or g after it.
        $numbers = [regex]::Matches($Matches[2], '[\d.]+(?:\s[kmgt]\b)?') | ForEach-Object { $_.Value }
        if ($numbers.Count -eq 6) { [pscustomobject]@{ Of = $Matches[1]; Failed = $numbers[4] } }
    } }
}
function Neue { @(Get-Process NeueMasterTool -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$env:LOCALAPPDATA\*" }) }

Say "# kai's boxes, run by $env:USERNAME"
Say "Windows $([Environment]::OSVersion.Version), PowerShell $($PSVersionTable.PSVersion), at home in $env:USERPROFILE"
$allows = (Get-ItemProperty 'HKLM:\Software\Policies\Microsoft\Windows\Installer' -ErrorAction SilentlyContinue).DisableMSI
if ($allows -eq 0) { Say 'This machine is a server told to let a person install programs (DisableMSI 0), as a personal PC does by itself. It stands for a personal PC, and says nothing of a server as servers are.' }

# The old Neue and its data at the real place, opened once by the old Neue itself, so that what stands there is what it left.
New-Item -ItemType Directory -Force $data | Out-Null
tar -xf $Folder -C $data
if ($LASTEXITCODE -ne 0) { throw 'the made-up folder was not laid' }
# From here a line that does not hold is said, and the next is tried: one run shows every box.
$ErrorActionPreference = 'Continue'
$put = Start-Process msiexec -ArgumentList '/i', "`"$Kotlin`"", '/passive', '/norestart' -Wait -PassThru
$program = "$env:LOCALAPPDATA\NeueMasterTool\NeueMasterTool.exe"
Say ''; Say '### The old Neue'
Holds ($put.ExitCode -eq 0 -and (Test-Path $program)) "$(Split-Path -Leaf $Kotlin) goes in without an administrator's word (it ended with $($put.ExitCode))"
if (Test-Path $program) { Start-Process $program }
$log = "$data\logs\neue.log"
for ($i = $(if (Test-Path $program) { 0 } else { 180 }); $i -lt 180 -and -not ((Test-Path $log) -and (Select-String -Quiet 'first frame drawn' $log)); $i++) { Start-Sleep 1 }
Holds ($i -lt 180) "it opens on the made-up folder ($i seconds)"
Start-Sleep 10

$window = Open-Window

# Box 10 with Neue still open: the page says that FAILED is then not 0. Whatever it says, it has to come to an end.
$script:open = Paste $window '10' 4
$rows = @(Failed-Of $open.Lines)
Say "- with Neue open: $(if ($open.Whole) { "it ends, and says under FAILED: $(($rows | ForEach-Object { "$($_.Of) $($_.Failed)" }) -join ', ')" } else { 'its prompt does not come back in 4 minutes' })"
Holds ($open.Whole) 'pasted while Neue is open, box 10 comes to an end'
# The page says to close Neue and paste the box again. What the first time left is taken away by the box itself: beside a library that was being
# written lies a file the check refuses, and robocopy alone would leave it there for good.
if (-not $open.Whole) { Close-Window $window; $window = Open-Window }

foreach ($one in Neue) { [void]$one.CloseMainWindow() }
for ($i = 0; $i -lt 60 -and (Neue).Count; $i++) { Start-Sleep 1 }
Holds ($i -lt 60) 'Neue is closed by its cross'
Neue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep 3
New-Item -ItemType Directory -Force $copy | Out-Null
'left' | Set-Content "$copy\kai_master_tool.db-journal"
foreach ($one in 'neue-check.txt', 'neue-move.txt') { 'of an earlier copy' | Set-Content "$env:USERPROFILE\$one" }
$before = @(Sums $data)

$said = Paste $window '6'
Holds ($said.Whole -and (Test-Path $week) -and -not (Get-ChildItem $week)) 'there is an empty folder called Neue week'
Holds ($said.Lines.Count -eq 0) 'it prints nothing'

$said = Paste $window '11'
Holds (@($said.Lines | Where-Object { $_.Trim() -eq 'The file is not in Neue week' }).Count -eq 1) 'before the files are in it, box 11 says "The file is not in Neue week"'

# Lines 7 to 9: the person's own hand.
Copy-Item "$Trial\*.msi", "$Trial\*.apk", $Kotlin $week
Holds (@(Get-ChildItem $week).Count -eq 3) "three files there: $((Get-ChildItem $week).Name -join ', ')"

# A virus scanner, or a window of the person's, holds a file of the earlier copy: a copy laid over the rest of it would be of two days.
$held = [IO.File]::Open("$copy\held.txt", 'Create', 'ReadWrite', 'None')
$said = Paste $window '10'
Holds ($said.Whole -and @(Failed-Of $said.Lines).Count -eq 0) 'where something of an earlier copy cannot be taken away, no table comes, and the page says to paste the box again'
$held.Close()

$said = Paste $window '10'
$rows = @(Failed-Of $said.Lines)
Holds ($said.Whole -and $rows.Count -eq 3 -and -not ($rows | Where-Object { $_.Failed -ne '0' })) 'with Neue closed there is a table, and under FAILED each is 0'
$same = @(Compare-Object @(Sums $data $left) @(Sums $copy))
Holds ((Test-Path $copy) -and $same.Count -eq 0) "the copy holds the folder's files, but those left out ($($same.Count) differ)"
foreach ($one in $same | Select-Object -First 12) { Say "  $($one.SideIndicator) $($one.InputObject)" }
Holds (-not (Test-Path "$copy\kai_master_tool.db-journal")) 'what an earlier copy left beside the library is gone'
Holds (-not (Test-Path "$env:USERPROFILE\neue-check.txt") -and -not (Test-Path "$env:USERPROFILE\neue-move.txt")) 'and what was said of it'
Holds (-not (Get-ChildItem $copy -Recurse -Directory -Force | Where-Object { $left -contains $_.Name })) 'no picture and no key is in it'

$said = Paste $window '11' 15
Holds ($said.Whole -and $said.Lines.Count -eq 0) 'it ends and prints nothing'
$said = Paste $window '11' 15
Holds ($said.Whole -and $said.Lines.Count -eq 0) 'done again, as the page may ask, it ends and prints nothing'
Close-Window $window

# "If you closed the window and go on another day, open it again and begin here."
$window = Open-Window
$said = Paste $window '12'
Holds ($said.Lines.Count -eq 1 -and $said.Lines[0].Trim().EndsWith('NeueMasterTool.exe')) 'in a window opened anew, one line that ends in NeueMasterTool.exe'
Holds ($said.Lines.Count -ge 1 -and @(Get-ChildItem $try -Recurse -Filter NeueMasterTool.exe).Count -eq 1) 'it is the one program that was taken out'

$said = Paste $window '13'
# One line of the file, which the window breaks where it ends: put together again as it is read, with or without the space it broke at.
$one = $said.Lines -join ' '
Holds ([regex]::Matches($one, 'copy-check:').Count -eq 1 -and $one -match 'n ?o ?t ?h ?i ?n ?g ? ?l ?o ?s ?t') 'one line with "nothing lost" in it'
$said = Paste $window '14'
Holds ($said.Lines.Count -gt 0 -and $said.Lines[-1] -match 'each of them is as it was') 'the last line says "each of them is as it was"'

Say ''; Say '### The two files for Claude'
# Every deck and every card of the made-up folder is an "Example …".
foreach ($file in 'neue-check.txt', 'neue-move.txt') {
    $held = Get-Content -Raw "$env:USERPROFILE\$file" -ErrorAction SilentlyContinue
    Holds ([bool]$held) "$file is in the person's own folder"
    Holds (-not "$held".Contains('Example ')) "$file names no deck and no card"
    if ($held) { $held | Set-Content -Encoding utf8 "$Out\$file" }
}

$said = Paste $window '16'
Holds ($said.Whole -and $said.Lines.Count -eq 0) 'it asks nothing and prints nothing'
Holds (-not (Test-Path $copy) -and -not (Test-Path $try)) 'both copies are gone'
Holds (@(Get-ChildItem $week).Count -eq 3) 'the three files are still in Neue week'
$same = @(Compare-Object $before @(Sums $data))
Holds ($same.Count -eq 0) "nothing in the person's own data folder is changed by any box ($($same.Count) differ)"
foreach ($one in $same | Select-Object -First 12) { Say "  $($one.SideIndicator) $($one.InputObject)" }
Close-Window $window

Say ''; Say $(if ($failed) { "**$failed of what the page says does not hold.**" } else { 'All of what the page says holds.' })
exit [int]($failed -gt 0)
