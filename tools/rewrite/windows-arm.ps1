# Whether an installer made for Intel and AMD goes in on Windows on an ARM processor, and its program opens there:
#   windows-arm.ps1 -Msi <.msi> -Name <what it is called> -Report <file> -Pictures <folder>
# It installs, opens, closes and removes it for this user, so it runs only on a machine made to be thrown away: NEUE_THROWAWAY=1.
param([string]$Msi, [string]$Name, [string]$Report, [string]$Pictures)
$ErrorActionPreference = 'Stop'
if ($env:NEUE_THROWAWAY -ne '1') { throw 'NEUE_THROWAWAY=1 says this machine may be changed' }
$Msi = Resolve-Path $Msi
New-Item -ItemType Directory -Force $Pictures | Out-Null
$log = "$Pictures\$Name.msi.log"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Say($words) { Write-Host $words; Add-Content $Report "- $words" }
function Shot($what) {
  $all = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $picture = New-Object System.Drawing.Bitmap $all.Width, $all.Height
  $pen = [System.Drawing.Graphics]::FromImage($picture)
  $pen.CopyFromScreen($all.Location, [System.Drawing.Point]::Empty, $all.Size)
  $picture.Save("$Pictures\$Name-$what.png")
  $pen.Dispose(); $picture.Dispose()
}
function Fail($words) {
  Say "**FAILED: $Name`: $words**"
  try { Shot 'failed' } catch { Write-Host "no picture: $_" }
  if (Test-Path $log) { Get-Content $log -Tail 80 | ForEach-Object { Write-Host $_ } }
  Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 1, 2; StartTime = $began } -MaxEvents 10 -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host "$($_.TimeCreated) $($_.ProviderName): $($_.Message)" }
  if ($data -and (Test-Path "$data\logs\neue.log")) { Get-Content "$data\logs\neue.log" -Tail 30 | ForEach-Object { Write-Host $_ } }
  exit 1
}
# The processor a program was made for, as its own head says it.
function Made-For($program) {
  $file = [IO.File]::OpenRead($program)
  try {
    $read = New-Object IO.BinaryReader $file
    $file.Position = 0x3C; $file.Position = $read.ReadInt32() + 4
    switch ($read.ReadUInt16()) { 0x8664 { 'x64' } 0xAA64 { 'arm64' } default { "0x$($_.ToString('x'))" } }
  } finally { $file.Dispose() }
}
# The windows a person sees: the Rust app has a second that Windows calls visible, which has no title (docs/release/INSTALLERS.md).
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Seen {
    delegate bool Each(IntPtr window, IntPtr of);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr of);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int most);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint what, IntPtr w, IntPtr l);
    // The title of the first window of this process that has one, or nothing; asked to close too, as the cross in its bar asks.
    public static string Title(int process, bool close) {
        string found = null;
        EnumWindows((window, of) => {
            uint whose; GetWindowThreadProcessId(window, out whose);
            var text = new StringBuilder(200);
            if (whose != process || !IsWindowVisible(window) || GetWindowText(window, text, 200) == 0) return true;
            found = text.ToString();
            if (close) PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero);
            return false;
        }, IntPtr.Zero);
        return found;
    }
}
'@
function Links { @(Get-ChildItem ([Environment]::GetFolderPath('Desktop')) -Filter '*.lnk' -ErrorAction SilentlyContinue) }

$began = Get-Date
$machine = "$([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture)"
if ($machine -ne 'Arm64') { Fail "this machine is $machine, so it shows nothing" }
$before = @(Links | ForEach-Object FullName)
$run = Start-Process msiexec -ArgumentList '/i', "`"$Msi`"", '/passive', '/norestart', '/l*v', "`"$log`"" -Wait -PassThru
if ($run.ExitCode -ne 0) { Fail "the installer ended with $($run.ExitCode)" }

# The icon it put on the desktop, and the program behind it.
$icon = @(Links | Where-Object { $before -notcontains $_.FullName })
if ($icon.Count -ne 1) { Fail "$($icon.Count) new icons on the desktop" }
$exe = (New-Object -ComObject WScript.Shell).CreateShortcut($icon[0].FullName).TargetPath
if (-not (Test-Path $exe)) { Fail "its icon opens $exe, which is not there" }
$for = Made-For $exe
Say "$Name`: installed on Windows $([Environment]::OSVersion.Version) on ARM. Its program is made for $for"

$program = [IO.Path]::GetFileNameWithoutExtension($exe)
$opened = Get-Date
Start-Process $icon[0].FullName
$window = $null
for ($i = 0; $i -lt 180 -and -not $window; $i++) {
  Start-Sleep 1
  $window = Get-Process $program -ErrorAction SilentlyContinue | Where-Object { [Seen]::Title($_.Id, $false) } | Select-Object -First 1
}
if (-not $window) { Fail 'no window in three minutes' }
$took = [int]((Get-Date) - $opened).TotalSeconds
$title = [Seen]::Title($window.Id, $false)
# A window is not yet a page: it is given time to draw, and to end if it is going to.
Start-Sleep 40
Shot 'open'
if (-not [Seen]::Title($window.Id, $false)) { Fail "its window `"$title`" came after $took s and is gone again" }

# What it wrote of itself: the log of this start, in its own folder.
$data = Get-ChildItem $env:APPDATA -Directory -Filter 'Neue*' | Where-Object { Test-Path "$($_.FullName)\logs\neue.log" } |
  Sort-Object { (Get-Item "$($_.FullName)\logs\neue.log").LastWriteTime } -Descending | Select-Object -First 1 -ExpandProperty FullName
if (-not $data) { Fail 'it wrote no log' }
$lines = Get-Content "$data\logs\neue.log"
$lines | Select-Object -Last 15 | ForEach-Object { Write-Host "  $_" }
if (-not ($lines -match '^\S+ \S+\s+started\b')) { Fail 'its log does not say that it started' }
foreach ($crash in "$data\crash.txt", "$data\last-crash.txt") { if (Test-Path $crash) { Get-Content $crash -TotalCount 30 | Write-Host; Fail "it closed after an error: $crash" } }
Say "$Name`: its window `"$title`" came after $took s and stood 40 s later. What it shows is the picture $Name-open.png, to be looked at"

# Closed by its window, and removed again. What it kept stays.
$null = [Seen]::Title($window.Id, $true)
for ($i = 0; $i -lt 60 -and (Get-Process $program -ErrorAction SilentlyContinue); $i++) { Start-Sleep 1 }
if (Get-Process $program -ErrorAction SilentlyContinue) { Say "$Name`: it did not close by its window in a minute, and was ended"; Get-Process $program | Stop-Process -Force; Start-Sleep 3 }
elseif (@(Get-Content "$data\logs\neue.log" -Tail 3) -match '^\S+ \S+\s+closed(\s|$)') { Say "$Name`: closed by its window, and its log says so" }
else { Say "$Name`: closed by its window, and its log does not say that it closed" }
$run = Start-Process msiexec -ArgumentList '/x', "`"$Msi`"", '/passive', '/norestart' -Wait -PassThru
if ($run.ExitCode -ne 0) { Fail "it could not be removed: $($run.ExitCode)" }
if (Test-Path $exe) { Fail 'removed, its program is still there' }
if (-not (Test-Path "$data\logs\neue.log")) { Fail 'removing it took the person''s folder too' }
Say "$Name`: removed again, and the person's own folder stayed"
# For the next one: this machine is thrown away.
Remove-Item -Recurse -Force $data
