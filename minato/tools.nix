# What minato/check needs beyond tests/check/tools.nix: programs for screens, night light, idle
# time, recording and X11, a browser (checks/browser), and the portal and PipeWire to share a
# screen with it (checks/portal).
#   nix-build minato/tools.nix -o minato/.tools
let pkgs = import (import ../tests/nixpkgs.nix) { };
in pkgs.symlinkJoin {
  name = "minato-check";
  paths = [ pkgs.wlopm pkgs.gammastep pkgs.kanshi pkgs.swayidle pkgs.wayland-utils pkgs.wf-recorder pkgs.xwayland-satellite pkgs.xwayland pkgs.xterm pkgs.xwininfo pkgs.xprop pkgs.xclip pkgs.catppuccin-cursors.mochaDark
    pkgs.xdg-desktop-portal pkgs.xdg-desktop-portal-wlr pkgs.pipewire pkgs.wireplumber pkgs.dbus pkgs.firefox-esr ];
}
