param([ValidateSet('paket', 'test', 'pruefen', 'weg')][string]$Was = 'paket', [string]$Exe)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$out = Join-Path $root 'dist\store'
$pack = Join-Path $out $(if ($Was -eq 'paket') { 'inhalt' } else { 'test' })
$testName = 'Scarala.LeikoraTest'

function Halt($t) { Write-Host "`n$t" -ForegroundColor Yellow; exit 1 }
function Run($exe, [string[]]$with) {
    $ErrorActionPreference = 'Continue'
    $log = & $exe @with 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -ne 0) { $log | Write-Host; Halt "$(Split-Path $exe -Leaf) ist fehlgeschlagen." }
}
function Kits { Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10' }
function Tool($name) {
    $all = Get-ChildItem (Join-Path (Kits) "bin\*\x64\$name") -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Parent.Name -match '^10\.' }
    $hit = $all | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
    if (-not $hit) { Halt "$name fehlt. Installiere das Windows SDK: winget install Microsoft.WindowsSDK.10.0.26100" }
    $hit.FullName
}
function StoreVersion {
    $m = [regex]::Match([IO.File]::ReadAllText((Join-Path $root 'Cargo.toml')), '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
    if (-not $m.Success) { Halt 'In Cargo.toml steht keine lesbare Version.' }
    "$([int]$m.Groups[1].Value + 1).$($m.Groups[2].Value).$($m.Groups[3].Value).0"
}
function Identity([bool]$test) {
    if ($test) { return @{ name = $testName; publisher = 'CN=Scarala'; publisherDisplayName = 'Scarala' } }
    $i = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'identity.json')) | ConvertFrom-Json
    if (-not $i.name -or -not $i.publisherDisplayName -or $i.publisher -notmatch '^CN=') {
        Halt "Trage zuerst die drei Werte aus dem Partner Center in src-tauri\store\identity.json ein. Wo sie stehen, sagt docs\STORE.de.md, Schritt 3.`nZum Ausprobieren auf diesem PC brauchst du sie nicht: store.bat test"
    }
    @{ name = $i.name.Trim(); publisher = $i.publisher.Trim(); publisherDisplayName = $i.publisherDisplayName.Trim() }
}
function Layout([bool]$test) {
    $id = Identity $test
    $pri = Tool 'makepri.exe'
    if (-not $Exe) {
        Push-Location $root
        cargo build --release --locked -p leikora
        $code = $LASTEXITCODE
        Pop-Location
        if ($code -ne 0) { Halt 'Der Bau ist fehlgeschlagen.' }
        $script:Exe = Join-Path $root 'target\release\leikora.exe'
    }
    if (Test-Path $pack) { Remove-Item $pack -Recurse -Force }
    New-Item $pack -ItemType Directory -Force | Out-Null
    Copy-Item $Exe (Join-Path $pack 'Leikora.exe')
    Copy-Item (Join-Path $PSScriptRoot 'Assets') $pack -Recurse
    Copy-Item (Join-Path $root 'LICENSE') (Join-Path $pack 'LICENSE.txt')
    $x = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'AppxManifest.xml'))
    $v = StoreVersion
    $fill = @{ '{NAME}' = $id.name; '{PUBLISHER}' = $id.publisher; '{PUBLISHER_NAME}' = $id.publisherDisplayName; '{VERSION}' = $v }
    foreach ($k in $fill.Keys) { $x = $x.Replace($k, [Security.SecurityElement]::Escape($fill[$k])) }
    [IO.File]::WriteAllText((Join-Path $pack 'AppxManifest.xml'), $x)
    $cf = Join-Path $out 'priconfig.xml'
    Run $pri @('createconfig', '/cf', $cf, '/dq', 'en-US', '/pv', '10.0.0', '/o')
    $c = New-Object Xml.XmlDocument
    $c.Load($cf)
    $split = $c.SelectSingleNode('//packaging')
    if ($split) { [void]$split.ParentNode.RemoveChild($split); $c.Save($cf) }
    Run $pri @('new', '/pr', $pack, '/cf', $cf, '/in', $id.name, '/of', (Join-Path $pack 'resources.pri'), '/o')
    Remove-Item $cf
    $v
}
function Installed { Get-AppxPackage -Name $testName }
function NotRunning {
    if (Get-Process leikora -ErrorAction SilentlyContinue) { Halt 'Leikora läuft noch. Beende es zuerst, auch im Infobereich neben der Uhr.' }
}

switch ($Was) {
    'paket' {
        $make = Tool 'makeappx.exe'
        $v = @(Layout $false)[-1]
        $file = Join-Path $out "Leikora_$($v)_x64.msix"
        Run $make @('pack', '/d', $pack, '/p', $file, '/o')
        Write-Host "`nFertig: $file" -ForegroundColor Green
        Write-Host 'Diese Datei lädst du im Partner Center unter Packages hoch. Sie ist absichtlich nicht signiert, das übernimmt Microsoft.'
    }
    'test' {
        $dev = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' -ErrorAction SilentlyContinue
        if (-not $dev -or $dev.AllowDevelopmentWithoutDevLicense -ne 1) { Halt 'Schalte zuerst den Entwicklermodus ein. Suche dazu in den Windows-Einstellungen nach „Entwickler“.' }
        NotRunning
        Installed | Remove-AppxPackage -PreserveApplicationData
        [void](Layout $true)
        Add-AppxPackage -Register (Join-Path $pack 'AppxManifest.xml')
        Start-Process "shell:AppsFolder\$((Installed).PackageFamilyName)!Leikora"
        Write-Host "`nDie Store-Fassung ist eingerichtet und startet." -ForegroundColor Green
        Write-Host 'Geh jetzt die Prüfliste in docs\STORE.de.md durch. Wieder entfernen: store.bat weg'
    }
    'pruefen' {
        $p = Installed
        if (-not $p) { Halt 'Richte die Store-Fassung zuerst ein: store.bat test' }
        $cert = Join-Path (Kits) 'App Certification Kit\appcert.exe'
        if (-not (Test-Path $cert)) { Halt 'Das Windows App Certification Kit fehlt. Es gehört zum Windows SDK, im Installer ist es ein eigenes Häkchen.' }
        NotRunning
        $report = Join-Path $out 'pruefbericht.xml'
        if (Test-Path $report) { Remove-Item $report }
        Write-Host 'Die Prüfung dauert einige Minuten und öffnet Leikora mehrmals. Lass Maus und Tastatur so lange in Ruhe.'
        Start-Process $cert -Verb RunAs -Wait -ArgumentList 'test', '-packagefullname', $p.PackageFullName, '-reportoutputpath', "`"$report`""
        if (-not (Test-Path $report)) { Halt 'Es ist kein Bericht entstanden.' }
        $x = New-Object Xml.XmlDocument
        $x.Load($report)
        Write-Host "`nErgebnis: $($x.DocumentElement.GetAttribute('OVERALL_RESULT'))"
        foreach ($t in $x.SelectNodes('//TEST')) {
            $r = "$($t.SelectSingleNode('RESULT').InnerText)".Trim()
            if ($r -ne 'PASS') { Write-Host "  $r  $($t.GetAttribute('NAME'))" }
        }
        Write-Host "Bericht: $report"
    }
    'weg' {
        NotRunning
        if (-not (Installed)) { Halt 'Die Store-Fassung zum Testen ist nicht eingerichtet.' }
        Installed | Remove-AppxPackage
        Write-Host 'Entfernt, samt ihrer eigenen Daten. Dein normales Leikora ist davon nicht betroffen.' -ForegroundColor Green
    }
}
