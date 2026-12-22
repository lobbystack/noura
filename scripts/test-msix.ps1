# Install the test package the Windows Store test workflow made and check
# Noura in it. Every check runs even when an earlier one fails, so one run
# shows everything Windows does differently. Meant for a throwaway runner:
# it trusts the test certificate and removes Noura's app data.
#
# Usage: scripts/test-msix.ps1 -Folder <folder with noura.msix> [-ExpectSandbox]
param(
    [Parameter(Mandatory)] [string] $Folder,
    [switch] $ExpectSandbox
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Run this on a GitHub runner.' }

$results = [System.Collections.Generic.List[object]]::new()
$msix = (Resolve-Path (Join-Path $Folder 'noura.msix')).Path
$usual = Join-Path $env:LOCALAPPDATA 'noura\Noura\data'
$workspace = Join-Path $env:RUNNER_TEMP 'Store test workspace'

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
    if (-not $process.WaitForExit($Seconds * 1000)) {
        $process.Kill($true)
        throw "$(Split-Path $Program -Leaf) $Arguments still ran after $Seconds seconds."
    }
    $text = "$($output.Result)$($errors.Result)"
    Write-Host $text
    if ($process.ExitCode -ne 0) {
        throw "$(Split-Path $Program -Leaf) $Arguments exited with $($process.ExitCode)."
    }
    $text
}

# With -Informative, a failure shows in the summary and fails nothing.
function Test-Step([string] $Name, [scriptblock] $Action, [switch] $Informative) {
    Write-Host "::group::$Name"
    try {
        & $Action | Out-Null
        $results.Add([pscustomobject]@{ Check = $Name; Result = 'passed'; Failed = $false; Detail = '' })
    } catch {
        $detail = $_.Exception.Message
        Write-Host $detail
        $result = if ($Informative) { 'failed (not required)' } else { 'failed' }
        $results.Add([pscustomobject]@{ Check = $Name; Result = $result; Failed = -not $Informative; Detail = $detail })
    }
    Write-Host '::endgroup::'
}

function Install-TestPackage {
    Add-AppxPackage -Path $msix
    $script:package = Get-AppxPackage -Name 'Noura.StoreTest'
    if (-not $script:package) { throw 'The package is not installed.' }
    $script:aliases = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\$($script:package.PackageFamilyName)"
}

function Get-AppData([string] $Text) {
    if ($Text -notmatch '(?m)^app data: (.+?)\r?$') { throw 'The check named no app data folder.' }
    $Matches[1]
}

$system = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Write-Host "$($system.ProductName) $($system.DisplayVersion), build $($system.CurrentBuild).$($system.UBR), $env:PROCESSOR_ARCHITECTURE"

$arm = $env:PROCESSOR_ARCHITECTURE -eq 'ARM64'
$check = if ($arm) { 'package-check-arm64.exe' } else { 'package-check-x64.exe' }
if (Test-Path $usual) { Remove-Item -Recurse -Force $usual }
Import-Certificate -FilePath (Join-Path $Folder 'noura.cer') -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null

Test-Step 'Save a secret outside the package, as the .msi does' {
    Invoke-Program (Resolve-Path (Join-Path $Folder $check)).Path @('store-secret')
}
# Without the package nothing else can run, so a failure here ends the job.
Install-TestPackage

Test-Step 'The package reads that secret' {
    Invoke-Program (Join-Path $aliases $check) @('read-secret')
}
Test-Step 'Noura draws its window, starts its plugins and leaves updates to the Store' {
    $report = Invoke-Program (Join-Path $aliases 'noura.exe') @('--smoke')
    if ($report -notmatch 'drew its first window') { throw 'No window.' }
    if ($report -notmatch '(?m)^Collaboration sandbox: runs') { throw 'No collaboration sandbox.' }
    if ($report -notmatch '(?m)^Updates: off') { throw 'The updater is on.' }
}
Test-Step 'Noura opens a workspace' {
    $text = Invoke-Program (Join-Path $aliases $check) @('workspace', $workspace)
    $folder = Get-AppData $text
    # Other programs must see the folder at the path Noura uses for it.
    if (-not (Test-Path (Join-Path $folder 'recent-workspaces.json'))) {
        throw "Only the package sees $folder."
    }
    Start-Process (Join-Path $aliases 'noura.exe')
    $deadline = (Get-Date).AddSeconds(90)
    do {
        Start-Sleep -Seconds 1
        $index = Get-ChildItem $folder -Recurse -Filter index.sqlite -ErrorAction SilentlyContinue
    } until ($index -or (Get-Date) -gt $deadline)
    $running = Get-Process noura -ErrorAction SilentlyContinue
    $running | Stop-Process -Force
    if (-not $index) { throw 'Noura made no index for the workspace.' }
    if (-not $running) { throw 'Noura stopped by itself.' }
}
Test-Step 'Another program starts the MCP server' {
    Invoke-Program (Join-Path $aliases $check) @('mcp', (Join-Path $aliases 'noura.exe'), $workspace)
}
if ($ExpectSandbox) {
    Test-Step "An Orb's command runs in the sandbox" {
        Invoke-Program (Join-Path $aliases $check) @('sandbox') 300
    }
    if ($arm) {
        # noura.exe is an x64 program, so this is what ARM computers get.
        Test-Step "An Orb's command runs in the sandbox under x64 emulation" -Informative {
            Invoke-Program (Join-Path $aliases 'package-check-x64.exe') @('sandbox') 300
        }
    }
}
Test-Step "An Orb's browser opens a page" {
    Invoke-Program (Join-Path $aliases $check) @('browser') 600
}

# A computer that had the .msi keeps its app data folder.
Remove-AppxPackage -Package $package.PackageFullName
New-Item -ItemType Directory -Force $usual | Out-Null
Install-TestPackage
Test-Step "The package keeps the .msi's app data folder" {
    $text = Invoke-Program (Join-Path $aliases $check) @('workspace', "$workspace 2")
    $folder = Get-AppData $text
    if ($folder -ne $usual) { throw "It uses $folder." }
    if (-not (Test-Path (Join-Path $usual 'recent-workspaces.json'))) {
        throw "Only the package sees its files in $usual."
    }
}
if ($ExpectSandbox) {
    Test-Step "An Orb's command runs in the .msi's app data folder" {
        Invoke-Program (Join-Path $aliases $check) @('sandbox') 300
    }
}
Remove-AppxPackage -Package $package.PackageFullName

$results | Format-Table Check, Result, Detail -Wrap | Out-String -Width 160 | Write-Host
$summary = @('| Check | Result | Detail |', '| --- | --- | --- |')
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
