; Inno Setup Script for movtomp4 v2.0.0
; Prerequisites before compiling this installer:
;   1. Run `cargo build --release` in the repository root
;   2. Place Windows `ffmpeg.exe` in the repository root (optional; bundled automatically if present)

#define MyAppName "movtomp4"
#define MyAppVersion "2.0.0"
#define MyAppPublisher "Uyen/BME"
#define MyAppExeName "movtomp4.exe"
#define MyCliExeName "movtomp4-cli.exe"
#define ContextMenuLabel "Lossless Remux to MP4 (movtomp4)"

[Setup]
AppId={{C338FBA0-AFC2-4C62-BED3-9FC78E9A61DF}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
SetupIconFile=assets\icon.ico
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
; Allow non-admin users (e.g. lab/school accounts) to install without UAC, while still allowing admin all-users install.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=dist
OutputBaseFilename=movtomp4-v{#MyAppVersion}-windows-x64-setup
SolidCompression=yes
WizardStyle=modern dynamic

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "contextmenu"; Description: "Add 'Lossless Remux to MP4 (movtomp4)' to Windows Explorer right-click menu (.mov, .mkv, .m4v, .ts, .mts, .flv)"; GroupDescription: "Explorer Integration:"

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\{#MyCliExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
; Bundle ffmpeg.exe if present in the repo root (skipifsourcedoesntexist keeps builds working on Lite/PATH builds)
Source: "ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
; Per-user Explorer context menu (works without administrator privileges and cleans up on uninstall)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mov\shell\movtomp4"; ValueType: string; ValueName: ""; ValueData: "{#ContextMenuLabel}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mov\shell\movtomp4"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mov\shell\movtomp4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyCliExeName}"" --pause-on-error ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mkv\shell\movtomp4"; ValueType: string; ValueName: ""; ValueData: "{#ContextMenuLabel}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mkv\shell\movtomp4"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mkv\shell\movtomp4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyCliExeName}"" --pause-on-error ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.m4v\shell\movtomp4"; ValueType: string; ValueName: ""; ValueData: "{#ContextMenuLabel}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.m4v\shell\movtomp4"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.m4v\shell\movtomp4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyCliExeName}"" --pause-on-error ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ts\shell\movtomp4"; ValueType: string; ValueName: ""; ValueData: "{#ContextMenuLabel}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ts\shell\movtomp4"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ts\shell\movtomp4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyCliExeName}"" --pause-on-error ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mts\shell\movtomp4"; ValueType: string; ValueName: ""; ValueData: "{#ContextMenuLabel}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mts\shell\movtomp4"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.mts\shell\movtomp4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyCliExeName}"" --pause-on-error ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.flv\shell\movtomp4"; ValueType: string; ValueName: ""; ValueData: "{#ContextMenuLabel}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.flv\shell\movtomp4"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.flv\shell\movtomp4\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyCliExeName}"" --pause-on-error ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
