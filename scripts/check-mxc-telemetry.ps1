# Checks that a Windows release build of orb-runtime sends Microsoft no
# telemetry (ADR 0011). It runs the runtime's telemetry test, which starts a
# sandboxed command, in a release build while it records two things:
#
# - the events of mxc-sdk's ETW provider, Microsoft.MXC. An unrouted build
#   never activates its Required events, so the session must see none.
# - the runner's packets. None may go to the addresses of Microsoft's
#   telemetry endpoints.
#
# Run it as an administrator, from the repository root.
$ErrorActionPreference = 'Stop'

$out = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$etl = Join-Path $out 'mxc-events.etl'
$csv = Join-Path $out 'mxc-events.csv'
$net = Join-Path $out 'packets.etl'
$text = Join-Path $out 'packets.txt'
# The ETW provider ID tracelogging derives from the name "Microsoft.MXC".
$provider = '{7f10def4-a258-5fea-510e-2c3bb976687f}'
$telemetryHosts = @(
  'v10.events.data.microsoft.com',
  'v20.events.data.microsoft.com',
  'self.events.data.microsoft.com',
  'watson.events.data.microsoft.com',
  'umwatsonc.events.data.microsoft.com',
  'settings-win.data.microsoft.com'
)

# Build first, so the capture covers only the test.
cargo test --release --locked -p orb-runtime --test it --no-run
if ($LASTEXITCODE -ne 0) { throw 'The release build failed.' }

$addresses = foreach ($name in $telemetryHosts) {
  try { [System.Net.Dns]::GetHostAddresses($name) | ForEach-Object { $_.IPAddressToString } } catch { }
}
$addresses = $addresses | Sort-Object -Unique
"Telemetry addresses: $($addresses -join ', ')"

foreach ($file in $etl, $csv, $net, $text) { Remove-Item -Force -ErrorAction SilentlyContinue $file }
logman start noura-mxc -p $provider 0xffffffffffffffff 0xff -o $etl -ets | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'logman could not start the ETW session.' }
pktmon start --capture --pkt-size 128 --file-name $net | Out-Null
if ($LASTEXITCODE -ne 0) { logman stop noura-mxc -ets | Out-Null; throw 'pktmon could not start.' }
try {
  $env:NOURA_SANDBOX_EXPECTED = 'sandboxed'
  cargo test --release --locked -p orb-runtime --test it telemetry:: -- --nocapture
  $testExit = $LASTEXITCODE
} finally {
  pktmon stop | Out-Null
  logman stop noura-mxc -ets | Out-Null
}
if ($testExit -ne 0) { throw 'The release telemetry test failed.' }

tracerpt $etl -o $csv -of CSV -y | Out-Null
$events = Import-Csv $csv | Where-Object { $_.'Event Name' -and $_.'Event Name'.Trim() -ne 'EventTrace' }
"Microsoft.MXC events: $(@($events).Count)"
if (@($events).Count -gt 0) {
  $events | Select-Object -First 20 | Format-Table | Out-String | Write-Host
  throw 'mxc-sdk emitted telemetry events in a release build.'
}

pktmon etl2txt $net --out $text | Out-Null
$packets = Get-Content $text
"Packets captured: $($packets.Count)"
$sent = foreach ($address in $addresses) {
  $packets | Select-String -SimpleMatch " $address" | Select-Object -First 3
}
if ($sent) {
  $sent | Write-Host
  throw 'Packets went to a Microsoft telemetry endpoint during the run.'
}
'No telemetry events and no packets to Microsoft telemetry endpoints.'
