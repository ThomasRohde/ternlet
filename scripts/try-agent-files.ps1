# Run the development build with a disposable Ternlet profile.
[CmdletBinding()]
param([string]$Executable = "$PSScriptRoot\..\target\debug\ternlet.exe")
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) {
    throw 'Build Ternlet first with cargo build --locked -p ternlet.'
}
$source = (Resolve-Path -LiteralPath $Executable).Path
$base = (Resolve-Path -LiteralPath "$PSScriptRoot\..").Path
$dir = Join-Path $base ("target\agent-preview\" + [Guid]::NewGuid().ToString('N'))
$profile = Join-Path $dir 'Ternlet\Profiles\Default'
New-Item -ItemType Directory -Path $profile -Force | Out-Null
$settings = @{ edgeImportDismissed = $true; restoreSession = $true; autoUpdate = @{ autoCheck = $false } }
[IO.File]::WriteAllText((Join-Path $profile 'settings.json'), ($settings | ConvertTo-Json), [Text.UTF8Encoding]::new($false))
$copy = Join-Path $dir 'ternlet.exe'
Copy-Item -LiteralPath $source -Destination $copy
$info = [Diagnostics.ProcessStartInfo]::new()
$info.FileName = $copy
$info.UseShellExecute = $false
$info.WorkingDirectory = $dir
$info.EnvironmentVariables['LOCALAPPDATA'] = $dir
$info.EnvironmentVariables['APPDATA'] = $dir
$info.EnvironmentVariables['RUST_LOG'] = 'warn'
foreach ($key in 'WEBVIEW2_USER_DATA_FOLDER', 'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS', 'WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER') {
    $info.EnvironmentVariables.Remove($key)
}
$preview = [Diagnostics.Process]::Start($info)
Write-Output "Ternlet development preview (PID $($preview.Id))"
Write-Output "Profile and generated files are in $profile"
Write-Output 'Use Save as to keep deliverables outside target. External agents use their own accounts and permissions.'
