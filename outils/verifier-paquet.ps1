# Installe l'installateur dans un dossier temporaire, contrôle chaque fichier, puis désinstalle.
# Usage : outils\verifier-paquet.ps1 <installateur.exe>
param([Parameter(Mandatory)][string]$Installateur)
$ErrorActionPreference = 'Stop'
$dossier = Join-Path ([IO.Path]::GetTempPath()) ("paquet-" + [guid]::NewGuid().ToString('N'))
try {
    # /D doit être le dernier argument, sans guillemets.
    $p = Start-Process -FilePath $Installateur -ArgumentList '/S', "/D=$dossier" -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "L'installateur a rendu le code $($p.ExitCode)." }
    cargo run --quiet --package prospection-controle -- paquet $dossier
    $resultat = $LASTEXITCODE
}
finally {
    $retrait = Join-Path $dossier 'uninstall.exe'
    # _?= garde le désinstallateur sur place, ce qui permet d'attendre sa fin.
    if (Test-Path $retrait) { Start-Process -FilePath $retrait -ArgumentList '/S', "_?=$dossier" -Wait }
    if (Test-Path $dossier) { Remove-Item -Recurse -Force $dossier }
}
exit $resultat
