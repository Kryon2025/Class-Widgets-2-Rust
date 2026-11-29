Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class WinEnum {
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
    [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr hWnd, StringBuilder sb, int max);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    public static List<string> List() {
        var res = new List<string>();
        EnumWindows((h, l) => {
            var sb = new StringBuilder(256);
            GetWindowText(h, sb, 256);
            var t = sb.ToString();
            if (t.Length > 0 && IsWindowVisible(h)) res.Add(h.ToInt64() + "|" + t);
            return true;
        }, IntPtr.Zero);
        return res;
    }
    public static void Raise(string title) {
        EnumWindows((h, l) => {
            var sb = new StringBuilder(256);
            GetWindowText(h, sb, 256);
            if (sb.ToString() == title) {
                ShowWindow(h, 9);
                BringWindowToTop(h);
                SetForegroundWindow(h);
                return false;
            }
            return true;
        }, IntPtr.Zero);
    }
}
"@
[WinEnum]::List() | ForEach-Object { Write-Output $_ }
