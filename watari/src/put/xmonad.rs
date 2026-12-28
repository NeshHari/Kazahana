//! xmonad's windows, in its own words: it says its layouts and gets them back, with the numbers its
//! windows have by then. On its side Custom.MyCrossing reads and writes this.

use super::*;
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

/// xmonad gets a message and answers in a file, whose last word is the one it was asked with.
pub(super) fn xmonad_hears(env: &Env, what: &str) -> io::Result<String> {
    let word = format!("{}-{}", std::process::id(), now_ms());
    Xmonad.ask(env, &format!("command {what} {word}"))?;
    let (path, until) = (runtime().join("xmonad/_CROSSING"), Instant::now() + patience(1500));
    let end = format!("said\t{word}");
    while Instant::now() < until {
        if let Some(said) =
            fs::read_to_string(&path).ok().and_then(|t| Some(t.trim_end().strip_suffix(&end)?.to_string()))
        {
            return Ok(said);
        }
        thread::sleep(Duration::from_millis(2));
    }
    Err(io::Error::other(format!("xmonad did not answer {what}")))
}
/// xmonad's texts contain its windows by number, `#4278190082`, and by the name the compositor
/// gives them, `"18000001"`. Here they are rewritten with our numbers: `#=7=`, `"=7="`.
fn ours(text: &str, ids: &Ids, shots: &Ids) -> String {
    let (mut all, mut rest) = (String::new(), text);
    while let Some(i) = rest.find(['#', '"']) {
        let (before, from) = rest.split_at(i);
        all.push_str(before);
        let inner = &from[1..];
        if from.starts_with('#') {
            let digits = inner.find(|c: char| !c.is_ascii_digit()).map_or(inner, |n| &inner[..n]);
            // The compositor's numbers start there, so no colour is mistaken for a window.
            let one = digits.parse::<u64>().is_ok_and(|n| (0xff00_0000..=0xffff_ffff).contains(&n));
            match ids.get(digits) {
                Some(who) if one => all.push_str(&format!("#={who}=")),
                _ if one => all.push_str("#0"),
                _ => all.push_str(&from[..1 + digits.len()]),
            }
            rest = &inner[digits.len()..];
        } else {
            // A quoted string, up to its end.
            let mut escaped = false;
            let end = inner
                .find(|c: char| {
                    let ends = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    ends
                })
                .unwrap_or(inner.len());
            match shots.get(&inner[..end]) {
                Some(who) => all.push_str(&format!("\"={who}=")),
                None => all.push_str(&from[..1 + end]),
            }
            let close = (inner.len() - end).min(1);
            all.push_str(&inner[end..end + close]);
            rest = &inner[end + close..];
        }
    }
    all + rest
}
/// And back, with the ids they have now. A window that is gone becomes none.
fn theirs(text: &str, ids: &HashMap<u64, String>, shots: &HashMap<u64, String>) -> String {
    let (mut all, mut rest) = (String::new(), text);
    while let Some(i) = rest.find("#=").into_iter().chain(rest.find("\"=")).min() {
        let (before, from) = rest.split_at(i);
        all.push_str(before);
        all.push_str(&from[..1]);
        let inner = &from[2..];
        match inner.split_once('=').and_then(|(who, after)| Some((who.parse::<u64>().ok()?, after))) {
            Some((who, after)) => {
                all.push_str(if from.starts_with('#') {
                    ids.get(&who).map_or("0", String::as_str)
                } else {
                    shots.get(&who).map_or("gone", String::as_str)
                });
                rest = after;
            }
            None => {
                all.push('=');
                rest = inner;
            }
        }
    }
    all + rest
}
/// The name by which the compositor knows each window.
fn shots(desk: &Value) -> Vec<(String, String)> {
    list(&desk["ws"])
        .iter()
        .flat_map(|s| list(&s["wins"]))
        .chain(list(&desk["pads"]))
        .filter_map(|w| Some((w["shot"].as_str()?.to_string(), w["id"].as_str()?.to_string())))
        .collect()
}
/// Add what Custom.MyCrossing reports: the layouts, and the exact place of each floating window.
pub(super) fn xmonad_adds(kept: &mut Kept, desk: &Value, said: &str, ids: &Ids) {
    let lines: Vec<Vec<&str>> = said.lines().map(|l| l.split('\t').collect()).collect();
    let shots: Ids = shots(desk).into_iter().filter_map(|(s, id)| Some((s, *ids.get(&id)?))).collect();
    kept.spaces.iter_mut().for_each(|s| s.own.clear());
    for l in &lines {
        match l[..] {
            ["space", name, layout] => {
                if let Some(s) = kept.spaces.iter_mut().find(|s| s.name == name) {
                    s.own = ours(layout, ids, &shots);
                }
            }
            ["float", id, place] => {
                let parts: Vec<Part> = place
                    .split(' ')
                    .filter_map(|p| p.split_once('/'))
                    .filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
                    .collect();
                if let (Some(who), Ok(at)) = (ids.get(id), Spot::try_from(parts))
                    && let Some(w) =
                        kept.spaces.iter_mut().flat_map(|s| &mut s.wins).chain(&mut kept.pads).find(|w| w.who == *who)
                {
                    // All of the screen, over the tiles: how xmonad shows a program that is fullscreen.
                    w.full |= at[0].0 == 0 && at[1].0 == 0 && at[2].0 == at[2].1 && at[3].0 == at[3].1;
                    w.float = Some(at);
                }
            }
            ["away", id] => kept.away.extend(ids.get(id)),
            ["more", name, state] => kept.more.push((name.to_string(), ours(state, ids, &shots))),
            _ => {}
        }
    }
    // The first floating window in its order is on top.
    for s in &mut kept.spaces {
        s.wins.iter_mut().rev().filter(|w| w.float.is_some()).enumerate().for_each(|(i, w)| w.over = i + 1);
    }
}
/// The windows of a workspace in xmonad's order: the floating ones swap places among themselves, so
/// that the topmost comes first.
fn from_above(wins: &[Was]) -> Vec<&Was> {
    let mut floats: Vec<&Was> = wins.iter().filter(|w| w.float.is_some()).collect();
    floats.sort_by_key(|w| std::cmp::Reverse(w.over));
    let mut floats = floats.into_iter();
    wins.iter().map(|w| if w.float.is_some() { floats.next().unwrap_or(w) } else { w }).collect()
}
/// Readable only by this user from the moment it exists.
pub(super) fn write_own(path: &std::path::Path, text: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&new)?.write_all(text.as_bytes())?;
    fs::rename(new, path)
}

/// The orders in the form Custom.MyCrossing reads.
pub(super) fn xmonad_wish(now: &Now, desk: &Value) -> String {
    let who: HashMap<&str, u64> = now.ids.iter().map(|(who, id)| (id.as_str(), *who)).collect();
    let shots = shots(desk).into_iter().filter_map(|(s, id)| Some((*who.get(id.as_str())?, s))).collect();
    let theirs = |text: &str| theirs(text, now.ids, &shots);
    let place = |s: &Spot| s.iter().map(|p| format!("{}/{}", p.0, p.1.max(1))).collect::<Vec<_>>().join(" ");
    let mut all = vec![];
    for s in now.spaces().into_iter().filter(|s| now.needs_room(s)) {
        let front = now.fronts.get(&s.name).map(String::as_str);
        let wins: Vec<String> = from_above(&s.wins)
            .into_iter()
            .filter_map(|w| now.id(w.who))
            .map(|id| if Some(id) == front { format!("*{id}") } else { id.to_string() })
            .collect();
        // Full (M-S-f) belongs to the workspace there. A window that is fullscreen by itself floats.
        let full = s.wins.iter().any(|w| w.full && w.float.is_none() && front.is_some() && now.id(w.who) == front);
        all.push(format!(
            "space\t{}\t{}\t{}\t{}",
            s.name,
            if full { "full" } else { "-" },
            wins.join(" "),
            theirs(&s.own)
        ));
    }
    let named = |w: &u64| now.want.of(*w).is_some_and(|s| now.only.is_none_or(|o| o.contains(&s.name)));
    all.extend(now.want.away.iter().filter(|w| named(w)).filter_map(|w| now.id(*w)).map(|id| format!("away\t{id}")));
    all.push(format!("pads\t{}", now.want.pads.iter().filter_map(|w| now.id(w.who)).collect::<Vec<_>>().join(" ")));
    // Not those of other workspaces: somebody may have moved them since.
    all.extend(
        now.spaces()
            .into_iter()
            .flat_map(|s| &s.wins)
            .chain(&now.want.pads)
            .filter_map(|w| Some(format!("float\t{}\t{}", now.id(w.who)?, place(w.float.as_ref()?)))),
    );
    if let Some((shown, used)) = &now.view {
        all.push(format!("show\t{}", shown.join("\t")));
        all.push(format!("use\t{used}"));
    }
    if now.whole {
        all.extend(now.want.more.iter().map(|(n, s)| format!("more\t{n}\t{}", theirs(s))));
    }
    all.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(all: &[(&str, u64)]) -> Ids {
        all.iter().map(|(s, n)| (s.to_string(), *n)).collect()
    }
    /// What xmonad writes for M-q, with its own window numbers in it, which are different next time.
    #[test]
    fn xmonads_own_words_with_other_windows() {
        let text = r##"Tabs #4278190082 (Border 10 10) "#4278190082 is \"nice\"" [#4278190099] #30305a fromList [("18000001",0),("x",1)]"##;
        let said = ours(text, &ids(&[("4278190082", 7), ("10", 8)]), &ids(&[("18000001", 7)]));
        assert_eq!(
            said,
            r##"Tabs #=7= (Border 10 10) "#4278190082 is \"nice\"" [#0] #30305a fromList [("=7=",0),("x",1)]"##
        );
        let now = HashMap::from([(7, "4278190200".to_string())]);
        assert_eq!(
            theirs(&said, &now, &HashMap::from([(7, "18000abc".to_string())])),
            r##"Tabs #4278190200 (Border 10 10) "#4278190082 is \"nice\"" [#0] #30305a fromList [("18000abc",0),("x",1)]"##
        );
        let odd = r##"[(1,"5\" #4278190082")] #4278190082"##;
        assert_eq!(
            ours(odd, &ids(&[("4278190082", 7)]), &Ids::new()),
            r##"[(1,"5\" #4278190082")] #=7="##,
            "a text ends where it ends"
        );
        assert_eq!(theirs("a #=9= \"=9=\" b = \"= x\"", &now, &HashMap::new()), "a #0 \"gone\" b = \"= x\"");
    }
    fn desk() -> Value {
        json!({
            "focus": 0, "screens": [{"x": 0, "y": 0, "w": 1600, "h": 1000, "ws": 1}],
            "pads": [{"id": "44", "app": "quick.commands", "float": true}],
            "ws": [
                {"name": "one", "layout": "Tall", "wins": [{"id": "41", "app": "a", "title": "x"}]},
                {
                    "name": "two", "layout": "Full BSP",
                    "wins": [
                        {"id": "42", "app": "b", "front": true, "focus": true},
                        {"id": "43", "app": "c", "min": true}
                    ]
                }
            ]
        })
    }
    #[test]
    fn xmonad_says_it_and_is_told_the_same() {
        let ids = ids(&[("41", 1), ("42", 2), ("43", 3), ("44", 4)]);
        let mut k = stands(&desk(), &ids);
        xmonad_adds(
            &mut k,
            &desk(),
            "space\tone\tTall 1\nspace\ttwo\tBSP 2\nfloat\t44\t1/3 1/4 1/2 1/2\nfloat\t43\t0/1 0/1 1/2 1/1\n\
                away\t43\nmore\tAdopted\tJust 1\nnobody knows this",
            &ids,
        );
        assert_eq!(
            (k.space("two").unwrap().front, k.get(2).unwrap().full, k.get(3).unwrap().away, &k.away),
            (Some(2), true, true, &vec![3])
        );
        let now: HashMap<u64, String> =
            [(1, "91"), (2, "92"), (3, "93"), (4, "94")].map(|(w, i)| (w, i.to_string())).into();
        let fronts = HashMap::from([("two".to_string(), "92".to_string())]);
        let wish = xmonad_wish(
            &Now {
                want: &k,
                ids: &now,
                only: None,
                fronts: &fronts,
                view: Some((k.shown.clone(), k.used)),
                first: true,
                whole: true,
                filled: &Mutex::default(),
            },
            &json!({}),
        );
        assert_eq!(
            wish,
            "space\tone\t-\t91\tTall 1\nspace\ttwo\tfull\t*92 93\tBSP 2\naway\t93\npads\t94\nfloat\t93\t0/1 0/1 \
                1/2 1/1\nfloat\t94\t1/3 1/4 1/2 1/2\nshow\ttwo\nuse\t0\nmore\tAdopted\tJust 1\n"
        );
        // A late window on the first workspace moves nothing that floats on the second.
        let only = ["one".to_string()];
        let wish = xmonad_wish(
            &Now {
                want: &k,
                ids: &now,
                only: Some(&only),
                fronts: &fronts,
                view: None,
                first: false,
                whole: false,
                filled: &Mutex::default(),
            },
            &json!({}),
        );
        assert_eq!(wish, "space\tone\t-\t91\tTall 1\npads\t94\nfloat\t94\t1/3 1/4 1/2 1/2\n");
        // Only one workspace, and one window has not appeared.
        let only = ["one".to_string()];
        let wish = xmonad_wish(
            &Now {
                want: &k,
                ids: &HashMap::new(),
                only: Some(&only),
                fronts: &HashMap::new(),
                view: None,
                first: false,
                whole: false,
                filled: &Mutex::default(),
            },
            &json!({}),
        );
        assert_eq!(wish, "space\tone\t-\t\tTall 1\npads\t\n");
    }
    #[test]
    fn xmonads_order_says_which_lies_on_top() {
        let ids = ids(&[("41", 1), ("42", 2), ("43", 3)]);
        let desk = json!({"ws": [{"name": "one", "wins": [{"id": "41"}, {"id": "42"}, {"id": "43"}]}]});
        let mut k = stands(&desk, &ids);
        xmonad_adds(&mut k, &desk, "float\t41\t1/9 1/9 1/3 1/3\nfloat\t43\t1/9 1/9 1/3 1/3", &ids);
        let who = |k: &Kept| from_above(&k.spaces[0].wins).iter().map(|w| w.who).collect::<Vec<_>>();
        assert_eq!((k.get(1).unwrap().over, k.get(3).unwrap().over, who(&k)), (2, 1, vec![1, 2, 3]));
        k.spaces[0].wins[2].over = 5;
        assert_eq!(who(&k), [3, 2, 1], "and the tile stays where it is");
    }
}
