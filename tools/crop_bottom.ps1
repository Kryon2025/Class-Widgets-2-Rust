Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile('C:\Users\Kryon\AppData\Local\Temp\cw2-screenshot.png')
Write-Output ($src.Width.ToString() + 'x' + $src.Height.ToString())
$rect = [System.Drawing.Rectangle]::new(0, $src.Height - 50, $src.Width, 50)
$crop = $src.Clone($rect, $src.PixelFormat)
$big = [System.Drawing.Bitmap]::new($src.Width, 150)
$g = [System.Drawing.Graphics]::FromImage($big)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.DrawImage($crop, 0, 0, $src.Width, 150)
$big.Save('C:\Users\Kryon\AppData\Local\Temp\cw2-bottom.png')
Write-Output 'saved'
