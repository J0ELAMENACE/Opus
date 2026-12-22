# Installe Opus pour l'utilisateur courant, sans droits administrateur :
# build release, copie dans %LOCALAPPDATA%\Programs\Opus, raccourci dans le menu Démarrer.
# À relancer à chaque nouvelle version, Opus fermé. La bibliothèque n'est jamais touchée.
[CmdletBinding()]
param(
    [string]$Dossier = (Join-Path $env:LOCALAPPDATA 'Programs\Opus'),
    [string]$Menu = [Environment]::GetFolderPath('Programs')
)
$ErrorActionPreference = 'Stop'
$Dossier = $PSCmdlet.GetUnresolvedProviderPathFromPSPath($Dossier)
$Menu = $PSCmdlet.GetUnresolvedProviderPathFromPSPath($Menu)

# Seul l'exe à remplacer compte : un autre Opus ouvert ailleurs ne gêne pas.
$exe = Join-Path $Dossier 'opus.exe'
if (Get-Process opus -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) {
    throw "Opus est ouvert : ferme-le avant d'installer."
}

Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'le build release a échoué' }
    New-Item -ItemType Directory -Force $Dossier, $Menu | Out-Null
    Copy-Item 'target\release\opus.exe' $exe -Force
} finally {
    Pop-Location
}

$raccourci = Join-Path $Menu 'Opus.lnk'
$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut($raccourci)
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $Dossier
$lnk.Description = 'Opus, carnet culturel'
$lnk.Save()

"Installé : $exe"
"Raccourci : $raccourci"
