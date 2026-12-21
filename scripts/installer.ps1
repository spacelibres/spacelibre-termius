[CmdletBinding()]
param([string]$Compiler='makensis.exe',[switch]$Smoke)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Resolve-Path (Join-Path $PSScriptRoot '..'))
$version=(Get-Content -Raw -LiteralPath 'package.json' | ConvertFrom-Json).version
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe=Get-Item -LiteralPath (Join-Path $target 'release/spacelibre-termius.exe')
if ($exe.VersionInfo.ProductVersion -ne $version) { throw 'Rebuild the release executable first.' }
$gateway=Get-Item -LiteralPath 'web/target/release/spacelibre-gateway.exe'
& "$PSScriptRoot/check-runtime.ps1" -Path @($exe.FullName,$gateway.FullName)
if ((& $gateway.FullName --version) -ne $version) { throw 'Rebuild the gateway with npm run gateway' }
& $Compiler /V2 "/DVERSION=$version" "/DBINPATH=$($exe.FullName)" packaging/windows.nsi
if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }
$setup=Get-Item -LiteralPath "output/spacelibre-ssh-$version-windows-x64-setup.exe"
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
    & "$PSScriptRoot/check-runtime.ps1" -Path @($installed,$web,$uninstaller)
    if ((& $web --version) -ne $version) {throw 'Installed gateway failed to start'}
    # Keep the smoke test away from existing vaults and other app windows.
    $profileDir=New-Item -ItemType Directory -Path (Join-Path $setup.DirectoryName ("test-profile-" + [guid]::NewGuid().ToString("N")))
    $start=[System.Diagnostics.ProcessStartInfo]::new($installed)
    $start.UseShellExecute=$false
    $start.WindowStyle='Hidden'
    $start.WorkingDirectory=$dir
    $start.Environment['LOCALAPPDATA']=$profileDir.FullName
    $start.Environment['SPACELIBRE_DISABLE_UPDATES']='1'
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
Get-FileHash -LiteralPath $setup.FullName
