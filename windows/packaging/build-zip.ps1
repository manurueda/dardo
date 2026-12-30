<#
.SYNOPSIS
  Build Dardo-for-Windows.zip: dardo.exe with the files for its voice, and how to start it.

.DESCRIPTION
  1. build-program.ps1 builds the program.
  2. It goes into out\Dardo-for-Windows.zip.
  3. That is unpacked and started as somebody new would do it, in a folder with
     a space and an accent in its name and without any settings. And once more
     dardo.exe alone, which somebody may have copied: it only cannot hear.

  It builds a file. It does not sign, upload or publish anything.

.EXAMPLE
  pwsh windows/packaging/build-zip.ps1
#>
$ErrorActionPreference = "Stop"
# What a program said is shown before its exit code ends this.
$PSNativeCommandUseErrorActionPreference = $false
Set-StrictMode -Version Latest

$Root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..\..")).Path
$Out = Join-Path $PSScriptRoot "out"
$Folder = Join-Path $Out "zip"
$Zip = Join-Path $Out "Dardo-for-Windows.zip"

Write-Host "1/3 the program"
if (Test-Path -LiteralPath $Folder) { Remove-Item -LiteralPath $Folder -Recurse -Force }
New-Item -ItemType Directory -Force -Path $Folder | Out-Null
& (Join-Path $PSScriptRoot "build-program.ps1") -To (Join-Path $Folder "dardo.exe")

Write-Host "2/3 the ZIP"
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "how-to-start.txt") -Destination (Join-Path $Folder "How to start.txt")
Copy-Item -LiteralPath (Join-Path $Root "LICENSE") -Destination (Join-Path $Folder "LICENSE.txt")
# What others ask to go with their work in it.
cargo run --quiet --locked --manifest-path (Join-Path $Root "Cargo.toml") -p dardo-notices -- `
  (Join-Path $Folder "THIRD-PARTY-NOTICES.txt") -p dardo-windows --features speech-beside
if ($LASTEXITCODE -ne 0) { throw "nothing says whose work is in it" }
Compress-Archive -Path (Join-Path $Folder "*") -DestinationPath $Zip -Force

Write-Host "3/3 a start of what is in it"
$New = Join-Path ([IO.Path]::GetTempPath()) "Dardo of Jos$([char]0xE9) $PID"
$PreviousUser = $env:USERPROFILE
try {
  Expand-Archive -LiteralPath $Zip -DestinationPath $New
  Get-ChildItem -LiteralPath $New | ForEach-Object { Write-Host "$($_.Length) $($_.Name)" }
  $Alone = Join-Path $New "alone"
  New-Item -ItemType Directory -Path $Alone | Out-Null
  Copy-Item -LiteralPath (Join-Path $New "dardo.exe") -Destination $Alone
  $env:USERPROFILE = $New
  $Types = "--fake --yes --provider fake:demo --decider local --text hello" -split " "
  foreach ($Start in @(
      @{ In = $New; With = @("--version"); Says = "dardo " },
      @{ In = $New; With = @("doctor"); Says = "Brain: part of this program" },
      # It opens the files for the voice first, and then it looks for the model.
      @{ In = $New; With = @("doctor"); Says = "cohere:transcribe-2-nano, comes when Dardo starts" },
      @{ In = $New; With = $Types; Says = "dry run finished" },
      @{ In = $Alone; With = @("doctor"); Says = "The files for the voice are not beside dardo.exe." },
      @{ In = $Alone; With = $Types; Says = "dry run finished" }
    )) {
    $With = $Start.With
    $Said = & (Join-Path $Start.In "dardo.exe") @With 2>&1 | Out-String
    Write-Host "> $($Start.In)\dardo $With`n$Said"
    if ($LASTEXITCODE -ne 0) { throw "it ended with $LASTEXITCODE" }
    if (-not $Said.Contains($Start.Says)) { throw "it does not say '$($Start.Says)'" }
  }
} finally {
  $env:USERPROFILE = $PreviousUser
  Remove-Item -LiteralPath $New -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "built $Zip"
Write-Host "sha256 $((Get-FileHash -Algorithm SHA256 -LiteralPath $Zip).Hash)"
