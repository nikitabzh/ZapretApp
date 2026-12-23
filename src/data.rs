use anyhow::{ensure, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Prefs {
    pub root: PathBuf,
    pub selected: String,
    pub stars: Vec<String>,
    pub history: Vec<String>,
    pub theme: usize,
    pub accent: usize,
    pub quit: bool,
    pub silent: bool,
    pub auto: bool,
    pub minimized: bool,
    pub active: Option<(String, u32, u64)>,
}
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("ZapretRust")
}
pub fn txt(p: impl AsRef<Path>) -> String {
    String::from_utf8_lossy(&fs::read(p).unwrap_or_default())
        .trim_start_matches('\u{feff}')
        .trim()
        .to_owned()
}
pub fn valid(p: &Path) -> bool {
    p.join("service.bat").is_file()
        && p.join("lists").is_dir()
        && ["winws2", "winws"]
            .iter()
            .any(|s| p.join(format!("bin/{s}.exe")).is_file())
}
pub fn write(p: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    let tmp = p.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, data)?;
    fs::rename(tmp, p)?;
    Ok(())
}
impl Prefs {
    pub fn load() -> Self {
        let mut s: Self =
            serde_json::from_str(&txt(home().join("settings.json"))).unwrap_or_default();
        if s.root.as_os_str().is_empty() {
            let old = PathBuf::from(txt(home()
                .parent()
                .unwrap()
                .join("ZapretDesktop/folder.txt")));
            s.root = std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|p| p.join("zapret-discord-youtube"))
                .find(|p| valid(p))
                .unwrap_or(old);
        }
        s.theme = s.theme.min(2);
        s.accent = s.accent.min(3);
        s
    }
    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(home())?;
        write(
            &home().join("settings.json"),
            serde_json::to_vec_pretty(self)?,
        )
    }
}
pub fn short(n: &str) -> &str {
    if n == "general.bat" {
        "General"
    } else {
        n.strip_prefix("general (")
            .and_then(|v| v.strip_suffix(").bat"))
            .unwrap_or(n)
    }
}
pub fn strategies(p: &Path) -> Vec<String> {
    let re = Regex::new(r"(?i)^general[a-z0-9 ._()-]*\.bat$").unwrap();
    let digits = Regex::new(r"\d+").unwrap();
    let mut files: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| re.is_match(n))
        .collect();
    files.sort_by_cached_key(|n| {
        (
            n != "general.bat",
            digits
                .replace_all(n, |c: &regex::Captures| format!("{:0>10}", &c[0]))
                .into_owned(),
        )
    });
    files
}
#[derive(Default, Debug)]
pub struct Score {
    pub ok: u32,
    pub err: u32,
    pub skip: u32,
    pub ping: u32,
    pub fail: u32,
}
#[derive(Default)]
pub struct Report {
    pub date: String,
    pub best: String,
    pub rows: HashMap<String, Score>,
    pub dpi: bool,
    pub path: PathBuf,
}
pub fn reports(root: &Path) -> Vec<Report> {
    let re=Regex::new(r"(?im)^(general[^\r\n:]*?\.bat)\s*:\s*(HTTP )?OK:\s*(\d+),\s*(?:ERR|FAIL):\s*(\d+),\s*UNSUP:\s*(\d+),\s*(?:Ping OK|BLOCKED):\s*(\d+)(?:,\s*Fail:\s*(\d+))?").unwrap();
    let mut out = vec![];
    for e in fs::read_dir(root.join("utils/test results"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("test_results_") || !name.ends_with(".txt") {
            continue;
        }
        let mut r = Report {
            date: name[13..name.len() - 4].replace('_', " "),
            path,
            ..Default::default()
        };
        let t = txt(&r.path);
        for c in re.captures_iter(&t) {
            let num = |i: usize| {
                c.get(i)
                    .and_then(|m| m.as_str().parse::<u32>().ok())
                    .unwrap_or_default()
            };
            r.dpi = c.get(2).is_none();
            r.rows.insert(
                c[1].to_owned(),
                Score {
                    ok: num(3),
                    err: num(4),
                    skip: num(5),
                    ping: num(6),
                    fail: num(7),
                },
            );
        }
        if let Some(b) = t
            .lines()
            .rev()
            .find_map(|s| s.strip_prefix("Best strategy:"))
        {
            r.best = b.trim().to_owned();
            if !r.best.ends_with(".bat") {
                r.best.push_str(".bat")
            }
        }
        out.push(r)
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    out
}
pub fn filters(p: &Path) -> [String; 3] {
    let mode = |f: &str| {
        txt(p.join(f))
            .lines()
            .find_map(|s| s.strip_prefix("mode=").map(str::to_owned))
            .unwrap_or_else(|| "—".into())
    };
    let ip = p.join("lists/ipset-all.txt");
    let data = txt(&ip);
    [
        mode("utils/game_filter.enabled"),
        mode("utils/youtube_ws.enabled"),
        if !ip.exists() {
            "—"
        } else if data.is_empty() {
            "Все"
        } else if data.contains("203.0.113.113/32") {
            "Выкл"
        } else {
            "Список"
        }
        .into(),
    ]
}
pub fn change(p: &Path, idx: usize, val: &str) -> Result<()> {
    ensure!(valid(p), "Папка недоступна");
    let file = p.join(
        [
            "utils/game_filter.enabled",
            "utils/youtube_ws.enabled",
            "lists/ipset-all.txt",
        ][idx],
    );
    if idx == 2 {
        let bak = p.join("lists/ipset-all.txt.backup");
        let old = filters(p)[2].clone();
        ensure!(old != "—", "Нет ipset-all.txt");
        if old == val {
            return Ok(());
        }
        if old == "Список" {
            write(&bak, fs::read(&file)?)?
        }
        let data = match val {
            "Список" => {
                fs::read(bak).map_err(|_| anyhow::anyhow!("Нет сохранённого списка IPSet"))?
            }
            "Все" => vec![],
            _ => b"203.0.113.113/32\r\n".to_vec(),
        };
        return write(&file, data);
    }
    let mut out = format!("mode={val}\r\n");
    if idx == 0 {
        for line in txt(&file)
            .lines()
            .filter(|s| s.starts_with("tcp=") || s.starts_with("udp="))
        {
            out.push_str(line);
            out.push_str("\r\n")
        }
    }
    write(&file, out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample() {
        let p = std::env::temp_dir().join(format!("zr-test-{}", std::process::id()));
        let d = p.join("utils/test results");
        fs::create_dir_all(&d).unwrap();
        let f = d.join("test_results_2026-01-01_11-22-33.txt");
        fs::write(&f,"general (ALT13).bat : HTTP OK:  31, ERR:   4, UNSUP:   1, Ping OK:  14, Fail:   2\r\nBest strategy: general (ALT13).bat").unwrap();
        let r = &reports(&p)[0];
        assert_eq!(r.rows[&r.best].ok, 31);
        assert_eq!(r.rows[&r.best].fail, 2);
        assert_eq!(r.date, "2026-01-01 11-22-33");
        fs::remove_file(f).unwrap()
    }
}
