@echo off
setlocal
pushd "%~dp0..\.."
if not exist "violet.cmd" (
    echo This shortcut needs the Windows VioletOS development workspace.
    echo See README.md for the standalone build.
    goto failed
)
call violet.cmd emulator start
if errorlevel 1 goto failed
call violet.cmd app run flowerpod
if errorlevel 1 (
    echo Install FlowerPod with "violet.cmd app dev flowerpod" after running tools\prepare.py.
    goto failed
)
call violet.cmd emulator view
if errorlevel 1 goto failed
popd
exit /b 0
:failed
popd
pause
exit /b 1
