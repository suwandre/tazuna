<#
Windows bench machine: a local `bench` user that reaches loopback only, the stand-in for the Mac's sandbox-exec profile
and the Linux VM's firewalled user. Run it in a PowerShell window opened with "Run as administrator", as yourself:

  powershell -ExecutionPolicy Bypass -File bench\windows\setup.ps1 close    # make the user, block its network, test it
  powershell -ExecutionPolicy Bypass -File bench\windows\setup.ps1 open     # lift the block, keep the user
  powershell -ExecutionPolicy Bypass -File bench\windows\setup.ps1 remove   # undo everything `close` did

What `close` changes, and nothing else:
  1. a standard local user `bench` (no admin rights), hidden from the sign-in screen, with a random password
  2. that password in C:\tz-bench\bench-user.xml, encrypted so only your Windows account can read it; never printed
  3. write access for `bench` to C:\tz-bench (your own folders stay closed to it, as to any other standard user)
  4. one outbound firewall rule, "tz-bench: loopback only", which applies to that user alone
Installed programs, Defender and your own network access stay as they are.
#>
param([Parameter(Mandatory)][ValidateSet('close', 'open', 'remove')][string]$Action)
$ErrorActionPreference = 'Stop'

$User = 'bench'
$Root = 'C:\tz-bench'
$Saved = Join-Path $Root 'bench-user.xml'
$Rule = 'tz-bench: loopback only'
$About = 'tazuna benchmarks (bench/windows/setup.ps1)'
$Hidden = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'

$me = [Security.Principal.WindowsIdentity]::GetCurrent()
if (-not ([Security.Principal.WindowsPrincipal]$me).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Open PowerShell with "Run as administrator" first.'
}
if (-not (Test-Path $Root)) { throw "$Root is missing: run bench/windows/install.sh first." }
# The saved password opens for the account that saved it: an admin prompt answered with another account would lock you out.
$owner = (Get-Acl $Root).GetOwner([Security.Principal.SecurityIdentifier])
if ($owner -ne $me.User -and $owner.Value -ne 'S-1-5-32-544') { throw "Run this as the owner of $Root, not as $($me.Name)." }

$account = Get-LocalUser -Name $User -ErrorAction SilentlyContinue
# A `bench` user this script did not make is someone's: leave it alone.
if ($account -and $account.Description -ne $About) { throw "A user '$User' exists that this script did not make. Nothing changed." }

function Remove-Block { Get-NetFirewallRule -DisplayName $Rule -ErrorAction SilentlyContinue | Remove-NetFirewallRule }

function Test-Network {
    # As the bench user: a public address must fail, a loopback port must answer. Offline, the first proves nothing.
    $own = New-Object Net.Sockets.TcpClient
    try { $online = $own.ConnectAsync('1.1.1.1', 443).Wait(4000) } catch { $online = $false } finally { $own.Dispose() }
    if (-not $online) { throw 'This PC is offline, so the block cannot be tested. Connect and run `close` again.' }
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $probe = @"
function Reach(`$h, `$p) { `$c = New-Object Net.Sockets.TcpClient; try { `$c.ConnectAsync(`$h, `$p).Wait(4000) -and `$c.Connected } catch { `$false } finally { `$c.Dispose() } }
if (-not (Reach '127.0.0.1' $($listener.LocalEndpoint.Port))) { exit 3 }
if ((Reach '1.1.1.1' 443) -or (Reach '8.8.8.8' 443)) { exit 4 }
exit 0
"@
    try {
        $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($probe))
        $p = Start-Process powershell.exe -Credential (Import-Clixml $Saved) -WorkingDirectory $Root -WindowStyle Hidden -PassThru `
            -ArgumentList '-NoProfile', '-NonInteractive', '-EncodedCommand', $encoded
        $null = $p.Handle  # without it ExitCode stays empty
        if (-not $p.WaitForExit(60000)) { $p.Kill(); throw 'The network test did not finish.' }
        switch ($p.ExitCode) {
            0 { 'Tested: bench reaches loopback and nothing else.' }
            3 { throw 'bench cannot reach loopback: the simulator would be blocked too.' }
            4 { throw 'bench still reaches the internet: this Windows does not apply the rule per user. Run `remove`.' }
            default { throw "The network test failed (exit $($p.ExitCode))." }
        }
    } finally { $listener.Stop() }
}

switch ($Action) {
    'close' {
        if (-not $account -or -not (Test-Path $Saved)) {
            $bytes = New-Object byte[] 24
            [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
            $password = ConvertTo-SecureString ('Tz1!' + [Convert]::ToBase64String($bytes)) -AsPlainText -Force
            if ($account) { Set-LocalUser -Name $User -Password $password }
            else {
                $account = New-LocalUser -Name $User -Password $password -Description $About -PasswordNeverExpires -UserMayNotChangePassword
                # by SID: the group is "Benutzer" on a German Windows
                Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $account
            }
            New-Object Management.Automation.PSCredential("$env:COMPUTERNAME\$User", $password) | Export-Clixml $Saved
            # out of bench's own reach, although it may write to the folder
            & icacls.exe $Saved /inheritance:r /grant:r "*$($me.User.Value):F" '*S-1-5-32-544:F' | Out-Null
            if ($LASTEXITCODE) { throw 'Could not protect the saved password.' }
        }
        if (-not (Test-Path $Hidden)) { New-Item -Path $Hidden -Force | Out-Null }
        New-ItemProperty -Path $Hidden -Name $User -Value 0 -PropertyType DWord -Force | Out-Null
        & icacls.exe $Root /grant "*$($account.SID.Value):(OI)(CI)M" | Out-Null
        if ($LASTEXITCODE) { throw "Could not give $User access to $Root." }
        Remove-Block
        # every address but loopback's (127.0.0.0/8 and ::1)
        New-NetFirewallRule -DisplayName $Rule -Description $About -Direction Outbound -Action Block -Profile Any `
            -LocalUser "D:(A;;CC;;;$($account.SID.Value))" `
            -RemoteAddress '0.0.0.0-126.255.255.255', '128.0.0.0-255.255.255.255', '::2-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff' | Out-Null
        Test-Network
    }
    'open' { Remove-Block; 'The block is lifted. The bench user is still there.' }
    'remove' {
        Remove-Block
        if ($account) {
            $sid = $account.SID.Value
            Get-CimInstance Win32_Process | Where-Object {
                (Invoke-CimMethod -InputObject $_ -MethodName GetOwnerSid -ErrorAction SilentlyContinue).Sid -eq $sid
            } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
            Start-Sleep 1
            # its profile folder in C:\Users, made by Windows at its first sign-in
            Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid | Remove-CimInstance
            & icacls.exe $Root /remove "*$sid" | Out-Null
            Remove-LocalUser -Name $User
        }
        Remove-ItemProperty -Path $Hidden -Name $User -ErrorAction SilentlyContinue
        if (Test-Path $Saved) { Remove-Item $Saved -Force }
        "The user, its profile, the rule and the saved password are gone. $Root itself is left for you to delete."
    }
}
