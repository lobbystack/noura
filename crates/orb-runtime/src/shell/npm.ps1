# Runs npm's own program in Node. By name, PowerShell would start npm.ps1,
# which Windows and many companies block, and npm.cmd reads `&` and `%` in an
# argument as its own. Node gets each argument quoted, so it stays whole.
function Start-NpmProgram([string]$Name, [object[]]$Words) {
    $node = @(Get-Command node.exe -CommandType Application -ErrorAction SilentlyContinue)
    $program = ''
    if ($node.Count) {
        $program = (Split-Path $node[0].Path) + "\node_modules\npm\bin\$Name-cli.js"
    }
    if (-not $program -or -not (Test-Path -LiteralPath $program)) {
        $global:LASTEXITCODE = 1
        throw "${Name}: No Node.js with npm is on the PATH, so nothing ran."
    }
    # A quote is doubled, not escaped: PowerShell counts quotes to see where a
    # word has spaces, and would quote the word again.
    $quoted = @(foreach ($word in @($program) + $Words) {
        '"' + (([string]$word) -replace '(\\*)"', '$1$1""' -replace '(\\+)$', '$1$1') + '"'
    })
    if ($MyInvocation.ExpectingInput) { $input | & $node[0].Path @quoted }
    else { & $node[0].Path @quoted }
}
function npm {
    if ($MyInvocation.ExpectingInput) { $input | Start-NpmProgram npm $args }
    else { Start-NpmProgram npm $args }
}
function npx {
    if ($MyInvocation.ExpectingInput) { $input | Start-NpmProgram npx $args }
    else { Start-NpmProgram npx $args }
}
