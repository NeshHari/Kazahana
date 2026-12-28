// Tidies the title, artist and album a player gives. A music program gives them properly, a
// browser gives the title of the page. There are no rules for single players, only for how
// titles are written on the web. Every text comes out as one line of at most 160 characters.
import { uri } from "./shelf.mjs";

const LONGEST = 160;
const line = s => String(s ?? "").replace(/[\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g, "").replace(/\s+/g, " ").trim();
const cut = s => {
	const all = Array.from(s);
	return all.length > LONGEST ? all.slice(0, LONGEST - 1).join("").replace(/\s+$/, "") + "…" : s;
};
// QML's JavaScript does not support \p{L}, and gives no error for it.
const bare = s => line(s).toLowerCase().normalize("NFKD").replace(/[\s!-\/:-@[-`{-~\u0300-\u036f\u2010-\u201f]/g, "");
const same = (a, b) => bare(a) !== "" && bare(a) === bare(b);

const SITES = /\s+(?:[-–—|•·]\s+|on\s+)(?:YouTube(?: Music)?|Apple Music|Spotify|SoundCloud|Bandcamp|Deezer|TIDAL|Vimeo|Twitch|Amazon Music)$/i;
// About the video, not the song. Guests, remixes and concerts stay.
const ABOUT = "(?:the )?(?:official|lyrics?|lyrical|audio|visuali[sz]er|music video|video ?clip|video|m/?v|hd|hq|4k|8k|uhd|1080p|60 ?fps|ncs(?: (?:release|10 years))?|copyright free|no copyright(?: music)?|free download|out now)";
const MARK = new RegExp(`\\s*[([【]\\s*${ABOUT}(?:[\\s,/|+&-]+(?:${ABOUT}|with|and|music|song|version|release))*\\s*[)\\]】]`, "gi");
const AGAIN = /\s*(?:[-–—]\s+(?:\d{4}\s+)?(?:digital(?:ly)?\s+)?remaster(?:ed)?(?:\s+\d{4})?(?:\s+version)?|[([](?:\d{4}\s+)?(?:digital(?:ly)?\s+)?remaster(?:ed)?(?:\s+\d{4})?(?:\s+version)?[)\]])$/i;
const BETWEEN = /\s+[-–—]\s+/;
// Spotify and Bandcamp put the song first, YouTube the singer.
const BY = /^(.+?)(?:\s+[-–—]\s+|,\s+an?\s+)(?:song and lyrics|song|single|album|ep|compilation|playlist|podcast) by (.+)$/i;
const SPOTIFY = /\s+(?:[-–—|•·]\s+(?:podcast\s+on\s+)?|on\s+)Spotify$/i;
const at = (url, host) => new RegExp(`^https?://(?:[\\w-]+\\.)*${host}(?:[:/?#]|$)`, "i").test(line(url));
// At the last of them: a title has such a sign more often than a name.
const last = (s, sign) => s.match(new RegExp(`^(.+)\\s+${sign}\\s+(.+)$`))?.slice(1);

const fromWeb = (bus, url) => /firefox|zen|chrom|brave|vivaldi|opera|edge|epiphany|librewolf|plasma-browser/i.test(line(bus))
	|| /^https?:/i.test(line(url));

// A channel is named after its singer, with something added: "AdeleVEVO", "Adele - Topic".
function singer(name) {
	const plain = name.replace(/\s+[-–—]\s+Topic$/, "");
	return /VEVO$/.test(plain) ? plain.slice(0, -4).trim().replace(/([a-zß-öø-ÿ])([A-ZÀ-ÖØ-Þ])/g, "$1 $2") : plain;
}

// { bus, url, title, artist, album } → { title, artist, album }
export function told(of) {
	let title = line(of.title), artist = line(of.artist), album = line(of.album);
	if (/^unknown( artist)?$/i.test(artist)) artist = "";
	if (/^unknown( album)?$/i.test(album)) album = "";
	// A file without tags at least has a name.
	if (!title && /^file:/.test(line(of.url))) {
		let name = line(of.url).split("/").pop();
		try { name = decodeURIComponent(name); } catch (e) { }
		title = line(name.replace(/\.\w{2,5}$/, "").replace(/_/g, " "));
	}
	if (title && fromWeb(of.bus, of.url)) {
		title = title.replace(/^\(\d+\+?\)\s+/, "");
		const apple = /\s+on Apple Music$/i.test(title), spotify = SPOTIFY.test(title) || at(of.url, "spotify\\.com");
		// Bandcamp's own sign that it plays, also on a singer's own address.
		const camp = /^▶\ufe0e/.test(title) || /\sBandcamp$/i.test(title) || at(of.url, "bandcamp\\.com");
		title = title.replace(/^▶[\ufe0e\ufe0f]?\s*(?=\S)/, "").replace(spotify ? SPOTIFY : SITES, "");
		const by = artist ? null : spotify ? title.match(BY)?.slice(1) ?? last(title, "[-–—•·]") : camp ? last(title, "\\|")
			: apple ? title.match(/^(.+) by (.+)$/)?.slice(1) : null;
		if (by) [title, artist] = by;
		const channel = artist; artist = singer(artist);
		const plain = title.replace(/\s+\|\s.*\b(?:NCS|copyright free)\b.*$/i, "").replace(MARK, "");
		// Split at the dash only when it is marked as a song or the singer is in the title. A
		// talk with a dash in its name stays whole.
		const song = plain !== title || channel !== artist || !artist;
		title = line(plain) || title;
		const dash = by ? -1 : title.search(BETWEEN);
		if (dash > 0) {
			const left = title.slice(0, dash), right = title.slice(dash).replace(BETWEEN, "");
			if (artist && same(right, artist)) { artist = right; title = left; }
			else if (song || same(left, artist)) { artist = left; title = right; }
		}
		title = title.replace(/^(["“”'‘’])(.+)(["“”'‘’])$/, "$2");
	}
	title = title.replace(AGAIN, "") || title;
	return { title: cut(title), artist: cut(artist), album: cut(album) };
}

// The address of the cover: the one the player gives, else the thumbnail of the YouTube video.
export function cover(art, url) {
	const said = String(art ?? "").trim();
	if (said) return said.replace(/^https:\/\/open\.spotify\.com\/image\//, "https://i.scdn.co/image/").replace(/^\/[\s\S]*$/, uri);
	const video = String(url ?? "").match(
		/^https?:\/\/(?:(?:www|m|music)\.)?(?:youtube\.com\/(?:watch\?(?:[^#]*&)?v=|shorts\/|live\/)|youtu\.be\/)([\w-]{11})(?![\w-])/
	);
	return video ? "https://i.ytimg.com/vi/" + video[1] + "/hqdefault.jpg" : "";
}

// The covers that are known, with one more at the end: the last forty, as many as the folder keeps (Music.qml).
export function known(kept, name, file) {
	const next = {};
	for (const n of Object.keys(kept).filter(n => n !== name).slice(-39)) next[n] = kept[n];
	next[name] = file;
	return next;
}
