# kai's configurations on a Windows runner (docs/harness/CONFIGS.md): find the app's window, put it in the state an entry
# claims (minimised, or on screen behind another window), say each sample what state it was in, and close it cleanly.
# Dot-sourced by memory-soak.yml's pwsh steps. Workflow-side only: nothing here is in the app.

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class KaiWin {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    public struct RECT { public int Left, Top, Right, Bottom; }
    public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
    // The first visible, titled top-level window owned by one of these processes.
    public static IntPtr Find(uint[] pids) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (Array.IndexOf(pids, pid) >= 0 && IsWindowVisible(h) && GetWindowTextLength(h) > 0) { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    // Windows lets a process bring a window to the front only after input; a tap of Alt is that input.
    public static bool Front(IntPtr h) {
        keybd_event(0x12, 0, 0, UIntPtr.Zero);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
        return SetForegroundWindow(h);
    }
}
"@

# The process and every process it started: jpackage's launcher may run the JVM as a child.
function Get-ProcessTree([int] $id) {
    $ids = @($id)
    foreach ($k in @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$id" -ErrorAction SilentlyContinue)) {
        $ids += Get-ProcessTree $k.ProcessId
    }
    return $ids
}

function Wait-AppWindow($p, [int] $seconds) {
    $until = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $until) {
        $ids = [uint32[]](Get-ProcessTree $p.Id)
        $h = [KaiWin]::Find($ids)
        if ($h -ne [IntPtr]::Zero) {
            Write-Host "the app's window: $h, of processes $($ids -join ', ')"
            return $h
        }
        Start-Sleep -Milliseconds 500
    }
    Write-Host "no window of the app's processes after $seconds s"
    return $null
}

function Set-WindowState($h, [string] $state) {
    Start-Sleep 5
    switch ($state) {
        'minimized' {
            [void][KaiWin]::ShowWindow($h, 6)          # SW_MINIMIZE
            Start-Sleep 2
            if (-not [KaiWin]::IsIconic($h)) { [void][KaiWin]::ShowWindow($h, 11) }   # SW_FORCEMINIMIZE
        }
        'unfocused' {
            $other = Start-Process notepad -PassThru
            $o = Wait-AppWindow $other 30
            if ($o) { Write-Host "another window in front: $([KaiWin]::Front($o))" }
        }
        default { }
    }
    $fg, $ic = Get-WindowState $h
    Write-Host "window state '$state': foreground $fg, minimised $ic"
}

# Where the pointer was last (kai's configurations' `pointer`): "never", "inside@x,y" (resting on that point of the window),
# or "left@x,y" (arrived there, then out of the window through the nearest edge at a hand's speed, as kai's pointer left
# mid-snap on 1.2.20). The real cursor, so the app hears real moves and a real exit.
function Set-PointerState($h, [string] $pointer) {
    if (-not $h -or -not $pointer -or $pointer -eq 'never') { return }
    $kind, $at = $pointer.Split('@')
    $fx, $fy = $at.Split(',') | ForEach-Object { [double]$_ }
    $r = New-Object KaiWin+RECT
    [void][KaiWin]::GetWindowRect($h, [ref]$r)
    $x = [int]($r.Left + ($r.Right - $r.Left) * $fx)
    $y = [int]($r.Top + ($r.Bottom - $r.Top) * $fy)
    for ($i = 6; $i -ge 0; $i--) { [void][KaiWin]::SetCursorPos($x - $i * 30, $y); Start-Sleep -Milliseconds 16 }
    Start-Sleep -Milliseconds 150
    if ($kind -eq 'left') {
        $sw, $shh = [KaiWin]::GetSystemMetrics(0), [KaiWin]::GetSystemMetrics(1)
        # Out through the nearest edge that has screen beyond it; a window over the whole screen is left for the taskbar.
        $ways = @(@(
            @{ d = $y - $r.Top; ok = $r.Top -gt 8; to = @($x, ($r.Top - 30)) },
            @{ d = $r.Bottom - $y; ok = $r.Bottom -lt ($shh - 8); to = @($x, ($r.Bottom + 30)) },
            @{ d = $x - $r.Left; ok = $r.Left -gt 8; to = @(($r.Left - 30), $y) },
            @{ d = $r.Right - $x; ok = $r.Right -lt ($sw - 8); to = @(($r.Right + 30), $y) }
        ) | Where-Object { $_.ok } | Sort-Object { $_.d })
        $to = if ($ways.Count -gt 0) { $ways[0].to } else { @($x, ($shh - 2)) }
        for ($i = 1; $i -le 8; $i++) {
            [void][KaiWin]::SetCursorPos([int]($x + ($to[0] - $x) * $i / 8), [int]($y + ($to[1] - $y) * $i / 8))
            Start-Sleep -Milliseconds 8
        }
    }
    $c = New-Object KaiWin+POINT
    [void][KaiWin]::GetCursorPos([ref]$c)
    Write-Host "pointer '$pointer': the window $($r.Left),$($r.Top) to $($r.Right),$($r.Bottom); the cursor now at $($c.X),$($c.Y)"
}

# "1"/"0" for whether the app's window is in front and whether it is minimised; empty when there is no window.
function Get-WindowState($h) {
    if (-not $h) { return @('', '') }
    $fg = if ([KaiWin]::GetForegroundWindow() -eq $h) { '1' } else { '0' }
    $ic = if ([KaiWin]::IsIconic($h)) { '1' } else { '0' }
    return @($fg, $ic)
}

# Closed as a person closes it (WM_CLOSE), so the next start finds no unclean end; ended by force only after a minute.
function Close-App($p, $h) {
    $ids = Get-ProcessTree $p.Id
    if ($h) { [void][KaiWin]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $until = (Get-Date).AddSeconds(60)
    while ((Get-Date) -lt $until -and @($ids | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -gt 0) {
        Start-Sleep 1
    }
    $left = @($ids | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
    if ($left.Count -gt 0) {
        Write-Host "::warning::the app did not close in a minute; ended by force ($($left -join ', '))"
        $left | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
    } else {
        Write-Host "the app closed"
    }
}
