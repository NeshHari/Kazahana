# The nixpkgs that all test tools come from: nixos-26.11 of 12 December 2026, pinned by checksum, because the
# channel's own address changes every few days. To update: take the address that https://channels.nixos.org/nixos-26.11
# redirects to, and the checksum that "nix-prefetch-url --unpack ADDRESS" prints.
builtins.fetchTarball {
  url = "https://releases.nixos.org/nixos/26.11/nixos-26.11.2320.ff8c1669a92f/nixexprs.tar.xz";
  sha256 = "15w0h0d72rawk3ac264vav8wwbkymn1hn7w1f7zbhg7qya3z2w66";
}
