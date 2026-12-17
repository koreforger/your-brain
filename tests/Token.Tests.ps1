#requires -Version 7
param([switch]$Emulator)
# Synthetic local key only. No Firebase access and no changes to real pairing files.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
function Read-YourBrainTokenPart([string]$Part) {
    $data = $Part.Replace('-','+').Replace('_','/')
    $data += '=' * ((4 - ($data.Length % 4)) % 4)
    return ,([Convert]::FromBase64String($data))
}
function Read-YourBrainTokenObject([string]$Part) {
    [Text.Encoding]::UTF8.GetString((Read-YourBrainTokenPart $Part)) | ConvertFrom-Json
}
$root = Join-Path ([IO.Path]::GetTempPath()) ('yb-token-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$keyFile = Join-Path $root 'fixture.json'
$original = $env:LOCALAPPDATA
$issuer = Join-Path $PSScriptRoot '..\tools\New-YourBrainToken.ps1'
$key = [Security.Cryptography.RSA]::Create(2048)
try {
    $env:LOCALAPPDATA = $root
    $account = @{
        type = 'service_account'
        project_id = 'demo-your-brain'
        client_email = 'test@demo-your-brain.iam.gserviceaccount.com'
        private_key = $key.ExportPkcs8PrivateKeyPem()
    }
    $account | ConvertTo-Json | Set-Content -LiteralPath $keyFile
    $api = 'AIza' + ('q' * 35)
    $uuid = [Guid]::NewGuid().ToString()
    foreach ($shell in @('powershell.exe', (Join-Path $PSHOME 'pwsh.exe'))) {
        foreach ($scenario in @('test','normal','limited')) {
            $options = switch ($scenario) {
                'test' { '-TestDevices','3' }
                'normal' { '-Device','Home PC' }
                'limited' { '-Device','Work laptop','-WorkspaceId',$uuid }
            }
            $output = & $shell -NoProfile -NonInteractive -File $issuer -ServiceAccount $keyFile -ApiKey $api @options
            if ($LASTEXITCODE -ne 0 -or ($output -join '') -match 'yb1\.|PRIVATE KEY|AIza') { throw 'Issuer failed or leaked data.' }
            $path = Join-Path $root 'YourBrainAdmin'
            $files = @(Get-ChildItem -LiteralPath $path -File)
            if ($files.Length -ne 1) { throw 'Unexpected file count.' }
            $text = [IO.File]::ReadAllText($files[0].FullName)
            if ($text -match 'yb1\.|PRIVATE KEY|AIza') { throw 'Unprotected data.' }
            $secure = ConvertTo-SecureString -String $text
            $bundle = ConvertFrom-Json -InputObject ([Net.NetworkCredential]::new('',$secure).Password)
            $expected = if ($scenario -eq 'test') { 3 } else { 1 }
            if ($bundle.devices.Length -ne $expected -or @($bundle.devices.uid | Sort-Object -Unique).Length -ne $expected) { throw 'Invalid device count.' }
            foreach ($entry in $bundle.devices) {
                $package = Read-YourBrainTokenObject $entry.pairing.Substring(4)
                $segments = $package.token.Split('.')
                $body = Read-YourBrainTokenObject $segments[1]
                $bytes = [Text.Encoding]::ASCII.GetBytes($segments[0] + '.' + $segments[1])
                if (-not $key.VerifyData($bytes,(Read-YourBrainTokenPart $segments[2]),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)) { throw 'Bad signature.' }
                if ($body.uid -ne $entry.uid -or $body.claims.yb_group -ne $bundle.group -or $body.exp - $body.iat -ne 3300 -or $package.apiKey -ne $api -or $package.project -ne $account.project_id) { throw 'Invalid claims.' }
                if ($scenario -eq 'limited') {
                    if ($body.claims.yb_all -or $body.claims.yb_spaces[0] -ne $uuid) { throw 'Workspace restrictions lost.' }
                } elseif (-not $body.claims.yb_all) { throw 'Missing permission.' }
                if ($scenario -eq 'test' -and $body.claims.yb_group -notmatch '^test-') { throw 'Missing isolation.' }
            }
            if ($Emulator -and $shell -eq 'powershell.exe' -and $scenario -eq 'test') {
                cargo test --manifest-path (Join-Path $PSScriptRoot '../src-tauri/Cargo.toml') cloud::tests::emulator_signed -- --ignored
                if ($LASTEXITCODE -ne 0) { throw 'Signed-token integration failed.' }
            }
            Remove-Item -LiteralPath $files[0].FullName
            Write-Host "$shell $scenario passed"
        }
    }
} finally {
    $env:LOCALAPPDATA = $original
    $key.Dispose()
    if (Test-Path -LiteralPath $keyFile) { Remove-Item -LiteralPath $keyFile }
    $target = Join-Path $root 'YourBrainAdmin'
    if ((Test-Path -LiteralPath $target) -and -not (Get-ChildItem -LiteralPath $target)) { Remove-Item -LiteralPath $target }
    if (-not (Get-ChildItem -LiteralPath $root)) { Remove-Item -LiteralPath $root }
}
