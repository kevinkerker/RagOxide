#!/bin/sh
# Netzprobe für E60-mac: startet einen Befehl und fragt während des Laufs alle
# 100 ms mit `lsof -nP -i -a -p <pids>` die Netzverbindungen des Prozesses und
# aller seiner Nachfahren ab. Jede gesehene Zeile steht am Ende im Bericht;
# Verbindungen zur eigenen Maschine (127.0.0.1, ::1, localhost) sind erlaubt.
#
#   kb-index/tools/netzprobe.sh cargo test -p kb-index --locked --offline
#   kb-index/tools/netzprobe.sh target/release/examples/measure 5000
#
# Exit-Code: 0 ohne Verbindung nach außen, 1 mit, sonst der des Befehls.
# Grenze: Verbindungen, die kürzer als ein Abfrageschritt bestehen, können fehlen.

set -u

if [ "$#" -eq 0 ]; then
    echo "usage: $0 <command> [args...]" >&2
    exit 2
fi

seen=$(mktemp -t netzprobe)
trap 'rm -f "$seen"' EXIT

descendants() {
    for child in $(pgrep -P "$1"); do
        echo "$child"
        descendants "$child"
    done
}

started=$(date +%s)
"$@" &
root=$!
polls=0
while kill -0 "$root" 2>/dev/null; do
    pids=$(printf '%s\n' "$root" $(descendants "$root") | paste -sd, -)
    lsof -nP -i -a -p "$pids" 2>/dev/null | sed 1d >>"$seen"
    polls=$((polls + 1))
    sleep 0.1
done
wait "$root"
status=$?

lines=$(sort -u "$seen")
# NAME (Spalte 9) ist `a:port`, `a:port->b:port` oder `*:port`; eine Zeile zählt
# nach außen, wenn ein Ende weder Loopback noch `*` ist.
outside=$(printf '%s\n' "$lines" | awk 'NF >= 9 {
    n = split($9, ends, "->")
    for (i = 1; i <= n; i++) {
        host = ends[i]
        sub(/:[^:]*$/, "", host)
        if (host != "*" && host != "127.0.0.1" && host != "[::1]" && host != "localhost") {
            print
            next
        }
    }
}')
echo "netzprobe: $polls Abfragen in $(($(date +%s) - started)) s, Befehl endete mit $status" >&2
if [ -n "$lines" ]; then
    echo "netzprobe: gesehene Verbindungen:" >&2
    printf '%s\n' "$lines" >&2
else
    echo "netzprobe: keine Verbindung gesehen" >&2
fi
if [ -n "$outside" ]; then
    echo "netzprobe: Verbindung nach außen" >&2
    exit 1
fi
exit "$status"
