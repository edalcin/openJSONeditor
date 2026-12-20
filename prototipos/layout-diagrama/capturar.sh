#!/bin/bash
# Uso: capturar.sh <saida.png> <espera_ms> <arquivo.json> [opções do protótipo]
# Abre o protótipo, espera, fotografa a janela (PrintWindow) e fecha.
EXE=C:/Users/EDalcin/AppData/Local/Temp/claude/s/549334128527/scratchpad/target/release/prototipo-layout.exe
CAP=C:/Users/EDalcin/AppData/Local/Temp/claude/s/549334128527/scratchpad/captura.ps1
saida=$1; espera=$2; shift 2
"$EXE" "$@" 2>>"${saida%.png}.log" &
pid=$!
sleep $(awk "BEGIN{print $espera/1000}")
wpid=$(powershell.exe -NoProfile -Command "(Get-Process prototipo-layout | Select-Object -First 1).Id" | tr -d '\r')
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$CAP" -saida "$(cygpath -w "$saida")" -id "$wpid"
kill $pid 2>/dev/null; taskkill //F //PID $wpid >/dev/null 2>&1
cat "${saida%.png}.log"; rm -f "${saida%.png}.log"
