# Install the test package the Windows Store test workflow made and check
# Noura in it: alone, after the .msi, and beside it. Every check runs even
# when an earlier one fails, so one run shows everything Windows does
# differently. Meant for a throwaway runner: it trusts the test certificate
# and removes Noura's app data.
#
# Usage: scripts/test-msix.ps1 -Folder <test files> -Logs <folder> [-ExpectSandbox]
param(
    [Parameter(Mandatory)] [string] $Folder,
    [Parameter(Mandatory)] [string] $Logs,
    [switch] $ExpectSandbox
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Run this on a GitHub runner.' }

$results = [System.Collections.Generic.List[object]]::new()
$Folder = (Resolve-Path $Folder).Path
$usual = Join-Path $env:LOCALAPPDATA 'noura\Noura\data'
$scratch = Join-Path $env:RUNNER_TEMP 'store test'
New-Item -ItemType Directory -Force $Logs, $scratch | Out-Null
$arm = $env:PROCESSOR_ARCHITECTURE -eq 'ARM64'
$check = if ($arm) { 'package-check-arm64.exe' } else { 'package-check-x64.exe' }

# Run a program with its output in pipes, as an AI tool does, and throw
# unless it exits with 0 in time.
function Invoke-Program([string] $Program, [string[]] $Arguments, [int] $Seconds = 180) {
    $start = [System.Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [System.Diagnostics.Process]::Start($start)
    $output = $process.StandardOutput.ReadToEndAsync()
    $errors = $process.StandardError.ReadToEndAsync()
    $ended = $process.WaitForExit($Seconds * 1000)
    if (-not $ended) { $process.Kill($true) }
    # A child that outlives the program can hold its pipes open.
    [void] [System.Threading.Tasks.Task]::WaitAll(@($output, $errors), 10000)
    $text = (@($output, $errors) | Where-Object IsCompletedSuccessfully | ForEach-Object Result) -join ''
    Write-Host $text
    $name = "$(Split-Path $Program -Leaf) $Arguments"
    if (-not $ended) { throw "$name still ran after $Seconds seconds." }
    if ($process.ExitCode -ne 0) {
        $last = ($text.Trim() -split '\r?\n' | Select-Object -Last 3) -join ' '
        throw ('{0} exited with {1} (0x{1:X8}). {2}' -f $name, $process.ExitCode, $last)
    }
    $text
}

# With -Informative, a failure shows in the summary and fails nothing.
function Test-Step([string] $Name, [scriptblock] $Action, [switch] $Informative) {
    Write-Host "::group::$Name"
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $failed = $false
    try {
        $detail = [string] (& $Action | Select-Object -Last 1)
        $result = 'passed'
    } catch {
        $detail = $_.Exception.Message
        Write-Host "FAILED: $detail (HRESULT 0x$('{0:X8}' -f $_.Exception.HResult))"
        Write-Host $_.ScriptStackTrace
        $failed = -not $Informative
        $result = if ($Informative) { 'failed (not required)' } else { 'failed' }
    }
    $results.Add([pscustomobject]@{ Check = $Name; Result = $result; Failed = $failed; Detail = $detail })
    Write-Host "$result after $([int] $clock.Elapsed.TotalSeconds) seconds"
    Write-Host '::endgroup::'
}

function Install-TestPackage {
    Add-AppxPackage -Path (Join-Path $Folder 'noura.msix')
    $script:package = Get-AppxPackage -Name 'Noura.StoreTest'
    if (-not $script:package) { throw 'The package is not installed.' }
    $script:aliases = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\$($script:package.PackageFamilyName)"
    $script:private = Join-Path $env:LOCALAPPDATA "Packages\$($script:package.PackageFamilyName)\LocalCache"
    $script:own = Join-Path $script:private 'Noura'
}

function Remove-TestPackage {
    Save-Logs
    # A program Noura left running would keep its files.
    $left = @(Get-CimInstance Win32_Process | Where-Object { "$($_.ExecutablePath)".StartsWith($own) })
    $left | Select-Object ProcessId, ParentProcessId, CommandLine | Format-List | Out-String | Write-Host
    Get-AppxPackage -Name 'Noura.StoreTest' | Remove-AppxPackage
    # Windows reports success before it has deleted the package's folder. On
    # ARM, it can hold an x64 program's files for a while after it exits.
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ((Test-Path $own) -and $clock.Elapsed.TotalSeconds -lt 240) { Start-Sleep -Seconds 1 }
    if (Test-Path $own) {
        Show-Folder $own
        throw "$own is still there."
    }
    Write-Host "The folder went after $([int] $clock.Elapsed.TotalSeconds) seconds."
    if ($left.Count -gt 0) { throw "Noura left $($left.Count) programs running: $($left.ExecutablePath -join ', ')." }
}

function Invoke-Installer([string] $Action, [string] $Log) {
    $file = Join-Path $Folder 'noura.msi'
    $path = Join-Path $Logs $Log
    $done = Start-Process msiexec -ArgumentList $Action, "`"$file`"", '/qn', '/norestart', '/l*v', "`"$path`"" -Wait -PassThru
    Write-Host "msiexec $Action exited with $($done.ExitCode)"
    # 3010 asks for a restart and is a success.
    if ($done.ExitCode -notin 0, 3010) { throw "msiexec $Action exited with $($done.ExitCode)." }
}

function Invoke-Packaged([string[]] $Arguments, [int] $Seconds = 180) {
    Invoke-Program (Join-Path $aliases $check) $Arguments $Seconds
}

function Invoke-Unpackaged([string[]] $Arguments) {
    Invoke-Program (Join-Path $Folder $check) $Arguments
}

# The value of a "name: value" line in a check's output.
function Get-Value([string] $Text, [string] $Name) {
    if ($Text -notmatch "(?m)^$([regex]::Escape($Name)): (.+?)\r?$") { throw "The check named no $Name." }
    $Matches[1]
}

function Assert-Equal([string] $What, $Found, $Expected) {
    Write-Host "${What}: $Found"
    if ($Found -ne $Expected) { throw "${What}: found $Found, expected $Expected." }
}

# A profile that kept its settings and both kinds of secrets.
function Assert-SignedIn([string] $Text, [string] $Id) {
    Assert-Equal 'profile' (Get-Value $Text 'profile') $Id
    foreach ($name in 'settings kept', 'Sync secret found', 'Ai secret found') {
        Assert-Equal $name (Get-Value $Text $name) 'true'
    }
}

function Stop-Noura {
    Get-Process noura -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 1
}

# Start Noura and wait until it has an index for a workspace in $Data.
function Start-Noura([string] $Program, [string] $Data) {
    Get-ChildItem $Data -Recurse -Filter 'index.sqlite*' -ErrorAction SilentlyContinue | Remove-Item -Force
    $process = Start-Process $Program -PassThru
    $deadline = (Get-Date).AddSeconds(90)
    do {
        Start-Sleep -Seconds 1
        $index = Get-ChildItem $Data -Recurse -Filter index.sqlite -ErrorAction SilentlyContinue
    } until ($index -or (Get-Date) -gt $deadline)
    Get-Process noura -ErrorAction SilentlyContinue | Select-Object Id, Path | Out-String | Write-Host
    if (-not $index) {
        Show-Folder $Data
        throw "Noura made no index in $Data. Exited: $($process.HasExited)."
    }
    Write-Host "index: $($index[0].FullName)"
}

function Show-Folder([string] $Path) {
    Write-Host "${Path}:"
    Get-ChildItem $Path -Recurse -Depth 4 -File -ErrorAction SilentlyContinue |
        Select-Object -First 60 | ForEach-Object { Write-Host "  $($_.FullName) $($_.Length)" }
}

# Keep Noura's logs before Windows deletes them with the package.
$script:saves = 0
function Save-Logs {
    $script:saves++
    $places = @(, @('msi', $usual))
    if ($private) { $places += @('store', $own), @('overlay', (Join-Path $private 'Local')) }
    foreach ($place in $places) {
        $found = Get-ChildItem $place[1] -Recurse -File -ErrorAction SilentlyContinue |
            Where-Object { $_.DirectoryName -match '\\logs($|\\)' -or $_.Name -eq 'profile.json' }
        foreach ($file in $found) {
            $to = Join-Path $Logs "$($script:saves)-$($place[0])"
            New-Item -ItemType Directory -Force $to | Out-Null
            Copy-Item $file.FullName $to -ErrorAction SilentlyContinue
        }
    }
}

function Test-Sandbox([string] $Where, [string] $Program = $check, [switch] $Informative) {
    foreach ($part in @(
            @('sandbox-probe', 'Windows offers the sandbox'),
            @('sandbox-write', "an Orb's command writes in its folder"),
            @('sandbox-escape', "an Orb's command can't write outside it"),
            @('sandbox-network', "an Orb's command reaches only the site it may"))) {
        Test-Step "Sandbox${Where}: $($part[1])" -Informative:$Informative {
            $text = Invoke-Program (Join-Path $aliases $Program) @($part[0]) 300
            if ($part[0] -eq 'sandbox-probe') { Get-Value $text 'sandbox' }
        }
    }
}

$system = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$caption = (Get-CimInstance Win32_OperatingSystem).Caption
$version = "$caption $($system.DisplayVersion), build $($system.CurrentBuild).$($system.UBR), $env:PROCESSOR_ARCHITECTURE"
Write-Host $version

if (Test-Path $usual) { Remove-Item -Recurse -Force $usual }
Test-Step 'Windows trusts the test certificate' {
    Import-Certificate -FilePath (Join-Path $Folder 'noura.cer') -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
}

# 1. A computer that never had Noura.
Test-Step 'The package installs' { Install-TestPackage; $package.PackageFullName }
Test-Sandbox '' -Informative:(-not $ExpectSandbox)
if ($arm) {
    # noura.exe is an x64 program, so this is what ARM computers get.
    Test-Sandbox ' under x64 emulation' 'package-check-x64.exe' -Informative
}
Test-Step 'Noura draws its window, starts its plugins and leaves updates to the Store' {
    $report = Invoke-Program (Join-Path $aliases 'noura.exe') @('--smoke')
    if ($report -notmatch 'drew its first window') { throw 'No window.' }
    if ($report -notmatch '(?m)^Collaboration sandbox: runs') { throw 'No collaboration sandbox.' }
    if ($report -notmatch '(?m)^Updates: off') { throw 'The updater is on.' }
}
Test-Step 'Noura opens a workspace in the folder other programs see' {
    $text = Invoke-Packaged @('workspace', (Join-Path $scratch 'fresh'))
    Assert-Equal 'app data' (Get-Value $text 'app data') $own
    if (-not (Test-Path (Join-Path $own 'recent-workspaces.json'))) { throw "Only the package sees $own." }
    Start-Noura (Join-Path $aliases 'noura.exe') $own
    if (-not (Get-Process noura -ErrorAction SilentlyContinue)) { throw 'Noura stopped by itself.' }
}
Stop-Noura
Test-Step 'Noura leaves no app data where only the package sees it' {
    $overlay = Join-Path $private 'Local\noura'
    Show-Folder $overlay
    if (Test-Path $overlay) { throw "$overlay exists." }
}
Test-Step 'Another program starts the MCP server' {
    Invoke-Packaged @('mcp', (Join-Path $aliases 'noura.exe'), (Join-Path $scratch 'fresh')) | Out-Null
}
Test-Step 'Windows deletes the package with its app data' {
    Remove-TestPackage
}

# Noura doesn't start Chrome yet, so only the check program does. Windows on
# ARM keeps chrome.dll, an x64 file, open after Chrome ends, and then can't
# delete it with the package.
Test-Step "An Orb's browser opens a page" {
    Install-TestPackage
    Invoke-Packaged @('browser') 600 | Out-Null
}
Test-Step 'Windows deletes the package after Chrome ran' -Informative:$arm {
    Remove-TestPackage
}

# 2. A computer that has the .msi, then gets the Store copy.
Test-Step 'The .msi installs and Noura runs from it' {
    Invoke-Installer '/i' 'msi-install.log'
    $places = $env:ProgramFiles, ${env:ProgramFiles(x86)}, (Join-Path $env:LOCALAPPDATA 'Programs'), $env:LOCALAPPDATA
    $script:installed = $places | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'Noura\noura.exe' } |
        Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $script:installed) { throw 'noura.exe is in none of the usual folders.' }
    Write-Host "installed: $script:installed"
    $text = Invoke-Unpackaged @('msi', (Join-Path $scratch 'msi'))
    Assert-Equal 'app data' (Get-Value $text 'app data') $usual
    $script:id = Get-Value $text 'profile'
    Start-Noura $script:installed $usual
    Assert-SignedIn (Invoke-Unpackaged @('profile')) $script:id
}
Test-Step 'The package installs beside the .msi' { Install-TestPackage; $package.PackageFullName }
Test-Step 'While the .msi runs, the Store copy brings it forward and stops' {
    if (-not (Get-Process noura -ErrorAction SilentlyContinue)) { throw 'The .msi is not running.' }
    Start-Process (Join-Path $aliases 'noura.exe')
    Start-Sleep -Seconds 20
    $running = @(Get-Process noura)
    $running | Select-Object Id, Path | Out-String | Write-Host
    Assert-Equal 'running copies' $running.Count 1
    Assert-Equal 'running copy' $running[0].Path $installed
    if (Test-Path $own) { throw "The Store copy took the folder while the .msi used it: $own." }
}
Stop-Noura
Test-Step 'The Store copy keeps the settings and sign-in of the .msi' {
    Start-Noura (Join-Path $aliases 'noura.exe') $own
    $text = Invoke-Packaged @('profile')
    Assert-Equal 'app data' (Get-Value $text 'app data') $own
    Assert-SignedIn $text $id
}
Stop-Noura
Test-Step 'The Store copy keeps them at its second launch' {
    Start-Noura (Join-Path $aliases 'noura.exe') $own
    Assert-SignedIn (Invoke-Packaged @('profile')) $id
}
Stop-Noura
Test-Sandbox ' after the .msi' -Informative:(-not $ExpectSandbox)
Test-Step 'The .msi runs beside it as another device, with its settings' {
    Start-Noura (Join-Path $aliases 'noura.exe') $own
    Start-Noura $installed $usual
    $running = @(Get-Process noura)
    Assert-Equal 'running copies' $running.Count 2
    $text = Invoke-Unpackaged @('profile')
    Assert-Equal 'settings kept' (Get-Value $text 'settings kept') 'true'
    $script:second = Get-Value $text 'profile'
    if ($second -eq $id) { throw 'Both copies use one profile.' }
    Assert-Equal 'Sync secret found' (Get-Value $text 'Sync secret found') 'false'
    Assert-SignedIn (Invoke-Packaged @('profile')) $id
}
Stop-Noura
Test-Step 'The .msi still runs once the Store copy is gone' {
    Remove-TestPackage
    Start-Noura $installed $usual
    $found = Get-Value (Invoke-Unpackaged @('profile')) 'profile'
    # Without the check before, there is no profile to compare with.
    if ($second) { Assert-Equal 'profile' $found $second }
}
Stop-Noura
Test-Step 'The Store copy still runs once the .msi is gone' {
    Install-TestPackage
    Start-Noura (Join-Path $aliases 'noura.exe') $own
    Stop-Noura
    $before = Get-Value (Invoke-Packaged @('profile')) 'profile'
    Invoke-Installer '/x' 'msi-remove.log'
    if (Test-Path $installed) { throw "$installed is still there." }
    Write-Host "The .msi's app data stays: $(Test-Path $usual)"
    Start-Noura (Join-Path $aliases 'noura.exe') $own
    $text = Invoke-Packaged @('profile')
    Assert-Equal 'profile' (Get-Value $text 'profile') $before
    Assert-Equal 'settings kept' (Get-Value $text 'settings kept') 'true'
}
Stop-Noura
Save-Logs

foreach ($log in 'Microsoft-Windows-AppXDeploymentServer/Operational', 'Microsoft-Windows-AppModel-Runtime/Admin', 'Application') {
    try {
        Get-WinEvent -LogName $log -MaxEvents 300 | Where-Object { $_.Message -match 'noura|package-check' } |
            Format-List TimeCreated, Id, LevelDisplayName, Message |
            Out-File -Encoding utf8 (Join-Path $Logs "$($log -replace '[/\\]', '-').txt")
    } catch { Write-Host "${log}: $($_.Exception.Message)" }
}

$results | Format-List Check, Result, Detail | Out-String -Width 400 | Write-Host
$results | ConvertTo-Json | Out-File -Encoding utf8 (Join-Path $Logs 'results.json')
$summary = @("### $version", '', '| Check | Result | Detail |', '| --- | --- | --- |')
foreach ($row in $results) {
    $detail = $row.Detail -replace '\r?\n', ' ' -replace '\|', '\|'
    $summary += "| $($row.Check) | $($row.Result) | $detail |"
}
$summary | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY
$failed = @($results | Where-Object Failed)
if ($failed.Count -gt 0) {
    Write-Host "::error::$($failed.Count) checks failed: $($failed.Check -join '; ')"
    exit 1
}
