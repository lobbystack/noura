# Sends its words to Noura, which reads them and says how the call ended.
# PowerShell runs this file itself, so each word arrives as you wrote it:
# Windows PowerShell drops the quotes in what it gives a program.
$ErrorActionPreference = 'Stop'
function Stop-Call([string]$Message, [int]$Code = 1) {
    [Console]::Error.WriteLine($Message)
    exit $Code
}

$words = @($args | ForEach-Object { [string]$_ })
$piped = @($input)
try {
    if (-not $env:NOURA_MCP_URL) {
        Stop-Call "noura-mcp: Noura's tools aren't available to this command."
    }
    $bridge = [Uri]$env:NOURA_MCP_URL
    $at = $bridge
    if ($bridge.Host -eq 'noura-mcp.local') { $at = [Uri]$env:HTTP_PROXY }

    if ($words.Count -eq 4 -and $words[0] -eq 'call' -and $words[3] -eq '-') {
        $words[3] = $piped -join "`n"
    }
    $body = New-Object IO.MemoryStream
    foreach ($word in $words) {
        $bytes = [Text.Encoding]::UTF8.GetBytes($word + [char]0)
        $body.Write($bytes, 0, $bytes.Length)
    }
    $head = "POST $($bridge.AbsolutePath)/cli/ascii HTTP/1.1`r`nHost: $($bridge.Authority)`r`n" +
        "Content-Length: $($body.Length)`r`nConnection: close`r`n`r`n"

    $client = New-Object Net.Sockets.TcpClient
    try { $client.Connect($at.Host, $at.Port) } catch { Stop-Call "noura-mcp: Couldn't reach Noura." }
    $reply = New-Object IO.MemoryStream
    try {
        $stream = $client.GetStream()
        $bytes = [Text.Encoding]::ASCII.GetBytes($head)
        $stream.Write($bytes, 0, $bytes.Length)
        $body.WriteTo($stream)
        $stream.CopyTo($reply)
    } catch {
        # What did arrive says below whether the answer is whole.
    } finally {
        $client.Close()
    }

    $text = [Text.Encoding]::UTF8.GetString($reply.ToArray())
    $end = $text.IndexOf("`r`n`r`n")
    $whole = $end -ge 0 -and $text -match '^HTTP/1\.\d (\d{3})'
    if ($whole) {
        $status = $Matches[1]
        $answer = $text.Substring($end + 4)
        $size = [Text.Encoding]::UTF8.GetByteCount($answer)
        $whole = $text.Substring(0, $end) -match "(?im)^content-length: *$size\s*$"
    }
    if (-not $whole) {
        Stop-Call "noura-mcp: Noura's answer didn't arrive whole. The call may have run."
    }
} catch {
    Stop-Call "noura-mcp: $_"
}
if ($status -eq '400') { Stop-Call $answer 2 }
if ($status -ne '200') { Stop-Call $answer }
$answer
exit 0
