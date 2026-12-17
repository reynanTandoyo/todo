<#
.SYNOPSIS
The live check of the delivery cycle (phase.toml `live_check_cmd`): runs the release build of
todo.exe for real on an invented task list in a temporary folder whose name has spaces and
non-ASCII characters, and stops at the first command that does not do what it should.

.DESCRIPTION
It never reads or writes this repository's own TODO.md. Every step prints what it ran; the script
exits 1 on the first failure and 0 when every step passed.
#>
param(
    [string]$TodoExe = (Join-Path $PSScriptRoot "..\target\release\todo.exe")
)

$ErrorActionPreference = "Stop"
$TodoExe = (Resolve-Path $TodoExe).Path
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("todo live check äöü " + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
$failures = 0

# Runs todo with the given arguments in the temporary project and checks its exit code and output.
function Invoke-Step {
    param(
        [string]$Name,
        [string[]]$Arguments,
        [int]$Exit = 0,
        [string]$Expect = ""
    )
    $output = & $TodoExe @Arguments 2>&1 | Out-String
    $code = $LASTEXITCODE
    $ok = ($code -eq $Exit) -and ($Expect -eq "" -or $output.Contains($Expect))
    if ($ok) {
        Write-Host "ok    $Name"
    } else {
        Write-Host "FAIL  $Name (exit $code, expected $Exit$(if ($Expect) { ", output with '$Expect'" }))"
        Write-Host $output
        $script:failures++
    }
}

Push-Location $work
try {
    $env:TODO_AGENT = "live-check"
    Remove-Item Env:TODO_SESSION -ErrorAction SilentlyContinue
    Remove-Item Env:CLAUDE_CODE_SESSION_ID -ErrorAction SilentlyContinue
    git init -q . 2>&1 | Out-Null

    Invoke-Step "version" @("version") -Expect "todo "
    Invoke-Step "init" @("init", "--title", "Live check — invented tasks")
    Invoke-Step "add with files" @("add", "--title", "Ändere die Übersicht", "--priority", "P1", "--difficulty", "2", "--files", "src/a.rs")
    Invoke-Step "add sharing a file" @("add", "--title", "Second task on the same file", "--priority", "P2", "--difficulty", "2", "--files", "src/a.rs")
    Invoke-Step "next --claim" @("next", "--claim", "--agent", "worker-1") -Expect "T-001"
    Invoke-Step "claim refused: files busy" @("claim", "T-002", "--agent", "worker-2") -Exit 1 -Expect "shares files with T-001"
    Invoke-Step "block" @("block", "T-001", "--agent", "worker-1", "--note", "waiting for an answer")
    Invoke-Step "unblock" @("unblock", "T-001", "--agent", "worker-1")
    Invoke-Step "note with non-ASCII text" @("note", "T-001", "Zwischenstand: 日本語 — ok", "--agent", "worker-1")
    Invoke-Step "done" @("done", "T-001", "--agent", "worker-1", "--note", "finished")
    Invoke-Step "claim after done" @("claim", "T-002", "--agent", "worker-2")
    Invoke-Step "show" @("show", "T-001") -Expect "Ändere die Übersicht"
    Invoke-Step "list --json" @("--json", "list") -Expect '"ok":true'
    Invoke-Step "summary" @("summary")
    Invoke-Step "waves" @("waves")
    Invoke-Step "check" @("check")
    Invoke-Step "report --html" @("report", "--html", "--out", "status.html")
    if (-not (Test-Path (Join-Path $work "status.html"))) {
        Write-Host "FAIL  report --html wrote no status.html"
        $failures++
    }
} finally {
    Pop-Location
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -gt 0) {
    Write-Host "$failures step(s) failed"
    exit 1
}
Write-Host "live check passed"
exit 0
