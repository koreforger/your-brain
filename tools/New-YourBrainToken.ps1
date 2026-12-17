#requires -Version 5.1
<#
.SYNOPSIS
    Issue Your Brain pairing tokens locally on a trusted Windows computer.
.DESCRIPTION
    TestDevices generates independent device identities in a fresh isolated group.
    For a normal device use -Device 'Home PC' or -Device 'Work laptop'.
    Use -WorkspaceId to restrict a normal device to specific workspace UUIDs.
    Only -Copy places a normal token on the clipboard. No network requests are made.
#>
[CmdletBinding(DefaultParameterSetName='Device')]
param(
    [Parameter(Mandatory=$true)]
    [string]$ServiceAccount,
    [string]$ApiKey,
    [Parameter(Mandatory=$true,ParameterSetName='Test')]
    [ValidateRange(2,32)]
    [int]$TestDevices,
    [Parameter(Mandatory=$true,ParameterSetName='Device')]
    [ValidateLength(1,48)]
    [string]$Device,
    [Parameter(ParameterSetName='Device')]
    [ValidatePattern('^[a-z0-9][a-z0-9_-]{0,39}$')]
    [string]$Group = 'personal',
    [Parameter(ParameterSetName='Device')]
    [Guid[]]$WorkspaceId = @(),
    [Parameter(ParameterSetName='Device')]
    [switch]$Copy,
    [Parameter(ParameterSetName='Device')]
    [switch]$PassThru
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function ConvertTo-YourBrainBase64Url {
    param([byte[]]$Bytes)
    return [Convert]::ToBase64String($Bytes).TrimEnd('=').Replace('+','-').Replace('/','_')
}

function ConvertTo-YourBrainSegment {
    param($Object)
    $json = ConvertTo-Json -InputObject $Object -Depth 8 -Compress
    return ConvertTo-YourBrainBase64Url ([Text.Encoding]::UTF8.GetBytes($json))
}

function New-YourBrainPairing {
    param([string]$Label)
    $id = 'yb-' + [Guid]::NewGuid().ToString('N')
    $claims = [ordered]@{
        yb_group = $Group
        yb_name = $Label
        yb_all = ($WorkspaceId.Count -eq 0)
        yb_spaces = @($WorkspaceId | ForEach-Object { $_.ToString('D') })
    }
    if ([Text.Encoding]::UTF8.GetByteCount((ConvertTo-Json -InputObject $claims -Compress)) -gt 960) {
        throw 'Too many workspaces for one pairing token. Select fewer workspace IDs.'
    }
    $body = ConvertTo-YourBrainSegment ([ordered]@{
        iss = $account.client_email
        sub = $account.client_email
        aud = 'https://identitytoolkit.googleapis.com/google.identity.identitytoolkit.v1.IdentityToolkit'
        iat = $issued.ToUnixTimeSeconds()
        exp = $expires.ToUnixTimeSeconds()
        uid = $id
        claims = $claims
    })
    $inputBytes = [Text.Encoding]::ASCII.GetBytes($header + '.' + $body)
    $algorithm = [Security.Cryptography.HashAlgorithmName]::SHA256
    $padding = [Security.Cryptography.RSASignaturePadding]::Pkcs1
    $signature = $rsa.SignData($inputBytes,$algorithm,$padding)
    if (-not $rsa.VerifyData($inputBytes,$signature,$algorithm,$padding)) {
        throw 'The local signature check failed.'
    }
    $jwt = $header + '.' + $body + '.' + (ConvertTo-YourBrainBase64Url $signature)
    $pairing = 'yb1.' + (ConvertTo-YourBrainSegment @{
        project = $account.project_id
        apiKey = $ApiKey
        token = $jwt
    })
    return [ordered]@{ label = $Label; uid = $id; pairing = $pairing }
}

if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) { throw 'Run on the trusted Windows PC.' }
if (-not (Test-Path -LiteralPath $ServiceAccount -PathType Leaf)) {
    throw 'Select the Firebase service account JSON on the administrator PC.'
}
try {
    $account = Get-Content -LiteralPath $ServiceAccount -Raw -Encoding UTF8 | ConvertFrom-Json
    $valid = $account.type -eq 'service_account' -and
        $account.project_id -cmatch '^[a-z][a-z0-9-]{4,28}[a-z0-9]$' -and
        $account.client_email.EndsWith('@' + $account.project_id + '.iam.gserviceaccount.com') -and
        $account.private_key.StartsWith('-----BEGIN PRIVATE KEY-----')
    if (-not $valid) { throw 'Invalid' }
} catch { throw 'Expected a Firebase service account JSON with a PKCS#8 private key for this project.' }

if (-not $ApiKey) { $ApiKey = Read-Host "Firebase Web API key for $($account.project_id)" }
$ApiKey = $ApiKey.Trim()
if ($ApiKey -cnotmatch '^AIza[A-Za-z0-9_-]{35}$') {
    throw 'Enter the Web API key from the Firebase project settings, beginning with AIza.'
}
$issued = [DateTimeOffset]::UtcNow
$expires = $issued.AddMinutes(55)
$header = ConvertTo-YourBrainSegment @{ alg = 'RS256'; typ = 'JWT' }
$key = $null
$rsa = $null
$der = $null
try {
    $der = [Convert]::FromBase64String(($account.private_key -replace '-----[^-]+-----|\s',''))
    $account.private_key = $null
    $key = [Security.Cryptography.CngKey]::Import($der,[Security.Cryptography.CngKeyBlobFormat]::Pkcs8PrivateBlob)
    $rsa = [Security.Cryptography.RSACng]::new($key)
    if ($rsa.KeySize -lt 2048) { throw 'An RSA key of at least 2048 bits is required.' }
    if ($PSCmdlet.ParameterSetName -eq 'Test') {
        $Group = 'test-' + [Guid]::NewGuid().ToString('N')
        $devices = @(foreach ($number in 1..$TestDevices) { New-YourBrainPairing "Test $number" })
        $fileName = 'test-devices.dpapi'
    } else {
        if ($Group -cnotmatch '^[a-z0-9][a-z0-9_-]{0,39}$' -or $Group.StartsWith('test-')) {
            throw 'Choose a lower-case group name outside the reserved test- prefix.'
        }
        if ([string]::IsNullOrWhiteSpace($Device) -or $Device -match '[\x00-\x1f]') { throw 'Choose a valid device label.' }
        $devices = @((New-YourBrainPairing $Device.Trim()))
        $fileName = $devices[0].uid + '.dpapi'
    }
} finally {
    if ($null -ne $der) { [Array]::Clear($der,0,$der.Length) }
    if ($null -ne $rsa) { $rsa.Dispose() }
    if ($null -ne $key) { $key.Dispose() }
}

$folder = Join-Path $env:LOCALAPPDATA 'YourBrainAdmin'
[void][IO.Directory]::CreateDirectory($folder)
$destination = Join-Path $folder $fileName
$package = [ordered]@{
    project = $account.project_id
    group = $Group
    expires = $expires.ToString('o')
    devices = $devices
}
$json = ConvertTo-Json -InputObject $package -Compress -Depth 6
$secret = ConvertTo-SecureString -String $json -AsPlainText -Force
try {
    $protected = ConvertFrom-SecureString -SecureString $secret
    [IO.File]::WriteAllText($destination,$protected,[Text.Encoding]::ASCII)
} finally { $secret.Dispose() }
Write-Host "Project  $($account.project_id)"
Write-Host "Group    $Group"
foreach ($entry in $devices) { Write-Host "$($entry.label)  $($entry.uid)" }
Write-Host "Pair before $($expires.LocalDateTime.ToString('yyyy-MM-dd HH:mm:ss')) local time."
Write-Host "Windows-protected pairing file  $destination"
if ($Copy) {
    Set-Clipboard -Value $devices[0].pairing
    Write-Host 'Pairing token copied. Paste into Your Brain and clear your clipboard after use.'
}
if ($PassThru) { $destination }
