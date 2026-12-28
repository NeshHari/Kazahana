# The step "fonts": which fonts, with their checksums, and how they are downloaded. The login screen's copy of some is
# made in login.sh.

# The themes' fonts, all under the SIL Open Font License (each folder keeps its
# OFL.txt, but M PLUS Rounded and Maple Mono, which say so inside their files).
# Ukiyo: Mochiy Pop One for headings and the clock, M PLUS Rounded for all else,
# and LINE Seed JP for Japanese where a font lacks it. Catppuccin: Nunito and
# Bagel Fat One, and the other sets. Arch packages only a few of them, so they
# come from Google Fonts' repository, at a fixed commit, because files there
# change now and then and would no longer match. Each line is the file, its
# checksum, and its address if it is not from there.
# tests/check/ukiyo-fonts.nix has the same list for the test machine: change both.
google_fonts=https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl
display_fonts=(
	"fraunces/Fraunces%5BSOFT,WONK,opsz,wght%5D.ttf 177ff6c0f14e5550a3c624247cd1189611d4eb65d000b14944c63d967958abbb"
	"fraunces/OFL.txt bdf4c22802eaf804f998195871c6b8938aac2ac14b2d78a8bd66a6f1eced833b"
	"mochiypopone/MochiyPopOne-Regular.ttf 9e009430e1316c271a5f34759c6b65fc343c4e806f193042528887e7235a92c6"
	"mochiypopone/OFL.txt 76be26178f13ef82866cf6a5c54272191bb583c203ad7035021c7681c9043558"
	"mplusrounded1c/MPLUSRounded1c-Regular.ttf fd003ca21668b7f1ab5665accd1a785587b75e18b8edff65c663fa6facefd882"
	"mplusrounded1c/MPLUSRounded1c-Medium.ttf 8c4bf1b2b3ec7eb1956b0603197a95dafa5981e4b17053f7948d149ecc37972d"
	"mplusrounded1c/MPLUSRounded1c-Bold.ttf c698330e24aadd0da80cab1f321eee9c052d41b66ef84e7e5379e81fb084a890"
	"mplusrounded1c/MPLUSRounded1c-ExtraBold.ttf 990f04475a93ef0c7a3fadbaa3307d449172c75ca7c0f9bd754c614b93190e15"
	"lineseedjp/LINESeedJP-Regular.ttf 5bd423688e032442b377e14687a629e7b2429998c10b9b06936537e7263493a5"
	"lineseedjp/LINESeedJP-Bold.ttf 53490f437af892d2ae7cf3bdc5ebef9db33ded119d2a53a6d447ac451d61fbd7"
	"lineseedjp/OFL.txt 1cfc3752ddd076bc7d461b6680e42a345f2579f91319fa04192b754b3b993f65"
	# Catppuccin and its other sets ("watari fonts NAME").
	"googlesansflex/GoogleSansFlex%5BROND,opsz,slnt,wdth,wght%5D.ttf a9ac770798857d5e8ac593ced42b22e40a7c08cec98319f92b0eccc2783a77ba"
	"googlesansflex/OFL.txt fc13d69f63e36d284b6e383d4d1463d8ad404f0aa065e57cf961252d51063137"
	"nunito/Nunito%5Bwght%5D.ttf bb55a5ca5c2042335b3991af27c4d0705d0ef41cac6164ac737fd8f2a1e85207"
	"nunito/OFL.txt 580df76c95a1ec5ab878ceb25bb3d85c6a076804e9c970c8c6972aea775fdf65"
	"bagelfatone/BagelFatOne-Regular.ttf 9286944032c5a9b20ad70940105417beae14013e0b4f5fc292425afdc4330245"
	"bagelfatone/OFL.txt 4f40ab196ccf674056fed8b0e6d4f918eea183a149be8a67bff1239413ebada9"
	"recursive/Recursive%5BCASL,CRSV,MONO,slnt,wght%5D.ttf 653221ca467f4732fe6856ac493f6c409e9f56a7674abe36b2364acc89796f7c"
	"recursive/OFL.txt f9f539cf7549bd417159dbdb9c400943a5b60a7366c2c6fbde9f095173d82479"
	# For the terminal and code ("watari fonts code NAME"), from the projects' own repositories.
	"recmonocasual/RecMonoCasual-Regular.ttf 0f534445f3b591608b69d68de74e9cc81e5030f6a3c855db461d8a1f481cc233 https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-Regular-1.085.ttf"
	"recmonocasual/RecMonoCasual-Italic.ttf 4afcdb84e4ef44af2c4640f5b8f04f70c097eaaf7cc22766a8dc46ed6ee0c957 https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-Italic-1.085.ttf"
	"recmonocasual/RecMonoCasual-Bold.ttf 539892e40f53251caf14db86e44a9d2458b6b773adc4421b8d2892341898ba4b https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-Bold-1.085.ttf"
	"recmonocasual/RecMonoCasual-BoldItalic.ttf 93ffeb304f3d431e5182fd9a5eaab7e4991efd090d2938e7a6b74bd6335db1b2 https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-BoldItalic-1.085.ttf"
	"recmonocasual/OFL.txt f9f539cf7549bd417159dbdb9c400943a5b60a7366c2c6fbde9f095173d82479 https://raw.githubusercontent.com/arrowtype/recursive/v1.085/OFL.txt"
	"monaspaceradon/MonaspaceRadonVar.ttf aea30a6d1e481045904674f8cc90e7f14b718510ef21288f1520a6170116e909 https://raw.githubusercontent.com/githubnext/monaspace/v1.400/fonts/Variable%20Fonts/Monaspace%20Radon/Monaspace%20Radon%20Var.ttf"
	"monaspaceradon/OFL.txt 0e84e5f7dd6f05e74a00f2fb828ca43e489d954f5509ff0fa439ea18c0d35fe9 https://raw.githubusercontent.com/githubnext/monaspace/v1.400/LICENSE"
	"maplemono/MapleMono-Variable.zip b9e57677cc4ec069ce178bd965d66cd14bd26c12e37d89d786ff959339bf8c93 https://github.com/subframe7536/maple-font/releases/download/v7.9/MapleMono-Variable.zip"
)

fonts="${XDG_DATA_HOME:-$HOME/.local/share}/fonts/ukiyo"
build_fonts() {
	local entry file sum url part running=() bad=
	wants curl bsdtar
	: >"$work/fonts.wrong"
	rm -f "${fonts:?}"/*/.part.* # from an interrupted run
	now "downloading them"
	for entry in "${display_fonts[@]}"; do
		read -r file sum url <<<"$entry"
		part="$fonts/${file%%/*}"
		[[ -f $part/${file#*/} ]] && [[ $(sha256sum <"$part/${file#*/}") == "$sum  -" ]] && continue
		mkdir -p "$part"
		one_font "${url:-$google_fonts/$file}" "$sum" "$part" "${file#*/}" >>"$work/fonts.wrong" & running+=($!)
		# Six at once.
		if ((${#running[@]} == 6)); then wait "${running[0]}" || bad=1; running=("${running[@]:1}"); fi
		if [[ -n $bad ]]; then break; fi
	done
	for part in "${running[@]}"; do wait "$part" || bad=1; done
	# The first is enough: without a network all six say the same.
	head -n 2 "$work/fonts.wrong"
	rm "${work:?}/fonts.wrong"
	[[ -z $bad ]]
}
one_font() {
	local tmp said
	tmp="$(mktemp "$3/.part.XXXXXX")"
	said="$(download "$1" "$2" "$tmp")" || { echo "$said"; return 1; }
	mv "$tmp" "$3/$4"
}
after_fonts() {
	local into="$fonts"
	wants fc-cache
	# Maple Mono comes only as an archive. It is kept, so that the next run sees that it is there.
	bsdtar -xf "$into/maplemono/MapleMono-Variable.zip" -C "$into/maplemono" || { echo "Could not unpack Maple Mono."; return 1; }
	fc-cache -f "$into" >/dev/null
	local known family
	known="$(fc-list : family)"
	for family in Fraunces "Mochiy Pop One" "Rounded Mplus 1c" "LINE Seed JP" "Google Sans Flex" Nunito "Bagel Fat One" Recursive \
		"Maple Mono" "Rec Mono Casual" "Monaspace Radon Var"; do
		[[ $known == *"$family"* ]] || { echo "The fonts are in $into, but fontconfig does not find $family."; return 1; }
	done
	if [[ -d /usr/share/watari/island ]]; then login_fonts; fi
}
