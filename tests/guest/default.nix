# A virtual machine with a graphics card that Hyprland accepts, booted by tests/check/w-hypr:
# a kernel, an initrd that mounts the host's nix store, and the few system programs a
# session needs.
#   nix-build tests/guest -o tests/guest/.built
let
  pkgs = import (import ../nixpkgs.nix) { };
  # What these depend on comes with them. How much of it is built into the kernel differs: on x86_64 nothing
  # is, not even the bus of virtio or evdev.
  modules = [ "virtio_pci" "9pnet_virtio" "9p" "virtio-gpu" "virtio_input" "evdev" "uinput" ];
  image = if pkgs.stdenv.hostPlatform.isAarch64 then "Image" else "bzImage";
in
pkgs.runCommand "xmonad-wayland-guest" { nativeBuildInputs = [ pkgs.cpio pkgs.xz pkgs.gzip pkgs.kmod ]; } ''
  mkdir -p $out/bin root/bin root/modules
  ln -s ${pkgs.linux}/${image} $out/kernel
  cp ${pkgs.pkgsStatic.busybox or pkgs.busybox}/bin/busybox root/bin/
  cp ${./init} root/init; chmod +x root/init
  all=${pkgs.linux.modules or pkgs.linux}
  for m in ${toString modules}; do modprobe -d $all -S $(ls $all/lib/modules) --show-depends $m; done >depends
  # Lines of "insmod FILE", each after what it depends on, or "builtin NAME".
  while read -r what f; do
    m=$(basename "$f"); m=''${m%%.ko*}; [ $what = insmod ] && [ ! -e root/modules/$m.ko ] || continue
    case $f in *.xz) xz -dc $f ;; *) cat $f ;; esac >root/modules/$m.ko; echo $m >>root/modules/list
  done <depends
  (cd root && find . | cpio -o -H newc --quiet | gzip -1) >$out/initrd
  for p in ${pkgs.qemu_test}/bin/qemu-system-* ${pkgs.dbus}/bin/dbus-daemon ${pkgs.seatd.bin}/bin/seatd ${pkgs.systemd}/bin/udevadm ${pkgs.systemd}/lib/systemd/systemd-udevd ${pkgs.util-linux.bin}/bin/setpriv ${pkgs.bashInteractive}/bin/bash; do ln -s $p $out/bin/; done
  for p in ${pkgs.coreutils-full}/bin/*; do ln -s $p $out/bin/; done
  ln -s ${pkgs.dbus}/share/dbus-1/session.conf $out/session.conf
''
