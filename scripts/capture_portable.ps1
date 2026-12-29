param([int]$AppId, [string]$Image, [string]$Version)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class VoiceCapture {
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,int flags);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd,out Rect r);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd,out int pid);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [StructLayout(LayoutKind.Sequential)] public struct Rect {public int x,y,w,h;}
}
'@
[void][VoiceCapture]::SetProcessDPIAware()
# Older portable builds used the unversioned title.
$titles = @('VintageVoice', "VintageVoice $Version")
$app = Get-Process -Id $AppId
for ($i=0; $i -lt 100; $i++) {
    $app.Refresh()
    if ($app.HasExited) { throw 'GUI exited before capture' }
    if ($app.MainWindowTitle -in $titles) { break }
    Start-Sleep -Milliseconds 100
}
if ($app.MainWindowTitle -notin $titles) { throw 'VintageVoice window missing' }
Start-Sleep -Milliseconds 1400
$hwnd = $app.MainWindowHandle
$owner = 0
[void][VoiceCapture]::GetWindowThreadProcessId($hwnd,[ref]$owner)
if ($owner -ne $AppId) { throw 'Unexpected window owner' }
$rect = New-Object VoiceCapture+Rect
if (![VoiceCapture]::GetClientRect($hwnd,[ref]$rect)) { throw 'Client area unavailable' }
$bitmap = New-Object Drawing.Bitmap($rect.w,$rect.h)
try {
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $dc = $graphics.GetHdc()
        try {
            if (![VoiceCapture]::PrintWindow($hwnd,$dc,3)) { throw 'PrintWindow failed' }
        } finally { $graphics.ReleaseHdc($dc) }
    } finally { $graphics.Dispose() }
    $bitmap.Save($Image,[Drawing.Imaging.ImageFormat]::Png)
} finally { $bitmap.Dispose() }
$mods = $app.Modules
if (!$mods.Count) { throw 'Cannot inspect DLLs' }
Write-Output "Modules: $($mods.Count)"
foreach ($m in $mods) {
    if (!$m.FileName.StartsWith($env:WINDIR+'\',[StringComparison]::OrdinalIgnoreCase)) {
        Write-Output $m.ModuleName
    }
}
if (!$app.CloseMainWindow()) { throw 'Cannot close test window' }
