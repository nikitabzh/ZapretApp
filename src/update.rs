use crate::{data::*, system::*};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Clone, Default)]
pub struct Update {
    pub id: String,
    pub git: bool,
    pub note: String,
    pub url: String,
    pub digest: String,
    pub ready: bool,
}
fn curl(url: &str, dest: Option<&Path>) -> Result<Vec<u8>> {
    let mut c = Command::new(sys("curl.exe"));
    c.creation_flags(0x08000000).args([
        "--proto",
        "=https",
        "-fsSL",
        "--max-time",
        "120",
        "-A",
        "ZapretRust/2.0",
    ]);
    if let Some(p) = dest {
        c.arg("-o").arg(p);
    }
    let o = c.arg(url).output()?;
    ensure!(
        o.status.success(),
        "GitHub недоступен. {}",
        String::from_utf8_lossy(&o.stderr)
    );
    Ok(o.stdout)
}
fn git(p: &Path, args: &[&str]) -> Result<String> {
    let o = Command::new("git.exe")
        .current_dir(p)
        .env("GIT_TERMINAL_PROMPT", "0")
        .creation_flags(0x08000000)
        .args(["-c", "core.hooksPath=NUL", "-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .context("Git недоступен")?;
    ensure!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
fn repo(p: &Path) -> Result<()> {
    ensure!(
        git(p, &["remote", "get-url", "origin"])?
            .trim_end_matches(".git")
            .to_lowercase()
            == "https://github.com/flowseal/zapret-discord-youtube",
        "Неизвестный источник Git"
    );
    ensure!(
        git(p, &["branch", "--show-current"])? == "main",
        "Для обновления нужна ветка main"
    );
    Ok(())
}
pub fn check(p: &Path, app: bool) -> Result<Update> {
    if app {
        let bytes = curl(
            "https://api.github.com/repos/nikitabzh/ZapretApp/releases/latest",
            None,
        )
        .context("Не найден доступный релиз ZapretApp")?;
        let v: Value = serde_json::from_slice(&bytes)?;
        let tag = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v');
        let ver = |s: &str| {
            s.split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
        };
        let newer = ver(tag)? > ver(env!("CARGO_PKG_VERSION"))?;
        let asset = v["assets"]
            .as_array()
            .and_then(|a| a.iter().find(|e| e["name"] == "zapret-desktop.exe"));
        let url = asset
            .and_then(|a| a["browser_download_url"].as_str())
            .unwrap_or("");
        let digest = asset
            .and_then(|a| a["digest"].as_str())
            .and_then(|d| d.strip_prefix("sha256:"))
            .unwrap_or("");
        let ready = newer
            && url.starts_with("https://github.com/nikitabzh/ZapretApp/releases/download/")
            && digest.len() == 64;
        return Ok(Update {
            id: tag.into(),
            ready,
            url: url.into(),
            digest: digest.into(),
            note: format!(
                "Релиз {tag} · {}\n{}",
                if ready {
                    "готов к установке"
                } else if newer {
                    "нет совместимого EXE с SHA-256"
                } else {
                    "обновление не требуется"
                },
                v["body"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(900)
                    .collect::<String>()
            ),
            ..Default::default()
        });
    }
    ensure!(valid(p), "Укажи папку Zapret");
    if p.join(".git").exists() {
        repo(p)?;
        git(
            p,
            &[
                "fetch",
                "--no-tags",
                "--no-recurse-submodules",
                "origin",
                "+refs/heads/main:refs/remotes/origin/main",
            ],
        )?;
        let id = git(p, &["rev-parse", "origin/main"])?;
        let log = git(p, &["log", "--oneline", "-8", "HEAD..origin/main"])?;
        let dirty = !git(p, &["status", "--porcelain", "--untracked-files=no"])?.is_empty();
        let ready = !dirty
            && !log.is_empty()
            && git(p, &["merge-base", "--is-ancestor", "HEAD", &id]).is_ok();
        let note = if dirty {
            "Есть локальные изменения".into()
        } else if log.is_empty() {
            "Обновлений нет".into()
        } else if !ready {
            "Ветки разошлись".into()
        } else {
            format!("Скачаны изменения\n{log}")
        };
        Ok(Update {
            git: true,
            id,
            note,
            ready,
            ..Default::default()
        })
    } else {
        let j: Value = serde_json::from_slice(&curl(
            "https://api.github.com/repos/Flowseal/zapret-discord-youtube/commits/main",
            None,
        )?)?;
        let id = j["sha"].as_str().unwrap_or("");
        ensure!(
            id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "Неверный идентификатор"
        );
        let ready = txt(p.join(".zapret-version")) != id;
        Ok(Update {
            id: id.into(),
            ready,
            note: format!(
                "GitHub · {}\n{}",
                &id[..8],
                j["commit"]["message"].as_str().unwrap_or("")
            ),
            ..Default::default()
        })
    }
}
fn copy_dir(src: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let d = to.join(e.file_name());
        use std::os::windows::fs::MetadataExt;
        ensure!(
            e.metadata()?.file_attributes() & 0x400 == 0,
            "Обнаружена ссылка {:?}",
            e.path()
        );
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &d)?
        } else {
            fs::copy(e.path(), d)?;
        }
    }
    Ok(())
}
fn sibling(p: &Path, tag: &str) -> Result<PathBuf> {
    ensure!(
        p.is_absolute()
            && p.file_name().is_some()
            && (p.is_file() || !std::env::current_exe()?.starts_with(p))
            && !home().starts_with(p),
        "Папка не подходит для замены"
    );
    let d = p.with_file_name(format!(
        "{}.{}-{}",
        p.file_name().unwrap().to_string_lossy(),
        tag,
        chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
    ));
    ensure!(!d.exists(), "Папка уже существует");
    Ok(d)
}
fn stopped(p: &Path) -> Result<()> {
    let s = read(p);
    ensure!(
        valid(p) && !s.running() && !s.blocked(),
        "Останови Zapret и проверь состояние службы"
    );
    Ok(())
}
fn swap(p: &Path, stage: &Path) -> Result<String> {
    stopped(p)?;
    exchange(p, stage)
}
fn exchange(p: &Path, stage: &Path) -> Result<String> {
    ensure!(
        valid(stage) && stage.parent() == p.parent() && !stage.is_symlink() && !p.is_symlink(),
        "Неверная копия"
    );
    let backup = sibling(p, "backup")?;
    fs::rename(p, &backup)?;
    if let Err(e) = fs::rename(stage, p) {
        fs::rename(&backup, p).context(format!("Восстанови {}", backup.display()))?;
        return Err(e.into());
    }
    Ok(format!(
        "Готово. Копия в {}. Проверь настройки службы.",
        backup.display()
    ))
}
pub fn backups(p: &Path) -> Vec<PathBuf> {
    let Some(dir) = p.parent() else { return vec![] };
    let prefix = format!(
        "{}.backup-",
        p.file_name().unwrap_or_default().to_string_lossy()
    );
    let mut v: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix) && valid(&e.path()))
        .map(|e| e.path())
        .collect();
    v.sort();
    v.reverse();
    v
}
pub fn rollback(p: &Path) -> Result<String> {
    let list = backups(p);
    let b = list.first().context("Копий пока нет")?;
    swap(p, b)
}
pub fn apply(p: &Path, u: &Update) -> Result<String> {
    ensure!(u.ready, "Сначала проверь обновления");
    stopped(p)?;
    let stage = sibling(p, "stage")?;
    if u.git {
        repo(p)?;
        ensure!(
            p.join(".git").is_dir()
                && git(p, &["status", "--porcelain", "--untracked-files=no"])?.is_empty()
                && git(p, &["rev-parse", "origin/main"])? == u.id,
            "Состояние Git изменилось"
        );
        copy_dir(p, &stage)?;
        git(
            &stage,
            &["merge", "--ff-only", "--no-overwrite-ignore", &u.id],
        )?;
    } else {
        ensure!(!p.join(".git").exists(), "Изменился тип папки");
        let tmp = sibling(p, "download")?;
        fs::create_dir(&tmp)?;
        let zip = tmp.join("archive.zip");
        curl(
            &format!(
                "https://github.com/Flowseal/zapret-discord-youtube/archive/{}.zip",
                u.id
            ),
            Some(&zip),
        )?;
        ps(&format!(
            "Expand-Archive -LiteralPath {} -DestinationPath {}",
            path(&zip),
            path(&tmp)
        ))?;
        let source = tmp.join(format!("zapret-discord-youtube-{}", u.id));
        ensure!(valid(&source), "Архив повреждён");
        fs::rename(source, &stage)?;
        for dir in ["lists", "utils"] {
            for e in fs::read_dir(p.join(dir))? {
                let e = e?;
                let n = e.file_name();
                let s = n.to_string_lossy();
                let d = stage.join(dir).join(&n);
                if s == "test results" {
                    copy_dir(&e.path(), &d)?
                } else if s.ends_with("-user.txt")
                    || s.ends_with(".enabled")
                    || s.starts_with("ipset-all.")
                {
                    fs::copy(e.path(), d)?;
                }
            }
        }
        let flag = "utils/check_updates.enabled";
        if !p.join(flag).exists() && stage.join(flag).exists() {
            fs::remove_file(stage.join(flag))?
        }
        fs::write(stage.join(".zapret-version"), &u.id)?;
        fs::remove_file(zip)?;
        fs::remove_dir(tmp)?;
    }
    swap(p, &stage)
}
pub fn install_app(u: &Update) -> Result<String> {
    ensure!(u.ready && !u.url.is_empty(), "Нет релиза");
    let exe = std::env::current_exe()?;
    let new = sibling(&exe, "new")?;
    let old = sibling(&exe, "backup")?;
    curl(&u.url, Some(&new))?;
    let hash = ps(&format!(
        "(Get-FileHash -LiteralPath {} -Algorithm SHA256).Hash",
        path(&new)
    ))?;
    ensure!(hash.eq_ignore_ascii_case(&u.digest), "SHA-256 не совпадает");
    fs::rename(&exe, &old)?;
    if let Err(e) = fs::rename(new, &exe) {
        fs::rename(old, exe)?;
        bail!("{e}")
    }
    Ok("Обновление установлено. Полностью закрой приложение и запусти снова.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchange_keeps_data() -> Result<()> {
        let parent = std::env::temp_dir().join(format!("zr-exchange-{}", std::process::id()));
        fs::create_dir(&parent)?;
        let p = parent.join("zapret");
        let stage = sibling(&p, "stage")?;
        for (path, tag) in [(&p, "original"), (&stage, "updated")] {
            fs::create_dir_all(path.join("lists"))?;
            fs::create_dir_all(path.join("bin"))?;
            fs::write(path.join("service.bat"), tag)?;
            fs::write(path.join("bin/winws2.exe"), "")?;
        }
        exchange(&p, &stage)?;
        assert_eq!(txt(p.join("service.bat")), "updated");
        let b = backups(&p);
        assert_eq!(b.len(), 1);
        assert_eq!(txt(b[0].join("service.bat")), "original");
        std::thread::sleep(std::time::Duration::from_millis(10));
        exchange(&p, &b[0])?;
        assert_eq!(txt(p.join("service.bat")), "original");
        let b = backups(&p);
        assert_eq!(txt(b[0].join("service.bat")), "updated");
        for d in [&p, &b[0]] {
            fs::remove_file(d.join("service.bat"))?;
            fs::remove_file(d.join("bin/winws2.exe"))?;
            fs::remove_dir(d.join("bin"))?;
            fs::remove_dir(d.join("lists"))?;
            fs::remove_dir(d)?;
        }
        fs::remove_dir(parent)?;
        Ok(())
    }
    #[test]
    fn self_staging() {
        assert!(sibling(&std::env::current_exe().unwrap(), "new").is_ok())
    }
}
