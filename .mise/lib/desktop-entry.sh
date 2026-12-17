# shellcheck shell=bash

# Installs the packaged desktop app's entry, as a Linux package does, so the desktop opens the sign-in callback
# (ai.lotsa.pairidaeza:/auth) with the executable `$1`. The executable is not quoted in `Exec`: xdg-open on a desktop xdg-utils has no
# own support for (niri, sway, Hyprland) runs the entry's first word as it is written, and a quoted path names no program there. The
# app leaves an entry it did not write in place.
install_desktop_entry() {
	local exe=$1
	local dir=${XDG_DATA_HOME:-$HOME/.local/share}/applications
	if [[ "$exe" =~ [[:space:]\"\'\\\$\`] ]]; then
		echo "the desktop entry cannot start $exe: its path has characters an unquoted Exec cannot hold" >&2
		return 1
	fi
	mkdir -p "$dir"
	cat >"$dir/ai.lotsa.pairidaeza.desktop.new" <<EOF
[Desktop Entry]
Type=Application
Name=Pairidaeza
Exec=$exe %u
TryExec=$exe
StartupWMClass=ai.lotsa.pairidaeza
Terminal=false
Categories=Network;Chat;
MimeType=x-scheme-handler/ai.lotsa.pairidaeza;
EOF
	mv "$dir/ai.lotsa.pairidaeza.desktop.new" "$dir/ai.lotsa.pairidaeza.desktop"
	xdg-mime default ai.lotsa.pairidaeza.desktop x-scheme-handler/ai.lotsa.pairidaeza
}
