[CmdletBinding()]
param([string]$Compiler='makensis.exe',[switch]$Smoke,[switch]$Sign)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Resolve-Path (Join-Path $PSScriptRoot '..'))
$signer=Join-Path $PSScriptRoot 'windows-sign.ps1'
if ($Sign) {
    & $signer -Mode Check
    $Smoke=$true
}
$version=(Get-Content -Raw -LiteralPath 'package.json' | ConvertFrom-Json).version
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe=Get-Item -LiteralPath (Join-Path $target 'release/spacelibre-termius.exe')
if ($exe.VersionInfo.ProductVersion -ne $version) { throw 'Rebuild the release executable first.' }
$gateway=Get-Item -LiteralPath 'web/target/release/spacelibre-gateway.exe'
& "$PSScriptRoot/check-runtime.ps1" -Path @($exe.FullName,$gateway.FullName)
& $gateway.FullName --update-probe $version
if ($LASTEXITCODE -ne 0) { throw 'Rebuild the gateway with npm run gateway' }
node scripts/docs.mjs --package
if ($LASTEXITCODE -ne 0) { throw 'Failed to prepare the bundled guides' }
# Build a standalone uninstaller first, including on NSIS 3.04. Only sign copies.
$stage=New-Item -ItemType Directory -Path ("output/windows-stage-"+[guid]::NewGuid().ToString('N'))
$generator=Join-Path $stage.FullName 'make-uninstaller.exe'
& $Compiler /V2 "/DVERSION=$version" "/DOUTPATH=$generator" /DEXPORT_UNINSTALLER packaging/windows.nsi
if ($LASTEXITCODE -ne 0) { throw 'Uninstaller build failed' }
$generate=Start-Process -FilePath $generator -WindowStyle Hidden -ArgumentList '/S' -Wait -PassThru
$uninstallPath=Join-Path $stage.FullName 'Uninstall.exe'
if ($generate.ExitCode -ne 0 -or !(Test-Path -LiteralPath $uninstallPath)) { throw 'Missing uninstaller' }
$exe=Copy-Item -LiteralPath $exe.FullName -Destination $stage.FullName -PassThru
$gateway=Copy-Item -LiteralPath $gateway.FullName -Destination $stage.FullName -PassThru
if ($Sign) {
    & $signer -Mode Sign -Path @($exe.FullName,$gateway.FullName,$uninstallPath)
}
$prefix="spacelibre-ssh-$version-windows-x64"
$setupPath=Join-Path $stage.FullName "$prefix-setup.exe"
& $Compiler /V2 "/DVERSION=$version" "/DOUTPATH=$setupPath" "/DBINPATH=$($exe.FullName)" "/DGATEWAYPATH=$($gateway.FullName)" "/DUNINSTPATH=$uninstallPath" packaging/windows.nsi
if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }
if ($Sign) { & $signer -Mode Sign -Path $setupPath }
$setup=Get-Item -LiteralPath $setupPath
& "$PSScriptRoot/check-runtime.ps1" -Path $setup.FullName
if ($Smoke) {
    $dir=Join-Path $setup.DirectoryName ("installer-test-" + [guid]::NewGuid().ToString("N"))
    $process=Start-Process -FilePath $setup.FullName -WindowStyle Hidden -ArgumentList "/S /ISOLATED /D=$dir" -Wait -PassThru
    if($process.ExitCode -ne 0){throw 'Silent installer failed'}
    $installed=Join-Path $dir $exe.Name
    if ((Get-FileHash -LiteralPath $installed).Hash -ne (Get-FileHash -LiteralPath $exe.FullName).Hash) {throw 'Incorrect installer payload'}
    $web=Join-Path $dir $gateway.Name
    if ((Get-FileHash -LiteralPath $web).Hash -ne (Get-FileHash -LiteralPath $gateway.FullName).Hash) {throw 'Incorrect gateway payload'}
    $uninstaller=Join-Path $dir 'Uninstall.exe'
    if ((Get-FileHash -LiteralPath $uninstaller).Hash -ne (Get-FileHash -LiteralPath $uninstallPath).Hash) {throw 'Incorrect uninstaller payload'}
    if ($Sign) { & $signer -Mode Verify -Path @($installed,$web,$uninstaller) }
    & "$PSScriptRoot/check-runtime.ps1" -Path @($installed,$web,$uninstaller)
    & $web --update-probe $version
    if ($LASTEXITCODE -ne 0) {throw 'Installed gateway failed to start'}
    # Keep the smoke test away from existing vaults and other app windows.
    $profileDir=New-Item -ItemType Directory -Path (Join-Path $setup.DirectoryName ("test-profile-" + [guid]::NewGuid().ToString("N")))
    $start=[System.Diagnostics.ProcessStartInfo]::new($installed)
    $start.UseShellExecute=$false
    $start.WindowStyle='Hidden'
    $start.WorkingDirectory=$dir
    $start.Environment['LOCALAPPDATA']=$profileDir.FullName
    $start.Environment['SPACELIBRE_DISABLE_UPDATES']='1'
    $start.Environment['SPACELIBRE_EXIT_ON_CLOSE']='1'
    $desktop=[System.Diagnostics.Process]::Start($start)
    try {
        $profile=Join-Path $profileDir.FullName 'spacelibre/terminal'
        $limit=[System.Diagnostics.Stopwatch]::StartNew()
        do {
            if ($desktop.WaitForExit(350)) {throw "Desktop exited during startup ($($desktop.ExitCode))"}
            $locked=Test-Path -LiteralPath "$profile/window.lock"
            $browser=Get-CimInstance Win32_Process -Filter "ParentProcessId=$($desktop.Id) AND Name='msedgewebview2.exe'"
            if ($locked -and $browser) {break}
            if ($limit.Elapsed.TotalSeconds -ge 45) {
                throw "Desktop startup timed out. Isolated lock=$locked. Check the WebView2 Runtime on this computer."
            }
        } while ($true)
        if (!$desktop.WaitForInputIdle(10000) -or $desktop.WaitForExit(1000)) {throw 'Installed desktop failed to become responsive'}
        Write-Output 'Installed desktop, WebView2 and gateway started successfully.'
    } finally {
        if (!$desktop.HasExited) {
            if (!$desktop.CloseMainWindow() -or !$desktop.WaitForExit(5000)) { $desktop.Kill(); $desktop.WaitForExit() }
        }
        $desktop.Dispose()
        # The WebView2 child processes can briefly retain files after the window closes.
        $testPath=(Resolve-Path -LiteralPath $profileDir.FullName).Path
        if ((Split-Path -Parent $testPath) -ne $setup.DirectoryName -or (Split-Path -Leaf $testPath) -notmatch '^test-profile-[a-f0-9]{32}$') {
            throw 'Unexpected installer test profile path'
        }
        for ($attempt=0; $attempt -lt 10; $attempt++) {
            try {
                Remove-Item -LiteralPath $testPath -Recurse -Force -ErrorAction Stop
                break
            } catch {
                if ($attempt -eq 9) { Write-Warning "Could not remove test profile $testPath" }
                Start-Sleep -Milliseconds 300
            }
        }
    }
    $process=Start-Process -FilePath $uninstaller -WindowStyle Hidden -ArgumentList '/S' -Wait -PassThru
    if($process.ExitCode -ne 0 -or (Test-Path -LiteralPath $installed) -or (Test-Path -LiteralPath $web)){throw 'Uninstall failed'}
    Write-Output 'Isolated setup and uninstall passed.'
}
$destination=if ($Sign) { 'output' } else { 'output/unsigned' }
$out=New-Item -ItemType Directory -Path $destination -Force
if ($Sign) {
    $enable=Copy-Item -LiteralPath $exe.FullName -Destination (Join-Path $stage.FullName "$prefix-enable-updates.exe") -PassThru
    & $signer -Mode Verify -Path $enable.FullName
    $zip=Join-Path $stage.FullName "$prefix.zip"
    Compress-Archive -LiteralPath @($exe.FullName,'output/manual/README.md','output/manual/CHANGELOG.md','output/manual/features.md','output/manual/web.md',$gateway.FullName,'output/THIRD-PARTY-NOTICES.txt') -DestinationPath $zip
    Copy-Item -LiteralPath $enable.FullName,$zip -Destination $out.FullName -Force
}
$published=Copy-Item -LiteralPath $setup.FullName -Destination $out.FullName -Force -PassThru
Get-FileHash -LiteralPath $published.FullName
if ($stage.Parent.FullName -eq (Resolve-Path -LiteralPath 'output').Path -and $stage.Name -match '^windows-stage-[a-f0-9]{32}$') {
    Remove-Item -LiteralPath $stage.FullName -Recurse -Force
}
