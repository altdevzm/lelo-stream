#define MyAppName "Lelo Stream"
#ifndef MyAppVersion
  #define MyAppVersion "1.0.4"
#endif
#define MyAppPublisher "AltDevZM"
#define MyAppURL "https://github.com/altdevzm/lelo-stream"
#define MyAppExeName "lelo-stream.exe"

[Setup]
AppId={{8E9D5C4B-3F2A-4D7E-A1B6-9C0E5F4D2A10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
DefaultDirName={autopf}\Lelo Stream
DefaultGroupName=Lelo Stream
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=Lelo-Stream-{#MyAppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\lelo-stream.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\crates\wc-app\assets\lelo_logo.png"; DestDir: "{app}\assets"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
