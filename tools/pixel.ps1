Add-Type -AssemblyName System.Drawing
$bmp = [System.Drawing.Bitmap]::FromFile('C:\Users\Kryon\AppData\Local\Temp\cw2-screenshot.png')
$pts = @(@(838,70), @(965,67), @(975,60), @(860,55))
foreach ($p in $pts) {
  $c = $bmp.GetPixel($p[0], $p[1])
  Write-Output ("{0},{1} = #{2:X2}{3:X2}{4:X2}" -f $p[0], $p[1], $c.R, $c.G, $c.B)
}
$bmp.Dispose()
