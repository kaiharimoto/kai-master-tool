# FFmpeg's folder as a part of a Windows installer (WiX v3): its files and its licences, in one component.
#   ffmpeg.ps1 -FFmpeg <the folder ffmpeg.sh made> -Parent <the install folder's id> -Guid <the component's own, permanent> `
#     -Key <the app's registry key> -Out <the .wxs to write>
# Windows Installer asks a registry key of every component installed for one person, so all the files share one.
param([string]$FFmpeg, [string]$Parent, [string]$Guid, [string]$Key, [string]$Out)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path (Join-Path $FFmpeg 'ffmpeg.exe'))) { throw "no ffmpeg.exe in $FFmpeg" }
$files = @(Get-ChildItem $FFmpeg -File) + @(Get-ChildItem (Join-Path $PSScriptRoot '..\licenses') -File -Filter '*.txt')
$of = { param($text) [Security.SecurityElement]::Escape($text) }
$lines = @('<?xml version="1.0" encoding="utf-8"?>', '<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">', '  <Fragment>',
  "    <DirectoryRef Id=`"$Parent`"><Directory Id=`"FFMPEGDIR`" Name=`"ffmpeg`" /></DirectoryRef>",
  '    <ComponentGroup Id="FFmpeg">', "      <Component Id=`"FFmpegFiles`" Directory=`"FFMPEGDIR`" Guid=`"$Guid`">",
  "        <RegistryValue Root=`"HKCU`" Key=`"$(& $of $Key)`" Name=`"ffmpeg`" Type=`"integer`" Value=`"1`" KeyPath=`"yes`" />",
  '        <RemoveFolder Id="RemoveFFmpeg" On="uninstall" />')
$n = 0
foreach ($file in $files) {
  $n++
  $lines += "        <File Id=`"FFmpeg$n`" Source=`"$(& $of $file.FullName)`" Name=`"$(& $of $file.Name)`" />"
}
$lines += '      </Component>', '    </ComponentGroup>', '  </Fragment>', '</Wix>'
[IO.File]::WriteAllLines($Out, $lines)
