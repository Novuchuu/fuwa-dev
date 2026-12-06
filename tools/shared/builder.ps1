# the app build window: the friendly face of build-all.bat (double-click build-all.bat to open it).
# Type the version, press Build, and it makes the Windows installer and the signed Android APK in
# release\<version>\ (with SHA256SUMS.txt and SHA256SUMS.txt.minisig), showing the steps instead of a console. Optionally it also updates
# the app on this PC with the new installer. The full output goes to tools\last-build-log.txt.
# Same look as tools\updater.ps1.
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
    $log = Join-Path $tools 'last-build-log.txt'
    $installDir = if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA $script:AppName } else { '' }
}
$VersionPattern = '^\d{1,3}\.\d{1,3}\.\d{1,3}$'

# Which step build-all.bat has reached, from the end of its output. Never moves backwards.
function Get-Phase([string]$tail, [int]$current) {
    $index = $current
    if ($index -lt 1 -and $tail -match '\[2/3\]') { $index = 1 }
    if ($index -lt 2 -and $tail -match '\[3/3\]') { $index = 2 }
    if ($index -lt 3 -and $tail -match 'Done\. In release') { $index = 3 }
    $message = switch ($index) {
        0 { 'Getting the packages ready.' }
        1 {
            $crates = [regex]::Matches($tail, 'Compiling (\S+)')
            if ($crates.Count) { 'Building the Windows app. This is the slow part (' + $crates[$crates.Count - 1].Groups[1].Value + ').' }
            else { 'Building the Windows app. This is the slow part.' }
        }
        2 { 'Building the Android app. Its log is apk\build-log.txt.' }
        default { 'Putting everything in the release folder.' }
    }
    [pscustomobject]@{ Index = $index; Message = $message }
}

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

# The version the app's files say (app\package.json).
function Get-AppVersion {
    $json = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $app 'package.json')
    $m = [regex]::Match($json, '"version"\s*:\s*"([^"]+)"')
    if ($m.Success) { $m.Groups[1].Value } else { '' }
}

# Set the version everywhere tools\bump-version.py does: package.json, package-lock.json (its own two entries),
# tauri.conf.json and Cargo.toml's [package]. Only the first match in each, so dependencies are never touched.
function Set-AppVersion([string]$v) {
    if ($v -notmatch $VersionPattern) { throw "Not a version: $v" }
    $utf8 = New-Object Text.UTF8Encoding $false
    $edits = @(
        @{ File = 'app\package.json'; Pattern = '("version"\s*:\s*")[^"]+(")'; Count = 1 },
        @{ File = 'app\package-lock.json'; Pattern = '("version"\s*:\s*")[^"]+(")'; Count = 2 },
        @{ File = 'app\src-tauri\tauri.conf.json'; Pattern = '("version"\s*:\s*")[^"]+(")'; Count = 1 },
        @{ File = 'app\src-tauri\Cargo.toml'; Pattern = '(?m)(^version\s*=\s*")[^"]+(")'; Count = 1 }
    )
    foreach ($e in $edits) {
        $path = Join-Path $root $e.File
        if (-not (Test-Path -LiteralPath $path)) { continue }
        $text = [IO.File]::ReadAllText($path)
        $re = New-Object Text.RegularExpressions.Regex($e.Pattern)
        $text = $re.Replace($text, ('${1}' + $v + '${2}'), $e.Count)
        [IO.File]::WriteAllText($path, $text, $utf8)
    }
}

# Shortcuts in the project folder with the app icon, that open these windows with no console at all:
# The shortcut name is the name in fuwa-app.json. Remade every time this
# window opens, so they keep pointing at the right place if the folder moves.
function Update-Shortcuts {
    $ico = Join-Path $app 'src-tauri\icons\icon.ico'
    $sh = New-Object -ComObject WScript.Shell
    foreach ($s in @(
        @{ Name = "Build $($script:AppName)"; Script = 'builder.ps1'; Desc = 'Build the Windows installer and the Android app for a release' },
        @{ Name = "Update $($script:AppName) on this PC"; Script = 'updater.ps1'; Desc = "Rebuild $($script:AppName) from this folder and install it on this PC" }
    )) {
        $lnk = $sh.CreateShortcut((Join-Path $root ($s.Name + '.lnk')))
        $lnk.TargetPath = Join-Path $env:WINDIR 'System32\conhost.exe'
        $lnk.Arguments = '--headless powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + (Join-Path $tools $s.Script) + '"'
        $lnk.WorkingDirectory = $root
        if (Test-Path -LiteralPath $ico) { $lnk.IconLocation = $ico + ',0' }
        $lnk.Description = $s.Desc
        $lnk.Save()
    }
}

if ($SelfTest) {
    $a = Get-Phase "  [1/3] Packages`nadded 1 package" 0
    $b = Get-Phase "  [2/3] Windows installer`n   Compiling serde v1.0.0`n   Compiling tauri v2.9.0" $a.Index
    $c = Get-Phase "  [3/3] Android APK (details in apk\build-log.txt)" $b.Index
    $d = Get-Phase "  Done. In release\0.3.1:" $c.Index
    "{0}|{1}|{2}|{3}" -f $a.Index, $b.Index, $c.Index, $d.Index
    $b.Message
    '0.3.1' -match $VersionPattern
    '0.3.1; del x' -match $VersionPattern
    return
}

try {
    try { Update-Shortcuts } catch { }
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

    $xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="Build __APP_NAME__" Width="470" SizeToContent="Height" WindowStartupLocation="CenterScreen"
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
                <Setter TargetName="Face" Property="Opacity" Value="0.85"/>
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
        <StackPanel Margin="14,0,0,0" VerticalAlignment="Center" Width="330">
          <TextBlock x:Name="Heading" Text="Build __APP_NAME__" FontFamily="Yu Mincho, Georgia, Segoe UI" FontSize="21" Foreground="#2C2B36"/>
          <TextBlock x:Name="Sub" Text="The Windows installer and the Android app, ready to share." FontSize="12.5" Foreground="#5F5D6E" TextWrapping="Wrap" Margin="0,3,0,0"/>
        </StackPanel>
      </StackPanel>

      <StackPanel x:Name="AskPanel" Margin="0,20,0,0">
        <TextBlock Text="Version" FontSize="12.5" FontWeight="SemiBold" Foreground="#2C2B36"/>
        <Border CornerRadius="12" BorderBrush="#D9D9E2" BorderThickness="1" Background="#FFFFFF" Margin="0,6,0,0" Padding="10,4">
          <TextBox x:Name="VerBox" FontSize="18" BorderThickness="0" Background="Transparent" Foreground="#2C2B36" MaxLength="11"/>
        </Border>
        <TextBlock x:Name="Where" FontSize="12" Foreground="#5F5D6E" Margin="2,6,0,0" TextWrapping="Wrap"/>
        <CheckBox x:Name="InstallBox" IsChecked="True" Margin="0,14,0,0" FontSize="12.5" Foreground="#2C2B36"
                  Content="Also update __APP_NAME__ on this PC when it's built"/>
      </StackPanel>

      <StackPanel x:Name="RunPanel" Visibility="Collapsed">
        <ProgressBar x:Name="Bar" Height="8" Margin="0,20,0,6" Minimum="0" Maximum="100" IsIndeterminate="True" Foreground="#4C7D67" Background="#DCEBE3" BorderThickness="0"/>
        <Grid Margin="0,0,0,14">
          <TextBlock x:Name="Eta" FontSize="12" Foreground="#5F5D6E" HorizontalAlignment="Left"/>
          <TextBlock x:Name="Pct" FontSize="12" Foreground="#5F5D6E" HorizontalAlignment="Right"/>
        </Grid>
        <StackPanel x:Name="Steps"/>
        <TextBox x:Name="Details" Visibility="Collapsed" Height="150" IsReadOnly="True" FontFamily="Consolas" FontSize="11"
                 TextWrapping="NoWrap" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Auto"
                 Margin="0,14,0,0" Padding="6" Background="#F1F2F5" BorderBrush="#D9D9E2" Foreground="#2C2B36"/>
      </StackPanel>

      <StackPanel Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,18,0,0">
        <Button x:Name="DetailsBtn" Content="Show details" Visibility="Collapsed"/>
        <Button x:Name="FolderBtn" Content="Open the folder" Visibility="Collapsed"/>
        <Button x:Name="CloseBtn" Content="Cancel"/>
        <Button x:Name="GoBtn" Content="Build" Background="#4C7D67" Foreground="#FFFFFF"/>
      </StackPanel>
    </StackPanel>
  </Border>
</Window>
'@
$xaml = $xaml.Replace('__APP_NAME__', $script:AppName)

    $win = [Windows.Markup.XamlReader]::Parse($xaml)
    $ui = @{}
    foreach ($n in 'Icon', 'Heading', 'Sub', 'AskPanel', 'VerBox', 'Where', 'InstallBox', 'RunPanel', 'Bar', 'Eta', 'Pct', 'Steps', 'Details', 'DetailsBtn', 'FolderBtn', 'CloseBtn', 'GoBtn') { $ui[$n] = $win.FindName($n) }

    $iconPath = Join-Path $app 'src-tauri\icons\128x128.png'
    if (Test-Path -LiteralPath $iconPath) {
        $bmp = New-Object System.Windows.Media.Imaging.BitmapImage
        $bmp.BeginInit(); $bmp.CacheOption = 'OnLoad'; $bmp.UriSource = New-Object System.Uri($iconPath); $bmp.EndInit()
        $ui.Icon.Source = $bmp
        # The same picture in the title bar and on the taskbar.
        $win.Icon = $bmp
    }
    $brush = New-Object System.Windows.Media.BrushConverter

    $current = Get-AppVersion
    $ui.VerBox.Text = $current
    function Show-Where {
        $v = $ui.VerBox.Text.Trim()
        if ($v -notmatch $VersionPattern) {
            $ui.Where.Text = 'Three numbers with dots, like 0.3.1.'
            $ui.Where.Foreground = $brush.ConvertFromString('#A4473F')
            $ui.GoBtn.IsEnabled = $false
            return
        }
        $ui.GoBtn.IsEnabled = $true
        $ui.Where.Foreground = $brush.ConvertFromString('#5F5D6E')
        $text = "It goes in release\$v"
        if (Test-Path -LiteralPath (Join-Path $root "release\$v")) { $text += ' (already there: it will be replaced)' }
        if ($v -ne $current) { $text += ". The app files say $current; building sets them to $v." } else { $text += '.' }
        $ui.Where.Text = $text
    }
    Show-Where
    $ui.VerBox.Add_TextChanged({ Show-Where })

    $script:steps = @('Getting packages', 'Building the Windows app', 'Building the Android app', 'Into the release folder')
    $script:rows = @()
    function Set-Step([int]$current, [bool]$failed = $false) {
        for ($i = 0; $i -lt $script:rows.Count; $i++) {
            if ($i -lt $current) { $mark = [char]0x2713; $color = '#4C7D67' }
            elseif ($i -eq $current) { $mark = if ($failed) { [char]0x00D7 } else { [char]0x25CF }; $color = if ($failed) { '#A4473F' } else { '#2C2B36' } }
            else { $mark = [char]0x25CB; $color = '#9A98A8' }
            $script:rows[$i].Text = "$mark  " + $script:steps[$i]
            $script:rows[$i].Foreground = $brush.ConvertFromString($color)
            $script:rows[$i].FontWeight = if ($i -eq $current) { 'SemiBold' } else { 'Normal' }
        }
    }

    $script:state = 'ask'
    $script:phase = 0
    $script:proc = $null
    $script:inst = $null
    $script:ver = ''
    $script:testKey = $false

    # ---------- progress and time left ----------
    # How long each step took (seconds), kept in tools\build-times.json and averaged with each new build. Until
    # there has been a build, the times are guesses. Steps: packages, Windows app, Android app, release folder, install.
    $timesPath = Join-Path $tools 'build-times.json'
    $script:expect = @(40.0, 300.0, 240.0, 5.0, 20.0)
    $script:guessing = $true
    try {
        if (Test-Path -LiteralPath $timesPath) {
            $saved = @(Get-Content -Raw -LiteralPath $timesPath | ConvertFrom-Json)
            for ($i = 0; $i -lt 5 -and $i -lt $saved.Count; $i++) { if ([double]$saved[$i] -gt 0) { $script:expect[$i] = [double]$saved[$i] } }
            $script:guessing = $false
        }
    } catch { }
    $script:took = @(0.0, 0.0, 0.0, 0.0, 0.0)
    $script:shownPhase = -1
    $script:phaseStart = Get-Date
    $script:started = Get-Date

    # A step began (or, with -1, the last one ended): note how long the one before took.
    function Note-Phase([int]$index) {
        if ($index -eq $script:shownPhase) { return }
        $now = Get-Date
        if ($script:shownPhase -ge 0 -and $script:shownPhase -lt 5) { $script:took[$script:shownPhase] = ($now - $script:phaseStart).TotalSeconds }
        $script:shownPhase = $index
        $script:phaseStart = $now
    }
    function Format-Left([double]$sec) {
        if ($sec -lt 45) { return 'Almost done' }
        if ($sec -lt 90) { return 'About a minute left' }
        return 'About ' + [Math]::Round($sec / 60) + ' minutes left'
    }
    function Show-Progress {
        if ($script:shownPhase -lt 0) { return }
        $n = $script:rows.Count
        $cur = [Math]::Min($script:shownPhase, $n - 1)
        $inStep = ((Get-Date) - $script:phaseStart).TotalSeconds
        $before = 0.0; for ($i = 0; $i -lt $cur; $i++) { $before += $script:expect[$i] }
        $after = 0.0; for ($i = $cur + 1; $i -lt $n; $i++) { $after += $script:expect[$i] }
        # A step running longer than last time stretches its own share, so the bar slows down instead of stopping.
        $share = [Math]::Max($script:expect[$cur], $inStep / 0.9)
        $total = $before + $share + $after
        $pct = [Math]::Min(99, 100 * ($before + $inStep) / $total)
        $ui.Bar.IsIndeterminate = $false
        $ui.Bar.Value = $pct
        $ui.Pct.Text = [string][Math]::Floor($pct) + '%'
        $ui.Eta.Text = (Format-Left ($total - $before - $inStep)) + $(if ($script:guessing) { ' (a guess, this first time)' } else { '' })
    }
    function Save-Times {
        try {
            $out = @()
            for ($i = 0; $i -lt 5; $i++) {
                $v = $script:expect[$i]
                if ($script:took[$i] -gt 0) { $v = if ($script:guessing) { $script:took[$i] } else { ($script:expect[$i] + $script:took[$i]) / 2 } }
                $out += [Math]::Round($v, 1)
            }
            Set-Content -LiteralPath $timesPath -Value (ConvertTo-Json -InputObject $out -Compress) -Encoding UTF8
        } catch { }
    }

    function Fail([string]$why) {
        $script:state = 'failed'
        Set-Step $script:phase $true
        $ui.Heading.Text = 'The build did not finish'
        $ui.Sub.Text = $why
        $ui.Bar.IsIndeterminate = $false; $ui.Bar.Value = 0
        $ui.Eta.Text = ''; $ui.Pct.Text = ''
        $ui.Details.Text = Read-LogTail $log 6000
        $ui.Details.Visibility = 'Visible'; $ui.Details.ScrollToEnd()
        $ui.DetailsBtn.Visibility = 'Collapsed'
        $ui.CloseBtn.Content = 'Close'; $ui.CloseBtn.Visibility = 'Visible'
    }
    function Finish {
        $script:state = 'done'
        Note-Phase -1
        Save-Times
        Set-Step $script:rows.Count
        $ui.Bar.IsIndeterminate = $false; $ui.Bar.Value = 100
        $ui.Pct.Text = '100%'
        $mins = [Math]::Round(((Get-Date) - $script:started).TotalMinutes)
        $ui.Eta.Text = if ($mins -lt 1) { 'Took under a minute' } elseif ($mins -eq 1) { 'Took about a minute' } else { "Took about $mins minutes" }
        $ui.Heading.Text = "$($script:AppName) $($script:ver) is ready " + [char]0x2740
        $ui.Sub.Text = "In release\$($script:ver): the Windows installer, the Android app, SHA256SUMS.txt and SHA256SUMS.txt.minisig."
        if ($script:testKey) {
            $ui.Sub.Text += ' The Android app is signed with the TEST key (signing\ is missing), so don''t share it.'
            $ui.Sub.Foreground = $brush.ConvertFromString('#A4473F')
        }
        $ui.DetailsBtn.Visibility = 'Collapsed'; $ui.Details.Visibility = 'Collapsed'
        $ui.FolderBtn.Visibility = 'Visible'
        $ui.CloseBtn.Content = 'Close'; $ui.CloseBtn.Visibility = 'Visible'
    }

    $win.Add_MouseLeftButtonDown({ try { $win.DragMove() } catch { } })
    $ui.DetailsBtn.Add_Click({
        if ($ui.Details.Visibility -eq 'Visible') { $ui.Details.Visibility = 'Collapsed'; $ui.DetailsBtn.Content = 'Show details' }
        else { $ui.Details.Visibility = 'Visible'; $ui.DetailsBtn.Content = 'Hide details' }
    })
    $ui.FolderBtn.Add_Click({ Start-Process explorer.exe -ArgumentList ('"' + (Join-Path $root "release\$($script:ver)") + '"') })
    $ui.CloseBtn.Add_Click({
        if ($script:state -eq 'build' -and $script:proc -and -not $script:proc.HasExited) {
            Start-Process taskkill.exe -ArgumentList '/PID', $script:proc.Id, '/T', '/F' -WindowStyle Hidden
        }
        $win.Close()
    })
    $win.Add_KeyDown({ param($s, $e) if ($e.Key -eq 'Return' -and $script:state -eq 'ask' -and $ui.GoBtn.IsEnabled) { $ui.GoBtn.RaiseEvent((New-Object System.Windows.RoutedEventArgs([System.Windows.Controls.Primitives.ButtonBase]::ClickEvent))) } })

    $ui.GoBtn.Add_Click({
        $v = $ui.VerBox.Text.Trim()
        if ($v -notmatch $VersionPattern) { return }
        try {
            if ($v -ne $current) { Set-AppVersion $v }
        } catch { $ui.Where.Text = 'Could not set the version: ' + $_.Exception.Message; return }
        $script:ver = $v
        if ($ui.InstallBox.IsChecked) { $script:steps += "Updating $($script:AppName) on this PC" }
        foreach ($name in $script:steps) {
            $t = New-Object System.Windows.Controls.TextBlock
            $t.FontSize = 13; $t.Margin = '0,3,0,3'
            [void]$ui.Steps.Children.Add($t)
            $script:rows += $t
        }
        $ui.AskPanel.Visibility = 'Collapsed'
        $ui.GoBtn.Visibility = 'Collapsed'
        $ui.RunPanel.Visibility = 'Visible'
        $ui.DetailsBtn.Visibility = 'Visible'
        $ui.Heading.Text = "Building $($script:AppName) $v"
        $ui.Sub.Text = 'This takes a while (longest the first time). You can keep using your PC.'
        Set-Step 0
        $script:started = Get-Date
        Note-Phase 0
        Show-Progress

        $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
        if (Test-Path -LiteralPath $cargoBin) { $env:PATH = $cargoBin + ';' + $env:PATH }
        Set-Content -LiteralPath $log -Value '' -Encoding UTF8
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = $env:ComSpec
        $psi.Arguments = '/d /c ""' + (Join-Path $root 'build-all.bat') + '" nopause > "' + $log + '" 2>&1"'
        $psi.WorkingDirectory = $root
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $script:proc = [System.Diagnostics.Process]::Start($psi)
        $script:state = 'build'
    })

    $timer = New-Object System.Windows.Threading.DispatcherTimer
    $timer.Interval = [TimeSpan]::FromMilliseconds(700)
    $timer.Add_Tick({
        try {
            if ($script:state -eq 'build') {
                $tail = Read-LogTail $log
                $p = Get-Phase $tail $script:phase
                $script:phase = $p.Index
                Set-Step $script:phase
                Note-Phase $script:phase
                Show-Progress
                $ui.Sub.Text = $p.Message
                if ($ui.Details.Visibility -eq 'Visible') { $ui.Details.Text = $tail; $ui.Details.ScrollToEnd() }
                if ($script:proc.HasExited) {
                    $code = $script:proc.ExitCode
                    if ($code -ne 0 -and $code -ne 3) { Fail 'Something went wrong (details below). Nothing in the release folder was changed.'; return }
                    $script:testKey = ($code -eq 3)
                    $setup = Join-Path $root "release\$($script:ver)\$($script:AppSlug)-$($script:ver)-setup.exe"
                    if (-not (Test-Path -LiteralPath $setup)) { Fail "The build finished, but release\$($script:ver) has no installer."; return }
                    if (-not $ui.InstallBox.IsChecked) { Finish; return }
                    $script:phase = 4
                    Set-Step 4
                    Note-Phase 4
                    Show-Progress
                    $ui.Sub.Text = "Updating $($script:AppName) on this PC."
                    $script:wasInstalled = [bool](Find-Exe $installDir)
                    Get-Process -Name $script:AppSlug -ErrorAction SilentlyContinue | Stop-Process -Force
                    # Already installed: update quietly. First time: the installer shows its own window.
                    if ($script:wasInstalled) { $script:inst = Start-Process -FilePath $setup -ArgumentList '/S' -PassThru }
                    else { $script:inst = Start-Process -FilePath $setup -PassThru }
                    $ui.CloseBtn.Visibility = 'Collapsed'
                    $script:state = 'install'
                }
            }
            elseif ($script:state -eq 'install') {
                Show-Progress
                if ($script:inst.HasExited) {
                    $exe = Find-Exe $installDir
                    if ($exe) { Start-Process -FilePath $exe }
                    Finish
                }
            }
        } catch { Fail $_.Exception.Message }
    })
    $timer.Start()
    [void]$ui.VerBox.Focus()
    $ui.VerBox.SelectAll()
    [void]$win.ShowDialog()
    $timer.Stop()
}
catch {
    try { Add-Content -LiteralPath $log -Value ("`r`nBuild window error: " + $_.Exception.Message) } catch { }
    try {
        Add-Type -AssemblyName PresentationFramework
        [void][System.Windows.MessageBox]::Show("The $($script:AppName) build window could not start:`n`n" + $_.Exception.Message + "`n`n""build-all.bat console"" does the same job in a console window.", $script:AppName)
    } catch { }
}
