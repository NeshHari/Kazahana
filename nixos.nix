# The packages and the session. The configs themselves are linked by ./setup.sh.
{ pkgs, ... }:
let
  # the eww scripts call "python" and use GTK through it
  python =
    let
      env = pkgs.python3.withPackages (p: [ p.dbus-python p.pygobject3 p.requests ]);
      types = pkgs.lib.makeSearchPath "lib/girepository-1.0" (with pkgs; [
        gtk3 gdk-pixbuf glib.out pango.out harfbuzz at-spi2-core gobject-introspection
      ]);
    in
    pkgs.runCommand "eww-python" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
      for name in python python3; do
        makeWrapper ${env}/bin/python3 $out/bin/$name --prefix GI_TYPELIB_PATH : ${types}
      done
    '';
in
{
  services.xserver = {
    enable = true;
    windowManager.xmonad = {
      enable = true;
      enableContribAndExtras = true;
    };
    # what .xinitrc does on Arch
    displayManager.sessionCommands = ''
      unclutter &
      dunst &
      greenclip daemon &
      ${pkgs.polkit_gnome}/libexec/polkit-gnome-authentication-agent-1 &
      xset r rate 350 35
      xsetroot -cursor_name left_ptr
      [ -f ~/.Xmodmap ] && xmodmap ~/.Xmodmap
      xcape -e 'Control_L=Escape' -t 1000
    '';
  };

  programs.fish.enable = true;
  programs.dconf.enable = true;
  security.polkit.enable = true;
  hardware.bluetooth.enable = true;
  networking.networkmanager.enable = true;
  services.pipewire = {
    enable = true;
    alsa.enable = true;
    pulse.enable = true;
  };

  # picom.conf, starship.toml and the like are read from the home folder
  environment.systemPackages = with pkgs; [
    git stow
    # the desktop
    autorandr dunst eww feh graphicsmagick haskellPackages.greenclip jgmenu
    libnotify picom playerctl polybar pulseaudio rofi unclutter wmctrl xcape xdo
    xdotool xdg-utils xmessage xmodmap xprop xrandr xset xsetroot killall python
    # programs
    alacritty bat betterlockscreen btop cava easyeffects fd firefox flameshot
    fzf glava kitty lazygit lxappearance scrot starship thunar zoxide
    # the look
    beauty-line-icon-theme catppuccin-cursors.mochaDark
    (catppuccin-gtk.override { variant = "mocha"; })
  ];

  fonts.packages = with pkgs; [
    fira-code font-awesome nerd-fonts.jetbrains-mono noto-fonts
  ];
}
