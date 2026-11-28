$meta = Get-Content -Raw dist/cargo-metadata.json | ConvertFrom-Json
$packages = $meta.packages

# 1. Generate CycloneDX 1.5 SBOM
$cdxComponents = @()
foreach ($pkg in $packages) {
    $desc = if ($pkg.description) { $pkg.description } else { "" }
    $lic = if ($pkg.license) { $pkg.license } else { "NOASSERTION" }
    $purl = "pkg:cargo/" + $pkg.name + "@" + $pkg.version
    $cdxComponents += @{
        "type" = "library"
        "name" = $pkg.name
        "version" = $pkg.version
        "description" = $desc
        "licenses" = @(@{ "license" = @{ "id" = $lic } })
        "purl" = $purl
    }
}

$serial = "urn:uuid:7c9e6679-7425-40de-944b-" + (Get-Random -Minimum 100000000000 -Maximum 999999999999)
$timestamp = (Get-Date -Format "yyyy-MM-ddTHH:mm:ssZ")

$cdxBom = @{
    "bomFormat" = "CycloneDX"
    "specVersion" = "1.5"
    "serialNumber" = $serial
    "version" = 1
    "metadata" = @{
        "timestamp" = $timestamp
        "tools" = @(@{
            "vendor" = "The Tulpar Engine Authors"
            "name" = "tulpar-sbom-generator"
            "version" = "0.1.0"
        })
        "component" = @{
            "type" = "application"
            "name" = "tulpar-browser"
            "version" = "0.1.0"
            "description" = "Independent safe Rust web browser engine"
            "licenses" = @(@{ "license" = @{ "id" = "Apache-2.0" } })
        }
    }
    "components" = $cdxComponents
}
$cdxBom | ConvertTo-Json -Depth 10 | Out-File -Encoding utf8 dist/tulpar-browser-sbom-cyclonedx.json

# 2. Generate SPDX 2.3 SBOM
$spdxPackages = @()
foreach ($pkg in $packages) {
    $dl = if ($pkg.source) { $pkg.source } else { "NOASSERTION" }
    $lic = if ($pkg.license) { $pkg.license } else { "NOASSERTION" }
    $spdxPackages += @{
        "SPDXID" = "SPDXRef-Package-" + $pkg.name + "-" + $pkg.version
        "name" = $pkg.name
        "versionInfo" = $pkg.version
        "downloadLocation" = $dl
        "licenseConcluded" = $lic
        "licenseDeclared" = $lic
        "filesAnalyzed" = $false
    }
}

$spdxBom = @{
    "spdxVersion" = "SPDX-2.3"
    "dataLicense" = "CC0-1.0"
    "SPDXID" = "SPDXRef-DOCUMENT"
    "name" = "tulpar-browser-0.1.0"
    "documentNamespace" = "https://tulpar.org/spdxdocs/tulpar-browser-0.1.0-" + (Get-Random)
    "creationInfo" = @{
        "created" = $timestamp
        "creators" = @("Tool: tulpar-sbom-generator-0.1.0", "Organization: The Tulpar Engine Authors")
    }
    "packages" = $spdxPackages
}
$spdxBom | ConvertTo-Json -Depth 10 | Out-File -Encoding utf8 dist/tulpar-browser-sbom-spdx.json

# Clean up temporary cargo-metadata.json
Remove-Item dist/cargo-metadata.json -Force
Write-Host "SBOM generation completed successfully. Packages count: $($packages.Count)"
