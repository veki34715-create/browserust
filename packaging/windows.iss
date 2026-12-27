[Setup]
AppName=Browserust
AppVersion=1.1.0
DefaultDirName={localappdata}\Programs\Browserust
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\browserust.exe
OutputDir=..\dist
OutputBaseFilename=Browserust-1.1.0-Windows-x64
Compression=lzma2
[Files]
Source: "..\target\release\browserust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*LICENSE*"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Browserust"; Filename: "{app}\browserust.exe"
[Run]
Filename: "{app}\browserust.exe"; Description: "Launch Browserust"; Flags: postinstall nowait skipifsilent
