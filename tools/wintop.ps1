Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinTop2 {
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    public static void TopMost(long h) {
        SetWindowPos(new IntPtr(h), new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002);
    }
}
"@
[WinTop2]::TopMost(4393208)
Write-Output 'topmost'
