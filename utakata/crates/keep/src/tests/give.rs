//! Pictures, in and out.
use super::*;

#[test]
fn files_beside() {
    const DAY: u64 = 86_400_000;
    let f = Folder::new("beside");
    let mut k = f.open("a");
    let p = k.put_file("../../My Photo (1).PNG", b"picture").unwrap();
    assert!(p.starts_with("files/My-Photo-1-") && p.ends_with(".png"), "{p}");
    assert_eq!(k.put_file("My Photo (1).PNG", b"picture").unwrap(), p);
    let q = k.put_file("", b"other").unwrap();
    fs::write(f.0.join("files/mine.png"), "not ours").unwrap();
    assert_eq!(fs::read(k.file(&p).unwrap()).unwrap(), b"picture");
    for bad in ["../x", "/etc/passwd", ".utakata/about", "files/../../x", ""] {
        assert_eq!(k.file(bad), None, "{bad}")
    }
    let id = k.make(&format!("look ![]({p})\n"), NOW).unwrap();
    k.settle().unwrap();
    let now =
        u64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap();
    let tidy = |k: &mut Keep, now| {
        k.tidy(now).unwrap();
        k.settle().unwrap();
        ms(50);
        k.settle().unwrap()
    };
    tidy(&mut k, now);
    assert!(k.file(&q).is_some(), "only just put there");
    tidy(&mut k, now + 2 * DAY);
    assert!(k.file(&q).is_none() && k.file(&p).is_some() && k.file("files/mine.png").is_some());
    // The past still shows it.
    k.write(&id, "no picture\n", now + 3 * DAY).unwrap();
    k.settle().unwrap();
    tidy(&mut k, now + 5 * DAY);
    assert!(k.file(&p).is_some());
    k.throw(&id, now + 5 * DAY).unwrap();
    k.forget(&id).unwrap();
    tidy(&mut k, now + 6 * DAY);
    assert!(k.file(&p).is_none() && k.file("files/mine.png").is_some());
}

/// Names that end like ours, and ours named in the middle of a sentence.
#[test]
fn only_what_was_put_there_goes() {
    const DAY: u64 = 86_400_000;
    let f = Folder::new("theirs");
    let mut k = f.open("a");
    let mine = ["scan-20261224.pdf", "holiday-pictures.zip", "report-december.pdf"];
    for n in mine {
        disk::make(&f.0.join("files")).unwrap();
        fs::write(f.0.join("files").join(n), n).unwrap();
    }
    let said: Vec<String> = ["a", "b", "c", "d"].map(|t| k.put_file("photo.png", t.as_bytes()).unwrap()).into();
    let changed = k.put_file("drawing.png", b"first").unwrap();
    fs::write(f.0.join(&changed), "drawn further").unwrap();
    let id = k.make("words", NOW).unwrap();
    k.write(&id, &format!("see `{}`, {}. Or {}|300\n", said[0], said[1], said[2]), NOW + 1).unwrap();
    k.settle().unwrap();
    // Only the note names them, not its past.
    let _ = fs::remove_dir_all(f.0.join(".utakata/past").join(&id));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    k.tidy(now + 2 * DAY).unwrap();
    k.settle().unwrap();
    ms(50);
    k.settle().unwrap();
    for n in mine {
        assert!(f.0.join("files").join(n).exists(), "{n}")
    }
    assert_eq!(said.iter().map(|p| f.0.join(p).exists()).collect::<Vec<_>>(), [true, true, true, false]);
    assert!(f.0.join(&changed).exists());
}

#[test]
fn everything_out_and_in() {
    let (f, g, out) = (Folder::new("out"), Folder::new("in"), Folder::new("between"));
    let mut k = f.open("a");
    let p = k.put_file("a.png", b"picture").unwrap();
    let one = k.make(&format!("One\n![]({p})"), NOW).unwrap();
    k.settle().unwrap();
    k.write(&one, &format!("One\nmore\n![]({p})"), NOW + 100_000).unwrap();
    let two = k.make("Two", NOW + 5).unwrap();
    k.throw(&two, NOW + 9).unwrap();
    k.make("One", NOW + 6).unwrap();
    fs::write(f.0.join("foreign.md"), "foreign").unwrap();
    k.look().unwrap();
    let tar = out.0.join("all.tar");
    k.give_all(&tar).unwrap();
    assert_eq!(k.give_folder(&out.0.join("txt"), "txt").unwrap(), 3);
    assert_eq!(fs::read_to_string(out.0.join("txt/foreign.txt")).unwrap(), "foreign");
    assert!(
        out.0.join("txt/One.txt").exists()
            && out.0.join("txt/One 2.txt").exists()
            && out.0.join("txt").join(&p).exists()
    );

    let mut n = g.open("b");
    let t = n.take_in(&tar).unwrap();
    assert_eq!((t.notes.len(), t.left.len(), n.thrown().len()), (3, 0, 1));
    assert_eq!(n.note(&one).map(|n| (&n.text, n.made, n.changed)), k.note(&one).map(|n| (&n.text, n.made, n.changed)));
    n.settle().unwrap();
    assert_eq!(n.past(&one).unwrap(), k.past(&one).unwrap());
    assert!(n.file(&p).is_some());
    // Again: nothing new. After a change: the old one beside it, not over it.
    assert_eq!(n.take_in(&tar).unwrap(), Taken::default());
    n.write(&one, "mine", NOW).unwrap();
    assert_eq!(n.take_in(&tar).unwrap().notes.len(), 1);
    assert_eq!(n.note(&one).unwrap().text, "mine");
    drop(n);
    assert_eq!(g.open("b").notes().len(), 4);

    // A folder of others: Markdown with pictures, plain texts, and what is no text.
    let o = out.0.join("others");
    fs::create_dir_all(o.join("sub/img")).unwrap();
    fs::write(o.join("sub/img/a b.png"), "png").unwrap();
    fs::write(o.join("sub/trip.md"), "# Trip\n![x](img/a%20b.png) ![](../../all.tar) [w](https://example.org/a)\n")
        .unwrap();
    fs::write(o.join("Untitled.txt"), "\u{feff}only words\r\n").unwrap();
    fs::write(o.join("bad.txt"), b"\xff").unwrap();
    let h = Folder::new("others");
    let mut n = h.open("c");
    let t = n.take_in(&o).unwrap();
    assert_eq!((t.notes.len(), t.left), (2, vec![o.join("bad.txt")]));
    let trip = &n.titled("trip").unwrap().text;
    assert!(
        trip.contains("![x](files/a-b-") && trip.contains("(../../all.tar)") && trip.contains("https://example.org/a"),
        "{trip}"
    );
    assert_eq!(n.titled("untitled").unwrap().text, "Untitled\n\nonly words\n");
    assert!(n.take_in(&h.0).is_err());
}

/// On a new device, Syncthing may bring pictures and pasts before their notes, and they look old.
/// Tidying them away here would delete them on the other device too.
#[test]
fn what_comes_first_waits_for_its_note() {
    const DAY: u64 = 86_400_000;
    let (f, g) = (Folder::new("first"), Folder::new("second"));
    let mut k = f.open("a");
    let p = k.put_file("a.png", b"picture").unwrap();
    let id = k.make("words\n", NOW).unwrap();
    k.settle().unwrap();
    k.write(&id, &format!("other words ![]({p})\n"), NOW + 90_000).unwrap();
    k.settle().unwrap();
    drop(k);
    let past = format!(".utakata/past/{id}/a");
    let mut k = g.open("b");
    let old = std::time::SystemTime::now() - Duration::from_secs(300 * 86_400);
    for n in [&p, &past] {
        let to = g.0.join(n);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(f.0.join(n), &to).unwrap();
        fs::File::options().append(true).open(&to).unwrap().set_modified(old).unwrap();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let tidy = |k: &mut Keep, now| {
        k.tidy(now).unwrap();
        k.settle().unwrap();
        ms(50);
        k.settle().unwrap()
    };
    tidy(&mut k, now);
    assert!(g.0.join(&p).exists() && g.0.join(&past).exists());
    // Their notes never came.
    tidy(&mut k, now + 31 * DAY);
    tidy(&mut k, now + 32 * DAY);
    assert!(!g.0.join(&p).exists() && !g.0.join(&past).exists());
}
