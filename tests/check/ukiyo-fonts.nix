# The fonts of the themes and of every set in watari fonts, for the test machine and
# the disc image: the same files and checksums as `display_fonts` in setup/fonts.sh, which
# installs them on a real machine. All are under the SIL Open Font License; each
# keeps its OFL.txt, except M PLUS Rounded, which states it inside its files.
{ pkgs }:
let
  get = file: sha256: pkgs.fetchurl { name = baseNameOf (builtins.replaceStrings [ "%5B" "%5D" "," ] [ "-" "" "-" ] file); url = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/${file}"; inherit sha256; };
  files = {
    "fraunces/Fraunces%5BSOFT,WONK,opsz,wght%5D.ttf" = "177ff6c0f14e5550a3c624247cd1189611d4eb65d000b14944c63d967958abbb";
    "fraunces/OFL.txt" = "bdf4c22802eaf804f998195871c6b8938aac2ac14b2d78a8bd66a6f1eced833b";
    "mochiypopone/MochiyPopOne-Regular.ttf" = "9e009430e1316c271a5f34759c6b65fc343c4e806f193042528887e7235a92c6";
    "mochiypopone/OFL.txt" = "76be26178f13ef82866cf6a5c54272191bb583c203ad7035021c7681c9043558";
    "mplusrounded1c/MPLUSRounded1c-Regular.ttf" = "fd003ca21668b7f1ab5665accd1a785587b75e18b8edff65c663fa6facefd882";
    "mplusrounded1c/MPLUSRounded1c-Medium.ttf" = "8c4bf1b2b3ec7eb1956b0603197a95dafa5981e4b17053f7948d149ecc37972d";
    "mplusrounded1c/MPLUSRounded1c-Bold.ttf" = "c698330e24aadd0da80cab1f321eee9c052d41b66ef84e7e5379e81fb084a890";
    "mplusrounded1c/MPLUSRounded1c-ExtraBold.ttf" = "990f04475a93ef0c7a3fadbaa3307d449172c75ca7c0f9bd754c614b93190e15";
    "lineseedjp/LINESeedJP-Regular.ttf" = "5bd423688e032442b377e14687a629e7b2429998c10b9b06936537e7263493a5";
    "lineseedjp/LINESeedJP-Bold.ttf" = "53490f437af892d2ae7cf3bdc5ebef9db33ded119d2a53a6d447ac451d61fbd7";
    "lineseedjp/OFL.txt" = "1cfc3752ddd076bc7d461b6680e42a345f2579f91319fa04192b754b3b993f65";
    "googlesansflex/GoogleSansFlex%5BROND,opsz,slnt,wdth,wght%5D.ttf" = "a9ac770798857d5e8ac593ced42b22e40a7c08cec98319f92b0eccc2783a77ba";
    "googlesansflex/OFL.txt" = "fc13d69f63e36d284b6e383d4d1463d8ad404f0aa065e57cf961252d51063137";
    "nunito/Nunito%5Bwght%5D.ttf" = "bb55a5ca5c2042335b3991af27c4d0705d0ef41cac6164ac737fd8f2a1e85207";
    "nunito/OFL.txt" = "580df76c95a1ec5ab878ceb25bb3d85c6a076804e9c970c8c6972aea775fdf65";
    "bagelfatone/BagelFatOne-Regular.ttf" = "9286944032c5a9b20ad70940105417beae14013e0b4f5fc292425afdc4330245";
    "bagelfatone/OFL.txt" = "4f40ab196ccf674056fed8b0e6d4f918eea183a149be8a67bff1239413ebada9";
    "recursive/Recursive%5BCASL,CRSV,MONO,slnt,wght%5D.ttf" = "653221ca467f4732fe6856ac493f6c409e9f56a7674abe36b2364acc89796f7c";
    "recursive/OFL.txt" = "f9f539cf7549bd417159dbdb9c400943a5b60a7366c2c6fbde9f095173d82479";
  };
  # Not from Google Fonts: the file, its checksum, its address.
  others = [
    [ "recmonocasual/RecMonoCasual-Regular.ttf" "0f534445f3b591608b69d68de74e9cc81e5030f6a3c855db461d8a1f481cc233" "https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-Regular-1.085.ttf" ]
    [ "recmonocasual/RecMonoCasual-Italic.ttf" "4afcdb84e4ef44af2c4640f5b8f04f70c097eaaf7cc22766a8dc46ed6ee0c957" "https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-Italic-1.085.ttf" ]
    [ "recmonocasual/RecMonoCasual-Bold.ttf" "539892e40f53251caf14db86e44a9d2458b6b773adc4421b8d2892341898ba4b" "https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-Bold-1.085.ttf" ]
    [ "recmonocasual/RecMonoCasual-BoldItalic.ttf" "93ffeb304f3d431e5182fd9a5eaab7e4991efd090d2938e7a6b74bd6335db1b2" "https://raw.githubusercontent.com/arrowtype/recursive/v1.085/fonts/ArrowType-Recursive-1.085/Recursive_Code/RecMonoCasual/RecMonoCasual-BoldItalic-1.085.ttf" ]
    [ "recmonocasual/OFL.txt" "f9f539cf7549bd417159dbdb9c400943a5b60a7366c2c6fbde9f095173d82479" "https://raw.githubusercontent.com/arrowtype/recursive/v1.085/OFL.txt" ]
    [ "monaspaceradon/MonaspaceRadonVar.ttf" "aea30a6d1e481045904674f8cc90e7f14b718510ef21288f1520a6170116e909" "https://raw.githubusercontent.com/githubnext/monaspace/v1.400/fonts/Variable%20Fonts/Monaspace%20Radon/Monaspace%20Radon%20Var.ttf" ]
    [ "monaspaceradon/OFL.txt" "0e84e5f7dd6f05e74a00f2fb828ca43e489d954f5509ff0fa439ea18c0d35fe9" "https://raw.githubusercontent.com/githubnext/monaspace/v1.400/LICENSE" ]
    [ "maplemono/MapleMono-Variable.zip" "b9e57677cc4ec069ce178bd965d66cd14bd26c12e37d89d786ff959339bf8c93" "https://github.com/subframe7536/maple-font/releases/download/v7.9/MapleMono-Variable.zip" ]
  ];
in
pkgs.runCommand "ukiyo-fonts" { nativeBuildInputs = [ pkgs.unzip ]; } (pkgs.lib.concatStrings (
  pkgs.lib.mapAttrsToList (file: sum: "install -Dm644 ${get file sum} $out/share/fonts/ukiyo/${file}\n") files
  ++ map (o: "install -Dm644 ${pkgs.fetchurl { name = baseNameOf (builtins.head o); sha256 = builtins.elemAt o 1; url = builtins.elemAt o 2; }} $out/share/fonts/ukiyo/${builtins.head o}\n") others)
  + "cd $out/share/fonts/ukiyo/maplemono && unzip -q MapleMono-Variable.zip && rm MapleMono-Variable.zip\n")
