# The steps "minato", "watari", "utakata", "rokoku" and "xmonad", each of which builds a program from the source in this folder.
# xmonad's own source is fetched first, and gets our patches.

before_minato() {
	local package
	wants cargo
	# They stay, for the next build, so "remove" has to name them.
	needs "$here/minato/pkg" --nocheck
	for package in "${brought[@]}"; do note packages "$package"; done
}
# --force: makepkg looks only at the version, and would stop at the package it made before even if the source changed.
# cargo still rebuilds only what changed.
build_minato() { apart "$here/minato/pkg" makepkg --force --nocheck; }
after_minato() {
	local version
	put_in "$here/minato/pkg" --force --nocheck
	# A session finds the one of its version first.
	version="$(version_with /usr/bin/minato)"
	if [[ -n $version ]]; then sudo install -m755 /usr/bin/minato "$version/usr/bin/minato.new"; sudo mv -f "$version/usr/bin/minato".{new,}; fi
}

build_watari() {
	wants cargo
	# --target-dir, because your own cargo settings may name another, and then an old build from here would be installed.
	apart "$here/watari" cargo build --release --locked --target-dir "$here/watari/target"
}
after_watari() {
	place 755 "$here/watari/target/release/watari" /usr/local/bin/watari
	place 755 "$here/watari/target/release/libveil.so" /usr/local/lib/watari/veil.so
	place 644 "$here/watari/watari.desktop" /usr/local/share/wayland-sessions/watari.desktop
	if [[ -n $into_folder ]]; then
		if [[ -d /usr/share/watari/island ]]; then login_island; fi
		return
	fi
	# The login screen's copy of the island has to match watari.
	if [[ -d /usr/share/watari/island ]]; then login_island; fi
}

build_utakata() {
	wants cargo
	# --target-dir, because your own cargo settings may name another, and then an old build from here would be installed.
	apart "$here/utakata" cargo build --release --locked -p utakata --target-dir "$here/utakata/target"
}
after_utakata() {
	local utakata="$here/utakata/target/release/utakata" made
	place 755 "$utakata" /usr/local/bin/utakata
	place 644 "$here/utakata/pkg/utakata.desktop" /usr/local/share/applications/utakata.desktop
	place 644 "$here/utakata/pkg/utakata.svg" /usr/local/share/icons/hicolor/scalable/apps/utakata.svg
	made="$(mktemp)"
	aside "$utakata" finish fish >"$made"; place 644 "$made" /usr/local/share/fish/vendor_completions.d/utakata.fish
	aside "$utakata" finish bash >"$made"; place 644 "$made" /usr/local/share/bash-completion/completions/utakata
	aside "$utakata" finish zsh >"$made"; place 644 "$made" /usr/local/share/zsh/site-functions/_utakata
	rm "$made"
}

build_rokoku() {
	wants cargo
	# --target-dir, because your own cargo settings may name another, and then an old build from here would be installed.
	apart "$here/rokoku" cargo build --release --locked --target-dir "$here/rokoku/target"
}
after_rokoku() {
	place 755 "$here/rokoku/target/release/rokoku" /usr/local/bin/rokoku
	place 644 "$here/rokoku/pkg/rokoku.desktop" /usr/local/share/applications/rokoku.desktop
	place 644 "$here/rokoku/pkg/rokoku.svg" /usr/local/share/icons/hicolor/scalable/apps/rokoku.svg
}

# tree FOLDER PATCH: the git tree hash of the commit in FOLDER with the patch applied
tree() {
	local index done=0
	index="$(mktemp -u)"
	GIT_INDEX_FILE="$index" git -C "$1" read-tree HEAD &&
		GIT_INDEX_FILE="$index" git -C "$1" apply --cached "$2" 2>/dev/null &&
		GIT_INDEX_FILE="$index" git -C "$1" write-tree || done=1
	rm -f "$index"
	return $done
}

# untouched FOLDER PATCH: whether FOLDER is exactly what an older fetch left there. The older patch is
# found in this repo's history by the checksum that fetch recorded. Files that git ignores, which are
# build output, do not count.
untouched() {
	local commit sum old index made now was=no
	read -r commit sum _ <"$1/.git/river-port" || return 1
	[[ $(git -C "$1" rev-parse HEAD) == "$commit" ]] || return 1
	old="$(mktemp)" index="$(mktemp -u)"
	while read -r commit; do
		git -C "$here" show "$commit:patches/${2##*/}" >"$old" 2>/dev/null || continue
		[[ $(sha256sum <"$old") == "$sum  -" ]] || continue
		made="$(tree "$1" "$old")" || break
		GIT_INDEX_FILE="$index" git -C "$1" read-tree "$made"
		now="$(GIT_INDEX_FILE="$index" git -C "$1" add -A && GIT_INDEX_FILE="$index" git -C "$1" write-tree)" || break
		if [[ $now == "$made" ]]; then was=yes; fi
		break
	done < <(git -C "$here" log --full-history --format=%H -- "patches/${2##*/}" 2>/dev/null)
	rm -f "$old" "$index"
	[[ $was == yes ]]
}

# fetch NAME URL COMMIT PATCH: gets the source at that commit and applies the patch. A source from an
# older version is replaced if nobody changed anything in it.
fetch() {
	local into="$here/xmonad/.config/xmonad/$1" new="$here/.fetch/$1" old="$here/.fetch/$1.old" stamp
	stamp="$3 $(sha256sum <"$4")"
	if [[ -e $into ]]; then
		[[ $(cat "$into/.git/river-port" 2>/dev/null) == "$stamp" ]] && { rm -rf "$here/.fetch"; return; }
		if ! [[ -e $into/.git/river-port ]] || ! untouched "$into" "$4"; then
			if [[ $(git -C "$here" rev-parse --is-shallow-repository 2>/dev/null) == true ]]; then
				echo "$into is from another version. This folder was cloned without its history, so the setup cannot tell whether you changed anything in it. Get the history, then run this again:"
				echo "  git -C \"$here\" fetch --unshallow"
				return 1
			fi
			echo "$into is from another version, and something in it was changed. Move it away first."
			return 1
		fi
		now "$1 is from an older version, and nothing in it was changed. Updating it"
	fi
	# Fetched elsewhere first: half a source, after a lost connection or a kill, would look like your own changes.
	rm -rf "$new" "$old"
	mkdir -p "$here/.fetch"
	source_at "$2" "$3" "$new" || { rm -rf "$here/.fetch"; return 1; }
	git -C "$new" apply "$4"
	echo "$stamp" >"$new/.git/river-port"
	if [[ -e $into ]]; then
		# Keeps the build output, which git ignores, so that only what changed is built again.
		git -C "$into" ls-files -z --others --ignored --exclude-standard | tar -C "$into" --null -T - -c | tar -C "$new" -x
		mv "$into" "$old"
	fi
	mv "$new" "$into"
	rm -rf "$here/.fetch"
}

# our_xmonad FILE: whether it contains the name of the protocol that ours speaks with Minato. Its copy in the build folder
# is no proof, as that is linked anew when your configuration is compiled, and an update builds elsewhere.
our_xmonad() { grep -qa river_window_manager_v1 "$1" 2>/dev/null; }
build_xmonad() {
	wants git
	local with
	with="$(good_stack)" || { echo "There is no Stack of $stack_version or later. Run the step \"packages\" first."; return 1; }
	PATH="$with:$PATH"
	if [[ -e $HOME/.xmonad/xmonad.hs || -e $HOME/.xmonad/build ]]; then
		echo "xmonad would use your own configuration in $HOME/.xmonad instead of this one."
		echo "Move it aside yourself, or let the setup do it, and \"remove\" puts it back: $me choose"
		return 1
	fi
	if [[ -z $into_folder ]] && ! [[ $HOME/.config/xmonad/xmonad.hs -ef $here/xmonad/.config/xmonad/xmonad.hs ]]; then
		echo "xmonad is built with the configuration in $HOME/.config/xmonad, but ours is not linked there. Run the step \"dotfiles\" first."
		return 1
	fi
	fetch xmonad "$xmonad_source" "$xmonad_commit" "$here/patches/xmonad-river.patch"
	fetch xmonad-contrib "$contrib_source" "$contrib_commit" "$here/patches/xmonad-contrib-river.patch"
	fetch xmonad-extras "$extras_source" "$extras_commit" "$here/patches/xmonad-extras-river.patch"
	mkdir -p "$HOME/.local/bin"
	# -j for the compiler too: they are large, and it takes one file after the other by itself. (Not "stack
	# --semaphore": Stack's own builds cannot share one with the compiler.)
	# Named one by one, or the two test programs in xmonad's package would be installed into ~/.local/bin too.
	local all=(--jobs "${KAZAHANA_WORKERS:-1}" --ghc-options="-j${KAZAHANA_WORKERS:-1}" xmonad:lib xmonad-contrib:lib xmonad-extras:lib xmonad:exe:xmonad)
	if ! apart "$here/xmonad/.config/xmonad" stack build "${all[@]}"; then
		echo "xmonad could not be built. If a download failed: the compiler comes from downloads.haskell.org, the list of versions from raw.githubusercontent.com, and the libraries from hackage.haskell.org. What was downloaded is kept."
		return 1
	fi
	if [[ -n $into_folder ]]; then
		mkdir -p "$into_folder/home"
		apart "$here/xmonad/.config/xmonad" stack --local-bin-path "$into_folder/home" install "${all[@]}"
		apart "$here/xmonad/.config/xmonad" ./build "$into_folder/home/compiled"
		return
	fi
	# Beside its place first, so that there is an xmonad all the time, and only now is one for X11 kept.
	local own="$HOME/.local/bin/xmonad" keep new="$HOME/.local/bin/.kazahana"
	rm -rf "$new"
	apart "$here/xmonad/.config/xmonad" stack --local-bin-path "$new" install "${all[@]}"
	sync "$new/xmonad"
	if [[ -e $own || -L $own ]] && ! our_xmonad "$own"; then
		keep="$own.before"
		if [[ -e $keep || -L $keep ]]; then keep="$own.yours-$(date +%Y%m%d-%H%M%S)"; fi
		ln -PT "$own" "$keep"
		echo "$own was your own. It is kept as $keep"
	fi
	mv -fT "$new/xmonad" "$own"
	rmdir "$new"
	PATH="$HOME/.local/bin:$PATH" apart "$HOME" xmonad --recompile
}
