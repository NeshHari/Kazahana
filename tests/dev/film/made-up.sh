# What whoever lives in the film has: made-up.sh REPO HOME. A folder, a note, a calendar; nothing of anybody's.
set -eu
repo=$1 h=$2 work=$2/kazahana
mkdir -p "$work" "$h/.local/share/utakata/notes" "$h/.local/share/xw"
# A folder to walk through.
mkdir -p "$work/pictures"
for p in dark/garyu dark/nagisa ukiyo/yoake ukiyo-light/susuki; do [ -s "$work/pictures/${p#*/}.jpg" ] || ffmpeg -nostdin -v error -y -i "$repo/wallpapers/wallpapers/$p.png" -vf scale=960:-2 -frames:v 1 -q:v 3 "$work/pictures/${p#*/}.jpg"; done
# All of it is one story, and it has to agree: whoever lives here (Ren) goes to Kanazawa in April for three nights, writes with Mika,
# and has dinner with her tonight at half past eight in the tea house by the lake.
# Many more files, for the search: a trip and a city, each with its raw pictures and what else lies about.
photo() { [ -s "$h/Pictures/$1.png" ] || ffmpeg -nostdin -v error -y -i "$repo/wallpapers/wallpapers/$2.png" -vf "crop=iw*0.62:ih*0.62:iw*$3:ih*$4,scale=1920:-2" -frames:v 1 "$h/Pictures/$1.png"; }
mkdir -p "$h/Pictures/Kanazawa" "$h/Pictures/Tokyo" "$h/Pictures/Screenshots"
photo Kanazawa/lake light/nagisa 0.2 0.3 & photo Kanazawa/moonlit-grass ukiyo/susuki 0.2 0.1 & photo Kanazawa/first-sun ukiyo-light/yoake 0.2 0.1 & photo Kanazawa/old-pagoda dark/garyu 0.05 0.3 &
photo Tokyo/night-bay dark/nagisa 0.2 0.3 & photo Tokyo/autumn ukiyo-light/susuki 0.2 0.3 & photo Tokyo/morning ukiyo/yoake 0.1 0.2 & photo Tokyo/dragon-gate light/garyu 0.3 0.1 &
# On the shelf lie the last pictures taken of the screen; three of them, so that its stop in the walk through the widgets has something to show.
photo Screenshots/wave dark/nagisa 0.05 0.35 & photo Screenshots/tall-grass gruvbox/susuki 0.3 0.3 & photo Screenshots/dragon dark/garyu 0.2 0.2 &
wait
touch -d "3 hours ago" "$h/Pictures/Screenshots/wave.png"; touch -d "2 hours ago" "$h/Pictures/Screenshots/tall-grass.png"; touch -d "1 hour ago" "$h/Pictures/Screenshots/dragon.png"
for p in Kanazawa/lake Kanazawa/moonlit-grass Kanazawa/first-sun Kanazawa/old-pagoda Tokyo/night-bay Tokyo/autumn Tokyo/morning Tokyo/dragon-gate; do cp -n "$h/Pictures/$p.png" "$h/Pictures/$p-raw.png"; done
rm -f "$h/Pictures/Kanazawa/"*smaller* "$h/Pictures/Tokyo/"*smaller*
printf 'Train 9:12\n' >"$h/Pictures/Kanazawa/tickets.txt"; printf 'Garden, lake, tea house\n' >"$h/Pictures/Kanazawa/places.md"
printf 'Garden, 9 to 17, closed on Wednesdays\nTea house in the old quarter, after four\n' >"$work/places.md"; printf 'room   38400\ntrain  28760\n' >"$work/costs.txt"
printf 'the camera, two rolls\nrain coat\nsomething for Mika\n' >"$work/packing.txt"
cp -L "$repo/xmonad/.config/xmonad/xmonad.hs" "$repo/seseragi/water.mjs" "$work/"
sed -i "s/of all three desktops/of every desktop/" "$work/water.mjs"
git init -q -b main "$work"; git -C "$work" add .; git -C "$work" -c user.name=ren -c user.email=ren@example.org commit -qm "Snow from a clear sky" || true
cat >"$h/.local/share/utakata/notes/kanazawa.md" <<'NOTE'
# Kanazawa in April
- [x] a room by the lake
- [ ] tickets for the garden

booking KZQMRT

```rust
let nights = ["lake", "garden", "old quarter"];
println!("{} until home", nights.len());
```
NOTE
# It is the note in the first slot (Alt+1); the high number wins over what a running Utakata still knows.
mkdir -p "$h/.local/share/utakata/notes/.utakata"; echo 'xfsh2bpn4 set=99999 slot=1 file=kanazawa.md' >"$h/.local/share/utakata/notes/.utakata/about"
# Three more, so that the look over all notes has something to show: the play writes sums only.
cat >"$h/.local/share/utakata/notes/packing.md" <<'NOTE'
list: packing
- [x] the camera, two rolls
- [ ] rain coat
- [ ] something for Mika
NOTE
cat >"$h/.local/share/utakata/notes/names.md" <<'NOTE'
# Names for the boat

- Small Hours
- Second Wind
- **Lark**
NOTE
cat >"$h/.local/share/utakata/notes/resize.md" <<'NOTE'
code fish
for f in *.png
    magick $f -resize 50% small/$f
end
NOTE
# The trip as a project of xmonad's (M-C-o, k): a folder and three terminals. What is in them the play says (live/stage, film-next).
mkdir -p "$h/.local/state/xw"
printf 'fromList [("Kanazawa",("%s",["~/scripts/terminal.sh","~/scripts/terminal.sh","~/scripts/terminal.sh"]))]' "$work" >"$h/.local/state/xw/projects"
# The message in the film names the hour of the dinner, so it is always the same, and still to come: live/stage takes a time zone in
# which it is day. Tomorrow is free, which the film shows.
day() { TZ=${ZONE:-Asia/Tokyo} date -d "$1" "+${2:-%Y%m%dT%H%M00}"; }
cat >"$h/.local/share/xw/agenda.ics" <<ICS
BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//film//EN
BEGIN:VEVENT
UID:film-1
SUMMARY:Dinner by the lake
LOCATION:Tea house
DTSTART;TZID=${ZONE:-Asia/Tokyo}:$(day 20:30)
DTEND;TZID=${ZONE:-Asia/Tokyo}:$(day 22:30)
END:VEVENT
BEGIN:VEVENT
UID:film-2
SUMMARY:Film lab, two rolls
DTSTART;TZID=${ZONE:-Asia/Tokyo}:$(day "2 days" %Y%m%dT100000)
DTEND;TZID=${ZONE:-Asia/Tokyo}:$(day "2 days" %Y%m%dT103000)
END:VEVENT
BEGIN:VEVENT
UID:film-3
SUMMARY:Botanical garden, with Mika
DTSTART;TZID=${ZONE:-Asia/Tokyo}:$(day "3 days" %Y%m%dT100000)
DTEND;TZID=${ZONE:-Asia/Tokyo}:$(day "3 days" %Y%m%dT120000)
END:VEVENT
END:VCALENDAR
ICS
