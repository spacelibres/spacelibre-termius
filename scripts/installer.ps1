[CmdletBinding()]
param([string]$Compiler='makensis.exe',[switch]$Smoke)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Resolve-Path (Join-Path $PSScriptRoot '..'))
$version=(Get-Content -Raw -LiteralPath 'package.json' | ConvertFrom-Json).version
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe=Get-Item -LiteralPath (Join-Path $target 'release/spacelibre-termius.exe')
if ($exe.VersionInfo.ProductVersion -ne $version) { throw 'Rebuild the release executable first.' }
$gateway=Get-Item -LiteralPath 'web/target/release/spacelibre-gateway.exe'
if ((& $gateway.FullName --version) -ne $version) { throw 'Rebuild the gateway with npm run gateway' }
& $Compiler /V2 "/DVERSION=$version" "/DBINPATH=$($exe.FullName)" packaging/windows.nsi
if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }
$setup=Get-Item -LiteralPath "output/spacelibre-ssh-$version-windows-x64-setup.exe"
if ($Smoke) {
    $dir=Join-Path $setup.DirectoryName ("installer-test-" + [guid]::NewGuid().ToString("N"))
    $process=Start-Process -FilePath $setup.FullName -WindowStyle Hidden -ArgumentList "/S /ISOLATED /D=$dir" -Wait -PassThru
    if($process.ExitCode -ne 0){throw 'Silent installer failed'}
    $installed=Join-Path $dir $exe.Name
    if ((Get-FileHash -LiteralPath $installed).Hash -ne (Get-FileHash -LiteralPath $exe.FullName).Hash) {throw 'Incorrect installer payload'}
    $web=Join-Path $dir $gateway.Name
    if ((Get-FileHash -LiteralPath $web).Hash -ne (Get-FileHash -LiteralPath $gateway.FullName).Hash) {throw 'Incorrect gateway payload'}
    $uninstaller=Join-Path $dir 'Uninstall.exe'
    $process=Start-Process -FilePath $uninstaller -WindowStyle Hidden -ArgumentList '/S' -Wait -PassThru
    if($process.ExitCode -ne 0 -or (Test-Path -LiteralPath $installed) -or (Test-Path -LiteralPath $web)){throw 'Uninstall failed'}
    Write-Output 'Isolated setup and uninstall passed.'
}
Get-FileHash -LiteralPath $setup.FullName
