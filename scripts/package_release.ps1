$pkgDir = "dist/tulpar-browser-v0.1.0-windows-x86_64"
if (Test-Path $pkgDir) { Remove-Item -Recurse -Force $pkgDir }
New-Item -ItemType Directory -Path $pkgDir -Force

Copy-Item "target/release/tulpar-browser.exe" "$pkgDir/tulpar-browser.exe"
Copy-Item "LICENSE" "$pkgDir/LICENSE"
Copy-Item "NOTICE" "$pkgDir/NOTICE"
Copy-Item "README.md" "$pkgDir/README.md"
if (Test-Path "include/tulpar.h") { Copy-Item "include/tulpar.h" "$pkgDir/tulpar.h" }

$zipPath = "dist/tulpar-browser-v0.1.0-windows-x86_64.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path "$pkgDir/*" -DestinationPath $zipPath -CompressionLevel Optimal

$exeHash = (Get-FileHash "$pkgDir/tulpar-browser.exe" -Algorithm SHA256).Hash.ToLower()
$zipHash = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
$cdxHash = (Get-FileHash "dist/tulpar-browser-sbom-cyclonedx.json" -Algorithm SHA256).Hash.ToLower()
$spdxHash = (Get-FileHash "dist/tulpar-browser-sbom-spdx.json" -Algorithm SHA256).Hash.ToLower()

$sums = "$exeHash *tulpar-browser.exe`n$zipHash *tulpar-browser-v0.1.0-windows-x86_64.zip`n$cdxHash *tulpar-browser-sbom-cyclonedx.json`n$spdxHash *tulpar-browser-sbom-spdx.json`n"
[System.IO.File]::WriteAllText("dist/SHA256SUMS.txt", $sums, [System.Text.Encoding]::UTF8)
Write-Host "Packaging and SHA256SUMS completed."
