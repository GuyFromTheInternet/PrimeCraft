@echo off
setlocal
rem Starts PrimeCraft from the workspace build (minecraft\bin), without RetroMCP's applet launcher.
cd /d "%~dp0"

rem The game is built for Java 25 and runs on it: the JDK RetroMCP compiles with (javahome in options.cfg), else the
rem java on the PATH. (The Java 8 runtime RetroMCP's setup puts in libraries\runtime cannot run it.)
set "JAVA=java"
set "JAVAHOME="
if exist options.cfg for /f "usebackq tokens=1,* delims==" %%A in ("options.cfg") do if "%%A"=="javahome" set "JAVAHOME=%%B"
if defined JAVAHOME if exist "%JAVAHOME%\bin\java.exe" set "JAVA=%JAVAHOME%\bin\java.exe"

rem Our compiled classes, shaders and textures first, then the original jar for everything not rewritten, then LWJGL
rem 3.4.3 (tools\setup\lwjgl.tsv) with its natives. Only these: libraries\ also holds b1.7.3's LWJGL 2, whose classes
rem have the same names.
set "N=natives-windows"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "N=natives-windows-arm64"
set "L=libraries\org\lwjgl"
set "CP=minecraft\bin;minecraft\jars\deobfuscated.jar"
set "CP=%CP%;%L%\lwjgl\3.4.3\lwjgl-3.4.3.jar;%L%\lwjgl\3.4.3\lwjgl-3.4.3-%N%.jar"
set "CP=%CP%;%L%\lwjgl-glfw\3.4.3\lwjgl-glfw-3.4.3.jar;%L%\lwjgl-glfw\3.4.3\lwjgl-glfw-3.4.3-%N%.jar"
set "CP=%CP%;%L%\lwjgl-opengl\3.4.3\lwjgl-opengl-3.4.3.jar;%L%\lwjgl-opengl\3.4.3\lwjgl-opengl-3.4.3-%N%.jar"
set "CP=%CP%;%L%\lwjgl-openal\3.4.3\lwjgl-openal-3.4.3.jar;%L%\lwjgl-openal\3.4.3\lwjgl-openal-3.4.3-%N%.jar"
set "CP=%CP%;%L%\lwjgl-stb\3.4.3\lwjgl-stb-3.4.3.jar;%L%\lwjgl-stb\3.4.3\lwjgl-stb-3.4.3-%N%.jar"

rem On Java 25, LWJGL calls native code through the FFM API, and with jdk.internal.misc exported it reads and writes
rem memory through the JDK's own Unsafe. Without these flags it warns at start-up and falls back to sun.misc.Unsafe.
"%JAVA%" -Xms512M -Xmx2G --enable-native-access=ALL-UNNAMED --add-exports=java.base/jdk.internal.misc=ALL-UNNAMED -cp "%CP%" net.minecraft.client.Minecraft %*
endlocal
