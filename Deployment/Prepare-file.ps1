param (
    [Parameter(Mandatory = $true)]
    [string]$FilePath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not ('UrCodec' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;

public static class UrCodec
{
    private static char EncodeChar(int value)
    {
        value &= 63;
        return value == 0 ? '`' : (char)(value + 32);
    }

    private static int DecodeChar(char value)
    {
        if (value < 32 || value > 96)
            throw new FormatException("Invalid UUEncoded character.");

        return (value - 32) & 63;
    }

    public static string Reverse(string value)
    {
        char[] chars = value.ToCharArray();
        Array.Reverse(chars);
        return new string(chars);
    }

    public static string Encode(byte[] data, string fileName)
    {
        StringBuilder output = new StringBuilder();

        output.Append("begin 644 ");
        output.AppendLine(fileName);

        for (int offset = 0; offset < data.Length;)
        {
            int length = Math.Min(45, data.Length - offset);

            output.Append(EncodeChar(length));

            for (int i = 0; i < length; i += 3)
            {
                int a = data[offset + i];
                int b = i + 1 < length ? data[offset + i + 1] : 0;
                int c = i + 2 < length ? data[offset + i + 2] : 0;

                output.Append(EncodeChar(a >> 2));
                output.Append(EncodeChar(((a & 3) << 4) | (b >> 4)));
                output.Append(EncodeChar(((b & 15) << 2) | (c >> 6)));
                output.Append(EncodeChar(c & 63));
            }

            output.AppendLine();
            offset += length;
        }

        output.AppendLine("`");
        output.AppendLine("end");

        return output.ToString();
    }

    public static byte[] Decode(string input)
    {
        using (StringReader reader = new StringReader(input))
        using (MemoryStream output = new MemoryStream())
        {
            string header = reader.ReadLine();

            if (header == null || !header.StartsWith("begin "))
                throw new FormatException("Invalid UUEncoded header.");

            string line;

            while ((line = reader.ReadLine()) != null)
            {
                if (line.Length == 0)
                    throw new FormatException("Unexpected empty line.");

                int length = DecodeChar(line[0]);

                if (length == 0)
                {
                    if (line.Length != 1 || reader.ReadLine() != "end")
                        throw new FormatException("Invalid footer.");

                    return output.ToArray();
                }

                int expected = 1 + ((length + 2) / 3) * 4;

                if (length > 45 || line.Length != expected)
                    throw new FormatException("Invalid line length.");

                int remaining = length;

                for (int i = 1; remaining > 0; i += 4)
                {
                    int a = DecodeChar(line[i]);
                    int b = DecodeChar(line[i + 1]);
                    int c = DecodeChar(line[i + 2]);
                    int d = DecodeChar(line[i + 3]);

                    output.WriteByte((byte)((a << 2) | (b >> 4)));
                    remaining--;

                    if (remaining > 0)
                    {
                        output.WriteByte((byte)((b << 4) | (c >> 2)));
                        remaining--;
                    }

                    if (remaining > 0)
                    {
                        output.WriteByte((byte)((c << 6) | d));
                        remaining--;
                    }
                }
            }

            throw new FormatException("Incomplete UUEncoded file.");
        }
    }
}
'@
}

$file = Get-Item -LiteralPath $FilePath

if ($file -isnot [System.IO.FileInfo]) {
    throw 'The specified path is not a file.'
}

$source = $file.FullName
$decode = $source.EndsWith(
    '.ur.txt',
    [StringComparison]::OrdinalIgnoreCase
)

if ($decode) {
    $destination = $source.Substring(0, $source.Length - 7)
}
elseif ($file.Extension -ieq '.txt') {
    throw 'Ordinary TXT files are not supported.'
}
else {
    $destination = "$source.ur.txt"
}

if (Test-Path -LiteralPath $destination) {
    throw "Destination already exists: $destination"
}

$temp = "$destination.$([Guid]::NewGuid()).tmp"
$timer = [System.Diagnostics.Stopwatch]::StartNew()

Write-Host "Source:      $source"
Write-Host "Destination: $destination"
Write-Host "Size:        $($file.Length) bytes"

try {
    if ($decode) {
        Write-Host 'Reading file...'
        $text = [System.IO.File]::ReadAllText($source)

        Write-Host 'Reversing...'
        $text = [UrCodec]::Reverse($text)

        Write-Host 'UUDecoding...'
        $bytes = [UrCodec]::Decode($text)

        Write-Host 'Writing file...'
        [System.IO.File]::WriteAllBytes($temp, $bytes)
    }
    else {
        Write-Host 'Reading file...'
        $bytes = [System.IO.File]::ReadAllBytes($source)

        Write-Host 'UUEncoding...'
        $text = [UrCodec]::Encode($bytes, $file.Name)

        Write-Host 'Reversing...'
        $text = [UrCodec]::Reverse($text)

        Write-Host 'Writing file...'
        [System.IO.File]::WriteAllText(
            $temp,
            $text,
            (New-Object System.Text.UTF8Encoding($false))
        )
    }

    [System.IO.File]::Move($temp, $destination)
    [System.IO.File]::Delete($source)

    $timer.Stop()

    Write-Host "Completed in $($timer.Elapsed.TotalSeconds.ToString('F2')) seconds." `
        -ForegroundColor Green
}
finally {
    if ([System.IO.File]::Exists($temp)) {
        [System.IO.File]::Delete($temp)
    }
}