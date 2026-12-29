[CmdletBinding()]
param([switch]$Pending, [switch]$Release)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Resolve-Path (Join-Path $PSScriptRoot '..'))
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
function Invoke-CheckedStep {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with $LASTEXITCODE" }
}
Invoke-CheckedStep node @('scripts/version.mjs')
$docs = @('scripts/docs.mjs')
if ($Pending) { $docs += '--pending' }
Invoke-CheckedStep node $docs
Invoke-CheckedStep node @('tests/docs.mjs')
$history = @('scripts/history.mjs')
if ($Pending) { $history += '--pending' }
Invoke-CheckedStep node $history
Invoke-CheckedStep git @('diff','--check')
$finished=$false
try {
    Invoke-CheckedStep rustc @('--edition=2024','--test','--out-dir','output','--emit=link=output/retain-test.exe','scripts/retain-build.rs')
    Invoke-CheckedStep './output/retain-test.exe' @()
    Invoke-CheckedStep npm.cmd @('run','build')
    Invoke-CheckedStep npm.cmd @('test')
    Invoke-CheckedStep node @('tests/update-channel.mjs')
    Invoke-CheckedStep cargo @('fmt','--check')
    Invoke-CheckedStep cargo @('clippy','--locked','--all-targets','--','-D','warnings')
    Invoke-CheckedStep cargo @('test','--locked','--','--include-ignored','--skip','published_channel','--skip','release_asset_api_fallback')
    Invoke-CheckedStep cargo @('build','--locked')
    $proc = Start-Process -FilePath (Join-Path $target 'debug/spacelibre-termius.exe') -ArgumentList '--smoke' -WindowStyle Hidden -Wait -PassThru
    if ($proc.ExitCode -ne 0) { throw "WebView2 smoke test failed with $($proc.ExitCode)" }
    Write-Output 'Desktop smoke test passed.'
    if ($Release) {
        Invoke-CheckedStep npm.cmd @('run','gateway:stage')
        Invoke-CheckedStep cargo @('fmt','--manifest-path','web/Cargo.toml','--check')
        Invoke-CheckedStep cargo @('clippy','--manifest-path','web/Cargo.toml','--target-dir','web/target','--release','--locked','--all-targets','--','-D','warnings')
        Invoke-CheckedStep cargo @('clippy','--manifest-path','web/Cargo.toml','--target-dir','web/target','--release','--locked','--lib','--target','wasm32-unknown-unknown','--','-D','warnings')
        Invoke-CheckedStep cargo @('test','--manifest-path','web/Cargo.toml','--target-dir','web/target','--release','--locked')
        Invoke-CheckedStep npm.cmd @('run','test:web')
        Invoke-CheckedStep node @('tests/mobile.mjs')
        Invoke-CheckedStep node @('tests/mobile-https.mjs')
        Invoke-CheckedStep cargo @('build','--locked','--release')
        Invoke-CheckedStep cargo @('test','--locked','--release','--','--include-ignored','--skip','published_channel','--skip','release_asset_api_fallback')
        $exe = Get-Item -LiteralPath (Join-Path $target 'release/spacelibre-termius.exe')
        $version = (Get-Content -Raw -LiteralPath package.json | ConvertFrom-Json).version
        if ($exe.VersionInfo.ProductVersion -ne $version) { throw 'Windows binary version mismatch' }
        & "$PSScriptRoot/check-runtime.ps1" -Path @($exe.FullName,'web/target/release/spacelibre-gateway.exe')
        & "$PSScriptRoot/../tests/windows-signing.ps1" -Unsigned $exe.FullName
        Invoke-CheckedStep node @('scripts/notices.mjs')
        $out = New-Item -ItemType Directory -Path 'output/unsigned' -Force
        $zip = Join-Path $out.FullName "spacelibre-ssh-$version-windows-x64.zip"
        Compress-Archive -LiteralPath @($exe.FullName,'output/manual/README.md','output/manual/CHANGELOG.md','output/manual/features.md','output/manual/web.md','web/target/release/spacelibre-gateway.exe','output/THIRD-PARTY-NOTICES.txt') -DestinationPath $zip -Force
        Get-FileHash -Algorithm SHA256 -LiteralPath $zip
    }
    $finished=$true
} finally {
    $cleanup=@('run','clean:build')
    if ($finished) {
        $mode=if ($Release) { '--verified' } else { '--debug' }
        $cleanup+=@('--',$mode)
    }
    Invoke-CheckedStep npm.cmd $cleanup
}
