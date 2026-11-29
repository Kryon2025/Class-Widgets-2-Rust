Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile('C:\Users\Kryon\AppData\Local\Temp\cw2-screenshot.png')
$rect = [System.Drawing.Rectangle]::new(700, 200, 660, 720)
$crop = $src.Clone($rect, $src.PixelFormat)
$crop.Save('C:\Users\Kryon\AppData\Local\Temp\cw2-settings.png')
Write-Output 'saved'
