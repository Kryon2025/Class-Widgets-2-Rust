Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinByHandle {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    public static string Raise(long h) {
        IntPtr p = new IntPtr(h);
        if (!IsWindow(p)) return h + ":gone";
        ShowWindow(p, 9); BringWindowToTop(p); SetForegroundWindow(p);
        return h + ":raised";
    }
}
"@
foreach ($h in @(131832, 262808, 4327672)) { Write-Output ([WinByHandle]::Raise($h)) }
