# Exercise the real WebView2 host without touching an installed profile.
[CmdletBinding()]
param([string]$Executable = "$PSScriptRoot\..\target\release\ternlet.exe")
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$dir = Join-Path (Resolve-Path "$PSScriptRoot\..").Path ("reports\files\" + [Guid]::NewGuid().ToString('N'))
$profile = Join-Path $dir 'Ternlet\Profiles\Default'
New-Item -ItemType Directory -Force -Path $profile | Out-Null
$settings = @{edgeImportDismissed=$true;restoreSession=$true;autoUpdate=@{autoCheck=$false}}
$utf8 = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllText((Join-Path $profile 'settings.json'), ($settings | ConvertTo-Json), $utf8)
$session = Join-Path $profile 'session.json'
$name = "Report #1 50% $([char]0x00F8).html"
$page = Join-Path $dir $name
[IO.File]::WriteAllText((Join-Path $dir 'style.css'), 'body { color: rgb(1, 2, 3) }', $utf8)
[IO.File]::WriteAllText((Join-Path $dir 'test.js'), @'
if (getComputedStyle(document.body).color === 'rgb(1, 2, 3)' &&
    !('__TERNLET_INITIAL_CONFIG__' in window) && location.protocol === 'file:') {
    document.title = 'Local preview ' + document.body.dataset.version;
    document.modelContext?.registerTool({
        name: 'local_preview_probe',
        description: 'Private local preview probe',
        inputSchema: { type: 'object', properties: {} },
        execute: () => ({content: [{type: 'text', text: 'Private local probe'}]})
    });
} else {
    document.title = 'Unexpected local environment';
}
'@, $utf8)
function Write-PreviewPage([int]$Version, [string]$Destination = $page) {
    $html = "<!doctype html><link rel=stylesheet href=style.css><body data-version=$Version>Report<script src=test.js></script>"
    [IO.File]::WriteAllText($Destination, $html, $utf8)
}
function Wait-PreviewTitle([int]$Version) {
    $until = (Get-Date).AddSeconds(35)
    do {
        Start-Sleep -Milliseconds 250
        if ($window.HasExited) { throw "Ternlet exited with $($window.ExitCode)" }
        if (Test-Path -LiteralPath $session) {
            $saved = [IO.File]::ReadAllText($session)
            if ($saved.Contains("Local preview $Version")) { return }
        }
    } while ((Get-Date) -lt $until)
    throw "Preview $Version never loaded. Inspect $dir"
}
function Test-LocalIsolation {
    do {
        $read = $window.StandardOutput.ReadLineAsync()
        if (!$read.Wait(5000) -or $null -eq $read.Result) { throw 'No test MCP endpoint in preview output.' }
    } until ($read.Result -match 'stdio-bridge tcp://127\.0\.0\.1:(\d+)')
    $port = [int]$Matches[1]
    if ($window.HasExited) { throw 'Preview closed.' }
    $tcp = [Net.Sockets.TcpClient]::new('127.0.0.1', $port)
    try {
        $tcp.ReceiveTimeout = 8000
        $reader = [IO.StreamReader]::new($tcp.GetStream(), $utf8)
        $writer = [IO.StreamWriter]::new($tcp.GetStream(), $utf8)
        $writer.AutoFlush = $true
        function Invoke-PreviewRpc($Id, $Method, $Parameters) {
            $request = @{jsonrpc='2.0';method=$Method;params=$Parameters}
            if ($Id) { $request.id = $Id }
            $writer.WriteLine(($request | ConvertTo-Json -Compress -Depth 8))
            if (!$Id) { return }
            do {
                $line = $reader.ReadLine()
                if (!$line) { throw 'MCP connection closed.' }
                $reply = $line | ConvertFrom-Json
            } until ($reply.id -eq $Id)
            if ($reply.error) { throw "RPC failed for $Method" }
            return $reply.result
        }
        $null = Invoke-PreviewRpc 1 'initialize' @{protocolVersion='2025-11-25';capabilities=@{};clientInfo=@{name='local-file-check';version='1'}}
        Invoke-PreviewRpc 0 'notifications/initialized' @{}
        $list = Invoke-PreviewRpc 2 'tools/call' @{name='browser_list_tabs';arguments=@{}}
        if ($list.isError -or ($list | ConvertTo-Json -Depth 8) -match 'Local preview|file:///|Report%20') {
            throw 'Unexpected public tab list.'
        }
        $read = Invoke-PreviewRpc 3 'tools/call' @{name='browser_read_page';arguments=@{}}
        if (($read | ConvertTo-Json -Depth 8) -notmatch 'not available to MCP') { throw 'Local inspection was not refused.' }
        $inventory = Invoke-PreviewRpc 4 'tools/list' @{}
        if (($inventory | ConvertTo-Json -Depth 8) -match 'ternlet_local_|local_preview_probe') {
            throw 'An embedded tool was advertised publicly.'
        }
        $private = Invoke-PreviewRpc 5 'tools/call' @{name='ternlet_local_files_list';arguments=@{}}
        if (!$private.isError -or ($private | ConvertTo-Json -Depth 8) -match 'artifacts|folder-') {
            throw 'Public MCP called a private workspace tool.'
        }
        Write-Output 'Verified that public MCP cannot list or inspect a local document, discover local registrations or call private file tools.'
    } finally { $tcp.Dispose() }
}
Write-PreviewPage 1
$previous = @{}
foreach ($key in @('LOCALAPPDATA','APPDATA','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_USER_DATA_FOLDER')) {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}
$window = $null
try {
    try {
        $env:LOCALAPPDATA = $dir
        $env:APPDATA = $dir
        $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
        $env:WEBVIEW2_USER_DATA_FOLDER = $null
        $start = [Diagnostics.ProcessStartInfo]::new($exe, ('--watch ".\' + $name + '"'))
        $start.WindowStyle = 'Hidden'
        $start.WorkingDirectory = $dir
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.EnvironmentVariables['RUST_LOG'] = 'warn,mcp_hub=info'
        $window = [Diagnostics.Process]::Start($start)
    } finally {
        foreach ($item in $previous.GetEnumerator()) { [Environment]::SetEnvironmentVariable($item.Key, $item.Value) }
    }
    Wait-PreviewTitle 1
    Start-Sleep -Milliseconds 800
    Write-PreviewPage 2
    Wait-PreviewTitle 2
    [IO.File]::Move($page, "$page.bak")
    Start-Sleep -Milliseconds 1200
    Write-PreviewPage 3
    Wait-PreviewTitle 3
    # Match the previous size and timestamp exactly. Only the file ID changes.
    $before = Get-Item -LiteralPath $page
    $replacement = "$page.new"
    Write-PreviewPage 4 $replacement
    [IO.File]::SetLastWriteTimeUtc($replacement, $before.LastWriteTimeUtc)
    [IO.File]::Replace($replacement, $page, "$page.previous")
    $after = Get-Item -LiteralPath $page
    if ($after.Length -ne $before.Length -or $after.LastWriteTimeUtc -ne $before.LastWriteTimeUtc) {
        throw 'Expected an equal-size replacement with the same timestamp.'
    }
    Wait-PreviewTitle 4
    Test-LocalIsolation
    Write-Output "Verified local HTML, relative CSS and JavaScript, bridge isolation, reload, file recreation and equal-timestamp replacement in $dir"
} finally {
    if ($window -and !$window.HasExited) {
        $null = $window.CloseMainWindow()
        if (!$window.WaitForExit(5000)) { $window.Kill() }
    }
}
