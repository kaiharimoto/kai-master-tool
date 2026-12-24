# The .msi of the Rust app in the Kotlin app's place, with WiX v3:
#   package.ps1 -Exe <the built program> -Version <x.y.z> -Out <the .msi to write> -FFmpeg <its folder>
param([string]$Exe, [string]$Version, [string]$Out, [string]$FFmpeg)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repository = Resolve-Path "$here\..\..\..\.."
$object = Join-Path ([IO.Path]::GetTempPath()) 'neue.wixobj'
$beside = Join-Path ([IO.Path]::GetTempPath()) 'neue-ffmpeg.wxs'
& "$repository\rust\packaging\windows\ffmpeg.ps1" -FFmpeg $FFmpeg -Parent INSTALLDIR -Guid '9D0F6B3E-2C1A-4B77-9E55-3A8C61F0D4B2' -Key 'Software\kaiharimoto\NeueMasterTool' -Out $beside
& "$env:WIX\bin\candle.exe" -nologo -arch x64 -out ([IO.Path]::ChangeExtension($beside, 'wixobj')) $beside
if ($LASTEXITCODE -ne 0) { exit 1 }
& "$env:WIX\bin\candle.exe" -nologo -arch x64 "-dVersion=$Version" "-dExe=$Exe" "-dIcon=$repository\app\neue\icons\neue-ai.ico" "-dLicence=$repository\LICENSE" "-dNotices=$repository\rust\packaging\THIRD-PARTY.txt" -out $object "$here\neue.wxs"
if ($LASTEXITCODE -ne 0) { exit 1 }
& "$env:WIX\bin\light.exe" -nologo -out $Out -pdbout ([IO.Path]::ChangeExtension($object, 'wixpdb')) $object ([IO.Path]::ChangeExtension($beside, 'wixobj'))
if ($LASTEXITCODE -ne 0) { exit 1 }
