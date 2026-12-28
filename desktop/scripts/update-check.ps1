# An update over a core that still runs (the phone host outlives the app): it has to go through without a question and
# replace the core too (src-tauri/installer.nsh). Until 0.20.1 it stopped halfway, a new app with an old core.
# For CI (desktop.yml): it installs SETUP for this user, with its version entry and shortcuts, over what is there.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Core, [Parameter(Mandatory)][string]$To)
$ErrorActionPreference = 'Stop'

# as the app's updater starts it (/D: the folder, last and without quotes)
function Install-Setup {
    $p = Start-Process $Setup -ArgumentList "/P /UPDATE /D=$To" -PassThru
    if (-not $p.WaitForExit(60000)) { $p.Kill(); throw 'the installer waits for an answer' }
}

Install-Setup
$installed = Join-Path $To 'tazuna.exe'
# a byte more: it runs all the same, and stands for the version before
$f = [IO.File]::Open($installed, 'Append'); $f.WriteByte(0); $f.Close()
$i = [Diagnostics.ProcessStartInfo]::new($installed, 'app-server --allow-non-git')
$i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.CreateNoWindow = $true
$running = [Diagnostics.Process]::Start($i)
$running.BeginOutputReadLine()
try {
    if ($running.WaitForExit(2000)) { throw 'the core did not stay: nothing was checked' }
    Install-Setup
    if ($running.HasExited) { throw 'the update ended the running core' }
    if ((Get-FileHash $installed).Hash -ne (Get-FileHash $Core).Hash) { throw 'the update left the old core' }
    'updated over a running core'
} finally {
    if (-not $running.HasExited) { $running.Kill() }
}
