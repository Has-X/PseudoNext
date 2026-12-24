[Setup]
AppId={{B1E80119-90D5-4486-B069-B34EA2A41F53}
AppName=PseudoNext
AppVersion=0.1.0 Preview 5
VersionInfoVersion=0.1.0.5
DefaultDirName={localappdata}\Programs\PseudoNext
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
UninstallDisplayIcon={app}\PseudoNext.exe
WizardStyle=modern dynamic
DisableWelcomePage=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
DisableDirPage=auto
ChangesEnvironment=yes
ChangesAssociations=yes
WizardImageFile=
WizardBackImageFile=PseudoNext-setup-light.png
WizardBackImageFileDynamicDark=PseudoNext-setup-dark.png
WizardSmallImageFile=..\windows\Assets\PszKod.png
SetupIconFile=..\windows\Assets\PszKod.ico
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\target\installers
OutputBaseFilename=PseudoNext-0.1.0-preview.5-windows-x64
CloseApplicationsFilter=PseudoNext.exe,pszkod.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "hungarian"; MessagesFile: "compiler:Languages\Hungarian.isl"

[CustomMessages]
english.OpenWith=Open with PseudoNext
hungarian.OpenWith=Megnyitás PseudoNexttel
english.Context=Add “Open with PseudoNext” to the context menu for .txt files
hungarian.Context=„Megnyitás PseudoNexttel” a .txt fájlok helyi menüjében
english.Cli=Add pszkod to my PATH for new terminals
hungarian.Cli=A pszkod parancs hozzáadása a PATH-hoz új terminálokban
english.Reset=Also remove your PseudoNext settings? Your projects will be kept.
hungarian.Reset=Törlöd a PseudoNext beállításait is? A projektjeid megmaradnak.
english.PathError=Could not update your PATH. Check the user environment variables.
hungarian.PathError=A PATH frissítése sikertelen. Ellenőrizd a felhasználói környezeti változókat.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "context"; Description: "{cm:Context}"; Flags: unchecked
Name: "cli"; Description: "{cm:Cli}"; Flags: unchecked

[Registry]
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.txt\shell\PseudoNext"; ValueType: string; ValueData: "{cm:OpenWith}"; Tasks: context; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.txt\shell\PseudoNext"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\PseudoNext.exe"",0"; Tasks: context
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.txt\shell\PseudoNext\command"; ValueType: string; ValueData: """{app}\PseudoNext.exe"" ""%1"""; Tasks: context
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.txt\shell\PseudoNext"; Tasks: not context; Flags: deletekey dontcreatekey

[InstallDelete]
Type: files; Name: "{userdesktop}\PseudoNext.lnk"; Tasks: not desktopicon; Check: HadDesktopIcon

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Excludes: "*.log,*.pdb"; Flags: ignoreversion recursesubdirs
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\NOTICE"; DestDir: "{app}"
Source: "..\THIRD_PARTY.md"; DestDir: "{app}"

[Icons]
Name: "{userdesktop}\PseudoNext"; Filename: "{app}\PseudoNext.exe"; Tasks: desktopicon
Name: "{autoprograms}\PseudoNext"; Filename: "{app}\PseudoNext.exe"

[Run]
Filename: "{app}\PseudoNext.exe"; Description: "{cm:LaunchProgram,PseudoNext}"; Flags: nowait postinstall skipifsilent

[Code]
const
  Meta = 'Software\PseudoNext\Setup';
  Env = 'Environment';

function HadDesktopIcon: Boolean;
begin
  Result := RegValueExists(HKCU, Meta, 'Desktop');
end;

function PathIndex(Paths: TStringList; Dir: String): Integer;
var I: Integer;
begin
  Result := -1;
  for I := Paths.Count - 1 downto 0 do
    if CompareText(RemoveBackslashUnlessRoot(Trim(Paths[I])), Dir) = 0 then begin
      Result := I;
      Exit;
    end;
end;

function UpdatePath(Wanted: Boolean): Boolean;
var Raw, Old, Dir, Updated: String;
    Parts: TStringList;
    I: Integer;
    Owned, Exists: Boolean;
begin
  Result := False;
  Dir := ExpandConstant('{app}\engine');
  Owned := RegQueryStringValue(HKCU, Meta, 'Engine', Old);
  if not Wanted and not Owned then begin Result := True; Exit; end;
  if Wanted and ((Pos(';', Dir) > 0) or (Pos('%', Dir) > 0)) then Exit;
  Raw := '';
  Exists := RegValueExists(HKCU, Env, 'Path');
  if Exists and not RegQueryStringValue(HKCU, Env, 'Path', Raw) then Exit;
  Parts := TStringList.Create;
  try
    Updated := Raw;
    while Pos(';', Updated) > 0 do begin
      I := Pos(';', Updated);
      Parts.Add(Copy(Updated, 1, I-1));
      Delete(Updated, 1, I);
    end;
    if Raw <> '' then Parts.Add(Updated);
    if Owned then begin
      I := PathIndex(Parts, Old);
      if (I >= 0) and Wanted and (CompareText(Old, Dir) = 0) then begin
        Result := True;
        Exit;
      end;
      if I >= 0 then Parts.Delete(I);
    end;
    Owned := Wanted and (PathIndex(Parts, Dir) < 0);
    if Owned then Parts.Add(Dir);
    Updated := '';
    for I := 0 to Parts.Count - 1 do begin
      if I > 0 then Updated := Updated + ';';
      Updated := Updated + Parts[I];
    end;
    if Updated <> Raw then begin
      if Updated = '' then begin
        if not RegDeleteValue(HKCU, Env, 'Path') then Exit;
      end else if not RegWriteExpandStringValue(HKCU, Env, 'Path', Updated) then Exit;
    end;
    if Owned then Result := RegWriteStringValue(HKCU, Meta, 'Engine', Dir)
    else begin
      RegDeleteValue(HKCU, Meta, 'Engine');
      Result := True;
    end;
  finally
    Parts.Free;
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then Exit;
  if WizardIsTaskSelected('desktopicon') then
    RegWriteStringValue(HKCU, Meta, 'Desktop', '1')
  else RegDeleteValue(HKCU, Meta, 'Desktop');
  if not UpdatePath(WizardIsTaskSelected('cli')) then
    SuppressibleMsgBox(CustomMessage('PathError'), mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step <> usPostUninstall then Exit;
  if not UpdatePath(False) then
    SuppressibleMsgBox(CustomMessage('PathError'), mbError, MB_OK, IDOK);
  RegDeleteValue(HKCU, Meta, 'Desktop');
  RegDeleteKeyIfEmpty(HKCU, Meta);
  if not UninstallSilent and FileExists(ExpandConstant('{localappdata}\PszKod Next\settings.json')) then
    if MsgBox(CustomMessage('Reset'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DeleteFile(ExpandConstant('{localappdata}\PszKod Next\settings.json'));
end;
