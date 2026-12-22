; Installeur Windows de LaunchMe (Inno Setup 6).
; Construit par .github/workflows/release.yml :
;   ISCC.exe /DAppVersion=0.2.0 /DNumVersion=0.2.0.0 packaging\windows\launchme.iss
; Installation par utilisateur (pas de droits administrateur) : les mises à jour
; se font en un clic, sans fenêtre de contrôle de compte.

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef NumVersion
  #define NumVersion "0.0.0.0"
#endif

[Setup]
AppId={{6F2B8C2E-8E4B-4C3B-9A51-2D3B6E0C4A11}
AppName=LaunchMe
AppVersion={#AppVersion}
AppVerName=LaunchMe {#AppVersion}
AppPublisher=NayxYann
AppPublisherURL=https://github.com/NayxYann/LaunchMe
AppSupportURL=https://github.com/NayxYann/LaunchMe/issues
AppUpdatesURL=https://github.com/NayxYann/LaunchMe/releases
VersionInfoVersion={#NumVersion}
DefaultDirName={autopf}\LaunchMe
DefaultGroupName=LaunchMe
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=LaunchMe-{#AppVersion}-windows-setup
SetupIconFile=..\..\assets\icons\launchme.ico
UninstallDisplayIcon={app}\launchme.exe
UninstallDisplayName=LaunchMe
LicenseFile=..\..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no
ShowLanguageDialog=auto

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\launchme.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\LaunchMe"; Filename: "{app}\launchme.exe"
; Icône du bureau : la case de l'installeur décide. Mise à jour silencieuse
; (depuis LaunchMe) : recréée seulement si elle est encore là ; supprimée à
; la main, elle ne revient pas.
Name: "{autodesktop}\LaunchMe"; Filename: "{app}\launchme.exe"; Tasks: desktopicon; Check: DesktopIconWanted

[Registry]
; Démarrage avec le système : la valeur est créée par LaunchMe (Paramètres) ;
; la désinstallation la retire.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "LaunchMe"; Flags: uninsdeletevalue dontcreatekey

[Code]
// Désinstallation « tout supprimer » lancée depuis LaunchMe : un fichier repère
// est posé dans le dossier des données ; on supprime alors ce dossier à la
// fin. Sans repère (désinstallation depuis Windows, ou « garder mes réglages »),
// les données restent. Même nom que PURGE_MARKER (crates/launchme/src/uninstall.rs).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Data: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    Data := ExpandConstant('{userappdata}\LaunchMe');
    if FileExists(Data + '\desinstallation-complete') then
      DelTree(Data, True, True, True);
  end;
end;

function DesktopIconWanted(): Boolean;
begin
  Result := (not WizardSilent()) or FileExists(ExpandConstant('{autodesktop}\LaunchMe.lnk'));
end;

[Run]
; Pas de « skipifsilent » : après une mise à jour silencieuse, LaunchMe redémarre tout seul.
Filename: "{app}\launchme.exe"; Description: "{cm:LaunchProgram,LaunchMe}"; Flags: nowait postinstall
