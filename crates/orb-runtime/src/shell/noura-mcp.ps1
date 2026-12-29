# Sends its words to Noura, which reads them and says how the call ended.
# A function gets each word as written. Windows PowerShell drops the quotes
# in what it gives a program.
function noura-mcp {
    [CmdletBinding(PositionalBinding = $false)]
    param(
        [Parameter(ValueFromRemainingArguments = $true)][object[]]$NouraWords,
        [Parameter(ValueFromPipeline = $true)][object]$NouraPiped
    )
    begin {
        if ($ExecutionContext.SessionState.LanguageMode -ne 'FullLanguage') {
            $global:LASTEXITCODE = 1
            throw "noura-mcp: A policy on this computer limits PowerShell to $($ExecutionContext.SessionState.LanguageMode), so noura-mcp can't run here. Nothing was called."
        }
        $ErrorActionPreference = 'Stop'
        $piped = [Collections.Generic.List[string]]::new()
    }
    process { if ($null -ne $NouraPiped) { $piped.Add([string]$NouraPiped) } }
    end {
        $code = 1
        $said = "noura-mcp: Noura's answer didn't arrive whole. The call may have run."
        $client = $null
        try {
            if (-not $env:NOURA_MCP_URL) {
                throw "Noura's tools aren't available to this command."
            }
            $bridge = [Uri]$env:NOURA_MCP_URL
            $at = $bridge
            if ($bridge.Host -eq 'noura-mcp.local') { $at = [Uri]$env:HTTP_PROXY }

            $words = [Collections.Generic.List[string]]::new()
            foreach ($word in $NouraWords) { $words.Add([string]$word) }
            if ($words.Count -eq 4 -and $words[0] -eq 'call' -and $words[3] -eq '-') {
                $words[3] = $piped -join "`n"
            }
            $text = ''
            foreach ($word in $words) { $text += $word + [char]0 }
            $body = [Text.Encoding]::UTF8.GetBytes($text)
            # The proxy in front of the bridge wants the whole address.
            $head = [Text.Encoding]::ASCII.GetBytes(
                "POST $env:NOURA_MCP_URL/cli/ascii HTTP/1.1`r`nHost: $($bridge.Authority)`r`n" +
                "Content-Length: $($body.Length)`r`nConnection: close`r`n`r`n")

            $client = [Net.Sockets.TcpClient]::new()
            try { $client.Connect($at.Host, $at.Port) } catch { throw "Couldn't reach Noura." }
            $reply = [IO.MemoryStream]::new()
            try {
                $stream = $client.GetStream()
                $stream.Write($head, 0, $head.Length)
                $stream.Write($body, 0, $body.Length)
                $stream.CopyTo($reply)
            } catch {
                # What did arrive says below whether the answer is whole.
            }
            $text = [Text.Encoding]::UTF8.GetString($reply.ToArray())
            $split = $text.IndexOf("`r`n`r`n")
            if ($split -ge 0 -and $text -match '^HTTP/1\.\d (\d{3})') {
                $status = $Matches[1]
                $answer = $text.Substring($split + 4)
                $size = [Text.Encoding]::UTF8.GetByteCount($answer)
                if ($text.Substring(0, $split) -match "(?im)^content-length: *$size\s*$") {
                    $said = $answer
                    if ($status -eq '200') { $code = 0 }
                    if ($status -eq '400') { $code = 2 }
                }
            }
        } catch {
            $said = "noura-mcp: $_"
        } finally {
            if ($client) { $client.Close() }
        }
        $global:LASTEXITCODE = $code
        if ($code -eq 0) { return $said }
        [Console]::Error.WriteLine($said)
        # This makes `$?` false. The message is out already.
        $ErrorActionPreference = 'SilentlyContinue'
        $PSCmdlet.WriteError([Management.Automation.ErrorRecord]::new(
            [Exception]::new($said), 'NouraMcp', 'NotSpecified', $null))
    }
}
