#requires -Version 5.1
<#
.SYNOPSIS
  Copy a locally issued setup token. Run on the issuing PC as the Windows user who issued it.
  Use -Check to validate all three device packages without changing the clipboard.
#>
[CmdletBinding()]
param(
    [ValidateSet('Windows1','Windows2','Android')]
    [string]$Device,
    [switch]$Usb,
    [switch]$Check,
    [string]$ServiceAccount = 'C:\My\your-brain-key.json'
)
$ErrorActionPreference='Stop'
$directory=Join-Path $env:LOCALAPPDATA 'YourBrainAdmin'
$names=[ordered]@{ Windows1='Windows 1'; Windows2='Windows 2'; Android='Android phone' }
function Read-YourBrainPackage([string]$Label) {
    foreach($file in (Get-ChildItem -LiteralPath $directory -Filter 'yb-*.dpapi' -File | Sort-Object LastWriteTimeUtc -Descending)) {
        $secret=ConvertTo-SecureString -String ([IO.File]::ReadAllText($file.FullName))
        try {
            $bundle=ConvertFrom-Json -InputObject ([Net.NetworkCredential]::new('',$secret).Password)
        } finally { $secret.Dispose() }
        $entry=$bundle.devices[0]
        if ($entry.label -ne $Label -or $bundle.project -ne 'your-brain-a5813' -or $bundle.group -ne 'personal') { continue }
        if ($entry.uid -ne $file.BaseName -or !$entry.pairing.StartsWith('yb1.')) { throw 'Unexpected pairing package.' }
        return $bundle
    }
    throw "No locally issued pairing token for $Label. Run on the original administrator PC."
}
function Get-YourBrainPayload([string]$Segment) {
    $value=$Segment.Replace('-','+').Replace('_','/')
    $value+='='*((4-$value.Length%4)%4)
    return ConvertFrom-Json -InputObject ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($value)))
}
if($Check) {
    $ids=@()
    foreach($label in $names.Values) {
        $package=Read-YourBrainPackage $label
        $entry=$package.devices[0]
        $payload=Get-YourBrainPayload ($entry.pairing.Substring(4))
        $claims=Get-YourBrainPayload ($payload.token.Split('.')[1])
        if ($entry.uid -in $ids -or $claims.uid -ne $entry.uid -or $claims.claims.yb_name -ne $label -or
            $claims.claims.yb_group -ne 'personal' -or !$claims.claims.yb_all -or $payload.project -ne $package.project) {
            throw 'Unexpected device identity or scope.'
        }
        $ids+=$entry.uid
        [pscustomobject]@{ Device=$label; Group=$package.group; UID=$entry.uid; PairBefore=[DateTimeOffset]::FromUnixTimeSeconds($claims.exp).LocalDateTime }
    }
    return
}
if($Usb){ $Device='Android' }
if(!$Device) {
    $number=Read-Host 'Copy token for [1] Windows 1, [2] Windows 2 or [3] Android phone'
    if($number -notmatch '^[123]$'){throw 'Choose 1, 2 or 3.'}
    $Device=@($names.Keys)[[int]$number-1]
}
$package=Read-YourBrainPackage $names[$Device]
$entry=$package.devices[0]
$payload=Get-YourBrainPayload ($entry.pairing.Substring(4))
$claims=Get-YourBrainPayload ($payload.token.Split('.')[1])
$expires=[DateTimeOffset]::FromUnixTimeSeconds($claims.exp)
if($expires -le [DateTimeOffset]::UtcNow) {
    Write-Host 'The initial pairing window has closed. Issuing a fresh identity for setup.'
    & (Join-Path $PSScriptRoot 'New-YourBrainToken.ps1') -ServiceAccount $ServiceAccount -ApiKey $payload.apiKey -Device $names[$Device] -Group personal -Copy:(!$Usb)
    if(!$Usb){return}
    $entry=(Read-YourBrainPackage $names[$Device]).devices[0]
}
if($Usb) {
    $ErrorActionPreference='Stop'
    $phones=@(adb devices | Select-String '\sdevice$')
    if($phones.Count -ne 1){throw 'Connect exactly one trusted USB debugging device.'}
    $serial=$phones[0].Line.Split([char]9)[0].Trim()
    if($serial -notmatch '^[A-Za-z0-9_-]+$'){throw 'Select a USB device.'}
    $screen=(adb -s $serial exec-out uiautomator dump /dev/tty | Out-String)
    $end=$screen.LastIndexOf('</hierarchy>')
    if($end -lt 0){throw 'Unlock the phone and open Pair over USB.'}
    $tree=[xml]$screen.Substring(0,$end+12)
    $prompt=$tree.SelectSingleNode("//node[@package='app.yourbrain.mobile' and contains(@text,'trusted PC')]")
    if(!$prompt -or $prompt.text -notmatch '([0-9a-f]{16})\s*$') { throw 'In Your Brain open Sync & devices, then Pair over USB.' }
    $socketName='localabstract:yourbrain-'+$Matches[1]
    $port=adb -s $serial forward tcp:0 $socketName
    if($LASTEXITCODE -ne 0 -or $port -notmatch '^\d+$'){throw 'Could not start USB transfer.'}
    $client=[Net.Sockets.TcpClient]::new()
    try {
        $client.Connect('127.0.0.1',[int]$port)
        $stream=$client.GetStream()
        $bytes=[Text.Encoding]::ASCII.GetBytes($entry.pairing)
        $size=[BitConverter]::GetBytes([Net.IPAddress]::HostToNetworkOrder([int]$bytes.Length))
        $stream.Write($size,0,4)
        $stream.Write($bytes,0,$bytes.Length)
        $stream.Flush()
        Write-Host 'Sent over USB. Verify the device name on the phone.'
    } finally {
        $client.Dispose()
        adb -s $serial forward --remove "tcp:$port"
    }
    return
}
Set-Clipboard -Value $entry.pairing
Write-Host "$($entry.label) copied. Pair by $($expires.LocalDateTime.ToString('yyyy-MM-dd HH:mm:ss')) local time. Clear clipboard history after pairing."
