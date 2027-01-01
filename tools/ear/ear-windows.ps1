# The app read by NVDA, the screen reader most people on Windows have, on a machine that is thrown away after: what NVDA says is
# written down and no sound is made. A made-up home, and the app is shut off from the network but for this computer.
#
#   powershell -File tools/ear/ear-windows.ps1 -Program <neue-preview.exe> -Seeder <night.exe> -Nvda <nvda_<version>.exe>
#              -Sha256 <its hash> -Out <an empty folder>
#   powershell -File tools/ear/ear-windows.ps1 -House <neue-app's test program, built with NEUE_LOUNGE_PAGE> -Nvda ... -Sha256 ... -Out ...
#
# The second hears the Lounge's page in Edge, a friend's at a made-up table, as tools/ear/lounge-friend.sh opens it for Orca.
#
# NVDA is free (GPL 2). It is copied out of its own installer by its own silent word for a portable copy, which installs nothing and
# asks nobody to agree to anything. Needs an administrator, for the one rule of the firewall, and Python 3.
param(
    [string] $Program,
    [string] $Seeder,
    [string] $House,
    [Parameter(Mandatory)] [string] $Nvda,
    [Parameter(Mandatory)] [string] $Sha256,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
if ((Test-Path $Out) -and (Get-ChildItem $Out)) { throw "$Out is not empty" }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
if ($House) {
    $House = (Resolve-Path $House).Path
    $Program = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
} elseif (-not ($Program -and $Seeder)) { throw 'the app and what plants its home, or the Lounge''s house' }
$Program = (Resolve-Path $Program).Path
if ((Get-FileHash $Nvda -Algorithm SHA256).Hash -ne $Sha256) { throw 'that is not the NVDA that was named' }
# Inside the system's temporary folder: a program built to be tested opens no other.
$own = Join-Path ([IO.Path]::GetTempPath()) ('neue-ear-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $own | Out-Null

$reader = Join-Path $own 'nvda'
Start-Process (Resolve-Path $Nvda).Path -ArgumentList '--create-portable-silent', "--portable-path=$reader", '--minimal'
$end = (Get-Date).AddMinutes(5)
while (-not (Test-Path "$reader\nvda.exe") -or (Get-Process -Name 'nvda*' -ErrorAction SilentlyContinue)) {
    if ((Get-Date) -gt $end) { throw 'NVDA made no portable copy of itself in five minutes' }
    Start-Sleep 2
}
New-Item -ItemType Directory -Force "$reader\userConfig" | Out-Null
@'
[general]
	showWelcomeDialogAtStartup = False
	playStartAndExitSounds = False
[update]
	autoCheck = False
	askedAllowUsageStats = True
	allowUsageStats = False
[speech]
	synth = silence
'@ | Set-Content -Encoding ascii "$reader\userConfig\nvda.ini"

# The whole screen as it stands, kept as a picture.
$picture = {
    param($at)
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $image = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
    $pen = [System.Drawing.Graphics]::FromImage($image)
    $pen.CopyFromScreen($screen.Left, $screen.Top, 0, 0, $image.Size)
    $image.Save($at, [System.Drawing.Imaging.ImageFormat]::Png)
    $pen.Dispose(); $image.Dispose()
}

$rule = "neue-ear-$PID"
$walks = @(
    @{ name = 'seeded'; seeds = $true },
    @{ name = 'new'; seeds = $false },
    # What NVDA makes of the setup before a key is pressed, with all it writes for whoever mends it (B1507).
    @{ name = 'look'; seeds = $false }
)
if ($House) { $walks = @(@{ name = 'lounge'; seeds = $false }) }
try {
    New-NetFirewallRule -DisplayName $rule -Direction Outbound -Program $Program -Action Block | Out-Null
    # Nothing else in front: the keys go to the window that is.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    foreach ($walk in $walks) {
        $kept = Join-Path $Out $walk.name
        New-Item -ItemType Directory $kept | Out-Null
        $data = Join-Path $own $walk.name
        New-Item -ItemType Directory $data | Out-Null
        $env:NEUE_RS_DATA_DIR = $data
        if ($walk.seeds) {
            & $Seeder fixtures/ui/builder 'http://127.0.0.1:18765/v1' 18999 tok
            if ($LASTEXITCODE) { throw 'the made-up home was not made' }
        }
        $log = Join-Path $kept 'nvda.log'
        # 12 is its level for input and output, at which it writes whatever it says; 10 is all it has to say.
        $level = if ($walk.name -eq 'look') { 10 } else { 12 }
        Start-Process "$reader\nvda.exe" -ArgumentList "--log-file=`"$log`"", "--log-level=$level", '--disable-addons'
        $end = (Get-Date).AddMinutes(1)
        while (-not (Test-Path $log) -or -not (Select-String -Path $log -Pattern 'NVDA initialized' -Quiet)) {
            if ((Get-Date) -gt $end) { throw 'NVDA did not start' }
            Start-Sleep 1
        }
        $table = $null
        $words = @{}
        if ($House) {
            # The host sits at the table and plays. The test reads the made-up library from its own crate's folder.
            $env:LOUNGE_HOLD_MS = '3600000'
            $table = Start-Process $House -PassThru -WorkingDirectory rust/crates/neue-app -RedirectStandardOutput "$kept\house.txt" `
                -RedirectStandardError "$kept\house-errors.txt" -ArgumentList '--ignored', '--nocapture', 'serve_for_a_browser'
            $end = (Get-Date).AddMinutes(2)
            while (-not (Select-String -Path "$kept\house.txt" -Pattern 'kai is here' -Quiet)) {
                if ((Get-Date) -gt $end -or $table.HasExited) { throw 'the door of the Lounge did not open' }
                Start-Sleep 1
            }
            $words = @{ ArgumentList = "--user-data-dir=`"$own\edge`"", '--no-first-run', '--no-default-browser-check', '--disable-sync',
                '--start-maximized', '--remote-debugging-port=9333', '--app=http://127.0.0.1:47391/' }
        }
        $app = Start-Process $Program @words -PassThru -RedirectStandardOutput "$kept\app.txt" -RedirectStandardError "$kept\app-errors.txt"
        # Which keys came to the page itself, where NVDA may have kept one.
        if ($House) { Start-Process node -ArgumentList 'tools/ear/page-keys.mjs', '9333', "`"$kept\page-keys.txt`"" | Out-Null }
        try {
            # Beside the walk, which hears the window open from its first word.
            $begins = Start-Job -ScriptBlock { param($picture, $at) Start-Sleep 8; & ([scriptblock]::Create($picture)) $at } `
                -ArgumentList $picture.ToString(), "$kept\begins.png"
            python tools/ear/walk.py $walk.name "$kept\heard.txt"
            if ($LASTEXITCODE) { throw "the walk $($walk.name) ended by itself" }
        } finally {
            try { & $picture "$kept\ends.png" } catch { Write-Warning "no picture of its end: $_" }
            $begins | Wait-Job -Timeout 20 | Receive-Job -ErrorAction Continue
            Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
            if ($table) { Stop-Process -Id $table.Id -Force -ErrorAction SilentlyContinue }
            Start-Process "$reader\nvda.exe" -ArgumentList '--quit' -Wait
        }
        Get-Content "$kept\heard.txt" -Encoding UTF8
    }
} finally {
    Remove-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue
    Remove-Item Env:NEUE_RS_DATA_DIR -ErrorAction SilentlyContinue
}
