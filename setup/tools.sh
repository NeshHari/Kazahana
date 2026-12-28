# What every step uses: saying something, the password, running a build apart from us, downloading, and putting files into
# the system with a record of them, by which "remove" takes them away again.

# lay: breaks long lines between words, for a terminal of 80 columns or a narrower one. A line that begins with two
# spaces is a command or a file, and stays whole, so that it can be copied. In a pipe or a file nothing is changed.
lay() {
	local wide
	if [[ ! -t 1 ]]; then cat; return; fi
	wide="$(columns)"
	awk -v wide=$((wide > 80 ? 80 : wide)) '
		/^  / || length($0) <= wide { print; next }
		{
			line = ""
			for (i = 1; i <= NF; i++) {
				if (line == "") line = $i
				else if (length(line) + 1 + length($i) <= wide) line = line " " $i
				else { print line; line = (/^:: / ? "   " : "") $i }
			}
			print line
		}'
}
# columns: how wide the terminal is, 80 if it does not say.
columns() {
	local wide
	wide="$(stty size </dev/tty 2>/dev/null | cut -d ' ' -f 2 || true)"
	if ((${wide:-0} < 30)); then wide=80; fi
	echo "$wide"
}
# tell TEXT: a sentence or more for you.
tell() { printf '%s\n' "$*" | lay; }
# say TEXT: a headline.
say() { echo; tell ":: $*"; }
# now TEXT: what a phase is doing. It is the last thing you see beside its step until the next one.
now() { printf ':: %s\n' "$*" >&2; }
# quiet COMMAND...: its output is for the log.
quiet() { "$@" >&2; }
# wants PROGRAM...: stops a step at its start if one of them is missing.
wants() {
	local program
	for program; do
		command -v "$program" >/dev/null || { echo "$program is not installed. Run the step \"packages\" first."; return 1; }
	done
}
# may_sudo: asks for the password, once and before anything is built. sudo forgets it after a few minutes, so a background
# process renews it until this script ends. That process waits by reading from a pipe nobody writes to: a "sleep"
# would outlive it.
reminder=
# The lock that keeps a second setup away. Whatever may outlive this one gets it closed, or it would hold it for good.
exec {lock}</dev/null
may_sudo() {
	[[ -z $reminder && -z $into_folder ]] || return 0
	if ! sudo true; then
		tell "The setup installs into the system with sudo, and sudo failed. Nothing was built or changed."
		tell "How to give yourself the right to use it: https://wiki.archlinux.org/title/Sudo"
		return 1
	fi
	setpriv --pdeathsig TERM "$BASH" -c 'trap exit TERM; exec 3<> <(:); while sudo -n -v; do read -rt 50 -u 3 || true; done' </dev/null >/dev/null 2>&1 {lock}<&- &
	reminder=$!
}
# When the setup ends, however it ends, sudo forgets the password.
forgotten=
sudo_done() {
	if [[ -n $reminder ]]; then
		kill "$reminder" 2>/dev/null || true
		# Otherwise it might renew the password once more after "sudo -k".
		wait "$reminder" 2>/dev/null || true
	fi
	reminder=
	if [[ -z $forgotten ]] && command -v sudo >/dev/null; then sudo -k 2>/dev/null || true; fi
	forgotten=1
}
# apart FOLDER COMMAND...: runs a build in FOLDER, in a session of its own. Builds run code by hundreds of strangers, and
# sudo remembers a password for one session only, so none of that code can use yours. (makepkg makes sudo ask every
# time, so it only builds here and does not install.)
building=
apart() {
	local ended=0
	setsid setpriv --pdeathsig TERM env --chdir="$1" "${@:2}" </dev/null >&2 {lock}<&- &
	building=$!
	# Ctrl+C reaches only our session, so it is passed on.
	trap 'stop_building; exit 130' INT
	trap 'stop_building; exit 143' TERM
	trap 'stop_building; exit 129' HUP
	wait "$building" || ended=$?
	building=
	trap - INT TERM HUP
	return "$ended"
}
# aside COMMAND...: the same for a short command that only prints something.
aside() { setsid --wait setpriv --pdeathsig TERM "$@" </dev/null; }
stop_building() {
	if [[ -n $building ]]; then kill -TERM -- "-$building" 2>/dev/null || kill "$building" 2>/dev/null || true; fi
	building=
}
agree() { local answer; read -rp "$1 [y/N] " answer && [[ $answer == [yY]* ]]; }

megabytes() { awk -v mb="$1" 'BEGIN { if (mb >= 1000) printf "%.1f GB\n", mb / 1000; else printf "%d MB\n", mb }'; }

# download URL CHECKSUM FILE: gives up on a server that sends less than 1 KB/s for a minute. FILE is deleted if the
# download fails or the checksum differs.
download() {
	if ! curl -fsSL --retry 3 --connect-timeout 20 --speed-limit 1000 --speed-time 60 -o "$3" "$1"; then
		rm -f "$3"
		echo "Could not download $1"
		echo "What you have was not changed. Look whether this machine is online, and try again."
		return 1
	fi
	if [[ $(sum_of "$3") != "$2" ]]; then
		rm -f "$3"
		echo "The checksum of $1 is not the one this setup expects, so the file was deleted. A newer version of this setup may know the new one: watari update"
		return 1
	fi
}
# source_at URL COMMIT FOLDER: checks out that commit or tag into a new FOLDER.
source_at() {
	quiet git init -q "$3" && quiet git -C "$3" fetch -q --depth 1 "$1" "$2" && quiet git -C "$3" checkout -q --force --detach FETCH_HEAD && return
	echo "$1 did not give $2."
	echo "What you have was not changed: try again later."
	return 1
}

# ---- the system, and the record of what was changed in it

# note FILE LINE: adds the line to one of the records, if it is not there yet.
note() {
	if ! grep -qxF "$2" "$records/$1" 2>/dev/null; then
		sudo mkdir -p "$records"
		echo "$2" | sudo tee -a "$records/$1" >/dev/null
	fi
}
# version_with FILE: the folder of the version of "watari update" that is on, if it has that file. What is built here goes
# in there, and FILE stays a link. As a file of its own it would run without the rest of its version, its Minato above
# all, and an update that waits for the next login would never be taken.
version_with() {
	local id
	[[ -z $into_folder && -L $versions/now ]] || return 0
	id="$(sed -n '/"on": {/,/}/s/.*"id": "\([A-Za-z0-9.-]*\)".*/\1/p' "${XDG_STATE_HOME:-$HOME/.local/state}/watari/update.json" 2>/dev/null || true)"
	if [[ -n $id && -e $versions/$id$1 ]]; then echo "$versions/$id"; fi
}
# lead FILE: makes it the link into "now" that "watari update" makes of it.
lead() {
	if [[ $(readlink "$1") == "$versions/now$1" || ! -e $versions/now$1 ]]; then return; fi
	sudo rm -rf "$1.new"
	sudo ln -s "$versions/now$1" "$1.new"
	if [[ -d $1 && ! -L $1 ]]; then
		# A folder cannot be renamed over, but the two can change places. Not every disk can do that.
		if ! sudo mv --exchange -T "$1.new" "$1" 2>/dev/null; then
			sudo rm -rf "$1.old"
			sudo mv -T "$1" "$1.old"
			sudo mv -T "$1.new" "$1"
		fi
		sudo rm -rf "$1".{new,old}
	else sudo mv -fT "$1.new" "$1"; fi
}
# place MODE FILE DESTINATION: installs a file into the system and records its checksum. Both are written to a .new
# file first and then renamed, so a full disk or a power cut leaves the old ones whole.
place() {
	local all to
	if [[ -n $into_folder ]]; then install -Dm"$1" "$2" "$into_folder$3"; return; fi
	to="$(version_with "$3")$3"
	if ! { sudo install -Dm"$1" "$2" "$to.new" && sudo sync "$to.new" && sudo mv -f "$to.new" "$to"; }; then
		sudo rm -f "$to.new"
		echo "Could not write $3. Nothing there was changed."
		return 1
	fi
	if [[ $to != "$3" ]]; then lead "$3"; return; fi
	all="$(awk -v to="$3" 'substr($0, 67) != to' "$records/placed" 2>/dev/null || true)"
	printf '%s\n' ${all:+"$all"} "$(sum_of "$2")  $3" | sudo install -Dm644 /dev/stdin "$records/placed.new"
	sudo mv -f "$records/placed.new" "$records/placed"
}
sum_of() { local sum; sum="$(sha256sum <"$1")"; echo "${sum%% *}"; }
# placed FILE: whether it is unchanged since "place" put it there.
placed() { [[ -f $1 ]] && grep -qxF "$(sum_of "$1")  $1" "$records/placed" 2>/dev/null; }
# turn_on SERVICE: from the next start on. One that was on already is not recorded, so "remove" leaves it on.
turn_on() {
	if systemctl is-enabled --quiet "$1" 2>/dev/null; then return; fi
	quiet sudo systemctl enable "$1" && note turned-on "$1"
}
turned_on() { grep -qxF "$1" "$records/turned-on" 2>/dev/null; }

# ours FILE PATH: whether FILE is the same as any version of PATH in this repo.
ours() {
	local commit
	while read -r commit; do
		if git -C "$here" show "$commit:$2" 2>/dev/null | cmp -s - "$1"; then return 0; fi
	done < <(git -C "$here" log --format=%H -- "$2" 2>/dev/null)
	return 1
}
