//! Password managers and programs that show one-time codes, by the app IDs of their
//! windows. What is copied in them is never kept, whether they mark it as a secret or not.

use std::collections::HashSet;

pub struct Known {
    pub name: &'static str,
    /// The lists show the first one. Case does not matter.
    pub ids: &'static [&'static str],
}
const fn k(name: &'static str, ids: &'static [&'static str]) -> Known {
    Known { name, ids }
}

pub const ALL: &[Known] = &[
    // These mark their copies themselves, in most versions and most ways of copying.
    k("KeePassXC", &["org.keepassxc.KeePassXC", "keepassxc"]),
    k("Bitwarden", &["bitwarden", "com.bitwarden.desktop"]),
    k("1Password", &["1password", "com.onepassword.OnePassword"]),
    k("Proton Pass", &["proton-pass", "Proton Pass", "me.proton.Pass"]),
    k("KWalletManager", &["org.kde.kwalletmanager", "org.kde.kwalletmanager5", "kwalletmanager5"]),
    k("QtPass", &["qtpass", "org.ijhack.qtpass"]),
    k("Padloc", &["padloc"]),
    // These do not, or it is not known.
    k("Secrets", &["org.gnome.World.Secrets"]),
    k("Passwords and Keys", &["org.gnome.seahorse.Application", "org.gnome.Seahorse", "seahorse"]),
    k("Authenticator", &["com.belmoussaoui.Authenticator"]),
    k("Ente Auth", &["io.ente.auth", "enteauth"]),
    k("Enpass", &["enpass", "io.enpass.Enpass"]),
    k("NordPass", &["nordpass", "com.nordpass.NordPass"]),
    k("Buttercup", &["buttercup"]),
];

pub fn of(names: &HashSet<String>) -> Option<&'static Known> {
    ALL.iter().find(|k| k.ids.iter().any(|i| names.contains(&i.to_lowercase())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_is_there_twice() {
        let ids: Vec<String> = ALL.iter().flat_map(|k| k.ids).map(|i| i.to_lowercase()).collect();
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
        assert!(of(&HashSet::from(["org.keepassxc.keepassxc".into()])).is_some_and(|k| k.name == "KeePassXC"));
        assert!(of(&HashSet::from(["firefox".into()])).is_none());
    }
}
