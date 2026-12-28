# The step "keys": our keys for keyd, and how they get along with somebody's own.

# Marks keyd settings into which somebody merged ours: no checksum can recognise those.
merged_line="# with the keys of Kazahana"
merged() { grep -qxF "$merged_line" /etc/keyd/default.conf 2>/dev/null; }
# Prints a keyd file that is not ours and applies to every keyboard ("*" under [ids]). keyd uses one file for each
# keyboard, and with two such files it is not defined which.
every_keyboard() {
	local file
	for file in /etc/keyd/*.conf; do
		if [[ $file != */default.conf && -f $file ]] && awk '/^\[/ { on = /^\[ids\]/ } on && /^\*[ \t]*$/ { found = 1 } END { exit !found }' "$file"; then
			echo "$file"
			return
		fi
	done
}

before_keys() {
	wants keyd
	local file=/etc/keyd/default.conf other
	other="$(every_keyboard)"
	if merged; then
		echo "$file has your keys and ours, and stays as it is."
	elif [[ -n $other ]] && ! placed "$file"; then
		echo "$other is yours and already applies to every keyboard, and keyd uses only one file for each. Nothing was changed."
		echo "To use our keys, merge the two: move yours to $file and copy what you want of $here/keyd/default.conf into it. Then add this line, which tells this step that you are done, and run it again:"
		echo "  $merged_line"
		return 1
	elif [[ -e $file ]] && ! cmp -s "$here/keyd/default.conf" "$file" && ! placed "$file" && ! ours "$file" keyd/default.conf; then
		echo "$file has settings of your own, so it was left alone. Copy what you want of $here/keyd/default.conf into it."
		echo "Then add this line, which tells this step that you are done, and run it again:"
		echo "  $merged_line"
		return 1
	else
		place 644 "$here/keyd/default.conf" "$file"
	fi
	turn_on keyd
	# It may be running with old settings.
	sudo systemctl restart keyd || echo "keyd does not start. If the kernel was just updated, start the machine again and keyd starts by itself. Otherwise this says why: systemctl status keyd"
}
