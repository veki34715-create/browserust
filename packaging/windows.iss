[Setup]
ChangesAssociations=yes
AppName=Browserust
AppVersion=2.4.0
DefaultDirName={localappdata}\Programs\Browserust
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\browserust.exe
OutputDir=..\dist
OutputBaseFilename=Browserust-2.4.0-Windows-x64
Compression=lzma2/ultra64
SolidCompression=yes
[UninstallDelete]
Type: files; Name: "{app}\browserust.exe.previous"
[Files]
Source: "..\target\release\browserust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*LICENSE*"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Browserust"; Filename: "{app}\browserust.exe"
[Run]
Filename: "{app}\browserust.exe"; Description: "Launch Browserust"; Flags: postinstall nowait skipifsilent

[Registry]
Root: HKCU; Subkey: "Software\Classes\Browserust.URL"; ValueType: string; ValueData: "Browserust web link"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Browserust.URL"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Browserust.URL\DefaultIcon"; ValueType: string; ValueData: """{app}\browserust.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Browserust.URL\shell\open\command"; ValueType: string; ValueData: """{app}\browserust.exe"" -- ""%1"""
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust"; ValueType: string; ValueData: "Browserust"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\DefaultIcon"; ValueType: string; ValueData: """{app}\browserust.exe"",0"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\shell\open\command"; ValueType: string; ValueData: """{app}\browserust.exe"""
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Browserust"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Open web links with Browserust"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\browserust.exe"",0"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "Browserust.URL"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Browserust\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "Browserust.URL"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Browserust"; ValueData: "Software\Clients\StartMenuInternet\Browserust\Capabilities"; Flags: uninsdeletevalue
