# What it takes to build Minato, from the same nixpkgs as tests/check/tools.nix:
#   nix-shell minato/shell.nix --run 'cargo build --release'
let pkgs = import (import ../tests/nixpkgs.nix) { };
in pkgs.mkShell {
  nativeBuildInputs = [ pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt pkgs.pkg-config ];
  buildInputs = [ pkgs.libxkbcommon pkgs.wayland pkgs.libinput pkgs.udev pkgs.libgbm pkgs.seatd pkgs.libdrm pkgs.pixman pkgs.libglvnd ];
}
