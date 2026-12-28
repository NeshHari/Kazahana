//! The programs: every process there is, grouped by the program it belongs to, and closing one of them.
//! names.rs says what each is called.

use super::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// How long a program's work counts, in seconds, so that the rows do not jump about.
const MEMORY: f64 = 3.0;
/// How many programs are listed, and how many disks.
const ROWS: usize = 5;
/// The kernel's flag for its own threads, in /proc/PID/stat.
const KERNEL_THREAD: u64 = 0x0020_0000;
const KERNEL: &str = "Linux itself";

/// All processes, grouped by the name of the program they belong to.
pub(super) struct Programs {
    proc: Option<File>,
    ours: u32,
    own: i32,
    pub(super) cores: usize,
    /// The units in which the kernel counts processor time, for each second, and bytes in a page.
    ticks: f64,
    page: u64,
    pub(super) processes: HashMap<i32, Process>,
    groups: Vec<Group>,
    /// From a name to its index in `groups`; the places of programs that ended are used again.
    names: HashMap<String, usize>,
    spare: Vec<usize>,
    /// The processor time there was, fading like each program's own share of it.
    weight: f64,
    read: Option<Instant>,
    turn: u64,
    pids: Vec<i32>,
    path: Vec<u8>,
    bytes: Vec<u8>,
}
pub(super) struct Process {
    start: u64,
    uid: u32,
    parent: i32,
    comm: String,
    ticks: u64,
    electron: bool,
    /// None for this very process, and for one that ended and waits to be collected.
    pub(super) group: Option<usize>,
    turn: u64,
}
#[derive(Default)]
struct Group {
    name: String,
    /// The desktop depends on it, or it is the kernel.
    base: bool,
    mine: bool,
    count: u32,
    memory: u64,
    ticks: u64,
    work: f64,
}
/// What /proc/PID/stat says, as far as it matters here.
#[derive(Debug, PartialEq)]
struct Stat<'a> {
    comm: &'a str,
    dead: bool,
    parent: i32,
    kernel: bool,
    ticks: u64,
    start: u64,
}
fn stat(text: &str) -> Option<Stat<'_>> {
    // The name may contain spaces and brackets itself: the last bracket closes it.
    let (open, close) = (text.find('(')?, text.rfind(')')?);
    let mut words = text.get(close + 1..)?.split_ascii_whitespace();
    let state = words.next()?;
    let parent = words.next()?.parse().ok()?;
    let flags: u64 = words.nth(4)?.parse().ok()?;
    let user: u64 = words.nth(4)?.parse().ok()?;
    let system: u64 = words.next()?.parse().ok()?;
    let start = words.nth(6)?.parse().ok()?;
    let (dead, kernel) = (matches!(state, "Z" | "X"), flags & KERNEL_THREAD != 0);
    Some(Stat { comm: text.get(open + 1..close)?, dead, parent, kernel, ticks: user + system, start })
}
/// Pages of its own: those in memory, without the shared ones.
fn alone(statm: &str) -> Option<u64> {
    let mut words = statm.split_ascii_whitespace().skip(1);
    let resident: u64 = words.next()?.parse().ok()?;
    Some(resident.saturating_sub(words.next()?.parse().ok()?))
}

impl Programs {
    pub(super) fn new() -> Programs {
        let ask = |what| unsafe { libc::sysconf(what) }.max(1);
        Programs {
            proc: File::open("/proc").ok(),
            ours: unsafe { libc::getuid() },
            own: std::process::id() as i32,
            cores: 1,
            ticks: ask(libc::_SC_CLK_TCK) as f64,
            page: ask(libc::_SC_PAGESIZE) as u64,
            processes: HashMap::new(),
            groups: Vec::new(),
            names: HashMap::new(),
            spare: Vec::new(),
            weight: 0.0,
            read: None,
            turn: 0,
            pids: Vec::new(),
            path: Vec::new(),
            bytes: vec![0; 4096],
        }
    }

    /// Reads every process there is.
    pub(super) fn read(&mut self) {
        let mut pids = std::mem::take(&mut self.pids);
        pids.clear();
        let number = |e: fs::DirEntry| std::str::from_utf8(e.file_name().as_bytes()).ok()?.parse::<i32>().ok();
        pids.extend(fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(number));
        self.these(&pids);
        self.pids = pids;
    }

    /// Reads these processes and forgets all others.
    fn these(&mut self, pids: &[i32]) {
        let now = Instant::now();
        let first = self.read.is_none();
        let seconds = self.read.map_or(0.0, |t| (now - t).as_secs_f64());
        self.read = Some(now);
        self.turn += 1;
        for g in &mut self.groups {
            (g.count, g.memory, g.ticks, g.mine) = (0, 0, 0, !g.base);
        }
        for &pid in pids {
            self.one(pid, first);
        }
        let turn = self.turn;
        self.processes.retain(|_, p| p.turn == turn);
        // Older work counts less and less.
        let fade = (-seconds / MEMORY).exp();
        self.weight = self.weight * fade + seconds;
        for (at, g) in self.groups.iter_mut().enumerate() {
            g.work = g.work * fade + g.ticks as f64 / self.ticks / self.cores as f64;
            if g.count == 0 && !g.name.is_empty() {
                self.names.remove(&g.name);
                *g = Group::default();
                self.spare.push(at);
            }
        }
    }

    fn one(&mut self, pid: i32, first: bool) {
        let Some(len) = self.small(pid, "stat") else { return };
        let bytes = std::mem::take(&mut self.bytes);
        let text = String::from_utf8_lossy(&bytes[..len]);
        let found = stat(&text).and_then(|s| Some((self.owner(pid)?, s)));
        if let Some((uid, s)) = found {
            let known = self.processes.get(&pid).filter(|p| p.start == s.start);
            // A process that is new since the last reading did all its work since then.
            let before = known.map_or(if first { s.ticks } else { 0 }, |p| p.ticks);
            let (group, electron) = match known {
                _ if s.dead || pid == self.own => (None, false),
                // The program's name only changes if the process became another program.
                Some(p) if p.group.is_some() && p.comm == s.comm => (p.group, p.electron),
                _ => {
                    let (name, electron) = if s.kernel { (KERNEL.to_owned(), false) } else { self.name(pid, &s) };
                    (Some(self.group(name, s.kernel)), electron)
                }
            };
            let (turn, comm) = (self.turn, s.comm);
            let p = self.processes.entry(pid).or_insert_with(|| Process {
                start: 0,
                uid,
                parent: 0,
                comm: String::new(),
                ticks: 0,
                electron,
                group,
                turn,
            });
            if p.comm != comm {
                comm.clone_into(&mut p.comm);
            }
            (p.start, p.uid, p.parent, p.ticks) = (s.start, uid, s.parent, s.ticks);
            (p.electron, p.group, p.turn) = (electron, group, turn);
            if let Some(at) = group {
                let g = &mut self.groups[at];
                g.count += 1;
                g.ticks += s.ticks.saturating_sub(before);
                g.mine &= uid == self.ours;
            }
            let kernel = s.kernel;
            drop(text);
            self.bytes = bytes;
            if let Some(at) = group.filter(|_| !kernel) {
                let pages = self.small(pid, "statm").and_then(|n| alone(std::str::from_utf8(&self.bytes[..n]).ok()?));
                self.groups[at].memory += pages.unwrap_or(0) * self.page;
            }
        } else {
            drop(text);
            self.bytes = bytes;
        }
    }

    /// The index of a program in the list, a new one if it is not there yet.
    fn group(&mut self, name: String, kernel: bool) -> usize {
        if let Some(at) = self.names.get(&name) {
            return *at;
        }
        let base = kernel || stands(&name);
        let at = self.spare.pop().unwrap_or_else(|| {
            self.groups.push(Group::default());
            self.groups.len() - 1
        });
        self.names.insert(name.clone(), at);
        self.groups[at] = Group { name, base, mine: !base, ..Group::default() };
        at
    }

    /// Finds out the name of a process, and whether it is Electron.
    fn name(&self, pid: i32, s: &Stat) -> (String, bool) {
        let at = PathBuf::from(format!("/proc/{pid}"));
        let exe = fs::read_link(at.join("exe")).ok().map(|p| p.to_string_lossy().into_owned());
        let line = fs::read(at.join("cmdline")).unwrap_or_default();
        let line = String::from_utf8_lossy(&line);
        let args: Vec<&str> = line.split('\0').collect();
        let electron = exe.as_deref().is_some_and(|e| dress(last(e)).starts_with("electron"));
        // The helpers of an Electron program do not say which program they belong to.
        if electron && args.iter().any(|a| a.starts_with("--type=")) {
            let parent = self.processes.get(&s.parent).filter(|p| p.electron).and_then(|p| p.group);
            if let Some(group) = parent {
                return (self.groups[group].name.clone(), true);
            }
        }
        let is_file = |arg: &str| {
            let inside = |root: &str| at.join(root).join(arg.trim_start_matches('/')).is_file();
            if arg.starts_with('/') { Path::new(arg).is_file() || inside("root") } else { inside("cwd") }
        };
        (called(exe.as_deref(), s.comm, &args, &is_file), electron)
    }

    /// Reads /proc/PID/WHAT into bytes, and says how much there was.
    fn small(&mut self, pid: i32, what: &str) -> Option<usize> {
        self.path.clear();
        write!(self.path, "{pid}/{what}\0").ok()?;
        let proc = self.proc.as_ref()?.as_raw_fd();
        let fd = unsafe { libc::openat(proc, self.path.as_ptr().cast(), libc::O_RDONLY | libc::O_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        let file = unsafe { File::from_raw_fd(fd) };
        file.read_at(&mut self.bytes, 0).ok().filter(|n| *n > 0)
    }
    /// The user it runs as, who owns its folder in /proc.
    fn owner(&mut self, pid: i32) -> Option<u32> {
        self.path.clear();
        write!(self.path, "{pid}\0").ok()?;
        let mut s: libc::stat = unsafe { std::mem::zeroed() };
        let proc = self.proc.as_ref()?.as_raw_fd();
        (unsafe { libc::fstatat(proc, self.path.as_ptr().cast(), &mut s, 0) } == 0).then_some(s.st_uid)
    }

    /// The programs that use most of the processor, and of the memory.
    pub(super) fn top(&self) -> Value {
        let mut all: Vec<&Group> = self.groups.iter().filter(|g| g.count > 0).collect();
        let count = all.len();
        let row = |g: &&Group| {
            let cpu = short((g.work / self.weight.max(0.001)).min(1.0));
            json!({ "name": g.name, "count": g.count, "cpu": cpu, "memory": g.memory, "mine": g.mine })
        };
        let rest = |a: &Group, b: &Group| b.memory.cmp(&a.memory).then_with(|| a.name.cmp(&b.name));
        all.sort_unstable_by(|a, b| b.work.total_cmp(&a.work).then_with(|| rest(a, b)));
        let cpu: Vec<Value> = all.iter().take(ROWS).map(row).collect();
        all.sort_unstable_by(|a, b| rest(a, b));
        let memory: Vec<Value> = all.iter().take(ROWS).map(row).collect();
        json!({ "count": count, "cpu": cpu, "memory": memory })
    }

    /// Asks a program to close: only those of its processes that were not started by another of
    /// its own, because those look after the rest.
    pub(super) fn end(&mut self, name: &str) -> Value {
        let (asked, why) = match self.names.get(name).copied() {
            None => (0, Some("It is not running any more.")),
            Some(at) if self.groups[at].base => (0, Some("The desktop needs it.")),
            Some(at) if !self.groups[at].mine => (0, Some("It is not yours to close.")),
            Some(at) => {
                let (mut asked, mut why) = (0, Some("It has ended already."));
                for pid in self.roots(at) {
                    let p = &self.processes[&pid];
                    match self.ask(pid, p.start, p.uid) {
                        Ok(()) => asked += 1,
                        Err(e) if e.raw_os_error() == Some(libc::ESRCH) => {}
                        Err(_) => why = Some("The system did not allow it."),
                    }
                }
                (asked, if asked > 0 { None } else { why })
            }
        };
        json!({ "end": { "name": name, "asked": asked, "why": why } })
    }
    fn roots(&self, group: usize) -> Vec<i32> {
        let of = |pid: &i32| self.processes.get(pid).and_then(|p| p.group);
        let mut roots: Vec<i32> = self
            .processes
            .iter()
            .filter(|(_, p)| p.group == Some(group) && of(&p.parent) != Some(group))
            .map(|(pid, _)| *pid)
            .collect();
        roots.sort_unstable();
        roots
    }
    /// Asks one process to close, and only the one that was meant. Pids are used again, so take
    /// hold of the process first, then check that it is still the same, and then signal what is
    /// held.
    fn ask(&self, pid: i32, start: u64, uid: u32) -> io::Result<()> {
        let gone = || io::Error::from_raw_os_error(libc::ESRCH);
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let held = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        let at = format!("/proc/{pid}");
        let text = fs::read(format!("{at}/stat")).map_err(|_| gone())?;
        let text = String::from_utf8_lossy(&text);
        let owner = std::os::unix::fs::MetadataExt::uid(&fs::metadata(at).map_err(|_| gone())?);
        if stat(&text).is_none_or(|s| s.dead || s.start != start) || owner != uid {
            return Err(gone());
        }
        let nothing = std::ptr::null::<libc::siginfo_t>();
        match unsafe { libc::syscall(libc::SYS_pidfd_send_signal, held.as_raw_fd(), libc::SIGTERM, nothing, 0) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Child, Command};

    #[test]
    fn a_process_with_an_odd_name() {
        let rest = "S 7 1 1 0 -1 4194560 100 0 0 0 30 12 5 5 20 0 3 0 4711 9999 88";
        let text = format!("42 (tmux: a) (b c) {rest}\n");
        let is = Stat { comm: "tmux: a) (b c", dead: false, parent: 7, kernel: false, ticks: 42, start: 4711 };
        assert_eq!(stat(&text), Some(is));
        let kernel = stat("9 (kworker/0:1) I 2 0 0 0 -1 69238880 0 0 0 0 0 3 0 0 20 0 1 0 12 0 0").unwrap();
        assert!(kernel.kernel && !kernel.dead);
        assert!(stat("9 (x) Z 2 0 0 0 -1 0 0 0 0 0 0 3 0 0 20 0 1 0 12 0 0").unwrap().dead);
        assert_eq!(stat("9 (x"), None);
        assert_eq!(stat("9 (x) S 1"), None);
        assert_eq!(alone("5000 300 120 1 0 90 0\n"), Some(180));
        assert_eq!(alone("0 0 0 0 0 0 0\n"), Some(0));
    }

    #[test]
    fn groups_and_their_roots() {
        let mut all = Programs::new();
        let (web, term) = (all.group("web".into(), false), all.group("term".into(), false));
        assert_eq!(all.group("web".into(), false), web);
        let mut put = |pid, parent, group| {
            let p =
                Process { start: 1, uid: 1, parent, comm: String::new(), ticks: 0, electron: false, group, turn: 0 };
            all.processes.insert(pid, p);
        };
        put(1, 0, None);
        put(10, 1, Some(web));
        put(11, 10, Some(web));
        put(12, 11, Some(web));
        put(20, 1, Some(term));
        put(21, 20, Some(web));
        put(30, 999, Some(web));
        assert_eq!(all.roots(web), [10, 21, 30]);
        assert_eq!(all.roots(term), [20]);
        // Nobody is left: the places are free again, and the names forgotten.
        all.these(&[]);
        assert!(all.names.is_empty() && all.processes.is_empty());
        assert_eq!(all.spare.len(), 2);
        all.these(&[]);
        assert_eq!(all.spare.len(), 2);
        all.group("new".into(), false);
        assert_eq!((all.groups.len(), all.spare.len()), (2, 1));
    }

    #[test]
    fn what_may_not_be_ended() {
        let mut all = Programs::new();
        let why = |all: &mut Programs, name: &str| {
            let v = all.end(name);
            assert_eq!(v["end"]["asked"], 0);
            v["end"]["why"].as_str().unwrap().to_owned()
        };
        assert_eq!(why(&mut all, "nobody"), "It is not running any more.");
        all.group("pipewire".into(), false);
        assert_eq!(why(&mut all, "pipewire"), "The desktop needs it.");
        all.group(KERNEL.into(), true);
        assert_eq!(why(&mut all, KERNEL), "The desktop needs it.");
        let other = all.group("nginx".into(), false);
        all.groups[other].mine = false;
        assert_eq!(why(&mut all, "nginx"), "It is not yours to close.");
    }

    /// A program of our own to close. Only this one process is ever read here, so that nobody
    /// else's of the same name can be hit.
    fn sleeper() -> (Child, Programs) {
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        let mut all = Programs::new();
        all.these(&[child.id() as i32]);
        (child, all)
    }

    #[test]
    fn ends_a_program() {
        let (mut child, mut all) = sleeper();
        let name = all.groups[0].name.clone();
        assert_eq!((name.as_str(), all.groups[0].count, all.groups[0].mine), ("sleep", 1, true));
        assert_eq!(all.end(&name), json!({ "end": { "name": "sleep", "asked": 1, "why": null } }));
        assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
        // The same again: it is gone, and nothing is asked.
        assert_eq!(all.end(&name)["end"], json!({ "name": "sleep", "asked": 0, "why": "It has ended already." }));
    }

    #[test]
    fn another_with_the_same_number_is_left_alone() {
        let (mut child, mut all) = sleeper();
        let pid = child.id() as i32;
        let (start, uid) = (all.processes[&pid].start, all.processes[&pid].uid);
        let refused = |r: io::Result<()>| r.unwrap_err().raw_os_error() == Some(libc::ESRCH);
        let wrong_start = refused(all.ask(pid, start + 1, uid));
        let wrong_owner = refused(all.ask(pid, start, uid + 1));
        all.processes.get_mut(&pid).unwrap().start += 1;
        let answer = all.end("sleep");
        thread::sleep(Duration::from_millis(50));
        let alive = child.try_wait().unwrap().is_none();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(wrong_start && wrong_owner && alive);
        assert_eq!(answer["end"]["asked"], 0);
    }
}
