# Prépare latest.json, lu par l'app, puis crée la version sur GitHub. Lancé par .github/workflows/publier.yml.
# Usage : outils/publier.ps1 <dossier des paquets Windows et macOS>
param([Parameter(Mandatory)][string]$Dossier)
$ErrorActionPreference = 'Stop'
$version = $env:GITHUB_REF_NAME.TrimStart('v')

# Le seul fichier de ce nom, où que l'artefact l'ait rangé.
function Trouver([string]$Motif) {
    $trouves = @(Get-ChildItem $Dossier -Recurse -File -Filter $Motif)
    if ($trouves.Count -ne 1) { throw "$($trouves.Count) fichier(s) « $Motif », un seul attendu." }
    $trouves[0]
}
function Decrire($Paquet) {
    @{
        signature = (Get-Content "$($Paquet.FullName).sig" -Raw).Trim()
        url       = "https://github.com/$env:GITHUB_REPOSITORY/releases/download/$env:GITHUB_REF_NAME/$($Paquet.Name)"
    }
}

$windows = Trouver '*-setup.exe'
# Le numéro de version dans le nom, comme sous Windows. La signature porte sur le contenu, pas sur le nom.
$mac = Trouver '*.app.tar.gz'
$nom = "ProspectionCommerces_${version}_universal.app.tar.gz"
Rename-Item "$($mac.FullName).sig" "$nom.sig"
$mac = Rename-Item $mac.FullName $nom -PassThru

$description = [ordered]@{
    version   = $version
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = Decrire $windows
        'darwin-aarch64' = Decrire $mac
        'darwin-x86_64'  = Decrire $mac
    }
}
$texte = $description | ConvertTo-Json -Depth 5
[IO.File]::WriteAllText("$PWD/latest.json", $texte)
gh release create $env:GITHUB_REF_NAME --title "Version $version" --generate-notes `
    $windows.FullName $mac.FullName latest.json (Trouver 'services.json').FullName (Trouver 'services.json.sig').FullName
exit $LASTEXITCODE
