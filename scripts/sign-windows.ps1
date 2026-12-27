#Requires -Version 5.1
<#
.SYNOPSIS
    Sign Windows executables/installers for Logic Wood Puzzle via Authenticode.

.DESCRIPTION
    Supports two production signing backends plus a local -DryRun mode:
      1. Classic signtool.exe (PFX file, base64 PFX env var, or certificate store thumbprint)
         with RFC 3161 SHA-256 timestamping (DigiCert primary, Sectigo automatic fallback).
      2. Azure Trusted Signing (Invoke-TrustedSigning PowerShell module).
      3. -DryRun verification mode (validates target files, prints SHA-256 digests, checks
         current Authenticode status and available signing tools without modifying binaries).

.EXAMPLE
    pwsh -File scripts/sign-windows.ps1 -Files target/release/logic-wood-puzzle.exe -DryRun

.EXAMPLE
    $env:WINDOWS_PFX_PATH = "C:\certs\codesign.pfx"
    $env:WINDOWS_PFX_PASSWORD = "***"
    pwsh -File scripts/sign-windows.ps1 -Files target/release/logic-wood-puzzle.exe, Logic-Wood-Puzzle-1.0.0-x86_64-setup.exe

.EXAMPLE
    $env:AZURE_TRUSTED_SIGNING_ENDPOINT = "https://eus.codesigning.azure.net/"
    $env:AZURE_TRUSTED_SIGNING_ACCOUNT = "logic-wood-signing"
    $env:AZURE_TRUSTED_SIGNING_CERT_PROFILE = "logic-wood-public-trust"
    pwsh -File scripts/sign-windows.ps1 -Mode trusted-signing -Files target/release/logic-wood-puzzle.exe
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0, ValueFromRemainingArguments = $true)]
    [string[]]$Files,

    [ValidateSet("auto", "signtool", "trusted-signing")]
    [string]$Mode = "auto",

    [string]$TimestampUrl = $(if ($env:WINDOWS_TIMESTAMP_URL) { $env:WINDOWS_TIMESTAMP_URL } else { "http://timestamp.digicert.com" }),

    [string]$FallbackTimestampUrl = "http://timestamp.sectigo.com",

    [string]$PfxPath = $env:WINDOWS_PFX_PATH,

    [string]$PfxPassword = $env:WINDOWS_PFX_PASSWORD,

    [string]$CertThumbprint = $env:WINDOWS_CERT_THUMBPRINT,

    [string]$TrustedSigningEndpoint = $env:AZURE_TRUSTED_SIGNING_ENDPOINT,

    [string]$TrustedSigningAccount = $env:AZURE_TRUSTED_SIGNING_ACCOUNT,

    [string]$TrustedSigningCertProfile = $env:AZURE_TRUSTED_SIGNING_CERT_PROFILE,

    [string]$Description = "Logic Wood Puzzle",

    [string]$DescriptionUrl = "https://github.com/pengxianghao21/logic-wood-puzzle",

    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-SignToolPath {
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }
    $kitRoot = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
    if (Test-Path $kitRoot) {
        $candidate = Get-ChildItem -Path $kitRoot -Filter "signtool.exe" -Recurse -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match "\\x64\\signtool\.exe$" } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($candidate) {
            return $candidate.FullName
        }
    }
    return $null
}

# Validate all target files upfront.
$ResolvedFiles = @()
foreach ($file in $Files) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        throw "Target file not found: $file"
    }
    $ResolvedFiles += (Resolve-Path -LiteralPath $file).Path
}

$HasTrustedSigning = (
    -not [string]::IsNullOrWhiteSpace($TrustedSigningEndpoint) -and
    -not [string]::IsNullOrWhiteSpace($TrustedSigningAccount) -and
    -not [string]::IsNullOrWhiteSpace($TrustedSigningCertProfile)
)
$HasPfxBase64 = -not [string]::IsNullOrWhiteSpace($env:WINDOWS_PFX_BASE64)
$HasSignToolCreds = (
    -not [string]::IsNullOrWhiteSpace($PfxPath) -or
    $HasPfxBase64 -or
    -not [string]::IsNullOrWhiteSpace($CertThumbprint)
)

$SelectedMode = $Mode
if ($SelectedMode -eq "auto") {
    if ($HasTrustedSigning) {
        $SelectedMode = "trusted-signing"
    } elseif ($HasSignToolCreds) {
        $SelectedMode = "signtool"
    } elseif ($DryRun) {
        $SelectedMode = "dry-run"
    } else {
        throw "No Windows signing credentials found. Provide Azure Trusted Signing env vars, WINDOWS_PFX_PATH/WINDOWS_PFX_BASE64, WINDOWS_CERT_THUMBPRINT, or pass -DryRun."
    }
}

if ($DryRun) {
    Write-Host "==> [DRY-RUN] Windows Authenticode verification mode (no binaries modified)"
    Write-Host "    Selected backend: $SelectedMode"
    Write-Host "    Primary RFC 3161: $TimestampUrl (fallback: $FallbackTimestampUrl)"

    $signtool = Resolve-SignToolPath
    Write-Host "    signtool.exe:     $(if ($signtool) { $signtool } else { 'not found in PATH / Windows Kits' })"
    $tsModule = Get-Command Invoke-TrustedSigning -ErrorAction SilentlyContinue
    Write-Host "    TrustedSigning:   $(if ($tsModule) { $tsModule.Source } else { 'not installed' })"

    foreach ($path in $ResolvedFiles) {
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
        $size = (Get-Item -LiteralPath $path).Length
        $sigStatus = "N/A (non-Windows host)"
        if (Get-Command Get-AuthenticodeSignature -ErrorAction SilentlyContinue) {
            $sig = Get-AuthenticodeSignature -LiteralPath $path
            $sigStatus = $sig.Status.ToString()
        }
        Write-Host "    File:   $path"
        Write-Host "    Size:   $size bytes"
        Write-Host "    SHA256: $hash"
        Write-Host "    Status: $sigStatus"
    }

    Write-Host ""
    Write-Host "Release signing checklist:"
    Write-Host "  - Option A (Azure Trusted Signing): set AZURE_TRUSTED_SIGNING_ENDPOINT, AZURE_TRUSTED_SIGNING_ACCOUNT, AZURE_TRUSTED_SIGNING_CERT_PROFILE (+ Azure OIDC/SP auth)"
    Write-Host "  - Option B (Classic EV/OV PFX):     set WINDOWS_PFX_PATH (or WINDOWS_PFX_BASE64) + WINDOWS_PFX_PASSWORD"
    Write-Host "  - Option C (Cert Store Thumbprint): set WINDOWS_CERT_THUMBPRINT"
    Write-Host "  - Verify on Windows: signtool.exe verify /pa /v <file>"
    exit 0
}

$TempPfxPath = $null
try {
    if ($SelectedMode -eq "trusted-signing") {
        if (-not $HasTrustedSigning) {
            throw "Azure Trusted Signing requires AZURE_TRUSTED_SIGNING_ENDPOINT, AZURE_TRUSTED_SIGNING_ACCOUNT, and AZURE_TRUSTED_SIGNING_CERT_PROFILE."
        }
        if (-not (Get-Command Invoke-TrustedSigning -ErrorAction SilentlyContinue)) {
            throw "Invoke-TrustedSigning not found. Install module: Install-Module -Name TrustedSigning -Force -Scope CurrentUser"
        }

        Write-Host "==> Signing $($ResolvedFiles.Count) file(s) with Azure Trusted Signing..."
        $params = @{
            Endpoint               = $TrustedSigningEndpoint
            CodeSigningAccountName = $TrustedSigningAccount
            CertificateProfileName = $TrustedSigningCertProfile
            Files                  = ($ResolvedFiles -join ",")
            FileDigest             = "SHA256"
            TimestampRfc3161       = $TimestampUrl
            TimestampDigest        = "SHA256"
            Description            = $Description
            DescriptionUrl         = $DescriptionUrl
        }
        Invoke-TrustedSigning @params
    } elseif ($SelectedMode -eq "signtool") {
        $signtool = Resolve-SignToolPath
        if (-not $signtool) {
            throw "signtool.exe not found in PATH or Windows 10/11 SDK."
        }

        if ([string]::IsNullOrWhiteSpace($PfxPath) -and $HasPfxBase64) {
            $TempPfxPath = Join-Path ([System.IO.Path]::GetTempPath()) ("logic-wood-sign-" + [System.Guid]::NewGuid().ToString("N") + ".pfx")
            [System.IO.File]::WriteAllBytes($TempPfxPath, [System.Convert]::FromBase64String($env:WINDOWS_PFX_BASE64))
            $PfxPath = $TempPfxPath
        }

        if ([string]::IsNullOrWhiteSpace($PfxPath) -and [string]::IsNullOrWhiteSpace($CertThumbprint)) {
            throw "signtool mode requires WINDOWS_PFX_PATH/WINDOWS_PFX_BASE64 or WINDOWS_CERT_THUMBPRINT."
        }

        $tsaUrls = @($TimestampUrl)
        if (-not [string]::IsNullOrWhiteSpace($FallbackTimestampUrl) -and $FallbackTimestampUrl -ne $TimestampUrl) {
            $tsaUrls += $FallbackTimestampUrl
        }

        foreach ($path in $ResolvedFiles) {
            Write-Host "==> Signing $path via signtool.exe..."
            $signed = $false
            foreach ($tsa in $tsaUrls) {
                $args = @("sign", "/fd", "SHA256", "/tr", $tsa, "/td", "SHA256", "/d", $Description, "/du", $DescriptionUrl)
                if (-not [string]::IsNullOrWhiteSpace($PfxPath)) {
                    $args += @("/f", $PfxPath)
                    if (-not [string]::IsNullOrWhiteSpace($PfxPassword)) {
                        $args += @("/p", $PfxPassword)
                    }
                } else {
                    $args += @("/sha1", $CertThumbprint, "/sm")
                }
                $args += $path

                & $signtool @args
                if ($LASTEXITCODE -eq 0) {
                    $signed = $true
                    break
                }
                Write-Warning "signtool failed with timestamp server $tsa (exit $LASTEXITCODE); trying next server if available..."
            }
            if (-not $signed) {
                throw "signtool.exe failed to sign $path with all timestamp servers."
            }
        }
    } else {
        throw "Unsupported signing mode: $SelectedMode"
    }

    # Verify every signed output
    $signtoolVerify = Resolve-SignToolPath
    foreach ($path in $ResolvedFiles) {
        Write-Host "==> Verifying Authenticode signature: $path"
        if ($signtoolVerify) {
            & $signtoolVerify verify /pa /v $path
            if ($LASTEXITCODE -ne 0) {
                throw "signtool verify failed for $path (exit $LASTEXITCODE)"
            }
        }
        $sig = Get-AuthenticodeSignature -LiteralPath $path
        if ($sig.Status -ne "Valid") {
            throw "Authenticode signature invalid for $path (status=$($sig.Status), message=$($sig.StatusMessage))"
        }
        Write-Host "    Verified Valid: $($sig.SignerCertificate.Subject)"
    }
} finally {
    if ($TempPfxPath -and (Test-Path -LiteralPath $TempPfxPath)) {
        Remove-Item -LiteralPath $TempPfxPath -Force -ErrorAction SilentlyContinue
    }
}
