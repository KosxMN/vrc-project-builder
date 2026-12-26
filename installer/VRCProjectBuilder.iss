; ---------------------------------------------------------------------------
; Project Builder (Rust) — Inno Setup script
;
; Build:  ISCC installer\VRCProjectBuilder.iss
; Output: dist\VRCProjectBuilderSetup-1.0.0.exe
;
; Per-user install (no UAC prompt): the exe goes to
;   %LOCALAPPDATA%\Programs\VRCProjectBuilder
; App data lives in %LOCALAPPDATA%\VRCProjectBuilder — the uninstaller does NOT
; touch it, so projects and the package cache survive uninstall.
; ---------------------------------------------------------------------------

#define MyAppName "VRC Project Builder"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "KosxMN"
#define MyAppExeName "VRCProjectBuilder.exe"
#define MyAppId "{{A7E3F2B1-4C8D-4E9A-B6F5-1D2E3F4A5B6C}"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\VRCProjectBuilder
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
SetupIconFile=..\icon.ico
LicenseFile=..\LICENSE
UninstallDisplayIcon={app}\{#MyAppExeName}
OutputDir=..\dist
OutputBaseFilename=VRCProjectBuilderSetup-{#MyAppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop icon"; GroupDescription: "Additional icons:"

[Files]
Source: "..\dist\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent