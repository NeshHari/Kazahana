//! What a program is called, from its file, its arguments and its own word for itself; and which of them
//! the desktop stands on.

/// What the desktop depends on. Closing one of these ends more than itself.
pub(super) fn stands(name: &str) -> bool {
    const EXACT: [&str; 14] = [
        "minato",
        "niri",
        "niri-session",
        "Hyprland",
        "hyprland",
        "start-hyprland",
        "quickshell",
        "qs",
        "watari",
        "dbus-daemon",
        "wireplumber",
        "login",
        "greetd",
        "Xwayland",
    ];
    // The kernel cuts names after 15 letters, so two of these are short.
    const BEGIN: [&str; 8] =
        ["xmonad", "systemd", "sd-pam", "dbus-broker", "pipewire", "xdg-desktop-por", "gnome-keyring", "polkit"];
    EXACT.contains(&name) || BEGIN.iter().any(|b| name.starts_with(b))
}
pub(super) fn last(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}
/// Without what packagers put around a name: ".firefox-wrapped", "soffice-bin".
pub(super) fn dress(name: &str) -> &str {
    let mut name = name;
    if let Some(inner) = name.strip_prefix('.').filter(|n| n.trim_end_matches('_').ends_with("-wrapped")) {
        name = inner;
        while let Some(less) = name.trim_end_matches('_').strip_suffix("-wrapped") {
            name = less;
        }
    }
    name.strip_suffix("-bin").filter(|n| !n.is_empty()).unwrap_or(name)
}
/// The name of a program: its file; its script, if the file only runs scripts; what the kernel
/// calls it, if we may not see the file.
pub(super) fn called(exe: Option<&str>, comm: &str, args: &[&str], is_file: &dyn Fn(&str) -> bool) -> String {
    let own = comm.trim_start_matches('(').trim_end_matches(')');
    // The kernel keeps only 15 letters. The rest is in its command line.
    let whole = args.iter().take(2).map(|a| last(a)).find(|a| own.len() == 15 && a.starts_with(own));
    let own = dress(whole.unwrap_or(own));
    let name = match exe {
        Some(path) => dress(last(path.strip_suffix(" (deleted)").unwrap_or(path))),
        None => own,
    };
    // One file that is many programs.
    let name = if matches!(name, "coreutils" | "busybox" | "toybox") { own } else { name };
    let name = script(name, args, is_file).unwrap_or(name);
    if name.is_empty() { comm.to_owned() } else { name.to_owned() }
}
/// The script an interpreter runs. None if it is no interpreter, or if what it runs is no
/// file, as in bash -c "…".
fn script<'a>(runs: &str, args: &[&'a str], is_file: &dyn Fn(&str) -> bool) -> Option<&'a str> {
    let version =
        |name: &str| runs.strip_prefix(name).is_some_and(|v| v.bytes().all(|b| b.is_ascii_digit() || b == b'.'));
    // Options that take a value, and those that are followed by code.
    let (values, code): (&[&str], &[char]) = match runs {
        "bash" | "sh" | "dash" => (&["-o", "-O", "+O", "--rcfile", "--init-file"], &['c']),
        "node" | "nodejs" => (&["-r", "--require", "--import", "--loader", "-C"], &['e', 'p']),
        "java" => (&["-cp", "-classpath", "--class-path", "-p", "--module-path", "--add-modules"], &[]),
        "bwrap" => (&[], &[]),
        _ if runs.starts_with("electron") => (&["-r", "--require"], &[]),
        _ if version("python") => (&["-W", "-X"], &['c', 'm']),
        _ if version("perl") => (&[], &['e', 'E']),
        _ if version("ruby") => (&["-r", "-I"], &['e']),
        _ => return None,
    };
    let mut rest = args.iter().skip(1).copied();
    if runs == "bwrap" {
        // It takes many files as values. What it runs comes after "--".
        let inside = args.iter().position(|a| *a == "--").and_then(|at| args.get(at + 1))?;
        return Some(dress(last(inside))).filter(|n| !n.is_empty());
    }
    while let Some(arg) = rest.next() {
        if values.contains(&arg) {
            rest.next();
        } else if arg.starts_with("--") && arg.len() > 2 {
            if matches!(arg, "--eval" | "--print") {
                return None;
            }
        } else if arg.starts_with('-') || (arg.starts_with('+') && arg.len() == 2) {
            if arg.len() < 5 && arg.ends_with(code) {
                return None;
            }
        } else {
            return Some(arg).filter(|a| is_file(a)).map(titled).filter(|n| !n.is_empty());
        }
    }
    None
}
/// A script's name without its ending.
fn titled(path: &str) -> &str {
    let name = last(path);
    if name.ends_with(".asar") {
        // Every Electron program is called app.asar: the folder has its name.
        let folder = path.rsplit('/').skip(1).find(|p| !matches!(*p, "" | "resources" | "app" | "lib"));
        return dress(folder.unwrap_or(name));
    }
    let ends = [".py", ".js", ".mjs", ".cjs", ".sh", ".pl", ".rb", ".jar"];
    dress(ends.iter().find_map(|e| name.strip_suffix(e)).unwrap_or(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_programs() {
        let of = |exe: &str, line: &str| {
            let args: Vec<&str> = line.split(' ').collect();
            let is_file = |a: &str| a.contains('.') || a.starts_with("/bin/");
            called((!exe.is_empty()).then_some(exe), "a comm", &args, &is_file)
        };
        assert_eq!(of("/usr/lib/firefox/firefox", "firefox"), "firefox");
        assert_eq!(of("/nix/store/x/bin/.firefox-wrapped", "firefox"), "firefox");
        assert_eq!(of("/nix/store/x/bin/.qs-wrapped-wrapped_ (deleted)", "qs"), "qs");
        assert_eq!(of("/usr/lib/libreoffice/soffice-bin", "x"), "soffice");
        assert_eq!(of("/opt/a b/My App", "x"), "My App");
        assert_eq!(of("/usr/bin/python3.12", "python3 -u /opt/tool/watch.py --now"), "watch");
        assert_eq!(of("/usr/bin/python3.12", "python3 -m http.server"), "python3.12");
        assert_eq!(of("/usr/bin/python3.12", "python3 -X dev.x a.py"), "a");
        assert_eq!(of("/usr/bin/bash", "bash -c sleep.sh"), "bash");
        assert_eq!(of("/usr/bin/bash", "-bash"), "bash");
        assert_eq!(of("/usr/bin/bash", "/bin/bash /bin/backup"), "backup");
        assert_eq!(of("/usr/bin/bash", "bash gone more.sh"), "bash");
        assert_eq!(of("/usr/bin/node", "node --inspect server.mjs"), "server");
        assert_eq!(of("/usr/bin/node", "node -e a.b"), "node");
        assert_eq!(of("/usr/lib/jvm/bin/java", "java -cp a.jar:b.jar -jar /opt/plan.jar"), "plan");
        assert_eq!(of("/usr/bin/bwrap", "bwrap --ro-bind /etc/a.b /etc/a.b -- /app/bin/steam -x"), "steam");
        assert_eq!(of("/usr/lib/electron37/electron", "electron /usr/lib/slack/resources/app.asar"), "slack");
        assert_eq!(of("/usr/lib/electron37/electron", "electron --type=zygote"), "electron");
        assert_eq!(of("/usr/bin/pythonista", "pythonista a.py"), "pythonista");
        // We may not see the file: the kernel's name, completed where it is cut off.
        assert_eq!(of("", ""), "a comm");
        let none = |_: &str| false;
        let cut = ["/usr/lib/systemd/systemd-journald"];
        assert_eq!(called(None, "systemd-journal", &cut, &none), "systemd-journald");
        assert_eq!(called(None, "(sd-pam)", &["(sd-pam)"], &none), "sd-pam");
        assert_eq!(called(Some("/nix/store/x/bin/coreutils"), "sleep", &["sleep", "5"], &none), "sleep");
    }

    #[test]
    fn what_the_desktop_stands_on() {
        for name in [
            "minato",
            "xmonad-aarch64-linux",
            "qs",
            "watari",
            "systemd",
            "pipewire-pulse",
            "xdg-desktop-portal-gtk",
            "sd-pam",
            "polkit-kde-agent",
            "Xwayland",
            "gnome-keyring-daemon",
            "Hyprland",
            "dbus-broker-launch",
        ] {
            assert!(stands(name), "{name}");
        }
        for name in ["firefox", "riverside", "qsynth", "watariman", "loginctl", "niri-tool"] {
            assert!(!stands(name), "{name}");
        }
    }
}
