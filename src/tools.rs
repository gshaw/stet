//! Runs rumdl in a repo, and the repo's own check tasks, and turns their output into
//! findings. rumdl's config goes to stet's cache on every run, never into the repo.
//!
//! `STET_RUMDL` and `STET_MISE` name a program to run instead, so tests use stand-ins and
//! never download rumdl.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;

use crate::config::Repo;
use crate::contract::{Finding, Severity, ToolRun};
use crate::env::Env;
use crate::generate::{self, RUMDL, RUMDL_SOURCE};

pub struct Tools {
    env: Env,
    mise: Option<PathBuf>,
    cache: PathBuf,
}

/// What one tool run produced.
pub struct Outcome {
    pub run: ToolRun,
    pub findings: Vec<Finding>,
    /// Files rumdl fixed in place.
    pub formatted: Vec<String>,
}

struct Output {
    code: i32,
    text: String,
}

impl Tools {
    pub fn new(env: &Env) -> Tools {
        let mise = match env.get("STET_MISE") {
            Some(path) => Some(PathBuf::from(path)),
            None => find_mise(env),
        };
        let cache = match (env.get("STET_CACHE_DIR"), env.get("XDG_CACHE_HOME")) {
            (Some(dir), _) => PathBuf::from(dir),
            (None, Some(xdg)) => Path::new(xdg).join("stet"),
            (None, None) => env.home().join(".cache/stet"),
        };
        // The tools run in the repo's root, so a relative STET_CACHE_DIR would point elsewhere.
        let cache = std::path::absolute(&cache).unwrap_or(cache);
        Tools {
            env: env.clone(),
            mise,
            cache,
        }
    }

    /// Writes one of a repo's tool configs to the cache and returns its path. Each repo has
    /// its own folder, named for it and a hash of its path. The write goes through a rename,
    /// so a hook and a full check running at once never read half a file.
    fn config_file(&self, repo: &Repo, name: &str, text: &str) -> Result<PathBuf, String> {
        let dir = self.cache.join("repos").join(format!(
            "{}-{:08x}",
            repo.name(),
            fnv(repo.root.display().to_string().as_bytes())
        ));
        let path = dir.join(name);
        let fail = |e: std::io::Error| format!("can't write {}: {e}", path.display());
        std::fs::create_dir_all(&dir).map_err(fail)?;
        let tmp = dir.join(format!(".{name}.{}", std::process::id()));
        std::fs::write(&tmp, text).map_err(fail)?;
        std::fs::rename(&tmp, &path).map_err(fail)?;
        Ok(path)
    }

    pub fn mise(&self) -> Option<&Path> {
        self.mise.as_deref()
    }

    /// rumdl at stet's version, through mise, which installs it once for every repo.
    fn rumdl_command(&self) -> Result<Command, String> {
        let mut c = match self.env.get("STET_RUMDL") {
            Some(program) => Command::new(program),
            None => {
                let mise = self
                    .mise
                    .as_ref()
                    .ok_or("mise isn't installed; stet runs rumdl through it")?;
                let mut c = Command::new(mise);
                c.arg("exec")
                    .arg(format!("{RUMDL_SOURCE}@{RUMDL}"))
                    .arg("--")
                    .arg("rumdl");
                c
            }
        };
        c.env_clear().envs(self.env.vars());
        Ok(c)
    }

    fn run(&self, root: &Path, args: &[&str]) -> Result<Output, String> {
        let output = self
            .rumdl_command()
            .and_then(|mut c| {
                c.args(args)
                    .current_dir(root)
                    .output()
                    .map_err(|e| e.to_string())
            })
            .map_err(|e| format!("can't run rumdl: {e}"))?;
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        Ok(Output {
            code: output.status.code().unwrap_or(-1),
            text,
        })
    }

    /// rumdl's `--version`, to show it can run.
    pub fn version(&self, root: &Path) -> Result<String, String> {
        let out = self.run(root, &["--version"])?;
        let first = out.text.lines().next().unwrap_or("").trim();
        let first = first.strip_prefix("rumdl ").unwrap_or(first).to_string();
        if out.code == 0 {
            Ok(first)
        } else {
            Err(format!("rumdl --version failed: {first}"))
        }
    }

    /// rumdl on every Markdown file: `fmt` fixes what it can when `write` is true, then
    /// `check` reports what's left. Check-only, a fixable finding says `stet check` fixes it.
    pub fn rumdl(&self, repo: &Repo, write: bool) -> Outcome {
        static ISSUE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(.+?):(\d+):(\d+): \[(\w+)\] (.*?)( \[\*\]| \[fixed\])?$").unwrap()
        });
        static COUNT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:Success|Issues): .* in (?:\d+/)?(\d+) files? \(").unwrap()
        });
        let mut outcome = Outcome::new("rumdl");
        let config =
            match self.config_file(repo, "rumdl.toml", &generate::rumdl_config(&repo.config)) {
                Ok(path) => path.display().to_string(),
                Err(e) => return outcome.failed(e),
            };
        if write {
            let out = match self.run(&repo.root, &["fmt", "--config", &config, "--no-cache", "."]) {
                Ok(out) => out,
                Err(e) => return outcome.failed(e),
            };
            if out.code != 0 {
                outcome
                    .findings
                    .push(tool_failed("rumdl", out.code, &out.text));
                return outcome.finish();
            }
            let fixed: BTreeSet<String> = out
                .text
                .lines()
                .filter_map(|l| ISSUE.captures(l))
                .filter(|c| c.get(6).is_some_and(|m| m.as_str() == " [fixed]"))
                .map(|c| c[1].to_string())
                .collect();
            outcome.formatted = fixed.into_iter().collect();
        }
        let out = match self.run(
            &repo.root,
            &["check", "--config", &config, "--no-cache", "."],
        ) {
            Ok(out) => out,
            Err(e) => return outcome.failed(e),
        };
        for line in out.text.lines() {
            if let Some(c) = ISSUE.captures(line) {
                let mut message = c[5].to_string();
                if c.get(6).is_some() {
                    message.push_str("; `stet check` fixes it");
                }
                outcome.findings.push(finding(
                    Some(c[1].into()),
                    c[2].parse().ok(),
                    c[3].parse().ok(),
                    "rumdl",
                    &c[4],
                    message,
                ));
            } else if let Some(c) = COUNT.captures(line) {
                outcome.run.files = c[1].parse().ok();
            }
        }
        if out.code != 0 && outcome.findings.is_empty() {
            outcome
                .findings
                .push(tool_failed("rumdl", out.code, &out.text));
        }
        outcome.finish()
    }

    /// One of the repo's own mise tasks, like Arniston's `index-check`.
    pub fn task(&self, root: &Path, task: &str) -> Outcome {
        let mut outcome = Outcome::new(&format!("mise:{task}"));
        let Some(mise) = &self.mise else {
            return outcome.failed(format!("can't run mise task {task}: mise isn't installed"));
        };
        let result = Command::new(mise)
            .args(["run", "--quiet", task])
            .env_clear()
            .envs(self.env.vars())
            .current_dir(root)
            .output();
        match result {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&out.stderr));
                let mut f = tool_failed("mise", out.status.code().unwrap_or(-1), &text);
                f.rule = task.into();
                outcome.findings.push(f);
            }
            Err(e) => return outcome.failed(format!("can't run mise task {task}: {e}")),
        }
        outcome.finish()
    }
}

impl Outcome {
    fn new(name: &str) -> Outcome {
        Outcome {
            run: ToolRun {
                name: name.into(),
                ok: true,
                files: None,
            },
            findings: vec![],
            formatted: vec![],
        }
    }

    fn failed(mut self, message: String) -> Outcome {
        let tool = self.run.name.clone();
        self.findings.push(Finding {
            file: None,
            line: None,
            column: None,
            tool,
            rule: "run".into(),
            severity: Severity::Error,
            message,
        });
        self.finish()
    }

    fn finish(mut self) -> Outcome {
        self.run.ok = self.findings.is_empty();
        self
    }
}

fn finding(
    file: Option<String>,
    line: Option<usize>,
    column: Option<usize>,
    tool: &str,
    rule: &str,
    message: String,
) -> Finding {
    Finding {
        file,
        line,
        column,
        tool: tool.into(),
        rule: rule.into(),
        severity: Severity::Error,
        message,
    }
}

/// A failure the parser didn't recognise: the exit code and the output's last lines.
fn tool_failed(tool: &str, code: i32, text: &str) -> Finding {
    finding(
        None,
        None,
        None,
        tool,
        "run",
        format!("exited {code}: {}", tail(text)),
    )
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(5)..].join(" / ")
}

/// FNV-1a: a hash that stays the same across Rust versions, for cache folder names.
fn fnv(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

/// mise on PATH, then the usual install places.
fn find_mise(env: &Env) -> Option<PathBuf> {
    let home = env.home();
    let mut dirs: Vec<PathBuf> = env
        .get("PATH")
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    dirs.push(home.join(".local/bin"));
    dirs.push("/opt/homebrew/bin".into());
    dirs.push("/usr/local/bin".into());
    dirs.into_iter()
        .map(|d| d.join("mise"))
        .find(|p| p.is_file())
}
