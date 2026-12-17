param (
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$FilePath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$ChunkSize = 5MB
$BufferSize = 64KB

function Split-File {
    param (
        [string]$Path,
        [int]$ChunkSize
    )

    $createdParts = New-Object 'System.Collections.Generic.List[string]'
    $buffer = New-Object byte[] $BufferSize
    $partNumber = 1

    Write-Host "Splitting: $Path" -ForegroundColor Cyan

    try {
        $inputStream = [System.IO.File]::OpenRead($Path)

        try {
            do {
                $partPath = "$Path.$partNumber"

                $outputStream = [System.IO.File]::Open(
                    $partPath,
                    [System.IO.FileMode]::CreateNew
                )

                $createdParts.Add($partPath)

                try {
                    $remaining = $ChunkSize

                    while ($remaining -gt 0) {
                        $bytesToRead = [Math]::Min(
                            $buffer.Length,
                            $remaining
                        )

                        $bytesRead = $inputStream.Read(
                            $buffer, 0, $bytesToRead
                        )

                        if ($bytesRead -eq 0) {
                            break
                        }

                        $outputStream.Write(
                            $buffer, 0, $bytesRead
                        )

                        $remaining -= $bytesRead
                    }
                }
                finally {
                    $outputStream.Dispose()
                }

                Write-Host "Created: $partPath"
                $partNumber++

            } while ($inputStream.Position -lt $inputStream.Length)
        }
        finally {
            $inputStream.Dispose()
        }
    }
    catch {
        foreach ($part in $createdParts) {
            [System.IO.File]::Delete($part)
        }

        throw
    }

    [System.IO.File]::Delete($Path)

    Write-Host "Split into $($createdParts.Count) parts." `
        -ForegroundColor Green
}

function Join-File {
    param (
        [string]$Path,
        [array]$Parts
    )

    $tempPath = "$Path.$([Guid]::NewGuid()).tmp"

    Write-Host "Reconstructing: $Path" -ForegroundColor Cyan

    try {
        $outputStream = [System.IO.File]::Open(
            $tempPath,
            [System.IO.FileMode]::CreateNew
        )

        try {
            foreach ($part in $Parts) {
                Write-Host "Reading: $($part.Path)"

                $inputStream = [System.IO.File]::OpenRead(
                    $part.Path
                )

                try {
                    $inputStream.CopyTo(
                        $outputStream,
                        $BufferSize
                    )
                }
                finally {
                    $inputStream.Dispose()
                }
            }
        }
        finally {
            $outputStream.Dispose()
        }

        [System.IO.File]::Move($tempPath, $Path)

        foreach ($part in $Parts) {
            [System.IO.File]::Delete($part.Path)
        }

        Write-Host "Successfully reconstructed file." `
            -ForegroundColor Green
    }
    finally {
        if ([System.IO.File]::Exists($tempPath)) {
            [System.IO.File]::Delete($tempPath)
        }
    }
}

function Get-FileParts {
    param ([string]$Path)

    $directory = [System.IO.Path]::GetDirectoryName($Path)
    $fileName = [System.IO.Path]::GetFileName($Path)
    $pattern = '^' + [regex]::Escape($fileName) + '\.([1-9]\d*)$'

    $parts = @(
        Get-ChildItem -LiteralPath $directory -File -Force |
            ForEach-Object {
                if ($_.Name -match $pattern) {
                    [PSCustomObject]@{
                        Number = [long]$Matches[1]
                        Path   = $_.FullName
                        Size   = $_.Length
                    }
                }
            } |
            Sort-Object -Property Number
    )

    return $parts
}

# Main execution

$FilePath = $ExecutionContext.SessionState.Path.
    GetUnresolvedProviderPathFromPSPath($FilePath)

$timer = [System.Diagnostics.Stopwatch]::StartNew()

$parts = @(Get-FileParts -Path $FilePath)

if ([System.IO.File]::Exists($FilePath)) {

    if ($parts.Count -gt 0) {
        throw 'Numbered parts already exist. Cannot safely split file.'
    }

    Split-File -Path $FilePath -ChunkSize $ChunkSize
}
elseif ([System.IO.File]::Exists("$FilePath.1")) {

    # Validate sequence and part sizes before reconstructing.

    for ($i = 0; $i -lt $parts.Count; $i++) {
        $expectedNumber = $i + 1

        if ($parts[$i].Number -ne $expectedNumber) {
            throw "Missing file part: $FilePath.$expectedNumber"
        }

        if ($parts[$i].Size -gt $ChunkSize) {
            throw "Invalid part size: $($parts[$i].Path)"
        }

        if ($i -lt ($parts.Count - 1)) {
            if ($parts[$i].Size -ne $ChunkSize) {
                throw "Incomplete file part: $($parts[$i].Path)"
            }
        }
    }

    Join-File -Path $FilePath -Parts $parts
}
else {
    throw "Neither the original file nor its first part exists: $FilePath"
}

$timer.Stop()

Write-Host "Completed in $($timer.Elapsed.TotalSeconds.ToString('F2')) seconds." `
    -ForegroundColor Green