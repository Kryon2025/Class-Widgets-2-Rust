Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinRect {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    public static string Info(long h) {
        RECT r; GetWindowRect(new IntPtr(h), out r);
        return h + ": " + r.Left + "," + r.Top + " " + (r.Right-r.Left) + "x" + (r.Bottom-r.Top);
    }
    public static void Center(long h) {
        SetWindowPos(new IntPtr(h), new IntPtr(-1), 700, 200, 0, 0, 0x0001 | 0x0010); // TOPMOST + NOACTIVATE? use SHOWWINDOW
    }
}
"@
Write-Output ([WinRect]::Info(4327672))
Write-Output ([WinRect]::Info(4458148))
