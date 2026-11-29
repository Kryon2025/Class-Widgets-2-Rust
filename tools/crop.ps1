Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile('C:\Users\Kryon\AppData\Local\Temp\cw2-screenshot.png')
$rect = New-Object System.Drawing.Rectangle 820, 30, 980, 80
$crop = $src.Clone($rect, $src.PixelFormat)
$big = New-Object System.Drawing.Bitmap 1960, 160
$g = [System.Drawing.Graphics]::FromImage($big)
$g.InterpolationMode = 'NearestNeighbor'
$g.DrawImage($crop, 0, 0, 1960, 160)
$big.Save('C:\Users\Kryon\AppData\Local\Temp\cw2-bar.png')
Write-Output 'saved'
