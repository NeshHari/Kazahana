# The shared start of every check in the guest (see tests/guest/default.nix):
#
#   here=…; repo=…; out=…; . "$repo/tests/guest/start.sh"
#   ready_guest             prepares its files: $w is /work in the guest, $h the home, which can still be changed
#   start_guest             boots it; $vm is its process. SIZE=1280x800, CPUS=4, MEMORY=2048 (MB)
#                         GUEST=/nix/store/… takes one that is built already, where nix cannot build
#                         GUEST_TOOLS=/nix/store/… if .tools is not in the store, which is all the guest sees of the machine
#   in_guest COMMANDS       runs them as root and prints their output; `me COMMAND` runs as the user on the desktop
#   keep_made               at the end: saves the caches the programs made, for a faster start next time
#   stop_guest              for the trap: stops it and deletes its files
#
# Without nix or enough memory the check is skipped, with a message.
guest=$repo/tests/guest vm=
ready_guest() {
  local room release p
  tools=$(readlink -f "$here/.tools" || true)
  [ -n "$tools" ] && command -v nix-build >/dev/null || { echo "skipped: the guest needs nix and tests/check/.tools"; exit 0; }
  # With too little memory the kernel would kill it, or another program.
  room=$(($(sed -n 's/^MemAvailable: *\([0-9]*\).*/\1/p' /proc/meminfo) / 1024))
  [ "$room" -gt 5000 ] || { echo "skipped: the guest needs about 5 GB of free memory, and only $room MB are free"; exit 0; }
  built=${DESK_BUILT:-${DESK_DIR:-/tmp/xmonad-wayland-desk}-built}
  rm -rf "${out:?}"; mkdir -p "$out/work/bin" "$built"; w=$out/work
  PATH=$tools/bin:$PATH
  if [ -n "${GUEST:-}" ]; then ln -sfn "$GUEST" "$built/guest"; else nix-build "$guest" -o "$built/guest" >"$out/guest.log" 2>&1; fi || { tail -20 "$out/guest.log"; exit 1; }
  machine=$(readlink -f "$built/guest")
  (cd "$repo/watari" && cargo build -q --release && cargo build -q --release --example pane --example point)
  release=${CARGO_TARGET_DIR:-$repo/watari/target}/release; cp "$release/libveil.so" "$w/veil.so"; cp -L "$release/watari" "$release/examples/pane" "$release/examples/point" "$("$here/build-minato")" "$w/bin/"
  "$here/build-xmonad" "$built"
  # niri wants a real renderer and asks Mesa whether this is one. Here none is, and it draws all the same.
  mkdir "$w/egl"; python3 - "$tools/lib/libEGL_mesa.so.0" "$w/egl/libEGL_mesa.so.0" <<'P'
import sys
says = open(sys.argv[1], "rb").read(); word = b"EGL_MESA_device_software"
assert word in says, "Mesa has another word for software now"
open(sys.argv[2], "wb").write(says.replace(word, b"EGL_MESA_device_hardware"))
P
  h=$out/home; mkdir -p "$h/.config" "$h/.local/bin" "$h/.cache/xmonad"
  for p in river niri hypr quickshell fontconfig xmonad ghostty; do cp -rLp "$repo/$p/.config/$p" "$h/.config/"; done; find "$h/.config/quickshell" -name qmldir -exec grep -q "^prefer /" {} \; -delete
  cp -rL "$repo/scripts/scripts" "$h/scripts"; mkdir -p "$h/wallpapers"; cp -rL "$repo/wallpapers/wallpapers/ukiyo" "$h/wallpapers/"
  # The caches of fonts, shaders and QML from the last run: making them takes over a minute in the guest. Each is
  # checked against its source, so an old one does no harm.
  [ ! -f "$built/made.tar" ] || tar xf "$built/made.tar" -C "$h"
  cp "$built/xmonad" "$h/.local/bin/xmonad"; cp "$built/xmonad" "$h/.cache/xmonad/xmonad-$(uname -m)-linux"
}
start_guest() {
  local of line i size=${SIZE:-800x500}
  tar cf "$w/home.tar" -C "$h" .; rm -rf "${h:?}"
  printf 'TOOLS=%s BUILT=%s\n' "${GUEST_TOOLS:-$tools}" "$machine" >"$w/paths"; cp "$guest/session" "$w/"
  case $(uname -m) in aarch64) of="-machine virt -cpu max,pauth-impdef=on" line=ttyAMA0 ;; *) of="-machine q35 -cpu max" line=ttyS0 ;; esac
  # shellcheck disable=SC2086
  "$machine/bin/qemu-system-$(uname -m)" $of -accel tcg,thread=multi,tb-size=512 -smp "${CPUS:-4}" -m "${MEMORY:-2048}" -nographic -vga none \
    -kernel "$machine/kernel" -initrd "$machine/initrd" -append "console=tty0 console=$line loglevel=4 mitigations=off nokaslr" \
    -device virtio-gpu-pci,xres="${size%x*}",yres="${size#*x}" -device virtio-keyboard-pci -device virtio-tablet-pci -device virtio-rng-pci \
    -virtfs local,path=/nix/store,mount_tag=store,security_model=none,readonly=on,multidevs=remap -virtfs local,path="$w",mount_tag=work,security_model=none \
    -display none -monitor none -serial "file:$out/serial" -qmp "unix:$out/qmp,server,nowait" -net none -no-reboot >"$out/qemu.log" 2>&1 & vm=$!
  for i in $(seq 600); do grep -q "GUEST: listening" "$out/serial" 2>/dev/null && break; [ "$i" -lt 600 ] && kill -0 $vm 2>/dev/null || guest_failed "the guest did not start"; sleep 0.1; done
}
guest_failed() { echo "FAILED: $*"; tail -n 5 "$out/serial" "$out/qemu.log"; exit 1; }
keep_made() { in_guest 'cd /home/me && tar cf /work/made.tar $(ls -d .cache/fontconfig .cache/mesa* .cache/quickshell* 2>/dev/null)' >/dev/null; [ ! -s "$w/made.tar" ] || mv "$w/made.tar" "$built/"; }
stop_guest() { [ -z "$vm" ] || kill "$vm" 2>/dev/null || true; rm -rf "${out:?}/work"; }
in_guest() {
  rm -f "$w/said"; echo "$*" >"$w/ask.new"; mv "$w/ask.new" "$w/ask"
  for _ in $(seq 2400); do [ -f "$w/said" ] && { cat "$w/said"; return; }; kill -0 $vm 2>/dev/null || break; sleep 0.05; done
  guest_failed "the guest does not answer" >&2
}
