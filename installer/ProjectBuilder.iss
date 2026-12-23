; ---------------------------------------------------------------------------
; Project Builder (Rust) — Inno Setup script
;
; Build:  ISCC installer\ProjectBuilder.iss
; Output: dist\ProjectBuilderSetup-1.0.0.exe
;
; Per-user install (no UAC prompt): the exe goes to
;   %LOCALAPPDATA%\Programs\ProjectBuilder
; App data lives in %LOCALAPPDATA%\ProjectBuilder — the uninstaller does NOT
; touch it, so projects and the package cache survive uninstall.
; ---------------------------------------------------------------------------

#define MyAppName "Project Builder"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "KosxMN"
#define MyAppExeName "project_builder.exe"
#define MyAppId "{{A7E3F2B1-4C8D-4E9A-B6F5-1D2E3F4A5B6C}"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\ProjectBuilder
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
SetupIconFile=..\icon.ico
LicenseFile=..\LICENSE
UninstallDisplayIcon={app}\{#MyAppExeName}
OutputDir=..\dist
OutputBaseFilename=ProjectBuilderSetup-{#MyAppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop icon"; GroupDescription: "Additional icons:"

[Files]
Source: "..\dist\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\template\*"; DestDir: "{app}\template"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent