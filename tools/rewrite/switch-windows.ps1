# The switch on Windows, there and back, with the real installers and the Kotlin app's own scripts (docs/release/INSTALLERS.md):
#   switch-windows.ps1 -Kotlin <.msi> -Rust <.msi> -Scripts <WindowsScriptsExportTest's folder> -Database <a made-up one> -Report <file>
#                      [-Next <the Rust .msi of a later version, put over the first with nobody having opened it>]
# It installs, runs and removes Neue for this user, so it runs only on a machine made to be thrown away: NEUE_THROWAWAY=1.
param([string]$Kotlin, [string]$Rust, [string]$Scripts, [string]$Database, [string]$Report, [string]$Next = '')
$ErrorActionPreference = 'Stop'
if ($env:NEUE_THROWAWAY -ne '1') { throw 'NEUE_THROWAWAY=1 says this machine may be changed' }
$Kotlin = Resolve-Path $Kotlin; $Rust = Resolve-Path $Rust
$folder = "$env:LOCALAPPDATA\NeueMasterTool"
$exe = "$folder\NeueMasterTool.exe"
$data = "$env:APPDATA\NeueMasterTool"
$reads = Join-Path $PSScriptRoot 'switch-read.py'
$work = New-Item -ItemType Directory -Force "$env:RUNNER_TEMP\switch"

function Say($words) { Write-Host $words; Add-Content $Report "- $words" }
# What a failure is read from: what Windows Installer and the lists of installed apps hold, what is in the folder, and the end
# of each installer's own log.
function Fail($words) {
  Say "**FAILED: $words**"
  foreach ($one in @(Products)) { Write-Host "Windows Installer: $($one.Code) $($one.Name) $($one.Version), for everyone: $($one.Everyone)" }
  foreach ($one in @(Installed)) { Write-Host "Installed apps: $($one.DisplayName) $($one.DisplayVersion) at $($one.PSPath)" }
  foreach ($list in $lists) { Write-Host "$list`: $(@(Get-ChildItem $list -ErrorAction SilentlyContinue).Count) entries" }
  if (Test-Path $folder) { Get-ChildItem $folder | ForEach-Object { Write-Host "  $($_.FullName)" } } else { Write-Host "no $folder" }
  foreach ($log in @(Get-ChildItem "$work\*.msi.log" -ErrorAction SilentlyContinue)) {
    Write-Host "::group::$($log.Name)"; Get-Content $log -Tail 120 | ForEach-Object { Write-Host $_ }; Write-Host '::endgroup::'
  }
  exit 1
}
# The lists of installed apps, a person's own and everyone's: which of them an installer for one person is written in depends on
# the rights it ran with, and Settings shows them all.
$lists = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
function Installed {
  Get-ChildItem $lists -ErrorAction SilentlyContinue |
    ForEach-Object { Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue } | Where-Object { $_.DisplayName -eq 'NeueMasterTool' }
}
# What Windows Installer itself holds under the app's permanent code (`windows.upgradeUuid`).
function Products {
  $installer = New-Object -ComObject WindowsInstaller.Installer
  foreach ($code in @($installer.RelatedProducts('{4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9}'))) {
    [pscustomobject]@{ Code = $code; Name = $installer.ProductInfo($code, 'InstalledProductName'); Version = $installer.ProductInfo($code, 'VersionString'); Everyone = $installer.ProductInfo($code, 'AssignmentType') }
  }
}
function Shortcuts {
  $places = [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs')
  Get-ChildItem $places -Recurse -Filter 'Neue*.lnk' -ErrorAction SilentlyContinue
}
# The files a person made: their sums, sizes and names. Not the library, which the app that is running writes, nor the copies
# the Rust app's first start is to make. What was in backups\ before is a person's too.
function Sums {
  Get-ChildItem $data -Recurse -File -Filter 'made-up*' | Where-Object { -not $_.FullName.StartsWith("$data\backups\before-") } |
    Sort-Object FullName | ForEach-Object { "$((Get-FileHash $_.FullName).Hash) $($_.Length) $($_.FullName)" }
}
# Whether they are as they were. Each that is not is said as it was (<=) and as it is (=>): all of it is made up.
function As-Before {
  $changed = @(Compare-Object @($script:before -split "`n") @(Sums))
  foreach ($one in $changed) { Say "$($one.SideIndicator) $($one.InputObject)" }
  $changed.Count -eq 0
}
# An installer run by hand, its log kept: how it ended.
function Install($msi, $how, $name) {
  $run = Start-Process msiexec -ArgumentList '/i', "`"$msi`"", $how, '/norestart', '/l*v', "`"$work\$name.msi.log`"" -Wait -PassThru
  $run.ExitCode
}
# A step of switch-read.py that waits for the app: what it said, and whether it was content.
function Asked($step, $version) {
  $ErrorActionPreference = 'Continue'
  $said = (python $reads $step $data $Database $version 2>&1 | Out-String).Trim()
  [pscustomobject]@{ Said = $said; Well = $LASTEXITCODE -eq 0 }
}
function Close-Neue {
  Get-Process NeueMasterTool -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 3
}
# The window a person sees: the app has a second that Windows calls visible, winit's own, which is nobody's to close and has no title
# (docs/release/INSTALLERS.md). `Process.CloseMainWindow` takes whichever comes first.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Seen {
    delegate bool Each(IntPtr window, IntPtr of);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr of);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern int GetWindowTextLength(IntPtr window);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint what, IntPtr w, IntPtr l);
    // WM_CLOSE, as the cross in a window's bar sends it: how many were asked.
    public static int Close(int process) {
        int asked = 0;
        EnumWindows((window, of) => {
            uint whose; GetWindowThreadProcessId(window, out whose);
            if (whose == process && IsWindowVisible(window) && GetWindowTextLength(window) > 0 && PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero)) asked++;
            return true;
        }, IntPtr.Zero);
        return asked;
    }
}
'@
function Running { @(Get-Process NeueMasterTool -ErrorAction SilentlyContinue) }
# Whether the app that was asked to close is gone in a minute. It is ended by force where it stays.
function Gone {
  for ($i = 0; $i -lt 60 -and (Running).Count -gt 0; $i++) { Start-Sleep 1 }
  $gone = (Running).Count -eq 0
  Close-Neue
  $gone
}
# Closed as a person closes it, by the cross in its bar: once there is a window to close, which the Kotlin app has some seconds after it began.
function Closed-By-Its-Window {
  $asked = 0
  for ($i = 0; $i -lt 60 -and $asked -eq 0; $i++) {
    if ($i) { Start-Sleep 1 }
    foreach ($one in Running) { $asked += [Seen]::Close($one.Id) }
  }
  if ($asked -eq 0) { Say 'It had no window to close in a minute' }
  (Gone) -and $asked -gt 0
}
# Whether the system's old code page has every letter of the program's path. Where it has not, the Kotlin app does not open (B1426).
function In-Old-Letters {
  $page = [Text.Encoding]::GetEncoding([int](Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Nls\CodePage').ACP)
  $page.GetString($page.GetBytes($exe)) -eq $exe
}
# Whether the app's log ends as one that was closed and not ended does: the day, the time, "closed", and the memory it had.
function Said-Closed { @(Get-Content "$data\logs\neue.log" -Tail 3 | Where-Object { $_ -match '^\S+ \S+\s+closed(\s|$)' }).Count -gt 0 }
# The program a shortcut opens. WScript.Shell reads no name in letters the system's old code page has not, and says nothing; the shell itself does.
function Opens($link) {
  $says = (New-Object -ComObject WScript.Shell).CreateShortcut($link.FullName).TargetPath
  if (-not $says) { $says = (New-Object -ComObject Shell.Application).Namespace($link.DirectoryName).ParseName($link.Name).GetLink.Path }
  $says
}
function Check($version, $isKotlin, $what) {
  $held = @(Products)
  if ($held.Count -ne 1) { Fail "$what`: Windows Installer holds $($held.Count) of it" }
  if ($held[0].Version -ne $version) { Fail "$what`: Windows Installer holds version $($held[0].Version), not $version" }
  # Written a moment after the installer has ended, on a slow machine.
  for ($i = 0; $i -lt 10 -and @(Installed).Count -eq 0; $i++) { Start-Sleep 1 }
  $all = @(Installed)
  if ($all.Count -ne 1) { Fail "$what`: $($all.Count) entries among the installed apps" }
  if ($all[0].DisplayVersion -ne $version) { Fail "$what`: version $($all[0].DisplayVersion), not $version" }
  if (-not (Test-Path $exe)) { Fail "$what`: no program at its path" }
  if ((Test-Path "$folder\runtime") -ne $isKotlin) { Fail "$what`: the Kotlin app's runtime is $(if ($isKotlin) { 'missing' } else { 'still there' })" }
  $links = @(Shortcuts)
  if ($links.Count -ne 2) { Fail "$what`: $($links.Count) shortcuts: $($links.FullName -join ', ')" }
  foreach ($link in $links) { $opens = Opens $link; if ($opens -ne $exe) { Fail "$what`: $($link.Name) opens $opens" } }
  if (-not (As-Before)) { Fail "$what`: a person's files changed" }
  Say "$what`: version $version, one entry, two shortcuts to the same program, a person's files as they were"
}
# One of the Kotlin app's own scripts, with the trial's paths in place of the runner's, run as the app runs it.
function Run-Script($name, $new, $kept, $version, $from) {
  $text = Get-Content -Raw "$Scripts\$name"
  $text = $text.Replace('@DIR@\alive.json', "$data\operator\alive.json").Replace('@DIR@\@IMAGE@.exe', $exe).Replace('@DIR@\new.msi', $new).Replace('@DIR@\kept.msi', $kept).Replace('@DIR@', "$work")
  $text = $text.Replace('@IMAGE@', 'NeueMasterTool').Replace('9.9.9', $version).Replace('9.9.8', $from)
  # As the app writes it, whose folders may have any letter in them: UTF-8, no mark before it. And begun by its name in its own folder.
  [IO.File]::WriteAllText("$work\$name", $text)
  $run = Start-Process cmd -ArgumentList '/d', '/c', ".\$name" -WorkingDirectory "$work" -WindowStyle Hidden -PassThru
  if (-not $run.WaitForExit(420000)) { Fail "$name did not end in seven minutes" }
}
function Version-Of($msi) {
  $installer = New-Object -ComObject WindowsInstaller.Installer
  $database = $installer.OpenDatabase("$msi", 0)
  $view = $database.OpenView("SELECT Value FROM Property WHERE Property = 'ProductVersion'")
  # What a call of the installer's answers is part of what a function says, nothing at all included.
  $null = $view.Execute(); $row = $view.Fetch(); $said = [string]$row.StringData(1); $null = $view.Close()
  if ($said -notmatch '^\d+\.\d+\.\d+$') { Fail "$msi`: its version reads as '$said'" }
  $said
}

$old = Version-Of $Kotlin; $new = Version-Of $Rust
python $reads lay $data $Database $old
if ($LASTEXITCODE -ne 0) { Fail 'the made-up library could not be laid in its place' }
New-Item -ItemType Directory -Force "$data\duel\replays", "$data\ai\guides" | Out-Null
'{"name":"Made up"}' | Set-Content "$data\duel\replays\made-up.json"
'{"title":"Made up"}' | Set-Content "$data\ai\guides\made-up.book.json"
'made up' | Set-Content "$data\backups\made-up.zip"
$before = @(Sums) -join "`n"

$ended = Install $Kotlin '/passive' 'kotlin'
if ($ended -ne 0) { Fail "the Kotlin installer ended with $ended" }
Check $old $true 'Kotlin installed'

# What docs/rust/R8.md has kai do before day 1, word for word: the program taken out of its installer without installing it, the
# folder copied, and both checks on the copy: nothing of it lost, and all of it as it was after the move and the way back.
$out = "$work\taken-out"; $copy = "$work\neue-copy"
$run = Start-Process msiexec -ArgumentList '/a', "`"$Rust`"", '/qb', "TARGETDIR=`"$out`"" -Wait -PassThru
if ($run.ExitCode -ne 0) { Fail "the program could not be taken out of its installer: $($run.ExitCode)" }
$taken = @(Get-ChildItem $out -Recurse -Filter NeueMasterTool.exe)
if ($taken.Count -ne 1) { Fail "$($taken.Count) programs in what was taken out of the installer" }
robocopy $data $copy /E /XD card-art card-art-hd voice browser secrets cli-run | Out-Null
$first = & $taken[0].FullName --copy-check $copy 2>&1 | Out-String
if ($first -notmatch 'copy-check: database: version 4') { Write-Host $first; Fail 'the copy was not checked' }
if ($first -notmatch 'copy-check: nothing lost') { Write-Host $first; Fail 'the check says that something of the copy is lost' }
$second = & $taken[0].FullName --move-check $copy 2>&1 | Out-String
if ($second -notmatch 'each of them is as it was') { Write-Host $second; Fail 'the move was not tried on the copy' }
Check $old $true 'Both checks from the program taken out of the installer, nothing installed'

# A copy nobody opened in the week, and the next version over it: one Rust installer over another, whose parts have the same ids, there and
# back. Nothing of the person's is touched, not even kept: no app was opened.
if ($Next) {
  $Next = Resolve-Path $Next; $later = Version-Of $Next
  $n = 0
  foreach ($step in @(@($Rust, $new, 'over the Kotlin app'), @($Next, $later, 'over that one'), @($Rust, $new, 'back over the later one'), @($Next, $later, 'and once more'))) {
    $ended = Install $step[0] '/passive' "unopened-$((++$n))-$($step[1])"
    if ($ended -ne 0) { Fail "the installer of $($step[1]), $($step[2]), ended with $ended" }
    Check $step[1] $false "$($step[1]) $($step[2]), never opened"
    foreach ($part in 'licenses\LICENSE.txt', 'ffmpeg\ffmpeg.exe') {
      if (-not (Test-Path "$folder\$part")) { Fail "$($step[1]) $($step[2]): no $part beside the program" }
    }
  }
  if (@(Get-ChildItem "$data\backups" -Filter 'before-*').Count -ne 0) { Fail 'something kept a copy though nothing was opened' }
  $ended = Install $Kotlin '/passive' 'unopened-back'
  if ($ended -ne 0) { Fail "the Kotlin installer over a Rust app nobody opened ended with $ended" }
  Check $old $true 'The Kotlin app back over a Rust one that was never opened'
}

# The bar's Install: no check, the new app is started.
Run-Script 'manual.cmd' $Rust $Kotlin $new $old
Check $new $false 'The Rust app over it, by the Install button''s own script'
Start-Sleep 10
if (-not (Get-Process NeueMasterTool -ErrorAction SilentlyContinue)) { Fail 'the Rust app was not left open' }
$took = Asked 'opened' $new
if (-not $took.Well) {
  Write-Host $took.Said
  Close-Neue
  Write-Host 'What the app says when it is run by hand:'
  $by = Start-Process $exe -PassThru -RedirectStandardError "$work\said.txt" -RedirectStandardOutput "$work\out.txt"
  Start-Sleep 20; Stop-Process -Force -Id $by.Id -ErrorAction SilentlyContinue
  Get-Content "$work\said.txt", "$work\out.txt" | ForEach-Object { Write-Host "  $_" }
  Fail "the Rust app is open and did not take the Kotlin app's data over"
}
Say $took.Said
if (Test-Path "$env:LOCALAPPDATA\NeueRsPreview") { Fail "the Rust app made the preview's folder" }
Close-Neue

# A folder of the person's moved to another place and left as a junction, which the Kotlin app follows: the Rust app says so and does
# not go on, so its log has nothing new.
$log = "$data\logs\neue.log"
$logged = (Get-FileHash $log).Hash
Move-Item "$data\ai" "$work\ai-moved"
New-Item -ItemType Junction -Path "$data\ai" -Target "$work\ai-moved" | Out-Null
Start-Process $exe
Start-Sleep 20
Close-Neue
if ((Get-FileHash $log).Hash -ne $logged) { Fail "the Rust app went on with a person's folder behind a junction" }
[IO.Directory]::Delete("$data\ai")
Move-Item "$work\ai-moved" "$data\ai"
Say "A person's folder behind a junction stops the start"

# The way back, by hand: the old installer over the new app.
$ended = Install $Kotlin '/passive' 'back'
if ($ended -ne 0) { Fail "the Kotlin installer ended with $ended on the way back" }
Check $old $true 'The Kotlin app back over it, by its installer alone'

# The operator's update. An app says it is alive only while the operator is on. Silent, it is put back; heard, it is kept.
function Operator($how) {
  python "$PSScriptRoot\switch-operator.py" "$data\kai_master_tool.db" $how
  if ($LASTEXITCODE -ne 0) { Fail "the operator could not be turned $how" }
}
function Update($how, $script, $expected) {
  Operator $how
  Remove-Item "$work\update.log" -ErrorAction SilentlyContinue
  Run-Script $script $Rust $Kotlin $new $old
  Get-Content "$work\update.log" | ForEach-Object { Say "the update's log, the operator $how`: ``$_``" }
  $last = Get-Content "$work\update.log" | Select-Object -Last 1
  if ($last -notmatch $expected) { Fail "the operator's update, the operator $how, ended with: $last" }
}
Update 'off' 'update.cmd' "rolled back $new to $old"
Check $old $true 'The operator''s update of an app that does not say it is alive, put back'
Close-Neue
# As a desk really asks for it: through the operator, so its server was open, and the script waits for the new one's too.
Update 'on' 'update-served.cmd' "alive $new"
Check $new $false 'The operator''s update of one that does, kept'
Say "What it said: ``$(Get-Content "$data\operator\alive.json")``"
Close-Neue

# A failed install leaves the app that was there: Kotlin's, and the new installer cut short.
$ended = Install $Kotlin '/passive' 'again'
if ($ended -ne 0) { Fail "the Kotlin installer ended with $ended before the half download" }
Check $old $true 'Kotlin again'
$bytes = [IO.File]::ReadAllBytes($Rust)
[IO.File]::WriteAllBytes("$work\cut.msi", $bytes[0..([int]($bytes.Length / 2))])
$there = @(Products)[0].Version
if ((Install "$work\cut.msi" '/quiet' 'cut') -eq 0) { Fail 'half an installer was taken' }
Check $there (Test-Path "$folder\runtime") 'Half a download, refused'

# The Kotlin app put back opens the folder as the Rust app left it.
Close-Neue
python $reads again $data $Database $new
if ($LASTEXITCODE -ne 0) { Fail 'the folder could not be made ready for the Kotlin app' }
$env:SKIKO_RENDER_API = 'SOFTWARE'
# By the icon its installer made, as a person opens it: what the shortcut says is one thing, and whether it opens the app another.
$icon = @(Get-ChildItem ([Environment]::GetFolderPath('Desktop')) -Filter 'Neue*.lnk')
$kotlinOpens = In-Old-Letters
$logged = (Get-FileHash $log).Hash
Start-Process $icon[0].FullName
if ($kotlinOpens) {
  $read = Asked 'read' $old
  if (-not $read.Well) { Close-Neue; Write-Host $read.Said; Fail 'the Kotlin app did not read what the Rust app left' }
  Say $read.Said
} else {
  Start-Sleep 40
  if ((Get-FileHash $log).Hash -ne $logged) { Close-Neue; Fail 'the Kotlin app opens here after all: this walk is to ask it all it asks elsewhere' }
  Say "The Kotlin app did not open in 40 s, in letters the old code page has not (B1426): $((Running).Count) of it run, the windows called '$(@(Running | ForEach-Object { $_.MainWindowTitle }) -join "', '")'"
  Close-Neue
}

# Forward again by hand, as kai's week has it (docs/rust/R8.md, days 1 and 2): the app closed by its own window, the installer alone, which
# opens nothing, the program opened from its icon on the desktop, and closed by its window.
if ($kotlinOpens -and -not (Closed-By-Its-Window)) { Fail 'the Kotlin app did not close by its window' }
$ended = Install $Rust '/passive' 'by-hand'
if ($ended -ne 0) { Fail "the Rust app's installer ended with $ended, run by hand" }
Check $new $false 'The Rust app over it, by its installer alone'
$icon = @(Get-ChildItem ([Environment]::GetFolderPath('Desktop')) -Filter 'Neue*.lnk')
if ($icon.Count -ne 1) { Fail "$($icon.Count) icons on the desktop" }
Start-Process $icon[0].FullName
$took = Asked 'opened' $new
if (-not $took.Well) { Write-Host $took.Said; Fail 'the Rust app, opened from its icon, did not take the data over' }
if (-not (Closed-By-Its-Window)) { Fail 'the Rust app did not close by its own window' }
if (-not (Said-Closed)) { Fail 'the Rust app closed by its window and its log does not say so' }
Say 'Opened from its icon with every deck, and closed by its own window'

# Asked to close by others, while it is open: `taskkill` without force asks each of its windows, winit's too; and an installer run over an
# open app has Windows' Restart Manager ask. Neither may be left waiting, and the app closes itself, as by a person.
function Opened {
  Start-Process $exe
  for ($i = 0; $i -lt 60 -and (Running).Count -eq 0; $i++) { Start-Sleep 1 }
  Start-Sleep 20
  if ((Running).Count -ne 1) { Fail "$((Running).Count) of the Rust app are open" }
}
Opened
taskkill /IM NeueMasterTool.exe | Out-Null
if (-not (Gone)) { Fail 'the Rust app did not close when taskkill asked it' }
if (-not (Said-Closed)) { Fail 'the Rust app was closed by taskkill and its log does not say so' }
Say 'Closed by taskkill without force, and its log says so'
Opened
$began = Get-Date
$ended = Install $Kotlin '/quiet' 'and-back'
$took = [int]((Get-Date) - $began).TotalSeconds
if ($ended -ne 0) { Fail "the Kotlin installer, run over the open Rust app, ended with $ended after $took s" }
if ((Running).Count -ne 0) { Fail 'the Rust app is still open after an installer was run over it' }
Say "An installer run over the open Rust app: done in $took s; the app $(if (Said-Closed) { 'closed itself, and its log says so' } else { '**was ended without closing**' })"
Check $old $true 'The Kotlin app back once more'

# Keep Neue running, switched on in the Kotlin app: its task and its file at sign-in are found by the Rust app and written anew, never a
# second beside them, are the Kotlin app's again after the way back, and go when it is switched off.
$task = 'Neue Master Tool keep running'
# Asked for whether it is there or not: an account that never signed in to a desktop has none yet, and the app makes it.
$startup = [Environment]::GetFolderPath('Startup', 'DoNotVerify')
$atSignIn = "$startup\$task.vbs"
function Tasks { @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like '*Neue*' }) }
# Closed as a person closes it, so that the task starts nothing meanwhile.
function Quit-Neue { 'closed' | Set-Content "$data\operator\quit"; Close-Neue; 'closed' | Set-Content "$data\operator\quit" }
function Kept-By($who, $since) {
  function Fresh { (Test-Path $atSignIn) -and (Get-Item $atSignIn).LastWriteTime -gt $since }
  for ($i = 0; $i -lt 90 -and -not ((Fresh) -and @(Tasks).Count -gt 0); $i++) { Start-Sleep 1 }
  $names = @(Tasks | ForEach-Object { $_.TaskName }) + @(Get-ChildItem $startup -Filter '*Neue*' -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
  if (-not (Fresh) -or ($names -join '|') -ne "$task|$task.vbs") {
    Get-Content "$data\logs\neue.log" -Tail 20 | ForEach-Object { Write-Host "  $_" }
    Fail "Keep Neue running, registered by $who, is: $($names -join ', '), looked for in '$startup'"
  }
  if (-not (Get-Content -Raw $atSignIn).Contains($exe)) { Fail 'the file at sign-in starts another program' }
  Say "Keep Neue running, registered by $who`: one task and one file at sign-in, the Kotlin app's own"
}
Operator 'keep'
if ($kotlinOpens) { $since = Get-Date; Start-Process $exe; Kept-By 'the Kotlin app' $since; Quit-Neue }
$since = Get-Date; Run-Script 'manual.cmd' $Rust $Kotlin $new $old; Kept-By 'the Rust app' $since; Quit-Neue
if ($kotlinOpens) {
  $ended = Install $Kotlin '/passive' 'kept'
  if ($ended -ne 0) { Fail "the Kotlin installer ended with $ended, Keep Neue running on" }
  $since = Get-Date; Start-Process $exe; Kept-By 'the Kotlin app again' $since; Quit-Neue
}
Operator 'loose'
Start-Process $exe
for ($i = 0; $i -lt 60 -and ((Test-Path $atSignIn) -or @(Tasks).Count -gt 0); $i++) { Start-Sleep 1 }
if ((Test-Path $atSignIn) -or @(Tasks).Count -gt 0) { Fail 'Keep Neue running was switched off and is still registered' }
Say 'Switched off: no task and no file at sign-in left'
Close-Neue

foreach ($one in @(Products)) { Start-Process msiexec -ArgumentList '/x', $one.Code, '/quiet', '/norestart' -Wait }
if (@(Products).Count + @(Installed).Count -ne 0) { Fail 'it is still among the installed apps once it is removed' }
if (Test-Path $exe) { Fail 'the program is left once it is removed' }
if (@(Shortcuts).Count -ne 0) { Fail 'a shortcut is left once it is removed' }
if (-not (As-Before)) { Fail 'removing the app changed a person''s files' }
Say 'Removed: nothing of the program left, a person''s files as they were'
