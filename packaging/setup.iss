[Setup]
AppId={{B1E80119-90D5-4486-B069-B34EA2A41F53}
AppName=PseudoNext
AppVersion=0.1.0 Preview 2
VersionInfoVersion=0.1.0.2
DefaultDirName={localappdata}\Programs\PseudoNext
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
UninstallDisplayIcon={app}\PseudoNext.exe
WizardStyle=modern dynamic
DisableWelcomePage=no
WizardImageFile=
WizardBackImageFile=PseudoNext-setup-light.png
WizardBackImageFileDynamicDark=PseudoNext-setup-dark.png
WizardSmallImageFile=..\windows\Assets\PszKod.png
SetupIconFile=..\windows\Assets\PszKod.ico
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\target\installers
OutputBaseFilename=PseudoNext-0.1.0-preview.2-windows-x64
CloseApplicationsFilter=PseudoNext.exe,pszkod.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "hungarian"; MessagesFile: "compiler:Languages\Hungarian.isl"

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Excludes: "*.log,*.pdb"; Flags: ignoreversion recursesubdirs
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\NOTICE"; DestDir: "{app}"
Source: "..\THIRD_PARTY.md"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\PseudoNext"; Filename: "{app}\PseudoNext.exe"

[Run]
Filename: "{app}\PseudoNext.exe"; Description: "{cm:LaunchProgram,PseudoNext}"; Flags: nowait postinstall skipifsilent
