# Prints every thread's stack of each test process that runs past a limit,
# so a test that hangs on a Windows runner shows where it waits before
# nextest kills it. CI starts this in the background before the tests and
# prints what it wrote after them. It attaches cdb without stopping the
# test for good, once per process, and reads the symbols from the PDBs the
# build job uploads beside the test binaries.
param(
    # The folder that holds the test binaries and their PDBs.
    [string]$Deps = (Join-Path $env:GITHUB_WORKSPACE 'target\debug\deps'),
    # Well under the 600 seconds after which nextest kills a test.
    [int]$AfterSeconds = 240,
    [string]$Out = (Join-Path $env:RUNNER_TEMP 'hung-tests')
)

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$log = Join-Path $Out 'watch.log'
$cdb = @(
    (Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Debuggers\x64\cdb.exe'),
    (Join-Path $env:ProgramFiles 'Windows Kits\10\Debuggers\x64\cdb.exe')
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $cdb) {
    'cdb.exe is missing, so hung tests are not dumped.' | Out-File $log
    exit 0
}
"Watching $Deps with $cdb for tests older than $AfterSeconds s." | Out-File $log

$dumped = @{}
while ($true) {
    # The window is hidden, so a failure goes to the log, and the watch
    # goes on.
    try {
        $tests = Get-Process -ErrorAction SilentlyContinue | Where-Object {
            $_.Path -and $_.Path.StartsWith($Deps, [StringComparison]::OrdinalIgnoreCase)
        }
        foreach ($test in $tests) {
            if ($dumped.ContainsKey($test.Id)) { continue }
            # A test that ended since the listing has no start time.
            $started = $test.StartTime
            if (-not $started) { continue }
            $age = (Get-Date) - $started
            if ($age.TotalSeconds -lt $AfterSeconds) { continue }
            $dumped[$test.Id] = $true
            $command = (Get-CimInstance Win32_Process -Filter "ProcessId = $($test.Id)").CommandLine
            $file = Join-Path $Out "$($test.Id).txt"
            "Process $($test.Id), running for $([int]$age.TotalSeconds) s: $command" | Out-File $file
            # -pv attaches without taking over the process, and qd detaches.
            & $cdb -pv -p $test.Id -y $Deps -lines -c '.lines -e; ~*kn 100; qd' 2>&1 |
                Out-File -Append $file
        }
    } catch {
        "$(Get-Date -Format o) $_" | Out-File -Append $log
    }
    Start-Sleep -Seconds 10
}
