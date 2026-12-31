use super::*;
use gpui_component::{TitleBar, switch::Switch, tooltip::Tooltip, window_paddings};

fn rule(cx: &App) -> Div {
    div().w_full().h_px().flex_shrink_0().bg(cx.theme().border)
}

fn caption(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub(super) fn identifier(id: &'static str, value: &str) -> Stateful<Div> {
    let original = SharedString::from(value.to_owned());
    let line = if value.contains(['\n', '\r']) {
        value.replace(['\n', '\r'], " ").into()
    } else {
        original.clone()
    };
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .text_ellipsis_middle()
        .child(line)
        .when(!value.is_empty(), |label| {
            label.tooltip(move |window, cx| {
                Tooltip::new(original.clone())
                    .max_w((window.viewport_size().width - px(64.)).min(px(560.)))
                    .whitespace_normal()
                    .build(window, cx)
            })
        })
}

fn toggle(
    id: &'static str,
    label: &'static str,
    checked: bool,
    click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Div {
    h_flex()
        .justify_between()
        .gap_2()
        .child(label)
        .child(Switch::new(id).small().checked(checked).on_click(click))
}

impl Workspace {
    fn document_title(&self, cx: &App) -> Stateful<Div> {
        let title = self
            .table
            .as_ref()
            .map(|table| filename(&table.read(cx).delegate().book.path))
            .unwrap_or_else(|| "条码生成器".into());
        identifier("filename", &title).font_weight(FontWeight::SEMIBOLD)
    }

    fn toolbar(&self, width: f32, show_title: bool, cx: &mut Context<Self>) -> Div {
        let loaded = self.table.is_some();
        let busy = self.progress.is_some();
        let dark = self.prefs.dark;
        let compact = width < 800.;
        let available = width * 15. / f32::from(cx.theme().font_size);
        let button =
            |id: &'static str| Button::new(id).when(available < 240., |button| button.small());
        let tool = |id, glyph: Glyph, label: &'static str| {
            button(id)
                .ghost()
                .icon(Icon::new(glyph))
                .tooltip(label)
                .accessibility_label(label)
        };
        h_flex()
            .w_full()
            .flex_shrink_0()
            .px_3()
            .py_2()
            .gap_1()
            .when(available < 240., |row| row.px(px(4.)).gap(px(2.)))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                tool("open", Glyph::FolderOpen, "打开表格 · Ctrl+O")
                    .disabled(busy)
                    .when(available >= 720., |button| button.label("打开"))
                    .on_click(cx.listener(|this, _, window, cx| this.pick(window, cx))),
            )
            .when(loaded && available >= 510., |row| {
                row.child(
                    tool("undo", Glyph::Undo2, "撤销 · Ctrl+Z")
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.edit(EditAction::Undo, None, window, cx)
                        })),
                )
                .child(
                    tool("redo", Glyph::Redo2, "重做 · Ctrl+Y")
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.edit(EditAction::Redo, None, window, cx)
                        })),
                )
            })
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .justify_center()
                    .gap_2()
                    .when(show_title && available >= 480., |center| {
                        center.child(self.document_title(cx))
                    }),
            )
            .child(
                tool(
                    "theme",
                    if dark { Glyph::Sun } else { Glyph::Moon },
                    if dark { "浅色外观" } else { "深色外观" },
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.prefs.dark = !this.prefs.dark;
                    theme(this.prefs.dark, cx);
                    cx.notify();
                })),
            )
            .when(loaded && compact, |row| {
                row.child(
                    tool(
                        "panel",
                        if self.compact_settings {
                            Glyph::Table2
                        } else {
                            Glyph::Settings2
                        },
                        "切换表格与设置",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compact_settings = !this.compact_settings;
                        cx.notify();
                    })),
                )
            })
            .when(loaded, |row| {
                row.child(
                    tool("png", Glyph::Images, "导出 PNG · Ctrl+Shift+S")
                        .disabled(busy)
                        .when(available >= 580., |button| button.label("PNG"))
                        .on_click(cx.listener(|this, _, window, cx| this.output(true, window, cx))),
                )
                .child(
                    button("save")
                        .primary()
                        .icon(Icon::new(Glyph::FileOutput))
                        .accessibility_label("另存 Excel")
                        .when(available >= 240., |button| {
                            button.label(if available < 480. {
                                "另存"
                            } else {
                                "另存 Excel"
                            })
                        })
                        .tooltip("生成条码并另存为 .xlsx · Ctrl+S")
                        .disabled(busy)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.output(false, window, cx)),
                        ),
                )
            })
    }

    fn welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tint = cx.theme().primary;
        v_flex()
            .size_full()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap_5()
            .px_4()
            .child(
                v_flex()
                    .w(px(218.))
                    .p_4()
                    .gap_2()
                    .rounded_xl()
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(0xe0e6eb))
                    .shadow_md()
                    .child(
                        h_flex()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(0x08786f))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("BARGEN")
                            .child(Icon::new(Glyph::ScanBarcode).small()),
                    )
                    .child(
                        img(self.sample.clone())
                            .w_full()
                            .h(px(70.))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .child(
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_2xl()
                            .child("拖入表格，生成条码"),
                    )
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .text_sm()
                            .child("选择数据列，预览后另存为 Excel 或 PNG"),
                    ),
            )
            .child(
                Button::new("start")
                    .primary()
                    .large()
                    .icon(Icon::new(Glyph::FolderOpen))
                    .label("选择表格")
                    .disabled(self.progress.is_some())
                    .on_click(cx.listener(|this, _, window, cx| this.pick(window, cx))),
            )
            .child(caption(
                "XLSX  ·  XLSM  ·  XLS  ·  XLSB  ·  ODS  ·  CSV",
                cx,
            ))
            .child(
                h_flex()
                    .gap_1()
                    .text_color(tint)
                    .text_xs()
                    .child(Icon::new(Glyph::Check).small())
                    .child("仅在本机处理，不改动源文件"),
            )
    }

    fn spreadsheet(&self, table: &Entity<TableState<Grid>>, cx: &mut Context<Self>) -> Div {
        let grid = table.read(cx).delegate();
        let count = grid.sheet().rows.len();
        let font_size = cx.theme().font_size;
        let row_size = if font_size > px(16.) {
            gpui_component::Size::Size(font_size * 1.5 + px(12.))
        } else {
            gpui_component::Size::Large
        };
        let mut tabs = h_flex()
            .id("sheets")
            .min_w_0()
            .flex_1()
            .gap_1()
            .overflow_x_scroll();
        for (index, page) in grid.book.sheets.iter().enumerate() {
            let current = index == grid.index;
            let title = page.name.clone();
            tabs = tabs.child(
                h_flex()
                    .id(("sheet", index))
                    .cursor_pointer()
                    .flex_shrink_0()
                    .max_w(px(176.))
                    .py_1()
                    .px_3()
                    .rounded_md()
                    .when(current, |tab| {
                        tab.bg(cx.theme().primary.opacity(0.12))
                            .text_color(cx.theme().primary)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(|tab| tab.bg(cx.theme().primary.opacity(0.09)))
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                    .child(div().truncate().child(page.name.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if current || this.progress.is_some() {
                            return;
                        }
                        if let Some(table) = &this.table {
                            table.update(cx, |state, cx| {
                                state.delegate_mut().index = index;
                                state.clear_selection(cx);
                                state.refresh(cx);
                                if !state.delegate().sheet().rows.is_empty() {
                                    state.scroll_to_row(0, cx);
                                }
                            });
                            this.selected = this.prefs.settings.start_row.saturating_sub(1).min(
                                table
                                    .read(cx)
                                    .delegate()
                                    .sheet()
                                    .rows
                                    .len()
                                    .saturating_sub(1),
                            );
                            cx.notify();
                        }
                    })),
            );
        }
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .when(count != 0, |body| {
                        body.child(
                            DataTable::new(table)
                                .with_size(row_size)
                                .bordered(false)
                                .stripe(true)
                                .header_row_height(row_size.table_row_height() + px(1.))
                                .accessibility_id("spreadsheet"),
                        )
                    })
                    .when(count == 0, |body| {
                        body.child(
                            v_flex()
                                .size_full()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(Icon::new(Glyph::Sheet))
                                .child("工作表为空"),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(tabs)
                    .child(
                        caption(format!("{} 行 · {} 列", count, grid.sheet().width()), cx)
                            .flex_shrink_0(),
                    ),
            )
    }

    fn field(&self, field: Field, label: &'static str, cx: &App) -> Div {
        let min_width = match field {
            Field::Ink | Field::Paper => 6.5,
            Field::Start | Field::End => 5.5,
            _ => 3.5,
        };
        v_flex()
            .flex_1()
            .min_w(rems(min_width))
            .gap_1()
            .child(caption(label, cx))
            .child(Input::new(&self.fields[field as usize]))
    }

    fn inspector(
        &self,
        table: &Entity<TableState<Grid>>,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let settings = &self.prefs.settings;
        let sheet = table.read(cx).delegate().sheet();
        let error = self
            .invalid
            .clone()
            .or_else(|| settings.validate(sheet, true).err());
        let image = if let Some(message) = error {
            Err(message)
        } else {
            table.update(cx, |table, _| {
                table.delegate_mut().preview(self.selected, window)
            })
        };
        let owner = cx.weak_entity();
        let format = settings.format;
        let qr = format == BarcodeFormat::Qr;
        let checked = settings.style.show_text;
        let preview = v_flex()
            .flex_shrink_0()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("实时预览"))
                    .child(caption(
                        format!(
                            "{}{}",
                            column_letter(settings.data_column as u32),
                            self.selected + 1
                        ),
                        cx,
                    )),
            )
            .child(
                h_flex()
                    .id("preview")
                    .w_full()
                    .min_h(px(115.))
                    .flex_shrink_0()
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
                    .justify_center()
                    .when(image.is_ok(), |panel| {
                        panel
                            .h(px(115.))
                            .overflow_hidden()
                            .bg(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| this.zoom(window, cx)))
                    })
                    .child(match image {
                        Ok(image) => img(image)
                            .size_full()
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        Err(message) => div()
                            .w_full()
                            .whitespace_normal()
                            .text_center()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(message)
                            .into_any_element(),
                    }),
            );
        v_flex()
            .id("inspector")
            .h_full()
            .flex_shrink_0()
            .when(compact, |panel| panel.w_full())
            .when(!compact, |panel| {
                panel
                    .w(px(316.))
                    .border_l_1()
                    .border_color(cx.theme().border)
            })
            .bg(cx.theme().sidebar)
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .gap_4()
                    .flex_shrink_0()
                    .p_4()
                    .child(preview)
                    .child(
                        h_flex()
                            .flex_wrap()
                            .justify_between()
                            .gap_2()
                            .child(div().flex_shrink_0().child("条码类型"))
                            .child(
                                Button::new("format")
                                    .label(format.label())
                                    .icon(Icon::new(Glyph::ChevronDown))
                                    .dropdown_menu(move |mut menu, _, _| {
                                        for option in BarcodeFormat::ALL {
                                            let owner = owner.clone();
                                            menu = menu.item(
                                                PopupMenuItem::new(option.label())
                                                    .checked(option == format)
                                                    .on_click(move |_, window, cx| {
                                                        let _ = owner.update(cx, |this, cx| {
                                                            this.prefs.settings.format = option;
                                                            this.sync_fields(window, cx);
                                                        });
                                                    }),
                                            );
                                        }
                                        menu
                                    }),
                            ),
                    )
                    .child(rule(cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .child(self.field(Field::Data, "数据列", cx))
                            .child(self.field(Field::Output, "输出列", cx)),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .child(self.field(Field::Start, "起始行", cx))
                            .child(self.field(Field::End, "结束行", cx)),
                    )
                    .child(toggle(
                        "headers",
                        "跳过首行表头",
                        settings.start_row > 1,
                        cx.listener(|this, checked: &bool, window, cx| {
                            this.set_field(
                                Field::Start,
                                if *checked { "2" } else { "1" }.into(),
                                window,
                                cx,
                            );
                            this.selected = usize::from(*checked);
                        }),
                    ))
                    .child(rule(cx))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("外观"))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(self.field(Field::Width, "模块宽度", cx))
                            .when(!qr, |row| {
                                row.child(self.field(Field::Height, "条高", cx))
                                    .when(checked, |row| {
                                        row.child(self.field(Field::Font, "字号", cx))
                                    })
                            }),
                    )
                    .when(!qr, |panel| {
                        panel.child(toggle(
                            "text",
                            "显示条码文字",
                            checked,
                            cx.listener(|this, checked: &bool, window, cx| {
                                this.prefs.settings.style.show_text = *checked;
                                this.sync_fields(window, cx);
                            }),
                        ))
                    })
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .child(self.field(Field::Ink, "条码颜色", cx))
                            .child(self.field(Field::Paper, "背景颜色", cx)),
                    )
                    .child(rule(cx))
                    .child(toggle(
                        "after",
                        "完成后打开",
                        self.prefs.open_after,
                        cx.listener(|this, checked: &bool, _, cx| {
                            this.prefs.open_after = *checked;
                            cx.notify();
                        }),
                    ))
                    .child(caption("双击编辑单元格，点击列标题设置用途。", cx)),
            )
    }

    pub(super) fn zoom(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(table) = &self.table else {
            return;
        };
        let result = table.update(cx, |state, _| {
            state.delegate_mut().preview(self.selected, window)
        });
        match result {
            Ok(image) => {
                let title = format!(
                    "{} · 第 {} 行",
                    self.prefs.settings.format.label(),
                    self.selected + 1
                );
                window.open_dialog(cx, move |dialog, _, _| {
                    dialog.title(title.clone()).w(px(660.)).child(
                        div()
                            .w_full()
                            .h(px(230.))
                            .bg(rgb(0xffffff))
                            .p_3()
                            .rounded_lg()
                            .child(
                                img(image.clone())
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                });
            }
            Err(message) => alert(&message, window, cx),
        }
    }

    pub(super) fn results(
        &self,
        result: GenerateResult,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.prefs.open_after && result.success > 0 {
            cx.open_with_system(&result.output_path);
        }
        let result = Arc::new(result);
        window.open_dialog(cx, move |dialog, _, cx| {
            let path = result.output_path.clone();
            let errors = result.clone();
            let count = errors.failed.len();
            dialog
                .title(format!("已生成 {} 个条码", result.success))
                .w(px(520.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(format!("处理 {} 行，失败 {} 行", result.total_rows, count))
                        .when(result.degraded, |body| {
                            body.child("已按数据重建当前工作表，原文件的复杂格式未保留。")
                        })
                        .when(count != 0, |body| {
                            body.child(
                                uniform_list("failures", count, move |range, _, cx| {
                                    range
                                        .map(|index| {
                                            let issue = &errors.failed[index];
                                            v_flex()
                                                .h(px(54.))
                                                .gap_1()
                                                .child(div().truncate().child(format!(
                                                    "第 {} 行 · {}",
                                                    issue.row, issue.value
                                                )))
                                                .child(caption(issue.error.clone(), cx).truncate())
                                        })
                                        .collect()
                                })
                                .h(px(54. * count.min(4) as f32)),
                            )
                        })
                        .child(caption(path.display().to_string(), cx).truncate())
                        .child(
                            Button::new("reveal")
                                .icon(Icon::new(Glyph::Folder))
                                .label("显示文件位置")
                                .on_click(move |_, _, cx| cx.reveal_path(&path)),
                        ),
                )
        });
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = window_paddings(window);
        let width = f32::from(window.viewport_size().width - frame.left - frame.right);
        let client_title_bar = cfg!(target_os = "linux")
            && matches!(window.window_decorations(), Decorations::Client { .. })
            && !window.is_fullscreen();
        let compact = width < 800.;
        let content = if let Some(table) = &self.table {
            h_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .when(!compact || !self.compact_settings, |body| {
                    body.child(self.spreadsheet(table, cx))
                })
                .when(!compact || self.compact_settings, |body| {
                    body.child(self.inspector(table, compact, window, cx))
                })
                .into_any_element()
        } else {
            self.welcome(cx).into_any_element()
        };
        let root = v_flex()
            .id("workspace")
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .capture_key_down(cx.listener(Self::key))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let [path] = paths.paths() {
                    this.load(path.clone(), window, cx);
                } else {
                    alert("每次请拖入一个表格文件", window, cx);
                }
            }))
            .when(client_title_bar, |root| {
                root.child(
                    TitleBar::new().child(
                        h_flex()
                            .min_w_0()
                            .gap_2()
                            .pr_2()
                            .line_height(px(30.))
                            .when(width >= 320., |title| {
                                title.child(Icon::new(Glyph::ScanBarcode).small())
                            })
                            .child(self.document_title(cx)),
                    ),
                )
            })
            .child(self.toolbar(width, !client_title_bar, cx))
            .child(content)
            .when_some(self.progress.as_ref(), |root, progress| {
                root.child(
                    h_flex()
                        .flex_shrink_0()
                        .bg(cx.theme().primary)
                        .text_color(cx.theme().primary_foreground)
                        .justify_between()
                        .px_4()
                        .py_2()
                        .child(progress.message)
                        .when(progress.total != 0, |row| {
                            row.child(format!("{} / {}", progress.current, progress.total))
                        }),
                )
            });
        #[cfg(debug_assertions)]
        let root = root.when_some(self.fixture, |root, chosen| {
            root.child(self.fixture_bar(chosen, cx))
        });
        root
    }
}
