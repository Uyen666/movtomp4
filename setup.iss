; Inno Setup Script for movtomp4 v2.0.0
; Prerequisites before compiling this installer:
;   1. Run `cargo build --release` in the repository root
;   2. Place Windows `ffmpeg.exe` in the repository root (optional if users install FFmpeg on PATH)

#define MyAppName "movtomp4"
#define MyAppVersion "2.0.0"
#define MyAppPublisher "Uyen/BME"
#define MyAppExeName "movtomp4.exe"
#define MyCliExeName "movtomp4-cli.exe"

[Setup]
AppId={{C338FBA0-AFC2-4C62-BED3-9FC78E9A61DF}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
; Allow non-admin users (e.g. lab/school accounts) to install without UAC, while still allowing admin all-users install.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=dist
OutputBaseFilename=movtomp4_{#MyAppVersion}_x64_setup
SolidCompression=yes
WizardStyle=modern dynamic

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\{#MyCliExeName}"; DestDir: "{app}"; Flags: ignoreversion
; Bundle ffmpeg.exe if present in the repo root (skipifdoesntexist keeps builds working on machines using system PATH FFmpeg)
Source: "ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
