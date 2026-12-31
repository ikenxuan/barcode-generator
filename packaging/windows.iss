#define ProductName "条码生成器"
#define ProductVersion GetFileProductVersionString(BargenBinary)

[Setup]
AppId=io.github.ikenxuan.bargen
AppName={#ProductName}
AppVersion={#ProductVersion}
AppVerName={#ProductName} {#ProductVersion}
AppPublisher=ikenxuan
AppPublisherURL=https://github.com/ikenxuan/barcode-generator
AppUpdatesURL=https://github.com/ikenxuan/barcode-generator/releases
VersionInfoVersion={#GetVersionNumbersString(BargenBinary)}
VersionInfoProductTextVersion={#ProductVersion}
VersionInfoDescription={#ProductName}安装程序
DefaultDirName={autopf}\Bargen
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UsePreviousPrivileges=no
MinVersion=10.0
#if Arch == "x64"
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#elif Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
  #error Unsupported Windows architecture
#endif
OutputDir=..\artifacts
OutputBaseFilename=Bargen-{#ProductVersion}-windows-{#Arch}-setup
SetupIconFile=..\icons\icon.ico
UninstallDisplayName={#ProductName}
UninstallDisplayIcon={app}\bargen.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern dynamic windows11 hidebevels
WizardBackColor=#F5F7FA
WizardBackColorDynamicDark=#202327
WizardSmallImageFile=..\icons\128x128.png
WizardSmallImageFileDynamicDark=..\icons\128x128.png
WizardSmallImageBackColor=none
WizardSmallImageBackColorDynamicDark=none
WizardImageFile=..\icons\icon.png
WizardImageFileDynamicDark=..\icons\icon.png
WizardImageBackColor=none
WizardImageBackColorDynamicDark=none
WizardSizePercent=110
DisableDirPage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes

[Languages]
Name: "zhCN"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[LangOptions]
DialogFontName=Microsoft YaHei UI
DialogFontSize=10
WelcomeFontName=Microsoft YaHei UI

[Messages]
PrivilegesRequiredOverrideTitle=安装{#ProductName}
PrivilegesRequiredOverrideInstruction=为谁安装{#ProductName}？
PrivilegesRequiredOverrideText2=安装位置和快捷方式将根据你的选择调整。
PrivilegesRequiredOverrideCurrentUserRecommended=仅为当前用户安装（推荐）(&M)
PrivilegesRequiredOverrideAllUsers=为所有用户安装（需要管理员权限）(&A)
WizardSelectDir=安装{#ProductName}
SelectDirDesc=从表格批量生成条形码和二维码，导出为 Excel 或 PNG。
SelectDirBrowseLabel=安装位置
DiskSpaceMBLabel=所需磁盘空间：[mb] MB
ButtonWizardBrowse=浏览(&R)…
ButtonNext=安装(&I)
FinishedHeadingLabel={#ProductName}已安装
FinishedLabel=你可以从开始菜单打开{#ProductName}。
FinishedLabelNoIcons=你可以从安装目录打开{#ProductName}。
ConfirmUninstall=确认卸载 %1 吗？%n%n卸载时将自动关闭正在运行的{#ProductName}。请先保存未导出的更改。

[Files]
Source: "{#BargenBinary}"; DestDir: "{app}"; DestName: "bargen.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\fonts\OFL.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#ProductName}"; Filename: "{app}\bargen.exe"
Name: "{autodesktop}\{#ProductName}"; Filename: "{app}\bargen.exe"; Check: WantDesktopIcon

[InstallDelete]
Type: files; Name: "{autodesktop}\{#ProductName}.lnk"; Check: RemoveDesktopIcon

[Run]
Filename: "{app}\bargen.exe"; Description: "打开{#ProductName}"; Flags: nowait postinstall skipifsilent

[Code]
const
  GpuiWindowClass = 'Zed::Window';
  PROCESS_QUERY_LIMITED_INFORMATION = $1000;
  WM_CLOSE = $0010;

var
  DesktopIcon: TNewCheckBox;

procedure InitializeWizard;
var
  TextLeft, IconSize: Integer;
begin
  with WizardForm do begin
    ClientHeight := ClientHeight - ScaleY(86);
    IconSize := ScaleY(44);
    WizardSmallBitmapImage.SetBounds(InnerNotebook.Left, ScaleY(12), IconSize, IconSize);
    TextLeft := WizardSmallBitmapImage.Left + IconSize + ScaleX(14);
    PageNameLabel.Font.Size := 14;
    PageNameLabel.SetBounds(TextLeft, ScaleY(8), MainPanel.Width - TextLeft - InnerNotebook.Left, ScaleY(26));
    PageDescriptionLabel.SetBounds(TextLeft, ScaleY(36), PageNameLabel.Width, ScaleY(22));
    SelectDirBitmapImage.Visible := False;
    if IsAdminInstallMode then
      SelectDirLabel.Caption := '为所有用户安装，快捷方式将添加到公共开始菜单。'
    else
      SelectDirLabel.Caption := '仅为当前用户（' + GetUserNameString + '）安装，快捷方式将添加到个人开始菜单。';
    SelectDirLabel.SetBounds(0, ScaleY(30), SelectDirPage.Width, ScaleY(20));
    SelectDirBrowseLabel.Font.Style := [fsBold];
    SelectDirBrowseLabel.Top := ScaleY(8);
    DirEdit.Top := ScaleY(55);
    DirBrowseButton.Top := DirEdit.Top + (DirEdit.Height - DirBrowseButton.Height) div 2;
  end;
  DesktopIcon := TNewCheckBox.Create(WizardForm);
  with DesktopIcon do begin
    Parent := WizardForm.SelectDirPage;
    Left := WizardForm.DirEdit.Left;
    Top := WizardForm.DirEdit.Top + WizardForm.DirEdit.Height + ScaleY(16);
    Width := Parent.ClientWidth;
    Caption := ExpandConstant('{cm:CreateDesktopIcon}');
    Checked := GetPreviousData('DesktopIcon', '1') = '1';
  end;
  with WizardForm.WizardBitmapImage2 do begin
    IconSize := Width div 2;
    SetBounds(Width div 4, (Height - IconSize) div 2, IconSize, IconSize);
  end;
  with WizardForm do begin
    FinishedHeadingLabel.Top := WizardBitmapImage2.Top - ScaleY(14);
    FinishedLabel.Top := FinishedHeadingLabel.Top + FinishedHeadingLabel.Height;
  end;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectDir then
    WizardForm.ActiveControl := WizardForm.NextButton;
end;

function WantDesktopIcon: Boolean;
begin
  Result := DesktopIcon.Checked;
end;

function RemoveDesktopIcon: Boolean;
begin
  Result := not WantDesktopIcon and (GetPreviousData('DesktopIcon', '0') = '1');
end;

procedure RegisterPreviousData(PreviousDataKey: Integer);
begin
  SetPreviousData(PreviousDataKey, 'DesktopIcon', IntToStr(Ord(DesktopIcon.Checked)));
end;

function FindWindowEx(Parent, After: HWND; ClassName: String; Title: NativeInt): HWND;
  external 'FindWindowExW@user32.dll stdcall uninstallonly';
function GetWindowThreadProcessId(Window: HWND; var ProcessId: DWORD): DWORD;
  external 'GetWindowThreadProcessId@user32.dll stdcall uninstallonly';
function OpenProcess(Access: DWORD; Inherit: BOOL; ProcessId: DWORD): THandle;
  external 'OpenProcess@kernel32.dll stdcall uninstallonly';
function QueryFullProcessImageName(Process: THandle; Flags: DWORD; Name: String; var Size: DWORD): BOOL;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall uninstallonly';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall uninstallonly';

procedure CloseBargenWindows(const ExePath: String);
var
  Window, NextWindow: HWND;
  ProcessId, Size: DWORD;
  Process: THandle;
  ImagePath: String;
begin
  NextWindow := FindWindowEx(0, 0, GpuiWindowClass, 0);
  while NextWindow <> 0 do begin
    Window := NextWindow;
    NextWindow := FindWindowEx(0, Window, GpuiWindowClass, 0);
    if GetWindowThreadProcessId(Window, ProcessId) = 0 then Continue;
    Process := OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, ProcessId);
    if Process = 0 then Continue;
    try
      Size := 32768;
      SetLength(ImagePath, Size);
      if QueryFullProcessImageName(Process, 0, ImagePath, Size) then begin
        SetLength(ImagePath, Size);
        if PathSame(PathConvertSuperToNormal(ImagePath), ExePath) then begin
          LogFmt('Requesting Bargen shutdown (PID %d).', [ProcessId]);
          PostMessage(Window, WM_CLOSE, 0, 0);
        end;
      end;
    finally
      CloseHandle(Process);
    end;
  end;
end;

function ExeInUse(const ExePath: String): Boolean;
var
  Stream: TFileStream;
begin
  Result := False;
  if not FileExists(ExePath) then Exit;
  try
    Stream := TFileStream.Create(ExePath, fmOpenWrite or fmShareExclusive);
    Stream.Free;
  except
    Result := True;
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  ExePath: String;
  Attempt: Integer;
begin
  if Step <> usUninstall then Exit;
  ExePath := PathConvertSuperToNormal(ExpandConstant('{app}\bargen.exe'));
  while ExeInUse(ExePath) do begin
    for Attempt := 1 to 50 do begin
      if Attempt mod 10 = 1 then CloseBargenWindows(ExePath);
      Sleep(100);
      if not ExeInUse(ExePath) then Exit;
    end;
    Log('Bargen is still in use. Uninstall paused before removing files.');
    if UninstallSilent then Abort;
    if SuppressibleMsgBox('主程序仍被占用。请关闭{#ProductName}后重试，或取消卸载。',
        mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then Abort;
  end;
end;
