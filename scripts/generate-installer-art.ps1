Add-Type -AssemblyName System.Drawing

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$assets = Join-Path $root "assets"
New-Item -ItemType Directory -Force -Path $assets | Out-Null

Add-Type -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;

public static class YamiInstallerArt
{
    public static void Create(string path, int width, int height, bool small)
    {
        using (var bitmap = new Bitmap(width, height, PixelFormat.Format24bppRgb))
        using (var g = Graphics.FromImage(bitmap))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Color.FromArgb(20, 18, 31));

            var rect = new Rectangle(0, 0, width, height);
            using (var bg = new LinearGradientBrush(
                rect,
                Color.FromArgb(35, 29, 62),
                Color.FromArgb(15, 14, 25),
                55f))
            {
                g.FillRectangle(bg, rect);
            }

            using (var glow = new SolidBrush(Color.FromArgb(34, 139, 120, 220)))
                g.FillEllipse(glow, width * 0.18f, height * 0.08f, width * 0.9f, height * 0.42f);

            float unit = small ? width * 0.48f : width * 0.34f;
            float moonX = small ? (width - unit) / 2f : (width - unit) / 2f;
            float moonY = small ? (height - unit) / 2f : height * 0.18f;
            using (var moon = new SolidBrush(Color.FromArgb(198, 184, 255)))
            using (var cut = new SolidBrush(Color.FromArgb(27, 22, 45)))
            {
                g.FillEllipse(moon, moonX, moonY, unit, unit);
                g.FillEllipse(cut, moonX + unit * 0.32f, moonY - unit * 0.10f, unit * 0.82f, unit * 0.82f);
            }

            using (var star = new SolidBrush(Color.FromArgb(226, 216, 255)))
            {
                float sx = small ? width * 0.72f : width * 0.69f;
                float sy = small ? height * 0.23f : height * 0.19f;
                g.FillEllipse(star, sx, sy, small ? 2.2f : 3.2f, small ? 2.2f : 3.2f);
                g.FillEllipse(star, sx - (small ? 7 : 13), sy + (small ? 13 : 24), small ? 1.5f : 2.2f, small ? 1.5f : 2.2f);
            }

            if (!small)
            {
                using (var titleFont = new Font("Segoe UI", 17f, FontStyle.Bold, GraphicsUnit.Pixel))
                using (var subFont = new Font("Segoe UI", 8.5f, FontStyle.Regular, GraphicsUnit.Pixel))
                using (var taglineFont = new Font("Segoe UI", 7.2f, FontStyle.Regular, GraphicsUnit.Pixel))
                using (var white = new SolidBrush(Color.FromArgb(245, 241, 255)))
                using (var muted = new SolidBrush(Color.FromArgb(185, 174, 216)))
                using (var accent = new SolidBrush(Color.FromArgb(173, 154, 245)))
                {
                    float left = 18f;
                    float top = height * 0.56f;
                    g.DrawString("Yami", titleFont, white, left, top);
                    g.DrawString("Browser", titleFont, accent, left, top + 24f);
                    g.DrawString("A quieter way to explore.", subFont, white, left, top + 61f);
                    g.DrawString("BEAUTIFUL  ·  FAST  ·  LIGHTWEIGHT", taglineFont, muted, left, height - 31f);
                    using (var line = new Pen(Color.FromArgb(115, 155, 133, 218), 1f))
                        g.DrawLine(line, left, height - 45f, width - left, height - 45f);
                }
            }

            bitmap.Save(path, ImageFormat.Bmp);
        }
    }
}
"@

[YamiInstallerArt]::Create((Join-Path $assets "installer-sidebar.bmp"), 164, 314, $false)
[YamiInstallerArt]::Create((Join-Path $assets "installer-header.bmp"), 55, 55, $true)
Write-Host "Created branded Yami Browser installer artwork."
