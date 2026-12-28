#!/usr/bin/env bash
# screenshot.sh area        choose a window or a part, draw on it, copy or save it
# screenshot.sh part        choose a window or a part, and save it at once
# screenshot.sh last        the same part as last time, saved at once
# screenshot.sh full        every screen, saved to Pictures and copied
# screenshot.sh copy FILE WIDTH HEIGHT   for the island: copies its picture at that size, and deletes FILE
# screenshot.sh save FILE WIDTH HEIGHT   the same, but also saves it to Pictures and prints where
# screenshot.sh keep FILE   saves to Pictures what was only copied

pictures() {
	dir="$(xdg-user-dir PICTURES 2>/dev/null)"
	[[ -z $dir || $dir == "$HOME" ]] && dir="$HOME/Pictures" # not set up
	mkdir -p "$dir"
	# Never overwrites a picture, even one from the same second. The empty file reserves the
	# name, so two at once each get their own.
	name="$(date +%Y-%m-%d-%T)" n=1 file="$dir/$name.png"
	until (set -C; : >"$file") 2>/dev/null; do
		[[ -e $file || -L $file ]] || return
		n=$((n + 1)) file="$dir/$name $n.png"
	done
}
# The island shows this message (Shots.qml).
failed() { rm -f -- "$gone" "$gone.png" ${file:+"$file"}; echo "$1" >&2; exit 1; }
gone='' file=''
case $1 in
area) exec watari ui shot ;;
part) exec watari ui shot save ;;
last) exec watari ui shot last ;;
full)
	pictures
	if ! grim "$file"; then
		rm -f -- "$file"
		notify-send -a Screenshot -- "No screenshot" "The screens could not be read, or there is no room in $dir."
		exit 1
	fi
	if wl-copy --type image/png <"$file" >/dev/null 2>&1; then watari ui shot kept "$file"
	else notify-send -a Screenshot -- "Saved, but not copied" "$file"; exit 1; fi
	;;
copy)
	gone=$2; umask 077
	watari shot make "$2" "$3" "$4" "$2.png" || failed "The picture could not be read."
	wl-copy --type image/png <"$2.png" >/dev/null 2>&1 || failed "It could not be copied."
	# Kept, so that it can still be saved or drawn on from the island's notice.
	kept="$(dirname "$2")/copied-$(date +%s%N).png"
	mv -- "$2.png" "$kept" && rm -f -- "$2" && echo "$kept"
	;;
save)
	gone=$2; pictures
	if ! watari shot make "$2" "$3" "$4" "$file"; then
		# No room, or no permission. What was photographed may be gone from the screen by now, so it is at least copied.
		umask 077
		watari shot make "$2" "$3" "$4" "$2.png" && wl-copy --type image/png <"$2.png" >/dev/null 2>&1 ||
			failed "It could not be written to $dir."
		rm -f -- "$2" "$2.png" ${file:+"$file"}
		echo "It could not be written to $dir. Is there room? You can still paste it." >&2
		exit 3
	fi
	rm -f -- "$2"
	wl-copy --type image/png <"$file" >/dev/null 2>&1
	echo "$file"
	;;
keep)
	pictures
	cp --no-preserve=mode -- "$2" "$file" || { rm -f -- "$file"; echo "It could not be written to $dir." >&2; exit 1; }
	rm -f -- "$2"
	echo "$file"
	;;
*)
	sed -n '2,9p' "$0" >&2
	exit 1
	;;
esac
