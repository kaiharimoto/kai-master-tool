# The real program walked through its real window, on Windows: what `window-walk.py` does on Linux, as far as a runner's own
# session lets it. The window is read by UI Automation, which is what Narrator reads it by, and pressed by SendInput, so the
# presses are the system's own and nothing in the program knows that it is walked.
#
#   powershell -File tools/rewrite/window-walk.ps1 -Program <neue-preview.exe> -Seeder <seeded.exe> -Out <an empty folder>
#
# Windows PowerShell 5.1, which has UI Automation; its data folder is new and holds made-up cards alone.
param(
    [Parameter(Mandatory)] [string] $Program,
    [Parameter(Mandatory)] [string] $Seeder,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
# Compiled in a folder of plain letters: in the person's own, named in others, Windows' compiler is not even started.
$own = $env:TMP, $env:TEMP
$env:TMP = $env:TEMP = (New-Item -ItemType Directory -Force "$env:PUBLIC\neue-walk-$PID").FullName
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Hands {
    [StructLayout(LayoutKind.Sequential)] struct Mouse { public int dx, dy; public uint data, flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] struct Key { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] struct Union { [FieldOffset(0)] public Mouse mouse; [FieldOffset(0)] public Key key; }
    [StructLayout(LayoutKind.Sequential)] struct Input { public uint type; public Union of; }
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, Input[] of, int size);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr window, uint what, IntPtr w, IntPtr l, uint how, uint ms, out IntPtr said);
    // Whether the window's own thread hears a message that asks nothing of it, within a second.
    public static bool Answers(IntPtr window) {
        IntPtr said; return SendMessageTimeout(window, 0, IntPtr.Zero, IntPtr.Zero, 0, 1000, out said) != IntPtr.Zero;
    }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    delegate bool Each(IntPtr window, IntPtr of);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr of);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern int GetWindowTextLength(IntPtr window);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint what, IntPtr w, IntPtr l);
    // The window a person sees: the one with words in its bar. winit has one more for messages of its own, which Windows counts as
    // visible, and `Process.MainWindowHandle` is whichever of the two is on top: keys and WM_CLOSE went to nobody.
    public static IntPtr Shown(uint process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, of) => {
            uint whose; GetWindowThreadProcessId(window, out whose);
            if (whose == process && IsWindowVisible(window) && GetWindowTextLength(window) > 0) found = window;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }
    // As the cross in its bar closes it.
    public static bool Close(IntPtr window) { return PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero); }
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint how);
    static void Send(Input one) {
        if (SendInput(1, new[] { one }, Marshal.SizeOf(typeof(Input))) != 1) throw new Exception("SendInput was refused");
    }
    // 2 and 4: the left button down and up; 8 and 16: the right one. 1: moved by nothing, so that the window hears of it.
    public static void Button(uint flags) {
        var one = new Input { type = 0 }; one.of.mouse.flags = flags; Send(one);
    }
    // By the key's place on the keyboard, as a hand presses it.
    public static void Press(ushort vk, bool up) {
        bool far = vk >= 0x21 && vk <= 0x2E;
        var one = new Input { type = 1 };
        one.of.key.vk = vk; one.of.key.scan = (ushort)MapVirtualKey(vk, 0);
        one.of.key.flags = (far ? 1u : 0u) | (up ? 2u : 0u);
        Send(one);
    }
    public static void Letter(char c) {
        foreach (uint up in new uint[] { 0, 2 }) {
            var one = new Input { type = 1 }; one.of.key.scan = c; one.of.key.flags = 4u | up; Send(one);
        }
    }
}
'@
Remove-Item $env:TMP -Recurse -Force -ErrorAction SilentlyContinue
$env:TMP, $env:TEMP = $own
[void][Hands]::SetProcessDPIAware()
$script:app = $null
$script:failed = @()

if ((Test-Path $Out) -and (Get-ChildItem $Out)) { throw "$Out is not empty" }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
# Inside the system's temporary folder: a program built to be tested opens no other.
$folders = Join-Path ([IO.Path]::GetTempPath()) ('neue-walk-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $folders | Out-Null
$data = Join-Path $folders 'data'

# A look that throws while the window is being built is made again: Windows PowerShell's own `ArgumentException` ("Argument
# types do not match"), or a thing gone between two words of it. It is said, and thrown if it is still so at the end.
function Wait-For([string] $what, [scriptblock] $asks, [double] $seconds = 15) {
    $end = (Get-Date).AddSeconds($seconds)
    while ($true) {
        $said = $null; $threw = $null
        try { $said = & $asks }
        catch [ArgumentException], [Windows.Automation.ElementNotAvailableException] {
            $threw = $_
            Write-Host "      looking for ${what}: $_ $(($_.ScriptStackTrace -split "`n")[0])"
        }
        if ($said) { return $said }
        if ((Get-Date) -gt $end) { if ($threw) { throw $threw } else { throw "never came: $what" } }
        Start-Sleep -Milliseconds 150
    }
}

function Get-Window {
    $script:app.Refresh()
    if ($script:app.HasExited) { throw "the program ended by itself: $($script:app.ExitCode)" }
    $window = [Hands]::Shown($script:app.Id)
    if ($window -ne [IntPtr]::Zero) { $window }
}

function Get-Things {
    $window = [Windows.Automation.AutomationElement]::FromHandle((Get-Window))
    $all = [Windows.Automation.Condition]::TrueCondition
    $window.FindAll([Windows.Automation.TreeScope]::Subtree, $all)
}

function Find-Thing([string] $name, [string] $kind = '') {
    foreach ($one in Get-Things) {
        try {
            $said = $one.Current
            if ($said.Name -match "^(?:$name)$" -and (-not $kind -or $said.ControlType.ProgrammaticName -eq "ControlType.$kind")) {
                if ($said.BoundingRectangle.Width -gt 0) { return $one }
            }
        } catch [Windows.Automation.ElementNotAvailableException] { }
    }
}

function Get-Shown([string] $name, [string] $kind = '', [double] $seconds = 12) {
    Wait-For "$kind called '$name'" { Find-Thing $name $kind } $seconds
}

# A card of the pool, and not its namesake in the deck. In a narrow window the pool is folded away, and is brought out over
# the deck as a person does; an Escape puts it away again.
function Get-Pooled([string] $name) {
    if (-not (Find-Thing 'Search [\d,]+ cards' 'Edit')) { Press-Thing (Get-Shown 'Show cards' 'Button') }
    $up = [Windows.Automation.TreeWalker]::ControlViewWalker
    Wait-For "a card of the pool called '$name'" {
        Get-Things | Where-Object {
            $said = $_.Current
            $said.Name -match "^(?:$name)(,.*)?$" -and $said.ControlType.ProgrammaticName -eq 'ControlType.ListItem' -and
                $said.BoundingRectangle.Width -gt 0 -and $up.GetParent($_).Current.Name -notmatch '^(Main|Extra|Side) deck'
        } | Select-Object -First 1
    }
}

function Get-Middle($thing) {
    $r = $thing.Current.BoundingRectangle
    , @([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
}

function Move-Hand([int] $x, [int] $y) {
    [void][Hands]::SetCursorPos($x, $y)
    [Hands]::Button(1)
    Start-Sleep -Milliseconds 30
}

function Press-Thing($thing, [switch] $Right) {
    $at = Get-Middle $thing
    Move-Hand $at[0] $at[1]
    Start-Sleep -Milliseconds 150
    if ($Right) { [Hands]::Button(8); [Hands]::Button(16) } else { [Hands]::Button(2); [Hands]::Button(4) }
    Start-Sleep -Milliseconds 300
}

function Drag-Hand($from, $to) {
    Move-Hand $from[0] $from[1]
    [Hands]::Button(2)
    foreach ($i in 1..12) {
        Move-Hand ([int]($from[0] + ($to[0] - $from[0]) * $i / 12)) ([int]($from[1] + ($to[1] - $from[1]) * $i / 12))
    }
    Start-Sleep -Milliseconds 350
    [Hands]::Button(4)
    Start-Sleep -Milliseconds 500
}

# The keys go to whatever window is in front, so it is the program's before one is pressed.
function Assert-Front {
    if ([Hands]::GetForegroundWindow() -ne (Get-Window)) { throw 'the program is not in front, and the keys would go to another window' }
}

# `ctrl+s`: every key by its Windows name, the last pressed while the others are held.
function Press-Key([string[]] $chords) {
    $named = @{ ctrl = 0x11; shift = 0x10; alt = 0x12; enter = 0x0D; escape = 0x1B; down = 0x28; back = 0x08; f4 = 0x73; f11 = 0x7A
        slash = 0xBF; comma = 0xBC }
    foreach ($chord in $chords) {
        Assert-Front
        $keys = $chord.Split('+') | ForEach-Object { if ($named.ContainsKey($_)) { $named[$_] } else { [int][char]$_.ToUpper() } }
        # As a hand does it, which has each of them down for a moment.
        foreach ($key in $keys) { [Hands]::Press($key, $false); Start-Sleep -Milliseconds 40 }
        [array]::Reverse($keys)
        foreach ($key in $keys) { [Hands]::Press($key, $true); Start-Sleep -Milliseconds 20 }
        Start-Sleep -Milliseconds 180
    }
}

function Type-Words([string] $words) {
    Assert-Front
    foreach ($c in $words.ToCharArray()) { [Hands]::Letter($c); Start-Sleep -Milliseconds 40 }
    Start-Sleep -Milliseconds 300
}

function Get-Written([string] $field) {
    $of = Get-Shown $field 'Edit'
    $of.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value
}

function Get-Cards {
    $list = Find-Thing 'Main deck, \d+ cards?'
    if ($list -and $list.Current.Name -match '\d+') { [int]$Matches[0] } else { 0 }
}

function Assert-Cards([int] $many) { [void](Wait-For "$many cards in the Main deck" { (Get-Cards) -eq $many }) }

# The frames the program's own log counts in the first minute that began at `$after` or later.
function Get-Minute([datetime] $after) {
    $log = Join-Path $data 'logs/neue.log'
    # The log's clock is in whole seconds.
    $from = $after.AddSeconds(61)
    $line = Wait-For "a minute's line in the log" {
        foreach ($one in Get-Content $log -Encoding UTF8) {
            if ($one -match '^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)  memory .*?(\d+) frames in the last minute') {
                $frames = $Matches[2]
                if ([datetime]::ParseExact($Matches[1], 'yyyy-MM-dd HH:mm:ss', [Globalization.CultureInfo]::InvariantCulture) -ge $from) {
                    return "frames $frames"
                }
            }
        }
    } ([Math]::Max(0, ($from - (Get-Date)).TotalSeconds) + 70)
    [int]($line -replace 'frames ')
}

# The frame meter shown, or put away again.
function Switch-Meter {
    Press-Key 'ctrl+k'
    Type-Words 'frame times'
    Press-Key 'enter'
    Start-Sleep 1
}

function Save-Picture([string] $name) {
    $room = [Windows.Forms.SystemInformation]::VirtualScreen
    $picture = New-Object Drawing.Bitmap $room.Width, $room.Height
    $on = [Drawing.Graphics]::FromImage($picture)
    try { $on.CopyFromScreen($room.Location, [Drawing.Point]::Empty, $room.Size); $picture.Save((Join-Path $Out "$name.png")) }
    finally { $on.Dispose(); $picture.Dispose() }
}

# Settings at its backups, by the presses a person makes: only one of its sections is open at a time.
function Show-Backups {
    Press-Key 'ctrl+comma'
    [void](Get-Shown 'Data & offline' 'Button')
    if (-not (Find-Thing 'Backups & restore' 'Button')) { Press-Thing (Get-Shown 'Data & offline' 'Button') }
    if (-not (Find-Thing 'Back up now' 'Button')) { Press-Thing (Get-Shown 'Backups & restore' 'Button') }
    [void](Get-Shown 'Back up now' 'Button')
}

# `-Unread`: nothing asks for what is in the window, as on a computer with no screen reader.
function Start-Program([string] $folder, [switch] $Unread) {
    $env:NEUE_RS_DATA_DIR = $folder
    # What stands on the desk already is put away, and the program has no console of its own: a debug build would open one in front.
    (New-Object -ComObject Shell.Application).MinimizeAll()
    Start-Sleep -Milliseconds 700
    $script:app = Start-Process -FilePath $Program -PassThru -NoNewWindow
    # Without this its exit code is not kept.
    [void]$script:app.Handle
    $window = Wait-For 'the window' { Get-Window } 60
    $script:began = Get-Date
    if (-not $Unread) { [void](Wait-For 'the page' { @(Get-Things).Count -gt 3 } 30) }
    # Nothing after it would mean anything.
    if (-not $Unread) {
        $not = Find-Thing 'Nothing you do here will be kept.*'
        if ($not) {
            Save-Picture 'not-kept'
            Write-Host "the program opened no folder of its own: $($not.Current.Name)"
            $script:app.Kill()
            exit 1
        }
    }
    # Windows lets a program bring another forward only just after a press of its own.
    [void](Wait-For 'the program in front' {
        [Hands]::Button(1)
        [void][Hands]::SetForegroundWindow($window)
        [Hands]::GetForegroundWindow() -eq $window
    })
    Start-Sleep -Milliseconds 700
}

# Where every thread of the program stands: by Windows' own debugger where it is, and else by what Windows says each waits for.
function Show-Threads([string] $name) {
    $script:app.Refresh()
    $first = @($script:app.Threads | Sort-Object StartTime)[0]
    $waits = if ($first.ThreadState -eq 'Wait') { ", waiting: $($first.WaitReason)" } else { '' }
    Write-Host "      its first thread: $($first.ThreadState)$waits, $([int]$first.TotalProcessorTime.TotalMilliseconds) ms of a processor so far"
    $debugger = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe', 'C:\Program Files\Windows Kits\10\Debuggers\x64\cdb.exe' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $debugger) { Write-Host "      Windows' debugger is not here to say more"; return }
    $to = Join-Path $Out "$name-threads.txt"
    # Looked at and let go: `-pv` neither stops the program for good nor ends it.
    & $debugger.FullName -pv -p $script:app.Id -y (Split-Path $Program) -c '.lines; ~*k 60; qd' | Set-Content $to
    # The first thread is the window's.
    $lines = [string[]]@(Get-Content $to)
    $at = [Array]::FindIndex($lines, [Predicate[string]] { param($line) $line -match '^[.# ]+0 +Id:' })
    if ($at -lt 0) { Write-Host "      the debugger said nothing of it: $($lines | Select-Object -Last 3)"; return }
    $lines | Select-Object -Skip $at -First 45 | ForEach-Object { Write-Host "      $_" }
}

# The window watched: when it stops hearing, when it hears again, where its threads stand while it does not, and its longest wait.
function Watch-Window([string] $name, [double] $seconds) {
    $window = Get-Window
    $end = (Get-Date).AddSeconds($seconds)
    $heard = $true; $since = Get-Date; $looked = 0; $longest = 0
    while ((Get-Date) -lt $end -and -not $script:app.HasExited) {
        $asked = [Diagnostics.Stopwatch]::StartNew()
        $hears = [Hands]::Answers($window)
        $longest = [Math]::Max($longest, $asked.ElapsedMilliseconds)
        if ($hears -ne $heard) {
            Write-Host ("      {0:n1} s after it opened, its window {1}" -f ((Get-Date) - $script:began).TotalSeconds, $(if ($hears) { 'answers again' } else { 'does not answer' }))
            $heard = $hears; $since = Get-Date
        }
        if (-not $hears -and $looked -lt 2 -and ((Get-Date) - $since).TotalSeconds -gt 3 + 25 * $looked) { $looked++; Show-Threads "$name-$looked" }
        Start-Sleep -Milliseconds 50
    }
    if ($heard) { Write-Host "      watched for $seconds s: it answered throughout or again, after $longest ms at the most" }
    else { Write-Host "      watched for $seconds s: it still does not answer" }
}

# What the program is at when a step fails. A window that does not answer looks as if no key had come.
function Show-Stuck([string] $name) {
    if (-not $script:app -or $script:app.HasExited) { return }
    $was = $script:app.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds 1
    $script:app.Refresh()
    $took = [int]($script:app.TotalProcessorTime.TotalMilliseconds - $was)
    $hears = [Hands]::Answers((Get-Window))
    Write-Host "      its window $(if ($hears) { 'answers' } else { 'does not answer' }), and it took $took ms of a processor in a second"
    $log = Join-Path $env:NEUE_RS_DATA_DIR 'logs\neue.log'
    if (Test-Path $log) { Get-Content $log -Tail 12 | ForEach-Object { Write-Host "      | $_" } }
    Show-Threads $name
}

function Stop-Program {
    Press-Key 'alt+f4'
    if (-not $script:app.WaitForExit(20000)) {
        # Said, and the walk goes on: closed as the cross in its bar closes it, which tells a key that never came from an app that stays.
        $script:failed += 'alt+f4'
        Write-Host 'FAIL  alt+f4: it did not close by it'
        [void][Hands]::Close((Get-Window))
        if (-not $script:app.WaitForExit(20000)) { throw 'nor by the cross in its bar' }
        Write-Host 'ok    closed by the cross in its bar'
    }
    if ($script:app.ExitCode -ne 0) { throw "it ended with $($script:app.ExitCode)" }
}

$rule = 'Neue window walk'
$full = (Resolve-Path $Program).Path

$steps = [ordered]@{
    # A stranger's first start, once with nothing reading the window and once read as Narrator reads it.
    'unread'       = {
        Start-Program (Join-Path $folders 'unread') -Unread
        Watch-Window 'unread' 20
        Save-Picture 'unread'
        Press-Key 'escape'
        Watch-Window 'unread-escape' 5
        Save-Picture 'unread-escape'
        $asked = Get-Date
        [void][Hands]::Close((Get-Window))
        Watch-Window 'unread-close' 10
        if (-not $script:app.WaitForExit(180000)) { throw 'it did not close when it was asked to' }
        Write-Host ("      closed {0:n1} s after it was asked to" -f ((Get-Date) - $asked).TotalSeconds)
        if (((Get-Date) - $asked).TotalSeconds -gt 12) { throw 'it closed too late' }
    }
    'first-start'  = {
        if (-not $script:app.HasExited) { $script:app.Kill(); [void]$script:app.WaitForExit(20000) }
        Start-Program (Join-Path $folders 'nothing')
        Watch-Window 'first-start' 10
        Save-Picture 'first-start'
        # The setup is put away by a key, so the keys are known to come before one is blamed.
        Press-Key 'escape'
        [void](Get-Shown 'Deck name' 'Edit')
        Write-Host 'ok    the setup put away by Escape'
        Stop-Program
    }
    # What the first start left standing is no reason to learn nothing of the rest.
    'seeded'       = {
        if (-not $script:app.HasExited) { $script:app.Kill(); [void]$script:app.WaitForExit(20000) }
        # The first start is a stranger's, network and all. From here on it is shut off, as the Linux walk's is: made-up cards alone.
        New-NetFirewallRule -DisplayName $rule -Direction Outbound -Program $full -Action Block | Out-Null
        & $Seeder $data
        if ($LASTEXITCODE) { throw 'the made-up folder could not be made' }
        Start-Program $data
        Assert-Cards 40
    }
    'by-mouse'     = {
        Press-Key 'ctrl+n'
        if ($asked = Find-Thing "(Don't save|New deck|Leave it|Discard.*)" 'Button') { Press-Thing $asked }
        Assert-Cards 0
        foreach ($name in 'Abacus', 'Anchor', 'Anchor', 'Awning') { Press-Thing (Get-Pooled "Made-up $name") -Right }
        Assert-Cards 4
        Press-Key 'escape'
    }
    'by-keys'      = {
        Press-Key 'slash'
        Type-Words 'bobbin'
        [void](Get-Pooled 'Made-up Bobbin')
        [void](Wait-For 'the others gone' { -not (Find-Thing 'Made-up Chisel(,.*)?' 'ListItem') })
        Press-Key 'down', 'enter', 'enter'
        Assert-Cards 6
        Press-Key 'ctrl+a', 'back', 'escape'
    }
    'dragged'      = {
        $card = Get-Middle (Get-Pooled 'Made-up Chisel')
        # The deck's right end: a pool out over the deck covers its middle.
        $deck = (Get-Shown 'Main deck, \d+ cards?').Current.BoundingRectangle
        Drag-Hand $card @([int]($deck.Right - 40), [int]($deck.Y + $deck.Height / 2))
        Assert-Cards 7
        Press-Key 'escape'
    }
    'undone'       = {
        Press-Key 'ctrl+z'
        Assert-Cards 6
        Press-Key 'ctrl+y'
        Assert-Cards 7
    }
    'saved'        = {
        Press-Thing (Get-Shown 'Deck name' 'Edit')
        Press-Key 'ctrl+a'
        Type-Words ('Walk' + [char]0xE9)
        Press-Key 'enter', 'ctrl+s'
        [void](Wait-For 'it saved' { Find-Thing 'Saved' 'Button' })
    }
    'copied'       = {
        [Windows.Forms.Clipboard]::SetText('Orchard ' + [char]0xE9)
        Press-Key 'ctrl+f', 'ctrl+v'
        [void](Wait-For 'the words pasted' { (Get-Written 'Search 60 cards') -eq ('Orchard ' + [char]0xE9) })
        Press-Key 'ctrl+a', 'back', 'escape'
    }
    'immersive'    = {
        $was = [Windows.Automation.AutomationElement]::FromHandle((Get-Window)).Current.BoundingRectangle
        $room = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $now = { [Windows.Automation.AutomationElement]::FromHandle((Get-Window)).Current.BoundingRectangle }
        Press-Key 'f11'
        [void](Wait-For 'the whole screen' { $r = & $now; $r -ne $was -and $r.Width -ge $room.Width -and $r.Height -ge $room.Height })
        Save-Picture 'immersive'
        Press-Key 'f11'
        [void](Wait-For "the window at $was" { (& $now) -eq $was })
    }
    'settings'     = {
        Press-Key 'ctrl+comma'
        Press-Thing (Get-Shown 'Dark')
        Press-Thing (Get-Shown 'Light')
        Press-Key 'ctrl+1'
        [void](Get-Shown 'Deck name' 'Edit')
    }
    # Left with nobody there and the pointer still on a card, and then minimised with something that asks for every frame: nothing
    # is drawn.
    'left-alone'   = {
        $at = Get-Middle (Get-Shown 'Made-up Anchor(,.*)?' 'ListItem')
        Move-Hand $at[0] $at[1]
        # Awake for a minute after the last hand on it (docs/PERFORMANCE.md).
        $drew = Get-Minute (Get-Date).AddSeconds(62)
        if ($drew -ne 0) { throw "$drew frames in a minute with nobody there" }
        Switch-Meter
        $drew = Get-Minute (Get-Date).AddSeconds(-45)
        if ($drew -le 100) { throw "the frame meter asks for every frame, and $drew came in a minute" }
        $window = Get-Window
        [void][Hands]::ShowWindow($window, 6)
        try {
            $drew = Get-Minute (Get-Date).AddSeconds(1)
            if ($drew -ne 0) { throw "$drew frames in a minute, minimised" }
        } finally {
            [void][Hands]::ShowWindow($window, 9)
            [void](Wait-For 'the program in front' {
                [Hands]::Button(1)
                [void][Hands]::SetForegroundWindow($window)
                [Hands]::GetForegroundWindow() -eq $window
            })
        }
        $drew = Get-Minute (Get-Date).AddSeconds(-45)
        if ($drew -eq 0) { throw 'it never drew again' }
        Switch-Meter
    }
    'opened-again' = {
        Stop-Program
        Start-Program $data
        Assert-Cards 7
        if ((Get-Written 'Deck name') -ne ('Walk' + [char]0xE9)) { throw "the deck is called $(Get-Written 'Deck name')" }
    }
    # Started while it is open (B1125): its window comes up from the taskbar, from behind another and as it fills the screen, and the second
    # start leaves by itself.
    'second-start' = {
        $window = Get-Window
        $other = Start-Process notepad -PassThru
        try {
            $files = Wait-For 'the other window' { $w = [Hands]::Shown($other.Id); if ($w -ne [IntPtr]::Zero) { $w } }
            foreach ($how in 'minimised', 'behind', 'filling the screen') {
                if ($how -eq 'filling the screen') { Press-Key 'f11'; Start-Sleep -Seconds 1 }
                if ($how -eq 'minimised') { [void][Hands]::ShowWindow($window, 6) }
                [void](Wait-For "another window in front, $how" {
                    [Hands]::Button(1)
                    [void][Hands]::SetForegroundWindow($files)
                    [Hands]::GetForegroundWindow() -eq $files
                })
                $began = Get-Date
                $second = Start-Process -FilePath $Program -PassThru -NoNewWindow
                [void]$second.Handle
                if (-not $second.WaitForExit(20000)) { $second.Kill(); throw "${how}: the second start stays" }
                if ($second.ExitCode -ne 0) { throw "${how}: the second start ended with $($second.ExitCode)" }
                Write-Host ("      {0}: the second start left after {1:n1} s" -f $how, ((Get-Date) - $began).TotalSeconds)
                [void](Wait-For "the window in front, $how" { [Hands]::GetForegroundWindow() -eq $window } 5)
                Save-Picture "second-start-$(($how -split ' ')[0])"
            }
            Press-Key 'f11'
            [void](Get-Shown 'Deck name' 'Edit')
        } finally {
            if (-not $other.HasExited) { $other.Kill() }
        }
    }
    # A backup made by hand, the deck changed and saved, and the backup put back: the deck is as it was.
    'backed-up'    = {
        $kept = { @(Get-ChildItem (Join-Path $data 'backups') -Filter '*.nmtbackup' -ErrorAction SilentlyContinue | Where-Object { $_.Length -gt 0 }) }
        $before = (& $kept).Count
        Show-Backups
        Press-Thing (Get-Shown 'Back up now')
        [void](Wait-For 'one backup more' { (& $kept).Count -gt $before } 60)
        [void](Get-Shown 'Back up now')
        Press-Key 'ctrl+1'
        Press-Thing (Get-Pooled 'Made-up Abacus') -Right
        Assert-Cards 8
        Press-Key 'escape', 'ctrl+s'
        [void](Wait-For 'it saved' { Find-Thing 'Saved' 'Button' })
        Show-Backups
        $row = Get-Middle (Get-Shown 'Restore')
        Press-Thing (Get-Shown 'Restore')
        [void](Get-Shown 'Restore a backup')
        # The newest is the first in the dialog, whose own word it is and not the row's behind it.
        $one = Wait-For 'a backup to put back' {
            Get-Things | Where-Object {
                $of = $_.Current; $r = $of.BoundingRectangle
                $of.Name -eq 'Restore' -and $r.Width -gt 0 -and ([Math]::Abs($r.X + $r.Width / 2 - $row[0]) -gt 3 -or [Math]::Abs($r.Y + $r.Height / 2 - $row[1]) -gt 3)
            } | Sort-Object { $_.Current.BoundingRectangle.Y } | Select-Object -First 1
        }
        Press-Thing $one
        [void](Wait-For 'it is put back' { Get-Things | Where-Object { $_.Current.Name -like 'Restored * decks from *' } } 60)
        Stop-Program
        Start-Program $data
        Assert-Cards 7
    }
    # A deck's file opened by a double click, once a person has told Windows that this program opens them (B574).
    'opened-with'  = {
        Stop-Program
        $name = 'Zo' + [char]0xEB + ' ' + [char]0x65E5 + [char]0x672C
        $file = Join-Path $folders "$name.ydk"
        [IO.File]::WriteAllText($file, "#main`r`n900000001`r`n900000002`r`n900000003`r`n#extra`r`n!side`r`n")
        New-Item -Force 'HKCU:\Software\Classes\.ydk' -Value 'NeueWalk.deck' | Out-Null
        New-Item -Force 'HKCU:\Software\Classes\NeueWalk.deck\shell\open\command' -Value "`"$full`" `"%1`"" | Out-Null
        try {
            $was = @(Get-Process ([IO.Path]::GetFileNameWithoutExtension($full)) -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
            $env:NEUE_RS_DATA_DIR = $data
            Invoke-Item $file
            $script:app = Wait-For 'the program, opened by its file' {
                Get-Process ([IO.Path]::GetFileNameWithoutExtension($full)) -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $was } | Select-Object -First 1
            }
            [void]$script:app.Handle
            $window = Wait-For 'its window' { Get-Window } 60
            [void](Wait-For 'the program in front' { [Hands]::Button(1); [void][Hands]::SetForegroundWindow($window); [Hands]::GetForegroundWindow() -eq $window })
            Assert-Cards 3
            if ((Get-Written 'Deck name') -ne $name) { throw "the deck is called $(Get-Written 'Deck name')" }
        } finally {
            Remove-Item -Recurse -Force 'HKCU:\Software\Classes\.ydk', 'HKCU:\Software\Classes\NeueWalk.deck' -ErrorAction SilentlyContinue
        }
    }
}

foreach ($name in $steps.Keys) {
    try {
        & $steps[$name]
        Write-Host "ok    $name"
    } catch {
        $script:failed += $name
        Write-Host "FAIL  ${name}: $_"
        $_.ScriptStackTrace -split "`n" | ForEach-Object { Write-Host "      $($_.Trim())" }
        try {
            Show-Stuck $name
            # How long it lasts: it was two and a half minutes, and then it heard everything at once.
            if ($name -eq 'first-start' -and -not $script:app.HasExited) { Watch-Window 'after-first-start' 180 }
        } catch { Write-Host "      nothing said of it: $_" }
        try { Get-Things | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName) $($_.Current.Name)" } | Set-Content (Join-Path $Out "$name.txt") } catch { }
        if ($name -notin 'unread', 'first-start' -and (-not $script:app -or $script:app.HasExited)) { Write-Host 'the program is gone, and the walk ends here'; break }
    }
    try { Save-Picture "after-$name" } catch { Write-Host "no picture: $_" }
}
if ($script:app -and -not $script:app.HasExited) { [void][Hands]::Close((Get-Window)); [void]$script:app.WaitForExit(20000) }
Remove-Item -Recurse -Force $folders -ErrorAction SilentlyContinue
Remove-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue
if ($script:failed) { Write-Host "failed: $($script:failed -join ', ')"; exit 1 }
Write-Host 'the walk is whole'
