#!/usr/bin/env bash
# The thumbnail, drawn by the desktop itself: its wallpapers, bubbles, bird and lettering.
#   make.sh [NAME…]     each NAME.qml in this folder as OUT/NAME.png, 2560x3120 (SIZE=WxH for another)
# Run it where tests/check runs (it uses its desktop without a screen): OUT is $CHECK_OUT, or a new folder.
set -eu
here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd) repo=$(cd "$here/../../.." && pwd)
check=$repo/tests/check tools=$repo/tests/check/.tools out=${CHECK_OUT:-$(mktemp -d)}/thumbnail
PATH="$tools/bin:$PATH"; mkdir -p "$out"
table=$out/table; rm -rf "$table"; mkdir -p "$table"
island=$repo/quickshell/.config/quickshell/island
for f in Theme.qml Watched.qml sky.mjs themes seseragi door; do cp -rL "$island/$f" "$table/"; done
printf 'pragma Singleton\nimport Quickshell\nSingleton { property var data: ({}); function put(key: string, value) {} }\n' >"$table/Memory.qml"
# One eye shut: on the lock that is only seen for a moment, on waking.
sed -i 's/^\tproperty bool ground: true$/&\n\tproperty vector2d eyelids: Qt.vector2d(1, 1)/; s/readonly property vector2d lids: Qt.vector2d(\(.*\), \(root.part(sWake.value, 0.5.*\))$/readonly property vector2d lids: Qt.vector2d(root.eyelids.x * \1, root.eyelids.y * \2)/' "$table/door/Bird.qml"
grep -q 'eyelids.y \*' "$table/door/Bird.qml" || { echo "Bird.qml has its lids in another way now"; exit 1; }
cp "$island/parts/grain.png" "$table/"; mkdir "$table/thumb"; cp "$here"/*.qml "$table/thumb/"; mv "$table/thumb/Table.qml" "$table/table.qml"
trap '"$check/desk" stop' EXIT; "$check/desk" start 1280x800 >"$out/desk.log" 2>&1 || { tail "$out/desk.log"; exit 1; }
gl=(env __EGL_VENDOR_LIBRARY_DIRS="$tools/share/glvnd/egl_vendor.d" LD_LIBRARY_PATH="$tools/lib" LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe)
"$check/desk" run "${gl[@]}" OUT="$out" SIZE="${SIZE:-2560x3120}" PICTURES="$*" timeout 500 qs -p "$table/table.qml" --no-color 2>&1 | tee "$out/log" | grep -Ei 'saved|warn|error' || true
! grep -Eq 'unavailable|is not a type|Cannot (open|assign)' "$out/log" || { echo "FAILED: something is missing in the picture"; exit 1; }
for n in "$@"; do [ -s "$out/$n.png" ] || { echo "FAILED: $n was not drawn"; exit 1; }; done
