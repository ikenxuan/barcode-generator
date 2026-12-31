mod sheet;
#[cfg(debug_assertions)]
mod stress;
mod view;

use bargen_lib::{
    excel::column_letter,
    export,
    grid::{self, Edits, History},
    model::*,
    readers::{SourceBook, read_source},
};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Root, Sizable, Theme, ThemeMode, WindowExt,
    button::{Button, ButtonVariants},
    dialog::DialogButtonProps,
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenuItem},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit_assets::IconName as Glyph;
use serde::{Deserialize, Serialize};
use sheet::{EditAction, Grid};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

pub fn run() {
    gpui_platform::application()
        .with_assets(gpui_kit_assets::AllAssets)
        .run(|cx| {
            gpui_component::init(cx);
            gpui_component::set_locale("zh-CN");
            #[cfg(target_os = "linux")]
            handle_termination(cx);
            let preferences = Preferences::load();
            theme(preferences.dark, cx);
            let dimensions = size(px(1160.), px(780.));
            #[cfg(debug_assertions)]
            let dimensions = stress::window_size(dimensions);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, dimensions, cx)),
                window_min_size: Some(size(px(320.), px(420.))),
                app_id: Some("io.github.ikenxuan.bargen".into()),
                icon: Some(Arc::new(
                    image::load_from_memory(include_bytes!("../../icons/128x128.png"))
                        .unwrap()
                        .to_rgba8(),
                )),
                ..Default::default()
            };
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.open_window(options, move |window, cx| {
                window.set_window_title("条码生成器");
                let workspace = cx.new(|cx| Workspace::new(preferences, window, cx));
                cx.new(|cx| Root::new(workspace, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

#[cfg(target_os = "linux")]
fn handle_termination(cx: &App) {
    use async_signal::{Signal, Signals};
    use futures_lite::StreamExt;

    match Signals::new([Signal::Term]) {
        Ok(mut signals) => cx
            .spawn(async move |cx| {
                if let Some(Ok(Signal::Term)) = signals.next().await {
                    cx.update(|cx| cx.quit());
                }
            })
            .detach(),
        Err(error) => eprintln!("无法监听 SIGTERM: {error}"),
    }
}

fn theme(dark: bool, cx: &mut App) {
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |theme| {
        theme.primary = rgb(if dark { 0x5eead4 } else { 0x08786f }).into();
        theme.primary_hover = rgb(if dark { 0x99f6e4 } else { 0x06665f }).into();
        theme.primary_active = rgb(if dark { 0x2dd4bf } else { 0x07564f }).into();
        theme.primary_foreground = rgb(if dark { 0x052e2b } else { 0xffffff }).into();
        theme.muted_foreground = rgb(if dark { 0xb0bbc7 } else { 0x526374 }).into();
        theme.radius = px(8.);
        theme.font_size = px(15.);
        #[cfg(target_os = "windows")]
        {
            theme.font_family = "Microsoft YaHei UI".into();
        }
        #[cfg(debug_assertions)]
        stress::scale_text(theme);
    });
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    settings: Settings,
    dark: bool,
    open_after: bool,
    filename: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            dark: false,
            open_after: true,
            filename: "output.xlsx".into(),
        }
    }
}

impl Preferences {
    fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|root| root.join("bargen").join("preferences.json"))
    }

    fn load() -> Self {
        #[cfg(debug_assertions)]
        if stress::active() {
            return Self::default();
        }
        let mut prefs: Self = Self::path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        if !(1..=16384).contains(&prefs.settings.data_column)
            || !(1..=16384).contains(&prefs.settings.output_column)
            || prefs.settings.style.validate().is_err()
        {
            prefs.settings = Settings::default();
        }
        prefs
    }

    fn save(&self) {
        #[cfg(debug_assertions)]
        if stress::active() {
            return;
        }
        if let Some(path) = Self::path()
            && let Ok(data) = serde_json::to_vec_pretty(self)
        {
            let _ = fs::create_dir_all(path.parent().unwrap());
            let _ = fs::write(path, data);
        }
    }
}

#[derive(Clone, Copy)]
enum Field {
    Data,
    Output,
    Start,
    End,
    Width,
    Height,
    Font,
    Ink,
    Paper,
}

struct Workspace {
    prefs: Preferences,
    fields: Vec<Entity<InputState>>,
    table: Option<Entity<TableState<Grid>>>,
    progress: Option<Progress>,
    invalid: Option<String>,
    selected: usize,
    compact_settings: bool,
    sample: Arc<RenderImage>,
    #[cfg(debug_assertions)]
    fixture: Option<usize>,
}

impl Workspace {
    fn new(prefs: Preferences, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = &prefs.settings;
        let fields = [
            (column_letter(settings.data_column as u32), "A"),
            (column_letter(settings.output_column as u32), "B"),
            (settings.start_row.to_string(), "1"),
            (
                settings
                    .end_row
                    .map(|end| end.to_string())
                    .unwrap_or_default(),
                "末行",
            ),
            (settings.style.xdim.to_string(), "1–6"),
            (settings.style.height.to_string(), "30–200"),
            (settings.style.font_size.to_string(), "8–40"),
            (settings.style.foreground.clone(), "#000000"),
            (settings.style.background.clone(), "#FFFFFF"),
        ]
        .into_iter()
        .map(|(value, placeholder)| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
            });
            cx.subscribe_in(&input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.sync_fields(window, cx);
                }
            })
            .detach();
            input
        })
        .collect();
        cx.on_release(|this, _| this.prefs.save()).detach();
        let mut this = Self {
            prefs,
            fields,
            table: None,
            progress: None,
            invalid: None,
            selected: 0,
            compact_settings: false,
            sample: sheet::render_barcode("6901286202608", &Settings::default()).unwrap(),
            #[cfg(debug_assertions)]
            fixture: None,
        };
        #[cfg(debug_assertions)]
        if stress::active() {
            this.choose_fixture(stress::last(), window, cx);
            return this;
        }
        if let Some(path) = std::env::args_os()
            .nth(1)
            .filter(|path| !path.to_string_lossy().starts_with('-'))
        {
            this.load(path.into(), window, cx);
        }
        this
    }

    fn set_field(
        &mut self,
        field: Field,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fields[field as usize].update(cx, |state, cx| state.set_value(text, window, cx));
        self.sync_fields(window, cx);
    }

    fn parse_fields(&self, cx: &App) -> Result<Settings, String> {
        use Field::*;
        let field = |which: Field| {
            self.fields[which as usize]
                .read(cx)
                .value()
                .trim()
                .to_owned()
        };
        let mut settings = self.prefs.settings.clone();
        settings.data_column = grid::column_index(&field(Data)).ok_or("数据列请输入 A–XFD")?;
        settings.output_column = grid::column_index(&field(Output)).ok_or("输出列请输入 A–XFD")?;
        settings.start_row = field(Start).parse().map_err(|_| "请输入起始行号")?;
        settings.end_row = if field(End).is_empty() {
            None
        } else {
            Some(field(End).parse().map_err(|_| "请输入结束行号")?)
        };
        if settings.format != BarcodeFormat::Qr {
            settings.style.height = field(Height).parse().map_err(|_| "条高应为 30–200")?;
            if settings.style.show_text {
                settings.style.font_size = field(Font).parse().map_err(|_| "字号应为 8–40")?;
            }
        }
        settings.style.xdim = field(Width).parse().map_err(|_| "模块宽度应为 1–6")?;
        settings.style.foreground = field(Ink);
        settings.style.background = field(Paper);
        settings.style.validate()?;
        Ok(settings)
    }

    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.parse_fields(cx) {
            Ok(settings) => {
                self.invalid = None;
                if let Some(table) = &self.table {
                    table.update(cx, |state, cx| {
                        let grid = state.delegate_mut();
                        let changed = grid.settings.output_column != settings.output_column;
                        grid.configure(&settings, window);
                        if changed {
                            state.refresh(cx);
                        } else {
                            cx.notify();
                        }
                    });
                }
                self.prefs.settings = settings;
            }
            Err(message) => self.invalid = Some(message),
        }
        cx.notify();
    }

    fn present(&mut self, book: SourceBook, window: &mut Window, cx: &mut Context<Self>) {
        self.progress = None;
        self.compact_settings = false;
        self.selected = self
            .prefs
            .settings
            .start_row
            .saturating_sub(1)
            .min(book.sheets[0].rows.len().saturating_sub(1));
        let name = filename(&book.path);
        window.set_window_title(&format!("{name} — 条码生成器"));
        let grid = Grid::new(cx.weak_entity(), book, self.prefs.settings.clone());
        let table = cx.new(|cx| {
            TableState::new(grid, window, cx)
                .cell_selectable(true)
                .col_resizable(true)
                .col_movable(false)
                .sortable(false)
                .col_selectable(false)
        });
        cx.subscribe_in(&table, window, |this, table, event, window, cx| {
            match *event {
                TableEvent::SelectCell(row, _) => this.selected = row,
                TableEvent::DoubleClickedCell(row, column) => {
                    this.selected = row;
                    let grid = table.read(cx).delegate();
                    if grid.column_number(column) == grid.settings.output_column
                        && grid.settings.includes(row)
                    {
                        this.zoom(window, cx);
                    } else {
                        this.edit(EditAction::Edit, Some((row, column)), window, cx);
                    }
                }
                _ => return,
            }
            cx.notify();
        })
        .detach();
        if let Some(previous) = self.table.replace(table.clone()) {
            previous.update(cx, |state, _| state.delegate_mut().clear_cache(window));
        }
        window.focus(&table.focus_handle(cx), cx);
        cx.notify();
    }

    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.progress.is_some() {
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("打开表格".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let paths = paths.await;
            let _ = this.update_in(cx, |this, window, cx| match paths {
                Ok(Ok(Some(mut paths))) => {
                    if let Some(path) = paths.pop() {
                        this.load(path, window, cx);
                    }
                }
                Ok(Err(err)) => alert(&err.to_string(), window, cx),
                _ => (),
            });
        })
        .detach();
    }

    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.progress.is_some() {
            return;
        }
        if self.table.as_ref().is_some_and(|table| {
            table
                .read(cx)
                .delegate()
                .histories
                .iter()
                .any(|history| !history.edits.is_empty())
        }) {
            let owner = cx.weak_entity();
            window.open_alert_dialog(cx, move |dialog, _, _| {
                let owner = owner.clone();
                let path = path.clone();
                dialog
                    .title("打开其他文件？")
                    .child("当前工作簿有编辑记录。继续打开将丢弃这些更改，源文件不会改变。")
                    .button_props(buttons("继续打开"))
                    .ok_variant(gpui_component::button::ButtonVariant::Danger)
                    .on_ok(move |_, window, cx| {
                        let _ = owner.update(cx, |this, cx| this.read(path.clone(), window, cx));
                        true
                    })
            });
        } else {
            self.read(path, window, cx);
        }
    }

    fn read(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.progress = Some(Progress {
            message: "正在读取工作簿",
            current: 0,
            total: 0,
        });
        cx.notify();
        let task = cx.background_spawn(async move {
            read_source(path.to_str().ok_or("文件路径不是 Unicode")?)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(book) => this.present(book, window, cx),
                Err(message) => {
                    this.progress = None;
                    alert(&message, window, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn output(&mut self, png: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(table) = &self.table else { return };
        if self.progress.is_some() {
            return;
        }
        let grid = table.read(cx).delegate();
        if let Some(message) = self
            .invalid
            .clone()
            .or_else(|| self.prefs.settings.validate(grid.sheet(), !png).err())
        {
            alert(&message, window, cx);
            return;
        }
        let directory = Path::new(&grid.book.path)
            .parent()
            .unwrap_or(Path::new("."));
        if png {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some("选择 PNG 文件夹".into()),
            });
            cx.spawn_in(window, async move |this, cx| {
                let paths = paths.await;
                let _ = this.update_in(cx, |this, window, cx| match paths {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(path) = paths.pop() {
                            this.confirm_output(Destination::Png(path), window, cx);
                        }
                    }
                    Ok(Err(error)) => alert(&error.to_string(), window, cx),
                    _ => (),
                });
            })
            .detach();
        } else {
            let path = cx.prompt_for_new_path(directory, Some(&self.prefs.filename));
            cx.spawn_in(window, async move |this, cx| {
                let path = path.await;
                let _ = this.update_in(cx, |this, window, cx| match path {
                    Ok(Ok(Some(path))) => this.confirm_output(Destination::Excel(path), window, cx),
                    Ok(Err(error)) => alert(&error.to_string(), window, cx),
                    _ => (),
                });
            })
            .detach();
        }
    }

    fn confirm_output(
        &mut self,
        destination: Destination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (destination, confirm) = match destination {
            Destination::Excel(path) => {
                let source = &self.table.as_ref().unwrap().read(cx).delegate().book.path;
                match export::excel_path(path, source) {
                    Ok(path) => {
                        let confirm = path.exists();
                        self.prefs.filename = filename(&path);
                        (Destination::Excel(path), confirm)
                    }
                    Err(error) => {
                        alert(&error, window, cx);
                        return;
                    }
                }
            }
            Destination::Png(path) => {
                let confirm = fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_some());
                (Destination::Png(path), confirm)
            }
        };
        if confirm {
            let owner = cx.weak_entity();
            window.open_alert_dialog(cx, move |dialog, _, _| {
                let owner = owner.clone();
                let destination = destination.clone();
                dialog
                    .title("确认覆盖同名文件？")
                    .child("保存位置已有内容，同名输出文件将被替换。")
                    .button_props(buttons("覆盖并保存"))
                    .ok_variant(gpui_component::button::ButtonVariant::Danger)
                    .on_ok(move |_, window, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.generate(destination.clone(), window, cx)
                        });
                        true
                    })
            });
        } else {
            self.generate(destination, window, cx);
        }
    }

    fn generate(&mut self, destination: Destination, window: &mut Window, cx: &mut Context<Self>) {
        let Some(table) = &self.table else { return };
        if self.progress.is_some() {
            return;
        }
        let grid = table.read(cx).delegate();
        let book = grid.book.clone();
        let index = grid.index;
        let edits = grid.histories[index].edits.clone();
        let settings = self.prefs.settings.clone();
        self.progress = Some(Progress {
            message: "准备生成",
            current: 0,
            total: 0,
        });
        cx.notify();
        let (sender, receiver) = async_channel::bounded(8);
        let task = cx.background_spawn(async move {
            export::generate(&book, index, &edits, &settings, destination, |progress| {
                let _ = sender.try_send(progress);
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(progress) = receiver.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.progress = Some(progress);
                    cx.notify();
                });
            }
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.progress = None;
                match result {
                    Ok(result) => this.results(result, window, cx),
                    Err(error) => alert(&error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn filename(path: impl AsRef<Path>) -> String {
    path.as_ref()
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn buttons(ok: &'static str) -> DialogButtonProps {
    DialogButtonProps::default()
        .ok_text(ok)
        .cancel_text("取消")
        .show_cancel(true)
}

fn alert(message: &str, window: &mut Window, cx: &mut App) {
    let text = message.to_owned();
    window.open_alert_dialog(cx, move |dialog, _, _| {
        dialog
            .title("无法完成操作")
            .description(text.clone())
            .ok_text("好")
    });
}
