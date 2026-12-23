<#
Runs one of the bench scripts as the `bench` user (setup.ps1), from your own PowerShell window, no administrator needed:

  powershell -ExecutionPolicy Bypass -File bench\windows\as_bench.ps1 windows\check.py C:\tz-bench\stage   # and wait
  powershell -ExecutionPolicy Bypass -File bench\windows\as_bench.ps1 -Background windows\round.py          # overnight

It copies bench\ to C:\tz-bench\tz first, since that user cannot read your folders. A round in the background ends when
you sign out; its progress is in C:\tz-bench\logs\round-090\round.log.
#>
param([switch]$Background, [Parameter(Mandatory)][string]$Script, [Parameter(ValueFromRemainingArguments)][string[]]$Rest)
$ErrorActionPreference = 'Stop'
$Root = 'C:\tz-bench'
$copy = Join-Path $Root 'tz\bench'
$busy = Get-CimInstance Win32_Process -Filter "Name = 'python.exe'" | Where-Object { $_.CommandLine -like "*$copy\windows\round.py*" }
if ($busy) { throw 'A round is running: its scripts must not change under it.' }
New-Item -ItemType Directory -Force (Join-Path $copy 'windows') | Out-Null
Copy-Item (Join-Path $PSScriptRoot '..\*.py') $copy -Force
Copy-Item (Join-Path $PSScriptRoot '*.py') (Join-Path $copy 'windows') -Force
$python = (Get-Content (Join-Path $Root 'python.txt') -TotalCount 1).Trim()
$name = [IO.Path]::GetFileNameWithoutExtension($Script)
$out, $err = 'out', 'err' | ForEach-Object { Join-Path $Root "logs\$name.$_" }
$arguments = @('-X', 'utf8', (Join-Path $copy $Script)) + @($Rest | Where-Object { $_ })
$p = Start-Process $python -Credential (Import-Clixml (Join-Path $Root 'bench-user.xml')) -LoadUserProfile -WorkingDirectory $Root `
    -WindowStyle Hidden -PassThru -ArgumentList $arguments -RedirectStandardOutput $out -RedirectStandardError $err
$null = $p.Handle
if ($Background) { "Started as bench, process $($p.Id)."; return }
$p.WaitForExit()
Get-Content $out -Encoding UTF8
Get-Content $err -Encoding UTF8 | Select-Object -Last 20
exit $p.ExitCode
