<#
.SYNOPSIS
Drives the game's built-in test harness (net.minecraft.client.harness): a headless game you script and screenshot.

.DESCRIPTION
The same actions as harness.sh; run ".\tools\harness\harness.ps1 help" for them. README.md next to this file
documents the in-game commands.
#>
param(
    [Parameter(Position = 0)] [string] $Action = 'help',
    [Parameter(Position = 1, ValueFromRemainingArguments = $true)] [string[]] $Rest = @()
)

$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Port = if ($env:HARNESS_PORT) { $env:HARNESS_PORT } else { '25599' }
$Dir = if ($env:HARNESS_DIR) { $env:HARNESS_DIR } else { Join-Path $Root 'harness-run' }
# The workspace is built for Java 25 and runs on it: on the JDK RetroMCP compiles with (javahome in options.cfg), else
# on the java on the PATH. (The Java 8 runtime RetroMCP's setup puts in libraries\runtime cannot run it.) HARNESS_JAVA
# runs the game on another Java; the harness client, from minecraft\bin, stays on the workspace's.
$WorkspaceJava = 'java'
$OptionsFile = Join-Path $Root 'options.cfg'
if (Test-Path $OptionsFile) {
    $Line = Get-Content $OptionsFile | Where-Object { $_.StartsWith('javahome=') } | Select-Object -First 1
    $JavaHome = if ($Line) { $Line.Substring('javahome='.Length).Trim() } else { '' }
    if ($JavaHome -and (Test-Path (Join-Path $JavaHome 'bin\java.exe'))) { $WorkspaceJava = Join-Path $JavaHome 'bin\java.exe' }
}
$Java = if ($env:HARNESS_JAVA) { $env:HARNESS_JAVA } else { $WorkspaceJava }
# On Java 25, LWJGL 3.4 calls native code through the FFM API, and with jdk.internal.misc exported it reads and writes
# memory through the JDK's own Unsafe (its Configuration.MEMORY_BACKEND "unsafe"). Without these it warns at start-up
# and falls back to sun.misc.Unsafe, which Java 25 also warns about. HARNESS_JVM_FLAGS replaces them; "none" runs
# without, for an older Java, such as Java 8 for a build made for it.
$JvmFlags = @('--enable-native-access=ALL-UNNAMED', '--add-exports=java.base/jdk.internal.misc=ALL-UNNAMED')
if ($env:HARNESS_JVM_FLAGS -eq 'none') {
    $JvmFlags = @()
} elseif ($env:HARNESS_JVM_FLAGS) {
    $JvmFlags = -split $env:HARNESS_JVM_FLAGS
}

# LWJGL 3 (tools\setup\lwjgl.tsv) finds its native libraries inside the natives jars on the class path.
$LwjglVersion = '3.4.3'
$Natives = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'natives-windows-arm64' } else { 'natives-windows' }
$Libs = foreach ($module in 'lwjgl', 'lwjgl-glfw', 'lwjgl-opengl', 'lwjgl-openal', 'lwjgl-stb') {
    "libraries\org\lwjgl\$module\$LwjglVersion\$module-$LwjglVersion.jar"
    "libraries\org\lwjgl\$module\$LwjglVersion\$module-$LwjglVersion-$Natives.jar"
}
if ($env:HARNESS_GAME_JAR) {
    # A packaged client, such as a release merged into vanilla by tools\release\Release.java --merge.
    $GameCp = (@($env:HARNESS_GAME_JAR) + $Libs) -join ';'
} else {
    $GameCp = (@('minecraft\bin', 'minecraft\jars\deobfuscated.jar') + $Libs) -join ';'
}
$ClientCp = 'minecraft\bin'
$GameArgs = @('-Xms512M', '-Xmx1G') + $JvmFlags + @('-cp', $GameCp, 'net.minecraft.client.harness.HarnessMain')

function Show-Usage {
    @"
Usage: tools\harness\harness.ps1 <action> [arguments]

  run <script>... [-- <options>]  start the game, run the scripts, write a report and exit:
                                  0 all passed, 1 something failed, 2 the game crashed, 3 timed out
  start [<options>]               start the game in the background; returns when it takes commands
  cmd <command words...>          send one command to the running game and print the reply
  cmd -                           send each line piped in as a command
  shell                           type commands at the running game interactively
  stop                            quit the running game
  status                          whether a game is running here
  log                             the running game's output so far
  build                           recompile the game sources (RetroMCP recompile)
  help                            this text, then the game's own options

Options go to the game, e.g. --window visible, --size 1280x720, --terrain normal, --seed 42, --keep-world.
Files live in $Dir (saves, options, log; screenshots and report.txt under screenshots\).
Environment: HARNESS_DIR (game folder), HARNESS_PORT (default 25599),
HARNESS_GAME_JAR (run this client jar instead of the workspace build, relative to the project root or absolute),
HARNESS_JAVA (the java.exe the game runs on; by default javahome's in options.cfg, else the one on the PATH: Java 25+),
HARNESS_JVM_FLAGS (replaces the flags LWJGL wants on Java 25; "none" for an older Java).
Inside the game, 'help' lists every command: harness.ps1 cmd help
"@
}

function Invoke-Client {
    param([string[]] $ClientArgs, $InputLines = $null)
    Push-Location $Root
    try {
        if ($null -ne $InputLines) {
            $InputLines | & $WorkspaceJava -cp $ClientCp net.minecraft.client.harness.HarnessClient --port $Port @ClientArgs
        } else {
            & $WorkspaceJava -cp $ClientCp net.minecraft.client.harness.HarnessClient --port $Port @ClientArgs
        }
    } finally {
        Pop-Location
    }
}

function Test-Running {
    Invoke-Client -ClientArgs @('--wait', '0', 'status') *> $null
    return $LASTEXITCODE -eq 0
}

function Get-Absolute([string] $Path) {
    if ([System.IO.Path]::IsPathRooted($Path)) { return $Path }
    return Join-Path (Get-Location).Path $Path
}

switch ($Action) {
    'run' {
        $scripts = @()
        $options = @()
        $afterDashes = $false
        foreach ($arg in $Rest) {
            if (-not $afterDashes -and $arg -eq '--') { $afterDashes = $true; continue }
            if ($afterDashes) { $options += $arg } else { $scripts += @('--script', (Get-Absolute $arg)) }
        }
        if ($scripts.Count -eq 0) { Write-Error 'harness.ps1 run: give at least one script'; exit 64 }
        if (Test-Running) { Write-Error "A game is already running on port $Port; stop it first, or set HARNESS_PORT"; exit 2 }
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        Push-Location $Root
        try {
            & $Java @GameArgs --dir $Dir --port $Port @scripts @options
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
        }
        exit $code
    }
    'start' {
        if (Test-Running) { Write-Output "Already running on port $Port"; exit 0 }
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        $log = Join-Path $Dir 'harness.log'
        $errLog = Join-Path $Dir 'harness.err.log'
        # Start-Process takes one argument string; quote each argument so paths with spaces survive.
        $argList = (@($GameArgs) + @('--dir', $Dir, '--port', $Port) + $Rest | ForEach-Object { '"' + ($_ -replace '"', '\"') + '"' }) -join ' '
        $process = Start-Process -FilePath $Java -ArgumentList $argList -WorkingDirectory $Root -WindowStyle Hidden `
            -RedirectStandardOutput $log -RedirectStandardError $errLog -PassThru
        Set-Content -Path (Join-Path $Dir 'harness.pid') -Value $process.Id
        for ($i = 0; $i -lt 240; $i++) {
            if ($process.HasExited) {
                Write-Error 'The game exited during start-up; its output:'
                Get-Content $log, $errLog -Tail 40
                exit 2
            }
            if (Test-Running) {
                Select-String -Path $log -Pattern '^\[harness\] ready' | ForEach-Object { $_.Line }
                exit 0
            }
            Start-Sleep -Milliseconds 500
        }
        Write-Error "The game did not become ready within 2 minutes; see $log"
        exit 3
    }
    'cmd' {
        if ($Rest.Count -eq 0) { Write-Error 'harness.ps1 cmd: give a command, or - to read commands from the pipeline'; exit 64 }
        if ($Rest[0] -eq '-') {
            Invoke-Client -ClientArgs @('--wait', '5') -InputLines @($input)
        } else {
            Invoke-Client -ClientArgs (@('--wait', '5') + $Rest)
        }
        exit $LASTEXITCODE
    }
    'shell' {
        Write-Output "Type commands ('help' lists them); end with Ctrl-Z then Enter."
        Push-Location $Root
        try {
            & $WorkspaceJava -cp $ClientCp net.minecraft.client.harness.HarnessClient --port $Port --wait 5
        } finally {
            Pop-Location
        }
        exit $LASTEXITCODE
    }
    'stop' {
        if (-not (Test-Running)) { Write-Output 'Not running'; exit 0 }
        Invoke-Client -ClientArgs @('quit')
        for ($i = 0; $i -lt 60; $i++) {
            if (-not (Test-Running)) { Write-Output 'Stopped'; exit 0 }
            Start-Sleep -Milliseconds 500
        }
        Write-Error 'Still running after 30 seconds'
        exit 1
    }
    'status' {
        if (Test-Running) { Invoke-Client -ClientArgs @('status'); exit 0 }
        Write-Output "Not running (port $Port)"
        exit 1
    }
    'log' {
        Get-Content (Join-Path $Dir 'harness.log'), (Join-Path $Dir 'harness.err.log') -ErrorAction SilentlyContinue
    }
    'build' {
        Push-Location $Root
        try {
            cmd /c 'java -jar RetroMCP-Java-CLI.jar recompile 2>&1' | Where-Object { $_ -notmatch '^ (Client|Server) ' -and $_ -notmatch '^Changing language' }
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
        }
        exit $code
    }
    { $_ -in 'help', '-h', '--help' } {
        Show-Usage
        Write-Output ''
        Push-Location $Root
        try {
            cmd /c "`"$Java`" -cp $GameCp net.minecraft.client.harness.HarnessMain --help 2>&1"
        } finally {
            Pop-Location
        }
    }
    default {
        Write-Error "Unknown action '$Action'"
        Show-Usage
        exit 64
    }
}
