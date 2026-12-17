#requires -Version 5.1
<#
.SYNOPSIS
    Create a Your Brain pairing key on the trusted administrator PC.
.DESCRIPTION
    Each run replaces key.txt with a new device identity in the personal group.
    The key grants full group access. Replacing it does not revoke older devices.
    Pair within 55 minutes and remove key.txt once the new device connects.
.EXAMPLE
    .\New-Key.ps1 -Device 'Work laptop'
#>
[CmdletBinding()]
param(
    [ValidateLength(1,48)]
    [string]$Device = 'Windows 2',
    [string]$ServiceAccount = 'C:\My\your-brain-key.json',
    [string]$ApiKey
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$project = 'your-brain-a5813'
$issuer = Join-Path $PSScriptRoot '..\tools\New-YourBrainToken.ps1'
$target = Join-Path $PSScriptRoot 'key.txt'

function Read-PairingPackage([string]$Path) {
    $secret = ConvertTo-SecureString -String ([IO.File]::ReadAllText($Path))
    try {
        ConvertFrom-Json -InputObject ([Net.NetworkCredential]::new('', $secret).Password)
    } finally { $secret.Dispose() }
}

function Get-ProjectWebKey {
    # Reuse only the public Firebase configuration from this PC's earlier setup.
    $directory = Join-Path $env:LOCALAPPDATA 'YourBrainAdmin'
    if (!(Test-Path -LiteralPath $directory -PathType Container)) { return }
    foreach ($file in (Get-ChildItem -LiteralPath $directory -Filter 'yb-*.dpapi' -File | Sort-Object LastWriteTimeUtc -Descending)) {
        try {
            $package = Read-PairingPackage $file.FullName
            if ($package.project -cne $project) { continue }
            $payload = $package.devices[0].pairing.Substring(4).Replace('-','+').Replace('_','/')
            $payload += '=' * ((4 - $payload.Length % 4) % 4)
            $config = ConvertFrom-Json -InputObject ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($payload)))
            if ($config.project -ceq $project -and $config.apiKey -cmatch '^AIza[A-Za-z0-9_-]{35}$') {
                return $config.apiKey
            }
        } catch { continue }
    }
}

if (!(Test-Path -LiteralPath $issuer -PathType Leaf)) { throw 'Keep Deployment beside the project tools folder.' }
if (!(Test-Path -LiteralPath $ServiceAccount -PathType Leaf)) { throw "Missing service account file at $ServiceAccount" }
if ((Get-Content -LiteralPath $ServiceAccount -Raw -Encoding UTF8 | ConvertFrom-Json).project_id -cne $project) {
    throw "Expected the service account for $project."
}
if (!$ApiKey) { $ApiKey = Get-ProjectWebKey }
if (!$ApiKey) { $ApiKey = Read-Host "Firebase Web API key for $project" }
if (!$ApiKey) { throw 'A Firebase Web API key is required.' }

# Restrict the empty file before writing the token. Publish it only after signing succeeds.
$temp = Join-Path $PSScriptRoot ([IO.Path]::GetRandomFileName() + '.tmp')
$null = New-Item -Path $temp -ItemType File
try {
    $acl = Get-Acl -LiteralPath $temp
    $acl.SetAccessRuleProtection($true, $false)
    $user = [Security.Principal.WindowsIdentity]::GetCurrent().User
    $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($user,'FullControl','Allow'))
    Set-Acl -LiteralPath $temp -AclObject $acl
    $path = & $issuer -ServiceAccount $ServiceAccount -ApiKey $ApiKey -Device $Device -Group personal -PassThru
    $new = Read-PairingPackage $path
    $entry = $new.devices[0]
    if ($new.project -cne $project -or $new.group -cne 'personal' -or $entry.label -cne $Device.Trim() -or
        $entry.pairing -cnotmatch '^yb1\.[A-Za-z0-9_-]+$') { throw 'Could not verify the new pairing key.' }
    [IO.File]::WriteAllText($temp, $entry.pairing, [Text.Encoding]::ASCII)
    Move-Item -LiteralPath $temp -Destination $target -Force
    Write-Host "Full-access pairing key saved to $target"
} finally {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force }
}
