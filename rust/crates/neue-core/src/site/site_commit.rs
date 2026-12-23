//! A site's files put up as one commit (`docs/improve/the-site-in-one-commit.md`), so one build and never half a page.
//! Not Kotlin's, which writes a file and a commit at a time.
//!
//! It asks for one call after another and is given each answer; whoever holds the network and the token makes them. Until
//! the branch moves, on the last call, nothing that was sent hangs on anything, and the site is as it was.

use super::site_publish::{self, API, PAGE, SiteState};
use crate::json::{self, Element, Object};
use crate::ydk::deck_exports::base64;

/// How many times a publish begins again because the branch moved under it.
pub const MOST_TRIES: usize = 3;

/// One file at the repository's root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteFile {
    /// Its name, one of [`site_publish::files`].
    pub name: String,
    /// What it holds.
    pub bytes: Vec<u8>,
}

/// How a call is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// It only reads.
    Get,
    /// It adds something.
    Post,
    /// It writes a file.
    Put,
    /// It moves the branch.
    Patch,
}

/// A call to make, with [`site_publish::headers`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// How.
    pub method: Method,
    /// Where.
    pub url: String,
    /// Its JSON, when it carries any.
    pub body: Option<String>,
}

/// What comes next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Make this call and hand its answer to [`SiteCommit::answer`].
    Ask(Call),
    /// The files stand there.
    Up {
        /// False when they all stood there already, and nothing was written.
        written: bool,
        /// Git's hash of each file: what [`SiteState::written`] takes.
        hashes: Vec<(String, String)>,
    },
    /// Nothing went up, and why, in words.
    Stopped(String),
}

/// Which answer is waited for.
enum At {
    Tip,
    Commit,
    Tree,
    /// A repository with nothing in it: its first file.
    First,
    /// The bytes of the file of this place in the list.
    Blob(usize),
    NewTree,
    NewCommit,
    Move,
    Over,
}

/// A publish under way.
pub struct SiteCommit {
    state: SiteState,
    files: Vec<SiteFile>,
    /// Git's hash of each file.
    ours: Vec<(String, String)>,
    /// The files not this app's that the person said may be replaced.
    may_replace: Vec<String>,
    message: String,
    at: At,
    /// The commit built on, and its tree.
    tip: String,
    tree: String,
    /// The files that do not stand there yet, by their places.
    missing: Vec<usize>,
    /// The hashes GitHub has the bytes of.
    sent: Vec<String>,
    tries: usize,
    /// The refusal to move the branch, the tip it was built on: a tip that has not moved since means it.
    refused: Option<(i32, String)>,
    written: bool,
}

impl SiteCommit {
    /// `files` to go up on `state`'s repository in one commit that says `message`. `may_replace`: the names the person was
    /// shown and said yes to ([`site_publish::foreign`]).
    #[must_use]
    pub fn new(state: &SiteState, files: Vec<SiteFile>, may_replace: &[&str], message: &str) -> Self {
        SiteCommit {
            state: state.clone(),
            ours: files.iter().map(|f| (f.name.clone(), blob_sha(&f.bytes))).collect(),
            files,
            may_replace: may_replace.iter().map(ToString::to_string).collect(),
            message: message.to_string(),
            at: At::Tip,
            tip: String::new(),
            tree: String::new(),
            missing: Vec::new(),
            sent: Vec::new(),
            tries: 0,
            refused: None,
            written: false,
        }
    }

    /// The first step.
    pub fn begin(&mut self) -> Step {
        self.read_tip()
    }

    /// The step after GitHub answered the last call with `status` and `body`.
    pub fn answer(&mut self, status: i32, body: &str) -> Step {
        let fine = (200..300).contains(&status);
        let said = || json::parse_strict(body).ok();
        match self.at {
            At::Tip if status == 409 && !self.written => self.first(),
            At::Commit | At::Tip | At::Tree | At::First | At::Blob(_) | At::NewTree | At::NewCommit if !fine => {
                self.refuse(status, body)
            }
            At::Move if matches!(status, 409 | 422) => {
                self.tries += 1;
                self.refused = Some((status, body.to_string()));
                self.read_tip()
            }
            At::Move if !fine => self.refuse(status, body),
            At::Tip => {
                let Some(tip) = said().and_then(|a| text(&a, &["object", "sha"])) else { return self.unread() };
                if let Some((status, body)) = self.refused.take() {
                    if tip == self.tip {
                        return self.refuse(status, &body);
                    }
                    if self.tries >= MOST_TRIES {
                        return self.refuse(409, "");
                    }
                }
                self.tip = tip;
                self.at = At::Commit;
                self.get(&format!("git/commits/{}", self.tip))
            }
            At::Commit => {
                let Some(tree) = said().and_then(|a| text(&a, &["tree", "sha"])) else { return self.unread() };
                self.tree = tree;
                self.at = At::Tree;
                self.get(&format!("git/trees/{}", self.tree))
            }
            At::Tree => match said().as_ref().and_then(standing) {
                Some(there) => self.compare(&there),
                None => self.unread(),
            },
            At::First => {
                self.written = true;
                self.read_tip()
            }
            At::Blob(i) => {
                // What it says it holds is what was sent, or the page would not be the one the person saw.
                if said().and_then(|a| text(&a, &["sha"])).as_ref() != Some(&self.ours[i].1) {
                    return self.unread();
                }
                self.sent.push(self.ours[i].1.clone());
                self.send()
            }
            At::NewTree => {
                let Some(tree) = said().and_then(|a| text(&a, &["sha"])) else { return self.unread() };
                self.at = At::NewCommit;
                let mut commit = Object::default();
                commit.put("message", Element::string(&self.message));
                commit.put("tree", Element::string(tree));
                commit.put("parents", Element::Array(vec![Element::string(&self.tip)]));
                self.write(Method::Post, "git/commits", commit)
            }
            At::NewCommit => {
                let Some(commit) = said().and_then(|a| text(&a, &["sha"])) else { return self.unread() };
                self.at = At::Move;
                let mut to = Object::default();
                to.put("sha", Element::string(commit));
                to.put("force", Element::literal("false"));
                self.write(Method::Patch, &format!("git/refs/heads/{}", self.state.branch), to)
            }
            At::Move => {
                self.written = true;
                self.up()
            }
            At::Over => self.unread(),
        }
    }

    fn read_tip(&mut self) -> Step {
        self.at = At::Tip;
        self.get(&format!("git/ref/heads/{}", self.state.branch))
    }

    /// Which of the files are to be written over `there`, and whether each may be.
    fn compare(&mut self, there: &[(String, String)]) -> Step {
        let names: Vec<&str> = self.files.iter().map(|f| f.name.as_str()).collect();
        let mut foreign = site_publish::foreign(&names, there, &self.state, &self.ours);
        foreign.retain(|n| !self.may_replace.iter().any(|m| m == n));
        if !foreign.is_empty() {
            let said = format!(
                "{} changed in the repository while this went up, and stays as it is. Press Publish again to see what it replaces.",
                foreign.join(", ")
            );
            return self.stop(&said);
        }
        self.missing = (0..self.ours.len()).filter(|i| !there.contains(&self.ours[*i])).collect();
        if self.missing.is_empty() { self.up() } else { self.send() }
    }

    /// The next file GitHub has not the bytes of, or the tree when it has them all.
    fn send(&mut self) -> Step {
        if let Some(i) = self.missing.iter().copied().find(|i| !self.sent.contains(&self.ours[*i].1)) {
            self.at = At::Blob(i);
            let mut blob = Object::default();
            blob.put("content", Element::string(base64(&self.files[i].bytes)));
            blob.put("encoding", Element::string("base64"));
            return self.write(Method::Post, "git/blobs", blob);
        }
        self.at = At::NewTree;
        let entry = |i: &usize| {
            let (name, sha) = &self.ours[*i];
            let mut entry = Object::default();
            for (key, is) in [("path", name.as_str()), ("mode", "100644"), ("type", "blob"), ("sha", sha.as_str())] {
                entry.put(key, Element::string(is));
            }
            Element::Object(entry)
        };
        let mut tree = Object::default();
        tree.put("base_tree", Element::string(&self.tree));
        tree.put("tree", Element::Array(self.missing.iter().map(entry).collect()));
        self.write(Method::Post, "git/trees", tree)
    }

    /// A repository with nothing in it takes none of the calls above until it holds one file: the page, else the first.
    fn first(&mut self) -> Step {
        let Some(file) = self.files.iter().find(|f| f.name == PAGE).or(self.files.first()) else { return self.up() };
        let call = Call {
            method: Method::Put,
            url: site_publish::contents_url(&self.state.repo, &file.name, None),
            body: Some(site_publish::put_body(&self.message, &file.bytes, &self.state.branch, None)),
        };
        self.at = At::First;
        Step::Ask(call)
    }

    fn get(&self, path: &str) -> Step {
        Step::Ask(Call { method: Method::Get, url: self.url(path), body: None })
    }

    fn write(&self, method: Method, path: &str, body: Object) -> Step {
        Step::Ask(Call { method, url: self.url(path), body: Some(json::to_text(&Element::Object(body))) })
    }

    fn url(&self, path: &str) -> String {
        format!("{API}/repos/{}/{path}", self.state.repo)
    }

    fn up(&mut self) -> Step {
        self.at = At::Over;
        Step::Up { written: self.written, hashes: self.ours.clone() }
    }

    fn refuse(&mut self, status: i32, body: &str) -> Step {
        let said = site_publish::failure(status, body, &self.state);
        self.stop(&said)
    }

    fn unread(&mut self) -> Step {
        self.stop("GitHub's answer could not be read: press it again.")
    }

    /// The end, with nothing of this publish up but, in a repository that was empty, its page.
    fn stop(&mut self, said: &str) -> Step {
        self.at = At::Over;
        let half = if self.written { " The page is up, and its icons are not: press it again." } else { "" };
        Step::Stopped(format!("{said}{half}"))
    }
}

/// The text at `path` in an answer.
fn text(answer: &Element, path: &[&str]) -> Option<String> {
    let mut at = answer;
    for key in path {
        at = at.as_object()?.get(key)?;
    }
    match at {
        Element::Primitive { content, .. } if !content.is_empty() => Some(content.clone()),
        _ => None,
    }
}

/// The names and hashes of a tree's own entries; none when it is not all of them.
fn standing(tree: &Element) -> Option<Vec<(String, String)>> {
    if text(tree, &["truncated"]).is_some_and(|t| t == "true") {
        return None;
    }
    let Element::Array(entries) = tree.as_object()?.get("tree")? else { return None };
    entries.iter().map(|e| Some((text(e, &["path"])?, text(e, &["sha"])?))).collect()
}

/// Git's own hash of a file that holds `bytes` (`git hash-object`; Kotlin's `blobSha`): what GitHub calls its `sha`.
#[must_use]
pub fn blob_sha(bytes: &[u8]) -> String {
    let mut whole = format!("blob {}\0", bytes.len()).into_bytes();
    whole.extend_from_slice(bytes);
    sha1(whole)
}

/// SHA-1, in hexadecimal. It names a file as git does and keeps nothing secret.
fn sha1(mut bytes: Vec<u8>) -> String {
    let bits = u64::try_from(bytes.len()).unwrap_or(u64::MAX).wrapping_mul(8);
    bytes.push(0x80);
    while bytes.len() % 64 != 56 {
        bytes.push(0);
    }
    bytes.extend_from_slice(&bits.to_be_bytes());
    let mut hash: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    for block in bytes.chunks_exact(64) {
        let mut words: Vec<u32> = block.chunks_exact(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect();
        for i in 16..80 {
            words.push((words[i - 3] ^ words[i - 8] ^ words[i - 14] ^ words[i - 16]).rotate_left(1));
        }
        let mut now = hash;
        for (i, word) in words.iter().enumerate() {
            let [first, second, third, fourth, fifth] = now;
            let (mix, add) = match i {
                0..20 => ((second & third) | (!second & fourth), 0x5a82_7999),
                20..40 => (second ^ third ^ fourth, 0x6ed9_eba1),
                40..60 => ((second & third) | (second & fourth) | (third & fourth), 0x8f1b_bcdc),
                _ => (second ^ third ^ fourth, 0xca62_c1d6_u32),
            };
            let next = [mix, fifth, add, *word].into_iter().fold(first.rotate_left(5), u32::wrapping_add);
            now = [next, first, second.rotate_left(30), third, fourth];
        }
        for (all, one) in hash.iter_mut().zip(now) {
            *all = all.wrapping_add(one);
        }
    }
    format!("{:08x}{:08x}{:08x}{:08x}{:08x}", hash[0], hash[1], hash[2], hash[3], hash[4])
}
