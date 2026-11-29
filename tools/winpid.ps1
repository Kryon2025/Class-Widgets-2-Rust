Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class WinPid {
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
    [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr hWnd, StringBuilder sb, int max);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    public static List<string> ListFor(uint target) {
        var res = new List<string>();
        EnumWindows((h, l) => {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (pid == target) {
                var sb = new StringBuilder(256); GetWindowText(h, sb, 256);
                res.Add(h.ToInt64() + "|vis=" + IsWindowVisible(h) + "|" + sb.ToString());
            }
            return true;
        }, IntPtr.Zero);
        return res;
    }
}
"@
$proc = Get-Process cw2-app -ErrorAction SilentlyContinue | Select-Object -First 1
if ($proc) {
    Write-Output ('pid=' + $proc.Id)
    [WinPid]::ListFor([uint32]$proc.Id) | ForEach-Object { Write-Output $_ }
} else { Write-Output 'no process' }
