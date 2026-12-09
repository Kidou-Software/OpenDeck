; OpenDeck — installateur Windows (Inno Setup 6).
; Compilé par build.sh : ISCC /DAppVersion=x.y.z installer\opendeck.iss
; Installation par utilisateur (pas besoin des droits administrateur), mise à jour silencieuse possible :
;   OpenDeck-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{6F1D3C2A-8E4B-4B7F-9C55-0D1E2A3B4C5D}
AppName=OpenDeck
AppVersion={#AppVersion}
AppVerName=OpenDeck {#AppVersion}
AppPublisher=Kidou Software
AppPublisherURL=https://github.com/Kidou-Software/OpenDeck
AppSupportURL=https://github.com/Kidou-Software/OpenDeck/issues
AppUpdatesURL=https://github.com/Kidou-Software/OpenDeck/releases
DefaultDirName={localappdata}\Programs\OpenDeck
DefaultGroupName=OpenDeck
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=OpenDeck-Setup
SetupIconFile=..\pc\assets\opendeck.ico
UninstallDisplayIcon={app}\OpenDeck.exe
UninstallDisplayName=OpenDeck
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
WizardSizePercent=110
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoCompany=Kidou Software
VersionInfoDescription=Installateur d'OpenDeck
VersionInfoProductName=OpenDeck

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; GroupDescription: "Raccourcis :"
Name: "autostart"; Description: "Lancer OpenDeck au démarrage de Windows (recommandé pour la tablette)"; GroupDescription: "Démarrage :"

[Files]
Source: "..\dist\OpenDeck\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[InstallDelete]
; restes de l'ancienne version Python (1.1.0 et avant)
Type: filesandordirs; Name: "{app}\_internal"

[Icons]
Name: "{group}\OpenDeck"; Filename: "{app}\OpenDeck.exe"
Name: "{group}\Désinstaller OpenDeck"; Filename: "{uninstallexe}"
Name: "{userdesktop}\OpenDeck"; Filename: "{app}\OpenDeck.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "OpenDeck"; ValueData: """{app}\OpenDeck.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
; Lancé après l'installation, y compris lors d'une mise à jour silencieuse
Filename: "{app}\OpenDeck.exe"; Description: "Lancer OpenDeck"; Flags: nowait postinstall

[UninstallRun]
Filename: "{cmd}"; Parameters: "/C taskkill /F /IM OpenDeck.exe"; Flags: runhidden; RunOnceId: "StopOpenDeck"

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
// Ferme OpenDeck s'il tourne (il reste dans la zone de notification) avant d'installer par-dessus.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{cmd}'), '/C taskkill /F /IM OpenDeck.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(400);
  Result := '';
end;
