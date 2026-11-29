Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Dpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int nIndex);
}
"@
[Dpi]::SetProcessDPIAware() | Out-Null
# SM_CXSCREEN=0 physical width
Write-Output ('physical: ' + [Dpi]::GetSystemMetrics(0) + 'x' + [Dpi]::GetSystemMetrics(1))
