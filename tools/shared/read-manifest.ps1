param([Parameter(Mandatory = $true)][string]$AppRoot)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $AppRoot).Path
$m = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'fuwa-app.json') | ConvertFrom-Json
foreach ($k in 'slug', 'name', 'repo') {
    if (-not $m.$k) { throw "fuwa-app.json is missing $k" }
}
Write-Output ("{0}|{1}|{2}" -f $m.slug, $m.name, $m.repo)
