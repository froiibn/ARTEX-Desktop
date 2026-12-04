param(
    [Parameter(Mandatory=$true)][string]$Binary,
    [Parameter(Mandatory=$true)][string]$OutputDirectory,
    [ValidateSet('auto','software','hardware','opengl')][string[]]$Modes=@('auto','software')
)
$ErrorActionPreference='Stop'
$repoRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$binaryPath=(Resolve-Path -LiteralPath $Binary).Path
$resultRoot=[IO.Path]::GetFullPath($OutputDirectory)
if (-not [IO.Path]::IsPathRooted($OutputDirectory) -or (Test-Path -LiteralPath $resultRoot)) { throw 'Use a new absolute graphics evidence directory' }
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) { throw 'This graphics matrix validates Windows DX12/WARP' }
$binarySha=(Get-FileHash -LiteralPath $binaryPath -Algorithm SHA256).Hash.ToLowerInvariant()
[string[]]$sections=(& python (Join-Path $PSScriptRoot 'native_sections.py') --repo $repoRoot | ConvertFrom-Json)
if ($LASTEXITCODE -ne 0 -or -not $sections.Count) { throw 'Source section inventory unavailable' }
New-Item -ItemType Directory -Path $resultRoot | Out-Null
function Quote-Native([string]$value) {
    $value=[regex]::Replace($value,'(\\*)"',{param($m) $m.Groups[1].Value+$m.Groups[1].Value+'\"'})
    $value=[regex]::Replace($value,'(\\+)$','$1$1')
    return '"'+$value+'"'
}
$cases=@()
foreach ($mode in $Modes) {
    foreach ($scene in @('home','project')) {
        $caseRoot=Join-Path $resultRoot "$mode-$scene"
        New-Item -ItemType Directory -Path $caseRoot | Out-Null
        $profilePath=Join-Path $caseRoot 'profile'
        $capture=Join-Path $caseRoot 'window.png'
        $release=Join-Path $caseRoot 'release.ready'
        $nativeArgs=@('--renderer',$mode,'--profile',$profilePath,'--smoke','--smoke-hold-until',$release,'--screenshot',$capture)
        if ($scene -eq 'project') { $nativeArgs+=@('--workspace',(Join-Path $caseRoot 'project'),'--create','--smoke-project') }
        $argumentText=($nativeArgs | ForEach-Object {Quote-Native $_}) -join ' '
        $child=Start-Process -FilePath $binaryPath -ArgumentList $argumentText -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $caseRoot 'stdout.log') -RedirectStandardError (Join-Path $caseRoot 'stderr.log')
        $null=$child.Handle
        $modules=@()
        # Reuse the existing native GUI verification deadline, not an app limit.
        $deadline=[DateTime]::UtcNow.AddSeconds(110)
        $observed=$false
        try {
            while (-not $child.HasExited -and [DateTime]::UtcNow -lt $deadline) {
                $statusPath=Join-Path $profilePath 'graphics-status.json'
                if (Test-Path -LiteralPath $statusPath) {
                    try { $status=Get-Content -LiteralPath $statusPath -Raw -Encoding UTF8 | ConvertFrom-Json } catch { $status=$null }
                    if ($status.initialized -eq $true -and $status.pid -eq $child.Id) {
                        $modules=@((Get-Process -Id $child.Id -ErrorAction Stop).Modules | ForEach-Object {$_.ModuleName})
                        if ($modules.Count -eq 0) { throw 'No live module evidence' }
                        if ($mode -ne 'opengl' -and 'd3d12.dll' -notin $modules) { throw 'Actual D3D12 library was not loaded' }
                        if ($mode -eq 'software' -and 'd3d10warp.dll' -notin $modules) { throw 'Actual OS WARP library was not loaded' }
                        # DXGI can defer screenshot completion for an occluded
                        # WARP window. Request the fixture's normal Visible/Focus
                        # handoff before capture, instead of extending deadlines
                        # or changing the product's background-rendering policy.
                        $focusArguments=(@('--profile',$profilePath) | ForEach-Object {Quote-Native $_}) -join ' '
                        $focusChild=Start-Process -FilePath $binaryPath -ArgumentList $focusArguments -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $caseRoot 'focus.stdout.log') -RedirectStandardError (Join-Path $caseRoot 'focus.stderr.log')
                        $null=$focusChild.Handle
                        $focusRemaining=[Math]::Max(0,($deadline-[DateTime]::UtcNow).TotalMilliseconds)
                        if (-not $focusChild.WaitForExit([int]$focusRemaining)) { throw "Fixture focus handoff exceeded deadline; PID $($focusChild.Id) retained" }
                        $focusChild.WaitForExit()
                        if ($null -eq $focusChild.ExitCode -or $focusChild.ExitCode -ne 0) { throw 'Fixture focus handoff failed' }
                        $observed=$true
                        [IO.File]::WriteAllText($release,'release')
                        break
                    }
                }
                Start-Sleep -Milliseconds 100
                $child.Refresh()
            }
        } finally {
            if (-not (Test-Path -LiteralPath $release)) { [IO.File]::WriteAllText($release,'release') }
        }
        $remaining=[Math]::Max(0,($deadline-[DateTime]::UtcNow).TotalMilliseconds)
        if (-not $child.WaitForExit([int]$remaining)) { throw "Graphics case exceeded deadline; PID $($child.Id) retained for inspection" }
        $child.WaitForExit()
        if ($null -eq $child.ExitCode -or $child.ExitCode -ne 0 -or -not $observed) { throw "Graphics case failed: $mode/$scene; inspect isolated logs" }
        $smokePath=Join-Path $profilePath 'native-window-smoke.json'
        $smoke=Get-Content -LiteralPath $smokePath -Raw -Encoding UTF8 | ConvertFrom-Json
        if (-not $smoke.orderly_shutdown -or -not $smoke.screenshot_received -or $smoke.error -or -not (Test-Path -LiteralPath $capture)) { throw 'Actual rendering/normal shutdown unverified' }
        if ($smoke.received_launch_requests.Count -lt 1) { throw 'Native window did not consume its fixture focus handoff' }
        & python (Join-Path $PSScriptRoot 'native_graphics.py') --smoke-report $smokePath --mode $mode
        if ($LASTEXITCODE -ne 0) { throw 'Renderer evidence rejected' }
        if ($scene -eq 'project') {
            if (($smoke.rendered_sections -join [char]31) -cne ($sections -join [char]31) -or -not $smoke.rendered_scope) { throw 'Native project screen inventory/scope incomplete' }
        } elseif ($smoke.rendered_sections.Count -ne 0 -or $smoke.rendered_scope) { throw 'Home unexpectedly opened a project' }
        $cases+=@{mode=$mode;scene=$scene;exit_code=$child.ExitCode;graphics=$smoke.graphics;scope=$smoke.rendered_scope;rendered_sections=$smoke.rendered_sections;capture=$capture;capture_sha256=(Get-FileHash -LiteralPath $capture -Algorithm SHA256).Hash.ToLowerInvariant();modules=$modules;orderly_shutdown=$true}
        Write-Output "Graphics PASS: $mode/$scene"
    }
}
if ((Get-FileHash -LiteralPath $binaryPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $binarySha) { throw 'Binary changed during graphics verification' }
@{passed=$true;binary=$binaryPath;binary_sha256=$binarySha;completed_utc=[DateTime]::UtcNow.ToString('o');platform='Windows';physical_vm_qualification=$false;cases=$cases} | ConvertTo-Json -Depth 14 | Set-Content -LiteralPath (Join-Path $resultRoot 'graphics-verification.json') -Encoding UTF8
