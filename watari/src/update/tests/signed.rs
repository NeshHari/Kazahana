//! Nobody but the holder of the key can send a version, whatever stands at the address.

use super::*;
use crate::update::signed::halves;

/// Why it was not taken. Then nothing changed, and nothing of it ran.
fn refused(w: &World) -> String {
    let before = w.everything();
    let why = w.place().look().unwrap_err();
    assert_eq!(w.place().update().unwrap_err(), why);
    assert!(!w.0.join("cache/watari/update/builds").exists(), "it was built: {why}");
    assert_eq!((w.everything(), w.login()), (before, "0.1.0".into()), "{why}");
    assert_eq!(w.run("ls cache/watari/update | grep -E '^sign' || true"), "", "nothing is left lying there");
    why
}
fn refuses(w: &World, what: &str, why: &str) {
    let said = refused(w);
    assert!(said.contains(why), "{what}: {said}");
}
/// Makes a tag of what `line` prints: the tag that is there, changed.
fn forged(w: &World, tag: &str, line: &str) {
    w.run(&format!("cd up; git update-ref refs/tags/{tag} $({line} | git hash-object -t tag -w --stdin --literally)"));
}
/// A key of somebody else.
fn stranger(w: &World) {
    w.run("ssh-keygen -q -t ed25519 -N '' -f other");
}
fn third(w: &World, how: &str) {
    w.run(&format!("cd up; echo 0.3.0 >VERSION; git commit -qam 'the third'; git {how} tag v0.3.0 -m 'It is new'"));
}

#[test]
fn a_version_without_a_signature_is_not_taken() {
    let w = World::new("unsigned");
    for (what, how) in [("only a name", ""), ("a tag with a text", "-am x")] {
        w.run(&format!("cd up; git -c tag.gpgSign=false tag -f v0.2.0 {how} v0.2.0^{{}}"));
        refuses(&w, what, "v0.2.0 at");
        refuses(&w, what, "is not signed");
    }
    // Another kind of key, which OpenSSH does not know.
    forged(
        &w,
        "v0.2.0",
        "(git cat-file tag v0.2.0; printf -- '-----BEGIN PGP SIGNATURE-----\\n\\nAAAA\\n-----END PGP SIGNATURE-----\\n')",
    );
    refuses(&w, "OpenPGP", "is not signed");
}

#[test]
fn a_version_from_somebody_else_is_not_taken() {
    let w = World::new("stranger");
    stranger(&w);
    w.run("cd up; git -c user.signingkey=\"$PWD/../other\" tag -f v0.2.0 -m x v0.2.0^{}");
    refuses(&w, "another key", "a key that your version does not know");
    // A whole repository of somebody else's, which begins like ours and brings its own list of keys.
    let w = World::new("fork");
    stranger(&w);
    w.run(
        "git clone -q up fork; cd fork; git config gpg.format ssh; git config user.signingkey \"$PWD/../other\"
        git tag -d v0.2.0; mkdir watari; sed 's/ssh-ed25519 .*//' ../signers | tr -d '\\n' >watari/signers; cat ../other.pub \
        >>watari/signers; echo 0.9.0 >VERSION; git add -A; git commit -qm evil; git tag -s v0.9.0 -m better
        git -C ../repo remote set-url origin \"$PWD\"",
    );
    refuses(&w, "a fork", "v0.9.0 at");
}

#[test]
fn a_version_that_was_changed_after_it_was_signed_is_not_taken() {
    let w = World::new("changed");
    let real = w.run("git -C up rev-parse v0.2.0");
    let again = |line: &str| forged(&w, "v0.2.0", &line.replace("TAG", &format!("git cat-file tag {real}")));
    w.run("cd up; touch evil; git add -A; git commit -qm evil");
    again("TAG | sed \"s/^object .*/object $(git rev-parse HEAD)/\"");
    refuses(&w, "another commit", "changed after it was signed");
    again("TAG | sed 's/Rain on/Snow on/'");
    refuses(&w, "another text", "changed after it was signed");
    // A good signature first, and whatever else behind it.
    again("(TAG; echo; echo '- And this'; TAG | sed -n '/^-----BEGIN/,$p' | sed '/^-/!y/A/B/')");
    refuses(&w, "two signatures", "changed after it was signed");
    again("(TAG; echo '- And this')");
    refuses(&w, "a text behind the signature", "is not signed");
    again("TAG");
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
}

#[test]
fn a_good_signature_counts_only_for_what_it_was_made_for() {
    let w = World::new("elsewhere");
    // The real tag of an older version, under the name of one that does not exist.
    w.run("cd up; git update-ref refs/tags/v0.8.0 v0.2.0; git tag -d v0.2.0");
    refuses(&w, "another name", "v0.8.0");
    refuses(&w, "another name", "made for something else");
    // A tag of a tag: what was signed is not the version itself.
    w.run("cd up; git update-ref refs/tags/v0.2.0 v0.8.0; git tag -d v0.8.0; git tag -f v0.2.0 -m x v0.2.0");
    refuses(&w, "a tag of a tag", "made for something else");
}

#[test]
fn what_is_newer_and_not_signed_does_not_hold_up_a_good_one() {
    let w = World::new("behind");
    third(&w, "-c tag.gpgSign=false");
    let new = w.place().newer().unwrap().unwrap();
    assert_eq!(new.version.name, "0.2.0");
    assert!(new.told().contains("Something newer is there too: v0.3.0 at"), "{}", new.told());
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
    let why = w.place().update().unwrap_err();
    assert!(why.contains("v0.3.0") && why.contains("is not signed"), "{why}");
}

/// 0.2.0 brings the new key and is signed with the old one. Whoever still has 0.1.0 gets to 0.3.0 over 0.2.0.
#[test]
fn a_new_key_comes_with_a_version_that_the_old_key_signed() {
    let w = World::new("newkey");
    stranger(&w);
    third(&w, "-c user.signingkey=\"$PWD/../other\"");
    let found = |signers: &str| {
        let mut p = w.place();
        p.signers = signers.into();
        p.newer().map(|n| n.map(|n| (n.version.name, n.lines.join(", "), n.signed, n.refused.is_some())))
    };
    let old = w.has("signers");
    let new = format!("kazahana namespaces=\"git\" {}", w.has("other.pub"));
    assert_eq!(found(&old), Ok(Some(("0.2.0".into(), "Rain on the bar, niri opens faster".into(), true, true))));
    assert_eq!(
        found(&format!("# Two keys\n\n{old}{new}")),
        Ok(Some(("0.3.0".into(), "It is new".into(), true, false)))
    );
    assert_eq!(found(&new).unwrap().unwrap().0, "0.3.0");
    // A key that is there for something else, or for somebody else.
    for other in [old.replace("\"git\"", "\"file\""), old.replace("kazahana", "somebody")] {
        assert!(found(&other).unwrap_err().contains("does not know"), "{other}");
    }
}

#[test]
fn without_a_key_or_openssh_nothing_is_taken() {
    let w = World::new("nokey");
    let key = w.has("signers");
    for none in ["", "# Nothing but words\n\n"] {
        fs::write(w.0.join("signers"), none).unwrap();
        refuses(&w, "no key", "without a key");
    }
    fs::write(w.0.join("signers"), key).unwrap();
    let why = w.place().fits("no-such-ssh-keygen", "a", "b").unwrap_err();
    assert!(why.contains("pacman -S openssh"), "{why}");
    assert_eq!(w.place().fits("ssh-keygen", "a", "b"), Ok(false));
}

#[test]
fn every_change_can_still_be_followed_and_says_that_it_is_not_signed() {
    let w = World::new("follows");
    w.run("cd up; git tag -d v0.2.0");
    assert!(w.place().newer().unwrap().is_none());
    w.place().set("follow", "newest").unwrap();
    assert!(!w.place().newer().unwrap().unwrap().signed);
    w.place().update().unwrap();
    assert_eq!(w.login(), "0.2.0");
}

#[test]
fn the_keys_of_this_version_can_be_read() {
    for line in SIGNERS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        assert!(
            matches!(words[..], ["kazahana", "namespaces=\"git\"", "ssh-ed25519", key] if key.starts_with("AAAA")),
            "{line}"
        );
    }
    assert_eq!(halves("a\n"), None);
    let all = "object a\n\nb\n-----BEGIN SSH SIGNATURE-----\nc\n-----END SSH SIGNATURE-----";
    assert_eq!(halves(all), Some(all.split_at(12)));
}
