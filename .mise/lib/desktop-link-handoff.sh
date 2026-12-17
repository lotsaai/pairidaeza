#!/usr/bin/env bash
# The sign-in callback's way into the packaged desktop app, as a browser on a person's desktop sends it: the browser runs xdg-open
# with the link, xdg-open finds the app's desktop entry and starts its executable with the link, and that hands it to the app
# already running. Runs in a session of its own (X display, D-Bus session bus, XDG directories), so nothing of the user's desktop
# is read or changed. Fails when any step does not happen.
set -euo pipefail

app=${1:?the packaged executable}
callback='ai.lotsa.pairidaeza:/auth?code=handoff&state=handoff'
session=$(mktemp -d)
export XDG_DATA_HOME=$session/data XDG_CONFIG_HOME=$session/config XDG_CACHE_HOME=$session/cache XDG_STATE_HOME=$session/state
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME"
# A desktop xdg-utils has no own support for (niri, sway, Hyprland): xdg-open reads the desktop entry itself.
export XDG_CURRENT_DESKTOP=niri
unset WAYLAND_DISPLAY DESKTOP_SESSION GNOME_DESKTOP_SESSION_ID KDE_FULL_SESSION
export GDK_BACKEND=x11

# shellcheck source=SCRIPTDIR/desktop-entry.sh
source "$(dirname "$0")/desktop-entry.sh"
install_desktop_entry "$app"

"$app" &
app_pid=$!
trap 'kill "$app_pid"; wait "$app_pid" || true; rm -rf "$session"' EXIT

owner() { busctl --user list --no-pager --no-legend --acquired | rg '^ai\.lotsa\.pairidaeza\s' || true; }
for _ in $(seq 1 120); do
	[[ -n "$(owner)" ]] && break
	kill -0 "$app_pid"
	sleep 0.25
done
[[ -n "$(owner)" ]] || {
	echo "the app never claimed ai.lotsa.pairidaeza on the session bus" >&2
	exit 1
}
echo "the app runs and owns ai.lotsa.pairidaeza"
echo "its desktop entry:"
cat "$XDG_DATA_HOME/applications/ai.lotsa.pairidaeza.desktop"

if ! xdg-open "$callback"; then
	echo "xdg-open could not open the sign-in callback: a browser that hands it over the same way never reaches the app" >&2
	exit 1
fi
kill -0 "$app_pid"
owners=$(owner)
[[ $(wc -l <<<"$owners") -eq 1 && "$owners" == *" $app_pid "* ]] || {
	echo "the callback did not go to the running app; owners of ai.lotsa.pairidaeza now: $owners" >&2
	exit 1
}
echo "xdg-open handed the sign-in callback to the running app"
