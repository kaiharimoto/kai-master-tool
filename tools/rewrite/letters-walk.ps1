# What a person does with either app from an account whose name has letters no Western code page has, or an accent and a space
# (as-somebody.ps1 signs in): each app by its real installer, in that account's own folders.
#
#   letters-walk.ps1 -What preview -Installers <the three of update-walk.py> -Out <an empty folder>
#   letters-walk.ps1 -What app -Kotlin <.msi> -Rust <.msi> -Scripts <folder> -Database <made up> -Out <an empty folder>
#
# `preview`: installed, started, updated by its own road, one that ends at once put back, a file held open, removed (update-walk.py);
# then installed again and used through its window: a deck made and saved, a backup made and put back, a deck's file opened by a double
# click (window-walk.ps1). `app`: the Kotlin app by its own installer, the Rust app over it by the Kotlin app's own scripts, the data and
# its backups read by both, and the way back (switch-windows.ps1).
param([string] $What, [string] $Installers, [string] $Kotlin, [string] $Rust, [string] $Scripts, [string] $Database, [string] $Seeder, [string] $Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
$failed = @()

function Part([string] $name, [scriptblock] $does) {
    "== $name"
    $global:LASTEXITCODE = 0
    try { & $does 2>&1 | ForEach-Object { "$_" } } catch { "FAILED: $_"; $global:LASTEXITCODE = 1 }
    if ($LASTEXITCODE -ne 0) { $script:failed += $name; "== $name FAILED ($LASTEXITCODE)" } else { "== $name whole" }
}

if ($What -eq 'preview') {
    $old, $new, $ends = '0.90.0', '0.90.1', '0.90.2' | ForEach-Object { "$Installers\neue-rs-preview-$_.msi" }
    Part 'installed, updated and removed' { python tools\rewrite\update-walk.py --old $old --new $new --ends $ends --data "$Out\walked" }
    Part 'used through its window' {
        $run = Start-Process msiexec -ArgumentList '/i', "`"$new`"", '/passive', '/norestart' -Wait -PassThru
        if ($run.ExitCode -ne 0) { "FAILED: the installer ended with $($run.ExitCode)"; $global:LASTEXITCODE = 1; return }
        $program = "$env:LOCALAPPDATA\Programs\Neue Rust Preview\neue-preview.exe"
        powershell -NoProfile -ExecutionPolicy Bypass -File tools\rewrite\window-walk.ps1 -Program $program -Seeder $Seeder -Out "$Out\window"
    }
} else {
    $report = "$Out\report.md"
    # In the person's own folder, where the app downloads an installer to, and by its long name: the update's scripts have to find it there.
    $own = "$env:LOCALAPPDATA\Temp\downloaded"
    New-Item -ItemType Directory -Force $own | Out-Null
    $Kotlin, $Rust = $Kotlin, $Rust | ForEach-Object { Copy-Item $_ $own; Join-Path $own (Split-Path -Leaf $_) }
    Part 'the Kotlin app, the Rust app over it, and back' {
        pwsh -NoProfile -File tools\rewrite\switch-windows.ps1 -Kotlin $Kotlin -Rust $Rust -Scripts $Scripts -Database $Database -Report $report
    }
}
if ($failed) { "failed: $($failed -join '; ')"; exit 1 }
exit 0
