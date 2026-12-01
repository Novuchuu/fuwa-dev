# the app updater window.
# Rebuilds the desktop app from the project folder, installs it over the old copy and opens it again,
# showing a small window with the steps instead of a console. Started by the app's Install bat,
# "Update desktop app.bat" and by Settings > Updates inside the app.
# The full build output goes to tools\last-update-log.txt. tools\install-plain.bat is the old console version,
# kept for troubleshooting.
param([string]$AppRoot, [switch]$SelfTest)

$ErrorActionPreference = 'Stop'
if (-not $SelfTest) {
    if (-not $AppRoot) { throw 'Pass -AppRoot, the app folder.' }
    $root = (Resolve-Path -LiteralPath $AppRoot).Path
    $manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'fuwa-app.json') | ConvertFrom-Json
    $script:AppName = [string]$manifest.name
    $script:AppSlug = [string]$manifest.slug
    $app = Join-Path $root 'app'
    $tools = Join-Path $root 'tools'
    $log = Join-Path $tools 'last-update-log.txt'
    $nsis = Join-Path $app 'src-tauri\target\release\bundle\nsis'
    $installDir = if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA $script:AppName } else { '' }
}

$StepNames = @('Getting the interface ready', 'Compiling the app', 'Packaging the installer', 'Installing')

# Which step the build has reached, judged from the end of its output. Never moves backwards.
function Get-Phase([string]$tail, [int]$current) {
    $index = $current
    if ($index -lt 1 -and $tail -match 'Compiling \S|Downloading crates|Finished .?release|Blocking waiting') { $index = 1 }
    if ($index -lt 2 -and $tail -match 'makensis|Running candle|bundle\\nsis|Finished \d+ bundle') { $index = 2 }
    $message = switch ($index) {
        0 { 'Getting the interface ready.' }
        1 {
            $crates = [regex]::Matches($tail, 'Compiling (\S+)')
            if ($crates.Count) { 'Compiling the app. This is the slow part (' + $crates[$crates.Count - 1].Groups[1].Value + ').' }
            else { 'Compiling the app. This is the slow part.' }
        }
        default { 'Packaging the installer.' }
    }
    [pscustomobject]@{ Index = $index; Message = $message }
}

# The last part of the log, read while the build is still writing to it.
function Read-LogTail([string]$path, [int]$bytes = 24000) {
    if (-not (Test-Path -LiteralPath $path)) { return '' }
    $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite')
    try {
        if ($stream.Length -gt $bytes) { [void]$stream.Seek(-$bytes, 'End') }
        $reader = New-Object System.IO.StreamReader($stream)
        return $reader.ReadToEnd()
    } finally { $stream.Dispose() }
}

function Find-Exe([string]$dir) {
    foreach ($name in "$($script:AppSlug).exe", "$($script:AppName).exe") {
        if ($dir) { $p = Join-Path $dir $name; if (Test-Path -LiteralPath $p) { return $p } }
    }
    return $null
}

if ($SelfTest) {
    $a = Get-Phase "vite v8 building for production...`n transforming..." 0
    $b = Get-Phase "   Compiling serde v1.0.0`n   Compiling tauri v2.9.0" $a.Index
    $c = Get-Phase "    Finished ``release`` profile`n        Info Running makensis.exe to produce bundle\nsis\x-setup.exe" $b.Index
    $d = Get-Phase "nothing interesting" $c.Index
    "{0}|{1}|{2}|{3}" -f $a.Index, $b.Index, $c.Index, $d.Index
    $b.Message
    $tmp = [System.IO.Path]::GetTempFileName(); Set-Content -LiteralPath $tmp -Value ('x' * 30000 + 'END'); (Read-LogTail $tmp 10).Trim(); Remove-Item $tmp
    return
}

try {
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

    $xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="__APP_NAME__" Width="460" SizeToContent="Height" WindowStartupLocation="CenterScreen"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent" ResizeMode="NoResize"
        FontFamily="Segoe UI" UseLayoutRounding="True">
  <Window.Resources>
    <Style TargetType="Button">
      <Setter Property="Background" Value="#FFFFFF"/>
      <Setter Property="Foreground" Value="#2C2B36"/>
      <Setter Property="Margin" Value="8,0,0,0"/>
      <Setter Property="FontSize" Value="12.5"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="Face" CornerRadius="15" Background="{TemplateBinding Background}" BorderBrush="#D9D9E2" BorderThickness="1" Padding="16,6">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True">
                <Setter TargetName="Face" Property="Background" Value="#DCEBE3"/>
              </Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
  </Window.Resources>
  <Border Margin="18" CornerRadius="18" Background="#FBFBFD" BorderBrush="#D9D9E2" BorderThickness="1" Padding="26,24,26,20">
    <Border.Effect>
      <DropShadowEffect BlurRadius="24" ShadowDepth="4" Opacity="0.18" Color="#2C2B36"/>
    </Border.Effect>
    <StackPanel>
      <StackPanel Orientation="Horizontal">
        <Image x:Name="Icon" Width="54" Height="54"/>
        <StackPanel Margin="14,0,0,0" VerticalAlignment="Center" Width="320">
          <TextBlock x:Name="Heading" Text="Updating __APP_NAME__" FontFamily="Yu Mincho, Georgia, Segoe UI" FontSize="21" Foreground="#2C2B36"/>
          <TextBlock x:Name="Sub" Text="Starting." FontSize="12.5" Foreground="#5F5D6E" TextWrapping="Wrap" Margin="0,3,0,0"/>
        </StackPanel>
      </StackPanel>
      <ProgressBar x:Name="Bar" Height="6" Margin="0,20,0,16" IsIndeterminate="True" Foreground="#4C7D67" Background="#DCEBE3" BorderThickness="0"/>
      <StackPanel x:Name="Steps"/>
      <TextBox x:Name="Details" Visibility="Collapsed" Height="150" IsReadOnly="True" FontFamily="Consolas" FontSize="11"
               TextWrapping="NoWrap" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Auto"
               Margin="0,14,0,0" Padding="6" Background="#F1F2F5" BorderBrush="#D9D9E2" Foreground="#2C2B36"/>
      <StackPanel Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,18,0,0">
        <Button x:Name="DetailsBtn" Content="Show details"/>
        <Button x:Name="LogBtn" Content="Open full log" Visibility="Collapsed"/>
        <Button x:Name="CloseBtn" Content="Cancel"/>
      </StackPanel>
    </StackPanel>
  </Border>
</Window>
'@
$xaml = $xaml.Replace('__APP_NAME__', $script:AppName)

    $win = [Windows.Markup.XamlReader]::Parse($xaml)
    $ui = @{}
    foreach ($n in 'Icon', 'Heading', 'Sub', 'Bar', 'Steps', 'Details', 'DetailsBtn', 'LogBtn', 'CloseBtn') { $ui[$n] = $win.FindName($n) }

    $iconPath = Join-Path $app 'src-tauri\icons\128x128.png'
    if (Test-Path -LiteralPath $iconPath) {
        $bmp = New-Object System.Windows.Media.Imaging.BitmapImage
        $bmp.BeginInit(); $bmp.CacheOption = 'OnLoad'; $bmp.UriSource = New-Object System.Uri($iconPath); $bmp.EndInit()
        $ui.Icon.Source = $bmp
        # The same picture in the title bar and on the taskbar.
        $win.Icon = $bmp
    }

    $wasInstalled = [bool](Find-Exe $installDir)
    if (-not $wasInstalled) { $ui.Heading.Text = "Installing $($script:AppName)" }

    $rows = @()
    foreach ($name in $StepNames) {
        $t = New-Object System.Windows.Controls.TextBlock
        $t.FontSize = 13; $t.Margin = '0,3,0,3'
        [void]$ui.Steps.Children.Add($t)
        $rows += $t
    }
    $brush = New-Object System.Windows.Media.BrushConverter
    function Set-Step([int]$current, [bool]$failed = $false) {
        for ($i = 0; $i -lt $rows.Count; $i++) {
            if ($i -lt $current) { $mark = [char]0x2713; $color = '#4C7D67' }
            elseif ($i -eq $current) { $mark = if ($failed) { [char]0x00D7 } else { [char]0x25CF }; $color = if ($failed) { '#A4473F' } else { '#2C2B36' } }
            else { $mark = [char]0x25CB; $color = '#9A98A8' }
            $rows[$i].Text = "$mark  " + $StepNames[$i]
            $rows[$i].Foreground = $brush.ConvertFromString($color)
            $rows[$i].FontWeight = if ($i -eq $current) { 'SemiBold' } else { 'Normal' }
        }
    }

    $script:state = 'build'
    $script:phase = 0
    $script:proc = $null
    $script:inst = $null
    $script:closeAt = $null

    function Stop-Bar { $ui.Bar.IsIndeterminate = $false; $ui.Bar.Value = 100 }
    function Fail([string]$why) {
        $script:state = 'failed'
        Set-Step $script:phase $true
        $ui.Heading.Text = 'The update did not finish'
        $ui.Sub.Text = $why + ' Your installed app has not been changed.'
        $ui.Bar.IsIndeterminate = $false; $ui.Bar.Value = 0
        $ui.Details.Text = Read-LogTail $log 6000
        $ui.Details.Visibility = 'Visible'; $ui.Details.ScrollToEnd()
        $ui.DetailsBtn.Visibility = 'Collapsed'
        if (Test-Path -LiteralPath $log) { $ui.LogBtn.Visibility = 'Visible' }
        $ui.CloseBtn.Content = 'Close'
    }

    $win.Add_MouseLeftButtonDown({ try { $win.DragMove() } catch { } })
    $ui.DetailsBtn.Add_Click({
        if ($ui.Details.Visibility -eq 'Visible') { $ui.Details.Visibility = 'Collapsed'; $ui.DetailsBtn.Content = 'Show details' }
        else { $ui.Details.Visibility = 'Visible'; $ui.DetailsBtn.Content = 'Hide details' }
    })
    $ui.LogBtn.Add_Click({ Start-Process notepad.exe -ArgumentList ('"' + $log + '"') })
    $ui.CloseBtn.Add_Click({
        if ($script:state -eq 'build' -and $script:proc -and -not $script:proc.HasExited) {
            # Stop the build and everything it started.
            Start-Process taskkill.exe -ArgumentList '/PID', $script:proc.Id, '/T', '/F' -WindowStyle Hidden
        }
        $win.Close()
    })

    Set-Step 0

    # The tools the build needs. Rust installs into the user profile, which a freshly started program may not have on its PATH yet.
    $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
    if (Test-Path -LiteralPath $cargoBin) { $env:PATH = $cargoBin + ';' + $env:PATH }
    $missing = $null
    if (-not (Get-Command npm -ErrorAction SilentlyContinue)) { $missing = 'Node.js was not found. Install it from nodejs.org, then try again.' }
    elseif (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $missing = 'Rust was not found. Install it from rustup.rs, then try again.' }
    else {
        # The shared Fuwa code lives next to this folder (Documents\fuwa-core). Fetch it once if it isn't there.
        $core = Join-Path (Split-Path -Parent $root) 'fuwa-core'
        if (-not (Test-Path -LiteralPath (Join-Path $core 'src'))) {
            if (Get-Command gh -ErrorAction SilentlyContinue) { & gh repo clone Novuchuu/fuwa-core $core 2>$null | Out-Null }
            if (-not (Test-Path -LiteralPath (Join-Path $core 'src'))) { $missing = 'fuwa-core is missing. Put the fuwa-core folder next to this one (Documents\fuwa-core), then try again.' }
        }
    }

    if ($missing) { Fail $missing }
    else {
        Set-Content -LiteralPath $log -Value '' -Encoding UTF8
        $build = 'npm run tauri build -- --bundles nsis'
        if (-not (Test-Path -LiteralPath (Join-Path $app 'node_modules\.bin\tauri.cmd'))) { $build = 'npm ci && ' + $build }
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = $env:ComSpec
        $psi.Arguments = '/d /c "(' + $build + ') > "' + $log + '" 2>&1"'
        $psi.WorkingDirectory = $app
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $script:proc = [System.Diagnostics.Process]::Start($psi)
    }

    $timer = New-Object System.Windows.Threading.DispatcherTimer
    $timer.Interval = [TimeSpan]::FromMilliseconds(700)
    $timer.Add_Tick({
        try {
            if ($script:state -eq 'build') {
                $tail = Read-LogTail $log
                $p = Get-Phase $tail $script:phase
                $script:phase = $p.Index
                Set-Step $script:phase
                $ui.Sub.Text = $p.Message
                if ($ui.Details.Visibility -eq 'Visible') { $ui.Details.Text = $tail; $ui.Details.ScrollToEnd() }
                if ($script:proc.HasExited) {
                    if ($script:proc.ExitCode -ne 0) { Fail 'The build stopped with an error (details below).'; return }
                    $setup = Get-ChildItem -LiteralPath $nsis -Filter '*-setup.exe' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
                    if (-not $setup) { Fail 'The build finished but no installer was produced.'; return }
                    Copy-Item -LiteralPath $setup.FullName -Destination (Join-Path $root "$($script:AppName) Setup.exe") -Force
                    Get-Process -Name $script:AppSlug -ErrorAction SilentlyContinue | Stop-Process -Force
                    $script:phase = 3
                    Set-Step 3
                    if ($wasInstalled) {
                        $ui.Sub.Text = 'Installing the new version.'
                        $script:inst = Start-Process -FilePath $setup.FullName -ArgumentList '/S' -PassThru
                    } else {
                        $ui.Sub.Text = 'Follow the installer window to finish.'
                        $script:inst = Start-Process -FilePath $setup.FullName -PassThru
                    }
                    $ui.CloseBtn.Visibility = 'Collapsed'
                    $script:state = 'install'
                }
            }
            elseif ($script:state -eq 'install') {
                if ($script:inst.HasExited) {
                    Set-Step 4
                    Stop-Bar
                    $exe = Find-Exe $installDir
                    if ($exe) {
                        $ui.Heading.Text = "$($script:AppName) is up to date"
                        $ui.Sub.Text = 'Opening it now.'
                        if ($wasInstalled) { Start-Process -FilePath $exe }
                    } else {
                        $ui.Heading.Text = 'Installer closed'
                        $ui.Sub.Text = "$($script:AppName) was not installed. Run this again when you are ready."
                    }
                    $ui.DetailsBtn.Visibility = 'Collapsed'; $ui.Details.Visibility = 'Collapsed'
                    $ui.CloseBtn.Content = 'Close'; $ui.CloseBtn.Visibility = 'Visible'
                    $script:closeAt = (Get-Date).AddSeconds(4)
                    $script:state = 'done'
                }
            }
            elseif ($script:state -eq 'done') {
                if ((Get-Date) -ge $script:closeAt) { $win.Close() }
            }
        } catch { Fail $_.Exception.Message }
    })
    $timer.Start()
    [void]$win.ShowDialog()
    $timer.Stop()
}
catch {
    try { Add-Content -LiteralPath $log -Value ("`r`nUpdater window error: " + $_.Exception.Message) } catch { }
    try {
        Add-Type -AssemblyName PresentationFramework
        [void][System.Windows.MessageBox]::Show("The $($script:AppName) updater could not start:`n`n" + $_.Exception.Message + "`n`ntools\install-plain.bat does the same job in a console window.", $script:AppName)
    } catch { }
}
