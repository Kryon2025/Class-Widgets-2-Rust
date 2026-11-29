Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile('C:\Users\Kryon\AppData\Local\Temp\cw2-screenshot.png')
$rect = [System.Drawing.Rectangle]::new($src.Width - 400, $src.Height - 90, 400, 90)
$crop = $src.Clone($rect, $src.PixelFormat)
$big = [System.Drawing.Bitmap]::new(1200, 270)
$g = [System.Drawing.Graphics]::FromImage($big)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.DrawImage($crop, 0, 0, 1200, 270)
$big.Save('C:\Users\Kryon\AppData\Local\Temp\cw2-tray.png')
Write-Output 'saved'
