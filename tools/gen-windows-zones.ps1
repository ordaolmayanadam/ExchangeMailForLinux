# Produces crates/postaci-ews/assets/windows-zones.tsv: each IANA time zone name (zones and links) and the Windows
# time zone id EWS expects for it. Nothing is downloaded:
#   - the IANA names come from the tzdata installed in WSL (/usr/share/zoneinfo/tzdata.zi),
#   - the Windows id from .NET's TimeZoneInfo.TryConvertIanaIdToWindowsId, which uses the CLDR windowsZones data in
#     Windows' own ICU.
# Run from the repository root in PowerShell 7: pwsh tools/gen-windows-zones.ps1
$ErrorActionPreference = 'Stop'
$names = wsl -d Ubuntu -e awk '/^Z/{print $2} /^L/{print $3}' /usr/share/zoneinfo/tzdata.zi
if (-not $names) { throw 'No names from WSL tzdata (is the Ubuntu distribution installed?)' }
$rows = foreach ($iana in ($names | Sort-Object -Unique -CaseSensitive)) {
    $win = $null
    if ([TimeZoneInfo]::TryConvertIanaIdToWindowsId($iana, [ref]$win)) { "$iana`t$win" }
}
$out = Join-Path $PSScriptRoot '..\crates\postaci-ews\assets\windows-zones.tsv'
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
[IO.File]::WriteAllText($out, (($rows | Sort-Object -CaseSensitive) -join "`n") + "`n", [Text.UTF8Encoding]::new($false))
"$($rows.Count) zones -> $out"
