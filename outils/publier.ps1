# Prépare latest.json, lu par l'app, puis crée la version sur GitHub. Lancé par .github/workflows/publier.yml.
$ErrorActionPreference = 'Stop'
$version = $env:GITHUB_REF_NAME.TrimStart('v')
$paquet = Get-Item target/release/bundle/nsis/*-setup.exe
$signature = Get-Content "$($paquet.FullName).sig" -Raw
$description = [ordered]@{
    version   = $version
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{
        'windows-x86_64' = @{
            signature = $signature.Trim()
            url       = "https://github.com/$env:GITHUB_REPOSITORY/releases/download/$env:GITHUB_REF_NAME/$($paquet.Name)"
        }
    }
}
$texte = $description | ConvertTo-Json -Depth 5
[IO.File]::WriteAllText("$PWD/latest.json", $texte)
gh release create $env:GITHUB_REF_NAME --title "Version $version" --generate-notes `
    $paquet.FullName latest.json publication/services.json publication/services.json.sig
exit $LASTEXITCODE
