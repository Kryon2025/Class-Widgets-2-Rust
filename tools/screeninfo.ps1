Add-Type -AssemblyName System.Windows.Forms
$b = [System.Windows.Forms.SystemInformation]::VirtualScreen
Write-Output ('virtual: ' + $b.X + ',' + $b.Y + ' ' + $b.Width + 'x' + $b.Height)
$d = [System.Windows.Forms.Screen]::PrimaryScreen
Write-Output ('primary: ' + $d.Bounds.Width + 'x' + $d.Bounds.Height + ' scaling=' + [System.Windows.Forms.Screen]::PrimaryScreen.Bounds)
