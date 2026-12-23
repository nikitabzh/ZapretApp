use super::*;
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn bold(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(FontId::new(size, FontFamily::Name("bold".into())))
}

fn btn(ui: &mut Ui, s: &str) -> bool {
    ui.add(Button::new(s).min_size(vec2(0., 33.)).corner_radius(8))
        .clicked()
}
fn primary(ui: &mut Ui, s: &str, a: Color32) -> bool {
    let fg = if a.r() as i32 + a.g() as i32 + a.b() as i32 > 410 {
        rgb(0x0b2026)
    } else {
        Color32::WHITE
    };
    ui.add(
        Button::new(bold(s, 15.).color(fg))
            .fill(a)
            .stroke(Stroke::NONE)
            .min_size(vec2(138., 40.))
            .corner_radius(10),
    )
    .clicked()
}
impl App {
    fn style(&mut self, c: &Context) {
        let light = self.cfg.theme == 2 || (self.cfg.theme == 0 && self.sys_light);
        let palette = if light {
            [
                0xf2f5f9, 0xffffff, 0x59687c, 0x172339, 0xdbe2eb, 0xe9eff5, 0x00785e, 0x225cbc,
                0x7044bd, 0x9d4c09,
            ]
        } else {
            [
                0x0d111a, 0x161d2a, 0x9daec4, 0xf1f5fc, 0x283345, 0x222e41, 0x82e6c1, 0x89bfff,
                0xc3a3ff, 0xffbb83,
            ]
        };
        let [bg, card, muted, fg, line, button, ..] = palette.map(rgb);
        self.accent = rgb(palette[6 + self.cfg.accent]);
        self.bg = bg;
        self.card = card;
        self.muted = muted;
        self.fg = fg;
        self.line = line;
        let mut v = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.override_text_color = Some(fg);
        v.panel_fill = bg;
        v.window_fill = card;
        v.extreme_bg_color = line;
        v.faint_bg_color = button;
        v.selection.bg_fill = self.accent.gamma_multiply(0.28);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, line);
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.weak_bg_fill = button;
        v.widgets.inactive.bg_fill = button;
        v.widgets.hovered.bg_stroke = Stroke::new(1_f32, self.accent);
        v.widgets.hovered.weak_bg_fill = button;
        v.widgets.hovered.bg_fill = button;
        c.set_visuals(v);
        c.style_mut(|s| {
            s.spacing.button_padding = vec2(13., 6.);
            s.spacing.item_spacing = vec2(9., 9.);
            s.spacing.interact_size.y = 29.;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(15.));
        });
    }
    fn panel(&self) -> Frame {
        Frame::new()
            .fill(self.card)
            .inner_margin(20)
            .stroke(Stroke::new(1_f32, self.line))
            .corner_radius(16)
    }
    fn label(&self, ui: &mut Ui, t: impl Into<String>) {
        ui.label(RichText::new(t).size(14.).color(self.muted));
    }
    fn title(&self, ui: &mut Ui, t: impl Into<String>) {
        ui.label(bold(t, 19.));
    }
    fn shell(&mut self, c: &Context) {
        SidePanel::left("nav")
            .resizable(false)
            .exact_width(206.)
            .frame(
                Frame::new()
                    .fill(self.card)
                    .inner_margin(Margin::symmetric(13, 20)),
            )
            .show(c, |ui| {
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.image((self.logo.id(), vec2(29., 29.)));
                    ui.label(bold("Zapret Desktop", 18.));
                });
                ui.add_space(10.);
                for (i, t) in PAGES.iter().enumerate() {
                    if i == 4 {
                        ui.add_space(5.);
                        ui.separator();
                        ui.add_space(4.)
                    }
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
                    let a = c.animate_bool(Id::new(("nav", i)), i == self.page);
                    if a > 0. || resp.hovered() {
                        ui.painter().rect_filled(
                            r,
                            10.,
                            self.accent.gamma_multiply(if resp.hovered() {
                                0.16
                            } else {
                                0.12 * a
                            }),
                        );
                    }
                    let col = if self.page == i {
                        self.accent
                    } else {
                        self.muted
                    };
                    ui.painter().text(
                        r.left_center() + vec2(15., 0.),
                        Align2::LEFT_CENTER,
                        ICONS[i],
                        FontId::new(17., FontFamily::Name("icons".into())),
                        col,
                    );
                    ui.painter().text(
                        r.left_center() + vec2(45., 0.),
                        Align2::LEFT_CENTER,
                        *t,
                        FontId::new(16., FontFamily::Name("bold".into())),
                        if i == self.page { col } else { self.fg },
                    );
                    if i == 3 && self.updates.iter().any(|u| u.ready) {
                        ui.painter().circle_filled(
                            r.right_center() - vec2(13., 0.),
                            4.,
                            self.accent,
                        );
                    }
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.page = i
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    self.label(ui, format!("Интерфейс  {}", env!("CARGO_PKG_VERSION")));
                    ui.label(bold(format!("Zapret  {}", self.version), 15.));
                    ui.separator();
                });
            });
        TopBottomPanel::bottom("footer")
            .exact_height(40.)
            .frame(
                Frame::new()
                    .fill(self.bg)
                    .inner_margin(Margin::symmetric(25, 3)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    if !self.busy.is_empty() {
                        ui.spinner();
                        ui.label(match self.busy.as_str() {
                            "test" | "dpi" => "Проверка стратегий",
                            "check" | "checkapp" => "Проверка обновлений",
                            "ping" => "Проверка соединения",
                            "apply" | "self" => "Установка обновления",
                            _ => "Выполняется команда",
                        });
                    } else {
                        let col = if self.error {
                            rgb(0xf07870)
                        } else {
                            self.muted
                        };
                        ui.add(
                            Label::new(RichText::new(&self.notice).size(14.).color(col)).truncate(),
                        )
                        .on_hover_text(&self.notice);
                    }
                });
            });
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(self.bg)
                    .inner_margin(Margin::symmetric(27, 18)),
            )
            .show(c, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold(PAGES[self.page], 29.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(self.busy.is_empty(), Button::new("Обновить данные"))
                            .clicked()
                        {
                            self.state = read(&self.cfg.root);
                            self.reload();
                            self.tray_state();
                            self.log(false, "Данные обновлены".into())
                        }
                    });
                });
                ui.add_space(7.);
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add_enabled_ui(
                            self.busy.is_empty() || matches!(self.page, 2 | 5),
                            |ui| match self.page {
                                0 => self.home_page(ui),
                                1 => self.list(ui, false),
                                2 => self.tests(ui),
                                3 => self.update_page(ui),
                                4 => self.diag(ui),
                                5 => self.journal(ui),
                                _ => self.settings(ui),
                            },
                        );
                    });
            });
    }
    fn home_page(&mut self, ui: &mut Ui) {
        let on = self.state.running();
        let blocked = self.state.blocked();
        let a = self.accent;
        self.panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(79., 79.), Sense::hover());
                let p = ui.painter();
                let col = if on { a } else { self.muted };
                p.circle_filled(r.center(), 38., col.gamma_multiply(0.10));
                p.circle_stroke(
                    r.center(),
                    31.,
                    Stroke::new(1.5_f32, col.gamma_multiply(0.6)),
                );
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "\u{e7e8}",
                    FontId::new(26., FontFamily::Name("icons".into())),
                    col,
                );
                ui.add_space(9.);
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 177.);
                    ui.label(bold(
                        if blocked {
                            "Нужна проверка"
                        } else if on {
                            "Zapret работает"
                        } else {
                            "Zapret остановлен"
                        },
                        25.,
                    ));
                    let elapsed =
                        (Local::now().timestamp() as u64).saturating_sub(self.state.started);
                    self.label(
                        ui,
                        if self.state.foreign {
                            "Другая копия или недоступный путь".into()
                        } else if blocked {
                            self.state.warning.clone()
                        } else if on {
                            format!(
                                "{}  ·  {}",
                                if self.state.svc_running {
                                    "Служба Windows"
                                } else {
                                    "Запущен вручную"
                                },
                                if self.state.started == 0 {
                                    "—".into()
                                } else {
                                    format!(
                                        "{:02}:{:02}:{:02}",
                                        elapsed / 3600,
                                        elapsed / 60 % 60,
                                        elapsed % 60
                                    )
                                }
                            )
                        } else {
                            "Выбери стратегию и нажми «Запустить»".into()
                        },
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(!blocked && (on || !self.cfg.selected.is_empty()), |ui| {
                        if primary(
                            ui,
                            if on {
                                "Остановить"
                            } else {
                                "Запустить"
                            },
                            if on { rgb(0xff9b92) } else { a },
                        ) {
                            self.action(if on { "stop" } else { "start" })
                        }
                    });
                });
            });
            ui.add_space(6.);
            ui.separator();
            ui.add_space(4.);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 165.);
                    self.label(
                        ui,
                        if on {
                            "Активная стратегия"
                        } else {
                            "Выбранная стратегия"
                        },
                    );
                    let n = if on {
                        self.active()
                    } else {
                        self.cfg.selected.clone()
                    };
                    ui.label(bold(
                        if n.is_empty() {
                            "Не определена"
                        } else {
                            short(&n)
                        },
                        20.,
                    ));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "Выбрать другую") {
                        self.page = 1
                    }
                });
            });
        });
        ui.add_space(4.);
        ui.columns(2, |cols| {
            self.panel().show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                self.label(ui, "Служба Windows");
                self.title(
                    ui,
                    if self.state.svc_running {
                        "Работает"
                    } else if self.state.installed {
                        "Остановлена"
                    } else {
                        "Не установлена"
                    },
                );
                self.label(
                    ui,
                    if self.state.auto {
                        "Автозапуск включён"
                    } else {
                        "Автозапуск выключен"
                    },
                );
                if btn(ui, "Управление службой") {
                    self.page = 6
                }
            });
            self.panel().show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                self.label(ui, "Лучшая по отчёту");
                let r = self.reports.first();
                self.title(
                    ui,
                    r.map(|r| short(&r.best))
                        .filter(|n| !n.is_empty())
                        .unwrap_or("Нет результата"),
                );
                self.label(ui, r.map(|r| r.date.as_str()).unwrap_or("Нет проверок"));
                if btn(ui, "Все результаты") {
                    self.page = 2
                }
            });
        });
        ui.add_space(4.);
        self.panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                self.title(ui, "Discord и YouTube");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "Проверить HTTP") {
                        self.action("ping")
                    }
                });
            });
            self.label(ui, &self.site);
        });
    }
    fn list(&mut self, ui: &mut Ui, results: bool) {
        let a = self.accent;
        let report = self.reports.get(if results { self.report } else { 0 });
        let dpi = report.is_some_and(|r| r.dpi);
        let mut rows = self.files.clone();
        if results {
            rows = report
                .map(|r| r.rows.keys().cloned().collect())
                .unwrap_or_default();
            rows.sort_by_key(|n| self.files.iter().position(|v| v == n).unwrap_or(usize::MAX));
        }
        let score = |n: &String| report.and_then(|r| r.rows.get(n));
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [185., 32.],
                TextEdit::singleline(&mut self.search).hint_text("Найти стратегию"),
            );
            if !self.search.is_empty() && (btn(ui, "×") || ui.input(|i| i.key_pressed(Key::Escape)))
            {
                self.search.clear()
            }
            ui.toggle_value(&mut self.stars, "★ Избранные");
            let sorts = [
                "По имени",
                if dpi { "Успешные" } else { "HTTP" },
                if dpi { "Блокировки" } else { "Ping" },
                "Недавние",
            ];
            ComboBox::from_id_salt("sort")
                .selected_text(sorts[self.sort])
                .show_ui(ui, |ui| {
                    for (i, t) in sorts.iter().enumerate() {
                        ui.selectable_value(&mut self.sort, i, *t);
                    }
                });
        });
        rows.retain(|n| {
            (!self.stars || self.cfg.stars.contains(n))
                && n.to_lowercase().contains(&self.search.to_lowercase())
        });
        match self.sort {
            1 => rows.sort_by_key(|n| std::cmp::Reverse(score(n).map(|s| s.ok))),
            2 => rows.sort_by_key(|n| {
                std::cmp::Reverse(score(n).map(|s| if dpi { u32::MAX - s.ping } else { s.ping }))
            }),
            3 => rows.sort_by_key(|n| self.cfg.history.iter().position(|v| v == n).unwrap_or(999)),
            _ => rows.sort_by_key(|n| !self.cfg.stars.contains(n)),
        }
        let mut selected = None;
        let mut launch = false;
        let mut star = None;
        let active = self.active();
        let n = &self.cfg.selected;
        let prev = if report.is_some() {
            self.reports
                .iter()
                .skip(if results { self.report + 1 } else { 1 })
                .find(|r| r.dpi == dpi)
        } else {
            None
        };
        self.label(
            ui,
            format!(
                "{} стратегий   ·   {}{}",
                rows.len(),
                report.map(|r| r.date.as_str()).unwrap_or("Нет отчёта"),
                prev.map(|r| format!("   ·   Δ к {}", r.date))
                    .unwrap_or_default()
            ),
        );
        if !results {
            ui.horizontal_wrapped(|ui| {
                let on = self.state.running();
                if ui
                    .add_enabled(
                        !self.state.blocked() && self.files.contains(n),
                        Button::new(
                            bold(
                                if on {
                                    "Переключить"
                                } else {
                                    "Запустить"
                                },
                                15.,
                            )
                            .color(
                                if self.cfg.theme == 2 || self.cfg.theme == 0 && self.sys_light {
                                    Color32::WHITE
                                } else {
                                    rgb(0x102029)
                                },
                            ),
                        )
                        .fill(a),
                    )
                    .clicked()
                {
                    launch = true
                }
                ui.label(bold(short(n), 15.));
                if on {
                    self.label(ui, "Текущий процесс будет остановлен")
                }
            });
        }
        if rows.is_empty() {
            self.label(
                ui,
                "Нет совпадений. Проверь фильтры или открой исходный отчёт.",
            );
            return;
        }
        let width = ui.available_width();
        let heading = if dpi {
            ["OK", "Сбои", "Н/Д", "Блок.", "", "Δ OK"]
        } else {
            ["HTTP", "Сбои", "Н/Д", "Ping", "Сбои", "Δ OK"]
        };
        let name_w = width - 367.;
        ui.horizontal(|ui| {
            ui.add_sized([name_w + 40., 24.], Label::new("Стратегия"));
            for t in heading {
                ui.add_sized(
                    [43., 24.],
                    Label::new(RichText::new(t).size(13.).color(self.muted)),
                );
            }
        });
        let height = (ui.clip_rect().bottom() - ui.cursor().min.y - 6.).max(142.);
        ScrollArea::vertical()
            .id_salt("table")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for file in &rows {
                    let chosen = file == n;
                    let best = report.is_some_and(|r| &r.best == file);
                    let fill = if chosen {
                        a.gamma_multiply(0.13)
                    } else {
                        self.card
                    };
                    Frame::new()
                        .fill(fill)
                        .corner_radius(8)
                        .inner_margin(3)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let pinned = self.cfg.stars.contains(file);
                                if ui
                                    .add_sized(
                                        [25., 29.],
                                        Button::new(
                                            RichText::new(if pinned { "★" } else { "☆" })
                                                .size(18.)
                                                .color(if pinned {
                                                    rgb(0xe9ad43)
                                                } else {
                                                    self.muted
                                                }),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    star = Some(file.clone())
                                }
                                let mut label = short(file).to_owned();
                                if file == &active || file.trim_end_matches(".bat") == active {
                                    label.push_str("  • активна")
                                }
                                if self.state.auto
                                    && file.trim_end_matches(".bat") == self.state.service
                                {
                                    label.push_str("  • авто")
                                }
                                if best {
                                    label.push_str("  • лучшая")
                                }
                                let response = ui
                                    .add_sized(
                                        [name_w, 30.],
                                        Label::new(bold(label, 15.).color(if chosen || best {
                                            a
                                        } else {
                                            self.fg
                                        }))
                                        .truncate()
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text(file)
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if response.clicked()
                                    && self.busy.is_empty()
                                    && self.files.contains(file)
                                {
                                    selected = Some(file.clone())
                                }
                                if let Some(s) = score(file) {
                                    let diff = prev
                                        .and_then(|p| p.rows.get(file))
                                        .map(|t| format!("{:+}", s.ok as i32 - t.ok as i32))
                                        .unwrap_or_else(|| "—".into());
                                    for (i, v) in [
                                        s.ok.to_string(),
                                        s.err.to_string(),
                                        s.skip.to_string(),
                                        s.ping.to_string(),
                                        if dpi { "".into() } else { s.fail.to_string() },
                                        diff,
                                    ]
                                    .iter()
                                    .enumerate()
                                    {
                                        let col = if i == 0 || i == 3 && !dpi {
                                            a
                                        } else if (i == 1 || i == 4 || dpi && i == 3) && v != "0" {
                                            rgb(0xe4826e)
                                        } else {
                                            self.muted
                                        };
                                        ui.add_sized(
                                            [43., 29.],
                                            Label::new(RichText::new(v).color(col)),
                                        );
                                    }
                                }
                            });
                        });
                }
            });
        if let Some(f) = star {
            if self.cfg.stars.contains(&f) {
                self.cfg.stars.retain(|v| v != &f)
            } else {
                self.cfg.stars.push(f)
            }
            self.save()
        }
        if let Some(f) = selected {
            self.choose(f)
        }
        if launch {
            self.action(if self.state.running() {
                "restart"
            } else {
                "start"
            })
        }
    }

    fn tests(&mut self, ui: &mut Ui) {
        self.panel().show(ui,|ui|{
 ui.set_width(ui.available_width());
 if matches!(self.busy.as_str(),"test"|"dpi"){
 self.title(ui,format!("Проверка  {}",self.progress));
 let parts=self.progress.split_whitespace().next().unwrap_or("").split('/').filter_map(|s|s.parse::<f32>().ok()).collect::<Vec<_>>();
 if parts.len()==2{ui.add(ProgressBar::new((parts[0]-1.)/parts[1]).animate(true).fill(self.accent));}
 let f=home().join(format!("job-{}/cancel",std::process::id()));
 if f.exists(){self.label(ui,"Отмена после текущей стратегии")}else if btn(ui,"Отменить после этой стратегии"){if let Err(e)=fs::write(f,"1"){self.log(true,e.to_string())}}
 }else{
 ui.horizontal_wrapped(|ui|{
 let idle=self.busy.is_empty()&&!self.state.running()&&!self.state.installed&&!self.state.blocked();
 ui.add_enabled_ui(idle,|ui|{if primary(ui,"HTTP и Ping",self.accent){self.action("test")}if btn(ui,"DPI"){self.action("dpi")}});
 if self.state.installed{if btn(ui,"Перейти к службе"){self.page=6}}else if self.state.running(){self.label(ui,"Сначала останови Zapret")}
 if btn(ui,"Папка отчётов"){open(&self.cfg.root.join("utils/test results"))}
 });
 if self.state.installed{self.label(ui,"Штатный тест требует удаления службы. После проверки её можно установить заново.")}
 }
 });
        if self.reports.is_empty() {
            self.label(ui, "Отчётов пока нет");
            return;
        }
        let mut apply = None;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("report")
                .selected_text(&self.reports[self.report].date)
                .show_ui(ui, |ui| {
                    for (i, r) in self.reports.iter().enumerate() {
                        ui.selectable_value(&mut self.report, i, &r.date);
                    }
                });
            let r = &self.reports[self.report];
            if btn(ui, "Оригинал") {
                open(&r.path)
            }
            if !r.best.is_empty()
                && self.files.contains(&r.best)
                && ui
                    .add_enabled(
                        self.busy.is_empty(),
                        Button::new(format!("Выбрать лучшую · {}", short(&r.best))),
                    )
                    .clicked()
            {
                apply = Some(r.best.clone())
            }
        });
        if let Some(n) = apply {
            self.choose(n);
            self.page = 0
        }
        let r = &self.reports[self.report];
        let n = &self.cfg.selected;
        let items: Vec<_> = self
            .reports
            .iter()
            .skip(self.report)
            .filter(|v| v.dpi == r.dpi)
            .filter_map(|v| v.rows.get(n).map(|s| (&v.date, s.ok)))
            .take(12)
            .collect();
        if !items.is_empty() {
            self.label(
                ui,
                format!(
                    "{}  ·  успешные проверки по датам  ·  справа выбранный отчёт",
                    short(n)
                ),
            );
            let max = items.iter().map(|(_, n)| *n).max().unwrap_or(1).max(1);
            ui.horizontal(|ui| {
                for (date, v) in items.iter().rev() {
                    let (r, response) = ui.allocate_exact_size(vec2(38., 52.), Sense::hover());
                    let h = (*v as f32 / max as f32 * 30.).max(2.);
                    ui.painter().rect_filled(
                        Rect::from_min_max(pos2(r.left(), r.bottom() - h), r.max),
                        4.,
                        self.accent.gamma_multiply(0.7),
                    );
                    ui.painter().text(
                        r.center_bottom() - vec2(0., h + 2.),
                        Align2::CENTER_BOTTOM,
                        v,
                        FontId::proportional(13.),
                        self.fg,
                    );
                    response.on_hover_text(date.as_str());
                }
            });
        }
        self.list(ui, true)
    }
    fn update_page(&mut self, ui: &mut Ui) {
        for i in 0..2 {
            self.panel().show(ui,|ui|{ui.set_width(ui.available_width());
 self.title(ui,if i==0{format!("Zapret {}   ·   Flowseal",self.version)}else{format!("Zapret Desktop {}   ·   nikitabzh",env!("CARGO_PKG_VERSION"))});
 let u=&self.updates[i];let ready=u.ready;
 self.label(ui,if u.note.is_empty(){"Проверка ещё не выполнялась"}else{&u.note});
 ui.horizontal_wrapped(|ui|{
 if btn(ui,"Проверить обновления"){self.action(if i==0{"check"}else{"checkapp"})}
 ui.add_enabled_ui(ready&&(i==1||!self.state.running()),|ui|{if primary(ui,"Установить",self.accent){self.action(if i==0{"apply"}else{"self"})}});
 if i==0&&btn(ui,"Откатить Zapret"){self.action("rollback")}
 });
 if i==0{
 if ui.checkbox(&mut self.cfg.auto,"Проверять Zapret каждые 30 минут").changed(){self.save()}
 self.label(ui,"Установка вручную при остановленном Zapret. Откат меняет текущую папку с последней копией.")
 }
 });
        }
    }
    fn diag(&mut self, ui: &mut Ui) {
        self.panel().show(ui,|ui|{ui.set_width(ui.available_width());self.title(ui,"Компоненты");
 for (name,ok) in [("Папка и исполняемые файлы",valid(&self.cfg.root)),("Стратегии",!self.files.is_empty()),("Скрипт проверки",self.cfg.root.join("utils/test zapret.ps1").exists()),("Список целей",self.cfg.root.join("utils/targets.txt").exists()),("Доступ к процессам и службе",!self.state.blocked()),("curl.exe",sys("curl.exe").exists()),("Репозиторий Git",self.cfg.root.join(".git").exists())]{
 ui.horizontal(|ui|{ui.colored_label(if ok{self.accent}else{self.muted},if ok{"●  Есть"}else{"○  Нет"});ui.label(name);});
 }
 self.label(ui,format!("PID  {}   ·   {}",self.state.pid,self.state.warning));
 if self.state.foreign{self.label(ui,"Обнаружена служба или процесс из другой папки либо недоступен путь.")}
 ui.horizontal_wrapped(|ui|{if btn(ui,"Проверить HTTP"){self.action("ping")}if btn(ui,"Штатное меню Zapret"){self.action("menu")}});
 self.label(ui,&self.site);self.label(ui,"Коды HTTP показывают ответ главной страницы. Голос и воспроизведение видео проверяются отдельно.");
 });
    }
    fn journal(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .desired_width(170.)
                    .hint_text("Фильтр событий"),
            );
            ui.checkbox(&mut self.errors, "Ошибки");
            if btn(ui, "Экспорт") {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name("zapret.log")
                    .save_file()
                {
                    if let Err(e) = fs::copy(home().join("events.log"), p) {
                        self.log(true, e.to_string())
                    }
                }
            }
            if btn(ui, "Открыть папку") {
                open(&home())
            }
        });
        self.label(
            ui,
            "Последние 500 событий. Нажми на строку, чтобы скопировать.",
        );
        for row in &self.logs {
            let err = row.contains(" ERR ");
            if self.errors && !err || !row.to_lowercase().contains(&self.query.to_lowercase()) {
                continue;
            }
            if ui
                .add(
                    Label::new(RichText::new(row).color(if err { rgb(0xf38578) } else { self.fg }))
                        .sense(Sense::click())
                        .wrap(),
                )
                .on_hover_text("Скопировать")
                .clicked()
            {
                ui.ctx().copy_text(row.clone())
            }
            ui.separator();
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        self.panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.title(ui, "Оформление");
            ui.horizontal_wrapped(|ui| {
                for (i, t) in ["Системная", "Тёмная", "Светлая"].iter().enumerate()
                {
                    if ui.selectable_value(&mut self.cfg.theme, i, *t).changed() {
                        self.save()
                    }
                }
                ui.add_space(12.);
                for (i, col) in [0x55c6a7, 0x679ff0, 0xad83ef, 0xe89c54].iter().enumerate() {
                    let (r, res) = ui.allocate_exact_size(vec2(26., 26.), Sense::click());
                    ui.painter().circle_filled(r.center(), 9., rgb(*col));
                    if i == self.cfg.accent {
                        ui.painter()
                            .circle_stroke(r.center(), 12., Stroke::new(1_f32, self.fg));
                    }
                    if res.clicked() {
                        self.cfg.accent = i;
                        self.save()
                    }
                }
            });
            if ui
                .checkbox(
                    &mut self.cfg.quit,
                    "Закрывать интерфейс крестиком без сворачивания в трей",
                )
                .changed()
            {
                self.save()
            }
            if ui
                .checkbox(&mut self.cfg.silent, "Отключить уведомления Windows")
                .changed()
            {
                self.save()
            }
            let changed = ui
                .checkbox(&mut self.run, "Открывать интерфейс при входе в Windows")
                .changed();
            if ui
                .checkbox(&mut self.cfg.minimized, "При входе запускать в трее")
                .changed()
                || changed
            {
                if let Err(e) = set_run(self.run, self.cfg.minimized) {
                    self.run = autorun();
                    self.log(true, e.to_string())
                }
                self.save()
            }
        });
        self.panel().show(ui,|ui|{
 ui.set_width(ui.available_width());self.title(ui,"Служба Windows");
 self.label(ui,format!("Установлено  ·  {}      Выбрано  ·  {}",if self.state.service.is_empty(){"—"}else{&self.state.service},short(&self.cfg.selected)));
 ui.add_enabled_ui(!self.state.blocked(),|ui|{
 let mut auto=self.state.auto;
 if self.state.installed&&ui.checkbox(&mut auto,"Автозапуск службы Windows").changed(){self.action(if auto{"auto"}else{"manual"})}
 ui.horizontal_wrapped(|ui|{
 if btn(ui,if self.state.installed{"Применить выбранную к службе"}else{"Установить службу"}){self.action("install")}
 if self.state.installed&&btn(ui,"Удалить службу"){self.action("remove")}
 });});
 self.label(ui,"Ручное переключение не меняет параметры службы. После изменения фильтров заново примени стратегию к службе.");
 });
        self.panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.title(ui, "Фильтры");
            ui.add_enabled_ui(!self.state.running() && !self.state.blocked(), |ui| {
                for (i, (key, options)) in [
                    ("Game Filter", vec!["disabled", "tcp", "udp", "all"]),
                    (
                        "YouTube WS",
                        vec!["disabled", "ws-fake", "ws-disorder", "ws-disorder2"],
                    ),
                    ("IPSet", vec!["Выкл", "Все", "Список"]),
                ]
                .iter()
                .enumerate()
                {
                    ui.horizontal(|ui| {
                        ui.add_sized([120., 30.], Label::new(*key));
                        let mut val = self.filters[i].clone();
                        ComboBox::from_id_salt(("filter", i))
                            .selected_text(&val)
                            .show_ui(ui, |ui| {
                                for opt in options {
                                    ui.selectable_value(&mut val, opt.to_string(), *opt);
                                }
                            });
                        if self.filters[i] != val {
                            match change(&self.cfg.root, i, &val) {
                                Ok(()) => {
                                    self.filters = filters(&self.cfg.root);
                                    self.log(false, format!("{key} · {val}"))
                                }
                                Err(e) => self.log(true, e.to_string()),
                            }
                        }
                    });
                }
            });
            if self.state.running() {
                self.label(ui, "Останови Zapret для изменения фильтров")
            }
            if btn(ui, "Открыть штатное меню") {
                self.action("menu")
            }
        });
        self.panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.title(ui, "Папка Zapret");
            self.label(ui, self.cfg.root.display().to_string());
            ui.horizontal(|ui| {
                if btn(ui, "Выбрать папку…") {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        if valid(&p) {
                            self.cfg.root = p;
                            self.cfg.active = None;
                            self.state = read(&self.cfg.root);
                            self.updates = Default::default();
                            self.reload();
                            self.tray_state();
                            self.save();
                            self.log(false, "Папка подключена".into())
                        } else {
                            self.log(
                                true,
                                "Нужны service.bat, lists и bin\\winws2.exe или winws.exe".into(),
                            )
                        }
                    }
                }
                if btn(ui, "Открыть в Проводнике") {
                    open(&self.cfg.root)
                }
            });
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        self.frame += 1;
        if self.hidden && tray::visible() {
            self.hidden = false;
        }
        if !self.exit && c.input(|i| i.viewport().close_requested()) {
            if !self.busy.is_empty() || (!self.cfg.quit && self.tray.is_some()) {
                c.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            self.close(c, false)
        }
        self.events(c);
        if self.frame == 1 {
            let ctx = c.clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(1));
                if tray::visible() {
                    ctx.request_repaint();
                } else {
                    tray::wake_hidden();
                }
            });
            c.request_repaint();
        }
        if self.frame == 1 && std::env::args().any(|a| a == "--smoke") {
            let ctx = c.clone();
            let has_tray = self.tray.is_some();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(8));
                let _ = fs::write(home().join("smoke.log"), format!("tray={has_tray}"));
                ctx.data_mut(|d| d.insert_temp("tray".into(), "exit".to_string()));
                tray::show();
                ctx.request_repaint();
            });
        }
        if !self.hidden {
            self.style(c);
            self.shell(c);
        }
        if self.frame == 2 && self.start_hidden && self.tray.is_some() {
            self.hidden = true;
            c.send_viewport_cmd(ViewportCommand::Visible(false))
        }
        if self.preview {
            if self.frame % 6 == 4 {
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            if let Some(img) = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let data: Vec<_> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                let _ = image::save_buffer(
                    format!("page-{}.png", self.page),
                    &data,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
                if self.page == 6 {
                    self.exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close)
                } else {
                    self.page += 1
                }
            }
            c.request_repaint()
        }
        if !self.hidden && !self.busy.is_empty() {
            c.request_repaint_after(Duration::from_millis(250));
        }
    }
}
