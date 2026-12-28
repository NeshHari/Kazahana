# What building utakata needs, for a machine without it:
#   nix-build utakata/tools.nix -o ~/utakata-tools
let pkgs = import (import ../tests/nixpkgs.nix) { };
in pkgs.symlinkJoin {
  name = "utakata-tools";
  # libxkbcommon reads the keyboard's own layout; slurp selects a part of the screen, tesseract reads the words in it. Everything else is Rust.
  paths = [ pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt pkgs.gcc pkgs.pkg-config-unwrapped pkgs.libxkbcommon.dev pkgs.libxkbcommon.out pkgs.slurp
    (pkgs.tesseract.override { enableLanguages = [ "eng" ]; }) ];
}
