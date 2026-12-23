use crate::data::*;
use anyhow::{bail, ensure, Result};
use std::{
    fs,
    io::Write,
    mem::{size_of, zeroed},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, Services::*, Threading::*},
};
use winreg::{enums::*, RegKey};
#[derive(Clone, Debug, Default)]
pub struct State {
    pub service: String,
    pub foreign: bool,
    pub installed: bool,
    pub auto: bool,
    pub svc_running: bool,
    pub pid: u32,
    pub started: u64,
    pub warning: String,
}
impl State {
    pub fn running(&self) -> bool {
        self.pid > 0 || self.svc_running
    }
    pub fn blocked(&self) -> bool {
        self.foreign || !self.warning.is_empty()
    }
}
fn local(p: &Path, image: &str) -> bool {
    ["winws", "winws2"].iter().any(|n| {
        p.join(format!(r"bin\{n}.exe"))
            .to_string_lossy()
            .to_lowercase()
            == image.replace('/', "\\").to_lowercase()
    })
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
}
pub fn read(p: &Path) -> State {
    let mut s = State::default();
    if !valid(p) {
        s.warning = "Укажи папку Zapret в настройках".into();
        return s;
    }
    unsafe {
        let mgr = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if mgr.is_null() {
            s.warning = "Нет доступа к диспетчеру служб".into();
            return s;
        }
        let h = OpenServiceW(mgr, wide("zapret").as_ptr(), SERVICE_QUERY_STATUS);
        if !h.is_null() {
            s.installed = true;
            let mut status: SERVICE_STATUS = zeroed();
            if QueryServiceStatus(h, &mut status) == 0 {
                s.warning = "Состояние службы неизвестно".into()
            }
            s.svc_running = status.dwCurrentState == SERVICE_RUNNING;
            if !s.svc_running && status.dwCurrentState != SERVICE_STOPPED {
                s.warning = "Служба в переходном состоянии".into()
            }
            CloseServiceHandle(h);
            if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey(r"SYSTEM\CurrentControlSet\Services\zapret")
            {
                s.auto = k.get_value::<u32, _>("Start").ok() == Some(2);
                s.service = k.get_value("zapret-discord-youtube").unwrap_or_default();
                let cmd: String = k.get_value("ImagePath").unwrap_or_default();
                let image = cmd
                    .strip_prefix('"')
                    .and_then(|v| v.split('"').next())
                    .or_else(|| cmd.split_whitespace().next())
                    .unwrap_or("");
                s.foreign = !local(p, image);
            } else {
                s.foreign = true
            }
        } else if GetLastError() != ERROR_SERVICE_DOES_NOT_EXIST {
            s.warning = "Служба недоступна".into()
        }
        CloseServiceHandle(mgr);
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            s.warning = "Не удалось проверить процессы".into();
            return s;
        }
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            if matches!(
                string(&e.szExeFile).to_ascii_lowercase().as_str(),
                "winws.exe" | "winws2.exe"
            ) {
                let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                let mut buf = [0u16; 2048];
                let mut len = buf.len() as u32;
                if !proc.is_null()
                    && QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len) != 0
                    && local(p, &string(&buf))
                {
                    s.pid = e.th32ProcessID;
                    let mut t: [FILETIME; 4] = zeroed();
                    if GetProcessTimes(proc, &mut t[0], &mut t[1], &mut t[2], &mut t[3]) != 0 {
                        s.started = (((t[0].dwHighDateTime as u64) << 32)
                            + t[0].dwLowDateTime as u64)
                            / 10000000
                            - 11644473600
                    }
                } else {
                    s.foreign = true
                }
                if !proc.is_null() {
                    CloseHandle(proc);
                }
            }
            more = Process32NextW(snap, &mut e)
        }
        CloseHandle(snap);
    }
    s
}
fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
pub fn light() -> bool {
    user()
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .unwrap_or(0)
        != 0
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn autorun() -> bool {
    user()
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>("ZapretRust"))
        .is_ok()
}
pub fn set_run(on: bool, min: bool) -> Result<()> {
    let (k, _) = user().create_subkey(RUN)?;
    if on {
        k.set_value(
            "ZapretRust",
            &format!(
                "\"{}\" {}",
                std::env::current_exe()?.display(),
                if min { "--tray" } else { "" }
            ),
        )?
    } else if autorun() {
        k.delete_value("ZapretRust")?
    }
    Ok(())
}
pub fn sys(exe: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32")
        .join(exe)
}
pub fn ps(script: &str) -> Result<String> {
    let mut c=Command::new(sys(r"WindowsPowerShell\v1.0\powershell.exe")).creation_flags(0x08000000).args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);$ErrorActionPreference='Stop';& ([scriptblock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd()))))"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    use base64::Engine;
    c.stdin.take().unwrap().write_all(
        base64::engine::general_purpose::STANDARD
            .encode(script)
            .as_bytes(),
    )?;
    let o = c.wait_with_output()?;
    ensure!(
        o.status.success(),
        "{}",
        String::from_utf8_lossy(&o.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
pub fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}
pub fn path(p: &Path) -> String {
    q(&p.to_string_lossy())
}
pub fn control(p: &Path, action: &str, name: &str) -> Result<String> {
    ensure!(valid(p), "Выбери папку Zapret");
    let s = read(p);
    ensure!(
        !s.blocked() || action == "menu",
        "Проверь путь и состояние службы"
    );
    if matches!(action, "start" | "restart" | "install") {
        ensure!(strategies(p).iter().any(|n| n == name), "Выбери стратегию")
    }
    let work = home().join(format!("job-{}", std::process::id()));
    fs::create_dir_all(&work)?;
    for f in ["error.txt", "cancel", "progress"] {
        if work.join(f).exists() {
            fs::remove_file(work.join(f))?
        }
    }
    let before = if matches!(action, "test" | "dpi") {
        reports(p).first().map(|r| r.date.clone())
    } else {
        None
    };
    let body = format!(
        "$root={};$work={};$action={};$name={}\n{}",
        path(p),
        path(&work),
        q(action),
        q(name),
        include_str!("control.ps1")
    );
    let r = ps(&format!(
        r#"$b=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes({}));$child=Start-Process -FilePath "$PSHOME\powershell.exe" -Verb RunAs -WindowStyle {} -ArgumentList "-NoProfile -EncodedCommand $b" -PassThru; $child.WaitForExit();$child.ExitCode"#,
        q(&body),
        if action == "menu" { "Normal" } else { "Hidden" }
    ))?;
    if r != "0" {
        let e = txt(work.join("error.txt"));
        bail!("Команда не выполнена ({r}) {e}")
    }
    if matches!(action, "test" | "dpi") {
        if work.join("cancel").exists() {
            return Ok("Проверка отменена".into());
        }
        ensure!(
            reports(p).first().map(|r| r.date.clone()) != before,
            "Новый отчёт не создан. Проверь штатное меню"
        )
    }
    let now = read(p);
    if matches!(action, "start" | "install" | "restart") {
        ensure!(now.running(), "Нет подтверждения запуска")
    }
    if matches!(action, "stop" | "remove") {
        ensure!(!now.running(), "Процесс ещё работает")
    }
    Ok(match action {
        "stop" => "Zapret остановлен",
        "test" | "dpi" => "Отчёт готов",
        "remove" => "Запрошено удаление службы",
        "install" => "Служба установлена",
        "start" | "restart" => "Стратегия запущена",
        _ => "Готово",
    }
    .into())
}
pub fn ping() -> String {
    let mut v = vec![];
    for host in ["discord.com", "www.youtube.com"] {
        let out = Command::new(sys("curl.exe"))
            .creation_flags(0x08000000)
            .args([
                "-s",
                "-o",
                "NUL",
                "-w",
                "%{http_code}",
                "--max-time",
                "6",
                &format!("https://{host}/"),
            ])
            .output();
        let code = out
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_else(|| "нет ответа".into());
        v.push(format!("{host}  ·  {code}"))
    }
    v.join("      ")
}
pub fn open(target: &Path) {
    let _ = Command::new("explorer.exe").arg(target).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_paths() {
        let dir = Path::new(r"E:\For Discord - YouTube\zapret-discord-youtube");
        assert!(local(
            dir,
            r"E:\For Discord - YouTube\zapret-discord-youtube\bin\WINWS2.exe"
        ));
        assert!(!local(
            dir,
            r"E:\For Discord - YouTube\backup\bin\winws2.exe"
        ));
    }
    #[test]
    fn check_ps_transport() {
        assert_eq!(
            ps(&format!(
                "$src={};[void][scriptblock]::Create($src);'Проверка успешна'",
                q(include_str!("control.ps1"))
            ))
            .unwrap(),
            "Проверка успешна"
        );
    }
    #[test]
    fn read_local_reports() {
        let r = Path::new("../zapret-discord-youtube");
        if !valid(r) {
            return;
        }
        let all = reports(r);
        let Some(last) = all.iter().find(|r| r.date == "2026-12-14 22-04-50") else {
            return;
        };
        assert_eq!(last.rows.len(), 24);
        assert_eq!(last.rows[&last.best].ok, 31);
        if let Some(dpi) = all.iter().find(|r| r.date == "2026-10-30 02-55-15") {
            assert!(dpi.dpi);
            assert_eq!(dpi.rows["general (ALT).bat"].ping, 1)
        }
    }
}
