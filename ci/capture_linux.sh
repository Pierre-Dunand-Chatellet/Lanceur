#!/bin/sh
openbox > /dev/null 2>&1 &
sleep 2
./target/release/lanceur > "$RUNNER_TEMP/lanceur.log" 2>&1 &
pid=$!
sleep 10
if kill -0 $pid 2>/dev/null; then echo "L appli tourne toujours apres 10 s"; else echo "L APPLI S EST ARRETEE"; cat "$RUNNER_TEMP/lanceur.log"; exit 1; fi
fen=$(xdotool search --name Lanceur | head -1)
eval "$(xdotool getwindowgeometry --shell "$fen")"
import -window root "$1-steam.png"
xdotool mousemove --window "$fen" $((WIDTH - 110)) 38 click 1; sleep 2
import -window root "$1-amis.png"
xdotool key Escape; sleep 1
xdotool mousemove --window "$fen" 32 148 click 1; sleep 3
import -window root "$1-profil.png"
xdotool mousemove --window "$fen" 32 96 click 1; sleep 2
xdotool windowfocus "$fen" 2>/dev/null || true
sleep 1
xdotool type --delay 150 ka; sleep 3
import -window root "$1-recherche.png"
kill -0 $pid 2>/dev/null && echo "toujours vivante apres les clics et la frappe" || { echo "L APPLI S EST ARRETEE PENDANT LES CLICS"; exit 1; }
kill $pid
