# A walk run by a person whose Windows account is called as people are called: an account is made, signed in to, and the script run from
# it, in a profile of its own whose folder has its name. What the runner's own account never meets: an accent, a space, another script.
#
#   as-somebody.ps1 -Name <the account> -Script <a .ps1> -Log <a file> [-Minutes 60] [-Given @{ Name = 'value' }] [-Plain]
#
# It makes and removes an account, so it runs only on a machine made to be thrown away: NEUE_THROWAWAY=1. The account is one of the
# administrators, since the walks trust a certificate and shut a program off from the network; with -Plain it is not, and what would ask
# for an administrator's password is refused. Windows PowerShell 5.1.
param(
    [string] $Name, [string] $Script, [string] $Log, [int] $Minutes = 60, [hashtable] $Given = @{}, [switch] $Plain,
    # The second half, run by that person.
    [string] $Told
)
$ErrorActionPreference = 'Stop'
if ($env:NEUE_THROWAWAY -ne '1' -and -not $Told) { throw 'NEUE_THROWAWAY=1 says this machine may be changed' }

if (-not $Told) {
    $word = 'Aa1!' + [Guid]::NewGuid().ToString('N')
    $secret = ConvertTo-SecureString $word -AsPlainText -Force
    New-LocalUser -Name $Name -Password $secret -Description 'Made for a walk' | Out-Null
    $sid = (Get-LocalUser -Name $Name).SID.Value
    foreach ($group in @(if (-not $Plain) { 'S-1-5-32-544' }) + 'S-1-5-32-545') { Add-LocalGroupMember -SID $group -Member $Name -ErrorAction SilentlyContinue }
    $work = Join-Path $env:RUNNER_TEMP ('somebody-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $work | Out-Null
    # What it reads and writes: the checkout, the runner's own folder, and the compilers of the runner's account.
    foreach ($folder in $env:GITHUB_WORKSPACE, $env:RUNNER_TEMP, $env:CARGO_HOME, $env:RUSTUP_HOME, "$env:USERPROFILE\.cargo", "$env:USERPROFILE\.rustup") {
        if ($folder -and (Test-Path $folder)) { icacls $folder /grant "*${sid}:(OI)(CI)F" /T /C /Q | Out-Null }
    }
    $said = Join-Path $work 'said.txt'; $ended = Join-Path $work 'ended.txt'; $file = Join-Path $work 'told.json'
    @{
        script = (Resolve-Path $Script).Path; said = $said; ended = $ended; given = $Given; sid = $sid; folder = $env:GITHUB_WORKSPACE; plain = [bool]$Plain
        around = @{
            PATH = "$env:PATH;C:\Program Files\Git\usr\bin"; NEUE_THROWAWAY = '1'; PYTHONUTF8 = '1'; WIX = "$env:WIX"
            CARGO_HOME = $(if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" })
            RUSTUP_HOME = $(if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$env:USERPROFILE\.rustup" })
        }
    } | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 $file
    New-Item -ItemType File $said | Out-Null
    # The name goes by itself, never in a line another program reads.
    $who = New-Object Management.Automation.PSCredential ("$env:COMPUTERNAME\$Name", $secret)
    $words = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Told', "`"$file`""
    $run = Start-Process powershell.exe -Credential $who -LoadUserProfile -WorkingDirectory $work -ArgumentList $words -PassThru
    [void]$run.Handle
    $end = (Get-Date).AddMinutes($Minutes); $read = 0; $gone = $false
    while ($true) {
        $over = Test-Path $ended
        $stream = [IO.File]::Open($said, 'Open', 'Read', 'ReadWrite,Delete')
        [void]$stream.Seek($read, 'Begin')
        $lines = (New-Object IO.StreamReader $stream, ([Text.Encoding]::UTF8)).ReadToEnd()
        $read = $stream.Length; $stream.Dispose()
        if ($lines) { Write-Host -NoNewline $lines }
        if ($over) { break }
        # Its last word is written before it ends, so one that is gone without it was ended by another: seen gone here, looked for once more.
        if ($gone) { Write-Host "the account's own shell ended with $($run.ExitCode), before its script did"; break }
        $gone = $run.HasExited
        if ((Get-Date) -gt $end) { Write-Host "it did not end in $Minutes minutes"; break }
        Start-Sleep 2
    }
    if ($Log) { Copy-Item $said $Log }
    $code = if (Test-Path $ended) { [int](Get-Content $ended) } else { 1 }
    # What it left running would hold its files.
    Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID } | ForEach-Object {
        $owner = Invoke-CimMethod -InputObject $_ -MethodName GetOwnerSid -ErrorAction SilentlyContinue
        if ($owner.Sid -eq $sid) { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    }
    Remove-LocalUser -Name $Name
    exit $code
}

$of = Get-Content -Raw -Encoding utf8 $Told | ConvertFrom-Json
$me = New-Object Security.Principal.WindowsPrincipal ([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $of.plain -and -not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    # Its token without an administrator's rights, where the machine makes two: asked for whole, once.
    $again = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Told', "`"$Told`""
    Start-Process powershell.exe -Verb RunAs -ArgumentList $again -Wait
    exit 0
}
function Say([string] $words) { [IO.File]::AppendAllText($of.said, "$words`r`n", (New-Object Text.UTF8Encoding $false)) }
$code = 1
try {
    # What a sign-in gives, and not what came with the runner's.
    $home_ = (Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$($of.sid)").ProfileImagePath
    $env:USERPROFILE = $home_; $env:USERNAME = [Environment]::UserName
    $env:HOMEDRIVE = $home_.Substring(0, 2); $env:HOMEPATH = $home_.Substring(2); $env:HOME = $home_
    $env:APPDATA = [Environment]::GetFolderPath('ApplicationData'); $env:LOCALAPPDATA = [Environment]::GetFolderPath('LocalApplicationData')
    $temp = "$env:LOCALAPPDATA\Temp"
    New-Item -ItemType Directory -Force $temp | Out-Null
    # Windows hands out the short name of a temporary folder that has a space in it, and so does this.
    $short = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($temp).ShortPath
    $env:TEMP = $short; $env:TMP = $short; $env:RUNNER_TEMP = $temp
    foreach ($one in $of.around.PSObject.Properties) { [Environment]::SetEnvironmentVariable($one.Name, $one.Value) }
    Say "signed in as $env:USERNAME, at home in $home_, the temporary folder $short, the old code page $([Text.Encoding]::Default.CodePage)"
    Set-Location $of.folder
    $given = @{}
    foreach ($one in $of.given.PSObject.Properties) { $given[$one.Name] = $one.Value }
    $global:LASTEXITCODE = 0
    $ErrorActionPreference = 'Continue'
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    & $of.script @given *>&1 | ForEach-Object { Say "$_" }
    $code = if ($null -eq $LASTEXITCODE) { 0 } else { $LASTEXITCODE }
} catch { Say "FAILED: $_`r`n$($_.ScriptStackTrace)" }
[IO.File]::WriteAllText($of.ended, "$code")
