# The .msi of the Rust app in the Kotlin app's place, with WiX v3:
#   package.ps1 -Exe <the built program> -Version <x.y.z> -Out <the .msi to write>
param([string]$Exe, [string]$Version, [string]$Out)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repository = Resolve-Path "$here\..\..\..\.."
$object = Join-Path ([IO.Path]::GetTempPath()) 'neue.wixobj'
& "$env:WIX\bin\candle.exe" -nologo -arch x64 "-dVersion=$Version" "-dExe=$Exe" "-dIcon=$repository\app\neue\icons\neue-ai.ico" "-dLicence=$repository\LICENSE" "-dNotices=$repository\rust\packaging\THIRD-PARTY.txt" -out $object "$here\neue.wxs"
if ($LASTEXITCODE -ne 0) { exit 1 }
& "$env:WIX\bin\light.exe" -nologo -out $Out -pdbout ([IO.Path]::ChangeExtension($object, 'wixpdb')) $object
if ($LASTEXITCODE -ne 0) { exit 1 }
