#!/bin/sh
# Builds the shaders for every graphics API Qt uses, here and in ../effects.
# `build.sh FILE...` builds only those. Needs qsb (qt6-shadertools).
# The result is the same on every processor, so it is kept next to the source.
# built.sums says which text each was built from; tests/check/contracts compares.
cd "$(dirname "$0")" || exit
[ $# -gt 0 ] || set -- *.frag *.vert ../effects/shaders/*.frag
: >>built.sums
make() { qsb --glsl "300 es,330" --hlsl 50 --msl 12 "$@" || exit; }
# A shader's text, and after it that of each file it includes, and of what those include.
whole() {
	cat "$1" || exit
	for i in $(sed -n 's/^[[:space:]]*#[[:space:]]*include[[:space:]]*"\(.*\)".*/\1/p' "$1"); do whole "$(dirname "$1")/$i"; done
}
sum() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi | cut -d ' ' -f 1; }
for f in "$@"; do
	f=${f#./}
	# Taken before it is built, so that an edit made meanwhile counts as a change.
	s=$(whole "$f" | sum)
	make -o "$f.qsb" "$f"
	# The same text once more, for a Pool of eleven boxes.
	case $f in pool.*) make -DMORE -o "pool-more.${f#pool.}.qsb" "$f" ;; esac
	{ awk -v f="$f" '$2 != f' built.sums; echo "$s  $f"; } | LC_ALL=C sort -k 2 >built.new && mv built.new built.sums || exit
done
