# Interactive Windows preview. The source build and the user's profiles are never edited.
[CmdletBinding()]
param([string]$Executable = "$PSScriptRoot\..\..\target\debug\ternlet.exe")
$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $Executable).Path
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot\..\..").Path
$directory = Join-Path $repo ("target\help-preview\" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $directory -Force | Out-Null
$exe = Join-Path $directory 'ternlet.exe'
Copy-Item -LiteralPath $source -Destination $exe
$fixture = Start-Process -FilePath (Get-Command node.exe).Source -WindowStyle Hidden -WorkingDirectory $PSScriptRoot -ArgumentList @('ask-provider.mjs', ('"' + $directory + '"'), '--profile') -PassThru
try {
    $path = Join-Path $directory 'ready.json'
    $deadline = (Get-Date).AddSeconds(10)
    while (!(Test-Path -LiteralPath $path -PathType Leaf)) {
        if ($fixture.HasExited -or (Get-Date) -gt $deadline) { throw 'Local provider failed to start.' }
        Start-Sleep -Milliseconds 100
    }
    $ready = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    if ($ready.control -notmatch '^http://127\.0\.0\.1:\d+$') { throw 'Expected a local provider.' }
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = $exe
    $info.WorkingDirectory = $directory
    $info.UseShellExecute = $false
    $info.EnvironmentVariables['LOCALAPPDATA'] = $directory
    $info.EnvironmentVariables['APPDATA'] = $directory
    $info.EnvironmentVariables['RUST_LOG'] = 'warn'
    $info.EnvironmentVariables['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    foreach ($key in 'WEBVIEW2_USER_DATA_FOLDER', 'WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER', 'WEBVIEW2_BROWSER_EXECUTABLE_FOLDER', 'OPENAI_API_KEY', 'GEMINI_API_KEY', 'ANTHROPIC_API_KEY') {
        $info.EnvironmentVariables.Remove($key)
    }
    $preview = [Diagnostics.Process]::Start($info)
    Write-Output "Ask Ternlet local preview (PID $($preview.Id))"
    Write-Output "Profile in $directory"
    Write-Output "Fixture counters at $($ready.control)/state"
    Write-Output 'Ask about permissions, then try "fixture fail" and "fixture wait". Stop the latter and ask again.'
    $preview.WaitForExit()
    Invoke-RestMethod -Uri "$($ready.control)/state" -TimeoutSec 3
    if ($preview.ExitCode) { throw "Ternlet exited with code $($preview.ExitCode)." }
} finally {
    if (!$fixture.HasExited) { $fixture.Kill() }
}
