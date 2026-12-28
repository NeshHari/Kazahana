//! The search for the island: one process for each open panel. Paths are kept in memory
//! only, and what is in the files is never indexed.
use crate::util::home;
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const LIMIT: usize = 60;
const PATH_BYTES: usize = 12 * 1024 * 1024;
const PATH_COUNT: usize = 100_000;

#[derive(Default)]
struct Index {
    paths: Vec<String>,
    limited: bool,
}

/// Prints the start of a text file for the preview: at most 8 KiB, and only from a regular file.
pub fn preview(path: &str) -> io::Result<()> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| io::Error::other(crate::util::about(Path::new(path), &e)))?;
    if !file.metadata()?.is_file() {
        return Ok(());
    }
    let mut bytes = Vec::new();
    file.take(8192).read_to_end(&mut bytes)?;
    if !bytes.contains(&0) {
        let text = String::from_utf8_lossy(&bytes);
        if !text.contains(char::REPLACEMENT_CHARACTER) || bytes.len() == 8192 {
            let clean: String = text.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect();
            print!("{clean}");
        }
    }
    Ok(())
}

fn scan() -> io::Result<Index> {
    let mut child = Command::new("fd")
        .args([
            "--type",
            "f",
            "--threads",
            "1",
            "--color",
            "never",
            "-0",
            "-E",
            "node_modules",
            "-E",
            "target",
            "-E",
            "__pycache__",
            ".",
        ])
        .current_dir(home())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                io::Error::other(format!("fd is not installed. Run {}", crate::util::setup("packages")))
            } else {
                e
            }
        })?;
    let mut index = Index::default();
    let mut bytes = 0;
    let reader = BufReader::new(child.stdout.take().unwrap());
    for item in reader.split(0) {
        let Ok(path) = String::from_utf8(item?) else { continue };
        let path = path.strip_prefix("./").unwrap_or(&path);
        bytes += path.len();
        if bytes > PATH_BYTES || index.paths.len() == PATH_COUNT {
            index.limited = true;
            let _ = child.kill();
            break;
        }
        index.paths.push(path.to_string());
    }
    if !child.wait()?.success() && !index.limited {
        return Err(io::Error::other("fd could not list the home folder"));
    }
    Ok(index)
}

// Reward adjacent letters and word starts, penalise skipped letters.
// An exact basename beats even a perfect match in a parent directory.
fn fit(text: &str, term: &str) -> Option<i32> {
    if term.is_empty() {
        return Some(0);
    }
    if text == term {
        return Some(800);
    }
    if text.starts_with(term) {
        return Some(530);
    }
    if text.contains(term) {
        return Some(360);
    }
    let mut chars = text.chars();
    let mut boundary = true;
    let mut score = 0;
    for needle in term.chars() {
        let mut gap = 0;
        loop {
            let c = chars.next()?;
            if c == needle {
                score += if boundary {
                    18
                } else if gap == 0 {
                    12
                } else {
                    3
                };
                score -= gap.min(12);
                boundary = false;
                break;
            }
            gap += 1;
            boundary = !c.is_alphanumeric();
        }
    }
    Some(score.min(300))
}

fn file_score(path: &str, query: &str) -> Option<i32> {
    let path = path.to_lowercase();
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let mut score = -(name.len().min(90) as i32) - 12 * dir.matches('/').count() as i32;
    for word in query.split_whitespace() {
        if let Some(ext) = word.strip_prefix("ext:") {
            let suffix = name.rsplit_once('.')?.1;
            if !ext.split(',').any(|e| e == suffix) {
                return None;
            }
        } else if let Some(term) = word.strip_prefix('-').filter(|t| !t.is_empty()) {
            if path.contains(term) {
                return None;
            }
        } else if let Some(term) = word.strip_prefix('=') {
            if !name.contains(term) {
                return None;
            }
            score += if name == term { 1200 } else { 400 };
        } else if let Some(kind) = word.strip_prefix("kind:") {
            let suffix = name.rsplit_once('.')?.1;
            let group = match suffix {
                "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif" | "bmp" | "svg" => "image",
                "mov" | "mp4" | "m4v" | "webm" | "mkv" => "video",
                "wav" | "ogg" | "mp3" | "m4a" | "flac" => "audio",
                "pdf" | "odt" | "docx" | "txt" | "md" | "rtf" => "document",
                "rs" | "hs" | "qml" | "js" | "ts" | "py" | "c" | "cpp" | "go" => "code",
                _ => "other",
            };
            if group != kind {
                return None;
            }
        } else if let Some(folder) = word.strip_prefix("in:") {
            score += fit(dir, folder)?;
        } else {
            score += fit(name, word).map(|s| s + 150).or_else(|| fit(&path, word).map(|s| s / 3))?;
        }
    }
    Some(score)
}

impl Index {
    fn files(&self, query: &str) -> Vec<Value> {
        let mut best = BinaryHeap::new();
        for path in &self.paths {
            if let Some(score) = file_score(path, query) {
                best.push(Reverse((score, Reverse(path))));
                if best.len() > LIMIT {
                    best.pop();
                }
            }
        }
        let base = home();
        best.into_sorted_vec()
            .into_iter()
            .filter_map(|Reverse((_, Reverse(path)))| {
                let full = base.join(path);
                let meta = full.symlink_metadata().ok()?;
                if !meta.is_file() {
                    return None;
                }
                let relative = Path::new(path);
                Some(json!({"path":full, "name":relative.file_name()?.to_str()?,
                "folder":relative.parent()?.to_str()?, "bytes":meta.len(),
                "ext":relative.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase()}))
            })
            .collect()
    }
}

fn windows(request: &Value, query: &str) -> Vec<Value> {
    let recent = request["recent"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut ranked = Vec::new();
    for w in request["windows"].as_array().into_iter().flatten() {
        let field = |k: &str| w[k].as_str().unwrap_or("").to_lowercase();
        let (title, app, space) = (field("title"), field("app"), field("wsName"));
        let score = query.split_whitespace().try_fold(0, |acc, word| {
            let points = if let Some(term) = word.strip_prefix('@') {
                fit(&space, term)
            } else if let Some(term) = word.strip_prefix(':') {
                fit(&app, term)
            } else {
                fit(&title, word).max(fit(&app, word))
            };
            points.map(|v| acc + v)
        });
        if let Some(score) = score {
            let order = recent.iter().position(|id| id == &w["id"]).unwrap_or(usize::MAX);
            ranked.push((Reverse(score), order, w));
        }
    }
    ranked.sort_by_key(|&(score, order, _)| (score, order));
    // Letters are given out from all windows, not only the matching ones, so that typing
    // or narrowing the scope never gives an app another letter. One letter cycles through
    // all windows of its app.
    let mut apps = std::collections::BTreeMap::new();
    for w in request["windows"].as_array().into_iter().flatten() {
        if let Some(name) = w["app"].as_str() {
            apps.insert(name.to_lowercase(), String::new());
        }
    }
    let mut used = std::collections::BTreeSet::new();
    for (app, key) in &mut apps {
        let name = app.rsplit('.').next().unwrap_or(app);
        if let Some(c) = name.chars().filter(char::is_ascii_alphabetic).chain('a'..='z').find(|c| used.insert(*c)) {
            key.push(c);
        }
    }
    let scope = request["space"].as_i64().unwrap_or(-1);
    ranked
        .into_iter()
        .filter(|(_, _, w)| scope < 0 || w["ws"] == scope)
        .map(|(_, _, w)| {
            let mut row = w.clone();
            let app = w["app"].as_str().unwrap_or("").to_lowercase();
            if let Some(key) = apps.get(&app) {
                row["letter"] = json!(key);
            }
            row
        })
        .collect()
}

/// One answer for one request line. A line that is not a request, or a scan
/// that fails, is answered with an error, and the process goes on.
fn answer(index: &mut Option<Index>, line: &str) -> Value {
    let req: Value = match serde_json::from_str(line) {
        Ok(req) => req,
        Err(e) => return json!({"seq":null,"rows":[],"limited":false,"error":format!("not a request: {e}")}),
    };
    let query = req["query"].as_str().unwrap_or("").to_lowercase();
    if req["kind"] == "windows" {
        return json!({"seq":req["seq"],"rows":windows(&req,&query),"limited":false});
    }
    if index.is_none() || req["refresh"] == true {
        match scan() {
            Ok(fresh) => *index = Some(fresh),
            Err(e) => {
                return json!({"seq":req["seq"],"rows":[],"limited":false,"error":format!("The files could not be searched: {e}")});
            }
        }
    }
    let data = index.as_ref().unwrap();
    json!({"seq":req["seq"],"rows":data.files(&query),"limited":data.limited})
}

pub fn run() -> io::Result<()> {
    let mut index = None;
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = answer(&mut index, &line);
        let mut out = io::stdout().lock();
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_fields() {
        crate::util::broken(&["kind:image -tmp ext:jpg"], |s| {
            let _ = (file_score("folder/雪.jpg", s), file_score(s, "a"), fit(s, "ab"));
        });
    }
    #[test]
    fn literal_exclusions_and_groups() {
        assert!(file_score("work/River boat.png", "=boat kind:image ext:png,jpg -old").is_some());
        assert!(file_score("old/River boat.png", "=boat -old").is_none());
        assert!(file_score("work/River boat.png", "=rbt").is_none());
        assert!(file_score("work/River boat.png", "kind:video").is_none());
    }
    #[test]
    fn initials_and_filters() {
        assert!(file_score("Docs/Annual Budget Notes.pdf", "abn in:docs ext:pdf").is_some());
        assert_eq!(file_score("Docs/Annual Budget Notes.pdf", "abn ext:png"), None);
        assert!(file_score("a/report.txt", "report") > file_score("report/a.txt", "report"));
        assert!(file_score("résumé.pdf", "rsm").is_some());
    }
    #[test]
    fn same_app_keeps_one_letter_across_spaces() {
        let mut req =
            json!({"windows":[{"app":"io.ghostty","ws":0},{"app":"io.ghostty","ws":1},{"app":"Gimp","ws":1}]});
        let all = windows(&req, "");
        assert_eq!(all[0]["letter"], all[1]["letter"]);
        assert_ne!(all[1]["letter"], all[2]["letter"]);
        req["space"] = json!(1);
        let rows = windows(&req, ":gh");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["letter"], all[0]["letter"]);
    }
    #[test]
    fn recency_and_space() {
        let req = json!({"recent":["b","a"],"windows":[{"id":"a","app":"Ghostty","wsName":"one"},{"id":"b","app":"Ghostty","wsName":"two"}]});
        assert_eq!(windows(&req, "")[0]["id"], "b");
        assert_eq!(windows(&req, "@one :ght")[0]["id"], "a");
        assert!(windows(&req, "@three").is_empty());
    }
    #[test]
    fn a_bad_line_is_answered_and_the_next_still_works() {
        let mut index = None;
        let bad = answer(&mut index, "{not json");
        assert!(bad["error"].is_string());
        let req = json!({"seq":7,"kind":"windows","query":"","windows":[{"id":"a","app":"Ghostty","wsName":"one"}]});
        let good = answer(&mut index, &req.to_string());
        assert_eq!(good["seq"], 7);
        assert_eq!(good["rows"][0]["id"], "a");
    }
}
