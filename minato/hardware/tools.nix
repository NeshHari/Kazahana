# What minato/hardware needs besides minato/tools.nix, from the same nixpkgs:
#   nix-build minato/hardware/tools.nix -A compilers -o ~/hardware/compilers     (5 to 15 minutes, once)
#
# compilers: Mesa with the drivers of real cards and its own drm-shim, which stands in for a card:
# it accepts every command and draws nothing. The drivers then compile for that card without having it.
let pkgs = import (import ../../tests/nixpkgs.nix) { };
in {
  compilers = (pkgs.mesa.overrideAttrs (old: {
    pname = "mesa-without-cards";
    outputs = [ "out" ];
    separateDebugInfo = false;
    mesonFlags = [
      "--sysconfdir=/etc" "-Dauto_features=auto" "-Dplatforms=" "-Dxlib-lease=disabled" "-Dglx=disabled" "-Dglvnd=enabled" "-Dgbm=enabled" "-Dlibgbm-external=true"
      "-Dgallium-drivers=radeonsi,r600,iris,crocus,i915,nouveau,llvmpipe,softpipe" "-Dvulkan-drivers=" "-Dvulkan-layers="
      "-Dtools=drm-shim,intel" "-Dgallium-rusticl=false" "-Dteflon=false" "-Dintel-rt=disabled" "-Dvalgrind=disabled" "-Dvideo-codecs="
      "-Dgallium-va=disabled"
      "-Dclang-libdir=${pkgs.lib.getLib pkgs.llvmPackages.clang-unwrapped}/lib"
    ];
    postInstall = "";
    postFixup = ''
      for js in $out/share/glvnd/egl_vendor.d/*.json; do substituteInPlace "$js" --replace-fail '"libEGL_' '"'"$out/lib/libEGL_"; done
    '';
  }));
  inherit (pkgs) libglvnd drm_info;

  # the kernel's own tests of graphics drivers, for minato/hardware/vkms igt
  igt = (import (pkgs.path) { config.allowUnsupportedSystem = true; }).intel-gpu-tools.overrideAttrs (old: {
    mesonFlags = (builtins.filter (f: builtins.match ".*(overlay|docs|man|runner|valgrind).*" (toString f) == null) (old.mesonFlags or [ ]))
      ++ [ "-Doverlay=disabled" "-Dman=disabled" "-Ddocs=disabled" "-Drunner=disabled" "-Dvalgrind=disabled" "-Dtests=enabled" ];
  });

  # minato/hardware/vkms: a virtual machine without a disk, with a kernel that lets us choose the
  # planes and connectors of its virtual card (6.19 on), and what its first program needs
  vkms = let
    linux = pkgs.linux_latest; modules = pkgs.lib.getOutput "modules" linux;
    names = [ "fs/netfs/netfs" "net/9p/9pnet" "net/9p/9pnet_virtio" "fs/9p/9p" "drivers/gpu/drm/vkms/vkms" "drivers/input/misc/uinput" ];
  in pkgs.runCommand "minato-vkms" { nativeBuildInputs = [ pkgs.cpio pkgs.xz ]; } ''
    mkdir -p $out root/{bin,modules,proc,sys,dev,nix/store,home,tmp,run,etc,config,mnt}
    cp ${pkgs.pkgsStatic.busybox}/bin/busybox root/bin/; ln -s busybox root/bin/sh
    for m in ${toString names}; do xz -dc ${modules}/lib/modules/*/kernel/$m.ko.xz >root/modules/''${m##*/}.ko; done
    cp ${./vkms-start} root/init; chmod +x root/init
    (cd root && find . | cpio -o -H newc) | gzip -1 >$out/initrd
    ln -s ${linux}/Image $out/kernel; ln -s ${pkgs.qemu_test}/bin/qemu-system-${pkgs.stdenv.hostPlatform.qemuArch} $out/qemu
    ln -s ${pkgs.systemdMinimal} $out/systemd; ln -s ${pkgs.drm_info}/bin/drm_info $out/drm_info
    ln -s ${pkgs.bash}/bin/bash $out/bash
    ln -s ${pkgs.buildEnv { name = "vkms-path"; paths = [ pkgs.bash pkgs.coreutils pkgs.util-linux pkgs.procps pkgs.gnused pkgs.gnugrep pkgs.gawk pkgs.findutils ]; ignoreCollisions = true; }}/bin $out/path
  '';
}
