# What tests/check/run needs, from nixpkgs, and xmonad, xmonad-contrib and xmonad-extras as setup.sh
# fetches them, with this repo's patches. x86_64 and ARM alike:
#   nix-build tests/check/tools.nix -o tests/check/.tools
let
  pkgs = import (import ../nixpkgs.nix) { };
  h = pkgs.haskell.lib.compose;
  ported = name: url: rev: patch: pkgs.applyPatches {
    inherit name;
    src = builtins.fetchGit { inherit url rev; allRefs = true; };
    patches = [ patch ];
  };
  hp = pkgs.haskell.packages.ghc9124.override {
    overrides = final: prev: {
      xmonad = h.dontCheck (h.dontHaddock (final.callCabal2nix "xmonad"
        (ported "xmonad" "https://github.com/xmonad/xmonad" "4bf95005370805544d565a1b81b82a70cb0f2b3d" ../../patches/xmonad-river.patch) { }));
      xmonad-contrib = h.dontCheck (h.dontHaddock (final.callCabal2nix "xmonad-contrib"
        (ported "xmonad-contrib" "https://github.com/xmonad/xmonad-contrib" "56a97e0d98a27835dd635357573136dd7bdc3f71" ../../patches/xmonad-contrib-river.patch) { }));
      xmonad-extras = h.dontCheck (h.dontHaddock (final.callCabal2nix "xmonad-extras"
        (ported "xmonad-extras" "https://github.com/xmonad/xmonad-extras" "680adc28133bc82196f7f17ac873f6b6b684d8ea" ../../patches/xmonad-extras-river.patch) { }));
    };
  };
  # A keyboard and pointer that stay connected, driven by lines on stdin.
  vinput = pkgs.runCommandCC "vinput" { nativeBuildInputs = [ pkgs.wayland-scanner pkgs.pkg-config ]; buildInputs = [ pkgs.wayland pkgs.libxkbcommon ]; } ''
    k=${../dev/nix/vinput}/virtual-keyboard-unstable-v1.xml; p=${pkgs.wlr-protocols}/share/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml
    wayland-scanner client-header $k vk.h; wayland-scanner private-code $k vk.c
    wayland-scanner client-header $p vp.h; wayland-scanner private-code $p vp.c
    mkdir -p $out/bin; $CC -I. -o $out/bin/vinput ${../dev/nix/vinput}/vinput.c vk.c vp.c $(pkg-config --cflags --libs wayland-client xkbcommon)
  '';
  # A Python with D-Bus, for the made-up player and the stand-in services.
  onBus = pkgs.writeShellScriptBin "desk-python" ''
    export GI_TYPELIB_PATH=${pkgs.glib.out}/lib/girepository-1.0:${pkgs.gobject-introspection}/lib/girepository-1.0
    exec ${pkgs.python3.withPackages (p: [ p.dbus-python p.pygobject3 ])}/bin/python3 "$@"
  '';
  # Both with their own config file: outside NixOS there may be none in /etc.
  ownDaemon = pkgs.writeShellScriptBin "dbus-daemon" ''
    if [ "''${1:-}" = --session ]; then shift; set -- --config-file=${pkgs.dbus}/share/dbus-1/session.conf "$@"; fi
    exec ${pkgs.dbus}/bin/dbus-daemon "$@"
  '';
  ownBus = pkgs.writeShellScriptBin "dbus-run-session" ''
    exec ${pkgs.dbus}/bin/dbus-run-session --dbus-daemon=${pkgs.dbus}/bin/dbus-daemon --config-file=${pkgs.dbus}/share/dbus-1/session.conf "$@"
  '';
in
pkgs.symlinkJoin {
  name = "xmonad-wayland-check";
  paths = [
    (hp.ghcWithPackages (p: [ p.xmonad p.xmonad-contrib p.xmonad-extras ]))
    pkgs.niri pkgs.hyprland pkgs.quickshell pkgs.grim pkgs.wtype pkgs.wlr-randr pkgs.imagemagick pkgs.jq pkgs.ffmpeg-headless pkgs.fish pkgs.ghostty pkgs.starship pkgs.nodejs pkgs.python3
    # the palette: files, emoji, the clipboard
    pkgs.curl pkgs.fd pkgs.unicode-emoji pkgs.wl-clipboard pkgs.cliphist pkgs.inotify-tools
    # the words in a screenshot
    (pkgs.tesseract.override { enableLanguages = [ "eng" ]; })
    # GTK programs in the theme's colours: one of GTK 4, one of GTK 3
    pkgs.zenity pkgs.yad pkgs.adw-gtk3 pkgs.glib.bin pkgs.gsettings-desktop-schemas pkgs.dconf pkgs.dconf.lib
    # a Qt program, and another cursor theme, for minato/checks
    pkgs.qt6Packages.qt6ct pkgs.catppuccin-cursors.mochaDark
    # the programs that take the accent while they are open
    pkgs.git pkgs.btop pkgs.lazygit pkgs.yazi pkgs.atuin pkgs.television pkgs.fzf pkgs.fastfetch pkgs.neovim-unwrapped
    (pkgs.linkFarm "nvim-check" { "share/nvim-check/catppuccin" = pkgs.vimPlugins.catppuccin-nvim; "share/nvim-check/lualine" = pkgs.vimPlugins.lualine-nvim; })
    # The session bus, pgrep and jq. The test desktops run with these libraries on their path, and the host's own
    # versions may not start with them: then the island is never found and every check with a bus fails.
    ownBus ownDaemon pkgs.procps pkgs.jq
    # Utakata: slurp picks an area of the screen, strace shows whether it syncs what it saves.
    pkgs.slurp pkgs.strace
    # sound without speakers, and notifications for the clock
    pkgs.pipewire pkgs.wireplumber pkgs.libnotify
    # Connections: nmcli and bluetoothctl. The shelf: recording the screen, and the first page of a PDF.
    pkgs.networkmanager pkgs.bluez pkgs.wf-recorder pkgs.poppler-utils
    # Watari's tests, and Minato: tests/check/build-minato
    pkgs.cargo pkgs.rustc pkgs.rustfmt pkgs.clippy pkgs.gcc pkgs.pkg-config-unwrapped
  ] ++ builtins.concatMap (p: [ (pkgs.lib.getDev p) (pkgs.lib.getLib p) ]) [ pkgs.libxkbcommon pkgs.wayland pkgs.libinput pkgs.udev pkgs.libgbm pkgs.seatd pkgs.libdrm pkgs.pixman ] ++ [
    # Software rendering for the island and the desktops, only used by the
    # tests, never by the real setup.
    pkgs.mesa pkgs.libglvnd vinput onBus
    pkgs.material-symbols pkgs.nerd-fonts.jetbrains-mono pkgs.inter pkgs.noto-fonts-color-emoji
    (import ./ukiyo-fonts.nix { inherit pkgs; })
  ];
}
