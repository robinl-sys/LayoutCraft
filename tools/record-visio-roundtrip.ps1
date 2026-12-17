# Records what Visio makes of the public fixtures (maintainer machine with Visio; not run in CI, which has no Visio).
# For each fixture in fixtures/public/sources: open it in our own hidden Visio instance, count pages, top-level shapes and connectors,
# collect the texts and save a copy to a scratch folder (Visio writes the file without a repair prompt: it hung on opening its own copy again
# under automation, so that step is not part of the record). The result goes to
# fixtures/public/visio-recorded.json; `cargo test -p layoutcraft-conformance` compares our reading of the same files with it.
# One Visio instance, AlertResponse 7, nothing is written next to the fixtures but the result file.
param([string]$Root = (Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference = 'Stop'
$inv = [Globalization.CultureInfo]::InvariantCulture
$scratch = Join-Path ([IO.Path]::GetTempPath()) ("lc-visio-roundtrip-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $scratch | Out-Null
function Describe($doc) {
  $pages = @()
  foreach ($p in $doc.Pages) {
    $oneD = 0; $texts = New-Object System.Collections.Generic.List[string]
    foreach ($s in $p.Shapes) { if ($s.OneD -ne 0) { $oneD++ }; $t = $s.Text; if ($t) { $texts.Add($t.Trim()) } }
    $sorted = @($texts | Sort-Object)
    $pages += [ordered]@{ name = $p.Name; shapes = $p.Shapes.Count; oneD = $oneD; texts = $sorted }
  }
  return [ordered]@{ pages = $pages }
}
$v = New-Object -ComObject Visio.InvisibleApp
$v.AlertResponse = 7
$out = [ordered]@{ visioVersion = $v.Version; fixtures = [ordered]@{} }
try {
  foreach ($f in Get-ChildItem (Join-Path $Root 'fixtures\public\sources') -Filter *.vsdx | Sort-Object Name) {
    $id = [IO.Path]::GetFileNameWithoutExtension($f.Name)
    $doc = $v.Documents.Open($f.FullName)
    $first = Describe $doc
    $copy = Join-Path $scratch ("saved-" + $f.Name)
    if (Test-Path $copy) { Remove-Item $copy -Force }
    $doc.SaveAs($copy)
    $doc.Saved = $true
    $doc.Close()
    $savedBytes = (Get-Item $copy).Length
    $out.fixtures[$id] = [ordered]@{ opened = $first; savedByVisio = ($savedBytes -gt 0) }
  }
} finally {
  try { $v.Quit() } catch {}
  Remove-Item $scratch -Recurse -Force -ErrorAction SilentlyContinue
}
$json = $out | ConvertTo-Json -Depth 10
[IO.File]::WriteAllText((Join-Path $Root 'fixtures\public\visio-recorded.json'), $json + "`n", (New-Object Text.UTF8Encoding($false)))
"recorded $($out.fixtures.Count) fixtures with Visio $($out.visioVersion)"
