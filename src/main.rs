#![windows_subsystem = "windows"]
mod data;
mod pages;
mod system;
mod tray;
mod update;
use anyhow::Result;
use chrono::Local;
use data::*;
use eframe::egui::*;
use std::{
    fs,
    io::Write,
    sync::mpsc::{channel, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use system::*;
use update::Update;
const PAGES: [&str; 7] = [
    "Главная",
    "Стратегии",
    "Проверка",
    "Обновления",
    "Диагностика",
    "Журнал",
    "Настройки",
];
const ICONS: [&str; 7] = [
    "\u{e80f}", "\u{e8fd}", "\u{e9d9}", "\u{e895}", "\u{e9ce}", "\u{e81c}", "\u{e713}",
];
fn main() {
    let _ = fs::create_dir_all(home());
    std::panic::set_hook(Box::new(|e| {
        let _ = fs::write(home().join("panic.txt"), e.to_string());
    }));
    let preview = std::env::args().any(|a| a == "--preview");
    if !preview {
        unsafe {
            use windows_sys::Win32::{
                Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
                System::Threading::CreateMutexW,
            };
            let _lock = CreateMutexW(
                std::ptr::null(),
                0,
                "Local\\ZapretRustDesktop"
                    .encode_utf16()
                    .chain([0])
                    .collect::<Vec<_>>()
                    .as_ptr(),
            );
            if GetLastError() == ERROR_ALREADY_EXISTS {
                tray::show();
                return;
            }
        }
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../ZapretMark.png")).unwrap();
    let opt = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(tray::TITLE)
            .with_inner_size([1080., 732.])
            .with_min_inner_size([910., 620.])
            .with_decorations(true)
            .with_icon(icon),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        tray::TITLE,
        opt,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, preview)))),
    ) {
        let _ = fs::write(home().join("error.log"), e.to_string());
    }
}
enum Msg {
    Job(String, Result<String>),
    Version(bool, Result<Update>),
    Status(std::path::PathBuf, State),
    Network(String),
}
struct App {
    cfg: Prefs,
    state: State,
    files: Vec<String>,
    reports: Vec<Report>,
    report: usize,
    filters: [String; 3],
    version: String,
    run: bool,
    page: usize,
    search: String,
    sort: usize,
    stars: bool,
    logs: Vec<String>,
    query: String,
    errors: bool,
    notice: String,
    error: bool,
    busy: String,
    site: String,
    updates: [Update; 2],
    last: Instant,
    check: Instant,
    polling: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    tray: Option<tray_icon::TrayIcon>,
    logo: TextureHandle,
    accent: Color32,
    bg: Color32,
    card: Color32,
    muted: Color32,
    fg: Color32,
    line: Color32,
    preview: bool,
    frame: usize,
    hidden: bool,
    exit: bool,
    start_hidden: bool,
    progress: String,
    sys_light: bool,
}
fn now() -> String {
    Local::now().format("%H:%M:%S").to_string()
}
impl App {
    fn new(c: &Context, preview: bool) -> Self {
        let mut fonts = FontDefinitions::default();
        for (k, name) in [
            ("ui", "segoeui.ttf"),
            ("bold", "seguisb.ttf"),
            ("icons", "segmdl2.ttf"),
        ] {
            if let Ok(b) = fs::read(sys("..").join("Fonts").join(name)) {
                fonts
                    .font_data
                    .insert(k.into(), FontData::from_owned(b).into());
                if k == "ui" {
                    fonts
                        .families
                        .get_mut(&FontFamily::Proportional)
                        .unwrap()
                        .insert(0, k.into())
                } else {
                    fonts
                        .families
                        .insert(FontFamily::Name(k.into()), vec![k.into(), "ui".into()]);
                }
            }
        }
        c.set_fonts(fonts);
        let img = image::load_from_memory(include_bytes!("../ZapretMark.png"))
            .unwrap()
            .into_rgba8();
        let logo = c.load_texture(
            "mark",
            ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img),
            TextureOptions::LINEAR,
        );
        let (tx, rx) = channel();
        let cfg = Prefs::load();
        let state = read(&cfg.root);
        let mut a = Self {
            cfg,
            state,
            files: vec![],
            reports: vec![],
            report: 0,
            filters: Default::default(),
            version: String::new(),
            run: autorun(),
            page: 0,
            search: String::new(),
            sort: 0,
            stars: false,
            logs: txt(home().join("events.log"))
                .lines()
                .rev()
                .take(500)
                .map(String::from)
                .collect(),
            query: String::new(),
            errors: false,
            notice: String::new(),
            error: false,
            busy: String::new(),
            site: "Проверка ещё не выполнялась".into(),
            updates: Default::default(),
            last: Instant::now(),
            check: Instant::now() - Duration::from_secs(1801),
            polling: false,
            tx,
            rx,
            tray: None,
            logo,
            accent: Color32::WHITE,
            bg: Color32::BLACK,
            card: Color32::BLACK,
            muted: Color32::GRAY,
            fg: Color32::WHITE,
            line: Color32::GRAY,
            preview,
            frame: 0,
            hidden: false,
            exit: false,
            start_hidden: std::env::args().any(|s| s == "--tray"),
            progress: String::new(),
            sys_light: light(),
        };
        a.reload();
        if !preview {
            a.tray = tray::build(c, &a.files);
            a.tray_state();
            a.log(
                false,
                format!("Zapret Desktop открыт · стратегий {}", a.files.len()),
            )
        }
        a
    }
    fn reload(&mut self) {
        let p = &self.cfg.root;
        self.files = strategies(p);
        self.reports = reports(p);
        self.report = 0;
        self.filters = filters(p);
        self.version = txt(p.join(".service/version.txt"));
        if self.version.is_empty() {
            self.version = txt(p.join("service.bat"))
                .lines()
                .find_map(|s| {
                    s.strip_prefix("set \"LOCAL_VERSION=")
                        .map(|s| s.trim_matches('"').to_owned())
                })
                .unwrap_or_else(|| "—".into())
        }
        if !self.files.contains(&self.cfg.selected) {
            let n = format!("{}.bat", self.state.service);
            self.cfg.selected = if self.files.contains(&n) {
                n
            } else {
                self.files.first().cloned().unwrap_or_default()
            }
        }
        if let Some(t) = &self.tray {
            t.set_menu(Some(Box::new(tray::menu(&self.files))))
        }
    }
    fn active(&self) -> String {
        if self.state.svc_running {
            return self.state.service.trim_end_matches(".bat").to_owned()
                + if self.state.service.is_empty() {
                    ""
                } else {
                    ".bat"
                };
        }
        if let Some((n, p, t)) = &self.cfg.active {
            if self.state.pid == *p && *t == self.state.started && *p != 0 {
                return n.clone();
            }
        }
        String::new()
    }
    fn tray_state(&self) {
        if let Some(t) = &self.tray {
            let on = self.state.running();
            let _ = t.set_icon(Some(tray::icon(on)));
            let _ = t.set_tooltip(Some(if on {
                format!("Zapret работает · {}", short(&self.active()))
            } else {
                "Zapret остановлен".into()
            }));
        }
    }
    fn log(&mut self, err: bool, msg: String) {
        self.notice = msg.clone();
        self.error = err;
        let row = format!(
            "{}  {}  {}",
            Local::now().format("%d.%m %H:%M:%S"),
            if err { "ERR" } else { "OK" },
            msg.replace(['\r', '\n'], " ")
        );
        if !self.preview {
            if let Ok(mut f) = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(home().join("events.log"))
            {
                let _ = writeln!(f, "{row}");
            }
            if !self.cfg.silent && (err || self.hidden || msg.starts_with("Доступно")) {
                tray::notify(&msg)
            }
        }
        self.logs.insert(0, row);
        self.logs.truncate(500)
    }
    fn save(&mut self) {
        if !self.preview {
            if let Err(e) = self.cfg.save() {
                self.log(true, e.to_string())
            }
        }
    }
    fn choose(&mut self, n: String) {
        self.cfg.selected = n;
        self.save()
    }
    fn ask(&self, s: &str) -> bool {
        rfd::MessageDialog::new()
            .set_title("Zapret Desktop")
            .set_description(s)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
    }
    fn action(&mut self, id: &str) {
        if !self.busy.is_empty() || self.preview {
            return;
        }
        let p = self.cfg.root.clone();
        let n = self.cfg.selected.clone();
        let tx = self.tx.clone();
        let id = id.to_owned();
        let question=match id.as_str(){
 "install"=>format!("Будет остановлена текущая стратегия и запущена служба {} с автозапуском Windows. Продолжить?",short(&n)),
 "remove"=>"Остановить Zapret и удалить его службу Windows?".into(),
 "test"=>"Запустить штатные HTTP и Ping тесты всех стратегий? Не запускай другие копии Zapret.".into(),
 "dpi"=>"Запустить штатный DPI-тест? На время проверки изменится IPSet. Не запускай другие копии Zapret.".into(),
 "apply"=>"Применить обновление Zapret? Текущая папка сохранится рядом как резервная копия.".into(),
 "self"=>"Заменить EXE приложения файлом из релиза nikitabzh/ZapretApp после сверки SHA-256?".into(),
 "rollback"=>"Вернуться к предыдущей копии Zapret? Текущая папка также сохранится.".into(),
 _=>String::new()};
        if !question.is_empty() && !self.ask(&question) {
            return;
        }
        self.busy = id.clone();
        self.progress.clear();
        if id == "check" {
            self.check = Instant::now()
        }
        let u = self.updates[usize::from(id == "self")].clone();
        thread::spawn(move || {
            let msg = match id.as_str() {
                "check" | "checkapp" => {
                    Msg::Version(id == "checkapp", update::check(&p, id == "checkapp"))
                }
                "ping" => Msg::Network(ping()),
                _ => {
                    let res = match id.as_str() {
                        "apply" => update::apply(&p, &u),
                        "self" => update::install_app(&u),
                        "rollback" => update::rollback(&p),
                        _ => control(&p, &id, &n),
                    };
                    Msg::Job(id, res)
                }
            };
            let _ = tx.send(msg);
        });
    }
    fn events(&mut self, c: &Context) {
        if let Some(id) = c.data_mut(|d| d.remove_temp::<String>("tray".into())) {
            self.hidden = false;
            c.send_viewport_cmd(ViewportCommand::Visible(true));
            c.send_viewport_cmd(ViewportCommand::Focus);
            match id.as_str() {
                "show" => (),
                "updates" => {
                    self.page = 3;
                    self.action("check")
                }
                "settings" => self.page = 6,
                "exit" => self.close(c, true),
                _ if id.starts_with("use:") && self.busy.is_empty() => {
                    self.choose(id[4..].into());
                    self.action("restart")
                }
                _ => self.action(&id),
            }
        }
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Status(root, s) => {
                    self.polling = false;
                    if root != self.cfg.root {
                        continue;
                    }
                    if self.busy.is_empty() {
                        let changed = self.state.running() != s.running();
                        self.state = s;
                        if changed {
                            self.tray_state();
                            self.log(
                                false,
                                if self.state.running() {
                                    "Запущен процесс Zapret"
                                } else {
                                    "Процесс Zapret завершён"
                                }
                                .into(),
                            )
                        }
                    }
                    continue;
                }
                Msg::Network(s) => {
                    self.site = format!("{}    ·    {s}", now());
                    self.log(false, self.site.clone())
                }
                Msg::Version(app, r) => {
                    let i = app as usize;
                    self.updates[i] = r.unwrap_or_else(|e| Update {
                        note: format!("Ошибка · {e:#}"),
                        ..Default::default()
                    });
                    let u = &self.updates[i];
                    let msg = if u.ready {
                        format!(
                            "Доступно обновление {}",
                            if app {
                                "интерфейса"
                            } else {
                                "Zapret"
                            }
                        )
                    } else {
                        u.note.clone()
                    };
                    self.log(msg.starts_with("Ошибка"), msg)
                }
                Msg::Job(id, r) => {
                    self.state = read(&self.cfg.root);
                    if r.is_ok() && matches!(id.as_str(), "start" | "restart" | "install") {
                        let n = self.cfg.selected.clone();
                        self.cfg.active = Some((n.clone(), self.state.pid, self.state.started));
                        self.cfg.history.retain(|v| v != &n);
                        self.cfg.history.insert(0, n.clone());
                        self.cfg.history.truncate(10);
                        self.save();
                        self.site = "Проверь доступность после запуска".into();
                    }
                    if matches!(id.as_str(), "apply" | "rollback" | "self") {
                        self.updates = Default::default()
                    }
                    self.reload();
                    self.tray_state();
                    match r {
                        Ok(s) => self.log(
                            false,
                            if matches!(id.as_str(), "start" | "restart" | "install") {
                                format!("{s} · {}", self.cfg.selected)
                            } else {
                                s
                            },
                        ),
                        Err(e) => self.log(true, format!("{e:#}")),
                    }
                }
            }
            self.busy.clear();
        }
        if self.last.elapsed().as_secs() >= 3
            && !self.polling
            && self.busy.is_empty()
            && !self.preview
        {
            self.last = Instant::now();
            self.polling = true;
            if self.cfg.theme == 0 {
                self.sys_light = light();
            }
            let tx = self.tx.clone();
            let p = self.cfg.root.clone();
            thread::spawn(move || {
                let _ = tx.send(Msg::Status(p.clone(), read(&p)));
            });
        }
        if matches!(self.busy.as_str(), "test" | "dpi") {
            self.progress = txt(home().join(format!("job-{}/progress", std::process::id())))
        }
        if !self.preview
            && self.cfg.auto
            && self.check.elapsed().as_secs() >= 1800
            && self.busy.is_empty()
            && valid(&self.cfg.root)
        {
            self.action("check")
        }
    }
    fn close(&mut self, c: &Context, force: bool) {
        if !force && !self.cfg.quit && self.tray.is_some() {
            self.hidden = true;
            c.send_viewport_cmd(ViewportCommand::Visible(false))
        } else if self.busy.is_empty() {
            self.exit = true;
            c.send_viewport_cmd(ViewportCommand::Close)
        } else {
            self.log(true, "Дождись завершения текущей операции".into())
        }
    }
}
