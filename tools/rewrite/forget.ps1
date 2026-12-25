# Windows told to write what it holds and to forget the files it has read, so that the next program reads them from the disk
# (first-start.sh). For a machine that measures, as its administrator: it closes nothing and changes no file.
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Neue -Name Memory -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("ntdll.dll")]
public static extern int RtlAdjustPrivilege(int privilege, bool enable, bool thread, out bool was);
[System.Runtime.InteropServices.DllImport("ntdll.dll")]
public static extern int NtSetSystemInformation(int what, ref int command, int size);
'@
$was = $false
# To empty what programs and the file cache hold in use (5), and to forget what only waits in memory (13).
foreach ($privilege in 5, 13) {
    $said = [Neue.Memory]::RtlAdjustPrivilege($privilege, $true, $false, [ref]$was)
    if ($said -ne 0) { Write-Error ('privilege {0}: 0x{1:X8}' -f $privilege, $said) }
}
# What is in use let go of (2), what was changed written (3), what waits forgotten (4): SystemMemoryListInformation is 80.
foreach ($command in 2, 3, 4) {
    $ask = [int]$command
    $said = [Neue.Memory]::NtSetSystemInformation(80, [ref]$ask, 4)
    if ($said -ne 0) { Write-Error ('memory {0}: 0x{1:X8}' -f $command, $said) }
}
